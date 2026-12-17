use super::{caption, clock, formed, given, negative_of, once_made, steps, times, whole};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::units::count::{Groups, Pieces};
use crate::units::{Dimension, One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the dots shared, and the dots in each group.
const SHARED: Slider<Pieces> = Slider::new(
    0,
    Range::new("number shared", 1., 40., 23.).whole().sym("a"),
);
const EACH: Slider<Pieces> =
    Slider::new(1, Range::new("in each group", 1., 9., 5.).whole().sym("b"));

pub(crate) const DIV_PARAMS: &[Param] = &[SHARED.param, EACH.param];

/// The letters of the form.
const A: Letter<Pieces> = Letter::new("a");
const B: Letter<Pieces> = Letter::new("b");
const N: Letter<Groups> = Letter::new("n");
const XN: Letter<Pieces> = Letter::new("x(n)");
const NEXT: Letter<Pieces> = Letter::new("x(n) − b");
const LEFT: Letter<Pieces> = Letter::new("left");
const Q_: Letter<Groups> = Letter::new("q");
const R: Letter<Pieces> = Letter::new("r");
const QB: Letter<Pieces> = Letter::new("q·b");
const BACK: Letter<Pieces> = Letter::new("q·b + r");

/// The most dots drawn.
const MOST: usize = 40;

/// Division with remainder as a form: a group of b taken away again and again,
/// x(n+1) = x(n) − b from a, n going up to q, the whole part of a/b; what is left is the
/// remainder r = a mod b, less than b; and q·b + r gives a back.
pub fn division_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(SHARED, A);
    let b = f.slider(EACH, B);
    let n = f.constant_as(0., N);
    let xn = f.prev(XN);
    let next = f.named(xn + negative_of(&f, b), NEXT);
    let left = f.named(f.iterate(n, next, a), LEFT);
    let q = f.named(whole_times(&f, a, b), Q_);
    let r = f.named(left_over(&f, a, b), R);
    let qb = f.named(times(&f, b, q), QB);
    f.named(qb + r, BACK);
    f.root(left);
    f.finish()
}

/// How many whole times `d` goes into `a`: the whole part of a/d.
fn whole_times<'b, T: Unit>(f: &'b Build<T>, a: N<'b, One>, d: N<'b, One>) -> N<'b, One> {
    f.floor(a / d)
}

/// What is left of `a` when every whole `d` is taken away: a mod d, in a's unit.
fn left_over<'b, T: Unit, D: Dimension>(f: &'b Build<T>, a: N<'b, D>, d: N<'b, D>) -> N<'b, D> {
    f.remainder(a, d)
}

/// Division's own law, as a part of another lens's form: how many whole times `d` goes into
/// `a`, marked there as this lens (taken away, it is 0).
pub fn quotient_of<'b, T: Unit>(f: &'b Build<T>, a: N<'b, One>, d: N<'b, One>) -> N<'b, One> {
    f.part("division", "the whole times", 0., || whole_times(f, a, d))
}

/// Division's own law, as a part of another lens's form: what dividing `a` by `d` leaves,
/// a mod d, in a's unit, marked there as this lens (taken away, it is 0).
pub fn remainder_of<'b, T: Unit, D: Dimension>(
    f: &'b Build<T>,
    a: N<'b, D>,
    d: N<'b, D>,
) -> N<'b, D> {
    f.part("division", "what is left", 0., || left_over(f, a, d))
}

/// Division's own law, as a part of another lens's form: the whole part of `x`, how many
/// whole times 1 goes into it, marked there as this lens (taken away, it is 0).
pub fn floor_of<'b, T: Unit>(f: &'b Build<T>, x: N<'b, One>) -> N<'b, One> {
    f.part("division", "the whole part", 0., || {
        whole_times(f, x, f.number(1.))
    })
}

/// [`quotient_of`], [`remainder_of`] and [`floor_of`], called once each
/// ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    let (a, d) = (f.number(23.), f.number(5.));
    quotient_of(&f, a, d);
    remainder_of(&f, a, d);
    floor_of(&f, f.number(2.5));
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("division");

/// Division's own law, as a law called: the whole part of `x`, the most whole times 1 goes
/// into it (⌊x⌋).
pub fn floor(x: f64) -> f64 {
    LAW.gives(x.floor())
}

/// Division's own law, as a law called: how many whole times `d` goes into `a` and what is
/// left, (q, r) with a = q·d + r and 0 ≤ r < |d| (whole numbers, d not 0).
pub fn divided(a: i64, d: i64) -> (f64, f64) {
    let d = if d == 0 { 1 } else { d };
    let (q, r) = (a.div_euclid(d), a.rem_euclid(d));
    LAW.gives((q as f64, r as f64))
}

/// What is left as the groups are taken away, against the remainder worked out by hand: the
/// two meet when the last whole group is gone; a = q·b + r, the division's own statement.
fn div_rows(run: &Run) -> Vec<Observable> {
    let (a, b) = (run.slider(SHARED), run.slider(EACH));
    // Whole numbers apart from the form: Rust's own division and remainder.
    let (ai, bi) = (a.value() as i64, (b.value() as i64).max(1));
    let r = given::<Pieces>((ai % bi) as f64);
    vec![
        once_made(
            Row::new("left to share", run.q(LEFT)).against(r).row(),
            run,
            N.name,
            run.q(Q_).value(),
        ),
        Row::new("q", run.q(Q_)).row(),
        Row::new("r", run.q(R)).row(),
        Row::new("q·b + r", run.q(BACK)).against(a).row(),
        Row::new("groups taken", run.q(N)).row(),
    ]
}

/// Dot `i` of rows of b.
fn dot(run: &Run, i: usize) -> [f32; 2] {
    let b = whole(run.get_param(1), 9).max(1);
    let rows = whole(run.get_param(0), MOST).div_ceil(b).max(1);
    let gap = (0.6 / rows.max(5) as f32).min(0.11);
    [0.3 + (i % b) as f32 * gap, 0.2 + (i / b) as f32 * gap]
}

fn div_draw(run: &Run, stage: &mut Stage) {
    let a = whole(run.get_param(0), MOST);
    let b = whole(run.get_param(1), 9).max(1);
    let n = whole(run.get("n"), MOST);
    let left = whole(run.get("left"), MOST);
    let gap = (dot(run, b)[1] - dot(run, 0)[1]).max(0.01);
    let r = gap * 0.32;
    // The groups taken so far, from the top, each row outlined; what is left still to share.
    for i in 0..a {
        let row = i / b;
        let p = dot(run, i);
        let taken = row < n;
        let leftover = i >= a - left && row >= a / b;
        let color = if taken {
            ink::VIOLET
        } else if leftover {
            ink::GOLD
        } else {
            ink::MUTED
        };
        stage.disc(
            p,
            r,
            color,
            if taken { 0.9 } else { 0.7 },
            if taken { 0.3 } else { 0. },
        );
    }
    for row in 0..n.min(a / b) {
        let (p, q) = (dot(run, row * b), dot(run, row * b + b - 1));
        crate::kit::outline(
            stage,
            [p[0] - r * 1.4, p[1] - r * 1.4],
            [q[0] + r * 1.4, q[1] + r * 1.4],
            0.0015,
            ink::VIOLET,
            0.8,
        );
    }
    caption(
        stage,
        [1.0, 0.3],
        format!(
            "{} = {} × {} + {}",
            a,
            crate::short(run.get("q")),
            b,
            crate::short(run.get("r"))
        ),
        ink::INK,
        Anchor::Start,
    );
    caption(
        stage,
        [1.0, 0.4],
        format!("{n} groups taken, {left} left"),
        ink::MUTED,
        Anchor::Start,
    );
}

fn div_plot(run: &Run) -> Plot {
    let (a, b) = (run.get_param(0), run.get_param(1));
    let q = (a / b).floor();
    Plot {
        x: Axis::new("groups taken", 0., q + 0.5),
        y: Axis::new("left", 0., a + 1.),
        series: vec![
            Series::measured("left", Trace::Dots, steps(run), ink::GOLD),
            Series::theory(
                "a, less b each time",
                Trace::Line,
                vec![[0., a], [q, a - q * b]],
            ),
        ],
    }
}

fn div_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let a = whole(run.get_param(0), MOST);
    let b = whole(run.get_param(1), 9).max(1);
    let n = whole(run.get("n"), MOST);
    algebra::places(
        run,
        &[
            NEXT.at(dot(run, n.saturating_sub(1) * b)),
            LEFT.at(dot(run, a.saturating_sub(1))),
            R.at(dot(run, (a / b) * b)),
            QB.at([1.05, 0.3]),
            Q_.at([1.15, 0.3]),
            B.at(dot(run, b - 1)),
        ],
    )
}

pub static DIVISION_SPEC: Spec = Spec {
    after: Some(|run| clock(run, run.q(Q_).value())),
    ..Spec::new(division_form, div_rows, div_draw, div_plot, div_places)
};

pub const DIVISION: Lens = Lens {
    params: DIV_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Share again"),
    ..crate::math::spine::lens_of("division", |_| formed(&DIVISION_SPEC, DIV_PARAMS))
};
