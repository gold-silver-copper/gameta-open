//! Dalton's law of partial pressures: two gases in one box, each pushing on the lid as if it
//! were alone. The box is pressure's own (held, its molecules gas-speeds'); each atom that
//! meets the lid gives it twice its momentum across, counted by its gas; the pushes are read
//! over windows of a few picoseconds, their means and their spread of chance.

use crate::kit::{self, Graph};
use crate::math::number::square_root_of;
use crate::phys::law::ideal_gas;
use crate::phys::{Measured, Molecules, Pressure};
use crate::units::*;
use crate::{
    Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Switch, Trace, ink,
};

/// The sliders, each in its unit.
const FIRST: Slider<count::Atoms> =
    Slider::new(0, Range::new("helium", 10., 150., 100.).whole().sym("n_A"));
const SECOND: Slider<count::Atoms> =
    Slider::new(1, Range::new("argon", 10., 110., 50.).whole().sym("n_B"));
const TEMPERATURE: Slider<Kelvin> =
    Slider::new(2, Range::new("temperature", 150., 600., 300.).sym("T"));

pub const PARAMS: &[Param] = &[FIRST.param, SECOND.param, TEMPERATURE.param];

/// The two gases' molar masses, g/mol (the kernel's daltons): helium and argon.
pub const MASSES: [f64; 2] = [4., 40.];
/// The window the pushes are read over, ps, and the most windows kept.
pub const WINDOW: f64 = 2.;
const WINDOWS: usize = 1500;
/// The windows read before their mean is a measure.
const MEASURED: usize = 30;
/// The kernel's units: a momentum, a time, a length; one molecule; a pure number.
const MOMENTUM: Q<DaltonNanometrePerPicosecond> = Q::new(1.);
const PS: Q<Picosecond> = Q::new(1.);
const NM: Q<Nanometre> = Q::new(1.);
const MOLECULE: Q<MoleculeCount> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);

/// Two gases in pressure's box.
#[derive(Clone)]
pub struct Partial {
    pub p: Pressure,
    /// The atoms of each gas asked for.
    pub atoms: [Q<count::Atoms>; 2],
    /// Whether the second gas is in the box.
    pub second: bool,
    seed: u64,
    /// The momentum each gas has given the lid in the window now, and the window's time.
    window: [Q<DaltonNanometrePerPicosecond>; 2],
    span: Q<Picosecond>,
    /// Each gas's push on the lid in each window read since the box was filled.
    pub pushes: crate::Tape<[Q<Megapascal>; 2]>,
}

/// The ideal gas's pressure of `n` molecules at `t` in `v`: the law worked apart.
fn alone(n: f64, t: Q<Kelvin>, v: Q<CubicNanometre>) -> Q<Megapascal> {
    ideal_gas(MOLECULE * n, t, v).to()
}

impl Partial {
    pub fn new(seed: u64) -> Self {
        let mut s = Self {
            p: Pressure::new(seed),
            atoms: [FIRST.start(), SECOND.start()],
            second: true,
            seed,
            window: [MOMENTUM * 0.; 2],
            span: PS * 0.,
            pushes: crate::Tape::new(WINDOWS),
        };
        s.fill();
        s
    }
    /// The box filled again: each gas's atoms on a lattice, mixed in turn, each at the speed
    /// of the temperature for its mass (none moving while the motion is taken away).
    pub fn fill(&mut self) {
        let m = self.p.gas.mm();
        let [a, b] = self.atoms.map(|n| n.value() as usize);
        let b = if self.second { b } else { 0 };
        let all = (a + b).max(1);
        let fresh = Molecules::new(self.seed, a + b, m.size, m.radius, MASSES[0]);
        m.balls = fresh.balls;
        for (i, ball) in m.balls.iter_mut().enumerate() {
            ball.kind = usize::from((i + 1) * b / all > i * b / all);
        }
        m.mass = MASSES;
        self.p.speed_all();
        self.clear();
    }
    /// The pushes read again from now.
    fn clear(&mut self) {
        self.window = [MOMENTUM * 0.; 2];
        self.span = PS * 0.;
        self.pushes.clear();
    }
    /// One tick of the box: each atom that meets the lid in it gives the lid twice its momentum
    /// across, to its gas's count.
    pub fn tick(&mut self, h: crate::Dt) {
        let m = self.p.gas.mm();
        let hi = m.size[0] - m.radius;
        for b in &m.balls {
            if b.v[0] > 0. && b.p[0] + b.v[0] * h.s() > hi {
                let mass = MASSES.get(b.kind).copied().unwrap_or(1.);
                if let Some(w) = self.window.get_mut(b.kind) {
                    *w = *w + MOMENTUM * (2. * mass * b.v[0]);
                }
            }
        }
        m.tick(h);
        self.span = self.span + PS * h.s();
        if self.span.value() >= WINDOW {
            let m = self.p.gas.m();
            let area = NM * (m.size[1] - 2. * m.radius) * (NM * (m.size[2] - 2. * m.radius));
            let span = self.span;
            self.pushes
                .push(self.window.map(|w| (w / (span * area)).to::<Megapascal>()));
            self.window = [MOMENTUM * 0.; 2];
            self.span = PS * 0.;
        }
    }
    /// Each gas's pushes, one a window.
    fn each(&self, k: usize) -> Vec<Q<Megapascal>> {
        self.pushes
            .iter()
            .map(|w| w.get(k).copied().unwrap_or(MPA0))
            .collect()
    }
    fn total(&self) -> Vec<Q<Megapascal>> {
        self.pushes.iter().map(|[a, b]| *a + *b).collect()
    }
    /// The ideal gas law's pressure of `n` atoms alone in the box at the temperature set.
    pub fn law(&self, n: f64) -> Q<Megapascal> {
        let m = self.p.gas.m();
        alone(n, self.p.gas.temperature(), m.space())
    }
    /// Each gas's pressure alone and both together, by the law.
    pub fn laws(&self) -> [Q<Megapascal>; 3] {
        let [a, b] = self.atoms.map(|n| self.law(n.value()));
        [a, b, a + b]
    }
    /// The mean of each gas's pushes and of both, measured.
    pub fn measured(&self) -> [Q<Megapascal>; 3] {
        [self.each(0), self.each(1), self.total()]
            .map(|v| v.iter().fold(MPA0, |s, q| s + *q) / v.len().max(1) as f64)
    }
    /// Helium's share of the push, its mean over both means, with the spread chance gives it
    /// from each mean's own ([`Row::mean`]'s; each window's pushes independent).
    pub fn share(&self) -> (Q<Pure>, Q<Pure>) {
        let [(a, sa), (b, sb)] = [0, 1].map(|k| {
            let row = Row::mean("", &self.each(k)).row();
            (row.value(), row.sd().unwrap_or(0.))
        });
        let all = (a + b).max(1e-12);
        let sd = square_root_of(b * b * sa * sa + a * a * sb * sb) / (all * all);
        (ONE * (a / all), ONE * sd)
    }
}

/// No pressure.
const MPA0: Q<Megapascal> = Q::new(0.);

impl Model for Partial {
    fn set(&mut self, values: &[f64]) {
        let atoms = [FIRST.read(values), SECOND.read(values)];
        let t = TEMPERATURE.read(values);
        if self.p.retune(t) {
            self.clear();
        }
        if atoms != self.atoms {
            self.atoms = atoms;
            self.fill();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.second {
            self.second = on;
            self.fill();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for h in crate::ticks(dt.at_most(0.1) * 18., crate::step!(crate::phys::TICK)) {
            self.tick(h);
        }
        self.p.gas.read();
    }
    fn observables(&self) -> Vec<Observable> {
        let [la, lb, lt] = self.laws();
        let [a, b] = self.atoms.map(|n| n.value());
        let (share, sd) = self.share();
        // Each mean's spread is read from its windows' own scatter: a bell about the mean once
        // some thirty windows are in (the usual rule for a sample's mean), fewer and it is no
        // measure yet.
        let waiting = self.pushes.len() < MEASURED;
        let rows = [
            Row::mean("total pressure", &self.total()).against(lt).row(),
            Row::mean("helium's pressure", &self.each(0))
                .against(la)
                .row(),
            Row::mean("argon's pressure", &self.each(1))
                .against(lb)
                .row(),
            Row::new("helium's share of the pressure", share)
                .against(ONE * (a / (a + b)))
                .spread(sd)
                .row(),
        ];
        rows.into_iter().map(|r| r.waiting_if(waiting)).collect()
    }
    fn draw(&self, stage: &mut Stage) {
        let m = self.p.gas.m();
        m.draw_box(stage, 0.105, |b, _| {
            if b.kind == 0 { ink::COOL } else { ink::WARM }
        });
        let [a, b, t] = self.measured();
        for (i, (name, q, c)) in [
            ("helium", a, ink::COOL),
            ("argon", b, ink::WARM),
            ("total", t, ink::INK),
        ]
        .into_iter()
        .enumerate()
        {
            stage.tag(
                [1.54, 0.12 + 0.05 * i as f32],
                format!("{name} {} MPa", crate::short(q.value())),
                c,
                Anchor::End,
            );
        }
        kit::note(stage, "blue helium, orange argon");
    }
    fn plot(&self) -> Plot {
        let [la, lb, lt] = self.laws();
        let [ma, mb, mt] = self.measured();
        let [a, b] = self.atoms;
        let top = self.law(270.).value();
        Graph::<count::Atoms, Megapascal>::new(
            Axis::new("gas", 0., 270.),
            Axis::new("pressure", 0., top * 1.1),
        )
        .law(|n| self.law(n.value()))
        .law_dots("each alone", [(a, la), (b, lb), (a + b, lt)])
        .measured(
            "measured",
            Trace::Dots,
            [(a, ma), (b, mb), (a + b, mt)],
            ink::WARM,
        )
        .done()
    }
    fn poke(&mut self) {
        self.fill();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.55])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("pressure", &self.p)]
    }
    /// The box in three dimensions, each atom where the model has it (helium blue, argon
    /// orange), and each gas's push on the lid as measured.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let m = self.p.gas.m();
        let mut s = super::box3d::solid(
            m,
            |b| (if b.kind == 0 { 2. } else { 3. }, 0.),
            &[],
            0.,
            super::box3d::view(false),
        );
        let lid = super::box3d::place(m, [m.size[0], m.size[1] / 2., m.size[2] / 2.]);
        s.label([lid[0] + 0.1, lid[1], lid[2]], "lid", ink::GOLD);
        let [a, b, t] = self.measured();
        s.flat.tag(
            [0.06, 0.07],
            format!("helium {} MPa", crate::short(a.value())),
            ink::COOL,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.12],
            format!("argon {} MPa", crate::short(b.value())),
            ink::WARM,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.17],
            format!("total {} MPa", crate::short(t.value())),
            ink::INK,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0., 0.])];
        Some(s)
    }
    crate::inside!(p);
}

pub const LENS: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("dalton-partial-pressure"),
    params: PARAMS,
    switches: &[Switch::term("the argon", &["total pressure"]).after(30.)],
    inside: &[
        crate::Inside::new("pressure", 0, &["total pressure", "helium's pressure"]).after(30.),
    ],
    poke: Some("Fill again"),
    ..super::spine::lens_of("partial-pressures", "4B", |seed| {
        Box::new(Partial::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    fn run(p: &mut Partial, seconds: f64) {
        for _ in 0..(seconds * 60.) as usize {
            p.step(crate::dt!(1. / 60.));
        }
    }

    #[test]
    fn each_gas_pushes_as_if_alone_and_the_pushes_add() {
        let mut p = Partial::new(3);
        run(&mut p, 40.);
        let [la, lb, lt] = p.laws();
        let [ma, mb, mt] = p.measured();
        // The law worked apart: 100 and 50 atoms at 300 K in (8 − 0.3)³ nm³, n k T / V.
        let v = 7.7f64.powi(3) * 1e-27;
        let k = 1.380_649e-23;
        assert!((la.value() - 100. * k * 300. / v / 1e6).abs() < 1e-9);
        assert!((lt.value() - 150. * k * 300. / v / 1e6).abs() < 1e-9);
        for (m, l) in [(ma, la), (mb, lb), (mt, lt)] {
            assert!((m.value() / l.value() - 1.).abs() < 0.06, "{m:?} {l:?}");
        }
        // Dalton: the share of the push is the share of the atoms (the mole fraction).
        let (share, sd) = p.share();
        assert!(
            (share.value() - 2. / 3.).abs() < 3. * sd.value().max(0.005),
            "{share:?} {sd:?}"
        );
    }

    #[test]
    fn the_argon_taken_away_leaves_the_helium_pushing_alone() {
        let mut p = Partial::new(5);
        p.switch(0, false);
        run(&mut p, 30.);
        let [la, _, lt] = p.laws();
        let [ma, mb, mt] = p.measured();
        assert_eq!(mb.value(), 0.);
        assert!((mt.value() / la.value() - 1.).abs() < 0.06);
        assert!(mt.value() < lt.value() * 0.8);
        assert_eq!(ma, mt);
    }

    #[test]
    fn the_pushes_need_the_motion() {
        let mut p = Partial::new(7);
        assert!(crate::change_inside(
            &mut p,
            &[0],
            crate::Change::Switch {
                index: 0,
                on: false
            }
        ));
        run(&mut p, 10.);
        assert_eq!(p.measured()[2].value(), 0.);
    }
}
