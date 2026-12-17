//! Collisions: a few large spheres of the gas engine (`molecules.rs`) in a box, each
//! meeting handing momentum along the line of centres; their momenta added head to tail are
//! what there was, and their energy of motion is kept when the meetings are elastic.

use super::molecules::*;
use crate::Switch;
use crate::algebra::Algebra;
use crate::kit;
use crate::math::linear::dot_of;
use crate::math::number::square_root_of;
use crate::math::probability::walk_of;
use crate::math::{Arrows, arrows};
use crate::phys::energy::{kinetic_of, momentum_left_of};
use crate::units::*;
use crate::{Anchor, Model, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The collisions lens: a few large spheres, their momenta added head to tail.
#[derive(Clone)]
pub struct Collisions {
    pub m: Molecules,
    pub sum: Algebra,
    pub p0: [Q<DaltonNanometrePerPicosecond>; 3],
    /// Their energy of motion when counting began.
    pub e0: Q<KilojoulePerMole>,
    /// Kelvin the spheres were given, for the colours (thermal's gas lenses set it so).
    pub t: Q<Kelvin>,
    /// The first sphere's place when counting began, and each step it has gone since (nm,
    /// across and up, through the box's sides as if they were not there).
    pub from: QV<Nanometre, 2>,
    pub steps: Vec<QV<Nanometre, 2>>,
}

/// The most steps kept; past it the walk is counted again from where the sphere is.
const STEPS: usize = 4096;

const SPHERES: Slider<crate::units::count::Particles> =
    Slider::new(0, Range::new("spheres", 6., 60., 24.).whole().sym("N"));
const TEMPERATURE: Slider<Kelvin> =
    Slider::new(1, Range::new("temperature", 100., 1000., 300.).sym("T"));

pub const COLL_PARAMS: &[Param] = &[SPHERES.param, TEMPERATURE.param];

/// The spheres' momentum, summed, as the kernel holds it: in Da·nm/ps.
fn momentum(m: &Molecules) -> [Q<DaltonNanometrePerPicosecond>; 3] {
    m.momentum().map(Q::new)
}

impl Collisions {
    pub fn new(seed: u64, count: usize, radius: f64) -> Self {
        let mut m = Molecules::new(seed, count, [8., 8., 8.], radius, 28.);
        m.one_speed(300., None);
        let mut c = Self {
            p0: momentum(&m),
            e0: m.kinetic(),
            m,
            sum: arrows(measure::<DaltonNanometrePerPicosecond>()),
            t: TEMPERATURE.start(),
            from: QV::zero(),
            steps: Vec::new(),
        };
        c.from = c.first_place();
        c.read();
        c
    }
    /// Start counting what is kept from now.
    pub fn mark(&mut self) {
        self.m.pushed = [0.; 3];
        self.p0 = momentum(&self.m);
        self.e0 = self.m.kinetic();
        self.from = self.first_place();
        self.steps.clear();
        self.read();
    }
    /// Where the first sphere is, across and up.
    fn first_place(&self) -> QV<Nanometre, 2> {
        QV::new(self.m.balls.first().map_or([0.; 2], |b| [b.p[0], b.p[1]]))
    }
    pub fn read(&mut self) {
        let vs: Vec<[f64; 2]> = self
            .m
            .balls
            .iter()
            .map(|b| {
                let m = self.m.mass_of(b);
                [m * b.v[0], -m * b.v[1]]
            })
            .collect();
        let p = self.expected();
        self.sum.show(vs, Some([p[0], -p[1]]));
    }
    pub fn advance(&mut self, ps: crate::Dt) {
        // A run of no time takes no step.
        if ps == crate::Dt::ZERO {
            return;
        }
        let before = self.first_place();
        self.m.run(ps);
        // The first sphere's step: where it went, through a side as if it were not there.
        let (after, was) = (self.first_place().values(), before.values());
        let step = QV::new([0, 1].map(|i| {
            let (d, side) = (
                after.get(i).copied().unwrap_or(0.) - was.get(i).copied().unwrap_or(0.),
                self.m.size.get(i).copied().unwrap_or(1.),
            );
            d - side * (d / side).round()
        }));
        if self.steps.len() >= STEPS {
            self.from = before;
            self.steps.clear();
        }
        self.steps.push(step);
        self.read();
    }
    /// The momentum the law expects: what there was, and what the walls gave.
    pub fn expected(&self) -> [f64; 3] {
        let (p, w) = (self.p0, self.m.pushed);
        [
            p[0].value() + w[0],
            p[1].value() + w[1],
            p[2].value() + w[2],
        ]
    }
    /// What the laws make of the spheres: their energy of motion, each ½·m·v² with v² the
    /// velocity's dot product with itself (kinetic energy's, the dot product's and the roots'
    /// own laws); the last sphere's momentum, what the momentum there should be leaves it when
    /// the others have theirs (momentum conserved's); the first sphere's place, its steps
    /// walked added to where it began (the random walk's).
    fn by_laws(&self) -> Vec<Observable> {
        let (kg_per_da, mps) = (
            Q::<Dalton>::new(1.).to::<Kilogram>(),
            Q::<MetrePerSecond>::new(1000.),
        );
        let joules = self
            .m
            .balls
            .iter()
            .map(|b| {
                kinetic_of(
                    kg_per_da * self.m.mass_of(b),
                    mps * square_root_of(dot_of(b.v, b.v)),
                )
            })
            .fold(Q::<Joule>::new(0.), |s, k| s + k);
        let per_mole: Q<KilojoulePerMole> = Q::new(1.);
        let mut out = vec![
            Row::new(
                "energy of motion, ½·m·v² added",
                per_mole * (joules.value() * crate::phys::AVOGADRO / 1e3),
            )
            .against(self.m.kinetic())
            .row(),
        ];
        let unit: Q<DaltonNanometrePerPicosecond> = Q::new(1.);
        let si = unit.to::<KilogramMetrePerSecond>().value();
        let p = |b: &Ball| {
            let m = self.m.mass_of(b);
            [m * b.v[0], m * b.v[1], m * b.v[2]]
        };
        if let Some((last, rest)) = self.m.balls.split_last() {
            let others: Vec<QV<KilogramMetrePerSecond, 3>> =
                rest.iter().map(|b| QV::new(p(b).map(|x| x * si))).collect();
            let total = QV::new(self.expected().map(|x| x * si));
            let left = momentum_left_of(total, &others);
            out.push(
                Row::new(
                    "the last sphere's momentum across, what the rest leave",
                    left.get(0).to::<DaltonNanometrePerPicosecond>(),
                )
                .against(unit * p(last)[0])
                .row(),
            );
        }
        let steps: Vec<[f64; 2]> = self.steps.iter().map(|s| s.values()).collect();
        let [wx, _] = walk_of(&steps);
        let side = self.m.size;
        let wrap = |x: f64, i: usize| x.rem_euclid(side.get(i).copied().unwrap_or(1.));
        let nm: Q<Nanometre> = Q::new(1.);
        let (here, from) = (self.first_place().values(), self.from.values());
        out.push(
            Row::new(
                "the first sphere across, its steps walked",
                nm * wrap(from[0] + wx, 0),
            )
            .against(nm * wrap(here[0], 0))
            .row(),
        );
        out
    }
}

impl Model for Collisions {
    fn set(&mut self, values: &[f64]) {
        let n = SPHERES.read(values).value() as usize;
        let t = TEMPERATURE.read(values);
        if n != self.m.balls.len() {
            let collide = self.m.collide;
            let bounce = self.m.bounce;
            let periodic = self.m.periodic;
            *self = Self::new(self.m.time.to_bits() ^ n as u64, n, 0.45);
            self.m.periodic = periodic;
            self.m.collide = collide;
            self.m.bounce = bounce;
        }
        if t != self.t {
            self.t = t;
            self.m.thermostat(t.value(), None);
            self.mark();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != (self.m.bounce >= 1.) {
            self.m.bounce = if on { 1. } else { 0.6 };
            self.m.thermostat(self.t.value(), None);
            self.mark();
        }
        if index == 1 && on != self.m.hand_on {
            self.m.hand_on = on;
            self.mark();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 4.);
    }
    fn observables(&self) -> Vec<Observable> {
        // The total is the vector sum's: every sphere's momentum added head to tail (the
        // picture's y is down).
        let p = self.sum.sum().map(Q::<DaltonNanometrePerPicosecond>::new);
        let e = self.expected().map(Q::<DaltonNanometrePerPicosecond>::new);
        vec![
            Row::new("total momentum, across", p[0]).against(e[0]).row(),
            Row::new("total momentum, up", -p[1]).against(e[1]).row(),
            Row::new("kinetic energy", self.m.kinetic())
                .against(self.e0)
                .row(),
        ]
        .into_iter()
        .chain(self.by_laws())
        .collect()
    }
    fn draw(&self, stage: &mut Stage) {
        let top = 3. * (2. * R * self.t.value() / 28.).sqrt();
        self.m
            .draw_box(stage, 0.105, |_, s| ink::heat((s / top) as f32));
        if self.m.balls.len() <= 60 {
            for b in &self.m.balls {
                let (at, depth) = self.m.project(b.p, 0.105);
                let tip = [
                    at[0] + (b.v[0] * 0.06) as f32 * depth,
                    at[1] + (b.v[1] * 0.06) as f32 * depth,
                ];
                stage.arrow(at, tip, 0.0018, ink::INK, 0.6, 0.);
            }
        }
        kit::note(
            stage,
            format!(
                "{} spheres, {} ps",
                self.m.balls.len(),
                crate::short(self.m.time)
            ),
        );
    }
    fn plot(&self) -> Plot {
        self.sum.plot()
    }
    fn poke(&mut self) {
        self.m.one_speed(self.t.value(), None);
        self.mark();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("vector-sum", &self.sum)]
    }
    crate::inside!(sum);
    /// The spheres in three dimensions where the model has them, coloured by speed (as the
    /// flat picture), each with its velocity as an arrow (its travel in 3 ps) while there are
    /// few; a cell with no walls when its opposite faces are one.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let top = 3. * (2. * R * self.t.value() / 28.).sqrt();
        let few = self.m.balls.len() <= 60;
        let vessel = if self.m.periodic {
            GasVessel::Cell
        } else {
            GasVessel::Sealed
        };
        let mut s = gas_solid(
            &self.m,
            vessel,
            0.3,
            |_, v| (v / top).min(0.999) as f32,
            true,
            if few { 3. } else { 0. },
        );
        kit::note(
            &mut s.flat,
            format!(
                "{} spheres, {} ps",
                self.m.balls.len(),
                crate::short(self.m.time)
            ),
        );
        if few {
            s.flat.tag(
                [0.06, 0.93],
                "arrows: travel in 3 ps",
                ink::MUTED,
                Anchor::Start,
            );
        }
        Some(s)
    }
}

pub const COLLISIONS: crate::Lens = crate::Lens {
    scale: Some(-9),
    params: COLL_PARAMS,
    switches: &[
        Switch::term("elastic bounce", &["kinetic energy"]),
        Switch::part(
            "momentum handed on",
            "vector-sum",
            &["total momentum, across", "total momentum, up"],
        ),
    ],
    poke: Some("New directions"),
    ..crate::phys::spine::lens_of("collisions", "4A", |seed| {
        let mut c = Collisions::new(seed, 24, 0.45);
        c.m.periodic = true;
        Box::new(c)
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A run of no time takes the first sphere no step: none is kept.
    #[test]
    fn a_run_of_no_time_keeps_no_step() {
        let mut c = Collisions::new(1, 24, 0.45);
        c.advance(crate::dt!(1.));
        let n = c.steps.len();
        c.advance(crate::dt!(0.));
        assert_eq!(c.steps.len(), n);
    }

    /// X1: a run of a time that is not a finite time takes the first sphere no step: none can be
    /// made.
    #[test]
    fn a_run_of_no_finite_time_keeps_no_step() {
        for bad in [f64::NAN, f64::INFINITY] {
            let mut c = Collisions::new(1, 24, 0.45);
            if let Some(dt) = crate::Dt::new(bad) {
                c.advance(dt);
            }
            assert!(c.steps.is_empty(), "advance({bad}): {}", c.steps.len());
        }
    }
    use crate::GAS;

    use crate::phys::speed_share;

    /// How far the spheres' momentum is from what the start and the walls' pushes leave.
    fn momentum_kept(c: &Collisions) -> f64 {
        let p = c.m.momentum();
        let e = c.expected();
        let d = [p[0] - e[0], p[1] - e[1], p[2] - e[2]];
        dot(d, d).sqrt()
    }

    #[test]
    fn collisions_keep_momentum_always_and_energy_when_elastic() {
        let mut c = Collisions::new(1, 40, 0.45);
        c.m.periodic = true;
        c.mark();
        c.advance(crate::dt!(200.));
        assert!(momentum_kept(&c) < 1e-6, "{}", momentum_kept(&c));
        // With walls, what they gave is counted too.
        let mut w = Collisions::new(1, 40, 0.45);
        w.advance(crate::dt!(200.));
        assert!(momentum_kept(&w) < 1e-6, "{}", momentum_kept(&w));
        let e = c.m.energy(None);
        assert!((e / c.e0.value() - 1.).abs() < 1e-9);
        let mut soft = Collisions::new(1, 40, 0.45);
        soft.switch(0, false);
        soft.advance(crate::dt!(200.));
        assert!(soft.m.energy(None) < 0.5 * soft.e0.value());
        // Each turning back alone keeps the energy but not the momentum.
        let mut alone = Collisions::new(1, 40, 0.45);
        alone.m.periodic = true;
        alone.switch(1, false);
        alone.advance(crate::dt!(200.));
        assert!((alone.m.energy(None) / alone.e0.value() - 1.).abs() < 1e-9);
        assert!(momentum_kept(&alone) > 1., "{}", momentum_kept(&alone));
        // The rows are the vector sum's total, the same as the spheres'.
        let o = c.observables();
        let p = c.m.momentum();
        assert!((o[0].value() - p[0]).abs() < 1e-9 && (o[1].value() - p[1]).abs() < 1e-9);
    }

    #[test]
    fn the_gas_scene_holds_every_sphere_where_the_model_has_it() {
        let mut g = crate::phys::meetings::Meetings::new(2);
        let mut seen = 0;
        for _ in 0..15 {
            g.step(crate::dt!(0.1));
            let m = g.m();
            let s = g.solid().unwrap();
            assert_eq!(s.data.get(7).copied(), Some(m.balls.len() as f32));
            let k = 0.3;
            let mut lit = 0;
            for (i, b) in m.balls.iter().enumerate() {
                let at = GAS_AT + i * GAS_STRIDE;
                for a in 0..3 {
                    let want = ((b.p[a] - m.size[a] / 2.) * k) as f32;
                    assert_eq!(s.data.get(at + a).copied(), Some(want));
                }
                let code = s.data.get(at + 3).copied().unwrap_or(-1.);
                assert_eq!(code >= 10., b.lit > 0., "lit as the model");
                assert_eq!(code % 10., if b.kind == 0 { 2. } else { 3. });
                lit += usize::from(code >= 10.);
            }
            assert!(lit == 0 || m.pairs.iter().sum::<f64>() > 0.);
            seen += lit;
        }
        assert!(seen > 0, "meetings are lit");
        // A piston's face is the model's far wall, wherever the lid has gone.
        let mut sq = crate::phys::Squeeze::new(3);
        for _ in 0..30 {
            sq.step(crate::dt!(0.1));
        }
        let m = sq.gas.gas.m();
        let s = sq.solid().unwrap();
        let face = ((m.size[0] - crate::phys::OPEN / 2.) * 0.3) as f32;
        assert_eq!(s.data.get(4).copied(), Some(face));
        assert_eq!(
            s.data.get(13).copied(),
            Some((crate::phys::OPEN / 2. * 0.3) as f32)
        );
        let fill = s.data.get(21).copied().unwrap_or(0.);
        assert!((f64::from(fill) - sq.temperature() / (2.5 * sq.t0.value())).abs() < 1e-5);
        // Arrows are the velocities, only while there are few spheres.
        let c = Collisions::new(5, 24, 0.45);
        let s = c.solid().unwrap();
        assert_eq!(s.data.get(9).copied(), Some(1.));
        let b = c.m.balls.first().map(|b| b.v[0]).unwrap_or(0.);
        assert_eq!(s.data.get(GAS_AT + 4).copied(), Some((b * 3. * 0.3) as f32));
    }

    #[test]
    fn the_textbooks_printed_speeds() {
        // Chemistry 2e, example 9.5: nitrogen at 30 °C, 519 m/s.
        assert!(((3. * GAS * 303. / 0.028f64).sqrt() - 519.).abs() < 1.);
        let area: f64 = (0..4000)
            .map(|i| speed_share(Q::new(f64::from(i) + 0.5), Q::new(300.), Q::new(28.)).value())
            .sum();
        assert!((area - 1.).abs() < 1e-6);
    }
}
