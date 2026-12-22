//! A first-pass receipt for a full-surface middle panel in a successful native Present.
//! Not a physical scanout guarantee. Any scaling, stale frame or failed submission declines input.
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const MAX_AGE: Duration = Duration::from_millis(350);
static ACTIVE: AtomicU64 = AtomicU64::new(0);
static EPOCH: AtomicU64 = AtomicU64::new(1);
static LATEST: Mutex<Option<(NativeSettingsPointer, Instant)>> = Mutex::new(None);

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct NativeSettingsPointer {
    pub revision: u64,
    pub epoch: u64,
    pub window: usize,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy)]
pub(crate) struct Recorded {
    revision: u64,
    epoch: u64,
    width: u32,
    height: u32,
}

pub(super) fn activate(revision: u64) { ACTIVE.store(revision, Ordering::Release); }

pub(super) fn stop() { ACTIVE.store(0, Ordering::Release); }

/// Resize/focus/window ownership changed after a drawing began.
pub fn invalidate() {
    let _ = EPOCH.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_add(1));
    if EPOCH.load(Ordering::Acquire) == u64::MAX { stop(); }
}

pub(super) fn epoch() -> u64 { EPOCH.load(Ordering::Acquire) }

pub(super) fn recorded(revision: u64, epoch: u64, width: u32, height: u32) -> Option<Recorded> {
    (revision != 0 && ACTIVE.load(Ordering::Acquire) == revision && epoch != u64::MAX)
        .then_some(Recorded { revision, epoch, width, height })
}

/// Called after the same still-native frame's actual DXGI result is known.
pub(crate) fn presented(window: usize, record: Option<Recorded>) {
    let active = ACTIVE.load(Ordering::Acquire);
    if active == 0 { return; }
    let stamped = record.filter(|p| window != 0 && p.revision == active && p.epoch == epoch()).map(|p| (
        NativeSettingsPointer { revision: p.revision, epoch: p.epoch, window, width: p.width, height: p.height },
        Instant::now()
    ));
    if stamped.is_none() { invalidate(); }
    if let Ok(mut latest) = LATEST.try_lock() { *latest = stamped; }
}

/// Suitable only when the caller also verifies focus, HWND and exact client size.
pub fn current() -> Option<NativeSettingsPointer> {
    let (p, at) = (*LATEST.try_lock().ok()?)?;
    (ACTIVE.load(Ordering::Acquire) == p.revision && p.epoch == epoch()
        && Instant::now().checked_duration_since(at).is_some_and(|age| age <= MAX_AGE)).then_some(p)
}
