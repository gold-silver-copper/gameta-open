use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::{Undone, solve, spread_out};
use crate::math::number::{at_x, caption, formed, given, held_on, paper};
use crate::units::{Dimension, One, Per, Pure, Times, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: each line's slope and intercept.
const M1: Slider<Pure> = Slider::new(0, Range::new("first slope", -3., 3., 1.).sym("m₁"));
const K1: Slider<Pure> = Slider::new(1, Range::new("first intercept", -5., 5., 1.).sym("k₁"));
const M2: Slider<Pure> = Slider::new(2, Range::new("second slope", -3., 3., -0.5).sym("m₂"));
const K2: Slider<Pure> = Slider::new(3, Range::new("second intercept", -5., 5., 4.).sym("k₂"));

pub(crate) const SYS_PARAMS: &[Param] = &[M1.param, K1.param, M2.param, K2.param];

/// The letters of the form.
const LM1: Letter<Pure> = Letter::new("m₁");
const LK1: Letter<Pure> = Letter::new("k₁");
const LM2: Letter<Pure> = Letter::new("m₂");
const LK2: Letter<Pure> = Letter::new("k₂");
const X: Letter<Pure> = Letter::new("x");
const Y1: Letter<Pure> = Letter::new("first line");
const Y2: Letter<Pure> = Letter::new("second line");
const DM: Letter<Pure> = Letter::new("m₁ − m₂");
const DK: Letter<Pure> = Letter::new("k₂ − k₁");
const MEET_X: Letter<Pure> = Letter::new("x where they meet");
const MEET_Y: Letter<Pure> = Letter::new("y where they meet");
const APART: Letter<Pure> = Letter::new("m₁·x − m₂·x there");

/// Two equations as a form: the lines y = m₁·x + k₁ and y = m₂·x + k₂, written
/// m·x − y = −k, and where both hold: each unknown left alone by taking one equation from the
/// other, one linear equation each (the linear equation's own law), det·x = k₁ − k₂ and
/// det·y = m₂·k₁ − m₁·k₂ with det = m₂ − m₁; and the slopes' x's at the meeting x multiplied
/// out, m₁·x − m₂·x (the expressions' own law), which is k₂ − k₁ there.
pub fn linear_system_form() -> Form {
    let f = Build::<Pure>::new();
    let m1 = f.slider(M1, LM1);
    let k1 = f.slider(K1, LK1);
    let m2 = f.slider(M2, LM2);
    let k2 = f.slider(K2, LK2);
    let x = f.named(f.axis::<Pure>(0), X);
    f.named(m1 * x + k1, Y1);
    f.named(m2 * x + k2, Y2);
    f.named(m1 - m2, DM);
    f.named(k2 - k1, DK);
    let one = f.number(-1.);
    let [xs, ys] = pair(&f, [[m1, one], [m2, one]], [-k1, -k2]);
    let xs = f.named(xs, MEET_X);
    f.named(ys, MEET_Y);
    f.named(spread_out(&f, xs, m1, -m2), APART);
    f.root(xs);
    f.finish()
}

/// The unit of what two equations solve to: r's over m's.
pub type Solved<E, D> = Undone<<E as Times<D>>::Out, <D as Times<D>>::Out>;

/// m₀₀·x + m₀₁·y = r₀ and m₁₀·x + m₁₁·y = r₁ solved: each unknown left alone by taking one
/// equation, times a number, from the other, one linear equation each (the linear
/// equation's own law): det·x = r₀·m₁₁ − r₁·m₀₁ and det·y = r₁·m₀₀ − r₀·m₁₀, det = m₀₀·m₁₁ −
/// m₀₁·m₁₀ (not 0).
fn pair<'b, T: Unit, D, E>(
    f: &'b Build<T>,
    m: [[N<'b, D>; 2]; 2],
    r: [N<'b, E>; 2],
) -> [N<'b, Solved<E, D>>; 2]
where
    D: Dimension + Times<D>,
    E: Dimension + Times<D>,
    <D as Times<D>>::Out: Dimension,
    <E as Times<D>>::Out: Dimension + Times<<One as Per<<D as Times<D>>::Out>>::Out>,
    One: Per<<D as Times<D>>::Out>,
{
    let [[a, b], [c, d]] = m;
    let [p, q] = r;
    let det = a * d - b * c;
    let zero = f.zero::<<E as Times<D>>::Out>();
    let x = solve(f, det, zero, p * d - q * b);
    let y = solve(f, det, zero, q * a - p * c);
    f.join(y, x);
    [x, y]
}

/// The linear system's own law, as a part of another lens's form: the x and y where
/// m₀₀·x + m₀₁·y = r₀ and m₁₀·x + m₁₁·y = r₁ both hold (in r's unit over m's; the m's one
/// dimension, the r's one; det = m₀₀·m₁₁ − m₀₁·m₁₀ not 0), marked there as this lens (one
/// part: taken away together).
pub fn solved_pair<'b, T: Unit, D, E>(
    f: &'b Build<T>,
    m: [[N<'b, D>; 2]; 2],
    r: [N<'b, E>; 2],
) -> [N<'b, Solved<E, D>>; 2]
where
    D: Dimension + Times<D>,
    E: Dimension + Times<D>,
    <D as Times<D>>::Out: Dimension,
    <E as Times<D>>::Out: Dimension + Times<<One as Per<<D as Times<D>>::Out>>::Out>,
    One: Per<<D as Times<D>>::Out>,
{
    f.entry("linear-system", || {
        let [x, y] = pair(f, m, r);
        f.mark(x, "both equations solved", 0., Some("linear-system"));
        f.mark(y, "both equations solved", 0., Some("linear-system"));
        f.join(y, x);
        [x, y]
    })
}

/// [`solved_pair`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    let n = |v| f.number(v);
    solved_pair(&f, [[n(1.), n(-1.)], [n(-0.5), n(-1.)]], [n(-1.), n(-4.)]);
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("linear-system");

/// The linear system's own law, as a law called: the x and y where m₀₀·x + m₀₁·y = r₀ and
/// m₁₀·x + m₁₁·y = r₁ both hold; none when there is no one answer (det = 0).
pub fn solve_pair(m: [[f64; 2]; 2], r: [f64; 2]) -> Option<[f64; 2]> {
    let [[a, b], [c, d]] = m;
    let [p, q] = r;
    let det = a * d - b * c;
    let x = (det != 0.).then_some([(p * d - q * b) / det, (q * a - p * c) / det]);
    LAW.gives(x)
}

/// Where the form's lines meet against Cramer's rule by hand, and the second line's height
/// there against the first's: both equations hold at the point.
fn sys_rows(run: &Run) -> Vec<Observable> {
    let (m1, k1, m2, k2) = (
        run.slider(M1),
        run.slider(K1),
        run.slider(M2),
        run.slider(K2),
    );
    let (x, y) = (run.q(MEET_X), run.q(MEET_Y));
    let det = m2 - m1;
    let mut out = Vec::new();
    if det.value() != 0. {
        // Cramer's rule on −m·x + y = k for both lines.
        out.push(
            Row::new("x where they meet", x)
                .against(((k1 - k2) / det).to())
                .row(),
        );
        out.push(
            Row::new("y where they meet", y)
                .against(((m2 * k1 - m1 * k2) / det).to())
                .row(),
        );
        out.push(
            Row::new("second line there", given(at_x(run, Y2.name, x.value())))
                .against(y)
                .row(),
        );
    }
    // At the meeting x the slopes' parts, multiplied out, make up the intercepts' gap.
    out.push(
        Row::new("m₁·x − m₂·x there", run.q(APART))
            .against(k2 - k1)
            .row(),
    );
    out.push(Row::new("slopes apart", run.q(DM)).row());
    out
}

const XS: (f64, f64) = (-10., 10.);
const YS: (f64, f64) = (-15., 15.);
const GRAPH: Frame = Frame::in_box([0.74, 0.14], [1.5, 0.86], XS, YS);

fn g(p: [f64; 2]) -> [f32; 2] {
    held_on(&GRAPH, p)
}

fn n(v: f64) -> String {
    crate::short(v)
}

fn sys_draw(run: &Run, stage: &mut Stage) {
    let (m1, k1, m2, k2) = (
        run.get_param(0),
        run.get_param(1),
        run.get_param(2),
        run.get_param(3),
    );
    paper(stage, &GRAPH);
    for (name, color) in [("first line", ink::VIOLET), ("second line", ink::GOLD)] {
        let pts = crate::curve(XS.0, XS.1, 40, |x| at_x(run, name, x));
        GRAPH.curve(stage, &pts, 0.003, color, 0.95);
    }
    let (x, y) = (run.get("x where they meet"), run.get("y where they meet"));
    let meet = m1 != m2;
    if meet && (XS.0..=XS.1).contains(&x) && (YS.0..=YS.1).contains(&y) {
        stage.line(g([x, y]), g([x, 0.]), 0.0015, ink::DIM, 0.8, 0.);
        stage.disc(g([x, y]), 0.014, ink::INK, 1., 0.9);
    }
    // The steps, from the form's numbers: both lines, the y's set equal, one equation left.
    let lines = [
        (format!("y = {}·x + {}", n(m1), n(k1)), ink::VIOLET),
        (format!("y = {}·x + {}", n(m2), n(k2)), ink::GOLD),
        (
            format!("{}·x + {} = {}·x + {}", n(m1), n(k1), n(m2), n(k2)),
            ink::MUTED,
        ),
        (
            format!("{}·x = {}", n(run.get("m₁ − m₂")), n(run.get("k₂ − k₁"))),
            ink::MUTED,
        ),
        (
            if meet {
                format!("x = {}, y = {}", n(x), n(y))
            } else {
                "the lines never meet".to_owned()
            },
            ink::INK,
        ),
    ];
    for (i, (text, color)) in lines.into_iter().enumerate() {
        caption(
            stage,
            [0.06, 0.2 + i as f32 * 0.14],
            text,
            color,
            Anchor::Start,
        );
    }
}

fn sys_plot(run: &Run) -> Plot {
    let first = crate::curve(XS.0, XS.1, 40, |x| at_x(run, Y1.name, x));
    let second = crate::curve(XS.0, XS.1, 40, |x| at_x(run, Y2.name, x));
    let x = run.get("x where they meet");
    let (m1, k1, m2, k2) = (
        run.get_param(0),
        run.get_param(1),
        run.get_param(2),
        run.get_param(3),
    );
    let mut series = vec![
        Series::measured("first line", Trace::Line, first, ink::VIOLET),
        Series::measured("second line", Trace::Line, second, ink::GOLD),
        Series::measured("where they meet", Trace::Rule, vec![[x, 0.]], ink::INK),
    ];
    if m1 != m2 {
        series.push(Series::theory(
            "by Cramer's rule",
            Trace::Dots,
            vec![[(k1 - k2) / (m2 - m1), (m2 * k1 - m1 * k2) / (m2 - m1)]],
        ));
    }
    Plot {
        x: Axis::new("x", XS.0, XS.1),
        y: Axis::new("y", YS.0, YS.1),
        series,
    }
}

fn sys_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x, y) = (run.get("x where they meet"), run.get("y where they meet"));
    let l = XS.0 + 2.;
    let r = XS.1 - 2.;
    algebra::places(
        run,
        &[
            Y1.at(g([l, at_x(run, Y1.name, l)])),
            Y2.at(g([r, at_x(run, Y2.name, r)])),
            DM.at([0.1, 0.62]),
            DK.at([0.3, 0.62]),
            MEET_X.at(g([x, 0.])),
            MEET_Y.at(g([x, y])),
        ],
    )
}

pub static LINEAR_SYSTEM_SPEC: Spec =
    Spec::new(linear_system_form, sys_rows, sys_draw, sys_plot, sys_places);

pub const LINEAR_SYSTEM: Lens = Lens {
    params: SYS_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("linear-system", |_| formed(&LINEAR_SYSTEM_SPEC, SYS_PARAMS))
};
