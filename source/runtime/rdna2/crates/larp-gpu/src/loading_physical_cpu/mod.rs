//! Shared optional owner. Call only on the existing runtime loading worker.
//! No code in paint, no new thread, no enabled publication in this source.
use std::time::{Duration, Instant};

mod approved_provider;
pub(crate) mod shared_cpu_view;
use approved_provider::{Provider, Publication};
use shared_cpu_view::{Input, InputState, MappingScope, TileEvidence, View, for_paint};

const MIN_PERIOD: Duration = Duration::from_secs(1);
const CALL_BUDGET: Duration = Duration::from_millis(250);

struct Admission {
    // Future implementation must verify host topology plus same-host ordinal mapping
    // and current paint authorization, then produce only proven logical bits.
    // A launcher pref, idle probe, compile feature, or phase token is not proof.
    verified_mask: fn(&Input) -> Option<u64>,
}
fn release_admission() -> Option<Admission> { None }

#[derive(Clone, Copy)]
pub(crate) struct Capture {
    input: Input,
    ordered: [TileEvidence; 64],
    mapping: Option<MappingScope>,
}

impl Capture {
    pub(crate) fn view(self, now: Instant, phase: Option<u64>) -> View {
        for_paint(now, phase, Some(self.input), self.mapping)
    }

    /// Orange native CorePageCursor requires the whole validated topology and every
    /// sibling. Never substitute a visible 32-tile subset or fill a missing reading.
    pub(crate) fn full_for_pages(&self, now: Instant, phase: u64) -> Option<FullForPages<'_>> {
        let gate = self.mapping?;
        let v = for_paint(now, Some(phase), Some(self.input), Some(gate));
        if !matches!(v.state, shared_cpu_view::State::Current | shared_cpu_view::State::Stale)
            || self.input.state != InputState::Measured
            || self.input.observed_logical != self.input.active_logical
            || gate.qualified_logical != self.input.active_logical
            || gate.phase_epoch != self.input.phase_epoch || gate.topology_epoch != self.input.topology_epoch
        {
            return None;
        }
        let tiles = self.ordered.get(..usize::from(self.input.physical_total))?;
        if tiles.iter().any(|t| t.active_siblings == 0 || t.active_siblings != t.observed_siblings
            || t.mean_permille.is_none_or(|v| v > 1000))
        {
            return None;
        }
        Some(FullForPages {
            observed_at: self.input.captured_at, topology_epoch: self.input.topology_epoch,
            active_logical: self.input.active_logical, tiles,
        })
    }
}
pub(crate) struct FullForPages<'a> {
    pub(crate) observed_at: Instant,
    pub(crate) topology_epoch: u64,
    pub(crate) active_logical: u64,
    pub(crate) tiles: &'a [TileEvidence],
}

#[derive(Default)]
pub(crate) struct Worker {
    provider: Provider,
    phase: Option<u64>,
    last_attempt: Option<Instant>,
    latest: Option<Capture>,
    tripped: bool,
}

impl Worker {
    pub(crate) fn stop(&mut self) {
        if self.phase.take().is_some() {
            self.provider.stop_off_render();
        }
        self.latest = None;
        // Intentionally retain rate cap across changes and permanent overrun breaker.
    }

    /// Runs after obtaining expected_phase from the live native loading state.
    /// current_phase must read the same monotonic, title-owned epoch, not just a boolean.
    pub(crate) fn tick(
        &mut self, now: Instant, expected_phase: Option<u64>, current_phase: impl Fn() -> Option<u64>,
    ) -> Option<Capture> {
        let Some(admission) = release_admission() else { self.stop(); return None; };
        let Some(phase) = expected_phase else { self.stop(); return None; };
        if self.tripped || current_phase() != Some(phase) {
            self.stop();
            return None;
        }
        if self.phase != Some(phase) {
            self.stop();
            self.phase = Some(phase);
        }
        if let Some(last) = self.last_attempt {
            let Some(gap) = now.checked_duration_since(last) else { self.stop(); return None; };
            if gap < MIN_PERIOD {
                if current_phase() != Some(phase) { self.stop(); return None; }
                return self.latest;
            }
        }
        self.last_attempt = Some(now);
        self.latest = None;
        let call_began = Instant::now();
        let sample = self.provider.poll_off_render(now).unwrap_or(Publication::Unavailable);
        // PDH is synchronous. This prevents future retries after overrun, not a first-call timeout.
        if call_began.elapsed() >= CALL_BUDGET { self.tripped = true; self.stop(); return None; }
        if current_phase() != Some(phase) { self.stop(); return None; }
        let mut output = self.provider.runtime_capture(sample, phase)?;
        let mask = (admission.verified_mask)(&output.input)?;
        if mask & !output.input.active_logical != 0 || current_phase() != Some(phase) {
            self.stop();
            return None;
        }
        output.mapping = Some(MappingScope {
            phase_epoch: phase, topology_epoch: output.input.topology_epoch, qualified_logical: mask,
        });
        self.latest = Some(output);
        self.latest
    }
}

