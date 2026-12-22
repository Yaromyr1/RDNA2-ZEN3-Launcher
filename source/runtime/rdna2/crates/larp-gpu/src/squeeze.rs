//! Runtime adapter for the shared YAO Squeezer policy.
use std::time::{Duration, Instant};
pub use yao_squeezer::{active, effects, kept, memory, object_scale, stream_band, MAX_EFFECT_TIER};
pub(crate) use yao_squeezer::Controller;
use yao_squeezer::direct_target;

fn real_target() -> Option<u32> {
    static TARGET: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *TARGET.get_or_init(|| {
        let generation = std::env::var("LARP_FRAME_GENERATION").unwrap_or_default();
        direct_target(
            active(),
            crate::dlssfg::fixed_two_x(),
            &generation,
            &std::env::var("LARP_FRAME_RATE").unwrap_or_default(),
        )
    })
}

pub(crate) fn real_period() -> Duration {
    Duration::from_secs(1) / real_target().unwrap_or(30)
}

// Keep the same placement, heap and trim policy across Squeezer modes.
pub(crate) fn tuned_streaming() -> bool {
    crate::dlssfg::buffered_output() || real_target().is_some()
}

pub(crate) struct RealFrames(yao_squeezer::RealFrames);

impl RealFrames {
    pub(crate) fn new() -> Option<Self> {
        let target = real_target()?;
        let mode = if crate::dlssfg::fixed_two_x() { "2× frame generation" } else { "real frames only" };
        tracing::info!(target:"larp_gpu::dlssfg", target_fps=target, "Squeezer {mode}");
        Some(Self(yao_squeezer::RealFrames::for_target(target)))
    }

    pub(crate) fn sample(&mut self, now: Instant) {
        self.0.sample(now, crate::draw::drawn());
    }
}
