//! Qualification-only Windows x64 producer. The skip-file watcher is the sole owner.
#![cfg(all(windows, target_arch = "x86_64"))]

use std::{
    mem::{offset_of, size_of},
    ptr,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    System::{
        Performance::{
            PDH_COUNTER_INFO_W, PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE,
            PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PERF_COUNTER_RATE,
            PERF_DELTA_COUNTER, PERF_DISPLAY_PERCENT, PERF_INVERSE_COUNTER, PERF_SIZE_LARGE,
            PERF_TIMER_100NS, PERF_TYPE_COUNTER, PdhAddEnglishCounterW, PdhCloseQuery,
            PdhCollectQueryDataWithTime, PdhGetCounterInfoW, PdhGetFormattedCounterValue,
            PdhOpenQueryW,
        },
        SystemInformation::{ComputerNamePhysicalNetBIOS, GetComputerNameExW},
    },
};

use crate::startup_core_topology::{Buffer, MAX_LOGICAL, Topology, read_pod, topology};
const VISIBLE: usize = 32;
const MAX_COUNTER_INFO_BYTES: u32 = 4 * 1024;
const PERIOD: Duration = Duration::from_secs(1);
const MAX_INTERVAL: Duration = Duration::from_millis(2500);
const FRESH: Duration = Duration::from_secs(2);
const EXPIRE: Duration = Duration::from_secs(5);
const MIN_PDH_100NS: i64 = 5_000_000;
const MAX_PDH_100NS: i64 = 25_000_000;
const PDH_FMT_NOCAP100: u32 = 0x0000_8000; // Installed SDK pdh.h; missing from binding.
const PROCESSOR_TIME_TYPE: u32 = PERF_SIZE_LARGE | PERF_TYPE_COUNTER | PERF_COUNTER_RATE
    | PERF_TIMER_100NS | PERF_DELTA_COUNTER | PERF_INVERSE_COUNTER | PERF_DISPLAY_PERCENT;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct CoreTile {
    pub(crate) busy_permille: Option<u16>,
    pub(crate) valid_siblings: u8,
    pub(crate) total_siblings: u8,
    pub(crate) efficiency_class: u8, // Label metadata only.
}
const EMPTY_TILE: CoreTile = CoreTile {
    busy_permille: None, valid_siblings: 0, total_siblings: 0, efficiency_class: 0,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Snapshot {
    pub(crate) observed_at: Instant,
    pub(crate) topology_epoch: u64,
    pub(crate) physical_total: u16,
    pub(crate) visible_len: u8,
    pub(crate) tiles: [CoreTile; VISIBLE],
    pub(crate) complete_average_permille: Option<u16>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Publication {
    Unavailable,
    Seeded(Snapshot), // Validated topology, no percentages.
    Measured(Snapshot),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum View {
    Unavailable,
    Seeded(Snapshot),
    Valid(Snapshot),
    Stale(Snapshot),
}

pub(super) fn view(publication: Publication, now: Instant) -> View {
    match publication {
        Publication::Unavailable => View::Unavailable,
        Publication::Seeded(s) | Publication::Measured(s) => {
            let Some(age) = now.checked_duration_since(s.observed_at) else {
                return View::Unavailable;
            };
            match publication {
                Publication::Seeded(_) if age <= FRESH => View::Seeded(s),
                Publication::Measured(_) if age <= FRESH => View::Valid(s),
                Publication::Measured(_) if age <= EXPIRE => View::Stale(s),
                _ => View::Unavailable,
            }
        }
    }
}

/// Never dereference a provider-returned pointer: compare only owned buffer bytes in bounds.
fn has_exact_instance(bytes: &[u8], instance: *const u16, ordinal: u8) -> bool {
    if instance.is_null() || ordinal > 63 { return false; }
    let Some(start) = (instance as usize).checked_sub(bytes.as_ptr() as usize) else { return false; };
    if start < offset_of!(PDH_COUNTER_INFO_W, DataBuffer) || start % 2 != 0 { return false; }
    let digits = if ordinal >= 10 { [b'0' + ordinal / 10, b'0' + ordinal % 10] }
        else { [b'0' + ordinal, 0] };
    let mut expected = [0u8; 6];
    expected[0] = digits[0];
    expected[2] = digits[1];
    let len = if ordinal >= 10 { 6 } else { 4 }; // Exact UTF-16LE name plus NUL.
    start.checked_add(len).and_then(|end| bytes.get(start..end)) == Some(&expected[..len])
}

/// A physical local NetBIOS identity, never printed or used as a query path.
struct PhysicalName {
    ascii: [u8; 15], // MAX_COMPUTERNAME_LENGTH (SDK).
    len: usize,
}

fn physical_netbios() -> Option<PhysicalName> {
    let mut wide = [0u16; 16];
    let mut words = wide.len() as u32;
    // SAFETY: fixed writable wide-character buffer, length in UTF-16 code units.
    if unsafe { GetComputerNameExW(ComputerNamePhysicalNetBIOS, wide.as_mut_ptr(), &mut words) } == 0 {
        return None;
    }
    let len = words as usize; // Success length excludes the NUL.
    if !(1..=15).contains(&len) || wide[len] != 0 { return None; }
    let mut ascii = [0u8; 15];
    for (out, &value) in ascii.iter_mut().zip(&wide[..len]) {
        let ch = u8::try_from(value).ok()?;
        if !(ch.is_ascii_alphanumeric() || ch == b'-') { return None; }
        *out = ch;
    }
    Some(PhysicalName { ascii, len })
}

/// The exact local-only path was supplied to PdhAddEnglishCounterW.
/// Accept the optional canonical two-backslash physical NetBIOS metadata echo only.
fn local_machine_echo(bytes: &[u8], machine: *const u16, local: Option<&PhysicalName>) -> bool {
    if machine.is_null() { return true; } // Existing unqualified local echo.
    let Some(local) = local else { return false; };
    let Some(start) = (machine as usize).checked_sub(bytes.as_ptr() as usize) else { return false; };
    if start < offset_of!(PDH_COUNTER_INFO_W, DataBuffer) || start % 2 != 0 { return false; }
    let Some(end) = start.checked_add(4 + 2 * local.len + 2) else { return false; };
    let Some(field) = bytes.get(start..end) else { return false; };
    if !field.starts_with(&[b'\\', 0, b'\\', 0]) || !field.ends_with(&[0,0]) { return false; }
    field[4..field.len()-2].chunks_exact(2).zip(&local.ascii[..local.len])
        .all(|(pair, expected)| pair[1] == 0 && pair[0].eq_ignore_ascii_case(expected))
}

fn binding_verified(handle: PDH_HCOUNTER, ordinal: u8, local: Option<&PhysicalName>) -> Option<()> {
    let mut need = 0u32;
    // SAFETY: live exclusively owned counter handle; documented null size-query buffer.
    if unsafe { PdhGetCounterInfoW(handle, false, &mut need, ptr::null_mut()) } != PDH_MORE_DATA {
        return None;
    }
    let mut b = Buffer::bounded(need, MAX_COUNTER_INFO_BYTES)?;
    let mut actual = need;
    // SAFETY: aligned, writable buffer and live local handle.
    if unsafe { PdhGetCounterInfoW(handle, false, &mut actual, b.as_mut_ptr().cast()) } != 0 {
        return None;
    }
    b.commit(actual, need)?;
    // SAFETY: SDK POD header. Provider-returned pointers are not dereferenced.
    let info: PDH_COUNTER_INFO_W = unsafe { read_pod(b.bytes(), 0)? };
    if info.dwType != PROCESSOR_TIME_TYPE || info.dwUserData != usize::from(ordinal) + 1
        || info.dwLength < size_of::<PDH_COUNTER_INFO_W>() as u32 || info.dwLength > actual
        || info.lScale != 0
    {
        return None;
    }
    // SAFETY: this real-time counter uses the documented CounterPath member.
    let path = unsafe { info.Anonymous.CounterPath };
    let bounded = b.bytes().get(..info.dwLength as usize)?;
    (local_machine_echo(bounded, path.szMachineName, local) && path.szParentInstance.is_null()
        && path.dwInstanceIndex == 0 && has_exact_instance(bounded, path.szInstanceName, ordinal))
        .then_some(())
}

struct Query {
    handle: PDH_HQUERY,
    counters: [PDH_HCOUNTER; MAX_LOGICAL],
}
impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: unique owner of valid query; close also closes its counters.
        let _ = unsafe { PdhCloseQuery(self.handle) };
    }
}
impl Query {
    fn open_single_group(logical: u8) -> Option<Self> {
        if !(1..=64).contains(&logical) { return None; }
        let mut handle = ptr::null_mut();
        // SAFETY: null source requests real-time, with writable query out-param.
        if unsafe { PdhOpenQueryW(ptr::null(), 0, &mut handle) } != 0 || handle.is_null() {
            return None;
        }
        let mut q = Self { handle, counters: [ptr::null_mut(); MAX_LOGICAL] };
        let local = physical_netbios();
        for ordinal in 0..logical {
            let name = format!(r"\Processor({ordinal})\% Processor Time");
            let path: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let mut counter = ptr::null_mut();
            // SAFETY: live local query, exact NUL-terminated path, writable counter out-param.
            if unsafe { PdhAddEnglishCounterW(q.handle, path.as_ptr(), usize::from(ordinal) + 1, &mut counter) } != 0
                || counter.is_null() || q.counters[..usize::from(ordinal)].contains(&counter)
            {
                return None;
            }
            binding_verified(counter, ordinal, local.as_ref())?;
            q.counters[usize::from(ordinal)] = counter;
        }
        Some(q)
    }

    fn collect(&mut self) -> Option<i64> {
        let mut stamp = 0i64;
        // SAFETY: live local non-shared query and writable timestamp storage.
        let rc = unsafe { PdhCollectQueryDataWithTime(self.handle, &mut stamp) };
        (rc == 0 && stamp > 0).then_some(stamp)
    }

    fn permille(&self, ordinal: usize) -> Option<u16> {
        let handle = *self.counters.get(ordinal)?;
        if handle.is_null() { return None; }
        let mut value = PDH_FMT_COUNTERVALUE::default();
        let mut ty = 0;
        // SAFETY: verified exact-index counter owned by query; writable SDK out storage.
        let rc = unsafe {
            PdhGetFormattedCounterValue(handle, PDH_FMT_DOUBLE | PDH_FMT_NOCAP100, &mut ty, &mut value)
        };
        if rc != 0 || ty != PROCESSOR_TIME_TYPE
            || !matches!(value.CStatus, PDH_CSTATUS_NEW_DATA | PDH_CSTATUS_VALID_DATA)
        {
            return None;
        }
        // SAFETY: successful DOUBLE format and valid status select the DOUBLE member.
        let pct = unsafe { value.Anonymous.doubleValue };
        (pct.is_finite() && (0.0..=100.0).contains(&pct))
            .then(|| (pct * 10.0).round() as u16)
    }
}

fn reduce(t: &Topology, values: &[Option<u16>; MAX_LOGICAL], at: Instant, epoch: u64) -> Snapshot {
    let count = usize::from(t.count);
    let mut tiles = [EMPTY_TILE; VISIBLE];
    let mut complete = true;
    let mut overall = 0u32;
    for (i, core) in t.cores[..count].iter().enumerate() {
        let mut mask = core.mask;
        let (mut sum, mut valid) = (0u32, 0u8);
        while mask != 0 {
            let k = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            if let Some(v) = values[k].filter(|&v| v <= 1000) {
                sum += u32::from(v);
                valid += 1;
            }
        }
        let total = core.mask.count_ones() as u8;
        let avg = (valid != 0).then(|| ((sum + u32::from(valid) / 2) / u32::from(valid)) as u16);
        if valid == total {
            overall += u32::from(avg.unwrap_or_default());
        } else {
            complete = false;
        }
        if let Some(tile) = tiles.get_mut(i) {
            *tile = CoreTile {
                busy_permille: avg, valid_siblings: valid, total_siblings: total,
                efficiency_class: core.efficiency_class,
            };
        }
    }
    Snapshot {
        observed_at: at, topology_epoch: epoch, physical_total: t.count.into(),
        visible_len: count.min(VISIBLE) as u8, tiles,
        complete_average_permille: (complete && count != 0)
            .then(|| ((overall + count as u32 / 2) / count as u32) as u16),
    }
}

struct Active {
    topology: Topology,
    query: Query,
    last: Option<(Instant, i64)>,
    runtime_logical_values: [Option<u16>; MAX_LOGICAL],
}

/// Instantiate, poll, stop and drop on the one pre-existing skip-file watcher.
#[derive(Default)]
pub(crate) struct Provider {
    active: Option<Active>,
    last_attempt: Option<Instant>,
    epoch: u64,
}

impl Provider {
    fn unavailable(&mut self) -> Option<Publication> {
        self.active = None; // Drops the old query on this worker.
        Some(Publication::Unavailable)
    }

    pub(crate) fn stop_off_render(&mut self) {
        self.active = None;
        // Preserve attempt time across stop/restart so transitions cannot exceed 1 Hz.
    }

    pub(crate) fn poll_off_render(&mut self, now: Instant) -> Option<Publication> {
        if let Some(previous) = self.last_attempt {
            let Some(gap) = now.checked_duration_since(previous) else {
                return self.unavailable();
            };
            if gap < PERIOD { return None; }
        }
        self.last_attempt = Some(now);
        let Some(t) = topology() else { return self.unavailable(); };
        if self.active.as_ref().is_none_or(|old| old.topology != t) {
            self.active = None;
            let Some(epoch) = self.epoch.checked_add(1) else { return self.unavailable(); };
            let Some(query) = Query::open_single_group(t.logical) else { return self.unavailable(); };
            self.epoch = epoch;
            self.active = Some(Active { topology: t.clone(), query, last: None,
                runtime_logical_values: [None; MAX_LOGICAL] });
        }
        let service = self.active.as_mut()?;
        let Some(stamp) = service.query.collect() else { return self.unavailable(); };
        let mut values = [None; MAX_LOGICAL];
        let seeded = service.last.is_none();
        if let Some((at, earlier)) = service.last {
            let interval = now.checked_duration_since(at);
            let raw_window = stamp.checked_sub(earlier);
            if interval.is_none_or(|d| d < PERIOD || d > MAX_INTERVAL)
                || raw_window.is_none_or(|d| !(MIN_PDH_100NS..=MAX_PDH_100NS).contains(&d))
            {
                return self.unavailable();
            }
            for (index, value) in values.iter_mut().take(usize::from(t.logical)).enumerate() {
                *value = service.query.permille(index);
            }
        }
        if topology().as_ref() != Some(&t) { return self.unavailable(); }
        service.last = Some((now, stamp));
        service.runtime_logical_values = values;
        let s = reduce(&t, &values, now, self.epoch);
        if seeded {
            Some(Publication::Seeded(s))
        } else if values.iter().any(Option::is_some) {
            Some(Publication::Measured(s))
        } else {
            Some(Publication::Unavailable)
        }
    }
}

#[path = "provider_bridge.rs"]
mod provider_bridge;
