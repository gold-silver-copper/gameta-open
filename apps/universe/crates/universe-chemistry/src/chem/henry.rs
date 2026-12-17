//! Henry's law: a gas over water dissolves in proportion to its pressure. The gas is
//! pressure's own box (held); each molecule that meets the water goes in by two-state's hop
//! (off to on, as often as it sticks); each dissolved molecule leaves by a hop of its own, as
//! often as the Boltzmann factor of its hold in the water allows (its own law, called), back
//! into the gas at the water's temperature. What is dissolved settles where going in and
//! leaving balance: in proportion to how often the gas meets the water, its pressure.

use crate::kit::{self, Graph};
use crate::math::functions::ln;
use crate::math::number::square_root_of;
use crate::math::probability::hop;
use crate::phys::law::ideal_gas;
use crate::phys::thermal::boltzmann;
use crate::phys::{Ball, Measured, Molecules, Pressure};
use crate::units::*;
use crate::{
    AVOGADRO, Anchor, Axis, BOLTZMANN, GAS, Model, Observable, Param, Plot, Range, Row, Slider,
    Stage, Switch, Trace, ink,
};

/// The sliders, each in its unit.
const PUT_IN: Slider<count::Molecules> =
    Slider::new(0, Range::new("carbon dioxide", 60., 260., 200.).whole());
const TEMPERATURE: Slider<Kelvin> =
    Slider::new(1, Range::new("temperature", 260., 400., 300.).sym("T"));

pub const PARAMS: &[Param] = &[PUT_IN.param, TEMPERATURE.param];

/// Carbon dioxide's molar mass, g/mol (the kernel's daltons).
pub const MASS: f64 = 44.;
/// The chance a molecule meeting the water goes in.
pub const STICK: f64 = 0.5;
/// How often a dissolved molecule tries to leave, a picosecond, and its hold in the water,
/// J/mol: it leaves as often as the Boltzmann factor of the hold allows.
pub const TRIES: f64 = 1.;
pub const HOLD: f64 = 10_000.;
/// The time the dissolved amount takes to settle before it is read, ps; the window each
/// reading is a mean over, ps; the most readings kept.
pub const SETTLE: f64 = 150.;
pub const WINDOW: f64 = 120.;
const READINGS: usize = 400;
/// The kernel's picoseconds a second of the viewer's time.
const PACE: f64 = 100.;
/// The kernel's units: a momentum, a time, a length; one molecule; a nanometre a picosecond
/// in metres a second.
const MOMENTUM: Q<DaltonNanometrePerPicosecond> = Q::new(1.);
const PS: Q<Picosecond> = Q::new(1.);
const NM: Q<Nanometre> = Q::new(1.);
const MOLECULE: Q<MoleculeCount> = Q::new(1.);
const MOLECULES: Q<count::Molecules> = Q::new(1.);
const NM_PER_PS: f64 = 1000.;
const MPA: Q<Megapascal> = Q::new(1.);

/// One window's reading: the gas's push on the top wall, the molecules dissolved and those in
/// the gas, each its mean over the window.
#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub pressure: Q<Megapascal>,
    pub dissolved: Q<count::Molecules>,
    pub gas: Q<count::Molecules>,
}

/// A gas over water in pressure's box.
#[derive(Clone)]
pub struct Henry {
    pub p: Pressure,
    pub put_in: Q<count::Molecules>,
    /// Whether the water is there to take the gas in.
    pub water: bool,
    /// Each dissolved molecule's state (two-state's: 1 in the water) and where it is in the
    /// water, across the surface and down.
    states: Vec<f64>,
    places: Vec<[f64; 2]>,
    seed: u64,
    /// Since the box was filled or warmed; in the window now: the momentum the top wall was
    /// given, the time, and the dissolved and gas molecules summed over the time.
    since: Q<Picosecond>,
    pushed: Q<DaltonNanometrePerPicosecond>,
    span: Q<Picosecond>,
    held: Q<Picosecond>,
    afloat: Q<Picosecond>,
    pub readings: crate::Tape<Reading>,
}

impl Henry {
    pub fn new(seed: u64) -> Self {
        let mut h = Self {
            p: Pressure::new(seed),
            put_in: PUT_IN.start(),
            water: true,
            states: Vec::new(),
            places: Vec::new(),
            seed,
            since: PS * 0.,
            pushed: MOMENTUM * 0.,
            span: PS * 0.,
            held: PS * 0.,
            afloat: PS * 0.,
            readings: crate::Tape::new(READINGS),
        };
        h.fill();
        h
    }
    /// Every molecule in the gas again, none dissolved, each at the speed of the temperature
    /// (none moving while the motion is taken away).
    pub fn fill(&mut self) {
        let m = self.p.gas.mm();
        let n = self.put_in.value() as usize;
        m.balls = Molecules::new(self.seed, n, m.size, m.radius, MASS).balls;
        m.mass = [MASS; 2];
        self.p.speed_all();
        self.states.clear();
        self.places.clear();
        self.again();
    }
    /// Read again from now, once settled.
    fn again(&mut self) {
        self.since = PS * 0.;
        self.window();
        self.readings.clear();
    }
    fn window(&mut self) {
        self.pushed = MOMENTUM * 0.;
        self.span = PS * 0.;
        self.held = PS * 0.;
        self.afloat = PS * 0.;
    }
    /// The molecules dissolved: each one's state, added.
    pub fn dissolved(&self) -> Q<count::Molecules> {
        MOLECULES * self.states.iter().sum::<f64>()
    }
    /// One tick: the top wall's push counted; the molecules meeting the water hop in or not;
    /// the dissolved hop out or not, as often as the Boltzmann factor of their hold allows, and
    /// those that leave come up into the gas with the water's warmth; then the gas moves.
    pub fn tick(&mut self, h: crate::Dt) {
        let t = self.p.gas.temperature().value();
        let moving = self.p.moving;
        // The chance a dissolved molecule leaves in this tick.
        let leave = TRIES * h.s() * boltzmann(HOLD, GAS * t);
        // The spread of one component of a molecule's velocity at the water's warmth, nm/ps.
        let sigma = square_root_of(GAS * t / (MASS / 1000.)) / NM_PER_PS;
        let m = self.p.gas.mm();
        let (r, [lx, ly, lz]) = (m.radius, m.size);
        let Molecules { balls, dice, .. } = &mut *m;
        let mut stay = Vec::with_capacity(balls.len());
        for b in balls.drain(..) {
            if b.v[1] > 0. && b.p[1] + b.v[1] * h.s() > ly - r {
                self.pushed = self.pushed + MOMENTUM * (2. * MASS * b.v[1]);
            }
            if self.water && b.v[1] < 0. && b.p[1] + b.v[1] * h.s() < r {
                let s = hop(0., dice.unit(), STICK, leave);
                if s > 0.5 {
                    self.states.push(s);
                    self.places.push([b.p[0] / lx, dice.unit()]);
                    continue;
                }
            }
            stay.push(b);
        }
        let mut out = Vec::new();
        for (s, at) in self.states.iter_mut().zip(&self.places) {
            *s = hop(*s, dice.unit(), STICK, leave);
            if *s < 0.5 {
                out.push(at[0]);
            }
        }
        let kept: Vec<(f64, [f64; 2])> = self
            .states
            .iter()
            .zip(&self.places)
            .filter(|(s, _)| **s >= 0.5)
            .map(|(s, at)| (*s, *at))
            .collect();
        (self.states, self.places) = kept.into_iter().unzip();
        // Out of the water as a molecule leaves a warm wall: up at a speed met as often as it
        // is carried, across at the gas's spread.
        for x in out {
            let up = sigma * square_root_of(-2. * ln(1. - dice.unit()));
            let v = if moving {
                [sigma * dice.normal(), up, sigma * dice.normal()]
            } else {
                [0.; 3]
            };
            stay.push(Ball {
                p: [r + x * (lx - 2. * r), r, r + dice.unit() * (lz - 2. * r)],
                v,
                kind: 0,
                lit: 0.,
            });
        }
        *balls = stay;
        m.tick(h);
        let afloat = m.balls.len() as f64;
        let dt = PS * h.s();
        self.since = self.since + dt;
        if self.since.value() < SETTLE {
            self.window();
            return;
        }
        self.span = self.span + dt;
        self.held = self.held + dt * self.dissolved().value();
        self.afloat = self.afloat + dt * afloat;
        if self.span.value() >= WINDOW {
            let area = NM * (lx - 2. * r) * (NM * (lz - 2. * r));
            let span = self.span;
            self.readings.push(Reading {
                pressure: (self.pushed / (span * area)).to(),
                dissolved: MOLECULES * (self.held / span).value(),
                gas: MOLECULES * (self.afloat / span).value(),
            });
            self.window();
        }
    }
    /// Henry's law worked apart from the kinetic theory of the gas: a molecule meets the
    /// water as often as the pressure over √(2π m k T) a unit of its area, goes in one time in
    /// [`STICK`]'s, and leaves at [`TRIES`] e^(−[`HOLD`]/RT) a second, so the dissolved settle
    /// at k P, k = STICK A / (√(2π m k T) TRIES e^(−HOLD/RT)).
    pub fn law(&self, p: Q<Megapascal>) -> Q<count::Molecules> {
        let t = self.p.gas.temperature().value();
        let m = self.p.gas.m();
        let area = (m.size[0] - 2. * m.radius) * (m.size[2] - 2. * m.radius) * 1e-18;
        let kg = MASS / 1000. / AVOGADRO;
        let met = p.si() * area / (2. * std::f64::consts::PI * kg * BOLTZMANN * t).sqrt();
        let leaves = TRIES * 1e12 * (-HOLD / (GAS * t)).exp();
        MOLECULES * (STICK * met / leaves)
    }
    /// The ideal gas law's pressure of `n` molecules at the temperature set, worked apart.
    pub fn ideal(&self, n: Q<count::Molecules>) -> Q<Megapascal> {
        let m = self.p.gas.m();
        ideal_gas(MOLECULE * n.value(), self.p.gas.temperature(), m.space()).to()
    }
    fn mean<U: Unit + crate::units::Named>(v: impl Iterator<Item = Q<U>>) -> Q<U> {
        Self::mean_sd(v).0
    }
    /// The mean of readings, and the spread chance gives a mean of that many ([`Row::mean`]'s:
    /// none of fewer than two).
    fn mean_sd<U: Unit + crate::units::Named>(v: impl Iterator<Item = Q<U>>) -> (Q<U>, Q<U>) {
        let row = Row::mean("", &v.collect::<Vec<_>>()).row();
        let unit = Q::<U>::new(1.);
        (unit * row.value(), unit * row.sd().unwrap_or(0.))
    }
    /// The mean pressure measured and the dissolved by Henry's law at it.
    pub fn means(&self) -> (Q<Megapascal>, Q<count::Molecules>, Q<count::Molecules>) {
        let r = &self.readings;
        (
            Self::mean(r.iter().map(|x| x.pressure)),
            Self::mean(r.iter().map(|x| x.dissolved)),
            Self::mean(r.iter().map(|x| x.gas)),
        )
    }
}

impl Model for Henry {
    fn set(&mut self, values: &[f64]) {
        let (n, t) = (PUT_IN.read(values), TEMPERATURE.read(values));
        if self.p.retune(t) {
            self.again();
        }
        if n != self.put_in {
            self.put_in = n;
            self.fill();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.water {
            self.water = on;
            self.fill();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for h in crate::ticks(dt.at_most(0.1) * PACE, crate::step!(crate::phys::TICK)) {
            self.tick(h);
        }
        // The gas kept at the water's temperature as a whole (the vessel's walls hold it), so
        // its warmth does not wander with the few molecules it trades with the water.
        let t = self.p.gas.temperature().value();
        if self.p.moving {
            self.p.gas.mm().thermostat(t, None);
        }
        self.p.gas.read();
    }
    fn observables(&self) -> Vec<Observable> {
        let r = &self.readings;
        let (p, held, gas) = self.means();
        // The dissolved against Henry's law at the pressure measured: both measured, and a
        // molecule dissolved is one not in the gas, so their chance is read together, as each
        // window's dissolved less the law at its pressure.
        let (_, spread) = Self::mean_sd(r.iter().map(|x| x.dissolved - self.law(x.pressure)));
        let waiting = r.len() < 2;
        vec![
            // Hard spheres push a little more than an ideal gas (their own volume): judged as
            // a share, as pressure's own lid is.
            Row::new("pressure of the gas", p)
                .against(self.ideal(gas))
                .row()
                .waiting_if(waiting),
            Row::new("dissolved molecules", held)
                .against(self.law(p))
                .spread(spread)
                .row()
                .waiting_if(waiting),
            Row::new(
                "molecules in the gas",
                MOLECULES * self.p.gas.m().balls.len() as f64,
            )
            .row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let m = self.p.gas.m();
        let [lx, ly, _] = m.size;
        let (x0, x1, top, surface, bottom) = (0.42f32, 1.18f32, 0.1f32, 0.66f32, 0.93f32);
        kit::liquid(stage, [x0, surface], [x1, bottom], ink::COOL, 0.35);
        kit::glass(stage, [x0 - 0.01, top - 0.01], [x1 + 0.01, bottom + 0.01]);
        // The gas above the water, its floor the water's surface; each molecule where it is,
        // nearer ones larger.
        let mut order: Vec<&Ball> = m.balls.iter().collect();
        order.sort_by(|a, b| b.p[2].total_cmp(&a.p[2]));
        for b in order {
            let near = 1. - (b.p[2] / m.size[2].max(1e-9)) as f32;
            let at = [
                x0 + (x1 - x0) * (b.p[0] / lx) as f32,
                surface - (surface - top) * (b.p[1] / ly) as f32,
            ];
            stage.disc(at, 0.009 + 0.004 * near, ink::WARM, 0.4 + 0.6 * near, 0.2);
        }
        // The dissolved, in the water.
        for at in &self.places {
            let p = [
                x0 + 0.01 + (x1 - x0 - 0.02) * at[0] as f32,
                surface + 0.015 + (bottom - surface - 0.03) * at[1] as f32,
            ];
            stage.disc(p, 0.008, ink::WARM, 0.9, 0.2);
        }
        let (p, d, _) = self.means();
        kit::readout(
            stage,
            [(x0 + x1) / 2., top + 0.04],
            format!("{} MPa", crate::short(p.value())),
            ink::INK,
        );
        stage.tag(
            [x1 + 0.03, (surface + bottom) / 2.],
            format!("{} dissolved", crate::short(d.value())),
            ink::WARM,
            Anchor::Start,
        );
        stage.tag(
            [x1 + 0.03, (top + surface) / 2.],
            "CO₂",
            ink::WARM,
            Anchor::Start,
        );
        stage.tag(
            [x1 + 0.03, bottom - 0.02],
            "water",
            ink::COOL,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let top = self.ideal(PUT_IN.max()).value() * 1.1;
        let dots: Vec<(Q<Megapascal>, Q<count::Molecules>)> = self
            .readings
            .iter()
            .map(|x| (x.pressure, x.dissolved))
            .collect();
        Graph::<Megapascal, count::Molecules>::new(
            Axis::new("pressure of the gas", 0., top),
            Axis::new("dissolved", 0., self.law(MPA * top).value() * 1.1),
        )
        .law_named("Henry's law", |p| self.law(p))
        .measured("measured", Trace::Dots, dots, ink::WARM)
        .done()
    }
    fn poke(&mut self) {
        self.fill();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.38])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("pressure", &self.p)]
    }
    crate::inside!(p);
}

pub const LENS: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("henry"),
    params: PARAMS,
    switches: &[Switch::term("the water", &["dissolved molecules"]).after(30.)],
    inside: &[crate::Inside::new("pressure", 0, &["pressure of the gas"]).after(30.)],
    poke: Some("All back in the gas"),
    ..super::spine::lens_of("henry", "5A", |seed| Box::new(Henry::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    fn run(h: &mut Henry, seconds: f64) {
        for _ in 0..(seconds * 60.) as usize {
            h.step(crate::dt!(1. / 60.));
        }
    }

    #[test]
    fn the_dissolved_settle_at_henrys_law_of_the_pressure() {
        let mut h = Henry::new(3);
        run(&mut h, 30.);
        let (p, d, gas) = h.means();
        assert!(h.readings.len() >= 10, "{}", h.readings.len());
        // The gas pushes as the ideal gas law says of the molecules left in it.
        assert!(
            (p.value() / h.ideal(gas).value() - 1.).abs() < 0.08,
            "{p:?} {gas:?}"
        );
        assert!(
            (d.value() / h.law(p).value() - 1.).abs() < 0.15,
            "{d:?} {:?}",
            h.law(p)
        );
        // Every molecule is in the gas or the water.
        let all = h.p.gas.m().balls.len() + h.states.len();
        assert_eq!(all as f64, h.put_in.value());
    }

    #[test]
    fn henrys_constant_worked_apart_is_proportional_and_falls_with_warmth() {
        let mut h = Henry::new(1);
        let one = h.law(Q::new(0.1)).value();
        assert!((h.law(Q::new(0.3)).value() / one - 3.).abs() < 1e-9);
        // At 300 K: k = 0.5 · A / (√(2π m k T) · 10¹² e^(−10000/(R·300))).
        let a = 7.7 * 7.7 * 1e-18;
        let kg = 44e-3 / 6.022_140_76e23;
        let flux = 1e5 * a / (2. * std::f64::consts::PI * kg * 1.380_649e-23 * 300.).sqrt();
        let leaves = 1e12 * (-10_000f64 / (8.314_462_618 * 300.)).exp();
        assert!((one / (0.5 * flux / leaves) - 1.).abs() < 1e-6);
        h.set(&[200., 380.]);
        assert!(h.law(Q::new(0.1)).value() < one / 2.);
    }
}
