use super::linear_map::{MAP_PARAMS, PLANE, act, draw_grid_image, entries, grown, grown_map};
use super::plane::unit_circle;
use crate::algebra::{self, Build, Form, Letter, Matrix, N, Run, Spec, Squares};
use crate::math::number::formed;
use crate::math::{pure, val};
use crate::units::{Pure, Unit};
use crate::{Anchor, Axis, Lens, Observable, Plot, Row, Series, Stage, Trace, ink};
use std::f64::consts::TAU;

const DET_M: Letter<Pure> = Letter::new("det M");
const M11M22: Letter<Pure> = Letter::new("m₁₁m₂₂");
const M12M21: Letter<Pure> = Letter::new("m₁₂m₂₁");
const GROWN: Letter<Pure> = Letter::new("τ");
const STRETCH_UP: Letter<Pure> = Letter::new("stretch up");
const SHEAR: Letter<Pure> = Letter::new("shear");
const SIN_TAU_PHI: Letter<Pure> = Letter::new("sin τφ");

/// ad − bc of a 2 by 2: how it scales an area. The determinant's lens and its entry both
/// compute through it.
fn area_scale<'b, D: Squares>(m: Matrix<'b, D, 2, 2>) -> N<'b, D::Sq> {
    m.det()
}

/// The determinant's own law, as a part of another lens's form: ad − bc of the 2 by 2 `m`,
/// how it scales an area, marked there as this lens.
pub fn det_of_form<'b, T: Unit, D: Squares>(
    b: &'b Build<T>,
    m: Matrix<'b, D, 2, 2>,
) -> N<'b, D::Sq> {
    b.part("determinant", "how it scales an area", 1., || area_scale(m))
}

/// [`det_of_form`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let n = |x: f64| b.number(x);
    det_of_form(&b, Matrix::new(&b, [[n(2.), n(1.)], [n(1.), n(3.)]]));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("determinant");

/// The determinant's own law, as a law called: ad − bc of the 2 by 2 `m`.
pub fn det_of(m: [[f64; 2]; 2]) -> f64 {
    let [[a, b], [c, d]] = m;
    LAW.gives(a * d - b * c)
}

/// The determinant as a form: the grown map M (a turn, two stretches and a shear, grown from
/// doing nothing, by the linear map's own law), and det M = m₁₁·m₂₂ − m₁₂·m₂₁.
pub fn determinant_form() -> Form {
    let b = Build::<Pure>::new();
    // The linear map's own law grows the map.
    let m = grown_map(&b);
    let det = b.named(area_scale(m), DET_M);
    b.with(|form| {
        let args = form.nodes.get(det.id).map(|n| n.args.clone());
        if let Some([ad, bc]) = args.as_deref() {
            form.name(*ad, "m₁₁m₂₂");
            form.name(*bc, "m₁₂m₂₁");
            form.mark(*bc, "m₁₂m₂₁ taken from m₁₁m₂₂", 0., None);
        }
    });
    b.root(det);
    b.finish()
}

/// The area of the circle's image measured by its outline (720 sides) over the circle's,
/// signed by which way round the outline goes, from the form's entries.
fn image_area(run: &Run) -> f64 {
    let m = entries(run);
    let n = 720;
    let pts: Vec<[f64; 2]> = (0..n)
        .map(|i| {
            let a = TAU * f64::from(i) / f64::from(n);
            act(m, [a.cos(), a.sin()])
        })
        .collect();
    let mut twice = 0.;
    for (i, p) in pts.iter().enumerate() {
        let q = pts.get((i + 1) % pts.len()).copied().unwrap_or(*p);
        twice += p[0] * q[1] - q[0] * p[1];
    }
    // The outline's area against the circle's, πr²: the outline, a polygon of 720 sides,
    // falls short of the curve it follows by about (2π/720)²/6, a part in 80 000.
    twice / 2. / std::f64::consts::PI
}

fn det_rows(run: &Run) -> Vec<Observable> {
    // A turn and a shear keep areas; the stretches multiply them.
    let (_, _, d1, d2, _) = grown(run, run.t());
    vec![
        Row::new("det M", run.q(DET_M)).against(pure(d1 * d2)).row(),
        Row::new("circle's image over the circle", pure(image_area(run)))
            .against(pure(d1 * d2))
            .row(),
        Row::new("grown so far", run.q(GROWN)).row(),
    ]
}

/// The unit square and a flag in it.
const SQUARE: [[f64; 2]; 4] = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
const FLAG: [[[f64; 2]; 2]; 3] = [
    [[0.25, 0.2], [0.25, 0.8]],
    [[0.25, 0.8], [0.65, 0.8]],
    [[0.25, 0.5], [0.55, 0.5]],
];

fn det_draw(run: &Run, stage: &mut Stage) {
    let p = PLANE;
    p.grid(stage);
    let m = entries(run);
    draw_grid_image(&p, stage, m);
    let det = val(run, "det M");
    let color = if det >= 0. { ink::GREEN } else { ink::HOT };
    // The square's image, hatched, and the flag, to see it turned over when det < 0.
    for i in 1..12 {
        let u = f64::from(i) / 12.;
        p.line(stage, act(m, [u, 0.]), act(m, [u, 1.]), color, 0.4);
    }
    let corners: Vec<[f64; 2]> = SQUARE
        .iter()
        .chain(SQUARE.first())
        .map(|c| act(m, *c))
        .collect();
    p.path(stage, &corners, color, 0.004);
    for seg in FLAG {
        stage.line(
            p.to(act(m, seg[0])),
            p.to(act(m, seg[1])),
            0.004,
            ink::INK,
            0.95,
            0.3,
        );
    }
    let circle: Vec<[f64; 2]> = unit_circle().map(|v| act(m, v)).collect();
    p.path(stage, &circle, ink::GOLD, 0.0018);
    let mid = act(m, [0.5, 0.5]);
    stage.tag(
        [p.to(mid)[0], p.to(mid)[1] + 0.07],
        format!("det = {}", crate::short(det)),
        color,
        Anchor::Middle,
    );
}

fn det_plot(run: &Run) -> Plot {
    let measured = run.history_of(DET_M);
    let law: Vec<[f64; 2]> = measured
        .iter()
        .map(|q| {
            let (_, _, d1, d2, _) = grown(run, q[0]);
            [q[0], d1 * d2]
        })
        .collect();
    let t1 = measured.last().map_or(1., |q| q[0].max(1.));
    Plot {
        x: Axis::new("t", (t1 - 20.).max(0.), t1),
        y: Axis::new("det M", -3.2, 4.2),
        series: vec![
            Series::measured("m₁₁m₂₂ − m₁₂m₂₁", Trace::Line, measured, ink::GREEN),
            Series::theory("stretch across × stretch up", Trace::Line, law),
            Series::theory("zero", Trace::Level, vec![[0., 0.]]),
        ],
    }
}

fn det_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = PLANE;
    let m = entries(run);
    let mid = act(m, [0.5, 0.5]);
    algebra::places(
        run,
        &[
            DET_M.at(p.to(mid)),
            M11M22.at(p.to(act(m, [1., 0.]))),
            M12M21.at(p.to(act(m, [0., 1.]))),
            GROWN.at([0.8, 0.04]),
            STRETCH_UP.at(p.to(act(m, [0., 0.5]))),
            SHEAR.at(p.to(act(m, [0.5, 1.]))),
            SIN_TAU_PHI.at(p.to(act(m, [1., 0.5]))),
        ],
    )
}

pub static DETERMINANT_SPEC: Spec =
    Spec::new(determinant_form, det_rows, det_draw, det_plot, det_places);

pub const DETERMINANT: Lens = Lens {
    formula: Some("determinant-2x2"),
    params: MAP_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("determinant", |_| formed(&DETERMINANT_SPEC, MAP_PARAMS))
};
