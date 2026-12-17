//! The divergence theorem, in the plane: the flow out through a region's edge equals its
//! divergence added up over the inside, ∮ F·n ds = ∬ div F dA. Here the region is a square.

use super::plane::{
    Edge, MIDDLE, SIDES, SQUARE, corner_rows, joined_as_one, side_rows, spread_and_turn,
    square_theorem, square_theorem_plot,
};
use super::stokes::stokes_law;
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::math::calculus::area_under;
use crate::math::pure;
use crate::math::vector_calculus::{divergence_in, flux_through};
use crate::units::{One, Pure};
use crate::{Lens, Observable, Param, Plot, Range, Row, Slider, Stage};

const WAVES_ACROSS_THE_PLANE: Slider<Pure> = Slider::new(
    0,
    Range::new("waves across the plane", 0.5, 2., 1.).sym("a"),
);
const SPREADING_PART: Slider<Pure> =
    Slider::new(1, Range::new("spreading part", 0., 1., 0.8).sym("s"));
const TURNING_PART: Slider<Pure> = Slider::new(2, Range::new("turning part", 0., 1., 0.5).sym("c"));
const HALF_THE_SQUARE_S_SIDE: Slider<Pure> = Slider::new(
    3,
    Range::new("half the square's side", 0.3, 2.2, 1.2).sym("L"),
);

pub const GAUSS_PARAMS: &[Param] = &[
    WAVES_ACROSS_THE_PLANE.param,
    SPREADING_PART.param,
    TURNING_PART.param,
    HALF_THE_SQUARE_S_SIDE.param,
];

const ROUND_F_N_DS: Letter<Pure> = Letter::new("∮ F·n ds");
const INT2_DIV_F_DA: Letter<Pure> = Letter::new("∬ div F dA");
const ROUND_F_DR: Letter<Pure> = Letter::new("∮ F·dr");
const DIV_F: Letter<Pure> = Letter::new("div F");
const P: Letter<Pure> = Letter::new("P");
const Q: Letter<Pure> = Letter::new("Q");
const L: Letter<Pure> = Letter::new("L");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");

/// The shared field F = (P, Q) (the sine's own law); the outflow through each of the four sides
/// of the square of half side L about its middle (x₀, y₀), the flux of F's integral along the side through its outward normal (the
/// flux's own law; each integral the integral's own law), and the flow round, along each side;
/// and div F (the divergence's own law), added up over the square.
pub fn gauss_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(WAVES_ACROSS_THE_PLANE, Letter::new("a"));
    let s = b.slider(SPREADING_PART, Letter::new("s"));
    let c = b.slider(TURNING_PART, Letter::new("c"));
    let l = b.slider(HALF_THE_SQUARE_S_SIDE, L);
    let x = b.named(b.axis::<Pure>(0), X);
    let y = b.named(b.axis::<Pure>(1), Y);
    let mut sines = Vec::new();
    let (p, q) = spread_and_turn(&b, [a, s, c], x, y, &mut sines);
    b.named(p, P);
    b.named(q, Q);
    let div = b.named(divergence_in(&b, [p, q], [x, y]), DIV_F);
    // The square about its middle, off the origin.
    let [mx, my] = MIDDLE.map(|m| b.number(m));
    let (left, right, low, high) = (mx - l, mx + l, my - l, my + l);
    let (zero, one) = (b.zero::<One>(), b.number(1.));
    // Each side: where it lies, the coordinate along it, its outward normal, and its way round.
    let sides = [
        (right, y, true, [one, zero], [zero, one]),
        (left, y, true, [-one, zero], [zero, -one]),
        (high, x, false, [zero, one], [-one, zero]),
        (low, x, false, [zero, -one], [one, zero]),
    ];
    let mut integrals = Vec::new();
    let mut outs = Vec::new();
    let mut rounds = Vec::new();
    for (at, along, upright, normal, way) in sides {
        let (pp, qq) = if upright {
            spread_and_turn(&b, [a, s, c], at, y, &mut sines)
        } else {
            spread_and_turn(&b, [a, s, c], x, at, &mut sines)
        };
        let (from, to) = if upright { (low, high) } else { (left, right) };
        let ip = area_under(&b, pp, along, from, to);
        let iq = area_under(&b, qq, along, from, to);
        integrals.extend([ip, iq]);
        let total = Vector::new(&b, [ip, iq, zero]);
        let [nx, ny] = normal;
        let [wx, wy] = way;
        outs.push(flux_through(&b, total, Vector::new(&b, [nx, ny, zero])));
        rounds.push(ip * wx + iq * wy);
    }
    // Each side's flow along and out, read as rows: the sides here go right, left, top, bottom.
    for (k, (r, o)) in [1, 3, 2, 0].into_iter().zip(rounds.iter().zip(&outs)) {
        if let Some((along, outward)) = SIDES.get(k) {
            b.hush(b.name::<Pure>(*r, along));
            b.hush(b.name::<Pure>(*o, outward));
        }
    }
    joined_as_one(&b, &sines);
    joined_as_one(&b, &integrals);
    joined_as_one(&b, &outs);
    let edge = b.named(b.sum(&outs), ROUND_F_N_DS);
    let round = b.named(b.sum(&rounds), ROUND_F_DR);
    b.hush(round);
    let row = b.name::<Pure>(area_under(&b, div, x, left, right), "across a row");
    b.hush(row);
    let inside = b.named(area_under(&b, row, y, low, high), INT2_DIV_F_DA);
    if let Some(first) = integrals.first() {
        b.join(row, *first);
        b.join(inside, *first);
    }
    b.root(edge);
    b.finish()
}

/// The law by hand: both are s·4L·sin(aL)·(cos ax₀ + cos ay₀) for the square about (x₀, y₀)
/// (the turning part goes round, never out).
pub fn gauss_law(a: f64, s: f64, l: f64) -> f64 {
    let [mx, my] = MIDDLE;
    4. * s * l * (a * l).sin() * ((a * mx).cos() + (a * my).cos())
}

fn gauss_rows(run: &Run) -> Vec<Observable> {
    let (a, s, l) = (run.get_param(0), run.get_param(1), run.get_param(3));
    let law = gauss_law(a, s, l);
    let mut out = vec![
        Row::new("flow out through the edge, ∮ F·n ds", run.q(ROUND_F_N_DS))
            .against(pure(law))
            .row(),
        Row::new(
            "divergence over the inside, ∬ div F dA",
            run.q(INT2_DIV_F_DA),
        )
        .against(pure(law))
        .row(),
        // What flows round the edge is the curl over the inside (Stokes').
        Row::new("flow round the edge, ∮ F·dr", run.q(ROUND_F_DR))
            .against(pure(stokes_law(a, run.get_param(2), l)))
            .row(),
    ];
    out.extend(corner_rows(run, [a, s, run.get_param(2)], l));
    out.extend(side_rows(run, [a, s, run.get_param(2)], l));
    out
}

fn gauss_draw(run: &Run, stage: &mut Stage) {
    let top = 2. * run.get_param(0) * run.get_param(1);
    square_theorem(run, stage, "div F", top, Edge::Out);
}

fn gauss_plot(run: &Run) -> Plot {
    let (a, s) = (run.get_param(0), run.get_param(1));
    square_theorem_plot(
        run,
        "∮ F·n ds",
        "4sL·sin aL·(cos ax₀ + cos ay₀)",
        |l| gauss_law(a, s, l),
    )
}

fn gauss_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let l = run.get_param(3);
    let [mx, my] = MIDDLE;
    algebra::places(
        run,
        &[
            ROUND_F_N_DS.at(SQUARE.at(mx + l, my + l)),
            INT2_DIV_F_DA.at(SQUARE.at(mx, my)),
            ROUND_F_DR.at(SQUARE.at(mx - l, my - l)),
            DIV_F.at(SQUARE.at(mx - l * 0.5, my + l * 0.5)),
            P.at(SQUARE.at(mx + l, my)),
            Q.at(SQUARE.at(mx, my + l)),
            L.at(SQUARE.at(mx + l, my - l)),
            X.at(SQUARE.at(mx, my - l)),
            Y.at(SQUARE.at(mx - l, my)),
        ],
    )
}

pub static GAUSS_SPEC: Spec =
    Spec::new(gauss_form, gauss_rows, gauss_draw, gauss_plot, gauss_places);

pub const DIVERGENCE_THEOREM: Lens = Lens {
    formula: Some("greens-theorem-flux"),
    params: GAUSS_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("divergence-theorem", |_| {
        Box::new(Algebra::new(&GAUSS_SPEC, GAUSS_PARAMS))
    })
};

static THEOREM: crate::law::Law = crate::law::Law::theorem("divergence-theorem");

/// The divergence theorem's own code, as a check another lens runs: the outward flux it
/// promises through the sphere of `radius` round `centre`, ∭ ∇·F dV over the ball (the
/// integral's own law, `scan` pieces along each of r, θ and φ); none for no ball.
pub fn outward_flux(
    divergence: impl Fn([f64; 3]) -> f64,
    centre: [f64; 3],
    radius: f64,
    scan: usize,
) -> Option<f64> {
    if radius <= 0. || !radius.is_finite() {
        return THEOREM.gives(None);
    }
    use crate::math::calculus::area_of;
    let [cx, cy, cz] = centre;
    let total = area_of(
        |r| {
            area_of(
                |th| {
                    let (st, ct) = (th.sin(), th.cos());
                    area_of(
                        |ph| {
                            divergence([
                                cx + r * st * ph.cos(),
                                cy + r * st * ph.sin(),
                                cz + r * ct,
                            ])
                        },
                        0.,
                        std::f64::consts::TAU,
                        scan,
                    ) * r
                        * r
                        * st
                },
                0.,
                std::f64::consts::PI,
                scan,
            )
        },
        0.,
        radius,
        scan,
    );
    THEOREM.gives(Some(total))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_flow_out_of_the_edge_is_the_divergence_inside() {
        let mut m = Algebra::new(&GAUSS_SPEC, GAUSS_PARAMS);
        for &(a, s, c, l) in &[(1., 0.8, 0.5, 1.2), (2., 0.3, 1., 2.2), (0.5, 1., 0., 0.3)] {
            m.set(&[a, s, c, l]);
            m.step(crate::dt!(0.05));
            // The edge by many small steps along it, apart from the integrals.
            let n = 4000;
            let h = 2. * l / f64::from(n);
            let p = |x: f64, y: f64| s * (a * x).sin() - c * (a * y).sin();
            let q = |x: f64, y: f64| s * (a * y).sin() + c * (a * x).sin();
            let mut out = 0.;
            for i in 0..n {
                let t = -l + (f64::from(i) + 0.5) * h;
                let [mx, my] = MIDDLE;
                out += (p(mx + l, my + t) - p(mx - l, my + t) + q(mx + t, my + l)
                    - q(mx + t, my - l))
                    * h;
            }
            let law = gauss_law(a, s, l);
            assert!((out - law).abs() < 1e-5);
            assert!((m.run.get("∮ F·n ds") - law).abs() < 1e-9, "{a} {l}");
            assert!((m.run.get("∬ div F dA") - law).abs() < 1e-8, "{a} {l}");
            assert!((m.run.get("∮ F·dr") - gauss_law(a, c, l)).abs() < 1e-9);
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_balance() {
        super::super::plane::every_part_moves_a_row(&DIVERGENCE_THEOREM, &GAUSS_SPEC, GAUSS_PARAMS);
    }
}
