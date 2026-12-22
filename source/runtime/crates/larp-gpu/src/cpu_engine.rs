//! Q48 CPU preparation. One bounded lane for speculative jobs. The caller
//! always retains responsibility for resolving required work in order.
use std::sync::{
    Arc, OnceLock, Weak,
    atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    mpsc::{SyncSender, sync_channel},
};

// Mip preparation is independent of command list translation. The
// launcher supplies lanes only when its CPU limit is off.
fn placement_enabled(legacy: bool, squeeze: bool, tuned: bool, lanes: usize) -> bool {
    legacy || (squeeze && tuned && lanes == 2)
}

pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    if let Some(on) = ON.get() { return *on; }
    let Some(host) = crate::host::host_if_initialized() else { return false };
    *ON.get_or_init(|| {
        let legacy = std::env::var("YAO_Q48_CPU").as_deref() == Ok("1")
            && std::env::var("YAO_Q44_PREP").as_deref() == Ok("1");
        let lanes = std::env::var("YAO_MIP_LANES").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        host.is_native_navi23() && placement_enabled(legacy, crate::squeeze::active(), crate::squeeze::tuned_streaming(), lanes)
    })
}

#[test]
fn squeeze_placement_requires_explicit_lanes_and_tuned_streaming() {
    assert!(placement_enabled(true, false, false, 0));
    assert!(placement_enabled(false, true, true, 2));
    assert!(!placement_enabled(false, false, true, 2));
    assert!(!placement_enabled(false, true, false, 2));
    assert!(!placement_enabled(false, true, true, 0));
}

pub(crate) trait Job: Send + Sync + 'static {
    fn pending(&self) -> &AtomicBool;
    fn prepare(&self);
}

pub(crate) struct Lane<T> {
    tx: SyncSender<Weak<T>>,
    offered: AtomicU64,
    duplicate: AtomicU64,
    rejected: AtomicU64,
}

impl<T: Job> Lane<T> {
    pub(crate) fn start() -> std::io::Result<Self> {
        Self::with_capacity(128)
    }

    pub(crate) fn with_capacity(capacity: usize) -> std::io::Result<Self> {
        let (tx, rx) = sync_channel::<Weak<T>>(capacity);
        std::thread::Builder::new()
            .name("yao-cpu-mips".into())
            .spawn(move || {
                for job in rx {
                    Self::run(job);
                }
            })?;
        Ok(Self::new(tx))
    }

    fn new(tx: SyncSender<Weak<T>>) -> Self {
        Self {
            tx,
            offered: 0.into(),
            duplicate: 0.into(),
            rejected: 0.into(),
        }
    }

    fn run(job: Weak<T>) {
        if let Some(job) = job.upgrade() {
            job.prepare();
            job.pending().store(false, Relaxed);
        }
    }

    pub(crate) fn offer(&self, job: &Arc<T>) {
        // Only a coalescing hint. Resource visibility is governed by Hosted's OnceCell.
        if job.pending().swap(true, Relaxed) {
            self.duplicate.fetch_add(1, Relaxed);
        } else if self.tx.try_send(Arc::downgrade(job)).is_err() {
            job.pending().store(false, Relaxed);
            self.rejected.fetch_add(1, Relaxed);
        }
        let n = self.offered.fetch_add(1, Relaxed) + 1;
        if n % 4096 == 0 {
            tracing::debug!(
                offers = n,
                duplicates = self.duplicate.load(Relaxed),
                rejected = self.rejected.load(Relaxed),
                "Q48 CPU lane"
            );
        }
    }
}

// Keep tiny drains allocation-free for indexing. The caller holds strong
// references in an append-only vector for exactly the lifetime of this map.
#[derive(Default)]
pub(crate) struct Index(std::collections::HashMap<usize, usize>);

impl Index {
    pub(crate) fn lookup<T>(
        &mut self,
        key: usize,
        rows: &[T],
        id: impl Fn(&T) -> usize,
    ) -> Option<usize> {
        if rows.len() < 128 {
            return rows.iter().position(|row| id(row) == key);
        }
        if self.0.is_empty() {
            self.0.reserve(rows.len());
        }
        for (i, row) in rows.iter().enumerate().skip(self.0.len()) {
            self.0.insert(id(row), i);
        }
        self.0.get(&key).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Fake(AtomicBool, AtomicU64);
    impl Job for Fake {
        fn pending(&self) -> &AtomicBool {
            &self.0
        }
        fn prepare(&self) {
            self.1.fetch_add(1, Relaxed);
        }
    }

    #[test]
    fn pressure_and_disconnect_leave_demand_retryable() {
        let (tx, rx) = sync_channel(1);
        let lane = Lane::new(tx);
        let a = Arc::new(Fake::default());
        let b = Arc::new(Fake::default());
        lane.offer(&a);
        lane.offer(&a);
        lane.offer(&b);
        assert!(!b.0.load(Relaxed));
        assert_eq!(lane.duplicate.load(Relaxed), 1);
        Lane::run(rx.recv().unwrap());
        assert_eq!(a.1.load(Relaxed), 1);
        lane.offer(&a);
        Lane::run(rx.recv().unwrap());
        assert_eq!(a.1.load(Relaxed), 2);
        drop(rx);
        lane.offer(&b);
        assert!(!b.0.load(Relaxed));
        assert_eq!(lane.rejected.load(Relaxed), 2);
    }

    #[test]
    fn queued_work_does_not_pin_resources() {
        let (tx, rx) = sync_channel(1);
        let lane = Lane::new(tx);
        lane.offer(&Arc::new(Fake::default()));
        let entry = rx.recv().unwrap();
        assert!(entry.upgrade().is_none());
        Lane::run(entry);
    }

    #[test]
    fn index_matches_ordered_scan_across_threshold_and_misses() {
        let mut index = Index::default();
        let mut rows = Vec::new();
        for i in 0..4096 {
            let key = (i * 37) % 257;
            let found = index.lookup(key, &rows, |v| *v);
            assert_eq!(found, rows.iter().position(|&v| v == key));
            if found.is_none() && i % 7 != 0 {
                rows.push(key);
            }
        }
        assert_eq!(rows.len(), 257);
    }

    #[test]
    fn concurrent_offers_coalesce_while_worker_is_busy() {
        struct Blocking(AtomicBool, std::sync::mpsc::Sender<()>, std::sync::Barrier);
        impl Job for Blocking {
            fn pending(&self) -> &AtomicBool {
                &self.0
            }
            fn prepare(&self) {
                self.1.send(()).unwrap();
                self.2.wait();
            }
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let job = Arc::new(Blocking(false.into(), tx, std::sync::Barrier::new(2)));
        let lane = Lane::start().unwrap();
        lane.offer(&job);
        rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    for _ in 0..128 {
                        lane.offer(&job);
                    }
                });
            }
        });
        job.2.wait();
        assert_eq!(lane.duplicate.load(Relaxed), 1024);
        assert_eq!(lane.rejected.load(Relaxed), 0);
    }
}
