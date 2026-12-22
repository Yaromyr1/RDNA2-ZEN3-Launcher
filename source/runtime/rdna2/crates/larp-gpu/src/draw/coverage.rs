//! Exact per-copy coverage of the live heap slots.
//!
//! Keep the endpoints of every contributing view, and a dense list of the
//! resulting bounds. A frame takes one reference to the list. If another
//! pass starts while that snapshot is live, Arc::make_mut preserves it.

use std::collections::BTreeMap;
use std::sync::Arc;

type Batch<T> = Arc<Vec<(Arc<T>, u64, u64)>>;

struct Bounds {
    at: usize,
    starts: BTreeMap<u64, u32>,
    ends: BTreeMap<u64, u32>,
}

pub(super) struct Coverage<T> {
    by_copy: crate::host::FastMap<usize, Bounds>,
    batch: Batch<T>,
}

impl<T> Default for Coverage<T> {
    fn default() -> Self {
        Self {
            by_copy: Default::default(),
            batch: Default::default(),
        }
    }
}

impl<T> Coverage<T> {
    pub(super) fn snapshot(&self) -> Batch<T> {
        Arc::clone(&self.batch)
    }

    pub(super) fn add(&mut self, copy: &Arc<T>, from: u64, to: u64) {
        let key = Arc::as_ptr(copy) as usize;
        let bounds = self.by_copy.entry(key).or_insert_with(|| {
            let batch = Arc::make_mut(&mut self.batch);
            let at = batch.len();
            batch.push((Arc::clone(copy), from, to));
            Bounds {
                at,
                starts: BTreeMap::new(),
                ends: BTreeMap::new(),
            }
        });
        *bounds.starts.entry(from).or_default() += 1;
        *bounds.ends.entry(to).or_default() += 1;
        let (_, low, high) = self.batch[bounds.at];
        if from < low || to > high {
            let row = &mut Arc::make_mut(&mut self.batch)[bounds.at];
            row.1 = from.min(low);
            row.2 = to.max(high);
        }
    }

    /// A view leaving this copy may expose a new first start or last end.
    /// Removing the last view also removes the copy from the dense list.
    pub(super) fn remove(&mut self, copy: &Arc<T>, from: u64, to: u64) {
        let key = Arc::as_ptr(copy) as usize;
        let bounds = self.by_copy.get_mut(&key).expect("the heap slot's copy");
        let at = bounds.at;
        let lost_start = remove_one(&mut bounds.starts, from);
        let lost_end = remove_one(&mut bounds.ends, to);
        if bounds.starts.is_empty() {
            self.by_copy.remove(&key);
            let batch = Arc::make_mut(&mut self.batch);
            batch.swap_remove(at);
            if let Some((moved, ..)) = batch.get(at) {
                let moved = Arc::as_ptr(moved) as usize;
                self.by_copy.get_mut(&moved).expect("moved copy").at = at;
            }
        } else {
            let (_, low, high) = self.batch[at];
            if lost_start && low == from {
                Arc::make_mut(&mut self.batch)[at].1 = *bounds.starts.first_key_value().unwrap().0;
            }
            if lost_end && high == to {
                Arc::make_mut(&mut self.batch)[at].2 = *bounds.ends.last_key_value().unwrap().0;
            }
        }
    }
}

fn remove_one(ends: &mut BTreeMap<u64, u32>, at: u64) -> bool {
    let n = ends.get_mut(&at).expect("the heap slot's endpoint");
    *n -= 1;
    if *n != 0 {
        return false;
    }
    ends.remove(&at);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_endpoints_move_and_disappear_without_mutating_prior_frames() {
        let (x, y, z) = (Arc::new(1), Arc::new(2), Arc::new(3));
        let mut c = Coverage::default();
        c.add(&x, 1, 10);
        c.add(&y, 3, 5);
        c.add(&x, 1, 7);
        c.add(&x, 2, 10);
        c.add(&z, 0, 2);
        let saved = c.snapshot();
        c.remove(&x, 1, 10);
        assert!(Arc::ptr_eq(&saved, &c.snapshot()));
        c.remove(&x, 1, 7);
        assert_eq!(c.snapshot()[0], (x.clone(), 2, 10));
        c.remove(&x, 2, 10);
        c.add(&z, 4, 20);
        c.remove(&z, 0, 2);
        assert_eq!(*c.snapshot(), [(z.clone(), 4, 20), (y.clone(), 3, 5)]);
        c.remove(&y, 3, 5);
        c.remove(&z, 4, 20);
        assert!(c.snapshot().is_empty());
        assert_eq!(*saved, [(x, 1, 10), (y, 3, 5), (z, 0, 2)]);
    }

    #[test]
    fn changing_slot_coverage_matches_rebuilding_from_all_views() {
        let copies: Vec<_> = (0..61).map(Arc::new).collect();
        let mut c = Coverage::default();
        let mut slots = [None::<(usize, u64, u64)>; 125];
        let mut seed = 64723u64;
        let mut rand = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            seed >> 16
        };
        for _ in 0..4000 {
            let index = rand() as usize % slots.len();
            if let Some((i, a, b)) = slots[index].take() {
                c.remove(&copies[i], a, b);
            }
            if rand() % 3 != 0 {
                let i = rand() as usize % copies.len();
                let a = rand() % 15;
                let b = a + 1 + rand() % 6;
                slots[index] = Some((i, a, b));
                c.add(&copies[i], a, b);
            }
            let mut expected = BTreeMap::new();
            for &(i, a, b) in slots.iter().flatten() {
                let bounds = expected.entry(i).or_insert((a, b));
                bounds.0 = bounds.0.min(a);
                bounds.1 = bounds.1.max(b);
            }
            let snapshot = c.snapshot();
            assert_eq!(snapshot.len(), expected.len());
            for (key, a, b) in snapshot.iter() {
                assert_eq!(expected.remove(key.as_ref()), Some((*a, *b)));
            }
        }
    }
}
