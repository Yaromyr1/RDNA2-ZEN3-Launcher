//! Index the half-open address ranges watched by descriptor heap slots.
//! A change touches only ranges that begin before it ends and extend past
//! its start. Grouping by an upper bound on length gives a lower bound on
//! the starting address even when one large buffer spans many others.

use std::collections::BTreeSet;

const WIDTH: [u64; 9] = [
    1 << 12,
    1 << 16,
    1 << 20,
    1 << 24,
    1 << 28,
    1 << 32,
    1 << 36,
    1 << 40,
    u64::MAX,
];

#[derive(Default)]
pub(super) struct Watches {
    // Sorted by start, then end. Different slots may watch the same bytes.
    groups: [BTreeSet<(u64, u64, u32)>; WIDTH.len()],
}

impl Watches {
    fn group(&mut self, (a, b): (u64, u64)) -> &mut BTreeSet<(u64, u64, u32)> {
        debug_assert!(a <= b);
        &mut self.groups[WIDTH.partition_point(|&limit| limit < b.saturating_sub(a))]
    }

    pub(super) fn insert(&mut self, range: (u64, u64), slot: u32) {
        self.group(range).insert((range.0, range.1, slot));
    }

    pub(super) fn remove(&mut self, range: (u64, u64), slot: u32) {
        self.group(range).remove(&(range.0, range.1, slot));
    }

    /// Expects sorted, coalesced changes. Append each matching slot once.
    /// The caller sorts the combined writes, releases and matches.
    pub(super) fn changed(&self, changes: &[(u64, u64)], slots: &mut Vec<u32>) {
        for (&width, group) in WIDTH.iter().zip(&self.groups) {
            if group.is_empty() {
                continue;
            }
            let mut previous = 0;
            for &(from, to) in changes {
                // A watch intersecting this change that starts earlier than
                // the previous end must have intersected the previous one.
                let first = from.saturating_sub(width - 1).max(previous);
                for &(_, end, slot) in group.range((first, 0, 0)..(to, 0, 0)) {
                    if end > from {
                        slots.push(slot);
                    }
                }
                previous = to;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{joined, meets};
    use super::*;

    fn check(index: &Watches, ranges: &[(u64, u64)], changes: Vec<(u64, u64)>) {
        let changes = joined(changes);
        let expected: Vec<u32> = ranges
            .iter()
            .enumerate()
            .filter(|&(_, &range)| meets(&changes, range))
            .map(|(i, _)| i as u32)
            .collect();
        let mut got = Vec::new();
        index.changed(&changes, &mut got);
        got.sort_unstable();
        assert_eq!(got, expected);
    }

    #[test]
    fn boundaries_nested_ranges_duplicates_and_replacement() {
        let mut index = Watches::default();
        let mut ranges = vec![
            (0, 1),
            (8, 12),
            (8, 12),
            (9, 11),
            (0, u64::MAX),
            (u64::MAX - 5, u64::MAX),
            (u64::MAX, u64::MAX),
        ];
        for width in WIDTH {
            ranges.extend([
                (0, width),
                (1, width.saturating_add(1)),
                (0, width.saturating_add(1)),
            ]);
        }
        for (i, &r) in ranges.iter().enumerate() {
            index.insert(r, i as u32);
        }
        check(&index, &ranges, vec![]);
        for changes in [
            vec![(1, 8)],
            vec![(0, 1), (8, 11), (10, 12), (1000, 1001)],
            vec![(12, 13)],
            vec![(u64::MAX - 1, u64::MAX)],
        ] {
            check(&index, &ranges, changes);
        }
        for width in WIDTH {
            check(&index, &ranges, vec![(width - 1, width)]);
            check(&index, &ranges, vec![(width, width.saturating_add(1))]);
        }
        index.remove(ranges[1], 1);
        ranges[1] = (0x1_0000, 0x2_0001);
        index.insert(ranges[1], 1);
        check(&index, &ranges, vec![(9, 11)]);
        check(&index, &ranges, vec![(0x2_0000, 0x2_0010)]);
    }

    #[test]
    fn changing_ranges_match_full_scan() {
        let mut index = Watches::default();
        let mut seed = 19271_u64;
        let mut rand = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            seed >> 19
        };
        let mut ranges = vec![(0u64, 0u64); 1024];
        for (i, range) in ranges.iter_mut().enumerate() {
            let a = rand() % (1 << 30);
            *range = (a, a + (rand() % (1 << (rand() % 32))));
            index.insert(*range, i as u32);
        }
        for _ in 0..256 {
            let i = rand() as usize % ranges.len();
            let a = rand() % (1 << 30);
            index.remove(ranges[i], i as u32);
            ranges[i] = (a, a + rand() % (1 << (rand() % 32)));
            index.insert(ranges[i], i as u32);
            let mut changes = Vec::new();
            for _ in 0..(rand() % 36) {
                let from = rand() % (1 << 30);
                changes.push((from, from + rand() % (1 << (rand() % 26))));
            }
            check(&index, &ranges, changes);
        }
    }
}
