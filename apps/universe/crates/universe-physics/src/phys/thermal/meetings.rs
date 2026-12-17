//! How often molecules meet: in the gas of hard spheres, collisions between
//! two kinds are counted and set against collision theory, Z = σ ⟨v_rel⟩
//! N_A N_B / V. The count a pair a unit of volume is the rate coefficient a
//! reaction inherits.

use crate::Switch;
use crate::kit;
use crate::kit::Graph;
use crate::math::number::{power_of, square_root_of};
use crate::math::probability::{ends_within, poisson};
use crate::math::trigonometry::{cos, sin};
use crate::phys::{GasSpeeds, Measured, Molecules, constants};
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::PI;

/// The gas with two kinds, its meetings counted.
#[derive(Clone)]
pub struct Meetings {
    pub gas: GasSpeeds,
    /// Meetings counted (AA, AB, BB) since the settings last changed, and the gas's clock then.
    counted: [f64; 3],
    since: Q<Picosecond>,
    tried: Vec<(Q<Kelvin>, Q<PerPicosecond>)>,
    /// Windows of [`WINDOW`] counted since the restart: with no A–B meeting, with one, with
    /// more; and the time owed to the next window, ps.
    windows: [u64; 3],
    owed: Q<Picosecond>,
}

/// The window the A–B meetings are counted in, and the gas's time a second shows.
const WINDOW: Q<Picosecond> = Q::new(0.1);
/// The meetings of a kind counted before their rate is read.
const COUNTED: f64 = 10.;
const SHOWN: Q<Picosecond> = Q::new(6.);

/// The sliders, each in its unit.
const TEMPERATURE: Slider<Kelvin> =
    Slider::new(0, Range::new("temperature", 150., 900., 300.).sym("T"));
const MASS_B: Slider<GramPerMole> = Slider::new(
    1,
    Range::new("molar mass of B", 4., 120., 28.)
        .log()
        .sym("M_B"),
);

const MEET_PARAMS: &[Param] = &[TEMPERATURE.param, MASS_B.param];

impl Meetings {
    pub fn new(seed: u64) -> Self {
        let mut gas = GasSpeeds::new(seed);
        for (i, b) in gas.mm().balls.iter_mut().enumerate() {
            b.kind = i % 2;
        }
        gas.mm().light_meetings = true;
        let mut m = Self {
            gas,
            counted: [0.; 3],
            since: Q::new(0.),
            tried: Vec::new(),
            windows: [0; 3],
            owed: Q::new(0.),
        };
        m.restart();
        m
    }
    fn restart(&mut self) {
        let t = self.gas.t.value();
        self.gas.mm().one_speed(t, None);
        self.gas.mm().pairs = [0.; 3];
        self.counted = [0.; 3];
        self.since = self.gas.m().clock();
        self.windows = [0; 3];
        self.owed = Q::new(0.);
    }
    /// The windows counted, and the share of them with no A–B meeting and with one.
    fn shares(&self) -> (f64, f64, f64) {
        let [none, one, more] = self.windows.map(|w| w as f64);
        let n = none + one + more;
        (n, none / n.max(1.), one / n.max(1.))
    }
    pub fn m(&self) -> &Molecules {
        self.gas.m()
    }
    /// The mean speed of kind `a` relative to kind `b`, √(8RT/(πμ)), μ their reduced molar mass.
    fn relative_speed(&self, a: usize, b: usize) -> Q<MetrePerSecond> {
        let m = self.m();
        let (ma, mb) = (m.molar(a), m.molar(b));
        let mu: Q<GramPerMole> = (ma * mb / (ma + mb)).to();
        (constants::GAS * self.gas.temperature() / mu.to::<KilogramPerMole>() * (8. / PI))
            .sqrt()
            .to()
    }
    /// The target a sphere sweeps: σ = π d², d its diameter.
    fn cross_section(&self) -> Q<SquareMetre> {
        let d = self.m().sphere_radius() * 2.;
        (d * d * PI).to()
    }
    /// Collision theory, σ ⟨v_rel⟩ n², counts the meetings of an endless gas of points. The
    /// gas is hard spheres in a walled box, which changes two things. A molecule near a wall
    /// cannot meet a partner on the wall's side: with the directions of contact spread evenly
    /// over the sphere, the share of meetings left is the mean over those directions n of
    /// ∏ₐ (1 − 2r|nₐ|/Lₐ), Lₐ the lengths the centres move in. And partners crowd at contact:
    /// at a packing fraction η they meet more often by the contact value of the pair density,
    /// (1 − η/2)/(1 − η)³ (Carnahan and Starling). The factor on collision theory.
    pub fn in_the_box(&self) -> Q<Pure> {
        let m = self.m();
        let d = 2. * m.radius;
        let inner: Vec<f64> = m.size.iter().map(|l| (l - d).max(1e-9)).collect();
        // Directions spread evenly: a Fibonacci lattice on the sphere.
        let n = 4000;
        let golden = PI * (3. - square_root_of(5.));
        let walls = (0..n)
            .map(|i| {
                let z = 1. - 2. * (i as f64 + 0.5) / n as f64;
                let rho = square_root_of((1. - z * z).max(0.));
                let a = golden * i as f64;
                [rho * cos(a), rho * sin(a), z]
                    .iter()
                    .zip(&inner)
                    .map(|(c, l)| (1. - d * c.abs() / l).max(0.))
                    .product::<f64>()
            })
            .sum::<f64>()
            / n as f64;
        let whole: f64 = m.size.iter().product();
        let eta = m.balls.len() as f64 * 4. / 3. * PI * power_of(m.radius, 3) / whole.max(1e-9);
        // A share, a pure number (SI by construction).
        Q::from_si(walls * (1. - eta / 2.) / power_of(1. - eta, 3))
    }
    /// Collision theory's rate of meetings of kinds `a` and `b`: σ ⟨v_rel⟩ N_A N_B / V (like
    /// with like, the pairs N(N − 1)/2), for the spheres in their box ([`Self::in_the_box`]).
    pub fn meeting_law(&self, a: usize, b: usize) -> Q<PerPicosecond> {
        let m = self.m();
        let (na, nb) = (m.molecules(Some(a)), m.molecules(Some(b)));
        let pairs: Q<count::Pairs> = if a == b {
            (na * (na - Q::new(1.)) * 0.5).to()
        } else {
            (na * nb).to()
        };
        (self.cross_section() * self.relative_speed(a, b) * pairs / m.space() * self.in_the_box())
            .to()
    }
    /// How far one A goes between meetings, by the law: its mean speed over the meetings one A
    /// has a picosecond (with A, twice the pairs' rate over N_A; with B, the pairs' rate over
    /// N_A), λ = 1/(σ ((N_A − 1)/V √2 + N_B/V √(1 + M_A/M_B))), the meetings as the box has
    /// them: an A's partners of its own kind are the other N_A − 1.
    pub fn free_path_law(&self) -> Q<Nanometre> {
        let m = self.m();
        let (ma, mb) = (m.molar(0), m.molar(1));
        let others = (m.molecules(Some(0)) - Q::new(1.)).max(Q::new(0.));
        let heavier: Q<Pure> = (ma / mb).to();
        let crowd = others / m.space() * std::f64::consts::SQRT_2
            + m.molecules(Some(1)) / m.space() * (1. + heavier.value()).sqrt();
        (Q::<Pure>::new(1.) / (self.cross_section() * crowd * self.in_the_box())).to()
    }
    /// How far one A went between meetings, measured: the mean speed its molecules have over
    /// the meetings each had a picosecond, counted.
    pub fn free_path(&self) -> Q<Nanometre> {
        let m = self.m();
        let a = m.molecules(Some(0));
        let speeds: Vec<Q<MetrePerSecond>> = m
            .balls
            .iter()
            .filter(|b| b.kind == 0)
            .map(|b| m.speed(b))
            .collect();
        let mean = speeds
            .iter()
            .fold(Q::<MetrePerSecond>::new(0.), |s, v| s + *v)
            / (speeds.len().max(1) as f64);
        let each: Q<PerPicosecond> =
            ((self.meeting_rate(0) * 2. + self.meeting_rate(1)) / a.max(Q::new(1.))).to();
        (mean / each.max(Q::new(1e-12))).to()
    }
    /// Measured meetings a ps of each pairing.
    /// The time the meetings were counted over.
    pub fn span(&self) -> Q<Picosecond> {
        self.m().clock() - self.since
    }
    pub fn meeting_rate(&self, k: usize) -> Q<PerPicosecond> {
        // The kernel's number is in SI by construction.
        let n: Q<count::Collisions> = Q::from_si(self.counted.get(k).copied().unwrap_or(0.));
        (n / self.span().max(Q::new(1e-9))).to()
    }
    /// Collision theory's rate of meetings of kinds `a` and `b`, a ps, as a number (for
    /// chemistry's lenses).
    pub fn law(&self, a: usize, b: usize) -> f64 {
        self.meeting_law(a, b).value()
    }
    /// Measured meetings a ps of each pairing, as a number.
    pub fn rate(&self, k: usize) -> f64 {
        self.meeting_rate(k).value()
    }
    /// The measured rate coefficient of like with like, nm³/ps a pair.
    pub fn coefficient(&self) -> f64 {
        let m = self.m();
        let na = m.count(Some(0)) as f64;
        let pairs = na * (na - 1.) / 2.;
        self.rate(0) * m.volume() / pairs.max(1.)
    }
    /// The measured rate coefficient of A with B, nm³/ps a pair.
    pub fn coefficient_between(&self) -> f64 {
        let m = self.m();
        let pairs = m.count(Some(0)) as f64 * m.count(Some(1)) as f64;
        self.rate(1) * m.volume() / pairs.max(1.)
    }
    /// The law's rate coefficient of like with like, nm³/ps a pair.
    pub fn coefficient_law(&self) -> f64 {
        let m = self.m();
        let na = m.count(Some(0)) as f64;
        self.law(0, 0) * m.volume() / (na * (na - 1.) / 2.).max(1.)
    }
    pub fn advance(&mut self, ps: crate::Dt) {
        let before = self.gas.m().pairs;
        self.gas.advance(ps);
        let after = self.gas.m().pairs;
        for ((c, a), b) in self.counted.iter_mut().zip(after).zip(before) {
            *c += a - b;
        }
    }
}

impl Model for Meetings {
    fn set(&mut self, values: &[f64]) {
        let (t, mb) = (TEMPERATURE.read(values), MASS_B.read(values).value());
        let m0 = self.gas.m().mass[0];
        if mb != self.gas.m().mass[1] {
            self.gas.mm().mass = [m0, mb];
            self.tried.clear();
            self.restart();
        }
        if t != self.gas.t {
            self.gas.set_t(t);
            self.restart();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.gas.mm().collide {
            self.gas.mm().collide = on;
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // The time a frame shows, in windows of the same length, each one's A–B meetings
        // counted.
        self.owed = self.owed + SHOWN * dt.at_most(0.1).s();
        while self.owed > WINDOW * (1. - 1e-9) {
            let before = self.counted[1];
            self.advance(crate::Dt::new(WINDOW.value()).unwrap_or_default());
            self.owed = self.owed - WINDOW;
            let met = (self.counted[1] - before).round().clamp(0., 2.) as usize;
            if let Some(w) = self.windows.get_mut(met) {
                *w += 1;
            }
        }
        let (t, r) = (self.gas.temperature(), self.meeting_rate(1));
        if self.span() > Q::new(20.) {
            self.tried.retain(|p| (p.0 - t).abs() > Q::new(10.));
            self.tried.push((t, r));
        }
    }
    fn observables(&self) -> Vec<Observable> {
        // The meetings are counted events: a rate wanders by its count's square root, a bell
        // about the rate once some ten are counted (Poisson's count of 10 or more); fewer, and
        // no rate is measured yet, until the time in which the law expects three times as many
        // has passed (then too few counted is itself a miss: with no meetings at all, none).
        let span = self.span();
        let measured = |n: f64, law: Q<PerPicosecond>| {
            span.value() > 0. && (n >= COUNTED || (law * span).value() >= 3. * COUNTED)
        };
        let row = |name, k: usize, a, b| {
            let n = self.counted.get(k).copied().unwrap_or(0.);
            let law = self.meeting_law(a, b);
            Row::new(name, self.meeting_rate(k))
                .against(law)
                .spread(self.meeting_rate(k) / n.max(1.).sqrt())
                .row()
                .waiting_if(!measured(n, law))
        };
        let mut out = vec![
            row("A meets B, a ps", 1, 0, 1),
            row("A meets A, a ps", 0, 0, 0),
            row("B meets B, a ps", 2, 1, 1),
        ];
        let a_met = self.counted[0] + self.counted[1];
        if a_met > 0. {
            out.push(
                Row::new("A's free path", self.free_path())
                    .against(self.free_path_law())
                    .row()
                    .waiting_if(!measured(
                        a_met,
                        self.meeting_law(0, 0) + self.meeting_law(0, 1),
                    )),
            );
        }
        let (n, none, one) = self.shares();
        if n > 0. {
            // The meetings a window holds on average, counted: Poisson's chance of exactly
            // one, and the exponential's chance the wait for the next ends within a window,
            // each against the share of windows counted, within its chance spread.
            let rate = self.meeting_rate(1).value();
            let chance = |p: f64| Q::<Pure>::from_si((p * (1. - p) / n).sqrt());
            out.push(
                Row::new(
                    "windows with one A–B meeting, by Poisson",
                    // The law's chance, a pure number (SI by construction).
                    Q::<Pure>::from_si(poisson(rate * WINDOW.value(), 1)),
                )
                .against(Q::from_si(one))
                .spread(chance(one))
                .row(),
            );
            out.push(
                Row::new(
                    "windows with an A–B meeting, by the exponential",
                    // The law's chance, a pure number (SI by construction).
                    Q::<Pure>::from_si(ends_within(rate, WINDOW.value())),
                )
                .against(Q::from_si(1. - none))
                .spread(chance(none))
                .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        self.m().draw_box(stage, 0.105, |b, _| {
            if b.kind == 0 { ink::COOL } else { ink::WARM }
        });
        kit::note(
            stage,
            format!(
                "{} meetings counted in {} ps",
                crate::short(self.counted.iter().sum::<f64>()),
                crate::short(self.span().value())
            ),
        );
    }
    fn plot(&self) -> Plot {
        let at = |t: Q<Kelvin>| {
            let mut m = self.clone();
            m.gas.t = t;
            m.meeting_law(0, 1)
        };
        let top = at(TEMPERATURE.max()).value();
        Graph::<Kelvin, PerPicosecond>::new(
            Axis::new("temperature", 150., 900.),
            Axis::new("A meets B, a ps", 0., top * 1.2),
        )
        .law(at)
        .measured("counted", Trace::Dots, self.tried.clone(), ink::WARM)
        .done()
    }
    fn poke(&mut self) {
        self.restart();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.55])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("gas-speeds", &self.gas)]
    }
    /// The two kinds in their sealed glass box in three dimensions, A blue and B orange, each
    /// where the model has it; the two of every meeting lit gold for a picosecond after it.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = crate::phys::gas_solid(
            self.m(),
            crate::phys::GasVessel::Sealed,
            0.3,
            |b, _| if b.kind == 0 { 2. } else { 3. },
            true,
            0.,
        );
        let m = self.m();
        kit::note(
            &mut s.flat,
            format!(
                "{} meetings counted in {} ps",
                crate::short(self.counted.iter().sum::<f64>()),
                crate::short(self.span().value())
            ),
        );
        s.flat.tag(
            [0.06, 0.14],
            format!("A {} g/mol", crate::short(m.mass[0])),
            ink::COOL,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.21],
            format!("B {} g/mol", crate::short(m.mass[1])),
            ink::WARM,
            Anchor::Start,
        );
        s.view = crate::solid::View {
            at: [0., -0.1, 0.],
            distance: 5.4,
            yaw: 0.35,
            pitch: 0.3,
        };
        Some(s)
    }
    crate::inside!(gas);
}

pub const MEETINGS: crate::Lens = crate::Lens {
    scale: Some(-9),
    params: MEET_PARAMS,
    switches: &[Switch::part(
        "collisions between molecules",
        "gas-speeds",
        &["A meets B, a ps", "A meets A, a ps"],
    )],
    poke: Some("Count again"),
    ..crate::phys::spine::lens_of("meetings", "5E", |seed| Box::new(Meetings::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meetings_counted_in_the_gas_are_collision_theorys() {
        let mut m = Meetings::new(1);
        m.advance(crate::dt!(400.));
        for (k, (a, b)) in [(0, 0), (1, 1), (0, 1)].into_iter().enumerate() {
            let pairing = [0, 2, 1][k];
            let (got, law) = (m.rate(pairing), m.law(a, b));
            // Within the gate's bar of the law, 5% either side.
            assert!((got / law - 1.).abs() <= 0.05, "{a}{b}: {got} {law}");
        }
        let mut heavy = Meetings::new(1);
        heavy.set(&[300., 112.]);
        heavy.advance(crate::dt!(400.));
        // Heavier B is slower: fewer meetings, by the square root of the reduced masses.
        assert!(heavy.rate(1) < m.rate(1) * 0.85);
        // How far an A goes between meetings, counted, is the law's free path: with equal
        // masses 1/(σ n √2) for n the crowding of one A's partners, every other molecule (an A
        // never meets itself), the kinds alike.
        let law = m.free_path_law().value();
        let gas = m.m();
        let n = (gas.balls.len() as f64 - 1.) / gas.volume();
        let by_hand = 1.
            / (std::f64::consts::PI * (2. * gas.radius).powi(2) * n * 2f64.sqrt())
            / m.in_the_box().value();
        assert!((law / by_hand - 1.).abs() < 1e-9, "{law} {by_hand}");
        // One gas's free path wanders by its speeds' spread (a few per cent for 130 A's) and
        // its count's: over four gases, within 3 %.
        let got = (1..5)
            .map(|seed| {
                let mut g = Meetings::new(seed);
                g.advance(crate::dt!(400.));
                g.free_path().value() / g.free_path_law().value()
            })
            .sum::<f64>()
            / 4.;
        assert!((got - 1.).abs() <= 0.03, "{got} {law}");
    }

    #[test]
    fn the_gas_meets_as_collision_theory_says_for_spheres_in_a_box() {
        // Over several gases, the meetings counted against the law with the walls and the
        // crowding at contact: within 1.5 % on the mean, where the bare law is off by more
        // than its walls take.
        let (mut bare, mut boxed, n) = (0., 0., 8);
        for seed in 0..n {
            let mut g = Meetings::new(40 + seed);
            g.advance(crate::dt!(400.));
            let law = g.coefficient_law();
            boxed += g.coefficient() / law;
            bare += g.coefficient() / (law / g.in_the_box().value());
        }
        let (bare, boxed) = (bare / n as f64, boxed / n as f64);
        let f = Meetings::new(1).in_the_box().value();
        assert!((0.93..0.98).contains(&f), "{f}");
        assert!((boxed - 1.).abs() < 0.015, "boxed {boxed}, bare {bare}");
    }
}
