use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::differential::separated;
use crate::math::number::real_power;
use crate::math::{Method, Stepper};
use crate::phys::fluids::outflow_speed;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

/// The gravity the water falls in.
const GRAVITY: Q<MetrePerSecondSquared> = crate::phys::constants::STANDARD_GRAVITY;
const G: f64 = GRAVITY.value();

/// The sliders, each in its unit.
const START: Slider<Metre> = Slider::new(0, Range::new("depth at the start", 0.2, 2., 1.).sym("h"));
const HOLE: Slider<Percent> = Slider::new(
    1,
    Range::new("hole's share of the tank's width", 1., 10., 4.),
);

/// A tank emptying through a hole near its foot: the water leaves as fast as if it had
/// fallen from the surface.
#[derive(Clone)]
pub struct Draining {
    /// The water's depth over the hole, m.
    pub level: Stepper,
    pub start: Q<Metre>,
    pub hole: Q<Percent>,
    pub falling: bool,
    pub emptied: Option<Q<Second>>,
    pub rest: Q<Second>,
    /// How fast the water left over the last step, measured: the level's fall over the
    /// hole's share of the tank's area (what leaves the tank leaves the hole).
    pub leaving: Option<Q<MetrePerSecond>>,
}

pub const DRAIN_PARAMS: &[Param] = &[START.param, HOLE.param];
/// The hole's height above the floor, m.
pub const STAND: f64 = 0.6;

impl Draining {
    pub fn new() -> Self {
        let mut d = Self {
            level: Stepper::new(vec![1.], crate::step!(0.01), Method::Euler),
            start: START.start(),
            hole: HOLE.start(),
            falling: true,
            emptied: None,
            rest: Q::new(0.),
            leaving: None,
        };
        d.level.what = (
            "depth over the hole",
            crate::units::measure::<crate::units::Metre>(),
        );
        d.again();
        d
    }
    /// The hole's area over the tank's.
    pub fn ratio(&self) -> f64 {
        let share = self.hole.to::<Pure>().value();
        share * share
    }
    /// The depth of water over the hole now.
    pub fn depth(&self) -> Q<Metre> {
        // The stepper holds the depth in metres, its time in seconds.
        Q::from_si(self.level.first().max(0.))
    }
    /// The water's speed out of the hole as the steps let it out, √(2gh): Bernoulli's own law,
    /// of the depth now (or, with the level's fall ignored, of the depth at the start).
    pub fn jet(&self) -> Q<MetrePerSecond> {
        let head = if self.falling {
            self.depth()
        } else {
            self.start
        };
        // The law's number, in metres a second (SI by construction).
        Q::from_si(outflow_speed(G, head.value()))
    }
    /// How long the tank takes to empty as the stepping is paced (whatever the steps give):
    /// (A/a)·(2h₀/g)^½, the half power by power's own law.
    fn paced(&self) -> f64 {
        real_power(2. * self.start.value() / G, 0.5) / self.ratio()
    }
    /// The law: the depth after t, h₀ (1 − t/T)² with T the time to empty (the same as
    /// (√h₀ − (a/A) √(g/2) t)²).
    pub fn law(&self, t: Q<Second>) -> Q<Metre> {
        let left = (1. - (t / self.law_empty()).to::<Pure>().value()).max(0.);
        self.start * (left * left)
    }
    /// The law: empty after (A/a) √(2h₀/g).
    pub fn law_empty(&self) -> Q<Second> {
        (self.start * 2. / GRAVITY).sqrt().to::<Second>() / self.ratio()
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        let (k, steady) = (self.ratio(), !self.falling);
        let h0 = self.start.value();
        self.level.advance(dt, &|_, y, d| {
            if let (Some(h), Some(d)) = (y.first(), d.first_mut()) {
                // Out through the hole at the speed of a fall from the surface (or, with the
                // level's fall ignored, as fast as at the start).
                let head = if steady { h0 } else { h.max(0.) };
                *d = if *h > 0. {
                    -k * outflow_speed(G, head)
                } else {
                    0.
                };
            }
        });
        // The law's depth beside the steps, emptying as the stepping is paced.
        let left = (1. - self.level.t / self.paced()).max(0.);
        self.level.exact(h0 * left * left);
        if self.emptied.is_none() && self.level.first() <= 1e-4 {
            // The kernel's number is in SI by construction.
            self.emptied = Some(Q::from_si(self.level.t));
        }
    }
    pub fn again(&mut self) {
        self.level.h = crate::Step::new(self.paced() / 600.).unwrap_or(self.level.h);
        self.level.restart(vec![self.start.value()]);
        (self.emptied, self.rest, self.leaving) = (None, Q::new(0.), None);
    }
    /// How far from the hole the jet lands, m: thrown level at its speed from the stand's
    /// height.
    pub fn throw(&self) -> f64 {
        self.jet().value() * (2. * STAND / G).sqrt()
    }
}

impl Default for Draining {
    fn default() -> Self {
        Self::new()
    }
}

impl Model for Draining {
    fn set(&mut self, values: &[f64]) {
        let v = (START.read(values), HOLE.read(values));
        if v != (self.start, self.hole) {
            (self.start, self.hole) = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.falling {
            self.falling = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if self.emptied.is_none() {
            let (h, t) = (self.depth(), self.level.t);
            // The whole emptying in about eight seconds.
            self.advance(dt * self.paced() / 8.);
            let took = self.level.t - t;
            if took > 0. {
                // The kernel's numbers, in metres and seconds (SI by construction).
                let fell = (h - self.depth()) / Q::<Second>::from_si(took);
                self.leaving = Some(fell.to::<MetrePerSecond>() / self.ratio());
            }
        } else {
            self.rest = self.rest + Q::from_si(dt.s());
            if self.rest.value() > 1.5 {
                self.again();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        // The kernel's number, in seconds (SI by construction).
        let now = Q::<Second>::from_si(self.level.t);
        // Judged as a share of the depth it started at (at least), so the last of the water
        // (where the depth and its law both come to nothing) is not judged by its rounding.
        let mut out = vec![
            Row::new("depth over the hole", self.depth())
                .against(self.law(now))
                .sized(self.start)
                .row(),
            Row::new("time", now).row(),
        ];
        // The speed out measured by the level's fall, against Torricelli's apart, as fast as a
        // fall from the surface, √(2gh) (while there is water above to time it by).
        if let Some(v) = self.leaving {
            // Judged as a share of the speed from the full tank at least, so the last of the
            // water (where both come to nothing) is not judged by its rounding there.
            out.insert(
                1,
                Row::new("water leaves at", v)
                    .against((self.depth() * GRAVITY * 2.).sqrt().to())
                    .sized((self.start * GRAVITY * 2.).sqrt().to())
                    .row(),
            );
        }
        // The depth by the separated equation's own law, dh/dt = −(a/A)·√(2gh), each side
        // added up from the start, against the depth stepped, judged as a share of the depth
        // it started at (at least).
        {
            let k = self.ratio();
            let h = separated(
                |_| -k,
                |h| outflow_speed(G, h.max(0.)),
                self.start.value(),
                0.,
                now.value(),
            );
            out.push(
                // The law's number, in metres (SI by construction).
                Row::new("depth, by the separated equation", Q::<Metre>::from_si(h))
                    .against(self.depth())
                    .sized(self.start)
                    .row(),
            );
        }
        if let Some(t) = self.emptied {
            out.insert(
                1,
                Row::new("empty after", t).against(self.law_empty()).row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A glass tank on its stand, the water as deep over the hole as the model says, a
        // rule up its side; the jet from the hole at the model's speed, falling as a thrown
        // thing falls to the floor, with where it lands.
        let k = 0.26f32;
        let floor = 0.9f32;
        let hole = floor - STAND as f32 * k;
        let h = self.level.first().max(0.) as f32;
        let (x0, x1) = (0.25f32, 0.65f32);
        let top = hole - 2.1 * k;
        kit::liquid(
            stage,
            [x0 + 0.006, hole - h * k],
            [x1 - 0.006, hole],
            ink::COOL,
            0.75,
        );
        kit::glass(stage, [x0, top], [x1, hole + 0.012]);
        for m in 0..=4 {
            let y = hole - 0.5 * m as f32 * k;
            stage.line(
                [x0 + 0.008, y],
                [x0 + 0.03, y],
                kit::pen::HAIR,
                ink::INK,
                0.6,
                0.,
            );
            stage.tag(
                [x0 - 0.015, y + 0.01],
                format!("{} m", crate::short(0.5 * m as f32)),
                ink::DIM,
                Anchor::End,
            );
        }
        for x in [x0 + 0.01, x1 - 0.03] {
            kit::block(stage, [x, hole + 0.012], [x + 0.02, floor], ink::WALL, 0.);
        }
        kit::support(stage, [0.08, floor], [1.52, floor], 1.);
        let v = self.jet().value();
        stage.disc([x1, hole - 0.004], 0.006, [0.02, 0.03, 0.06], 1., 0.);
        if v > 0.05 {
            let fall = (2. * STAND / G).sqrt();
            let arc: Vec<[f32; 2]> = (0..=30)
                .map(|i| {
                    let t = fall * f64::from(i) / 30.;
                    [x1 + (v * t) as f32 * k, hole + (0.5 * G * t * t) as f32 * k]
                })
                .collect();
            kit::glow_path(stage, &arc, 0.004, ink::COOL, 0.9);
            let land = x1 + (v * fall) as f32 * k;
            stage.ring([land, floor], 0.012, kit::pen::FINE, ink::COOL, 0.9, 0.4);
            stage.tag(
                [land, floor + 0.05],
                format!("lands {} m out", crate::short(v * fall)),
                ink::COOL,
                Anchor::Middle,
            );
            stage.tag(
                [x1 + 0.03, hole - 0.03],
                format!("jet {v} m/s", v = crate::short(v)),
                ink::COOL,
                Anchor::Start,
            );
        }
        stage.tag(
            [0.06, 0.07],
            format!(
                "{} m of water over the hole",
                crate::short(self.level.first().max(0.))
            ),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let end = self.law_empty().value();
        Graph::<Second, Metre>::new(
            Axis::new("time", 0., end * 1.05),
            Axis::new("depth over the hole", 0., self.start.value() * 1.1),
        )
        .measured(
            "steps",
            Trace::Line,
            crate::phys::kinematics::measure::taped(&self.level.trace()),
            ink::COOL,
        )
        .law(|t| self.law(t))
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        let hole = 0.9 - STAND as f32 * 0.26;
        vec![Some([
            0.45,
            (hole - self.level.first().max(0.) as f32 * 0.26).clamp(0.05, 0.95),
        ])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.level)]
    }
    /// The tank on its legs in three dimensions, to one scale: the water as deep over the hole
    /// as the model has it, the hole drawn at its share of the width, the jet leaving at the
    /// model's speed and falling as a thrown thing falls.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let k = DRAIN_SCALE;
        let mut s = Solid::new(
            "tank",
            View {
                at: [0.7, 0.35, 0.],
                distance: 5.4,
                yaw: 0.3,
                pitch: 0.22,
            },
        );
        let hw = DRAIN_WIDE / 2. * k;
        s.put(0, 2.);
        s.put(1, hw as f32);
        s.put(2, (hw * 0.7) as f32);
        s.put(3, 0.);
        s.put(7, 0.55);
        s.put(10, (self.level.first().max(0.) * k) as f32);
        s.put(11, (self.jet().value() * k) as f32);
        s.put(12, (-STAND * k) as f32);
        s.put(
            13,
            (self.hole.to::<Pure>().value() * DRAIN_WIDE / 2. * k) as f32,
        );
        s.put(14, (G * k) as f32);
        s.put(15, (hw + 0.02 + self.throw() * k) as f32);
        s.put(16, (self.start.value() * k + 0.12) as f32);
        s.label(
            [(hw + 0.1) as f32, 0.1, 0.],
            format!("{} m/s", crate::short(self.jet().value())),
            ink::COOL,
        );
        s.label(
            [
                (-hw - 0.05) as f32,
                (self.level.first().max(0.) * k) as f32,
                0.,
            ],
            format!(
                "{} m over the hole",
                crate::short(self.level.first().max(0.))
            ),
            ink::INK,
        );
        s.label(
            [
                (hw + 0.02 + self.throw() * k) as f32,
                (-STAND * k) as f32 + 0.05,
                0.,
            ],
            format!("{} m out", crate::short(self.throw())),
            ink::MUTED,
        );
        kit::note(
            &mut s.flat,
            format!(
                "{} s; empty at {} s by the law",
                crate::short(self.level.t),
                crate::short(self.law_empty().value())
            ),
        );
        s.spots = vec![Some([0., (self.level.first().max(0.) * k) as f32, 0.])];
        Some(s)
    }
}

/// The draining scene's scale, scene units a metre, and the tank's width (the model gives
/// only the hole's share of it), m.
pub const DRAIN_SCALE: f64 = 1.3;
pub const DRAIN_WIDE: f64 = 1.;

pub const DRAINING: Lens = Lens {
    scale: Some(0),
    formula: Some("bernoulli"),
    params: DRAIN_PARAMS,
    switches: &[Switch::term(
        "the level's fall slowing it",
        &["depth over the hole", "water leaves at"],
    )],
    poke: Some("Fill it again"),
    ..crate::phys::spine::lens_of("draining-tank", "4B", |_| Box::new(Draining::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_draining_scene_holds_the_level_and_the_jet_the_model_has() {
        let mut d = Draining::new();
        for _ in 0..120 {
            d.step(crate::dt!(1. / 60.));
        }
        let s = d.solid().unwrap();
        let v = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        assert!((v(10) - d.level.first() * DRAIN_SCALE).abs() < 1e-5);
        assert!((v(11) - d.jet().value() * DRAIN_SCALE).abs() < 1e-4);
        // The jet's arc in the scene lands where a level throw from the stand lands.
        let (x0, y0, g, sp) = (v(1) + 0.02, v(3) + v(13), v(14), v(11));
        let t = (2. * (y0 - v(12)) / g).sqrt();
        assert!((x0 + sp * t - v(15)).abs() < 0.02 + v(13));
    }
    #[test]
    fn the_jet_is_scored_by_torricelli_and_leaves_it_when_the_level_s_fall_is_ignored() {
        let jet = |d: &Draining| {
            d.observables()
                .into_iter()
                .find(|o| o.name() == "water leaves at")
        };
        let mut d = Draining::new();
        for _ in 0..120 {
            d.step(crate::dt!(1. / 60.));
        }
        // Apart: √(2gh) at the depth stepped.
        let law = (2. * 9.806_65 * d.depth().value()).sqrt();
        let o = jet(&d);
        assert!(
            o.and_then(|o| o.predicted())
                .is_some_and(|p| (p / law - 1.).abs() < 1e-9),
            "{o:?}"
        );
        assert!(o.and_then(|o| o.off()).is_some_and(|x| x < 0.01));
        // With the level's fall ignored the water leaves as fast as at the start.
        let mut steady = Draining::new();
        steady.switch(0, false);
        for _ in 0..120 {
            steady.step(crate::dt!(1. / 60.));
        }
        assert!(jet(&steady).and_then(|o| o.off()).is_some_and(|x| x > 0.05));
    }
    #[test]
    fn a_tank_empties_as_torricelli_says() {
        let mut d = Draining::new();
        d.again();
        // Torricelli's closed form apart: √h = √h₀ − (a/A) √(g/2) t, so it empties after
        // (A/a) √(2h₀/g), and is a quarter full halfway.
        let ratio = 0.04f64 * 0.04;
        let g = 9.806_65f64;
        let end = (2. * 1. / g).sqrt() / ratio;
        let half = (1f64.sqrt() - ratio * (g / 2.).sqrt() * end / 2.).powi(2);
        assert!((d.law_empty().value() / end - 1.).abs() < 1e-9);
        for _ in 0..300 {
            d.advance(crate::Dt::new(end / 600.).unwrap());
        }
        assert!(
            (d.level.first() / half - 1.).abs() < 0.01,
            "{}",
            d.level.first()
        );
        assert!((half - 0.25).abs() < 1e-9);
        for _ in 0..400 {
            d.advance(crate::Dt::new(end / 600.).unwrap());
        }
        let t = d.emptied.map_or(f64::NAN, Q::value);
        assert!((t / end - 1.).abs() < 0.03, "{t} {end}");
        // With the level's fall ignored it empties too soon: the row leaves its law.
        let mut steady = Draining::new();
        steady.switch(0, false);
        for _ in 0..300 {
            steady.advance(crate::Dt::new(end / 600.).unwrap());
        }
        let row = steady.observables().into_iter().next();
        assert!(row.and_then(|o| o.off()).is_some_and(|x| x > 0.2));
    }
}
