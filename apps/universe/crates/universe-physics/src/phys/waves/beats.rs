use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::Superposition;
use crate::math::number::square_root_of;
use crate::math::trigonometry::cos_difference;
use crate::phys::waves::phase_apart;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Tape,
    Trace, ink,
};

/// Two notes sounding together: their pressures add as two turning vectors do, and the
/// ear hears the sum grow loud and soft as often a second as the notes differ in pitch.
#[derive(Clone)]
pub struct Beats {
    pub notes: Superposition,
    /// The pressure at the ear, (time in seconds, height), the last half second.
    pub heard: Tape,
    /// Loudness: the largest pressure over the last few milliseconds (time in seconds).
    pub loud: Tape,
    window: Tape<f64>,
    /// The moments the loudness fell through its middle.
    pub falls: Vec<Q<Second>>,
    pub above: bool,
    pub time: Q<Second>,
    /// The part of a sample owed to the next frame.
    clock: crate::Carry,
}

/// The sliders: the second note, and its loudness as a share of the first's.
const SECOND: Slider<Hertz> =
    Slider::new(0, Range::new("second note", 430., 450., 443.).sym("f_2"));
const LOUDNESS: Slider<Pure> = Slider::new(
    1,
    Range::new("second note's loudness", 0.2, 1., 1.).sym("A_2/A_1"),
);

/// Two notes beat as often as their frequencies differ: |f₁ − f₂|.
pub fn beat_frequency(f1: Q<Hertz>, f2: Q<Hertz>) -> Q<Hertz> {
    (f1 - f2).abs()
}

pub const BEATS_PARAMS: &[Param] = &[SECOND.param, LOUDNESS.param];
/// The first note, Hz; the ear's samples a second; the model's seconds a viewer's second.
pub const FIRST: f64 = 440.;
pub const SAMPLES: f64 = 8000.;
/// The loudness is the most in this many samples: three milliseconds, more than one turn of
/// either note.
const KEEP: usize = (0.003 * SAMPLES) as usize;
const SLOW: f64 = 1.;

impl Beats {
    pub(crate) fn new() -> Self {
        let mut notes = Superposition::new();
        notes.a.frequency = FIRST;
        notes.b.frequency = 443.;
        notes.a.amplitude = 0.5;
        notes.b.amplitude = 0.5;
        Self {
            notes,
            heard: Tape::new(4000),
            loud: Tape::new(2200),
            window: Tape::new(KEEP),
            falls: Vec::new(),
            above: true,
            time: Q::new(0.),
            clock: crate::Carry::default(),
        }
    }
    pub fn fresh(&mut self) {
        self.clock = crate::Carry::default();
        self.notes.a.reset();
        self.notes.b.reset();
        self.heard.clear();
        self.loud.clear();
        self.window.clear();
        self.falls.clear();
        self.above = true;
        self.time = Q::new(0.);
    }
    /// One sample of the ear's.
    pub fn sample(&mut self) {
        let h = 1. / SAMPLES;
        self.notes.step(crate::dt!(1. / SAMPLES));
        // The kernel's number, in seconds (SI by construction).
        self.time = self.time + Q::<Second>::from_si(h);
        let p = self.notes.height();
        let now = self.time.value();
        self.heard.push([now, p]);
        // Loudness over the last three milliseconds.
        self.window.push(p.abs());
        let l = self.window.iter().copied().fold(0., f64::max);
        if ((now * SAMPLES).round() as u64).is_multiple_of(8) {
            self.loud.push([now, l]);
        }
        let (a, b) = (
            self.notes.a.amplitude,
            if self.notes.both {
                self.notes.b.amplitude
            } else {
                0.
            },
        );
        let middle = 0.5 * ((a + b) + (a - b).abs());
        if self.window.len() >= KEEP {
            if self.above && l < middle - 0.02 {
                self.above = false;
                self.falls.push(self.time);
            } else if !self.above && l > middle + 0.02 {
                self.above = true;
            }
        }
    }
    /// Beats a second, from the falls counted.
    pub fn measured(&self) -> Option<Q<Hertz>> {
        let (first, last) = (*self.falls.first()?, *self.falls.last()?);
        let beats = Q::<count::Cycles>::from_si((self.falls.len() - 1) as f64);
        (self.falls.len() >= 3).then(|| (beats / (last - first)).to())
    }
    /// The two notes' frequencies, from the turning vectors (turns a second).
    fn notes(&self) -> (Q<Hertz>, Q<Hertz>) {
        (
            Q::from_si(self.notes.a.frequency),
            // The kernel's number is in SI by construction.
            Q::from_si(self.notes.b.frequency),
        )
    }
    pub fn law(&self) -> Q<Hertz> {
        let (a, b) = self.notes();
        beat_frequency(a, b)
    }
}

impl Model for Beats {
    fn set(&mut self, values: &[f64]) {
        let (f, share) = (SECOND.read(values).value(), LOUDNESS.read(values).value());
        if (f, 0.5 * share) != (self.notes.b.frequency, self.notes.b.amplitude) {
            self.notes.b.frequency = f;
            self.notes.b.amplitude = 0.5 * share;
            self.fresh();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.notes.both {
            self.notes.switch(0, on);
            self.fresh();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let n = crate::kit::trials(&mut self.clock, dt, crate::rate!(SLOW * SAMPLES));
        for _ in 0..n {
            self.sample();
        }
        if self.time > Q::new(60.) {
            self.fresh();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        let beats = Row::new(
            "beats a second, counted",
            self.measured().unwrap_or(Q::new(0.)),
        );
        // Against the two notes' difference even with the second note gone: the beats it
        // predicts are then not there.
        // No three falls counted in less time than four beats take is no count yet.
        let counting =
            self.measured().is_none() && (self.time * self.law()).to::<Pure>() < Q::new(4.);
        out.push(if self.law() > Q::new(0.5) {
            let o = beats.against(self.law()).row();
            if counting { o.waiting() } else { o }
        } else {
            beats.row()
        });
        let loud = self.loud.to_vec();
        let (most, least) = (
            loud.iter().map(|p| p[1]).fold(0., f64::max),
            loud.iter().map(|p| p[1]).fold(1., f64::min),
        );
        // The kernel's number, in a pure number (SI by construction).
        out.push(Row::new("loudest to softest", Q::<Pure>::from_si(most - least)).row());
        // Two waves of heights A₁ and A₂ added are as high as √(A₁² + A₂² + 2A₁A₂·cos(a − b)),
        // cos(a − b) by the identities' own sum formula: in step (a = b) and half a turn
        // apart, against the loudest and softest heard once a whole beat has been heard.
        let (a, b) = (self.notes.a.amplitude, self.notes.b.amplitude);
        let added = |apart: f64| {
            square_root_of(a * a + b * b + 2. * a * b * cos_difference(apart, 0.)).max(0.)
        };
        let swing = added(0.) - added(std::f64::consts::PI);
        if self.notes.both && self.falls.len() >= 2 {
            out.push(
                // The law's number, a pure number (SI by construction).
                Row::new(
                    "loudest to softest, by the sum formula",
                    Q::<Pure>::from_si(swing),
                )
                .against(Q::<Pure>::from_si(most - least))
                .row(),
            );
        }
        out.push(Count::new("beats heard", self.falls.len() as u64, "beats").row());
        // The turns the two notes came apart from the first beat heard to the last,
        // interference's own law (a time over a beat's period, as a path over a wavelength),
        // against the beats heard between them (read beat to beat, not to now: a beat is
        // counted whole, so between beats the count would trail the turns by the part since).
        let (fa, fb) = self.notes();
        let at = |t: Option<&Q<Second>>| t.map_or(0., |t| t.value());
        let gone = at(self.falls.last()) - at(self.falls.first());
        let turns =
            phase_apart(gone, 1. / (fb - fa).abs().value().max(1e-9)) / std::f64::consts::TAU;
        if self.notes.both && self.falls.len() >= 3 {
            out.push(
                // The law's number, a pure number (SI by construction).
                Row::new(
                    "beats since the first, by the turns apart",
                    Q::<Pure>::from_si(turns),
                )
                .against(Q::<Pure>::from_si((self.falls.len() - 1) as f64))
                .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The pressure at the ear, the last half second, and the loudness above it.
        let now = self.time.value();
        let (x0, x1, mid, k) = (0.34f32, 1.5f32, 0.55f32, 0.28f32);
        // Two tuning forks, each ringing as its note's turning vector says (the tines spread
        // as far as its shadow), the second only while it is sounding.
        let forks = [
            (
                0.16f32,
                0.36f32,
                self.notes.a.tip()[1],
                self.notes.a.frequency,
                true,
            ),
            (
                0.16,
                0.74,
                self.notes.b.tip()[1],
                self.notes.b.frequency,
                self.notes.both,
            ),
        ];
        for (x, y, swing, hz, on) in forks {
            let d = 0.012 + if on { 0.02 * swing as f32 } else { 0. };
            let c = if on { ink::INK } else { ink::DIM };
            for s in [-1f32, 1.] {
                stage.line(
                    [x + s * d, y - 0.1],
                    [x + s * 0.012, y + 0.02],
                    0.006,
                    kit::shade(c, 0.2),
                    1.,
                    0.,
                );
            }
            stage.line(
                [x - 0.012, y + 0.02],
                [x + 0.012, y + 0.02],
                0.006,
                kit::shade(c, 0.2),
                1.,
                0.,
            );
            stage.line(
                [x, y + 0.02],
                [x, y + 0.1],
                0.006,
                kit::shade(c, 0.2),
                1.,
                0.,
            );
            stage.tag(
                [x, y + 0.14],
                format!("{hz} Hz", hz = crate::short(hz)),
                c,
                Anchor::Middle,
            );
            if on {
                stage.line(
                    [x + 0.04, y - 0.04],
                    [x0 - 0.02, mid],
                    kit::pen::HAIR,
                    ink::DIM,
                    0.6,
                    0.,
                );
            }
        }
        let pts: Vec<[f32; 2]> = self
            .heard
            .to_vec()
            .iter()
            .filter(|p| now - p[0] < 0.5)
            .map(|p| {
                [
                    x1 - (x1 - x0) * ((now - p[0]) / 0.5) as f32,
                    mid - k * p[1] as f32,
                ]
            })
            .collect();
        stage.path(&pts, 0.0012, ink::COOL, 0.8, 0.2);
        let loud: Vec<[f32; 2]> = self
            .loud
            .to_vec()
            .iter()
            .filter(|p| now - p[0] < 0.5)
            .map(|p| {
                [
                    x1 - (x1 - x0) * ((now - p[0]) / 0.5) as f32,
                    mid - k * p[1] as f32,
                ]
            })
            .collect();
        stage.path(&loud, 0.003, ink::GOLD, 1., 0.6);
        stage.line([x0, mid], [x1, mid], 0.0012, ink::WALL, 1., 0.);
        for f in self
            .falls
            .iter()
            .map(|f| f.value())
            .filter(|f| now - f < 0.5)
        {
            let x = x1 - (x1 - x0) * ((now - f) / 0.5) as f32;
            stage.line([x, 0.88], [x, 0.92], 0.003, ink::GOLD, 1., 0.5);
        }
        stage.tag(
            [x0, 0.95],
            "a mark each time the sound goes soft",
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [x0, 0.1],
            format!(
                "{} Hz and {} Hz at the ear, the last half second",
                crate::short(self.notes.a.frequency),
                crate::short(self.notes.b.frequency)
            ),
            ink::INK,
            Anchor::Start,
        );
        stage.tag([x1, 0.18], "loudness", ink::GOLD, Anchor::End);
    }
    fn plot(&self) -> Plot {
        let a = self.notes.a.amplitude;
        let b = if self.notes.both {
            self.notes.b.amplitude
        } else {
            0.
        };
        let df = self.law();
        let t0 = (self.time.value() - 2.).max(0.);
        let (pa, pb) = (self.notes.a.phase, self.notes.b.phase);
        Graph::<Second, Pure>::new(
            Axis::new("time", t0, t0 + 2.),
            Axis::new("loudness", 0., 1.1),
        )
        .measured(
            "heard",
            Trace::Line,
            self.loud
                .to_vec()
                .into_iter()
                // The kernel's number is in SI by construction.
                .map(|[t, l]| (Q::from_si(t), Q::from_si(l))),
            ink::GOLD,
        )
        .law_named("the two vectors' sum", |t| {
            let turns: Q<Pure> = (df * t).to();
            let d = std::f64::consts::TAU * turns.value() + pa - pb;
            // The kernel's number is in SI by construction.
            Q::from_si((a * a + b * b + 2. * a * b * d.cos()).max(0.).sqrt())
        })
        .done()
    }
    fn poke(&mut self) {
        self.fresh();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([1.4, 0.4])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("superposition", &self.notes)]
    }
    crate::inside!(notes);
}

pub const BEATS: Lens = Lens {
    scale: Some(0),
    params: BEATS_PARAMS,
    switches: &[Switch::part(
        "the second note",
        "superposition",
        &["beats a second, counted"],
    )],
    poke: Some("Listen afresh"),
    ..crate::phys::spine::lens_of("beats", "4D", |_| Box::new(Beats::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame of no time, and a step too short for a whole sample, hear nothing more: every
    /// record of the ear (heard, its window, loudness, falls) as it was.
    #[test]
    fn a_frame_of_no_time_hears_nothing_more() {
        let mut m = Beats::new();
        for _ in 0..90 {
            m.step(crate::dt!(1. / 60.));
        }
        let lens = |m: &Beats| (m.heard.len(), m.window.len(), m.loud.len(), m.falls.len());
        let (before, time) = (lens(&m), m.time);
        for _ in 0..10 {
            m.step(crate::dt!(0.));
        }
        assert_eq!((lens(&m), m.time), (before, time), "frames of no time");
        let mut m = Beats::new();
        let start = lens(&m);
        m.step(crate::dt!(0.25 / (SLOW * SAMPLES)));
        assert_eq!(lens(&m), start, "a quarter of a sample");
    }

    /// A second of a screen of any frame rate runs the sound's samples a second, to one.
    #[test]
    fn a_fast_screen_samples_the_sound_as_often_as_a_slow_one() {
        for hz in [60_u32, 144, 165] {
            let mut m = Beats::new();

            let before = m.time.value() * SAMPLES;
            for _ in 0..hz {
                m.step(crate::Dt::new(1. / f64::from(hz)).unwrap());
            }
            let ran = m.time.value() * SAMPLES - before;
            assert!((ran - SLOW * SAMPLES).abs() <= 1., "{hz} Hz: {ran}");
        }
    }
    #[test]
    fn two_notes_beat_as_often_as_they_differ() {
        for f in [436., 443., 446.] {
            let mut b = Beats::new();
            b.set(&[f, 1.]);
            for _ in 0..(4. * SAMPLES) as usize {
                b.sample();
            }
            let m = b.measured().map_or(0., Q::value);
            assert!((m - (f - FIRST).abs()).abs() < 0.05, "{f}: {m}");
        }
        let mut b = Beats::new();
        b.switch(0, false);
        for _ in 0..(2. * SAMPLES) as usize {
            b.sample();
        }
        assert!(b.falls.is_empty());
    }
}
