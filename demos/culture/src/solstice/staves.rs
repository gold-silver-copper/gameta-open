//! Geometric stroke definitions baked once on the GPU into a 6-layer
//! 1024x1024 signed-distance-field texture array (`bake.wgsl`):
//!
//! 0: Vegvisir (8-arm Icelandic wayfinder stave)
//! 1: Newgrange Triskelion (3 linked double-wound Archimedean spirals)
//! 2: Ogham (vertical arris stemline with 4 aicmi notch groups, 1-5 strokes)
//! 3: Elder Futhark (24 runes around a ring + inner stele runes)
//! 4: Aegishjalmur (8-fold Helm of Awe)
//! 5: Cinnabar Seal (classical square seal-script cartouche)

use bytemuck::{Pod, Zeroable};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const LAYERS: u32 = 6;
pub const L_VEGVISIR: u32 = 0;
pub const L_TRISKELE: u32 = 1;
pub const L_OGHAM: u32 = 2;
pub const L_FUTHARK: u32 = 3;
pub const L_AEGIS: u32 = 4;
pub const L_SEAL: u32 = 5;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Seg {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub w: f32,
    pub layer: u32,
    pub pad: [u32; 2],
}

struct Builder {
    segs: Vec<Seg>,
    ranges: [[u32; 4]; LAYERS as usize],
}

impl Builder {
    fn new() -> Self {
        Self {
            segs: Vec::with_capacity(1400),
            ranges: [[0; 4]; LAYERS as usize],
        }
    }

    fn begin(&mut self, layer: u32) -> u32 {
        let start = self.segs.len() as u32;
        if let Some(slot) = self.ranges.get_mut(layer as usize) {
            slot[0] = start;
        }
        start
    }

    fn end(&mut self, layer: u32) {
        let end = self.segs.len() as u32;
        if let Some(slot) = self.ranges.get_mut(layer as usize) {
            slot[1] = end;
        }
    }

    fn seg(&mut self, layer: u32, a: [f32; 2], b: [f32; 2], w: f32) {
        self.segs.push(Seg {
            a,
            b,
            w,
            layer,
            pad: [0; 2],
        });
    }

    fn circle(&mut self, layer: u32, c: [f32; 2], r: f32, w: f32, steps: usize) {
        let n = steps.max(8);
        for i in 0..n {
            let t0 = TAU * i as f32 / n as f32;
            let t1 = TAU * (i + 1) as f32 / n as f32;
            self.seg(
                layer,
                [c[0] + r * t0.cos(), c[1] + r * t0.sin()],
                [c[0] + r * t1.cos(), c[1] + r * t1.sin()],
                w,
            );
        }
    }

    fn arc(&mut self, layer: u32, c: [f32; 2], r: f32, angles: [f32; 2], w: f32, steps: usize) {
        let [a0, a1] = angles;
        let n = steps.max(4);
        for i in 0..n {
            let t0 = a0 + (a1 - a0) * i as f32 / n as f32;
            let t1 = a0 + (a1 - a0) * (i + 1) as f32 / n as f32;
            self.seg(
                layer,
                [c[0] + r * t0.cos(), c[1] + r * t0.sin()],
                [c[0] + r * t1.cos(), c[1] + r * t1.sin()],
                w,
            );
        }
    }
}

fn rot(p: [f32; 2], ang: f32) -> [f32; 2] {
    let (s, c) = ang.sin_cos();
    [c * p[0] - s * p[1], s * p[0] + c * p[1]]
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn build_vegvisir(b: &mut Builder) {
    let l = L_VEGVISIR;
    b.begin(l);
    let w = 0.017;
    b.circle(l, [0.0, 0.0], 0.11, w, 24);
    b.circle(l, [0.0, 0.0], 0.89, 0.013, 48);

    // 8 arms at 45-degree steps with distinct Icelandic wayfinder terminals.
    for arm in 0..8 {
        let ang = arm as f32 * (PI * 0.25);
        let put = |b: &mut Builder, p0: [f32; 2], p1: [f32; 2], sw: f32| {
            b.seg(l, rot(p0, ang), rot(p1, ang), sw);
        };
        put(b, [0.11, 0.0], [0.76, 0.0], w);
        match arm {
            // North / East / South / West cardinal arms: bold forks & double bars
            0 => {
                put(b, [0.46, -0.14], [0.46, 0.14], w);
                put(b, [0.60, -0.11], [0.60, 0.11], w);
                put(b, [0.76, 0.0], [0.85, 0.13], w);
                put(b, [0.76, 0.0], [0.85, -0.13], w);
                put(b, [0.76, 0.0], [0.87, 0.0], w);
            }
            2 => {
                put(b, [0.42, -0.12], [0.42, 0.12], w);
                put(b, [0.56, -0.14], [0.68, 0.0], w);
                put(b, [0.56, 0.14], [0.68, 0.0], w);
                put(b, [0.76, -0.14], [0.76, 0.14], w);
                put(b, [0.76, 0.14], [0.86, 0.07], w);
                put(b, [0.76, -0.14], [0.86, -0.07], w);
            }
            4 => {
                put(b, [0.38, -0.13], [0.38, 0.13], w);
                put(b, [0.52, -0.11], [0.52, 0.11], w);
                put(b, [0.66, -0.16], [0.66, 0.16], w);
                put(b, [0.76, 0.0], [0.86, 0.09], w);
                put(b, [0.76, 0.0], [0.86, -0.09], w);
            }
            6 => {
                put(b, [0.44, -0.14], [0.56, 0.0], w);
                put(b, [0.44, 0.14], [0.56, 0.0], w);
                put(b, [0.68, -0.13], [0.68, 0.13], w);
                put(b, [0.76, 0.0], [0.85, 0.12], w);
                put(b, [0.76, 0.0], [0.85, -0.12], w);
            }
            // Intercardinal arms: stepped chevrons and curved hooks
            1 | 5 => {
                put(b, [0.36, -0.09], [0.46, 0.0], w * 0.9);
                put(b, [0.36, 0.09], [0.46, 0.0], w * 0.9);
                put(b, [0.56, -0.12], [0.56, 0.12], w * 0.9);
                put(b, [0.68, -0.11], [0.78, 0.0], w * 0.9);
                put(b, [0.68, 0.11], [0.78, 0.0], w * 0.9);
            }
            _ => {
                put(b, [0.40, -0.10], [0.40, 0.10], w * 0.9);
                put(b, [0.54, -0.12], [0.54, 0.12], w * 0.9);
                put(b, [0.68, -0.13], [0.68, 0.13], w * 0.9);
                let c = rot([0.76, 0.0], ang);
                b.arc(l, c, 0.11, [ang - 1.2, ang + 1.2], w * 0.9, 8);
            }
        }
    }
    b.end(l);
}

fn build_triskele(b: &mut Builder) {
    let l = L_TRISKELE;
    b.begin(l);
    let w = 0.022;
    b.circle(l, [0.0, 0.0], 0.90, 0.015, 56);
    // Three interlocked Newgrange Archimedean spirals at 120-degree centres.
    for k in 0..3 {
        let base_ang = k as f32 * TAU / 3.0 + FRAC_PI_2;
        let centre = [0.39 * base_ang.cos(), 0.39 * base_ang.sin()];
        let turns = 2.65_f32;
        let steps = 54_usize;
        let mut prev: Option<[f32; 2]> = None;
        for i in 0..=steps {
            let u = i as f32 / steps as f32;
            let theta = base_ang + PI + u * turns * TAU;
            let r = 0.025 + u * 0.355;
            let p = [centre[0] + r * theta.cos(), centre[1] + r * theta.sin()];
            if let Some(q) = prev {
                b.seg(l, q, p, w);
            }
            prev = Some(p);
        }
        // S-bridge connecting each spiral smoothly toward the central triquetra.
        let bridge_a = [0.06 * base_ang.cos(), 0.06 * base_ang.sin()];
        let next_ang = (k + 1) as f32 * TAU / 3.0 + FRAC_PI_2;
        let bridge_b = [
            0.39 * next_ang.cos() + 0.36 * (next_ang + PI).cos(),
            0.39 * next_ang.sin() + 0.36 * (next_ang + PI).sin(),
        ];
        b.seg(l, bridge_a, bridge_b, w * 0.85);
    }
    b.end(l);
}

fn build_ogham(b: &mut Builder) {
    let l = L_OGHAM;
    b.begin(l);
    let w = 0.020;
    // Vertical arris stemline (druim).
    b.seg(l, [0.0, -0.92], [0.0, 0.92], 0.024);

    // Authentic 4 aicmi groups: (kind, stroke_count, y_center)
    // kind 0: right of stemline (B-aicme), 1: left (H-aicme),
    // 2: diagonal across stemline (M-aicme), 3: perpendicular across (A-aicme vowels).
    let glyphs: [(u8, usize, f32); 11] = [
        (0, 3, -0.78), // Fearn (alder)
        (3, 2, -0.62), // Onn (gorse)
        (1, 4, -0.46), // Ceirt (apple)
        (2, 2, -0.29), // Gort (ivy)
        (3, 5, -0.12), // Ioho (yew)
        (0, 5, 0.06),  // Nion (ash)
        (2, 3, 0.24),  // Ngetal (reed)
        (1, 3, 0.41),  // Tinne (holly)
        (3, 1, 0.56),  // Ailm (pine)
        (0, 4, 0.70),  // Saille (willow)
        (2, 4, 0.84),  // Straif (blackthorn)
    ];

    for (kind, count, yc) in glyphs {
        let spacing = 0.028;
        let half = (count.saturating_sub(1)) as f32 * 0.5 * spacing;
        for i in 0..count {
            let y = yc - half + i as f32 * spacing;
            match kind {
                0 => b.seg(l, [0.0, y], [0.42, y], w),
                1 => b.seg(l, [-0.42, y], [0.0, y], w),
                2 => b.seg(l, [-0.36, y - 0.055], [0.36, y + 0.055], w),
                _ => b.seg(l, [-0.24, y], [0.24, y], w),
            }
        }
    }
    b.end(l);
}

/// Stroke definitions for the 24 Elder Futhark runes in local [-0.5, 0.5] x [-1, 1].
fn rune_strokes(k: usize) -> &'static [([f32; 2], [f32; 2])] {
    match k % 24 {
        // 0 Fehu
        0 => &[
            ([-0.3, -0.9], [-0.3, 0.9]),
            ([-0.3, 0.2], [0.35, 0.85]),
            ([-0.3, -0.25], [0.35, 0.35]),
        ],
        // 1 Uruz
        1 => &[
            ([-0.35, -0.9], [-0.35, 0.9]),
            ([-0.35, 0.9], [0.35, 0.3]),
            ([0.35, 0.3], [0.35, -0.9]),
        ],
        // 2 Thurisaz
        2 => &[
            ([-0.3, -0.9], [-0.3, 0.9]),
            ([-0.3, 0.45], [0.35, 0.0]),
            ([0.35, 0.0], [-0.3, -0.45]),
        ],
        // 3 Ansuz
        3 => &[
            ([-0.3, -0.9], [-0.3, 0.9]),
            ([-0.3, 0.85], [0.35, 0.3]),
            ([-0.3, 0.25], [0.35, -0.3]),
        ],
        // 4 Raido
        4 => &[
            ([-0.3, -0.9], [-0.3, 0.9]),
            ([-0.3, 0.9], [0.35, 0.4]),
            ([0.35, 0.4], [-0.3, -0.05]),
            ([-0.3, -0.05], [0.38, -0.9]),
        ],
        // 5 Kenaz
        5 => &[([0.35, 0.8], [-0.35, 0.0]), ([-0.35, 0.0], [0.35, -0.8])],
        // 6 Gebo
        6 => &[
            ([-0.38, -0.85], [0.38, 0.85]),
            ([-0.38, 0.85], [0.38, -0.85]),
        ],
        // 7 Wunjo
        7 => &[
            ([-0.3, -0.9], [-0.3, 0.9]),
            ([-0.3, 0.9], [0.35, 0.42]),
            ([0.35, 0.42], [-0.3, -0.05]),
        ],
        // 8 Hagalaz
        8 => &[
            ([-0.35, -0.9], [-0.35, 0.9]),
            ([0.35, -0.9], [0.35, 0.9]),
            ([-0.35, 0.35], [0.35, -0.35]),
        ],
        // 9 Naudiz
        9 => &[([0.0, -0.9], [0.0, 0.9]), ([-0.38, 0.35], [0.38, -0.35])],
        // 10 Isa
        10 => &[([0.0, -0.9], [0.0, 0.9])],
        // 11 Jera
        11 => &[
            ([-0.15, 0.85], [0.35, 0.3]),
            ([0.35, 0.3], [-0.15, -0.25]),
            ([0.15, 0.25], [-0.35, -0.3]),
            ([-0.35, -0.3], [0.15, -0.85]),
        ],
        // 12 Eihwaz
        12 => &[
            ([0.0, -0.9], [0.0, 0.9]),
            ([0.0, 0.9], [0.36, 0.4]),
            ([0.0, -0.9], [-0.36, -0.4]),
        ],
        // 13 Perthro
        13 => &[
            ([-0.35, -0.9], [-0.35, 0.9]),
            ([-0.35, 0.9], [0.35, 0.55]),
            ([0.35, 0.55], [0.05, 0.25]),
            ([-0.35, -0.9], [0.35, -0.55]),
            ([0.35, -0.55], [0.05, -0.25]),
        ],
        // 14 Algiz
        14 => &[
            ([0.0, -0.9], [0.0, 0.9]),
            ([0.0, 0.15], [-0.38, 0.85]),
            ([0.0, 0.15], [0.38, 0.85]),
        ],
        // 15 Sowilo
        15 => &[
            ([0.35, 0.9], [-0.35, 0.1]),
            ([-0.35, 0.1], [0.35, -0.1]),
            ([0.35, -0.1], [-0.35, -0.9]),
        ],
        // 16 Tiwaz
        16 => &[
            ([0.0, -0.9], [0.0, 0.9]),
            ([0.0, 0.9], [-0.38, 0.35]),
            ([0.0, 0.9], [0.38, 0.35]),
        ],
        // 17 Berkano
        17 => &[
            ([-0.3, -0.9], [-0.3, 0.9]),
            ([-0.3, 0.9], [0.32, 0.45]),
            ([0.32, 0.45], [-0.3, 0.0]),
            ([-0.3, 0.0], [0.32, -0.45]),
            ([0.32, -0.45], [-0.3, -0.9]),
        ],
        // 18 Ehwaz
        18 => &[
            ([-0.36, -0.9], [-0.36, 0.9]),
            ([0.36, -0.9], [0.36, 0.9]),
            ([-0.36, 0.9], [0.0, 0.2]),
            ([0.36, 0.9], [0.0, 0.2]),
        ],
        // 19 Mannaz
        19 => &[
            ([-0.36, -0.9], [-0.36, 0.9]),
            ([0.36, -0.9], [0.36, 0.9]),
            ([-0.36, 0.9], [0.36, 0.0]),
            ([0.36, 0.9], [-0.36, 0.0]),
        ],
        // 20 Laguz
        20 => &[([-0.25, -0.9], [-0.25, 0.9]), ([-0.25, 0.9], [0.35, 0.3])],
        // 21 Ingwaz
        21 => &[
            ([0.0, 0.65], [0.4, 0.0]),
            ([0.4, 0.0], [0.0, -0.65]),
            ([0.0, -0.65], [-0.4, 0.0]),
            ([-0.4, 0.0], [0.0, 0.65]),
        ],
        // 22 Dagaz
        22 => &[
            ([-0.38, -0.85], [-0.38, 0.85]),
            ([0.38, -0.85], [0.38, 0.85]),
            ([-0.38, 0.85], [0.38, -0.85]),
            ([-0.38, -0.85], [0.38, 0.85]),
        ],
        // 23 Othala
        _ => &[
            ([-0.38, -0.9], [0.38, 0.2]),
            ([0.38, -0.9], [-0.38, 0.2]),
            ([-0.38, 0.2], [0.0, 0.9]),
            ([0.38, 0.2], [0.0, 0.9]),
        ],
    }
}

fn build_futhark(b: &mut Builder) {
    let l = L_FUTHARK;
    b.begin(l);
    b.circle(l, [0.0, 0.0], 0.92, 0.011, 56);
    b.circle(l, [0.0, 0.0], 0.66, 0.011, 48);

    // All 24 Elder Futhark runes spaced radially around the ring.
    let r_mid = 0.79;
    let scale = 0.088;
    for k in 0..24 {
        let ang = k as f32 * TAU / 24.0;
        let center = [r_mid * ang.cos(), r_mid * ang.sin()];
        let orient = ang - FRAC_PI_2;
        for &(p0, p1) in rune_strokes(k) {
            let a = add(center, rot([p0[0] * scale, p0[1] * scale], orient));
            let c = add(center, rot([p1[0] * scale, p1[1] * scale], orient));
            b.seg(l, a, c, 0.012);
        }
    }

    // Central vertical column of four solar/wayfinder runes (Tiwaz, Ansuz, Dagaz, Othala).
    let central = [16_usize, 3, 22, 23];
    for (idx, &rk) in central.iter().enumerate() {
        let yc = 0.42 - idx as f32 * 0.28;
        let sc = 0.11;
        for &(p0, p1) in rune_strokes(rk) {
            b.seg(
                l,
                [p0[0] * sc, yc + p0[1] * sc],
                [p1[0] * sc, yc + p1[1] * sc],
                0.016,
            );
        }
    }
    b.end(l);
}

fn build_aegis(b: &mut Builder) {
    let l = L_AEGIS;
    b.begin(l);
    let w = 0.017;
    b.circle(l, [0.0, 0.0], 0.14, w, 24);
    b.circle(l, [0.0, 0.0], 0.24, w * 0.85, 32);
    b.circle(l, [0.0, 0.0], 0.88, 0.013, 48);

    for arm in 0..8 {
        let ang = arm as f32 * (PI * 0.25);
        let put = |b: &mut Builder, p0: [f32; 2], p1: [f32; 2], sw: f32| {
            b.seg(l, rot(p0, ang), rot(p1, ang), sw);
        };
        put(b, [0.14, 0.0], [0.76, 0.0], w);
        // Triple crossbars along each spear.
        for x in [0.36_f32, 0.48, 0.60] {
            let h = 0.09 + (x - 0.36) * 0.14;
            put(b, [x, -h], [x, h], w * 0.9);
        }
        // Forked trident tip.
        put(b, [0.72, 0.0], [0.85, 0.11], w);
        put(b, [0.72, 0.0], [0.85, -0.11], w);
        put(b, [0.72, 0.0], [0.87, 0.0], w);
    }
    b.end(l);
}

fn build_seal(b: &mut Builder) {
    let l = L_SEAL;
    b.begin(l);
    let w = 0.028;
    // Double square cinnabar frame.
    let box_frame = |b: &mut Builder, r: f32, sw: f32| {
        b.seg(l, [-r, -r], [r, -r], sw);
        b.seg(l, [r, -r], [r, r], sw);
        b.seg(l, [r, r], [-r, r], sw);
        b.seg(l, [-r, r], [-r, -r], sw);
    };
    box_frame(b, 0.84, 0.036);
    box_frame(b, 0.72, 0.016);

    // Upper-left: Shan (Mountain) in seal script.
    b.seg(l, [-0.54, 0.12], [-0.08, 0.12], w);
    b.seg(l, [-0.54, 0.12], [-0.54, 0.48], w);
    b.seg(l, [-0.31, 0.12], [-0.31, 0.60], w);
    b.seg(l, [-0.08, 0.12], [-0.08, 0.48], w);

    // Upper-right: Ri (Sun) in seal script.
    b.seg(l, [0.12, 0.14], [0.54, 0.14], w);
    b.seg(l, [0.54, 0.14], [0.54, 0.58], w);
    b.seg(l, [0.54, 0.58], [0.12, 0.58], w);
    b.seg(l, [0.12, 0.58], [0.12, 0.14], w);
    b.seg(l, [0.12, 0.36], [0.54, 0.36], w);

    // Lower: Jin (Gold / Seam) stylized symmetrical seal motif.
    b.seg(l, [0.0, -0.06], [-0.50, -0.30], w);
    b.seg(l, [0.0, -0.06], [0.50, -0.30], w);
    b.seg(l, [-0.36, -0.32], [0.36, -0.32], w);
    b.seg(l, [-0.46, -0.56], [0.46, -0.56], w);
    b.seg(l, [0.0, -0.22], [0.0, -0.56], w);
    b.seg(l, [-0.24, -0.38], [-0.24, -0.50], w * 0.85);
    b.seg(l, [0.24, -0.38], [0.24, -0.50], w * 0.85);
    b.end(l);
}

/// Builds all 6 stave layers and their `[start, end, 0, 0]` range table.
pub fn segments() -> (Vec<Seg>, [[u32; 4]; LAYERS as usize]) {
    let mut b = Builder::new();
    build_vegvisir(&mut b);
    build_triskele(&mut b);
    build_ogham(&mut b);
    build_futhark(&mut b);
    build_aegis(&mut b);
    build_seal(&mut b);
    (b.segs, b.ranges)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_layers_are_nonempty_finite_and_ordered() {
        let (segs, ranges) = segments();
        assert!(!segs.is_empty());
        let mut cursor = 0u32;
        for (layer, r) in ranges.iter().enumerate() {
            assert_eq!(r[0], cursor, "layer {layer} start mismatch");
            assert!(r[1] > r[0], "layer {layer} is empty");
            for s in &segs[r[0] as usize..r[1] as usize] {
                assert_eq!(s.layer, layer as u32);
                assert!(s.w > 0.0 && s.w.is_finite());
                for p in [s.a, s.b] {
                    assert!(p[0].is_finite() && p[1].is_finite());
                    assert!(
                        p[0].abs() <= 1.0 && p[1].abs() <= 1.0,
                        "layer {layer} point out of [-1, 1]: {p:?}"
                    );
                }
            }
            cursor = r[1];
        }
        assert_eq!(cursor as usize, segs.len());
    }

    #[test]
    fn all_24_futhark_runes_have_strokes() {
        for k in 0..24 {
            assert!(!rune_strokes(k).is_empty(), "rune {k} has no strokes");
        }
    }
}
