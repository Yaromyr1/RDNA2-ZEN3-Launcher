use super::*;

#[derive(Default, Debug, PartialEq)]
pub(super) struct Risk {
    repeated: usize,
    duplicated_fills: usize,
    overlapping_fills: usize,
    first_pair: Option<(usize, usize)>,
    forces_settle: bool,
}

// Called only for a repeated order. Compare live references, never a
// recycled list number. Count a duplicated list's fill steps only once.
fn inspect(runs: &[&HostList], written: &[(usize, usize)]) -> Risk {
    let mut by_ptr = std::collections::HashMap::new();
    let mut risk = Risk::default();
    for (i, list) in runs.iter().enumerate() {
        let (first, duplicates) = by_ptr
            .entry(*list as *const HostList)
            .or_insert((i, 0usize));
        if *first == i {
            risk.forces_settle |= list
                .deferred()
                .copies
                .iter()
                .any(|s| matches!(s, Step::Run(_)));
            continue;
        }
        risk.repeated += 1;
        *duplicates += 1;
        if *duplicates != 1 {
            continue;
        }
        for step in &list.deferred().copies {
            if let Step::Fill(_, src, len, _) = *step {
                risk.duplicated_fills += 1;
                if touches(written, src, src.saturating_add(len)) {
                    risk.overlapping_fills += 1;
                    risk.first_pair.get_or_insert((*first, i));
                }
            }
        }
    }
    risk
}

pub(super) fn report(runs: &[&HostList], detached: usize) -> Risk {
    use std::sync::atomic::AtomicU64;
    static REPEATS: AtomicU64 = AtomicU64::new(0);
    static HAZARDS: AtomicU64 = AtomicU64::new(0);
    let written = { line().written.clone() };
    let risk = inspect(runs, &written);
    let seen = REPEATS.fetch_add(1, Ordering::Relaxed) + 1;
    let hazard = !risk.forces_settle && risk.overlapping_fills != 0;
    let total = if hazard {
        HAZARDS.fetch_add(1, Ordering::Relaxed) + 1
    } else {
        HAZARDS.load(Ordering::Relaxed)
    };
    if seen.is_power_of_two() || (hazard && (total <= 8 || total.is_power_of_two())) {
        tracing::warn!(
            seen,
            total,
            hazard,
            detached,
            order_len = runs.len(),
            ?risk,
            "Runtime98 repeated order before dependency check"
        );
    }
    risk
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_identity_and_live_overlap_required() {
        let (a, _a) = pix_test_support::mock_host_list();
        let (b, _b) = pix_test_support::mock_host_list();
        for l in [&a, &b] {
            l.deferred()
                .copies
                .push(Step::Fill(0x5000, 0x1000, 32, StepFrom::FillTable));
        }
        let writes = [(0x101f, 0x1040)];
        assert_eq!(inspect(&[&a, &b], &writes), Risk::default());
        let runs = [&a, &b, &a, &a];
        assert_eq!(
            inspect(&runs, &writes),
            Risk {
                repeated: 2,
                duplicated_fills: 1,
                overlapping_fills: 1,
                first_pair: Some((0, 2)),
                forces_settle: false
            }
        );
        assert_eq!(inspect(&runs, &[(0x1020, 0x1040)]).overlapping_fills, 0);
        assert_eq!(inspect(&runs, &[]).overlapping_fills, 0);
        b.deferred().copies.push(Step::Run(Box::new(|| {})));
        assert!(inspect(&runs, &writes).forces_settle);
    }
}
