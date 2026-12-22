//! An unstable capture must not briefly reveal the stock phone beneath it.
use std::time::Duration;
pub(crate) const INTERACT_FOR:Duration=Duration::from_millis(700);
pub(crate) const DISPLAY_FOR:Duration=Duration::from_secs(6);
pub(crate) const START_FOR:Duration=Duration::from_secs(14);
pub(crate) fn helper_timed_out(age:Option<Duration>,ended:bool)->bool {
    match age {
        Some(age)=>age>=DISPLAY_FOR || (ended && age>=Duration::from_secs(2)),
        None=>ended,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_capture_gap_keeps_overlay_but_drops_input() {
        let age=Duration::from_secs(3);
        assert!(age>INTERACT_FOR && age<DISPLAY_FOR);
        assert!(!helper_timed_out(Some(age),false));
    }
    #[test]
    fn timeouts_and_eof_stay_bounded() {
        assert!(helper_timed_out(Some(DISPLAY_FOR),false));
        assert!(helper_timed_out(Some(Duration::from_secs(2)),true));
        assert!(helper_timed_out(None,true));
        assert!(!helper_timed_out(None,false));
    }
}
