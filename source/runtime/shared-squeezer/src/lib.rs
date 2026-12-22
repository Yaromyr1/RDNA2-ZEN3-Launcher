//! Runtime-only soft budgets. Never edit the title's live allocation limit.
//! Samples are from the real-picture producer. Interpolated pictures do not vote.
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

static SPARE: AtomicI32 = AtomicI32::new(i32::MAX);
// One snapshot for streaming, live settings and object distance. The
// selected profile is immutable for the lifetime of the process.
static STAGE: AtomicU32 = AtomicU32::new(0);

pub fn memory(target: u64, used: u64) {
    SPARE.store(
        ((target >> 20) as i64 - (used >> 20) as i64) as i32,
        Relaxed,
    );
}
// A distinct profile marker, never a percentage or a distance divisor.
const ALL_COSTS: u32 = 255;

// Strict lower bounds in unscaled world units. A request on an edge
// belongs to the closer ring. The innermost ring includes the origin.
const EDGES: [u32; 14] = [2000, 1536, 1024, 768, 512, 384, 256, 192, 128, 96, 64, 32, 16, 8];
const NORMAL_RINGS: u32 = 7;
const LAST_TEXTURE: u32 = (EDGES.len() as u32 + 1) * 3;
const DISTANT_TEXTURE_STEPS: u32 = 3 * NORMAL_RINGS;
const DEFAULT_FACTOR: u32 = 120;
const TEXTURE_STEP_MS: [u32; EDGES.len() + 1] = texture_curve(DEFAULT_FACTOR);

// Let each closer band wait a fixed multiple of the preceding one,
// capped so All Costs still advances during a sustained miss.
const fn texture_curve(factor: u32) -> [u32; EDGES.len() + 1] {
    let mut times = [80; EDGES.len() + 1];
    let mut ring = 1;
    while ring < times.len() {
        let next = (times[ring - 1] * factor + 50) / 100;
        times[ring] = if next > 1000 { 1000 } else { next };
        ring += 1;
    }
    times
}

fn taper_factor(value: &str) -> Option<u32> {
    value.parse().ok().filter(|n| (105..=135).contains(n) && n % 5 == 0)
}
const ALL_EFFECTS: u32 = 5;
pub const MAX_EFFECT_TIER: u32 = ALL_EFFECTS + 4;
// Three global distance steps, then four small-object cull thresholds.
const OBJECT_STEPS: u32 = 7;

fn effect_limit(floor: u32) -> u32 {
    match floor {
        ALL_COSTS => ALL_EFFECTS,
        70 => 3,
        85 => 2,
        _ => 0,
    }
}

fn last_stage(floor: u32) -> u32 {
    effect_limit(floor)
        + match floor {
            ALL_COSTS => LAST_TEXTURE + OBJECT_STEPS,
            70 | 85 => NORMAL_RINGS,
            _ => 0,
        }
}

pub fn effects() -> u32 {
    effect_tier(selected_floor(), STAGE.load(Relaxed))
}

fn effect_tier(floor: u32, stage: u32) -> u32 {
    if floor == ALL_COSTS {
        // The settings manager applies these tiers as reversible live edits.
        ALL_EFFECTS.min(stage) + detail(floor, stage).saturating_sub(LAST_TEXTURE + 3)
    } else {
        stage.min(effect_limit(floor))
    }
}

fn detail(floor: u32, stage: u32) -> u32 {
    stage.saturating_sub(effect_limit(floor))
}

fn selected_floor() -> u32 {
    static FLOOR: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *FLOOR.get_or_init(|| match std::env::var("YAO_SQUEEZER").as_deref() {
        Ok("quality") => 100,
        Ok("balanced") => 85,
        Ok("max") => 70,
        Ok("all") => ALL_COSTS,
        _ => 0,
    })
}

pub fn active() -> bool {
    selected_floor() != 0
}

// The regular present path has no interpolation clock. Take its target
// from the same cap the launch script gives the game.
pub fn direct_target(squeeze: bool, fixed: bool, generation: &str, cap: &str) -> Option<u32> {
    if !squeeze || (generation != "off" && !(fixed && generation == "2x")) {
        return None;
    }
    cap.parse::<u32>().ok().filter(|n| (10..=240).contains(n))
}

pub struct RealFrames {
    target: u32,
    last: Option<Instant>,
    control: Controller,
}

impl RealFrames {
    pub fn for_target(target: u32) -> Self {
        let mut control = Controller::new();
        control.unassisted = true;
        Self {target, last: None, control}
    }

    pub fn sample(&mut self, now: Instant, drawn: u64) {
        let Some(last) = self.last.replace(now) else {
            return;
        };
        let step = now.saturating_duration_since(last);
        // Discard loading gaps. At low caps, a normal frame can be 100 ms.
        let limit = if self.control.floor == ALL_COSTS {
            Duration::from_millis(500)
        } else {
            Duration::from_millis(105).max(Duration::from_secs(2) / self.target)
        };
        self.control.real_only(step, step > limit, self.target, drawn);
    }
}

// Use the title's squared distance BEFORE view and mip scaling. In
// particular a tiny asset close by must not become "far" due to its scale.
// These are streaming units, not a distance from the centre of the display.
#[inline]
fn ramp(d2: f32, inner: f32, outer: f32) -> f32 {
    let t = ((d2 - inner * inner) / (outer * outer - inner * inner)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn band(d2: f32, scale: f32, thresholds: &[f32], drop: u32, floor: u32, level: u32) -> u32 {
    let x = d2 * scale;
    let native = |v| {
        let i = thresholds
            .iter()
            .take(3)
            .position(|&t| t > v)
            .unwrap_or(thresholds.len().min(3));
        3 - i as u32
    };
    if floor == 0 {
        return native(x).saturating_sub(drop);
    }
    // An unconditional saved drop would bypass the protected radius,
    // even at startup. Active profiles use just the ordered policy.
    if !d2.is_finite() || !x.is_finite() || scale <= 0.0 || d2 < 0.0 {
        return native(x);
    }
    // The title can amplify distance before choosing a band, even in the
    // closest ring. Fade that influence back in from 8 to 32 world units.
    // The title still caps this request by the view and available mip levels.
    let x = if d2 < 32.0 * 32.0 {
        x * ramp(d2, 8.0, 32.0)
    } else {
        x
    };
    if level == 0 || floor == 100 {
        return native(x);
    }
    if floor == ALL_COSTS {
        // Cap rather than subtract: a texture already using its last
        // extra mip keeps it until the third step for its own ring.
        let complete = (level / 3) as usize;
        if complete > EDGES.len() || (complete > 0 && d2 > (EDGES[complete - 1].pow(2)) as f32) {
            return 0;
        }
        let partial = level % 3;
        if partial != 0 && EDGES.get(complete).is_none_or(|&edge| d2 > edge.pow(2) as f32) {
            return native(x).min(3 - partial);
        }
        return native(x);
    }
    // Finish the previous ring at its selected floor before moving
    // the smooth transition inward. Preserve the last extra mip.
    let i = (level.min(NORMAL_RINGS) - 1) as usize;
    let inner = EDGES[i] as f32;
    if d2 <= inner * inner {
        return native(x);
    }
    let outer = if i == 0 {
        inner * 1.25
    } else {
        EDGES[i - 1] as f32
    };
    let bias = 10000.0 / (floor * floor) as f32;
    let coarse = native(x * (1.0 + ramp(d2, inner, outer) * (bias - 1.0)));
    if coarse == 0 {
        native(x).min(1)
    } else {
        coarse
    }
}

#[inline]
pub fn stream_band(d2: f32, scale: f32, thresholds: &[f32], drop: u32) -> u32 {
    let floor = selected_floor();
    let level = if floor == 0 {
        0
    } else {
        detail(floor, STAGE.load(Relaxed))
    };
    band(d2, scale, thresholds, drop, floor, level)
}

fn scale_for(level: u32) -> f32 {
    match level.saturating_sub(LAST_TEXTURE) {
        0 => 1.0,
        1 => 0.75,
        2 => 0.5,
        _ => 0.25,
    }
}

// The game divides by this global. Use only its supported nonzero
// distance scales, and leave the saved setting alone.
pub fn object_scale() -> Option<f32> {
    (selected_floor() == ALL_COSTS).then(|| scale_for(detail(ALL_COSTS, STAGE.load(Relaxed))))
}

// The mip store already sizes its reusable pool from this adapter's
// live target. Scale that allowance only under pressure. A missed GPU
// frame with plenty of room should not evict reusable textures.
fn reuse_percent(floor: u32, stage: u32) -> u32 {
    let reduction = if floor == ALL_COSTS { 100 } else { 70 };
    100 - reduction * stage / last_stage(floor).max(1)
}

pub fn kept(limit: u64, pressure: bool) -> u64 {
    let stage = STAGE.load(Relaxed);
    if !pressure || stage == 0 {
        return limit;
    }
    limit * u64::from(reuse_percent(selected_floor(), stage)) / 100
}

#[derive(Default)]
pub struct Controller {
    floor: u32,
    texture_curve: Option<[u32; EDGES.len() + 1]>,
    level: u32,
    armed: bool,
    unassisted: bool,
    drawn: u64,
    live_samples: u32,
    changes_wait: u32,
    elapsed: Duration,
    decision_elapsed: Duration,
    output_last: Option<Instant>,
    output_elapsed: Duration,
    output_frames: u32,
    assist_settle: u32,
    frames: u32,
    late: u32,
    calm: u32,
    spare_ms: u32,
    manage_population: bool,
    population_step: u8,
    population_wait_ms: u32,
}

const POPULATION_PCT: [&str; 6] = ["100", "90", "80", "70", "60", "50"];

#[cfg(windows)]
fn publish_population(step: u8) {
    // Both game hosts load the YAO Menu into the runtime process. The menu
    // reads this from the Windows environment block, and retains its baselines.
    // SAFETY: Windows synchronizes access to the process environment.
    unsafe { std::env::set_var("YAO_SQUEEZER_POPULATION_SCALE", POPULATION_PCT[usize::from(step)]) }
}

#[cfg(not(windows))]
fn publish_population(_: u8) {}

fn population_edge(floor: u32) -> u32 {
    match floor {
        ALL_COSTS => 4 * 3,
        70 | 85 => 3,
        _ => 0,
    }
}
impl Controller {
    pub fn new() -> Self {
        let floor = selected_floor();
        if floor != 0 {
            tracing::info!(target:"yao_squeezer", floor, outer=EDGES[0], steps=last_stage(floor), "Squeezer effects first, distant textures next, object scale last");
        }
        Self {
            floor,
            manage_population: cfg!(windows) && std::env::var("YAO_SQUEEZER_POPULATION").as_deref() == Ok("1"),
            texture_curve: if floor == ALL_COSTS {
                std::env::var("YAO_SQUEEZE_FACTOR").ok().and_then(|v| taper_factor(&v)).map(texture_curve)
            } else {
                None
            },
            ..Self::default()
        }
    }

    pub fn unassisted() -> Self {
        Self { unassisted: true, ..Self::new() }
    }

    fn sample_ms(&self) -> u32 {
        if self.floor != ALL_COSTS {
            500
        } else if self.level < ALL_EFFECTS {
            65
        } else {
            let ring = (detail(self.floor, self.level) / 3) as usize;
            self.texture_curve.as_ref().unwrap_or(&TEXTURE_STEP_MS).get(ring).copied().unwrap_or(500)
        }
    }

    fn fast_effects(&self) -> bool {
        self.floor == ALL_COSTS && self.level < ALL_EFFECTS
    }

    fn advance(&mut self, ratio: f32, late: u32, spare: i32) {
        if self.population_wait_ms != 0 {
            self.population_wait_ms = self.population_wait_ms.saturating_sub(self.sample_ms());
            return;
        }
        let aggressive = self.floor == ALL_COSTS;
        let textures = detail(self.floor, self.level);
        let close = aggressive && textures > DISTANT_TEXTURE_STEPS;
        let (threshold, windows) = if aggressive && textures >= LAST_TEXTURE {
            // A global scale change can also remove nearby models.
            (0.995, 4)
        } else if aggressive {
            (0.995, 2)
        } else {
            (0.97, 2)
        };
        let missing = ratio < threshold || (windows == 2 && ratio < 0.99 && late >= 2);
        if missing {
            self.calm = 0;
            self.spare_ms = 0;
            self.changes_wait += 1;
            if self.changes_wait < windows {
                return;
            }
            // Let distant textures go first. If population is enabled, give
            // ambient spawning time to respond before reaching closer mips.
            if self.manage_population && textures >= population_edge(self.floor)
                && usize::from(self.population_step) + 1 < POPULATION_PCT.len()
            {
                self.population_step += 1;
                self.population_wait_ms = 2000;
                self.changes_wait = 0;
            } else if aggressive && !self.unassisted && !self.armed && textures >= DISTANT_TEXTURE_STEPS {
                self.armed = true;
                self.assist_settle = 3;
                self.changes_wait = 0;
            } else if self.level < last_stage(self.floor) {
                self.level = if self.fast_effects() {
                    (self.level + 2).min(ALL_EFFECTS)
                } else {
                    self.level + 1
                };
                // Carry the sustained miss into each longer texture window.
                // Global geometry changes require a separate set of votes.
                self.changes_wait = u32::from(
                    aggressive && detail(self.floor, self.level) < LAST_TEXTURE
                );
            } else {
                self.changes_wait = 0;
                self.armed = !self.unassisted;
            }
            return;
        }
        self.changes_wait = 0;
        let recovery_threshold = if aggressive { 0.998 } else { 0.992 };
        if ratio < recovery_threshold || late > 1 {
            self.calm = 0;
            self.spare_ms = 0;
            return;
        }
        let calm_windows = if aggressive { 8 } else { 4 };
        self.calm = (self.calm + 1).min(calm_windows);
        if !aggressive && self.calm == calm_windows {
            self.armed = false;
        }
        // Reverse exactly one stage at a time. Restore close detail
        // sooner so a hard scene does not leave minutes of nearby blur.
        if detail(self.floor, self.level) > 0 && spare < 0 {
            self.spare_ms = 0;
            return;
        }
        self.spare_ms += self.sample_ms();
        if self.spare_ms >= if close { 4000 } else { 8000 } {
            self.spare_ms = 0;
            if self.population_step > 0 && textures <= population_edge(self.floor) {
                self.population_step -= 1;
                self.population_wait_ms = 2000;
            } else {
                self.level = self.level.saturating_sub(1);
            }
            self.calm = 0;
        }
    }

    pub fn output_presented(&mut self, now: Instant) {
        if self.floor == ALL_COSTS && self.armed {
            if let Some(last) = self.output_last.replace(now) {
                self.output_elapsed += now.saturating_duration_since(last);
                self.output_frames += 1;
            }
        }
    }

    pub fn producer_only(
        &mut self,
        step: Duration,
        cut: bool,
        reset: bool,
        target: u32,
        drawn: u64,
    ) -> bool {
        // Motion history can be invalid even when the slow real render
        // still counts towards the aggressive streaming decision.
        let gap = if self.floor == ALL_COSTS {
            cut || step > Duration::from_millis(500)
        } else {
            reset
        };
        self.sample(step, gap, target, Some(Instant::now()), drawn)
    }
    pub fn real_only(&mut self, step: Duration, reset: bool, target: u32, drawn: u64) -> bool {
        self.sample(step, reset, target, None, drawn)
    }

    fn sample(&mut self, step: Duration, reset: bool, target: u32, now: Option<Instant>, drawn: u64) -> bool {
        if self.floor == 0 {
            return false;
        }
        // Loading and menus render too few draws to measure the world.
        // Track an interval, not a single frame of queued GPU work.
        if reset || step.is_zero() {
            self.drawn = drawn;
            self.changes_wait = 0;
            self.live_samples = 0;
            self.frames = 0;
            self.late = 0;
            self.elapsed = Duration::ZERO;
            self.decision_elapsed = Duration::ZERO;
            self.output_last = None;
            self.output_elapsed = Duration::ZERO;
            self.output_frames = 0;
            self.spare_ms = 0;
            self.calm = 0;
            return !self.armed;
        }
        self.elapsed += step;
        // A single long stall should contribute to hitch reporting, but
        // should not weigh as much as a sustained period of slow frames.
        self.decision_elapsed += step.min(Duration::from_millis(1500) / target);
        self.frames += 1;
        self.late += u32::from(step.as_secs_f32() * target as f32 > 1.12);
        let sample_ms = self.sample_ms();
        // Fast voting still needs several real frames. A single delayed
        // frame cannot satisfy a window even if it exceeds the time budget.
        if self.elapsed >= Duration::from_millis(u64::from(sample_ms))
            && (sample_ms >= 250 || self.frames >= if sample_ms < 100 { 2 } else { 3 })
        {
            let real = self.frames as f32 / self.elapsed.as_secs_f32();
            let decision_fps = self.frames as f32 / self.decision_elapsed.as_secs_f32();
            let output_fps = if self.floor == ALL_COSTS && self.armed {
                let slot = Duration::from_secs(1) / target;
                let idle = now.zip(self.output_last).map_or(self.elapsed, |(t, last)| {
                    t.saturating_duration_since(last).saturating_sub(slot)
                });
                let span = (self.output_elapsed + idle).max(self.elapsed.saturating_sub(slot));
                self.output_frames as f32 / span.as_secs_f32().max(f32::EPSILON)
            } else {
                decision_fps
            };
            let spare = SPARE.load(Relaxed);
            let previous = (self.level, self.armed, self.population_step);
            let scene = drawn.saturating_sub(self.drawn) >= 500 * u64::from(self.frames);
            self.drawn = drawn;
            if scene {
                self.live_samples = self.live_samples.saturating_add(1);
                if self.live_samples >= 2 {
                    if self.assist_settle == 0 {
                        self.advance(output_fps / target as f32, self.late, spare);
                    } else {
                        self.assist_settle -= 1;
                    }
                }
            } else {
                self.calm = 0;
                self.live_samples = 0;
                self.changes_wait = 0;
                self.spare_ms = 0;
            }
            if previous.2 != self.population_step {
                publish_population(self.population_step);
            }
            if previous != (self.level, self.armed, self.population_step) {
                let effects = effect_tier(self.floor, self.level);
                let detail = detail(self.floor, self.level);
                let all = self.floor == ALL_COSTS;
                let ring = detail.saturating_sub(1) / if all { 3 } else { 1 };
                let edge = EDGES.get(ring as usize).copied().unwrap_or(0);
                STAGE.store(self.level, Relaxed);

                tracing::info!(target:"yao_squeezer", target_fps=target, real, decision_fps, output_fps, target_room_mb=spare,
                    level=self.level, detail, effects, edge, object_scale=scale_for(detail), pressure_reuse_pct=reuse_percent(self.floor,self.level), assist=self.armed, population=POPULATION_PCT[usize::from(self.population_step)], "Squeezer");
            }
            self.elapsed = Duration::ZERO;
            self.decision_elapsed = Duration::ZERO;
            self.output_elapsed = Duration::ZERO;
            self.output_frames = 0;
            self.frames = 0;
            self.late = 0;
        }
        !self.armed
    }
}
impl Drop for Controller {
    fn drop(&mut self) {
        if self.floor != 0 {
            STAGE.store(0, Relaxed);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_costs_preserves_every_mip_cap_and_boundary() {
        for distance in (0..=2200).map(|d| (d as f32).powi(2))
            .chain(EDGES.into_iter().flat_map(|d| {
                let square = (d * d) as f32;
                [square.next_down(), square, square.next_up()]
            }))
        {
            let ring = EDGES.partition_point(|&d| distance <= (d * d) as f32) as u32;
            for level in 0..=LAST_TEXTURE + OBJECT_STEPS {
                let cap = 3u32.saturating_sub(level.saturating_sub(3 * ring));
                for thresholds in [&[][..], &[2.0, 50_000.0, 9_000_000.0][..], &[f32::INFINITY; 3][..]] {
                    let native = band(distance, 1.15, thresholds, 0, ALL_COSTS, 0);
                    assert_eq!(band(distance, 1.15, thresholds, 0, ALL_COSTS, level), native.min(cap));
                }
            }
        }
    }
    #[test]
    fn real_frames_require_squeezer_and_a_valid_cap_without_generation() {
        for fps in [10, 30, 60, 240] {
            assert_eq!(direct_target(true, false, "off", &fps.to_string()), Some(fps));
        }
        for cap in ["", "9", "241", "1000", "30.5"] {
            assert_eq!(direct_target(true, false, "off", cap), None);
        }
        assert_eq!(direct_target(false, false, "off", "30"), None);
        assert_eq!(direct_target(true, false, "Adaptive FG", "30"), None);
        assert_eq!(direct_target(true, false, "2x", "30"), None);
        assert_eq!(direct_target(true, true, "2x", "30"), Some(30));
        assert_eq!(direct_target(true, true, "Adaptive FG", "30"), None);
    }

    #[test]
    fn real_frame_clock_excludes_pauses_and_accepts_low_caps() {
        let mut clock = RealFrames {
            target: 10,
            last: None,
            control: Controller {
                floor: 85,
                unassisted: true,
                ..Controller::default()
            },
        };
        let now = Instant::now();
        clock.sample(now, 0);
        clock.sample(now + Duration::from_millis(120), 500);
        assert_eq!(clock.control.frames, 1);
        clock.sample(now + Duration::from_secs(2), 500);
        assert_eq!(clock.control.frames, 0);
    }

    #[test]
    fn native_startup_and_disabled_manual_bias() {
        for floor in [70, 85, 100, ALL_COSTS] {
            for d in [0., 128., 257., 1025., 4096.] {
                let t = [1e10, 2e10, 3e10];
                for stage in 0..=effect_limit(floor) {
                    assert_eq!(band(d * d, 1., &t, 2, floor, detail(floor, stage)), 3);
                }
                assert_eq!(band(d * d, 1., &t, 2, 0, 0), 1);
            }
        }
    }
    #[test]
    fn normal_full_previous_ring_and_native_through_256() {
        for floor in [70, 85] {
            for level in 1..=NORMAL_RINGS {
                let edge = EDGES[level as usize - 1];
                for d in 0..=2600 {
                    let d2 = (d * d) as f32;
                    let t = [d2 * 1.1, d2 * 4.4, d2 * 17.6];
                    let sample = |l| band(d2, 1., &t, 2, floor, l);
                    assert!(sample(level) <= sample(level - 1));
                    if d <= edge {
                        assert_eq!(sample(level), sample(0));
                    }
                    if d >= 2500 || (level > 1 && d >= EDGES[level as usize - 2]) {
                        assert_eq!(sample(level), 2);
                    }
                    assert_eq!(band(d2, 1., &[0., 0., d2 * 1.1 + 1.], 2, floor, level), 1);
                }
            }
        }
    }
    #[test]
    fn normal_range_floor_and_full_distance() {
        let d2 = 2048. * 2048.;
        for (floor, v) in [(70, 2), (85, 3), (100, 3)] {
            assert_eq!(band(d2, 1. / d2, &[1.4, 3., 9.], 2, floor, NORMAL_RINGS), v);
        }
        assert_eq!(EDGES[NORMAL_RINGS as usize - 1], 256);
    }

    #[test]
    fn outer_texture_reductions_begin_beyond_two_thousand() {
        let thresholds = [1e10, 2e10, 3e10];
        for distance in [1536_f32, 1999.0, 2000.0] {
            assert_eq!(band(distance.powi(2), 1., &thresholds, 0, ALL_COSTS, 3), 3);
        }
        assert_eq!(band(2001_f32.powi(2), 1., &thresholds, 0, ALL_COSTS, 3), 0);
        assert_eq!(band(2000_f32.powi(2), 1., &thresholds, 0, ALL_COSTS, 4), 2);
    }
    #[test]
    fn strict_far_to_near_caps_at_edges_and_on_recovery() {
        let t = [1e10, 2e10, 3e10];
        for level in (0..=LAST_TEXTURE + 3).chain((0..LAST_TEXTURE + 3).rev()) {
            let mut farther_zero = true;
            for (ring, (&inner, &outer)) in EDGES
                .iter()
                .chain([0].iter())
                .zip([4096].iter().chain(EDGES.iter()))
                .enumerate()
            {
                let expected = (3 * (ring as i32 + 1) - level as i32).clamp(0, 3) as u32;
                if expected < 3 {
                    assert!(farther_zero);
                }
                for d in [
                    if inner == 0 { 0. } else { inner as f32 + 0.01 },
                    outer as f32,
                ] {
                    for scale in [0.01, 1., 100.] {
                        assert_eq!(band(d * d, scale, &t, 2, ALL_COSTS, level), expected);
                    }
                }
                farther_zero &= expected == 0;
            }
            assert_eq!(
                scale_for(level),
                [1., 0.75, 0.5, 0.25][level.saturating_sub(LAST_TEXTURE) as usize]
            );
        }
    }
    #[test]
    fn keep_last_mip_until_ring_finishes() {
        let t = [1., 2., 1e10];
        for level in 0..=3 {
            assert_eq!(
                band(2048. * 2048., 1., &t, 2, ALL_COSTS, level),
                u32::from(level < 3)
            );
        }
    }
    #[test]
    fn invalid_distances_and_scales_use_native() {
        for (d, s) in [
            (0., 0.),
            (-1., 1.),
            (2., -1.),
            (f32::NAN, 1.),
            (1., f32::INFINITY),
        ] {
            let t = [1., 2., 3.];
            assert_eq!(
                band(d, s, &t, 2, ALL_COSTS, LAST_TEXTURE),
                band(d, s, &t, 0, 0, 0)
            );
        }
    }
    #[test]
    fn amplified_distance_cannot_blur_the_closest_ring_before_its_turn() {
        let t = [100., 400., 1600.];
        for floor in [70, 85, 100, ALL_COSTS] {
            assert_eq!(band(64., 100., &t, 0, 0, 0), 0);
            assert_eq!(band(64., 100., &t, 0, floor, 0), 3);
            assert_eq!(band(1024., 100., &t, 0, floor, 0), 0);
        }
        for (steps_left, expected) in [(3, 3), (2, 2), (1, 1), (0, 0)] {
            assert_eq!(band(64., 100., &t, 0, ALL_COSTS, LAST_TEXTURE - steps_left), expected);
        }
    }

    #[test]
    fn all_costs_keeps_working_through_small_sustained_deficits() {
        let mut control = Controller {
            floor: ALL_COSTS,
            unassisted: true,
            ..Controller::default()
        };
        for _ in 0..200 {
            let previous = control.level;
            control.advance(0.99, 0, 400);
            if previous < ALL_EFFECTS {
                assert!(control.level <= (previous + 2).min(ALL_EFFECTS));
            } else {
                assert!(control.level == previous || control.level == previous + 1);
            }
        }
        assert_eq!(control.level, last_stage(ALL_COSTS));
        assert_eq!(effect_tier(ALL_COSTS, control.level), MAX_EFFECT_TIER);
        assert!(!control.armed);
        for _ in 0..32 {
            control.advance(1.0, 0, -100);
        }
        assert_eq!(control.level, last_stage(ALL_COSTS));
    }

    #[test]
    fn factor_changes_texture_timing_but_not_effects_or_the_first_band() {
        for (value, near) in [("105", 159), ("120", 1000), ("135", 1000)] {
            let mut control = Controller {
                floor: ALL_COSTS,
                unassisted: true,
                texture_curve: taper_factor(value).map(texture_curve),
                ..Controller::default()
            };
            assert_eq!(control.sample_ms(), 65);
            control.advance(0.9, 2, 400);
            assert_eq!(control.level, 0);
            control.advance(0.9, 2, 400);
            assert_eq!(control.level, 2);
            control.level = ALL_EFFECTS;
            assert_eq!(control.sample_ms(), 80);
            control.changes_wait = 1;
            control.advance(0.9, 2, 400);
            assert_eq!(control.level, ALL_EFFECTS + 1);
            control.level = ALL_EFFECTS + LAST_TEXTURE - 1;
            assert_eq!(control.sample_ms(), near);
        }
        for value in ["invalid", "100", "121", "140", ""] {
            assert_eq!(taper_factor(value), None);
        }
    }

    #[test]
    fn all_costs_tapers_through_distance_and_rechecks_before_geometry() {
        assert_eq!(TEXTURE_STEP_MS[0], 80);
        assert_eq!(TEXTURE_STEP_MS[1], 96);
        assert!(TEXTURE_STEP_MS.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(TEXTURE_STEP_MS[EDGES.len()], 1000);
        let edge = effect_limit(ALL_COSTS) + LAST_TEXTURE;
        let mut real = Controller {
            floor: ALL_COSTS,
            level: edge - 2,
            unassisted: true,
            ..Controller::default()
        };
        real.advance(0.9, 3, 0);
        assert_eq!(real.level, edge - 2);
        real.advance(0.9, 3, 0);
        assert_eq!(real.level, edge - 1);
        for _ in 0..3 {
            real.advance(0.9, 3, 0);
            assert_eq!(real.level, edge);
        }
        real.advance(0.9, 3, 0);
        assert_eq!(real.level, edge);
        real.advance(0.9, 3, 0);
        assert_eq!(real.level, edge + 1);
    }

    #[test]
    fn assist_holds_quality_at_target_and_continues_below_it() {
        let edge = effect_limit(ALL_COSTS) + DISTANT_TEXTURE_STEPS;
        let mut control = Controller {
            floor: ALL_COSTS,
            level: edge,
            ..Controller::default()
        };
        control.advance(0.8, 4, 100);
        control.advance(0.8, 4, 100);
        assert!(control.armed);
        assert_eq!(control.level, edge);
        for _ in 0..32 {
            control.advance(1.0, 6, -100);
        }
        assert_eq!(control.level, edge);
        assert!(control.armed);
        for _ in 0..200 {
            control.advance(0.94, 6, 100);
        }
        assert_eq!(control.level, last_stage(ALL_COSTS));
    }

    #[test]
    fn normal_profiles_wait_for_each_step_and_hold_their_limits() {
        for (floor, last) in [(100, 0), (85, 9), (70, 10)] {
            for unassisted in [true, false] {
                let mut control = Controller {
                    floor,
                    unassisted,
                    ..Controller::default()
                };
                for stage in 1..=last + 1 {
                    control.advance(0.8, 4, 100);
                    assert_eq!(control.level, stage - 1);
                    control.advance(0.8, 4, 100);
                    assert_eq!(control.level, stage.min(last));
                    assert_eq!(control.armed, stage > last && !unassisted);
                }
                for _ in 0..4 {
                    control.advance(1.0, 0, 100);
                }
                assert!(!control.armed);
            }
        }
    }

    #[test]
    fn normal_recovery_requires_continuous_room_for_textures() {
        let mut c = Controller {
            floor: 70,
            level: 8,
            ..Controller::default()
        };
        for _ in 0..15 {
            c.advance(1., 0, 600);
        }
        c.advance(1., 0, -1);
        for _ in 0..15 {
            c.advance(1., 0, 600);
        }
        assert_eq!(c.level, 8);
        c.advance(1., 0, 600);
        assert_eq!(c.level, 7);
    }

    #[test]
    fn reuse_is_relative_to_the_adapter_and_profile() {
        for floor in [70, 85, 100, ALL_COSTS] {
            assert_eq!(reuse_percent(floor, 0), 100);
            let mut prev = 100;
            for stage in 0..=last_stage(floor) {
                let pct = reuse_percent(floor, stage);
                assert!(pct <= prev);
                prev = pct;
            }
            assert_eq!(
                prev,
                match floor {
                    100 => 100,
                    ALL_COSTS => 0,
                    _ => 30,
                }
            );
        }
    }
}

#[cfg(test)]
mod population_tests {
    use super::*;

    fn controller(enabled: bool, level: u32) -> Controller {
        Controller {
            floor: ALL_COSTS,
            unassisted: true,
            manage_population: enabled,
            level,
            ..Controller::default()
        }
    }

    #[test]
    fn population_waits_for_outer_texture_drops_and_requires_opt_in() {
        let at = effect_limit(ALL_COSTS) + population_edge(ALL_COSTS);
        let mut near = controller(true, at - 1);
        near.advance(0.7, 6, 1024);
        near.advance(0.7, 6, 1024);
        assert_eq!(near.level, at);
        assert_eq!(near.population_step, 0);
        near.advance(0.7, 6, 1024);
        assert_eq!(near.level, at);
        assert_eq!(near.population_step, 1);
        near.advance(0.7, 6, 1024);
        assert_eq!(near.population_step, 1);

        let mut disabled = controller(false, at);
        disabled.advance(0.7, 6, 1024);
        disabled.advance(0.7, 6, 1024);
        assert_eq!(disabled.level, at + 1);
        assert_eq!(disabled.population_step, 0);
    }

    #[test]
    fn recovery_restores_closer_texture_detail_then_population() {
        let at = effect_limit(ALL_COSTS) + population_edge(ALL_COSTS);
        let mut control = controller(true, at + 1);
        control.population_step = 3;
        for _ in 0..250 {
            control.advance(1.02, 0, 1024);
            if control.level == at { break; }
        }
        assert_eq!(control.level, at);
        assert_eq!(control.population_step, 3);
        for _ in 0..200 {
            control.advance(1.02, 0, 1024);
            if control.population_step == 2 { break; }
        }
        assert_eq!(control.level, at);
        assert_eq!(control.population_step, 2);
    }
}
