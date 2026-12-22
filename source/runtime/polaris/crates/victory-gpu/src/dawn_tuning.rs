use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static GENERATE: AtomicBool = AtomicBool::new(false);
static LOD: AtomicUsize = AtomicUsize::new(0);
static LOD_WAS_ACTIVE: AtomicBool = AtomicBool::new(false);

/// A verified, naturally aligned title LOD scale slot.
pub(crate) fn lod_slot(address: usize) {
    LOD.store(address, Relaxed);
}

fn world_lod() {
    let address = LOD.load(Relaxed);
    if address == 0 {
        return;
    }
    let Some(scale) = yao_squeezer::object_scale() else { return; };
    let active = scale < 1.0;
    if !LOD_WAS_ACTIVE.swap(active, Relaxed) && !active {
        return;
    }
    // SAFETY: the title build, the slot and alignment were checked when mapped.
    // The slot stays live through every present, with atomic 32-bit accesses.
    let slot = unsafe { AtomicU32::from_ptr(address as *mut u32) };
    let original = slot.load(Relaxed);
    if f32::from_bits(original).is_finite() && original != scale.to_bits() {
        slot.store(scale.to_bits(), Relaxed);
    }
}

#[derive(Clone, Copy)]
struct Policy {
    target: f64,
    squeezer: bool,
    adaptive: bool,
    floor: f64,
}

fn policy() -> Option<Policy> {
    static POLICY: OnceLock<Option<Policy>> = OnceLock::new();
    *POLICY.get_or_init(|| {
        let enabled = |key| std::env::var(key).as_deref() == Ok("1");
        let target = std::env::var("VICTORY_DAWN_TARGET").ok()?.parse::<u32>().ok()?;
        let squeezer = yao_squeezer::active();
        let adaptive = enabled("VICTORY_DAWN_ADAPTIVE_FG");
        (squeezer || adaptive).then(|| Policy {
            target: f64::from(target.clamp(10, 120)),
            squeezer,
            adaptive,
            floor: std::env::var("VICTORY_IGPU_FG_MIN_FPS")
                .ok().and_then(|value| value.parse::<u32>().ok()).map_or(10.0, f64::from).max(10.0),
        })
    })
}


impl Policy {
    fn wants_frames(self, active: bool, fps: f64) -> bool {
        fps >= self.floor.max(self.target * 0.42)
            && fps < self.target * if active { 0.98 } else { 0.88 }
    }
}

struct Sample {
    start: Option<Instant>,
    last: Option<(u64, Instant)>,
    budget_sample: Option<Instant>,
    count: u32,
    control: yao_squeezer::Controller,
}

pub(crate) fn real_frame(frame: u64, memory: impl FnOnce() -> Option<[u64; 4]>) {
    let Some(policy) = policy() else { return; };
    static SAMPLE: OnceLock<Mutex<Sample>> = OnceLock::new();
    let now = Instant::now();
    let mut sample = SAMPLE.get_or_init(|| Mutex::new(Sample {
        start: None, last: None, budget_sample: None, count: 0,
        control: yao_squeezer::Controller::unassisted(),
    })).lock().unwrap_or_else(|error| error.into_inner());
    if let Some((previous, last)) = sample.last {
        if previous == frame {
            return;
        }
        let step = now.duration_since(last);
        let gap = step > Duration::from_secs(2);
        if gap {
            sample.start = None;
            sample.count = 0;
            GENERATE.store(false, Relaxed);
        }
        if policy.squeezer {
            if sample.budget_sample.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(500)) {
                if let Some([budget,used,..]) = memory() {
                    yao_squeezer::memory(budget, used);
                }
                sample.budget_sample = Some(now);
            }
            sample.control.real_only(step, gap, policy.target as u32, crate::draw::drawn());
            world_lod();
        }
    }
    sample.last = Some((frame, now));
    if policy.adaptive {
        let start = *sample.start.get_or_insert(now);
        let elapsed = now.duration_since(start);
        if elapsed >= Duration::from_secs(1) {
            let fps = f64::from(sample.count) / elapsed.as_secs_f64();
            sample.start = Some(now);
            sample.count = 0;
            let active = GENERATE.load(Relaxed);
            GENERATE.store(policy.wants_frames(active, fps), Relaxed);
        }
        sample.count += 1;
    }
}

pub(crate) fn multiplier(requested: u32) -> u32 {
    if requested > 1 && policy().is_some_and(|p| p.adaptive) && !GENERATE.load(Relaxed) {
        1
    } else {
        requested
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_only_assists_with_enough_real_frames() {
        let policy = Policy { target: 30.0, squeezer: false, adaptive: true, floor: 15.0 };
        assert!(!policy.wants_frames(false, 12.0));
        assert!(policy.wants_frames(false, 21.0));
        assert!(!policy.wants_frames(false, 28.0));
        assert!(policy.wants_frames(true, 28.0));
        assert!(!policy.wants_frames(true, 30.0));
        assert!(!policy.wants_frames(true, 8.0));
    }

}
