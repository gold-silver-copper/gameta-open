use crate::algebra::{Build, Form, N};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::Rotor;
use crate::math::functions::rational_at;
use crate::phys::kinematics::ground_velocity;
use crate::phys::waves::sound_speed_of;
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// A siren on a car: a turning vector that sends out a crest at each turn.
#[derive(Clone)]
pub struct Siren {
    pub rotor: Rotor,
    /// The car's speed and the sound's.
    pub v: Q<MetrePerSecond>,
    pub sound: Q<MetrePerSecond>,
    /// Each crest: where it left from (m) and when (s).
    pub crests: Vec<(Q<Metre>, Q<Second>)>,
    /// The turns the siren's vector has made.
    pub turns: Q<count::Turns>,
    pub time: Q<Second>,
    /// When crests reached the listener ahead and behind.
    pub heard: [Vec<Q<Second>>; 2],
    /// Where the car is along the road.
    pub x: Q<Metre>,
    /// Whether the siren's turning vector turns (each turn a crest); taken away, it is silent.
    pub turning: bool,
    /// The time since the car set off or the siren was changed.
    pub since: Q<Second>,
}

/// The sliders, each in its unit.
/// The siren sends pulses, a crest each, a few a second (slow enough to see each ring).
const CAR_SPEED: Slider<MetrePerSecond> =
    Slider::new(0, Range::new("car speed", 0., 60., 30.).sym("v_s"));
const SIREN: Slider<Hertz> = Slider::new(1, Range::new("siren's pulses", 2., 8., 4.).sym("f_s"));
/// The speed of sound in the air the car drives through.
const SOUND: Q<MetrePerSecond> = Q::new(343.);

pub const SIREN_PARAMS: &[Param] = &[CAR_SPEED.param, SIREN.param];

/// The note heard from a source of note `f` moving at `vs` through sound of speed `v`:
/// f v / (v − vs) as it comes (ahead), f v / (v + vs) as it goes (behind).
pub fn doppler_heard(
    f: Q<Hertz>,
    v: Q<MetrePerSecond>,
    vs: Q<MetrePerSecond>,
    ahead: bool,
) -> Q<Hertz> {
    let toward = if ahead { v - vs } else { v + vs };
    (f * v / toward).to()
}
/// The wavelength behind a source going away at `beta` of the wave's speed: each crest leaves
/// a period later from β·λ further on, λ' = λ·(1 + β).
fn stretched_in<'b>(
    b: &'b Build<Second>,
    lambda: N<'b, Length>,
    beta: N<'b, One>,
) -> N<'b, Length> {
    b.scaled(lambda, &[b.sum(&[b.number(1.), beta])])
}

/// The Doppler effect's own law, as a part of another lens's form: the wavelength `lambda`
/// sent by a source going away at `beta` of the wave's speed, stretched to λ·(1 + β), marked
/// there as this lens.
pub fn stretched<'b>(
    b: &'b Build<Second>,
    lambda: N<'b, Length>,
    beta: N<'b, One>,
) -> N<'b, Length> {
    b.entry("doppler", || {
        let l = stretched_in(b, lambda, beta);
        b.mark(
            l,
            "the wavelength stretched, λ·(1 + β)",
            0.,
            Some("doppler"),
        );
        l
    })
}

/// [`stretched`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    stretched(&b, b.constant::<Metre>(1., "λ"), b.number(0.1));
    b.finish()
}

static LAW: Law = Law::new("doppler");

/// The Doppler effect's own law, as a law called: the wavelength `lambda` sent by a source going
/// away at `beta` of the wave's speed (toward it, β negative), λ·(1 + β).
pub fn stretched_by(lambda: f64, beta: f64) -> f64 {
    LAW.gives(lambda * (1. + beta))
}

/// The speed the air carries sound at, by sound's own law: √(B/ρ) with a mole's stiffness
/// γ·R·T over its mass (dry air at 20 °C: γ = 1.4, 28.97 g a mole).
fn air_sound() -> Q<MetrePerSecond> {
    // The law's number, in metres a second (SI by construction).
    Q::from_si(sound_speed_of(1.4 * crate::GAS * 293.15, 0.028_97))
}

/// The scene in metres: the road from -L to L; listeners at the ends.
pub const ROAD: f64 = 200.;
const ROAD_HALF: Q<Metre> = Q::new(100.);
/// Longer than 300 m of sound and four crests of a 2 Hz siren take (0.9 s + 1.5 s).
const QUIET: Q<Second> = Q::new(2.8);

impl Siren {
    pub(crate) fn new() -> Self {
        Self {
            rotor: Rotor::new(1., 4., 0.),
            v: CAR_SPEED.start(),
            sound: air_sound(),
            crests: Vec::new(),
            turns: Q::new(0.),
            time: Q::new(0.),
            heard: [Vec::new(), Vec::new()],
            x: -ROAD_HALF,
            turning: true,
            since: Q::new(0.),
        }
    }
    /// Run `dt` seconds (the rotor and the crests keep their times in seconds, places in
    /// metres).
    pub fn advance(&mut self, dt: crate::Dt) {
        let h = 0.001;
        let mut left = crate::bounded(dt, crate::step!(0.001));
        let c = self.sound.value();
        while left > crate::Dt::ZERO {
            let s = left.at_most(h);
            left -= s;
            let before = self.rotor.tip()[1];
            if self.turning {
                self.rotor.advance(s);
            }
            let after = self.rotor.tip()[1];
            // The kernel's number, in seconds (SI by construction).
            let step = Q::<Second>::from_si(s.s());
            self.time = self.time + step;
            self.since = self.since + step;
            self.x = self.x + (self.v * step).to();
            // The rotor's angle is in radians: a turn is 2π.
            let turns = Q::<count::Turns>::from_si(self.rotor.angle() / TAU);
            // A crest each turn, as the turning vector's height rises through nothing.
            if before < 0. && after >= 0. {
                self.crests.push((self.x, self.time));
            }
            self.turns = turns;
            // Listeners at either end of the road.
            let now = self.time.value();
            for (k, at) in [ROAD, -ROAD].into_iter().enumerate() {
                for (x0, t0) in &self.crests {
                    let r = c * (now - t0.value());
                    let r0 = c * (now - s.s() - t0.value());
                    let d = (at - x0.value()).abs();
                    if r >= d
                        && r0 < d
                        && let Some(h) = self.heard.get_mut(k)
                    {
                        h.push(self.time);
                    }
                }
            }
        }
        let now = self.time.value();
        self.crests
            .retain(|(_, t0)| c * (now - t0.value()) < 3. * ROAD);
        for h in &mut self.heard {
            if h.len() > 40 {
                h.drain(..h.len() - 40);
            }
        }
        if self.x > ROAD_HALF {
            self.again();
        }
    }
    pub fn again(&mut self) {
        self.x = -ROAD_HALF;
        self.crests.clear();
        self.heard = [Vec::new(), Vec::new()];
        self.since = Q::new(0.);
    }
    /// The frequency a listener heard, from the last crests to reach them.
    /// The pitch listener `k` hears, Hz, from the last four crests to reach it; nought when
    /// none has reached it for longer than the farthest listener and four crests of the
    /// slowest siren take (2.8 s).
    pub fn heard(&self, k: usize) -> Option<f64> {
        self.pitch(k).map(Q::value)
    }
    /// The same, as a quantity: three crests over the time they took.
    pub fn pitch(&self, k: usize) -> Option<Q<Hertz>> {
        let h = self.heard.get(k)?;
        match h.as_slice() {
            [.., a, _, _, b] => {
                let took = *b - *a;
                Some((Q::<count::Cycles>::new(3.) / took).to())
            }
            [] if self.since > QUIET => Some(Q::new(0.)),
            _ => None,
        }
    }
    /// The siren's pulses a second, from its turning vector (turns a second).
    pub fn pulses(&self) -> Q<Hertz> {
        Q::from_si(self.rotor.frequency)
    }
    /// The law: f v / (v ∓ v_s), ahead and behind.
    pub fn law_q(&self, k: usize) -> Q<Hertz> {
        doppler_heard(self.pulses(), SOUND, self.v, k == 0)
    }
}

impl Model for Siren {
    fn set(&mut self, values: &[f64]) {
        let (v, f) = (CAR_SPEED.read(values), SIREN.read(values));
        if v != self.v || f != self.pulses() {
            self.v = v;
            self.rotor.frequency = f.value();
            self.heard = [Vec::new(), Vec::new()];
            self.since = Q::new(0.);
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 0.5);
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        for (k, name) in [(0, "heard ahead"), (1, "heard behind")] {
            if let Some(h) = self.pitch(k).filter(|h| h.value().is_finite()) {
                out.push(Row::new(name, h).against(self.law_q(k)).row());
            }
        }
        out.push(Row::new("siren's pulses", self.pulses()).row());
        // Heard ahead as a rational function of the car's speed, f·c/(c − v) (its own law),
        // against the pitch heard ahead.
        let (f, c) = (self.pulses().value(), self.sound.value());
        let rational = rational_at(&[f * c], &[c, -1.], self.v.value());
        if let Some(h) = self.pitch(0).filter(|h| h.value() > 0.) {
            out.push(
                // The law's number, in hertz (SI by construction).
                Row::new(
                    "heard ahead, by the rational function",
                    Q::<Hertz>::from_si(rational),
                )
                .against(h)
                .row(),
            );
        }
        // The speed the air carries the crests at, by sound's own law, against the speed of
        // sound in air at 20 °C as measured.
        out.push(
            Row::new("sound's speed, by its law", self.sound)
                .against(SOUND)
                .row(),
        );
        // Ahead, the crests pass the car at the sound's speed less the car's (relative motion's
        // own: the sound's velocity in the car's frame), and lie that over the siren's rate
        // apart: against the sound's speed over the pitch heard ahead.
        let (c, f) = (self.sound.value(), self.pulses().value());
        let [past] = ground_velocity([c], [-self.v.value()]);
        if let Some(h) = self.pitch(0).filter(|h| h.value() > 0.) {
            out.push(
                // The law's number, in metres (SI by construction).
                Row::new("crests apart ahead", Q::<Metre>::from_si(past / f))
                    .against((self.sound / h).to())
                    .row(),
            );
        }
        // The crests' spacing behind by the law, λ·(1 + v_s/v), against the sound's speed over
        // the pitch heard behind.
        if let Some(h) = self.pitch(1).filter(|h| h.value() > 0.) {
            let (c, f) = (self.sound.value(), self.pulses().value());
            let law = stretched_by(c / f, self.v.value() / c);
            out.push(
                // The law's number, in metres (SI by construction).
                Row::new("crests apart behind", Q::<Metre>::from_si(law))
                    .against((self.sound / h).to())
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // Seen from above: the road, the siren's car where the model has it, and the air
        // filled with its sound: every crest the siren has sent, a ring as far out as sound
        // has carried it from where the car was when it left (bunched ahead, spread behind);
        // a listener at each end of the road, lit as a crest reaches them, with the pitch
        // they hear.
        let to = |x: f64| (0.8 + x / ROAD * 0.7) as f32;
        let k = 0.7 / ROAD as f32;
        let road = 0.55f32;
        let rings: Vec<([f32; 2], f32)> = self
            .crests
            .iter()
            .map(|(x0, t0)| {
                (
                    [to(x0.value()), road],
                    (self.sound.value() * (self.time - *t0).value()) as f32 * k,
                )
            })
            .collect();
        let width = (self.sound.value() / self.rotor.frequency.max(1e-9)) as f32 * k * 0.12;
        kit::Field {
            min: [0.08, 0.1],
            max: [1.52, 0.98],
            cell: [0.006, 0.006],
            color: ink::COOL,
            low: None,
        }
        .draw(stage, |p| {
            let near = rings
                .iter()
                .map(|(c, r)| ((p[0] - c[0]).hypot(p[1] - c[1]) - r).abs())
                .fold(f32::INFINITY, f32::min);
            0.6 * (-(near / width).powi(2)).exp()
        });
        stage.rect(
            [0.08, road - 0.025],
            [1.52, road + 0.025],
            0.004,
            kit::shade(ink::WALL, 0.2),
            0.9,
            0.,
        );
        for i in 0..24 {
            let x = 0.1 + 1.4 * i as f32 / 24.;
            stage.line(
                [x, road],
                [x + 0.025, road],
                kit::pen::HAIR,
                ink::GOLD,
                0.5,
                0.,
            );
        }
        // The car and its siren.
        let cx = to(self.x.value());
        kit::block(
            stage,
            [cx - 0.04, road - 0.02],
            [cx + 0.04, road + 0.02],
            ink::HOT,
            0.,
        );
        self.rotor
            .draw_at(stage, [cx, road - 0.08], 0.025, ink::GOLD);
        // The listeners and what they hear.
        for (x, k, side) in [(ROAD, 0usize, Anchor::End), (-ROAD, 1, Anchor::Start)] {
            let lit = self
                .heard
                .get(k)
                .and_then(|h| h.last())
                .is_some_and(|t| (self.time - *t).value() < 0.05);
            let at = [to(x), road];
            stage.disc(
                [at[0], at[1] - 0.035],
                0.014,
                ink::INK,
                1.,
                if lit { 2. } else { 0.2 },
            );
            stage.line(
                [at[0], at[1] - 0.02],
                [at[0], at[1] + 0.03],
                kit::pen::BOLD,
                ink::INK,
                1.,
                0.,
            );
            if let Some(f) = self.heard(k) {
                stage.tag(
                    [at[0], at[1] + 0.08],
                    format!("hears {f} Hz", f = crate::short(f)),
                    ink::INK,
                    side,
                );
            }
        }
        kit::note(
            stage,
            format!(
                "siren {} Hz, car {} m/s; rings: its crests",
                crate::short(self.rotor.frequency),
                crate::short(self.v.value())
            ),
        );
    }
    fn plot(&self) -> Plot {
        let (f, c) = (self.pulses(), self.sound);
        let heard = (0..2).filter_map(|k| self.pitch(k).map(|h| (self.v, h)));
        Graph::<MetrePerSecond, Hertz>::new(
            Axis::new("car speed", 0., 60.),
            Axis::new("heard", f.value() * 0.7, f.value() * 1.3),
        )
        .law_named("ahead", |v| doppler_heard(f, c, v, true))
        .law_named("behind", |v| doppler_heard(f, c, v, false))
        .measured("heard", Trace::Dots, heard.collect::<Vec<_>>(), ink::COOL)
        .done()
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.turning {
            self.turning = on;
            self.again();
        }
    }
    fn poke(&mut self) {
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("sine", &self.rotor)]
    }
    crate::inside!(rotor);
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state())
    }
}

/// The road's scene: scene units a metre.
pub const DOPPLER_SCALE: f64 = 0.011;

impl Siren {
    /// Whether listener `k` heard a crest arrive in the last 50 ms.
    pub fn lit(&self, k: usize) -> bool {
        self.heard
            .get(k)
            .and_then(|h| h.last())
            .is_some_and(|t| (self.time - *t).value() < 0.05)
    }
    /// The road in three dimensions: the car where the model has it, its lamp lit while the
    /// siren's turning vector is in its upper half turn; every crest a dome of air as far as
    /// sound has carried it from where the car was when it left; the listeners lit as a
    /// crest reaches them, with the pitch each hears.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let k = DOPPLER_SCALE;
        let mut s = Solid::new(
            "doppler",
            View {
                at: [0., 0., 0.],
                distance: 5.6,
                yaw: 0.,
                pitch: 0.62,
            },
        );
        s.put(0, k as f32);
        s.put(1, (self.x.value() * k) as f32);
        let lamp = self.rotor.angle().sin() > 0.;
        s.put(2, if lamp { 1. } else { 0. });
        let crests: Vec<(Q<Metre>, Q<Second>)> =
            self.crests.iter().rev().take(24).copied().collect();
        s.put(3, crests.len() as f32);
        s.put(4, if self.lit(0) { 1. } else { 0. });
        s.put(5, if self.lit(1) { 1. } else { 0. });
        s.put(6, (ROAD * k) as f32);
        s.put(7, 0.025);
        for (i, (x0, t0)) in crests.iter().enumerate() {
            s.put(16 + 2 * i, (x0.value() * k) as f32);
            s.put(
                17 + 2 * i,
                (self.sound.value() * (self.time - *t0).value() * k) as f32,
            );
        }
        for (x, j) in [(ROAD, 0usize), (-ROAD, 1)] {
            if let Some(f) = self.heard(j) {
                s.label(
                    [(x * k) as f32, 0.3, 0.16],
                    format!("hears {f} Hz", f = crate::short(f)),
                    ink::INK,
                );
            }
        }
        s.label(
            [(self.x.value() * k) as f32, 0.24, 0.],
            format!(
                "{} Hz, {} m/s",
                crate::short(self.rotor.frequency),
                crate::short(self.v.value())
            ),
            ink::WARM,
        );
        kit::note(
            &mut s.flat,
            "domes: the siren's crests, each as far as sound has gone since it left the car",
        );
        s.spots = vec![Some([(self.x.value() * k) as f32, 0.14, 0.])];
        s
    }
}

pub const DOPPLER: crate::Lens = crate::Lens {
    scale: Some(2),
    formula: Some("doppler"),
    params: SIREN_PARAMS,
    switches: &[crate::Switch::part(
        "the siren's turning",
        "sine",
        &["heard ahead", "heard behind"],
    )],
    offer: Some(offered),
    poke: Some("Drive past again"),
    ..crate::phys::spine::lens_of("doppler", "4D", |_| Box::new(Siren::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_listener_ahead_hears_higher_and_behind_lower() {
        let mut s = Siren::new();
        s.set(&[30., 4.]);
        s.advance(crate::dt!(2.5));
        let (a, b) = (s.heard(0).unwrap_or(0.), s.heard(1).unwrap_or(0.));
        assert!(
            (a / s.law_q(0).value() - 1.).abs() < 0.01,
            "{a} {}",
            s.law_q(0).value()
        );
        assert!(
            (b / s.law_q(1).value() - 1.).abs() < 0.01,
            "{b} {}",
            s.law_q(1).value()
        );
        // The scene's domes are the model's crests, each as far out as sound has gone.
        let sc = s.solid_state();
        let d = |i: usize| f64::from(sc.data.get(i).copied().unwrap_or(f32::NAN));
        let k = DOPPLER_SCALE;
        assert!(!s.crests.is_empty() && d(3) as usize == s.crests.len().min(24));
        assert!((d(1) - s.x.value() * k).abs() < 1e-5);
        for (i, (x0, t0)) in s.crests.iter().rev().take(24).enumerate() {
            assert!((d(16 + 2 * i) - x0.value() * k).abs() < 1e-5);
            assert!((d(17 + 2 * i) - s.sound.value() * (s.time - *t0).value() * k).abs() < 1e-4);
        }
        // Without its turning vector the siren sends no crest: both hear nothing.
        let mut quiet = Siren::new();
        quiet.switch(0, false);
        quiet.advance(crate::dt!(3.5));
        assert!(quiet.crests.is_empty());
        assert_eq!((quiet.heard(0), quiet.heard(1)), (Some(0.), Some(0.)));
    }
}
