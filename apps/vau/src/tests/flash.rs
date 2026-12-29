//! A stand-in for the general-flash photosensitivity guideline, not a
//! certificate. Sample every fifth pixel (coprime to the 6x11 cell), at
//! 60 Hz. Use a quarter of the whole screen, not a calibrated visual angle.
//! Count opposing changes in each sample, not changes in mean brightness:
//! two panels flashing in antiphase would cancel. Allow changes in different
//! pixels to be out of step within a second, a conservative approximation.
//! This doesn't check saturated red, other display sizes or GPU colour paths.

use crate::band::{Selection, Tune};
use crate::page::Page;
use crate::view::{View, ink};
use compose::vau::GENRES;
use gpu::{Paint, Shape};
use std::sync::Arc;
use tui::ratatui::{
    Terminal,
    backend::TestBackend,
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier},
};

const FPS: usize = 60;
const SECONDS: usize = 20;
const COLS: usize = 100;
const ROWS: usize = 34;
const X: usize = window::font::ADVANCE;
const Y: usize = window::font::LINE;
const STRIDE: usize = 5;
const WIDTH: usize = (COLS * X).div_ceil(STRIDE);
const HEIGHT: usize = (ROWS * Y).div_ceil(STRIDE);
const AREA: usize = WIDTH * HEIGHT;

#[derive(Clone, Copy, Default)]
struct Sample {
    low: f32,
    high: f32,
    changes: u64,
}

impl Sample {
    /// Both extrema begin at the first value. After a rise, track the
    /// maximum until a fall qualifies, and conversely. This catches gradual
    /// changes and doesn't count one long rise as several flashes.
    fn see(&mut self, y: f32, first: bool) -> bool {
        if first {
            self.low = y;
            self.high = y;
        }
        if self.low.is_finite() {
            self.low = self.low.min(y);
        }
        if self.high.is_finite() {
            self.high = self.high.max(y);
        }
        let up = self.low < 0.8 && y - self.low >= 0.10;
        let down = y < 0.8 && self.high - y >= 0.10;
        if up {
            self.low = f32::INFINITY;
            self.high = y;
        }
        if down {
            self.high = f32::NEG_INFINITY;
            self.low = y;
        }
        // One bit per frame. Four opposing pairs in the trailing second.
        self.changes = ((self.changes << 1) | u64::from(up || down)) & ((1 << FPS) - 1);
        self.changes.count_ones() >= 8
    }
}

struct Screen {
    pixels: Vec<f32>,
    samples: Vec<Sample>,
}

impl Screen {
    fn new() -> Self {
        Self {
            pixels: vec![0.; AREA],
            samples: vec![Sample::default(); AREA],
        }
    }

    fn flashing(&mut self, frame: usize) -> usize {
        self.samples
            .iter_mut()
            .zip(&self.pixels)
            .map(|(s, &y)| usize::from(s.see(y, frame == 0)))
            .sum()
    }

    /// Vau paints flat shapes and gradients in opacity. Blend Y directly
    /// since relative luminance is linear in decoded RGB.
    fn layer(&mut self, paint: &Paint) {
        let first = |p: f32| (p / STRIDE as f32 - 0.5).ceil() as usize;
        let center = |i: usize| (i as f32 + 0.5) * STRIDE as f32;
        for batch in &paint.batches {
            assert_eq!(batch.blend, gpu::Blend::Over);
            for mark in &paint.marks[batch.start..batch.end] {
                let [r, g, b, _] = mark.color;
                let light = lum([r, g, b]);
                let mut left = f32::INFINITY;
                let mut top = left;
                let mut right = f32::NEG_INFINITY;
                let mut bottom = right;
                for [x, y] in mark.corners() {
                    left = left.min(x);
                    top = top.min(y);
                    right = right.max(x);
                    bottom = bottom.max(y);
                }
                let rect =
                    gpu::Rect::new(left, top, right - left, bottom - top).intersect(&batch.clip);
                for row in first(rect.y)..first(rect.bottom()).min(HEIGHT) {
                    for col in first(rect.x)..first(rect.right()).min(WIDTH) {
                        let (x, y) = (center(col), center(row));
                        let alpha = match mark.shape {
                            Shape::Rect(_) => mark.color[3],
                            Shape::Tri(v) => triangle(v, [mark.color[3]; 3], x, y),
                            Shape::Shaded(v, c) => triangle(v, c.map(|rgba| rgba[3]), x, y),
                        };
                        let p = &mut self.pixels[row * WIDTH + col];
                        *p += (light - *p) * alpha;
                    }
                }
            }
        }
    }

    /// The TUI draws all pushed cell backgrounds, then all glyphs. Use its
    /// bitmap font for code (approximate box-drawing characters as `?`).
    fn text(&mut self, view: &View, buf: &Buffer) {
        let start = |p: i32| ((STRIDE / 2) as i32 - p).rem_euclid(STRIDE as i32);
        for foreground in [false, true] {
            for (index, cell) in buf.content.iter().enumerate() {
                let ch = cell.symbol().chars().next().unwrap_or(' ');
                if foreground && ch == ' ' {
                    continue;
                }
                let Color::Rgb(r, g, b) = (if foreground { cell.fg } else { cell.bg }) else {
                    continue;
                };
                let light = lum([r, g, b].map(|c| f32::from(c) / 255.));
                let col = index % COLS;
                let row = index / COLS;
                let [dx, dy] = view
                    .nudge(col as u16, row as u16)
                    .map(|n| (n as f32 / 8.).round_ties_even() as i32);
                let x = (col * X) as i32 + dx;
                let y = (row * Y) as i32 + dy;
                let bold = cell.modifier.contains(Modifier::BOLD);
                let glyph = window::font::glyph(ch);
                for j in (start(y)..Y as i32).step_by(STRIDE) {
                    for i in (start(x)..X as i32).step_by(STRIDE) {
                        let ink = |i: i32| {
                            glyph
                                .get((j - 1) as usize)
                                .and_then(|s| s.as_bytes().get(i as usize))
                                == Some(&b'#')
                        };
                        if foreground && !(ink(i) || bold && ink(i - 1)) {
                            continue;
                        }
                        let (a, b) = ((x + i) as usize / STRIDE, (y + j) as usize / STRIDE);
                        if a < WIDTH && b < HEIGHT {
                            self.pixels[b * WIDTH + a] = light;
                        }
                    }
                }
            }
        }
    }
}

fn lum([r, g, b]: [f32; 3]) -> f32 {
    let decode = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * decode(r) + 0.7152 * decode(g) + 0.0722 * decode(b)
}

fn triangle([[x, y], [u, v], [s, t]]: [[f32; 2]; 3], [a, b, c]: [f32; 3], px: f32, py: f32) -> f32 {
    let (dx, dy) = (px - x, py - y);
    let (ux, uy, sx, sy) = (u - x, v - y, s - x, t - y);
    let det = ux * sy - uy * sx;
    if det.abs() < f32::EPSILON {
        return 0.0;
    }
    let p = (dx * sy - dy * sx) / det;
    let q = (dy * ux - dx * uy) / det;
    if p >= 0. && q >= 0. && p + q <= 1. {
        a * (1. - p - q) + b * p + c * q
    } else {
        0.
    }
}

fn pixels(r: Rect) -> gpu::Rect {
    gpu::Rect::new(
        f32::from(r.x) * X as f32,
        f32::from(r.y) * Y as f32,
        f32::from(r.width) * X as f32,
        f32::from(r.height) * Y as f32,
    )
}

#[test]
fn a_steady_rise_and_a_flicker_below_threshold_are_not_flashes() {
    let mut rise = Sample::default();
    let mut dim = Sample::default();
    for f in 0..FPS {
        assert!(!rise.see(f as f32 / FPS as f32, f == 0));
        assert!(!dim.see(if f.is_multiple_of(2) { 0.099 } else { 0. }, f == 0));
    }
}

#[test]
fn swapping_two_quarters_at_five_hz_fails_even_at_constant_mean_light() {
    for hz in [3, 5] {
        let mut screen = Screen::new();
        let mut worst = 0;
        let area = pixels(Rect::new(0, 0, COLS as u16, ROWS as u16));
        for f in 0..2 * FPS {
            let left = (f * 2 * hz / FPS).is_multiple_of(2);
            let mut paint = Paint::new(area, 1.);
            let w = area.w / 4.;
            paint.rect(
                gpu::Rect::new(if left { 0. } else { w }, 0., w, area.h),
                gpu::rgb(0x606060),
            );
            screen.pixels.fill(0.);
            screen.layer(&paint);
            worst = worst.max(screen.flashing(f));
        }
        assert_eq!(worst, if hz == 5 { AREA / 2 } else { 0 });
    }
}

/// The busiest 20 consecutive seconds by real note and drum onsets.
fn densest(genre: &'static str, numbers: impl Iterator<Item = u64>) -> (Page, f64) {
    numbers
        .map(|number| {
            let piece = compose::vau::piece(genre, number)
                .unwrap_or_else(|e| panic!("{genre} {number}: {e}"));
            let p = Page::of(Tune { genre, number }, &piece);
            let span = SECONDS as f64 * p.bars / p.seconds();
            let mut end = 0;
            let mut best = (0, 0.0);
            for (i, b) in p.beats.iter().enumerate() {
                while end < p.beats.len() && p.beats[end].at < b.at + span {
                    end += 1;
                }
                if end - i > best.0 {
                    best = (end - i, b.at.min((p.bars - span).max(0.)));
                }
            }
            (best.0, p, best.1)
        })
        .max_by_key(|v| v.0)
        .map(|(hits, p, at)| {
            assert!(hits > 0);
            (p, at)
        })
        .unwrap()
}

#[test]
fn dense_playback_does_not_flash_a_quarter_screen_more_than_three_times_a_second() {
    for genre in GENRES {
        let (page, at) = densest(genre, 58000..58010);
        check_window(Selection::Genre(genre), page, at, false);
    }
}

/// Every style there is, its code folded and unfolded, in the busiest twenty
/// seconds of a song.
#[test]
fn no_style_flashes_a_quarter_screen() {
    std::thread::scope(|s| {
        for genre in GENRES {
            s.spawn(move || {
                for (_, number) in super::styles(genre) {
                    for unfolded in [false, true] {
                        let (page, at) = densest(genre, std::iter::once(number));
                        check_window(Selection::Genre(genre), page, at, unfolded);
                    }
                }
            });
        }
    });
}

#[test]
fn unfolded_breakcore_does_not_flash_a_quarter_screen() {
    // Dense expansions where moving every row of code together crossed the limit.
    for number in [
        74009, 74048, 74025, 74015, 74052, 74039, 74055, 74028, 74031, 74013,
    ] {
        let (page, at) = densest("breakcore", std::iter::once(number));
        check_window(Selection::Genre("breakcore"), page, at, true);
    }
}

pub(super) fn check_window(selection: Selection, page: Page, at: f64, unfolded: bool) {
    let mut terminal = Terminal::new(TestBackend::new(COLS as u16, ROWS as u16)).unwrap();
    let area = pixels(Rect::new(0, 0, COLS as u16, ROWS as u16));
    let [r, g, b, _] = gpu::rgb(ink::PAPER).encoded();
    let paper = lum([r, g, b]);

    let mut view = View::new(selection, Arc::new(page));
    view.unfolded = unfolded;
    let step = view.page.bars / (view.page.seconds() * FPS as f64);
    let mut screen = Screen::new();
    // Exercise the level-dependent decorations at full strength without
    // synthesizing minutes of audio. The beats and scroll are real.
    view.player_levels = vec![1.; view.page.players.len()];
    view.level = 1.;
    for f in 0..SECONDS * FPS {
        view.bar = at + f as f64 * step;
        view.listen(1. / FPS as f32);
        let frame = terminal.draw(|fr| view.draw(fr)).unwrap();
        let mut below = Paint::new(area, 1.);
        let mut above = Paint::new(area, 1.);
        view.under(&pixels, &mut below);
        view.over(&pixels, &mut above);
        screen.pixels.fill(paper);
        screen.layer(&below);
        screen.text(&view, frame.buffer);
        screen.layer(&above);
        let count = screen.flashing(f);
        assert!(
            count * 4 < AREA,
            "{:?} bar {:.3}: {count}/{AREA} samples flashing",
            view.page.tune,
            view.bar
        );
    }
}
