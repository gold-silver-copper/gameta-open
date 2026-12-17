//! A wire: its free electrons are walkers, knocked into a fresh direction at every
//! collision with the metal's ions; a voltage leans each fresh direction a little toward
//! one end. The current that comes of it is in proportion to the voltage (Ohm), and without
//! the collisions it is not: the electrons only speed up.

use crate::Switch;
use crate::algebra::{Build, Form, N};
use crate::kit::{self, Graph};
use crate::math::functions::along_line;
use crate::math::number::{ratio, square_root_of};
use crate::math::{Walk, Walkers};
use crate::phys::constants::{BOLTZMANN, ELECTRON_MASS, ELEMENTARY};
use crate::phys::electricity::{amperes, field_of_drop};
use crate::phys::nice;
use crate::units::count::{Electrons, Sites, Steps};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Tape, Trace, ink,
};

#[derive(Clone)]
pub struct Wire {
    pub walk: Walk,
    pub volts: Q<Volt>,
    /// The wire's length, counted in sites.
    pub length: Q<Sites>,
    pub collisions: bool,
    /// Without collisions: each electron's speed, the sites it goes a step.
    pub speed: Vec<Q<Sites>>,
    /// Steps since the voltage was set, and how far the electrons had gone then (their sum).
    pub ticks: u64,
    pub start: Q<Sites>,
    /// The walk's steps owed to the viewer's time.
    pub clock: Q<Steps>,
    pub current: Tape,
    /// The voltages tried and the current each carried.
    pub tried: Vec<(Q<Volt>, Q<Milliampere>)>,
}

/// The sliders: the voltage, the electrons in the wire, and its length in sites (a site a
/// free path long, below).
const VOLTAGE: Slider<Volt> = Slider::new(0, Range::new("voltage", 0., 6., 4.).sym("V"));
const ELECTRONS: Slider<Electrons> =
    Slider::new(1, Range::new("electrons", 100., 600., 300.).whole());
const SITES: Slider<Sites> = Slider::new(
    2,
    Range::new("sites along the wire", 100., 400., 200.)
        .whole()
        .sym("L"),
);

pub const WIRE_PARAMS: &[Param] = &[VOLTAGE.param, ELECTRONS.param, SITES.param];

/// The walk's scales, as in Drude's picture of a metal: a step is the time between two
/// collisions; between them an electron goes at the thermal speed √(3kT/m) of the room
/// (Drude's), so a site, the way it goes, is that speed times the step.
pub const WIRE_STEP: Q<Femtosecond> = Q::new(25.);
const ROOM: Q<Kelvin> = Q::new(300.);

/// A site of the walk: the thermal speed at room warmth, √(3kT/m) by roots' own law, times
/// the step, 2.92 nm.
pub fn wire_site() -> Q<Nanometre> {
    let speed =
        Q::<MetrePerSecond>::from_si(square_root_of((BOLTZMANN * ROOM * 3. / ELECTRON_MASS).si()));
    (speed * WIRE_STEP.to::<Second>()).to()
}

/// [`wire_site`] worked out apart, for the law the rows are held to.
fn site_apart() -> Q<Nanometre> {
    ((BOLTZMANN * ROOM * 3. / ELECTRON_MASS).sqrt() * WIRE_STEP.to::<Second>()).to()
}

/// One of each count, the unit a number of the walk is read in.
const SITE: Q<Sites> = Q::new(1.);
const STEP: Q<Steps> = Q::new(1.);
const VOLT: Q<Volt> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);

/// A current of `per_step` electrons a step through a cross-section.
pub fn wire_amperes(per_step: f64) -> Q<Milliampere> {
    (ELEMENTARY * per_step / WIRE_STEP.to::<Second>()).to()
}

/// A resistance of `r` volts for each electron a step.
pub fn wire_ohms(r: f64) -> Q<Kiloohm> {
    (VOLT * r * WIRE_STEP.to::<Second>() / ELEMENTARY).to()
}

/// `steps` of the walk as time.
pub fn wire_time(steps: f64) -> Q<Picosecond> {
    (WIRE_STEP * steps).to()
}

/// Drude: a field E = V / L pushes an electron e E τ / m faster in the step τ it goes
/// between collisions, so it drifts e E τ² / m a step: this, in sites, for each volt across
/// a wire `sites` long.
/// The field is the potential's even fall along the wire, by its own law.
pub fn drift_per_volt(sites: f64) -> f64 {
    let site = wire_site().to::<Metre>();
    drift_in(field_of_drop(VOLT, site * sites.max(1.)), site)
}

/// [`drift_per_volt`] worked out apart, for the law the rows are held to.
fn drift_apart(sites: f64) -> f64 {
    let site = site_apart().to::<Metre>();
    drift_in((VOLT / (site * sites.max(1.))).to(), site)
}

/// The drift a step in the field `field`, in sites `site` long.
fn drift_in(field: Q<VoltPerMetre>, site: Q<Metre>) -> f64 {
    let tau = WIRE_STEP.to::<Second>();
    let drift: Q<Metre> = (ELEMENTARY * field * tau * tau / ELECTRON_MASS).to();
    let per_site: Q<Pure> = (drift / site).to();
    per_site.value()
}

/// The current measured, `per_step` electrons a step through a cross-section, by the
/// current's own law (a second's electrons, each its charge).
pub fn wire_current(per_step: f64) -> Q<Milliampere> {
    amperes((ONE * per_step / WIRE_STEP.to::<Second>()).to()).to()
}

/// How far `volts` across a wire `sites` long lean a fresh direction: the chance of a step
/// toward the far end is ½ + this, half the drift a step (each step a site either way).
pub fn lean(volts: Q<Volt>, sites: f64) -> f64 {
    (volts.value() * drift_per_volt(sites) / 2.).clamp(-0.45, 0.45)
}
/// Electrons a site of a wire of the Ohm lens's metal as it starts (300 in 200 sites): the
/// wires that hold it are cut from that metal, so a longer one holds more.
pub const WIRE_DENSITY: f64 = 1.5;
/// Steps a second of the viewer's time.
pub const RATE: f64 = 240.;

impl Wire {
    pub fn new(seed: u64) -> Self {
        let mut walk = Walk::new(Walkers::new(seed, 300, false, 1., 0));
        walk.free = false;
        let mut w = Self {
            walk,
            volts: VOLTAGE.start(),
            length: SITES.start(),
            collisions: true,
            speed: vec![SITE * 0.; 300],
            ticks: 0,
            start: SITE * 0.,
            clock: STEP * 0.,
            current: Tape::new(600),
            tried: Vec::new(),
        };
        w.spread();
        w
    }
    /// The electrons spread evenly along the wire, the count started afresh.
    pub fn spread(&mut self) {
        let n = self.walk.walkers.pos.len();
        for (i, p) in self.walk.walkers.pos.iter_mut().enumerate() {
            *p = [
                (i as f64 * self.length.value() / n.max(1) as f64).floor(),
                0.,
            ];
        }
        self.speed = vec![SITE * 0.; n];
        self.again();
    }
    pub fn again(&mut self) {
        self.clock = STEP * 0.;
        self.ticks = 0;
        self.start = self.gone();
        self.current.clear();
        self.walk.walkers.right = 0.5 + lean(self.volts, self.length.value());
    }
    /// How far all the electrons together have gone along the wire, in sites: a holder
    /// reads the current over any stretch of time from its change.
    pub fn gone(&self) -> Q<Sites> {
        SITE * self.walk.walkers.pos.iter().map(|p| p[0]).sum::<f64>()
    }
    /// The voltage across it changed by a holder as it runs, without starting the count afresh.
    pub fn lean(&mut self, volts: Q<Volt>) {
        self.volts = volts.max(VOLT * 0.).min(VOLT * 10.);
        self.walk.walkers.right = 0.5 + lean(self.volts, self.length.value());
    }
    /// One step: with collisions every electron takes a fresh, leaning direction; without,
    /// each keeps its speed and the voltage adds to it.
    pub fn tick(&mut self) {
        if self.collisions {
            self.walk.walkers.step_all();
        } else {
            let push = SITE * (2. * lean(self.volts, self.length.value()));
            for (p, v) in self.walk.walkers.pos.iter_mut().zip(&mut self.speed) {
                *v = *v + push;
                p[0] += v.value();
            }
            self.walk.walkers.steps += 1;
        }
        self.ticks += 1;
    }
    /// Electrons through any cross-section a step, measured: how far they all went, over the
    /// wire's length, over the steps.
    pub fn measured(&self) -> f64 {
        let lengths = ratio((self.gone() - self.start).value(), self.length.value());
        lengths / self.ticks.max(1) as f64
    }
    /// The wire's resistance from the walk: V over the current a leaning walk carries, its
    /// electrons a site N / L times the drift a step, V a step per electron.
    pub fn resistance(&self) -> f64 {
        let n = self.walk.walkers.pos.len() as f64;
        self.length.value() / (n * drift_apart(self.length.value()))
    }
    /// Ohm: I = V / R.
    pub fn law(&self) -> f64 {
        self.volts.value() / self.resistance()
    }
}

impl Wire {
    /// The wire magnified over `min`..`max`: the metal's ions in rows, every `every`-th free
    /// electron where the model has it along the wire (wrapped), its height its own.
    pub fn draw_wire(
        &self,
        stage: &mut Stage,
        min: [f32; 2],
        max: [f32; 2],
        c: crate::Rgb,
        every: usize,
    ) {
        let (w, h) = (max[0] - min[0], max[1] - min[1]);
        stage.rect(min, max, h * 0.3, kit::shade(ink::WALL, 0.2), 0.9, 0.);
        kit::outline(
            stage,
            min,
            max,
            kit::pen::HAIR,
            kit::light(ink::WALL, 0.3),
            0.8,
        );
        let cols = (w / 0.045).floor().max(1.) as usize;
        for k in 0..cols {
            for r in 0..3 {
                let at = [
                    min[0] + (k as f32 + 0.5) * w / cols as f32,
                    min[1] + h * (0.2 + 0.3 * r as f32),
                ];
                stage.disc(at, h * 0.06, kit::shade(ink::MUTED, 0.45), 1., 0.);
                stage.ring(at, h * 0.06, 0.002, ink::MUTED, 0.6, 0.);
            }
        }
        let l = self.length.value().max(1.);
        for (i, p) in self
            .walk
            .walkers
            .pos
            .iter()
            .enumerate()
            .step_by(every.max(1))
        {
            let f = (p[0].rem_euclid(l) / l) as f32;
            let k = ((i * 7919 + 3) % 1000) as f32 / 1000.;
            stage.disc(
                [min[0] + f * w, min[1] + h * (0.08 + 0.84 * k)],
                0.0055,
                c,
                0.95,
                0.6,
            );
        }
    }
    /// An ammeter at `at` reading the current measured, up to `full` electrons a step; a
    /// gold tick at Ohm's law.
    pub fn ammeter(&self, at: [f32; 2], full: f64) -> kit::Dial {
        let (now, law) = (wire_amperes(self.measured()), wire_amperes(self.law()));
        kit::Dial::of((at, 0.085), wire_amperes(full), now, Some(law), ink::COOL).named("mA")
    }
    /// A voltmeter at `at` reading the voltage across the wire.
    pub fn voltmeter(&self, at: [f32; 2]) -> kit::Dial {
        let most = Q::<crate::units::Volt>::new(10.);
        kit::Dial::of((at, 0.085), most, self.volts, None, ink::GOLD).named("V")
    }
}

/// The circuit's copper from the left end of what it feeds at `a` round under to the battery
/// at height `low` and back up to `b`, glowing as `flow` (0 to 1) of the most current.
pub fn circuit_loop(stage: &mut Stage, a: [f32; 2], b: [f32; 2], low: f32, flow: f32) {
    let pts = [a, [0.12, a[1]], [0.12, low], [0.62, low]];
    let back = [[0.98, low], [1.48, low], [1.48, b[1]], b];
    for p in [&pts[..], &back[..]] {
        stage.path(p, kit::pen::LINE, kit::shade(ink::GOLD, 0.25), 1., 0.);
        if flow > 0.01 {
            kit::glow_path(stage, p, kit::pen::FINE, ink::GOLD, 0.6 * flow);
        }
    }
}

/// An arrow over a wire at `at` the way its electrons drift (right when `current` is
/// positive), labelled; none when they do not.
pub fn drift(stage: &mut Stage, at: [f32; 2], current: f64) {
    if current.abs() < 1e-3 {
        return;
    }
    let d = 0.08f32.copysign(current as f32);
    kit::push(stage, [at[0] - d, at[1]], [2. * d, 0.], ink::COOL);
    stage.tag(
        [at[0], at[1] - 0.035],
        "electrons drift",
        ink::COOL,
        Anchor::Middle,
    );
}

impl Model for Wire {
    fn set(&mut self, values: &[f64]) {
        let v = VOLTAGE.read(values);
        let n = ELECTRONS.read(values).value() as usize;
        let l = SITES.read(values);
        if n != self.walk.walkers.pos.len() || l != self.length {
            self.walk.walkers.pos = vec![[0.; 2]; n];
            self.length = l;
            self.tried.clear();
            self.spread();
        }
        if v != self.volts {
            self.volts = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.collisions {
            self.collisions = on;
            self.tried.clear();
            self.spread();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.clock = self.clock + STEP * (dt.at_most(0.1).s() * RATE);
        while self.clock >= STEP {
            self.clock = self.clock - STEP;
            self.tick();
        }
        if self.ticks > 0 {
            self.current
                .push_timed([self.ticks as f64, self.measured()]);
        }
        if self.ticks > 400 {
            let (v, i) = (self.volts, wire_amperes(self.measured()));
            self.tried.retain(|q| (q.0 - v).abs() > VOLT * 0.1);
            self.tried.push((v, i));
        }
        if self.ticks > 4000 {
            self.spread();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let current = Row::new("current", wire_current(self.measured()))
            .against(wire_amperes(self.law()))
            .row();
        let mut out = vec![
            // No step counted since the count was started: nothing measured yet.
            if self.ticks == 0 {
                current.waiting()
            } else {
                current
            },
            Row::new("time", wire_time(self.ticks as f64)).row(),
        ];
        if self.ticks > 0 {
            // Ohm's law is a line through nothing: the current for this voltage along it, a
            // slope of 1/R, against the current measured.
            let along = along_line(0., 1. / self.resistance(), self.volts.value());
            out.push(
                Row::new("current, along Ohm's line", wire_amperes(along))
                    .against(wire_current(self.measured()))
                    .row(),
            );
        }
        if self.volts > VOLT * 0. && self.ticks > 400 {
            out.push(
                Row::new(
                    "V / I",
                    wire_ohms(ratio(self.volts.value(), self.measured().max(1e-12))),
                )
                .against(wire_ohms(self.resistance()))
                .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The wire, magnified: the metal's ions in rows and each free electron where the
        // model has it along the wire (wrapped); round it the circuit: the battery (its +
        // end where the electrons lean to), an ammeter in the loop reading the current the
        // model measures (a gold tick at Ohm's), a voltmeter across the wire.
        let (x0, x1, y) = (0.24f32, 1.36f32, 0.3f32);
        let full = nice(VOLTAGE.max().value() / self.resistance() * 1.3);
        let flow = (self.measured() / full).clamp(0., 1.) as f32;
        circuit_loop(stage, [x0, y], [x1, y], 0.82, flow);
        kit::Battery {
            from: [0.62, 0.82],
            to: [0.98, 0.82],
            volts: self.volts.value(),
        }
        .draw(stage);
        self.draw_wire(stage, [x0, y - 0.11], [x1, y + 0.11], ink::COOL, 1);
        self.ammeter([0.12, 0.56], full).draw(stage);
        let volt = self.voltmeter([0.8, 0.6]);
        for x in [x0 + 0.02, x1 - 0.02] {
            stage.line(
                [x, y + 0.11],
                [volt.at[0], volt.at[1] - 0.09],
                kit::pen::HAIR,
                ink::DIM,
                0.8,
                0.,
            );
        }
        volt.draw(stage);
        drift(stage, [0.8, y - 0.15], self.measured());
        let long: Q<Micrometre> = (wire_site() * self.length.value()).to();
        kit::note(
            stage,
            format!(
                "{} free electrons in {} µm of wire; {}",
                self.walk.walkers.pos.len(),
                crate::short(long.value()),
                if self.collisions {
                    "each collision a fresh direction"
                } else {
                    "no collisions"
                }
            ),
        );
    }
    fn plot(&self) -> Plot {
        let r = self.resistance();
        let most = VOLTAGE.max().value();
        let top = wire_amperes(most / r * 1.3).value();
        let mut g = Graph::<Volt, Milliampere>::new(
            Axis::new("voltage", 0., most),
            Axis::new("current", 0., top.max(1e-12)),
        )
        .law(move |v| wire_amperes(v.value() / r))
        .measured(
            "measured",
            Trace::Dots,
            self.tried.iter().copied(),
            ink::COOL,
        );
        if let Some(last) = self.current.last() {
            g = g.now((self.volts, wire_amperes(last[1])), ink::GOLD);
        }
        g.done()
    }
    fn poke(&mut self) {
        self.tried.clear();
        self.spread();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.78, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("random-walk", &self.walk)]
    }
    crate::inside!(walk);
}

type Vd = <Volt as Unit>::D;
type Rd = <Ohm as Unit>::D;
type Id = <Ampere as Unit>::D;

/// Ohm's law: the current `v` drives through `r`, I = V/R.
fn driven<'b>(v: N<'b, Vd>, r: N<'b, Rd>) -> N<'b, Id> {
    v / r
}

/// Ohm's law the other way: the voltage the current `i` drops across `r`, V = I·R.
fn dropped<'b, T: Unit>(b: &'b Build<T>, i: N<'b, Id>, r: N<'b, Rd>) -> N<'b, Vd> {
    b.mul(i, r)
}

/// Ohm's law, as a part of another lens's form: the current I = V/R the voltage `v` drives
/// through the resistance `r`, marked there as this lens.
pub fn ohm_current<'b, T: Unit>(b: &'b Build<T>, v: N<'b, Vd>, r: N<'b, Rd>) -> N<'b, Id> {
    b.entry("ohm", || {
        let i = driven(v, r);
        b.mark(i, "Ohm's law", 0., Some("ohm"));
        i
    })
}

/// Ohm's law, as a part of another lens's form: the voltage V = I·R the current `i` drops
/// across the resistance `r`, marked there as this lens.
pub fn ohm_drop<'b, T: Unit>(b: &'b Build<T>, i: N<'b, Id>, r: N<'b, Rd>) -> N<'b, Vd> {
    b.entry("ohm", || {
        let v = dropped(b, i, r);
        b.mark(v, "Ohm's law", 0., Some("ohm"));
        v
    })
}

/// [`ohm_current`] and [`ohm_drop`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let r = b.constant::<Ohm>(10., "R");
    ohm_current(&b, b.constant::<Volt>(2., "V"), r);
    ohm_drop(&b, b.constant::<Ampere>(0.2, "I"), r);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("ohm");

/// Ohm's law, as a law called: the current the voltage `v` drives through the resistance `r`.
pub fn current_through(v: Q<Volt>, r: Q<Ohm>) -> Q<Ampere> {
    LAW.gives((v / r).to())
}

pub const OHM: Lens = Lens {
    scale: Some(-9),
    formula: Some("resistance"),
    params: WIRE_PARAMS,
    switches: &[Switch::part(
        "collisions",
        "random-walk",
        &["current", "V / I"],
    )],
    offer: Some(offered),
    poke: Some("Count again"),
    ..crate::phys::spine::lens_of("ohm", "4C", |seed| Box::new(Wire::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A step of no time keeps no more of the current measured.
    #[test]
    fn a_step_of_no_time_keeps_no_more_of_the_current() {
        let mut w = Wire::new(1);
        for _ in 0..30 {
            w.step(crate::dt!(1. / 60.));
        }
        let n = w.current.len();
        w.step(crate::dt!(0.));
        assert_eq!(w.current.len(), n);
    }

    #[test]
    fn the_circuits_meters_read_what_their_models_measure() {
        use crate::phys::{InSeries, Induction, Parallel, RC_PARAMS, RC_SPEC};
        use crate::short;
        let shows = |m: &dyn Model, text: String| {
            let mut stage = Stage::default();
            m.draw(&mut stage);
            stage.tags.iter().any(|t| t.text == text)
        };
        let mut w = Wire::new(3);
        let mut s = InSeries::new(2);
        let mut p = Parallel::new(4);
        let mut c = crate::algebra::Algebra::new(&RC_SPEC, RC_PARAMS);
        let mut i = Induction::new();
        for _ in 0..25 {
            for m in [&mut w as &mut dyn Model, &mut s, &mut p, &mut c, &mut i] {
                m.step(crate::dt!(0.1));
            }
        }
        assert!(shows(
            &w,
            format!("{} mA", short(wire_amperes(w.measured()).value()))
        ));
        assert!(shows(&w, format!("{} V", short(w.volts.value()))));
        assert!(shows(&s, format!("{} V", short(s.across.value()))));
        assert!(shows(
            &s,
            format!("{} mA", short(wire_amperes(s.flows().0).value()))
        ));
        for m in [p.a.measured(), p.b.measured(), p.measured()] {
            assert!(shows(&p, format!("{} mA", short(wire_amperes(m).value()))));
        }
        let current = c.run.q(crate::algebra::Letter::<Milliampere>::new("I"));
        assert!(shows(&c, format!("{} mA", short(current.value()))));
        assert!(shows(&c, format!("{} V", short(c.run.get("v")))));
        assert!(shows(
            &i,
            format!("{} mV", short(i.emf.to::<Millivolt>().value()))
        ));
    }

    /// Drude: across 4 V and 200 sites of 2.92 nm (the thermal speed at 300 K,
    /// √(3kT/m) = 116 793 m/s, times τ = 25 fs), the field is E = 4 V / 584 nm =
    /// 6.85 MV/m and an electron drifts eEτ²/m = 0.753 nm a step, 0.2579 sites: the
    /// lean's 2·right − 1. (The walk's lean was 0.02 a volt whatever the length: 0.16.)
    /// At one density of electrons a wire twice as long is twice the resistance, R = ρL/A
    /// (it was the same: the drift did not fall with the field).
    #[test]
    fn electrons_drift_as_drude_says_and_a_longer_wire_resists_more() {
        let w = Wire::new(3);
        let drift = 2. * w.walk.walkers.right - 1.;
        assert!((drift - 0.2579).abs() < 1e-3, "{drift}");
        let mut long = Wire::new(3);
        long.set(&[4., 600., 400.]);
        assert!(
            (long.resistance() / w.resistance() - 2.).abs() < 1e-9,
            "{}",
            long.resistance() / w.resistance()
        );
    }

    #[test]
    fn current_is_in_proportion_to_voltage_with_collisions_and_runs_away_without() {
        for v in [2., 5.] {
            let mut w = Wire::new(3);
            w.set(&[v, 300., 200.]);
            for _ in 0..3000 {
                w.tick();
            }
            assert!(
                (w.measured() / w.law() - 1.).abs() < 0.1,
                "{v}: {}",
                w.measured()
            );
        }
        let mut free = Wire::new(3);
        free.switch(0, false);
        for _ in 0..200 {
            free.tick();
        }
        let early = free.measured();
        for _ in 0..200 {
            free.tick();
        }
        assert!(
            free.measured() > 1.8 * early && early > free.law(),
            "{early}"
        );
    }
}
