//! Hard spheres in a box, in three dimensions: the one kernel of matter.
//!
//! Lengths are nanometres, times picoseconds, masses daltons (g/mol), so an
//! energy is in kJ/mol and a speed of 1 is 1000 m/s. Nothing here knows a
//! law of gases: the spheres move in straight lines, bounce off the walls,
//! and exchange momentum along their line of centres when they touch.
//! Temperature, pressure, the Maxwell-Boltzmann distribution, equal
//! temperatures in contact, osmotic pressure and the Arrhenius factor are
//! what lenses measure on them.

use crate::units::*;
use crate::{Dice, GAS, Rgb, Stage, ink};

/// The gas constant in kJ/(mol K): the energy unit a kelvin.
pub const R: f64 = GAS / 1000.;
/// One Da/(nm ps²), in MPa.
pub const MPA: f64 = 1.660_539_07;
pub const TICK: f64 = 0.02;

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub p: [f64; 3],
    pub v: [f64; 3],
    /// Which of the two kinds.
    pub kind: usize,
    /// Time left lit after an event, ps.
    pub lit: f64,
}

pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Spheres in a box.
#[derive(Clone)]
pub struct Molecules {
    pub balls: Vec<Ball>,
    /// Molar mass of each kind, g/mol.
    pub mass: [f64; 2],
    pub radius: f64,
    /// The box, nm (x can be moved: a piston).
    pub size: [f64; 3],
    /// Whether the spheres touch each other at all.
    pub collide: bool,
    /// The share of the approach speed kept in a collision (1: elastic).
    pub bounce: f64,
    /// Whether a meeting hands momentum on: the impulse added head to tail to one sphere and
    /// taken from the other. Off, each sphere turns back alone, as off a wall lying along the
    /// plane between the two.
    pub hand_on: bool,
    /// Activation energy, kJ/mol, when collisions are judged.
    pub barrier: Option<f64>,
    pub hits: f64,
    /// Collisions of each pair of kinds since cleared: first with first, first with second,
    /// second with second.
    pub pairs: [f64; 3],
    pub over: f64,
    /// A plane across x that the second kind cannot pass.
    pub membrane: Option<f64>,
    /// When the membrane moves: its mass, Da, and its speed, nm/ps.
    pub membrane_mass: Option<f64>,
    pub membrane_v: f64,
    /// A hole of this radius in the middle of the far x wall: what meets it is counted.
    pub hole: Option<f64>,
    pub escaped: [f64; 2],
    /// Momentum given (decaying sums, about 25 ps of memory): to the far x wall, to all
    /// walls, to the membrane by the second kind; and the time they took.
    pub piston: f64,
    pub walls: f64,
    pub pressing: f64,
    pub span: f64,
    pub time: f64,
    pub dice: Dice,
    /// Opposite walls are one: what leaves at one comes in at the other.
    pub periodic: bool,
    /// Momentum the walls, the hole and the membrane have given, since [`Molecules::pushed`] was cleared.
    pub pushed: [f64; 3],
    /// How long the pressure sums remember, ps.
    pub memory: f64,
    /// The far x wall's speed, nm/ps (out positive): a moving lid works on what it meets.
    pub lid_v: f64,
    /// Light every pair that meets for a picosecond (only for the picture).
    pub light_meetings: bool,
}

impl Molecules {
    /// The first kind's mass, in daltons (the kernel's unit).
    pub fn first_mass(&self) -> Q<Dalton> {
        Q::<Dalton>::new(1.) * self.mass[0]
    }
    /// The spheres' energy of motion, which the engine keeps in kJ/mol, as a quantity.
    pub fn kinetic(&self) -> Q<KilojoulePerMole> {
        Q::new(self.energy(None))
    }
    pub fn new(seed: u64, count: usize, size: [f64; 3], radius: f64, mass: f64) -> Self {
        let mut dice = Dice::new(seed);
        let side = (count as f64).cbrt().ceil() as usize;
        // A cubic lattice filled in order, the last index fastest.
        let at = |n: usize, l: f64| (n as f64 + 0.5) * l / side as f64;
        let balls = (0..count.min(side.pow(3)))
            .map(|n| Ball {
                p: [
                    at(n / (side * side), size[0]),
                    at(n / side % side, size[1]),
                    at(n % side, size[2]),
                ],
                v: dice.direction(),
                kind: 0,
                lit: 0.,
            })
            .collect();
        Self {
            balls,
            mass: [mass; 2],
            radius,
            size,
            collide: true,
            bounce: 1.,
            hand_on: true,
            barrier: None,
            hits: 0.,
            pairs: [0.; 3],
            over: 0.,
            membrane: None,
            membrane_mass: None,
            membrane_v: 0.,
            hole: None,
            escaped: [0.; 2],
            piston: 0.,
            walls: 0.,
            pressing: 0.,
            span: 0.,
            time: 0.,
            dice,
            periodic: false,
            pushed: [0.; 3],
            memory: 25.,
            lid_v: 0.,
            light_meetings: false,
        }
    }
    pub fn mass_of(&self, b: &Ball) -> f64 {
        self.mass.get(b.kind).copied().unwrap_or(1.)
    }
    /// Every sphere of `kind` at the speed of `t` kelvin for its mass, in a direction of its own.
    pub fn one_speed(&mut self, t: f64, kind: Option<usize>) {
        let mass = self.mass;
        for b in self
            .balls
            .iter_mut()
            .filter(|b| kind.is_none_or(|k| k == b.kind))
        {
            let speed = (3. * R * t / mass.get(b.kind).copied().unwrap_or(1.)).sqrt();
            b.v = self.dice.direction().map(|c| c * speed);
        }
    }
    /// Kinetic energy, kJ/mol summed over the spheres (of one kind, or all).
    pub fn energy(&self, kind: Option<usize>) -> f64 {
        self.balls
            .iter()
            .filter(|b| kind.is_none_or(|k| k == b.kind))
            .map(|b| 0.5 * self.mass_of(b) * dot(b.v, b.v))
            .sum()
    }
    pub fn count(&self, kind: Option<usize>) -> usize {
        self.balls
            .iter()
            .filter(|b| kind.is_none_or(|k| k == b.kind))
            .count()
    }
    /// The temperature the motion has, K: two thirds of the mean energy over R.
    pub fn temperature(&self, kind: Option<usize>) -> f64 {
        let n = self.count(kind).max(1) as f64;
        2. * self.energy(kind) / (3. * R * n)
    }
    /// Total momentum, Da nm/ps.
    pub fn momentum(&self) -> [f64; 3] {
        self.balls.iter().fold([0.; 3], |s, b| {
            let m = self.mass_of(b);
            [s[0] + m * b.v[0], s[1] + m * b.v[1], s[2] + m * b.v[2]]
        })
    }
    /// Scale the speeds of `kind` (or all) to the temperature `t`.
    pub fn thermostat(&mut self, t: f64, kind: Option<usize>) {
        let now = self.temperature(kind);
        if now > 0. && t > 0. {
            let f = (t / now).sqrt();
            for b in &mut self.balls {
                if kind.is_none_or(|k| k == b.kind) {
                    b.v = b.v.map(|c| c * f);
                }
            }
        }
    }
    pub fn tick(&mut self, dt: crate::Dt) {
        if self.lid_v != 0.
            && let Some(l) = self.size.first_mut()
        {
            *l += self.lid_v * dt.s();
        }
        let lid_v = self.lid_v;
        let r = self.radius;
        let (mut piston, mut walls, mut pressing) = (0., 0., 0.);
        let mut pushed = [0f64; 3];
        let mass = self.mass;
        let periodic = self.periodic;
        let mut wall_v = self.membrane_v;
        for b in &mut self.balls {
            let m = mass.get(b.kind).copied().unwrap_or(1.);
            let before = b.p[0];
            for a in 0..3 {
                let hi = self.size.get(a).copied().unwrap_or(1.) - r;
                let (Some(p), Some(v)) = (b.p.get_mut(a), b.v.get(a).copied()) else {
                    continue;
                };
                *p += v * dt.s();
                let mut v = v;
                if periodic {
                    *p = p.rem_euclid(hi + r);
                } else if *p < r && v < 0. {
                    *p = 2. * r - *p;
                    walls += -2. * v * m;
                    v = -v;
                } else if *p > hi && v > if a == 0 { lid_v } else { 0. } {
                    // Off a wall at rest, the speed reverses; off the moving lid, it reverses
                    // in the lid's frame.
                    let wall = if a == 0 { lid_v } else { 0. };
                    *p = 2. * hi - *p;
                    walls += 2. * (v - wall) * m;
                    if a == 0 {
                        piston += 2. * (v - wall) * m;
                    }
                    v = 2. * wall - v;
                }
                if let (Some(slot), Some(push)) = (b.v.get_mut(a), pushed.get_mut(a)) {
                    *push += (v - *slot) * m;
                    *slot = v;
                }
            }
            // The hole in the far wall: what meets it is counted (a leak too small to empty the box).
            if let Some(hole) = self.hole {
                let hi = self.size[0] - r;
                let (cy, cz) = (self.size[1] / 2., self.size[2] / 2.);
                let met = before + b.v[0].abs() * dt.s() > hi && b.v[0] < 0. && before <= hi;
                if met
                    && (b.p[1] - cy).powi(2) + (b.p[2] - cz).powi(2) < hole * hole
                    && let Some(e) = self.escaped.get_mut(b.kind)
                {
                    *e += 1.;
                }
            }
            // The membrane: the second kind turns back from it.
            if let Some(x) = self.membrane
                && b.kind == 1
            {
                let crossed = (before - x) * (b.p[0] - x) <= 0. && before != x;
                if crossed {
                    b.p[0] = 2. * x - b.p[0];
                    pressing += 2. * b.v[0].abs() * m;
                    let v = b.v[0];
                    let after = match self.membrane_mass {
                        // A wall that moves: an elastic collision of two bodies along x.
                        Some(big) => {
                            let out = ((m - big) * v + 2. * big * wall_v) / (m + big);
                            wall_v = ((big - m) * wall_v + 2. * m * v) / (m + big);
                            out
                        }
                        None => -v,
                    };
                    pushed[0] += (after - v) * m;
                    b.v[0] = after;
                }
            }
            b.lit = (b.lit - dt.s()).max(0.);
        }
        if self.collide {
            self.collisions();
        }
        // A moving membrane goes on at its speed, turning back near the ends of the box.
        if let (Some(x), Some(big)) = (self.membrane, self.membrane_mass) {
            let (lo, hi) = (1., self.size[0] - 1.);
            let mut nx = x + wall_v * dt.s();
            if (nx < lo && wall_v < 0.) || (nx > hi && wall_v > 0.) {
                wall_v = -wall_v;
                nx = nx.clamp(lo, hi);
            }
            // Solute the moving membrane swept over stays on its side, struck by it.
            let (a, b) = (x.min(nx), x.max(nx));
            let ahead = if nx > x { 1e-6 } else { -1e-6 };
            for ball in &mut self.balls {
                if ball.kind == 1 && ball.p[0] > a && ball.p[0] < b {
                    let m = mass.get(1).copied().unwrap_or(1.);
                    let v = ball.v[0];
                    let out = ((m - big) * v + 2. * big * wall_v) / (m + big);
                    wall_v = ((big - m) * wall_v + 2. * m * v) / (m + big);
                    pushed[0] += (out - v) * m;
                    ball.v[0] = out;
                    ball.p[0] = nx + ahead;
                }
            }
            self.membrane = Some(nx);
        }
        self.membrane_v = wall_v;
        let keep = (-dt.s() / self.memory).exp();
        self.piston = self.piston * keep + piston;
        self.walls = self.walls * keep + walls;
        self.pressing = self.pressing * keep + pressing;
        self.span = self.span * keep + dt.s();
        self.time += dt.s();
        for (a, p) in self.pushed.iter_mut().zip(pushed) {
            *a += p;
        }
    }
    pub fn collisions(&mut self) {
        let reach = 4. * self.radius * self.radius;
        let mass = self.mass;
        let e = self.bounce;
        for i in 1..self.balls.len() {
            let (head, tail) = self.balls.split_at_mut(i);
            let Some(a) = head.last_mut() else { continue };
            for b in tail {
                let d = [a.p[0] - b.p[0], a.p[1] - b.p[1], a.p[2] - b.p[2]];
                let dd = dot(d, d);
                if dd >= reach || dd <= 0. {
                    continue;
                }
                let dv = [a.v[0] - b.v[0], a.v[1] - b.v[1], a.v[2] - b.v[2]];
                if dot(d, dv) >= 0. {
                    continue;
                }
                // The pair met between ticks: its line of centres is where it touched, a time
                // `back` ago (|d − dv·back| = 2r), not where it overlaps now.
                let (vv, dd_dv) = (dot(dv, dv), dot(d, dv));
                let back = (dd_dv + (dd_dv * dd_dv - vv * (dd - reach)).max(0.).sqrt()) / vv;
                let d = [
                    d[0] - dv[0] * back,
                    d[1] - dv[1] * back,
                    d[2] - dv[2] * back,
                ];
                let (dd, along) = (dot(d, d), dot(d, dv));
                let (ma, mb) = (
                    mass.get(a.kind).copied().unwrap_or(1.),
                    mass.get(b.kind).copied().unwrap_or(1.),
                );
                let mu = ma * mb / (ma + mb);
                // The impulse along the line of centres.
                let j = (1. + e) * mu * along / dd;
                if let Some(p) = self.pairs.get_mut(a.kind + b.kind) {
                    *p += 1.;
                }
                if self.light_meetings {
                    a.lit = a.lit.max(1.);
                    b.lit = b.lit.max(1.);
                }
                if self.hand_on {
                    for ((va, vb), c) in a.v.iter_mut().zip(b.v.iter_mut()).zip(d) {
                        *va -= j / ma * c;
                        *vb += j / mb * c;
                    }
                } else {
                    // Each turns back the part of its own motion toward the other.
                    let (ua, ub) = (dot(a.v, d) / dd, dot(b.v, d) / dd);
                    for ((va, vb), c) in a.v.iter_mut().zip(b.v.iter_mut()).zip(d) {
                        if ua < 0. {
                            *va -= (1. + e) * ua * c;
                        }
                        if ub > 0. {
                            *vb -= (1. + e) * ub * c;
                        }
                    }
                }
                if let Some(ea) = self.barrier {
                    // The energy of the approach along the line of centres: ½ μ u².
                    let energy = 0.5 * mu * along * along / dd;
                    self.hits += 1.;
                    if energy >= ea {
                        self.over += 1.;
                        a.lit = 2.5;
                        b.lit = 2.5;
                    }
                }
            }
        }
    }
    pub fn run(&mut self, ps: crate::Dt) {
        for h in crate::ticks(ps, crate::step!(TICK)) {
            self.tick(h);
        }
    }
    /// Inner area of a wall the centres meet, nm².
    pub fn area(&self, axis: usize) -> f64 {
        let r2 = 2. * self.radius;
        let l = |a: usize| self.size.get(a).copied().unwrap_or(1.) - r2;
        match axis {
            0 => l(1) * l(2),
            1 => l(0) * l(2),
            _ => l(0) * l(1),
        }
    }
    /// The volume the centres move in, nm³.
    pub fn volume(&self) -> f64 {
        let r2 = 2. * self.radius;
        self.size.iter().map(|l| l - r2).product()
    }
    /// Pressure on the far x wall, MPa.
    pub fn piston_pressure(&self) -> f64 {
        self.piston / self.span.max(1e-9) / self.area(0) * MPA
    }
    /// Pressure on all the walls, MPa.
    pub fn pressure(&self) -> f64 {
        let total: f64 = (0..3).map(|a| 2. * self.area(a)).sum();
        self.walls / self.span.max(1e-9) / total * MPA
    }
    /// Pressure of the second kind on the membrane, MPa.
    pub fn membrane_pressure(&self) -> f64 {
        self.pressing / self.span.max(1e-9) / self.area(0) * MPA
    }
    /// The ideal gas's pressure of `n` spheres at `t` K in the centres' volume (nm³).
    pub fn ideal(&self, n: usize, t: f64, volume: f64) -> Q<Megapascal> {
        crate::phys::law::ideal_gas(
            Q::<MoleculeCount>::new(n as f64),
            Q::<Kelvin>::new(t),
            Q::<CubicNanometre>::new(volume),
        )
        .to()
    }
    /// A box seen from in front and a little above: far things smaller.
    pub fn project(&self, p: [f64; 3], scale: f64) -> ([f32; 2], f32) {
        let [lx, ly, lz] = self.size;
        let depth = 1. / (1. + 0.6 * p[2] / lz.max(1e-9));
        let x = 0.8 + (p[0] - lx / 2.) * scale * depth;
        let y = 0.52 + (p[1] - ly / 2.) * scale * depth - 0.08 * (p[2] / lz - 0.5) * depth;
        ([x as f32, y as f32], depth as f32)
    }
    /// The box and the spheres, each coloured by `color(ball, speed)`.
    pub fn draw_box(&self, stage: &mut Stage, scale: f64, color: impl Fn(&Ball, f64) -> Rgb) {
        let corner = |i: usize| {
            [0, 1, 2].map(|a| {
                if i >> a & 1 == 1 {
                    self.size.get(a).copied().unwrap_or(0.)
                } else {
                    0.
                }
            })
        };
        for i in 0..8usize {
            for a in 0..3 {
                if i >> a & 1 == 0 {
                    let (p, _) = self.project(corner(i), scale);
                    let (q, dq) = self.project(corner(i | 1 << a), scale);
                    stage.line(p, q, 0.0022, ink::WALL, 0.5 + 0.4 * dq, 0.3);
                }
            }
        }
        if let Some(x) = self.membrane {
            let c = |y: f64, z: f64| self.project([x, y, z], scale).0;
            let (ly, lz) = (self.size[1], self.size[2]);
            for (a, b) in [
                ((0., 0.), (ly, 0.)),
                ((ly, 0.), (ly, lz)),
                ((ly, lz), (0., lz)),
                ((0., lz), (0., 0.)),
            ] {
                stage.line(c(a.0, a.1), c(b.0, b.1), 0.003, ink::GOLD, 0.8, 0.5);
            }
        }
        if let Some(h) = self.hole {
            let (at, depth) =
                self.project([self.size[0], self.size[1] / 2., self.size[2] / 2.], scale);
            stage.ring(at, (h * scale) as f32 * depth, 0.003, ink::GOLD, 0.9, 0.1);
        }
        let mut order: Vec<&Ball> = self.balls.iter().collect();
        order.sort_by(|a, b| b.p[2].total_cmp(&a.p[2]));
        for b in order {
            let (at, depth) = self.project(b.p, scale);
            let speed = dot(b.v, b.v).sqrt();
            let lit = (b.lit / 2.5).min(1.) as f32;
            let c = ink::mix(color(b, speed), [1., 0.85, 0.3], lit);
            let r = (self.radius * scale) as f32 * depth * 1.15;
            stage.disc(at, r, c, 0.4 + 0.6 * depth * depth, 0.25 + 2.5 * lit);
        }
    }
}

/// The vessel a gas is drawn in, in three dimensions (the scene `gas`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GasVessel {
    /// A cell whose opposite faces are one: no walls, its edges faint.
    Cell,
    /// A sealed glass box.
    Sealed,
    /// A glass cylinder closed by a piston at the box's far x wall; its stroke ends at `end`, nm.
    Piston { end: f64 },
}

/// Where the spheres start in the scene's data, and how many floats each takes.
pub const GAS_AT: usize = 120;
pub const GAS_STRIDE: usize = 7;
/// Thermometers' and the panel's places in the scene's data.
const GAS_THERMO: usize = 20;
const GAS_PANEL: usize = 40;
const GAS_BINS: usize = 32;

/// The gas in three dimensions: every sphere where the model has it, nanometres times `k` in
/// the scene, the vessel centred (a piston's stroke from 0 to its end), each sphere's colour
/// `code(ball, speed)` (below 1 a speed's heat, 2 blue, 3 orange, 4 red), lit while the model
/// keeps it lit when `flash`, and its velocity drawn as its travel in `arrow` ps (0: none).
pub fn gas_solid(
    m: &Molecules,
    vessel: GasVessel,
    k: f64,
    code: impl Fn(&Ball, f64) -> f32,
    flash: bool,
    arrow: f64,
) -> crate::solid::Solid {
    use crate::solid::{Solid, View};
    let reach = match vessel {
        GasVessel::Piston { end } => end,
        _ => m.size[0],
    };
    let c = [reach / 2., m.size[1] / 2., m.size[2] / 2.];
    let at = |p: [f64; 3]| {
        let [x, y, z] = p;
        [
            ((x - c[0]) * k) as f32,
            ((y - c[1]) * k) as f32,
            ((z - c[2]) * k) as f32,
        ]
    };
    let mut s = Solid::new(
        "gas",
        View {
            at: [0.35, -0.1, 0.],
            distance: (reach.max(m.size[1]) * k * 2.5) as f32,
            yaw: 0.3,
            pitch: 0.32,
        },
    );
    s.put(
        0,
        match vessel {
            GasVessel::Cell => 0.,
            GasVessel::Sealed => 1.,
            GasVessel::Piston { .. } => 2.,
        },
    );
    let (lo, hi) = (at([0.; 3]), at(m.size));
    for (a, (l, h)) in lo.into_iter().zip(hi).enumerate() {
        s.put(1 + a, l);
        s.put(4 + a, h);
    }
    s.put(7, m.balls.len() as f32);
    s.put(8, (m.radius * k) as f32);
    s.put(9, if arrow > 0. { 1. } else { 0. });
    s.put(13, ((reach - c[0]) * k) as f32);
    for (i, b) in m.balls.iter().enumerate() {
        let base = GAS_AT + i * GAS_STRIDE;
        let p = at(b.p);
        let lit = if flash && b.lit > 0. { 10. } else { 0. };
        for (a, (x, v)) in p.into_iter().zip(b.v).enumerate() {
            s.put(base + a, x);
            s.put(base + 4 + a, (v * arrow * k) as f32);
        }
        s.put(base + 3, code(b, dot(b.v, b.v).sqrt()) + lit);
    }
    s.spots = vec![Some([0., 0., 0.])];
    s
}

/// A thermometer `j` (0 or 1) standing at `x` in the scene beside the gas: its liquid red
/// or blue, filled to `fill` of its scale, a gold ring at `law` of it.
pub fn gas_thermometer(
    s: &mut crate::solid::Solid,
    j: usize,
    red: bool,
    x: f32,
    fill: f64,
    law: Option<f64>,
) {
    let base = GAS_THERMO + 4 * j;
    s.put(base, if red { 1. } else { 2. });
    s.put(base + 1, fill.clamp(0., 1.05) as f32);
    s.put(base + 2, law.map_or(-1., |l| l.clamp(0., 1.05) as f32));
    s.put(base + 3, x);
}

/// A panel standing beside the gas from `min` (its low corner, x and y in the scene) `size`
/// across and up, at `z`: `bars` and the law's curve `law`, each 0 to 1, at most 32.
pub fn gas_panel(
    s: &mut crate::solid::Solid,
    min: [f32; 2],
    size: [f32; 2],
    z: f32,
    bars: &[f64],
    law: &[f64],
) {
    let n = bars.len().min(GAS_BINS);
    s.put(GAS_PANEL, n as f32);
    s.put(GAS_PANEL + 1, min[0]);
    s.put(GAS_PANEL + 2, min[1]);
    s.put(GAS_PANEL + 3, size[0]);
    s.put(GAS_PANEL + 4, size[1]);
    s.put(GAS_PANEL + 5, z);
    for (i, (b, l)) in bars.iter().zip(law).take(n).enumerate() {
        s.put(GAS_PANEL + 8 + i, b.clamp(0., 1.) as f32);
        s.put(GAS_PANEL + 8 + GAS_BINS + i, l.clamp(0., 1.05) as f32);
    }
}

#[cfg(test)]
mod tests {
    use crate::phys::thermal::GasSpeeds;

    /// Hard spheres meet over a barrier along their line of centres in the share e^(−Ea/RT), at
    /// any density: over many gases the share counted misses it by chance alone (its binomial
    /// spread), with no lean.
    #[test]
    fn collisions_over_a_barrier_take_the_line_of_centres_share() {
        let (n, ea) = (30, 8.);
        let (mut sum, mut lean) = (0., 0.);
        for seed in 0..n {
            let mut gas = GasSpeeds::new(500 + seed);
            gas.advance(crate::dt!(100.));
            let m = gas.mm();
            m.barrier = Some(ea);
            (m.hits, m.over) = (0., 0.);
            gas.advance(crate::dt!(240.));
            let m = gas.m();
            let law = (-ea / (super::R * gas.temperature().value())).exp();
            let z = (m.over / m.hits - law) / (law * (1. - law) / m.hits).sqrt();
            sum += z * z;
            lean += z;
        }
        let (rms, lean) = ((sum / n as f64).sqrt(), lean / n as f64);
        assert!(
            (0.65..1.5).contains(&rms) && lean.abs() < 0.6,
            "{rms} {lean}"
        );
    }
}
