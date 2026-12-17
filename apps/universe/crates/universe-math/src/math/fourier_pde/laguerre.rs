//! Laguerre polynomials: Lₙ(x) = Σ k=0..n C(n, k)·(−x)ᵏ/k!, and the wave Lₙ(x)·e^(−x/2) they
//! make with a dying exponential, the radial part a sphere's separated solutions take: n
//! shells, one between each pair of its zeros.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::algebra::{chosen, factorial, summed};
use crate::math::calculus::grown_in;
use crate::math::fourier_pde::inner_of;
use crate::math::number::{at_x, to_the_real};
use crate::math::{counted, pure};
use crate::units::Pure;
use crate::units::count::Points;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};

const DEGREE: Slider<Pure> = Slider::new(0, Range::new("degree", 0., 8., 3.).whole().sym("n"));
const WHERE_IT_IS_READ: Slider<Pure> =
    Slider::new(1, Range::new("where it is read", 0., 30., 2.).sym("x₁"));

pub const LAGUERRE_PARAMS: &[Param] = &[DEGREE.param, WHERE_IT_IS_READ.param];

const L_X_E_MINUS_X_OVER_2: Letter<Pure> = Letter::new("L(x)·e^(−x/2)");
const L_X: Letter<Pure> = Letter::new("L(x)");
const E_MINUS_X_OVER_2: Letter<Pure> = Letter::new("e^(−x/2)");
const X: Letter<Pure> = Letter::new("x");
const N: Letter<Pure> = Letter::new("n");
const MINUS_X_K: Letter<Pure> = Letter::new("(−x)^k");
const C_N_K: Letter<Pure> = Letter::new("C(n, k)");
const K_FACT: Letter<Pure> = Letter::new("k!");
const TERM_K: Letter<Pure> = Letter::new("term k");
const K: Letter<Pure> = Letter::new("k");

/// Lₙ(x) = Σ C(n, k)·(−x)ᵏ/k! (choosing's and the factorial's own laws, the power's, the sum's)
/// and Lₙ(x)·e^(−x/2) (growth's own law, at the rate −½) as fields of the place x.
pub fn laguerre_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.slider(DEGREE, N);
    let _ = b.slider(WHERE_IT_IS_READ, Letter::new("x₁"));
    let x = b.named(b.axis::<Pure>(0), X);
    let one = b.number(1.);
    let k = b.named(b.index() - one, K);
    let ways = b.named(chosen(&b, n, k), C_N_K);
    let pk = b.named(to_the_real(&b, -x, k), MINUS_X_K);
    let fact = b.named(factorial(&b, k), K_FACT);
    b.join(fact, ways);
    let term = b.named(ways * pk / fact, TERM_K);
    let l = b.named(summed(&b, n + one, term), L_X);
    let fade = b.named(grown_in(&b, one, b.number(-0.5), x), E_MINUS_X_OVER_2);
    let wave = b.named(l * fade, L_X_E_MINUS_X_OVER_2);
    b.root(wave);
    b.finish()
}

/// ∫₀^∞ (Lₙ·e^(−x/2))² dx, the form's wave, as far as it reaches (it is gone by 4n + 40), by the
/// orthogonal functions' own law: each Lₙ is one long weighed by e^(−x).
fn own_size(run: &Run) -> f64 {
    let top = 4. * run.get_param(0).round().max(0.) + 40.;
    let w = |x: f64| at_x(run, "L(x)·e^(−x/2)", x);
    inner_of(w, w, 0., top, 400)
}

/// The law apart from the sum: (k + 1)Lₖ₊₁ = (2k + 1 − x)Lₖ − k·Lₖ₋₁ from L₀ = 1, L₁ = 1 − x.
pub fn laguerre_rec(n: usize, x: f64) -> f64 {
    if n == 0 {
        return 1.;
    }
    let (mut before, mut now) = (1., 1. - x);
    for k in 1..n {
        let k = k as f64;
        let next = ((2. * k + 1. - x) * now - k * before) / (k + 1.);
        before = now;
        now = next;
    }
    now
}

static LAW: crate::law::Law = crate::law::Law::new("laguerre");

/// Laguerre's own law, as a law called: the generalised polynomial Lₙ^α(x) =
/// Σ k=0..n C(n + α, n − k)·(−x)ᵏ/k! (the lens's sum, α = 0 its own), each term from the last.
pub fn laguerre_of(n: usize, alpha: f64, x: f64) -> f64 {
    // The first term, C(n + α, n).
    let mut term = (1..=n).fold(1., |c, i| c * (alpha + i as f64) / i as f64);
    let mut sum = term;
    for k in 0..n {
        let k = k as f64;
        term *= -x * (n as f64 - k) / ((k + 1.) * (k + 1. + alpha));
        sum += term;
    }
    LAW.gives(sum)
}

/// The reach of the picture: past the last zero, which is below 4n + 2.
fn reach(run: &Run) -> f64 {
    4. * run.get_param(0).round().max(0.) + 6.
}

/// Where Lₙ changes sign on 0..reach.
fn zeros(run: &Run) -> Vec<f64> {
    super::sign_changes(|x| at_x(run, "L(x)", x), 0., reach(run), 800)
}

fn laguerre_rows(run: &Run) -> Vec<Observable> {
    let n = run.get_param(0).round().max(0.) as usize;
    let x1 = run.get_param(1);
    vec![
        Row::new("L(x₁)·e^(−x₁/2)", pure(at_x(run, "L(x)·e^(−x/2)", x1)))
            .against(pure(laguerre_rec(n, x1) * (-x1 / 2.).exp()))
            .row(),
        Row::new("⟨L·e^(−x/2), L·e^(−x/2)⟩", pure(own_size(run)))
            .against(pure(1.))
            .row(),
        Row::new("L(0)", pure(at_x(run, "L(x)", 0.)))
            .against(pure(1.))
            .row(),
        Row::new("zeros", counted::<Points>(zeros(run).len() as f64))
            .against(counted(n as f64))
            .row(),
    ]
}

/// The wave's graph below, its shells as rings above.
const GRAPH: ([f32; 2], [f32; 2]) = ([0.1, 0.56], [1.5, 0.9]);
const SHELLS: ([f32; 2], f32) = ([0.8, 0.27], 0.24);

fn on_graph(run: &Run, x: f64, y: f64) -> [f32; 2] {
    let (min, max) = GRAPH;
    let mid = (min[1] + max[1]) / 2.;
    [
        min[0] + (max[0] - min[0]) * (x / reach(run)) as f32,
        mid - (max[1] - min[1]) / 2. * y.clamp(-1.05, 1.05) as f32,
    ]
}

fn laguerre_draw(run: &Run, stage: &mut Stage) {
    let (min, max) = GRAPH;
    let mid = (min[1] + max[1]) / 2.;
    let top = reach(run);
    stage.line(
        [min[0], mid],
        [max[0], mid],
        kit::pen::HAIR,
        ink::MUTED,
        0.9,
        0.,
    );
    let wave: Vec<(f64, f64)> = (0..=240)
        .map(|i| {
            let x = top * f64::from(i) / 240.;
            (x, at_x(run, "L(x)·e^(−x/2)", x))
        })
        .collect();
    let curve: Vec<[f32; 2]> = wave.iter().map(|(x, y)| on_graph(run, *x, *y)).collect();
    kit::glow_path(stage, &curve, 0.003, ink::VIOLET, 1.);
    let fade: Vec<[f32; 2]> = wave
        .iter()
        .map(|(x, _)| on_graph(run, *x, at_x(run, "e^(−x/2)", *x)))
        .collect();
    stage.path(&fade, 0.0015, ink::DIM, 0.9, 0.);
    for z in zeros(run) {
        stage.disc(on_graph(run, z, 0.), 0.007, ink::GOLD, 1., 0.5);
    }
    let x1 = run.get_param(1);
    let read = on_graph(run, x1.min(top), at_x(run, "L(x)·e^(−x/2)", x1));
    stage.disc(read, 0.009, ink::INK, 1., 0.6);
    stage.tag(
        [read[0] + 0.015, read[1] - 0.02],
        short(at_x(run, "L(x)·e^(−x/2)", x1)),
        ink::INK,
        Anchor::Start,
    );
    // The shells: rings out from a middle, each as bright as the wave's square there.
    let (c, r) = SHELLS;
    let most = wave.iter().map(|(_, y)| y * y).fold(1e-9, f64::max);
    for (x, y) in wave.iter().step_by(2) {
        let rr = r * (*x / top) as f32;
        let b = (y * y / most) as f32;
        if b > 0.02 {
            stage.ring(c, rr.max(0.002), 0.004, ink::COOL, b * 0.9, b * 0.4);
        }
    }
    for z in zeros(run) {
        stage.ring(c, r * (z / top) as f32, 0.0012, ink::GOLD, 0.8, 0.);
    }
    stage.tag(
        [max[0], mid + 0.17],
        format!("x to {}", short(top)),
        ink::MUTED,
        Anchor::End,
    );
}

fn laguerre_plot(run: &Run) -> Plot {
    let n = run.get_param(0).round().max(0.) as usize;
    let top = reach(run);
    Plot {
        x: Axis::new("x", 0., top),
        y: Axis::new("L(x)·e^(−x/2)", -1.1, 1.1),
        series: vec![
            Series::measured(
                "the sum",
                Trace::Line,
                crate::curve(0., top, 200, |x| at_x(run, "L(x)·e^(−x/2)", x)),
                ink::VIOLET,
            ),
            Series::law("the recursion", 0., top, 200, |x| {
                laguerre_rec(n, x) * (-x / 2.).exp()
            }),
        ],
    }
}

fn laguerre_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x1 = run.get_param(1).min(reach(run));
    let top = reach(run);
    let w = |x: f64| on_graph(run, x, at_x(run, "L(x)·e^(−x/2)", x));
    algebra::places(
        run,
        &[
            L_X_E_MINUS_X_OVER_2.at(w(x1)),
            L_X.at(w(top * 0.15)),
            E_MINUS_X_OVER_2.at(on_graph(run, top * 0.08, at_x(run, "e^(−x/2)", top * 0.08))),
            X.at(on_graph(run, x1, 0.)),
            N.at(on_graph(run, top * 0.95, 0.)),
            MINUS_X_K.at(w(top * 0.3)),
            C_N_K.at(w(top * 0.45)),
            K_FACT.at(w(top * 0.6)),
            TERM_K.at(w(top * 0.75)),
            K.at(w(top * 0.88)),
        ],
    )
}

/// The cards read the wave where it is read, at x₁.
fn laguerre_after(run: &mut Run) {
    run.here = [run.get_param(1), 0., 0.];
}

pub static LAGUERRE_SPEC: Spec = Spec {
    after: Some(laguerre_after),
    ..Spec::new(
        laguerre_form,
        laguerre_rows,
        laguerre_draw,
        laguerre_plot,
        laguerre_places,
    )
};

pub const LAGUERRE: Lens = Lens {
    params: LAGUERRE_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("laguerre", |_| {
        Box::new(Algebra::new(&LAGUERRE_SPEC, LAGUERRE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn laguerre_s_law_is_the_recursion() {
        for n in 0..=8 {
            for x in [0., 0.7, 3.2, 11.] {
                let law = laguerre_rec(n, x);
                assert!((laguerre_of(n, 0., x) - law).abs() < 1e-9 * law.abs().max(1.));
                // L₂^α(x) = (α + 1)(α + 2)/2 − (α + 2)x + x²/2.
                let a = 3.;
                let two = (a + 1.) * (a + 2.) / 2. - (a + 2.) * x + x * x / 2.;
                assert!((laguerre_of(2, a, x) - two).abs() < 1e-9 * two.abs().max(1.));
            }
        }
    }

    #[test]
    fn the_sum_is_the_recursion_and_has_n_zeros() {
        for n in 0..=8 {
            let mut m = Algebra::new(&LAGUERRE_SPEC, LAGUERRE_PARAMS);
            m.set(&[n as f64, 2.]);
            m.step(crate::dt!(0.05));
            for i in 0..=60 {
                let x = f64::from(i) * 0.5;
                let got = at_x(&m.run, "L(x)", x);
                let law = laguerre_rec(n, x);
                assert!(
                    (got - law).abs() < 1e-9 * law.abs().max(1.),
                    "L{n}({x}): {got} vs {law}"
                );
            }
            assert_eq!(zeros(&m.run).len(), n);
        }
        // Orthogonal on 0..∞ with the weight e^(−x), each of norm 1, by a fine sum apart.
        let dot = |a: usize, b: usize| {
            let h = 0.002;
            (0..40_000)
                .map(|i| {
                    let x = (f64::from(i) + 0.5) * h;
                    laguerre_rec(a, x) * laguerre_rec(b, x) * (-x).exp()
                })
                .sum::<f64>()
                * h
        };
        assert!(dot(2, 5).abs() < 1e-5);
        assert!((dot(3, 3) - 1.).abs() < 1e-5);
    }

    #[test]
    fn taking_a_part_away_breaks_the_wave() {
        crate::math::vector_calculus::every_part_moves_a_row(
            &LAGUERRE,
            &LAGUERRE_SPEC,
            LAGUERRE_PARAMS,
        );
    }
}
