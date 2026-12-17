//! First-order spin-spin splitting by equivalent spin-half neighbours. The spin ensemble
//! supplies line weights; the coil hears their precessions added (superposition's own law),
//! fading together (the exponential function's), and the spectrum is that signal's Fourier
//! transform (its own code, called), each line a Lorentzian as wide as the fading makes it.

use crate::math::fourier_pde::transform_of;
use crate::math::functions::exp;
use crate::math::number::square_root_of;
use crate::math::trigonometry::superposed;
use crate::math::{Galton, binomial};
use crate::units::count::Lines;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Tape, Trace, ink,
};
use std::f64::consts::{FRAC_PI_2, TAU};

const NEIGHBOURS: Slider<Pure> =
    Slider::new(0, Range::new("equivalent neighbours", 1., 3., 3.).whole());
const COUPLING: Slider<Hertz> = Slider::new(1, Range::new("coupling J", 2.5, 15., 7.3).sym("J"));
const PARAMS: &[Param] = &[NEIGHBOURS.param, COUPLING.param];
/// How long the signal takes to fade to 1/e, the screen's span, and how long a record the
/// spectrum is transformed from (six fadings: what is left is a quarter of a percent).
const T2: Q<Second> = Q::new(0.3);
const END: Q<Second> = Q::new(0.48);
const RECORD: f64 = 6. * T2.value();
/// The record's samples, and the spectrum's points across its span.
const SAMPLES: usize = 1200;
const POINTS: usize = 160;
const WIDTH: &str = "rms multiplet width";
const TALLEST: &str = "tallest line, over a lone line's";
const HZ: Q<Hertz> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);
const LINE: Q<Lines> = Q::new(1.);

struct Multiplet {
    ensemble: Galton,
    seed: u64,
    n: u64,
    j: Q<Hertz>,
    coupled: bool,
    time: Q<Second>,
    readout: Tape,
    /// The lines the spectrum was last transformed from, and the spectrum: (Hz from the
    /// centre, height over a lone line's peak).
    heard: Vec<[f64; 2]>,
    spectrum: Vec<[f64; 2]>,
}

impl Multiplet {
    fn new(seed: u64) -> Self {
        let n = NEIGHBOURS.start().value() as u64;
        let mut m = Self {
            ensemble: Self::sample(seed, n),
            seed,
            n,
            j: COUPLING.start(),
            coupled: true,
            time: Q::new(0.),
            readout: Tape::new(360),
            heard: Vec::new(),
            spectrum: Vec::new(),
        };
        m.listen();
        m
    }

    fn sample(seed: u64, n: u64) -> Galton {
        let mut ensemble = Galton::with(seed, 96, n, 0.5);
        for _ in 0..32 {
            ensemble.step(crate::dt!(0.1));
        }
        ensemble
    }

    // Rotating-frame offsets; one up neighbour adds J/2, one down subtracts J/2.
    fn offset(&self, k: u64) -> f64 {
        (k as f64 - 0.5 * self.n as f64) * self.j.value()
    }

    fn lines(&self) -> Vec<[f64; 2]> {
        if !self.coupled || self.ensemble.balls == 0 {
            return vec![[0., 1.]];
        }
        self.ensemble
            .bins
            .iter()
            .enumerate()
            .filter(|(_, hits)| **hits > 0)
            .map(|(k, hits)| {
                [
                    self.offset(k as u64),
                    *hits as f64 / self.ensemble.balls as f64,
                ]
            })
            .collect()
    }

    /// The lines' spread about the centre: the root (its own law) of their weighted mean square.
    fn moment(&self) -> f64 {
        square_root_of(
            self.lines()
                .into_iter()
                .map(|[hz, weight]| hz * hz * weight)
                .sum::<f64>(),
        )
    }

    /// Half the spectrum's width on the picture, Hz.
    fn span(&self) -> f64 {
        0.7 * self.j.value() * (self.n as f64 + 1.)
    }

    /// What the coil's two channels hear `t` seconds after the pulse from `lines`, a quarter
    /// turn apart: their precessions added (superposition's law), fading together (the
    /// exponential function's).
    fn heard_at(lines: &[[f64; 2]], t: f64) -> [f64; 2] {
        let waves = |phase: f64| -> Vec<(f64, f64, f64)> {
            lines.iter().map(|[hz, w]| (*w, TAU * hz, phase)).collect()
        };
        let fade = exp(-t / T2.value());
        [
            fade * superposed(&waves(FRAC_PI_2), t),
            fade * superposed(&waves(0.), t),
        ]
    }
    fn signal(&self, t: f64) -> f64 {
        Self::heard_at(&self.lines(), t)[0]
    }

    /// The spectrum of the signal as recorded: the real part of its Fourier transform (the
    /// transform's own law, of each channel) at each point across the span, over a lone
    /// line's peak, T2.
    fn listen(&mut self) {
        let lines = self.lines();
        let dt = RECORD / SAMPLES as f64;
        let record: Vec<[f64; 2]> = (0..SAMPLES)
            .map(|i| Self::heard_at(&lines, (i as f64 + 0.5) * dt))
            .collect();
        let channel = |c: usize| {
            let record = &record;
            move |t: f64| {
                record
                    .get(((t / dt) as usize).min(SAMPLES - 1))
                    .and_then(|r| r.get(c))
                    .copied()
                    .unwrap_or(0.)
            }
        };
        let half = self.span();
        self.spectrum = (0..=POINTS)
            .map(|i| {
                let hz = -half + 2. * half * i as f64 / POINTS as f64;
                let [re, _] = transform_of(channel(0), 0., RECORD, TAU * hz, SAMPLES);
                let [_, im] = transform_of(channel(1), 0., RECORD, TAU * hz, SAMPLES);
                [hz, (re - im) / T2.value()]
            })
            .collect();
        self.heard = lines;
    }

    /// The spectrum's lines: each point higher than both neighbours and above a twentieth of
    /// the tallest, its place and height by the parabola through the three.
    fn peaks(&self) -> Vec<[f64; 2]> {
        let top = self.spectrum.iter().fold(0f64, |a, p| a.max(p[1]));
        self.spectrum
            .windows(3)
            .filter_map(|w| match w {
                [a, b, c] if b[1] > a[1] && b[1] >= c[1] && b[1] > 0.05 * top => {
                    let bend = a[1] - 2. * b[1] + c[1];
                    let d = if bend < 0. {
                        0.5 * (a[1] - c[1]) / bend
                    } else {
                        0.
                    };
                    Some([b[0] + d * (c[0] - b[0]), b[1] - 0.25 * (a[1] - c[1]) * d])
                }
                _ => None,
            })
            .collect()
    }

    /// The spectrum at `hz` by Lorentz's closed form, apart: each line of weight w at f₀
    /// gives w/(1 + (2π T2 (f − f₀))²).
    fn lorentz(&self, hz: f64) -> f64 {
        let width = TAU * T2.value();
        self.heard
            .iter()
            .map(|[at, w]| w / (1. + (width * (hz - at)).powi(2)))
            .sum()
    }
}

impl Model for Multiplet {
    fn set(&mut self, values: &[f64]) {
        let n = NEIGHBOURS.read(values).value() as u64;
        let j = COUPLING.read(values);
        if n != self.n || j != self.j {
            if n != self.n {
                self.ensemble = Self::sample(self.seed, n);
            }
            (self.n, self.j) = (n, j);
            self.poke();
            self.listen();
        }
    }

    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && self.coupled != on {
            self.coupled = on;
            self.poke();
            self.listen();
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if self.coupled {
            self.ensemble.step(dt);
        }
        if self.lines() != self.heard {
            self.listen();
        }
        self.time = self.time + Q::<Second>::new(1.) * (dt.s() * 0.082);
        if self.time > END {
            self.time = Q::new(0.);
            self.readout.clear();
        }
        let t = self.time.value();
        self.readout.push_timed([t, self.signal(t)]);
    }

    fn observables(&self) -> Vec<Observable> {
        let peaks = self.peaks();
        let n = self.n as f64;
        let mut out = vec![
            Row::new(WIDTH, HZ * self.moment())
                .against(self.j * (0.5 * n.sqrt()))
                .row(),
            Row::new("lines in the spectrum", LINE * peaks.len() as f64)
                .against(LINE * (n + 1.))
                .row(),
        ];
        if let (Some(first), Some(last)) = (peaks.first(), peaks.last())
            && peaks.len() > 1
        {
            out.push(
                Row::new(
                    "line spacing",
                    HZ * ((last[0] - first[0]) / (peaks.len() - 1) as f64),
                )
                .against(self.j)
                .row(),
            );
        }
        if let Some([at, h]) = peaks.iter().copied().max_by(|a, b| a[1].total_cmp(&b[1])) {
            out.push(
                Row::new(TALLEST, ONE * h)
                    .against(ONE * self.lorentz(at))
                    .row(),
            );
        }
        out
    }

    /// The spectrometer: the magnet's poles with the sample tube in its coil between them,
    /// the coil's signal on a screen as the model sums it, and below the spectrum the signal
    /// makes: a line for each number of neighbours pointing up, as tall as the share of the
    /// model's molecules that have it, each as wide as the signal's fading gives it.
    fn draw(&self, stage: &mut Stage) {
        use crate::kit::{glass, glow_path, light, pen, shade};
        // The magnet: two poles, the tube between them in its coil.
        let steel = ink::mix(ink::MUTED, ink::WALL, 0.5);
        for (y0, y1, name) in [(0.1f32, 0.2f32, "N"), (0.4, 0.5, "S")] {
            stage.rect([0.08, y0], [0.46, y1], 0.012, shade(steel, 0.3), 1., 0.);
            stage.line(
                [0.1, y0 + 0.01],
                [0.44, y0 + 0.01],
                pen::FINE,
                light(steel, 0.4),
                0.7,
                0.,
            );
            stage.tag(
                [0.05, (y0 + y1) / 2. + 0.01],
                name,
                ink::MUTED,
                Anchor::Middle,
            );
        }
        glass(stage, [0.25, 0.06], [0.29, 0.54]);
        stage.rect([0.255, 0.26], [0.285, 0.36], 0.008, ink::COOL, 0.4, 0.);
        for k in 0..6 {
            let y = 0.245 + 0.022 * k as f32;
            stage.line([0.23, y], [0.31, y + 0.011], 0.003, ink::WARM, 0.9, 0.2);
        }
        stage.tag([0.38, 0.31], "coil", ink::WARM, Anchor::Start);
        // The screen: the coil's signal as the model sums it.
        let (sx0, sx1, sy0, sy1) = (0.6f32, 1.54f32, 0.1f32, 0.46f32);
        stage.rect(
            [sx0 - 0.015, sy0 - 0.015],
            [sx1 + 0.015, sy1 + 0.015],
            0.012,
            shade(steel, 0.5),
            1.,
            0.,
        );
        stage.rect([sx0, sy0], [sx1, sy1], 0.006, [0.02, 0.06, 0.04], 1., 0.);
        for k in 1..8 {
            let x = sx0 + (sx1 - sx0) * k as f32 / 8.;
            stage.line([x, sy0], [x, sy1], pen::HAIR, ink::GREEN, 0.12, 0.);
        }
        let mid = (sy0 + sy1) / 2.;
        stage.line([sx0, mid], [sx1, mid], pen::HAIR, ink::GREEN, 0.25, 0.);
        let points: Vec<_> = self
            .readout
            .to_vec()
            .into_iter()
            .map(|[t, a]| {
                [
                    sx0 + (sx1 - sx0) * (t / END.value()) as f32,
                    mid - 0.15 * a as f32,
                ]
            })
            .collect();
        glow_path(stage, &points, pen::FINE, ink::GREEN, 1.);
        stage.tag([sx0 + 0.01, sy1 - 0.015], "0 ms", ink::GREEN, Anchor::Start);
        stage.tag(
            [sx1 - 0.01, sy1 - 0.015],
            format!("{} ms", crate::short(END.to::<Millisecond>().value())),
            ink::GREEN,
            Anchor::End,
        );
        // The spectrum.
        let (x0, x1, top, bottom) = (0.1f32, 1.5f32, 0.6f32, 0.86f32);
        let half = self.span();
        let x = |hz: f64| x0 + (x1 - x0) * (0.5 + 0.5 * hz / half) as f32;
        stage.line([x0, bottom], [x1, bottom], pen::FINE, ink::MUTED, 0.8, 0.);
        // The tallest line four fifths up, clear of the weights written over the lines.
        let tallest = self
            .spectrum
            .iter()
            .fold(0f64, |a, p| a.max(p[1]))
            .max(1e-9);
        let curve: Vec<[f32; 2]> = self
            .spectrum
            .iter()
            .map(|&[hz, h]| [x(hz), bottom - 0.8 * (bottom - top) * (h / tallest) as f32])
            .collect();
        glow_path(stage, &curve, pen::FINE, ink::VIOLET, 1.);
        for [hz, w] in self.lines() {
            let up = ((hz / self.j.value().max(1e-9)) + 0.5 * self.n as f64).round() as usize;
            let arrows: String = (0..self.n as usize)
                .map(|i| if i < up { '↑' } else { '↓' })
                .collect();
            let label = if self.coupled { arrows } else { String::new() };
            stage.tag([x(hz), top - 0.045], label, ink::VIOLET, Anchor::Middle);
            stage.tag(
                [x(hz), top - 0.01],
                crate::short(w),
                ink::MUTED,
                Anchor::Middle,
            );
        }
        for k in [-1., 0., 1.] {
            let hz = k * self.j.value() * 2.;
            if hz.abs() < half {
                stage.tag(
                    [x(hz), bottom + 0.04],
                    crate::signed(hz),
                    ink::MUTED,
                    Anchor::Middle,
                );
            }
        }
        stage.tag(
            [x0, bottom + 0.08],
            "Hz from the centre",
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [1.54, 0.03],
            format!(
                "{} neighbours, J {} Hz",
                self.n,
                crate::short(self.j.value())
            ),
            ink::INK,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        let sticks = self
            .lines()
            .into_iter()
            .flat_map(|[x, a]| [[x, 0.], [x, a], [x, 0.]])
            .collect();
        let law = (0..=self.n)
            .map(|k| [self.offset(k), binomial(self.n, k, 0.5)])
            .collect();
        let margin = self.span();
        Plot {
            x: Axis::new("offset from centre", -margin, margin).of::<crate::units::Hertz>(),
            y: Axis::new("relative line area", 0., 1.05),
            series: vec![
                Series::theory("equivalent spins", Trace::Dots, law),
                Series::measured("sampled spins", Trace::Line, sticks, ink::VIOLET),
            ],
        }
    }

    fn grab(&self, [x, y]: [f32; 2]) -> Option<(usize, f64)> {
        ((0.13..=1.47).contains(&x) && (0.63..=0.88).contains(&y))
            .then(|| (1, COUPLING.param.at(((x - 0.13) / 1.34) as f64)))
    }

    fn poke(&mut self) {
        self.time = Q::new(0.);
        self.readout.clear();
    }

    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("binomial", &self.ensemble)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.27, 0.31])]
    }
    crate::inside!(ensemble);
}

pub const LENS: Lens = Lens {
    scale: Some(-10),
    params: PARAMS,
    switches: &[Switch::part("coupled spin ensemble", "binomial", &[WIDTH]).after(18.)],
    poke: Some("New receive pulse"),
    ..super::spine::lens_of("nmr-multiplet", "4D", |seed| Box::new(Multiplet::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame of no time keeps nothing more of the signal read out.
    #[test]
    fn a_frame_of_no_time_reads_out_nothing_more() {
        let mut m = Multiplet::new(1);
        for _ in 0..10 {
            m.step(crate::dt!(1. / 60.));
        }
        let n = m.readout.len();
        m.step(crate::dt!(0.));
        assert_eq!(m.readout.len(), n);
    }

    #[test]
    fn sampled_quartet_has_binomial_intensities_and_a_first_fid_null() {
        let mut m = Multiplet::new(9);
        for _ in 0..300 {
            m.step(crate::dt!(0.1));
        }
        let [a, b, c, d] = m.lines()[..] else {
            panic!("missing quartet")
        };
        for ([hz, weight], expected) in [a, b, c, d].into_iter().zip([0.125, 0.375, 0.375, 0.125]) {
            assert!((weight - expected).abs() < 0.022);
            assert!((hz.abs() - 3.65).abs() < 0.002 || (hz.abs() - 10.95).abs() < 0.002);
        }
        // For equally likely spin-half states, the ideal FID contains cos³(π J t).
        assert!(m.signal(1. / (2. * 7.3)).abs() < 0.012);
        let t = 1. / (3. * 7.3);
        assert!((m.signal(t) - 0.125 * (-t / T2.value()).exp()).abs() < 0.022);
        assert!((m.moment() - (3f64).sqrt() * 3.65).abs() < 0.20);
    }
}

#[cfg(test)]
mod transform_tests {
    use super::*;

    /// The spectrum the transform makes of the recorded signal is Lorentz's closed form
    /// everywhere across its span (the record cut after six fadings leaves a quarter of a
    /// percent), and its lines stay resolved at the smallest coupling.
    #[test]
    fn the_transformed_signal_is_lorentz_line_shape() {
        for j in [2.5, 15.] {
            let mut m = Multiplet::new(4);
            m.set(&[3., j]);
            for _ in 0..30 {
                m.step(crate::dt!(0.1));
            }
            for &[hz, h] in &m.spectrum {
                assert!((h - m.lorentz(hz)).abs() < 0.01, "{j} {hz} {h}");
            }
            assert_eq!(m.peaks().len(), 4, "{j}");
        }
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_spectrum_peaks_at_the_models_lines_as_tall_as_their_shares() {
        let mut m = Multiplet::new(2);
        for _ in 0..40 {
            m.step(crate::dt!(0.1));
        }
        let lines = m.lines();
        let peaks = m.peaks();
        assert_eq!((lines.len(), peaks.len()), (4, 4));
        for ([hz, w], [at, h]) in lines.iter().zip(&peaks) {
            // At a line: its own weight plus the others' tails, which are small at this J (the
            // parabola through the spectrum's points reads the top to a few thousandths).
            assert!((at - hz).abs() < 0.05, "{hz} {at}");
            assert!(*h > w - 0.005 && *h < w + 0.05, "{hz} {h} {w}");
        }
        let mut stage = Stage::default();
        m.draw(&mut stage);
        assert!(stage.tags.iter().any(|t| t.text == "↑↑↓"));
    }
}
