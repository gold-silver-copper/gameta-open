//! Curl: how much a field turns about each place, ∂Q/∂x − ∂P/∂y, the flow round a small
//! square over its area; a paddle wheel there turns at half of it. A spreading part adds
//! nothing to it.

use super::plane::{
    Plane, field, field_law, joined_as_one, slopes_law, spread_and_turn, spread_and_turn_law,
};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::calculus::area_under;
use crate::math::linear::cross_of;
use crate::math::pure;
use crate::math::vector_calculus::partial_of;
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};

const WAVES_ACROSS_THE_PLANE: Slider<Pure> = Slider::new(
    0,
    Range::new("waves across the plane", 0.5, 2., 1.).sym("a"),
);
const SPREADING_PART: Slider<Pure> =
    Slider::new(1, Range::new("spreading part", 0., 1., 0.5).sym("s"));
const TURNING_PART: Slider<Pure> = Slider::new(2, Range::new("turning part", 0., 1., 0.8).sym("c"));
const THE_POINT_S_X: Slider<Pure> =
    Slider::new(3, Range::new("the point's x", -2., 2., 0.3).sym("x₁"));
const THE_POINT_S_Y: Slider<Pure> =
    Slider::new(4, Range::new("the point's y", -2., 2., -0.4).sym("y₁"));

pub const CURL_PARAMS: &[Param] = &[
    WAVES_ACROSS_THE_PLANE.param,
    SPREADING_PART.param,
    TURNING_PART.param,
    THE_POINT_S_X.param,
    THE_POINT_S_Y.param,
];

const CURL_F: Letter<Pure> = Letter::new("curl F");
const WHEEL_S_ANGLE: Letter<Pure> = Letter::new("wheel's angle");
const CURL_OVER_2: Letter<Pure> = Letter::new("curl/2");
const DQ_OVER_DX: Letter<Pure> = Letter::new("∂Q/∂x");
const DP_OVER_DY: Letter<Pure> = Letter::new("∂P/∂y");
const P: Letter<Pure> = Letter::new("P");
const Q: Letter<Pure> = Letter::new("Q");
const FLOW_ROUND: Letter<Pure> = Letter::new("flow round");
const FLOW_ROUND_PER_AREA: Letter<Pure> = Letter::new("flow round per area");
const H: Letter<Pure> = Letter::new("h");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");
/// The small square's side.
pub const LOOP: f64 = 0.2;

/// How much a field turns round a cell for each length across it, (up the right − up the
/// left)/step − (along the top − along the bottom)/step: the curl's lens and its entry both
/// compute through it.
fn turn<'b, D, L>(
    [ey_right, ey, ex_up, ex]: [crate::algebra::N<'b, D>; 4],
    step: crate::algebra::N<'b, L>,
) -> crate::algebra::N<'b, <D as crate::units::Per<L>>::Out>
where
    D: crate::units::Dimension + crate::units::Per<L>,
{
    (ey_right - ey) / step - (ex_up - ex) / step
}

/// The curl of the plane field (`p`, `q`) over the coordinates (`x`, `y`): ∂Q/∂x − ∂P/∂y (the
/// partial derivative's own law, one part). The two slopes and their difference: the curl's
/// lens and its entry both compute through it.
fn partials_crossed<'b, T: crate::units::Unit, D, X>(
    b: &'b Build<T>,
    [p, q]: [crate::algebra::N<'b, D>; 2],
    [x, y]: [crate::algebra::N<'b, X>; 2],
) -> [crate::algebra::N<'b, <D as crate::units::Per<X>>::Out>; 3]
where
    D: crate::units::Per<X>,
{
    let qx = partial_of(b, q, x);
    let py = partial_of(b, p, y);
    b.join(py, qx);
    [qx, py, qx - py]
}

/// The curl's own law, as a part of another lens's form: curl F = ∂Q/∂x − ∂P/∂y of the plane
/// field (`p`, `q`) over the coordinates (`x`, `y`), marked there as this lens.
pub fn curl_in<'b, T: crate::units::Unit, D, X>(
    b: &'b Build<T>,
    f: [crate::algebra::N<'b, D>; 2],
    xs: [crate::algebra::N<'b, X>; 2],
) -> crate::algebra::N<'b, <D as crate::units::Per<X>>::Out>
where
    D: crate::units::Per<X>,
{
    b.part("curl", "the field turning round", 0., || {
        let [.., c] = partials_crossed(b, f, xs);
        c
    })
}

/// F = (P, Q) as a field of the plane (the sine's own law), its curl by partial derivatives
/// (their own law), the flow round the square of side h about (x₁, y₁), each side a definite
/// integral (the integral's own law), and a paddle wheel at the point whose angle grows at half
/// the curl there.
pub fn curl_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(WAVES_ACROSS_THE_PLANE, Letter::new("a"));
    let s = b.slider(SPREADING_PART, Letter::new("s"));
    let c = b.slider(TURNING_PART, Letter::new("c"));
    let x1 = b.slider(THE_POINT_S_X, Letter::new("x₁"));
    let y1 = b.slider(THE_POINT_S_Y, Letter::new("y₁"));
    let x = b.named(b.axis::<Pure>(0), X);
    let y = b.named(b.axis::<Pure>(1), Y);
    let mut sines = Vec::new();
    let (p, q) = spread_and_turn(&b, [a, s, c], x, y, &mut sines);
    b.named(p, P);
    b.named(q, Q);
    let [qx, py, curl] = partials_crossed(&b, [p, q], [x, y]);
    b.named(qx, DQ_OVER_DX);
    b.named(py, DP_OVER_DY);
    let px = b.name::<Pure>(partial_of(&b, p, x), "∂P/∂x");
    let qy = b.name::<Pure>(partial_of(&b, q, y), "∂Q/∂y");
    for d in [px, qy] {
        b.join(d, qx);
        b.hush(d);
    }
    let curl = b.named(curl, CURL_F);
    let h = b.constant_as(LOOP, H);
    let hh = b.number(0.5) * h;
    let (left, right) = (x1 - hh, x1 + hh);
    let (low, high) = (y1 - hh, y1 + hh);
    // Round the square the right way: along the bottom, up the right, back along the top,
    // down the left.
    let (p_low, _) = spread_and_turn(&b, [a, s, c], x, low, &mut sines);
    let (p_high, _) = spread_and_turn(&b, [a, s, c], x, high, &mut sines);
    let (_, q_right) = spread_and_turn(&b, [a, s, c], right, y, &mut sines);
    let (_, q_left) = spread_and_turn(&b, [a, s, c], left, y, &mut sines);
    joined_as_one(&b, &sines);
    let bottom = b.name::<Pure>(area_under(&b, p_low, x, left, right), "along the bottom");
    let top = b.name::<Pure>(area_under(&b, p_high, x, left, right), "along the top");
    let up_right = b.name::<Pure>(area_under(&b, q_right, y, low, high), "up the right");
    let up_left = b.name::<Pure>(area_under(&b, q_left, y, low, high), "up the left");
    for side in [top, up_right, up_left] {
        b.join(side, bottom);
    }
    for side in [bottom, top, up_right, up_left] {
        b.hush(side);
    }
    let per_step = turn([up_right, up_left, top, bottom], h);
    b.named(per_step * h, FLOW_ROUND);
    b.named(per_step / h, FLOW_ROUND_PER_AREA);
    let wheel_half = b.constant::<Pure>(0.5, "½");
    let spin = b.named(wheel_half * curl, CURL_OVER_2);
    b.factor(wheel_half, "half the curl");
    let wheel = b.named(b.integral::<Pure>(None), WHEEL_S_ANGLE);
    b.feed(wheel, spin);
    b.root(curl);
    b.finish()
}

fn curl_after(run: &mut Run) {
    run.here = [run.get_param(3), run.get_param(4), 0.];
    // The wheel turns from rest each minute.
    if run.t() > 60. {
        run.restart();
    }
}

fn law_of(run: &Run) -> f64 {
    let p = |i| run.get_param(i);
    spread_and_turn_law(p(0), p(1), p(2), p(3), p(4)).1
}

/// ∇×F as the axes crossed with F's changes along them, e_x × ∂F/∂x + e_y × ∂F/∂y, its
/// upright part (the cross product's own law), the changes read from the form's partials.
fn crossed(run: &Run) -> f64 {
    let (x, y) = (run.get_param(3), run.get_param(4));
    let g = |name: &str| field(run, name, x, y);
    let along_x = cross_of([1., 0., 0.], [g("∂P/∂x"), g("∂Q/∂x"), 0.]);
    let along_y = cross_of([0., 1., 0.], [g("∂P/∂y"), g("∂Q/∂y"), 0.]);
    along_x[2] + along_y[2]
}

fn curl_rows(run: &Run) -> Vec<Observable> {
    let law = law_of(run);
    let p = |i| run.get_param(i);
    let (x, y) = (p(3), p(4));
    let t = run.t().max(1e-9);
    let (fp, fq) = field_law(p(0), p(1), p(2), x, y);
    let [[px, _], [_, qy]] = slopes_law(p(0), p(1), p(2), x, y);
    // Up the left side of the small square, Q(x₁ − h/2, y) from y₁ − h/2 to y₁ + h/2, by
    // hand.
    let (a, s, c, hh) = (p(0), p(1), p(2), LOOP / 2.);
    let left =
        s / a * ((a * (y - hh)).cos() - (a * (y + hh)).cos()) + c * (a * (x - hh)).sin() * LOOP;
    vec![
        Row::new("curl F at the point", pure(field(run, "curl F", x, y)))
            .against(pure(law))
            .row(),
        Row::new(
            "a small square's flow round over its area",
            run.q(FLOW_ROUND_PER_AREA),
        )
        .against(pure(law))
        .row(),
        Row::new(
            "the wheel's turning rate",
            pure(run.get("wheel's angle") / t),
        )
        .against(pure(law / 2.))
        .row(),
        Row::new(
            "curl F, each axis crossed with F's change along it",
            pure(crossed(run)),
        )
        .against(pure(law))
        .row(),
        Row::new(
            "speed of the flow at the point",
            pure(field(run, "P", x, y).hypot(field(run, "Q", x, y))),
        )
        .against(pure(fp.hypot(fq)))
        .row(),
        // The slopes the axes' crossing takes away, each at the point.
        Row::new("∂P/∂x at the point", pure(field(run, "∂P/∂x", x, y)))
            .against(pure(px))
            .row(),
        Row::new("∂Q/∂y at the point", pure(field(run, "∂Q/∂y", x, y)))
            .against(pure(qy))
            .row(),
        Row::new(
            "flow up the left side",
            run.q(Letter::<Pure>::new("up the left")),
        )
        .against(pure(left))
        .row(),
    ]
}

const PLANE: Plane = Plane::middle(2.5);

fn curl_draw(run: &Run, stage: &mut Stage) {
    let (a, c) = (run.get_param(0), run.get_param(2));
    let (x1, y1) = (run.get_param(3), run.get_param(4));
    let top = (2. * a * c).max(0.05);
    PLANE.heat(stage, 30, top, |x, y| field(run, "curl F", x, y));
    PLANE.frame(stage);
    PLANE.arrows(stage, 12, 1.5, ink::INK, |x, y| {
        (field(run, "P", x, y), field(run, "Q", x, y))
    });
    // The paddle wheel at the point, turned by the angle the form has kept.
    let centre = PLANE.at(x1, y1);
    let r = PLANE.len(0.45);
    let angle = run.get("wheel's angle");
    stage.ring(centre, r * 0.25, kit::pen::FINE, ink::GOLD, 0.95, 0.3);
    for k in 0..4 {
        let th = angle + f64::from(k) * std::f64::consts::FRAC_PI_2;
        let tip = kit::at_angle(centre, r, th);
        stage.line(centre, tip, kit::pen::BOLD, ink::GOLD, 0.95, 0.4);
        stage.disc(tip, 0.006, ink::GOLD, 1., 0.4);
    }
    let tag = [PLANE.corner[0] + PLANE.side + 0.03, 0.42];
    stage.tag(
        tag,
        format!("curl F {}", short(field(run, "curl F", x1, y1))),
        ink::GOLD,
        Anchor::Start,
    );
    stage.tag(
        [tag[0], tag[1] + 0.06],
        format!("flow round/area {}", short(run.get("flow round per area"))),
        ink::MUTED,
        Anchor::Start,
    );
}

fn curl_plot(run: &Run) -> Plot {
    let law = law_of(run);
    let h = run.history_of(WHEEL_S_ANGLE);
    Plot {
        x: Axis::new("time", 0., 60.).word("s"),
        y: Axis::around("wheel's angle", [0., law * 30.].into_iter()).word("rad"),
        series: vec![
            Series::measured("the wheel", Trace::Line, h, ink::GOLD),
            Series::theory("curl/2 · t", Trace::Line, vec![[0., 0.], [60., law * 30.]]),
        ],
    }
}

fn curl_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x1, y1) = (run.get_param(3), run.get_param(4));
    let hh = LOOP * 2.;
    algebra::places(
        run,
        &[
            CURL_F.at(PLANE.at(x1, y1)),
            WHEEL_S_ANGLE.at(PLANE.at(x1 + 0.45, y1)),
            CURL_OVER_2.at(PLANE.at(x1 - 0.45, y1)),
            DQ_OVER_DX.at(PLANE.at(x1 + hh, y1 - hh)),
            DP_OVER_DY.at(PLANE.at(x1 - hh, y1 + hh)),
            P.at(PLANE.at(x1 - hh, y1 - hh)),
            Q.at(PLANE.at(x1 + hh, y1 + hh)),
            FLOW_ROUND.at(PLANE.at(x1, y1 + 0.45)),
            FLOW_ROUND_PER_AREA.at(PLANE.at(x1, y1 - 0.45)),
            H.at(PLANE.at(x1 + 0.3, y1 - 0.3)),
            X.at(PLANE.at(x1, -2.5)),
            Y.at(PLANE.at(-2.5, y1)),
        ],
    )
}

pub static CURL_SPEC: Spec = Spec {
    after: Some(curl_after),
    ..Spec::new(curl_form, curl_rows, curl_draw, curl_plot, curl_places)
};

pub const CURL: Lens = Lens {
    params: CURL_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Turn again"),
    ..crate::math::spine::lens_of("curl", |_| Box::new(Algebra::new(&CURL_SPEC, CURL_PARAMS)))
};

/// The curl's own law on a grid, as a part of another lens's form: how much a field turns
/// round a cell, (Ey right − Ey here)/step − (Ex up − Ex here)/step, marked there as this
/// lens.
pub fn curl_z<'b, T: crate::units::Unit, D, L>(
    b: &'b Build<T>,
    [ey_right, ey, ex_up, ex]: [crate::algebra::N<'b, D>; 4],
    step: crate::algebra::N<'b, L>,
) -> crate::algebra::N<'b, <D as crate::units::Per<L>>::Out>
where
    D: crate::units::Dimension + crate::units::Per<L>,
{
    b.part("curl", "the field turning round", 0., || {
        turn([ey_right, ey, ex_up, ex], step)
    })
}

/// [`curl_z`] and [`curl_in`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let k = |x: f64| b.number(x);
    curl_z(&b, [k(2.), k(1.), k(1.5), k(1.)], k(0.5));
    let (x, y) = (b.axis::<Pure>(0), b.axis::<Pure>(1));
    curl_in(&b, [x * y, x], [x, y]);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("curl");

/// The curl's own law, as a law called: ∇×F of the field `f` at `at`, each component a
/// difference of two slopes (by the partial derivative's own law).
pub fn curl_at(f: impl Fn([f64; 3]) -> [f64; 3], at: [f64; 3]) -> [f64; 3] {
    let d = |comp: usize, axis: usize| {
        crate::math::vector_calculus::slope_along(
            |p| f(p).get(comp).copied().unwrap_or(0.),
            at,
            axis,
        )
    };
    LAW.gives([d(2, 1) - d(1, 2), d(0, 2) - d(2, 0), d(1, 0) - d(0, 1)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_curl_is_the_flow_round_per_area_and_the_wheel_turns_at_half_of_it() {
        let mut m = Algebra::new(&CURL_SPEC, CURL_PARAMS);
        for &(a, s, c, x, y) in &[
            (1., 0.5, 0.8, 0.3, -0.4),
            (2., 0., 1., -1., 1.2),
            (0.5, 1., 0.3, 1.7, 0.),
        ] {
            m.set(&[a, s, c, x, y]);
            for _ in 0..100 {
                m.step(crate::dt!(0.05));
            }
            let law = spread_and_turn_law(a, s, c, x, y).1;
            assert!((field(&m.run, "curl F", x, y) - law).abs() < 1e-9);
            // The flow round the square by hand: only the turning part goes round.
            let h = LOOP / 2.;
            let by_hand = c * ((a * (x + h)).sin() - (a * (x - h)).sin()) * 2. * h
                + c * ((a * (y + h)).sin() - (a * (y - h)).sin()) * 2. * h;
            assert!((m.run.get("flow round") - by_hand).abs() < 1e-9, "{a}");
            assert!((m.run.get("flow round per area") - law).abs() < 0.02 * law.abs().max(0.1));
            let t = m.run.t();
            assert!((m.run.get("wheel's angle") - law / 2. * t).abs() < 1e-6 * t.max(1.));
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_turning() {
        super::super::plane::every_part_moves_a_row(&CURL, &CURL_SPEC, CURL_PARAMS);
    }
}
