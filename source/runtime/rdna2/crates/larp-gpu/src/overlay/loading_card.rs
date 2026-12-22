//! The orange RX 6000 native loading card. This is a picture only, not an input surface.
use super::{Painter, font};
use std::sync::Arc;
pub(super) mod usage;
pub(crate) mod progress;
pub(super) mod system_usage;
pub(super) mod core_pages;

const ORANGE: [u8; 4] = [248, 133, 50, 255];
const HIGHLIGHT: [u8; 4] = [255, 166, 87, 255];
const BACK: [u8; 4] = [16, 19, 23, 255];
const EDGE: [u8; 4] = [48, 57, 70, 255];
const TILE: [u8; 4] = [25, 31, 39, 255];
const WHITE: [u8; 4] = [242, 245, 248, 255];
const SOFT: [u8; 4] = [172, 183, 197, 255];
const GRID_W: u32 = 1_000;
const GRID_H: u32 = 440;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    Menu,
    RenderPhases,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Activity {
    pub stage: Stage,
    pub progress: progress::Progress,
    pub shader_queries: (u64, u64),
    pub pipeline_retirements: u64,
    pub pipeline_pending: u64,
    // Distinct positive receipts for this process, never completion/loaded totals.
    pub warm_shader_cache_returns: Option<u64>,
    pub warm_pipeline_any_blob_accepts: Option<u64>,
    pub warm_pipeline_file_accepts: Option<u64>,
    pub warm_pipeline_blob_skips: Option<u64>,
}

pub(super) fn painter(activity: Activity, usage: usage::View) -> Painter {
    // Build labels on the existing startup progress worker, not during drawing.
    let prepared = PreparedUsage::new(usage);
    let shaders = WorkReadout::new("Cache returns", activity.warm_shader_cache_returns,
        Some(format!("Cache queries: {} hit, {} miss", count(activity.shader_queries.0), count(activity.shader_queries.1))));
    let pipelines = WorkReadout::pipelines(activity);
    Arc::new(move |width, height| paint(activity, &prepared, &shaders, &pipelines, width, height))
}

fn dimensions(width: u32, height: u32) -> Option<(u32, u32)> {
    if width < 640 || height < 360 {
        return None;
    }
    let w = ((u64::from(width) * 76 / 100).min(1_600)) as u32;
    let h = (w * GRID_H / GRID_W).min(height / 2);
    Some((w, h))
}

struct Card {
    w: u32,
    h: u32,
    pixels: Vec<[u8; 4]>,
}

impl Card {
    fn fill(&mut self, x: u32, y: u32, w: u32, h: u32, colour: [u8; 4]) {
        let to_x = |v: u32| v.min(GRID_W) * self.w / GRID_W;
        let to_y = |v: u32| v.min(GRID_H) * self.h / GRID_H;
        let left = to_x(x) as usize;
        let right = to_x(x.saturating_add(w)) as usize;
        let width = self.w as usize;
        for line in to_y(y) as usize..to_y(y.saturating_add(h)) as usize {
            let offset = line * width;
            self.pixels[offset + left..offset + right].fill(colour);
        }
    }

    fn text(&mut self, x: u32, y: u32, to: u32, height: u32, text: &str, colour: [u8; 4]) {
        let mut at = x * self.w / GRID_W;
        let top = y * self.h / GRID_H;
        let end = (to * self.w / GRID_W).min(self.w);
        let chars = text.len() as u32;
        let available = end.saturating_sub(at);
        let advance_for = |h: u32| (h * 10 / 18).max(1) + (h / 10).max(1);
        let mut h = (height * self.h / GRID_H).max(1);
        while h > 1 && advance_for(h).saturating_mul(chars) > available {
            h -= 1;
        }
        let w = (h * 10 / 18).max(1);
        let advance = w + (h / 10).max(1);
        for c in text.chars() {
            if at + w > end {
                break;
            }
            if c != ' ' {
                let glyph = font::glyph(if c.is_ascii_graphic() { c } else { '-' });
                for gy in 0..h.min(self.h.saturating_sub(top)) {
                    let sample_y = (gy * 18 / h) as usize;
                    let row = (top + gy) as usize * self.w as usize + at as usize;
                    for gx in 0..w {
                        if glyph[sample_y][(gx * 10 / w) as usize] {
                            self.pixels[row + gx as usize] = colour;
                        }
                    }
                }
            }
            at += advance;
        }
    }
}

// Limit display width without turning a large u64 into an exact narrower value.
fn count(n: u64) -> String {
    if n <= 999_999_999 { n.to_string() } else { "999999999+".to_owned() }
}

struct WorkReadout {
    result: String,
    jobs: Option<String>,
    detail: Option<String>,
    observed_evidence: bool,
}

impl WorkReadout {
    fn new(name: &str, value: Option<u64>, detail: Option<String>) -> Self {
        let value = value.filter(|&n| n != 0);
        let result = match value {
            Some(amount) => format!("{name}: {} this run", count(amount)),
            None => format!("{name}: --"),
        };
        Self { result, jobs: None, detail, observed_evidence: value.is_some() }
    }

    fn pipelines(activity: Activity) -> Self {
        let file = activity.warm_pipeline_file_accepts.filter(|&n| n != 0);
        let skips = activity.warm_pipeline_blob_skips.filter(|&n| n != 0);
        let detail = (file.is_some() || skips.is_some()).then(|| format!(
            "File PSOs {} | Skips {}",
            file.map_or_else(|| "--".to_owned(), count),
            skips.map_or_else(|| "--".to_owned(), count),
        ));
        let observed_secondary = detail.is_some();
        let mut row = Self::new("Blob accepts", activity.warm_pipeline_any_blob_accepts, detail);
        // Queue retirements and pending jobs are independent of these cache
        // receipts, and are never a progress numerator or denominator here.
        row.jobs = Some(format!("Processed {}  Pending {}",
            count(activity.pipeline_retirements), count(activity.pipeline_pending)));
        row.observed_evidence |= observed_secondary;
        row
    }
}

fn paint_work_row(card: &mut Card, x: u32, to: u32, title: &str, row: &WorkReadout, value: Option<u16>) {
    card.text(x, 230, to, 19, title, WHITE);
    card.text(x, 253, to, 27, &row.result, HIGHLIGHT);
    if let Some(jobs) = &row.jobs {
        card.text(x, 283, to, 16, jobs, SOFT);
    }
    if let Some(detail) = &row.detail {
        card.text(x, 302, to, 16, detail, SOFT);
    }
    let label_x = to - 83;
    let rail_width = label_x - x - 12;
    card.fill(x, 322, rail_width, 6, EDGE);
    if let Some(v) = value {
        card.fill(x, 322, rail_width * u32::from(v) / 1000, 6, HIGHLIGHT);
        card.text(label_x, 315, to, 15, &percent(v), WHITE);
    } else {
        card.text(label_x, 315, to, 15, "Waiting", SOFT);
    }
}

fn paint(activity: Activity, usage: &PreparedUsage, shaders: &WorkReadout, pipelines: &WorkReadout, width: u32, height: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    let (w, h) = dimensions(width, height)?;
    let mut card = Card { w, h, pixels: vec![BACK; (w * h) as usize] };
    card.fill(0, 0, GRID_W, 6, ORANGE);
    card.fill(0, GRID_H - 2, GRID_W, 2, EDGE);
    card.text(34, 23, 250, 29, "YAO", HIGHLIGHT);
    card.fill(807, 18, 159, 34, TILE);
    card.text(823, 25, 958, 20, "RX 6000", HIGHLIGHT);
    card.text(34, 62, 968, 48, "Preparing the game", WHITE);
    card.text(35, 122, 968, 20, match activity.stage {
        Stage::Menu => "Preparing startup pipelines",
        Stage::RenderPhases => "Finishing render phases",
    }, SOFT);

    let progress = activity.progress;
    let label = progress.fraction.map_or_else(|| "Counting pipeline jobs".to_owned(),
        |v| format!("Queue progress  {}", percent(v)));
    let eta = match progress.seconds {
        None => "ETA estimating".to_owned(),
        Some(0) => "Finalizing".to_owned(),
        Some(n) if n >= 3600 => format!("ETA {}h {}m", n / 3600, n / 60 % 60),
        Some(n) => format!("ETA {}m {:02}s", n / 60, n % 60),
    };
    card.text(35, 162, 650, 22, &label, WHITE);
    card.text(730, 162, 967, 22, &eta, WHITE);
    card.fill(34, 190, 932, 11, EDGE);
    if let Some(v) = progress.fraction {
        card.fill(34, 190, 932 * u32::from(v) / 1000, 11, ORANGE);
    }

    card.fill(34, 218, 457, 113, TILE);
    card.fill(509, 218, 457, 113, TILE);
    paint_work_row(&mut card, 50, 480, "Shader cache hit rate", shaders, progress::fraction(activity.shader_queries.0, activity.shader_queries.1));
    paint_work_row(&mut card, 525, 953, "Pipeline queue", pipelines, progress.fraction);

    draw_usage(&mut card, usage);
    card.text(35, 423, 965, 13, "Usage is marked last or unavailable when no current matched sample exists.", SOFT);
    Some((w, h, card.pixels))
}

const LAST_FILL: [u8; 4] = [154, 106, 73, 255];

fn fill_colour(age: usage::Age) -> [u8; 4] {
    if age == usage::Age::Last { LAST_FILL } else { ORANGE }
}

fn suffix(age: usage::Age) -> &'static str {
    if age == usage::Age::Last { " (last)" } else { "" }
}

fn percent(n: u16) -> String {
    format!("{}.{:01}%", n / 10, n % 10)
}

fn gib(n: u64) -> String {
    let tenth = (u128::from(n) * 10 + (1u128 << 29)) / (1u128 << 30);
    format!("{}.{:01}", tenth / 10, tenth % 10)
}

fn track(card: &mut Card, rect: (u32, u32, u32, u32), value: Option<u16>, age: usage::Age) {
    let (x, y, w, h) = rect;
    card.fill(x, y, w, h, EDGE);
    if let Some(value) = value {
        card.fill(x, y, (w * u32::from(value)).div_euclid(1_000), h, fill_colour(age));
    }
}

fn solid_px(card: &mut Card, x: u32, y: u32, w: u32, h: u32, colour: [u8; 4]) {
    let stride = card.w as usize;
    let left = x.min(card.w) as usize;
    let right = x.saturating_add(w).min(card.w) as usize;
    for yy in y.min(card.h)..y.saturating_add(h).min(card.h) {
        let base = yy as usize * stride;
        card.pixels[base + left..base + right].fill(colour);
    }
}

fn square(card: &mut Card, column: u32, row: u32, value: u16, age: usage::Age) {
    let x = (50 + 32 * column) * card.w / GRID_W;
    let y = (371 + 22 * row) * card.h / GRID_H;
    // Equal physical sides even where the card's logical grid is squeezed.
    let side = (24 * card.w / GRID_W).min(19 * card.h / GRID_H);
    solid_px(card, x, y, side, side, EDGE);
    if side < 4 {
        return;
    }
    let inner = side - 2;
    solid_px(card, x + 1, y + 1, inner, inner, BACK);
    let height = inner * u32::from(value) / 1_000;
    solid_px(card, x + 1, y + side - 1 - height, inner, height, fill_colour(age));
}

// No numeric height here: an outline with a center dash is not an idle (0%) fill.
fn unknown_core_square(card: &mut Card, column: u32, row: u32) {
    let x = (50 + 32 * column) * card.w / GRID_W;
    let y = (371 + 22 * row) * card.h / GRID_H;
    let side = (24 * card.w / GRID_W).min(19 * card.h / GRID_H);
    solid_px(card, x, y, side, side, EDGE);
    if side >= 4 {
        solid_px(card, x + 1, y + 1, side - 2, side - 2, BACK);
        solid_px(card, x + side / 4, y + side / 2, (side / 2).max(1), 1, SOFT);
    }
}

struct PreparedUsage {
    view: usage::View,
    core_label: Option<String>,
    system_cpu: Option<String>,
    topology_labels: Option<(String, String)>,
    gpu: String,
    ram: String,
}

impl PreparedUsage {
    fn new(view: usage::View) -> Self {
        let core_label = view.cpu.data().map(|page| {
            format!("CPU cores {}-{} / {}{}", page.first + 1, page.first + page.len, page.total, suffix(view.cpu.age()))
        });
        let system_cpu = view.system_cpu.data().map(|cpu| format!("System CPU: {}{}", percent(cpu), suffix(view.system_cpu.age())));
        let topology_labels = view.topology_core_count.data().map(|total| {
            let aggregate = system_cpu.as_deref().unwrap_or("System CPU: --");
            let topology = format!("{total} PHYSICAL CORES UNMEASURED{}", suffix(view.topology_core_count.age()));
            (format!("{aggregate}  |  {topology}"), topology)
        });
        let gpu = format!("GPU engine: {}{}", view.gpu.data().map_or_else(|| "--".to_owned(), percent), suffix(view.gpu.age()));
        let ram = view.ram.data().map_or_else(|| "System RAM: --".to_owned(), |(used, total)| {
            format!("System RAM: {} / {} GiB{}", gib(used), gib(total), suffix(view.ram.age()))
        });
        Self { view, core_label, system_cpu, topology_labels, gpu, ram }
    }
}

fn draw_usage(card: &mut Card, prepared: &PreparedUsage) {
    let view = prepared.view;
    card.fill(34, 339, 550, 78, TILE);
    card.fill(600, 339, 366, 78, TILE);

    if let (Some(page), Some(label)) = (view.cpu.data(), &prepared.core_label) {
        let age = view.cpu.age();
        card.text(50, 351, 570, 18, label, WHITE);
        for (i, &value) in page.values[..page.len].iter().enumerate() {
            square(card, (i % 16) as u32, (i / 16) as u32, value, age);
        }
    } else if let (Some(total), Some((combined, topology))) = (view.topology_core_count.data(), &prepared.topology_labels) {
        if usize::from(total) <= core_pages::CORES_PER_PAGE {
            card.text(50, 351, 570, 16, combined, WHITE);
            for i in 0..u32::from(total) {
                unknown_core_square(card, i % 16, i / 16);
            }
        } else {
            // Counts still describe the whole topology, not a partial 32-core grid.
            card.text(50, 350, 570, 18, prepared.system_cpu.as_deref().unwrap_or("System CPU: --"), WHITE);
            track(card, (50, 378, 518, 8), view.system_cpu.data(), view.system_cpu.age());
            card.text(50, 397, 570, 14, topology, SOFT);
        }
    } else if let (Some(cpu), Some(label)) = (view.system_cpu.data(), &prepared.system_cpu) {
        card.text(50, 350, 570, 18, label, WHITE);
        track(card, (50, 378, 518, 8), Some(cpu), view.system_cpu.age());
        card.text(50, 397, 570, 14, "Physical cores: unavailable", SOFT);
    } else {
        card.text(50, 351, 570, 18, "System CPU: --", SOFT);
        card.text(50, 397, 570, 14, "Physical cores: unavailable", SOFT);
    }

    card.text(615, 346, 952, 15, &prepared.gpu, WHITE);
    track(card, (615, 367, 332, 6), view.gpu.data(), view.gpu.age());
    card.text(615, 383, 952, 15, &prepared.ram, WHITE);
    track(card, (615, 403, 332, 6), view.ram.data().map(|(used, total)| (u128::from(used) * 1_000 / u128::from(total)) as u16), view.ram.age());
}

#[cfg(test)]
mod warm_visibility_tests {
    use super::*;

    fn menu() -> Activity {
        Activity {
            stage: Stage::Menu,
            progress: Default::default(),
            shader_queries: (0, 0),
            pipeline_retirements: 94_832,
            pipeline_pending: 7,
            warm_shader_cache_returns: None,
            warm_pipeline_any_blob_accepts: None,
            warm_pipeline_file_accepts: None,
            warm_pipeline_blob_skips: None,
        }
    }

    #[test]
    fn warm_events_do_not_hide_queue_or_combine_receipts() {
        let row = WorkReadout::pipelines(Activity {
            warm_pipeline_any_blob_accepts: Some(10_494),
            warm_pipeline_file_accepts: Some(37),
            warm_pipeline_blob_skips: Some(84_245),
            ..menu()
        });
        assert_eq!(row.result, "Blob accepts: 10494 this run");
        assert_eq!(row.jobs.as_deref(), Some("Processed 94832  Pending 7"));
        assert_eq!(row.detail.as_deref(), Some("File PSOs 37 | Skips 84245"));
        assert!(row.observed_evidence);
    }

    #[test]
    fn skip_only_is_evidence_but_not_native_creation_or_completed_fraction() {
        let row = WorkReadout::pipelines(Activity { warm_pipeline_blob_skips: Some(84245), ..menu() });
        assert_eq!(row.result, "Blob accepts: --");
        assert!(row.jobs.is_some());
        assert_eq!(row.detail.as_deref(), Some("File PSOs -- | Skips 84245"));
        assert!(row.observed_evidence);
    }

    #[test]
    fn queue_alone_never_styles_cache_evidence() {
        let row = WorkReadout::pipelines(Activity { warm_pipeline_any_blob_accepts: Some(0), warm_pipeline_blob_skips: Some(0), ..menu() });
        assert_eq!(row.result, "Blob accepts: --");
        assert_eq!(row.jobs.as_deref(), Some("Processed 94832  Pending 7"));
        assert!(row.detail.is_none());
        assert!(!row.observed_evidence);
    }

    #[test]
    fn auxiliary_labels_fit_without_shrinking_at_declared_minimum_and_typical_sizes() {
        let row = WorkReadout::pipelines(Activity {
            pipeline_retirements: u64::MAX,
            pipeline_pending: u64::MAX,
            warm_pipeline_file_accepts: Some(u64::MAX),
            warm_pipeline_blob_skips: Some(u64::MAX),
            ..menu()
        });
        // A taller viewport cannot make the font larger than the card's 440:1000
        // aspect cap. Cover all effective widths, including integer size boundaries.
        for (width, height) in (640..=2200).map(|w| (w, 2160)).chain([(640, 360), (1280, 720), (1920, 1080), (3840, 2160)]) {
            let (w, h) = dimensions(width, height).unwrap();
            let available = 953 * w / GRID_W - 525 * w / GRID_W;
            let px = (16 * h / GRID_H).max(1);
            let advance = (px * 10 / 18).max(1) + (px / 10).max(1);
            for label in [row.jobs.as_deref().unwrap(), row.detail.as_deref().unwrap()] {
                assert!(advance * label.len() as u32 <= available, "{width}x{height}: {label}");
            }
        }
    }
}
