use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::{solve, solved};
use crate::math::number::{formed, given, power_of, root, square_root, square_root_of, to_the};
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the three coefficients.
const QA: Slider<Pure> = Slider::new(0, Range::new("coefficient of x²", 0.25, 2., 1.).sym("a"));
const QB: Slider<Pure> = Slider::new(1, Range::new("coefficient of x", -3., 3., 1.).sym("b"));
const QC: Slider<Pure> = Slider::new(2, Range::new("constant term", -5., -0.5, -2.).sym("c"));

pub(crate) const QUAD_PARAMS: &[Param] = &[QA.param, QB.param, QC.param];

/// The letters of the form.
const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const C: Letter<Pure> = Letter::new("c");
const X: Letter<Pure> = Letter::new("x");
const X2: Letter<Pure> = Letter::new("x²");
const Y: Letter<Pure> = Letter::new("y");
const H: Letter<Pure> = Letter::new("h");
const D: Letter<Pure> = Letter::new("D");
const ROOT: Letter<Pure> = Letter::new("√D");
const DD: Letter<Pure> = Letter::new("d");
const X1: Letter<Pure> = Letter::new("x₁");
const X2R: Letter<Pure> = Letter::new("x₂");
const B2: Letter<Pure> = Letter::new("b²");

/// The steps the root of b² − 4ac is closed in on by: from at most 49 it is within a part in
/// a billion after nine.
const ROOT_STEPS: f64 = 30.;

/// The quadratic as a form: the parabola y = a·x² + b·x + c, and where it meets zero: the
/// line's answer h = −b/(2a) (where 2a·x + b = 0), and d = √(b² − 4ac)/(2a) either side.
pub fn quadratic_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(QA, A);
    let b = f.slider(QB, B);
    let c = f.slider(QC, C);
    let two = f.number(2.);
    let x = f.named(f.axis::<Pure>(0), X);
    let x2 = f.named(to_the(&f, x, two), X2);
    let y = f.named(f.sum(&[a * x2, b * x, c]), Y);
    let z = zeros(&f, a, b, c);
    // b² by the same law, taken away with x².
    f.join(z.b2, x2);
    f.named(z.b2, B2);
    f.named(z.disc, D);
    f.named(z.root, ROOT);
    f.named(z.h, H);
    f.named(z.d, DD);
    f.named(z.at[0], X1);
    f.named(z.at[1], X2R);
    f.root(y);
    f.finish()
}

/// Where a·x² + b·x + c meets zero, step by step.
struct Zeros<'b> {
    /// b², multiplied again (the power's own law).
    b2: N<'b, One>,
    /// b² − 4ac.
    disc: N<'b, One>,
    /// √(b² − 4ac), closed in on (the root's own steps).
    root: N<'b, One>,
    /// −b/(2a), where 2a·x + b = 0 (the linear equation's own law).
    h: N<'b, One>,
    /// √(b² − 4ac)/(2a), either side of h.
    d: N<'b, One>,
    /// h − d and h + d.
    at: [N<'b, One>; 2],
}

/// b², then b² − 4ac.
fn disc_of<'b, T: Unit>(
    f: &'b Build<T>,
    a: N<'b, One>,
    b: N<'b, One>,
    c: N<'b, One>,
) -> (N<'b, One>, N<'b, One>) {
    let b2 = to_the(f, b, f.number(2.));
    (b2, b2 - f.mul3(f.number(4.), a, c))
}

/// Where a·x² + b·x + c meets zero (a not 0, b² ≥ 4ac).
fn zeros<'b, T: Unit>(f: &'b Build<T>, a: N<'b, One>, b: N<'b, One>, c: N<'b, One>) -> Zeros<'b> {
    let two = f.number(2.);
    let two_a = two * a;
    let h = solve(f, two_a, b, f.number(0.));
    let (b2, disc) = disc_of(f, a, b, c);
    let root = root(f, disc, two, f.number(ROOT_STEPS));
    let d = root / two_a;
    Zeros {
        b2,
        disc,
        root,
        h,
        d,
        at: [h - d, h + d],
    }
}

/// The quadratic's own law, as a part of another lens's form: b² − 4ac, b² by the power's
/// own law, marked there as this lens.
pub fn discriminant<'b, T: Unit>(
    f: &'b Build<T>,
    a: N<'b, One>,
    b: N<'b, One>,
    c: N<'b, One>,
) -> N<'b, One> {
    f.part("quadratic", "b² − 4ac", 0., || disc_of(f, a, b, c).1)
}

/// The quadratic's own law, as a part of another lens's form: the two x where
/// a·x² + b·x + c = 0 (a not 0, b² ≥ 4ac), smaller first, h ∓ √(b² − 4ac)/|2a|, marked there
/// as this lens (one part: taken away together).
pub fn real_roots<'b, T: Unit>(
    f: &'b Build<T>,
    a: N<'b, One>,
    b: N<'b, One>,
    c: N<'b, One>,
) -> [N<'b, One>; 2] {
    f.entry("quadratic", || {
        // Either side of h by √(b² − 4ac)/|2a|, |2a| = √((2a)²) (the power's and the root's
        // own laws): the smaller first whatever a's sign.
        let z = zeros(f, a, b, c);
        let two = f.number(2.);
        let d = z.root / square_root(f, to_the(f, two * a, two));
        let [lo, hi] = [z.h - d, z.h + d];
        f.mark(lo, "where it meets zero", 0., Some("quadratic"));
        f.mark(hi, "where it meets zero", 0., Some("quadratic"));
        f.join(hi, lo);
        [lo, hi]
    })
}

/// [`discriminant`] and [`real_roots`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    let (a, b, c) = (f.number(1.), f.number(1.), f.number(-2.));
    discriminant(&f, a, b, c);
    real_roots(&f, a, b, c);
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("quadratic");

/// b² − 4ac, b² by the power's own law.
fn disc(a: f64, b: f64, c: f64) -> f64 {
    power_of(b, 2) - 4. * a * c
}

/// The quadratic's own law, as a law called: b² − 4ac.
pub fn discriminant_of(a: f64, b: f64, c: f64) -> f64 {
    LAW.gives(disc(a, b, c))
}

/// Both x where a·x² + b·x + c = 0 (a not 0), as (real, imaginary) parts, the larger real
/// part first (the positive imaginary part first when they share it): −b/(2a) and
/// ±√|b² − 4ac|/(2a) (the root's own law), across when b² ≥ 4ac, up and down when not.
/// `d` is b² − 4ac; h is where 2a·x + b = 0, by the linear equation's own law.
fn both(a: f64, b: f64, d: f64) -> [[f64; 2]; 2] {
    let h = solved(2. * a, b, 0.);
    let s = (square_root_of(d.abs()) / (2. * a)).abs();
    if d >= 0. {
        [[h + s, 0.], [h - s, 0.]]
    } else {
        [[h, s], [h, -s]]
    }
}

/// The quadratic's own law, as a law called: both roots of a·x² + b·x + c (a not 0), as
/// (real, imaginary) parts, the larger real part first.
pub fn quadratic_roots(a: f64, b: f64, c: f64) -> [[f64; 2]; 2] {
    LAW.gives(both(a, b, disc(a, b, c)))
}

/// The quadratic's own law, as a law called: the two real x where a·x² + b·x + c = 0 (a not
/// 0), the larger first; none when b² < 4ac.
pub fn real_roots_of(a: f64, b: f64, c: f64) -> Option<[f64; 2]> {
    let d = disc(a, b, c);
    let [[x1, _], [x2, _]] = both(a, b, d);
    LAW.gives((d >= 0.).then_some([x1, x2]))
}

/// The parabola's height at `x`, from the form.
fn y_at(run: &Run, x: f64) -> f64 {
    run.form
        .named("y")
        .map_or(0., |i| run.value_at(i, [x, 0., 0.]))
}

/// The parabola less its constant at each zero the form finds, against −c: there
/// a·x² + b·x + c = 0.
fn quad_rows(run: &Run) -> Vec<Observable> {
    let c = run.slider(QC);
    let at = |x: f64| given::<Pure>(y_at(run, x)) - c;
    vec![
        Row::new("a·x² + b·x at x₁", at(run.q(X1).value()))
            .against(-c)
            .row(),
        Row::new("a·x² + b·x at x₂", at(run.q(X2R).value()))
            .against(-c)
            .row(),
        Row::new("x₁", run.q(X1)).row(),
        Row::new("x₂", run.q(X2R)).row(),
        Row::new("b²", run.q(B2))
            .against(run.slider(QB) * run.slider(QB).value())
            .row(),
        Row::new("b² − 4ac", run.q(D)).row(),
    ]
}

/// The x the picture shows: around the vertex, wide enough for both roots with room either
/// side.
fn xs(run: &Run) -> (f64, f64) {
    let (h, d) = (run.get("h"), run.get("d"));
    let half = if d.is_finite() { (d * 1.8).max(3.) } else { 3. };
    let half = half.min(12.);
    let h = if h.is_finite() {
        h.clamp(-12., 12.)
    } else {
        0.
    };
    (h - half, h + half)
}

/// The y it shows: from below the vertex to the curve's height at the picture's edges, zero
/// always in view.
fn ys(run: &Run) -> (f64, f64) {
    let (x0, x1) = xs(run);
    let ends = y_at(run, x0).max(y_at(run, x1));
    let low = y_at(run, run.get("h")).min(0.);
    let top = ends.max(1.);
    let pad = (top - low) * 0.08;
    (low - pad, top + pad)
}

/// The graph paper: the window shown (found once a frame) in its box.
fn frame(run: &Run) -> Frame {
    Frame::in_box([0.3, 0.1], [1.3, 0.9], xs(run), ys(run))
}

fn quad_draw(run: &Run, stage: &mut Stage) {
    let fr = frame(run);
    fr.axes(stage);
    let pts = crate::kit::sample(fr.x.0, fr.x.1, 160, |x| y_at(run, x));
    fr.curve(stage, &pts, 0.0035, ink::VIOLET, 0.95);
    let h = run.get("h");
    // The line's answer, and d either side to the roots.
    let hp = fr.at([h, 0.]);
    stage.line(
        [hp[0], fr.max[1]],
        [hp[0], fr.min[1]],
        0.0015,
        ink::GOLD,
        0.4,
        0.,
    );
    for name in ["x₁", "x₂"] {
        let r = run.get(name);
        let on = fr.at([r, y_at(run, r)]);
        stage.line(hp, fr.at([r, 0.]), 0.003, ink::GOLD, 0.8, 0.2);
        stage.disc(on, 0.016, ink::GOLD, 1., 0.9);
        stage.tag(
            [on[0], on[1] - 0.05],
            format!("{name} = {}", crate::short(r)),
            ink::INK,
            Anchor::Middle,
        );
    }
    // A point running along the parabola from one root to the other, once.
    let (x1, x2) = (run.get("x₁"), run.get("x₂"));
    let s = (run.t() / 3.).clamp(0., 1.);
    let xr = x1 + (x2 - x1) * s;
    stage.disc(fr.at([xr, y_at(run, xr)]), 0.012, ink::INK, 1., 0.6);
}

fn quad_plot(run: &Run) -> Plot {
    let (x0, x1) = xs(run);
    let curve = crate::curve(x0, x1, 80, |x| y_at(run, x));
    Plot {
        x: Axis::new("x", x0, x1),
        y: Axis::around("y", curve.iter().map(|p| p[1])),
        series: vec![
            Series::measured("a·x² + b·x + c", Trace::Line, curve, ink::VIOLET),
            Series::theory("zero", Trace::Level, vec![[0., 0.]]),
            Series::measured(
                "roots",
                Trace::Rule,
                vec![[run.get("x₁"), 0.], [run.get("x₂"), 0.]],
                ink::GOLD,
            ),
        ],
    }
}

fn quad_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (h, x1, x2) = (run.get("h"), run.get("x₁"), run.get("x₂"));
    let vy = y_at(run, h);
    let fr = frame(run);
    let (lo, hi) = fr.x;
    let (left, right) = (lo + (hi - lo) * 0.12, hi - (hi - lo) * 0.12);
    algebra::places(
        run,
        &[
            Y.at(fr.at([left, y_at(run, left)])),
            X2.at(fr.at([right, y_at(run, right)])),
            H.at(fr.at([h, 0.])),
            D.at(fr.at([h, vy])),
            ROOT.at(fr.at([(x1 + h) / 2., vy / 2.])),
            DD.at(fr.at([(h + x2) / 2., 0.])),
            X1.at(fr.at([x1, 0.])),
            X2R.at(fr.at([x2, 0.])),
        ],
    )
}

pub static QUADRATIC_SPEC: Spec =
    Spec::new(quadratic_form, quad_rows, quad_draw, quad_plot, quad_places);

pub const QUADRATIC: Lens = Lens {
    params: QUAD_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Run along again"),
    ..crate::math::spine::lens_of("quadratic", |_| formed(&QUADRATIC_SPEC, QUAD_PARAMS))
};
