//! Private on-device measurement. Prioritize small immutable mip textures
//! already owned by Store. No second texture map, allocations or new hits
//! outside Store::find. The secondary index contains idle names only.
use super::{AtomicU64, BTreeMap, Name, Op, Relaxed};
const MB: u64 = 1 << 20;

#[derive(Clone, Copy, Default)]
struct Policy {
    max: u64,
    item: u64,
    measure: bool,
}
fn policy() -> Policy {
    static POLICY: std::sync::OnceLock<Policy> = std::sync::OnceLock::new();
    let Some(host) = crate::host::host_if_initialized() else {
        return Policy::default();
    };
    *POLICY.get_or_init(|| {
        if !host.is_native_navi23() {
            return Policy::default();
        }
        let (mb, kib) = match std::env::var("YAO_G3_MODE").as_deref() {
            Ok("control") => (0, 0),
            Ok("small") => (96, 64),
            Ok("medium") => (160, 128),
            Ok("wide") => (224, 256),
            _ => return Policy::default(),
        };
        Policy {
            max: mb * MB,
            item: kib << 10,
            measure: true,
        }
    })
}

// Free already excludes idle allocations. Charge only the shortfall against
// the retained set. Never spend bytes still waiting for their last fence.
// Fall back to ordinary pressure trimming at severe pressure or no budget.
fn allowance(max: u64, free: u64, used: u64, budget: u64, limit: u64, idle: u64) -> u64 {
    if max == 0 || budget == 0 || used > budget.saturating_add(768 * MB) || free < 32 * MB {
        return 0;
    }
    idle.saturating_add(free)
        .saturating_sub(64 * MB)
        .min(max)
        .min(limit)
}
pub(super) fn room(free: u64, used: u64, budget: u64, limit: u64, idle: u64) -> u64 {
    allowance(policy().max, free, used, budget, limit, idle)
}

static REGIONS: AtomicU64 = AtomicU64::new(0);
static COPIES: AtomicU64 = AtomicU64::new(0);
static BATCHES: AtomicU64 = AtomicU64::new(0);
static EVICTED: AtomicU64 = AtomicU64::new(0);
static EVICTED_BYTES: AtomicU64 = AtomicU64::new(0);

pub(super) fn trace_evict(bytes: u64) {
    if crate::pager::stream_trace_enabled() {
        EVICTED.fetch_add(1, Relaxed);
        EVICTED_BYTES.fetch_add(bytes, Relaxed);
    }
}

pub(super) fn trace_totals() -> [u64; 4] {
    [REGIONS.load(Relaxed), COPIES.load(Relaxed), EVICTED.load(Relaxed), EVICTED_BYTES.load(Relaxed)]
}
pub(super) fn count(ops: &[Op]) {
    if ops.is_empty()
        || !(crate::pager::stream_trace_enabled() || tracing::enabled!(tracing::Level::DEBUG))
        || !policy().measure
    {
        return;
    }
    let (mut uploads, mut copies) = (0, 0);
    for op in ops {
        match op {
            Op::Upload { copies: pieces, .. } => uploads += pieces.len() as u64,
            Op::Copy { subresources, .. } => copies += subresources.len() as u64,
            _ => {}
        }
    }
    REGIONS.fetch_add(uploads, Relaxed);
    COPIES.fetch_add(copies, Relaxed);
    BATCHES.fetch_add(1, Relaxed);
}

#[derive(Default)]
pub(super) struct Window {
    pub(super) cold: BTreeMap<u64, Name>,
    last: u64,
}
impl Window {
    fn index(&mut self, tick: u64, name: Name, bytes: u64, cap: u64) {
        if cap != 0 && bytes > cap {
            self.cold.insert(tick, name);
        }
    }
    pub(super) fn release(&mut self, tick: u64, name: Name, bytes: u64) {
        self.index(tick, name, bytes, policy().item)
    }
    pub(super) fn remove(&mut self, tick: u64) {
        self.cold.remove(&tick);
    }
    pub(super) fn rotate(&mut self, old: u64, new: u64) {
        if let Some(name) = self.cold.remove(&old) {
            self.cold.insert(new, name);
        }
    }
    pub(super) fn report(&mut self, frame: u64, heaps: u64, taken: u64, room: u64) {
        if !tracing::enabled!(tracing::Level::DEBUG)
            || frame.saturating_sub(self.last) < 30
            || !policy().measure
        {
            return;
        }
        self.last = frame;
        tracing::debug!(
            frame,
            mode = policy().max / MB,
            heaps = heaps / MB,
            free = heaps.saturating_sub(taken) / MB,
            room = room / MB,
            regions = REGIONS.load(Relaxed),
            copies = COPIES.load(Relaxed),
            batches = BATCHES.load(Relaxed),
            "G3 upload accounting"
        );
    }
}
#[test]
fn g3_ordinary_pressure_fallback() {
    for (max, free, used, budget, limit) in [
        (0, 300, 6000, 6800, 300),
        (96, 31, 6500, 6800, 320),
        (96, 300, 7700, 6800, 320),
        (96, 300, 0, 0, 320),
        (96, 300, 7400, 6800, 0),
    ] {
        assert_eq!(
            allowance(
                max * MB,
                free * MB,
                used * MB,
                budget * MB,
                limit * MB,
                80 * MB
            ),
            0
        );
    }
}
#[test]
fn g3_never_count_idle_twice() {
    for free in 0..400u64 {
        for idle in 0..400u64 {
            let limit = allowance(
                160 * MB,
                free * MB,
                7100 * MB,
                6800 * MB,
                130 * MB,
                idle * MB,
            );
            assert!(limit <= 130 * MB && limit <= (free + idle).saturating_sub(64) * MB);
            if free == 48 && idle == 80 {
                assert_eq!(limit, 64 * MB);
            }
            if free == 96 && idle == 64 {
                assert_eq!(limit, 96 * MB);
            }
        }
    }
}
#[test]
fn g3_idle_index() {
    let mut w = Window::default();
    let n = Name {
        path: 12,
        index: 1,
        first: 4,
    };
    w.index(1, n, 65536, 65536);
    w.index(2, n, 65537, 0);
    assert!(w.cold.is_empty());
    w.index(3, n, 65537, 65536);
    w.index(4, Name { first: 5, ..n }, MB, 65536);
    assert_eq!(w.cold.first_key_value(), Some((&3, &n)));
    w.remove(3);
    w.rotate(4, 5);
    assert_eq!(w.cold.len(), 1);
    w.remove(5);
    assert!(w.cold.is_empty());
}
