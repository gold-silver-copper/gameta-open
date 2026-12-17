//! A double integral: the volume under a surface over a rectangle, as slices: each slice's area
//! ∫ f dx at its y, then those areas added up over y. Sliced the other way it comes out the
//! same (Fubini).

use super::plane::{field, joined_as_one};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::calculus::{area_under, by_antiderivative, volume_by_slices};
use crate::math::pure;
use crate::math::trigonometry::sine;
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};

const WIDTH: Slider<Pure> = Slider::new(0, Range::new("width", 0.5, 3., 2.).sym("A"));
const DEPTH: Slider<Pure> = Slider::new(1, Range::new("depth", 0.5, 2., 1.5).sym("B"));
const LIFT: Slider<Pure> = Slider::new(2, Range::new("lift", 0., 1., 0.3).sym("c"));

pub const DOUBLE_PARAMS: &[Param] = &[WIDTH.param, DEPTH.param, LIFT.param];

const F: Letter<Pure> = Letter::new("f");
const INT_F_DX: Letter<Pure> = Letter::new("∫ f dx");
const INT_F_DY: Letter<Pure> = Letter::new("∫ f dy");
const INT2_F_DA: Letter<Pure> = Letter::new("∬ f dA");
const INT2_F_DA_THE_OTHER_WAY: Letter<Pure> = Letter::new("∬ f dA, the other way");
const A: Letter<Pure> = Letter::new("A");
const B: Letter<Pure> = Letter::new("B");
const C: Letter<Pure> = Letter::new("c");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");

/// f(x, y) = y·sin x + c over 0..A by 0..B (the sine's own law); the slice areas ∫ f dx (a
/// function of y) and ∫ f dy (of x); the volume each way, a definite integral of the other
/// (each the integral's own law).
pub fn double_form() -> Form {
    let bb = Build::<Pure>::new();
    let a = bb.slider(WIDTH, A);
    let b = bb.slider(DEPTH, B);
    let c = bb.slider(LIFT, C);
    let x = bb.named(bb.axis::<Pure>(0), X);
    let y = bb.named(bb.axis::<Pure>(1), Y);
    let height = bb.named(y * sine(&bb, x) + c, F);
    let zero = bb.zero::<One>();
    let slice = bb.named(area_under(&bb, height, x, zero, a), INT_F_DX);
    let volume = bb.named(area_under(&bb, slice, y, zero, b), INT2_F_DA);
    let across = bb.named(area_under(&bb, height, y, zero, b), INT_F_DY);
    let other = bb.named(area_under(&bb, across, x, zero, a), INT2_F_DA_THE_OTHER_WAY);
    joined_as_one(&bb, &[slice, volume, across, other]);
    bb.root(volume);
    bb.finish()
}

/// The volume as its slices across x added up (areas and volumes' own law), each slice's area
/// (1 − cos A)·y + c·A.
fn by_slices(run: &Run) -> f64 {
    let (a, b, c) = (run.get_param(0), run.get_param(1), run.get_param(2));
    volume_by_slices(|y| (1. - a.cos()) * y + c * a, 0., b)
}

/// The slice at y = B/2 by its antiderivative's ends, F(A) − F(0) with F(x) = −y·cos x + c·x,
/// by the fundamental theorem's own code (none if F's slope were not f).
fn by_ends(run: &Run) -> Option<f64> {
    let (a, b, c) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let y = b / 2.;
    by_antiderivative(|x| y * x.sin() + c, |x| -y * x.cos() + c * x, 0., a)
}

/// The law by hand: ∫₀ᴬ∫₀ᴮ (y sin x + c) dy dx = (1 − cos A)·B²/2 + c·A·B.
pub fn double_law(a: f64, b: f64, c: f64) -> f64 {
    (1. - a.cos()) * b * b / 2. + c * a * b
}

fn double_rows(run: &Run) -> Vec<Observable> {
    let (a, b, c) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let law = double_law(a, b, c);
    let y = b / 2.;
    vec![
        Row::new("∬ f dA, slices across x", run.q(INT2_F_DA))
            .against(pure(law))
            .row(),
        Row::new("∬ f dA, slices across y", run.q(INT2_F_DA_THE_OTHER_WAY))
            .against(pure(law))
            .row(),
        Row::new("the slice at y = B/2", pure(field(run, "∫ f dx", 0., y)))
            .against(pure((1. - a.cos()) * y + c * a))
            .row(),
        Row::new("∬ f dA, its slices added up", pure(by_slices(run)))
            .against(pure(law))
            .row(),
        match by_ends(run) {
            Some(v) => Row::new(
                "the slice at y = B/2, by its antiderivative's ends",
                pure(v),
            )
            .against(pure(field(run, "∫ f dx", 0., y)))
            .checks("fundamental-theorem")
            .row(),
            None => Row::new("the fundamental theorem finds no antiderivative", pure(0.)).row(),
        },
    ]
}

/// The rectangle's frame: x across from 0 to 3, y up from 0 to 2, as an oblique box whose
/// height is f.
const ORIGIN: [f32; 2] = [0.2, 0.8];
const PER_X: f32 = 0.24;
const PER_Y: [f32; 2] = [0.16, -0.1];
const PER_F: f32 = 0.16;

fn at(x: f64, y: f64, z: f64) -> [f32; 2] {
    [
        ORIGIN[0] + PER_X * x as f32 + PER_Y[0] * y as f32,
        ORIGIN[1] + PER_Y[1] * y as f32 - PER_F * z as f32,
    ]
}

fn double_draw(run: &Run, stage: &mut Stage) {
    let (a, b) = (run.get_param(0), run.get_param(1));
    // The floor, then slices across x at steps of y, back to front, each drawn as its curve
    // over the floor and filled down to it.
    stage.path(
        &[
            at(0., 0., 0.),
            at(a, 0., 0.),
            at(a, b, 0.),
            at(0., b, 0.),
            at(0., 0., 0.),
        ],
        kit::pen::FINE,
        ink::WALL,
        0.9,
        0.,
    );
    let slices = 10;
    for j in (0..=slices).rev() {
        let y = b * f64::from(j) / f64::from(slices);
        let pts: Vec<[f32; 2]> = (0..=40)
            .map(|i| {
                let x = a * f64::from(i) / 40.;
                at(x, y, field(run, "f", x, y))
            })
            .collect();
        for w in pts.windows(2) {
            if let [p, q] = w {
                let (fp, fq) = ([p[0], at(0., y, 0.)[1]], [q[0], at(0., y, 0.)[1]]);
                stage.path(&[*p, *q, fq, fp], 0.001, ink::VIOLET, 0.12, 0.);
            }
        }
        let mid = j == slices / 2;
        stage.path(
            &pts,
            if mid { kit::pen::LINE } else { kit::pen::FINE },
            if mid { ink::GOLD } else { ink::VIOLET },
            0.9,
            if mid { 0.4 } else { 0.15 },
        );
    }
    // Each slice's area against its y, beside the box: their area is the volume.
    let (x0, base, w, tall) = (1.12, 0.84, 0.36, 0.5);
    let top = (2. * b + 1.).max(0.1);
    let n = 24;
    for j in 0..n {
        let y = b * (f64::from(j) + 0.5) / f64::from(n);
        let area = field(run, "∫ f dx", 0., y);
        let h = tall * (area / top) as f32;
        let xa = x0 + w * j as f32 / n as f32;
        stage.rect(
            [xa + 0.002, base - h],
            [xa + w / n as f32 - 0.002, base],
            0.,
            ink::GOLD,
            0.5,
            0.2,
        );
    }
    stage.line(
        [x0, base],
        [x0 + w, base],
        kit::pen::HAIR,
        ink::MUTED,
        0.9,
        0.,
    );
    stage.tag(
        [x0, base + 0.04],
        "slice areas over y",
        ink::MUTED,
        Anchor::Start,
    );
    stage.tag(
        [x0, base - tall - 0.04],
        format!("∬ f dA {}", short(run.get("∬ f dA"))),
        ink::INK,
        Anchor::Start,
    );
}

fn double_plot(run: &Run) -> Plot {
    let (a, b, c) = (run.get_param(0), run.get_param(1), run.get_param(2));
    Plot {
        x: Axis::new("y", 0., b),
        y: Axis::new("∫ f dx", 0., 2. * 2. + 3.),
        series: vec![
            Series::measured(
                "each slice's area",
                Trace::Line,
                crate::curve(0., b, 60, |y| field(run, "∫ f dx", 0., y)),
                ink::GOLD,
            ),
            Series::law("(1 − cos A)·y + c·A", 0., b, 60, |y| {
                (1. - a.cos()) * y + c * a
            }),
        ],
    }
}

fn double_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, b) = (run.get_param(0), run.get_param(1));
    algebra::places(
        run,
        &[
            F.at(at(a * 0.6, b * 0.5, field(run, "f", a * 0.6, b * 0.5))),
            INT_F_DX.at(at(a * 0.3, b * 0.5, 0.)),
            INT_F_DY.at(at(a * 0.8, b * 0.2, 0.)),
            INT2_F_DA.at([1.2, 0.3]),
            INT2_F_DA_THE_OTHER_WAY.at([1.35, 0.3]),
            A.at(at(a, 0., 0.)),
            B.at(at(0., b, 0.)),
            C.at(at(0., 0., run.get_param(2))),
            X.at(at(a * 0.5, 0., 0.)),
            Y.at(at(0., b * 0.5, 0.)),
        ],
    )
}

pub static DOUBLE_SPEC: Spec = Spec::new(
    double_form,
    double_rows,
    double_draw,
    double_plot,
    double_places,
);

pub const MULTIPLE_INTEGRAL: Lens = Lens {
    params: DOUBLE_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("multiple-integral", |_| {
        Box::new(Algebra::new(&DOUBLE_SPEC, DOUBLE_PARAMS))
    })
};

static LAW: crate::law::Law = crate::law::Law::new("multiple-integral");

/// The double integral's own law, as a law called: ∬ f(x, y) over the box [x0, x1]×[y0, y1],
/// an integral of integrals, each by the integral's own law with `steps` pieces.
pub fn double_integral(
    f: impl Fn(f64, f64) -> f64,
    [x0, x1]: [f64; 2],
    [y0, y1]: [f64; 2],
    steps: usize,
) -> f64 {
    LAW.gives(crate::math::calculus::area_of(
        |x| crate::math::calculus::area_of(|y| f(x, y), y0, y1, steps),
        x0,
        x1,
        steps,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_volume_is_the_slices_added_up_either_way() {
        let mut m = Algebra::new(&DOUBLE_SPEC, DOUBLE_PARAMS);
        for &(a, b, c) in &[(2., 1.5, 0.3), (0.5, 2., 0.), (3., 0.5, 1.)] {
            m.set(&[a, b, c]);
            m.step(crate::dt!(0.05));
            // A fine midpoint sum over the rectangle, apart from the rule the integrals use.
            let n = 600;
            let (dx, dy) = (a / f64::from(n), b / f64::from(n));
            let mut sum = 0.;
            for i in 0..n {
                for j in 0..n {
                    let (x, y) = ((f64::from(i) + 0.5) * dx, (f64::from(j) + 0.5) * dy);
                    sum += (y * x.sin() + c) * dx * dy;
                }
            }
            assert!((sum - double_law(a, b, c)).abs() < 1e-5);
            assert!((m.run.get("∬ f dA") - double_law(a, b, c)).abs() < 1e-9);
            assert!((m.run.get("∬ f dA, the other way") - double_law(a, b, c)).abs() < 1e-9);
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_volume() {
        super::super::plane::every_part_moves_a_row(
            &MULTIPLE_INTEGRAL,
            &DOUBLE_SPEC,
            DOUBLE_PARAMS,
        );
    }
}
