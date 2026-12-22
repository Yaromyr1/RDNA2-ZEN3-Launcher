//! Pure shared presenter contract. No Win32, fresh clocks, I/O, locks, or threads here.
use std::time::{Duration, Instant};

pub(crate) const VISIBLE: usize = 32;
const FRESH: Duration = Duration::from_secs(2);
const EXPIRES: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TileEvidence {
    pub(crate) active_siblings: u64,   // Mask in positively verified single-group topology.
    pub(crate) observed_siblings: u64, // Same provider batch; never inferred from a tile value.
    pub(crate) mean_permille: Option<u16>,
}
pub(crate) const EMPTY_TILE: TileEvidence = TileEvidence {
    active_siblings: 0, observed_siblings: 0, mean_permille: None,
};

/// Producer-side reduction of one physical core. Renderers never call hardware.
/// Optional values mean not sampled/invalid; zero is a valid idle measurement.
pub(crate) fn summarize_siblings(active: u64, logical: &[Option<u16>; 64]) -> Option<TileEvidence> {
    if active == 0 { return None; }
    let (mut remaining, mut observed, mut total, mut sum) = (active,0u64,0u32,0u32);
    while remaining != 0 {
        let i = remaining.trailing_zeros() as usize;
        let bit = 1u64 << i;
        remaining &= !bit;
        if let Some(value) = logical[i].filter(|v| *v <= 1000) {
            observed |= bit;
            sum += u32::from(value);
            total += 1;
        }
    }
    let mean_permille = (total != 0).then(|| ((sum + total / 2) / total) as u16);
    Some(TileEvidence { active_siblings: active, observed_siblings: observed, mean_permille })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InputState { Seeded, Measured }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Input {
    pub(crate) captured_at: Instant,
    pub(crate) phase_epoch: u64,
    pub(crate) topology_epoch: u64,
    pub(crate) active_logical: u64,
    pub(crate) observed_logical: u64, // Includes valid hidden logical indices.
    pub(crate) physical_total: u8,
    pub(crate) visible: u8,
    pub(crate) tiles: [TileEvidence; VISIBLE],
    pub(crate) complete_average_permille: Option<u16>, // Producer's physical-core mean, not system CPU.
    pub(crate) state: InputState,
}

/// Local, in-memory qualification from a reviewed authority. Never obtained
/// from a preference, an assumed topology ID, an idle-only probe, or render.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MappingScope {
    pub(crate) phase_epoch: u64,
    pub(crate) topology_epoch: u64,
    pub(crate) qualified_logical: u64, // Only logical indices independently admitted in this scope.
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum State { Unavailable, Seeded, Unqualified, Current, Stale }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct View {
    pub(crate) state: State,
    pub(crate) physical_total: u8,
    pub(crate) visible: u8,
    pub(crate) tiles: [Option<u16>; VISIBLE],
    pub(crate) qualified_complete_average_permille: Option<u16>,
}
const UNKNOWN: View = View {
    state: State::Unavailable, physical_total: 0, visible: 0,
    tiles: [None; VISIBLE], qualified_complete_average_permille: None,
};

/// The caller passes its already-held frame Instant and present phase epoch.
/// Unknown/held fields remain unknown rather than a zero-filled progress bar.
pub(crate) fn for_paint(
    now: Instant, phase: Option<u64>, input: Option<Input>, scope: Option<MappingScope>,
) -> View {
    let Some(s) = input else { return UNKNOWN; };
    let total = usize::from(s.physical_total);
    if phase != Some(s.phase_epoch) || total == 0 || total > s.active_logical.count_ones() as usize
        || usize::from(s.visible) != total.min(VISIBLE)
        || s.observed_logical & !s.active_logical != 0
    {
        return UNKNOWN;
    }
    let Some(age) = now.checked_duration_since(s.captured_at) else { return UNKNOWN; };
    if age > EXPIRES || age > FRESH && s.state == InputState::Seeded { return UNKNOWN; }
    let eligible = match scope {
        Some(p) if p.phase_epoch == s.phase_epoch && p.topology_epoch == s.topology_epoch
            && p.qualified_logical & !s.active_logical == 0 => p.qualified_logical,
        _ => 0,
    };
    let mut union = 0u64;
    let mut observed = 0u64;
    let mut view = View {
        state: if s.state == InputState::Seeded { State::Seeded } else if age <= FRESH { State::Current } else { State::Stale },
        physical_total: s.physical_total, visible: s.visible, ..UNKNOWN
    };
    for (i,tile) in s.tiles.iter().take(usize::from(s.visible)).enumerate() {
        if tile.active_siblings == 0 || tile.active_siblings & !s.active_logical != 0
            || tile.active_siblings & union != 0 || tile.observed_siblings & !tile.active_siblings != 0
            || tile.observed_siblings & !s.observed_logical != 0
            || (tile.observed_siblings != 0) != tile.mean_permille.is_some()
            || tile.mean_permille.is_some_and(|p| p > 1000)
        {
            return UNKNOWN;
        }
        union |= tile.active_siblings;
        observed |= tile.observed_siblings;
        if s.state == InputState::Measured && tile.observed_siblings == tile.active_siblings
            && eligible & tile.active_siblings == tile.active_siblings
        {
            view.tiles[i] = tile.mean_permille;
        }
    }
    if total <= VISIBLE && (union != s.active_logical || observed != s.observed_logical) {
        return UNKNOWN;
    }
    if s.state == InputState::Seeded {
        if s.observed_logical != 0 || s.complete_average_permille.is_some() { return UNKNOWN; }
    } else if s.observed_logical == s.active_logical && eligible == s.active_logical {
        view.qualified_complete_average_permille = s.complete_average_permille.filter(|n| *n <= 1000);
    }
    if s.state == InputState::Measured && view.tiles.iter().all(Option::is_none) {
        view.state = State::Unqualified;
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_siblings_make_one_fifty_percent_tile() {
        let mut raw = [None;64];
        raw[2] = Some(1000);
        raw[7] = Some(0);
        let t = summarize_siblings((1 << 2) | (1 << 7), &raw).unwrap();
        assert_eq!(t.mean_permille, Some(500));
        assert_eq!(t.active_siblings, t.observed_siblings);
        let mut tiles = [EMPTY_TILE;VISIBLE]; tiles[0] = t;
        let now = Instant::now();
        let sample = Input { captured_at:now, phase_epoch:7, topology_epoch:2, active_logical:t.active_siblings,
            observed_logical:t.observed_siblings, physical_total:1, visible:1, tiles,
            complete_average_permille:Some(500), state:InputState::Measured };
        let scope = Some(MappingScope { phase_epoch:7, topology_epoch:2, qualified_logical:t.active_siblings });
        let shown = for_paint(now,Some(7),Some(sample),scope);
        assert_eq!(shown.visible,1);
        assert_eq!(shown.tiles[0],Some(500));
        assert_eq!(shown.tiles[1],None);
        assert_eq!(for_paint(now,Some(7),Some(sample),None).tiles[0], None);
        let expired = now.checked_add(Duration::from_millis(5001)).unwrap();
        assert_eq!(for_paint(expired,Some(7),Some(sample),scope),UNKNOWN);
        let seed_tile = TileEvidence { active_siblings:t.active_siblings, ..EMPTY_TILE };
        tiles[0] = seed_tile;
        let seeded = Input { tiles, observed_logical:0, complete_average_permille:None,
            state:InputState::Seeded, ..sample };
        let idle = for_paint(now,Some(7),Some(seeded),scope);
        assert_eq!(idle.state,State::Seeded);
        assert_eq!(idle.tiles[0],None);
    }
}

