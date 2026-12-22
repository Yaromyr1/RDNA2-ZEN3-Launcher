//! Display-only vocabulary shared by the two native YAO Runtime99 tracker painters.
pub(super) const ACCENT: [u8; 3] = [255, 166, 87];
pub(super) const BACKGROUND: [u8; 3] = [16, 19, 23];
pub(super) const TITLE: [u8; 3] = [25, 31, 39];
pub(super) const RULE: [u8; 3] = [48, 57, 70];
pub(super) const INK: [u8; 3] = [242, 245, 248];
pub(super) const LABEL: [u8; 3] = [193, 201, 212];
pub(super) const HITCH: [u8; 3] = [255, 112, 116];

/// The launcher's squeezerShortcut dial, rasterized from its SVG at 32 px.
pub(super) fn squeezer_icon(size: u32, mut put: impl FnMut(u32, u32, [u8; 4])) {
    const EDGE: u32 = 32;
    const DIAL: &[u8; 4096] = include_bytes!("squeezer-dial.rgba");
    for y in 0..size {
        for x in 0..size {
            let source = ((y * EDGE / size * EDGE + x * EDGE / size) * 4) as usize;
            let rgba = [DIAL[source], DIAL[source + 1], DIAL[source + 2], DIAL[source + 3]];
            if rgba[3] != 0 {
                put(x, y, rgba);
            }
        }
    }
}

pub(super) fn numeric(value: Option<f64>, decimals: usize) -> String {
    // Fixed layout, no fabricated measurements, finite and plausible display width.
    value
        .filter(|v| v.is_finite() && (0.0..=9999.0).contains(v))
        .map_or_else(|| "--".into(), |v| format!("{v:.decimals$}"))
}

#[derive(Clone, Copy)]
pub(super) enum FgRate {
    Off,
    Pending,
    // Submitted to the runtime swap chain, not physical display cadence.
    Presented(f64),
    // External provider's generated frames do not reach the runtime counter.
    Estimated(f64),
}
impl FgRate {
    pub(super) fn label(self) -> String {
        let rate = |fps: f64| numeric(Some(fps), 0);
        match self {
            Self::Off => "OFF".into(),
            Self::Pending => "--".into(),
            Self::Presented(fps) => rate(fps),
            Self::Estimated(fps) => {
                let value = rate(fps);
                if value == "--" {
                    value
                } else {
                    format!("~{value}")
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Rates {
    pub(super) fps: f64,
    pub(super) fg: FgRate,
    pub(super) low: Option<f64>,
}
impl Rates {
    pub(super) fn pending() -> Self {
        Self {
            fps: f64::NAN,
            fg: FgRate::Pending,
            low: None,
        }
    }
    pub(super) fn total(self) -> String {
        match self.fg {
            FgRate::Off => numeric(Some(self.fps), 0),
            FgRate::Pending => "--".into(),
            FgRate::Presented(g) => numeric(Some(self.fps + g), 0),
            FgRate::Estimated(g) => FgRate::Estimated(self.fps + g).label(),
        }
    }
}

#[derive(Clone)]
pub(super) struct Snapshot {
    pub(super) rates: Rates,
    pub(super) frame_ms: f64,
    pub(super) output: (u32, u32),
    pub(super) squeezer: bool,
}

impl Snapshot {
    pub(super) fn cells(&self) -> [(&'static str, String); 5] {
        [
            ("REAL FPS", numeric(Some(self.rates.fps), 0)),
            ("FG FPS", self.rates.fg.label()),
            ("TOTAL FPS", self.rates.total()),
            ("1% LOW", numeric(self.rates.low, 1)),
            (
                "FRAME TIME",
                format!("{} ms", numeric(Some(self.frame_ms), 1)),
            ),
        ]
    }
}

#[test]
fn tracker_labels_are_distinct() {
    for (fg, label, total) in [
        (FgRate::Off, "OFF", "23"),
        (FgRate::Pending, "--", "--"),
        (FgRate::Presented(7.0), "7", "30"),
        (FgRate::Estimated(23.0), "~23", "~46"),
        (FgRate::Presented(0.0), "0", "23"),
    ] {
        let c = Snapshot {
            rates: Rates {
                fps: 23.0,
                fg,
                low: Some(22.1),
            },
            frame_ms: 43.48,
            output: (1280, 720),
            squeezer: false,
        }
        .cells();
        assert_eq!(c.map(|s| s.1), ["23", label, total, "22.1", "43.5 ms"]);
    }
}
