//! One click, owned by the foreground title window and one rendered menu generation.
//! Window callbacks never take the settings State lock or invoke an edit.
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use larp_gpu::overlay::settings_pointer::{self, NativeSettingsPointer};

use super::{HitMap, Hit};
use super::super::State;

const READY_AGE: Duration = Duration::from_millis(225);
const DOWN_AGE: Duration = Duration::from_millis(1_500);

#[derive(Clone, Copy)]
struct Edge {
    stamp: NativeSettingsPointer,
    client: (u32, u32),
    x: i32,
    y: i32,
    at: Instant,
    input_epoch: u64,
}

#[derive(Default)]
struct Gesture {
    first: Option<Edge>,
    ready: Option<(Edge, Edge)>,
}

static GESTURE: Mutex<Gesture> = Mutex::new(Gesture { first: None, ready: None });
static DOWN_WINDOW: AtomicUsize = AtomicUsize::new(0);
static INPUT_EPOCH: AtomicU64 = AtomicU64::new(1);
static OTHER_INPUT: AtomicBool = AtomicBool::new(false);

/// Existing presenter/title callback only. A press or double-click must be
/// in a measured client area; only an owned release may be consumed outside it.
pub(crate) fn button(window: usize, open: bool, interactive: bool, message: u8, client: Option<(u32, u32)>, x: i32, y: i32) -> bool {
    if window == 0 { return false; }
    let client = client.filter(|&(w, h)| x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h);
    let is_press = matches!(message, 0 | 2);
    let first_press = if is_press {
        if !open || client.is_none() { return false; }
        DOWN_WINDOW.swap(window, Ordering::AcqRel) != window
    } else {
        if message != 1 || DOWN_WINDOW.compare_exchange(window, 0, Ordering::AcqRel, Ordering::Acquire).is_err() {
            return false;
        }
        false
    };
    let input_epoch = INPUT_EPOCH.load(Ordering::Acquire);
    let edge = client.and_then(|client| {
        if !open || !interactive || input_epoch == u64::MAX || OTHER_INPUT.load(Ordering::Acquire) {
            return None;
        }
        let stamp = settings_pointer::current()?;
        (stamp.window == window && client == (stamp.width, stamp.height))
            .then_some(Edge { stamp, client, x, y, at: Instant::now(), input_epoch })
    });
    let Ok(mut g) = GESTURE.try_lock() else {
        // The press/release pair stays owned, but contention must not leave an old
        // click eligible to dispatch from a previous gesture.
        cancel();
        return true;
    };
    if is_press {
        if first_press || message == 2 {
            // A double-click never arms another write.
            g.first = if first_press && message == 0 { edge } else { None };
        }
    } else {
        let first = g.first.take();
        if g.ready.is_none() {
            if let Some((before, after)) = first.zip(edge) {
                if before.stamp == after.stamp && before.client == after.client
                    && before.input_epoch == after.input_epoch
                    && after.at.checked_duration_since(before.at).is_some_and(|age| age <= DOWN_AGE) {
                    g.ready = Some((before, after));
                }
            }
        }
    }
    true
}

pub(super) fn cancel() {
    // This closes eligibility even if the callback is currently holding the queue mutex.
    let _ = INPUT_EPOCH.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_add(1));
    if let Ok(mut g) = GESTURE.try_lock() {
        g.first = None;
        g.ready = None;
    }
}

pub(crate) fn window_lost(window: usize) {
    let _ = DOWN_WINDOW.compare_exchange(window, 0, Ordering::AcqRel, Ordering::Acquire);
    cancel();
}

/// Preserve keyboard/pad precedence and require one clean poll after an
/// observed non-pointer input before another click can dispatch.
pub(super) fn arbitrate(quiet: bool) -> bool {
    if !quiet {
        OTHER_INPUT.store(true, Ordering::Release);
        cancel();
        return false;
    }
    if OTHER_INPUT.load(Ordering::Acquire) {
        cancel();
        OTHER_INPUT.store(false, Ordering::Release);
        return false;
    }
    true
}

pub(super) fn step(s: &mut State, hitmap: impl FnOnce(NativeSettingsPointer, &dyn Fn(&HitMap) -> Option<Hit>) -> Option<Hit>) -> bool {
    let pair = {
        let Ok(mut g) = GESTURE.try_lock() else { return false; };
        g.ready.take()
    };
    let Some((before, after)) = pair else { return false; };
    let still_current = || after.input_epoch != u64::MAX && after.input_epoch == INPUT_EPOCH.load(Ordering::Acquire)
        && !OTHER_INPUT.load(Ordering::Acquire)
        && settings_pointer::current() == Some(after.stamp)
        && super::mouse::settings_pointer_window_matches(after.stamp.window, after.client);
    if !Instant::now().checked_duration_since(after.at).is_some_and(|age| age <= READY_AGE) || !still_current() {
        return false;
    }
    let Some(hit) = hitmap(after.stamp, &|map| {
        let start = map.hit(before.x as f32, before.y as f32)?;
        (map.hit(after.x as f32, after.y as f32) == Some(start)).then_some(start)
    }) else { return false; };
    // Dispatch only on the settings poll and through the existing action owner.
    still_current() && super::pointer_action(s, hit)
}
