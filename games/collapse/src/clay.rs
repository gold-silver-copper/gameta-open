//! Tablets as things: a lump of clay with wedges pressed into it, dark and glossy while it is wet,
//! terracotta once it is fired. The numerals are real base-60 wedges for the real amounts; the
//! signs beside them are only drawn to look written.

use crate::sim::Good;
use board::{Paint, rgba};
use gpu::{Color, Rect, rgb};
use seed::Rng;

/// How a tablet stands, for its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// 0 wet .. 1 fired.
    pub fired: f32,
    /// The kiln's own light on it, just now.
    pub glow: f32,
    /// Not agreed yet.
    pub offered: bool,
    pub over: bool,
}

const WET: [u32; 2] = [0x7a5138, 0x553422];
const DRY: [u32; 2] = [0xd98a55, 0xb8622f];
const SOFT: [u32; 2] = [0x9c7a5e, 0x7b5b42];

/// The clay's own colour, top and foot.
pub fn colours(l: Look) -> [Color; 2] {
    let [top, foot] = if l.offered { SOFT } else { WET };
    let [dry_top, dry_foot] = DRY;
    let hot = rgb(0xffc070);
    let at = |wet: u32, dry: u32| rgb(wet).mix(rgb(dry), l.fired).mix(hot, l.glow * 0.7);
    [at(top, dry_top), at(foot, dry_foot)]
}

/// Ink for words on it.
pub fn ink(l: Look) -> Color {
    if l.fired > 0.5 {
        rgb(0x2b1006)
    } else {
        rgb(0xf6e3cb)
    }
}

/// The lump: shadow, body, and the light along its edges.
pub fn slab(p: &mut Paint, r: Rect, l: Look) {
    let round = (r.h * 0.16).min(22.0);
    let below = Rect::new(r.x + 2.0, r.y + 5.0, r.w, r.h);
    p.shape(below, round, [rgba(0x140802, 0.5); 2], 9.0, 0.0);
    if l.glow > 0.0 {
        p.shape(r, round, [rgba(0xff8a30, 0.8 * l.glow); 2], 26.0, 0.0);
    }
    let [top, foot] = colours(l);
    p.shape(r, round, [top, foot], 0.0, 0.0);
    let lit = Rect::new(r.x + 3.0, r.y + 2.0, r.w - 6.0, r.h * 0.4);
    // Wet clay shines, fired clay does not.
    let shine = 0.05 + 0.13 * (1.0 - l.fired);
    p.shape(
        lit,
        round,
        [rgba(0xffffff, shine), rgba(0xffffff, 0.0)],
        0.0,
        0.0,
    );
    p.frame(
        r,
        round,
        1.5,
        if l.over {
            rgba(0xffe2a8, 0.95)
        } else {
            rgba(0x1c0b03, 0.55)
        },
    );
}

/// One press of the reed: a broad head and a tail that runs out along `way`.
pub fn wedge(p: &mut Paint, [x, y]: [f32; 2], [dx, dy]: [f32; 2], l: Look) {
    let long = (dx * dx + dy * dy).sqrt().max(0.01);
    let (ux, uy) = (dx / long, dy / long);
    let half = long * 0.3;
    let dark = if l.fired > 0.5 {
        rgba(0x5a2208, 0.9)
    } else {
        rgba(0x24110a, 0.85)
    };
    let light = rgba(0xffe8c8, 0.28);
    let head = |k: f32| {
        [
            [x - uy * half + k, y + ux * half + k],
            [x + uy * half + k, y - ux * half + k],
            [x + ux * long * 0.55 + k, y + uy * long * 0.55 + k],
        ]
    };
    p.poly(&head(0.9), light);
    p.poly(&head(0.0), dark);
    p.line([x, y], [x + dx, y + dy], (long * 0.09).max(1.0), dark);
}

/// `n` as Babylonian scribes wrote it: a corner for each ten, an upright for each one. Its width.
pub fn number(p: &mut Paint, [x, y]: [f32; 2], n: u8, size: f32, l: Look) -> f32 {
    let mut at = x;
    for k in 0..n / 10 {
        let up = f32::from(k % 3) * size * 0.3;
        wedge(
            p,
            [at + size * 0.45, y + size * 0.2 + up],
            [-size * 0.34, size * 0.12],
            l,
        );
        wedge(
            p,
            [at + size * 0.45, y + size * 0.42 + up],
            [-size * 0.34, -size * 0.12],
            l,
        );
        if k % 3 == 2 || k + 1 == n / 10 {
            at += size * 0.55;
        }
    }
    for k in 0..n % 10 {
        let (column, row) = (f32::from(k % 3), f32::from(k / 3));
        wedge(
            p,
            [
                at + (column + 0.5) * size * 0.27,
                y + row * size * 0.36 + size * 0.06,
            ],
            [0.0, size * 0.3],
            l,
        );
    }
    at + f32::from((n % 10).min(3)) * size * 0.27 - x
}

/// A line that looks written, the same for the same `seed`.
pub fn scribble(p: &mut Paint, r: Rect, seed: u64, l: Look) {
    let mut rng = Rng::new(seed);
    let size = r.h;
    let mut x = r.x;
    while x + size * 1.1 < r.right() {
        for _ in 0..2 + rng.below(3) {
            let at = [
                x + rng.range(0.0, size * 0.5),
                r.y + rng.range(size * 0.1, size * 0.6),
            ];
            let long = size * rng.range(0.35, 0.6);
            let way = match rng.below(3) {
                0 => [0.0, long],
                1 => [long, 0.0],
                _ => [long * 0.7, long * 0.6],
            };
            wedge(p, at, way, l);
        }
        x += size * rng.range(0.95, 1.35);
    }
}

/// A court's cylinder seal rolled along `r`: rosettes and stars between two rules, a different
/// order for each.
pub fn seal(p: &mut Paint, r: Rect, who: usize, l: Look) {
    let dark = if l.fired > 0.5 {
        rgba(0x5a2208, 0.8)
    } else {
        rgba(0x24110a, 0.75)
    };
    p.rect(Rect::new(r.x, r.y, r.w, 1.5), 0.0, dark);
    p.rect(Rect::new(r.x, r.bottom() - 1.5, r.w, 1.5), 0.0, dark);
    let size = r.h * 0.62;
    let mut x = r.x + size * 0.7;
    let mut k = who;
    while x + size * 0.5 < r.right() {
        let mid = [x, r.y + r.h * 0.5];
        match (k * 7 + who) % 4 {
            0 => {
                p.ring(mid, size * 0.42, 1.5, dark);
                p.disc(mid, size * 0.13, dark);
            }
            1 => {
                for (dx, dy) in [(1.0, 0.0), (0.0, 1.0), (0.7, 0.7), (0.7, -0.7)] {
                    let (dx, dy) = (dx * size * 0.44, dy * size * 0.44);
                    p.line([x - dx, mid[1] - dy], [x + dx, mid[1] + dy], 1.6, dark);
                }
            }
            2 => {
                p.line(
                    [x, mid[1] - size * 0.45],
                    [x, mid[1] + size * 0.45],
                    1.8,
                    dark,
                );
                for up in [-0.3, -0.05, 0.2] {
                    let y = mid[1] + up * size;
                    p.line([x, y + 3.0], [x - size * 0.3, y - size * 0.1], 1.5, dark);
                    p.line([x, y + 3.0], [x + size * 0.3, y - size * 0.1], 1.5, dark);
                }
            }
            _ => {
                p.disc([x, mid[1] - size * 0.28], size * 0.15, dark);
                p.poly(
                    &[
                        [x, mid[1] - size * 0.12],
                        [x + size * 0.26, mid[1] + size * 0.45],
                        [x - size * 0.26, mid[1] + size * 0.45],
                    ],
                    dark,
                );
            }
        }
        x += size * 1.05;
        k += 1;
    }
}

/// A small picture of a good, centred on `at`.
pub fn good(p: &mut Paint, at: [f32; 2], r: f32, good: Good) {
    let [x, y] = at;
    match good {
        Good::Grain => {
            let c = rgb(0xe8b93c);
            p.line([x, y + r], [x, y - r * 0.6], r * 0.16, c);
            for k in 0..3 {
                let up = y - r * 0.7 + r * 0.42 * k as f32;
                p.line([x, up + r * 0.3], [x - r * 0.5, up - r * 0.05], r * 0.3, c);
                p.line([x, up + r * 0.3], [x + r * 0.5, up - r * 0.05], r * 0.3, c);
            }
        }
        // The oxhide ingot copper was shipped as.
        Good::Copper => ingot(p, at, r, rgb(0xc8643a), rgb(0x7c3418)),
        Good::Tin => ingot(p, at, r, rgb(0xc9d2d8), rgb(0x76828c)),
        Good::Finery => {
            p.ring(at, r * 0.9, r * 0.34, rgb(0xf0c24a));
            p.disc([x, y - r * 0.75], r * 0.32, rgb(0x2458a8));
        }
        Good::Water => {
            for k in 0..3 {
                let up = y - r * 0.5 + r * 0.5 * k as f32;
                let points = [-1.0, -0.5, 0.0, 0.5, 1.0].map(|i: f32| {
                    [
                        x + i * r,
                        up + if (i * 2.0) as i32 % 2 == 0 {
                            -r * 0.14
                        } else {
                            r * 0.14
                        },
                    ]
                });
                p.path(&points, r * 0.2, rgb(0x3f86c8));
            }
        }
    }
}

fn ingot(p: &mut Paint, [x, y]: [f32; 2], r: f32, light: Color, dark: Color) {
    for (k, c) in [(1.0, dark), (0.84, light)] {
        let (w, h) = (r * k, r * 0.66 * k);
        p.rect(
            Rect::new(x - w * 0.78, y - h * 0.7, w * 1.56, h * 1.4),
            r * 0.1,
            c,
        );
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            p.line(
                [x + sx * w * 0.6, y + sy * h * 0.5],
                [x + sx * w * 0.86, y + sy * h * 0.92],
                r * 0.3 * k,
                c,
            );
        }
    }
}
