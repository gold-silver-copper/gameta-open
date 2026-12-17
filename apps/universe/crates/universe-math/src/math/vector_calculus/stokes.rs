//! Stokes' theorem, in the plane (Green's): the flow round a region's edge equals its curl
//! added up over the inside, ∮ F·dr = ∬ curl F dA. Here the region is a square.

use super::divergence_theorem::gauss_law;
use super::plane::{
    Edge, MIDDLE, SIDES, SQUARE, corner_rows, joined_as_one, side_rows, spread_and_turn,
    square_theorem, square_theorem_plot,
};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::math::calculus::area_under;
use crate::math::pure;
use crate::math::vector_calculus::{along_path, curl_in, flux_through};
use crate::units::{One, Pure};
use crate::{Lens, Observable, Param, Plot, Range, Row, Slider, Stage};

const WAVES_ACROSS_THE_PLANE: Slider<Pure> = Slider::new(
    0,
    Range::new("waves across the plane", 0.5, 2., 1.).sym("a"),
);
const SPREADING_PART: Slider<Pure> =
    Slider::new(1, Range::new("spreading part", 0., 1., 0.5).sym("s"));
const TURNING_PART: Slider<Pure> = Slider::new(2, Range::new("turning part", 0., 1., 0.8).sym("c"));
const HALF_THE_SQUARE_S_SIDE: Slider<Pure> = Slider::new(
    3,
    Range::new("half the square's side", 0.3, 2.2, 1.2).sym("L"),
);

pub const STOKES_PARAMS: &[Param] = &[
    WAVES_ACROSS_THE_PLANE.param,
    SPREADING_PART.param,
    TURNING_PART.param,
    HALF_THE_SQUARE_S_SIDE.param,
];

const ROUND_F_DR: Letter<Pure> = Letter::new("∮ F·dr");
const INT2_CURL_F_DA: Letter<Pure> = Letter::new("∬ curl F dA");
const ROUND_F_N_DS: Letter<Pure> = Letter::new("∮ F·n ds");
const CURL_F: Letter<Pure> = Letter::new("curl F");
const P: Letter<Pure> = Letter::new("P");
const Q: Letter<Pure> = Letter::new("Q");
const L: Letter<Pure> = Letter::new("L");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");

/// The shared field F = (P, Q) (the sine's own law); the flow round the square of half side L about
/// its middle (x₀, y₀), along each
/// side F's integral there along the side's way round (the line integral's own law; each
/// integral the integral's own law); the flow out through each side (the flux's own law); and
/// curl F (the curl's own law) added up over the square, the flux of the curl through it.
pub fn stokes_form() -> Form {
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
    let curl = b.named(curl_in(&b, [p, q], [x, y]), CURL_F);
    // The square about its middle, off the origin.
    let [mx, my] = MIDDLE.map(|m| b.number(m));
    let (left, right, low, high) = (mx - l, mx + l, my - l, my + l);
    let (zero, one) = (b.zero::<One>(), b.number(1.));
    // Round the edge the right way: along the bottom, up the right, back along the top, down
    // the left; each side where it lies, the coordinate along it, its way round, its normal.
    let sides = [
        (low, x, false, [one, zero], [zero, -one]),
        (right, y, true, [zero, one], [one, zero]),
        (high, x, false, [-one, zero], [zero, one]),
        (left, y, true, [zero, -one], [-one, zero]),
    ];
    let mut integrals = Vec::new();
    let mut rounds = Vec::new();
    let mut outs = Vec::new();
    for (at, along, upright, way, normal) in sides {
        let (pp, qq) = if upright {
            spread_and_turn(&b, [a, s, c], at, y, &mut sines)
        } else {
            spread_and_turn(&b, [a, s, c], x, at, &mut sines)
        };
        let (from, to) = if upright { (low, high) } else { (left, right) };
        let ip = area_under(&b, pp, along, from, to);
        let iq = area_under(&b, qq, along, from, to);
        integrals.extend([ip, iq]);
        let total = Vector::new(&b, [ip, iq]);
        rounds.push(along_path(&b, total, Vector::new(&b, way)));
        let [nx, ny] = normal;
        let total3 = Vector::new(&b, [ip, iq, zero]);
        outs.push(flux_through(&b, total3, Vector::new(&b, [nx, ny, zero])));
    }
    // Each side's flow along and out, read as rows.
    for ((r, o), (along, outward)) in rounds.iter().zip(&outs).zip(SIDES) {
        b.hush(b.name::<Pure>(*r, along));
        b.hush(b.name::<Pure>(*o, outward));
    }
    joined_as_one(&b, &sines);
    let edge = b.named(b.sum(&rounds), ROUND_F_DR);
    joined_as_one(&b, &rounds);
    let out = b.named(b.sum(&outs), ROUND_F_N_DS);
    b.hush(out);
    let row = b.name::<Pure>(area_under(&b, curl, x, left, right), "across a row");
    b.hush(row);
    let whole = area_under(&b, row, y, low, high);
    integrals.extend([row, whole]);
    joined_as_one(&b, &integrals);
    let through = flux_through(
        &b,
        Vector::new(&b, [zero, zero, whole]),
        Vector::new(&b, [zero, zero, one]),
    );
    outs.push(through);
    joined_as_one(&b, &outs);
    b.named(through, INT2_CURL_F_DA);
    b.root(edge);
    b.finish()
}

/// The law by hand: both are c·4L·sin(aL)·(cos ax₀ + cos ay₀) for the square about (x₀, y₀)
/// (the spreading part goes out, never round).
pub fn stokes_law(a: f64, c: f64, l: f64) -> f64 {
    let [mx, my] = MIDDLE;
    4. * c * l * (a * l).sin() * ((a * mx).cos() + (a * my).cos())
}

fn stokes_rows(run: &Run) -> Vec<Observable> {
    let (a, c, l) = (run.get_param(0), run.get_param(2), run.get_param(3));
    let law = stokes_law(a, c, l);
    let mut out = vec![
        Row::new("flow round the edge, ∮ F·dr", run.q(ROUND_F_DR))
            .against(pure(law))
            .row(),
        Row::new("curl over the inside, ∬ curl F dA", run.q(INT2_CURL_F_DA))
            .against(pure(law))
            .row(),
        // What flows out through the edge is the divergence over the inside (Gauss's).
        Row::new("flow out through the edge, ∮ F·n ds", run.q(ROUND_F_N_DS))
            .against(pure(gauss_law(a, run.get_param(1), l)))
            .row(),
    ];
    out.extend(corner_rows(run, [a, run.get_param(1), c], l));
    out.extend(side_rows(run, [a, run.get_param(1), c], l));
    out
}

fn stokes_draw(run: &Run, stage: &mut Stage) {
    let top = 2. * run.get_param(0) * run.get_param(2);
    square_theorem(run, stage, "curl F", top, Edge::Round);
}

fn stokes_plot(run: &Run) -> Plot {
    let (a, c) = (run.get_param(0), run.get_param(2));
    square_theorem_plot(
        run,
        "∮ F·dr",
        "4cL·sin aL·(cos ax₀ + cos ay₀)",
        |l| stokes_law(a, c, l),
    )
}

fn stokes_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let l = run.get_param(3);
    let [mx, my] = MIDDLE;
    algebra::places(
        run,
        &[
            ROUND_F_DR.at(SQUARE.at(mx + l, my + l)),
            INT2_CURL_F_DA.at(SQUARE.at(mx, my)),
            ROUND_F_N_DS.at(SQUARE.at(mx - l, my - l)),
            CURL_F.at(SQUARE.at(mx - l * 0.5, my + l * 0.5)),
            P.at(SQUARE.at(mx + l, my)),
            Q.at(SQUARE.at(mx, my + l)),
            L.at(SQUARE.at(mx + l, my - l)),
            X.at(SQUARE.at(mx, my - l)),
            Y.at(SQUARE.at(mx - l, my)),
        ],
    )
}

pub static STOKES_SPEC: Spec = Spec::new(
    stokes_form,
    stokes_rows,
    stokes_draw,
    stokes_plot,
    stokes_places,
);

pub const STOKES: Lens = Lens {
    formula: Some("greens-theorem-circulation"),
    params: STOKES_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("stokes", |_| {
        Box::new(Algebra::new(&STOKES_SPEC, STOKES_PARAMS))
    })
};

static THEOREM: crate::law::Law = crate::law::Law::theorem("stokes");

/// Stokes' theorem's own code, as a check another lens runs: the circulation it promises round
/// the circle of `radius` about `centre` square to `normal`, ∬ (∇×F)·n dA over the disc (the
/// integral's own law, `scan` pieces along r and round); none for no disc.
pub fn circulation_from_curl(
    curl_normal: impl Fn([f64; 3]) -> f64,
    centre: [f64; 3],
    normal: [f64; 3],
    radius: f64,
    scan: usize,
) -> Option<f64> {
    let len = crate::math::linear::dot_of(normal, normal).sqrt();
    if radius <= 0. || len == 0. || !len.is_finite() {
        return THEOREM.gives(None);
    }
    let n = normal.map(|x| x / len);
    // Two directions in the disc: one square to n, and n across it.
    let seed = if n[0].abs() < 0.9 {
        [1., 0., 0.]
    } else {
        [0., 1., 0.]
    };
    let e1 = crate::math::linear::cross_of(n, seed);
    let l1 = crate::math::linear::dot_of(e1, e1).sqrt();
    let e1 = e1.map(|x| x / l1);
    let e2 = crate::math::linear::cross_of(n, e1);
    use crate::math::calculus::area_of;
    let total = area_of(
        |r| {
            area_of(
                |ph| {
                    let (c, s) = (ph.cos(), ph.sin());
                    let p: [f64; 3] = std::array::from_fn(|i| {
                        centre.get(i).copied().unwrap_or(0.)
                            + r * (c * e1.get(i).copied().unwrap_or(0.)
                                + s * e2.get(i).copied().unwrap_or(0.))
                    });
                    curl_normal(p) * r
                },
                0.,
                std::f64::consts::TAU,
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
    fn the_flow_round_the_edge_is_the_curl_inside() {
        let mut m = Algebra::new(&STOKES_SPEC, STOKES_PARAMS);
        for &(a, s, c, l) in &[(1., 0.8, 0.5, 1.2), (2., 0.3, 1., 2.2), (0.5, 1., 0., 0.3)] {
            m.set(&[a, s, c, l]);
            m.step(crate::dt!(0.05));
            // The edge by many small steps along it, apart from the integrals.
            let n = 4000;
            let h = 2. * l / f64::from(n);
            let p = |x: f64, y: f64| s * (a * x).sin() - c * (a * y).sin();
            let q = |x: f64, y: f64| s * (a * y).sin() + c * (a * x).sin();
            let mut round = 0.;
            for i in 0..n {
                let t = -l + (f64::from(i) + 0.5) * h;
                let [mx, my] = MIDDLE;
                round += (p(mx + t, my - l) - p(mx + t, my + l) + q(mx + l, my + t)
                    - q(mx - l, my + t))
                    * h;
            }
            let law = stokes_law(a, c, l);
            assert!((round - law).abs() < 1e-5);
            assert!((m.run.get("∮ F·dr") - law).abs() < 1e-9, "{a} {l}");
            assert!((m.run.get("∬ curl F dA") - law).abs() < 1e-8, "{a} {l}");
            assert!((m.run.get("∮ F·n ds") - stokes_law(a, s, l)).abs() < 1e-9);
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_balance() {
        super::super::plane::every_part_moves_a_row(&STOKES, &STOKES_SPEC, STOKES_PARAMS);
    }
}
