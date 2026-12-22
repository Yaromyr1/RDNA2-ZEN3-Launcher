//! The native YAO compact tracker. The frame thread samples; an existing worker paints.

mod canvas;
mod small;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::tracker::Snapshot;

/// How often the panel is painted anew.
const EVERY: Duration = Duration::from_millis(500);
/// The shortest while a rate is figured over.
const MIN_RATE_MS: f64 = 100.0;

/// The output's size the panel was last asked for, as `width << 32 | height` (0: not yet).
static OUTPUT: AtomicU64 = AtomicU64::new(0);

/// The frames recorded while the panel shows.
struct Recorder {
    id: u64,
    start: Instant,
    last_paint: f64,
    to_paint: Sender<Snapshot>,
}

static RECORDER: Mutex<Option<Recorder>> = Mutex::new(None);
static NEXT_RECORDER: AtomicU64 = AtomicU64::new(0);

/// One of the title's frames reached the host's present, while the small panel shows.
pub(super) fn frame() {
    let mut held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    // The size is read again under the lock that hiding the panel takes: a present that read it
    // before F9 turned the panel off must not make a record (and a thread) anew.
    if super::perf::size() != super::perf::Size::Small {
        return;
    }
    let r = held.get_or_insert_with(|| {
        let id = NEXT_RECORDER.fetch_add(1, Ordering::Relaxed);
        Recorder {
            id,
            start: Instant::now(),
            last_paint: -1e9,
            to_paint: painter(id),
        }
    });
    let now = r.start.elapsed().as_secs_f64() * 1000.0;
    // (Not at the first frames: a rate over a few milliseconds is not one.)
    if now - r.last_paint < EVERY.as_secs_f64() * 1000.0 || now < MIN_RATE_MS {
        return;
    }
    r.last_paint = now;
    let rates = super::perf::rates();
    let snapshot = Snapshot {
        rates, frame_ms: 1000.0 / rates.fps, output: output(), squeezer: crate::squeeze::active(),
    };
    let _ = r.to_paint.send(snapshot);
}

/// F9 or the menu changed the panel's size to `size`: the record goes with the panel.
pub(super) fn sized(size: super::perf::Size) {
    // Under the record's lock, with the painting thread's showing the picture: what it paints for
    // the size left is not shown after this.
    let mut held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    if size != super::perf::Size::Small {
        *held = None;
    }
}

fn output() -> (u32, u32) {
    match OUTPUT.load(Ordering::Relaxed) {
        0 => (1920, 1080),
        v => ((v >> 32) as u32, v as u32),
    }
}

/// A painted picture: its size and straight-alpha pixels.
type Strip = Arc<(u32, u32, Vec<[u8; 4]>)>;

/// Starts the painting thread; it ends when the recorder (the sender) goes.
fn painter(id: u64) -> Sender<Snapshot> {
    let (to, from) = std::sync::mpsc::channel::<Snapshot>();
    let _ = std::thread::Builder::new()
        .name("yao-perf-panel".into())
        .spawn(move || paint_loop(id, from));
    to
}

fn paint_loop(id: u64, from: Receiver<Snapshot>) {
    while let Ok(mut s) = from.recv() {
        // Only the newest.
        while let Ok(newer) = from.try_recv() {
            s = newer;
        }
        if !RECORDER.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|r| r.id == id) {
            continue;
        }
        let mut canvas = small::paint(&s);
        shade(&mut canvas.px, canvas.w, |_| 0.9 * super::panels::opacity());
        let strip = Arc::new((canvas.w, canvas.h, straight(&canvas.px)));
        // Under the record's lock, which a change of size takes: a picture made as the panel is
        // hidden is not shown after.
        let held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
        if held.as_ref().is_some_and(|r| r.id == id) && super::perf::size() == super::perf::Size::Small {
            super::show_painted_in_corner(shows(strip, s.output));
        }
    }
}

/// The background's colour gradient under a premultiplied picture `w` wide, `strength(row)` (0 to
/// 1) at each row.
fn shade(px: &mut [u8], w: u32, strength: impl Fn(usize) -> f32) {
    // The colour chosen in the menu, at the picture's corners (top left, top right, bottom left,
    // bottom right).
    let colour = super::panels::background();
    let rows = px.len() / (w as usize * 4).max(1);
    for (y, row) in px.chunks_exact_mut((w * 4) as usize).enumerate() {
        let s = strength(y).clamp(0.0, 1.0);
        if s <= 0.0 {
            continue;
        }
        let fy = y as f32 / rows.max(2).saturating_sub(1) as f32;
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let fx = x as f32 / w.max(2).saturating_sub(1) as f32;
            let a = f32::from(p[3]) / 255.0;
            let under = s * (1.0 - a);
            for i in 0..3 {
                let top = colour[0][i] + (colour[1][i] - colour[0][i]) * fx;
                let bottom = colour[2][i] + (colour[3][i] - colour[2][i]) * fx;
                let at = top + (bottom - top) * fy;
                p[i] = (f32::from(p[i]) + under * at).round().min(255.0) as u8;
            }
            p[3] = ((a + under) * 255.0).round() as u8;
        }
    }
}

/// Premultiplied RGBA bytes as straight-alpha pixels.
fn straight(px: &[u8]) -> Vec<[u8; 4]> {
    px.chunks_exact(4)
        .map(|p| {
            let a = p[3];
            if a == 0 {
                [0, 0, 0, 0]
            } else {
                let un =
                    |c: u8| ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8;
                [un(p[0]), un(p[1]), un(p[2]), a]
            }
        })
        .collect()
}

/// A painter for the overlay giving `strip`, if it was painted for that output.
fn shows(strip: Strip, painted_for: (u32, u32)) -> super::Painter {
    Arc::new(move |w, h| {
        OUTPUT.store((u64::from(w) << 32) | u64::from(h), Ordering::Relaxed);
        // (Whether it fits is the overlay's to say, once squeezed as the picture is.)
        ((w, h) == painted_for && strip.1 > 0).then(|| (strip.0, strip.1, strip.2.clone()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_squeezer_dial_fits_inside_the_real_fps_cell() {
        for output in [(1280, 720), (1920, 1080), (3840, 2160)] {
            let mut s = Snapshot {
                rates: super::super::tracker::Rates::pending(),
                frame_ms: 40.0,
                output,
                squeezer: true,
            };
            let visible = small::paint(&s);
            s.squeezer = false;
            let hidden = small::paint(&s);
            let changed = visible.px.chunks_exact(4).zip(hidden.px.chunks_exact(4))
                .enumerate().filter(|(_, (on, off))| on != off);
            let mut count = 0;
            for (at, _) in changed {
                let x = (at % visible.w as usize) as f32;
                assert!(x >= 66.0 * visible.k && x < 148.0 * visible.k);
                count += 1;
            }
            assert!(count > 10);
        }
    }

    /// The panel over a grey picture, at several screens' sizes, written where
    /// `LARP_PANEL_PICTURES` says (nothing is written without it).
    #[test]
    fn pictures() {
        let Some(dir) = std::env::var_os("LARP_PANEL_PICTURES") else {
            return;
        };
        for (w, h) in [
            (1280u32, 720u32),
            (1920, 1080),
            (2560, 1440),
            (3840, 2160),
            (2560, 1600),
        ] {
            let s = Snapshot {
                rates: super::super::tracker::Rates {fps:23.0,fg:super::super::tracker::FgRate::Presented(7.0),low:Some(27.5)},
                frame_ms: 43.5,
                output: (w, h),
                squeezer: true,
            };
            let mut canvas = small::paint(&s);
            shade(&mut canvas.px, canvas.w, |_| {
                0.9 * super::super::panels::opacity()
            });
            let shown = straight(&canvas.px);
            let mut px = vec![[70u8, 80, 90]; (w * h) as usize];
            let (x0, y0) =
                super::super::panels::place((canvas.w, canvas.h), (w, h), (14 * h).div_ceil(941));
            for y in 0..canvas.h.min(h.saturating_sub(y0)) {
                for x in 0..canvas.w.min(w.saturating_sub(x0)) {
                    let [r, g, b, a] = shown[(y * canvas.w + x) as usize];
                    let d = &mut px[((y0 + y) * w + x0 + x) as usize];
                    let mix = |o: u8, c: u8| {
                        ((u32::from(c) * u32::from(a) + u32::from(o) * (255 - u32::from(a))) / 255)
                            as u8
                    };
                    *d = [mix(d[0], r), mix(d[1], g), mix(d[2], b)];
                }
            }
            let mut out = format!("P6 {w} {h} 255\n").into_bytes();
            out.extend(px.iter().flatten());
            std::fs::write(
                std::path::Path::new(&dir).join(format!("small-{w}x{h}.ppm")),
                out,
            )
            .expect("written");
        }
    }
}
