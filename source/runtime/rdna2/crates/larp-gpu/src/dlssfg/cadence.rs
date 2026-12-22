use std::time::{Duration, Instant};

fn parse_target(s: &str) -> Option<u32> {
    s.parse::<u32>().ok().filter(|n| (10..=240).contains(n))
}
fn target() -> Option<u32> {
    static TARGET: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *TARGET.get_or_init(|| {
        std::env::var("LARP_ADAPTIVE_FG")
            .ok()
            .as_deref()
            .and_then(parse_target)
    })
}

pub(super) fn active() -> bool {
    target().is_some() || super::fixed_two_x()
}
pub(super) fn fps() -> u32 {
    target().unwrap_or(30)
}
pub(super) fn slot() -> Duration {
    Duration::from_secs(1) / fps()
}

pub(super) const BREAK: Duration = Duration::from_millis(105);
#[cfg(test)]
const SLOT: Duration = Duration::from_nanos(33_333_333);

// Every real picture owns a slot. Keep enough lead to survive a repeat
// of a recent long render, then decay it slowly to avoid chasing jitter.
// No generated frame is scheduled unless it fills a vacant slot.
#[derive(Default)]
pub(super) struct Cadence {
    next: Option<Instant>,
    peak: Duration,
    filtered: Duration,
    period: Duration,
    eligible: bool,
    pub(super) real_only: bool,
}

impl Cadence {
    pub(super) fn period(&self) -> Duration { self.period }

    /// Keep one real and at most one midpoint per render interval.
    /// A cut or long render primes history with a real picture.
    pub(super) fn plan_double(
        &mut self, now: Instant, step: Duration, reset: bool, render_period: Duration,
    ) -> (u32, Instant) {
        if reset || self.next.is_none() || step > BREAK {
            self.filtered = render_period;
            self.period = render_period / 2;
            self.next = Some(now + self.period);
            return (0, now);
        }

        self.filtered = (self.filtered * 3 + step) / 4;
        self.period = self.filtered.max(Duration::from_millis(4)) / 2;
        let start = self.next.unwrap_or(now).clamp(now, now + self.period);
        self.next = Some(start + self.period * 2);
        (1, start)
    }

    pub(super) fn plan(&mut self, now: Instant, step: Duration, reset: bool) -> (u32, Instant) {
        self.plan_at(now, step, reset, slot())
    }

    fn plan_at(
        &mut self,
        now: Instant,
        step: Duration,
        reset: bool,
        slot: Duration,
    ) -> (u32, Instant) {
        // Scale the 30 Hz reserve with the selected rate. Keep a ceiling
        // on lookahead for low caps and the same hard cut for long stalls.
        let scaled = |us: u64| {
            Duration::from_nanos((slot.as_nanos() as u64 * us * 30 + 500_000) / 1_000_000)
        };
        let next = self.next.unwrap_or(now);
        if reset || self.next.is_none() || step > BREAK {
            self.peak = scaled(46000);
            self.filtered = Duration::ZERO;
            self.period = slot;
            self.eligible = false;
            let start = now + scaled(18000).min(Duration::from_millis(30));
            self.next = Some(start + slot);
            return (0, start);
        }

        // At most one insertion per two real pictures. Below two thirds
        // of the requested rate, spread the available pictures evenly.
        // Smooth render time to avoid alternating long and short slots.
        self.filtered = if self.filtered.is_zero() { step } else {
            (self.filtered * 7 + step) / 8
        };
        self.period = slot.max(self.filtered * 2 / 3);
        let slot = self.period;
        // A busy camera turn can produce several late real frames in a
        // row. Keep the measured peak for longer and allow an eligible
        // insertion a little earlier, before the next slot is overdue.
        // Never queue an extra real frame or spend credit at the cap.
        self.peak = self.peak.saturating_sub(scaled(500)).max(step);
        let reserve = self.peak.saturating_sub(slot).clamp(
            scaled(11000).min(Duration::from_millis(16)),
            scaled(25000).min(Duration::from_millis(30)),
        ).max(self.filtered.saturating_sub(slot) + Duration::from_micros(350));
        // A prolonged stall cannot be covered with interpolation. Rephase
        // instead of sending multiple late pictures in a burst.
        let start = if now > next + scaled(6000) { now } else { next };
        // When the game stays at the cap, gently give back any extra lead.
        let start = if step <= slot + scaled(350)
            && self.peak < scaled(39000)
            && start > now + scaled(20000)
        {
            start - scaled(400)
        } else {
            start
        };
        // No credit can accumulate during fast gameplay. Start with two
        // real frames, then require another real-only interval after any
        // insertion, even across an abrupt change of render rate.
        let count = u32::from(!self.real_only && self.eligible && step > slot + Duration::from_nanos(1)
            && start < now + reserve);
        self.eligible = count == 0;
        self.next = Some(start + slot * (count + 1));
        (count, start)
    }
}

pub(super) fn spacing(interval: Duration) -> Duration {
    interval.mul_f32(0.37).min(Duration::from_millis(19))
}

// The phase of CPU submissions can be almost a full render ahead of
// the GPU. Follow the completion fence separately, without feeding the
// display delay back into the real/insert count. Release lead slowly
// so the next completed pair cannot arrive as a burst.
#[derive(Default)]
pub(super) struct DisplayClock {
    lead: Duration,
    grace: Duration,
    last: Option<Instant>,
    nominal: Option<Instant>,
}

impl DisplayClock {
    pub(super) fn deadline(&self, nominal: Instant, period: Duration) -> Instant {
        // The planner rephases after a late render. Spend the reserve
        // first instead of adding the rephase to the GPU delay again.
        let Some(prev) = self.last else { return nominal + self.lead };
        let slip = self.nominal.map_or(Duration::ZERO, |n| nominal.saturating_duration_since(n + period));
        let at = nominal + self.lead.saturating_sub(slip);
        at.max(prev + period * 9 / 10)
    }

    pub(super) fn poll(&mut self, nominal: Instant, now: Instant, period: Duration, ready: bool) -> bool {
        let limit = (period * 3).min(Duration::from_millis(78));
        if now < self.deadline(nominal, period) { return false; }
        let late = now.saturating_duration_since(nominal);
        if !ready && late < limit {
            // On a rephase, roll the nominal reference forward so a
            // repeated readiness probe doesn't subtract the slip twice.
            // A recurring slow render should not have to buy back the same
            // margin every cycle. Hold briefly, then ease back to normal.
            self.grace = Duration::from_millis(1000);
            self.nominal = nominal.checked_sub(period);
            self.lead = (late + Duration::from_micros(450)).min(limit);
            return false;
        }
        self.lead = self.deadline(nominal, period).saturating_duration_since(nominal).min(limit);
        self.last = Some(now);
        self.nominal = Some(nominal);
        // Keep the grid anchored through OS jitter. An occasional long
        // wake should not permanently move every subsequent deadline.
        let release = if self.lead > period * 3 / 2 || self.grace.is_zero() {
            period / 100
        } else {
            // Keep probing at a slow rate even when the last peak just fit.
            // A flat hold followed by a fast release causes a second hitch.
            period / 500
        };
        self.grace = self.grace.saturating_sub(period);
        self.lead = self.lead.saturating_sub(release);
        true
    }
}

#[cfg(test)]
mod display_tests {
    use super::*;
    #[test]
    fn follow_completion_without_charging_the_producer() {
        let mut clock = DisplayClock::default();
        let start = Instant::now();
        let mut t = start;
        let mut last = None;
        for i in 0..300 {
            let at = start + SLOT * i;
            let ready = at + Duration::from_millis(if i < 100 { [10, 47, 18][i as usize % 3] } else { 0 });
            loop {
                t = t.max(clock.deadline(at, SLOT));
                if clock.poll(at, t, SLOT, t >= ready) { break; }
                t += Duration::from_micros(100);
            }
            assert!(t >= ready);
            if let Some(prev) = last {
                assert!(t >= prev + SLOT * 4 / 5);
                if i > 4 { assert!(t <= prev + SLOT + Duration::from_millis(2)); }
            }
            last = Some(t);
        }
        assert_eq!(clock.lead, Duration::ZERO);
    }
    #[test]
    fn delayed_submission_spends_reserve_only_once() {
        let mut c = DisplayClock::default();
        let at = Instant::now();
        assert!(!c.poll(at, at + Duration::from_millis(44), SLOT, false));
        let ready = at + Duration::from_millis(45);
        assert!(c.poll(at, ready, SLOT, true));
        let late = at + SLOT + Duration::from_millis(22);
        let goal = c.deadline(late, SLOT);
        assert!(goal <= ready + SLOT && goal >= ready + SLOT * 9 / 10);
        assert!(!c.poll(late, goal, SLOT, false));
        assert!(c.deadline(late, SLOT) > goal);
        assert!(c.poll(late, goal + Duration::from_millis(1), SLOT, true));
        assert!(c.lead < Duration::from_millis(24));
    }


    #[test]
    fn recurring_gpu_peak_does_not_create_a_sawtooth() {
        let mut clock = DisplayClock::default();
        let start = Instant::now();
        let mut prev = start;
        let mut worst = Duration::ZERO;
        let mut off_grid = 0;
        for i in 0..600 {
            let nominal = start + SLOT * i;
            let ready = nominal + Duration::from_millis(if i % 12 == 0 { 43 } else { 28 });
            let mut now = clock.deadline(nominal, SLOT);
            while !clock.poll(nominal, now, SLOT, now >= ready) {
                now = clock.deadline(nominal, SLOT);
            }
            assert!(now >= ready && now <= nominal + Duration::from_millis(44));
            if i > 12 {
                let err = (now - prev).abs_diff(SLOT);
                worst = worst.max(err);
                off_grid += u32::from(err > Duration::from_millis(1));
            }
            prev = now;
        }
        println!("recurring peak worst error {worst:?}, over 1ms {off_grid}");
        assert!(worst < Duration::from_millis(1));
    }
    #[test]
    fn spare_time_is_returned_after_one_slow_frame() {
        for hz in [10, 30, 33, 37, 40, 60, 120, 240] {
            let period = Duration::from_secs(1) / hz;
            let start = Instant::now();
            let mut c = DisplayClock::default();
            assert!(!c.poll(start, start, period, false));
            let at = c.deadline(start, period);
            assert!(c.poll(start, at, period, true));
            for i in 1..=hz * 2 {
                let nominal = start + i * period;
                let due = c.deadline(nominal, period);
                assert!(due >= nominal && due <= nominal + Duration::from_micros(450));
                assert!(c.poll(nominal, due, period, true));
            }
            assert_eq!(c.lead, Duration::ZERO);
        }
    }

    #[test]
    fn never_block_on_a_wedged_fence() {
        let mut clock = DisplayClock::default();
        let at = Instant::now();
        assert!(!clock.poll(at, at, SLOT, false));
        assert!(clock.poll(at, at + Duration::from_millis(78), SLOT, false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_rates() {
        for bad in ["0", "9", "241", "bad", "30.1", ""] {
            assert!(parse_target(bad).is_none());
        }
        for hz in [
            10, 20, 24, 27, 30, 31, 35, 37, 40, 45, 50, 60, 75, 90, 120, 144, 165, 240,
        ] {
            assert_eq!(parse_target(&hz.to_string()), Some(hz));
            let period = Duration::from_secs(1) / hz;
            for fps in [hz, (hz - 3).max(10), (hz / 2).max(10), (hz / 3).max(10)] {
                let mut now = Instant::now();
                let mut c = Cadence::default();
                c.plan_at(now, period, true, period);
                let mut generated = 0;
                let dt = Duration::from_secs(1) / fps;
                for _ in 0..fps * 10 {
                    now += dt;
                    let (n, first) = c.plan_at(now, dt, false, period);
                    assert!(n <= 1 && first <= now + period.max(dt) * 3);
                    generated += n;
                }
                let expected = ((hz - fps) * 10).min(5 * fps);
                assert!(
                    generated.abs_diff(expected) <= 2,
                    "{hz} target {fps} real {generated} generated wanted {expected}"
                );
                if hz == fps {
                    assert_eq!(generated, 0);
                }
            }
        }
    }

    #[test]
    fn no_banking_after_fast_frames_or_cuts() {
        for hz in [10, 24, 30, 37, 60, 120, 240] {
            let mut c = Cadence::default();
            let mut now = Instant::now();
            let (mut real, mut generated, mut last) = (0, 0, 0);
            for i in 0..10000 {
                let step = Duration::from_millis([8, 9, 17, 32, 60, 88, 92, 55, 57, 100, 71, 43, 200][i % 13]);
                now += step;
                let reset = i % 97 == 0;
                let (n, _) = c.plan_at(now, step, reset, Duration::from_secs(1) / hz);
                if reset || step > BREAK {
                    assert_eq!(n, 0);
                    real = 0;
                    generated = 0;
                }
                assert!(n + last <= 1);
                generated += n;
                assert!(2 * generated <= real);
                real += 1;
                last = n;
            }
        }
    }

    #[test]
    fn evenly_spaced_below_cap() {
        for fps in [10, 12, 15, 17, 18, 19, 20] {
            let mut now = Instant::now();
            let mut c = Cadence::default();
            let dt = Duration::from_secs(1) / fps;
            let mut prev = now;
            for i in 0..600 {
                now += dt;
                let (n, at) = c.plan_at(now, dt, i == 0, SLOT);
                if i > 10 {
                    assert!((at-prev).abs_diff(dt * 2 / 3) < Duration::from_micros(20), "{fps} {i} {:?}",at-prev);
                }
                prev = at + c.period() * n;
            }
        }
    }

    #[test]
    fn squeeze_switch_preserves_insertion_limit() {
        for fps in [10, 30, 37, 60, 120, 240] {
            let mut now = Instant::now();
            let mut c = Cadence::default();
            let slot = Duration::from_secs(1) / fps;
            let step = (slot * 2).min(Duration::from_millis(100));
            let mut previous = 0;
            let mut total = 0;
            for sample in 0..500 {
                now += step;
                c.real_only = sample % 80 < 30;
                let (n, _) = c.plan_at(now, step, sample % 147 == 0, slot);
                if c.real_only || sample % 147 == 0 { assert_eq!(n, 0); }
                assert!(previous + n <= 1);
                previous = n;
                total += n;
            }
            if fps > 10 { assert!(total > 40); }
            assert!(total <= 250);
        }
    }

    #[test]
    fn real_first() {
        for fps in [10, 12, 15, 18, 20, 22, 23, 24, 25, 26, 27, 28, 29, 30] {
            let mut now = Instant::now();
            let mut c = Cadence::default();
            let (_, mut last) = c.plan(now, SLOT, true);
            let mut inserts = 0;
            for _ in 0..fps * 10 {
                let dt = Duration::from_secs_f64(1.0 / fps as f64);
                now += dt;
                let (n, start) = c.plan(now, dt, false);
                inserts += n;
                assert!(n <= 1);
                assert!(start + Duration::from_micros(400) >= last + SLOT);
                last = start + c.period() * n;
                assert!(last <= now + c.period() * 2 + Duration::from_millis(5));
            }
            println!("{fps} real + {:.1} generated", inserts as f64 / 10.0);
            assert!(inserts.abs_diff((300 - fps * 10).min(5 * fps)) <= 2);
            if fps == 30 {
                assert_eq!(inserts, 0);
            }
        }
    }

    #[test]
    fn camera_burst_holds_phase_with_the_same_insert_count() {
        // End-of-submission intervals in microseconds from the city sweep.
        let mut now = Instant::now();
        let mut c = Cadence::default();
        let (_, mut last) = c.plan_at(now, SLOT, true, SLOT);
        let mut slips = 0;
        let mut inserts = 0;
        for us in [
            49251, 44402, 53002, 43120, 40369, 38180, 42158, 57374, 48758,
            47095, 44353, 43627, 47682, 46368, 46125, 46727, 44327, 47253, 44439,
        ] {
            let dt = Duration::from_micros(us);
            now += dt;
            let (n, first) = c.plan_at(now, dt, false, SLOT);
            slips += u32::from(first > last + SLOT);
            inserts += n;
            assert!(first >= last + SLOT);
            last = first + SLOT * n;
            assert!(last <= now + 2 * SLOT);
        }
        assert_eq!(inserts, 7);
        assert!(slips <= 1, "{slips} missed slots");
    }

    #[test]
    fn dips_covered_and_no_accumulated_latency() {
        let mut now = Instant::now();
        let mut c = Cadence::default();
        let (_, mut last) = c.plan(now, SLOT, true);
        for dt in [34, 39, 43, 34, 51, 37, 35, 42, 55, 35]
            .into_iter()
            .cycle()
            .take(1000)
        {
            let step = Duration::from_millis(dt);
            now += step;
            let (n, first) = c.plan(now, step, false);
            assert_eq!(first, last + SLOT);
            last = first + SLOT * n;
            assert!(last <= now + c.period() * 2 + Duration::from_millis(5));
        }
    }

    #[test]
    fn resets_dont_interpolate_or_repay_stalls() {
        let mut c = Cadence::default();
        let mut now = Instant::now();
        for (ms, cut) in [(41, true), (60, true), (500, false)] {
            now += Duration::from_millis(ms);
            assert_eq!(
                c.plan(now, Duration::from_millis(ms), cut),
                (0, now + Duration::from_millis(18))
            );
        }
    }
}




#[cfg(test)]
#[test]
fn fixed_two_x_emits_one_midpoint_and_recovers_after_gaps() {
    for fps in [10, 24, 30, 60, 120, 240] {
        let mut cadence = Cadence::default();
        let step = Duration::from_secs(1) / fps;
        let start = Instant::now();
        let mut last_real = start;
        assert_eq!(cadence.plan_double(start, step, true, step), (0, start));
        for i in 1..120 {
            let now = start + step * i;
            let (count, due) = cadence.plan_double(now, step, false, step);
            assert_eq!(count, 1);
            assert!(due > last_real);
            assert_eq!(cadence.period(), step / 2);
            last_real = due + cadence.period();
        }
        let resumed = start + step * 120 + BREAK;
        assert_eq!(cadence.plan_double(resumed, BREAK + step, false, step), (0, resumed));
        assert_eq!(cadence.plan_double(resumed + step, step, false, step).0, 1);
    }
}
