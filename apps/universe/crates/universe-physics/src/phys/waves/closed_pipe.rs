use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::fourier_pde::mode_at;
use crate::math::{Field, PIECES};
use crate::phys::waves::{nth_note, sound_speed_of, standing_shape};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};
use std::f64::consts::PI;

/// The air in a pipe closed at one end, let go from the shape of one of its notes: it
/// rings at that note.
#[derive(Clone)]
pub struct ClosedPipe {
    /// The air's shift along the pipe, piece by piece.
    pub air: Field,
    pub length: Q<Metre>,
    /// Which note: the first, second or third the pipe rings at.
    pub mode: Q<count::Modes>,
    pub warmth: Q<DegreeCelsius>,
    pub open: bool,
    /// Whether the wave equation steps the air (each slice pulled by its neighbours); taken
    /// away, the air stays as it was let go.
    pub waves: bool,
    /// When the air at the listening place passed its rest, s.
    crossings: Vec<f64>,
    /// The air's shift at the listening place a tick ago (in pipe lengths).
    pub last: Q<Pure>,
    /// The air's time owed to the next tick.
    pub owed: Q<Second>,
    pub trace: crate::Tape,
    /// When the air was last let go, on its own clock; and, half a turn on, its first trough
    /// where it is heard: how long after it was let go, and how far it was shifted.
    pub let_go: Q<Second>,
    pub trough: Option<(Q<Second>, Q<Pure>)>,
}

/// The sliders, each in its unit.
const LENGTH: Slider<Metre> = Slider::new(0, Range::new("pipe's length", 0.2, 1., 0.5).sym("L"));
const NOTE: Slider<count::Modes> = Slider::new(1, Range::new("which note", 1., 3., 1.).whole());
const WARMTH: Slider<DegreeCelsius> = Slider::new(2, Range::new("air's warmth", 0., 40., 20.));

const PIPE_PARAMS: &[Param] = &[LENGTH.param, NOTE.param, WARMTH.param];

/// Dry air: how much stiffer it is squeezed fast than slow (γ), and a mole's mass, kg.
const AIR_GAMMA: f64 = 1.4;
const AIR_MOLE: f64 = 0.028_97;

/// The speed of sound in air at a warmth, worked apart: √(γ·R·T/M), the law the air is
/// stepped by.
pub fn sound_in_air(warmth: Q<DegreeCelsius>) -> Q<MetrePerSecond> {
    let t = warmth.absolute::<Kelvin>().value();
    // The law's number, in m/s (SI by construction).
    Q::from_si((AIR_GAMMA * crate::GAS * t / AIR_MOLE).sqrt())
}

/// A pipe closed at one end rings at f = n v / (4 L), n odd.
pub fn closed_pipe_note(n: Q<Pure>, v: Q<MetrePerSecond>, l: Q<Metre>) -> Q<Hertz> {
    (v / l * n * 0.25).to()
}

impl ClosedPipe {
    pub fn new() -> Self {
        let mut p = Self {
            air: Field::new(1.),
            length: LENGTH.start(),
            mode: NOTE.start(),
            warmth: WARMTH.start(),
            open: true,
            waves: true,
            crossings: Vec::new(),
            last: Q::new(0.),
            owed: Q::new(0.),
            trace: crate::Tape::new(500),
            let_go: Q::new(0.),
            trough: None,
        };
        p.again();
        p
    }
    /// The speed of sound in air at this warmth.
    pub fn sound(&self) -> Q<MetrePerSecond> {
        sound_in_air(self.warmth)
    }
    /// The speed the air carries its waves at, by sound's own law: √(B/ρ) with a mole's
    /// stiffness γ·R·T over its mass (dry air: γ = 1.4, 28.97 g a mole).
    fn carried(&self) -> f64 {
        let t = self.warmth.absolute::<Kelvin>().value();
        sound_speed_of(AIR_GAMMA * crate::GAS * t, AIR_MOLE)
    }
    /// The note by the standing waves' own law: a pipe stopped at one end holds n quarter
    /// waves, the n-th note of a pipe twice as long held alike at both ends.
    pub fn standing_note(&self) -> Q<Hertz> {
        // The law's number, in hertz (SI by construction).
        Q::from_si(nth_note(
            self.n().value(),
            self.carried(),
            2. * self.length.value(),
        ))
    }
    /// The note's odd number: 1, 3, 5.
    pub fn n(&self) -> Q<Pure> {
        // The note's number m rings at the odd n = 2m − 1.
        Q::from_si(self.mode.value() * 2. - 1.)
    }
    /// How much the air at `x` (0 at the stopper, 1 at the mouth) is squeezed: the slices'
    /// shift falling along the pipe, from the model's pieces either side.
    pub fn squeeze(&self, x: f64) -> f64 {
        let h = 1. / PIECES as f64;
        let (a, b) = ((x - h).max(0.), (x + h).min(1.));
        -(self.air.at(b) - self.air.at(a)) / (b - a).max(1e-9)
    }
    /// The squeeze the picture's strongest colour stands for: the note's largest as it was let go.
    pub fn squeeze_scale(&self) -> f64 {
        0.02 * self.n().value() * PI / 2.
    }
    /// The law: f = n v / (4 L), n odd.
    pub fn note(&self) -> Q<Hertz> {
        closed_pipe_note(self.n(), self.sound(), self.length)
    }
    pub fn listen(&self) -> f64 {
        if self.open { 1. } else { 0.5 }
    }
    pub fn again(&mut self) {
        // The wave equation's speed in pipe lengths a second.
        self.air.c = self.carried() / self.length.value();
        self.air.free_end = self.open;
        self.air.damping = 0.;
        let n = self.n().value();
        // Let go from its note's shape: a quarter of the standing waves of a pipe twice as long.
        self.air.shape(|x| LET_GO * standing_shape(n, x / 2.));
        self.crossings.clear();
        // The kernel's number is in SI by construction.
        self.last = Q::from_si(self.air.at(self.listen()));
        self.owed = Q::new(0.);
        self.trace.clear();
        self.let_go = self.time();
        self.trough = None;
    }
    /// Run `dt` seconds of the air's time, in ticks of one length (what is left is owed).
    pub fn advance(&mut self, dt: crate::Dt) {
        // Air of no speed (or none a number holds) carries nothing.
        let Some(step) = crate::Step::new(1. / self.air.c / PIECES as f64) else {
            return;
        };
        let tick = Q::<Second>::from_si(step.s());
        self.owed = self.owed + Q::from_si(crate::bounded(dt, step).s());
        let h = step.dt();
        while self.owed >= tick {
            self.owed = self.owed - tick;
            let before = self.air.time;
            if self.waves {
                self.air.advance(h, |_| None);
            } else {
                self.air.time += h.s();
            }
            let (now, last) = (self.air.at(self.listen()), self.last.value());
            if self.trough.is_none() && last < 0. && now > last {
                // The kernel's numbers are in SI by construction.
                self.trough = Some((Q::<Second>::from_si(before) - self.let_go, Q::from_si(last)));
            }
            if (now > 0.) != (last > 0.) && now != last {
                let f = last / (last - now);
                self.crossings.push(before + f * (self.air.time - before));
            }
            // The kernel's number is in SI by construction.
            self.last = Q::from_si(now);
        }
        self.trace
            .push_timed([self.air.time * 1000., self.last.value() * 1000.]);
    }
    /// The air's time, as the wave equation keeps it (in seconds here).
    pub fn time(&self) -> Q<Second> {
        Q::from_si(self.air.time)
    }
    /// The note it rings at: half the times its air passed its rest over the time they
    /// took; nought once the air has gone longer than any of these pipes' notes takes
    /// (12 ms) passing its rest fewer than three times.
    pub fn measured(&self) -> Option<Q<Hertz>> {
        let n = self.crossings.len();
        if let (Some(&a), Some(&b)) = (self.crossings.first(), self.crossings.last())
            && n >= 3
            && b > a
        {
            // The kernel's number, in a pure number (SI by construction).
            let halves = Q::<Pure>::from_si((n - 1) as f64);
            let took = Q::<Second>::from_si(b - a) * 2.;
            return Some((halves / took).to());
        }
        (self.time() > STILL).then_some(Q::new(0.))
    }
}

/// How far the air is shifted where its note swings most, as it is let go, in pipe lengths.
const LET_GO: f64 = 0.02;

/// Longer than the slowest note here takes (4 × 1 m / 331 m/s ≈ 12 ms).
const STILL: Q<Second> = Q::new(0.02);

impl Default for ClosedPipe {
    fn default() -> Self {
        Self::new()
    }
}

/// The pipe's ends on the stage.
const PIPE_X0: f32 = 0.25;
const PIPE_X1: f32 = 1.35;

impl Model for ClosedPipe {
    fn set(&mut self, values: &[f64]) {
        let v = (LENGTH.read(values), NOTE.read(values), WARMTH.read(values));
        if v != (self.length, self.mode, self.warmth) {
            (self.length, self.mode, self.warmth) = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.open {
            self.open = on;
            self.again();
        }
        if index == 1 && on != self.waves {
            self.waves = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // Fifty times slower than life.
        self.advance(dt.at_most(0.1) / 50.);
        if self.crossings.len() > 400 {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        if let Some(f) = self.measured() {
            out.push(Row::new("rings at", f).against(self.note()).row());
            // The standing waves' note against the note heard.
            out.push(
                Row::new("the standing wave's note", self.standing_note())
                    .against(f)
                    .row(),
            );
        }
        // The air where it is heard at its first trough, half a turn after it was let go as
        // separation's mode X(x)·T(t) of a pipe twice as long held alike at both ends; against
        // the air there then, as the wave equation had it.
        if let Some((t, shift)) = self.trough {
            let n = self.n().value();
            out.push(
                Row::new(
                    "the air where it is heard, half a turn on, by the note's mode",
                    // The law's shift, in pipe lengths (a pure number, SI by construction).
                    Q::<Pure>::from_si(
                        LET_GO * mode_at(n, 2., self.air.c, self.listen(), t.value()),
                    ),
                )
                .against(shift)
                .row(),
            );
        }
        out.push(Row::new("speed of sound", self.sound()).row());
        out.push(Row::new("time", self.time().to::<Millisecond>()).row());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // An organ pipe: stopped at the left, its mouth open at the right (or stopped when
        // the open end is taken away); inside, the air as crowded (warm) or thinned (cool) as
        // the model's slices bunch or spread, and the slices themselves, each shifted along
        // the pipe as the model says (drawn eight times as far).
        let (x0, x1) = (PIPE_X0, PIPE_X1);
        let (top, bottom) = (0.27f32, 0.59f32);
        let wall = 0.018;
        let squeeze = self.squeeze_scale();
        kit::Field {
            min: [x0, top],
            max: [x1, bottom],
            cell: [0.006, bottom - top],
            color: ink::HOT,
            low: Some(ink::COOL),
        }
        .draw(stage, |p| {
            let x = f64::from((p[0] - x0) / (x1 - x0));
            (0.85 * self.squeeze(x) / squeeze) as f32
        });
        let slices = 40;
        for i in 1..slices {
            let x = f64::from(i) / f64::from(slices);
            let shift = self.air.at(x) * 8.;
            let px = x0 + (x1 - x0) * (x + shift).clamp(0., 1.) as f32;
            stage.line(
                [px, top + 0.012],
                [px, bottom - 0.012],
                kit::pen::HAIR,
                ink::INK,
                0.55,
                0.,
            );
        }
        // The pipe's metal: its walls, the stopper, the mouth.
        for (y0, y1) in [(top - wall, top), (bottom, bottom + wall)] {
            kit::block(stage, [x0 - 0.01, y0], [x1, y1], ink::MUTED, 0.);
        }
        kit::block(
            stage,
            [x0 - 0.05, top - wall],
            [x0, bottom + wall],
            ink::GOLD,
            0.,
        );
        if !self.open {
            kit::block(
                stage,
                [x1, top - wall],
                [x1 + 0.04, bottom + wall],
                ink::GOLD,
                0.,
            );
        }
        // Under it, the shift itself along the pipe.
        let pts: Vec<[f32; 2]> = self
            .air
            .points()
            .iter()
            .step_by(4)
            .map(|p| [x0 + (x1 - x0) * p[0] as f32, 0.8 - 5. * p[1] as f32])
            .collect();
        stage.line([x0, 0.8], [x1, 0.8], 0.001, ink::WALL, 1., 0.);
        kit::glow_path(stage, &pts, 0.0025, ink::GOLD, 1.);
        stage.tag([x0 - 0.025, 0.2], "closed", ink::MUTED, Anchor::Middle);
        stage.tag(
            [x1, 0.2],
            if self.open { "open" } else { "closed" },
            ink::MUTED,
            Anchor::Middle,
        );
        kit::readout(
            stage,
            [(x0 + x1) / 2., 0.2],
            format!("{} {}", crate::short(self.length.value()), Metre::SYMBOL),
            ink::MUTED,
        );
        stage.tag([x0 + 0.08, 0.66], "crowded", ink::HOT, Anchor::Start);
        stage.tag([x0 + 0.3, 0.66], "thinned", ink::COOL, Anchor::Start);
        stage.tag(
            [x0, 0.93],
            "gold: how far each slice of air is shifted; shown 50 times slower",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let (t0, t1) = (
            pts.first().map_or(0., |p| p[0]),
            pts.last().map_or(1., |p| p[0]).max(1.),
        );
        let (f, n) = (self.note(), self.n().value());
        Graph::<Millisecond, Millimetre>::new(
            Axis::new("time", t0, t1.max(t0 + 1.)),
            Axis::new("shift where it is listened to", -25., 25.),
        )
        .measured(
            "the air",
            Trace::Line,
            // The trace holds milliseconds and millimetres.
            pts.into_iter()
                .map(|[t, x]| (Q::from_si(t * 1e-3), Q::from_si(x * 1e-3))),
            ink::GOLD,
        )
        .law_named("the law's note", |ms| {
            // The turns the note has made, f t.
            let turns: Q<Pure> = (f * ms.to::<Second>()).to();
            Q::<Millimetre>::new(20.)
                * ((turns.value() * std::f64::consts::TAU).cos() * (n * PI / 2.).sin())
        })
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.78])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("wave-equation", &self.air)]
    }
    crate::inside!(air);
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state())
    }
}

/// The organ pipe's scene: scene units a metre of pipe, its radius, the places the air's
/// squeeze is given at, and how many slices of air are drawn.
pub const ORGAN_SCALE: f64 = 3.;
pub const ORGAN_RADIUS: f64 = 0.2;
pub const ORGAN_PLACES: usize = 64;
pub const ORGAN_SLICES: usize = 39;

impl ClosedPipe {
    /// Where slice `i` of [`ORGAN_SLICES`] is drawn along the pipe (0 to 1): its place at
    /// rest shifted as the model shifts it, eight times as far.
    pub fn slice_at(&self, i: usize) -> f64 {
        let x = (i + 1) as f64 / (ORGAN_SLICES + 1) as f64;
        (x + self.air.at(x) * 8.).clamp(0., 1.)
    }
    /// The organ pipe in three dimensions: stopped at one end and open at the other (or
    /// stopped there too), its near half cut away; the air inside warm where crowded and
    /// cool where thinned, as the model's slices bunch or spread, and the slices themselves.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let len = self.length.value() * ORGAN_SCALE;
        let mut s = Solid::new(
            "organ",
            View {
                at: [(len * 0.5) as f32, -0.05, 0.],
                distance: (len * 0.75 + 1.3) as f32,
                yaw: 0.22,
                pitch: 0.36,
            },
        );
        s.put(0, len as f32);
        s.put(1, ORGAN_RADIUS as f32);
        s.put(2, if self.open { 1. } else { 0. });
        s.put(3, ORGAN_PLACES as f32);
        let scale = self.squeeze_scale();
        for i in 0..ORGAN_PLACES {
            let x = i as f64 / (ORGAN_PLACES - 1) as f64;
            s.put(16 + i, (self.squeeze(x) / scale).clamp(-1., 1.) as f32);
        }
        s.put(4, ORGAN_SLICES as f32);
        for i in 0..ORGAN_SLICES {
            s.put(100 + i, (self.slice_at(i) * len) as f32);
        }
        let up = (ORGAN_RADIUS + 0.12) as f32;
        s.label([0., up, 0.], "closed", ink::MUTED);
        s.label(
            [len as f32, up, 0.],
            if self.open { "open" } else { "closed" },
            ink::MUTED,
        );
        s.label(
            [(len * 0.5) as f32, up, 0.],
            format!("{} {}", crate::short(self.length.value()), Metre::SYMBOL),
            ink::MUTED,
        );
        kit::note(
            &mut s.flat,
            "warm: the air crowded, cool: thinned; slices shifted eight times as far; 50 times slower",
        );
        s.spots = vec![Some([(len * 0.5) as f32, 0., 0.])];
        s
    }
}

pub const CLOSED_PIPE: Lens = Lens {
    scale: Some(0),
    formula: Some("closed-pipe"),
    params: PIPE_PARAMS,
    switches: &[
        Switch::term("the open end", &["rings at"]),
        Switch::part("the neighbours' pull", "wave-equation", &["rings at"]),
    ],
    poke: Some("Let it go again"),
    ..crate::phys::spine::lens_of("closed-pipe", "4D", |_| Box::new(ClosedPipe::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The note is predicted with the speed the air is stepped at, √(γ·R·T/M), at every
    /// warmth (not a straight line that parts from it by 0.2 m/s at 20 °C).
    #[test]
    fn the_note_is_predicted_with_the_speed_the_air_steps_at() {
        for warmth in [0., 20., 40.] {
            let mut p = ClosedPipe::new();
            p.warmth = Q::new(warmth);
            let (law, stepped) = (p.sound().value(), p.carried());
            assert!(
                (law / stepped - 1.).abs() < 1e-12,
                "{warmth}: {law} {stepped}"
            );
        }
    }

    #[test]
    fn the_organ_pipe_holds_the_airs_squeeze_and_slices() {
        let mut p = ClosedPipe::new();
        p.advance(crate::dt!(0.003));
        let s = p.solid_state();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        let scale = p.squeeze_scale();
        for i in 0..ORGAN_PLACES {
            let x = i as f64 / (ORGAN_PLACES - 1) as f64;
            assert!((d(16 + i) - (p.squeeze(x) / scale).clamp(-1., 1.)).abs() < 1e-5);
        }
        let len = p.length.value() * ORGAN_SCALE;
        for i in 0..ORGAN_SLICES {
            let x = (i + 1) as f64 / (ORGAN_SLICES + 1) as f64;
            let want = (x + p.air.at(x) * 8.).clamp(0., 1.) * len;
            assert!((d(100 + i) - want).abs() < 1e-5);
        }
    }
    #[test]
    fn a_closed_pipe_rings_at_odd_quarters_and_a_pipe_closed_twice_does_not() {
        let ring = |mode: f64, open: bool| {
            let mut p = ClosedPipe::new();
            p.set(&[0.5, mode, 20.]);
            p.switch(0, open);
            p.advance(crate::dt!(0.05));
            (p.measured().map_or(f64::NAN, Q::value), p.note().value())
        };
        let (f1, law1) = ring(1., true);
        // √(γ·R·T/M) of dry air at 20 °C is 343.20 m/s.
        assert!((law1 - 343.20 / 2.).abs() < 0.01, "{law1}");
        assert!((f1 / law1 - 1.).abs() < 0.01, "{f1} {law1}");
        let (f3, law3) = ring(2., true);
        assert!(
            (f3 / law3 - 1.).abs() < 0.01 && (law3 / law1 - 3.).abs() < 1e-9,
            "{f3}"
        );
        let (shut, law) = ring(1., false);
        assert!((shut / law - 1.).abs() > 0.3, "{shut} {law}");
        // Without the wave equation stepping it, the air keeps the shape it was let go in.
        let mut still = ClosedPipe::new();
        still.switch(1, false);
        let before = still.air.heights().to_vec();
        still.advance(crate::dt!(0.05));
        assert_eq!(still.air.heights(), before);
        assert_eq!(still.measured(), Some(Q::new(0.)));
    }
}
