//! A wave as a sum of sines, made of its formulas: the sines of a whole number of turns a
//! wavelength, the odd ones only, each as high as 4/π over its number,
//! y = A·(4/π)·Σ sin(2π·n·(x/λ − f·t))/n, n = 1, 3, 5, …; the more are added, the nearer the
//! sum comes to a square wave. Each sine's height is found again from the sum by the
//! discrete Fourier transform of the shape over one wavelength.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::fourier_pde::{dft_of, square_wave};
use crate::math::trigonometry::sine;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink};
use std::f64::consts::{PI, TAU};

/// The sliders, each in its unit.
const SINES: Slider<count::Terms> = Slider::new(0, Range::new("sines added", 1., 12., 3.).whole());
const WAVELENGTH: Slider<Metre> = Slider::new(1, Range::new("wavelength", 0.8, 3., 2.));
const HEIGHT: Slider<Centimetre> = Slider::new(2, Range::new("height", 2., 8., 5.));

pub const SPECTRUM_PARAMS: &[Param] = &[SINES.param, WAVELENGTH.param, HEIGHT.param];

/// The most sines the form holds; the string's length shown, m; the frequency, Hz; the
/// samples a wavelength the sum is taken apart from.
const MOST: usize = 12;
const SHOWN: f64 = 4.;
const FREQ: f64 = 0.1;
const SAMPLES: usize = 240;

/// The letters of the form, each with the unit it is read in.
const N: Letter<count::Terms> = Letter::new("N");
const LAMBDA: Letter<Metre> = Letter::new("λ");
const A: Letter<Centimetre> = Letter::new("A");
const F: Letter<Hertz> = Letter::new("f");
const U: Letter<Pure> = Letter::new("x/λ − f·t");
const SHARE: Letter<Pure> = Letter::new("4/π");
const Y1: Letter<Centimetre> = Letter::new("y₁");
const Y: Letter<Centimetre> = Letter::new("y");

/// The height of the `n`-th sine of a square wave of height `a`: 4a/(πn) for odd n, none
/// for even.
pub fn square_share(n: usize, a: Q<Centimetre>) -> Q<Centimetre> {
    if n % 2 == 1 {
        a * (4. / (PI * n as f64))
    } else {
        Q::new(0.)
    }
}

/// y = A·Σ_{k=1}^{N} 4/(π·(2k − 1))·sin(2π(2k − 1)u), u = x/λ − f·t, the square wave's first N
/// sines (Fourier's own); and the first alone, y₁ = A·(4/π)·sin 2πu (the sine's own).
pub fn spectrum_form() -> Form {
    let b = Build::<Second>::new();
    let count = b.slider(SINES, N);
    let lambda = b.slider(WAVELENGTH, LAMBDA);
    let a = b.slider(HEIGHT, A);
    let f = b.constant_as(FREQ, F);
    let x = b.axis::<Metre>(0);
    let u = b.named(x / lambda - b.mul(f, b.t()), U);
    let phase = b.mul(b.number(TAU), u);
    let share = b.constant_as(4. / PI, SHARE);
    b.named(b.mul(a, b.mul(share, sine(&b, phase))), Y1);
    let y = b.named(b.mul(a, square_wave(&b, count, phase)), Y);
    b.root(y);
    b.finish()
}

/// The sum's height at `x` m now, cm.
fn height(run: &Run, x: f64) -> f64 {
    run.value_at(run.form.root, [x, 0., 0.])
}

/// The height of each sine, n = 1 to `count`, found in the sum: 2/N·|X(n)|, X the discrete
/// Fourier transform's own of the shape over one wavelength now.
fn taken_apart(run: &Run, count: usize) -> Vec<f64> {
    let lambda = run.q(LAMBDA).value();
    let ys: Vec<f64> = (0..SAMPLES)
        .map(|j| height(run, j as f64 * lambda / SAMPLES as f64))
        .collect();
    (1..=count)
        .map(|n| {
            let [re, im] = dft_of(&ys, n);
            2. / SAMPLES as f64 * re.hypot(im)
        })
        .collect()
}

/// Where the sum is in the middle of a flat: a quarter turn of the first sine, now.
fn flat_middle(run: &Run) -> f64 {
    let lambda = run.q(LAMBDA).value();
    (0.25 + FREQ * run.t()).rem_euclid(1.) * lambda
}

/// The sines the slider has added, as a count.
fn added(run: &Run) -> usize {
    run.q(N).value().round().clamp(1., MOST as f64) as usize
}

/// The cards are read in a flat's middle.
fn after(run: &mut Run) {
    run.here = [flat_middle(run), 0., 0.];
}

fn rows(run: &Run) -> Vec<Observable> {
    let a = run.q(A);
    let found = taken_apart(run, 3);
    // The form's heights are in centimetres (1e-2 m).
    let at = |n: usize| Q::<Centimetre>::from_si(found.get(n - 1).copied().unwrap_or(0.) * 1e-2);
    // The sum in a flat's middle: each sine is there at its crest or its trough in turn.
    let flat: f64 = (1..=added(run))
        .map(|k| if k % 2 == 1 { 1. } else { -1. } / (2 * k - 1) as f64)
        .sum();
    // The third sine is held to its share once it is added (alone, the first has no third).
    let third = Row::new("third sine, found in the sum", at(3));
    vec![
        Row::new("first sine, found in the sum", at(1))
            .against(square_share(1, a))
            .row(),
        if added(run) > 1 {
            third.against(square_share(3, a)).row()
        } else {
            third.row()
        },
        // The first sine alone in a flat's middle, at its crest or trough: its whole height.
        // The cards' place moves to the flat's middle as the run steps: started or set and not
        // stepped since, it is not there yet.
        {
            let first = Row::new("the first sine in a flat's middle", run.q(Y1))
                .against(square_share(1, a))
                .row();
            if run.t() > 0. { first } else { first.waiting() }
        },
        Row::new(
            "the sum in a flat's middle",
            // The kernel's number is in SI by construction.
            Q::<Centimetre>::from_si(height(run, flat_middle(run)) * 1e-2),
        )
        .against(a * (4. / PI * flat))
        .row(),
    ]
}

/// The string on the stage: its ends and its middle height; stage units a metre along and
/// a centimetre up.
const STRING: (f32, f32, f32) = (0.12, 1.48, 0.42);
const PER_CM: f32 = 0.022;

fn stage_x(x: f64) -> f32 {
    let (x0, x1, _) = STRING;
    x0 + (x1 - x0) * (x / SHOWN) as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (_, _, y) = STRING;
    let lambda = run.q(LAMBDA).value();
    let mid = flat_middle(run);
    algebra::places(
        run,
        &[
            N.at([STRING.0 + 0.05, y - 0.3]),
            LAMBDA.at([stage_x(lambda / 2.), y + 0.3]),
            A.at([stage_x(mid), y - 0.22]),
            F.at([STRING.0 + 0.05, y + 0.3]),
            U.at([stage_x(mid + lambda / 4.), y + 0.15]),
            SHARE.at([stage_x(mid) + 0.1, y - 0.3]),
            Y1.at([stage_x(mid + lambda) - 0.05, y - 0.15]),
            Y.at([stage_x(mid + lambda), y - 0.22]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The first sine thin and violet, the sum of all those added thick and blue over it; the
    // square they come nearer to as a faint step line; a rule of metres, one wavelength
    // marked.
    let (_, _, y) = STRING;
    let a = run.q(A).value();
    let lambda = run.q(LAMBDA).value();
    let points = |of: &dyn Fn(f64) -> f64| -> Vec<[f32; 2]> {
        (0..=4 * SAMPLES)
            .map(|i| {
                let x = i as f64 * SHOWN / (4 * SAMPLES) as f64;
                [stage_x(x), y - PER_CM * of(x) as f32]
            })
            .collect()
    };
    let shift = FREQ * run.t();
    let square = points(&|x| {
        if (x / lambda - shift).rem_euclid(1.) < 0.5 {
            a
        } else {
            -a
        }
    });
    stage.path(&square, kit::pen::HAIR, ink::DIM, 0.6, 0.);
    let first = run.form.named(Y1.name);
    if let Some(i) = first {
        let pts = points(&|x| run.value_at(i, [x, 0., 0.]));
        stage.path(&pts, kit::pen::FINE, ink::VIOLET, 0.8, 0.);
    }
    let sum = points(&|x| height(run, x));
    kit::glow_path(stage, &sum, kit::pen::LINE, ink::COOL, 1.);
    super::wavelength_rule(stage, stage_x, SHOWN, y + 0.3, run.q(LAMBDA));
    kit::note(
        stage,
        format!("{} sines: 1, 3 … {}", added(run), 2 * added(run) - 1),
    );
}

fn plot(run: &Run) -> Plot {
    // The heights of the sines found in the sum, n = 1 to 2N + 1, and each square-wave
    // share added.
    let a = run.q(A);
    let top = 2 * added(run) + 1;
    let found = taken_apart(run, top);
    let mut plot = Graph::<Pure, Centimetre>::new(
        Axis::new("which sine, n", 0., top as f64 + 1.),
        Axis::new("its height", 0., 1.4 * square_share(1, a).value()),
    )
    .measured(
        "found in the sum",
        Trace::Bars,
        found
            .iter()
            .enumerate()
            // The kernel's number is in SI by construction.
            .map(|(i, h)| (Q::from_si((i + 1) as f64), Q::from_si(*h * 1e-2))),
        ink::COOL,
    )
    .done();
    plot.series.push(Series::theory(
        "4A/(πn), the sines added",
        Trace::Dots,
        (1..=added(run))
            .map(|k| {
                let n = 2 * k - 1;
                [n as f64, square_share(n, a).value()]
            })
            .collect(),
    ));
    plot
}

pub static SPECTRUM_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(spectrum_form, rows, draw, plot, places)
};

pub const WAVE_SPECTRUM: crate::Lens = crate::Lens {
    scale: Some(0),
    params: SPECTRUM_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("wave-spectrum", "4D", |_| {
        Box::new(Algebra::new(&SPECTRUM_SPEC, SPECTRUM_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&SPECTRUM_SPEC, SPECTRUM_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        for _ in 0..(3 * 60) {
            a.step(crate::dt!(1. / 60.));
        }
        a
    }

    fn row(a: &Algebra, name: &str) -> Option<f64> {
        a.observables()
            .into_iter()
            .find(|o| o.name() == name)
            .and_then(|o| o.off())
    }

    #[test]
    fn each_sine_is_found_in_the_sum_at_four_over_pi_n() {
        for v in [[1., 2., 5.], [3., 1.2, 8.], [12., 3., 2.]] {
            let a = run(&v, None);
            let found = taken_apart(&a.run, 6);
            // Closed forms: 4A/(πn) for the odd sines added, nothing for the even ones.
            for (i, h) in found.iter().enumerate() {
                let n = i + 1;
                let want = if n % 2 == 1 && n < 2 * v[0] as usize {
                    4. * v[2] / (PI * n as f64)
                } else {
                    0.
                };
                assert!((h - want).abs() < 1e-3 * v[2], "{v:?} n={n}: {h} {want}");
            }
            // Leibniz: the flat's middle is 4A/π·(1 − 1/3 + 1/5 − …), to A as N grows.
            let mid = height(&a.run, flat_middle(&a.run));
            let want = 4. * v[2] / PI
                * (0..v[0] as usize)
                    .map(|k| (-1f64).powi(k as i32) / (2 * k + 1) as f64)
                    .sum::<f64>();
            assert!((mid - want).abs() < 1e-6 * v[2], "{v:?}: {mid} {want}");
            assert!(row(&a, "the sum in a flat's middle").is_some_and(|f| f < 1e-6));
        }
        // Twelve sines are within 3 % of the square's height.
        let a = run(&[12., 2., 5.], None);
        assert!((height(&a.run, flat_middle(&a.run)) / 5. - 1.).abs() < 0.03);
    }

    #[test]
    fn without_the_first_sine_or_the_series_a_row_breaks() {
        let v = [3., 2., 5.];
        assert!(row(&run(&v, None), "first sine, found in the sum").is_some_and(|f| f < 1e-3));
        // Marks in order: the first sine (the sine's own), then the square's Fourier series.
        assert!(
            row(&run(&v, Some(0)), "the first sine in a flat's middle").is_some_and(|f| f > 0.5)
        );
        assert!(row(&run(&v, Some(1)), "first sine, found in the sum").is_some_and(|f| f > 0.5));
    }
}
