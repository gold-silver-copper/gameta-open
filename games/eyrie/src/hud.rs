//! Text and panels on the full-size window, scaled to stay legible at any
//! size: everything is measured in units of about one per 270 pixels.

use crate::colour::mix;
use crate::layer::{Layer, text_width, wrap};
use window::font;

pub const INK: u32 = 0xF4EEE4;
pub const DIM: u32 = 0xA49CA8;
pub const GOLD: u32 = 0xFFC870;
pub const HOT: u32 = 0xFF6A50;
pub const COOL: u32 = 0x9CC8FF;

/// The text scale: 1 at 480x270, 2 at 960x540, 5 at 2560x1440.
pub fn unit(out: &Layer) -> i32 {
    let k = (out.w as f32 / 480.0).min(out.h as f32 / 270.0);
    // A title bar's few lost rows should not halve the text.
    ((k + 0.2) as i32).max(1)
}

pub fn line_height(u: i32) -> i32 {
    font::LINE as i32 * u.max(1)
}

/// Text with a dark shadow, so it reads over the sky.
pub fn text(out: &mut Layer, x: i32, y: i32, u: i32, s: &str, color: u32) {
    let u = u.max(1);
    out.text(x + u, y + u, u, s, 0x000000);
    out.text(x, y, u, s, color);
}

/// The largest scale up to `u` at which `s` fits in `room` pixels.
pub fn fit(s: &str, u: i32, room: i32) -> i32 {
    let mut scale = u.max(1);
    while scale > 1 && text_width(s, scale) > room {
        scale -= 1;
    }
    scale
}

/// A rectangle on the window: left, top, width, height.
pub type Rect = [i32; 4];

pub fn inside(r: Rect, p: [f32; 2]) -> bool {
    let [x, y, w, h] = r.map(|v| v as f32);
    p[0] >= x && p[0] < x + w && p[1] >= y && p[1] < y + h
}

/// The box a line of text drawn at `(x, y)` takes, with a margin to aim at.
pub fn text_box(x: i32, y: i32, u: i32, s: &str) -> Rect {
    let u = u.max(1);
    [x - 2 * u, y - u, text_width(s, u) + 4 * u, line_height(u)]
}

/// `s` as it is drawn centred: shrunk to fit the width and wrapped if it
/// still doesn't. Its scale, its lines and the widest of them.
fn laid(out: &Layer, u: i32, s: &str) -> (i32, Vec<String>, i32) {
    let room = out.w as i32 - 8;
    let scale = fit(s, u, room);
    let lines = wrap(s, room, scale);
    let wide = lines.iter().map(|l| text_width(l, scale)).max();
    (scale, lines, wide.unwrap_or(0))
}

/// Centred text, shrunk to fit the width and wrapped if it still doesn't.
/// Returns the box it took.
pub fn centered(out: &mut Layer, y: i32, u: i32, s: &str, color: u32) -> Rect {
    let (scale, lines, wide) = laid(out, u, s);
    for (i, l) in lines.iter().enumerate() {
        let x = (out.w as i32 - text_width(l, scale)) / 2;
        text(out, x, y + i as i32 * line_height(scale), scale, l, color);
    }
    let mut b = text_box((out.w as i32 - wide) / 2, y, scale, "");
    b[2] += wide;
    b[3] = lines.len() as i32 * line_height(scale);
    b
}

/// `centered`, on a shade: legible over bright land.
pub fn shaded(out: &mut Layer, y: i32, u: i32, s: &str, color: u32) -> Rect {
    let (scale, lines, wide) = laid(out, u, s);
    let pad = 2 * scale;
    out.dim(
        (out.w as i32 - wide) / 2 - pad,
        y - scale,
        wide + 2 * pad,
        lines.len() as i32 * line_height(scale),
    );
    centered(out, y, u, s, color)
}

/// A row of buttons at `y`, starting at `x` (centred on the window when
/// `None`) and shrunk to fit `room` pixels: each label on a dark plate,
/// gold while `hover` is on it. Returns each button's box, in order.
pub fn buttons(
    out: &mut Layer,
    x: Option<i32>,
    y: i32,
    u: i32,
    room: i32,
    labels: &[&str],
    hover: Option<[f32; 2]>,
) -> Vec<Rect> {
    let width = |scale: i32| {
        labels
            .iter()
            .map(|l| text_width(l, scale) + 8 * scale)
            .sum::<i32>()
    };
    let mut scale = u.max(1);
    while scale > 1 && width(scale) > room {
        scale -= 1;
    }
    let mut at = x.unwrap_or((out.w as i32 - width(scale)) / 2) + 2 * scale;
    labels
        .iter()
        .map(|l| {
            let b = text_box(at, y, scale, l);
            let lit = hover.is_some_and(|p| inside(b, p));
            out.dim(b[0], b[1], b[2], b[3]);
            text(out, at, y, scale, l, if lit { GOLD } else { INK });
            at += text_width(l, scale) + 8 * scale;
            b
        })
        .collect()
}

/// `p` wrapped to `room` pixels, breaking first between its columns (runs
/// of three spaces) and only then between words, so "DROVE OFF 1" stays on
/// one line.
pub fn wrap_columns(p: &str, room: i32, scale: i32) -> Vec<String> {
    p.split('\n')
        .flat_map(|para| columns(para, room, scale))
        .collect()
}

fn columns(para: &str, room: i32, scale: i32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for cell in para.split("   ").map(str::trim).filter(|c| !c.is_empty()) {
        let joined = if line.is_empty() {
            cell.to_string()
        } else {
            format!("{line}   {cell}")
        };
        if text_width(&joined, scale) <= room {
            line = joined;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        if text_width(cell, scale) <= room {
            line = cell.to_string();
        } else {
            lines.extend(wrap(cell, room, scale));
        }
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

/// Paragraphs wrapped to the window and centred as a block, at the largest
/// scale up to `u` that fits them between `top` and `top + height`.
pub fn page(out: &mut Layer, top: i32, height: i32, u: i32, paragraphs: &[(&str, u32)]) {
    let layout = |scale: i32| -> Vec<(String, u32)> {
        let room = (out.w as i32 - 10 * scale).min(64 * font::ADVANCE as i32 * scale);
        paragraphs
            .iter()
            .flat_map(|(p, c)| {
                wrap_columns(p, room, scale)
                    .into_iter()
                    .map(move |l| (l, *c))
            })
            .collect()
    };
    let mut scale = u.max(1);
    let mut lines = layout(scale);
    while scale > 1 && lines.len() as i32 * line_height(scale) > height {
        scale -= 1;
        lines = layout(scale);
    }
    let lh = line_height(scale);
    let fits = (height / lh).max(1) as usize;
    let shown = lines.get(..fits.min(lines.len())).unwrap_or(&[]);
    let y0 = top + ((height - lh * shown.len() as i32) / 2).max(0);
    let wide = shown
        .iter()
        .map(|(l, _)| text_width(l, scale))
        .max()
        .unwrap_or(0);
    out.dim(
        (out.w as i32 - wide) / 2 - lh,
        y0 - lh / 2,
        wide + 2 * lh,
        lh * shown.len() as i32 + lh,
    );
    for (i, (l, c)) in shown.iter().enumerate() {
        let x = (out.w as i32 - text_width(l, scale)) / 2;
        text(out, x, y0 + i as i32 * lh, scale, l, *c);
    }
}

/// A horizontal bar, `fill` 0..1.
pub fn bar(out: &mut Layer, x: i32, y: i32, w: i32, h: i32, fill: f32, color: u32) {
    out.rect(x - 1, y - 1, w + 2, h + 2, 0x000000);
    out.rect(x, y, w, h, mix(color, 0x000000, 0.75));
    out.rect(x, y, (w as f32 * fill.clamp(0.0, 1.0)) as i32, h, color);
}
