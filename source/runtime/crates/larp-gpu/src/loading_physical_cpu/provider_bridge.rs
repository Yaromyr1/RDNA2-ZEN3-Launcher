//! Collect no new counter: use the exact values already read for the successful batch.
use super::{Provider, Publication};
use crate::loading_physical_cpu::{Capture, shared_cpu_view::{
    EMPTY_TILE, Input, InputState, VISIBLE, summarize_siblings,
}};

impl Provider {
    pub(in crate::loading_physical_cpu) fn runtime_capture(&self, sample: Publication, phase_epoch: u64) -> Option<Capture> {
        let (s, state) = match sample {
            Publication::Unavailable => return None,
            Publication::Seeded(s) => (s, InputState::Seeded),
            Publication::Measured(s) => (s, InputState::Measured),
        };
        let active = self.active.as_ref()?;
        let (bounded_at, _) = active.last?;
        if bounded_at != s.observed_at || s.topology_epoch != self.epoch || phase_epoch == 0 { return None; }
        let n = usize::from(active.topology.logical);
        let count = usize::from(active.topology.count);
        if !(1..=64).contains(&n) || !(1..=n).contains(&count)
            || s.physical_total as usize != count || usize::from(s.visible_len) != count.min(VISIBLE)
        {
            return None;
        }
        let mut ordered = [EMPTY_TILE;64];
        let mut visible = [EMPTY_TILE;VISIBLE];
        let (mut all_active,mut all_observed) = (0u64,0u64);
        for (i,core) in active.topology.cores[..count].iter().enumerate() {
            // This is the original checked provider sample, not a second formatted value call.
            let v = summarize_siblings(core.mask, &active.runtime_logical_values)?;
            if v.active_siblings & all_active != 0 { return None; }
            all_active |= v.active_siblings;
            all_observed |= v.observed_siblings;
            ordered[i] = v;
            if let Some(slot) = visible.get_mut(i) { *slot = v; }
        }
        let want = if n == 64 { u64::MAX } else { (1u64 << n) - 1 };
        if all_active != want || state == InputState::Seeded && all_observed != 0 { return None; }
        Some(Capture {
            input: Input {
                captured_at: s.observed_at, phase_epoch, topology_epoch: s.topology_epoch,
                active_logical: all_active, observed_logical: all_observed,
                physical_total: count as u8, visible: count.min(VISIBLE) as u8, tiles: visible,
                complete_average_permille: s.complete_average_permille, state,
            },
            ordered, mapping: None,
        })
    }
}

