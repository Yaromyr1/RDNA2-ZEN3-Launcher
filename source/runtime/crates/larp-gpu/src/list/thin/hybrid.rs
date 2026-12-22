use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static WINDOW: AtomicU32 = AtomicU32::new(0);
static TRIGGER: AtomicU32 = AtomicU32::new(0);
static STATE: Mutex<Gate> = Mutex::new(Gate::new());

pub(super) fn init() {
    if let Some(ms) = std::env::var("YAO_AIM_TRANSLATION_MS").ok()
        .and_then(|s| s.parse::<u32>().ok()).filter(|v| (100..=3000).contains(v))
    {
        WINDOW.store(ms, Relaxed);
        tracing::info!(ms, "hybrid translation enabled");
    }
}

pub(crate) fn input(value: f32) {
    if WINDOW.load(Relaxed) != 0 {
        TRIGGER.store((value.clamp(0., 1.) * 255.).round() as u32, Relaxed);
    }
}

struct Gate {
    held: bool,
    until: Option<Instant>,
}

impl Gate {
    const fn new() -> Self {
        Self { held: false, until: None }
    }

    fn inline(&mut self, now: Instant, level: u32, window: Duration) -> bool {
        // A held trigger must not keep translation on the recording threads.
        if level >= 96 && !self.held {
            self.held = true;
            self.until = Some(now + window);
        } else if level <= 40 {
            self.held = false;
        }
        self.until.is_some_and(|end| now < end)
    }
}

pub(super) fn frame(now: Instant) {
    let ms = WINDOW.load(Relaxed);
    if ms == 0 { return; }
    let level = TRIGGER.load(Relaxed);
    let mut gate = STATE.lock().unwrap_or_else(|err| err.into_inner());
    let workers = !gate.inline(now, level, Duration::from_millis(ms.into()));
    if super::DEFERRING.swap(workers, Relaxed) != workers {
        tracing::info!(workers, level, "hybrid translation change");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_and_rearmed() {
        let mut g = Gate::new();
        let start = Instant::now();
        let mut sample = |t, v| g.inline(start + Duration::from_millis(t), v, Duration::from_millis(1700));
        assert!(!sample(0, 0));
        assert!(sample(1, 120));
        assert!(sample(500, 60));
        assert!(sample(1500, 255));
        assert!(!sample(1701, 255));
        assert!(!sample(2000, 0));
        assert!(sample(2100, 255));
        assert!(sample(2200, 0));
        assert!(sample(2300, 255));
        assert!(sample(3900, 255));
        assert!(!sample(4000, 255));
    }
}
