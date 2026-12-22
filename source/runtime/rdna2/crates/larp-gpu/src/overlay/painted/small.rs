//! The compact YAO performance tracker: brand mark and five fixed metric cells.
use super::super::{panels, tracker};
use super::canvas::{Align, Canvas};
use tracker::Snapshot;

const REF_H: f32 = 941.0;
const WIDTH: f32 = 557.0;
const HEIGHT: f32 = 55.0;

pub(super) fn paint(s: &Snapshot) -> Canvas {
    let (width, height) = s.output;
    // Keep the entire strip inside its output even at the largest configured scale.
    let k = ((height as f32 / REF_H).max(0.5) * panels::scale())
        .min(width.saturating_sub(8).max(1) as f32 / WIDTH)
        .min(height.saturating_sub(8).max(1) as f32 / HEIGHT);
    let w = (WIDTH * k).floor().max(1.0) as u32;
    let h = (HEIGHT * k).floor().max(1.0) as u32;
    let mut canvas = Canvas::new(w, h);
    canvas.k = k;
    let (r, g, b) = (tracker::ACCENT[0], tracker::ACCENT[1], tracker::ACCENT[2]);
    let rail = ((3.0 * k).round().max(1.0) as usize).min(w as usize);
    for row in canvas.px.chunks_exact_mut(w as usize * 4).take(rail) {
        for texel in row.chunks_exact_mut(4) {
            texel.copy_from_slice(&[r, g, b, 255]);
        }
    }

    let draw = |c: &mut Canvas, x: f32, y: f32, pixels: f32, weight, colour, text: &str| {
        c.text(x * k, y * k, pixels * k, weight, colour, 1.0, Align::Left, text)
    };
    draw(&mut canvas, 12.0, 18.0, 16.0, 700, tracker::ACCENT, "YAO");
    for (i, (x, (label, value))) in [66.0, 157.0, 238.0, 338.0, 427.0].into_iter().zip(s.cells()).enumerate() {
        let line = ((x - 9.0) * k).round() as usize;
        if line < w as usize {
            for row in ((10.0 * k) as usize)..((46.0 * k) as usize).min(h as usize) {
                let at = (row * w as usize + line) * 4;
                canvas.px[at..at + 4].copy_from_slice(&[30, 36, 45, 230]);
            }
        }
        let ink = if i == 2 { tracker::ACCENT } else { tracker::INK };
        let label_width = draw(&mut canvas, x, 8.0, 12.0, 400, tracker::LABEL, label);
        if i == 0 && s.squeezer {
            canvas.squeezer_icon((x + 3.0) * k + label_width, 5.0 * k, 16.0 * k);
        }
        draw(&mut canvas, x, 23.0, 20.0, 600, ink, &value);
    }
    canvas
}
