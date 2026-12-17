use super::{clock, formed, fraction_of, once_made, whole};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::units::Pure;
use crate::units::count::{Groups, Pieces};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the first and the second in a group, and how many groups.
const FIRST: Slider<Pieces> = Slider::new(
    0,
    Range::new("first in a group", 1., 6., 2.).whole().sym("a"),
);
const SECOND: Slider<Pieces> = Slider::new(
    1,
    Range::new("second in a group", 1., 6., 3.).whole().sym("b"),
);
const GROUPS: Slider<Groups> = Slider::new(2, Range::new("groups", 1., 6., 4.).whole().sym("N"));

pub(crate) const RATIO_PARAMS: &[Param] = &[FIRST.param, SECOND.param, GROUPS.param];

/// The letters of the form.
const A: Letter<Pieces> = Letter::new("a");
const B: Letter<Pieces> = Letter::new("b");
const N: Letter<Groups> = Letter::new("n");
const FIRST_ALL: Letter<Pieces> = Letter::new("first in all");
const PER: Letter<Pure> = Letter::new("b/a");
const SECOND_ALL: Letter<Pieces> = Letter::new("second in all");
const SHARE: Letter<Pure> = Letter::new("a/(a + b)");

/// A ratio as a form: groups of a of the first and b of the second, n groups so far; the first
/// in all is n·a, and the second in all is the first times b/a, so the two stay in proportion
/// however many groups are taken; and a group's share of the first, a/(a + b).
pub fn ratio_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(FIRST, A);
    let b = f.slider(SECOND, B);
    let n = f.constant_as(0., N);
    let first = f.named(n * a, FIRST_ALL);
    // The second for each one of the first: b parts of 1/a (the fractions' own law).
    let per = f.named(fraction_of(&f, b, a), PER);
    let second = f.named(first * per, SECOND_ALL);
    f.named(over(a, a + b), SHARE);
    f.root(second);
    f.finish()
}

/// `a` over `of`: how many of `of` make `a`.
fn over<'b, D>(
    a: crate::algebra::N<'b, D>,
    of: crate::algebra::N<'b, D>,
) -> crate::algebra::N<'b, crate::units::One>
where
    D: crate::units::Dimension + crate::units::Per<D, Out = crate::units::One>,
{
    a / of
}

/// The two in all as the groups are taken, against the law's N·a and N·b: they meet at the
/// last group. Once there are any, the first's share of the totals against a group's a/(a + b),
/// and the second over the first against b/a: in proportion at every group.
fn ratio_rows(run: &Run) -> Vec<Observable> {
    let (a, b, groups) = (run.slider(FIRST), run.slider(SECOND), run.slider(GROUPS));
    let (first, second) = (run.q(FIRST_ALL), run.q(SECOND_ALL));
    let mut out = vec![
        once_made(
            Row::new("second in all", second)
                .against((groups * b).to())
                .row(),
            run,
            N.name,
            groups.value(),
        ),
        once_made(
            Row::new("first in all", first)
                .against((groups * a).to())
                .row(),
            run,
            N.name,
            groups.value(),
        ),
        Row::new("groups so far", run.q(N)).row(),
    ];
    if first.value() > 0. {
        out.push(
            Row::new(
                "first's share of the whole",
                (first / (first + second)).to::<Pure>(),
            )
            .against((a / (a + b)).to())
            .row(),
        );
        out.push(
            Row::new("second over first", (second / first).to::<Pure>())
                .against((b / a).to())
                .row(),
        );
    }
    out
}

/// Group `g`'s box on the stage, of `count` boxes in a row.
fn group_box(g: usize, count: usize) -> ([f32; 2], [f32; 2]) {
    let count = count.max(1) as f32;
    let w = 1.3 / count;
    let x = 0.15 + g as f32 * w;
    ([x + 0.012, 0.16], [x + w - 0.012, 0.5])
}

/// The dot `i` of a column of `n` in a box, the column `col` of two.
fn dot(min: [f32; 2], max: [f32; 2], col: usize, i: usize) -> [f32; 2] {
    let x = min[0] + (max[0] - min[0]) * if col == 0 { 0.3 } else { 0.7 };
    [x, max[1] - 0.04 - i as f32 * 0.06]
}

const BAR_X: f32 = 0.15;
const BAR_W: f32 = 1.15;

fn ratio_draw(run: &Run, stage: &mut Stage) {
    let a = whole(run.get_param(0), 6);
    let b = whole(run.get_param(1), 6);
    let most = whole(run.get_param(2), 6);
    let n = whole(run.get("n"), most);
    for g in 0..most {
        let (min, max) = group_box(g, most);
        let taken = g < n;
        crate::kit::outline(
            stage,
            min,
            max,
            0.002,
            if taken { ink::MUTED } else { ink::WALL },
            0.8,
        );
        for i in 0..a {
            let p = dot(min, max, 0, i);
            if taken {
                stage.disc(p, 0.018, ink::GOLD, 0.95, 0.4);
            } else {
                stage.ring(p, 0.018, 0.003, ink::DIM, 0.7, 0.);
            }
        }
        for i in 0..b {
            let p = dot(min, max, 1, i);
            if taken {
                stage.disc(p, 0.018, ink::COOL, 0.95, 0.4);
            } else {
                stage.ring(p, 0.018, 0.003, ink::DIM, 0.7, 0.);
            }
        }
    }
    // The two in all as bars, from the form; the scale fits the most groups.
    let (first, second) = (run.get("first in all"), run.get("second in all"));
    let top = run.get_param(2) * run.get_param(0).max(run.get_param(1));
    let len = |v: f64| BAR_W * (v / top.max(1.)).clamp(0., 1.) as f32;
    for (y, v, c) in [(0.68, first, ink::GOLD), (0.8, second, ink::COOL)] {
        crate::kit::outline(
            stage,
            [BAR_X, y - 0.025],
            [BAR_X + BAR_W, y + 0.025],
            0.002,
            ink::WALL,
            0.8,
        );
        if v > 0. {
            stage.rect(
                [BAR_X, y - 0.025],
                [BAR_X + len(v), y + 0.025],
                0.025,
                c,
                0.9,
                0.3,
            );
        }
        stage.tag(
            [BAR_X + len(v) + 0.02, y + 0.012],
            crate::short(v),
            ink::INK,
            Anchor::Start,
        );
    }
    stage.tag(
        [BAR_X, 0.59],
        format!(
            "{a} : {b}  =  {} : {}",
            crate::short(first),
            crate::short(second)
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn ratio_plot(run: &Run) -> Plot {
    let (a, b, most) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let n = whole(run.get("n"), 6);
    // Each group taken so far: (first in all, second in all), from the form's history.
    let pts: Vec<[f64; 2]> = super::steps(run)
        .into_iter()
        .take(n + 1)
        .map(|[k, v]| [k * a, v])
        .collect();
    Plot {
        x: Axis::new("first in all", 0., most * a + 1.),
        y: Axis::new("second in all", 0., most * b + 1.),
        series: vec![
            Series::measured("each group", Trace::Dots, pts, ink::COOL),
            Series::theory(
                "b/a of the first",
                Trace::Line,
                vec![[0., 0.], [most * a, most * b]],
            ),
        ],
    }
}

fn ratio_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let most = whole(run.get_param(2), 6);
    let (min, max) = group_box(0, most);
    let (first, second) = (run.get("first in all"), run.get("second in all"));
    let top = run.get_param(2) * run.get_param(0).max(run.get_param(1));
    let len = |v: f64| BAR_W * (v / top.max(1.)).clamp(0., 1.) as f32;
    algebra::places(
        run,
        &[
            A.at(dot(min, max, 0, 0)),
            B.at(dot(min, max, 1, 0)),
            PER.at([(min[0] + max[0]) / 2., min[1] + 0.03]),
            FIRST_ALL.at([BAR_X + len(first) / 2., 0.68]),
            SECOND_ALL.at([BAR_X + len(second) / 2., 0.8]),
            N.at([max[0], max[1]]),
        ],
    )
}

pub static RATIO_SPEC: Spec = Spec {
    // A group a second.
    pace: |_| 0.5,
    after: Some(|run| clock(run, run.slider(GROUPS).value())),
    ..Spec::new(ratio_form, ratio_rows, ratio_draw, ratio_plot, ratio_places)
};

pub const RATIO: Lens = Lens {
    params: RATIO_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Group again"),
    ..crate::math::spine::lens_of("ratio", |_| formed(&RATIO_SPEC, RATIO_PARAMS))
};

/// The ratio's own law, as a part of another lens's form: how many of `of` make `a`, a/b
/// of two quantities of one kind, a pure number, marked there as this lens.
pub fn ratio_of<
    'b,
    T: crate::units::Unit,
    D: crate::units::Dimension + crate::units::Per<D, Out = crate::units::One>,
>(
    b: &'b Build<T>,
    a: crate::algebra::N<'b, D>,
    of: crate::algebra::N<'b, D>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("ratio", "the one over the other", 1., || over(a, of))
}

static LAW: crate::law::Law = crate::law::Law::new("ratio");

/// The ratio's own law, as a law called: `a` over `of`, two quantities of one kind.
pub fn ratio(a: f64, of: f64) -> f64 {
    LAW.gives(a / of)
}

/// [`ratio_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    ratio_of(&b, b.number(3.), b.number(4.));
    b.finish()
}
