//! The gas of "pressure", its lid now moving: every molecule that meets the moving lid
//! leaves it faster (pushed in) or slower (pulled out), so squeezing warms the gas and letting
//! it out cools it. Slow enough, and shared out by collisions, T V^(2/3) stays the same:
//! the adiabat of a gas whose molecules carry their energy in three directions of motion.

use crate::Switch;
use crate::algebra::{Build, Form, N};
use crate::kit::Graph;
use crate::law::Law;
use crate::math::algebra::rational_power_of;
use crate::math::calculus::ln_by_area;
use crate::math::differential::separated;
use crate::math::functions::exp;
use crate::math::number::to_the_real;
use crate::phys::constants::BOLTZMANN;
use crate::phys::thermal::{heat_less_work_by, share_each};
use crate::phys::{Measured, Pressure, top_speed};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Tape, Trace, ink,
};

/// The adiabat's own law, as a part of another lens's form: how many times a gas of three
/// directions of motion must be squeezed to warm from `cold` to `hot` with no heat let in,
/// (T_hot/T_cold)^(3/2), marked there as this lens.
pub fn squeeze_between<'b, T: Unit>(
    b: &'b Build<T>,
    hot: N<'b, Temperature>,
    cold: N<'b, Temperature>,
) -> N<'b, One> {
    // T·V^(2/3) kept, so V_cold/V_hot = (T_hot/T_cold)^(3/2), by power's own law.
    b.part(
        "adiabatic",
        "the adiabat's squeeze, (T_h/T_c)^(3/2)",
        1.,
        || to_the_real(b, hot / cold, b.number(1.5)),
    )
}

/// [`squeeze_between`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    squeeze_between(
        &b,
        b.constant::<Kelvin>(500., "T_h"),
        b.constant::<Kelvin>(300., "T_c"),
    );
    b.finish()
}

static LAW: Law = Law::new("adiabatic");

/// The adiabat's own law, as a law called: the temperature a gas of three directions of motion
/// comes to from `t0` at the free room `v0` when its free room is `v`, T₀·(V₀/V)^(2/3).
pub fn adiabat_temperature(t0: f64, v0: f64, v: f64) -> f64 {
    LAW.gives(t0 * rational_power_of(v0 / v, 2., 3))
}

#[derive(Clone)]
pub struct Squeeze {
    pub gas: Pressure,
    /// The lid's speed, and the ends of its stroke.
    pub speed: Q<MetrePerSecond>,
    pub least: Q<Nanometre>,
    pub most: Q<Nanometre>,
    /// Whether the lid moves through the gas (off: it jumps, and does no work).
    pub working: bool,
    pub inward: bool,
    /// The temperature and volume the stroke began at.
    pub t0: Q<Kelvin>,
    pub v0: Q<CubicNanometre>,
    /// The volume and temperature along the stroke, in SI.
    pub path: Tape,
    /// The temperature along the stroke by the first law, no heat let in: each step's work
    /// by the gas on the lid taken from its energy.
    pub by_first: Q<Kelvin>,
}

/// The sliders, each in its unit.
const LID_SPEED: Slider<MetrePerSecond> =
    Slider::new(0, Range::new("lid's speed", 10., 120., 25.).sym("u"));
const SQUEEZED_TO: Slider<Nanometre> =
    Slider::new(1, Range::new("squeezed to", 4.5, 8., 5.).sym("L"));

pub const SQUEEZE_PARAMS: &[Param] = &[LID_SPEED.param, SQUEEZED_TO.param];
/// The lid's stroke starts here, nm (read by the collisions lens's picture).
pub const OPEN: f64 = 10.;
const STROKE_START: Q<Nanometre> = Q::new(OPEN);
/// Picoseconds a second of the viewer's time.
pub const PACE: f64 = 30.;

impl Squeeze {
    pub fn new(seed: u64) -> Self {
        let mut gas = Pressure::new(seed);
        let m = gas.gas.mm();
        m.size[0] = OPEN;
        let mut s = Self {
            gas,
            speed: LID_SPEED.start(),
            least: SQUEEZED_TO.start(),
            most: STROKE_START,
            working: true,
            inward: true,
            t0: Q::new(300.),
            v0: Q::new(1.),
            path: Tape::new(900),
            by_first: Q::new(300.),
        };
        s.gas.gas.advance(crate::dt!(20.));
        s.mark();
        s
    }
    pub fn mark(&mut self) {
        self.t0 = self.motion();
        self.v0 = self.volume();
        self.by_first = self.t0;
        self.path.clear();
    }
    /// The temperature of the motion, in kelvin (a number, for the collisions lens's test).
    pub fn temperature(&self) -> f64 {
        self.motion().value()
    }
    /// The temperature of the motion.
    pub fn motion(&self) -> Q<Kelvin> {
        self.gas.gas.m().motion_temperature(None)
    }
    /// The temperature the stroke began at.
    pub fn start(&self) -> Q<Kelvin> {
        self.t0
    }
    pub fn volume(&self) -> Q<CubicNanometre> {
        self.gas.gas.m().space()
    }
    /// The room the molecules' own size takes from each other: N b, with b = (2/3) π σ³
    /// for spheres of diameter σ (the hard-sphere gas's second virial coefficient).
    pub fn excluded(&self) -> Q<CubicNanometre> {
        let m = self.gas.gas.m();
        let sigma = m.sphere_radius() * 2.;
        (m.molecules(None) * sigma * sigma * sigma * (2. / 3. * std::f64::consts::PI)).to()
    }
    /// The adiabat of a gas of hard spheres: T = T₀ ((V₀ − N b) / (V − N b))^(2/3).
    pub fn law(&self, v: Q<CubicNanometre>) -> Q<Kelvin> {
        let nb = self.excluded();
        let ratio: Q<Pure> = ((self.v0 - nb) / (v - nb).max(Q::new(1e-9))).to();
        self.start() * ratio.value().powf(2. / 3.)
    }
    /// Run `ps` picoseconds: the lid moving through its stroke, in and back out.
    pub fn advance(&mut self, ps: crate::Dt) {
        for h in crate::ticks(ps, crate::step!(0.5)) {
            let l = self.gas.gas.m().length();
            if self.inward && l <= self.least {
                self.inward = false;
            } else if !self.inward && l >= self.most {
                // A new stroke: the adiabat is followed from where this one begins.
                self.inward = true;
                self.mark();
            }
            // The kernel's speeds are in nanometres a picosecond: kilometres a second.
            let u =
                self.speed.to::<KilometrePerSecond>().value() * if self.inward { -1. } else { 1. };
            let m = self.gas.gas.mm();
            if self.working {
                m.lid_v = u;
            } else {
                // The lid jumps by the same amount, and whatever is past it is set back inside.
                m.lid_v = 0.;
                m.size[0] += u * h.s();
                let hi = m.size[0] - m.radius;
                for b in &mut m.balls {
                    if b.p[0] > hi {
                        b.p[0] = hi;
                    }
                }
            }
            let before = self.volume();
            self.gas.gas.advance(h);
            let (v, t) = (self.volume(), self.motion());
            self.follow_first_law(before, v);
            self.path.push([v.si(), t.si()]);
        }
    }
    /// The first law's step, the volume gone from `before` to `after`: the gas's push on the
    /// lid, N·k·T/(V − Nb) at the temperature the first law has come to, times the room it
    /// gained is the work it did; no heat let in; its warming a kelvin, three directions of
    /// motion each holding equipartition's share.
    fn follow_first_law(&mut self, before: Q<CubicNanometre>, after: Q<CubicNanometre>) {
        let n = self.gas.gas.m().molecules(None).value();
        let room = (before - self.excluded()).value().max(1e-9);
        let t = self.by_first.value();
        let work = n * BOLTZMANN.value() * t * (after - before).value() / room;
        let cv = 3. * n * share_each(1.);
        if cv > 0. {
            // The law's number, in kelvin (SI by construction).
            self.by_first = self.by_first + Q::<Kelvin>::from_si(heat_less_work_by(0., work, cv));
        }
    }
}

impl Model for Squeeze {
    fn set(&mut self, values: &[f64]) {
        self.speed = LID_SPEED.read(values);
        self.least = SQUEEZED_TO.read(values);
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.working {
            self.working = on;
            self.gas.gas.mm().lid_v = 0.;
            self.mark();
        }
        if index == 1 && on != self.gas.gas.mm().collide {
            self.gas.gas.mm().collide = on;
            self.mark();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * PACE);
    }
    fn observables(&self) -> Vec<Observable> {
        let (v, t) = (self.volume(), self.motion());
        // The adiabat's power, k over the heat a kelvin each molecule takes, its three
        // directions each holding equipartition's own ½kT (at any temperature: 300 K): 2/3.
        let power = BOLTZMANN.value() * 300. / (3. * share_each(300.));
        let nb = self.excluded().value();
        // T (V − Nb)^(2/3) by the logarithm's own law, e^(⅔·ln(V − Nb)), the room in nm³.
        let by_logs = |t: Q<Kelvin>, v: Q<CubicNanometre>| {
            let room = (v.value() - nb).max(1e-9);
            // The kernel's numbers: kelvin times nm² (1e-18 m²), in SI by construction.
            Q::<KelvinSquareNanometre>::from_si(t.si() * exp(power * ln_by_area(room)) * 1e-18)
        };
        // The temperature from the start by the separated equation's own law: dT/dV =
        // −(2/3)·T/(V − Nb), each side added up.
        let separated_t = if self.start().value() > 0. {
            separated(
                |vol| -power / (vol - nb).max(1e-9),
                |tt| tt,
                self.start().value(),
                self.v0.value(),
                v.value(),
            )
        } else {
            0.
        };
        // T (V − Nb)^(2/3), kept along the adiabat: in SI, a cubic metre to the two thirds
        // is a square metre.
        let held = |t: Q<Kelvin>, v: Q<CubicNanometre>| {
            let room = (v - self.excluded()).max(Q::new(0.));
            Q::<KelvinSquareNanometre>::from_si(t.si() * room.si().powf(2. / 3.))
        };
        vec![
            Row::new("temperature of the motion", t)
                .against(self.law(v))
                .row(),
            Row::new("volume", v).row(),
            Row::new("T (V − Nb)^(2/3)", by_logs(t, v))
                .against(held(self.start(), self.v0))
                .row(),
            // The kernel's number, in kelvin (SI by construction).
            Row::new(
                "temperature, by the separated equation",
                Q::<Kelvin>::from_si(separated_t),
            )
            .against(t)
            .row(),
            // The adiabat's own law, T₀·(V₀/V)^(2/3) of the free room, the two thirds power by
            // the exponent laws' own, against the temperature of the motion.
            Row::new(
                "temperature, by the adiabat's law",
                // The law's number, in kelvin (SI by construction).
                Q::<Kelvin>::from_si(adiabat_temperature(
                    self.start().value(),
                    (self.v0.value() - nb).max(1e-9),
                    (v.value() - nb).max(1e-9),
                )),
            )
            .against(t)
            .row(),
            // The first law step by step along the lid's path, no heat in, against the
            // adiabat's closed form.
            Row::new("temperature, by the first law", self.by_first)
                .against(self.law(v))
                .row(),
            Row::new("pressure on the lid", self.gas.gas.m().lid_pressure()).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let m = self.gas.gas.m();
        // Coloured by speed against where the stroke began: warmer, redder.
        let top = top_speed(self.t0, m.first_mass());
        m.draw_box(stage, 0.085, |_, s| ink::heat((s / top) as f32));
        let (a, _) = m.project([m.size[0], 0., 0.], 0.085);
        let (b, _) = m.project([m.size[0], m.size[1], 0.], 0.085);
        stage.line(
            [a[0], a[1] - 0.02],
            [b[0], b[1] + 0.02],
            0.01,
            ink::GOLD,
            0.95,
            0.6,
        );
        let mid = [(a[0] + b[0]) / 2. + 0.05, (a[1] + b[1]) / 2.];
        let d = if self.inward { -0.06 } else { 0.06 };
        stage.arrow(mid, [mid[0] + d, mid[1]], 0.005, ink::GOLD, 0.9, 0.4);
        stage.tag(
            [0.06, 0.07],
            format!("{} K", crate::short(self.temperature())),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [1.54, 0.07],
            if self.working {
                "the lid moves through the gas"
            } else {
                "the lid jumps"
            },
            ink::MUTED,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        let (lo, hi) = (self.v0 * 0.4, self.v0 * 1.05);
        Graph::<CubicNanometre, Kelvin>::new(
            Axis::new("volume", lo.value(), hi.value()),
            Axis::new("temperature", 0., self.law(lo).value() * 1.15),
        )
        .measured(
            "the gas",
            Trace::Line,
            self.path
                .to_vec()
                .into_iter()
                // The kernel's number is in SI by construction.
                .map(|[v, t]| (Q::from_si(v), Q::from_si(t))),
            ink::HOT,
        )
        .law(|v| self.law(v))
        .level("the same T", self.start())
        .done()
    }
    fn poke(&mut self) {
        let t = self.t0.value();
        let m = self.gas.gas.mm();
        m.lid_v = 0.;
        m.size[0] = OPEN;
        m.thermostat(t, None);
        self.inward = true;
        self.mark();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.77, 0.55])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("pressure", &self.gas)]
    }
    /// The gas in a glass cylinder in three dimensions, the piston where the model's lid is,
    /// every molecule where the model has it, coloured by speed against where the stroke
    /// began; a thermometer reading the temperature of the motion, with a gold ring where
    /// the adiabat puts it at this volume.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let m = self.gas.gas.m();
        let top = top_speed(self.t0, m.first_mass());
        let mut s = crate::phys::gas_solid(
            m,
            crate::phys::GasVessel::Piston {
                end: self.most.value(),
            },
            0.3,
            |_, v| (v / top).min(0.999) as f32,
            false,
            0.,
        );
        let scale = 2.5 * self.t0.value().max(1.);
        let t = self.temperature();
        let x = 2.65f32;
        crate::phys::gas_thermometer(
            &mut s,
            0,
            true,
            x,
            t / scale,
            Some(self.law(self.volume()).value() / scale),
        );
        s.label(
            [x, 1.45, 0.],
            format!("{t} K", t = crate::short(t)),
            ink::HOT,
        );
        s.label([x + 0.3, -1.12, 0.], "0 K", ink::MUTED);
        s.label(
            [x + 0.3, 1.2, 0.],
            format!("{scale} K", scale = crate::short(scale)),
            ink::MUTED,
        );
        s.view = crate::solid::View {
            at: [0.7, -0.1, 0.],
            distance: 6.6,
            yaw: 0.3,
            pitch: 0.3,
        };
        s.flat.tag(
            [1.54, 0.07],
            if self.working {
                "the lid moves through the gas"
            } else {
                "the lid jumps"
            },
            ink::MUTED,
            Anchor::End,
        );
        s.flat.tag(
            [0.06, 0.07],
            if self.inward {
                "lid moving in"
            } else {
                "lid moving out"
            },
            ink::GOLD,
            Anchor::Start,
        );
        Some(s)
    }
    crate::inside!(gas);
}

pub const SQUEEZE: Lens = Lens {
    scale: Some(-8),
    params: SQUEEZE_PARAMS,
    switches: &[
        Switch::term(
            "the lid's motion",
            &["temperature of the motion", "T (V − Nb)^(2/3)"],
        ),
        Switch::term(
            "collisions between molecules",
            &["temperature of the motion", "T (V − Nb)^(2/3)"],
        ),
    ],
    // The gas's motion taken away inside it: molecules at rest are shoved by the lid, not
    // warmed along the adiabat.
    inside: &[crate::Inside::new(
        "pressure",
        0,
        &["temperature of the motion", "T (V − Nb)^(2/3)"],
    )],
    offer: Some(offered),
    poke: Some("Open and cool"),
    ..crate::phys::spine::lens_of("adiabatic", "5E", |seed| Box::new(Squeeze::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_squeeze_keeps_t_v_two_thirds_and_a_jumping_lid_does_no_work() {
        let mut s = Squeeze::new(4);
        s.set(&[40., 5.]);
        // In to half the length: about (2)^(2/3) the temperature.
        while s.gas.gas.m().size[0] > 5.05 {
            s.advance(crate::dt!(1.));
        }
        let (v, t) = (s.volume(), s.temperature());
        assert!(
            (t / s.law(v).value() - 1.).abs() < 0.06,
            "{t} {:?}",
            s.law(v)
        );
        assert!(t > s.t0.value() * 1.35);
        // And back out: cooled again, below the squeezed gas and near its start. The lid moves
        // at a finite speed, so the gas comes back a little warmer each round (16 gases: 9.6 %
        // on average, of molecules that meet at their touching distance).
        while s.gas.gas.m().size[0] < 9.9 {
            s.advance(crate::dt!(1.));
        }
        assert!(
            s.temperature() < t * 0.85 && (s.temperature() / s.t0.value() - 1.).abs() < 0.12,
            "{:?}",
            s.temperature()
        );
        // Stroke after stroke, each followed from where it begins, it comes to the adiabat's
        // temperature at the end of every squeeze.
        let mut many = Squeeze::new(5);
        let mut ends = 0;
        for _ in 0..1800 {
            let was = many.inward;
            many.step(crate::dt!(1. / 60.));
            if was && !many.inward {
                let miss = many.temperature() / many.law(many.volume()).value() - 1.;
                assert!(miss.abs() < 0.045, "{miss}");
                ends += 1;
            }
        }
        assert!(ends >= 2);
        let mut j = Squeeze::new(4);
        j.switch(0, false);
        while j.gas.gas.m().size[0] > 5.05 {
            j.advance(crate::dt!(1.));
        }
        assert!(
            (j.temperature() / j.t0.value() - 1.).abs() < 0.05,
            "{:?}",
            j.temperature()
        );
    }
}
