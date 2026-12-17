use super::{caption, clock_by, closes_in, formed, given, steps_by, to_the, to_the_real, whole};
use crate::algebra::{self, Build, Form, Letter, N, Op, Run, Spec};
use crate::units::count::Steps;
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the number, the power its root undoes, and how many steps.
const NUMBER: Slider<Pure> = Slider::new(0, Range::new("number", 2., 60., 10.).sym("a"));
const UNDONE: Slider<Pure> =
    Slider::new(1, Range::new("power undone", 2., 3., 2.).whole().sym("n"));
const STEPS: Slider<Steps> = Slider::new(2, Range::new("steps", 1., 8., 6.).whole());

pub(crate) const ROOT_PARAMS: &[Param] = &[NUMBER.param, UNDONE.param, STEPS.param];

/// The letters of the form: the steps taken are k (n is the power undone, as the law writes it).
const A: Letter<Pure> = Letter::new("a");
const M: Letter<Pure> = Letter::new("n");
const K: Letter<Steps> = Letter::new("k");
const XN: Letter<Pure> = Letter::new("x(k)");
const XP: Letter<Pure> = Letter::new("x(k)^(n−1)");
const OTHER: Letter<Pure> = Letter::new("a/x(k)^(n−1)");
const NEXT: Letter<Pure> = Letter::new("x(k+1)");
const R: Letter<Pure> = Letter::new("r");
const BACK: Letter<Pure> = Letter::new("r^n");

/// A root as a form: the number r whose n-th power is a, closed in on by steps. A block of
/// size a with n − 1 sides x(k) has its last side a/x(k)^(n−1); the next x is the mean of all n
/// sides, x(k+1) = ((n − 1)·x(k) + a/x(k)^(n−1))/n; the sides come equal at the root.
pub fn roots_form() -> Form {
    let f = Build::<Pure>::new();
    let s = f.slider(NUMBER, A);
    let m = f.slider(UNDONE, M);
    let n = f.constant_as(0., K);
    let [xp, other, next, r] = closing_in(&f, s, m, n);
    f.named(xp, XP);
    let other = f.named(other, OTHER);
    f.term(other, "the last side, a/x(k)^(n−1)");
    f.named(next, NEXT);
    let r = f.named(r, R);
    // r to the n by the power's own law, one part with the power inside each step.
    let back = f.named(to_the(&f, r, m), BACK);
    f.join(back, xp);
    f.root(r);
    f.finish()
}

/// The n-th root of `a` after `k` steps, worked apart from the form: from (1 + (a − 1)/n), each
/// step ((n − 1)·x + a/xⁿ⁻¹)/n.
fn stepped_apart(a: f64, n: f64, k: usize) -> f64 {
    (0..k).fold(1. + (a - 1.) / n, |x, _| {
        ((n - 1.) * x + a / x.powf(n - 1.)) / n
    })
}

/// The n-th root of `a` closed in on, `count` steps from a start too big ((1 + (a − 1)/n)^n is
/// at least a): x(k)^(n−1), the last side a/x(k)^(n−1), the next x, and where the steps end.
fn closing_in<'b, T: crate::units::Unit>(
    f: &'b Build<T>,
    a: N<'b, One>,
    m: N<'b, One>,
    count: N<'b, One>,
) -> [N<'b, One>; 4] {
    let one = f.number(1.);
    let start = one + (a - one) / m;
    let xn = f.prev(XN);
    let less = m - one;
    let xp = to_the_real(f, xn, less);
    let other = a / xp;
    let next = (less * xn + other) / m;
    [xp, other, next, f.iterate(count, next, start)]
}

/// The root's own law, as a part of another lens's form: the `m`-th root of `a` (a > 0)
/// closed in on by `count` steps, marked there as this lens.
pub fn root<'b, T: crate::units::Unit>(
    f: &'b Build<T>,
    a: N<'b, One>,
    m: N<'b, One>,
    count: N<'b, One>,
) -> N<'b, One> {
    f.entry("roots", || {
        let [.., r] = closing_in(f, a, m, count);
        f.mark(r, "the root, closed in on", 0., Some("roots"));
        let square = f.with(|form| {
            matches!(form.nodes.get(m.id).map(|n| n.op), Some(algebra::Op::Const(c)) if c == 2.)
        });
        if square {
            f.write_as(r, algebra::Op::Sqrt, &[a.id]);
        }
        r
    })
}

/// [`root`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    let (a, m, count) = (f.number(9.), f.number(2.), f.number(20.));
    root(&f, a, m, count);
    square_root(&f, a);
    f.finish()
}

/// The two sides of the block the k-th step is taken from, from the form (its count set to
/// `k`, k ≥ 1): its last side a/x^(n−1) below the root and its x above.
fn sides_at(run: &Run, k: f64) -> (f64, f64) {
    let mut f = run.form.clone();
    if let Some(node) = f.named("k").and_then(|i| f.nodes.get_mut(i)) {
        node.op = Op::Const(k);
    }
    let v = f.eval(&run.at_here(&[], [0.; 3]));
    let read = |name: &str| f.named(name).and_then(|i| v.get(i).copied());
    (
        read("a/x(k)^(n−1)").unwrap_or(f64::NAN),
        read("x(k)").unwrap_or(f64::NAN),
    )
}

/// The steps as they close in, against the root: r against a^(1/n), and r to the n against a;
/// and the one real number the steps taken so far close in on (the real numbers' own law),
/// against a^(1/n): they meet once the steps stop changing it.
fn root_rows(run: &Run) -> Vec<Observable> {
    let (s, m) = (run.slider(NUMBER), run.slider(UNDONE));
    let root = given::<Pure>(s.value().powf(1. / m.value()));
    // After k steps r is the k-th step worked apart (where the sides close is the root's row).
    let k = run.q(K).value().round().max(0.) as usize;
    let r = stepped_apart(s.value(), m.value(), k);
    let mut out = vec![
        Row::new("r to the n", run.q(BACK))
            .against(given(r.powf(m.value())))
            .row(),
        Row::new("r", run.q(R)).against(given(r)).row(),
        Row::new("steps taken", run.q(K)).row(),
        Row::new("the last side", run.q(OTHER)).row(),
    ];
    // The two sides of each step so far, x(k) above and a/x(k)^(n−1) below, bracket the
    // root: where they close (the real numbers' own law, a theorem), against a^(1/n).
    let so_far = run.q(K).value().round().max(0.) as usize;
    let (lower, upper): (Vec<f64>, Vec<f64>) =
        (1..=so_far).map(|k| sides_at(run, k as f64)).unzip();
    out.push(match closes_in(&lower, &upper) {
        Some(v) => Row::new("where the sides close", given::<Pure>(v))
            .against(root)
            .checks("real-numbers")
            .row(),
        // None yet: waiting while the steps worked apart still move r (more than a billionth);
        // once they have stopped, the sides should have closed: none found.
        None => {
            let row = Row::new("where the sides close", given::<Pure>(0.))
                .against(root)
                .checks("real-numbers")
                .row();
            let moved = (stepped_apart(s.value(), m.value(), so_far)
                - stepped_apart(s.value(), m.value(), so_far.saturating_sub(1)))
            .abs();
            if so_far >= 2 && moved <= 1e-9 * root.value().abs().max(1.) {
                row.found_none()
            } else {
                row.waiting()
            }
        }
    });
    out
}

/// The left picture: each step's two sides on a line from 0 to s.
const X0: f32 = 0.08;
const X1: f32 = 0.78;
const LINE_Y: f32 = 0.18;

fn on(run: &Run, v: f64) -> f32 {
    let s = run.get_param(0).max(1.);
    X0 + (X1 - X0) * (v / s).clamp(0., 1.02) as f32
}

/// Each step taken so far: its x and its last side, from the form's history.
fn sides(run: &Run) -> Vec<(f64, f64)> {
    let (s, m) = (run.get_param(0), run.get_param(1));
    steps_by(run, "k")
        .into_iter()
        .map(|[_, x]| (x, s / x.powf(m - 1.)))
        .collect()
}

/// The block on the right: centre and the scale of a side.
const BLOCK: [f32; 2] = [1.2, 0.56];
const BLOCK_SIZE: f32 = 0.34;

/// An iso-drawn block with edges `a` (across), `b` (up) and `c` (into the page), as shares of
/// the drawing's size, around the centre.
fn block(stage: &mut Stage, a: f32, b: f32, c: f32, color: [f32; 3]) {
    let [cx, cy] = BLOCK;
    let o = [cx - a / 2. - c * 0.25, cy + b / 2. + c * 0.15];
    let ex = [a, 0.];
    let ey = [0., -b];
    let ez = [c * 0.5, -c * 0.3];
    let p = |u: f32, v: f32, w: f32| {
        [
            o[0] + ex[0] * u + ey[0] * v + ez[0] * w,
            o[1] + ex[1] * u + ey[1] * v + ez[1] * w,
        ]
    };
    let edges = [
        (p(0., 0., 0.), p(1., 0., 0.)),
        (p(0., 1., 0.), p(1., 1., 0.)),
        (p(0., 0., 0.), p(0., 1., 0.)),
        (p(1., 0., 0.), p(1., 1., 0.)),
        (p(0., 1., 0.), p(0., 1., 1.)),
        (p(1., 1., 0.), p(1., 1., 1.)),
        (p(1., 0., 0.), p(1., 0., 1.)),
        (p(0., 1., 1.), p(1., 1., 1.)),
        (p(1., 0., 1.), p(1., 1., 1.)),
    ];
    for (u, v) in edges {
        stage.line(u, v, 0.003, color, 0.9, 0.3);
    }
}

fn root_draw(run: &Run, stage: &mut Stage) {
    let s = run.get_param(0);
    let m = whole(run.get_param(1), 3);
    stage.line([X0, LINE_Y], [X1, LINE_Y], 0.003, ink::MUTED, 0.9, 0.);
    for (t, end) in [(0., Anchor::Start), (1., Anchor::End)] {
        stage.tag(
            [X0 + (X1 - X0) * t, LINE_Y - 0.04],
            crate::short(s * f64::from(t)),
            ink::MUTED,
            end,
        );
    }
    let all = sides(run);
    let count = all.len();
    for (i, (x, last)) in all.iter().enumerate() {
        let y = LINE_Y + 0.07 + i as f32 * 0.075;
        let newest = i + 1 == count;
        let alpha = if newest { 1. } else { 0.5 };
        let (u, v) = (on(run, x.min(*last)), on(run, x.max(*last)));
        stage.line([u, y], [v, y], 0.002, ink::DIM, alpha, 0.);
        stage.disc([on(run, *x), y], 0.012, ink::VIOLET, alpha, 0.4);
        stage.disc([on(run, *last), y], 0.012, ink::GOLD, alpha, 0.4);
        if newest {
            stage.tag(
                [on(run, x.max(*last)) + 0.025, y + 0.012],
                format!("{} and {}", crate::short(*x), crate::short(*last)),
                ink::INK,
                Anchor::Start,
            );
        }
    }
    // The newest block, its m − 1 sides x and its last side, drawn to one scale.
    let (x, last) = all.last().copied().unwrap_or((s, 1.));
    let big = x.max(last).max(1e-9);
    let (a, b) = (
        BLOCK_SIZE * (x / big) as f32,
        BLOCK_SIZE * (last / big) as f32,
    );
    if m >= 3 {
        block(stage, a, b, a, ink::GOLD);
    } else {
        let [cx, cy] = BLOCK;
        let (min, max) = ([cx - a / 2., cy - b / 2.], [cx + a / 2., cy + b / 2.]);
        stage.rect(min, max, 0.004, ink::GOLD, 0.2, 0.);
        crate::kit::outline(stage, min, max, 0.003, ink::GOLD, 0.95);
    }
    caption(
        stage,
        [BLOCK[0], 0.86],
        format!(
            "r = {}   r^m = {}",
            crate::short(run.get("r")),
            crate::short(run.get("r^n"))
        ),
        ink::INK,
        Anchor::Middle,
    );
}

fn root_plot(run: &Run) -> Plot {
    let (s, m) = (run.get_param(0), run.get_param(1));
    Plot {
        x: Axis::new("steps", 0., run.get_param(2) + 0.5),
        y: Axis::new("x", 0., s * 1.05),
        series: vec![
            Series::measured(
                "x after each step",
                Trace::Dots,
                steps_by(run, "k"),
                ink::VIOLET,
            ),
            Series::theory("the root", Trace::Level, vec![[0., s.powf(1. / m)]]),
        ],
    }
}

fn root_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let all = sides(run);
    let y = LINE_Y + 0.07 + all.len().saturating_sub(1) as f32 * 0.075;
    let (x, last) = all.last().copied().unwrap_or((1., 1.));
    algebra::places(
        run,
        &[
            NEXT.at([on(run, x), y]),
            OTHER.at([on(run, last), y]),
            R.at([BLOCK[0] - 0.12, 0.86]),
            BACK.at([BLOCK[0] + 0.1, 0.86]),
            A.at([X1, LINE_Y]),
        ],
    )
}

pub static ROOTS_SPEC: Spec = Spec {
    // A step a second.
    pace: |_| 0.5,
    after: Some(|run| clock_by(run, "k", run.slider(STEPS).value())),
    ..Spec::new(roots_form, root_rows, root_draw, root_plot, root_places)
};

pub const ROOTS: Lens = Lens {
    formula: Some("nth-root"),
    params: ROOT_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Close in again"),
    ..crate::math::spine::lens_of("roots", |_| formed(&ROOTS_SPEC, ROOT_PARAMS))
};

/// The square root's own law, as a part of another lens's form: √`x` of a quantity whose
/// unit has a square root (its dimensions halved), marked there as this lens.
pub fn square_root<'b, T: crate::units::Unit, D: crate::units::Root>(
    b: &'b Build<T>,
    x: N<'b, D>,
) -> N<'b, <D as crate::units::Root>::Out> {
    b.part("roots", "the square root", 0., || b.sqrt(x))
}

static LAW: crate::law::Law = crate::law::Law::new("roots");

/// The root's own law, as a law called: the `n`-th root of `a` (above 0), closed in on by
/// its sides made equal, x ← ((n − 1)·x + a/xⁿ⁻¹)/n, until it stops changing.
pub fn root_of(a: f64, n: u32) -> f64 {
    let m = f64::from(n.max(1));
    let mut x = 1. + (a - 1.) / m;
    for _ in 0..200 {
        let next = ((m - 1.) * x + a / x.powi(n.max(1) as i32 - 1)) / m;
        if (next - x).abs() <= 1e-15 * x.abs() {
            x = next;
            break;
        }
        x = next;
    }
    LAW.gives(x)
}

/// The square root's own law, as a law called: √`a` (a ≥ 0).
pub fn square_root_of(a: f64) -> f64 {
    LAW.gives(a.sqrt())
}
