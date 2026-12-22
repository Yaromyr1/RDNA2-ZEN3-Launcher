//! Passive consumer for independently qualified physical-core measurements.
use super::Stage;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(super) const CORES_PER_PAGE: usize = 32;
const MAX_CORES: usize = 4_096;
const PAGE_DWELL: Duration = Duration::from_millis(2_250);
const MAX_AGE: Duration = Duration::from_secs(5);

/// The independently enumerated active logical processor mask for a group.
#[derive(Clone, Copy)]
pub struct ActiveCoreGroup {
    pub group: u16,
    pub active_mask: u64,
}

/// One physical core, with all logical siblings in this processor group.
/// Identity within a topology epoch is (group, least significant set bit).
#[derive(Clone, Copy)]
pub struct CoreLayout {
    pub group: u16,
    pub sibling_mask: u64,
}

#[derive(Clone, Copy)]
pub struct CoreReading {
    pub group: u16,
    pub observed_sibling_mask: u64,
    /// Busy time for all matched logical siblings of this core, in tenths of a percent.
    pub busy_permille: u16,
}

pub struct QualifiedCoreTopology(Box<[CoreLayout]>);

impl QualifiedCoreTopology {
    /// The two independently acquired inputs must exactly agree. In particular,
    /// no duplicate/missing/overlapping core, unobserved logical bit or group is accepted.
    /// This checks a mapping, not the provenance of native sensor data.
    pub fn new(groups: &[ActiveCoreGroup], layouts: Box<[CoreLayout]>) -> Option<Self> {
        if groups.is_empty() || groups.len() > MAX_CORES || layouts.is_empty() || layouts.len() > MAX_CORES {
            return None;
        }
        if groups.windows(2).any(|g| g[0].group >= g[1].group)
            || layouts.iter().any(|c| c.sibling_mask == 0)
            || layouts.windows(2).any(|c| {
                (c[0].group, c[0].sibling_mask.trailing_zeros())
                    >= (c[1].group, c[1].sibling_mask.trailing_zeros())
            })
        {
            return None;
        }
        let mut next = 0;
        for group in groups {
            let mut covered = 0;
            while let Some(layout) = layouts.get(next).filter(|c| c.group == group.group) {
                if covered & layout.sibling_mask != 0 {
                    return None;
                }
                covered |= layout.sibling_mask;
                next += 1;
            }
            if covered == 0 || covered != group.active_mask {
                return None;
            }
        }
        (next == layouts.len()).then_some(Self(layouts))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct StartupCoreScope {
    generation: u64,
    began: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct WaitKey(Stage, u64);

struct Snapshot {
    observed_at: Instant,
    tiles: Box<[CoreReading]>,
}

struct State {
    sequence: u64,
    scope: Option<StartupCoreScope>,
    topology_epoch: u64,
    topology: Option<QualifiedCoreTopology>,
    newest: Option<Instant>,
    pages_began: Option<Instant>,
    sample: Option<Snapshot>,
}

impl State {
    const fn new() -> Self {
        Self {
            sequence: 0, scope: None, topology_epoch: 0, topology: None,
            newest: None, pages_began: None, sample: None,
        }
    }

    fn clear(&mut self) {
        let sequence = self.sequence;
        *self = Self { sequence, ..Self::new() };
    }

    fn open(&mut self, now: Instant) -> Option<StartupCoreScope> {
        self.clear();
        self.sequence = self.sequence.checked_add(1)?;
        let token = StartupCoreScope { generation: self.sequence, began: now };
        self.scope = Some(token);
        Some(token)
    }

    fn bind(&mut self, token: StartupCoreScope, epoch: u64, topology: Option<QualifiedCoreTopology>) -> bool {
        if self.scope != Some(token) || epoch <= self.topology_epoch {
            return false;
        }
        self.topology_epoch = epoch;
        self.topology = topology;
        self.newest = None;
        self.pages_began = None;
        self.sample = None;
        true
    }

    fn record(&mut self, token: StartupCoreScope, epoch: u64, observed_at: Instant, accepted_at: Instant, tiles: Box<[CoreReading]>) -> bool {
        if self.scope != Some(token) || epoch == 0 || epoch != self.topology_epoch
            || observed_at < token.began || self.newest.is_some_and(|old| old >= observed_at)
            || !accepted_at.checked_duration_since(observed_at).is_some_and(|age| age <= MAX_AGE)
        {
            return false;
        }
        let Some(topology) = &self.topology else { return false; };
        self.newest = Some(observed_at);
        if topology.0.len() != tiles.len() || topology.0.iter().zip(tiles.iter()).any(|(layout, sample)| {
            layout.group != sample.group || layout.sibling_mask != sample.observed_sibling_mask || sample.busy_permille > 1_000
        }) {
            self.sample = None;
            self.pages_began = None;
            return false;
        }
        let _ = self.pages_began.get_or_insert(accepted_at);
        self.sample = Some(Snapshot { observed_at, tiles });
        true
    }

    fn page(&self, token: StartupCoreScope, now: Instant) -> Option<(CorePage, Instant)> {
        if self.scope != Some(token) { return None; }
        let sample = self.sample.as_ref()?;
        if now.checked_duration_since(sample.observed_at)? > MAX_AGE { return None; }
        let total = sample.tiles.len();
        let pages = total.div_ceil(CORES_PER_PAGE);
        let since = now.checked_duration_since(self.pages_began?)?;
        let p = ((since.as_millis() / PAGE_DWELL.as_millis()) % pages as u128) as usize;
        let first = p * CORES_PER_PAGE;
        let page = &sample.tiles[first..total.min(first + CORES_PER_PAGE)];
        let mut values = [0; CORES_PER_PAGE];
        for (dst, src) in values.iter_mut().zip(page.iter()) { *dst = src.busy_permille; }
        Some((CorePage { first, total, len: page.len(), values }, sample.observed_at))
    }
}

static LATEST_CORES: Mutex<State> = Mutex::new(State::new());

/// Discovery only. No production publisher is connected in this candidate.
pub fn startup_core_scope() -> Option<StartupCoreScope> {
    LATEST_CORES.try_lock().ok()?.scope
}

/// A producer binds a strictly newer topology epoch, including None to clear
/// invalid or unavailable topology. Epoch zero and out-of-scope updates are rejected.
pub fn bind_startup_core_topology(token: StartupCoreScope, epoch: u64, topology: Option<QualifiedCoreTopology>) -> bool {
    LATEST_CORES.try_lock().ok().is_some_and(|mut state| state.bind(token, epoch, topology))
}

/// Call only with a complete measurement under the separately qualified scope
/// and topology. Producers must bind None with a new epoch on topology loss.
pub fn publish_startup_core_sample(token: StartupCoreScope, epoch: u64, observed_at: Instant, readings: Box<[CoreReading]>) -> bool {
    let accepted_at = Instant::now();
    LATEST_CORES.try_lock().ok().is_some_and(|mut state| state.record(token, epoch, observed_at, accepted_at, readings))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct CorePage {
    pub(super) first: usize,
    pub(super) total: usize,
    pub(super) len: usize,
    pub(super) values: [u16; CORES_PER_PAGE],
}

/// Owned by the existing startup progress worker; the painter never polls it.
#[derive(Default)]
pub(crate) struct CorePageCursor {
    active: Option<(WaitKey, StartupCoreScope)>,
}

impl CorePageCursor {
    #[cfg(all(windows, target_arch = "x86_64", feature = "qualify-loading-physical-cpu"))]
    pub(crate) fn owned_scope(&self, stage: Stage, render_epoch: u64) -> Option<StartupCoreScope> {
        let (key, token) = self.active?;
        (key == WaitKey(stage, render_epoch) && startup_core_scope() == Some(token)).then_some(token)
    }

    pub(crate) fn observe(&mut self, stage: Stage, render_epoch: u64, now: Instant) -> Option<(CorePage, Instant)> {
        let key = WaitKey(stage, render_epoch);
        let mut state = LATEST_CORES.try_lock().ok()?;
        let token = match self.active {
            Some((old, token)) if old == key => token,
            _ => {
                let token = state.open(now)?;
                self.active = Some((key, token));
                token
            }
        };
        state.page(token, now)
    }

    pub(crate) fn stop(&mut self) {
        if let Some((_, expected)) = self.active.take() {
            if let Ok(mut state) = LATEST_CORES.try_lock() {
                if state.scope == Some(expected) { state.clear(); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixtures(n: usize) -> (Vec<ActiveCoreGroup>, Box<[CoreLayout]>, Box<[CoreReading]>) {
        let groups = (0..n.div_ceil(64)).map(|group| {
            let bits = (n - 64 * group).min(64);
            ActiveCoreGroup { group: group as u16, active_mask: u64::MAX >> (64 - bits) }
        }).collect();
        let layouts = (0..n).map(|i| CoreLayout { group: (i / 64) as u16, sibling_mask: 1 << (i % 64) }).collect();
        let readings = (0..n).map(|i| CoreReading { group: (i / 64) as u16, observed_sibling_mask: 1 << (i % 64), busy_permille: i as u16 }).collect();
        (groups, layouts, readings)
    }

    #[test]
    fn no_lost_last_core_and_no_age_reset_with_new_sample() {
        let (groups, layouts, readings) = fixtures(65);
        let mut state = State::new();
        let start = Instant::now();
        let token = state.open(start).unwrap();
        assert!(state.bind(token, 1, QualifiedCoreTopology::new(&groups, layouts)));
        assert!(state.record(token, 1, start, start, readings.clone()));
        assert_eq!(state.page(token, start).unwrap().0.len, 32);
        let page_two = start + PAGE_DWELL;
        assert_eq!(state.page(token, page_two).unwrap().0.first, 32);
        assert!(state.record(token, 1, page_two, page_two, readings));
        let last = state.page(token, page_two + PAGE_DWELL).unwrap().0;
        assert_eq!((last.first, last.len, last.total, last.values[0]), (64, 1, 65, 64));
        assert_eq!(state.page(token, page_two + PAGE_DWELL * 2).unwrap().0.first, 0);
        assert!(state.page(token, page_two + MAX_AGE + Duration::from_millis(1)).is_none());
    }

    #[test]
    fn masks_must_match_both_complete_source_sets() {
        let groups = [ActiveCoreGroup { group: 0, active_mask: 0b1111 }];
        let layouts = vec![CoreLayout { group: 0, sibling_mask: 0b0101 }, CoreLayout { group: 0, sibling_mask: 0b1010 }];
        let topo = QualifiedCoreTopology::new(&groups, layouts.clone().into_boxed_slice()).unwrap();
        assert!(QualifiedCoreTopology::new(&groups, (&layouts[..1]).into()).is_none());
        let mut state = State::new();
        let start = Instant::now();
        let scope = state.open(start).unwrap();
        assert!(state.bind(scope, 1, Some(topo)));
        let bad = vec![CoreReading { group: 0, observed_sibling_mask: 0b0001, busy_permille: 900 },
            CoreReading { group: 0, observed_sibling_mask: 0b1010, busy_permille: 1000 }];
        assert!(!state.record(scope, 1, start, start, bad.into_boxed_slice()));
        assert!(state.page(scope, start).is_none());
    }

    #[test]
    fn rejects_old_scope_wrong_epoch_and_future_timestamp() {
        let (groups, layouts, readings) = fixtures(8);
        let mut state = State::new();
        let start = Instant::now();
        let old = state.open(start).unwrap();
        let scope = state.open(start).unwrap();
        assert!(state.bind(scope, 2, QualifiedCoreTopology::new(&groups, layouts)));
        assert!(!state.record(old, 2, start, start, readings.clone()));
        assert!(!state.record(scope, 1, start, start, readings.clone()));
        assert!(!state.record(scope, 2, start + Duration::from_secs(1), start, readings.clone()));
        assert!(state.record(scope, 2, start, start, readings.clone()));
        assert!(!state.record(scope, 2, start, start, readings));
        assert!(state.bind(scope, 3, None));
        assert!(state.page(scope, start).is_none());
    }
}
