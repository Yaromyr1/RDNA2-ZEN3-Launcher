//! Scoped aggregate system CPU/RAM for the native startup progress worker.
//! No per-core or GPU inference, setup thread, runtime settings, or render calls.
use super::Stage;
use std::time::{Duration, Instant};

const PERIOD: Duration = Duration::from_secs(1);
const MAX_CPU_INTERVAL: Duration = Duration::from_millis(2500);

#[derive(Clone, Copy)]
struct CpuTimes {
    idle: u64,
    kernel: u64, // Windows includes idle in kernel time.
    user: u64,
    logical: u32,
}

fn cpu_permille(before: CpuTimes, now: CpuTimes) -> Option<u16> {
    if !(1..=64).contains(&now.logical) || before.logical != now.logical {
        return None;
    }
    let idle = now.idle.checked_sub(before.idle)?;
    let kernel = now.kernel.checked_sub(before.kernel)?;
    let user = now.user.checked_sub(before.user)?;
    if idle > kernel {
        return None;
    }
    let total = u128::from(kernel) + u128::from(user);
    if total == 0 {
        return None;
    }
    let busy = total - u128::from(idle);
    u16::try_from((busy * 1_000 + total / 2) / total).ok()
}

fn physical_ram(total: u64, available: u64) -> Option<(u64, u64)> {
    let used = total.checked_sub(available)?;
    (total != 0).then_some((used, total))
}

#[cfg(windows)]
fn system_cpu_times() -> Option<CpuTimes> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{
        GetActiveProcessorCount, GetActiveProcessorGroupCount, GetSystemTimes,
    };
    // SAFETY: no raw arguments; group zero is checked before querying it.
    // GetSystemTimes is not whole host across multiple processor groups.
    if unsafe { GetActiveProcessorGroupCount() } != 1 {
        return None;
    }
    let logical = unsafe { GetActiveProcessorCount(0) };
    if !(1..=64).contains(&logical) {
        return None;
    }
    let mut idle = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let mut kernel = idle;
    let mut user = idle;
    // SAFETY: the three distinct writable FILETIME values are valid for this call.
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return None;
    }
    if unsafe { GetActiveProcessorGroupCount() } != 1 || unsafe { GetActiveProcessorCount(0) } != logical {
        return None;
    }
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    Some(CpuTimes { idle: ticks(idle), kernel: ticks(kernel), user: ticks(user), logical })
}

#[cfg(windows)]
fn system_physical_ram() -> Option<(u64, u64)> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: the initialized length and writable C structure are valid for this call.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return None;
    }
    physical_ram(m.ullTotalPhys, m.ullAvailPhys)
}

fn native_sample() -> (Option<CpuTimes>, Option<(u64, u64)>) {
    #[cfg(windows)]
    if !crate::host::on_wine() {
        return (system_cpu_times(), system_physical_ram());
    }
    (None, None)
}

#[derive(Clone, Copy)]
pub(crate) struct Observation {
    pub(super) at: Instant,
    pub(super) cpu: Option<u16>,
    pub(super) ram: Option<(u64, u64)>,
}

#[derive(Default)]
pub(crate) struct Sampler {
    stage: Option<Stage>,
    last: Option<Instant>,
    prior: Option<(Instant, CpuTimes)>,
    observation: Option<Observation>,
}

impl Sampler {
    pub(crate) fn stop(&mut self) {
        *self = Self::default();
    }

    /// Called exclusively by the existing 250ms progress worker, and only
    /// while Menu hold or the supported render-phase wait is actually observed.
    pub(crate) fn tick(&mut self, stage: Stage, now: Instant) -> Option<Observation> {
        self.tick_with(stage, now, native_sample)
    }

    fn tick_with(
        &mut self, stage: Stage, now: Instant,
        read_native: impl FnOnce() -> (Option<CpuTimes>, Option<(u64, u64)>),
    ) -> Option<Observation> {
        if self.stage != Some(stage) {
            self.stop();
            self.stage = Some(stage);
        }
        if let Some(last) = self.last {
            let Some(dt) = now.checked_duration_since(last) else {
                self.stop();
                return None;
            };
            if dt < PERIOD {
                return self.observation;
            }
        }
        self.last = Some(now);
        let (current, ram) = read_native();
        let cpu = self.prior.zip(current).and_then(|((prior_at, prior), current)| {
            let dt = now.checked_duration_since(prior_at)?;
            (dt >= PERIOD && dt <= MAX_CPU_INTERVAL).then_some(())?;
            cpu_permille(prior, current)
        });
        // Bad/unsupported CPU observations never leak a previous valid percent.
        self.prior = current.map(|counters| (now, counters));
        self.observation = Some(Observation { at: now, cpu, ram });
        self.observation
    }
}
