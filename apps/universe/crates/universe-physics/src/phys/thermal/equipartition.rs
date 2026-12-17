//! Equipartition: a gas whose molecules all start moving along one direction, their whole
//! energy in it; collisions share it out until each direction holds, on average, ½RT a mole
//! (½kT a molecule), the same for all three.

use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::number::square_root_of;
use crate::math::probability::{chance_in, density};
use crate::phys::constants::GAS;
use crate::phys::{GasSpeeds, Measured, Molecules};
use crate::units::*;
use crate::{
    Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Tape, Trace, ink,
};

/// The sliders, each in its unit.
const TEMPERATURE: Slider<Kelvin> =
    Slider::new(0, Range::new("temperature", 100., 1000., 300.).sym("T"));
const MOLAR_MASS: Slider<GramPerMole> =
    Slider::new(1, Range::new("molar mass", 2., 131., 28.).log().sym("M"));

pub const SHARE_PARAMS: &[Param] = &[TEMPERATURE.param, MOLAR_MASS.param];

/// What each direction of motion holds on average, a mole: ½RT.
pub fn equipartition(t: Q<Kelvin>) -> Q<KilojoulePerMole> {
    (GAS * t / 2.).to()
}

static LAW: crate::law::Law = crate::law::Law::new("equipartition");

/// Equipartition's own law, as a law called: what each direction of a body's motion holds on
/// average at `t` kelvin, ½·k·T (J).
pub fn share_each(t: f64) -> f64 {
    LAW.gives(0.5 * crate::phys::constants::BOLTZMANN.value() * t)
}

/// The gas, started with every molecule along x.
#[derive(Clone)]
pub struct Sharing {
    pub gas: GasSpeeds,
    /// Each direction's mean energy over the time (picoseconds, kJ/mol), in SI.
    pub trace: [Tape; 3],
    /// The meetings counted when it was last let go: each molecule's meetings since tell
    /// whether the motion has been shared.
    met_from: Q<count::Collisions>,
}

const MEETING: Q<count::Collisions> = Q::new(1.);
/// Meetings a molecule has on average before its motion is shared among the directions.
const MEETINGS_TO_SHARE: f64 = 5.;
/// The gas's own time, ps, from which its shares are judged whether or not its molecules met:
/// two-thirds of the 150 ps it runs before it is let go again.
const SHARED_BY: f64 = 100.;

impl Sharing {
    pub fn new(seed: u64) -> Self {
        let mut s = Self {
            gas: GasSpeeds::new(seed),
            trace: [Tape::new(400), Tape::new(400), Tape::new(400)],
            met_from: Q::new(0.),
        };
        // The molecules start on a lattice, in lines along x, where every meeting would be
        // head-on and keep the motion along x: a while of free running scatters them first.
        s.gas.advance(crate::dt!(20.));
        s.again();
        s
    }
    pub fn m(&self) -> &Molecules {
        self.gas.m()
    }
    /// Every molecule along x, either way, at the speed that gives the gas its temperature.
    pub fn again(&mut self) {
        let t = self.gas.t.value();
        let r = crate::phys::R;
        let m = self.gas.mm();
        for (i, b) in m.balls.iter_mut().enumerate() {
            let speed = square_root_of(3. * r * t / m.mass[0]);
            let way = if i % 2 == 0 { 1. } else { -1. };
            b.v = [way * speed, 0., 0.];
        }
        m.time = 0.;
        self.met_from = MEETING * m.pairs.iter().sum::<f64>();
        self.gas.c.mark();
        self.trace.iter_mut().for_each(Tape::clear);
    }
    /// Meetings each molecule has had, on average, since it was let go (two in each).
    fn meetings_each(&self) -> f64 {
        let m = self.m();
        2. * (m.pairs.iter().sum::<f64>() - self.met_from.value()) / m.balls.len().max(1) as f64
    }
    /// The mean energy of the motion along `axis`, a mole: ½ M ⟨v²⟩ along it.
    pub fn along(&self, axis: usize) -> Q<KilojoulePerMole> {
        self.m().motion_along(axis)
    }
    /// The temperature the gas's whole energy makes.
    pub fn temperature(&self) -> Q<Kelvin> {
        self.m().motion_temperature(None)
    }
    /// The chance spread of a direction's mean about ½RT once shared: each molecule's energy
    /// along one direction has a spread √2 times its mean, and the mean of n has 1/√n of it.
    pub fn spread(&self) -> Q<KilojoulePerMole> {
        let n = self.m().molecules(None).max(Q::new(1.));
        equipartition(self.temperature()) * (2. / n.value()).sqrt()
    }
    pub fn advance(&mut self, ps: crate::Dt) {
        self.gas.advance(ps);
        let t = self.m().clock();
        for (k, tape) in self.trace.iter_mut().enumerate() {
            let e = self.gas.m().motion_along(k);
            tape.push_timed([t.si(), e.si()]);
        }
    }
}

const NAMES: [&str; 3] = ["along x, a mole", "along y, a mole", "along z, a mole"];
const INKS: [crate::Rgb; 3] = [ink::HOT, ink::GREEN, ink::COOL];

impl Model for Sharing {
    fn set(&mut self, values: &[f64]) {
        let (t, m) = (TEMPERATURE.read(values), MOLAR_MASS.read(values).value());
        if t != self.gas.t || m != self.m().mass[0] {
            self.gas.t = t;
            self.gas.c.t = t;
            self.gas.mm().mass = [m; 2];
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.gas.mm().collide {
            self.gas.mm().collide = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 6.);
        if self.m().time > 150. {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let law = equipartition(self.temperature());
        // Let go all along x: the motion is shared among the directions once each molecule
        // has met others a few times; until then nothing shared is measured yet.
        // A gas whose molecules never meet (their meetings taken away) shares nothing: from
        // two-thirds of its run before it is let go again, judged whether or not they met.
        let shared = |o: Observable| {
            o.waiting_if(self.meetings_each() < MEETINGS_TO_SHARE && self.m().time < SHARED_BY)
        };
        let mut out: Vec<Observable> = NAMES
            .iter()
            .enumerate()
            .map(|(k, name)| {
                shared(
                    Row::new(name, self.along(k))
                        .against(law)
                        .spread(self.spread())
                        .row(),
                )
            })
            .collect();
        // The motion's temperature against the temperature set: the speed it was let go at,
        // √(3RT/M), is the root's own.
        out.push(
            Row::new("temperature", self.temperature())
                .against(self.gas.t)
                .row(),
        );
        // Along x, the share within one spread of 0, σ = √(RT/M), by the bell's density added
        // up between −σ and σ (the Gaussian's and the density's own laws), against the share
        // counted.
        let m = self.m();
        let kg = m.molar(0).to::<KilogramPerMole>().value();
        let sigma = (GAS.value() * self.temperature().value() / kg).sqrt();
        let along: Vec<f64> = m.balls.iter().map(|b| m.along(b, 0).value()).collect();
        let k = along.len().max(1) as f64;
        let within = along.iter().filter(|v| v.abs() < sigma).count() as f64 / k;
        let bell = chance_in(|x| density(x, 0., sigma), -sigma, sigma);
        out.push(shared(
            // The law's share, a pure number (SI by construction).
            Row::new(
                "within one spread along x, by the bell",
                Q::<Pure>::from_si(bell),
            )
            .against(Q::<Pure>::from_si(within))
            .spread(Q::from_si((bell * (1. - bell) / k).sqrt()))
            .row(),
        ));
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The gas in its box, each molecule coloured by the direction it moves most along;
        // beside it a bar for each direction's mean energy, against the level ½RT.
        let top = 3. * equipartition(self.temperature()).value();
        self.m().draw_box(stage, 0.09, |b, _| {
            let a = b.v.map(f64::abs);
            let k = if a[0] >= a[1] && a[0] >= a[2] {
                0
            } else if a[1] >= a[2] {
                1
            } else {
                2
            };
            INKS.get(k).copied().unwrap_or(ink::INK)
        });
        let (x0, base, h) = (1.18f32, 0.82f32, 0.6f32);
        let level = base - h * (equipartition(self.temperature()).value() / top) as f32;
        for (k, label) in ["x", "y", "z"].iter().enumerate() {
            let e = self.along(k).value();
            let x = x0 + 0.11 * k as f32;
            let y = base - h * (e / top).clamp(0., 1.) as f32;
            let c = INKS.get(k).copied().unwrap_or(ink::INK);
            stage.rect([x, y], [x + 0.07, base], 0., c, 0.8, 0.3);
            stage.tag([x + 0.035, base + 0.04], *label, c, Anchor::Middle);
        }
        stage.line(
            [x0 - 0.03, level],
            [x0 + 0.33, level],
            kit::pen::FINE,
            ink::GOLD,
            0.9,
            0.3,
        );
        stage.tag([x0 + 0.34, level], "½RT", ink::GOLD, Anchor::Start);
        kit::note(
            stage,
            format!(
                "{} molecules, {} ps",
                self.m().balls.len(),
                crate::short(self.m().time)
            ),
        );
    }
    fn plot(&self) -> Plot {
        let law = equipartition(self.temperature());
        let mut g = Graph::<Picosecond, KilojoulePerMole>::new(
            Axis::new("time", 0., 150.),
            Axis::new("energy along a direction", 0., 3.2 * law.value()),
        );
        for (k, tape) in self.trace.iter().enumerate() {
            g = g.measured(
                NAMES.get(k).copied().unwrap_or(""),
                Trace::Line,
                tape.to_vec()
                    .into_iter()
                    // The kernel's number is in SI by construction.
                    .map(|[t, e]| (Q::from_si(t), Q::from_si(e))),
                INKS.get(k).copied().unwrap_or(ink::INK),
            );
        }
        g.level("½RT", law).done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.6, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("gas-speeds", &self.gas)]
    }
    crate::inside!(gas);
}

pub const EQUIPARTITION: crate::Lens = crate::Lens {
    scale: Some(-9),
    params: SHARE_PARAMS,
    switches: &[Switch::part(
        "collisions between molecules",
        "gas-speeds",
        &["along x, a mole", "along y, a mole"],
    )],
    poke: Some("All along x again"),
    ..crate::phys::spine::lens_of("equipartition", "5E", |seed| Box::new(Sharing::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collisions_share_the_energy_out_as_half_rt_a_direction() {
        let mut s = Sharing::new(3);
        s.set(&[400., 28.]);
        // At the start all of it is along x: 3/2 RT there, none along y and z.
        let law = equipartition(Q::new(400.)).value();
        assert!((s.along(0).value() / (3. * law) - 1.).abs() < 1e-9);
        assert!(s.along(1).value() == 0. && s.along(2).value() == 0.);
        // ½ R T at 400 K: 1.6629 kJ/mol, by hand.
        assert!((law - 1.662_89).abs() < 1e-4, "{law}");
        // Shared out, averaged over a while.
        s.gas.advance(crate::dt!(100.));
        let mut sums = [0.; 3];
        for _ in 0..50 {
            s.gas.advance(crate::dt!(2.));
            for (k, sum) in sums.iter_mut().enumerate() {
                *sum += s.along(k).value() / 50.;
            }
        }
        for (k, e) in sums.iter().enumerate() {
            assert!((e / law - 1.).abs() < 0.1, "{k}: {e} {law}");
        }
        // The whole energy is kept: the temperature stays 400 K.
        assert!((s.temperature().value() / 400. - 1.).abs() < 0.02);
        // Without collisions it all stays along x.
        let mut apart = Sharing::new(3);
        apart.switch(0, false);
        apart.gas.advance(crate::dt!(100.));
        assert!(apart.along(1).value() < 1e-12 && apart.along(2).value() < 1e-12);
    }
}
