use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::math::algebra::kth_term;
use crate::math::number::{caption, clock, formed, given, steps, to_the_real, whole};
use crate::units::Pure;
use crate::units::count::Terms;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the power of each term, and how many terms.
const POWER: Slider<Pure> = Slider::new(
    0,
    Range::new("power of each term", 1., 3., 2.)
        .whole()
        .sym("p"),
);
const TERMS: Slider<Terms> = Slider::new(1, Range::new("terms", 2., 10., 6.).whole());

pub(crate) const SUMS_PARAMS: &[Param] = &[POWER.param, TERMS.param];

/// The letters of the form.
const P: Letter<Pure> = Letter::new("p");
const N: Letter<Terms> = Letter::new("n");
const TERM: Letter<Pure> = Letter::new("k^p");
const S: Letter<Pure> = Letter::new("S(n)");

/// The most terms the picture has room for.
const MOST: usize = 10;

/// A sum as a form: S(n) = Σ k=1..n kᵖ, n going up a term at a time; each k the k-th term of
/// 1, 2, 3, … (the arithmetic sequence's own law), taken to the p (the power's own law).
pub fn sums_form() -> Form {
    let f = Build::<Pure>::new();
    let p = f.slider(POWER, P);
    let n = f.constant_as(0., N);
    let one = f.number(1.);
    let k = kth_term(&f, one, one, f.index());
    let term = f.named(to_the_real(&f, k, p), TERM);
    let s = f.named(f.series(n, term), S);
    f.root(s);
    f.finish()
}

/// The closed forms, by induction: n(n + 1)/2, n(n + 1)(2n + 1)/6 and (n(n + 1)/2)².
fn closed(p: usize, n: f64) -> f64 {
    let half = n * (n + 1.) / 2.;
    match p {
        1 => half,
        2 => n * (n + 1.) * (2. * n + 1.) / 6.,
        _ => half * half,
    }
}

/// The sum so far against its closed form by induction, and the newest term against the step
/// the closed form takes from n − 1 to n.
fn sums_rows(run: &Run) -> Vec<Observable> {
    let p = whole(run.slider(POWER).value(), 3).max(1);
    let n = run.q(N);
    let k = n.value();
    let newest = newest_term(run);
    let step = if k >= 1. {
        closed(p, k) - closed(p, k - 1.)
    } else {
        0.
    };
    vec![
        Row::new("S(n)", run.q(S))
            .against(given(closed(p, k)))
            .row(),
        Row::new("terms so far", n).row(),
        // The induction step: the closed form grows from n − 1 to n by the newest term.
        Row::new("newest term", given::<Pure>(newest))
            .against(given(step))
            .row(),
    ]
}

/// The n-th term, from the form (0 before the first).
fn newest_term(run: &Run) -> f64 {
    let n = whole(run.get("n"), MOST);
    if n == 0 {
        return 0.;
    }
    let at = run.at_here(&[], [0.; 3]);
    run.form
        .named("k^p")
        .and_then(|i| run.form.eval_term(&at, n).get(i).copied())
        .unwrap_or(0.)
}

/// Term k's block: k cells across and kᵖ⁻¹ high (so kᵖ cells), its cells' size fitting all.
fn cell(run: &Run) -> f32 {
    let p = whole(run.get_param(0), 3).max(1) as i32;
    let most = run.get_param(1).max(1.);
    // The widest row of blocks, and the tallest block.
    let wide = most * (most + 1.) / 2. + most;
    let tall = most.powi(p - 1);
    (1.3 / wide as f32).min(0.6 / tall.max(1.) as f32)
}

const FLOOR: f32 = 0.78;
const LEFT: f32 = 0.14;

fn sums_draw(run: &Run, stage: &mut Stage) {
    let p = whole(run.get_param(0), 3).max(1) as i32;
    let n = whole(run.get("n"), MOST);
    let c = cell(run);
    let mut x = LEFT;
    for k in 1..=n {
        let across = k;
        let up = k.pow((p - 1) as u32);
        let newest = k == n;
        let color = if newest { ink::GOLD } else { ink::VIOLET };
        // A block of k by kᵖ⁻¹ cells, drawn as its cells when they are big enough to see.
        let (w, h) = (across as f32 * c, up as f32 * c);
        if c * 0.8 > 0.008 && up <= 30 {
            for i in 0..across {
                for j in 0..up {
                    let at = [x + i as f32 * c, FLOOR - (j + 1) as f32 * c];
                    stage.rect(
                        [at[0] + c * 0.08, at[1] + c * 0.08],
                        [at[0] + c * 0.92, at[1] + c * 0.92],
                        c * 0.1,
                        color,
                        if newest { 0.95 } else { 0.6 },
                        if newest { 0.4 } else { 0. },
                    );
                }
            }
        } else {
            stage.rect([x, FLOOR - h], [x + w, FLOOR], 0.003, color, 0.6, 0.);
        }
        crate::kit::outline(stage, [x, FLOOR - h], [x + w, FLOOR], 0.0015, color, 0.9);
        stage.tag(
            [x + w / 2., FLOOR + 0.05],
            format!("{}", k.pow(p as u32)),
            ink::MUTED,
            Anchor::Middle,
        );
        x += w + c;
    }
    stage.line([LEFT, FLOOR], [1.48, FLOOR], 0.002, ink::WALL, 1., 0.);
    caption(
        stage,
        [LEFT, 0.86],
        format!("{n} terms, S = {}", crate::short(run.get("S(n)"))),
        ink::INK,
        Anchor::Start,
    );
}

fn sums_plot(run: &Run) -> Plot {
    let p = whole(run.get_param(0), 3).max(1);
    let most = run.get_param(1);
    let law = crate::curve(0., most, 60, |n| closed(p, n));
    Plot {
        x: Axis::new("terms", 0., most + 0.5),
        y: Axis::fit("S(n)", law.iter().map(|q| q[1])),
        series: vec![
            Series::measured("S(n)", Trace::Dots, steps(run), ink::GOLD),
            Series::theory("the closed form", Trace::Line, law),
        ],
    }
}

fn sums_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = whole(run.get_param(0), 3).max(1) as i32;
    let n = whole(run.get("n"), MOST);
    let c = cell(run);
    // The newest block's left edge: the blocks before it and their gaps.
    let before: f32 = (1..n).map(|k| k as f32 * c + c).sum();
    let w = n as f32 * c;
    let h = (n.max(1) as f32).powi(p - 1) * c;
    let mid = [LEFT + before + w / 2., FLOOR - h / 2.];
    algebra::places(
        run,
        &[
            TERM.at(mid),
            S.at([LEFT + 0.1, 0.86]),
            P.at([LEFT + before + w, FLOOR - h]),
        ],
    )
}

pub static SUMS_SPEC: Spec = Spec {
    // A term a second.
    pace: |_| 0.5,
    after: Some(|run| clock(run, run.slider(TERMS).value())),
    ..Spec::new(sums_form, sums_rows, sums_draw, sums_plot, sums_places)
};

pub const SUMS: Lens = Lens {
    formula: Some("summation"),
    params: SUMS_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Add again"),
    ..crate::math::spine::lens_of("sums", |_| formed(&SUMS_SPEC, SUMS_PARAMS))
};

/// The sum's own law, as a part of another lens's form: Σ_{k=1}^{count} `term`, `term`
/// made of the index k ([`Build::index`]), marked there as this lens.
pub fn summed<'b, T: crate::units::Unit, D: crate::units::Dimension>(
    b: &'b Build<T>,
    count: crate::algebra::N<'b, crate::units::One>,
    term: crate::algebra::N<'b, D>,
) -> crate::algebra::N<'b, D> {
    b.part("sums", "the terms added", 0., || b.series(count, term))
}

static LAW: crate::law::Law = crate::law::Law::new("sums");

/// The sum's own law, as a law called: the terms added one after another.
pub fn sum_of(terms: impl IntoIterator<Item = f64>) -> f64 {
    LAW.gives(terms.into_iter().fold(0., |s, t| s + t))
}

/// [`summed`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    summed(&b, b.number(4.), b.index());
    b.finish()
}
