//! A travelling wave, made of its formulas: the string's shape is a sine of the place, one
//! turn a wavelength, y = A·sin(2π·x/λ), shifted along by the frequency's turns,
//! y = A·sin(2π·(x/λ − f·t)). A crest, followed along the string, goes at f·λ.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::fourier_pde::wave_pull;
use crate::math::functions::transformed;
use crate::math::trigonometry::{sin, sine};
use crate::phys::oscillations::swing_at;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// The sliders, each in its unit.
const FREQUENCY: Slider<Hertz> = Slider::new(0, Range::new("frequency", 0.2, 2., 0.5));
const WAVELENGTH: Slider<Metre> = Slider::new(1, Range::new("wavelength", 0.3, 2., 1.2));
const HEIGHT: Slider<Centimetre> = Slider::new(2, Range::new("height", 1., 10., 6.));

pub const WAVE_PARAMS: &[Param] = &[FREQUENCY.param, WAVELENGTH.param, HEIGHT.param];

/// The string's length shown, m, and the places it is sampled at to find its crests.
const SHOWN: f64 = 4.;
const SAMPLES: usize = 400;

/// The letters of the form, each with the unit it is read in.
const F: Letter<Hertz> = Letter::new("f");
const LAMBDA: Letter<Metre> = Letter::new("λ");
const A: Letter<Centimetre> = Letter::new("A");
const TURNS: Letter<Pure> = Letter::new("x/λ");
const SHIFT: Letter<Pure> = Letter::new("f·t");
const Y: Letter<Centimetre> = Letter::new("y");
const PERIOD: Letter<Second> = Letter::new("T");
const V: Letter<MetrePerSecond> = Letter::new("v");
const DX: Letter<Metre> = Letter::new("Δx");
const PULL: Letter<MetrePerSecondSquared> = Letter::new("∂²y/∂t²");

/// How far either side the string's pull on a piece is read, m.
const STEP: f64 = 0.01;

/// The speed of a wave of frequency `f` and wavelength `lambda`: v = f·λ.
pub fn wave_speed(f: Q<Hertz>, lambda: Q<Metre>) -> Q<MetrePerSecond> {
    (f * lambda).to()
}

/// The turns a wave of wavelength `lambda` and frequency `f` has at the place `x` now,
/// x/λ − f·t, its sine (the sine's own), and its height there, A·sin(2π·(x/λ − f·t)).
fn travelling_in<'b, D: Dimension>(
    b: &'b Build<Second>,
    a: N<'b, D>,
    x: N<'b, Length>,
    lambda: N<'b, Length>,
    f: N<'b, Frequency>,
) -> (N<'b, One>, N<'b, One>, N<'b, One>, N<'b, D>) {
    let turns = x / lambda;
    let shift = b.mul(f, b.t());
    let tau = b.number(TAU);
    let s = sine(b, b.mul(tau, turns - shift));
    (turns, shift, s, b.scaled(a, &[s]))
}

/// The speed a wave of frequency `f` and wavelength `lambda` goes at, v = f·λ.
fn speed_in<'b>(
    b: &'b Build<Second>,
    f: N<'b, Frequency>,
    lambda: N<'b, Length>,
) -> N<'b, Velocity> {
    b.mul(f, lambda)
}

/// A travelling wave's own law, as a part of another lens's form: the height at the place
/// `x` (an axis of the form) of a wave of height `a`, wavelength `lambda` and frequency `f`
/// going the way x grows, A·sin(2π·(x/λ − f·t)), marked there as this lens.
pub fn travelling<'b, D: Dimension>(
    b: &'b Build<Second>,
    a: N<'b, D>,
    x: N<'b, Length>,
    lambda: N<'b, Length>,
    f: N<'b, Frequency>,
) -> N<'b, D> {
    b.entry("wave-motion", || {
        let (.., y) = travelling_in(b, a, x, lambda, f);
        b.mark(
            y,
            "the travelling wave, A·sin 2π(x/λ − f·t)",
            0.,
            Some("wave-motion"),
        );
        y
    })
}

/// A travelling wave's own law, as a part of another lens's form: the speed of a wave of
/// frequency `f` and wavelength `lambda`, v = f·λ, marked there as this lens.
pub fn wave_speed_of<'b>(
    b: &'b Build<Second>,
    f: N<'b, Frequency>,
    lambda: N<'b, Length>,
) -> N<'b, Velocity> {
    b.entry("wave-motion", || {
        let v = speed_in(b, f, lambda);
        b.mark(v, "the wave's speed, f·λ", 0., Some("wave-motion"));
        v
    })
}

/// [`travelling`] and [`wave_speed_of`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let (f, lambda) = (b.constant::<Hertz>(1., "f"), b.constant::<Metre>(1., "λ"));
    travelling(
        &b,
        b.constant::<Centimetre>(1., "A"),
        b.axis::<Metre>(0),
        lambda,
        f,
    );
    wave_speed_of(&b, f, lambda);
    b.finish()
}

static LAW: Law = Law::new("wave-motion");

/// A travelling wave's own law, as a law called: the speed of a wave of frequency `f` (Hz) and
/// wavelength `lambda` (m), v = f·λ in m/s.
pub fn speed_of(f: f64, lambda: f64) -> f64 {
    LAW.gives(f * lambda)
}

/// A travelling wave's own law, as a law called: its height at the place `x` at the time `t`,
/// A·sin(2π·(x/λ − f·t)), in the unit of `a`.
pub fn height_at(a: f64, x: f64, lambda: f64, f: f64, t: f64) -> f64 {
    LAW.gives(a * sin(TAU * (x / lambda - f * t)))
}

/// y(x, t) = A·sin(2π·(x/λ − f·t)) (the sine's own), x the place along the string; T = 1/f;
/// v = f·λ.
pub fn wave_motion_form() -> Form {
    let b = Build::<Second>::new();
    let f = b.slider(FREQUENCY, F);
    let lambda = b.slider(WAVELENGTH, LAMBDA);
    let a = b.slider(HEIGHT, A);
    let x = b.axis::<Metre>(0);
    let (turns, shift, s, y) = travelling_in(&b, a, x, lambda, f);
    b.named(turns, TURNS);
    b.named(shift, SHIFT);
    let y = b.named(y, Y);
    // The wave's period and the speed its crests move at: T = 1/f, v = f·λ.
    b.named(b.number(1.) / f, PERIOD);
    let v = b.named(speed_in(&b, f, lambda), V);
    // The string a step either side, the same wave (its sine one part with the first); the
    // piece's pull from them, v²·∂²y/∂x² (the wave equation's own).
    let dx = b.constant_as(STEP, DX);
    let side = |place| {
        let (.., sn, yn) = travelling_in(&b, a, place, lambda, f);
        b.join(sn, s);
        b.hush(yn);
        yn
    };
    let (before, after) = (side(x - dx), side(x + dx));
    b.named(wave_pull(&b, b.mul(v, v), y, &[before, after], dx), PULL);
    b.root(y);
    b.finish()
}

/// The string's height at `x` m now, cm.
fn height(run: &Run, x: f64) -> f64 {
    run.value_at(run.form.root, [x, 0., 0.])
}

/// The crests along the string now, m: each sample higher than both neighbours, set at the
/// top of the parabola through the three.
fn crests(run: &Run) -> Vec<f64> {
    let dx = SHOWN / SAMPLES as f64;
    let ys: Vec<f64> = (0..=SAMPLES).map(|i| height(run, i as f64 * dx)).collect();
    super::tops(&ys, dx, 1e-9)
}

/// Follow one crest: the one nearest where the followed crest was, or (when it has run off,
/// or none is followed) the first along the string, starting the track afresh.
fn after(run: &mut Run) {
    let (t, found) = (run.t(), crests(run));
    let last = run.log.last().copied();
    // A step of no time moves no crest: the one followed, still there, is kept as it is.
    if last.is_some_and(|p| p[0] == t && found.iter().any(|x| (x - p[1]).abs() < 1e-12)) {
        return;
    }
    let next = last.filter(|p| p[0] < t).and_then(|p| {
        found
            .iter()
            .copied()
            .filter(|x| (x - p[1]).abs() < 0.25 && *x < SHOWN - 0.3)
            .min_by(|a, b| (a - p[1]).abs().total_cmp(&(b - p[1]).abs()))
    });
    match next {
        Some(x) => run.log.push([t, x]),
        None => {
            run.log.clear();
            if let Some(x) = found.first() {
                run.log.push([t, *x]);
            }
        }
    }
    // The cards are read at the followed crest.
    run.here = [run.log.last().map_or(0., |p| p[1]), 0., 0.];
}

/// How long a crest is followed before its speed is read, s.
const FOLLOW: f64 = 0.3;

/// The followed crest's speed: how far it went over how long, once followed a while.
fn followed(run: &Run) -> Option<Q<MetrePerSecond>> {
    match run.log.as_slice() {
        // The log holds seconds and metres.
        [a, .., b] if b[0] - a[0] > FOLLOW => Some(Q::from_si((b[1] - a[1]) / (b[0] - a[0]))),
        _ => None,
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let law = wave_speed(run.q(F), run.q(LAMBDA));
    // A crest that does not move, or no crest at all, is followed at no speed; before it has
    // had the time to be followed, nothing is measured yet.
    let speed = followed(run).unwrap_or(Q::new(0.));
    let unfollowed = |o: Observable| {
        if followed(run).is_none() && run.t() <= FOLLOW {
            o.waiting()
        } else {
            o
        }
    };
    // The crest is found as the run steps: started or set and not stepped since, the place
    // the cards are read at is not yet a crest of this string.
    let at_crest = |o: Observable| {
        if run.t() > 0. { o } else { o.waiting() }
    };
    // The string's swing a quarter wave along: where it crosses (under a millionth of the
    // swing either way) there is no size for a share of it to be judged by.
    let a = run.q(A).value();
    let swing = swing_at(a, TAU * run.q(F).value(), run.t());
    let quarter = height(run, run.q(LAMBDA).value() / 4.);
    let crossing = |o: Observable| {
        if swing.abs().max(quarter.abs()) < 1e-6 * a {
            o.unscored()
        } else {
            o
        }
    };
    vec![
        unfollowed(Row::new("a crest's speed", speed).against(law).row()),
        // A quarter wave along, the string's piece swings in simple harmonic motion: its swing
        // by that motion's own law, A·cos(2πf·t), against the string there.
        crossing(
            Row::new(
                "a quarter wave along, by simple harmonic motion",
                // The law's number, in centimetres (SI by construction: 1e-2 m each).
                Q::<Centimetre>::from_si(swing * 1e-2),
            )
            // The kernel's number, in centimetres (1e-2 m each).
            .against(Q::<Centimetre>::from_si(quarter * 1e-2))
            .row(),
        ),
        // The piece at the followed crest pulled by its neighbours, against simple harmonic
        // motion's −(2πf)²·y there, worked out apart.
        at_crest(
            Row::new("the pull at the crest, by the wave equation", run.q(PULL))
                .against(Q::<MetrePerSecondSquared>::from_si(
                    -(TAU * run.q(F).value()).powi(2) * height(run, run.here[0]) * 1e-2,
                ))
                .row(),
        ),
        // The string now as its shape at the start shifted along by v·t (a shape shifted, its
        // own law), at the followed crest; against the string there as the form has it.
        at_crest(
            Row::new(
                "at the crest, the start shifted by v·t",
                // The law's height, in centimetres (SI by construction: 1e-2 m each).
                Q::<Centimetre>::from_si(
                    transformed(
                        |x| {
                            height_at(
                                run.q(A).value(),
                                x,
                                run.q(LAMBDA).value(),
                                run.q(F).value(),
                                0.,
                            )
                        },
                        1.,
                        1.,
                        run.q(V).value() * run.t(),
                        0.,
                        run.here[0],
                    ) * 1e-2,
                ),
            )
            // The kernel's number, in centimetres (1e-2 m each).
            .against(Q::<Centimetre>::from_si(height(run, run.here[0]) * 1e-2))
            .row(),
        ),
        Row::new(
            "crests on the string",
            // The kernel's number is in SI by construction.
            Q::<count::Crests>::from_si(crests(run).len() as f64),
        )
        .row(),
    ]
}

/// The string on the stage: its ends and its middle height, and the stage units a metre and
/// a centimetre of height.
const STRING: (f32, f32, f32) = (0.12, 1.48, 0.45);
const PER_CM: f32 = 0.02;

fn stage_x(x: f64) -> f32 {
    let (x0, x1, _) = STRING;
    x0 + (x1 - x0) * (x / SHOWN) as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (_, _, y) = STRING;
    let crest = run.log.last().map_or(1., |p| p[1]);
    algebra::places(
        run,
        &[
            F.at([STRING.0 + 0.02, y + 0.2]),
            SHIFT.at([stage_x(crest) + 0.08, y - 0.18]),
            LAMBDA.at([stage_x(crest + run.q(LAMBDA).value() / 2.), y + 0.22]),
            TURNS.at([stage_x(crest) + 0.15, y + 0.15]),
            A.at([stage_x(crest), y - 0.15]),
            Y.at([stage_x(crest) - 0.05, y - 0.08]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The string as the form has it, a gold flag on the crest being followed, its path so
    // far dotted; a rule of metres under it, one wavelength marked.
    let (_, _, y) = STRING;
    let pts: Vec<[f32; 2]> = (0..=SAMPLES)
        .map(|i| {
            let x = i as f64 * SHOWN / SAMPLES as f64;
            [stage_x(x), y - PER_CM * height(run, x) as f32]
        })
        .collect();
    kit::glow_path(stage, &pts, kit::pen::LINE, ink::COOL, 1.);
    if let (Some(first), Some(now)) = (run.log.first(), run.log.last()) {
        let top = y - PER_CM * run.q(A).value() as f32;
        stage.line(
            [stage_x(first[1]), top - 0.06],
            [stage_x(now[1]), top - 0.06],
            kit::pen::HAIR,
            ink::GOLD,
            0.7,
            0.,
        );
        kit::ball(stage, [stage_x(now[1]), top], 0.012, ink::GOLD, 0.6);
    }
    super::wavelength_rule(stage, stage_x, SHOWN, y + 0.25, run.q(LAMBDA));
    kit::note(stage, format!("{} s", crate::short(run.t())));
}

fn plot(run: &Run) -> Plot {
    // The followed crest's place against the time, and the law's line from where it began.
    let v = wave_speed(run.q(F), run.q(LAMBDA));
    let (t0, x0) = run.log.first().map_or((run.t(), 0.), |p| (p[0], p[1]));
    let (lo, hi) = (t0, t0 + SHOWN / v.value().max(0.1));
    Graph::<Second, Metre>::new(Axis::new("time", lo, hi), Axis::new("crest at", 0., SHOWN))
        // The kernel's number, in metres (SI by construction).
        .law(|t| Q::<Metre>::from_si(x0) + (v * (t - Q::from_si(t0))).to())
        .measured(
            "the crest",
            Trace::Line,
            run.log
                .iter()
                // The kernel's number is in SI by construction.
                .map(|[t, x]| (Q::from_si(*t), Q::from_si(*x))),
            ink::GOLD,
        )
        .done()
}

pub static WAVE_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(wave_motion_form, rows, draw, plot, places)
};

pub const WAVE_MOTION: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("wave-speed"),
    offer: Some(offered),
    params: WAVE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Follow another crest"),
    ..crate::phys::spine::lens_of("wave-motion", "4D", |_| {
        Box::new(Algebra::new(&WAVE_SPEC, WAVE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>, seconds: f64) -> Algebra {
        let mut a = Algebra::new(&WAVE_SPEC, WAVE_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        for _ in 0..(seconds * 60.) as usize {
            a.step(crate::dt!(1. / 60.));
        }
        a
    }

    #[test]
    fn a_crest_followed_along_the_string_goes_at_f_lambda() {
        for v in [[0.5, 1.2, 6.], [2., 0.3, 1.], [0.2, 2., 10.]] {
            let a = run(&v, None, 3.);
            let speed = followed(&a.run).map_or(0., Q::value);
            assert!((speed / (v[0] * v[1]) - 1.).abs() < 0.01, "{v:?}: {speed}");
            // The shape is the sine: at the crest it is A, a quarter wave on 0.
            let x = a.run.log.last().map_or(0., |p| p[1]);
            assert!((height(&a.run, x) - v[2]).abs() < 1e-3 * v[2]);
            assert!(height(&a.run, x + v[1] / 4.).abs() < 0.02 * v[2]);
        }
    }

    #[test]
    fn without_the_sine_there_are_no_crests() {
        // Switch 0: the sine.
        let flat = run(&[0.5, 1.2, 6.], Some(0), 3.);
        assert!(crests(&flat.run).is_empty());
        let row = flat
            .observables()
            .into_iter()
            .find(|o| o.name() == "a crest's speed");
        assert!(row.and_then(|r| r.off()).is_some_and(|f| f > 0.5));
    }
}
