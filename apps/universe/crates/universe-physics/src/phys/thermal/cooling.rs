//! A hot block cooling through a bar: heat walks along the bar (Fick's walkers), and the
//! block's warmth above the cold end falls as e^(−t/τ), τ = C L / (k A).

use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::calculus::grow;
use crate::math::differential::relaxed_to;
use crate::math::{Method, Stepper};
use crate::phys::Fick;
use crate::phys::thermal::{depths, heat_through};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

/// A hot block joined to something cold by a bar: heat walks along the bar, and the block
/// cools as fast as the bar lets it.
#[derive(Clone)]
pub struct Cooling {
    /// The bar: walkers kept crowded at the hot end and taken away at the cold one.
    pub bar: Fick,
    /// How far the block is above the cold end, K.
    pub t: Stepper,
    pub length: Q<Centimetre>,
    pub capacity: Q<JoulePerKelvin>,
    pub conductivity: Q<WattPerMetreKelvin>,
    pub joined: bool,
    /// When the block had fallen to 1/e of its start.
    pub fallen: Option<Q<Second>>,
    /// The part of a walk's step owed to the next frame.
    clock: crate::Carry,
}

/// The sliders, each in its unit.
/// The bar's length in whole centimetres: a whole number of its sites (two a centimetre), so
/// the bar walked is the bar the law reads.
const LENGTH: Slider<Centimetre> =
    Slider::new(0, Range::new("bar's length", 5., 25., 10.).whole().sym("L"));
const CAPACITY: Slider<JoulePerKelvin> = Slider::new(
    1,
    Range::new("block's heat capacity", 100., 1000., 500.).sym("C"),
);
const CONDUCTIVITY: Slider<WattPerMetreKelvin> = Slider::new(
    2,
    Range::new("bar's conductivity", 50., 400., 400.).sym("k"),
);

pub const COOL_PARAMS: &[Param] = &[LENGTH.param, CAPACITY.param, CONDUCTIVITY.param];
/// The bar's cross-section, m²; a site of the bar, m; the block's start above the cold end, K.
pub const BAR_AREA: f64 = 1e-4;
pub const SITE: f64 = 0.005;
pub const HOT: f64 = 60.;
const AREA: Q<SquareMetre> = Q::new(BAR_AREA);
const A_SITE: Q<Metre> = Q::new(SITE);
const START_ABOVE: Q<Kelvin> = Q::new(HOT);

impl Cooling {
    pub fn new(seed: u64) -> Self {
        let mut c = Self {
            bar: Fick::new(seed),
            t: Stepper::new(vec![HOT], crate::step!(1.), Method::Euler),
            length: LENGTH.start(),
            capacity: CAPACITY.start(),
            conductivity: CONDUCTIVITY.start(),
            joined: true,
            fallen: None,
            clock: crate::Carry::default(),
        };
        c.t.what = (
            "block above the cold end",
            crate::units::measure::<crate::units::Kelvin>(),
        );
        c.lay(LENGTH.start());
        c
    }
    /// A bar of this length, its walkers settled.
    pub fn lay(&mut self, cm: Q<Centimetre>) {
        // A length its slider allows (none, not a number: the bar as it was).
        if cm.value().is_nan() {
            return;
        }
        let cm = cm.max(LENGTH.min()).min(LENGTH.max());
        self.length = cm;
        let sites: Q<Pure> = (cm / A_SITE).to();
        let sites = sites.value().round();
        self.bar.set(&[sites, 20.]);
        for _ in 0..(4. * sites * sites) as usize + 24_000 {
            self.bar.tick();
        }
        self.clock = crate::Carry::default();
        self.again();
    }
    pub fn again(&mut self) {
        self.t.h = crate::Step::new(self.law_time() / 200.).unwrap_or(self.t.h);
        self.t.restart(vec![HOT]);
        self.fallen = None;
    }
    /// Heat through the bar a kelvin of difference, W/K: from the walkers' measured flow.
    pub fn conductance(&self) -> f64 {
        self.heat_through(Q::new(1.)).value()
    }
    /// The heat through the bar with the block `above` the cold end: k A / (a site) times
    /// twice the walkers' measured flow over their crowding (Fick's D Δc/L, D = ½ site² a
    /// tick, so k A ΔT/L when the walk keeps the law).
    pub fn heat_through(&self, above: Q<Kelvin>) -> Q<Watt> {
        if !self.joined {
            return Q::new(0.);
        }
        let through = self.bar.flux() / self.bar.crowd as f64;
        (self.conductivity * AREA / A_SITE * above * (2. * through)).to()
    }
    /// The law: the cooling's time, C L / (k A), s.
    pub fn law_time(&self) -> f64 {
        self.cooling_time().value()
    }
    /// The same, from quantities.
    pub fn cooling_time(&self) -> Q<Second> {
        (self.capacity * self.length / (self.conductivity * AREA)).to()
    }
    /// The block above the cold end (the stepper's kelvin), and the law's, as quantities.
    pub fn above(&self) -> Q<Kelvin> {
        Q::from_si(self.t.first())
    }
    pub fn law_at(&self, t: Q<Second>) -> Q<Kelvin> {
        let gone: Q<Pure> = (t / self.cooling_time()).to();
        START_ABOVE * (-gone.value()).exp()
    }
    /// The stepper's time.
    pub fn time(&self) -> Q<Second> {
        Q::from_si(self.t.t)
    }
    /// Run `dt` seconds of the block's time.
    pub fn advance(&mut self, dt: crate::Dt) {
        let rate = self.conductance() / self.capacity.value();
        let before = self.t.first();
        // Each step the block's warmth shrinks as growth's own law has it at the rate −G/C.
        let h = self.t.h.s();
        self.t.advance(dt, &|_, y, d| {
            if let (Some(y), Some(d)) = (y.first(), d.first_mut()) {
                *d = (grow(*y, -rate, h) - y) / h;
            }
        });
        // The law's warmth beside the steps (the first-order equation's own, at the law's rate).
        let law = relaxed_to(HOT, 0., 1. / self.law_time(), self.t.t);
        self.t.exact(law);
        let mark = HOT / std::f64::consts::E;
        if self.fallen.is_none() && before > mark && self.t.first() <= mark {
            self.fallen = Some(self.time());
        }
    }
    /// How many of the heat's walkers are at each stretch of the bar, of the most at any.
    pub fn crowding(&self) -> Vec<f64> {
        let count = depths(&self.bar.walk.walkers.pos, self.bar.thick.max(1));
        let most = count.iter().copied().fold(1., f64::max);
        count.iter().map(|c| c / most).collect()
    }
}

impl Model for Cooling {
    fn set(&mut self, values: &[f64]) {
        let v = (
            LENGTH.read(values),
            CAPACITY.read(values),
            CONDUCTIVITY.read(values),
        );
        let sites = |l: Q<Centimetre>| (l / A_SITE).to::<Pure>().value().round();
        let relay = sites(v.0) != sites(self.length);
        let changed = (v.1, v.2) != (self.capacity, self.conductivity) || v.0 != self.length;
        (self.capacity, self.conductivity) = (v.1, v.2);
        if relay {
            self.lay(v.0);
        } else if changed {
            self.length = v.0;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.joined {
            self.joined = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        // Four of the law's times in twelve seconds; the bar's walkers walk on meanwhile.
        self.advance(dt * self.law_time() / 3.);
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(240.)) {
            self.bar.tick();
        }
        if self.t.t > 4. * self.law_time() {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let now = self.time();
        let flow = self.heat_through(self.above());
        // Not fallen yet: not by now, judged once the law's time has passed.
        let fallen = Row::new("fallen to 1/e after", self.fallen.unwrap_or(now))
            .against(self.cooling_time())
            .row();
        vec![
            Row::new("block above the cold end", self.above())
                .against(self.law_at(now))
                .row(),
            if self.fallen.is_some() {
                fallen
            } else {
                fallen.not_by()
            },
            Row::new("heat through the bar", flow).row(),
            // The bar's conductance by conduction's own law, k·A/L, against the walkers'.
            Row::new(
                "the bar's heat a kelvin, k·A/L",
                // The law's number, in watts (SI by construction).
                Q::<Watt>::from_si(heat_through(
                    self.conductivity.value(),
                    BAR_AREA,
                    1.,
                    self.length.to::<Metre>().value(),
                )),
            )
            .against(self.heat_through(Q::new(1.)))
            .row(),
            // The block by the first-order equation's own law, relaxing to the cold end at
            // the walkers' rate, against the block stepped.
            Row::new(
                "the block, by the first-order equation",
                // The law's number, in kelvin (SI by construction).
                Q::<Kelvin>::from_si(relaxed_to(
                    HOT,
                    0.,
                    self.conductance() / self.capacity.value(),
                    now.value(),
                )),
            )
            .against(self.above())
            .row(),
            Row::new("time", now).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // A hot block glowing as warm as the model holds it, a bar from it to a cold bath; along the bar the heat's walkers where the model has them, each stretch of
        // the bar tinted as many as are there; a dial on the block reading how far above the
        // cold end it is. Taken away, the bar is cut.
        let warm = (self.t.first() / HOT) as f32;
        kit::block(
            stage,
            [0.12, 0.3],
            [0.5, 0.7],
            ink::mix(ink::MUTED, ink::HOT, warm),
            0.6 * warm,
        );
        kit::liquid(stage, [1.25, 0.36], [1.5, 0.7], ink::COOL, 0.6);
        kit::glass(stage, [1.24, 0.28], [1.51, 0.71]);
        let (x0, x1) = (0.5f32, 1.25f32);
        if self.joined {
            let l = self.bar.thick.max(1);
            for (i, f) in self.crowding().into_iter().enumerate() {
                let xa = x0 + (x1 - x0) * i as f32 / l as f32;
                let xb = x0 + (x1 - x0) * (i + 1) as f32 / l as f32;
                let f = f as f32;
                stage.rect(
                    [xa, 0.46],
                    [xb + 0.001, 0.54],
                    0.,
                    ink::mix(kit::shade(ink::GOLD, 0.45), ink::HOT, f * warm),
                    0.85,
                    0.,
                );
            }
            kit::outline(stage, [x0, 0.46], [x1, 0.54], kit::pen::HAIR, ink::DIM, 0.9);
            for (i, p) in self.bar.walk.walkers.pos.iter().enumerate() {
                let x = x0 + (x1 - x0) * (p[0] as f32 + 0.5) / l as f32;
                let y = 0.47 + 0.06 * kit::spread(i)[1];
                stage.disc([x, y], 0.0035, ink::GOLD, 0.8 * warm.max(0.15), 0.3);
            }
        } else {
            kit::block(stage, [x0, 0.46], [0.85, 0.54], ink::MUTED, 0.);
            kit::block(stage, [0.91, 0.46], [x1, 0.54], ink::MUTED, 0.);
        }
        kit::Dial {
            at: [0.31, 0.5],
            radius: 0.1,
            min: 0.,
            max: crate::phys::nice(HOT),
            value: self.t.first(),
            law: None,
            unit: crate::units::Measure::word("K above the cold end"),
            color: ink::INK,
            name: "",
            below: true,
        }
        .draw(stage);
        stage.tag([1.375, 0.77], "cold bath", ink::COOL, Anchor::Middle);
        kit::note(
            stage,
            format!(
                "a bar {} cm long; heat walks along it",
                crate::short(self.length.value())
            ),
        );
    }
    fn plot(&self) -> Plot {
        let end = 4. * self.law_time();
        Graph::<Second, Kelvin>::new(
            Axis::new("time", 0., end),
            Axis::new("block above the cold end", 0., HOT * 1.1),
        )
        .measured(
            "the block",
            Trace::Line,
            crate::phys::kinematics::measure::taped(&self.t.trace()),
            ink::WARM,
        )
        .law(|t| self.law_at(t))
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.875, 0.5]), Some([0.325, 0.4])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("fick", &self.bar), ("small-step", &self.t)]
    }
    crate::inside!(bar, t);
    /// The bench in three dimensions: the block coloured as warm as the model holds it, the
    /// bar as long as set, each stretch tinted by how many of the heat's walkers are there
    /// (cut when taken away), its cold end in a beaker of cold water.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let len = self.length.value() * COOL_SCALE;
        let mut s = Solid::new(
            "cooling",
            View {
                at: [(len * 0.5) as f32, -0.1, 0.],
                distance: (len + 2.4) as f32,
                yaw: 0.2,
                pitch: 0.42,
            },
        );
        let warm = (self.t.first() / HOT).clamp(0., 1.);
        s.put(0, warm as f32);
        s.put(1, if self.joined { 1. } else { 0. });
        let crowd = self.crowding();
        s.put(2, crowd.len() as f32);
        s.put(3, len as f32);
        for (i, f) in crowd.iter().enumerate() {
            s.put(16 + i, *f as f32);
        }
        s.label(
            [-0.3, 0.42, -0.2],
            format!("{} K above the cold end", crate::short(self.t.first())),
            ink::HOT,
        );
        s.label(
            [(len * 0.5) as f32, -0.16, 0.12],
            format!("{} cm", crate::short(self.length.value())),
            ink::DIM,
        );
        s.label([(len + 0.32) as f32, 0.4, 0.], "cold bath", ink::COOL);
        kit::note(
            &mut s.flat,
            "colour: how warm; along the bar, how crowded the heat's walkers are",
        );
        s.spots = vec![Some([(len * 0.3) as f32, 0.06, 0.]), Some([-0.3, 0.3, 0.])];
        Some(s)
    }
}

/// The bench's scene: scene units a centimetre of bar.
pub const COOL_SCALE: f64 = 0.1;

pub const COOLING: Lens = Lens {
    scale: Some(-1),
    params: COOL_PARAMS,
    switches: &[Switch::part(
        "the bar",
        "fick",
        &["block above the cold end"],
    )],
    poke: Some("Hot again"),
    ..crate::phys::spine::lens_of("cooling", "5E", |seed| Box::new(Cooling::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A bar laid at any length is laid at a length its slider allows (no count of its
    /// sites overflows); a length that is not a number lays none, and the bar stays as it was.
    #[test]
    fn a_bar_of_any_length_is_laid() {
        for cm in [f64::MAX, f64::INFINITY, -1.] {
            let mut c = Cooling::new(1);
            c.lay(Q::new(cm));
            assert!(c.length.value().is_finite(), "{cm}");
        }
        let mut c = Cooling::new(1);
        let was = c.length;
        c.lay(Q::new(f64::NAN));
        assert_eq!(c.length, was);
    }

    /// A second of a screen of any frame rate runs the bar's walkers 240 steps, to one.
    #[test]
    fn a_fast_screen_walks_the_bar_as_often_as_a_slow_one() {
        for hz in [60_u32, 144, 165] {
            let mut m = Cooling::new(1);

            let before = m.bar.walk.walkers.steps as f64;
            for _ in 0..hz {
                m.step(crate::Dt::new(1. / f64::from(hz)).unwrap());
            }
            let ran = m.bar.walk.walkers.steps as f64 - before;
            assert!((ran - 240.).abs() <= 1., "{hz} Hz: {ran}");
        }
    }

    #[test]
    fn the_bench_holds_the_blocks_warmth_and_the_walkers_along_the_bar() {
        let mut c = Cooling::new(2);
        for _ in 0..120 {
            c.step(crate::dt!(1. / 60.));
        }
        let s = c.solid().unwrap();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        assert!((d(0) - c.t.first() / HOT).abs() < 1e-6);
        assert!((d(3) - c.length.value() * COOL_SCALE).abs() < 1e-6);
        let crowd = c.crowding();
        assert_eq!(d(2) as usize, c.bar.thick.max(1));
        for (i, f) in crowd.iter().enumerate() {
            assert!((d(16 + i) - f).abs() < 1e-6);
        }
        // The heat's walkers crowd the hot end more than the cold.
        let n = crowd.len();
        assert!(crowd.iter().take(n / 4).sum::<f64>() > crowd.iter().skip(3 * n / 4).sum::<f64>());
    }

    #[test]
    fn a_block_cools_as_fast_as_its_bar_lets_it_and_a_longer_bar_is_slower() {
        let mut c = Cooling::new(4);
        let tau = c.law_time();
        assert!((tau - 1250.).abs() < 1e-9);
        assert!((c.bar.flux() / c.bar.law() - 1.).abs() < 0.05);
        for _ in 0..400 {
            c.advance(crate::Dt::new(tau / 200.).unwrap());
            for _ in 0..4 {
                c.bar.tick();
            }
        }
        assert!(
            (c.t.first() / c.law_at(Q::from_si(2. * tau)).value() - 1.).abs() < 0.08,
            "{}",
            c.t.first()
        );
        let fallen = c.fallen.map_or(f64::NAN, Q::value);
        assert!((fallen / tau - 1.).abs() < 0.06, "{fallen}");
        let mut long = Cooling::new(4);
        long.set(&[20., 500., 400.]);
        assert!((long.law_time() / tau - 2.).abs() < 1e-9);
        assert!((long.conductance() / c.conductance() - 0.5).abs() < 0.05);
        // A bar set between whole centimetres is laid a whole number of sites long, and the
        // law reads that bar: at 5.2 cm it was laid 10 sites, 5.0 cm, cooling in
        // 500·0.050/(400·1e-4) = 625 s against the law's 500·0.052/0.04 = 650 s, 3.8% apart.
        let mut odd = Cooling::new(4);
        odd.set(&[5.2, 500., 400.]);
        assert_eq!(odd.bar.thick, 10);
        assert!((odd.law_time() - 625.).abs() < 1e-9, "{}", odd.law_time());
        let mut cut = Cooling::new(4);
        cut.switch(0, false);
        cut.advance(crate::Dt::new(tau).unwrap());
        assert!((cut.t.first() - HOT).abs() < 1e-9);
    }
}
