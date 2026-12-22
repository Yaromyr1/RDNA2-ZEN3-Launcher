use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Progress {
    pub fraction: Option<u16>,
    pub seconds: Option<u64>,
}

pub(crate) fn fraction(done: u64, remaining: u64) -> Option<u16> {
    let total = done as u128 + remaining as u128;
    (total > 0).then(|| ((done as u128 * 1000) / total) as u16)
}

#[derive(Default)]
pub(crate) struct Estimate {
    sample: Option<(Instant, u64)>,
    rate: Option<f64>,
    last_change: Option<Instant>,
}

impl Estimate {
    pub(crate) fn update(&mut self, now: Instant, ready: bool, done: u64, left: u64) -> Progress {
        if !ready || self.sample.is_some_and(|(_, n)| n > done) {
            *self = Self::default();
        }
        if !ready || (done == 0 && left == 0) {
            return Progress::default();
        }
        let (when, n) = *self.sample.get_or_insert((now, done));
        let elapsed = now.saturating_duration_since(when);
        if elapsed >= Duration::from_millis(650) {
            let rate = (done - n) as f64 / elapsed.as_secs_f64();
            self.sample = Some((now, done));
            if rate > 0.0 {
                self.last_change = Some(now);
                self.rate = Some(self.rate.map_or(rate, |old| old * 0.45 + rate * 0.55));
            }
        }
        if self.last_change.is_some_and(|t| now.saturating_duration_since(t) >= Duration::from_secs(3)) {
            self.rate = None;
        }
        let seconds = if left == 0 { Some(0) } else {
            self.rate.map(|r| (left as f64 / r).ceil() as u64)
        };
        Progress { fraction: fraction(done, left), seconds }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_queue() {
        assert_eq!(fraction(0,0), None);
        assert_eq!(fraction(u64::MAX, u64::MAX), Some(500));
        assert_eq!(fraction(99999,1), Some(999));
        let mut estimator = Estimate::default();
        let t = Instant::now();
        let mut at = |s,ready,d,l| estimator.update(t+Duration::from_secs(s),ready,d,l);
        assert_eq!(at(0,false,100,1).fraction,None);
        assert_eq!(at(1,true,100,900).seconds,None);
        assert_eq!(at(2,true,200,800).seconds,Some(8));
        assert_eq!(at(3,true,300,1200).fraction,Some(200));
        assert_eq!(at(7,true,300,1200).seconds,None);
        assert_eq!(at(8,true,1500,0).seconds,Some(0));
        assert_eq!(at(9,true,1,2).seconds,None);
    }
}
