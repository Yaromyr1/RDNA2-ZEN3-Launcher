//! Local Windows x64 physical core topology only. Never queries utilization.
use std::{mem::{offset_of, size_of}, ptr, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::{ERROR_INSUFFICIENT_BUFFER, GetLastError},
    System::{
        SystemInformation::{
            GROUP_AFFINITY, GROUP_RELATIONSHIP, GetLogicalProcessorInformationEx,
            PROCESSOR_GROUP_INFO, PROCESSOR_RELATIONSHIP, RelationGroup, RelationProcessorCore,
            SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
        },
        Threading::{
            GetActiveProcessorCount, GetActiveProcessorGroupCount, GetNumaHighestNodeNumber,
            GetNumaNodeProcessorMaskEx,
        },
    },
};
pub(crate) const MAX_LOGICAL: usize = 64;
const MAX_TOPOLOGY_BYTES: u32 = 64 * 1024;
const PAYLOAD: usize = offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Anonymous);
const LTP_PC_SMT: u8 = 1; // WinNT.h PROCESSOR_RELATIONSHIP::Flags.
const PERIOD: Duration = Duration::from_secs(2);
const MAX_AGE: Duration = Duration::from_secs(5);
const CALL_BUDGET: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Core {
    // Every bit denotes a logical PROCESSOR_NUMBER in independently verified group 0.
    pub(crate) mask: u64,
    pub(crate) efficiency_class: u8,
}
const EMPTY_CORE: Core = Core { mask: 0, efficiency_class: 0 };

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Topology {
    pub(crate) count: u8,
    pub(crate) logical: u8,
    pub(crate) cores: [Core; MAX_LOGICAL],
}

pub(crate) struct Buffer {
    words: Vec<u64>,
    written: usize,
}
impl Buffer {
    pub(crate) fn bounded(size: u32, cap: u32) -> Option<Self> {
        if size == 0 || size > cap { return None; }
        let n = (size as usize).div_ceil(size_of::<u64>());
        let mut words = Vec::new();
        words.try_reserve_exact(n).ok()?;
        words.resize(n, 0u64);
        Some(Self { words, written: 0 })
    }

    pub(crate) fn commit(&mut self, written: u32, supplied: u32) -> Option<()> {
        if written == 0 || written > supplied || written as usize > self.words.len() * size_of::<u64>() {
            return None;
        }
        self.written = written as usize;
        Some(())
    }

    #[cfg(feature = "qualify-loading-physical-cpu")]
    pub(crate) fn as_mut_ptr(&mut self) -> *mut u64 {
        self.words.as_mut_ptr()
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        // SAFETY: written bytes are inside initialized storage, viewed only as u8.
        unsafe { std::slice::from_raw_parts(self.words.as_ptr().cast(), self.written) }
    }
}

/// SAFETY: only SDK POD whose bit patterns permit read; pointer values must be validated independently.
pub(crate) unsafe fn read_pod<T: Copy>(bytes: &[u8], offset: usize) -> Option<T> {
    let data = bytes.get(offset .. offset.checked_add(size_of::<T>())?)?;
    // SAFETY: data spans exactly sizeof(T); no alignment of individual records assumed.
    Some(unsafe { ptr::read_unaligned(data.as_ptr().cast::<T>()) })
}

fn records(relationship: i32) -> Option<Buffer> {
    let mut need = 0u32;
    // SAFETY: documented size-query call (no output buffer).
    if unsafe { GetLogicalProcessorInformationEx(relationship, ptr::null_mut(), &mut need) } != 0
        || unsafe { GetLastError() } != ERROR_INSUFFICIENT_BUFFER
    {
        return None;
    }
    let mut b = Buffer::bounded(need, MAX_TOPOLOGY_BYTES)?;
    let mut actual = need;
    // SAFETY: aligned initialized allocation >= need bytes; local length out-param.
    if unsafe { GetLogicalProcessorInformationEx(relationship, b.words.as_mut_ptr().cast(), &mut actual) }
        == 0
    {
        return None;
    }
    b.commit(actual, need)?;
    Some(b)
}

fn header(bytes: &[u8], expected: i32) -> Option<&[u8]> {
    // SAFETY: SDK header fields are integers.
    let kind: i32 = unsafe {
        read_pod(bytes, offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Relationship))?
    };
    let size: u32 = unsafe {
        read_pod(bytes, offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Size))?
    };
    if kind != expected || (size as usize) < PAYLOAD { return None; }
    bytes.get(..size as usize)
}

fn group_zero_contiguous(n: u32) -> Option<u64> {
    let b = records(RelationGroup)?;
    let all = b.bytes();
    let row = header(all, RelationGroup)?;
    if row.len() != all.len() || !(1..=64).contains(&n) { return None; }
    // SAFETY: count and the single active group's primitive data validated by record length.
    let groups: u16 = unsafe {
        read_pod(row, PAYLOAD + offset_of!(GROUP_RELATIONSHIP, ActiveGroupCount))?
    };
    if groups != 1 { return None; }
    let info: PROCESSOR_GROUP_INFO = unsafe {
        read_pod(row, PAYLOAD + offset_of!(GROUP_RELATIONSHIP, GroupInfo))?
    };
    let contiguous = if n == 64 { u64::MAX } else { (1u64 << n) - 1 };
    (u32::from(info.ActiveProcessorCount) == n
        && info.MaximumProcessorCount >= info.ActiveProcessorCount
        && info.ActiveProcessorMask as u64 == contiguous).then_some(contiguous)
}

pub(crate) fn topology() -> Option<Topology> {
    // SAFETY: all metadata calls here have fixed checked inputs or typed local outputs.
    if unsafe { GetActiveProcessorGroupCount() } != 1 { return None; }
    let logical = unsafe { GetActiveProcessorCount(0) };
    let expected = group_zero_contiguous(logical)?;
    let mut high = u32::MAX;
    let mut numa = GROUP_AFFINITY::default();
    if unsafe { GetNumaHighestNodeNumber(&mut high) } == 0 || high != 0
        || unsafe { GetNumaNodeProcessorMaskEx(0, &mut numa) } == 0
        || numa.Group != 0 || numa.Mask as u64 != expected
    {
        return None;
    }

    let b = records(RelationProcessorCore)?;
    let (mut data, mut union, mut count) = (b.bytes(), 0u64, 0usize);
    let mut cores = [EMPTY_CORE; MAX_LOGICAL];
    while !data.is_empty() {
        let row = header(data, RelationProcessorCore)?;
        if count == MAX_LOGICAL { return None; }
        // SAFETY: each POD field is checked against its own variable record's span.
        let groups: u16 = unsafe {
            read_pod(row, PAYLOAD + offset_of!(PROCESSOR_RELATIONSHIP, GroupCount))?
        };
        if groups != 1 { return None; }
        let flags: u8 = unsafe {
            read_pod(row, PAYLOAD + offset_of!(PROCESSOR_RELATIONSHIP, Flags))?
        };
        let efficiency_class: u8 = unsafe {
            read_pod(row, PAYLOAD + offset_of!(PROCESSOR_RELATIONSHIP, EfficiencyClass))?
        };
        let affinity: GROUP_AFFINITY = unsafe {
            read_pod(row, PAYLOAD + offset_of!(PROCESSOR_RELATIONSHIP, GroupMask))?
        };
        let mask = affinity.Mask as u64;
        let wanted_flags = if mask.count_ones() > 1 { LTP_PC_SMT } else { 0 };
        if affinity.Group != 0 || mask == 0 || mask & !expected != 0 || mask & union != 0
            || flags != wanted_flags
        {
            return None;
        }
        cores[count] = Core { mask, efficiency_class };
        union |= mask;
        count += 1;
        data = data.get(row.len()..)?;
    }
    if !((1..=MAX_LOGICAL).contains(&count) && union == expected)
        || unsafe { GetActiveProcessorGroupCount() } != 1
        || unsafe { GetActiveProcessorCount(0) } != logical
    {
        return None;
    }
    cores[..count].sort_unstable_by_key(|c| c.mask.trailing_zeros());
    Some(Topology { count: u8::try_from(count).ok()?, logical: u8::try_from(logical).ok()?, cores })
}

/// The loading worker holds this only in its active phase. A count is not a CPU reading.
#[derive(Default)]
pub(crate) struct TopologyWorker {
    phase: Option<u64>,
    last_attempt: Option<Instant>,
    latest: Option<(u8, Instant)>,
    tripped: bool,
}

impl TopologyWorker {
    pub(crate) fn stop(&mut self) {
        self.phase = None;
        self.latest = None;
    }

    pub(crate) fn tick(&mut self, now: Instant, expected: Option<u64>, phase: impl Fn() -> Option<u64>) -> Option<(u8, Instant)> {
        self.tick_with(now, expected, phase, Instant::now, || topology().map(|top| top.count))
    }

    fn tick_with(
        &mut self, now: Instant, expected: Option<u64>, phase: impl Fn() -> Option<u64>,
        clock: impl Fn() -> Instant, read: impl FnOnce() -> Option<u8>,
    ) -> Option<(u8, Instant)> {
        if self.tripped || !expected.is_some_and(|e| e != 0) || phase() != expected {
            self.stop();
            return None;
        }
        if self.phase != expected {
            self.stop();
            self.phase = expected;
        }
        if let Some(last) = self.last_attempt {
            let Some(gap) = now.checked_duration_since(last) else {
                self.tripped = true;
                self.stop();
                return None;
            };
            if gap < PERIOD {
                if phase() != expected {
                    self.stop();
                    return None;
                }
                return self.latest.filter(|(_, at)| now.checked_duration_since(*at).is_some_and(|age| age <= MAX_AGE));
            }
        }
        self.last_attempt = Some(now);
        self.latest = None;
        let started = clock();
        let count = read().filter(|&count| (1..=MAX_LOGICAL as u8).contains(&count));
        // The local metadata call is synchronous. This cannot interrupt a first overrun.
        if !clock().checked_duration_since(started).is_some_and(|elapsed| elapsed < CALL_BUDGET) {
            self.tripped = true;
            self.stop();
            return None;
        }
        if phase() != expected {
            self.stop();
            return None;
        }
        self.latest = count.map(|n| (n, now));
        self.latest
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn authentic_count_keeps_phase_and_is_not_refreshed_by_cached_read() {
        let now = Instant::now();
        let mut w = TopologyWorker::default();
        let phase = Cell::new(Some(1));
        assert_eq!(w.tick_with(now, Some(1), || phase.get(), || now, || Some(8)), Some((8, now)));
        let early = now + Duration::from_millis(250);
        assert_eq!(w.tick_with(early, Some(1), || phase.get(), || early, || panic!("metadata rate cap")), Some((8, now)));
        phase.set(Some(2));
        assert_eq!(w.tick_with(early, Some(2), || phase.get(), || early, || panic!("phase does not bypass cap")), None);
        let later = now + PERIOD;
        assert_eq!(w.tick_with(later, Some(2), || phase.get(), || later, || Some(0)), None);
        w.stop();
        assert_eq!(w.tick_with(later, None, || None, || later, || panic!("outside startup")), None);
    }

    #[test]
    fn phase_change_during_read_and_overrun_never_publish() {
        let now = Instant::now();
        let mut w = TopologyWorker::default();
        let phase = Cell::new(Some(1));
        assert_eq!(w.tick_with(now, Some(1), || phase.get(), || now, || { phase.set(Some(2)); Some(8) }), None);
        let later = now + PERIOD;
        let clock = Cell::new(later);
        assert_eq!(w.tick_with(later, Some(2), || phase.get(), || clock.get(), || { clock.set(later + CALL_BUDGET); Some(8) }), None);
        let next = later + PERIOD;
        assert_eq!(w.tick_with(next, Some(2), || phase.get(), || next, || panic!("overrun breaker")), None);
    }
}
