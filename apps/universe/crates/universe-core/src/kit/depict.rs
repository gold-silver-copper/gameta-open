//! The shared pictures. Each is a plain struct a lens fills from its model and draws with
//! `.draw(stage)`; the numbers, counts, sizes and signs all come from the lens.

use super::look::{
    ball, block, glass, glow_path, light, liquid, outline, pen, scatter, shade, sign, support,
};
use crate::{Anchor, Rgb, Stage, ink};

/// A glass vessel (a beaker, a cuvette, a tank) holding a liquid up to `level` (0 empty, 1
/// full), coloured as strongly as `strength`, with `particles` dots spread through it.
#[derive(Clone, Copy, Debug)]
pub struct Vessel {
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub level: f32,
    pub liquid: Rgb,
    pub strength: f32,
    pub particles: usize,
    pub particle: Rgb,
    /// Graduation marks along the left side (none: 0).
    pub marks: usize,
}

impl Vessel {
    pub fn new(min: [f32; 2], max: [f32; 2]) -> Self {
        Self {
            min,
            max,
            level: 0.85,
            liquid: ink::COOL,
            strength: 0.3,
            particles: 0,
            particle: ink::GOLD,
            marks: 0,
        }
    }
    /// The inside of the vessel, under its glass.
    pub fn inner(&self) -> ([f32; 2], [f32; 2]) {
        let t = 0.008;
        (
            [self.min[0] + t, self.min[1]],
            [self.max[0] - t, self.max[1] - t],
        )
    }
    /// Filled so that the liquid's surface is at the stage height `y`.
    pub fn fill_to(mut self, y: f32) -> Self {
        let (a, b) = self.inner();
        self.level = ((b[1] - y) / (b[1] - a[1]).max(1e-6)).clamp(0., 1.);
        self
    }
    /// Where the liquid's surface is.
    pub fn surface(&self) -> f32 {
        let (a, b) = self.inner();
        b[1] - (b[1] - a[1]) * self.level.clamp(0., 1.)
    }
    pub fn draw(&self, stage: &mut Stage) {
        let (a, b) = self.inner();
        let top = self.surface();
        liquid(stage, [a[0], top], b, self.liquid, self.strength);
        if self.particles > 0 {
            scatter(
                stage,
                [a[0] + 0.004, top + 0.006],
                [b[0] - 0.004, b[1] - 0.004],
                self.particles,
                0.006,
                self.particle,
                0.3,
            );
        }
        for i in 1..=self.marks {
            let y = b[1] - (b[1] - a[1]) * i as f32 / (self.marks + 1) as f32;
            let len = if i % 2 == 0 { 0.03 } else { 0.018 };
            stage.line(
                [self.min[0] + 0.012, y],
                [self.min[0] + 0.012 + len, y],
                pen::HAIR,
                ink::INK,
                0.35,
                0.,
            );
        }
        glass(stage, self.min, self.max);
    }
}

/// A beam of light from `from` to `to`, as wide as `width`, as bright as `strength` (0..1).
#[derive(Clone, Copy, Debug)]
pub struct Beam {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub width: f32,
    pub strength: f32,
    pub color: Rgb,
}

impl Beam {
    pub fn draw(&self, stage: &mut Stage) {
        let s = self.strength.clamp(0., 1.);
        if s <= 0. {
            return;
        }
        let w = self.width.max(0.001);
        stage.line(self.from, self.to, w * 1.8, self.color, 0.06 * s, 0.);
        stage.line(self.from, self.to, w, self.color, 0.22 * s, 0.9 * s);
        stage.line(
            self.from,
            self.to,
            w * 0.3,
            light(self.color, 0.6),
            0.4 + 0.6 * s,
            0.6 * s,
        );
    }
}

/// A lipid bilayer standing at `x` from `top` to `bottom`, with protein channels at the
/// heights in `channels`, and `charge` sign pairs held across it (negative: the left side
/// negative, the right positive; positive: the other way; 0: none).
#[derive(Clone, Debug)]
pub struct Membrane {
    pub x: f32,
    pub top: f32,
    pub bottom: f32,
    pub channels: Vec<f32>,
    pub charge: i32,
}

impl Membrane {
    /// Half the bilayer's thickness.
    pub const HALF: f32 = 0.028;
    pub fn new(x: f32, top: f32, bottom: f32) -> Self {
        Self {
            x,
            top,
            bottom,
            channels: Vec::new(),
            charge: 0,
        }
    }
    pub fn draw(&self, stage: &mut Stage) {
        let (x, h) = (self.x, Self::HALF);
        let head = ink::LIPID;
        let gap = 0.018;
        let n = ((self.bottom - self.top) / gap).floor().max(1.) as usize;
        // The oily middle, faintly lit.
        stage.rect(
            [x - h * 0.6, self.top],
            [x + h * 0.6, self.bottom],
            0.004,
            shade(ink::GOLD, 0.6),
            0.35,
            0.,
        );
        let blocked = |y: f32| self.channels.iter().any(|c| (y - c).abs() < 0.035);
        for i in 0..n {
            let y = self.top + (i as f32 + 0.5) * gap;
            if blocked(y) {
                continue;
            }
            for side in [-1f32, 1.] {
                // Two tails from each head into the middle.
                let hx = x + side * h;
                for dy in [-0.003f32, 0.003] {
                    stage.line(
                        [hx - side * 0.004, y + dy],
                        [x + side * 0.003, y + dy * 1.6],
                        pen::HAIR,
                        shade(ink::GOLD, 0.25),
                        0.7,
                        0.,
                    );
                }
                ball(stage, [hx, y], 0.0075, head, 0.);
            }
        }
        for c in &self.channels {
            // A protein spanning the bilayer, with its water-filled pore.
            let (a, b) = ([x - h - 0.01, c - 0.03], [x + h + 0.01, c + 0.03]);
            stage.rect(a, b, 0.018, shade(ink::VIOLET, 0.5), 1., 0.3);
            stage.rect(
                [a[0] + 0.004, a[1] + 0.004],
                [b[0] - 0.004, c - 0.004],
                0.012,
                shade(ink::VIOLET, 0.15),
                1.,
                0.,
            );
            stage.rect(
                [a[0] + 0.004, c + 0.004],
                [b[0] - 0.004, b[1] - 0.004],
                0.012,
                shade(ink::VIOLET, 0.25),
                1.,
                0.,
            );
            stage.line(
                [a[0] - 0.006, *c],
                [b[0] + 0.006, *c],
                0.0035,
                shade(ink::COOL, 0.5),
                1.,
                0.4,
            );
        }
        let marks = self.charge.unsigned_abs().min(40) as usize;
        for i in 0..marks {
            let y = self.top + (self.bottom - self.top) * (i as f32 + 0.5) / 40.;
            let left_negative = self.charge < 0;
            let (lc, rc) = if left_negative {
                (ink::COOL, ink::HOT)
            } else {
                (ink::HOT, ink::COOL)
            };
            sign(stage, [x - h - 0.018, y], 0.011, !left_negative, lc);
            sign(stage, [x + h + 0.018, y], 0.011, left_negative, rc);
        }
    }
}

/// A pipe from `x0` to `x1` round the axis at `cy`, its bore `half` either side, a liquid of
/// `color` inside, `tracers` (each a place along 0..1 and across −1..1) carried in it, and
/// optionally each shell's speed (axis first, out to the wall, as a share of `top`) drawn as
/// arrows from `profile_x`, with the law's profile beside it.
#[derive(Clone, Debug)]
pub struct Pipe {
    pub x0: f32,
    pub x1: f32,
    pub cy: f32,
    pub half: f32,
    pub color: Rgb,
    pub tracers: Vec<[f32; 2]>,
    pub profile_x: f32,
    /// Each shell's speed, axis to wall, and the law's speed at each, in stage widths.
    pub profile: Vec<f32>,
    pub law: Vec<f32>,
}

impl Pipe {
    pub fn new(x0: f32, x1: f32, cy: f32, half: f32) -> Self {
        Self {
            x0,
            x1,
            cy,
            half,
            color: ink::COOL,
            tracers: Vec::new(),
            profile_x: x0 + 0.1,
            profile: Vec::new(),
            law: Vec::new(),
        }
    }
    pub fn draw(&self, stage: &mut Stage) {
        let (x0, x1, cy, h) = (self.x0, self.x1, self.cy, self.half);
        // The bore: liquid, lightest on the axis, darker toward the wall.
        const BANDS: usize = 10;
        for i in 0..BANDS {
            let f = i as f32 / BANDS as f32;
            for side in [-1f32, 1.] {
                let (ya, yb) = (cy + side * h * f, cy + side * h * (f + 1. / BANDS as f32));
                stage.rect(
                    [x0, ya.min(yb)],
                    [x1, ya.max(yb) + 0.0005],
                    0.,
                    shade(self.color, 0.35 + 0.35 * f),
                    0.22,
                    0.,
                );
            }
        }
        // The wall: a thick tube, lit along its outer edge.
        let t = 0.018;
        for side in [-1f32, 1.] {
            let (inner, outer) = (cy + side * h, cy + side * (h + t));
            stage.rect(
                [x0, inner.min(outer)],
                [x1, inner.max(outer)],
                0.003,
                shade(ink::WALL, 0.1),
                1.,
                0.,
            );
            stage.line(
                [x0, outer - side * 0.004],
                [x1, outer - side * 0.004],
                pen::FINE,
                light(ink::WALL, 0.45),
                0.9,
                0.,
            );
            stage.line(
                [x0, inner],
                [x1, inner],
                pen::HAIR,
                light(self.color, 0.2),
                0.6,
                0.3,
            );
        }
        for d in &self.tracers {
            let at = [
                x0 + (x1 - x0) * d[0].clamp(0., 1.),
                cy + d[1].clamp(-1., 1.) * h * 0.94,
            ];
            stage.disc(at, 0.0045, light(self.color, 0.3), 0.85, 0.5);
        }
        let n = self.profile.len();
        let px = self.profile_x;
        for (i, u) in self.profile.iter().enumerate().step_by(2) {
            let y = (i as f32 + 0.5) / n as f32 * h;
            for side in [-1f32, 1.] {
                let (a, b) = ([px, cy + side * y], [px + u, cy + side * y]);
                // A head on every other arrow, so the heads do not crowd into a fringe.
                if i % 4 == 0 {
                    stage.arrow(a, b, pen::FINE, light(self.color, 0.5), 0.9, 0.3);
                } else {
                    stage.line(a, b, pen::FINE, light(self.color, 0.5), 0.6, 0.2);
                }
            }
        }
        let m = self.law.len();
        if m > 1 {
            let pts: Vec<[f32; 2]> = (0..m * 2 - 1)
                .map(|k| {
                    // From the top wall through the axis to the bottom wall.
                    let (i, side) = if k < m {
                        (m - 1 - k, -1f32)
                    } else {
                        (k - m + 1, 1.)
                    };
                    let y = i as f32 / (m - 1) as f32 * h;
                    [px + self.law.get(i).copied().unwrap_or(0.), cy + side * y]
                })
                .collect();
            glow_path(stage, &pts, pen::FINE, ink::INK, 0.8);
        }
    }
}

/// A cell: a membrane round `at` of `radius`, cytoplasm inside, a nucleus, and `particles`
/// dots inside of `particle` ink.
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub at: [f32; 2],
    pub radius: f32,
    /// The cytoplasm's ink: by default the pink of a stained section, the nucleus violet.
    pub cytoplasm: Rgb,
    pub nucleus: bool,
    pub particles: usize,
    pub particle: Rgb,
}

impl Cell {
    pub fn new(at: [f32; 2], radius: f32) -> Self {
        Self {
            at,
            radius,
            cytoplasm: ink::mix(ink::PINK, ink::WARM, 0.45),
            nucleus: true,
            particles: 0,
            particle: ink::GOLD,
        }
    }
    pub fn draw(&self, stage: &mut Stage) {
        let (c, r) = (self.at, self.radius.max(0.005));
        // Cytoplasm, a little lighter toward the upper left as if lit.
        stage.disc(c, r, shade(self.cytoplasm, 0.5), 0.95, 0.);
        for i in 1..6 {
            let f = i as f32 / 6.;
            let at = [c[0] - r * 0.12 * f, c[1] - r * 0.14 * f];
            stage.disc(
                at,
                r * (1. - f * 0.8),
                shade(self.cytoplasm, 0.45 - 0.3 * f),
                0.4,
                0.,
            );
        }
        if self.nucleus {
            stage.disc(
                [c[0] - r * 0.15, c[1] - r * 0.1],
                r * 0.3,
                shade(ink::VIOLET, 0.4),
                0.9,
                0.2,
            );
            stage.ring(
                [c[0] - r * 0.15, c[1] - r * 0.1],
                r * 0.3,
                0.003,
                light(ink::VIOLET, 0.2),
                0.7,
                0.,
            );
        }
        if self.particles > 0 {
            let s = r * 0.68;
            let mut inside = Stage::default();
            scatter(
                &mut inside,
                [c[0] - s, c[1] - s],
                [c[0] + s, c[1] + s],
                self.particles * 2,
                0.005,
                self.particle,
                0.3,
            );
            // Only the dots inside the round cell (the square's corners are not the cell).
            let mut kept = 0;
            for sp in inside.sprites.chunks(2) {
                if let Some(d) = sp.first() {
                    let (dx, dy) = (d.a[0] - c[0], d.a[1] - c[1]);
                    if (dx * dx + dy * dy).sqrt() < r * 0.85 && kept < self.particles {
                        kept += 1;
                        stage.sprites.extend_from_slice(sp);
                    }
                }
            }
        }
        let skin = (r * 0.12).clamp(0.002, 0.007);
        stage.ring(c, r, skin, light(self.cytoplasm, 0.15), 0.95, 0.15);
        stage.ring(
            c,
            r - skin * 1.2,
            pen::HAIR,
            light(ink::GOLD, 0.3),
            0.45,
            0.,
        );
    }
}

/// A Petri dish round `at` of `radius`: glass rim, agar as rich as `food` (0..1), and cells
/// at places given as shares of the radius (−1..1 each way), each drawn as a short rod.
#[derive(Clone, Debug)]
pub struct Dish {
    pub at: [f32; 2],
    pub radius: f32,
    pub food: f32,
    pub cells: Vec<[f32; 2]>,
    pub cell: Rgb,
}

impl Dish {
    pub fn draw(&self, stage: &mut Stage) {
        let (c, r) = (self.at, self.radius);
        stage.disc(c, r + 0.03, shade(ink::COOL, 0.8), 0.6, 0.);
        // The agar, lit toward the middle, dimmer as the food runs short.
        let agar = ink::mix(ink::GOLD, ink::WARM, 0.3);
        for i in 0..18 {
            let f = i as f32 / 18.;
            stage.disc(
                c,
                r * (1. - f * 0.9),
                shade(agar, 0.55 - 0.3 * f),
                (0.04 + 0.07 * self.food.clamp(0., 1.)) * (0.7 + 0.3 * f),
                0.,
            );
        }
        for (i, q) in self.cells.iter().enumerate() {
            let at = [c[0] + q[0] * r, c[1] + q[1] * r];
            // Each rod lies its own way (only so they do not all line up).
            let a = i as f32 * 2.399_963;
            let (dx, dy) = (a.cos() * 0.004, a.sin() * 0.004);
            stage.line(
                [at[0] - dx, at[1] - dy],
                [at[0] + dx, at[1] + dy],
                0.0032,
                shade(self.cell, 0.2),
                0.9,
                0.35,
            );
            stage.line(
                [at[0] - dx * 0.6, at[1] - dy * 0.6 - 0.001],
                [at[0] + dx * 0.6, at[1] + dy * 0.6 - 0.001],
                0.0011,
                light(self.cell, 0.5),
                0.8,
                0.,
            );
        }
        // The glass: two rims and a highlight along the upper left.
        stage.ring(c, r + 0.012, 0.006, light(ink::COOL, 0.3), 0.35, 0.2);
        stage.ring(c, r + 0.026, pen::FINE, light(ink::COOL, 0.5), 0.5, 0.);
        let pts: Vec<[f32; 2]> = (0..=24)
            .map(|k| {
                let a = 3.4 + k as f32 / 24. * 1.3;
                [c[0] + (r + 0.019) * a.cos(), c[1] + (r + 0.019) * a.sin()]
            })
            .collect();
        stage.path(&pts, pen::FINE, ink::INK, 0.3, 0.3);
    }
}

/// An element's look: its ink (the CPK colours) and how big it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    H,
    C,
    N,
    O,
    Na,
    Cl,
    K,
}

impl Element {
    pub fn ink(self) -> Rgb {
        match self {
            Element::H => [0.92, 0.92, 0.92],
            Element::C => [0.45, 0.47, 0.5],
            Element::N => [0.35, 0.5, 1.0],
            Element::O => [1.0, 0.3, 0.28],
            Element::Na => [0.67, 0.36, 0.95],
            Element::Cl => [0.3, 0.9, 0.35],
            Element::K => [0.56, 0.25, 0.83],
        }
    }
    /// A radius in proportion to the element's covalent radius (H 31 pm … K 203 pm).
    pub fn radius(self) -> f32 {
        let pm = match self {
            Element::H => 31.,
            Element::C => 76.,
            Element::N => 71.,
            Element::O => 66.,
            Element::Na => 166.,
            Element::Cl => 102.,
            Element::K => 203.,
        };
        0.012 + pm / 203. * 0.03
    }
}

/// A molecule: atoms at places, bonds between them by index with their order.
#[derive(Clone, Debug, Default)]
pub struct Molecule {
    pub atoms: Vec<([f32; 2], Element)>,
    pub bonds: Vec<(usize, usize, u8)>,
    /// Drawn this many times its natural size.
    pub scale: f32,
}

impl Molecule {
    pub fn draw(&self, stage: &mut Stage) {
        let k = if self.scale > 0. { self.scale } else { 1. };
        for (i, j, order) in &self.bonds {
            if let (Some((a, _)), Some((b, _))) = (self.atoms.get(*i), self.atoms.get(*j)) {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = (dx * dx + dy * dy).sqrt().max(1e-6);
                let (nx, ny) = (-dy / len, dx / len);
                let n = (*order).clamp(1, 3);
                for s in 0..n {
                    let off = (s as f32 - (n as f32 - 1.) / 2.) * 0.012 * k;
                    let (p, q) = (
                        [a[0] + nx * off, a[1] + ny * off],
                        [b[0] + nx * off, b[1] + ny * off],
                    );
                    stage.line(p, q, 0.004 * k, shade(ink::MUTED, 0.3), 1., 0.);
                    stage.line(p, q, 0.0015 * k, light(ink::MUTED, 0.3), 0.8, 0.);
                }
            }
        }
        for (at, e) in &self.atoms {
            ball(stage, *at, e.radius() * k, e.ink(), 0.);
        }
    }
}

/// A coil spring from `from` to `to` (it stretches and squeezes with them), `coils` turns
/// of `radius`, drawn as a helix: the back of each turn darker than the front.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub coils: usize,
    pub radius: f32,
}

impl Spring {
    pub fn draw(&self, stage: &mut Stage) {
        let (a, b) = (self.from, self.to);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        let (ux, uy) = (dx / len, dy / len);
        let (nx, ny) = (-uy, ux);
        // Straight ends, then the helix between them.
        let end = (len * 0.06).min(0.03);
        let (s, e) = (
            [a[0] + ux * end, a[1] + uy * end],
            [b[0] - ux * end, b[1] - uy * end],
        );
        let metal = light(ink::MUTED, 0.1);
        stage.line(a, s, pen::LINE, metal, 1., 0.);
        stage.line(e, b, pen::LINE, metal, 1., 0.);
        let steps = self.coils.max(1) * 16;
        let at = |i: usize| {
            let f = i as f32 / steps as f32;
            let phase = f * self.coils as f32 * std::f32::consts::TAU;
            let along = len - 2. * end;
            let p = [s[0] + ux * along * f, s[1] + uy * along * f];
            // The coil leans a little as it turns, so front and back strokes cross.
            let lean = phase.cos() * self.radius * 0.35;
            (
                [
                    p[0] + nx * self.radius * phase.sin() + ux * lean,
                    p[1] + ny * self.radius * phase.sin() + uy * lean,
                ],
                phase.cos() > 0.,
            )
        };
        for pass in [false, true] {
            for i in 0..steps {
                let (p, front) = at(i);
                let (q, _) = at(i + 1);
                if front == pass {
                    let (c, alpha) = if front {
                        (light(metal, 0.3), 1.)
                    } else {
                        (shade(metal, 0.45), 0.9)
                    };
                    stage.line(
                        p,
                        q,
                        if front { pen::LINE } else { pen::FINE },
                        c,
                        alpha,
                        0.,
                    );
                }
            }
        }
    }
}

/// A spring from a wall at `wall_x` to a block centred at `at`, the block `size` across:
/// the oscillator's picture.
#[derive(Clone, Copy, Debug)]
pub struct SpringMass {
    pub wall_x: f32,
    pub at: [f32; 2],
    pub size: f32,
    pub color: Rgb,
    pub glow: f32,
}

impl SpringMass {
    pub fn draw(&self, stage: &mut Stage) {
        let (y, h) = (self.at[1], self.size * 0.5);
        support(
            stage,
            [self.wall_x, y - h * 2.2],
            [self.wall_x, y + h * 2.2],
            -1.,
        );
        // The floor it slides on.
        stage.line(
            [self.wall_x, y + h + 0.004],
            [crate::WIDTH - 0.06, y + h + 0.004],
            pen::FINE,
            ink::DIM,
            0.8,
            0.,
        );
        Spring {
            from: [self.wall_x, y],
            to: [self.at[0] - h, y],
            coils: 12,
            radius: h * 0.55,
        }
        .draw(stage);
        block(
            stage,
            [self.at[0] - h, y - h],
            [self.at[0] + h, y + h],
            self.color,
            self.glow,
        );
    }
}

/// Field lines of point charges at stage places (each with its charge in any one unit),
/// traced from the field the charges make, `per` lines from each charge of the sign that has
/// the most; none leave a stage edge. With `arrows`, a chevron along the field every so often.
#[derive(Clone, Debug)]
pub struct FieldLines {
    pub charges: Vec<([f32; 2], f64)>,
    pub per: usize,
    pub color: Rgb,
    pub arrows: bool,
}

impl FieldLines {
    /// The field at `p`, from charges at stage places (Coulomb's inverse square).
    pub fn field(&self, p: [f32; 2]) -> [f64; 2] {
        let mut e = [0f64; 2];
        for (c, q) in &self.charges {
            let (dx, dy) = (f64::from(p[0] - c[0]), f64::from(p[1] - c[1]));
            let r2 = (dx * dx + dy * dy).max(1e-8);
            let k = q / (r2 * r2.sqrt());
            e[0] += k * dx;
            e[1] += k * dy;
        }
        e
    }
    /// The traced lines, each a list of stage points.
    pub fn lines(&self) -> Vec<Vec<[f32; 2]>> {
        let pos: f64 = self.charges.iter().filter(|c| c.1 > 0.).map(|c| c.1).sum();
        let neg: f64 = -self
            .charges
            .iter()
            .filter(|c| c.1 < 0.)
            .map(|c| c.1)
            .sum::<f64>();
        // Trace with the field from the positive charges, against it from the negative.
        let way = if pos >= neg { 1. } else { -1. };
        let mut out = Vec::new();
        for (c, q) in &self.charges {
            if q * way <= 0. {
                continue;
            }
            for k in 0..self.per {
                let a = (k as f32 + 0.5) / self.per as f32 * std::f32::consts::TAU;
                let mut p = [c[0] + 0.03 * a.cos(), c[1] + 0.03 * a.sin()];
                let mut line = vec![p];
                for _ in 0..500 {
                    let e = self.field(p);
                    let m = (e[0] * e[0] + e[1] * e[1]).sqrt();
                    if m <= 0. || !m.is_finite() {
                        break;
                    }
                    let h = 0.006 * way;
                    p = [p[0] + (e[0] / m * h) as f32, p[1] + (e[1] / m * h) as f32];
                    let inside = (0.0..=crate::WIDTH).contains(&p[0])
                        && (0.0..=crate::HEIGHT).contains(&p[1]);
                    let into = self.charges.iter().any(|(o, _)| {
                        let (dx, dy) = (p[0] - o[0], p[1] - o[1]);
                        dx * dx + dy * dy < 0.02 * 0.02
                    });
                    if !inside || into {
                        break;
                    }
                    line.push(p);
                }
                out.push(line);
            }
        }
        out
    }
    pub fn draw(&self, stage: &mut Stage) {
        for line in self.lines() {
            let n = line.len().max(1) as f32;
            for (i, pair) in line.windows(2).enumerate() {
                if let [a, b] = pair {
                    // Brightest near the charge, fading out.
                    let alpha = 0.32 * (1. - i as f32 / n).powf(0.8) + 0.05;
                    stage.line(*a, *b, pen::HAIR * 1.4, self.color, alpha, 0.25);
                }
            }
            if self.arrows {
                for i in (40..line.len()).step_by(70) {
                    if let (Some(a), Some(b)) = (line.get(i - 1), line.get(i)) {
                        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                        let tip = [b[0] + dx * 2., b[1] + dy * 2.];
                        stage.arrow(*a, tip, pen::HAIR * 1.4, self.color, 0.7, 0.2);
                    }
                }
            }
        }
    }
}

/// A label in the kit's one place and ink for a picture's note: muted, at the top left.
pub fn note(stage: &mut Stage, text: impl Into<String>) {
    stage.tag([0.06, 0.07], text, ink::MUTED, Anchor::Start);
}

/// Lines of coloured text stacked down from `at`, a name and its ink each (a picture's key).
pub fn legend(stage: &mut Stage, at: [f32; 2], items: &[(String, Rgb)]) {
    for (i, (t, c)) in items.iter().enumerate() {
        stage.tag(
            [at[0], at[1] + 0.045 * i as f32],
            t.clone(),
            *c,
            Anchor::Start,
        );
    }
}

/// A value beside the thing it measures, in the ink of that thing.
pub fn readout(stage: &mut Stage, at: [f32; 2], text: impl Into<String>, c: Rgb) {
    stage.tag(at, text, c, Anchor::Middle);
}

/// A frame round a region a lens wants seen as one (an apparatus, an inset).
pub fn frame(stage: &mut Stage, min: [f32; 2], max: [f32; 2]) {
    stage.rect(min, max, 0.012, ink::WALL, 0.25, 0.);
    outline(stage, min, max, pen::HAIR, ink::DIM, 0.8);
}

/// A person standing with feet at `at`, `height` tall: a head over a rounded body, in `c`,
/// shining by `glow` (for one the model marks: sick, lit, chosen).
#[derive(Clone, Copy, Debug)]
pub struct Figure {
    pub at: [f32; 2],
    pub height: f32,
    pub color: Rgb,
    pub glow: f32,
}

impl Figure {
    pub fn new(at: [f32; 2], height: f32, color: Rgb) -> Self {
        Self {
            at,
            height,
            color,
            glow: 0.,
        }
    }
    pub fn draw(&self, stage: &mut Stage) {
        let ([x, y], h) = (self.at, self.height.max(0.004));
        let w = h * 0.2;
        stage.rect(
            [x - w, y - h * 0.62],
            [x + w, y],
            w * 0.9,
            shade(self.color, 0.25),
            1.,
            self.glow,
        );
        stage.rect(
            [x - w * 0.55, y - h * 0.58],
            [x - w * 0.05, y - h * 0.2],
            w * 0.4,
            light(self.color, 0.25),
            0.6,
            0.,
        );
        ball(stage, [x, y - h * 0.8], h * 0.17, self.color, self.glow);
    }
}

/// A brass weight standing with its base at `at`: a body and a knob, its size as the cube
/// root of its mass (one metal, so its volume goes as its mass), `scale` stage units wide
/// for each cube-root gram.
#[derive(Clone, Copy, Debug)]
pub struct Weight {
    pub at: [f32; 2],
    pub grams: f64,
    pub scale: f32,
    pub color: Rgb,
}

impl Weight {
    pub const BRASS: Rgb = [0.86, 0.67, 0.33];
    pub fn new(at: [f32; 2], grams: f64, scale: f32) -> Self {
        Self {
            at,
            grams,
            scale,
            color: Self::BRASS,
        }
    }
    /// Its body's width and height, and its whole height with the knob.
    pub fn size(&self) -> (f32, f32, f32) {
        let w = self.scale * self.grams.max(0.).cbrt() as f32;
        let h = w * 0.85;
        (w, h, h + w * 0.42)
    }
    pub fn draw(&self, stage: &mut Stage) {
        let ([x, y], c) = (self.at, self.color);
        let (w, h, _) = self.size();
        // The body, darker at the sides, a lit band down its left.
        stage.rect(
            [x - w * 0.5, y - h],
            [x + w * 0.5, y],
            w * 0.08,
            shade(c, 0.45),
            1.,
            0.,
        );
        stage.rect(
            [x - w * 0.42, y - h * 0.97],
            [x + w * 0.36, y - h * 0.03],
            w * 0.06,
            shade(c, 0.12),
            1.,
            0.,
        );
        stage.rect(
            [x - w * 0.3, y - h * 0.92],
            [x - w * 0.16, y - h * 0.08],
            w * 0.05,
            light(c, 0.55),
            0.7,
            0.,
        );
        // The neck and the knob.
        stage.rect(
            [x - w * 0.12, y - h - w * 0.14],
            [x + w * 0.12, y - h + w * 0.02],
            w * 0.03,
            shade(c, 0.3),
            1.,
            0.,
        );
        ball(stage, [x, y - h - w * 0.26], w * 0.16, c, 0.);
    }
}

/// A conditioning chamber seen side on, `min`..`max`: a speaker on the left wall sounding as
/// loud as `tone` (0 silent), a cue light over it lit by `light`, a lever on the right wall
/// pressed down by `lever` (none: no lever), a food cup under it holding `pellets`, and a
/// rat on the floor at `rat` (0 the left wall, 1 at the cup), reared up by `rear` (0..1).
#[derive(Clone, Copy, Debug)]
pub struct Chamber {
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub tone: f32,
    pub light: Option<f32>,
    pub lever: Option<f32>,
    pub pellets: usize,
    pub rat: f32,
    pub rear: f32,
    /// No rat in it.
    pub empty: bool,
}

impl Chamber {
    pub fn new(min: [f32; 2], max: [f32; 2]) -> Self {
        Self {
            min,
            max,
            tone: 0.,
            light: None,
            lever: None,
            pellets: 0,
            rat: 0.5,
            rear: 0.,
            empty: false,
        }
    }
    /// Where the food cup is.
    pub fn cup(&self) -> [f32; 2] {
        let (w, h) = (self.max[0] - self.min[0], self.max[1] - self.min[1]);
        [self.max[0] - w * 0.1, self.max[1] - h * 0.08]
    }
    pub fn draw(&self, stage: &mut Stage) {
        let ([x0, y0], [x1, y1]) = (self.min, self.max);
        let (w, h) = (x1 - x0, y1 - y0);
        // The box: walls, a grid floor.
        stage.rect(self.min, self.max, 0.01, ink::WALL, 0.35, 0.);
        glass(stage, self.min, self.max);
        let floor = y1 - h * 0.05;
        for i in 0..24 {
            let x = x0 + w * (i as f32 + 0.5) / 24.;
            stage.line([x, floor], [x, y1 - 0.004], pen::FINE, ink::DIM, 0.9, 0.);
        }
        stage.line([x0, floor], [x1, floor], pen::LINE, ink::MUTED, 1., 0.);
        // The speaker and its sound.
        let sp = [x0 + w * 0.04, y0 + h * 0.45];
        stage.rect(
            [sp[0] - w * 0.015, sp[1] - h * 0.08],
            [sp[0] + w * 0.02, sp[1] + h * 0.08],
            0.006,
            shade(ink::MUTED, 0.4),
            1.,
            0.,
        );
        stage.disc(
            [sp[0] + w * 0.01, sp[1]],
            h * 0.05,
            shade(ink::MUTED, 0.6),
            1.,
            0.,
        );
        let loud = self.tone.clamp(0., 1.);
        if loud > 0. {
            for k in 1..=3 {
                let r = h * 0.07 * k as f32;
                let arc: Vec<[f32; 2]> = (0..=12)
                    .map(|i| {
                        let a = -0.7 + 1.4 * i as f32 / 12.;
                        [sp[0] + w * 0.02 + r * a.cos(), sp[1] + r * a.sin()]
                    })
                    .collect();
                stage.path(
                    &arc,
                    pen::LINE,
                    ink::VIOLET,
                    loud * (1. - 0.2 * k as f32),
                    0.5 * loud,
                );
            }
        }
        // The cue light.
        if let Some(lit) = self.light {
            let at = [x0 + w * 0.05, y0 + h * 0.16];
            let lit = lit.clamp(0., 1.);
            stage.disc(
                at,
                h * 0.045,
                ink::mix(shade(ink::GOLD, 0.7), ink::GOLD, lit),
                1.,
                1.5 * lit,
            );
        }
        // The lever and the food cup.
        let cup = self.cup();
        if let Some(down) = self.lever {
            let pivot = [x1 - 0.004, y0 + h * 0.52];
            let a = 0.15 + 0.35 * down.clamp(0., 1.);
            let tip = [pivot[0] - w * 0.12 * a.cos(), pivot[1] + w * 0.12 * a.sin()];
            stage.line(pivot, tip, pen::BOLD * 1.6, light(ink::MUTED, 0.2), 1., 0.);
        }
        stage.rect(
            [cup[0] - w * 0.05, cup[1] - h * 0.05],
            [cup[0] + w * 0.05, cup[1]],
            0.008,
            shade(ink::MUTED, 0.35),
            1.,
            0.,
        );
        for p in 0..self.pellets.min(6) {
            ball(
                stage,
                [cup[0] - w * 0.03 + w * 0.012 * p as f32, cup[1] - h * 0.06],
                h * 0.014,
                ink::WARM,
                0.,
            );
        }
        if self.empty {
            return;
        }
        // Farthest from the cup, its body still inside the box.
        let back = (w * 0.15).max(h * 0.2 * 2.1);
        let nose_x = x0 + back + (cup[0] - w * 0.06 - x0 - back) * self.rat.clamp(0., 1.);
        Rat {
            at: [nose_x, floor],
            size: h * 0.2,
            rear: self.rear,
            asleep: false,
        }
        .draw(stage);
    }
}

/// A rat side on, facing right, its forefeet at `at` on the floor, `size` the height of its
/// body, reared up by `rear` (0..1), or curled asleep.
#[derive(Clone, Copy, Debug)]
pub struct Rat {
    pub at: [f32; 2],
    pub size: f32,
    pub rear: f32,
    pub asleep: bool,
}

impl Rat {
    pub fn draw(&self, stage: &mut Stage) {
        let (s, [nose_x, floor]) = (self.size, self.at);
        let fur = [0.72, 0.68, 0.64];
        if self.asleep {
            // Curled in a ball, the tail round it, the head tucked in.
            let c = [nose_x - s * 0.8, floor - s * 0.42];
            let tail: Vec<[f32; 2]> = (0..=12)
                .map(|i| {
                    let a = 0.3 + 2.6 * i as f32 / 12.;
                    [
                        c[0] + s * 0.55 * a.cos(),
                        c[1] + s * 0.4 * a.sin().abs() * 0.3 + s * 0.38,
                    ]
                })
                .collect();
            stage.path(&tail, pen::BOLD * 0.8, [0.85, 0.6, 0.6], 1., 0.);
            stage.disc(c, s * 0.48, shade(fur, 0.4), 1., 0.);
            stage.disc([c[0] - s * 0.04, c[1] - s * 0.05], s * 0.43, fur, 1., 0.);
            stage.disc([c[0] + s * 0.3, c[1] + s * 0.12], s * 0.2, fur, 1., 0.);
            stage.disc(
                [c[0] + s * 0.22, c[1] - s * 0.08],
                s * 0.1,
                [0.95, 0.7, 0.72],
                1.,
                0.,
            );
            stage.line(
                [c[0] + s * 0.3, c[1] + s * 0.1],
                [c[0] + s * 0.38, c[1] + s * 0.1],
                pen::FINE,
                [0.08, 0.05, 0.05],
                1.,
                0.,
            );
            return;
        }
        let lift = self.rear.clamp(0., 1.);
        let hip = [nose_x - s * 1.6, floor - s * 0.32];
        let shoulder = [nose_x - s * 0.55, floor - s * (0.38 + 1.0 * lift)];
        let fur = [0.72, 0.68, 0.64];
        let tail: Vec<[f32; 2]> = (0..=10)
            .map(|i| {
                let t = i as f32 / 10.;
                [
                    hip[0] - s * (0.3 + 1.3 * t),
                    floor - s * (0.18 - 0.14 * t * t),
                ]
            })
            .collect();
        stage.path(&tail, pen::BOLD * 0.8, [0.85, 0.6, 0.6], 1., 0.);
        // The body: its outline first, then its fur over it, so it reads as one.
        let body = |k: usize| {
            let t = k as f32 / 8.;
            let at = [
                hip[0] + (shoulder[0] - hip[0]) * t,
                hip[1] + (shoulder[1] - hip[1]) * t,
            ];
            (at, s * (0.44 - 0.14 * t))
        };
        for k in 0..=8 {
            let (at, r) = body(k);
            stage.disc(at, r, shade(fur, 0.4), 1., 0.);
        }
        for k in 0..=8 {
            let (at, r) = body(k);
            stage.disc([at[0] - r * 0.08, at[1] - r * 0.12], r * 0.88, fur, 1., 0.);
        }
        for k in 0..=8 {
            let (at, r) = body(k);
            stage.disc(
                [at[0] - r * 0.2, at[1] - r * 0.4],
                r * 0.35,
                light(fur, 0.35),
                0.6,
                0.,
            );
        }
        let head = [shoulder[0] + s * 0.42, shoulder[1] - s * 0.05];
        stage.disc(head, s * 0.26, fur, 1., 0.);
        stage.disc(
            [head[0] + s * 0.24, head[1] + s * 0.06],
            s * 0.13,
            fur,
            1.,
            0.,
        );
        stage.disc(
            [head[0] + s * 0.36, head[1] + s * 0.07],
            s * 0.05,
            [0.95, 0.6, 0.65],
            1.,
            0.,
        );
        stage.disc(
            [head[0] - s * 0.1, head[1] - s * 0.22],
            s * 0.12,
            [0.95, 0.7, 0.72],
            1.,
            0.,
        );
        stage.disc(
            [head[0] + s * 0.08, head[1] - s * 0.06],
            s * 0.04,
            [0.08, 0.05, 0.05],
            1.,
            0.,
        );
        for (leg, base) in [(hip, 0.), (shoulder, 0.1)] {
            stage.line(
                [leg[0] + s * base, leg[1] + s * 0.2],
                [leg[0] + s * (base + 0.1), floor],
                pen::BOLD,
                shade(fur, 0.3),
                1.,
                0.,
            );
        }
    }
}

/// A dial (a pressure gauge, an ammeter, a voltmeter): a needle at `value` on a scale from
/// `min` to `max` swept over three quarters of a turn, a tick every tenth, a gold tick where
/// the law puts the value (when given), and the reading with its unit beside it.
#[derive(Clone, Debug)]
pub struct Dial {
    pub at: [f32; 2],
    pub radius: f32,
    pub min: f64,
    pub max: f64,
    pub value: f64,
    pub law: Option<f64>,
    /// The unit it reads in, from the unit's type (`units::measure`).
    pub unit: crate::units::Measure,
    pub color: Rgb,
    /// What it is, on its face: "A" for an ammeter, "V" for a voltmeter (empty: nothing).
    pub name: &'static str,
    /// The reading under the dial instead of beside it (for a dial on a level wire).
    pub below: bool,
}

impl Dial {
    /// A dial from 0 to `max` reading `value`, both in `U` (the unit it shows is theirs), the
    /// law's value marked when given; nothing on its face, the reading beside it.
    pub fn of<U: crate::units::Unit>(
        (at, radius): ([f32; 2], f32),
        max: crate::units::Q<U>,
        value: crate::units::Q<U>,
        law: Option<crate::units::Q<U>>,
        color: Rgb,
    ) -> Self {
        Self {
            at,
            radius,
            min: 0.,
            max: max.value(),
            value: value.value(),
            law: law.map(crate::units::Q::value),
            unit: crate::units::measure::<U>(),
            color,
            name: "",
            below: false,
        }
    }
    /// The same dial with `name` on its face ("A", "V").
    pub fn named(self, name: &'static str) -> Self {
        Self { name, ..self }
    }
    /// The same dial with its reading under it.
    pub fn below(self) -> Self {
        Self {
            below: true,
            ..self
        }
    }
    /// The needle's angle at `v`, radians counterclockwise from the right (Y up): the scale
    /// runs clockwise from lower left to lower right, a little past its ends at most.
    pub fn angle(&self, v: f64) -> f32 {
        let f = ((v - self.min) / (self.max - self.min).max(1e-12)).clamp(-0.03, 1.04) as f32;
        (225. - 270. * f).to_radians()
    }
    /// The point at `r` times the radius out along the angle of `v`.
    pub fn point(&self, v: f64, r: f32) -> [f32; 2] {
        let a = self.angle(v);
        [
            self.at[0] + self.radius * r * a.cos(),
            self.at[1] - self.radius * r * a.sin(),
        ]
    }
    pub fn draw(&self, stage: &mut Stage) {
        let r = self.radius;
        stage.disc(self.at, r * 1.08, shade(ink::WALL, 0.2), 1., 0.);
        stage.ring(
            self.at,
            r * 1.08,
            pen::FINE,
            light(ink::WALL, 0.45),
            0.9,
            0.,
        );
        stage.disc(self.at, r, [0.06, 0.075, 0.11], 1., 0.);
        for i in 0..=10 {
            let v = self.min + (self.max - self.min) * f64::from(i) / 10.;
            let inner = if i % 5 == 0 { 0.72 } else { 0.8 };
            stage.line(
                self.point(v, inner),
                self.point(v, 0.92),
                pen::HAIR,
                ink::INK,
                0.7,
                0.,
            );
        }
        for v in [self.min, self.max] {
            stage.tag(
                self.point(v, 1.32),
                crate::short(v),
                ink::MUTED,
                Anchor::Middle,
            );
        }
        if let Some(l) = self.law {
            stage.line(
                self.point(l, 0.7),
                self.point(l, 0.98),
                pen::LINE,
                ink::GOLD,
                0.95,
                0.4,
            );
        }
        stage.line(
            self.at,
            self.point(self.value, 0.86),
            pen::LINE,
            self.color,
            1.,
            0.5,
        );
        if !self.name.is_empty() {
            stage.tag(
                [self.at[0], self.at[1] - r * 0.38],
                self.name,
                ink::MUTED,
                Anchor::Middle,
            );
        }
        stage.disc(self.at, r * 0.07, light(self.color, 0.3), 1., 0.2);
        let at = if self.below {
            [self.at[0], self.at[1] + r * 1.45]
        } else {
            [self.at[0] + r * 1.25, self.at[1]]
        };
        stage.tag(
            at,
            format!("{} {}", crate::short(self.value), self.unit),
            self.color,
            if self.below {
                Anchor::Middle
            } else {
                Anchor::Start
            },
        );
    }
}

/// A field filled cell by cell over `min`..`max` (a wave's brightness, a pressure, a
/// potential): each cell `cell` across and up, in `color` as bright as `value` there (0 to 1),
/// or, for a signed field (−1 to 1), in `color` where positive and `low` where negative.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub cell: [f32; 2],
    pub color: Rgb,
    /// The ink of negative values; none: the field is 0 to 1.
    pub low: Option<Rgb>,
}

impl Field {
    /// The cells' centres, row by row from the top.
    pub fn centres(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        let cols = ((self.max[0] - self.min[0]) / self.cell[0].max(1e-4)).ceil() as usize;
        let rows = ((self.max[1] - self.min[1]) / self.cell[1].max(1e-4)).ceil() as usize;
        (0..rows.min(400)).flat_map(move |r| {
            (0..cols.min(400)).map(move |c| {
                [
                    self.min[0] + (c as f32 + 0.5) * self.cell[0],
                    self.min[1] + (r as f32 + 0.5) * self.cell[1],
                ]
            })
        })
    }
    pub fn draw(&self, stage: &mut Stage, value: impl Fn([f32; 2]) -> f32) {
        let [hw, hh] = [self.cell[0] * 0.5, self.cell[1] * 0.5];
        for p in self.centres() {
            let v = value(p);
            if !v.is_finite() {
                continue;
            }
            let (c, a) = match self.low {
                Some(low) if v < 0. => (low, (-v).min(1.)),
                _ => (self.color, v.clamp(0., 1.)),
            };
            if a < 0.02 {
                continue;
            }
            let x1 = (p[0] + hw).min(self.max[0]);
            let y1 = (p[1] + hh).min(self.max[1]);
            stage.rect([p[0] - hw, p[1] - hh], [x1, y1], 0., c, a, 0.);
        }
    }
}

/// A battery lying from `from` to `to` (its + end at `to`): a cell with a cap at the + end,
/// its signs and its voltage.
#[derive(Clone, Copy, Debug)]
pub struct Battery {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub volts: f64,
}

impl Battery {
    pub fn draw(&self, stage: &mut Stage) {
        let [a, b] = [self.from, self.to];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        let (ux, uy) = (dx / len, dy / len);
        let w = 0.035f32;
        let body = len * 0.88;
        let end = [a[0] + ux * body, a[1] + uy * body];
        stage.line(a, end, w, shade(ink::GOLD, 0.35), 1., 0.);
        stage.line(a, end, w * 0.75, shade(ink::GOLD, 0.1), 1., 0.);
        stage.line(
            [a[0] - uy * w * 0.4, a[1] + ux * w * 0.4],
            [end[0] - uy * w * 0.4, end[1] + ux * w * 0.4],
            pen::FINE,
            light(ink::GOLD, 0.5),
            0.7,
            0.,
        );
        stage.line(end, b, w * 0.45, ink::MUTED, 1., 0.);
        let mid = [(a[0] + end[0]) / 2., (a[1] + end[1]) / 2.];
        stage.tag(
            mid,
            format!("{} V", crate::short(self.volts)),
            [0.08, 0.06, 0.04],
            Anchor::Middle,
        );
        sign(
            stage,
            [b[0] + ux * 0.03 - uy * 0.045, b[1] + uy * 0.03 + ux * 0.045],
            0.022,
            true,
            ink::GOLD,
        );
        sign(
            stage,
            [a[0] - ux * 0.03 - uy * 0.045, a[1] - uy * 0.03 + ux * 0.045],
            0.022,
            false,
            ink::GOLD,
        );
    }
}

/// A resistor from `from` to `to`: a zigzag as hot as `heat` (0 cold, 1 glowing).
#[derive(Clone, Copy, Debug)]
pub struct Resistor {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub heat: f32,
}

impl Resistor {
    pub fn draw(&self, stage: &mut Stage) {
        let [a, b] = [self.from, self.to];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        let (ux, uy) = (dx / len, dy / len);
        let n = 10;
        let mut pts = vec![a];
        for i in 0..n {
            let f = (i as f32 + 0.5) / n as f32;
            let side = if i % 2 == 0 { 1. } else { -1. } * 0.03;
            pts.push([a[0] + dx * f - uy * side, a[1] + dy * f + ux * side]);
        }
        pts.push(b);
        let h = self.heat.clamp(0., 1.);
        let c = ink::mix(ink::MUTED, ink::HOT, h);
        stage.path(&pts, pen::LINE, c, 1., 1.2 * h);
    }
}

/// A capacitor across `from`..`to` (its two plates square to that line, the gap between
/// them), holding `charge` (0 to 1 of the most it shows) as + marks on the plate at `from`'s
/// side when positive (− there when negative) and the opposite marks on the other.
#[derive(Clone, Copy, Debug)]
pub struct Capacitor {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub charge: f32,
}

impl Capacitor {
    pub fn draw(&self, stage: &mut Stage) {
        let [a, b] = [self.from, self.to];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        let (ux, uy) = (dx / len, dy / len);
        let gap = 0.03;
        let half = 0.075f32;
        let m = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
        let p = [m[0] - ux * gap / 2., m[1] - uy * gap / 2.];
        let q = [m[0] + ux * gap / 2., m[1] + uy * gap / 2.];
        stage.line(a, p, pen::LINE, ink::MUTED, 1., 0.);
        stage.line(q, b, pen::LINE, ink::MUTED, 1., 0.);
        for c in [p, q] {
            stage.line(
                [c[0] - uy * half, c[1] + ux * half],
                [c[0] + uy * half, c[1] - ux * half],
                pen::BOLD,
                light(ink::MUTED, 0.3),
                1.,
                0.,
            );
        }
        let k = self.charge.clamp(-1., 1.);
        let marks = (k.abs() * 8.).round() as usize;
        for i in 0..marks {
            let f = (i as f32 + 0.5) / 8. * 2. - 1.;
            for (c, out, positive) in [(p, -1f32, k > 0.), (q, 1., k < 0.)] {
                let at = [
                    c[0] + ux * out * 0.022 - uy * half * f,
                    c[1] + uy * out * 0.022 + ux * half * f,
                ];
                let ink_ = if positive { ink::HOT } else { ink::COOL };
                sign(stage, at, 0.014, positive, ink_);
            }
        }
        // The field between the plates, as strong as the charge.
        if marks > 0 {
            stage.rect(
                [
                    p[0].min(q[0]) - uy.abs() * half,
                    p[1].min(q[1]) - ux.abs() * half,
                ],
                [
                    p[0].max(q[0]) + uy.abs() * half,
                    p[1].max(q[1]) + ux.abs() * half,
                ],
                0.,
                ink::GOLD,
                0.25 * k.abs(),
                0.3 * k.abs(),
            );
        }
    }
}

impl Field {
    /// As [`Field::draw`] for a field of 0 to 1, but each row's neighbouring cells whose
    /// values differ by less than `within` drawn as one rectangle at their mean: far fewer
    /// shapes where the field changes slowly, the same picture to `within`.
    pub fn draw_merged(&self, stage: &mut Stage, within: f32, value: impl Fn([f32; 2]) -> f32) {
        let cols = ((self.max[0] - self.min[0]) / self.cell[0].max(1e-4)).ceil() as usize;
        let rows = ((self.max[1] - self.min[1]) / self.cell[1].max(1e-4)).ceil() as usize;
        let [hw, hh] = [self.cell[0] * 0.5, self.cell[1] * 0.5];
        let x_of = |c: usize| self.min[0] + (c as f32 + 0.5) * self.cell[0];
        for r in 0..rows.min(400) {
            let y = self.min[1] + (r as f32 + 0.5) * self.cell[1];
            let y1 = (y + hh).min(self.max[1]);
            // The run: its first column, its first value, the sum and count of its values.
            let mut run: Option<(usize, f32, f32, usize)> = None;
            let flush = |run: Option<(usize, f32, f32, usize)>, end: usize, stage: &mut Stage| {
                if let Some((start, _, sum, n)) = run {
                    let a = (sum / n.max(1) as f32).clamp(0., 1.);
                    if a >= 0.02 {
                        let x1 = (x_of(end) + hw).min(self.max[0]);
                        stage.rect([x_of(start) - hw, y - hh], [x1, y1], 0., self.color, a, 0.);
                    }
                }
            };
            for c in 0..cols.min(400) {
                let v = value([x_of(c), y]);
                let v = if v.is_finite() { v.clamp(0., 1.) } else { 0. };
                run = match run {
                    Some((start, first, sum, n)) if (v - first).abs() < within => {
                        Some((start, first, sum + v, n + 1))
                    }
                    _ => {
                        flush(run, c.saturating_sub(1), stage);
                        Some((c, v, v, 1))
                    }
                };
            }
            flush(run, cols.min(400).saturating_sub(1), stage);
        }
    }
}

/// An ear in section, seen from the front, `width` stage units across from the outer ear
/// at `at` (the canal's mouth level with `at`): the outer ear's rim and bowl, the canal, the
/// eardrum across its end, the three small bones of the middle ear in its air space, the
/// oval window, the cochlea coiled two and a half turns with the basilar membrane along its
/// coil, the three semicircular canals, and the auditory nerve leaving the cochlea.
#[derive(Clone, Copy, Debug)]
pub struct Ear {
    pub at: [f32; 2],
    pub width: f32,
}

impl Ear {
    pub fn new(at: [f32; 2], width: f32) -> Self {
        Self { at, width }
    }
    /// Where the eardrum stands, the canal's end.
    pub fn eardrum(&self) -> [f32; 2] {
        [self.at[0] + 0.52 * self.width, self.at[1]]
    }
    pub fn draw(&self, stage: &mut Stage) {
        use std::f32::consts::{PI, TAU};
        let u = self.width;
        let p = |x: f32, y: f32| [self.at[0] + x * u, self.at[1] + y * u];
        let skin = [0.86, 0.64, 0.54];
        let bone = [0.93, 0.89, 0.8];
        let curve = |cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32, n: usize| {
            (0..=n)
                .map(|j| {
                    let a = a0 + (a1 - a0) * j as f32 / n as f32;
                    p(cx + rx * a.cos(), cy + ry * a.sin())
                })
                .collect::<Vec<_>>()
        };
        // The temporal bone round the inner parts, a dim mass.
        stage.rect(
            p(0.42, -0.34),
            p(1.03, 0.27),
            0.14 * u,
            [0.3, 0.24, 0.22],
            0.3,
            0.,
        );
        // The outer ear: its rim (helix) opening towards the canal, the ridge inside it
        // (antihelix), the bowl, and the lobe.
        stage.path(
            &curve(0.12, -0.04, 0.12, 0.34, PI * 0.42, PI * 1.62, 40),
            0.022 * u,
            skin,
            1.,
            0.,
        );
        stage.path(
            &curve(0.14, -0.05, 0.07, 0.22, PI * 0.55, PI * 1.5, 30),
            0.012 * u,
            shade(skin, 0.75),
            1.,
            0.,
        );
        stage.disc(p(0.13, 0.31), 0.045 * u, skin, 1., 0.);
        stage.disc(p(0.15, 0.03), 0.05 * u, shade(skin, 0.45), 1., 0.);
        // The canal: its walls, the air in it, the eardrum across its end.
        let canal = [(0.15, 0.0), (0.3, -0.015), (0.45, 0.0), (0.52, 0.0)];
        let wall = |dy: f32| {
            canal
                .iter()
                .map(|(x, y)| p(*x, *y + dy))
                .collect::<Vec<_>>()
        };
        stage.path(&wall(0.0), 0.034 * u, shade(skin, 0.2), 1., 0.);
        stage.path(&wall(-0.04), 0.008 * u, skin, 1., 0.);
        stage.path(&wall(0.04), 0.008 * u, skin, 1., 0.);
        stage.path(
            &curve(0.505, 0.0, 0.025, 0.07, -PI * 0.5, PI * 0.5, 16),
            0.008 * u,
            [1.0, 0.94, 0.86],
            1.,
            0.3,
        );
        // The middle ear's three bones: hammer on the eardrum, anvil, stirrup on the oval
        // window.
        stage.path(
            &[p(0.53, 0.02), p(0.57, -0.04), p(0.6, -0.08)],
            0.011 * u,
            bone,
            1.,
            0.,
        );
        stage.disc(p(0.6, -0.085), 0.022 * u, bone, 1., 0.);
        stage.path(
            &[p(0.62, -0.09), p(0.66, -0.07), p(0.665, -0.01)],
            0.012 * u,
            bone,
            1.,
            0.,
        );
        stage.path(
            &[
                p(0.665, -0.005),
                p(0.69, -0.03),
                p(0.72, -0.02),
                p(0.72, 0.03),
                p(0.69, 0.02),
                p(0.665, -0.005),
            ],
            0.005 * u,
            bone,
            1.,
            0.,
        );
        stage.line(
            p(0.725, -0.035),
            p(0.725, 0.045),
            0.006 * u,
            [0.98, 0.8, 0.72],
            1.,
            0.2,
        );
        // The vestibule behind the oval window, and the three semicircular canals rising
        // from it, each in its own plane (one upright, one turned, one lying).
        let lymph = [0.98, 0.76, 0.66];
        stage.disc(p(0.77, -0.04), 0.035 * u, lymph, 1., 0.);
        for (cx, cy, rx, ry) in [
            (0.74, -0.17, 0.035, 0.1),
            (0.83, -0.16, 0.075, 0.085),
            (0.82, -0.09, 0.09, 0.03),
        ] {
            stage.path(
                &curve(cx, cy, rx, ry, 0., TAU, 40),
                0.008 * u,
                lymph,
                1.,
                0.,
            );
        }
        // The cochlea: a coiled tube two and a half turns, narrowing to its tip, the basilar
        // membrane along the middle of the coil.
        let coil = |scale: f32| {
            (0..=90)
                .map(|j| {
                    let t = j as f32 / 90.;
                    let a = PI + TAU * 2.5 * t;
                    let r = 0.13 * (1. - 0.82 * t) * scale;
                    p(0.86 + r * a.cos(), 0.07 + r * a.sin())
                })
                .collect::<Vec<_>>()
        };
        stage.path(&coil(1.), 0.026 * u, [0.98, 0.7, 0.62], 1., 0.);
        stage.path(&coil(1.), 0.008 * u, [0.62, 0.32, 0.36], 1., 0.);
        // The auditory nerve leaving the cochlea's core.
        stage.path(
            &[p(0.88, 0.08), p(0.95, 0.14), p(1.02, 0.16)],
            0.01 * u,
            [0.98, 0.9, 0.55],
            1.,
            0.2,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_lines_leave_a_lone_charge_straight_and_stay_on_the_stage() {
        let f = FieldLines {
            charges: vec![([0.8, 0.5], 1.)],
            per: 8,
            color: ink::COOL,
            arrows: false,
        };
        let lines = f.lines();
        assert_eq!(lines.len(), 8);
        for l in &lines {
            let (a, b) = (
                l.first().copied().unwrap_or_default(),
                l.last().copied().unwrap_or_default(),
            );
            // Radial: the end lies on the ray from the charge through the start.
            let (ax, ay, bx, by) = (a[0] - 0.8, a[1] - 0.5, b[0] - 0.8, b[1] - 0.5);
            assert!((ax * by - ay * bx).abs() < 1e-3 * (bx * bx + by * by).sqrt());
            assert!(
                l.iter()
                    .all(|p| (0. ..=crate::WIDTH).contains(&p[0]) && (0. ..=1.).contains(&p[1]))
            );
        }
    }

    #[test]
    fn a_field_line_between_unlike_charges_ends_at_the_negative_one() {
        let f = FieldLines {
            charges: vec![([0.5, 0.5], 1.), ([1.1, 0.5], -1.)],
            per: 12,
            color: ink::COOL,
            arrows: true,
        };
        let ends_there = f
            .lines()
            .iter()
            .filter(|l| {
                l.last()
                    .is_some_and(|p| ((p[0] - 1.1).powi(2) + (p[1] - 0.5).powi(2)).sqrt() < 0.03)
            })
            .count();
        assert!(ends_there >= 6, "{ends_there}");
    }
}
