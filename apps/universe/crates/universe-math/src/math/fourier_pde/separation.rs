//! Separation of variables: a string plucked into a tent, and a rod warmed into the same tent,
//! each written as a sum of products X(x)·T(t), one sine of the place times one function of
//! the time for each m: the string's sines swing, cos(mπct), the rod's die away,
//! e^(−D(mπ)²t).

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::math::algebra::summed;
use crate::math::differential::characteristic_roots;
use crate::math::fourier_pde::{cooled, sine_coefficient, split_halves};
use crate::math::functions::exp_of;
use crate::math::number::{at_x, squared};
use crate::math::pure;
use crate::math::trigonometry::{cosine, sine};
use crate::units::count::Terms;
use crate::units::{Dimension, One, Per, Pure, Times, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};
use std::f64::consts::PI;

const SINES_SUMMED: Slider<Terms> =
    Slider::new(0, Range::new("sines summed", 1., 30., 12.).whole().sym("M"));
const WHERE_IT_IS_PLUCKED: Slider<Pure> = Slider::new(
    1,
    Range::new("where it is plucked", 0.15, 0.45, 0.3).sym("x₀"),
);
const WAVE_SPEED: Slider<Pure> = Slider::new(2, Range::new("wave speed", 0.1, 0.45, 0.23).sym("c"));
const HOW_FAST_HEAT_SPREADS: Slider<Pure> = Slider::new(
    3,
    Range::new("how fast heat spreads", 0.002, 0.02, 0.006)
        .log()
        .sym("D"),
);

pub const SEP_PARAMS: &[Param] = &[
    SINES_SUMMED.param,
    WHERE_IT_IS_PLUCKED.param,
    WAVE_SPEED.param,
    HOW_FAST_HEAT_SPREADS.param,
];

const STRING_: Letter<Pure> = Letter::new("string");
const ROD_: Letter<Pure> = Letter::new("rod");
const X0: Letter<Pure> = Letter::new("x₀");
const B_M: Letter<Pure> = Letter::new("b(m)");
const X_M: Letter<Pure> = Letter::new("X(m)");
const T_M_STRING: Letter<Pure> = Letter::new("T(m), string");
const T_M_ROD: Letter<Pure> = Letter::new("T(m), rod");
const B_X_T_STRING: Letter<Pure> = Letter::new("b·X·T, string");
const B_X_T_ROD: Letter<Pure> = Letter::new("b·X·T, rod");
const X: Letter<Pure> = Letter::new("x");
const M: Letter<Terms> = Letter::new("M");
const C: Letter<Pure> = Letter::new("c");
const D: Letter<Pure> = Letter::new("D");
const T: Letter<Pure> = Letter::new("t");

/// The string and the rod as fields of the place x: each Σ m=1..M b(m)·X(m)·T(m) (the sum's own
/// law), with X(m) = sin(mπx), b(m) = 2 sin(mπx₀)/((mπ)² x₀(1 − x₀)) the sines of a tent of
/// height 1 at x₀ (the sine's own law, (mπ)² the power's), and T(m) = cos(mπct) for the string
/// (the cosine's), e^(−D(mπ)²t) for the rod (the exponential's).
pub fn sep_form() -> Form {
    let bb = Build::<Pure>::new();
    let modes = bb.slider(SINES_SUMMED, M);
    let x0 = bb.slider(WHERE_IT_IS_PLUCKED, X0);
    let c = bb.slider(WAVE_SPEED, C);
    let d = bb.slider(HOW_FAST_HEAT_SPREADS, D);
    let x = bb.named(bb.axis::<Pure>(0), X);
    let t = bb.t();
    let m = bb.name::<Pure>(bb.index(), "m");
    let pi = bb.constant::<Pure>(PI, "π");
    let k = bb.name::<Pure>(m * pi, "mπ");
    let s = sine(&bb, k * x0);
    let k2 = squared(&bb, k);
    let one = bb.number(1.);
    let b = bb.named(bb.number(2.) * s / (k2 * x0 * (one - x0)), B_M);
    let xm = bb.named(shape(&bb, k, x), X_M);
    bb.join(xm, s);
    let tw = bb.named(swing_part(&bb, k, c * t), T_M_STRING);
    let th = bb.named(exp_of(&bb, -(d * k2 * t)), T_M_ROD);
    let sw = bb.named(b * xm * tw, B_X_T_STRING);
    let rw = bb.named(b * xm * th, B_X_T_ROD);
    let rod = bb.named(summed(&bb, modes, rw), ROD_);
    let string = bb.named(summed(&bb, modes, sw), STRING_);
    bb.join(string, rod);
    bb.root(string);
    bb.finish()
}

/// A mode's shape along a length held at both ends, X = sin(nπ·x/L), from nπ and x/L (the
/// sine's own law). The lens and its entries compute through it.
fn shape<'b, T: Unit>(b: &'b Build<T>, n_pi: N<'b, One>, along: N<'b, One>) -> N<'b, One> {
    sine(b, n_pi * along)
}

/// A string's mode's swing in time, T = cos(nπ·ct/L), from nπ and ct/L (the cosine's own law).
fn swing_part<'b, T: Unit>(b: &'b Build<T>, n_pi: N<'b, One>, travelled: N<'b, One>) -> N<'b, One> {
    cosine(b, n_pi * travelled)
}

/// Separation of variables' own law, as a part of another lens's form: the n-th mode's shape
/// along a length `l` held at both ends, X(x) = sin(nπx/L), marked there as this lens.
pub fn mode_shape_in<'b, T: Unit, D>(
    b: &'b Build<T>,
    n: N<'b, One>,
    l: N<'b, D>,
    x: N<'b, D>,
) -> N<'b, One>
where
    D: Dimension + Per<D, Out = One>,
{
    b.part("separation", "the mode's shape", 0., || {
        let pi = b.constant::<Pure>(PI, "π");
        shape(b, n * pi, x / l)
    })
}

/// Separation of variables' own law, as a part of another lens's form: the n-th mode of a
/// string of length `l` held at both ends and let go at rest, its waves at speed `c`, at `x`
/// now, X(x)·T(t) = sin(nπx/L)·cos(nπct/L), marked there as this lens.
pub fn mode_in<'b, T: Unit, D, V>(
    b: &'b Build<T>,
    n: N<'b, One>,
    l: N<'b, D>,
    c: N<'b, V>,
    x: N<'b, D>,
) -> N<'b, One>
where
    D: Dimension + Per<D, Out = One>,
    V: Times<T::D, Out = D>,
{
    b.part("separation", "the mode", 0., || {
        let pi = b.constant::<Pure>(PI, "π");
        let n_pi = n * pi;
        shape(b, n_pi, x / l) * swing_part(b, n_pi, c * b.t() / l)
    })
}

/// [`mode_shape_in`] and [`mode_in`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let (n, l) = (b.number(2.), b.number(1.));
    mode_shape_in(&b, n, l, b.number(0.3));
    mode_in(&b, n, l, b.number(0.5), b.number(0.3));
    b.finish()
}

/// The tent of height 1 at x₀ on 0..1.
pub fn tent(x0: f64, x: f64) -> f64 {
    if x <= x0 {
        x / x0
    } else {
        (1. - x) / (1. - x0)
    }
}

/// d'Alembert's law for the string let go from the tent: half each way, turned over at the
/// held ends (odd images, period 2).
pub fn plucked(c: f64, x0: f64, t: f64, x: f64) -> f64 {
    let odd = |y: f64| {
        let y = y.rem_euclid(2.);
        if y <= 1. {
            tent(x0, y)
        } else {
            -tent(x0, 2. - y)
        }
    };
    0.5 * (odd(x - c * t) + odd(x + c * t))
}

/// The rod stepped piece by piece apart from the sines, kept in the run's log: the D and x₀ it
/// was made for, [time, 0] it is stepped to, then (x, u) for each piece.
const ROD_PIECES: usize = 100;

fn stepped_rod(run: &mut Run) {
    let (x0, d) = (run.get_param(1), run.get_param(3));
    let t = run.t();
    let fresh = match run.log.as_slice() {
        [made, [now, _], ..] => *made != [d, x0] || *now > t + 1e-9,
        _ => true,
    };
    if fresh {
        let pieces = (0..=ROD_PIECES).map(|j| {
            let x = j as f64 / ROD_PIECES as f64;
            [x, tent(x0, x)]
        });
        run.log = [[d, x0], [0., 0.]].into_iter().chain(pieces).collect();
    }
    let dx = 1. / ROD_PIECES as f64;
    let h = 0.4 * dx * dx / d.max(1e-9);
    let mut now = run.log.get(1).map_or(0., |q| q[0]);
    let mut u: Vec<f64> = run.log.iter().skip(2).map(|q| q[1]).collect();
    while now + h <= t {
        let next: Vec<f64> = (0..u.len())
            .map(|j| {
                let at = |i: usize| u.get(i).copied().unwrap_or(0.);
                if j == 0 || j + 1 == u.len() {
                    0.
                } else {
                    at(j) + d * h / (dx * dx) * (at(j - 1) + at(j + 1) - 2. * at(j))
                }
            })
            .collect();
        u = next;
        now += h;
    }
    for (q, v) in run.log.iter_mut().skip(2).zip(&u) {
        q[1] = *v;
    }
    if let Some(h) = run.log.get_mut(1) {
        h[0] = now;
    }
}

/// The stepped rod's temperature at x.
fn rod_stepped(run: &Run, x: f64) -> f64 {
    let j = (x * ROD_PIECES as f64).round() as usize;
    run.log.get(j + 2).map_or(0., |q| q[1])
}

fn sep_after(run: &mut Run) {
    // The cards read the string and the rod at their middle.
    run.here = [0.5, 0., 0.];
    let d = run.get_param(3);
    if d * PI * PI * run.t() > 3. {
        run.restart();
    }
    stepped_rod(run);
}

fn sep_rows(run: &Run) -> Vec<Observable> {
    let (x0, c) = (run.get_param(1), run.get_param(2));
    let t = run.t();
    // ∫u² dx along the string, by a midpoint sum: the sines' tail, past M, adds little to it.
    let squared = |u: &dyn Fn(f64) -> f64| {
        (0..100)
            .map(|j| u((f64::from(j) + 0.5) / 100.).powi(2))
            .sum::<f64>()
            / 100.
    };
    vec![
        Row::new(
            "string's ∫u² dx, by sines",
            pure(squared(&|x| at_x(run, "string", x))),
        )
        .against(pure(squared(&|x| plucked(c, x0, t, x))))
        .row(),
        Row::new("rod at 0.5, by sines", pure(at_x(run, "rod", 0.5)))
            .against(pure(rod_stepped(run, 0.5)))
            .row(),
        Row::new(
            "string's middle, its halves running apart",
            pure(split_halves(|y| tent(x0, y), c, t, 0.5)),
        )
        .against(pure(at_x(run, "string", 0.5)))
        .row(),
        Row::new(
            "rod at 0.5, cooled by the heat equation's law",
            pure(cooled(|y| tent(x0, y), run.get_param(3), t, 0.5, 30)),
        )
        .against(pure(at_x(run, "rod", 0.5)))
        .row(),
        Row::new(
            "the tent's first sine, by Fourier's law",
            pure(sine_coefficient(|y| tent(x0, y), 1)),
        )
        .against(pure(2. * (PI * x0).sin() / (PI * PI * x0 * (1. - x0))))
        .row(),
        Row::new(
            "the string's first rate, by its characteristic roots",
            pure(first_rate(run)),
        )
        .against(pure(PI * c))
        .row(),
        Row::new("time", pure(t)).row(),
    ]
}

/// The first sine's swing T″ = −(πc)²·T: the imaginary part of the roots of r² + (πc)² = 0
/// (the characteristic equation's own law).
fn first_rate(run: &Run) -> f64 {
    let c = run.get_param(2);
    characteristic_roots(1., 0., (PI * c).powi(2))[0][1]
}

/// The string above, the rod below: their ends' x, rest lines and how far 1 lifts them.
const LEFT: f32 = 0.12;
const RIGHT: f32 = 1.48;
const STRING: (f32, f32) = (0.36, 0.22);
const ROD: (f32, f32) = (0.84, 0.3);
/// Each mode's ink, the first four.
const MODE_INK: [crate::Rgb; 4] = [ink::GOLD, ink::GREEN, ink::COOL, ink::PINK];

fn at(line: (f32, f32), x: f64, u: f64) -> [f32; 2] {
    [LEFT + (RIGHT - LEFT) * x as f32, line.0 - line.1 * u as f32]
}

/// The k-th product b·X·T of `name` along the place.
fn mode(run: &Run, name: &str, k: usize) -> Vec<[f32; 2]> {
    let Some(i) = run.form.named(name) else {
        return Vec::new();
    };
    let line = if name.ends_with("string") {
        STRING
    } else {
        ROD
    };
    (0..=50)
        .map(|j| {
            let x = f64::from(j) / 50.;
            let v = run.form.eval_term(&run.at_here(&[], [x, 0., 0.]), k);
            at(line, x, v.get(i).copied().unwrap_or(0.))
        })
        .collect()
}

fn sep_draw(run: &Run, stage: &mut Stage) {
    let (x0, c) = (run.get_param(1), run.get_param(2));
    let t = run.t();
    let modes = run.get_param(0).round().max(1.) as usize;
    for (line, name, sum_ink) in [(STRING, "string", ink::VIOLET), (ROD, "rod", ink::WARM)] {
        stage.line(
            at(line, 0., 0.),
            at(line, 1., 0.),
            kit::pen::HAIR,
            ink::DIM,
            0.8,
            0.,
        );
        let term = if name == "string" {
            "b·X·T, string"
        } else {
            "b·X·T, rod"
        };
        for (k, c) in MODE_INK.iter().enumerate().take(modes) {
            stage.path(&mode(run, term, k + 1), 0.0015, *c, 0.6, 0.1);
        }
        let sum: Vec<[f32; 2]> = (0..=80)
            .map(|j| {
                let x = f64::from(j) / 80.;
                at(line, x, at_x(run, name, x))
            })
            .collect();
        kit::glow_path(stage, &sum, 0.003, sum_ink, 1.);
        for x in [0., 1.] {
            stage.disc(at(line, x, 0.), 0.008, ink::WALL, 1., 0.);
        }
    }
    let law: Vec<[f32; 2]> = (0..=200)
        .map(|j| {
            let x = f64::from(j) / 200.;
            at(STRING, x, plucked(c, x0, t, x))
        })
        .collect();
    stage.path(&law, 0.0012, ink::INK, 0.7, 0.);
    let stepped: Vec<[f32; 2]> = (0..=ROD_PIECES)
        .map(|j| {
            let x = j as f64 / ROD_PIECES as f64;
            at(ROD, x, rod_stepped(run, x))
        })
        .collect();
    stage.path(&stepped, 0.0012, ink::INK, 0.7, 0.);
    stage.tag(
        [RIGHT, STRING.0 - STRING.1 - 0.02],
        format!("{modes} sines, t {} s", short(t)),
        ink::MUTED,
        Anchor::End,
    );
}

fn sep_plot(run: &Run) -> Plot {
    let (x0, c) = (run.get_param(1), run.get_param(2));
    let t = run.t();
    Plot {
        x: Axis::new("along the string", 0., 1.).word("lengths"),
        y: Axis::new("height", -1.1, 1.1),
        series: vec![
            Series::measured(
                "sum of sines",
                Trace::Line,
                crate::curve(0., 1., 120, |x| at_x(run, "string", x)),
                ink::VIOLET,
            ),
            Series::law("d'Alembert", 0., 1., 200, |x| plucked(c, x0, t, x)),
        ],
    }
}

fn sep_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x0 = run.get_param(1);
    let s = |x: f64| at(STRING, x, at_x(run, "string", x));
    let r = |x: f64| at(ROD, x, at_x(run, "rod", x));
    algebra::places(
        run,
        &[
            STRING_.at(s(0.7)),
            ROD_.at(r(0.5)),
            X0.at(at(STRING, x0, 0.)),
            B_M.at(s(x0)),
            X_M.at(s(0.15)),
            T_M_STRING.at(s(0.85)),
            T_M_ROD.at(r(0.8)),
            B_X_T_STRING.at(s(0.55)),
            B_X_T_ROD.at(r(0.3)),
            X.at(at(ROD, 0.6, 0.)),
            M.at(at(STRING, 0.95, 0.)),
            C.at(at(STRING, 0.9, 0.3)),
            D.at(at(ROD, 0.9, 0.2)),
            T.at(at(ROD, 0.95, 0.)),
        ],
    )
}

pub static SEP_SPEC: Spec = Spec {
    after: Some(sep_after),
    ..Spec::new(sep_form, sep_rows, sep_draw, sep_plot, sep_places)
};

pub const SEPARATION: Lens = Lens {
    params: SEP_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Let go again"),
    ..crate::math::spine::lens_of("separation", |_| {
        Box::new(Algebra::new(&SEP_SPEC, SEP_PARAMS))
    })
};

static LAW: crate::law::Law = crate::law::Law::new("separation");

/// Separation of variables' own law for one sine, as a law called: the potential in the unit
/// square whose top edge is sin(pπx) and the rest 0, at (x, y): sin(pπx)·sinh(pπy)/sinh(pπ)
/// (the sine's and the exponential's own laws).
pub fn edge_sine(p: f64, x: f64, y: f64) -> f64 {
    let sinh = |z: f64| (crate::math::functions::exp(z) - crate::math::functions::exp(-z)) / 2.;
    let k = p * PI;
    LAW.gives(crate::math::trigonometry::sin(k * x) * sinh(k * y) / sinh(k))
}

/// Separation of variables' own law, as a law called: the n-th mode's shape along a length `l`
/// held at both ends, X(x) = sin(nπx/L) (the sine's own law).
pub fn mode_shape(n: f64, l: f64, x: f64) -> f64 {
    LAW.gives(crate::math::trigonometry::sin(n * PI * x / l))
}

/// Separation of variables' own law, as a law called: the n-th mode of a string of length `l`
/// held at both ends and let go at rest, its waves at speed `c`, at `x` and time `t`,
/// X(x)·T(t) = sin(nπx/L)·cos(nπct/L) (the sine's and the cosine's own laws).
pub fn mode_at(n: f64, l: f64, c: f64, x: f64, t: f64) -> f64 {
    let k = n * PI / l;
    LAW.gives(crate::math::trigonometry::sin(k * x) * crate::math::trigonometry::cos(k * c * t))
}

/// Separation of variables' own law, as a law called: the potential in the unit square with
/// its top edge at `v0` and the rest at 0, at (x, y), as the sum over the odd n up to `terms`
/// of 4V₀/(nπ)·sin(nπx)·sinh(nπy)/sinh(nπ) (the sine's and the exponential's own laws).
pub fn box_series(v0: f64, x: f64, y: f64, terms: usize) -> f64 {
    let sinh = |z: f64| (crate::math::functions::exp(z) - crate::math::functions::exp(-z)) / 2.;
    let pi = std::f64::consts::PI;
    LAW.gives(
        (1..=terms)
            .step_by(2)
            .map(|n| {
                let k = n as f64 * pi;
                4. * v0 / k * crate::math::trigonometry::sin(k * x) * sinh(k * y) / sinh(k)
            })
            .sum(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn ran(values: &[f64], seconds: f64) -> Algebra {
        let mut m = Algebra::new(&SEP_SPEC, SEP_PARAMS);
        m.set(values);
        for _ in 0..(seconds * 20.).round() as usize {
            m.step(crate::dt!(0.05));
        }
        m
    }

    #[test]
    fn the_sums_of_separated_sines_are_the_string_and_the_rod() {
        for &(x0, c, d) in &[(0.3, 0.23, 0.006), (0.45, 0.45, 0.02), (0.15, 0.1, 0.002)] {
            let m = ran(&[30., x0, c, d], 3.);
            let t = m.run.t();
            for j in 1..20 {
                let x = f64::from(j) / 20.;
                // The string: d'Alembert's halves, within what 30 sines of a corner leave.
                let law = plucked(c, x0, t, x);
                let got = at_x(&m.run, "string", x);
                assert!(
                    (got - law).abs() < 0.06,
                    "string {x0} at {x}: {got} vs {law}"
                );
                // The rod: against the rod stepped piece by piece.
                let law = rod_stepped(&m.run, x);
                let got = at_x(&m.run, "rod", x);
                assert!((got - law).abs() < 0.01, "rod {x0} at {x}: {got} vs {law}");
            }
        }
    }

    #[test]
    fn the_modes_entries_give_what_their_laws_do() {
        for (n, x, t) in [(1., 0.3, 0.), (2., 0.7, 1.3), (3., 1.1, 2.6)] {
            let b = Build::<Pure>::new();
            let (l, c) = (b.number(2.), b.number(0.8));
            b.name::<Pure>(mode_shape_in(&b, b.number(n), l, b.number(x)), "X");
            b.name::<Pure>(mode_in(&b, b.number(n), l, c, b.number(x)), "XT");
            let mut run = Run::new(b.finish(), &[], crate::step!(0.01));
            run.step(crate::Dt::new(t).unwrap());
            assert!((run.get("X") - mode_shape(n, 2., x)).abs() < 1e-9, "{n}");
            assert!(
                (run.get("XT") - mode_at(n, 2., 0.8, x, run.t())).abs() < 1e-9,
                "{n}"
            );
        }
    }

    /// The rod stepped apart starts again from the new tent whenever where it is plucked or
    /// how fast heat spreads moves, even to a pair whose D·1000 + x₀ is the old one's.
    #[test]
    fn the_stepped_rod_starts_again_for_any_new_d_and_pluck() {
        let mut m = Algebra::new(&SEP_SPEC, SEP_PARAMS);
        m.set(&[30., 0.25, 0.23, 0.002]);
        m.set(&[30., 0.15, 0.23, 0.0021]);
        for _ in 0..20 {
            m.step(crate::dt!(0.05));
        }
        for j in 1..20 {
            let x = f64::from(j) / 20.;
            let (got, law) = (at_x(&m.run, "rod", x), rod_stepped(&m.run, x));
            assert!((got - law).abs() < 0.01, "rod at {x}: {got} vs {law}");
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_separation() {
        crate::math::vector_calculus::every_part_moves_a_row(&SEPARATION, &SEP_SPEC, SEP_PARAMS);
    }
}
