use super::*;
use std::{collections::VecDeque, sync::Arc};

// A reset can fail after the relay detached a flight. Keep only CPU metadata,
// never a COM reference, allocator, or reference to a flight. A DRED pointer
// is an opaque key: it may be reused and cannot establish a generation.
const LIMIT: usize = 512;
const BUDGET: usize = 16 * 1024 * 1024;

struct Entry {
    raw: usize,
    submission: u64,
    queue: usize,
    ordinal: usize,
    notes: Arc<Vec<Note>>,
    bytes: usize,
}

struct Recent {
    entries: VecDeque<Entry>,
    bytes: usize,
}

static RECENT: Mutex<Recent> = Mutex::new(Recent {
    entries: VecDeque::new(),
    bytes: 0,
});

impl Recent {
    fn remember(&mut self, entry: Entry) {
        // Invalidate even if the replacement has zero or too many notes.
        if let Some(i) = self.entries.iter().position(|e| e.raw == entry.raw) {
            self.bytes -= self.entries.remove(i).unwrap().bytes;
        }
        if entry.notes.is_empty() || entry.bytes > BUDGET {
            return;
        }
        while self.entries.len() >= LIMIT || self.bytes + entry.bytes > BUDGET {
            self.bytes -= self.entries.pop_front().unwrap().bytes;
        }
        self.bytes += entry.bytes;
        self.entries.push_back(entry);
    }

    fn candidate(&self, raw: usize) -> Option<(String, Arc<Vec<Note>>)> {
        let e = self.entries.iter().rev().find(|e| e.raw == raw)?;
        Some((
            format!(
                "GP74 candidate submission {} queue {} run {} (pointer match only)",
                e.submission, e.queue, e.ordinal
            ),
            e.notes.clone(),
        ))
    }
}

pub(super) fn remember(raw: usize, submission: u64, queue: usize, ordinal: usize, list: &HostList) {
    let notes = list.notes.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let bytes =
        notes.capacity() * size_of::<Note>() + notes.iter().map(|n| n.0.capacity()).sum::<usize>();
    RECENT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remember(Entry {
            raw,
            submission,
            queue,
            ordinal,
            notes,
            bytes,
        });
}

pub(super) fn stopped(
    raw: Option<usize>,
    run: Option<&HostList>,
    history: &[D3D12_AUTO_BREADCRUMB_OP],
    done: usize,
    fault_va: Option<u64>,
) -> String {
    let source = match run {
        Some(r) => r
            .notes
            .try_lock()
            .ok()
            .map(|n| ("supplied list".to_owned(), n.clone())),
        None => raw.and_then(|key| RECENT.try_lock().ok()?.candidate(key)),
    };
    describe(source, history, done, fault_va)
}

fn describe(
    source: Option<(String, Arc<Vec<Note>>)>,
    history: &[D3D12_AUTO_BREADCRUMB_OP],
    done: usize,
    fault_va: Option<u64>,
) -> String {
    let mut markers = Vec::new();
    let mut text = String::new();
    if let Some((label, notes)) = source {
        let positions = history
            .iter()
            .enumerate()
            .filter(|(_, op)| **op == D3D12_AUTO_BREADCRUMB_OP_SETMARKER);
        let count = positions.clone().count();
        if count != notes.len() {
            text.push_str(&format!(
                ", marker mismatch ({count} markers, {} notes)",
                notes.len()
            ));
        } else {
            text.push_str(&format!(", {label}"));
            for ((at, _), (note, range)) in positions.zip(notes.iter()) {
                let place = fault_va.zip(*range).map(|(va, r)| fault_in(va, r));
                markers.push((at as u32, format!("{note}{}", place.unwrap_or_default())));
            }
        }
    }
    text.push_str(&in_flight(history, &markers, done));
    text.push_str(&boundary_neighbors(history, &markers, done));
    text
}

// A DRED position is approximate. At a barrier, keep the program before
// the preceding barrier and the first program after the stopped barrier
// as context. Neither implies a dependency, execution or fault.
fn boundary_neighbors(h: &[D3D12_AUTO_BREADCRUMB_OP], markers: &[(u32, String)], done: usize) -> String {
    let barrier = |op: &D3D12_AUTO_BREADCRUMB_OP| {
        matches!(*op, D3D12_AUTO_BREADCRUMB_OP_RESOURCEBARRIER | D3D12_AUTO_BREADCRUMB_OP_BARRIER)
    };
    if !h.get(done).is_some_and(barrier) {
        return String::new();
    }
    let prior = h[..done].iter().rposition(barrier).and_then(|p| p.checked_sub(1));
    let following = (done + 1..h.len()).find(|&i| h[i] != D3D12_AUTO_BREADCRUMB_OP_SETMARKER);
    let mut info = String::new();
    for (label, index) in [("before prior barrier", prior), ("after stop", following)] {
        let Some(i) = index else { continue };
        let op = h[i];
        if op == D3D12_AUTO_BREADCRUMB_OP_SETMARKER || barrier(&op) {
            continue;
        }
        let name = i.checked_sub(1)
            .filter(|&m| h[m] == D3D12_AUTO_BREADCRUMB_OP_SETMARKER)
            .and_then(|m| markers.iter().find(|(at, _)| *at as usize == m))
            .map_or("no marker", |(_, s)| s.as_str());
        info.push_str(&format!("; context only {label} index {i} (op {}): {name}", op.0));
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recent() -> Recent {
        Recent {
            entries: VecDeque::new(),
            bytes: 0,
        }
    }

    fn entry(raw: usize) -> Entry {
        Entry {
            raw,
            submission: 123,
            queue: 0,
            ordinal: 4,
            notes: Arc::new(vec![("synthetic indirect".into(), None)]),
            bytes: 100,
        }
    }

    #[test]
    fn partial_pc7307_reconstructed_neighborhood() {
        // Only the local op sequence and lengths are known. Neither the name
        // nor the submission here comes from the original crash.
        let mut h = vec![D3D12_AUTO_BREADCRUMB_OP_DISPATCH; 718];
        h[263] = D3D12_AUTO_BREADCRUMB_OP_BARRIER;
        h[264] = D3D12_AUTO_BREADCRUMB_OP_SETMARKER;
        h[265] = D3D12_AUTO_BREADCRUMB_OP_EXECUTEINDIRECT;
        h[266] = D3D12_AUTO_BREADCRUMB_OP_BARRIER;
        h[267] = D3D12_AUTO_BREADCRUMB_OP_SETMARKER;
        h[268] = D3D12_AUTO_BREADCRUMB_OP_EXECUTEINDIRECT;
        let mut e = entry(42);
        Arc::make_mut(&mut e.notes).push(("future".into(), None));
        let mut r = recent();
        r.remember(e);
        let report = describe(r.candidate(42), &h, 266, None);
        assert!(report.contains("candidate submission 123 queue 0 run 4"));
        assert!(report.contains("commands 264..267"));
        assert!(report.contains("command 265 (op 5): synthetic indirect"));
        assert!(report.contains("command 266 (op 45): no marker"));
        assert!(report.contains("context only before prior barrier index 262 (op 6): no marker"));
        assert!(report.contains("context only after stop index 268 (op 5): future"));
        assert!(!report.contains("command 262") && !report.contains("command 268"));
        assert!(describe(r.candidate(43), &h, 266, None).contains("command 265 (op 5): no marker"));
        r.remember(entry(42));
        let bad = describe(r.candidate(42), &h, 266, None);
        assert!(bad.contains("marker mismatch") && !bad.contains("synthetic"));
    }

    #[test]
    fn invalidates_reused_keys_even_if_replacement_is_unusable() {
        let mut r = recent();
        r.remember(entry(7));
        let mut e = entry(7);
        e.submission = 456;
        r.remember(e);
        assert!(r.candidate(7).unwrap().0.contains("456"));
        assert_eq!(r.bytes, 100);
        r.remember(Entry {
            notes: Arc::default(),
            ..entry(7)
        });
        assert!(r.candidate(7).is_none());
        r.remember(entry(7));
        r.remember(Entry {
            bytes: BUDGET + 1,
            ..entry(7)
        });
        assert!(r.candidate(7).is_none());
        assert_eq!(r.bytes, 0);
    }

    #[test]
    fn evicts_by_count_and_bytes() {
        let mut r = recent();
        for i in 0..=LIMIT {
            r.remember(entry(i));
        }
        assert!(r.candidate(0).is_none());
        assert!(r.candidate(1).is_some());
        r.remember(Entry {
            bytes: BUDGET,
            ..entry(1)
        });
        assert_eq!(r.entries.len(), 1);
        assert_eq!(r.bytes, BUDGET);
    }

    #[test]
    fn legacy_and_edge_barriers() {
        let b = D3D12_AUTO_BREADCRUMB_OP_RESOURCEBARRIER;
        let d = D3D12_AUTO_BREADCRUMB_OP_DISPATCH;
        assert!(in_flight(&[b, d, b], &[], 1).contains("commands 1..2"));
        assert!(in_flight(&[b, b], &[], 1).contains("commands 1..2"));
        assert!(in_flight(&[d, d], &[], 1).contains("commands 0..2"));
    }

    #[test]
    fn marker_survives_detach_without_a_live_run() {
        let (list, _log) = pix_test_support::mock_host_list();
        let history = [
            D3D12_AUTO_BREADCRUMB_OP_SETMARKER,
            D3D12_AUTO_BREADCRUMB_OP_EXECUTEINDIRECT,
        ];
        list.marker("mock program".into(), Some((0x100, 16)));
        let key = list.list.as_raw() as usize;
        remember(key, 321, 0, 2, &list);
        let direct = stopped(Some(key), Some(&list), &history, 1, Some(0x108));
        assert!(
            direct.contains("supplied list")
                && direct.contains("mock program (fault at source +0x8)")
        );
        list.marker("other generation".into(), None);
        drop(list);
        let detached = stopped(Some(key), None, &history, 1, None);
        assert!(detached.contains("candidate submission 321"));
        assert!(detached.contains("mock program") && !detached.contains("other generation"));
        let busy = RECENT.lock().unwrap();
        assert!(stopped(Some(key), None, &history, 1, None).contains("no marker"));
        drop(busy);
    }
}
