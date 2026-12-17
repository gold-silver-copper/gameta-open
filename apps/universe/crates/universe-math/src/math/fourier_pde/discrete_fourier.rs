//! The discrete Fourier transform: N samples of a signal, each turned by the m-th root of
//! unity to its k-th power and added, X(m) = Σ x(k)·e^(−2πi·m·(k − 1)/N). A wave that fits the
//! samples a whole number of times lands in one m (and its mirror N − m); one that does not
//! spreads into its neighbours.

use super::against_where_seen;
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::algebra::summed;
use crate::math::fourier_pde::transform_of;
use crate::math::linear::act_on;
use crate::math::number::at_x;
use crate::math::pure;
use crate::math::trigonometry::{cosine, root_of_unity, sine, turned};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};
use std::f64::consts::TAU;

/// The samples.
pub const DFT_SAMPLES: usize = 32;
const N: f64 = DFT_SAMPLES as f64;

const TURNS_OF_THE_FIRST_WAVE: Slider<Pure> = Slider::new(
    0,
    Range::new("turns of the first wave", 0.5, 8., 3.).sym("r"),
);
const HEIGHT_OF_THE_SECOND_WAVE: Slider<Pure> = Slider::new(
    1,
    Range::new("height of the second wave", 0., 1., 0.6).sym("B"),
);
const TURNS_OF_THE_SECOND_WAVE: Slider<Pure> = Slider::new(
    2,
    Range::new("turns of the second wave", 1., 12., 7.).sym("s"),
);
const FREQUENCY_READ: Slider<Pure> = Slider::new(
    3,
    Range::new("frequency read", 0., 31., 7.).whole().sym("m₁"),
);

pub const DFT_PARAMS: &[Param] = &[
    TURNS_OF_THE_FIRST_WAVE.param,
    HEIGHT_OF_THE_SECOND_WAVE.param,
    TURNS_OF_THE_SECOND_WAVE.param,
    FREQUENCY_READ.param,
];

const X_M: Letter<Pure> = Letter::new("X(m)");
const M: Letter<Pure> = Letter::new("m");
const RE_X_M: Letter<Pure> = Letter::new("Re X(m)");
const IM_X_M: Letter<Pure> = Letter::new("Im X(m)");
const X_K: Letter<Pure> = Letter::new("x(k)");
const B_SIN_2_PI_S_K_MINUS_1_OVER_N: Letter<Pure> = Letter::new("B sin(2πs(k − 1)/N)");
const K: Letter<Pure> = Letter::new("k");
const R: Letter<Pure> = Letter::new("r");
const N_: Letter<Pure> = Letter::new("N");
const TWO_PI: Letter<Pure> = Letter::new("2π");

/// The samples x(k) = cos(2πr(k − 1)/N) + B·sin(2πs(k − 1)/N), k = 1..N (the cosine's and the
/// sine's own laws), and their transform as a field of the frequency m (coordinate 0).
pub fn dft_form() -> Form {
    let b = Build::<Pure>::new();
    let r = b.slider(TURNS_OF_THE_FIRST_WAVE, R);
    let big_b = b.slider(HEIGHT_OF_THE_SECOND_WAVE, Letter::new("B"));
    let s = b.slider(TURNS_OF_THE_SECOND_WAVE, Letter::new("s"));
    let _ = b.slider(FREQUENCY_READ, Letter::new("m₁"));
    let k1 = b.index() - b.number(1.);
    let n = b.constant_as(N, N_);
    let tau = b.constant_as(TAU, TWO_PI);
    let first = cosine(&b, tau * r * k1 / n);
    let second = b.named(
        big_b * sine(&b, tau * s * k1 / n),
        B_SIN_2_PI_S_K_MINUS_1_OVER_N,
    );
    b.term(second, "the second wave");
    let x = b.named(first + second, X_K);
    let m = b.named(b.axis::<Pure>(0), M);
    // Each sample turned by the m-th root of unity to its (k − 1)-th power the other way (the
    // roots of unity's own law), and the turned samples added (the sums' own law, one switch).
    let (turn_re, turn_im) = turned(&b, k1, -(tau * m) / n);
    b.name::<Pure>(turn_re, "cos(2πm(k − 1)/N)");
    let rt = b.name::<Pure>(x * turn_re, "x(k) cos");
    let it = b.name::<Pure>(x * turn_im, "x(k) sin");
    b.hush(rt);
    b.hush(it);
    let re = summed(&b, n, rt);
    let im = summed(&b, n, it);
    b.join(im, re);
    b.named(re, RE_X_M);
    b.named(im, IM_X_M);
    algebra::Complex::new(re, im).shown::<Pure, Pure>(&b, "X(m)");
    if let Some(z) = b.find::<Pure>("X(m)") {
        b.root(z);
    }
    b.finish()
}

/// X(m₁) by turning each sample by the m₁-th root of unity to its (k − 1)-th power the other way
/// (the roots of unity's own law), and adding.
fn by_roots(run: &Run) -> [f64; 2] {
    let m = read(run) as usize;
    samples(run)
        .iter()
        .enumerate()
        .fold([0.; 2], |acc, (k, x)| {
            let [c, sn] = root_of_unity((m * k) % DFT_SAMPLES, DFT_SAMPLES);
            [acc[0] + x * c, acc[1] - x * sn]
        })
}

/// Im X(m₁) as the matrix of the turnings' imaginary parts acting on the samples (the matrix's
/// own law).
fn by_matrix(run: &Run) -> f64 {
    let xs = samples(run);
    let x: [f64; DFT_SAMPLES] = std::array::from_fn(|k| xs.get(k).copied().unwrap_or(0.));
    let rows: [[f64; DFT_SAMPLES]; DFT_SAMPLES] =
        std::array::from_fn(|m| std::array::from_fn(|k| -(TAU * (m * k) as f64 / N).sin()));
    act_on(rows, x)
        .get(read(run) as usize)
        .copied()
        .unwrap_or(0.)
}

/// Im X(m₁) as the Fourier transform (its own law) of the waves over the samples' span, one
/// piece a sample.
fn by_transform(run: &Run) -> f64 {
    let (r, b, s) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let wave = |t: f64| (TAU * r * t / N).cos() + b * (TAU * s * t / N).sin();
    transform_of(wave, -0.5, N - 0.5, TAU * read(run) / N, DFT_SAMPLES)[1]
}

/// Σ k=0..N−1 e^(iβk) by the geometric sum's closed form, as [re, im].
fn turning_sum(beta: f64) -> [f64; 2] {
    let (c, s) = (beta.cos(), beta.sin());
    let (cn, sn) = ((beta * N).cos(), (beta * N).sin());
    let (dr, di) = (1. - c, -s);
    let d = dr * dr + di * di;
    if d < 1e-20 {
        return [N, 0.];
    }
    let (nr, ni) = (1. - cn, -sn);
    [(nr * dr + ni * di) / d, (ni * dr - nr * di) / d]
}

static LAW: crate::law::Law = crate::law::Law::new("discrete-fourier");

/// The discrete Fourier transform, as a law called: X(m) = Σⱼ xⱼ·e^(−2πi·m·j/N) of the N
/// `samples` (j from 0), as [re, im]: each sample turned back by the roots of unity's own law,
/// the turned samples added by the sums'.
pub fn dft_of(samples: &[f64], m: usize) -> [f64; 2] {
    use crate::math::algebra::sum_of;
    use crate::math::trigonometry::root_of_unity;
    let n = samples.len().max(1);
    let turned: Vec<[f64; 2]> = samples
        .iter()
        .enumerate()
        .map(|(j, x)| {
            let [c, s] = root_of_unity((m * j) % n, n);
            [x * c, -x * s]
        })
        .collect();
    LAW.gives([
        sum_of(turned.iter().map(|t| t[0])),
        sum_of(turned.iter().map(|t| t[1])),
    ])
}

/// The law: X(m), each wave written as two turnings, each turning's sum the geometric sum's.
pub fn dft_law(r: f64, b: f64, s: f64, m: f64) -> [f64; 2] {
    let w = |turns: f64| TAU * (turns - m) / N;
    let v = |turns: f64| -TAU * (turns + m) / N;
    // cos θ = (e^(iθ) + e^(−iθ))/2; sin θ = (e^(iθ) − e^(−iθ))/(2i).
    let [a, ai] = turning_sum(w(r));
    let [c, ci] = turning_sum(v(r));
    let [p, pi] = turning_sum(w(s));
    let [q, qi] = turning_sum(v(s));
    let cos_part = [(a + c) / 2., (ai + ci) / 2.];
    // (u − v)/(2i) = (Im(u − v) − i·Re(u − v))/2.
    let sin_part = [(pi - qi) / 2., -(p - q) / 2.];
    [cos_part[0] + b * sin_part[0], cos_part[1] + b * sin_part[1]]
}

fn read(run: &Run) -> f64 {
    run.get_param(3).round().clamp(0., N - 1.)
}

/// The samples, by the form's terms.
fn samples(run: &Run) -> Vec<f64> {
    run.form
        .named("x(k)")
        .map_or_else(Vec::new, |i| run.terms_of(i, 0, DFT_SAMPLES))
}

fn dft_after(run: &mut Run) {
    run.here = [read(run), 0., 0.];
}

fn dft_rows(run: &Run) -> Vec<Observable> {
    let (r, b, s) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let m = read(run);
    let [re, im] = dft_law(r, b, s, m);
    let energy: f64 = samples(run).iter().map(|x| x * x).sum();
    let spread: f64 = (0..DFT_SAMPLES)
        .map(|k| at_x(run, "X(m)", k as f64).powi(2))
        .sum::<f64>()
        / N;
    let [rre, rim] = by_roots(run);
    vec![
        against_where_seen(
            "Re X(m₁), by the roots of unity",
            rre,
            at_x(run, "Re X(m)", m),
        ),
        Row::new("Im X(m₁), by the roots of unity", pure(rim))
            .against(pure(at_x(run, "Im X(m)", m)))
            .row(),
        Row::new("Im X(m₁), the matrix acting", pure(by_matrix(run)))
            .against(pure(im))
            .row(),
        Row::new(
            "Im X(m₁), the transform over the span",
            pure(by_transform(run)),
        )
        .against(pure(im))
        .row(),
        Row::new(
            "Re X at the first wave's turns",
            pure(at_x(run, "Re X(m)", r.round())),
        )
        .against(pure(dft_law(r, b, s, r.round())[0]))
        .row(),
        against_where_seen("Re X(m₁)", at_x(run, "Re X(m)", m), re),
        Row::new("Im X(m₁)", pure(at_x(run, "Im X(m)", m)))
            .against(pure(im))
            .row(),
        Row::new("Σ|X(m)|²/N", pure(spread))
            .against(pure(energy))
            .row(),
    ]
}

/// The samples at the top, the sizes |X(m)| below, the sum at m₁ head to tail at the right.
const SAMPLE: (f32, f32, f32) = (0.1, 1.0, 0.24);
const SPECTRUM: (f32, f32, f32) = (0.1, 1.0, 0.84);
const PLANE: [f32; 2] = [1.32, 0.52];

fn on_samples(k: f64, x: f64) -> [f32; 2] {
    let (x0, x1, base) = SAMPLE;
    [x0 + (x1 - x0) * (k / N) as f32, base - 0.08 * x as f32]
}

fn on_spectrum(m: f64, v: f64, top: f64) -> [f32; 2] {
    let (x0, x1, base) = SPECTRUM;
    [
        x0 + (x1 - x0) * ((m + 0.5) / N) as f32,
        base - 0.38 * (v / top.max(1e-9)) as f32,
    ]
}

fn sizes(run: &Run) -> Vec<f64> {
    (0..DFT_SAMPLES)
        .map(|m| at_x(run, "X(m)", m as f64))
        .collect()
}

fn dft_draw(run: &Run, stage: &mut Stage) {
    let (r, b) = (run.get_param(0), run.get_param(1));
    let m1 = read(run);
    // The samples as stems, the turning at m₁ (its real part) over them.
    let (x0, x1, base) = SAMPLE;
    stage.line([x0, base], [x1, base], kit::pen::HAIR, ink::MUTED, 0.9, 0.);
    let turning: Vec<[f32; 2]> = crate::curve(0., N, 240, |k| (TAU * m1 * k / N).cos())
        .iter()
        .map(|p| on_samples(p[0], p[1]))
        .collect();
    stage.path(&turning, 0.0012, ink::GOLD, 0.6, 0.);
    for (k, x) in samples(run).iter().enumerate() {
        let k = k as f64;
        stage.line(
            on_samples(k, 0.),
            on_samples(k, *x),
            kit::pen::FINE,
            ink::VIOLET,
            0.9,
            0.,
        );
        stage.disc(on_samples(k, *x), 0.006, ink::VIOLET, 1., 0.3);
    }
    // |X(m)| for every m, m₁ in gold.
    let all = sizes(run);
    let top = (N / 2.) * (1. + b).max(1.);
    let (sx0, sx1, sbase) = SPECTRUM;
    stage.line(
        [sx0, sbase],
        [sx1, sbase],
        kit::pen::HAIR,
        ink::MUTED,
        0.9,
        0.,
    );
    let width = (sx1 - sx0) / N as f32 * 0.35;
    for (m, v) in all.iter().enumerate() {
        let p = on_spectrum(m as f64, *v, top);
        let here = (m as f64 - m1).abs() < 0.5;
        stage.rect(
            [p[0] - width, p[1]],
            [p[0] + width, sbase],
            0.,
            if here { ink::GOLD } else { ink::VIOLET },
            0.9,
            if here { 0.4 } else { 0.1 },
        );
    }
    for m in [0., N / 2.] {
        stage.tag(
            [on_spectrum(m, 0., top)[0], sbase + 0.04],
            format!("{}", m as usize),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    let at_r = on_spectrum(r, 0., top);
    stage.tag([at_r[0], sbase + 0.08], "r", ink::INK, Anchor::Middle);
    // X(m₁): each sample turned, laid head to tail in the complex plane.
    let re_terms = run
        .form
        .named("x(k) cos")
        .map_or_else(Vec::new, |i| run.terms_of(i, 0, DFT_SAMPLES));
    let im_terms = run
        .form
        .named("x(k) sin")
        .map_or_else(Vec::new, |i| run.terms_of(i, 0, DFT_SAMPLES));
    let scale = 0.26 / top as f32;
    let c = PLANE;
    kit::crosshair(stage, c, 0.28);
    let mut at = c;
    for (a, b) in re_terms.iter().zip(&im_terms) {
        let next = [at[0] + scale * *a as f32, at[1] - scale * *b as f32];
        stage.arrow(at, next, kit::pen::HAIR, ink::VIOLET, 0.8, 0.);
        at = next;
    }
    stage.arrow(c, at, kit::pen::LINE, ink::GOLD, 0.95, 0.4);
    stage.tag(
        [c[0], c[1] + 0.34],
        format!(
            "X({}) {} {} i",
            m1 as usize,
            short(at_x(run, "Re X(m)", m1)),
            short(at_x(run, "Im X(m)", m1))
        ),
        ink::INK,
        Anchor::Middle,
    );
}

fn dft_plot(run: &Run) -> Plot {
    let (r, b, s) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let all = sizes(run);
    Plot {
        x: Axis::new("frequency m", 0., N - 1.),
        y: Axis::new("|X(m)|", 0., (N / 2.) * (1. + b).max(1.)),
        series: vec![
            Series::measured(
                "the sums",
                Trace::Dots,
                all.iter()
                    .enumerate()
                    .map(|(m, v)| [m as f64, *v])
                    .collect(),
                ink::VIOLET,
            ),
            Series::law("the geometric sums", 0., N - 1., 248, |m| {
                let [a, c] = dft_law(r, b, s, m);
                a.hypot(c)
            }),
        ],
    }
}

fn dft_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (r, b) = (run.get_param(0), run.get_param(1));
    let m1 = read(run);
    let top = (N / 2.) * (1. + b).max(1.);
    let x = samples(run);
    let k = N * 0.4;
    let xk = x.get(k as usize).copied().unwrap_or(0.);
    let c = PLANE;
    algebra::places(
        run,
        &[
            X_M.at(on_spectrum(m1, at_x(run, "X(m)", m1), top)),
            M.at(on_spectrum(m1, 0., top)),
            RE_X_M.at([c[0] + 0.15, c[1]]),
            IM_X_M.at([c[0], c[1] - 0.15]),
            X_K.at(on_samples(k, xk)),
            B_SIN_2_PI_S_K_MINUS_1_OVER_N.at(on_samples(N * 0.7, 0.)),
            K.at(on_samples(N * 0.2, 0.)),
            R.at(on_spectrum(r, 0., top)),
            N_.at(on_samples(N, 0.)),
            TWO_PI.at(on_samples(N * 0.9, 0.)),
        ],
    )
}

pub static DFT_SPEC: Spec = Spec {
    after: Some(dft_after),
    ..Spec::new(dft_form, dft_rows, dft_draw, dft_plot, dft_places)
};

pub const DISCRETE_FOURIER: Lens = Lens {
    params: DFT_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("discrete-fourier", |_| {
        Box::new(Algebra::new(&DFT_SPEC, DFT_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// A cosine that fits the samples once lands half its N in X(1) and X(N − 1), none in X(2).
    #[test]
    fn the_law_finds_a_whole_wave_in_its_bin() {
        let n = 16;
        let xs: Vec<f64> = (0..n)
            .map(|j| (std::f64::consts::TAU * j as f64 / n as f64).cos())
            .collect();
        for (m, want) in [(1, 8.), (15, 8.), (2, 0.)] {
            let [re, im] = dft_of(&xs, m);
            assert!(
                (re - want).abs() < 1e-9 && im.abs() < 1e-9,
                "X({m}) = {re} + {im}i"
            );
        }
    }

    fn at(values: &[f64]) -> Algebra {
        let mut m = Algebra::new(&DFT_SPEC, DFT_PARAMS);
        m.set(values);
        m.step(crate::dt!(0.05));
        m
    }

    /// The frequency read is a bin, a whole number: set to 6.6 the rows read X(7) (at the
    /// defaults Im X(7) = −32·0.6/2 = −9.6), so the slider must show 7, not 6.6, which no row
    /// reads (X at 6.6 is not a bin of the transform).
    #[test]
    fn the_frequency_the_slider_shows_is_the_bin_the_rows_read() {
        let m = at(&[3., 0.6, 7., 6.6]);
        let shown = FREQUENCY_READ.param.clamp(6.6);
        assert_eq!(read(&m.run), 7.);
        assert_eq!(shown, read(&m.run));
    }

    #[test]
    fn the_sums_are_the_geometric_sums_and_a_whole_wave_lands_in_one_frequency() {
        for &(r, b, s) in &[(3., 0.6, 7.), (2.5, 1., 5.3), (0.5, 0., 1.)] {
            let m = at(&[r, b, s, 3.]);
            for k in 0..DFT_SAMPLES {
                let mf = k as f64;
                let [re, im] = dft_law(r, b, s, mf);
                let (gr, gi) = (at_x(&m.run, "Re X(m)", mf), at_x(&m.run, "Im X(m)", mf));
                assert!((gr - re).abs() < 1e-9 && (gi - im).abs() < 1e-9, "{r} {mf}");
            }
            // Parseval: the samples' energy is the sizes' over N.
            let energy: f64 = samples(&m.run).iter().map(|x| x * x).sum();
            let spread: f64 = sizes(&m.run).iter().map(|v| v * v).sum::<f64>() / N;
            assert!((energy - spread).abs() < 1e-9);
        }
        // Whole turns: the cosine in r and N − r with N/2 each, the sine in s and N − s with
        // ∓iBN/2, nothing anywhere else.
        let m = at(&[3., 0.6, 7., 0.]);
        for k in 0..DFT_SAMPLES {
            let (gr, gi) = (
                at_x(&m.run, "Re X(m)", k as f64),
                at_x(&m.run, "Im X(m)", k as f64),
            );
            let (wr, wi) = match k {
                3 | 29 => (N / 2., 0.),
                7 => (0., -0.6 * N / 2.),
                25 => (0., 0.6 * N / 2.),
                _ => (0., 0.),
            };
            assert!(
                (gr - wr).abs() < 1e-9 && (gi - wi).abs() < 1e-9,
                "{k}: {gr} {gi}"
            );
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_transform() {
        crate::math::vector_calculus::every_part_moves_a_row(
            &DISCRETE_FOURIER,
            &DFT_SPEC,
            DFT_PARAMS,
        );
    }
}
