use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub struct Hotkeys {
    pub settings: u8,
    pub performance: u8,
    pub perspective: u8,
    pub cursor: u8,
    pub vehicle_camera: u8,
    pub on_foot: u8,
}

pub fn is_mouse_button(vk: u8) -> bool {
    matches!(vk, 1 | 2 | 4 | 5 | 6)
}

const DEFAULTS: Hotkeys = Hotkeys {
    settings: 0x79,
    performance: 0x78,
    perspective: 0x76,
    cursor: 0x75,
    vehicle_camera: 0x77,
    on_foot: 0x74,
};

pub fn get() -> &'static Hotkeys {
    static KEYS: OnceLock<Hotkeys> = OnceLock::new();
    KEYS.get_or_init(|| {
        let Ok(value) = std::env::var("LARP_HOTKEYS") else {
            return DEFAULTS;
        };
        parse(&value).unwrap_or_else(|| {
            tracing::warn!("invalid or duplicate runtime hotkeys; using defaults");
            DEFAULTS
        })
    })
}

fn parse(value: &str) -> Option<Hotkeys> {
    let mut keys = DEFAULTS;
    let mut configured = 0u8;
    for entry in value.split(',') {
        let (action, key) = entry.split_once('=')?;
        let (index, slot) = match action {
            "settings" => (0, &mut keys.settings),
            "performance" => (1, &mut keys.performance),
            "perspective" => (2, &mut keys.perspective),
            "cursor" => (3, &mut keys.cursor),
            "vehicle_camera" => (4, &mut keys.vehicle_camera),
            "on_foot" => (5, &mut keys.on_foot),
            _ => return None,
        };
        let vk = if let Some(hex) = key.strip_prefix("0x") {
            u8::from_str_radix(hex, 16).ok()?
        } else {
            let number = key.strip_prefix('F')?.parse::<u8>().ok()?;
            if !(1..=24).contains(&number) { return None; }
            0x6f + number
        };
        if !(1..=0xfe).contains(&vk) || vk == 3 || configured & (1 << index) != 0 {
            return None;
        }
        configured |= 1 << index;
        *slot = vk;
    }
    let mut taken = [false; 256];
    for key in [keys.settings, keys.performance, keys.perspective, keys.cursor, keys.vehicle_camera, keys.on_foot] {
        if std::mem::replace(&mut taken[usize::from(key)], true) {
            return None;
        }
    }
    Some(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remaps_overlays_and_keeps_other_bindings() {
        let keys = parse("settings=F2,performance=F11").unwrap();
        assert_eq!((keys.settings, keys.performance, keys.cursor), (0x71, 0x7a, DEFAULTS.cursor));
    }

    #[test]
    fn rejects_conflicts_unknown_actions_and_invalid_keys() {
        assert!(parse("settings=F9").is_none());
        assert!(parse("settings=F2,settings=F3").is_none());
        assert!(parse("settings=F25").is_none());
        assert!(parse("unknown=F2").is_none());
    }

    #[test]
    fn accepts_regular_keyboard_and_mouse_buttons() {
        let keys = parse("settings=0x4B,performance=0x05,perspective=F13").unwrap();
        assert_eq!((keys.settings, keys.performance, keys.perspective), (b'K', 5, 0x7c));
        assert!(parse("settings=0x03").is_none());
        assert!(parse("settings=0x78").is_none());
    }
}
