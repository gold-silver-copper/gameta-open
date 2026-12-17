use crate::Switch;
use crate::kit;
use crate::kit::Graph;
use crate::math::Gaussian;
use crate::math::number::square_root_of;
use crate::math::probability::{chance_in, density, walk_of};
use crate::phys::constants;
use crate::phys::thermal::kelvin;
use crate::phys::*;
use crate::units::*;
use crate::{Axis, GAS, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The Maxwell-Boltzmann distribution of speeds for molecules of mass `m` at `t`: the share a
/// unit of speed at `v`, 4/√π a^(3/2) v² e^(−a v²) with a = m/(2kT).
pub fn speed_share(v: Q<MetrePerSecond>, t: Q<Kelvin>, m: Q<Dalton>) -> Q<SecondPerMetre> {
    let a = m.to::<Kilogram>() / (constants::BOLTZMANN * t) * 0.5;
    let fall: Q<Pure> = (a * v * v).to();
    ((a * a * a).sqrt() * v * v * (4. / std::f64::consts::PI.sqrt() * (-fall.value()).exp())).to()
}

/// The speed most molecules of mass `m` have at `t`: √(2kT/m).
pub fn peak_speed(t: Q<Kelvin>, m: Q<Dalton>) -> Q<MetrePerSecond> {
    (constants::BOLTZMANN * t * 2. / m.to::<Kilogram>())
        .sqrt()
        .to()
}

/// The top of a gas's colour scale of speeds, nm/ps (the kernel's unit, 1000 m/s): three
/// times the peak speed at `t` (1 K at least) of molecules of `m`.
pub fn top_speed(t: Q<Kelvin>, m: Q<Dalton>) -> f64 {
    (peak_speed(t.max(Q::new(1.)), m) * 3.).value() / 1000.
}

/// The mean speed of a gas at `t` of molar mass `m`: √(8RT/(πM)).
pub fn mean_speed(t: Q<Kelvin>, m: Q<GramPerMole>) -> Q<MetrePerSecond> {
    (constants::GAS * t / m.to::<KilogramPerMole>() * (8. / std::f64::consts::PI))
        .sqrt()
        .to()
}

/// A gas: many colliding spheres, their speeds counted.
#[derive(Clone)]
pub struct GasSpeeds {
    pub c: Collisions,
    /// One component of the velocity, against the normal law.
    pub g: Gaussian,
    /// The temperature it is held at.
    pub t: Q<Kelvin>,
    /// The temperature it was set to, worked apart from what its thermostat holds: what its
    /// laws are read at.
    set: Q<Kelvin>,
    /// When its molecules were last given one speed: its speeds are judged against their law
    /// once collisions have had [`SETTLES`] to spread them.
    one_speed_at: Q<Picosecond>,
    /// The first molecule's velocity across and up when its kicks began to be counted, each
    /// kick since (what one stretch of time changed it by), and its velocity when the last
    /// was counted.
    pub kicked_from: QV<KilometrePerSecond, 2>,
    pub kicks: Vec<QV<KilometrePerSecond, 2>>,
    kicked_to: QV<KilometrePerSecond, 2>,
}

/// The most kicks kept; past it they are counted again from the velocity now.
const KICKS: usize = 3000;

/// How long collisions take to spread one speed into the gas's spread of speeds, ps.
const SETTLES: Q<Picosecond> = Q::new(35.);

/// The sliders, each in its unit.
const TEMPERATURE: Slider<Kelvin> =
    Slider::new(0, Range::new("temperature", 100., 1000., 300.).sym("T"));
const MASS: Slider<Dalton> = Slider::new(
    1,
    Range::new("molecule's mass", 2., 131., 28.).log().sym("m"),
);

pub const GAS_PARAMS: &[Param] = &[TEMPERATURE.param, MASS.param];

impl GasSpeeds {
    pub fn new(seed: u64) -> Self {
        let mut c = Collisions::new(seed, 260, 0.15);
        c.m.one_speed(300., None);
        c.mark();
        let mut g = Self {
            c,
            g: Gaussian::fed((
                "velocity across",
                crate::units::Given::of::<crate::units::MetrePerSecond>(),
            )),
            t: TEMPERATURE.start(),
            set: TEMPERATURE.start(),
            one_speed_at: Q::new(0.),
            kicked_from: QV::zero(),
            kicks: Vec::new(),
            kicked_to: QV::zero(),
        };
        g.read();
        g
    }
    pub fn m(&self) -> &Molecules {
        &self.c.m
    }
    pub fn mm(&mut self) -> &mut Molecules {
        &mut self.c.m
    }
    pub fn read(&mut self) {
        let m = self.c.m.molar(0).to::<KilogramPerMole>().value();
        self.g.show(self.across(), self.spread_across(m));
    }
    /// The first kind's velocities across, m/s.
    fn across(&self) -> Vec<f64> {
        let m = &self.c.m;
        let first = m.balls.iter().filter(|b| b.kind == 0);
        first.map(|b| m.along(b, 0).value()).collect()
    }
    /// The spread of one component of the velocity at the temperature held, √(RT/M) (the
    /// root's own), `m` the molar mass in kg/mol.
    fn spread_across(&self, m: f64) -> f64 {
        square_root_of(GAS * self.t.value() / m)
    }
    pub fn advance(&mut self, ps: crate::Dt) {
        // A run of no time kicks nothing.
        if ps == crate::Dt::ZERO {
            return;
        }
        let before = self.first_velocity();
        if before != self.kicked_to || self.kicks.len() >= KICKS {
            // Changed outside the gas's own motion (a slider, a new start), or kept long
            // enough: counted again from here.
            self.kicked_from = before;
            self.kicks.clear();
        }
        self.c.advance(ps);
        let after = self.first_velocity();
        self.kicks.push(after - before);
        self.kicked_to = after;
        self.read();
    }
    /// The first molecule's velocity across and up (the kernel's nm/ps).
    fn first_velocity(&self) -> QV<KilometrePerSecond, 2> {
        QV::new(self.c.m.balls.first().map_or([0.; 2], |b| [b.v[0], b.v[1]]))
    }
    /// The speeds of the first kind of molecule, m/s (in a mixture, each kind has its own
    /// spread; the first is the one measured against its mass's law).
    pub fn speeds(&self) -> impl Iterator<Item = f64> + '_ {
        self.c
            .m
            .balls
            .iter()
            .filter(|b| b.kind == 0)
            .map(|b| self.c.m.speed(b).value())
    }
    /// The temperature it is held at, and its molecules' molar mass.
    pub fn temperature(&self) -> Q<Kelvin> {
        self.t
    }
    pub fn molar_mass(&self) -> Q<GramPerMole> {
        self.c.m.molar(0)
    }
    /// The mass of one molecule of the first kind: its molar mass over Avogadro's number,
    /// M k/R.
    pub fn molecule_mass(&self) -> Q<Dalton> {
        (self.molar_mass() * constants::BOLTZMANN / constants::GAS).to()
    }
    /// The speeds of the first kind of molecule.
    pub fn speed_list(&self) -> Vec<Q<MetrePerSecond>> {
        let m = &self.c.m;
        m.balls
            .iter()
            .filter(|b| b.kind == 0)
            .map(|b| m.speed(b))
            .collect()
    }
    pub fn set_t(&mut self, t: Q<Kelvin>) {
        self.set = t;
        if t != self.t {
            self.t = t;
            self.c.t = t;
            self.c.m.thermostat(t.value(), None);
            self.c.mark();
        }
    }
    /// The first kind's speeds as a density over `bins` bins from 0 to `top` m/s: each bin's
    /// middle (m/s) and its share a unit of speed (s/m).
    pub fn histogram(&self, bins: usize, top: f64) -> Vec<[f64; 2]> {
        let speeds: Vec<f64> = self.speeds().collect();
        crate::algebra::ensemble::density_bars(&speeds, 0., top, bins)
    }
}

/// Bins of the speeds' panel in three dimensions, and its height: the law's peak is this share of it.
pub const SPEED_BINS: usize = 28;
const PANEL_PEAK: f64 = 0.62;

impl Model for GasSpeeds {
    fn set(&mut self, values: &[f64]) {
        let set = TEMPERATURE.read(values);
        let m = MASS.read(values).value();
        if m != self.c.m.mass[0] {
            self.c.m.mass = [m; 2];
            self.c.m.thermostat(self.t.value(), None);
            self.c.mark();
        }
        // The thermostat holds the kelvin of the temperature set, by temperature's own law
        // from its Celsius.
        self.set_t(kelvin(Q::<DegreeCelsius>::from_absolute(set)));
        self.set = set;
        self.read();
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.c.m.collide {
            self.c.m.collide = on;
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 6.);
    }
    fn observables(&self) -> Vec<Observable> {
        let speeds = self.speed_list();
        let n = speeds.len().max(1) as f64;
        // The laws at the temperature set, apart from what the thermostat holds.
        let (t, molar, m) = (self.set, self.molar_mass(), self.molecule_mass());
        // Its speeds are judged once collisions have spread the one speed it was given; the
        // walk of the first molecule's kicks once a kick has been counted since it was set.
        let settling = self.c.m.clock() - self.one_speed_at < SETTLES;
        let spread = |o: Observable| if settling { o.waiting() } else { o };
        let unwalked = self.kicks.is_empty() || self.first_velocity() != self.kicked_to;
        let walking = |o: Observable| if unwalked { o.waiting() } else { o };
        let zero = Q::<MetrePerSecond>::new(0.);
        let kicks: Vec<[f64; 2]> = self.kicks.iter().map(|k| k.values()).collect();
        let km_s = Q::<KilometrePerSecond>::new(1.);
        let mean = speeds.iter().fold(zero, |s, v| s + *v) / n;
        let squares = speeds.iter().fold(zero * zero, |s, v| s + *v * *v) / n;
        let rms: Q<MetrePerSecond> = squares.sqrt().to();
        // The share slower than the most probable speed, against the law's integral.
        let vp = peak_speed(t, m);
        let slow = speeds.iter().filter(|v| **v < vp).count() as f64 / n;
        let dv = vp / 400.;
        let law_slow = (0..400).fold(Q::<Pure>::new(0.), |s, i| {
            s + (speed_share(dv * (f64::from(i) + 0.5), t, m) * dv).to()
        });
        let p = law_slow.value();
        // One component of the velocity: the share within one spread of 0, σ = √(RT/M), by the
        // bell of the spread the root's law gives, its density added up between −σ and σ (the
        // Gaussian's and the density's own laws), against the share counted (its chance spread
        // √(p(1 − p)/n)).
        let kg = molar.to::<KilogramPerMole>().value();
        let sigma = (GAS * t.value() / kg).sqrt();
        let bell_spread = self.spread_across(kg);
        let across = self.across();
        let k = across.len().max(1) as f64;
        let within = across.iter().filter(|v| v.abs() < sigma).count() as f64 / k;
        let bell = chance_in(|x| density(x, 0., bell_spread), -sigma, sigma);
        vec![
            // The law's share, a pure number (SI by construction).
            spread(
                Row::new(
                    "within one spread across, by the bell",
                    Q::<Pure>::from_si(bell),
                )
                .against(Q::<Pure>::from_si(within))
                .spread(Q::from_si((bell * (1. - bell) / k).sqrt()))
                .row(),
            ),
            // A share counted over n molecules: its chance spread is √(p (1 − p) / n).
            spread(
                Row::new("share slower than most probable", Q::<Pure>::from_si(slow))
                    .against(law_slow)
                    .spread(Q::from_si((p * (1. - p) / n).sqrt()))
                    .row(),
            ),
            spread(
                Row::new("mean speed", mean)
                    .against(mean_speed(t, molar))
                    .row(),
            ),
            // The first molecule's velocity across: where its kicks have walked it from where
            // they began to be counted (the random walk's own), against its velocity now.
            walking(
                Row::new(
                    "the first molecule's velocity across, its kicks walked",
                    // The law's number, in the kernel's nm/ps (km/s).
                    (self.kicked_from.get(0) + km_s * walk_of(&kicks)[0]).to::<MetrePerSecond>(),
                )
                .against(self.first_velocity().get(0).to())
                .row(),
            ),
            // The motion's temperature is its energy, so its root mean square speed is
            // √(3RT/M) by the thermostat's making: shown, not scored.
            Row::new("rms speed", rms).row(),
            Row::new(
                "temperature of the motion",
                self.c.m.motion_temperature(None),
            )
            .row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let top = top_speed(self.t, self.c.m.first_mass());
        self.c
            .m
            .draw_box(stage, 0.105, |_, s| ink::heat((s / top) as f32));
        kit::note(
            stage,
            format!(
                "{} molecules, {} ps",
                self.c.m.balls.len(),
                crate::short(self.c.m.time)
            ),
        );
    }
    fn plot(&self) -> Plot {
        let (t, m) = (self.temperature(), self.molecule_mass());
        let top = peak_speed(t, m) * 3.;
        let bars =
            crate::phys::kinematics::measure::pairs(&self.histogram(SPEED_BINS, top.value()));
        let peak = speed_share(peak_speed(t, m), t, m);
        Graph::<MetrePerSecond, SecondPerMetre>::new(
            Axis::new("speed", 0., top.value()),
            Axis::new("share", 0., peak.value() * 1.8),
        )
        .measured("molecules", Trace::Bars, bars, ink::COOL)
        .law_named("Maxwell-Boltzmann", |v| speed_share(v, t, m))
        .done()
    }
    fn poke(&mut self) {
        self.c.m.one_speed(self.t.value(), None);
        self.one_speed_at = self.c.m.clock();
        self.c.mark();
        self.read();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.55])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("collisions", &self.c)]
    }
    /// The gas in its sealed glass box in three dimensions, every molecule where the model
    /// has it, coloured by its speed; beside it a panel of the speeds counted in bins, in the
    /// same colours, under the Maxwell-Boltzmann curve at the temperature set.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let m = self.c.m.first_mass();
        let top = top_speed(self.t, m);
        let share = |v: f64| speed_share(Q::new(1.) * v, self.t, m).value();
        let mut s = crate::phys::gas_solid(
            &self.c.m,
            crate::phys::GasVessel::Sealed,
            0.3,
            |_, v| (v / top).min(0.999) as f32,
            false,
            0.,
        );
        let full = share(peak_speed(self.t, m).value()) / PANEL_PEAK;
        let bars: Vec<f64> = self
            .histogram(SPEED_BINS, top)
            .iter()
            .map(|[_, b]| b / full)
            .collect();
        let width = top / SPEED_BINS as f64;
        let law: Vec<f64> = (0..SPEED_BINS)
            .map(|i| share((i as f64 + 0.5) * width) / full)
            .collect();
        let (x0, y0, w, h, z) = (1.7f32, -0.85f32, 2.6f32, 2.0f32, 0.5f32);
        crate::phys::gas_panel(&mut s, [x0, y0], [w, h], z, &bars, &law);
        s.label([x0, y0 - 0.12, z], "0", ink::MUTED);
        s.label(
            [x0 + w, y0 - 0.12, z],
            format!("{} m/s", crate::short(top)),
            ink::MUTED,
        );
        s.label([x0 + w * 0.5, y0 + h + 0.15, z], "speed", ink::INK);
        s.view = crate::solid::View {
            at: [1.35, -0.1, 0.],
            distance: 7.,
            yaw: 0.05,
            pitch: 0.22,
        };
        kit::note(
            &mut s.flat,
            format!(
                "{} molecules, {} ps",
                self.c.m.balls.len(),
                crate::short(self.c.m.time)
            ),
        );
        Some(s)
    }
    crate::inside!(switch: c);
    // Through a holder, collisions between molecules come and go without a new start.
    fn switch_held(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.c.m.collide = on;
        }
    }
}

pub const GAS_SPEEDS: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("maxwell-boltzmann"),
    params: GAS_PARAMS,
    switches: &[Switch::part(
        "collisions between molecules",
        "collisions",
        &["share slower than most probable", "mean speed"],
    )],
    poke: Some("One speed for all"),
    ..crate::phys::spine::lens_of("gas-speeds", "4B", |seed| Box::new(GasSpeeds::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A run of no time kicks the first molecule nothing: no kick is kept.
    #[test]
    fn a_run_of_no_time_keeps_no_kick() {
        let mut g = GasSpeeds::new(1);
        g.advance(crate::dt!(1.));
        let n = g.kicks.len();
        g.advance(crate::dt!(0.));
        assert_eq!(g.kicks.len(), n);
    }

    /// X1: a step or run of a time that is not a finite time kicks nothing: none can be made.
    #[test]
    fn a_run_of_no_finite_time_keeps_no_kick() {
        for bad in [f64::NAN, f64::INFINITY] {
            let mut g = GasSpeeds::new(1);
            if let Some(dt) = crate::Dt::new(bad) {
                g.advance(dt);
                g.step(dt);
            }
            assert!(g.kicks.is_empty(), "{bad}: {:?}", g.kicks);
        }
    }

    /// The root of the mean square speed of a gas at `t` of molar mass `m`: √(3RT/M).
    fn rms_speed(t: Q<Kelvin>, m: Q<GramPerMole>) -> Q<MetrePerSecond> {
        (constants::GAS * t / m.to::<KilogramPerMole>() * 3.)
            .sqrt()
            .to()
    }
    #[test]
    fn collisions_alone_bring_maxwell_boltzmann_and_without_them_nothing_changes() {
        let mut g = GasSpeeds::new(2);
        g.advance(crate::dt!(150.));
        let mut slow = 0.;
        let mut seen = 0.;
        let (t, m) = (Q::<Kelvin>::new(300.), Q::<Dalton>::new(28.));
        let vp = peak_speed(t, m).value();
        for _ in 0..30 {
            g.advance(crate::dt!(5.));
            for v in g.speeds() {
                seen += 1.;
                slow += f64::from(u8::from(v < vp));
            }
        }
        let law: f64 = (0..2000)
            .map(|i| {
                speed_share(Q::new((f64::from(i) + 0.5) * vp / 2000.), t, m).value() * vp / 2000.
            })
            .sum();
        assert!(
            (slow / seen - law).abs() < 0.03,
            "{} against {law}",
            slow / seen
        );
        // One velocity component is normal, with variance RT/M.
        assert!((g.g.variance() / (g.g.sigma * g.g.sigma) - 1.).abs() < 0.15);
        // √(3RT/M) and √(8RT/(πM)) for nitrogen at 300 K, worked by hand.
        let n2 = (Q::<Kelvin>::new(300.), Q::<GramPerMole>::new(28.));
        assert!((rms_speed(n2.0, n2.1).value() - 516.9).abs() < 0.5);
        assert!((mean_speed(n2.0, n2.1).value() - 476.2).abs() < 0.5);
        let mut frozen = GasSpeeds::new(2);
        frozen.switch(0, false);
        frozen.advance(crate::dt!(150.));
        let first = frozen.speeds().next().unwrap_or(0.);
        assert!(frozen.speeds().all(|v| (v - first).abs() < 1e-6));
    }
}
