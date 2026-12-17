//! Divergence: how much a field spreads out of each place, ∂P/∂x + ∂Q/∂y, the outflow of a
//! small square round the place over its area. A turning part adds nothing to it.

use super::plane::{Plane, field, field_law, joined_as_one, spread_and_turn, spread_and_turn_law};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::calculus::area_under;
use crate::math::linear::components;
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
    Slider::new(1, Range::new("spreading part", 0., 1., 0.8).sym("s"));
const TURNING_PART: Slider<Pure> = Slider::new(2, Range::new("turning part", 0., 1., 0.5).sym("c"));
const THE_POINT_S_X: Slider<Pure> =
    Slider::new(3, Range::new("the point's x", -2., 2., 0.3).sym("x₁"));
const THE_POINT_S_Y: Slider<Pure> =
    Slider::new(4, Range::new("the point's y", -2., 2., -0.4).sym("y₁"));

pub const DIV_PARAMS: &[Param] = &[
    WAVES_ACROSS_THE_PLANE.param,
    SPREADING_PART.param,
    TURNING_PART.param,
    THE_POINT_S_X.param,
    THE_POINT_S_Y.param,
];

const DIV_F: Letter<Pure> = Letter::new("div F");
const DP_OVER_DX: Letter<Pure> = Letter::new("∂P/∂x");
const DQ_OVER_DY: Letter<Pure> = Letter::new("∂Q/∂y");
const P: Letter<Pure> = Letter::new("P");
const Q: Letter<Pure> = Letter::new("Q");
const OUTFLOW: Letter<Pure> = Letter::new("outflow");
const OUTFLOW_PER_AREA: Letter<Pure> = Letter::new("outflow per area");
const H: Letter<Pure> = Letter::new("h");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");
/// The small square's side.
pub const SIDE: f64 = 0.2;

/// How much flows out of a cell for each length across it, (out the right − in the left)/step +
/// (out the top − in the bottom)/step: the divergence's lens and its entry both compute through
/// it.
fn spread<'b, D, L>(
    [right, left, up, down]: [crate::algebra::N<'b, D>; 4],
    step: crate::algebra::N<'b, L>,
) -> crate::algebra::N<'b, <D as crate::units::Per<L>>::Out>
where
    D: crate::units::Dimension + crate::units::Per<L>,
{
    (right - left) / step + (up - down) / step
}

/// The divergence of the plane field (`p`, `q`) over the coordinates (`x`, `y`): ∂P/∂x + ∂Q/∂y
/// (the partial derivative's own law, one part). The two slopes and their sum: the
/// divergence's lens and its entry both compute through it.
fn partials_added<'b, T: crate::units::Unit, D, X>(
    b: &'b Build<T>,
    [p, q]: [crate::algebra::N<'b, D>; 2],
    [x, y]: [crate::algebra::N<'b, X>; 2],
) -> [crate::algebra::N<'b, <D as crate::units::Per<X>>::Out>; 3]
where
    D: crate::units::Per<X>,
{
    let px = partial_of(b, p, x);
    let qy = partial_of(b, q, y);
    b.join(qy, px);
    [px, qy, px + qy]
}

/// The divergence's own law, as a part of another lens's form: div F = ∂P/∂x + ∂Q/∂y of the
/// plane field (`p`, `q`) over the coordinates (`x`, `y`), marked there as this lens.
pub fn divergence_in<'b, T: crate::units::Unit, D, X>(
    b: &'b Build<T>,
    f: [crate::algebra::N<'b, D>; 2],
    xs: [crate::algebra::N<'b, X>; 2],
) -> crate::algebra::N<'b, <D as crate::units::Per<X>>::Out>
where
    D: crate::units::Per<X>,
{
    b.part("divergence", "the field spreading out", 0., || {
        let [.., d] = partials_added(b, f, xs);
        d
    })
}

/// F = (P, Q) as a field of the plane (the sine's own law), its divergence by partial
/// derivatives (their own law), and the outflow of the square of side h round (x₁, y₁) through
/// its four sides, each a definite integral (the integral's own law), over its area.
pub fn div_form() -> Form {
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
    let [px, qy, div] = partials_added(&b, [p, q], [x, y]);
    b.named(px, DP_OVER_DX);
    b.named(qy, DQ_OVER_DY);
    let div = b.named(div, DIV_F);
    // The square round the point.
    let h = b.constant_as(SIDE, H);
    let hh = b.number(0.5) * h;
    let (left, right) = (x1 - hh, x1 + hh);
    let (low, high) = (y1 - hh, y1 + hh);
    let (p_right, _) = spread_and_turn(&b, [a, s, c], right, y, &mut sines);
    let (p_left, _) = spread_and_turn(&b, [a, s, c], left, y, &mut sines);
    let (_, q_high) = spread_and_turn(&b, [a, s, c], x, high, &mut sines);
    let (_, q_low) = spread_and_turn(&b, [a, s, c], x, low, &mut sines);
    joined_as_one(&b, &sines);
    let out_right = b.name::<Pure>(area_under(&b, p_right, y, low, high), "out the right");
    let out_left = b.name::<Pure>(area_under(&b, p_left, y, low, high), "in the left");
    let out_high = b.name::<Pure>(area_under(&b, q_high, x, left, right), "out the top");
    let out_low = b.name::<Pure>(area_under(&b, q_low, x, left, right), "in the bottom");
    for side in [out_left, out_high, out_low] {
        b.join(side, out_right);
    }
    for side in [out_right, out_left, out_high, out_low] {
        b.hush(side);
    }
    let per_step = spread([out_right, out_left, out_high, out_low], h);
    b.named(per_step * h, OUTFLOW);
    b.named(per_step / h, OUTFLOW_PER_AREA);
    b.root(div);
    b.finish()
}

fn div_after(run: &mut Run) {
    run.here = [run.get_param(3), run.get_param(4), 0.];
}

fn law_of(run: &Run) -> f64 {
    let p = |i| run.get_param(i);
    spread_and_turn_law(p(0), p(1), p(2), p(3), p(4)).0
}

/// The flow's across at the point, from the arrow of its speed at its angle (the vector's own
/// law).
fn across(run: &Run) -> f64 {
    let (x, y) = (run.get_param(3), run.get_param(4));
    let (p, q) = (field(run, "P", x, y), field(run, "Q", x, y));
    components(p.hypot(q), q.atan2(p))[0]
}

fn div_rows(run: &Run) -> Vec<Observable> {
    let law = law_of(run);
    let p = |i| run.get_param(i);
    let (x, y) = (p(3), p(4));
    // The flow at the point by hand, apart from the form.
    let (fp, fq) = field_law(p(0), p(1), p(2), x, y);
    vec![
        Row::new("div F at the point", pure(field(run, "div F", x, y)))
            .against(pure(law))
            .row(),
        Row::new(
            "a small square's outflow over its area",
            run.q(OUTFLOW_PER_AREA),
        )
        .against(pure(law))
        .row(),
        Row::new(
            "the flow across, from its speed and angle",
            pure(across(run)),
        )
        .against(pure(fp))
        .row(),
        Row::new(
            "speed of the flow at the point",
            pure(field(run, "P", x, y).hypot(field(run, "Q", x, y))),
        )
        .against(pure(fp.hypot(fq)))
        .row(),
    ]
}

const PLANE: Plane = Plane::middle(2.5);

fn div_draw(run: &Run, stage: &mut Stage) {
    let (a, s) = (run.get_param(0), run.get_param(1));
    let (x1, y1) = (run.get_param(3), run.get_param(4));
    let top = (2. * a * s).max(0.05);
    PLANE.heat(stage, 30, top, |x, y| field(run, "div F", x, y));
    PLANE.frame(stage);
    PLANE.arrows(stage, 12, 1.5, ink::INK, |x, y| {
        (field(run, "P", x, y), field(run, "Q", x, y))
    });
    // The small square, drawn four times its size, with the flow out of each side.
    let k = 4.;
    let hh = SIDE / 2. * k;
    kit::outline(
        stage,
        PLANE.at(x1 - hh, y1 + hh),
        PLANE.at(x1 + hh, y1 - hh),
        kit::pen::LINE,
        ink::GOLD,
        0.95,
    );
    for (dx, dy) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
        let (px, py) = (x1 + dx * hh, y1 + dy * hh);
        let flow = field(run, "P", x1 + dx * SIDE / 2., y1 + dy * SIDE / 2.) * dx
            + field(run, "Q", x1 + dx * SIDE / 2., y1 + dy * SIDE / 2.) * dy;
        let len = 0.25 * flow;
        stage.arrow(
            PLANE.at(px, py),
            PLANE.at(px + dx * len, py + dy * len),
            kit::pen::LINE,
            if flow >= 0. { ink::HOT } else { ink::COOL },
            0.95,
            0.4,
        );
    }
    let tag = [PLANE.corner[0] + PLANE.side + 0.03, 0.42];
    stage.tag(
        tag,
        format!("div F {}", short(field(run, "div F", x1, y1))),
        ink::GOLD,
        Anchor::Start,
    );
    stage.tag(
        [tag[0], tag[1] + 0.06],
        format!("outflow/area {}", short(run.get("outflow per area"))),
        ink::MUTED,
        Anchor::Start,
    );
}

fn div_plot(run: &Run) -> Plot {
    let (a, s, c, y1) = (
        run.get_param(0),
        run.get_param(1),
        run.get_param(2),
        run.get_param(4),
    );
    Plot {
        x: Axis::new("x, y held at y₁", -2.5, 2.5),
        y: Axis::new("div F", -4.2, 4.2),
        series: vec![
            Series::measured(
                "∂P/∂x + ∂Q/∂y",
                Trace::Line,
                crate::curve(-2.5, 2.5, 100, |x| field(run, "div F", x, y1)),
                ink::GOLD,
            ),
            Series::law("s·a(cos ax + cos ay)", -2.5, 2.5, 100, |x| {
                spread_and_turn_law(a, s, c, x, y1).0
            }),
        ],
    }
}

fn div_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x1, y1) = (run.get_param(3), run.get_param(4));
    let hh = SIDE * 2.;
    algebra::places(
        run,
        &[
            DIV_F.at(PLANE.at(x1, y1)),
            DP_OVER_DX.at(PLANE.at(x1 + hh, y1)),
            DQ_OVER_DY.at(PLANE.at(x1, y1 + hh)),
            P.at(PLANE.at(x1 - hh, y1)),
            Q.at(PLANE.at(x1, y1 - hh)),
            OUTFLOW.at(PLANE.at(x1 + hh, y1 + hh)),
            OUTFLOW_PER_AREA.at(PLANE.at(x1 - hh, y1 + hh)),
            H.at(PLANE.at(x1 + hh, y1 - hh)),
            X.at(PLANE.at(x1, -2.5)),
            Y.at(PLANE.at(-2.5, y1)),
        ],
    )
}

pub static DIV_SPEC: Spec = Spec {
    after: Some(div_after),
    ..Spec::new(div_form, div_rows, div_draw, div_plot, div_places)
};

pub const DIVERGENCE: Lens = Lens {
    params: DIV_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("divergence", |_| {
        Box::new(Algebra::new(&DIV_SPEC, DIV_PARAMS))
    })
};

/// The divergence's own law on a grid, as a part of another lens's form: how much a field
/// spreads out of a cell, (Ex right − Ex here)/step + (Ey up − Ey here)/step, marked there as
/// this lens.
pub fn divergence_2d<'b, T: crate::units::Unit, D, L>(
    b: &'b Build<T>,
    [ex_right, ex, ey_up, ey]: [crate::algebra::N<'b, D>; 4],
    step: crate::algebra::N<'b, L>,
) -> crate::algebra::N<'b, <D as crate::units::Per<L>>::Out>
where
    D: crate::units::Dimension + crate::units::Per<L>,
{
    b.part("divergence", "the field spreading out", 0., || {
        spread([ex_right, ex, ey_up, ey], step)
    })
}

/// [`divergence_2d`] and [`divergence_in`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let k = |x: f64| b.number(x);
    divergence_2d(&b, [k(2.), k(1.), k(1.5), k(1.)], k(0.5));
    let (x, y) = (b.axis::<Pure>(0), b.axis::<Pure>(1));
    divergence_in(&b, [x * y, y], [x, y]);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("divergence");

/// The divergence's own law, as a law called: the sum of each component's slope along its
/// own axis (by the partial derivative's own law), of the field `f` of `K` components (at
/// most three) at `at`.
pub fn divergence_at<const K: usize>(f: impl Fn([f64; K]) -> [f64; K], at: [f64; K]) -> f64 {
    let lift =
        |p: [f64; 3]| -> [f64; K] { std::array::from_fn(|i| p.get(i).copied().unwrap_or(0.)) };
    let mut here = [0.; 3];
    for (h, a) in here.iter_mut().zip(at) {
        *h = a;
    }
    LAW.gives(
        (0..K.min(3))
            .map(|i| {
                crate::math::vector_calculus::slope_along(
                    |p| f(lift(p)).get(i).copied().unwrap_or(0.),
                    here,
                    i,
                )
            })
            .sum(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_divergence_is_the_outflow_per_area_and_the_turning_adds_none() {
        let mut m = Algebra::new(&DIV_SPEC, DIV_PARAMS);
        for &(a, s, c, x, y) in &[
            (1., 0.8, 0.5, 0.3, -0.4),
            (2., 1., 0., -1., 1.2),
            (0.5, 0.3, 1., 1.7, 0.),
        ] {
            m.set(&[a, s, c, x, y]);
            m.step(crate::dt!(0.05));
            m.step(crate::dt!(0.05));
            let law = spread_and_turn_law(a, s, c, x, y).0;
            assert!((field(&m.run, "div F", x, y) - law).abs() < 1e-9);
            // The outflow of the square by hand: P across its sides, Q across its top and bottom.
            let h = SIDE / 2.;
            let by_hand = s * ((a * (x + h)).sin() - (a * (x - h)).sin()) * 2. * h
                + s * ((a * (y + h)).sin() - (a * (y - h)).sin()) * 2. * h;
            assert!((m.run.get("outflow") - by_hand).abs() < 1e-9, "{a}");
            assert!((m.run.get("outflow per area") - law).abs() < 0.02 * law.abs().max(0.1));
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_divergence() {
        super::super::plane::every_part_moves_a_row(&DIVERGENCE, &DIV_SPEC, DIV_PARAMS);
    }
}
