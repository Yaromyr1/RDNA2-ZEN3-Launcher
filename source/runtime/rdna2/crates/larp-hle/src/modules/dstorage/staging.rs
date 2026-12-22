// Reuse a private destination until an entire BC request succeeds. Larger
// requests are still supported, but never raise the worker's retained cap.
const RETAIN: usize = 4 * 1024 * 1024;

use std::sync::{Arc, Mutex, Weak};

type Buffer = Mutex<Vec<u8>>;
static WORKERS: Mutex<Vec<Weak<Buffer>>> = Mutex::new(Vec::new());

fn register() -> Arc<Buffer> {
    let buf = Arc::new(Mutex::new(Vec::new()));
    let mut workers = WORKERS.lock().unwrap_or_else(|e| e.into_inner());
    workers.retain(|w| w.strong_count() > 0);
    workers.push(Arc::downgrade(&buf));
    buf
}

thread_local! {
    static BYTES: Arc<Buffer> = register();
    static READ: Arc<Buffer> = register();
    static INFLATE: Arc<Buffer> = register();
}

// One idle file input and one idle intermediate per worker. Keep these
// separate from the decoder output, which can be live at the same time.
const INPUT_MAX: usize = 2 << 20;

#[derive(Clone, Copy)]
pub(super) enum Lane { Read, Inflate }

impl Lane {
    fn slot(self) -> &'static std::thread::LocalKey<Arc<Buffer>> {
        match self { Self::Read => &READ, Self::Inflate => &INFLATE }
    }
}

pub(super) enum Input {
    Borrowed(&'static [u8]),
    Owned { lane: Lane, buf: Vec<u8>, len: usize },
}

impl Input {
    pub(super) fn take(lane: Lane, len: usize) -> Result<Self, ()> {
        let mut buf = Vec::new();
        if len != 0 && len <= INPUT_MAX {
            lane.slot().with(|slot| {
                if let Ok(mut cached) = slot.try_lock() {
                    buf = std::mem::take(&mut *cached);
                }
            });
        }
        if buf.len() < len {
            let target = if len <= INPUT_MAX { len.next_power_of_two() } else { len };
            buf.try_reserve_exact(target - buf.len()).map_err(|_| ())?;
            buf.resize(len, 0);
        }
        Ok(Self::Owned { lane, buf, len })
    }

    // Only used by read_into (success guarantees full coverage) and inflate
    // (publish precisely its returned length). Never expose a failed prefix.
    pub(super) fn writable(&mut self) -> &mut [u8] {
        let Self::Owned { buf, len, .. } = self else { unreachable!() };
        &mut buf[..*len]
    }

    pub(super) fn truncate(&mut self, n: usize) {
        let Self::Owned { len, .. } = self else { unreachable!() };
        assert!(n <= *len);
        *len = n;
    }
}

impl std::ops::Deref for Input {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Self::Borrowed(bytes) => bytes,
            Self::Owned { buf, len, .. } => &buf[..*len],
        }
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        let Self::Owned { lane, buf, .. } = self else { return };
        if buf.capacity() == 0 || buf.capacity() > INPUT_MAX { return; }
        let _ = lane.slot().try_with(|slot| {
            if let Ok(mut cached) = slot.try_lock()
                && cached.capacity() < buf.capacity()
            {
                std::mem::swap(buf, &mut *cached);
            }
        });
    }
}

// Caller is the recovery worker, never the submitter. Do not wait for a
// decode or guard publication. Drop storage outside both locks.
fn trim(workers: &[Weak<Buffer>]) -> usize {
    let mut released = 0;
    for weak in workers {
        if let Some(buffer) = weak.upgrade()
            && let Ok(mut idle) = buffer.try_lock()
        {
            let spare = std::mem::take(&mut *idle);
            drop(idle);
            released += spare.capacity();
        }
    }
    released
}

pub(super) fn trim_idle() -> usize {
    let workers = WORKERS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    trim(&workers)
}

pub(super) fn with_buffer<T, E>(
    size: usize,
    oom: impl FnOnce() -> E,
    use_bytes: impl FnOnce(&mut [u8]) -> Result<T, E>,
) -> Result<T, E> {
    BYTES.with(|cell| {
        // Reentrant requests must not modify the outer request's contents.
        let mut local = Vec::new();
        let mut cached = (size <= RETAIN)
            .then(|| cell.try_lock().ok())
            .flatten();
        let buf = cached.as_deref_mut().unwrap_or(&mut local);
        if buf.capacity() < size {
            let target = if size <= RETAIN {
                size.next_power_of_two()
            } else {
                size
            };
            buf.try_reserve_exact(target - buf.len())
                .map_err(|_| oom())?;
        }
        if buf.len() < size {
            buf.resize(size, 0);
        }
        // BCPack writes every output block on success. No bytes may be
        // published on error, even if the decoder filled a prefix.
        use_bytes(&mut buf[..size])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gp76_reuse_is_bounded_and_nested_requests_are_private() {
        std::thread::spawn(|| {
            let ptr = with_buffer(
                1025,
                || (),
                |x| {
                    x.fill(42);
                    with_buffer(
                        32,
                        || (),
                        |y| {
                            y.fill(1);
                            Ok(())
                        },
                    )?;
                    assert!(x.iter().all(|&v| v == 42));
                    Ok(x.as_ptr() as usize)
                },
            )
            .unwrap();
            with_buffer(
                64,
                || (),
                |x| {
                    assert_eq!(ptr, x.as_ptr() as usize);
                    Ok(())
                },
            )
            .unwrap();
            let cap = BYTES.with(|v| v.lock().unwrap().capacity());
            assert_eq!(cap, 2048);
            assert_eq!(
                with_buffer(
                    RETAIN + 1,
                    || 1,
                    |x| {
                        assert_eq!(x.len(), RETAIN + 1);
                        Err::<(), _>(2)
                    }
                ),
                Err(2)
            );
            assert_eq!(BYTES.with(|v| v.lock().unwrap().capacity()), cap);
        })
        .join()
        .unwrap()
    }
}

#[test]
fn runtime78_only_trims_unlocked_live_buffers() {
    let busy = Arc::new(Mutex::new(vec![7; 256]));
    let idle = Arc::new(Mutex::new(vec![8; 2048]));
    let keys = [Arc::downgrade(&busy), Arc::downgrade(&idle), Weak::new()];
    let held = busy.lock().unwrap();
    assert_eq!(trim(&keys), 2048);
    assert_eq!(trim(&keys), 0);
    assert_eq!(*held, vec![7; 256]);
    drop(held);
    assert_eq!(trim(&keys), 256);
    assert_eq!(trim(&keys), 0);
}

#[cfg(test)]
mod stream_s1_inputs {
    use super::*;
    #[test]
    fn short_and_failed_reads_never_expose_old_suffixes() {
        let mut first = Input::take(Lane::Read, 131073).unwrap();
        first.writable().fill(9);
        let address = first.as_ptr();
        let mut second = Input::take(Lane::Read, 51).unwrap();
        second.writable().fill(4);
        assert_ne!(address, second.as_ptr());
        assert!(first.iter().all(|&v| v == 9));
        drop(second);
        drop(first);
        let mut failed = Input::take(Lane::Read, 8192).unwrap();
        assert_eq!(address, failed.as_ptr());
        failed.writable()[..10].fill(5);
        drop(failed);
        let mut again = Input::take(Lane::Read, 19).unwrap();
        again.writable().fill(3);
        let mut packed = Input::take(Lane::Inflate, 2048).unwrap();
        packed.writable()[..13].copy_from_slice(&again[..13]);
        packed.truncate(13);
        assert_eq!(&*packed, &[3; 13]);
        assert_eq!(&*again, &[3; 19]);
        assert_eq!(Input::take(Lane::Read, 0).unwrap().len(), 0);
    }

    #[test]
    fn big_inputs_are_not_retained_and_idle_trim_spares_active() {
        let mut active = Input::take(Lane::Read, 4096).unwrap();
        active.writable().fill(7);
        drop(Input::take(Lane::Inflate, INPUT_MAX+1).unwrap());
        INFLATE.with(|s| assert!(s.lock().unwrap().capacity() <= INPUT_MAX));
        drop(Input::take(Lane::Inflate, 16384).unwrap());
        INFLATE.with(|s| {
            trim(&[Arc::downgrade(s)]);
            assert_eq!(s.lock().unwrap().capacity(), 0);
        });
        assert!(active.iter().all(|&v| v==7));
        assert!(Input::take(Lane::Inflate, usize::MAX).is_err());
    }
}
