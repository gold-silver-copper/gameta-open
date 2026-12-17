use super::{Frame, cosine, long_squared, pure, sine};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::math::number::formed;
use crate::units::{Pure, Radian};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::{PI, TAU};

const FIRST: Slider<Radian> = Slider::new(0, Range::new("first angle", 0., PI, 0.6).sym("α"));
const SECOND: Slider<Radian> = Slider::new(1, Range::new("second angle", 0., PI, 0.8).sym("β"));

pub(crate) const ID_PARAMS: &[Param] = &[FIRST.param, SECOND.param];

const ALPHA: Letter<Radian> = Letter::new("α");
const BETA: Letter<Radian> = Letter::new("β");
const BETA_SO_FAR: Letter<Radian> = Letter::new("β so far");
const SIN_SUM: Letter<Pure> = Letter::new("sin(α + β)");
const COS_SUM: Letter<Pure> = Letter::new("cos(α + β)");
const ONE: Letter<Pure> = Letter::new("sin²α + cos²α");
const SIN_A: Letter<Pure> = Letter::new("sin α");
const COS_A: Letter<Pure> = Letter::new("cos α");
const UP1: Letter<Pure> = Letter::new("sin α cos β");
const UP2: Letter<Pure> = Letter::new("cos α sin β");
/// The circle's radius.
const UNIT: crate::units::Q<Pure> = crate::units::Q::new(1.);

/// Two turns one after the other. The point at angle a is (cos a, sin a); turned on by b it
/// lands at (cos a cos b − sin a sin b, sin a cos b + cos a sin b), the point at a + b; and
/// on the circle of radius one the right triangle under the point gives sin²a + cos²a = 1.
pub fn identities_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(FIRST, ALPHA);
    let whole = f.slider(SECOND, BETA);
    // The second turn sweeps in over the first seconds, then holds.
    let u = f.constant::<Pure>(1., "share turned");
    f.hush(u);
    let b = f.named(whole * u, BETA_SO_FAR);
    f.hush(b);
    // The cosines by the cosine's own law, the sines by the sine's (each one part).
    let ca = f.named(cosine(&f, a), COS_A);
    let cb = f.name::<Pure>(cosine(&f, b), "cos β");
    f.hush(cb);
    f.join(cb, ca);
    let sa = f.named(sine(&f, a), SIN_A);
    let sb = f.name::<Pure>(sine(&f, b), "sin β");
    f.hush(sb);
    f.join(sb, sa);
    f.named(sa * cb, UP1);
    let up2 = f.named(ca * sb, UP2);
    f.term(up2, "the turn's lift cos α sin β");
    let s = f.named(sa * cb + up2, SIN_SUM);
    let across2 = f.name::<Pure>(sa * sb, "sin α sin β");
    f.hush(across2);
    f.named(ca * cb - across2, COS_SUM);
    // On the circle of radius one, the squares on the legs of the right triangle under the
    // point, added by Pythagoras's own law.
    f.named(long_squared(&f, sa, ca), ONE);
    f.root(s);
    f.finish()
}

/// Seconds the second turn takes to sweep in.
const SWEEP: f64 = 3.;

/// The sum's sine and cosine against the point at α + β found apart; sin²α + cos²α against
/// 1, the squares on the legs of the right triangle under the point.
fn id_rows(run: &Run) -> Vec<Observable> {
    let (a, b) = (run.slider(FIRST).value(), run.q(BETA_SO_FAR).value());
    // The point at a + b found apart: a + b turned in many small steps of a rotation.
    let n = 2000;
    let (dc, ds) = ((a + b) / f64::from(n)).sin_cos();
    let mut p = [1., 0.];
    for _ in 0..n {
        p = [p[0] * ds - p[1] * dc, p[0] * dc + p[1] * ds];
    }
    vec![
        Row::new("sin α cos β + cos α sin β", run.q(SIN_SUM))
            .against(pure(p[1]))
            .row(),
        Row::new("cos α cos β − sin α sin β", run.q(COS_SUM))
            .against(pure(p[0]))
            .row(),
        Row::new("sin²α + cos²α", run.q(ONE)).against(UNIT).row(),
    ]
}

const BOX: ([f32; 2], [f32; 2]) = ([0.35, 0.08], [1.25, 0.92]);

fn frame() -> Frame {
    Frame::fit(&[[-1.25, -1.25], [1.25, 1.25]], BOX)
}

fn id_draw(run: &Run, stage: &mut Stage) {
    let fr = frame();
    let o = fr.at([0., 0.]);
    fr.axes(stage, [1.2, 1.2], 0.0015, ink::DIM, 0.9);
    stage.ring(o, fr.len(1.), 0.002, ink::WALL, 0.9, 0.);
    let (ca, sa) = (run.get("cos α"), run.get("sin α"));
    let (s, c) = (run.get("sin(α + β)"), run.get("cos(α + β)"));
    let pa = fr.at([ca, sa]);
    // The first turn, and its right triangle with legs cos a and sin a.
    stage.line(o, pa, 0.0035, ink::COOL, 1., 0.4);
    stage.line(fr.at([ca, 0.]), pa, 0.002, ink::COOL, 0.6, 0.);
    stage.line(o, fr.at([ca, 0.]), 0.002, ink::COOL, 0.6, 0.);
    stage.disc(pa, 0.01, ink::COOL, 1., 0.6);
    // The second turn, on from the first: the point the form gives for a + b.
    let pab = fr.at([c, s]);
    let (a, b) = (run.slider(FIRST).value(), run.get("β so far"));
    stage.path(&fr.arc(0.35, a, b), 0.002, ink::GOLD, 0.8, 0.);
    stage.line(o, pab, 0.0035, ink::GOLD, 1., 0.5);
    stage.disc(pab, 0.012, ink::GOLD, 1., 0.8);
    // Its height built of two pieces stacked: sin a cos b, then cos a sin b.
    let (u1, u2) = (run.get("sin α cos β"), run.get("cos α sin β"));
    let x = c;
    stage.line(fr.at([x, 0.]), fr.at([x, u1]), 0.005, ink::GREEN, 1., 0.4);
    stage.line(
        fr.at([x, u1]),
        fr.at([x, u1 + u2]),
        0.005,
        ink::PINK,
        1.,
        0.4,
    );
    stage.tag([pab[0], pab[1] - 0.035], "α + β", ink::GOLD, Anchor::Middle);
    stage.tag([pa[0], pa[1] - 0.03], "α", ink::COOL, Anchor::Middle);
}

fn id_plot(run: &Run) -> Plot {
    let a = run.slider(FIRST).value();
    let b = run.get("β so far");
    let law = crate::curve(0., TAU, 160, |x| (a + x).sin());
    Plot {
        x: Axis::new("second angle β", 0., TAU).word("rad"),
        y: Axis::new("sin(α + β)", -1.15, 1.15),
        series: vec![
            Series::theory("sin(α + β)", Trace::Line, law),
            Series::measured(
                "sin α cos β + cos α sin β",
                Trace::Dots,
                vec![[b, run.get("sin(α + β)")]],
                ink::GOLD,
            ),
        ],
    }
}

fn id_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame();
    let (ca, sa) = (run.get("cos α"), run.get("sin α"));
    let (s, c) = (run.get("sin(α + β)"), run.get("cos(α + β)"));
    let (u1, u2) = (run.get("sin α cos β"), run.get("cos α sin β"));
    algebra::places(
        run,
        &[
            SIN_A.at(fr.at([ca, sa / 2.])),
            COS_A.at(fr.at([ca / 2., 0.])),
            UP1.at(fr.at([c, u1 / 2.])),
            UP2.at(fr.at([c, u1 + u2 / 2.])),
            SIN_SUM.at(fr.at([c, s])),
            COS_SUM.at(fr.at([c / 2., 0.])),
            ONE.at(fr.at([ca / 2., sa / 2.])),
        ],
    )
}

pub static IDENTITIES_SPEC: Spec = Spec {
    after: Some(|run| run.set_const("share turned", (run.t() / SWEEP).clamp(0., 1.))),
    ..Spec::new(identities_form, id_rows, id_draw, id_plot, id_places)
};

pub const IDENTITIES: Lens = Lens {
    params: ID_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("identities", |_| formed(&IDENTITIES_SPEC, ID_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("identities");

/// The identities' own law, as a law called: cos(a − b) = cos a·cos b + sin a·sin b.
pub fn cos_difference(a: f64, b: f64) -> f64 {
    use crate::math::trigonometry::{cos, sin};
    LAW.gives(cos(a) * cos(b) + sin(a) * sin(b))
}

/// The identities' own law, as a part of another lens's form: 1 + cos x as the cosine of
/// half the angle squared, twice, 2·cos²(x/2), marked there as this lens.
pub fn double_angle_cos<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    x: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.entry("identities", || {
        let half = crate::math::trigonometry::cosine(b, x / b.number(2.));
        let d = b.number(2.) * crate::math::number::squared(b, half);
        b.mark(
            d,
            "the half angle's cosine squared, twice",
            0.,
            Some("identities"),
        );
        d
    })
}

/// The identities' own law, as a part of another lens's form: an angle's sine from its
/// cosine, √(1 − cos²) by sin² + cos² = 1 (for an angle of a triangle, its sine above 0),
/// marked there as this lens.
pub fn sine_from_cos<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    cos: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    use crate::math::number::{square_root, squared};
    b.part("identities", "the sine from the cosine", 0., || {
        square_root(b, b.number(1.) - squared(b, cos))
    })
}

/// The addition rule, the identities' own law, as a part of another lens's form: sin(a + b)
/// from the sines and cosines of a and b, sin a·cos b + cos a·sin b, marked there as this
/// lens.
pub fn sine_of_sum<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    [sin_a, cos_a]: [crate::algebra::N<'b, crate::units::One>; 2],
    [sin_b, cos_b]: [crate::algebra::N<'b, crate::units::One>; 2],
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("identities", "the sine of the sum", 0., || {
        sin_a * cos_b + cos_a * sin_b
    })
}

/// The difference formula, the identities' own law, as a part of another lens's form:
/// cos(a − b) from the sines and cosines of a and b, cos a·cos b + sin a·sin b, marked there
/// as this lens.
pub fn cos_of_difference<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    [sin_a, cos_a]: [crate::algebra::N<'b, crate::units::One>; 2],
    [sin_b, cos_b]: [crate::algebra::N<'b, crate::units::One>; 2],
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("identities", "the cosine of the difference", 0., || {
        cos_a * cos_b + sin_a * sin_b
    })
}

/// [`double_angle_cos`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    double_angle_cos(&b, b.number(0.5));
    pythagorean(&b, b.number(0.5));
    sine_from_cos(&b, b.number(0.5));
    let (h, half) = (b.number(0.6), b.number(0.8));
    sine_of_sum(&b, [h, half], [half, h]);
    cos_of_difference(&b, [h, half], [half, h]);
    b.finish()
}

/// The sum formula, as a law called: sin a + sin b as 2·sin((a + b)/2)·cos((a − b)/2), its two
/// factors [2·sin((a + b)/2), cos((a − b)/2)].
pub fn sin_sum(a: f64, b: f64) -> [f64; 2] {
    use crate::math::trigonometry::{cos, sin};
    LAW.gives([2. * sin((a + b) / 2.), cos((a - b) / 2.)])
}

/// The identities' own law, as a part of another lens's form: cos²θ + sin²θ, by the cosine's,
/// the sine's and the power's own laws, marked there as this lens.
pub fn pythagorean<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    theta: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    use crate::math::number::squared;
    use crate::math::trigonometry::{cosine, sine};
    b.part("identities", "cos² + sin²", 0., || {
        squared(b, cosine(b, theta)) + squared(b, sine(b, theta))
    })
}
