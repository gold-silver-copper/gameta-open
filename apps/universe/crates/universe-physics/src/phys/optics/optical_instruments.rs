//! Lenses together, made of their formulas: a telescope, an objective of focal length f₁ and
//! an eyepiece of f₂ a gap d apart. A ray is a height and an angle; a lens of power P = 1/f
//! keeps the height and turns the angle by −P·height, and a gap keeps the angle and moves the
//! height by d·angle, each a linear map, a 2 × 2 matrix. The telescope is their product,
//! M = L(P₂)·T(d)·L(P₁): its corner D = 1 − d·P₂ is how many times the angle out is the angle
//! in, −f₁/f₂ when the gap is f₁ + f₂.

use crate::algebra::Matrix;
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::linear::{map_of, product_in, product_of};
use crate::phys::optics::power_in;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const OBJECTIVE: Slider<Centimetre> =
    Slider::new(0, Range::new("objective's focal length", 20., 100., 60.));
const EYEPIECE: Slider<Centimetre> =
    Slider::new(1, Range::new("eyepiece's focal length", 2., 15., 6.));
const BEYOND: Slider<Centimetre> = Slider::new(2, Range::new("gap beyond f₁ + f₂", -3., 3., 0.));

pub const INSTRUMENT_PARAMS: &[Param] = &[OBJECTIVE.param, EYEPIECE.param, BEYOND.param];

/// The angle a far star's light comes in at, degrees, drawn.
const STAR: f64 = 1.5;

/// The letters of the form, each with the unit it is read in.
const F1: Letter<Centimetre> = Letter::new("f₁");
const F2: Letter<Centimetre> = Letter::new("f₂");
const EXTRA: Letter<Centimetre> = Letter::new("Δ");
const P1: Letter<Dioptre> = Letter::new("P₁");
const P2: Letter<Dioptre> = Letter::new("P₂");
const GAP: Letter<Centimetre> = Letter::new("d");
const A: Letter<Pure> = Letter::new("A");
const B: Letter<Centimetre> = Letter::new("B");
const C: Letter<Dioptre> = Letter::new("C");
const D: Letter<Pure> = Letter::new("D");
/// The angle a ray on the axis has past the objective and the gap, of the angle it came in at.
const KEPT: Letter<Pure> = Letter::new("angle kept");

/// A telescope's angle out over angle in, its lenses' focal lengths `f1`, `f2` a gap `d` apart:
/// 1 − d/f₂ (−f₁/f₂ at d = f₁ + f₂).
pub fn angle_gain(f2: Q<Centimetre>, d: Q<Centimetre>) -> Q<Pure> {
    Q::new(1.) - (d / f2).to::<Pure>()
}

/// P = 1/f; d = f₁ + f₂ + Δ; M = L(P₂)·T(d)·L(P₁) =
/// [[1 − d·P₁, d], [−P₁ − P₂·(1 − d·P₁), 1 − d·P₂]].
pub fn instrument_form() -> Form {
    let b = Build::<Second>::new();
    let f1 = b.slider(OBJECTIVE, F1);
    let f2 = b.slider(EYEPIECE, F2);
    let extra = b.slider(BEYOND, EXTRA);
    // Each lens's power, a thin lens's own law.
    let p1 = b.named(power_in(&b, b.scaled(f1, &[b.convert(1e-2)])), P1);
    let p2 = b.named(power_in(&b, b.scaled(f2, &[b.convert(1e-2)])), P2);
    b.join(p2, p1);
    let gap = b.named(b.sum(&[f1, f2, extra]), GAP);
    // In centimetres: a height in cm, a power in 1/cm, a gap in cm, as pure numbers.
    let cm = b.constant::<Centimetre>(1., "cm");
    b.hush(cm);
    let per_cm = b.constant::<PerCentimetre>(1., "1/cm");
    b.hush(per_cm);
    let pw1 = b.name::<Pure>(p1 / per_cm, "P₁ a cm");
    let pw2 = b.name::<Pure>(p2 / per_cm, "P₂ a cm");
    let d = b.name::<Pure>(gap / cm, "d in cm");
    for n in [pw1, pw2, d] {
        b.hush(n);
    }
    let (one, none) = (b.number(1.), b.number(0.));
    // Each step a 2 × 2 matrix: a gap keeps the angle and moves the height by d·angle; a lens
    // keeps the height and turns the angle by −P·height.
    let gap_map = Matrix::new(&b, [[one, d], [none, one]]);
    let lens1 = Matrix::new(&b, [[one, none], [-pw1, one]]);
    let lens2 = Matrix::new(&b, [[one, none], [-pw2, one]]);
    // The telescope, one after another: the matrices multiplied (the matrix product's law).
    let after_gap = product_in(&b, gap_map, lens1);
    let whole = product_in(&b, lens2, after_gap);
    let [[p, ..], [_, kept]] = after_gap.rows;
    let kept = b.named(kept, KEPT);
    b.hush(kept);
    let [[ma, mb], [mc, md]] = whole.rows;
    for e in [ma, mb, mc, md] {
        b.join(e, p);
    }
    let a = b.named(ma, A);
    b.named(b.mul(mb, cm), B);
    b.named(b.mul(mc, per_cm), C);
    let d = b.named(md, D);
    let _ = a;
    b.root(d);
    b.finish()
}

/// One: the unit a share is read in.
const ONE: Q<Pure> = Q::new(1.);

/// The telescope's angle out over angle in from the linear maps' own law (in cm): a lens of
/// power P is the shear P turned a quarter back and forth, a gap the shear d.
fn by_maps(f1: Q<Centimetre>, f2: Q<Centimetre>, extra: Q<Centimetre>) -> f64 {
    let quarter = std::f64::consts::FRAC_PI_2;
    let lens = |f: Q<Centimetre>| {
        product_of(
            map_of(-quarter, 1., 1., 1. / f.value()),
            map_of(quarter, 1., 1., 0.),
        )
    };
    let gap = map_of(0., 1., 1., (f1 + f2 + extra).value());
    let [_, [_, d]] = product_of(lens(f2), product_of(gap, lens(f1)));
    d
}

fn rows(run: &Run) -> Vec<Observable> {
    // The law reads the sliders, not the form.
    let (f1, f2, extra) = (
        run.slider(OBJECTIVE),
        run.slider(EYEPIECE),
        run.slider(BEYOND),
    );
    vec![
        Row::new("angle out, of angle in", run.q(D))
            .against(angle_gain(f2, f1 + f2 + extra))
            .row(),
        Row::new("f₁/f₂", (f1 / f2).to::<Pure>()).row(),
        // The same angle by each step's linear map, its own law: the gap a shear d, a lens the
        // shear P turned a quarter one way and back; multiplied.
        Row::new("angle out, the maps' own law", ONE * by_maps(f1, f2, extra))
            .against(angle_gain(f2, f1 + f2 + extra))
            .row(),
        // The pair's power: none for a telescope (parallel in, parallel out), e/(f₁f₂) when the
        // lenses stand e beyond f₁ + f₂; judged against the most it swings as the gap does.
        Row::new("power of the pair", run.q(C))
            .against((extra / (f1 * f2)).to())
            .sized((BEYOND.max() / (f1 * f2)).to())
            .row(),
        // A ray's height out, of its height in: −(f₂ + gap beyond)/f₁ (the image turned over).
        // A ray on the axis keeps its angle through the objective and the gap: a shear moves the
        // height only.
        Row::new("angle past the gap, of angle in, on the axis", run.q(KEPT))
            .against(ONE)
            .row(),
        Row::new("height out, of height in", run.q(A))
            .against((-(f2 + extra) / f1).to())
            .row(),
        // A ray's height out for each radian it came in at: the whole tube, f₁ + f₂ + gap beyond.
        Row::new("height out, for each radian in", run.q(B))
            .against(f1 + f2 + extra)
            .row(),
    ]
}

/// The tube on the stage: the objective, the eyepiece, and a centimetre's length.
const AXIS_Y: f32 = 0.5;
const LEFT: f32 = 0.2;
const PER_CM: f32 = 0.011;

fn lens_x(run: &Run) -> (f32, f32) {
    (LEFT, LEFT + PER_CM * run.q(GAP).value() as f32)
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x1, x2) = lens_x(run);
    algebra::places(
        run,
        &[
            F1.at([x1, AXIS_Y - 0.24]),
            P1.at([x1, AXIS_Y + 0.24]),
            F2.at([x2, AXIS_Y - 0.2]),
            P2.at([x2, AXIS_Y + 0.2]),
            EXTRA.at([x2 - 0.06, AXIS_Y + 0.3]),
            GAP.at([(x1 + x2) / 2., AXIS_Y + 0.28]),
            A.at([(x1 + x2) / 2. - 0.1, AXIS_Y - 0.3]),
            B.at([(x1 + x2) / 2., AXIS_Y - 0.3]),
            C.at([(x1 + x2) / 2. + 0.1, AXIS_Y - 0.3]),
            D.at([x2 + 0.15, AXIS_Y - 0.15]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // Three rays of a far star, parallel, through the objective; each carried by the form's
    // matrices: its height and angle after the objective, across the gap, out of the eyepiece.
    let (x1, x2) = lens_x(run);
    let (p1, p2) = (run.q(P1).value() / 100., run.q(P2).value() / 100.);
    let gap = run.q(GAP).value();
    stage.line(
        [0.05, AXIS_Y],
        [1.55, AXIS_Y],
        kit::pen::HAIR,
        ink::DIM,
        1.,
        0.,
    );
    for (x, h) in [(x1, 0.18f32), (x2, 0.1)] {
        stage.line(
            [x, AXIS_Y - h],
            [x, AXIS_Y + h],
            kit::pen::BOLD,
            ink::COOL,
            0.8,
            0.3,
        );
    }
    let theta = STAR.to_radians();
    let up = |y: f64| AXIS_Y - PER_CM * y as f32;
    for y0 in [-6., 0., 6.] {
        // Before: parallel, at θ; after the objective: θ − P₁·y; across: y + d·θ'.
        let t1 = theta - p1 * y0;
        let y1 = y0 + gap * t1;
        let t2 = t1 - p2 * y1;
        let start = [0.05, up(y0 - theta * f64::from((x1 - 0.05) / PER_CM))];
        stage.line(start, [x1, up(y0)], kit::pen::FINE, ink::GOLD, 0.8, 0.2);
        stage.line(
            [x1, up(y0)],
            [x2, up(y1)],
            kit::pen::FINE,
            ink::GOLD,
            0.8,
            0.2,
        );
        let reach = f64::from((1.5 - x2) / PER_CM);
        stage.line(
            [x2, up(y1)],
            [1.5, up(y1 + reach * t2)],
            kit::pen::FINE,
            ink::HOT,
            0.9,
            0.3,
        );
    }
    kit::note(
        stage,
        format!(
            "a star {STAR}° off the axis, seen {}° off",
            crate::short(STAR * run.q(D).value())
        ),
    );
}

fn plot(run: &Run) -> Plot {
    // The angle gain against the eyepiece's focal length, the objective as set, at the gap
    // as set beyond f₁ + f₂; and the telescope now.
    let f1 = run.slider(OBJECTIVE);
    let extra = run.slider(BEYOND);
    let law = move |f2: Q<Centimetre>| angle_gain(f2, f1 + f2 + extra);
    let low = law(Q::new(2.)).value();
    Graph::<Centimetre, Pure>::new(
        Axis::new("eyepiece's focal length", 2., 15.),
        Axis::new("angle out, of angle in", low.min(0.) * 1.05, 0.5),
    )
    .law(law)
    .measured(
        "the telescope",
        Trace::Dots,
        [(run.q(F2), run.q(D))],
        ink::GOLD,
    )
    .done()
}

pub static INSTRUMENT_SPEC: Spec = Spec::new(instrument_form, rows, draw, plot, places);

pub const OPTICAL_INSTRUMENTS: crate::Lens = crate::Lens {
    scale: Some(-1),
    params: INSTRUMENT_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("optical-instruments", "4D", |_| {
        Box::new(Algebra::new(&INSTRUMENT_SPEC, INSTRUMENT_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&INSTRUMENT_SPEC, INSTRUMENT_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        a.step(crate::dt!(1. / 60.));
        a
    }

    fn off(a: &Algebra, name: &str) -> f64 {
        a.observables()
            .into_iter()
            .find(|o| o.name() == name)
            .and_then(|o| o.off())
            .unwrap_or(1.)
    }

    #[test]
    fn the_product_of_the_matrices_turns_the_angle_by_minus_f1_over_f2() {
        for v in [[60., 6., 0.], [100., 2., 0.], [20., 15., 2.5]] {
            let a = run(&v, None);
            // Multiplied by hand, in metres: L(P₂)·T(d)·L(P₁).
            let (p1, p2, d) = (100. / v[0], 100. / v[1], (v[0] + v[1] + v[2]) / 100.);
            let l = |p: f64| [[1., 0.], [-p, 1.]];
            let t = [[1., d], [0., 1.]];
            let mul = |x: [[f64; 2]; 2], y: [[f64; 2]; 2]| {
                [
                    [
                        x[0][0] * y[0][0] + x[0][1] * y[1][0],
                        x[0][0] * y[0][1] + x[0][1] * y[1][1],
                    ],
                    [
                        x[1][0] * y[0][0] + x[1][1] * y[1][0],
                        x[1][0] * y[0][1] + x[1][1] * y[1][1],
                    ],
                ]
            };
            let m = mul(l(p2), mul(t, l(p1)));
            assert!((a.run.q(A).value() - m[0][0]).abs() < 1e-12, "{v:?}");
            assert!((a.run.q(B).value() - 100. * m[0][1]).abs() < 1e-9, "{v:?}");
            assert!((a.run.q(C).value() - m[1][0]).abs() < 1e-9, "{v:?}");
            assert!((a.run.q(D).value() - m[1][1]).abs() < 1e-12, "{v:?}");
            if v[2] == 0. {
                assert!((m[1][1] + v[0] / v[1]).abs() < 1e-12);
                assert!(m[1][0].abs() < 1e-12);
            }
        }
    }

    #[test]
    fn without_the_lenses_powers_or_the_product_a_row_breaks() {
        let v = [60., 6., 0.];
        let name = "angle out, of angle in";
        assert!(off(&run(&v, None), name) < 1e-9);
        // Parts in order: the lenses' powers, the matrices multiplied.
        for i in 0..2 {
            assert!(off(&run(&v, Some(i)), name) > 0.5, "{i}");
        }
    }
}
