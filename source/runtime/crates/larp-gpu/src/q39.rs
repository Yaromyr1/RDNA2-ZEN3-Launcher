//! Private Q39 diagnostics. One nonblocking producer per submission. Heap
//! captures are deliberately separate from timing (allocator read locks).
use std::io::Write;
use std::path::PathBuf;
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
    mpsc::{SyncSender, sync_channel},
};
use std::time::Instant;

struct Trace {
    tx: SyncSender<Row>,
    origin: Instant,
}
struct Row {
    frame: u64,
    id: u64,
    queue: usize,
    lists: usize,
    tid: u32,
    start: u128,
    cpu: u64,
    parts: [u64; 32],
    lost: u64,
}
static LOST: AtomicU64 = AtomicU64::new(0);
static TRACE: OnceLock<Option<Trace>> = OnceLock::new();

fn start() -> Option<Trace> {
    let dir = PathBuf::from(std::env::var_os("YAO_Q39_DIR")?);
    if !dir.is_absolute() || !dir.is_dir() {
        return None;
    }
    let (tx, rx) = sync_channel::<Row>(4096);
    let mut outer=std::io::BufWriter::new(std::fs::File::create_new(dir.join("calls.csv")).ok()?);
    writeln!(outer,"frame,lists,tid,start_us,thin_us,body_us,lost").ok()?;
    let mut file = std::fs::File::create_new(dir.join("submit.csv"))
        .map_err(|e| tracing::warn!(%e,"Q39 trace disabled"))
        .ok()?;
    writeln!(file,"frame,id,queue,lists,tid,start_us,cpu_us,sweep,lock,plan,blocked,prep,mips,texture_other,remaining,execute_pre,copy_call,send,after,sync,mip_setup,mip_record,mip_publish,mip_retire,mip_remake,mip_resolve,watch,deferred,prelude,flush,snapshot,results,pieces,small_send,card_before,copyback,touch,due,linger,lost").ok()?;
    std::thread::Builder::new()
        .name("q39-writer".into())
        .spawn(move || {
            let mut out = std::io::BufWriter::new(file);
            let mut prev = 0;
            for r in rx {
                let result = (|| -> std::io::Result<()> {
                    if r.queue==usize::MAX {
                        writeln!(outer,"{},{},{},{},{},{},{}",r.frame,r.lists,r.tid,r.start,r.parts[0],r.parts[1],r.lost)?;
                        if r.frame!=prev { outer.flush()?; }
                        return Ok(())
                    }
                    write!(
                        out,
                        "{},{},{},{},{},{},{}",
                        r.frame, r.id, r.queue, r.lists, r.tid, r.start, r.cpu
                    )?;
                    for p in r.parts {
                        write!(out, ",{p}")?;
                    }
                    writeln!(out, ",{}", r.lost)?;
                    if prev != r.frame {
                        out.flush()?;
                        outer.flush()?;
                        prev = r.frame;
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    tracing::warn!(%e,"Q39 trace stopped");
                    break;
                }
            }
        })
        .ok()?;
    Some(Trace {
        tx,
        origin: Instant::now(),
    })
}
fn cpu_us() -> u64 {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetCurrentThread, GetThreadTimes},
    };
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut a, mut b, mut k, mut u) = (zero, zero, zero, zero);
    // SAFETY: current thread pseudo-handle and valid outputs.
    if unsafe { GetThreadTimes(GetCurrentThread(), &mut a, &mut b, &mut k, &mut u) } == 0 {
        return u64::MAX;
    }
    let ticks = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    (ticks(k) + ticks(u)) / 10
}
pub(crate) struct Sample(Option<(&'static Trace, Row, Instant, usize)>);
impl Sample {
    pub(crate) fn begin(queue: usize, lists: usize) -> Self {
        Self(TRACE.get_or_init(start).as_ref().map(|trace| {
            let now = Instant::now();
            let row = Row {
                frame: crate::frame::current(),
                id: 0,
                queue,
                lists,
                // SAFETY: no arguments, returns current thread ID.
                tid: unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() },
                start: now.duration_since(trace.origin).as_micros(),
                cpu: cpu_us(),
                parts: [0; 32],
                lost: 0,
            };
            (trace, row, now, 0)
        }))
    }
    pub(crate) fn id(&mut self, id: u64) {
        if let Some((_, r, _, _)) = &mut self.0 {
            r.id = id;
        }
    }
    pub(crate) fn stage(&mut self, next: usize) {
        if let Some((_, r, last, index)) = &mut self.0 {
            let now = Instant::now();
            r.parts[*index] += now.duration_since(*last).as_micros() as u64;
            *last = now;
            *index = next;
        }
    }
}
impl Drop for Sample {
    fn drop(&mut self) {
        self.stage(0);
        if let Some((trace, mut r, _, _)) = self.0.take() {
            let end = cpu_us();
            r.cpu = if end == u64::MAX || r.cpu == u64::MAX {
                u64::MAX
            } else {
                end.saturating_sub(r.cpu)
            };
            r.lost = LOST.load(Relaxed);
            if trace.tx.try_send(r).is_err() {
                LOST.fetch_add(1, Relaxed);
            }
        }
    }
}

fn owners(path: &std::path::Path) -> std::io::Result<()> {
    let mut rows = Vec::with_capacity(131072);
    let started = crate::host::started();
    let finished = crate::host::finished();
    let bits = crate::texevents::audit(&mut rows) | crate::mips::audit(&mut rows);
    let after = crate::host::started();
    let mut out = std::io::BufWriter::new(std::fs::File::create_new(path)?);
    writeln!(out, "{bits},{started},{finished},{after}")?;
    for [tag,role,sent,entries,queued,ready] in rows {
        writeln!(out, "{tag},{role},{sent},{entries},{queued},{ready}")?;
    }
    out.flush()
}

pub(crate) fn present() {
    static HEAPS: OnceLock<Option<SyncSender<u64>>> = OnceLock::new();
    let tx = HEAPS.get_or_init(|| {
        let dir = PathBuf::from(std::env::var_os("YAO_Q39_HEAPS")?);
        if !dir.is_absolute() || !dir.is_dir() {
            return None;
        }
        let (tx, rx) = sync_channel::<u64>(1);
        std::thread::Builder::new()
            .name("q39-heaps".into())
            .spawn(move || {
                for requested in rx {
                    let frame = crate::frame::current();
                    let now = Instant::now();
                    if let Some(json) = crate::texheap::snapshot() {
                        if let Err(e) = owners(&dir.join(format!("owners-{requested}-{frame}.csv"))) {
                            tracing::warn!(%e, "Q42 owner snapshot failed");
                        }
                        let elapsed = now.elapsed().as_micros();
                        let path = dir.join(format!("heap-{requested}-{frame}.json"));
                        match std::fs::File::create_new(path)
                            .and_then(|mut f| f.write_all(json.as_bytes()))
                        {
                            Ok(()) => {
                                tracing::info!(requested, frame, elapsed, "Q39 heap snapshot (us)")
                            }
                            Err(e) => tracing::warn!(%e,"Q39 heap snapshot failed"),
                        }
                    }
                }
            })
            .ok()?;
        Some(tx)
    });
    if let Some(tx) = tx {
        let frame = crate::frame::current();
        if frame > 0 && frame.is_multiple_of(240) {
            let _ = tx.try_send(frame);
        }
    }
}
