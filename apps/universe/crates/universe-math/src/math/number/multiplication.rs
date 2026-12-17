use super::{clock, count_on, counted_on, formed, once_made, steps, whole};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::units::count::{Pieces, Rows};
use crate::units::{One, Product, Pure, Q, Times, Unit, With};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the pieces added each row, and how many rows.
const EACH: Slider<Pieces> =
    Slider::new(0, Range::new("in each row", 1., 10., 4.).whole().sym("a"));
const ROWS: Slider<Rows> = Slider::new(1, Range::new("rows", 1., 10., 3.).whole().sym("b"));

pub(crate) const MUL_PARAMS: &[Param] = &[EACH.param, ROWS.param];

/// The letters of the form, each with the unit it is read in.
const A: Letter<Pieces> = Letter::new("a");
const N: Letter<Rows> = Letter::new("n");
const XN: Letter<Pieces> = Letter::new("x(n)");
const NEXT: Letter<Pieces> = Letter::new("x(n+1)");
const TOTAL: Letter<Pieces> = Letter::new("total");

/// Multiplication as a form: a·b is a added again b times, x(n+1) = x(n) + a from 0, each a
/// added by counting on (addition's own law), n going up to b.
pub fn multiplication_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.constant_as(0., N);
    let a = b.slider(EACH, A);
    let (next, total) = again(&b, a, n, XN, |x, a| count_on(&b, x, a));
    b.named(next, NEXT);
    let total = b.named(total, TOTAL);
    b.root(total);
    b.finish()
}

/// `a` added again `k` times from 0, x(n+1) = `add`(x(n), a), each step's x read as `step`:
/// the step and the total.
fn again<'b, T: Unit, U: Unit<D = One>>(
    b: &'b Build<T>,
    a: N<'b, One>,
    k: N<'b, One>,
    step: Letter<U>,
    add: impl FnOnce(N<'b, One>, N<'b, One>) -> N<'b, One>,
) -> (N<'b, One>, N<'b, One>) {
    let xn = b.prev(step);
    let next = add(xn, a);
    (next, b.iterate(k, next, b.number(0.)))
}

/// Multiplication's own law, as a part of another lens's form: `a` added again `k` times (a
/// whole number) from 0, marked there as this lens (taken away, it is 0). Each adding of `a`
/// is the processor's: `a` may be any number, not a count to count on by. Inside another
/// iteration's step, `a` is not that step's x(n) (a step reads only its own x(n)); `k` may be.
pub fn times<'b, T: Unit>(b: &'b Build<T>, a: N<'b, One>, k: N<'b, One>) -> N<'b, One> {
    let x = b.part("multiplication", "added again", 0., || {
        again(b, a, k, Letter::<Pure>::new("x(n)"), |x, a| x + a).1
    });
    b.write_as(x, algebra::Op::Product, &[a.id, k.id]);
    x
}

/// Multiplication's own law on real quantities, as a part of another lens's form: `x` times
/// `y`, of any two dimensions (a mass times an acceleration is a force), marked there as this
/// lens (taken away, it is 0). For a whole `y` it is [`times`]'s answer, `x` added again.
pub fn times_in<'b, T: Unit, A, B>(
    b: &'b Build<T>,
    x: N<'b, A>,
    y: N<'b, B>,
) -> N<'b, <A as Times<B>>::Out>
where
    A: Times<B>,
{
    b.part("multiplication", "the product", 0., || b.mul(x, y))
}

/// [`times`] and [`times_in`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    times(&b, b.number(3.), b.number(4.));
    times_in(&b, b.number(3.), b.number(4.));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("multiplication");

/// Multiplication's own law, as a law called: `a` (a whole number) added again `k` times
/// from 0, each by counting on (addition's own law).
pub fn times_of(a: u32, k: u32) -> f64 {
    LAW.gives((0..k).fold(0., |x, _| counted_on(x, a)))
}

/// Multiplication's own law on real quantities, as a law called: `a` times `b`, its unit the
/// product of theirs (checked by the compiler). For whole numbers it is [`times_of`].
pub fn product<U: Unit, V: Unit>(a: Q<U>, b: Q<V>) -> Q<Product<U, V>>
where
    U::D: Times<V::D>,
    U::K: With<V::K>,
{
    LAW.gives(a * b)
}

/// The total as adding a each row has made it so far, against the law's a·b: the two meet
/// when the last row is added.
fn mul_rows(run: &Run) -> Vec<Observable> {
    let (a, b, n) = (run.slider(EACH), run.slider(ROWS), run.q(N));
    vec![
        once_made(
            Row::new("total so far", run.q(TOTAL))
                .against((a * b).to())
                .row(),
            run,
            N.name,
            b.value(),
        ),
        Row::new("rows added", n).row(),
    ]
}

/// Dot `i` of row `r`.
fn dot(i: usize, r: usize) -> [f32; 2] {
    [0.3 + i as f32 * 0.075, 0.2 + r as f32 * 0.072]
}

/// Each row's term as the form added it, and the total after each row, from the run's
/// history.
fn mul_terms(run: &Run) -> Vec<(f64, f64)> {
    let mut before = 0.;
    steps(run)
        .into_iter()
        .filter(|[k, _]| *k >= 1.)
        .map(|[_, total]| {
            let term = total - before;
            before = total;
            (term, total)
        })
        .collect()
}

fn mul_draw(run: &Run, stage: &mut Stage) {
    let a = whole(run.get_param(0), 10);
    let b = whole(run.get_param(1), 10);
    let terms = mul_terms(run);
    for r in 0..b {
        let added = terms.get(r);
        for i in 0..a {
            let p = dot(i, r);
            match added {
                Some((v, _)) if (i as f64) < *v - 0.5 => {
                    let newest = r + 1 == terms.len();
                    stage.disc(p, 0.022, ink::VIOLET, 0.95, if newest { 0.9 } else { 0.3 });
                }
                _ => stage.ring(p, 0.022, 0.003, ink::DIM, 0.7, 0.),
            }
        }
        if let Some((_, total)) = added {
            stage.tag(
                [dot(a, r)[0] + 0.02, dot(a, r)[1] + 0.012],
                format!("{total}"),
                ink::INK,
                Anchor::Start,
            );
        }
    }
}

fn mul_plot(run: &Run) -> Plot {
    let (a, b) = (run.get_param(0), run.get_param(1));
    Plot {
        x: Axis::new("rows added", 0., b + 0.5),
        y: Axis::new("total", 0., a * b * 1.1 + 1.),
        series: vec![
            Series::measured("total", Trace::Dots, steps(run), ink::VIOLET),
            Series::theory("a times the rows", Trace::Line, vec![[0., 0.], [b, a * b]]),
        ],
    }
}

fn mul_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let a = whole(run.get_param(0), 10);
    let n = whole(run.get("n"), 10);
    let row = n.saturating_sub(1);
    algebra::places(
        run,
        &[
            A.at(dot(a / 2, row)),
            TOTAL.at([dot(a, row)[0] + 0.08, dot(a, row)[1]]),
            N.at(dot(0, row)),
        ],
    )
}

pub static MULTIPLICATION_SPEC: Spec = Spec {
    after: Some(|run| clock(run, run.slider(ROWS).value())),
    ..Spec::new(
        multiplication_form,
        mul_rows,
        mul_draw,
        mul_plot,
        mul_places,
    )
};

pub const MULTIPLICATION: Lens = Lens {
    params: MUL_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Add again"),
    ..crate::math::spine::lens_of("multiplication", |_| {
        formed(&MULTIPLICATION_SPEC, MUL_PARAMS)
    })
};
