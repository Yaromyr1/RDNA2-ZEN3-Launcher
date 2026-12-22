// Private DRED probe. Handles are opaque keys, never dereferenced or retained as COM objects.
use super::*;
use std::collections::VecDeque;
const LIMIT: usize = 2048;

#[derive(Clone, Copy)]
pub(super) struct Row {
    raw: usize,
    graphics: Option<usize>,
    queue: usize,
    submission: u64,
    slot: usize,
    fence: u64,
    accepted: bool,
}

static LOG: Mutex<VecDeque<Row>> = Mutex::new(VecDeque::new());

fn record(log: &mut VecDeque<Row>, row: Row) {
    if log.len() == LIMIT {
        log.pop_front();
    }
    log.push_back(row);
}

pub(super) fn before(
    submission: u64,
    queue: usize,
    fence: u64,
    lists: &[Option<ID3D12CommandList>],
) {
    if !dred_on() || lists.is_empty() {
        return;
    }
    let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    for (slot, list) in lists.iter().enumerate() {
        if let Some(list) = list {
            record(
                &mut log,
                Row {
                    raw: list.as_raw() as usize,
                    graphics: list.cast::<ID3D12GraphicsCommandList>().ok().map(|g| g.as_raw() as usize),
                    queue,
                    submission,
                    slot,
                    fence,
                    accepted: false,
                },
            );
        }
    }
}

fn mark(log: &mut VecDeque<Row>, queue: usize, fence: u64) {
    for row in log
        .iter_mut()
        .rev()
        .take_while(|r| r.queue == queue && r.fence == fence)
    {
        row.accepted = true;
    }
}

// Called while the submission lock still serializes groups. Signal returned successfully.
// Nothing here implies fence completion or GPU execution.
pub(super) fn accepted(queue: usize, fence: u64) {
    if dred_on() {
        mark(
            &mut LOG.lock().unwrap_or_else(|e| e.into_inner()),
            queue,
            fence,
        );
    }
}

pub(super) fn snapshot() -> Option<Vec<Row>> {
    Some(LOG.try_lock().ok()?.iter().copied().collect())
}

pub(super) fn progress(done: Option<u32>, count: u32) -> String {
    match done {
        None => format!("?/{count}"),
        Some(n) if n > count => format!("invalid({n}/{count})"),
        Some(n) => format!("{n}/{count}"),
    }
}

pub(super) fn candidate(rows: Option<&[Row]>, queue: Option<usize>, raw: Option<usize>) -> String {
    let q = match queue {
        Some(0) => "G",
        Some(1) => "C",
        Some(2) => return "copy".into(),
        _ => return "unknown-queue".into(),
    };
    let Some(rows) = rows else {
        return format!("{q}:busy");
    };
    let Some(raw) = raw else {
        return format!("{q}:null");
    };
    let mut hits = rows
        .iter()
        .rev()
        .filter(|r| Some(r.queue) == queue && (r.raw == raw || r.graphics == Some(raw)));
    let Some(r) = hits.next() else {
        return format!("{q}:unmatched");
    };
    if hits.next().is_some() {
        return format!("{q}:reused");
    }
    let state = if r.accepted { "sent" } else { "pending" };
    format!("{q}:s{}:f{}:i{}:{state}", r.submission, r.fence, r.slot)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(raw: usize, queue: usize, fence: u64) -> Row {
        Row {
            raw,
            graphics: None,
            queue,
            fence,
            slot: 3,
            submission: 8994,
            accepted: false,
        }
    }

    #[test]
    fn progress_distinguishes_missing_zero_partial_and_bad() {
        assert_eq!(progress(None, 27), "?/27");
        assert_eq!(progress(Some(0), 27), "0/27");
        assert_eq!(progress(Some(266), 718), "266/718");
        assert_eq!(progress(Some(4), 2), "invalid(4/2)");
    }

    #[test]
    fn interleaved_queues_and_failed_signal() {
        let mut log = VecDeque::new();
        record(&mut log, row(7, 0, 25));
        record(&mut log, row(7, 1, 25));
        record(&mut log, row(9, 1, 25));
        mark(&mut log, 1, 25);
        let rows = Some(&*log.make_contiguous());
        assert_eq!(candidate(rows, Some(0), Some(7)), "G:s8994:f25:i3:pending");
        assert_eq!(candidate(rows, Some(1), Some(7)), "C:s8994:f25:i3:sent");
        assert_eq!(candidate(rows, Some(1), Some(9)), "C:s8994:f25:i3:sent");
        assert_eq!(candidate(rows, Some(0), Some(9)), "G:unmatched");
        assert_eq!(candidate(rows, Some(2), Some(7)), "copy");
        assert_eq!(candidate(rows, None, Some(7)), "unknown-queue");
        assert_eq!(candidate(None, Some(0), Some(7)), "G:busy");
        assert_eq!(candidate(rows, Some(0), None), "G:null");
    }

    #[test]
    fn reuse_and_eviction() {
        let mut log = VecDeque::new();
        for i in 1..=LIMIT {
            record(&mut log, row(i, 0, i as u64));
        }
        record(&mut log, row(9, 0, 5000));
        assert_eq!(log.len(), LIMIT);
        let rows = Some(&*log.make_contiguous());
        assert_eq!(candidate(rows, Some(0), Some(9)), "G:reused");
        assert_eq!(candidate(rows, Some(0), Some(1)), "G:unmatched");
    }
}

static OBSERVED: [std::sync::atomic::AtomicU64; 2] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 2];

fn observe(samples: &[std::sync::atomic::AtomicU64; 2], values: [u64; 2]) {
    for (slot, value) in samples.iter().zip(values) {
        if value != u64::MAX {
            slot.fetch_max(value, Ordering::Relaxed);
        }
    }
}

pub(super) fn sample(values: [u64; 2]) {
    observe(&OBSERVED, values);
}

// Report only what was observed. A stale sample cannot prove a group was outstanding.
fn describe(rows: &[Row], seen: [u64; 2]) -> String {
    use std::fmt::Write;
    let mut out = format!("relay fence high water {seen:?}, newest recorded groups first, completion unknown beyond samples");
    let mut tail = rows;
    for _ in 0..32 {
        let Some(r) = tail.last() else { break };
        let n = tail.iter().rev().take_while(|v| (v.queue, v.fence, v.submission) ==
            (r.queue, r.fence, r.submission)).count();
        let (rest, group) = tail.split_at(tail.len() - n);
        let mut ids = std::collections::HashSet::new();
        let repeats = group.iter().filter(|v| !ids.insert(v.raw)).count();
        let state = if !r.accepted { "signal-unconfirmed" }
            else if r.fence <= seen[r.queue] { "observed" } else { "unknown" };
        let _ = write!(out, "; s{} q{} f{} rows={} repeats={} {}",
            r.submission, r.queue, r.fence, n, repeats, state);
        tail = rest;
    }
    out
}

static PRESENT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static DRAIN: Mutex<(usize, [u64; 16])> = Mutex::new((0, [0; 16]));

pub(super) fn present_copy(number: u64) {
    PRESENT.store(number, Ordering::Relaxed);
}

fn capture(numbers: impl Iterator<Item = u64>) -> (usize, [u64; 16]) {
    let mut batch = (0, [0; 16]);
    for number in numbers {
        if let Some(slot) = batch.1.get_mut(batch.0) {
            *slot = number;
        }
        batch.0 += 1;
    }
    batch
}

pub(super) fn drained(numbers: impl Iterator<Item = u64>) {
    let batch = capture(numbers);
    if batch.0 > 0 {
        *DRAIN.lock().unwrap_or_else(|e| e.into_inner()) = batch;
    }
}

pub(super) fn recent_groups() -> String {
    let copy = PRESENT.load(Ordering::Relaxed);
    let batch = DRAIN.try_lock().ok().map(|b| *b);
    let groups = snapshot().map(|rows| describe(&rows, OBSERVED.each_ref().map(|v| v.load(Ordering::Relaxed))))
        .unwrap_or_else(|| "submission history busy".into());
    format!("last execute_own started={copy}, last nonempty relay drain (count, first 16 padded)={batch:?}, independent samples; {groups}")
}

#[cfg(test)]
mod runtime99 {
    use super::*;
    fn item(id: usize, f: u64) -> Row {
        Row { raw: id, graphics: Some(id + 100), queue: 0, submission: 8900 + f,
            slot: 0, fence: f, accepted: true }
    }

    #[test]
    fn alias_and_reuse() {
        let a = item(1, 1);
        assert_eq!(candidate(Some(&[a]), Some(0), Some(101)), "G:s8901:f1:i0:sent");
        assert_eq!(candidate(Some(&[a, item(101, 2)]), Some(0), Some(101)), "G:reused");
    }

    #[test]
    fn removal_does_not_advance_evidence() {
        let s = [const { std::sync::atomic::AtomicU64::new(0) }; 2];
        observe(&s, [91, 7]);
        observe(&s, [u64::MAX, 6]);
        assert_eq!(s.map(|v| v.into_inner()), [91, 7]);
    }

    #[test]
    fn bounded_drain_preserves_count_and_order() {
        let (n, ids) = capture(8993..=8996);
        assert_eq!(n, 4);
        assert_eq!(&ids[..n], &[8993, 8994, 8995, 8996]);
        assert_eq!(capture(1..=22), (22, std::array::from_fn(|i| i as u64 + 1)));
    }

    #[test]
    fn earlier_group_survives_landing_and_pending_signal() {
        let mut rows: Vec<_> = (92..=96).map(|f| item(1, f)).collect();
        rows.push(item(1, 96));
        rows.push(Row { accepted: false, queue: 1, ..item(2, 97) });
        let text = describe(&rows, [92, 98]);
        assert!(text.contains("s8992 q0 f92 rows=1 repeats=0 observed"));
        assert!(text.contains("s8996 q0 f96 rows=2 repeats=1 unknown"));
        assert!(text.contains("s8997 q1 f97 rows=1 repeats=0 signal-unconfirmed"));
    }
}
