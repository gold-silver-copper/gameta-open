use crate::math::TwoState;
use crate::phys::thermal::ideal_pressure;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage,
    Switch, Trace, ink,
};

/// A liquid and its vapour: molecules leave the surface by chance and come back by chance;
/// something dissolved takes up part of the surface and fewer leave. The vapour's molecules,
/// counted, press on the flask as the ideal gas law says so many do.
#[derive(Clone)]
pub struct Raoult {
    /// The liquid's molecules: in the liquid (off) or in the vapour (on).
    pub molecules: TwoState,
    pub dissolved: Q<Pure>,
    pub pure: Q<Kilopascal>,
    pub blocking: bool,
    /// The vapour's molecules counted, averaged since the count settled.
    pub mean: Q<count::Molecules>,
    pub since: Q<Second>,
    tried: Vec<[f64; 2]>,
}

const DISSOLVED: Slider<Pure> = Slider::new(
    0,
    Range::new("dissolved thing's share of the molecules", 0., 0.6, 0.2),
);
const PURE: Slider<Kilopascal> =
    Slider::new(1, Range::new("pure liquid's vapour pressure", 1., 10., 3.2));
pub const RAOULT_PARAMS: &[Param] = &[DISSOLVED.param, PURE.param];

/// How readily a surface molecule of the liquid leaves (1/s) for each kilopascal of the pure
/// liquid's vapour pressure, and the chance a second a vapour molecule comes back.
pub const LEAVE_A_KPA: f64 = 0.02;
pub const RETURN: f64 = 1.;
/// The molecules at the liquid's surface (the liquid below keeps it full).
pub const LIQUID: u64 = 1500;
/// The flask: the room above the liquid, its temperature, and the moles each counted vapour
/// molecule stands for: so many that the LIQUID · LEAVE_A_KPA / RETURN molecules each
/// kilopascal of the pure liquid keeps in the vapour press a kilopascal there (a test holds
/// it to the gas law).
pub const ROOM: Q<CubicMetre> = Q::new(1e-3);
pub const FLASK: Q<Kelvin> = Q::new(298.15);
pub const EACH: Q<Mole> = Q::new(1.344_651_518e-5);
const MOLECULE: Q<count::Molecules> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
const PASCAL: Q<Pascal> = Q::new(1.);
/// The count settles for this long before it is averaged, and is averaged this long more
/// before it is read.
const SETTLE: Q<Second> = Q::new(4.);
const AVERAGED: Q<Second> = Q::new(2.);
/// Water's molar mass, 18.02 g/mol: the solvent of the lenses that hold a solution's vapour.
pub const MOLAR_MASS: Q<KilogramPerMole> = Q::new(0.018_02);
/// The pure liquid's vapour pressure a holder's solution runs at: its lowering is read as a
/// share of it, so it runs where it counts enough molecules to read a small lowering.
const HELD_AT: Q<Kilopascal> = Q::new(10.);
/// How much faster than its holder's picture a held solution runs.
const PACE: f64 = 20.;

/// The solute's share of the molecules at molality `m`: m moles to a kilogram of water, whose
/// moles are a kilogram over its molar mass, x = mM / (1 + mM).
pub fn solute_share(m: Q<MolePerKilogram>) -> Q<Pure> {
    let to_water: Q<Pure> = (m * MOLAR_MASS).to();
    to_water / (1. + to_water.value())
}

impl Raoult {
    pub fn new(seed: u64) -> Self {
        let mut molecules = TwoState::new(seed);
        molecules.n = LIQUID;
        molecules.held = true;
        molecules.e.refill(&[LIQUID, 0]);
        Self {
            molecules,
            dissolved: DISSOLVED.start(),
            pure: PURE.start(),
            blocking: true,
            mean: MOLECULE * 0.,
            since: SECOND * 0.,
            tried: Vec::new(),
        }
    }
    /// The liquid's own share of the molecules (and so of the surface).
    pub fn share(&self) -> Q<Pure> {
        ONE - self.dissolved
    }
    /// The surface open to the liquid's own molecules: its share, or all of it when the
    /// dissolved thing is not at the surface.
    fn open(&self) -> f64 {
        if self.blocking {
            self.share().value()
        } else {
            1.
        }
    }
    /// The average starts again.
    pub fn tune(&mut self) {
        (self.mean, self.since) = (MOLECULE * 0., SECOND * 0.);
    }
    /// Set by a holder: what else shares the surface, and the pure liquid's vapour pressure.
    pub fn hold(&mut self, dissolved: Q<Pure>, pure: Q<Kilopascal>) {
        if (dissolved, pure) != (self.dissolved, self.pure) {
            (self.dissolved, self.pure) = (dissolved, pure);
            self.tried.clear();
            self.tune();
        }
    }
    /// Whether its vapour has been averaged long enough to read.
    pub fn read(&self) -> bool {
        self.since > SETTLE + AVERAGED
    }
    /// The vapour's molecules expected at balance: the surface's leaving, kept full, over the
    /// chance a vapour molecule comes back.
    pub fn balance(&self) -> Q<count::Molecules> {
        MOLECULE * (LIQUID as f64 * LEAVE_A_KPA * self.pure.value() * self.open() / RETURN)
    }
    /// The pressure `n` vapour molecules make in the flask: the ideal gas law's own (pressure's).
    pub fn pressure_of(n: Q<count::Molecules>) -> Q<Kilopascal> {
        let moles = EACH * n.value();
        (PASCAL * ideal_pressure(moles.value(), FLASK.value(), ROOM.value())).to()
    }
    /// The law (Raoult): the vapour pressure is the liquid's share times the pure liquid's.
    pub fn law(&self) -> Q<Kilopascal> {
        self.pure * self.share().value()
    }
    /// The vapour pressure measured: the vapour's molecules, averaged, as pressure.
    pub fn measured(&self) -> Q<Kilopascal> {
        Self::pressure_of(self.mean)
    }
    /// The share the vapour pressure measured is of the pure liquid's.
    pub fn lowered(&self) -> Q<Pure> {
        (self.measured() / self.pure).to()
    }
    /// The spread chance alone gives the measured vapour pressure. Chance moves the count by
    /// the root of its expected size; the count forgets itself at the rate the vapour's
    /// molecules come back, so its mean over a time T averages T·RETURN/2 fresh looks.
    pub fn spread(&self) -> Q<Kilopascal> {
        let expected = (self.balance().value() * self.share().value() / self.open()).max(1.);
        let looks = ((self.since - SETTLE).value() * RETURN / 2.).max(1.);
        self.law() / (expected * looks).sqrt()
    }
    /// Held as water with `m` of a solute in it, at [`HELD_AT`].
    pub fn hold_solute(&mut self, m: Q<MolePerKilogram>) {
        self.hold(solute_share(m), HELD_AT);
    }
    /// Run for its holder's `dt` of picture while the solute lowers it (`lowering`).
    pub fn run_held(&mut self, dt: f64, lowering: bool) {
        if lowering {
            self.advance(SECOND * (dt.clamp(0., 0.1) * PACE));
        }
    }
    /// What its holder reads of it: the share of the pure liquid's pressure measured once read
    /// (none before), or one while nothing lowers it.
    pub fn reading(&self, lowering: bool) -> Option<f64> {
        if lowering {
            self.read().then(|| self.lowered().value())
        } else {
            Some(1.)
        }
    }
    /// The spread chance gives a temperature `temp` found from the measured lowering: a share
    /// off in the pressure moves 1/T by R/ΔH of it, ΔH the heat a mole takes (`molar`, J/mol).
    pub fn spread_at(&self, temp: Q<Kelvin>, molar: f64) -> Q<Kelvin> {
        let rel = self.spread().value() / self.law().value().max(1e-9);
        temp * (temp.value() * crate::GAS / molar * rel)
    }
    /// The vapour's molecules now.
    pub fn now(&self) -> Q<count::Molecules> {
        MOLECULE * self.molecules.e.count(1) as f64
    }
    pub fn advance(&mut self, dt: Q<Second>) {
        let mut left = crate::bounded(
            crate::Dt::new(dt.value()).unwrap_or_default(),
            crate::step!(0.05),
        );
        while left.s() > 1e-12 {
            let h = left.at_most(0.05);
            left -= h;
            // The liquid below keeps its surface full: as many leave a second however many
            // have gone, each hop a liquid molecule's own; a hop the two-state crowd has had
            // taken away happens at no rate.
            let leaving = LIQUID as f64 * LEAVE_A_KPA * self.pure.value() * self.open();
            let liquid = self.molecules.e.count(0).max(1) as f64;
            let [out, back] = self.molecules.hops;
            let k = |on: bool, k: f64| if on { k } else { 0. };
            self.molecules.e.set_rate(0, k(out, leaving / liquid));
            self.molecules.e.set_rate(1, k(back, RETURN));
            self.molecules.e.advance(h, 100_000);
            self.since = self.since + SECOND * h.s();
            if self.since > SETTLE {
                let w = h.s() / (self.since - SETTLE).value().max(h.s());
                self.mean = self.mean + (self.now() - self.mean) * w;
            }
        }
        if self.since > SETTLE * 3.5 {
            let p = [self.share().value(), self.measured().value()];
            crate::kit::keep(&mut self.tried, p, 0.02);
        }
    }
    /// The flask: a round one, half full.
    pub fn flask(&self) -> super::bench::Flask {
        let mut f = super::bench::Flask::new(super::bench::Shape::Round, [0.5, 0.88], 0.56, 0.58);
        f.level = 0.45;
        f.stopper = true;
        f
    }
    /// How far the mercury moves in each arm, on the stage: 0.02 a kilopascal measured, at
    /// most 0.19.
    pub fn manometer(&self) -> f32 {
        (self.measured().value().max(0.) * 0.02).min(0.19) as f32
    }
}

impl Model for Raoult {
    fn set(&mut self, values: &[f64]) {
        let (dissolved, pure) = (DISSOLVED.read(values), PURE.read(values));
        if dissolved != self.dissolved {
            self.dissolved = dissolved;
            self.tune();
        }
        if pure != self.pure {
            self.pure = pure;
            self.tried.clear();
            self.tune();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.blocking {
            self.blocking = on;
            self.tried.clear();
            self.tune();
        }
        // The vapour's return is the two-state crowd's own hop back.
        if index == 1 && self.molecules.hops.get(1) != Some(&on) {
            self.molecules.switch(1, on);
            self.tune();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(SECOND * (dt.at_most(0.1).s() * 2.));
    }
    fn observables(&self) -> Vec<Observable> {
        let p = |q| Row::new("vapour pressure", q);
        vec![
            if self.read() {
                p(self.measured())
                    .against(self.law())
                    .spread(self.spread())
                    .row()
            } else {
                p(Self::pressure_of(self.now())).row()
            },
            Count::new(
                "molecules in the vapour",
                self.molecules.e.count(1),
                "molecules",
            )
            .row(),
            Row::new("liquid's share of the surface", self.share()).row(),
        ]
    }
    /// A closed round flask on a stand: the liquid below (its own molecules blue, the
    /// dissolved thing grey, in their shares), the molecules in the vapour above as counted;
    /// a U-tube manometer on its side arm, the mercury pushed down by the vapour's pressure.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Glyph, bench, stand, tube};
        bench(stage, 0.04, 1.56, 0.92);
        let f = self.flask();
        stand(stage, 0.12, 0.92, 0.12, [f.foot[0] - f.neck() - 0.02, 0.3]);
        f.draw_liquid(stage);
        // The liquid: a fixed number of places, each the solvent or the dissolved thing by
        // its lot against the share dissolved.
        for i in 0..260 {
            let at = f.place(crate::kit::spread(i), 0.018);
            let lot = crate::kit::spread(i * 7 + 3)[0];
            let g = if f64::from(lot) < self.dissolved.value() {
                Glyph::Ball(ink::MUTED)
            } else {
                Glyph::Ball(ink::COOL)
            };
            g.draw(stage, at, 0.008, 0.);
        }
        // The vapour: every molecule counted in it, in the room above the liquid.
        let mut above = f;
        above.level = 1.0;
        let (top, surface) = (f.shoulder() + 0.02, f.surface() - 0.02);
        for i in 0..(self.molecules.e.count(1) as usize).min(600) {
            let [u, v] = crate::kit::spread(i * 3 + 1);
            let y = top + (surface - top) * v;
            let at = above.place(
                [u, (y - above.surface()) / (above.foot[1] - above.surface())],
                0.015,
            );
            Glyph::Ion(ink::COOL).draw(stage, at, 0.014, 0.);
        }
        f.draw_glass(stage);
        // The side arm to the manometer, and the U of mercury.
        let p = self.manometer();
        let (l, r, low) = (1.02f32, 1.2f32, 0.8f32);
        tube(
            stage,
            &[
                [f.foot[0] + f.neck(), 0.26],
                [l, 0.26],
                [l, low],
                [r, low],
                [r, 0.2],
            ],
            0.014,
            ink::WALL,
            0.,
        );
        let mercury = [0.72, 0.74, 0.78];
        // At rest both arms stand at 0.6; the vapour pushes the near arm down by p and the
        // far arm up by as much.
        let (near, far) = (0.6 + p, 0.6 - p);
        stage.path(
            &[[l, near], [l, low], [r, low], [r, far]],
            0.011,
            mercury,
            1.,
            0.,
        );
        for i in 0..=10 {
            let y = 0.6 - 0.2 + 0.04 * i as f32;
            stage.line(
                [r + 0.02, y],
                [r + 0.035, y],
                crate::kit::pen::HAIR,
                ink::MUTED,
                0.8,
                0.,
            );
        }
        stage.tag(
            [r + 0.05, far],
            format!("{} kPa", crate::short(self.measured().value().max(0.))),
            ink::INK,
            Anchor::Start,
        );
        stage.tag([1.11, 0.88], "manometer", ink::MUTED, Anchor::Middle);
        stage.tag(
            [1.54, 0.07],
            format!(
                "vapour {} molecules, dissolved {} % of the liquid",
                self.molecules.e.count(1),
                crate::short(self.dissolved.value() * 100.)
            ),
            ink::MUTED,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        let pure = self.pure.value();
        let mut pts = self.tried.clone();
        if self.read() {
            pts.push([self.share().value(), self.measured().value()]);
        }
        Plot {
            x: Axis::new("liquid's share of the molecules", 0., 1.),
            y: Axis::new("vapour pressure", 0., pure * 1.2).of::<crate::units::Kilopascal>(),
            series: vec![
                Series::measured("measured", Trace::Dots, pts, ink::COOL),
                Series::theory("the law", Trace::Line, vec![[0., 0.], [1., pure]]),
            ],
        }
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.5, 0.63])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("two-state", &self.molecules)]
    }
    // The gate's and a viewer's hand on the two-state crowd: its hops taken away, not its
    // sliders (the flask sets its rates and its count).
    crate::inside!(switch: molecules);
}

pub const RAOULT: Lens = Lens {
    scale: Some(-9),
    formula: Some("raoult"),
    params: RAOULT_PARAMS,
    switches: &[
        Switch::term("the dissolved thing at the surface", &["vapour pressure"]),
        Switch::part(
            "the vapour's return to the liquid",
            "two-state",
            &["vapour pressure"],
        ),
    ],
    ..super::spine::lens_of("vapour", "5A", |seed| Box::new(Raoult::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_flask_presses_a_kilopascal_for_each_kilopascal_the_liquid_leaves_by() {
        // The vapour a kilopascal of the pure liquid keeps, LIQUID · LEAVE_A_KPA / RETURN
        // molecules, as moles, by the gas law worked apart: p = n R T / V.
        let n = LIQUID as f64 * LEAVE_A_KPA / RETURN * EACH.value();
        let p = n * crate::GAS * FLASK.value() / ROOM.value();
        assert!((p - 1000.).abs() < 1e-3, "{p}");
    }
    #[test]
    fn the_vapour_pressures_spread_is_how_far_it_wanders_by_chance() {
        // Over many flasks, the vapour pressure's miss in its own spreads has a root mean
        // square near one.
        let (mut sum, n) = (0., 40);
        for seed in 0..n {
            let mut r = Raoult::new(500 + seed);
            r.advance(SECOND * 40.);
            let z = r
                .observables()
                .iter()
                .find(|o| o.name() == "vapour pressure")
                .and_then(|o| Some((o.value() - o.predicted()?) / o.sd()?))
                .unwrap_or(f64::INFINITY);
            sum += z * z;
        }
        let rms = (sum / n as f64).sqrt();
        assert!((0.65..1.5).contains(&rms), "{rms}");
    }
    #[test]
    fn the_vapour_falls_in_proportion_to_the_liquids_share() {
        let run = |dissolved: f64, pure: f64, blocking: bool| {
            let mut r = Raoult::new(3);
            r.switch(0, blocking);
            r.set(&[dissolved, pure]);
            r.advance(SECOND * 400.);
            (r.measured().value(), r.law().value())
        };
        let (pure, law_pure) = run(0., 3.2, true);
        let (mixed, law_mixed) = run(0.4, 3.2, true);
        assert!((pure / law_pure - 1.).abs() < 0.05, "{pure}");
        assert!((mixed / law_mixed - 1.).abs() < 0.05, "{mixed} {law_mixed}");
        assert!((law_mixed / law_pure - 0.6).abs() < 1e-9);
        // A liquid ten times readier to leave presses ten times as hard.
        let (ready, law_ready) = run(0.4, 10., true);
        assert!((ready / law_ready - 1.).abs() < 0.05, "{ready} {law_ready}");
        let (open, law) = run(0.4, 3.2, false);
        assert!(open > 1.4 * law, "{open}");
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_manometer_stands_as_the_measured_pressure() {
        let mut r = Raoult::new(4);
        r.advance(SECOND * 10.);
        let kpa = r.measured().value();
        assert!((f64::from(r.manometer()) - (kpa * 0.02).min(0.19)).abs() < 1e-6);
        let mut stage = Stage::default();
        r.draw(&mut stage);
        let kpa = format!("{kpa} kPa", kpa = crate::short(kpa));
        assert!(stage.tags.iter().any(|t| t.text == kpa), "{kpa}");
    }
}
