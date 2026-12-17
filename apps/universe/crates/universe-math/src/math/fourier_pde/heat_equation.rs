//! A rod of many small pieces, each warmed or cooled by how far it is from its neighbours'
//! middle: the heat equation as one piece's formulas and its coupling, run as a lattice of
//! every piece between two ends held at 0. It starts as a Fourier sum of a hot band, and each
//! of the sum's sines dies away by itself, the faster the finer it is.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::algebra::summed;
use crate::math::differential::solved_first_order;
use crate::math::fourier_pde::sine_coefficient;
use crate::math::pure;
use crate::math::trigonometry::{cosine, sine};
use crate::math::vector_calculus::laplacian_on;
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};
use std::f64::consts::PI;

/// The rod's pieces, its length 1; the lattice runs those between the two held ends.
pub const HEAT_PIECES: usize = 50;
const MOVING: usize = HEAT_PIECES - 1;
/// The sines the hot band at the start is summed from.
pub const HEAT_MODES: f64 = 24.;

const HOW_FAST_HEAT_SPREADS: Slider<Pure> = Slider::new(
    0,
    Range::new("how fast heat spreads", 0.002, 0.02, 0.006)
        .log()
        .sym("D"),
);
const WIDTH_OF_THE_HOT_BAND: Slider<Pure> = Slider::new(
    1,
    Range::new("width of the hot band", 0.1, 0.6, 0.3).sym("w"),
);
const WHERE_THE_BAND_IS: Slider<Pure> =
    Slider::new(2, Range::new("where the band is", 0.2, 0.6, 0.4).sym("x₀"));

pub const HEAT_PARAMS: &[Param] = &[
    HOW_FAST_HEAT_SPREADS.param,
    WIDTH_OF_THE_HOT_BAND.param,
    WHERE_THE_BAND_IS.param,
];

const U: Letter<Pure> = Letter::new("u");
const DU_OVER_DT: Letter<Pure> = Letter::new("du/dt");
const U_J_MINUS_1: Letter<Pure> = Letter::new("u(j − 1)");
const U_J_PLUS_1: Letter<Pure> = Letter::new("u(j + 1)");
const U0: Letter<Pure> = Letter::new("u₀");
const B_M: Letter<Pure> = Letter::new("b(m)");
const X0: Letter<Pure> = Letter::new("x₀");
const W: Letter<Pure> = Letter::new("w");
const X: Letter<Pure> = Letter::new("x");
const J: Letter<Pure> = Letter::new("j");
const D: Letter<Pure> = Letter::new("D");
const DELTA_X: Letter<Pure> = Letter::new("Δx");

/// One piece of the rod and its coupling, run as a lattice of every piece between the ends:
/// its temperature u = ∫ D·δ²u/Δx² dt, δ²u = u(j − 1) + u(j + 1) − 2·u read from its two
/// neighbours (0 past the held ends; the Laplacian's own law), from u₀ = Σ m=1..M bₘ sin(mπx)
/// (the sum's own law; the sines and cosines theirs), the Fourier sum of a band of height 1 from
/// a = x₀ − w/2 to b = x₀ + w/2 (as far as it lies on the rod), bₘ = 2(cos mπa − cos mπb)/(mπ).
pub fn heat_form() -> Form {
    let bb = Build::<Pure>::new();
    let d = bb.slider(HOW_FAST_HEAT_SPREADS, D);
    let w = bb.slider(WIDTH_OF_THE_HOT_BAND, W);
    let x0 = bb.slider(WHERE_THE_BAND_IS, X0);
    bb.lattice(MOVING);
    let j = bb.site();
    let dx = bb.constant_as(1. / HEAT_PIECES as f64, DELTA_X);
    let x = bb.named(j * dx, X);
    let hw = bb.number(0.5) * w;
    // The band as far as it lies on the rod: a = max(x₀ − w/2, 0), b = min(x₀ + w/2, 1).
    let (zero, one) = (bb.zero::<One>(), bb.number(1.));
    let from = x0 - hw;
    let a = from * bb.less(zero, from);
    let to = x0 + hw;
    let b = to - (to - one) * bb.less(one, to);
    let modes = bb.constant::<Pure>(HEAT_MODES, "M");
    let m = bb.name::<Pure>(bb.index(), "m");
    let pi = bb.constant::<Pure>(PI, "π");
    let mpi = m * pi;
    let cos_a = cosine(&bb, mpi * a);
    let cos_b = cosine(&bb, mpi * b);
    bb.join(cos_b, cos_a);
    bb.hush(cos_b);
    let bm = bb.named(bb.number(2.) * (cos_a - cos_b) / mpi, B_M);
    let wave = sine(&bb, mpi * x);
    let u0 = bb.named(summed(&bb, modes, bm * wave), U0);
    let u = bb.named(bb.integral::<Pure>(Some(u0)), U);
    let left = bb.neighbour(u, -1, "u(j − 1)");
    let right = bb.neighbour(u, 1, "u(j + 1)");
    let rate = bb.named(d * laplacian_on(&bb, u, &[left, right], dx), DU_OVER_DT);
    bb.feed(u, rate);
    bb.root(u);
    bb.finish()
}

/// The band's sine coefficients bₘ = 2(cos mπa − cos mπb)/(mπ), m = 1..M, the band from
/// a to b as far as it lies on the rod.
pub fn band_sines(w: f64, x0: f64) -> Vec<f64> {
    let (a, b) = ((x0 - w / 2.).max(0.), (x0 + w / 2.).min(1.));
    (1..=HEAT_MODES as usize)
        .map(|m| {
            let k = m as f64 * PI;
            2. * ((k * a).cos() - (k * b).cos()) / k
        })
        .collect()
}

/// The law: u(x, t) = Σ bₘ e^(−D(mπ)²t) sin(mπx).
pub fn heat_law(d: f64, w: f64, x0: f64, t: f64, x: f64) -> f64 {
    band_sines(w, x0)
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let k = (i + 1) as f64 * PI;
            b * (-d * k * k * t).exp() * (k * x).sin()
        })
        .sum()
}

static LAW: crate::law::Law = crate::law::Law::new("heat-equation");

/// A rod run for a law called ([`band_heat`], [`cooled`]): its start and settings, what was
/// asked wrong as it ran, the run and its whole steps taken.
type Rod = (Vec<u64>, crate::law::Asked, Run, u64);

thread_local! {
    /// The last rod run, stepped on while the same rod is asked of a later time.
    static KEPT_ROD: std::cell::RefCell<Option<Rod>> = const { std::cell::RefCell::new(None) };
}

/// The heat equation's own law, as a law called: the rod this lens runs (its lattice of
/// pieces, [`heat_form`]) held at 0 at its ends, started as a band of height 1 and width `w`
/// round `x0`, spreading at `d`, stepped to `t`: every piece's temperature by place, the held
/// ends included (see [`rod_at`]).
pub fn band_heat(d: f64, w: f64, x0: f64, t: f64) -> Vec<[f64; 2]> {
    let h = rod_step(d);
    let key = vec![0, d.to_bits(), w.to_bits(), x0.to_bits()];
    rod_at(key, || Run::new(heat_form(), &[d, w, x0], h), h, t)
        .into_iter()
        .map(|[x, u]| [x, LAW.gives(u)])
        .collect()
}

/// The rod's step at `d`: half the longest its pieces bear, Δx²/(2D).
fn rod_step(d: f64) -> crate::Step {
    let dx = 1. / HEAT_PIECES as f64;
    crate::Step::new(0.5 * dx * dx / d.max(1e-6)).unwrap_or(crate::Step::ONE)
}

/// The rod `make` makes, stepped to `t` in whole steps `h` of its own (the same steps whenever
/// it is asked, so the answer at `t` does not hang on what was asked before), kept while a later
/// time of the same rod (`key`) is asked under the same wrong answers, and the last part of a
/// step taken on a copy: every piece's temperature by place, the held ends included.
fn rod_at(key: Vec<u64>, make: impl FnOnce() -> Run, h: crate::Step, t: f64) -> Vec<[f64; 2]> {
    let asked = crate::law::asked();
    let whole = (t.max(0.) / h.s()).floor() as u64;
    KEPT_ROD.with(|rod| {
        let mut rod = rod.borrow_mut();
        let kept = matches!(&*rod, Some((k, a, _, n)) if *k == key && *a == asked && *n <= whole);
        if !kept {
            *rod = Some((key, asked, make(), 0));
        }
        let Some((_, _, run, n)) = rod.as_mut() else {
            return Vec::new();
        };
        while *n < whole {
            run.step(h.dt());
            *n += 1;
        }
        let rest = t - whole as f64 * h.s();
        let mut last = run.clone();
        if rest > 0. {
            last.step(crate::Dt::new(rest).unwrap_or_default());
        }
        temperatures(&last)
    })
}

/// The rod this lens runs ([`heat_form`]'s pieces, held ends and steps) started not as a band
/// but as the sines `bs` (the first, second, ... of a start, by Fourier's own law).
fn shaped_form(bs: &[f64]) -> Form {
    let bb = Build::<Pure>::new();
    let d = bb.slider(HOW_FAST_HEAT_SPREADS, D);
    bb.lattice(MOVING);
    let j = bb.site();
    let dx = bb.constant_as(1. / HEAT_PIECES as f64, DELTA_X);
    let x = bb.named(j * dx, X);
    let u0 = bs.iter().enumerate().fold(bb.zero::<One>(), |sum, (i, b)| {
        let k = bb.number((i + 1) as f64 * PI);
        sum + bb.number(*b) * sine(&bb, k * x)
    });
    let u = bb.named(bb.integral::<Pure>(Some(u0)), U);
    let left = bb.neighbour(u, -1, "u(j − 1)");
    let right = bb.neighbour(u, 1, "u(j + 1)");
    let rate = bb.named(d * laplacian_on(&bb, u, &[left, right], dx), DU_OVER_DT);
    bb.feed(u, rate);
    bb.root(u);
    bb.finish()
}

/// The heat equation's own law for any start, as a law called: the rod this lens runs (see
/// [`rod_at`]), of length 1 held at 0 at its ends, started as `shape`'s first `modes` sines
/// (Fourier's own law), spreading at `d`, its temperature at `x` and `t` (between pieces,
/// joined straight).
pub fn cooled(shape: impl Fn(f64) -> f64, d: f64, t: f64, x: f64, modes: u32) -> f64 {
    let bs: Vec<f64> = (1..=modes).map(|m| sine_coefficient(&shape, m)).collect();
    let h = rod_step(d);
    let mut key = vec![1, d.to_bits()];
    key.extend(bs.iter().map(|b| b.to_bits()));
    let rod = rod_at(key, || Run::new(shaped_form(&bs), &[d], h), h, t);
    let at = rod
        .partition_point(|p| p[0] <= x)
        .clamp(1, rod.len().max(2) - 1);
    let u = match (rod.get(at - 1), rod.get(at)) {
        (Some([x0, u0]), Some([x1, u1])) => u0 + (u1 - u0) * (x - x0) / (x1 - x0).max(1e-12),
        _ => 0.,
    };
    LAW.gives(u)
}

fn law_now(run: &Run, x: f64) -> f64 {
    let p = |i| run.get_param(i);
    heat_law(p(0), p(1), p(2), run.t(), x)
}

/// Every piece's temperature, the held ends included, by place.
fn temperatures(run: &Run) -> Vec<[f64; 2]> {
    let u = run.along(run.form.root);
    let dx = 1. / HEAT_PIECES as f64;
    std::iter::once([0., 0.])
        .chain(u.iter().enumerate().map(|(s, u)| [(s + 1) as f64 * dx, *u]))
        .chain(std::iter::once([1., 0.]))
        .collect()
}

/// How much of the first sine the rod holds now: 2 Σ u sin(πx) Δx.
fn first_sine(run: &Run) -> f64 {
    let dx = 1. / HEAT_PIECES as f64;
    2. * dx
        * temperatures(run)
            .iter()
            .map(|p| p[1] * (PI * p[0]).sin())
            .sum::<f64>()
}

/// The heat left in the rod: Σ u Δx.
fn heat_left(run: &Run) -> f64 {
    let dx = 1. / HEAT_PIECES as f64;
    dx * temperatures(run).iter().map(|p| p[1]).sum::<f64>()
}

/// The step short enough for the finest sine (an explicit step's limit); the middle piece
/// watched; let go again once the first sine is down to a twentieth.
fn heat_after(run: &mut Run) {
    let d = run.get_param(0).max(1e-6);
    let dx = 1. / HEAT_PIECES as f64;
    run.steps.h = crate::Step::new(0.5 * dx * dx / d).unwrap_or(run.steps.h);
    run.steps.what = ("temperature", crate::units::Measure::PURE);
    if d * PI * PI * run.t() > 3. {
        run.restart();
    }
    run.watch(HEAT_PIECES / 2 - 1);
}

fn heat_rows(run: &Run) -> Vec<Observable> {
    let (d, w, x0) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let t = run.t();
    let b = band_sines(w, x0);
    let b1 = b.first().copied().unwrap_or(0.);
    let left: f64 = b
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let m = (i + 1) as f64;
            let k = m * PI;
            b * (-d * k * k * t).exp() * (1. - (k).cos()) / k
        })
        .sum();
    let band = |x: f64| if (x - x0).abs() <= w / 2. { 1. } else { 0. };
    vec![
        Row::new(
            "the start's first sine, by Fourier's law",
            pure(sine_coefficient(band, 1)),
        )
        .against(pure(b1))
        .row(),
        Row::new(
            "first sine's height, dying as its own first-order law",
            pure(solved_first_order(d * PI * PI, 0., b1, t)),
        )
        .against(pure(first_sine(run)))
        .row(),
        Row::new("first sine's height", pure(first_sine(run)))
            .against(pure(b1 * (-d * PI * PI * t).exp()))
            .row(),
        Row::new("heat left", pure(heat_left(run)))
            .against(pure(left))
            .row(),
        Row::new("middle temperature", run.q(U))
            .against(pure(law_now(run, 0.5)))
            .row(),
        Row::new("time", pure(t)).row(),
    ]
}

/// The rod on the stage: its ends' x, the line u = 0, and how far u = 1 lifts the curve; the
/// rod itself as a bar of pieces coloured by their temperature.
const ROD: (f32, f32, f32, f32) = (0.12, 1.48, 0.62, 0.42);
const BAR: (f32, f32) = (0.7, 0.78);

fn on_rod(x: f64, u: f64) -> [f32; 2] {
    let (x0, x1, y, k) = ROD;
    [x0 + (x1 - x0) * x as f32, y - k * u as f32]
}

fn heat_draw(run: &Run, stage: &mut Stage) {
    let (x0, x1, y, _) = ROD;
    stage.line([x0, y], [x1, y], kit::pen::HAIR, ink::DIM, 0.8, 0.);
    let law: Vec<[f32; 2]> = crate::curve(0., 1., 200, |x| law_now(run, x))
        .iter()
        .map(|p| on_rod(p[0], p[1]))
        .collect();
    stage.path(&law, 0.0015, ink::INK, 0.6, 0.);
    // The first sine alone, as it has died away.
    let (d, t) = (run.get_param(0), run.t());
    let b1 = band_sines(run.get_param(1), run.get_param(2))
        .first()
        .copied()
        .unwrap_or(0.)
        * (-d * PI * PI * t).exp();
    let first: Vec<[f32; 2]> = crate::curve(0., 1., 120, |x| b1 * (PI * x).sin())
        .iter()
        .map(|p| on_rod(p[0], p[1]))
        .collect();
    stage.path(&first, 0.0015, ink::GOLD, 0.6, 0.2);
    let temps = temperatures(run);
    let pts: Vec<[f32; 2]> = temps.iter().map(|p| on_rod(p[0], p[1])).collect();
    kit::glow_path(stage, &pts, 0.003, ink::WARM, 1.);
    // The rod: each piece its temperature's colour.
    let cell = (x1 - x0) / HEAT_PIECES as f32;
    for p in temps.iter().skip(1).take(MOVING) {
        let x = on_rod(p[0], 0.)[0];
        stage.rect(
            [x - cell * 0.5, BAR.0],
            [x + cell * 0.5, BAR.1],
            0.,
            ink::heat(0.5 + 0.5 * p[1] as f32),
            0.95,
            0.3 * p[1].clamp(0., 1.) as f32,
        );
    }
    for x in [x0, x1] {
        stage.rect(
            [x - 0.012, BAR.0 - 0.01],
            [x, BAR.1 + 0.01],
            0.002,
            ink::COOL,
            0.9,
            0.,
        );
    }
    // The middle piece: how fast it is warming or cooling.
    let mid = on_rod(0.5, run.get("u"));
    stage.disc(mid, 0.009, ink::GOLD, 1., 0.5);
    let rate = run.get("du/dt");
    if rate.abs() > 1e-4 {
        let end = [mid[0], mid[1] - (rate * 0.6).clamp(-0.12, 0.12) as f32];
        stage.arrow(
            mid,
            end,
            kit::pen::LINE,
            if rate > 0. { ink::HOT } else { ink::COOL },
            0.9,
            0.4,
        );
    }
    stage.tag(
        [x1, y - 0.46],
        format!("t {} s", short(t)),
        ink::MUTED,
        Anchor::End,
    );
}

fn heat_plot(run: &Run) -> Plot {
    Plot {
        x: Axis::new("along the rod", 0., 1.).word("lengths"),
        y: Axis::new("temperature", -0.2, 1.2),
        series: vec![
            Series::measured("rod", Trace::Line, temperatures(run), ink::WARM),
            Series::law("Σ b(m) e^(−D(mπ)²t) sin mπx", 0., 1., 200, |x| {
                law_now(run, x)
            }),
        ],
    }
}

fn heat_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (w, x0) = (run.get_param(1), run.get_param(2));
    let mid = on_rod(0.5, run.get("u"));
    let dx = 1. / HEAT_PIECES as f64;
    algebra::places(
        run,
        &[
            U.at(mid),
            DU_OVER_DT.at([mid[0], mid[1] - 0.04]),
            U_J_MINUS_1.at(on_rod(0.5 - dx, run.get("u(j − 1)"))),
            U_J_PLUS_1.at(on_rod(0.5 + dx, run.get("u(j + 1)"))),
            U0.at(on_rod(x0, 1.)),
            B_M.at(on_rod(x0, 0.6)),
            X0.at([on_rod(x0, 0.)[0], BAR.1]),
            W.at([on_rod(x0 + w / 2., 0.)[0], BAR.1]),
            X.at([on_rod(0.5, 0.)[0], BAR.0]),
            J.at([on_rod(0.5, 0.)[0], BAR.1]),
            D.at([on_rod(0.8, 0.)[0], BAR.0]),
            DELTA_X.at([on_rod(0.5 + dx, 0.)[0], BAR.0]),
        ],
    )
}

fn heat_spots(run: &Run) -> Vec<Option<[f32; 2]>> {
    vec![Some(on_rod(0.5, run.get("u")))]
}

pub static HEAT_SPEC: Spec = Spec {
    h: crate::step!(0.001),
    after: Some(heat_after),
    spots: heat_spots,
    ..Spec::new(heat_form, heat_rows, heat_draw, heat_plot, heat_places)
};

pub const HEAT_EQUATION: Lens = Lens {
    params: HEAT_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    ..crate::math::spine::lens_of("heat-equation", |_| {
        Box::new(Algebra::new(&HEAT_SPEC, HEAT_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn ran(values: &[f64], seconds: f64) -> Algebra {
        let mut m = Algebra::new(&HEAT_SPEC, HEAT_PARAMS);
        m.set(values);
        for _ in 0..(seconds * 20.).round() as usize {
            m.step(crate::dt!(0.05));
        }
        m
    }

    /// A band reaching past an end is only what lies on the rod: at w = 0.6, x₀ = 0.2 it runs
    /// from −0.1 to 0.5, and the rod's first sine is 2∫₀^0.5 sin πx dx = 2/π ≈ 0.63662, not
    /// 2(cos(−0.1π) − cos 0.5π)/π = 2 cos(0.1π)/π ≈ 0.60546 of the band continued past x = 0.
    /// The rod's 49 pieces read the first sine exactly (the sines are orthogonal on them).
    #[test]
    fn a_band_past_the_end_is_only_what_lies_on_the_rod() {
        let b1 = band_sines(0.6, 0.2).first().copied().unwrap_or(0.);
        assert!((b1 - 2. / PI).abs() < 1e-12, "{b1}");
        let m = ran(&[0.006, 0.6, 0.2], 0.);
        assert!(
            (first_sine(&m.run) - 2. / PI).abs() < 1e-9,
            "{}",
            first_sine(&m.run)
        );
    }

    #[test]
    fn each_sine_dies_away_as_its_own_exponential() {
        for &(d, w, x0) in &[(0.006, 0.3, 0.4), (0.02, 0.6, 0.5), (0.002, 0.1, 0.25)] {
            let m = ran(&[d, w, x0], 8.);
            let t = m.run.t();
            assert!((t - 8.).abs() < 0.06, "{t}");
            // The first sine of the band, integrated apart: 2∫ₐᵇ sin πx dx.
            let (a, b) = (x0 - w / 2., x0 + w / 2.);
            let b1 = 2. * ((PI * a).cos() - (PI * b).cos()) / PI;
            let want = b1 * (-d * PI * PI * t).exp();
            let got = first_sine(&m.run);
            assert!((got / want - 1.).abs() < 0.01, "{d}: {got} vs {want}");
            // And the whole rod against the sum of its sines, everywhere.
            for p in temperatures(&m.run) {
                let law = heat_law(d, w, x0, t, p[0]);
                assert!(
                    (p[1] - law).abs() < 0.02,
                    "{d} at {}: {} vs {law}",
                    p[0],
                    p[1]
                );
            }
        }
    }

    /// What a higher lens calls is the rod this lens runs, not the closed form its rows are
    /// set against: the same temperatures within the rod's own gap from the sum of sines, and
    /// moved when the Laplacian inside the rod is asked wrong (the closed form has none).
    #[test]
    fn a_band_called_is_worked_by_the_rod_not_the_closed_form() {
        let (d, w, x0, t) = (0.006, 0.3, 0.4, 8.);
        let rod = band_heat(d, w, x0, t);
        assert_eq!(rod.len(), HEAT_PIECES + 1);
        for p in &rod {
            let law = heat_law(d, w, x0, t, p[0]);
            assert!((p[1] - law).abs() < 0.02, "at {}: {} vs {law}", p[0], p[1]);
        }
        let off = crate::law::wrong("laplacian", || band_heat(d, w, x0, t));
        let moved = rod
            .iter()
            .zip(&off)
            .map(|(a, b)| (a[1] - b[1]).abs())
            .fold(0., f64::max);
        assert!(moved > 0.01, "{moved}");
        // Asked again as it is, the rod is the right one again.
        let again = band_heat(d, w, x0, t);
        assert!(rod.iter().zip(&again).all(|(a, b)| a[1] == b[1]));
    }

    /// A start of any shape called is worked by the rod the lens runs, not the closed form:
    /// within 0.02 of the series, and moved by the Laplacian asked wrong (the series has none).
    #[test]
    fn a_shape_cooled_is_worked_by_the_rod_not_the_closed_form() {
        let tent = |y: f64| if y < 0.3 { y / 0.3 } else { (1. - y) / 0.7 };
        let (d, t) = (0.01, 2.);
        for x in [0.2, 0.5, 0.8] {
            let law: f64 = (1..=30u32)
                .map(|m| {
                    let k = f64::from(m) * PI;
                    sine_coefficient(tent, m) * (-d * k * k * t).exp() * (k * x).sin()
                })
                .sum();
            let got = cooled(tent, d, t, x, 30);
            assert!((got - law).abs() < 0.02, "at {x}: {got} vs {law}");
        }
        let right = cooled(tent, d, t, 0.5, 30);
        let off = crate::law::wrong("laplacian", || cooled(tent, d, t, 0.5, 30));
        assert!((off - right).abs() > 0.01, "{off} {right}");
    }

    #[test]
    fn taking_a_part_away_breaks_the_spreading() {
        crate::math::vector_calculus::every_part_moves_a_row(
            &HEAT_EQUATION,
            &HEAT_SPEC,
            HEAT_PARAMS,
        );
    }
}
