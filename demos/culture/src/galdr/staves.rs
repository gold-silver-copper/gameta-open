//! The staves and runes, as strokes: Icelandic magical staves (*galdrastafir*)
//! and the Elder Futhark, drawn as lines, arcs and circles in a square
//! [-1, 1]² and flattened into short segments for the GPU. The GPU bakes
//! each layer once into a distance field ([`LAYERS`] of them), which the
//! path tracer reads to carve the glowing channels and raise the gold.
//!
//! - **Vegvísir**, the wayfinder, after the drawing in the Huld manuscript
//!   (Iceland, 1860): eight staves round a small circle, each ending in a
//!   different figure (tridents, forks, cups, bars and rings). Here each
//!   arm keeps its own terminal figure; the proportions, freehand in the
//!   manuscript, are ours.
//! - **Ægishjálmur**, the helm of awe: one arm (a stave with a crossbar and
//!   a trident) turned eight times round the circle, so it has the
//!   eightfold symmetry by construction.
//! - **Valknut**: three interlaced triangles.
//! - The **Elder Futhark**: the 24 runes of the older runic alphabet in
//!   their three ættir, each as the straight strokes cut in wood and stone,
//!   set round a ring (an invocation ring) and in a 6 x 4 grid (any rune by
//!   number).

use bytemuck::{Pod, Zeroable};
use std::f32::consts::{FRAC_PI_4, PI, TAU};

/// A point of the square [-1, 1]².
pub type P2 = [f32; 2];

/// One stroke of a stave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stroke {
    Line(P2, P2),
    /// Centre, radius, from and to (radians, counter-clockwise from +x).
    Arc(P2, f32, f32, f32),
    /// Centre and radius.
    Circle(P2, f32),
}

/// The baked layers, in order (`glyph(layer, ..)` in the shader).
pub const VEGVISIR: u32 = 0;
pub const AEGISHJALMUR: u32 = 1;
pub const VALKNUT: u32 = 2;
pub const RING: u32 = 3;
pub const GRID: u32 = 4;
pub const LAYERS: u32 = 5;
/// The focal staves the explore mode cycles through (a layer each).
pub const FOCAL: [(&str, u32); 4] = [
    ("VEGVISIR", VEGVISIR),
    ("AEGISHJALMUR", AEGISHJALMUR),
    ("VALKNUT", VALKNUT),
    ("FUTHARK RING", RING),
];
/// The grid layer's columns and rows, and a rune's height in it.
pub const GRID_COLS: u32 = 6;
pub const GRID_ROWS: u32 = 4;
pub const GRID_RUNE: f32 = 0.36;
/// The ring layer: runes sit between these radii.
pub const RING_IN: f32 = 0.73;
pub const RING_OUT: f32 = 0.87;

/// A segment as the GPU reads it (`Seg` in bake.wgsl): from `a` to `b`,
/// `w` thick (half-width), in layer `layer`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub struct Seg {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub w: f32,
    pub layer: u32,
}

fn rot(p: P2, a: f32) -> P2 {
    let (s, c) = a.sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}

impl Stroke {
    /// The stroke turned by `a` radians round the origin.
    pub fn turned(self, a: f32) -> Stroke {
        match self {
            Stroke::Line(p, q) => Stroke::Line(rot(p, a), rot(q, a)),
            Stroke::Arc(c, r, f, t) => Stroke::Arc(rot(c, a), r, f + a, t + a),
            Stroke::Circle(c, r) => Stroke::Circle(rot(c, a), r),
        }
    }

    /// The stroke mapped by `f` (a similarity: arcs keep their shape when
    /// `scale` is its scale and `turn` its rotation).
    fn mapped(self, f: &dyn Fn(P2) -> P2, scale: f32, turn: f32) -> Stroke {
        match self {
            Stroke::Line(p, q) => Stroke::Line(f(p), f(q)),
            Stroke::Arc(c, r, a, b) => Stroke::Arc(f(c), r * scale, a + turn, b + turn),
            Stroke::Circle(c, r) => Stroke::Circle(f(c), r * scale),
        }
    }

    /// The stroke as straight pieces (a circle in 64, divisible by 8 so
    /// an eightfold turn maps them onto each other).
    pub fn pieces(self) -> Vec<(P2, P2)> {
        let arc = |c: P2, r: f32, from: f32, to: f32, n: usize| {
            (0..n)
                .map(|i| {
                    let at = |k: usize| {
                        let a = from + (to - from) * k as f32 / n as f32;
                        [c[0] + r * a.cos(), c[1] + r * a.sin()]
                    };
                    (at(i), at(i + 1))
                })
                .collect::<Vec<_>>()
        };
        match self {
            Stroke::Line(p, q) => vec![(p, q)],
            Stroke::Arc(c, r, from, to) => {
                let n = ((to - from).abs() / TAU * 64.0).ceil().max(4.0) as usize;
                arc(c, r, from, to, n)
            }
            Stroke::Circle(c, r) => arc(c, r, 0.0, TAU, 64),
        }
    }
}

fn line(a: P2, b: P2) -> Stroke {
    Stroke::Line(a, b)
}

/// A bar across an upward arm at height `y`, `half` to each side.
fn bar(y: f32, half: f32) -> Stroke {
    line([-half, y], [half, y])
}

// ---------------------------------------------------------------- Vegvísir

/// Where a Vegvísir or Ægishjálmur arm starts (the central circle's edge).
pub const HUB: f32 = 0.16;
/// Where its stem ends.
pub const TIP: f32 = 0.93;

/// The eight arms of Vegvísir, each drawn pointing up (+y) from the hub;
/// arm `k` is turned `k` eighths clockwise from north.
pub fn vegvisir_arms() -> [Vec<Stroke>; 8] {
    let stem = |to: f32| line([0.0, HUB], [0.0, to]);
    let ring = |y: f32, r: f32| Stroke::Circle([0.0, y], r);
    [
        // North: a crossbar and a trident.
        vec![
            stem(TIP),
            bar(0.52, 0.12),
            bar(0.76, 0.15),
            line([-0.15, 0.76], [-0.15, TIP]),
            line([0.15, 0.76], [0.15, TIP]),
        ],
        // Two crossbars ending in rings; a ring at the tip.
        vec![
            stem(0.8),
            ring(0.86, 0.06),
            bar(0.44, 0.1),
            Stroke::Circle([-0.13, 0.44], 0.03),
            Stroke::Circle([0.13, 0.44], 0.03),
            bar(0.62, 0.1),
            Stroke::Circle([-0.13, 0.62], 0.03),
            Stroke::Circle([0.13, 0.62], 0.03),
        ],
        // A fork whose tines curl outward, over a crossbar.
        vec![
            stem(0.7),
            line([0.0, 0.7], [-0.13, 0.86]),
            line([0.0, 0.7], [0.13, 0.86]),
            Stroke::Arc([-0.19, 0.86], 0.06, 0.0, PI),
            Stroke::Arc([0.19, 0.86], 0.06, 0.0, PI),
            bar(0.48, 0.1),
        ],
        // A cup at the tip and a ring on the stem.
        vec![
            stem(0.69),
            Stroke::Arc([0.0, 0.8], 0.11, PI, TAU),
            line([-0.11, 0.8], [-0.11, TIP]),
            line([0.11, 0.8], [0.11, TIP]),
            ring(0.5, 0.05),
        ],
        // A trident whose three prongs end in rings.
        vec![
            stem(0.86),
            bar(0.72, 0.14),
            line([-0.14, 0.72], [-0.14, 0.86]),
            line([0.14, 0.72], [0.14, 0.86]),
            Stroke::Circle([-0.14, 0.895], 0.035),
            Stroke::Circle([0.0, 0.895], 0.035),
            Stroke::Circle([0.14, 0.895], 0.035),
        ],
        // Three crossbars stepping in.
        vec![stem(TIP), bar(0.5, 0.14), bar(0.66, 0.1), bar(0.82, 0.06)],
        // An arrowhead at the tip, a chevron and a ring below it.
        vec![
            stem(TIP),
            line([0.0, TIP], [-0.11, 0.78]),
            line([0.0, TIP], [0.11, 0.78]),
            line([0.0, 0.7], [-0.1, 0.58]),
            line([0.0, 0.7], [0.1, 0.58]),
            ring(0.44, 0.045),
        ],
        // A hooked crossbar at the tip, and one hooked the other way.
        vec![
            stem(TIP),
            bar(0.82, 0.13),
            line([-0.13, 0.82], [-0.13, 0.7]),
            line([0.13, 0.82], [0.13, 0.7]),
            bar(0.52, 0.09),
            line([-0.09, 0.52], [-0.09, 0.62]),
            line([0.09, 0.52], [0.09, 0.62]),
        ],
    ]
}

/// Vegvísir: the hub and the eight arms in place.
pub fn vegvisir() -> Vec<Stroke> {
    let mut out = vec![Stroke::Circle([0.0, 0.0], HUB)];
    for (k, arm) in vegvisir_arms().iter().enumerate() {
        out.extend(arm.iter().map(|s| s.turned(-(k as f32) * FRAC_PI_4)));
    }
    out
}

// ---------------------------------------------------------------- Ægishjálmur

/// One arm of Ægishjálmur, pointing up: a stem with a crossbar, ending in
/// a trident whose prongs are capped with short bars.
pub fn aegishjalmur_arm() -> Vec<Stroke> {
    vec![
        line([0.0, HUB], [0.0, 0.95]),
        bar(0.42, 0.1),
        bar(0.7, 0.14),
        line([-0.14, 0.7], [-0.14, 0.88]),
        line([0.14, 0.7], [0.14, 0.88]),
        line([-0.19, 0.88], [-0.09, 0.88]),
        line([0.09, 0.88], [0.19, 0.88]),
        line([-0.05, 0.95], [0.05, 0.95]),
    ]
}

/// Ægishjálmur: the hub, an inner ring, and the arm turned eight times.
pub fn aegishjalmur() -> Vec<Stroke> {
    let mut out = vec![
        Stroke::Circle([0.0, 0.0], HUB),
        Stroke::Circle([0.0, 0.0], 0.06),
    ];
    for k in 0..8 {
        out.extend(
            aegishjalmur_arm()
                .into_iter()
                .map(|s| s.turned(k as f32 * FRAC_PI_4)),
        );
    }
    out
}

// ---------------------------------------------------------------- Valknut

/// The Valknut: three equilateral triangles, each pointing up, round the
/// centre a third of a turn apart, so that each crosses the other two.
pub fn valknut() -> Vec<Stroke> {
    let mut out = Vec::new();
    for k in 0..3 {
        let a = PI / 2.0 + k as f32 * TAU / 3.0;
        let c = [0.22 * a.cos(), 0.22 * a.sin() - 0.05];
        let v: Vec<P2> = (0..3)
            .map(|i| {
                let b = PI / 2.0 + i as f32 * TAU / 3.0;
                [c[0] + 0.55 * b.cos(), c[1] + 0.55 * b.sin()]
            })
            .collect();
        for i in 0..3 {
            if let (Some(p), Some(q)) = (v.get(i), v.get((i + 1) % 3)) {
                out.push(line(*p, *q));
            }
        }
    }
    out
}

// ---------------------------------------------------------------- the Futhark

/// The Elder Futhark in its order (three ættir of eight), each rune's
/// conventional name and its strokes in a cell 0.6 wide and 1 high
/// (x right, y up).
pub fn futhark() -> [(&'static str, Vec<Stroke>); 24] {
    let l = |a: P2, b: P2| line(a, b);
    let stave = |x: f32| line([x, 0.0], [x, 1.0]);
    [
        // Freyr's ætt.
        (
            "fehu",
            vec![stave(0.1), l([0.1, 0.5], [0.5, 0.8]), l([0.1, 0.75], [0.5, 1.0])],
        ),
        (
            "uruz",
            vec![stave(0.1), l([0.1, 1.0], [0.5, 0.72]), l([0.5, 0.72], [0.5, 0.0])],
        ),
        (
            "thurisaz",
            vec![stave(0.1), l([0.1, 0.72], [0.45, 0.5]), l([0.45, 0.5], [0.1, 0.28])],
        ),
        (
            "ansuz",
            vec![stave(0.1), l([0.1, 1.0], [0.45, 0.78]), l([0.1, 0.74], [0.45, 0.52])],
        ),
        (
            "raido",
            vec![
                stave(0.1),
                l([0.1, 1.0], [0.45, 0.78]),
                l([0.45, 0.78], [0.1, 0.55]),
                l([0.1, 0.55], [0.5, 0.0]),
            ],
        ),
        (
            "kaunan",
            vec![l([0.45, 0.85], [0.1, 0.6]), l([0.1, 0.6], [0.45, 0.35])],
        ),
        (
            "gebo",
            vec![l([0.05, 0.0], [0.55, 1.0]), l([0.55, 0.0], [0.05, 1.0])],
        ),
        (
            "wunjo",
            vec![stave(0.1), l([0.1, 1.0], [0.45, 0.8]), l([0.45, 0.8], [0.1, 0.6])],
        ),
        // Hagall's ætt.
        (
            "hagalaz",
            vec![stave(0.05), stave(0.55), l([0.05, 0.62], [0.55, 0.38])],
        ),
        ("naudiz", vec![stave(0.3), l([0.1, 0.66], [0.5, 0.36])]),
        ("isaz", vec![stave(0.3)]),
        (
            "jera",
            vec![
                l([0.33, 0.92], [0.08, 0.68]),
                l([0.08, 0.68], [0.33, 0.44]),
                l([0.27, 0.56], [0.52, 0.32]),
                l([0.52, 0.32], [0.27, 0.08]),
            ],
        ),
        (
            "eihwaz",
            vec![stave(0.3), l([0.3, 1.0], [0.55, 0.84]), l([0.3, 0.0], [0.05, 0.16])],
        ),
        (
            "perthro",
            vec![
                stave(0.1),
                l([0.1, 1.0], [0.4, 0.8]),
                l([0.4, 0.8], [0.55, 1.0]),
                l([0.1, 0.0], [0.4, 0.2]),
                l([0.4, 0.2], [0.55, 0.0]),
            ],
        ),
        (
            "algiz",
            vec![stave(0.3), l([0.3, 0.55], [0.05, 0.95]), l([0.3, 0.55], [0.55, 0.95])],
        ),
        (
            "sowilo",
            vec![
                l([0.45, 1.0], [0.1, 0.66]),
                l([0.1, 0.66], [0.5, 0.36]),
                l([0.5, 0.36], [0.15, 0.0]),
            ],
        ),
        // Tyr's ætt.
        (
            "tiwaz",
            vec![stave(0.3), l([0.3, 1.0], [0.05, 0.72]), l([0.3, 1.0], [0.55, 0.72])],
        ),
        (
            "berkanan",
            vec![
                stave(0.1),
                l([0.1, 1.0], [0.45, 0.76]),
                l([0.45, 0.76], [0.1, 0.5]),
                l([0.1, 0.5], [0.45, 0.24]),
                l([0.45, 0.24], [0.1, 0.0]),
            ],
        ),
        (
            "ehwaz",
            vec![
                stave(0.05),
                stave(0.55),
                l([0.05, 1.0], [0.3, 0.72]),
                l([0.3, 0.72], [0.55, 1.0]),
            ],
        ),
        (
            "mannaz",
            vec![
                stave(0.05),
                stave(0.55),
                l([0.05, 1.0], [0.55, 0.6]),
                l([0.55, 1.0], [0.05, 0.6]),
            ],
        ),
        ("laguz", vec![stave(0.1), l([0.1, 1.0], [0.45, 0.76])]),
        (
            "ingwaz",
            vec![
                l([0.3, 0.78], [0.55, 0.5]),
                l([0.55, 0.5], [0.3, 0.22]),
                l([0.3, 0.22], [0.05, 0.5]),
                l([0.05, 0.5], [0.3, 0.78]),
            ],
        ),
        (
            "dagaz",
            vec![
                stave(0.05),
                stave(0.55),
                l([0.05, 1.0], [0.55, 0.0]),
                l([0.05, 0.0], [0.55, 1.0]),
            ],
        ),
        (
            "othala",
            vec![
                l([0.3, 1.0], [0.55, 0.7]),
                l([0.3, 1.0], [0.05, 0.7]),
                l([0.05, 0.7], [0.55, 0.1]),
                l([0.55, 0.7], [0.05, 0.1]),
            ],
        ),
    ]
}

/// The rune index of `name` in the Futhark.
pub fn rune(name: &str) -> Option<u32> {
    futhark()
        .iter()
        .position(|(n, _)| *n == name)
        .map(|i| i as u32)
}

/// The invocation ring: the 24 runes round a circle, reading clockwise
/// from the top, feet inward, between two rings.
pub fn ring() -> Vec<Stroke> {
    let h = RING_OUT - RING_IN;
    let mut out = vec![
        Stroke::Circle([0.0, 0.0], RING_IN - 0.05),
        Stroke::Circle([0.0, 0.0], RING_OUT + 0.05),
    ];
    for (i, (_, strokes)) in futhark().into_iter().enumerate() {
        let th = PI / 2.0 - i as f32 * TAU / 24.0;
        let (out_dir, tangent) = ([th.cos(), th.sin()], [th.sin(), -th.cos()]);
        let place = move |p: P2| {
            let r = RING_IN + p[1] * h;
            let x = (p[0] - 0.3) * h;
            [
                out_dir[0] * r + tangent[0] * x,
                out_dir[1] * r + tangent[1] * x,
            ]
        };
        // Strokes are straight, so the map need not be a similarity.
        out.extend(strokes.into_iter().map(|s| s.mapped(&place, h, 0.0)));
    }
    out
}

/// Where rune `k`'s cell centre sits in the grid layer.
pub fn grid_cell(k: u32) -> P2 {
    let (col, row) = (k % GRID_COLS, k / GRID_COLS);
    [
        -1.0 + (col as f32 + 0.5) * 2.0 / GRID_COLS as f32,
        1.0 - (row as f32 + 0.5) * 2.0 / GRID_ROWS as f32,
    ]
}

/// The grid: every rune in a cell of its own, [`GRID_RUNE`] high, centred.
pub fn grid() -> Vec<Stroke> {
    let mut out = Vec::new();
    for (k, (_, strokes)) in (0u32..).zip(futhark()) {
        let c = grid_cell(k);
        let place = move |p: P2| {
            [
                c[0] + (p[0] - 0.3) * GRID_RUNE,
                c[1] + (p[1] - 0.5) * GRID_RUNE,
            ]
        };
        out.extend(strokes.into_iter().map(|s| s.mapped(&place, GRID_RUNE, 0.0)));
    }
    out
}

// ---------------------------------------------------------------- upload

/// Every layer's strokes and their half-widths, in layer order.
pub fn layers() -> [(Vec<Stroke>, f32); LAYERS as usize] {
    [
        (vegvisir(), 0.02),
        (aegishjalmur(), 0.02),
        (valknut(), 0.03),
        (ring(), 0.0075),
        (grid(), 0.018),
    ]
}

/// All the segments, sorted by layer, and each layer's range in them.
pub fn segments() -> (Vec<Seg>, [[u32; 4]; LAYERS as usize]) {
    let mut segs = Vec::new();
    let mut ranges = [[0u32; 4]; LAYERS as usize];
    for ((strokes, w), (layer, range)) in layers().into_iter().zip((0u32..).zip(ranges.iter_mut())) {
        let start = segs.len() as u32;
        for s in strokes {
            segs.extend(s.pieces().into_iter().map(|(a, b)| Seg { a, b, w, layer }));
        }
        *range = [start, segs.len() as u32, 0, 0];
    }
    (segs, ranges)
}

/// The distance from `p` to the strokes of `segs` (negative inside): what
/// the GPU bakes, for the tests.
pub fn distance(segs: &[Seg], layer: u32, p: P2) -> f32 {
    segs.iter()
        .filter(|s| s.layer == layer)
        .map(|s| {
            let pa = [p[0] - s.a[0], p[1] - s.a[1]];
            let ba = [s.b[0] - s.a[0], s.b[1] - s.a[1]];
            let bb = (ba[0] * ba[0] + ba[1] * ba[1]).max(1e-12);
            let h = ((pa[0] * ba[0] + pa[1] * ba[1]) / bb).clamp(0.0, 1.0);
            let d = [pa[0] - ba[0] * h, pa[1] - ba[1] * h];
            (d[0] * d[0] + d[1] * d[1]).sqrt() - s.w
        })
        .fold(f32::MAX, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(strokes: &[Stroke]) -> Vec<(P2, P2)> {
        strokes.iter().flat_map(|s| s.pieces()).collect()
    }

    fn close(a: P2, b: P2) -> bool {
        (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4
    }

    /// Whether every piece of `a` is a piece of `b` (either way round).
    fn covered(a: &[(P2, P2)], b: &[(P2, P2)]) -> bool {
        a.iter().all(|(p, q)| {
            b.iter()
                .any(|(r, s)| (close(*p, *r) && close(*q, *s)) || (close(*p, *s) && close(*q, *r)))
        })
    }

    /// Vegvísir has eight staves, and no two end in the same figure: no
    /// arm, turned to stand where another does, draws the same strokes.
    #[test]
    fn vegvisir_has_eight_distinct_staves() {
        let arms = vegvisir_arms();
        assert_eq!(arms.len(), 8);
        for (i, a) in arms.iter().enumerate() {
            assert!(a.len() >= 3, "arm {i} has a stem and a figure");
            let pa = pieces(a);
            for (j, b) in arms.iter().enumerate().skip(i + 1) {
                let pb = pieces(b);
                assert!(
                    !(covered(&pa, &pb) && covered(&pb, &pa)),
                    "arms {i} and {j} are the same stave"
                );
            }
        }
        // Each arm reaches from the hub to near the edge, inside the square.
        for (k, arm) in arms.iter().enumerate() {
            let top = pieces(arm)
                .iter()
                .flat_map(|(p, q)| [p[1], q[1]])
                .fold(0.0f32, f32::max);
            assert!((0.85..=0.97).contains(&top), "arm {k} reaches {top}");
        }
        // Placed, the eight point at the eight compass directions.
        let all = pieces(&vegvisir());
        for k in 0..8 {
            let a = PI / 2.0 - k as f32 * FRAC_PI_4;
            let tip = [0.8 * a.cos(), 0.8 * a.sin()];
            let near = all.iter().any(|(p, q)| {
                let d = |x: P2| ((x[0] - tip[0]).powi(2) + (x[1] - tip[1]).powi(2)).sqrt();
                d(*p) < 0.2 || d(*q) < 0.2
            });
            assert!(near, "a stave points at direction {k}");
        }
    }

    /// Ægishjálmur turned by an eighth is itself.
    #[test]
    fn aegishjalmur_is_eightfold() {
        let helm = aegishjalmur();
        let p = pieces(&helm);
        let turned: Vec<Stroke> = helm.iter().map(|s| s.turned(FRAC_PI_4)).collect();
        let t = pieces(&turned);
        assert!(covered(&t, &p) && covered(&p, &t));
        // But not by a sixteenth: the symmetry is exactly eightfold.
        let half: Vec<Stroke> = helm.iter().map(|s| s.turned(FRAC_PI_4 / 2.0)).collect();
        assert!(!covered(&pieces(&half), &p));
        assert_eq!(aegishjalmur_arm().len() * 8 + 2, helm.len());
    }

    /// The Futhark: 24 runes in three ættir of eight, named, every stroke
    /// inside its cell, no two runes alike.
    #[test]
    fn the_elder_futhark() {
        let f = futhark();
        assert_eq!(f.len(), 24);
        assert_eq!(rune("fehu"), Some(0));
        assert_eq!(rune("hagalaz"), Some(8));
        assert_eq!(rune("tiwaz"), Some(16));
        assert_eq!(rune("othala"), Some(23));
        for name in ["ansuz", "raido", "dagaz"] {
            assert!(rune(name).is_some(), "{name}");
        }
        for (name, strokes) in &f {
            assert!(!strokes.is_empty(), "{name}");
            for (p, q) in pieces(strokes) {
                for x in [p, q] {
                    assert!(
                        (0.0..=0.6).contains(&x[0]) && (0.0..=1.0).contains(&x[1]),
                        "{name}: {x:?}"
                    );
                }
            }
        }
        for (i, (a, sa)) in f.iter().enumerate() {
            for (b, sb) in f.iter().skip(i + 1) {
                let (pa, pb) = (pieces(sa), pieces(sb));
                assert!(!(covered(&pa, &pb) && covered(&pb, &pa)), "{a} = {b}");
            }
        }
    }

    /// The ring carries all 24 runes at equal angles, inside its borders.
    #[test]
    fn the_invocation_ring() {
        let ring = ring();
        let strokes: usize = futhark().iter().map(|(_, s)| s.len()).sum();
        assert_eq!(ring.len(), strokes + 2);
        for (p, q) in pieces(&ring).iter().skip(128) {
            for x in [p, q] {
                let r = (x[0] * x[0] + x[1] * x[1]).sqrt();
                assert!((RING_IN - 0.06..=RING_OUT + 0.06).contains(&r), "{r}");
            }
        }
        // Each rune's cell holds ink.
        let (segs, _) = segments();
        for i in 0..24 {
            let th = PI / 2.0 - i as f32 * TAU / 24.0;
            let r = 0.5 * (RING_IN + RING_OUT);
            let mut best = f32::MAX;
            for dx in -6..=6 {
                for dy in -6..=6 {
                    let p = [
                        r * th.cos() + dx as f32 * 0.008,
                        r * th.sin() + dy as f32 * 0.008,
                    ];
                    best = best.min(distance(&segs, RING, p));
                }
            }
            assert!(best < 0.0, "rune {i} is drawn");
        }
    }

    /// The upload: every layer has segments, sorted, finite, inside the
    /// square; the ranges tile the list.
    #[test]
    fn segments_tile_the_layers() {
        let (segs, ranges) = segments();
        let mut at = 0;
        for (layer, r) in (0u32..).zip(ranges) {
            assert_eq!(r[0], at);
            assert!(r[1] > r[0], "layer {layer} is empty");
            for s in segs.get(r[0] as usize..r[1] as usize).unwrap() {
                assert_eq!(s.layer, layer);
                for v in s.a.iter().chain(&s.b) {
                    assert!(v.is_finite() && v.abs() <= 1.0, "{s:?}");
                }
            }
            at = r[1];
        }
        assert_eq!(at as usize, segs.len());
        assert_eq!(segments(), segments(), "the same every time");
        // The hub is ink, the space between arms is not.
        assert!(distance(&segs, VEGVISIR, [HUB, 0.0]) < 0.0);
        assert!(distance(&segs, AEGISHJALMUR, [0.0, 0.5]) < 0.0);
        let between = [0.6 * (PI / 8.0).cos(), 0.6 * (PI / 8.0).sin()];
        assert!(distance(&segs, AEGISHJALMUR, between) > 0.05);
    }
}
