use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::fourier_pde::spread_at;
use crate::math::number::square_root_of;
use crate::math::probability::{chance_in, density};
use crate::math::{Gaussian, Walk, Walkers};
use crate::phys::constants::BOLTZMANN;
use crate::phys::thermal::share_each;
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// Specks in water, each kicked at random: a drop spreading.
#[derive(Clone)]
pub struct Brownian {
    pub walk: Walk,
    /// Places across, against the normal law of spread √(2Dt).
    pub g: Gaussian,
    pub kelvin: Q<Kelvin>,
    pub radius: Q<Nanometre>,
    pub viscosity: Q<MilliPascalSecond>,
    /// The time a step stands for.
    pub tau: Q<Second>,
    pub kicks: bool,
    /// Its specks put back by a holder (at a cell's middle): their spread is not 4 D t.
    pub held: bool,
}

/// The sliders, each in its unit.
const TEMPERATURE: Slider<Kelvin> =
    Slider::new(0, Range::new("temperature", 275., 370., 300.).sym("T"));
const RADIUS: Slider<Nanometre> = Slider::new(
    1,
    Range::new("speck radius", 50., 1000., 250.).log().sym("r"),
);
const VISCOSITY: Slider<MilliPascalSecond> =
    Slider::new(2, Range::new("viscosity", 0.3, 3., 0.89).sym("η"));

/// The time a step of the walk stands for.
const STEP_TIME: Q<Second> = Q::new(0.01);

pub const BROWN_PARAMS: &[Param] = &[TEMPERATURE.param, RADIUS.param, VISCOSITY.param];

static LAW: crate::law::Law = crate::law::Law::new("diffusion");

/// Diffusion's own law for a walk, as a law called: the diffusion coefficient of walkers that
/// step `a` every `tau` at random in `dims` directions, D = a²/(2·d·τ) (in the units given).
pub fn walk_d(a: f64, tau: f64, dims: f64) -> f64 {
    LAW.gives(a * a / (2. * dims * tau))
}

/// Stokes and Einstein: D = kT / (6π η r).
pub fn stokes_einstein(
    t: Q<Kelvin>,
    eta: Q<MilliPascalSecond>,
    r: Q<Nanometre>,
) -> Q<SquareMicrometrePerSecond> {
    (BOLTZMANN * t / (eta * r) / (6. * std::f64::consts::PI)).to()
}

impl Brownian {
    pub fn new(seed: u64) -> Self {
        let mut walk = Walk::new(Walkers::new(seed, 600, true, 1., 0));
        walk.rate = crate::rate!(30.);
        walk.limit = 300;
        let mut b = Self {
            walk,
            g: Gaussian::fed((
                "across",
                crate::units::Given::of::<crate::units::Micrometre>(),
            )),
            kelvin: TEMPERATURE.start(),
            radius: RADIUS.start(),
            viscosity: VISCOSITY.start(),
            tau: STEP_TIME,
            kicks: true,
            held: false,
        };
        b.tune();
        b
    }
    /// Stokes-Einstein: D = kT / (6π η r), m²/s.
    pub fn diffusivity(&self) -> f64 {
        self.d().si()
    }
    /// The same, as a quantity.
    pub fn d(&self) -> Q<SquareMicrometrePerSecond> {
        stokes_einstein(self.temperature(), self.water(), self.speck())
    }
    /// The temperature, the speck's radius, the water's viscosity, a step's time.
    pub fn temperature(&self) -> Q<Kelvin> {
        self.kelvin
    }
    pub fn speck(&self) -> Q<Nanometre> {
        self.radius
    }
    pub fn water(&self) -> Q<MilliPascalSecond> {
        self.viscosity
    }
    pub fn step_time(&self) -> Q<Second> {
        self.tau
    }
    /// The time the walk has run.
    pub fn elapsed(&self) -> Q<Second> {
        self.step_time() * self.walk.walkers.steps as f64
    }
    /// A step of a plane walk of length a in time τ spreads as 4 D t with D = a² / 4τ: D the
    /// kicks' kT (twice equipartition's own share a direction) over the drag 6πηr, a by the
    /// root's own law.
    pub fn tune(&mut self) {
        let kt = 2. * share_each(self.kelvin.value());
        let drag = 6. * std::f64::consts::PI * self.viscosity.si() * self.radius.si();
        // The step's length, in micrometres.
        let a = square_root_of(4. * kt / drag * self.tau.value()) * 1e6;
        self.walk.walkers.step = if self.kicks { a } else { 0. };
    }
    /// The time the walk has run, in seconds.
    pub fn time(&self) -> f64 {
        self.elapsed().value()
    }
    pub fn read(&mut self) {
        let xs = self.walk.walkers.pos.iter().map(|p| p[0]).collect();
        // The diffusion equation's spread, √(2Dt) (its own law), in micrometres.
        let sigma = spread_at(self.diffusivity(), self.time()) * 1e6;
        self.g.show(xs, sigma.max(1e-6));
    }
    pub fn walk_points(&self) -> Vec<[f64; 2]> {
        self.walk
            .plot()
            .series
            .into_iter()
            .find(|s| !s.theory)
            .map(|s| {
                s.points
                    .into_iter()
                    .map(|p| [p[0] * self.tau.value(), p[1]])
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl Model for Brownian {
    fn set(&mut self, values: &[f64]) {
        let (t, r, eta) = (
            TEMPERATURE.read(values),
            RADIUS.read(values),
            VISCOSITY.read(values),
        );
        if (t, r, eta) != (self.kelvin, self.radius, self.viscosity) {
            (self.kelvin, self.radius, self.viscosity) = (t, r, eta);
            self.tune();
            self.walk.poke();
            self.read();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.kicks {
            self.kicks = on;
            self.tune();
            self.walk.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.walk.advance(dt);
        self.read();
    }
    fn observables(&self) -> Vec<Observable> {
        let t = self.elapsed();
        let law: Q<SquareMicrometre> = (self.d() * t * 4.).to();
        // The walk's places are in micrometres, their squares in µm², 1e-12 m² each.
        let msd = Row::new(
            "mean square distance",
            Q::<SquareMicrometre>::from_si(self.walk.walkers.mean_square() * 1e-12),
        );
        // Across, the share within one spread √(2Dt) of the start (the diffusion equation's own
        // spread), by the bell's density added up
        // between −σ and σ (the Gaussian's and the density's own laws), against the share
        // counted (its chance spread √(p(1 − p)/n)).
        let sigma = spread_at(self.diffusivity(), self.time()) * 1e6;
        let xs = &self.walk.walkers.pos;
        let n = xs.len().max(1) as f64;
        let within = xs.iter().filter(|p| p[0].abs() < sigma).count() as f64 / n;
        let bell = chance_in(|x| density(x, 0., sigma.max(1e-9)), -sigma, sigma);
        let mut bell_row = Row::new(
            "within one spread across, by the bell",
            // The law's share, a pure number (SI by construction).
            Q::<Pure>::from_si(bell),
        );
        if !self.held && self.walk.walkers.steps > 20 {
            bell_row = bell_row
                .against(Q::<Pure>::from_si(within))
                .spread(Q::from_si((bell * (1. - bell) / n).sqrt()));
        }
        // The specks' spread across, √(mean x²), against the diffusion equation's √(2Dt), once
        // they have walked a while (a spread of n places wanders by its share 1/√(2n)).
        let mut spread_row = Row::new(
            "spread across, by the diffusion equation",
            // The law's spread, µm as m (SI by construction).
            Q::<Micrometre>::from_si(sigma * 1e-6),
        );
        if !self.held && self.walk.walkers.steps > 20 {
            let across = (xs.iter().map(|p| p[0] * p[0]).sum::<f64>() / n).sqrt();
            spread_row = spread_row
                .against(Q::<Micrometre>::from_si(across * 1e-6))
                .spread(Q::<Micrometre>::from_si(sigma * 1e-6 / (2. * n).sqrt()));
        }
        vec![
            if self.held { msd } else { msd.against(law) }.row(),
            bell_row.row(),
            spread_row.row(),
            Row::new("time", t).row(),
            // The specks' own steps, by the walk's law, against Stokes and Einstein's.
            Row::new(
                "D, from a step's length and time",
                // The law's number, in µm²/s (SI by construction: 1e-12 m²/s each).
                Q::<SquareMicrometrePerSecond>::from_si(
                    walk_d(self.walk.walkers.step, self.tau.value(), 2.) * 1e-12,
                ),
            )
            .against(self.d())
            .row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // Through a microscope: the round field of view lit from below, the specks where the
        // walks have them (all let go at the middle), the ring their spread √(4Dt) has reached,
        // and a scale bar in micrometres.
        let reach = (4. * self.diffusivity() * 300. * self.tau.value()).sqrt() * 1e6 * 2.2;
        let k = 0.42 / reach.max(1e-9);
        let c = [0.8f32, 0.5f32];
        stage.disc(c, 0.47, [0.02, 0.025, 0.04], 1., 0.);
        for (r, a) in [(0.46f32, 0.06f32), (0.4, 0.06), (0.32, 0.05), (0.22, 0.05)] {
            stage.disc(c, r, [0.75, 0.8, 0.7], a, 0.);
        }
        stage.ring(c, 0.47, kit::pen::BOLD, ink::WALL, 1., 0.);
        let sigma = (4. * self.diffusivity() * self.time()).sqrt() * 1e6;
        stage.ring(c, (sigma * k) as f32, 0.002, ink::GOLD, 0.6, 0.2);
        for p in &self.walk.walkers.pos {
            let at = [(0.8 + p[0] * k) as f32, (0.5 + p[1] * k) as f32];
            let (dx, dy) = (at[0] - c[0], at[1] - c[1]);
            if dx * dx + dy * dy < 0.46 * 0.46 {
                kit::ball(stage, at, 0.006, [0.25, 0.22, 0.2], 0.);
            }
        }
        // A scale bar of a round number of micrometres.
        let um = crate::phys::nice(0.15 / k) / 2.;
        let len = (um * k) as f32;
        let (x, y) = (0.12f32, 0.9f32);
        stage.line([x, y], [x + len, y], kit::pen::BOLD, ink::INK, 0.9, 0.);
        stage.tag(
            [x + len / 2., y - 0.03],
            format!("{} µm", crate::short(um)),
            ink::INK,
            Anchor::Middle,
        );
        kit::note(
            stage,
            format!(
                "{} s; gold ring: √(4Dt) {} µm",
                crate::short(self.time()),
                crate::short(sigma)
            ),
        );
    }
    fn plot(&self) -> Plot {
        let d = self.d();
        let end = self.step_time() * self.walk.limit as f64;
        let top: Q<SquareMicrometre> = (d * end * 4.).to();
        Graph::<Second, SquareMicrometre>::new(
            Axis::new("time", 0., end.value()),
            Axis::new("mean square distance", 0., top.value() * 1.3),
        )
        .measured(
            "specks",
            Trace::Line,
            self.walk_points()
                .into_iter()
                // Seconds, and µm² (1e-12 m² each).
                .map(|[t, r]| (Q::from_si(t), Q::from_si(r * 1e-12))),
            ink::GOLD,
        )
        .law(|t| (d * t * 4.).to())
        .done()
    }
    fn poke(&mut self) {
        self.walk.poke();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.77, 0.48])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("random-walk", &self.walk)]
    }
    crate::inside!(walk);
}

pub const DIFFUSION: crate::Lens = crate::Lens {
    scale: Some(-6),
    params: BROWN_PARAMS,
    switches: &[Switch::part(
        "thermal kicks",
        "random-walk",
        &["mean square distance"],
    )],
    poke: Some("A fresh drop"),
    ..crate::phys::spine::lens_of("diffusion", "4B", |seed| Box::new(Brownian::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh drop, new settings and the kicks switched each start the walk owing nothing of
    /// the last one's step: 0.9 of a step, the restart, then 0.15 of one: no step.
    #[test]
    fn a_fresh_drop_owes_no_part_of_a_step() {
        let restarts: [fn(&mut Brownian); 3] = [
            |m| m.poke(),
            |m| {
                let t = m.kelvin.value();
                m.set(&[t + 10., m.radius.value(), m.viscosity.value()]);
            },
            |m| m.switch(0, false),
        ];
        for (i, restart) in restarts.into_iter().enumerate() {
            let mut m = Brownian::new(1);
            m.step(crate::Dt::new(0.9 / m.walk.rate.per()).unwrap());
            assert_eq!(m.walk.walkers.steps, 0);
            restart(&mut m);
            m.step(crate::Dt::new(0.15 / m.walk.rate.per()).unwrap());
            assert_eq!(m.walk.walkers.steps, 0, "restart {i}");
        }
    }

    #[test]
    fn the_microscope_and_the_plate_read_what_their_models_hold() {
        let shows = |m: &dyn Model, text: String| {
            let mut stage = Stage::default();
            m.draw(&mut stage);
            stage.tags.iter().any(|t| t.text == text)
        };
        let mut b = Brownian::new(3);
        let mut ms = crate::phys::MassSpec::new();
        for _ in 0..60 {
            b.step(crate::dt!(0.1));
            ms.step(crate::dt!(0.1));
        }
        let sigma = (4. * b.diffusivity() * b.time()).sqrt() * 1e6;
        assert!(shows(
            &b,
            format!(
                "{} s; gold ring: √(4Dt) {} µm",
                crate::short(b.time()),
                crate::short(sigma)
            )
        ));
        for x in ms.landed().into_iter().flatten() {
            assert!(shows(&ms, format!("{x} cm", x = crate::short(x))));
        }
    }
    #[test]
    fn the_spread_grows_as_stokes_einstein_says() {
        let mut b = Brownian::new(3);
        for _ in 0..299 {
            b.walk.walkers.step_all();
        }
        b.read();
        let law = 4. * b.diffusivity() * b.time() * 1e12;
        assert!((b.walk.walkers.mean_square() / law - 1.).abs() < 0.1);
        assert!((b.g.variance() / (b.g.sigma * b.g.sigma) - 1.).abs() < 0.15);
        // Water at 25 °C, a sphere of 250 nm: about 0.98 µm²/s.
        assert!(
            (b.diffusivity() * 1e12 - 0.982).abs() < 0.02,
            "{}",
            b.diffusivity() * 1e12
        );
        let mut still = Brownian::new(3);
        still.switch(0, false);
        for _ in 0..100 {
            still.walk.walkers.step_all();
        }
        assert!(still.walk.walkers.mean_square() < 1e-12);
    }
}
