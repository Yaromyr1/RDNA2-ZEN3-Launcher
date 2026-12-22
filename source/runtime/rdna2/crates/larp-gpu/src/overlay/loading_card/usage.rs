//! Passive, immutable, scope-specific samples for the title's startup panel.
//! Publication means an independently verified sampler populated its own metric.
//! No OS probe, topology guessing, game input, or telemetry read by the painter.
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::core_pages::CorePage;

/// Selected D3D12 adapter, device-wide busiest measured hardware engine.
/// A queue-translation/submit busy ratio is not this metric.
#[derive(Clone, Copy)]
pub struct AdapterEngine {
    pub observed_at: Instant,
    pub measured_luid: u64,
    pub selected_luid: u64,
    pub busiest_engine_permille: u16,
}

/// System physical memory from the same measurement, not private commit or VRAM.
#[derive(Clone, Copy)]
pub struct SystemRam {
    pub observed_at: Instant,
    pub total_bytes: u64,
    pub available_bytes: u64,
}

#[derive(Clone, Copy, Default)]
pub struct StartupUsageSample {
    pub gpu: Option<AdapterEngine>,
    pub ram: Option<SystemRam>,
}

static LATEST: Mutex<StartupUsageSample> = Mutex::new(StartupUsageSample {
    gpu: None, ram: None,
});

/// Called by an independent telemetry owner only. Until it is wired, the
/// empty snapshot is correct. Dropping a sample on contention is harmless.
pub fn publish(sample: StartupUsageSample) {
    if let Ok(mut latest) = LATEST.try_lock() {
        *latest = sample;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Age {
    Live,
    Last,
    Unavailable,
}

fn age(observed_at: Instant, now: Instant) -> Age {
    match now.checked_duration_since(observed_at) {
        Some(elapsed) if elapsed <= Duration::from_secs(2) => Age::Live,
        Some(elapsed) if elapsed <= Duration::from_secs(5) => Age::Last,
        _ => Age::Unavailable,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Field<T> {
    Live(T),
    Last(T),
    Unavailable,
}

impl<T> Field<T> {
    pub(super) fn age(&self) -> Age {
        match self {
            Self::Live(_) => Age::Live,
            Self::Last(_) => Age::Last,
            Self::Unavailable => Age::Unavailable,
        }
    }
    pub(super) fn data(self) -> Option<T> {
        match self {
            Self::Live(value) | Self::Last(value) => Some(value),
            Self::Unavailable => None,
        }
    }
}

fn field<T>(reading: T, observed_at: Instant, now: Instant) -> Field<T> {
    match age(observed_at, now) {
        Age::Live => Field::Live(reading),
        Age::Last => Field::Last(reading),
        Age::Unavailable => Field::Unavailable,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct View {
    pub(super) cpu: Field<CorePage>,
    pub(super) topology_core_count: Field<u8>, // Genuine physical count with no utilization.
    pub(super) system_cpu: Field<u16>,
    pub(super) gpu: Field<u16>,
    pub(super) ram: Field<(u64, u64)>, // actual used and total bytes
}

impl View {
    pub(crate) fn same_freshness(&self, other: &Self) -> bool {
        (self.cpu.age(), self.topology_core_count.age(), self.system_cpu.age(), self.gpu.age(), self.ram.age())
            == (other.cpu.age(), other.topology_core_count.age(), other.system_cpu.age(), other.gpu.age(), other.ram.age())
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    pub(crate) fn with_core_topology(mut self, sample: Option<(u8, Instant)>, now: Instant) -> Self {
        if let Some((count, at)) = sample.filter(|(n, _)| (1..=64).contains(n)) {
            self.topology_core_count = field(count, at, now);
        }
        self
    }

    pub(crate) fn with_system(mut self, system: Option<super::system_usage::Observation>, now: Instant) -> Self {
        if let Some(system) = system {
            self.system_cpu = system.cpu.map_or(Field::Unavailable, |cpu| field(cpu, system.at, now));
            if let Some(ram) = system.ram {
                let local = field(ram, system.at, now);
                if local.age() == Age::Live || (local.age() == Age::Last && self.ram.age() == Age::Unavailable) {
                    self.ram = local;
                }
            }
        }
        self
    }
}

/// Use only on the existing progress worker. The painter receives the resulting
/// frozen view, so it performs no data acquisition, lock, timer, or topology query.
pub(crate) fn current_view(now: Instant, core: Option<(CorePage, Instant)>) -> View {
    let sample = LATEST.try_lock().ok().map(|sample| *sample).unwrap_or_default();
    let cpu = core.map_or(Field::Unavailable, |(page, at)| field(page, at, now));
    let gpu = sample.gpu.filter(|gpu| gpu.selected_luid != 0 && gpu.measured_luid == gpu.selected_luid && gpu.busiest_engine_permille <= 1_000)
        .map_or(Field::Unavailable, |gpu| field(gpu.busiest_engine_permille, gpu.observed_at, now));
    let ram = sample.ram.filter(|ram| ram.total_bytes > 0 && ram.available_bytes <= ram.total_bytes)
        .map_or(Field::Unavailable, |ram| field((ram.total_bytes - ram.available_bytes, ram.total_bytes), ram.observed_at, now));
    View { cpu, topology_core_count: Field::Unavailable, system_cpu: Field::Unavailable, gpu, ram }
}
