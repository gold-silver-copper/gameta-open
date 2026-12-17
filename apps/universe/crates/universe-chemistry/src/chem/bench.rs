//! The chemistry bench: glassware and instruments seen side on, drawn with the kit's look.
//! Every level, count, reading and curve is handed in by the lens from its model.

use crate::kit::{glass, light, liquid, outline, pen, shade, spread};
use crate::{Anchor, Rgb, Stage, ink};

/// How one kind of molecule is drawn: one ball, a ball with a small hydrogen, or two balls
/// bonded (what two others make together).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Glyph {
    Ball(Rgb),
    /// A ball carrying a small white hydrogen (an acid HA).
    WithH(Rgb),
    /// A small bare ion (H⁺).
    Ion(Rgb),
    /// Two balls bonded: the product of the two.
    Pair(Rgb, Rgb),
    /// A carbon with three hydrogens and one more group of this ink (a halide, a
    /// nucleophile): the tetrahedral R–X, seen side on.
    Tetra(Rgb),
    /// The same carbon holding an OH, its oxygen of this ink.
    TetraOh(Rgb),
    /// A carbocation: the carbon and its three hydrogens flat round it, nothing on the fourth.
    Planar,
    /// Hydroxide: an oxygen with its hydrogen.
    Hydroxide,
}

impl Glyph {
    #[deny(clippy::wildcard_enum_match_arm)]
    pub fn draw(self, stage: &mut Stage, at: [f32; 2], r: f32, turn: f32) {
        let (c, s) = (turn.cos(), turn.sin());
        let dot = |stage: &mut Stage, p: [f32; 2], r: f32, k: Rgb| {
            stage.disc(p, r, shade(k, 0.35), 0.95, 0.15);
            stage.disc(
                [p[0] - r * 0.25, p[1] - r * 0.25],
                r * 0.5,
                light(k, 0.3),
                0.9,
                0.,
            );
        };
        let arm = |a: f32, d: f32| [at[0] + (turn + a).cos() * d, at[1] + (turn + a).sin() * d];
        // A carbon's three hydrogens: fanned back as an umbrella, or flat round a cation.
        const UMBRELLA: [f32; 3] = [2.3, std::f32::consts::PI, 3.98];
        let hydrogens = |stage: &mut Stage, fan: [f32; 3]| {
            for a in fan {
                let h = arm(a, r * 1.25);
                stage.line(at, h, r * 0.12, ink::MUTED, 0.8, 0.);
                dot(stage, h, r * 0.45, ink::INK);
            }
        };
        // The bond to its fourth place, `d` out; the carbon itself drawn last, on top.
        let bond = |stage: &mut Stage, d: f32| {
            let x = arm(0., d);
            stage.line(at, x, r * 0.14, ink::MUTED, 0.8, 0.);
            x
        };
        let carbon = |stage: &mut Stage| dot(stage, at, r * 0.75, [0.36, 0.38, 0.42]);
        match self {
            Glyph::Ball(k) => dot(stage, at, r, k),
            Glyph::WithH(k) => {
                dot(stage, at, r, k);
                dot(
                    stage,
                    [at[0] + c * r * 1.1, at[1] + s * r * 1.1],
                    r * 0.5,
                    ink::INK,
                );
            }
            Glyph::Ion(k) => stage.disc(at, r * 0.45, k, 1., 0.9),
            Glyph::Pair(a, b) => {
                let d = r * 0.8;
                dot(stage, [at[0] - c * d, at[1] - s * d], r, a);
                dot(stage, [at[0] + c * d, at[1] + s * d], r, b);
            }
            Glyph::Tetra(k) => {
                hydrogens(stage, UMBRELLA);
                let x = bond(stage, r * 1.5);
                dot(stage, x, r * 0.85, k);
                carbon(stage);
            }
            Glyph::TetraOh(k) => {
                hydrogens(stage, UMBRELLA);
                let o = bond(stage, r * 1.4);
                dot(stage, o, r * 0.7, k);
                dot(stage, arm(0.5, r * 2.1), r * 0.42, ink::INK);
                carbon(stage);
            }
            Glyph::Planar => {
                hydrogens(stage, [0., 2.094, 4.189]);
                stage.disc(at, r * 1.6, ink::GOLD, 0.12, 0.6);
                carbon(stage);
            }
            Glyph::Hydroxide => {
                dot(stage, at, r * 0.75, ink::HOT);
                dot(
                    stage,
                    [at[0] + c * r * 0.9, at[1] + s * r * 0.9],
                    r * 0.42,
                    ink::INK,
                );
            }
        }
    }
}

/// How many glyphs stand for `count` molecules when each glyph is `per` of them.
pub fn glyphs(count: u64, per: u64) -> usize {
    (count as f64 / per.max(1) as f64).round() as usize
}

/// A vessel's outline as a half width at each height: the shapes on the bench.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// A conical (Erlenmeyer) flask.
    Conical,
    /// A round-bottomed bulb.
    Round,
    /// A straight beaker.
    Beaker,
}

/// A glass vessel with its foot at `foot` (the middle of its bottom), `wide` across at its
/// widest, its body `tall` high, a neck above, liquid up to `level` (0..1 of the body)
/// tinted `tint` as strongly as `strength`.
#[derive(Clone, Copy, Debug)]
pub struct Flask {
    pub shape: Shape,
    pub foot: [f32; 2],
    pub wide: f32,
    pub tall: f32,
    pub level: f32,
    pub tint: Rgb,
    pub strength: f32,
    pub stopper: bool,
}

impl Flask {
    pub fn new(shape: Shape, foot: [f32; 2], wide: f32, tall: f32) -> Self {
        Self {
            shape,
            foot,
            wide,
            tall,
            level: 0.75,
            tint: ink::COOL,
            strength: 0.25,
            stopper: false,
        }
    }
    /// The neck's half width.
    pub fn neck(&self) -> f32 {
        match self.shape {
            Shape::Beaker => self.wide * 0.5,
            _ => self.wide * 0.13,
        }
    }
    /// The top of the body (where the neck starts).
    pub fn shoulder(&self) -> f32 {
        self.foot[1] - self.tall
    }
    /// The top of the neck.
    pub fn mouth(&self) -> f32 {
        match self.shape {
            Shape::Beaker => self.shoulder(),
            _ => self.shoulder() - self.tall * 0.32,
        }
    }
    /// Half the body's width at height `f` up the body (0 the bottom, 1 the shoulder).
    pub fn half_at(&self, f: f32) -> f32 {
        let (w, n) = (self.wide * 0.5, self.neck());
        let f = f.clamp(0., 1.);
        match self.shape {
            Shape::Conical => w + (n - w) * f,
            Shape::Beaker => w,
            Shape::Round => {
                // A circle of radius w whose top meets the neck.
                let y = f * self.tall - w;
                let r = (w * w - y * y).max(0.).sqrt();
                if f > 0.5 { r.max(n) } else { r }
            }
        }
    }
    fn outline_side(&self, side: f32) -> Vec<[f32; 2]> {
        let mut pts: Vec<[f32; 2]> = (0..=24)
            .map(|i| {
                let f = i as f32 / 24.;
                [
                    self.foot[0] + side * self.half_at(f),
                    self.foot[1] - f * self.tall,
                ]
            })
            .collect();
        pts.push([self.foot[0] + side * self.neck(), self.mouth()]);
        pts
    }
    /// The liquid's surface height on the stage.
    pub fn surface(&self) -> f32 {
        self.foot[1] - self.level.clamp(0., 1.) * self.tall
    }
    /// A place in the liquid for the unit square's point `uv` (u across, v down from the
    /// surface), kept `margin` inside the glass.
    pub fn place(&self, uv: [f32; 2], margin: f32) -> [f32; 2] {
        let top = self.surface() + margin;
        let bottom = self.foot[1] - margin;
        let y = top + (bottom - top) * uv[1];
        let f = (self.foot[1] - y) / self.tall.max(1e-6);
        let half = (self.half_at(f) - margin).max(0.);
        [self.foot[0] + (uv[0] * 2. - 1.) * half, y]
    }
    pub fn draw_liquid(&self, stage: &mut Stage) {
        let n = 40;
        let lv = self.level.clamp(0., 1.);
        for i in 0..n {
            let (f0, f1) = (lv * i as f32 / n as f32, lv * (i + 1) as f32 / n as f32);
            let half = self.half_at((f0 + f1) * 0.5) - 0.006;
            if half <= 0. {
                continue;
            }
            let (y0, y1) = (self.foot[1] - f1 * self.tall, self.foot[1] - f0 * self.tall);
            // Deeper toward the bottom.
            let depth = 1. - (f0 + f1) * 0.5 / lv.max(1e-3);
            stage.rect(
                [self.foot[0] - half, y0],
                [self.foot[0] + half, y1 + 0.001],
                0.,
                shade(self.tint, 0.2 + 0.4 * depth),
                0.1 + 0.4 * self.strength.clamp(0., 1.) * (0.6 + 0.4 * depth),
                0.,
            );
        }
        let s = self.surface();
        let h = self.half_at(lv) - 0.006;
        stage.line(
            [self.foot[0] - h, s],
            [self.foot[0] + h, s],
            pen::FINE,
            light(self.tint, 0.4),
            0.6,
            0.4,
        );
    }
    pub fn draw_glass(&self, stage: &mut Stage) {
        let rim = light(ink::COOL, 0.35);
        for side in [-1f32, 1.] {
            let pts = self.outline_side(side);
            stage.path(&pts, pen::BOLD * 1.4, ink::COOL, 0.07, 0.);
            stage.path(&pts, pen::LINE, ink::COOL, 0.22, 0.);
            stage.path(&pts, pen::HAIR * 1.5, light(rim, 0.4), 0.9, 0.);
        }
        let w = self.half_at(0.);
        stage.line(
            [self.foot[0] - w, self.foot[1]],
            [self.foot[0] + w, self.foot[1]],
            pen::LINE,
            rim,
            0.7,
            0.,
        );
        // The lip, and a reflection down the upper left of the body.
        let n = self.neck();
        stage.line(
            [self.foot[0] - n - 0.008, self.mouth()],
            [self.foot[0] + n + 0.008, self.mouth()],
            pen::LINE,
            rim,
            0.8,
            0.,
        );
        let hl: Vec<[f32; 2]> = (3..14)
            .map(|i| {
                let f = i as f32 / 24.;
                [
                    self.foot[0] - self.half_at(f) * 0.78,
                    self.foot[1] - f * self.tall,
                ]
            })
            .collect();
        stage.path(&hl, pen::LINE, ink::INK, 0.1, 0.);
        if self.stopper {
            let m = self.mouth();
            stage.rect(
                [self.foot[0] - n * 1.1, m - 0.035],
                [self.foot[0] + n * 0.9, m + 0.012],
                0.006,
                shade(ink::WARM, 0.55),
                1.,
                0.,
            );
        }
    }
    /// The molecules: for each kind, how many glyphs and how drawn; each glyph keeps its
    /// place as the counts change (a kind's i-th glyph always sits at the same point).
    pub fn draw_molecules(&self, stage: &mut Stage, kinds: &[(usize, Glyph)], r: f32) {
        let k = kinds.len().max(1);
        for (s, (n, g)) in kinds.iter().enumerate() {
            for i in 0..(*n).min(2000) {
                let at = self.glyph_at(k, s, i, r);
                let j = i * k + s;
                let turn = spread(j.wrapping_mul(31).wrapping_add(7))[0] * std::f32::consts::TAU;
                g.draw(stage, at, r, turn);
            }
        }
    }
    pub fn draw(&self, stage: &mut Stage) {
        self.draw_liquid(stage);
        self.draw_glass(stage);
    }
    /// Where the `i`-th glyph of the kind in `slot` stands when `kinds` kinds of glyph of
    /// radius `r` are drawn by [`Flask::draw_molecules`].
    pub fn glyph_at(&self, kinds: usize, slot: usize, i: usize, r: f32) -> [f32; 2] {
        self.place(spread(i * kinds.max(1) + slot), r * 2.2)
    }
    /// The reactions the model has just made happen, one flash for every `per` of them (as a
    /// glyph is `per` molecules), each on a glyph of the kind it made, picked by its ordinal,
    /// fading over `frames` frames.
    pub fn draw_flashes(
        &self,
        stage: &mut Stage,
        kinds: &[(usize, Glyph)],
        flashes: &[Flash],
        per: u64,
        r: f32,
        frames: usize,
    ) {
        let per = per.max(1);
        for f in flashes.iter().filter(|f| f.ordinal % per == 0) {
            let n = kinds.get(f.slot).map_or(0, |k| k.0.min(2000));
            if n == 0 {
                continue;
            }
            let i = ((f.ordinal / per).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as usize % n;
            let at = self.glyph_at(kinds.len(), f.slot, i, r);
            let fade = 1. - f.age as f32 / frames.max(1) as f32;
            stage.disc(at, r * 1.8, f.ink, 0.2 * fade, 0.8);
            stage.ring(at, r * 2.4, r * 0.45, f.ink, fade, 1.2);
        }
    }
}

/// Frames a reaction's flash lasts, and how many flashes may light over them.
pub const FLASH_FRAMES: usize = 10;
pub const FLASHES: u64 = 24;

/// The steps of each kind a model has taken so far, as they stood at each of the last
/// [`FLASH_FRAMES`] frames (and one more), the newest last: what the flasks flash.
#[derive(Clone, Debug, Default)]
pub struct Recent {
    frames: std::collections::VecDeque<Vec<u64>>,
}

impl Recent {
    /// Keep the steps taken so far as they stand this frame (a frame with no stepping keeps
    /// them unchanged, so the flashes fade).
    pub fn keep(&mut self, fired: &[u64]) {
        self.frames.push_back(fired.to_vec());
        while self.frames.len() > FLASH_FRAMES + 1 {
            self.frames.pop_front();
        }
    }
    /// The steps taken, of every kind, over the frames kept.
    pub fn lately(&self) -> u64 {
        match (self.frames.front(), self.frames.back()) {
            (Some(a), Some(b)) => b.iter().zip(a).map(|(b, a)| b.saturating_sub(*a)).sum(),
            _ => 0,
        }
    }
    /// How many steps a flash stands for: `base` (as many as a glyph is molecules), or a
    /// round multiple of it when the steps come so fast that more than [`FLASHES`] would
    /// light over the frames kept.
    pub fn per(&self, base: u64) -> u64 {
        let n = self.lately();
        let base = base.max(1);
        [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000]
            .iter()
            .map(|f| f * base)
            .find(|p| n / p <= FLASHES)
            .unwrap_or(10_000 * base)
    }
    /// The steps taken in the frames kept, one flash for every [`Recent::per`] of them: every
    /// step whose ordinal is a whole multiple of that, of kind `i` flashing on the glyphs of
    /// `ways[i].0` in the ink `ways[i].1` (a refill can start a count again: nothing flashes
    /// across it).
    pub fn flashes(&self, base: u64, ways: &[(usize, Rgb)]) -> Vec<Flash> {
        let per = self.per(base);
        let mut out = Vec::new();
        let frames: Vec<&Vec<u64>> = self.frames.iter().collect();
        for (age, w) in frames.windows(2).rev().enumerate() {
            let [older, newer] = w else { continue };
            for ((slot, ink), (a, b)) in ways.iter().zip(older.iter().zip(newer.iter())) {
                let first = (a / per + 1) * per;
                for ordinal in (first..=*b).step_by(per as usize).take(FLASHES as usize) {
                    out.push(Flash {
                        ordinal,
                        slot: *slot,
                        age,
                        ink: *ink,
                    });
                }
            }
        }
        out
    }
}

/// A reaction the model has just made happen, to flash in a flask: its ordinal among the
/// events of its kind, the slot (in the kinds drawn) of the kind whose glyph it flashes, how
/// many frames ago it happened, and its ink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flash {
    pub ordinal: u64,
    pub slot: usize,
    pub age: usize,
    pub ink: Rgb,
}

/// A retort stand: a heavy foot, a rod at `x` from the bench `floor` up to `top`, and a clamp
/// reaching to `grip`.
pub fn stand(stage: &mut Stage, x: f32, floor: f32, top: f32, grip: [f32; 2]) {
    let metal = ink::mix(ink::MUTED, ink::WALL, 0.4);
    stage.rect(
        [x - 0.06, floor - 0.018],
        [x + 0.09, floor],
        0.004,
        shade(metal, 0.4),
        1.,
        0.,
    );
    stage.line([x, floor - 0.018], [x, top], pen::BOLD * 0.8, metal, 1., 0.);
    stage.line(
        [x - 0.002, floor - 0.018],
        [x - 0.002, top],
        pen::HAIR,
        light(metal, 0.5),
        0.7,
        0.,
    );
    stage.line([x, grip[1]], grip, pen::LINE, metal, 1., 0.);
    stage.rect(
        [x - 0.012, grip[1] - 0.012],
        [x + 0.012, grip[1] + 0.012],
        0.004,
        shade(metal, 0.2),
        1.,
        0.,
    );
    stage.rect(
        [grip[0] - 0.02, grip[1] - 0.014],
        [grip[0] + 0.02, grip[1] + 0.014],
        0.006,
        shade(ink::WARM, 0.5),
        1.,
        0.,
    );
}

/// The bench top: a line the glassware stands on, from `x0` to `x1` at `y`.
pub fn bench(stage: &mut Stage, x0: f32, x1: f32, y: f32) {
    stage.rect([x0, y], [x1, y + 0.03], 0.004, ink::WALL, 0.7, 0.);
    stage.line([x0, y], [x1, y], pen::FINE, light(ink::WALL, 0.4), 0.9, 0.);
}

/// A thermometer standing with its bulb at `bulb`, its scale `lo`..`hi` kelvin over `tall`,
/// reading `kelvin`; the reading written beside it.
pub fn thermometer(stage: &mut Stage, bulb: [f32; 2], tall: f32, lo: f64, hi: f64, kelvin: f64) {
    let f = ((kelvin - lo) / (hi - lo)).clamp(0., 1.) as f32;
    let (x, y) = (bulb[0], bulb[1]);
    let top = y - tall;
    stage.rect([x - 0.011, top], [x + 0.011, y], 0.011, ink::COOL, 0.1, 0.);
    outline(
        stage,
        [x - 0.011, top],
        [x + 0.011, y - 0.01],
        pen::HAIR,
        light(ink::COOL, 0.3),
        0.5,
    );
    let col = ink::heat(f);
    stage.disc(bulb, 0.02, col, 1., 0.5);
    let column = y - 0.015 - (tall - 0.03) * (0.05 + 0.95 * f);
    stage.rect([x - 0.004, column], [x + 0.004, y], 0.004, col, 1., 0.5);
    for i in 0..=7 {
        let ty = y - 0.015 - (tall - 0.03) * (0.05 + 0.95 * i as f32 / 7.);
        stage.line(
            [x + 0.011, ty],
            [x + 0.022, ty],
            pen::HAIR,
            ink::MUTED,
            0.7,
            0.,
        );
    }
    stage.tag(
        [x + 0.02, top + 0.01],
        format!("{kelvin} K", kelvin = crate::short(kelvin)),
        ink::INK,
        Anchor::Start,
    );
}

/// A bath of water from `min` to `max` round the foot of a vessel, as warm as `f` (0..1 of
/// its scale).
pub fn bath(stage: &mut Stage, min: [f32; 2], max: [f32; 2], f: f32) {
    liquid(
        stage,
        [min[0], min[1] + 0.03],
        max,
        ink::mix(ink::COOL, ink::heat(f), 0.5),
        0.35,
    );
    glass(stage, min, max);
}

/// A burette: a graduated tube from `top` down `tall` at `x`, holding liquid of `color` down
/// to `share` (1 full, 0 empty), a stopcock and a tip; a drop below it while `dropping`.
pub fn burette(
    stage: &mut Stage,
    x: f32,
    top: f32,
    tall: f32,
    share: f32,
    color: Rgb,
    dropping: bool,
) {
    let w = 0.016;
    let bottom = top + tall;
    let level = top + tall * (1. - share.clamp(0., 1.));
    stage.rect([x - w, level], [x + w, bottom], 0., color, 0.45, 0.);
    stage.line(
        [x - w, level],
        [x + w, level],
        pen::FINE,
        light(color, 0.4),
        0.9,
        0.4,
    );
    glass(stage, [x - w - 0.003, top], [x + w + 0.003, bottom]);
    for i in 0..=20 {
        let y = top + tall * i as f32 / 20.;
        let len = if i % 5 == 0 { 0.014 } else { 0.007 };
        stage.line([x - w, y], [x - w + len, y], pen::HAIR, ink::INK, 0.45, 0.);
    }
    // The stopcock and the tip.
    stage.rect(
        [x - 0.028, bottom + 0.004],
        [x + 0.028, bottom + 0.018],
        0.005,
        shade(ink::MUTED, 0.3),
        1.,
        0.,
    );
    stage.line(
        [x, bottom],
        [x, bottom + 0.05],
        pen::LINE,
        light(ink::COOL, 0.3),
        0.6,
        0.,
    );
    if dropping {
        stage.disc([x, bottom + 0.068], 0.006, color, 0.9, 0.5);
    }
}

/// A pH meter: a box at `at` showing `ph`, its probe on a cable down to `tip`.
pub fn ph_meter(stage: &mut Stage, at: [f32; 2], tip: [f32; 2], ph: f64) {
    let (a, b) = ([at[0] - 0.1, at[1] - 0.055], [at[0] + 0.1, at[1] + 0.055]);
    stage.rect(a, b, 0.012, shade(ink::MUTED, 0.6), 1., 0.);
    stage.rect(
        [a[0] + 0.015, a[1] + 0.015],
        [b[0] - 0.015, b[1] - 0.03],
        0.004,
        [0.06, 0.12, 0.08],
        1.,
        0.,
    );
    stage.tag(
        [at[0], at[1] - 0.008],
        format!("pH {ph}", ph = crate::short(ph)),
        ink::GREEN,
        Anchor::Middle,
    );
    // The cable, then the probe standing into the liquid.
    let bend = [tip[0], at[1]];
    stage.path(&[[a[0], at[1]], bend], pen::FINE, ink::DIM, 1., 0.);
    stage.line(bend, [tip[0], tip[1] - 0.16], pen::FINE, ink::DIM, 1., 0.);
    stage.rect(
        [tip[0] - 0.009, tip[1] - 0.16],
        [tip[0] + 0.009, tip[1]],
        0.008,
        shade(ink::MUTED, 0.2),
        0.9,
        0.,
    );
    stage.disc(tip, 0.012, light(ink::COOL, 0.3), 0.6, 0.2);
}

/// A panel standing on the bench, framed, from `min` to `max`.
pub fn panel(stage: &mut Stage, min: [f32; 2], max: [f32; 2], title: &str) {
    stage.rect(min, max, 0.01, [0.02, 0.03, 0.05], 0.85, 0.);
    outline(stage, min, max, pen::HAIR, ink::DIM, 0.9);
    stage.tag(
        [min[0] + 0.015, min[1] + 0.03],
        title,
        ink::MUTED,
        Anchor::Start,
    );
}

/// A reaction's energy along the way from reactants to products, in kJ/mol: the reactants
/// at 0, the top of the barrier at `barrier`, the products at `end`; a second, lower barrier
/// (with a catalyst) as `other`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    pub barrier: f64,
    pub end: f64,
    pub other: Option<f64>,
}

impl Profile {
    /// The energy at `f` (0 reactants .. 1 products) over a barrier `top`.
    pub fn at(&self, f: f64, top: f64) -> f64 {
        // A smooth step from 0 to `end`, and a bump reaching `top` at the middle.
        let step = self.end * 0.5 * (1. + ((f - 0.5) * 9.).tanh());
        let bump = (-((f - 0.5) / 0.13).powi(2)).exp();
        step + (top - self.end * 0.5) * bump
    }
    /// Drawn in a panel from `min` to `max`, with its energies in kJ/mol written.
    pub fn draw(&self, stage: &mut Stage, min: [f32; 2], max: [f32; 2], labels: [&str; 2]) {
        panel(stage, min, max, "energy along the reaction, kJ/mol");
        let tops = [self.barrier, self.other.unwrap_or(self.barrier)];
        let hi = tops.iter().fold(self.end.max(0.), |a, b| a.max(*b)) * 1.15;
        let lo = self.end.min(0.) - hi * 0.15;
        let (x0, x1) = (min[0] + 0.05, max[0] - 0.05);
        let (y0, y1) = (min[1] + 0.07, max[1] - 0.04);
        let x = |f: f64| x0 + (x1 - x0) * f as f32;
        let y = |e: f64| y1 - (y1 - y0) * ((e - lo) / (hi - lo).max(1e-9)) as f32;
        let curve = |top: f64| -> Vec<[f32; 2]> {
            (0..=60)
                .map(|i| {
                    let f = f64::from(i) / 60.;
                    [x(f), y(self.at(f, top))]
                })
                .collect()
        };
        let lit = self.other.is_none();
        stage.path(
            &curve(self.barrier),
            if lit { pen::LINE } else { pen::FINE },
            if lit { ink::GOLD } else { ink::DIM },
            0.95,
            if lit { 0.5 } else { 0. },
        );
        if let Some(t) = self.other {
            crate::kit::glow_path(stage, &curve(t), pen::FINE, ink::GOLD, 0.9);
        }
        // The barrier and the heat, as the model holds them.
        let top = self.other.unwrap_or(self.barrier);
        let xm = x(0.5);
        stage.arrow(
            [x(0.3), y(0.)],
            [x(0.3), y(top)],
            pen::HAIR,
            ink::INK,
            0.7,
            0.,
        );
        stage.tag(
            [x(0.3) - 0.01, y(top * 0.5)],
            format!("Ea {top}", top = crate::short(top)),
            ink::INK,
            Anchor::End,
        );
        stage.line([x(0.), y(0.)], [xm, y(0.)], pen::HAIR, ink::DIM, 0.8, 0.);
        if self.end.abs() > 0.5 {
            stage.arrow(
                [x(0.97), y(0.)],
                [x(0.97), y(self.end)],
                pen::HAIR,
                ink::INK,
                0.7,
                0.,
            );
            stage.line([xm, y(0.)], [x(1.), y(0.)], pen::HAIR, ink::DIM, 0.6, 0.);
        }
        stage.tag(
            [x(0.95), y(self.end * 0.5) + 0.008],
            format!("ΔH {}", crate::signed(self.end)),
            ink::INK,
            Anchor::End,
        );
        stage.tag([x(0.), y(0.) - 0.02], labels[0], ink::MUTED, Anchor::Start);
        stage.tag(
            [x(0.8), y(self.end) + 0.035],
            labels[1],
            ink::MUTED,
            Anchor::Middle,
        );
    }
}

/// A dial meter at `at`, `r` across, its needle at `f` (−1 full left .. 1 full right, 0
/// upright), its name under it and its reading written in it.
pub fn dial(stage: &mut Stage, at: [f32; 2], r: f32, f: f32, name: &str, reading: String) {
    stage.disc(at, r, shade(ink::MUTED, 0.75), 1., 0.);
    stage.disc(at, r * 0.86, [0.85, 0.83, 0.76], 0.95, 0.);
    for i in 0..=10 {
        let a = i as f32 / 10. * 2. - 1.;
        let (s, c) = (a.sin(), a.cos());
        let len = if i % 5 == 0 { 0.2 } else { 0.1 };
        stage.line(
            [
                at[0] + s * r * (0.74 - len),
                at[1] + r * 0.25 - c * r * (0.74 - len),
            ],
            [at[0] + s * r * 0.74, at[1] + r * 0.25 - c * r * 0.74],
            pen::HAIR,
            ink::WALL,
            0.9,
            0.,
        );
    }
    let a = f.clamp(-1., 1.);
    let pivot = [at[0], at[1] + r * 0.25];
    stage.line(
        pivot,
        [pivot[0] + a.sin() * r * 0.7, pivot[1] - a.cos() * r * 0.7],
        pen::FINE,
        ink::HOT,
        1.,
        0.,
    );
    stage.disc(pivot, r * 0.07, ink::WALL, 1., 0.);
    stage.tag([at[0], at[1] + r + 0.035], name, ink::MUTED, Anchor::Middle);
    stage.tag(
        [at[0], at[1] + r + 0.075],
        reading,
        ink::INK,
        Anchor::Middle,
    );
}

/// A wire through `points`, copper under insulation.
pub fn wire(stage: &mut Stage, points: &[[f32; 2]]) {
    stage.path(points, pen::LINE, shade(ink::WARM, 0.45), 1., 0.);
    stage.path(points, pen::HAIR, light(ink::WARM, 0.2), 0.7, 0.);
}

/// A metal plate (an electrode) from `min` to `max` in `metal`'s ink.
pub fn plate(stage: &mut Stage, min: [f32; 2], max: [f32; 2], metal: Rgb) {
    stage.rect(min, max, 0.003, shade(metal, 0.35), 1., 0.);
    stage.line(
        [min[0] + 0.004, min[1] + 0.006],
        [min[0] + 0.004, max[1] - 0.006],
        pen::FINE,
        light(metal, 0.4),
        0.8,
        0.,
    );
}

/// A glass tube through `points`, `half` wide, filled with `fill` as strongly as `alpha`.
pub fn tube(stage: &mut Stage, points: &[[f32; 2]], half: f32, fill: Rgb, alpha: f32) {
    stage.path(points, half + 0.004, light(ink::COOL, 0.35), 0.45, 0.);
    stage.path(points, half, [0.03, 0.05, 0.08], 1., 0.);
    stage.path(points, half * 0.9, fill, alpha, 0.);
}

/// Another picture drawn `k` times its size with its origin at `at`, keeping only the
/// labels `keep` says.
pub fn placed(stage: &mut Stage, inner: Stage, at: [f32; 2], k: f32, keep: impl Fn(&str) -> bool) {
    let p = |q: [f32; 2]| [at[0] + q[0] * k, at[1] + q[1] * k];
    for mut sp in inner.sprites {
        sp.a = p(sp.a);
        sp.b = match sp.shape {
            crate::Shape::Ring => [sp.b[0] * k, sp.b[1]],
            crate::Shape::Disc => sp.b,
            _ => p(sp.b),
        };
        sp.size *= k;
        stage.sprites.push(sp);
    }
    for mut t in inner.tags {
        if keep(&t.text) {
            t.at = p(t.at);
            stage.tags.push(t);
        }
    }
}

/// Where Q stands against K on a scale of powers of ten (K in the middle, one power of ten
/// each way): the needle's place, 0..1.
pub fn quotient_place(q: f64, k: f64) -> f32 {
    (0.5 + 0.5 * (q.max(1e-12) / k.max(1e-12)).log10()).clamp(0., 1.) as f32
}

/// A scale from `min` to `max` with K marked in its middle and a needle at Q.
pub fn quotient_scale(stage: &mut Stage, min: [f32; 2], max: [f32; 2], q: f64, k: f64, unit: &str) {
    panel(stage, min, max, "Q against K");
    let (x0, x1) = (min[0] + 0.05, max[0] - 0.05);
    let y = max[1] - 0.08;
    let x = |f: f32| x0 + (x1 - x0) * f;
    stage.line([x0, y], [x1, y], pen::FINE, ink::MUTED, 0.8, 0.);
    for (i, t) in ["K/10", "K", "10 K"].iter().enumerate() {
        let f = i as f32 * 0.5;
        stage.line(
            [x(f), y - 0.012],
            [x(f), y + 0.012],
            pen::FINE,
            ink::MUTED,
            0.9,
            0.,
        );
        stage.tag([x(f), y + 0.045], *t, ink::MUTED, Anchor::Middle);
    }
    let f = quotient_place(q, k);
    let top = min[1] + 0.12;
    stage.line(
        [x(f), top],
        [x(f), y + 0.005],
        pen::LINE,
        ink::GREEN,
        1.,
        0.8,
    );
    stage.disc([x(f), top], 0.009, ink::GREEN, 1., 0.8);
    let anchor = if f < 0.3 {
        Anchor::Start
    } else if f > 0.7 {
        Anchor::End
    } else {
        Anchor::Middle
    };
    stage.tag(
        [x(f), top - 0.025],
        format!("Q {}", crate::short(q)),
        ink::GREEN,
        anchor,
    );
    stage.tag(
        [max[0] - 0.015, min[1] + 0.03],
        format!("K {} {unit}", crate::short(k)),
        ink::INK,
        Anchor::End,
    );
}

/// A + B ⇌ C in a vessel: A and B as balls, C as the two bonded; `per` molecules a glyph.
pub fn reacting(m: &crate::math::MassAction, per: u64) -> Vec<(usize, Glyph)> {
    let ink_of = |i: usize| m.e.names.get(i).map_or(ink::INK, |n| n.1);
    vec![
        (glyphs(m.count(0), per), Glyph::Ball(ink_of(0))),
        (glyphs(m.count(1), per), Glyph::Ball(ink_of(1))),
        (glyphs(m.count(2), per), Glyph::Pair(ink_of(0), ink_of(1))),
    ]
}

/// Each named kind whose key the picture breaks: its key in the legend (2D and 3D) is a colour
/// no molecule is drawn in, or its line in the plot is another colour.
#[cfg(test)]
pub(crate) fn broken_keys(m: &dyn crate::Model, names: &[&str]) -> Vec<String> {
    let mut stage = Stage::default();
    m.draw(&mut stage);
    let flat = m.solid().map(|s| s.flat).unwrap_or_default();
    let key = |s: &Stage, name: &str| {
        let t = s
            .tags
            .iter()
            .find(|t| t.text.starts_with(&format!("{name} ")));
        t.map(|t| t.color)
    };
    let plot = m.plot();
    names
        .iter()
        .filter(|name| {
            let Some(k) = key(&stage, name) else {
                return true;
            };
            let drawn = (stage.sprites.iter())
                .any(|d| d.shape == crate::Shape::Disc && [k, shade(k, 0.35)].contains(&d.color));
            let plotted = plot
                .series
                .iter()
                .filter(|l| l.name == **name)
                .all(|l| l.color == k);
            !drawn || !plotted || key(&flat, name) != Some(k)
        })
        .map(|name| name.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_starts_at_zero_reaches_its_barrier_and_ends_at_its_heat() {
        let p = Profile {
            barrier: 45.,
            end: -20.,
            other: None,
        };
        assert!(p.at(0., 45.).abs() < 0.01);
        assert!((p.at(1., 45.) + 20.).abs() < 0.01);
        assert!((p.at(0.5, 45.) - 45.).abs() < 0.01);
    }

    #[test]
    fn places_in_the_liquid_stay_inside_the_glass() {
        for shape in [Shape::Conical, Shape::Round, Shape::Beaker] {
            let f = Flask::new(shape, [0.5, 0.9], 0.4, 0.5);
            for i in 0..500 {
                let p = f.place(spread(i), 0.01);
                assert!(p[1] >= f.surface() - 1e-5 && p[1] <= f.foot[1]);
                let h = f.half_at((f.foot[1] - p[1]) / f.tall);
                assert!((p[0] - f.foot[0]).abs() <= h + 1e-5);
            }
        }
    }
}
