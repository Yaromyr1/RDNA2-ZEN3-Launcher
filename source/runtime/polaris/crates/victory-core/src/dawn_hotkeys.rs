use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Performance,
    Fullscreen,
    Camera,
    Capture,
    SensitivityDown,
    SensitivityUp,
}

const BINDINGS: [(Action, &str, u8); 6] = [
    (Action::Performance, "VICTORY_DAWN_KEY_PERFORMANCE", 0x72),
    (Action::Fullscreen, "VICTORY_DAWN_KEY_FULLSCREEN", 0x7A),
    (Action::Camera, "VICTORY_DAWN_KEY_CAMERA", 0x77),
    (Action::Capture, "VICTORY_DAWN_KEY_CAPTURE", 0x78),
    (Action::SensitivityDown, "VICTORY_DAWN_KEY_SENSITIVITY_DOWN", 0xDB),
    (Action::SensitivityUp, "VICTORY_DAWN_KEY_SENSITIVITY_UP", 0xDD),
];

static TRACKER_REQUESTS: AtomicU8 = AtomicU8::new(0);

pub fn tracker_hotkey_configured() -> bool {
    static CONFIGURED: OnceLock<bool> = OnceLock::new();
    *CONFIGURED.get_or_init(|| std::env::var_os(BINDINGS[0].1).is_some())
}

pub fn queue_tracker_toggle() {
    let _ = TRACKER_REQUESTS.fetch_update(Relaxed, Relaxed, |count| Some((count + 1) % 3));
}

pub fn take_tracker_toggles() -> u8 {
    TRACKER_REQUESTS.swap(0, Relaxed)
}

pub fn action(key: u32) -> Option<Action> {
    static KEYS: OnceLock<[(Action, u8); BINDINGS.len()]> = OnceLock::new();
    let keys = KEYS.get_or_init(|| BINDINGS.map(|(action, name, default)| {
        let code = std::env::var(name).ok().and_then(|value| value.parse::<u8>().ok());
        let key = if action == Action::Performance && !tracker_hotkey_configured() {
            // Preserve F3 polling for standalone runtime use.
            0
        } else {
            code.unwrap_or(default)
        };
        (action, key)
    }));
    if key == 0 {
        return None;
    }
    keys.iter().find(|(_, bound)| u32::from(*bound) == key).map(|(action, _)| *action)
}
