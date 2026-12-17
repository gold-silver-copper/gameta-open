use super::{Frame, angle_to, cosine, pure, sine, sine_from_cos};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::number::{formed, square_root, squared};
use crate::units::{One, Pure, Q, Radian};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::PI;

const SIDE_A: Slider<Pure> = Slider::new(0, Range::new("side a", 0.5, 3., 2.).sym("a"));
const SIDE_B: Slider<Pure> = Slider::new(1, Range::new("side b", 0.5, 3., 2.6).sym("b"));
const BETWEEN: Slider<Radian> =
    Slider::new(2, Range::new("angle between them", 0.2, 2.9, 1.).sym("γ"));

pub(crate) const TRI_PARAMS: &[Param] = &[SIDE_A.param, SIDE_B.param, BETWEEN.param];

const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const GAMMA: Letter<Radian> = Letter::new("γ");
const C: Letter<Pure> = Letter::new("c");
const ALPHA: Letter<Radian> = Letter::new("α");
const BETA: Letter<Radian> = Letter::new("β");
const SUM: Letter<Radian> = Letter::new("α + β + γ");
const A_RATIO: Letter<Pure> = Letter::new("a/sin α");
const C_RATIO: Letter<Pure> = Letter::new("c/sin γ");
const B_RATIO: Letter<Pure> = Letter::new("b/sin β");
const COS_G: Letter<Pure> = Letter::new("cos γ");
const FIX: Letter<Pure> = Letter::new("2ab·cos γ");
/// A half turn, the angles of a triangle together.
const HALF_TURN: Q<Radian> = Q::new(PI);
const RADIAN: Q<Radian> = Q::new(1.);

/// A triangle from two sides and the angle between them. The third side, Pythagoras with a
/// correction for the angle: c² = a² + b² − 2ab·cos γ. Each other angle from its cosine the
/// same way read backwards, cos α = (b² + c² − a²)/(2bc), its sine from the identity
/// sin² + cos² = 1, and the angle back from the two (the inverse tangent's own law).
pub fn triangles_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(SIDE_A, A);
    let b = f.slider(SIDE_B, B);
    let g = f.slider(BETWEEN, GAMMA);
    let two = f.number(2.);
    let cg = f.named(cosine(&f, g), COS_G);
    let fix = f.named(f.mul4(two, a, b, cg), FIX);
    f.term(fix, "the correction for the angle");
    let a2 = squared(&f, a);
    let b2 = squared(&f, b);
    f.join(b2, a2);
    let c2 = f.name::<Pure>(a2 + b2 - fix, "c²");
    let c = f.named(square_root(&f, c2), C);
    let [al, s1, p1, q1] = angle_from_sides(&f, a2, b, c);
    let [be, s2, p2, q2] = angle_from_sides(&f, b2, a, c);
    f.join(s2, s1);
    f.named(b / s2, B_RATIO);
    for sq in [p1, q1, p2, q2] {
        f.join(sq, a2);
        f.hush(sq);
    }
    for n in [a2, b2, s1, s2] {
        f.hush(n);
    }
    // The angle back of the second is the inverse tangent's, one part with the first's.
    f.join(be, al);
    let al = f.named(al, ALPHA);
    let be = f.named(be, BETA);
    f.named(f.sum(&[al, be, g]), SUM);
    let sa = sine(&f, al);
    f.named(a / sa, A_RATIO);
    let sg = sine(&f, g);
    f.join(sg, sa);
    f.hush(sa);
    f.hush(sg);
    f.named(c / sg, C_RATIO);
    f.root(c);
    f.finish()
}

/// The angle opposite the side whose square is `far`, between sides `p` and `q`, from its
/// cosine (b² + c² − a²)/(2bc), its sine by the identity and the angle back by the inverse
/// tangent: [the angle, its sine, p², q²].
fn angle_from_sides<'b>(
    f: &'b Build<Pure>,
    far: N<'b, One>,
    p: N<'b, One>,
    q: N<'b, One>,
) -> [N<'b, One>; 4] {
    let (p2, q2) = (squared(f, p), squared(f, q));
    let cos = (p2 + q2 - far) / f.mul3(f.number(2.), p, q);
    let sin = sine_from_cos(f, cos);
    [angle_to(f, sin, cos), sin, p2, q2]
}

/// The corners, y up: C at the origin, A along the axis at b, B at a out along the angle γ.
fn corners(run: &Run) -> [[f64; 2]; 3] {
    let (a, b, g) = (
        run.slider(SIDE_A).value(),
        run.slider(SIDE_B).value(),
        run.slider(BETWEEN).value(),
    );
    [[0., 0.], [b, 0.], [a * g.cos(), a * g.sin()]]
}

fn tri_rows(run: &Run) -> Vec<Observable> {
    let [_, pa, pb] = corners(run);
    // The third side measured apart: the distance between the corners A and B.
    let ab = (pa[0] - pb[0]).hypot(pa[1] - pb[1]);
    let (a, b) = (run.slider(SIDE_A).value(), run.slider(SIDE_B).value());
    vec![
        Row::new("third side c", run.q(C)).against(pure(ab)).row(),
        Row::new("α + β + γ", run.q(SUM)).against(HALF_TURN).row(),
        Row::new("a/sin α", pure(crate::math::finite(run.q(A_RATIO).value())))
            .against(pure(ab / run.slider(BETWEEN).value().sin()))
            .row(),
        Row::new("b/sin β", pure(crate::math::finite(run.q(B_RATIO).value())))
            .against(pure(ab / run.slider(BETWEEN).value().sin()))
            .row(),
        Row::new("c/sin γ", pure(crate::math::finite(run.q(C_RATIO).value())))
            .against(pure(ab / run.slider(BETWEEN).value().sin()))
            .row(),
        // Each angle from its cosine, (q² + c² − p²)/(2qc), worked apart.
        Row::new("α", run.q(ALPHA))
            .against(RADIAN * ((b * b + ab * ab - a * a) / (2. * b * ab)).acos())
            .row(),
        Row::new("β", run.q(BETA))
            .against(RADIAN * ((a * a + ab * ab - b * b) / (2. * a * ab)).acos())
            .row(),
    ]
}

const BOX: ([f32; 2], [f32; 2]) = ([0.35, 0.1], [1.25, 0.9]);

fn frame() -> Frame {
    Frame::fit(&[[-3., -0.4], [3.2, 3.2]], BOX)
}

/// An arc of radius `r` about `o` from angle `from` turning by `by`.
fn arc(fr: &Frame, o: [f64; 2], r: f64, from: f64, by: f64) -> Vec<[f32; 2]> {
    (0..=30)
        .map(|i| {
            let t = from + by * f64::from(i) / 30.;
            fr.at([o[0] + r * t.cos(), o[1] + r * t.sin()])
        })
        .collect()
}

fn tri_draw(run: &Run, stage: &mut Stage) {
    let fr = frame();
    let [pc, pa, pb] = corners(run);
    let (g, al, be) = (run.slider(BETWEEN).value(), run.get("α"), run.get("β"));
    let c = run.get("c");
    let tri: Vec<[f32; 2]> = [pc, pa, pb, pc].iter().map(|p| fr.at(*p)).collect();
    stage.path(&tri, 0.004, ink::INK, 1., 0.4);
    // The third side as the form gives it: a circle of radius c about A, through B when right.
    if c.is_finite() && c > 0. {
        let back = (pb[1] - pa[1]).atan2(pb[0] - pa[0]);
        stage.path(
            &arc(&fr, pa, c, back - 0.35, 0.7),
            0.003,
            ink::GOLD,
            0.9,
            0.4,
        );
    }
    // The angles: γ given, α and β found.
    stage.path(&arc(&fr, pc, 0.35, 0., g), 0.0025, ink::COOL, 0.9, 0.3);
    stage.path(
        &arc(&fr, pa, 0.35, PI - al, al),
        0.0025,
        ink::GREEN,
        0.9,
        0.3,
    );
    let down = (pc[1] - pb[1]).atan2(pc[0] - pb[0]);
    stage.path(&arc(&fr, pb, 0.35, down, be), 0.0025, ink::PINK, 0.9, 0.3);
    let lab = |p: [f64; 2], d: [f64; 2]| fr.at([p[0] + d[0], p[1] + d[1]]);
    stage.tag(
        lab(pc, [0.5 * (g / 2.).cos(), 0.5 * (g / 2.).sin()]),
        format!("γ = {}", crate::short(g)),
        ink::COOL,
        Anchor::Start,
    );
    stage.tag(
        lab(pa, [-0.55, 0.15]),
        format!("α = {}", crate::short(al)),
        ink::GREEN,
        Anchor::End,
    );
    stage.tag(
        lab(pb, [0., 0.2]),
        format!("β = {}", crate::short(be)),
        ink::PINK,
        Anchor::Middle,
    );
    let mid = |p: [f64; 2], q: [f64; 2]| [(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.];
    stage.tag(
        lab(mid(pc, pa), [0., -0.25]),
        format!("b = {}", crate::short(run.slider(SIDE_B).value())),
        ink::INK,
        Anchor::Middle,
    );
    stage.tag(
        lab(mid(pc, pb), [-0.15, 0.1]),
        format!("a = {}", crate::short(run.slider(SIDE_A).value())),
        ink::INK,
        Anchor::End,
    );
    stage.tag(
        lab(mid(pa, pb), [0.15, 0.1]),
        format!("c = {}", crate::short(c)),
        ink::GOLD,
        Anchor::Start,
    );
}

fn tri_plot(run: &Run) -> Plot {
    let (a, b, g) = (
        run.slider(SIDE_A).value(),
        run.slider(SIDE_B).value(),
        run.slider(BETWEEN).value(),
    );
    let law = crate::curve(0., PI, 120, |x| {
        (a * a + b * b - 2. * a * b * x.cos()).max(0.).sqrt()
    });
    Plot {
        x: Axis::new("angle between them γ", 0., PI).word("rad"),
        y: Axis::fit("third side c", law.iter().map(|p| p[1])),
        series: vec![
            Series::theory("√(a² + b² − 2ab·cos γ)", Trace::Line, law),
            Series::measured("c", Trace::Dots, vec![[g, run.get("c")]], ink::GOLD),
        ],
    }
}

fn tri_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame();
    let [pc, pa, pb] = corners(run);
    let mid = |p: [f64; 2], q: [f64; 2]| fr.at([(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.]);
    algebra::places(
        run,
        &[
            A.at(mid(pc, pb)),
            B.at(mid(pc, pa)),
            GAMMA.at(fr.at([0.3, 0.1])),
            COS_G.at(fr.at([pb[0], 0.])),
            FIX.at(fr.at([pb[0] / 2., -0.2])),
            C.at(mid(pa, pb)),
            ALPHA.at(fr.at([pa[0] - 0.35, 0.1])),
            BETA.at(fr.at([pb[0], pb[1] - 0.35])),
        ],
    )
}

pub static TRIANGLES_SPEC: Spec =
    Spec::new(triangles_form, tri_rows, tri_draw, tri_plot, tri_places);

pub const TRIANGLES: Lens = Lens {
    formula: Some("law-of-cosines"),
    params: TRI_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("triangles", |_| formed(&TRIANGLES_SPEC, TRI_PARAMS))
};
