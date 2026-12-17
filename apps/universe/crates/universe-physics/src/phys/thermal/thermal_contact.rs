use crate::Switch;
use crate::kit::Graph;
use crate::math::probability::mean;
use crate::phys::thermal::heat_held;
use crate::phys::*;
use crate::units::*;
use crate::{Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// A hot gas and a cold gas mixed: collisions alone bring them to one temperature.
#[derive(Clone)]
pub struct Contact {
    pub c: Collisions,
    pub hot: Q<Kelvin>,
    pub cold: Q<Kelvin>,
    /// Each gas's temperature over the time, in SI.
    pub trace: [crate::Tape; 2],
    /// The cold gas's energy of motion at the start.
    pub cold_start: Q<KilojoulePerMole>,
    /// Each gas's temperature at every step since they settled.
    pub settled: [Vec<Q<Kelvin>>; 2],
}

/// When the two have come to one temperature, give or take chance (ps).
const SETTLE: f64 = 70.;

/// The sliders, each in its unit.
const HOT: Slider<Kelvin> = Slider::new(0, Range::new("hot gas", 300., 1200., 900.).sym("T_h"));
const COLD: Slider<Kelvin> = Slider::new(1, Range::new("cold gas", 50., 300., 150.).sym("T_c"));

pub const CONTACT_PARAMS: &[Param] = &[HOT.param, COLD.param];

impl Contact {
    pub fn new(seed: u64) -> Self {
        let mut c = Collisions::new(seed, 200, 0.16);
        for (i, b) in c.m.balls.iter_mut().enumerate() {
            b.kind = i % 2;
        }
        let mut s = Self {
            c,
            hot: HOT.start(),
            cold: COLD.start(),
            trace: [crate::Tape::new(400), crate::Tape::new(400)],
            cold_start: Q::new(0.),
            settled: [Vec::new(), Vec::new()],
        };
        s.again();
        s
    }
    pub fn again(&mut self) {
        self.c.m.one_speed(self.hot.value(), Some(0));
        self.c.m.one_speed(self.cold.value(), Some(1));
        self.cold_start = self.c.m.motion_energy(Some(1));
        self.c.m.time = 0.;
        self.c.mark();
        self.trace.iter_mut().for_each(crate::Tape::clear);
        self.settled.iter_mut().for_each(Vec::clear);
    }
    /// A gas's temperature: once they have settled, its mean over every step since
    /// (expectation's own), else as it is now.
    pub fn reading(&self, kind: usize) -> Q<Kelvin> {
        match self.settled.get(kind).filter(|s| !s.is_empty()) {
            // The law's mean, in kelvin (SI by construction).
            Some(s) => Q::from_si(mean(&s.iter().map(|t| t.value()).collect::<Vec<_>>())),
            None => self.c.m.motion_temperature(Some(kind)),
        }
    }
    /// Energy is kept: both end at the mean of the two.
    pub fn law(&self) -> Q<Kelvin> {
        let (a, b) = (self.c.m.molecules(Some(0)), self.c.m.molecules(Some(1)));
        ((a * self.hot + b * self.cold) / (a + b).max(Q::new(1.))).to()
    }
    /// The chance spread of one gas's temperature about the mean, K, once they share their
    /// energy: its share x of the energy goes as Beta(3a/2, 3b/2) for a and b molecules, and
    /// its temperature is the mean times x (a + b) / a.
    pub fn spread(&self, kind: usize) -> Q<Kelvin> {
        let (mine, other) = (
            self.c.m.molecules(Some(kind)).value(),
            self.c.m.molecules(Some(1 - kind.min(1))).value(),
        );
        let (a, b) = (1.5 * mine, 1.5 * other);
        let var = a * b / ((a + b).powi(2) * (a + b + 1.));
        self.law() * (mine + other) / mine.max(1.) * var.sqrt()
    }
}

impl Model for Contact {
    fn set(&mut self, values: &[f64]) {
        let (h, c) = (HOT.read(values), COLD.read(values));
        if h != self.hot || c != self.cold {
            self.hot = h;
            self.cold = c;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.c.m.collide {
            self.c.m.collide = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let was = self.c.m.clock();
        self.c.advance(dt.at_most(0.1) * 5.);
        let t = self.c.m.clock();
        for (k, tape) in self.trace.iter_mut().enumerate() {
            tape.push_timed([t.si(), self.c.m.motion_temperature(Some(k)).si()]);
        }
        // A reading kept for each time the clock moved on, none for a step of no time.
        if t > Q::new(SETTLE) && t > was {
            for (k, s) in self.settled.iter_mut().enumerate() {
                s.push(self.c.m.motion_temperature(Some(k)));
            }
        }
        if t > Q::new(120.) {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let law = self.law();
        // Each gas is read once the two have had their time to share (`SETTLE`): until then it
        // still warms or cools toward the mean, and is not yet set against it.
        let sharing = |kind: usize| self.settled.get(kind).is_none_or(Vec::is_empty);
        // A mean of readings strays no further than one reading: its chance spread.
        let gas = |kind: usize, name| {
            Row::new(name, self.reading(kind))
                .against(law)
                .spread(self.spread(kind))
                .row()
                .waiting_if(sharing(kind))
        };
        // Where both come to: the mean of every molecule's starting temperature (expectation's
        // own), against the hot gas now, within its chance spread.
        let starts: Vec<f64> = self
            .c
            .m
            .balls
            .iter()
            .map(|b| {
                if b.kind == 0 {
                    self.hot.value()
                } else {
                    self.cold.value()
                }
            })
            .collect();
        // The heat the hot gas has given, each molecule's 3/2·k a kelvin over its fall (heat
        // capacity's own law), against the heat the cold gas has taken, measured.
        let k = crate::phys::constants::BOLTZMANN.value();
        let hot_n = self.c.m.molecules(Some(0)).value();
        let fall = self.hot.value() - self.c.m.motion_temperature(Some(0)).value();
        let given = heat_held(hot_n, 1.5 * k, fall);
        // The kernel's energies are in kJ/mol: a molecule's share is that over N_A, J.
        let per_molecule = 1000. / crate::phys::AVOGADRO;
        let taken =
            (self.c.m.motion_energy(Some(1)).value() - self.cold_start.value()) * per_molecule;
        vec![
            gas(0, "hot gas"),
            gas(1, "cold gas"),
            // The law's number, in kelvin (SI by construction).
            Row::new(
                "where both come to, the mean of the starts",
                Q::<Kelvin>::from_si(mean(&starts)),
            )
            .against(self.reading(0))
            .spread(self.spread(0))
            .row()
            .waiting_if(sharing(0)),
            // The law's number, in joules (SI by construction), shown in electronvolts.
            Row::new(
                "heat the hot gas gave",
                Q::<Joule>::from_si(given).to::<ElectronVolt>(),
            )
            .against(Q::<Joule>::from_si(taken).to())
            .row(),
            Row::new("energy", self.c.m.motion_energy(None)).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        self.c.m.draw_box(
            stage,
            0.105,
            |b, _| if b.kind == 0 { ink::HOT } else { ink::COOL },
        );
    }
    fn plot(&self) -> Plot {
        let tape = |k: usize| {
            self.trace
                .get(k)
                .map(crate::Tape::to_vec)
                .unwrap_or_default()
                .into_iter()
                // The kernel's number is in SI by construction.
                .map(|[t, y]| (Q::from_si(t), Q::from_si(y)))
                .collect::<Vec<_>>()
        };
        Graph::<Picosecond, Kelvin>::new(
            Axis::new("time", 0., 120.),
            Axis::new("temperature", 0., self.hot.value() * 1.15),
        )
        .measured("hot", Trace::Line, tape(0), ink::HOT)
        .measured("cold", Trace::Line, tape(1), ink::COOL)
        .level("the mean", self.law())
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.55])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("collisions", &self.c)]
    }
    /// The two gases mixed in one sealed glass box in three dimensions, the hot molecules red
    /// and the cold blue, each where the model has it; a thermometer for each gas reading its
    /// temperature of motion, with a gold ring at the mean both come to.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = crate::phys::gas_solid(
            &self.c.m,
            crate::phys::GasVessel::Sealed,
            0.3,
            |b, _| if b.kind == 0 { 4. } else { 2. },
            false,
            0.,
        );
        let scale = self.hot.value() * 1.15;
        let law = self.law().value() / scale;
        for (j, x) in [1.7f32, 2.15].into_iter().enumerate() {
            let t = self.c.m.motion_temperature(Some(j)).value();
            crate::phys::gas_thermometer(&mut s, j, j == 0, x, t / scale, Some(law));
            s.label(
                [
                    x + if j == 0 { -0.2 } else { 0.2 },
                    1.45 + 0.25 * j as f32,
                    0.,
                ],
                format!("{t} K", t = crate::short(t)),
                if j == 0 { ink::HOT } else { ink::COOL },
            );
        }
        s.label([2.45, -1.12, 0.], "0 K", ink::MUTED);
        s.label(
            [2.45, 1.2, 0.],
            format!("{scale} K", scale = crate::short(scale)),
            ink::MUTED,
        );
        s.view = crate::solid::View {
            at: [0.6, 0., 0.],
            distance: 6.4,
            yaw: 0.25,
            pitch: 0.3,
        };
        s.flat.tag(
            [0.06, 0.07],
            format!("{} ps", crate::short(self.c.m.time)),
            ink::MUTED,
            crate::Anchor::Start,
        );
        Some(s)
    }
    crate::inside!(c);
}

pub const CONTACT: crate::Lens = crate::Lens {
    scale: Some(-9),
    params: CONTACT_PARAMS,
    switches: &[Switch::part(
        "collisions between molecules",
        "collisions",
        &["hot gas", "cold gas"],
    )
    .after(40.)],
    poke: Some("Hot and cold again"),
    ..crate::phys::spine::lens_of("thermal-contact", "5E", |seed| Box::new(Contact::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;
    /// A step of no time keeps no reading more: each gas's mean reads as it did (W7).
    #[test]
    fn a_step_of_no_time_keeps_no_reading() {
        let mut c = Contact::new(4);
        while c.c.m.clock() <= Q::new(SETTLE + 1.) {
            c.step(crate::dt!(0.1));
        }
        let before = format!("{:?}", c.observables());
        for _ in 0..5 {
            c.step(crate::dt!(0.));
        }
        assert_eq!(format!("{:?}", c.observables()), before);
    }
    #[test]
    fn hot_and_cold_meet_at_the_mean() {
        let mut c = Contact::new(4);
        c.c.advance(crate::dt!(150.));
        let law = c.law().value();
        for k in 0..2 {
            let t = c.c.m.temperature(Some(k));
            assert!((t / law - 1.).abs() < 0.12, "{k}: {t} against {law}");
        }
        let mut apart = Contact::new(4);
        apart.switch(0, false);
        apart.c.advance(crate::dt!(150.));
        assert!((apart.c.m.temperature(Some(0)) - 900.).abs() < 1.);
    }
    #[test]
    fn each_gas_wanders_about_the_mean_by_its_chance_spread() {
        let mut c = Contact::new(2);
        c.c.advance(crate::dt!(80.));
        let (mut n, mut s2) = (0., 0.);
        for _ in 0..300 {
            c.c.advance(crate::dt!(2.));
            n += 1.;
            s2 += (c.c.m.temperature(Some(0)) - c.law().value()).powi(2);
        }
        let (sd, want) = ((s2 / n).sqrt(), c.spread(0).value());
        assert!((sd / want - 1.).abs() < 0.4, "{sd} {want}");
    }
}
