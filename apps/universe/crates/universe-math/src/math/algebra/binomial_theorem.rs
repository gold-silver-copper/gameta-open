use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::algebra::{chosen, polynomial_in, ways_of};
use crate::math::number::{caption, formed, given, to_the_real, value_of, values_at};
use crate::units::count::Terms;
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the two numbers added, and the power.
const FIRST: Slider<Pure> = Slider::new(0, Range::new("first", 0.5, 3., 2.).sym("x"));
const SECOND: Slider<Pure> = Slider::new(1, Range::new("second", 0.5, 3., 1.).sym("y"));
const POWER: Slider<Pure> = Slider::new(2, Range::new("power", 1., 8., 4.).whole().sym("n"));

pub(crate) const BIN_PARAMS: &[Param] = &[FIRST.param, SECOND.param, POWER.param];

/// The letters of the form.
const A: Letter<Pure> = Letter::new("x");
const B: Letter<Pure> = Letter::new("y");
const N: Letter<Pure> = Letter::new("n");
const J: Letter<Pure> = Letter::new("j");
const C: Letter<Pure> = Letter::new("n choose j");
const TERM: Letter<Pure> = Letter::new("term");
const ADDED: Letter<Pure> = Letter::new("the terms added");
const WHOLE: Letter<Pure> = Letter::new("(x + y)^n");

/// The most terms: n + 1 for n up to 8.
const MOST: usize = 9;

/// The binomial theorem as a form: (x + y)ⁿ multiplied out is a polynomial in y (the
/// polynomials' own law), its j-th coefficient (n choose j)·xⁿ⁻ʲ, the ways to choose the
/// j y's (choosing's own law) times x to the n − j (the power's own law); each term, the
/// k-th with j = k − 1; and (x + y)ⁿ in one.
pub fn binomial_theorem_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(FIRST, A);
    let b = f.slider(SECOND, B);
    let n = f.slider(POWER, N);
    let one = f.number(1.);
    // Each term, as the k-th is read: one part of each kind with the polynomial's.
    let j = f.named(f.index() - one, J);
    let (c, xs) = (coefficient_of_node(&f, n, j), to_the_real(&f, a, n - j));
    let c = f.named(c, C);
    let yj = to_the_real(&f, b, j);
    // The power's own law, one part however often it is used: taken away with x's.
    f.join(yj, xs);
    f.named(f.mul3(c, xs, yj), TERM);
    let coefficients: Vec<N<'_, One>> = (0..MOST)
        .map(|k| {
            let k = f.number(k as f64);
            let (ck, xk) = (coefficient_of_node(&f, n, k), to_the_real(&f, a, n - k));
            f.join(ck, c);
            f.join(xk, xs);
            // The polynomial's coefficients read as its card; theirs are not shown apart.
            let term = ck * xk;
            for n in [ck, xk, term] {
                f.hush(n);
            }
            term
        })
        .collect();
    let s = f.named(polynomial_in(&f, b, &coefficients), ADDED);
    let whole = f.named(to_the_real(&f, a + b, n), WHOLE);
    f.join(whole, xs);
    f.root(s);
    f.finish()
}

/// The ways to choose `j` of `alpha` (choosing's own law), the binomial theorem's
/// coefficient.
fn coefficient_of_node<'b, T: Unit>(
    f: &'b Build<T>,
    alpha: N<'b, One>,
    j: N<'b, One>,
) -> N<'b, One> {
    chosen(f, alpha, j)
}

/// The binomial theorem's own law, as a part of another lens's form: the j-th coefficient
/// of (1 + y)^α multiplied out, α choose j (α any real, j whole; choosing's own law), marked
/// there as this lens.
pub fn coefficient<'b, T: Unit>(f: &'b Build<T>, alpha: N<'b, One>, j: N<'b, One>) -> N<'b, One> {
    f.part("binomial-theorem", "the j-th coefficient", 1., || {
        coefficient_of_node(f, alpha, j)
    })
}

/// [`coefficient`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    coefficient(&f, f.number(0.5), f.number(2.));
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("binomial-theorem");

/// The binomial theorem's own law, as a law called: the j-th coefficient of (1 + y)^α
/// multiplied out, α choose j (choosing's own law, for any real α).
pub fn coefficient_of(alpha: f64, j: u32) -> f64 {
    LAW.gives(ways_of(alpha, j))
}

/// Each term from the form, j = 0 to n.
fn terms(run: &Run) -> Vec<f64> {
    let n = run.slider(POWER).value().round().clamp(1., 8.) as usize;
    let at = run.at_here(&[], [0.; 3]);
    let Some(i) = run.form.named("term") else {
        return Vec::new();
    };
    run.form.terms_of(i, &at, 1..=n + 1)
}

fn ways_at(run: &Run, j: usize) -> f64 {
    let at = run.at_here(&[], [0.; 3]);
    run.form
        .named("n choose j")
        .and_then(|i| run.form.eval_term(&at, j + 1).get(i).copied())
        .unwrap_or(f64::NAN)
}

/// The largest of the terms (n choose j)·xⁿ⁻ʲ·yʲ, j = 0 … n, worked apart.
fn largest_apart(x: f64, y: f64, n: f64) -> f64 {
    let n = n.round().clamp(1., 8.) as i32;
    (0..=n)
        .scan(1., |c, j| {
            let term = *c * x.powi(n - j) * y.powi(j);
            *c = *c * f64::from(n - j) / f64::from(j + 1);
            Some(term)
        })
        .fold(0., f64::max)
}

/// The terms added and (x + y)ⁿ in one, each against (x + y)ⁿ by hand; how many terms, and
/// the largest.
fn bin_rows(run: &Run) -> Vec<Observable> {
    let (a, b, n) = (run.slider(FIRST), run.slider(SECOND), run.slider(POWER));
    let law = given::<Pure>((a + b).value().powf(n.value()));
    vec![
        Row::new("the terms added", run.q(ADDED)).against(law).row(),
        Row::new("(x + y)^n", run.q(WHOLE)).against(law).row(),
        Row::new("terms", given::<Terms>(n.value() + 1.)).row(),
        Row::new(
            "the largest term",
            given::<Pure>(terms(run).into_iter().fold(0., f64::max)),
        )
        .against(given(largest_apart(a.value(), b.value(), n.value())))
        .row(),
        // At y = −x and the most terms, n = 8, the terms cancel: (x − x)⁸ = 0, every
        // coefficient the form holds in play.
        Row::new(
            "the terms added at y = −x, n = 8",
            given::<Pure>(value_of(
                run,
                &values_at(run, &[a.value(), -a.value(), (MOST - 1) as f64]),
                ADDED.name,
            )),
        )
        .against(given(0.))
        .row(),
    ]
}

const FLOOR: f32 = 0.8;
const LEFT: f32 = 0.16;

fn bin_draw(run: &Run, stage: &mut Stage) {
    let t = terms(run);
    let total = run.get("(x + y)^n").max(1e-9);
    let unit = 0.6 / total as f32;
    // The terms stacked in one column, beside (x + y)ⁿ as one: the same height.
    let (c1, c2, w) = (1.15, 1.35, 0.07);
    let mut base = 0.;
    let inks = [
        ink::VIOLET,
        ink::COOL,
        ink::GREEN,
        ink::GOLD,
        ink::PINK,
        ink::WARM,
    ];
    for (j, v) in t.iter().enumerate() {
        let color = inks.get(j % inks.len()).copied().unwrap_or(ink::VIOLET);
        let (y0, y1) = (FLOOR - unit * base as f32, FLOOR - unit * (base + v) as f32);
        stage.rect([c1 - w, y1], [c1 + w, y0], 0.003, color, 0.85, 0.2);
        base += v;
        // And each term alone along the left, its number of ways under it.
        let x = LEFT + j as f32 * 0.095;
        let h = (unit * *v as f32).max(0.002);
        stage.rect([x, FLOOR - h], [x + 0.06, FLOOR], 0.003, color, 0.85, 0.2);
        stage.tag(
            [x + 0.03, FLOOR + 0.045],
            crate::short(ways_at(run, j)),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    stage.rect(
        [c2 - w, FLOOR - unit * total as f32],
        [c2 + w, FLOOR],
        0.003,
        ink::INK,
        0.5,
        0.,
    );
    caption(
        stage,
        [c1, FLOOR + 0.045],
        "the terms".to_owned(),
        ink::MUTED,
        Anchor::Middle,
    );
    caption(
        stage,
        [c2, FLOOR + 0.045],
        "(x + y)^n".to_owned(),
        ink::MUTED,
        Anchor::Middle,
    );
    stage.tag(
        [c2 + w + 0.01, FLOOR - unit * total as f32],
        crate::short(total),
        ink::INK,
        Anchor::Start,
    );
    stage.line([LEFT, FLOOR], [1.45, FLOOR], 0.002, ink::WALL, 1., 0.);
}

fn bin_plot(run: &Run) -> Plot {
    let (a, b, n) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let pts: Vec<[f64; 2]> = terms(run)
        .into_iter()
        .enumerate()
        .map(|(j, v)| [j as f64, v])
        .collect();
    let law: Vec<[f64; 2]> = (0..=(n.round() as i32))
        .map(|j| {
            let j = f64::from(j);
            let c = (0..j as i32).fold(1., |c, i| c * (n - f64::from(i)) / f64::from(i + 1));
            [j, c * a.powf(n - j) * b.powf(j)]
        })
        .collect();
    Plot {
        x: Axis::new("j, the y's in a term", -0.5, MOST as f64 - 0.5),
        y: Axis::fit("term", law.iter().map(|p| p[1])),
        series: vec![
            Series::measured("each term", Trace::Bars, pts, ink::VIOLET),
            Series::theory("by hand", Trace::Dots, law),
        ],
    }
}

fn bin_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let total = run.get("(x + y)^n").max(1e-9);
    let unit = 0.6 / total as f32;
    algebra::places(
        run,
        &[
            TERM.at([LEFT + 0.03, FLOOR - 0.02]),
            C.at([LEFT + 0.03, FLOOR + 0.045]),
            ADDED.at([1.15, FLOOR - unit * total as f32 / 2.]),
            WHOLE.at([1.35, FLOOR - unit * total as f32 / 2.]),
        ],
    )
}

pub static BINOMIAL_THEOREM_SPEC: Spec = Spec::new(
    binomial_theorem_form,
    bin_rows,
    bin_draw,
    bin_plot,
    bin_places,
);

pub const BINOMIAL_THEOREM: Lens = Lens {
    formula: Some("binomial-theorem"),
    params: BIN_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("binomial-theorem", |_| {
        formed(&BINOMIAL_THEOREM_SPEC, BIN_PARAMS)
    })
};
