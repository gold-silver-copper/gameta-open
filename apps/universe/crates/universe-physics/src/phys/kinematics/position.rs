//! A walk in two legs, made of its formulas: the first leg east, the second turned by an
//! angle, its parts across and up; the displacement is the two legs added head to tail, and
//! is shorter than the path walked unless the walk goes straight.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{added, along_axis, toward};
use crate::math::trigonometry::hypotenuse;
use crate::phys::kinematics::quantity_of;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

const FIRST: Slider<Metre> = Slider::new(0, Range::new("first leg", 1., 8., 5.));
const SECOND: Slider<Metre> = Slider::new(1, Range::new("second leg", 1., 8., 4.));
const TURN: Slider<Degree> = Slider::new(2, Range::new("turn", 0., 180., 60.));

pub const POSITION_PARAMS: &[Param] = &[FIRST.param, SECOND.param, TURN.param];

const A_SET: Letter<Metre> = Letter::new("a set");
const B_SET: Letter<Metre> = Letter::new("b set");
const METRE: Letter<Metre> = Letter::new("1 m");
const NA: Letter<Pure> = Letter::new("a in m");
const NB: Letter<Pure> = Letter::new("b in m");
const A: Letter<Metre> = Letter::new("a");
const B: Letter<Metre> = Letter::new("b");
const TH: Letter<Degree> = Letter::new("θ");
const BX: Letter<Metre> = Letter::new("bx");
const BY: Letter<Metre> = Letter::new("by");
const DX: Letter<Metre> = Letter::new("Δx");
const DY: Letter<Metre> = Letter::new("Δy");
const D: Letter<Metre> = Letter::new("|Δr|");
const TO_RAD: Letter<PerDegree> = Letter::new("π/180");

/// The displacement from the place `from` to the place `to`: the one taken from the other.
fn between<'b, T: Unit, D: Dimension, const K: usize>(
    _b: &'b Build<T>,
    from: Vector<'b, D, K>,
    to: Vector<'b, D, K>,
) -> Vector<'b, D, K> {
    to - from
}

/// Position's own law, as a part of another lens's form: the displacement from the place
/// `from` to the place `to`, marked there as this lens (its components taken away together).
pub fn displacement<'b, T: Unit, D: Dimension, const K: usize>(
    b: &'b Build<T>,
    from: Vector<'b, D, K>,
    to: Vector<'b, D, K>,
) -> Vector<'b, D, K> {
    b.entry("position", || {
        let d = between(b, from, to);
        if let Some((x, others)) = d.xs.split_first() {
            b.mark(*x, "the displacement", 0., Some("position"));
            for o in others {
                b.join(*o, *x);
                b.hush(*o);
            }
        }
        d
    })
}

static LAW: crate::law::Law = crate::law::Law::new("position");

/// Position's own law, as a law called: the displacement from the place `from` to the place
/// `to`.
pub fn displacement_of<const K: usize>(from: [f64; K], to: [f64; K]) -> [f64; K] {
    let mut d = to;
    for (x, f) in d.iter_mut().zip(from) {
        *x -= f;
    }
    LAW.gives(d)
}

/// [`displacement`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let at = |x: f64| Vector::new(&b, [b.constant::<Metre>(x, "x")]);
    displacement(&b, at(1.), at(3.));
    b.finish()
}

/// Each leg set is so many metres, and its length that count times a metre, by the
/// quantity's own law. The first leg along the first axis, the second an arrow of length b at
/// θ (bx, by), by the vector's own law; the two added head to tail by the vector sum's; the
/// displacement (Δx, Δy) from the start to where they end, and its length |Δr| by
/// Pythagoras's.
pub fn position_form() -> Form {
    let b = Build::<Second>::new();
    let metre = b.constant_as(1., METRE);
    b.hush(metre);
    let leg = |s, set, count, l| {
        let n = b.named(b.slider(s, set) / metre, count);
        b.hush(n);
        b.named(quantity_of(&b, n, metre), l)
    };
    let a = leg(FIRST, A_SET, NA, A);
    let l = leg(SECOND, B_SET, NB, B);
    let deg = b.slider(TURN, TH);
    let rad = b.constant_as(std::f64::consts::PI / 180., TO_RAD);
    b.hush(rad);
    let th = b.mul(deg, rad);
    let first = along_axis::<Second, _, 2>(&b, a, 0);
    let second = toward(&b, l, th);
    // One vector part: the second arrow is taken away with the first.
    for o in second.xs {
        b.join(o, first.xs[0]);
    }
    b.named(second.xs[0], BX);
    b.named(second.xs[1], BY);
    let end = added(&b, first, &[second]);
    let start = Vector::new(&b, [b.zero(), b.zero()]);
    let [dx, dy] = between(&b, start, end).xs;
    let dx = b.named(dx, DX);
    let dy = b.named(dy, DY);
    let d = b.named(hypotenuse(&b, dx, dy), D);
    b.root(d);
    b.finish()
}

/// The displacement by the law of cosines, worked apart from the parts.
fn cosines(a: Q<Metre>, b: Q<Metre>, turn: Q<Degree>) -> Q<Metre> {
    (a * a + b * b + a * b * (2. * turn.cos())).sqrt().to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let (a, b) = (run.q(A), run.q(B));
    let v = &run.params;
    vec![
        // The law from the legs as set, apart from the metres the form counts them in.
        Row::new("displacement", run.q(D))
            .against(cosines(FIRST.read(v), SECOND.read(v), TURN.read(v)))
            .row(),
        Row::new("path walked", a + b).row(),
        Row::new("across", run.q(DX)).row(),
        Row::new("up", run.q(DY)).row(),
    ]
}

/// The start on the stage and stage units a metre.
const START: [f32; 2] = [0.45, 0.72];
const SCALE: f32 = 0.06;

fn at(x: f64, y: f64) -> [f32; 2] {
    [START[0] + x as f32 * SCALE, START[1] - y as f32 * SCALE]
}

/// Where the walker is: along the first leg, then the second, a metre a second, and a
/// second's rest at the end.
fn walker(run: &Run) -> [f64; 2] {
    let (a, b) = (run.q(A).value(), run.q(B).value());
    let (bx, by) = (run.q(BX).value(), run.q(BY).value());
    let s = run.t() % (a + b + 1.);
    if s < a {
        [s, 0.]
    } else {
        let f = ((s - a) / b).min(1.);
        [a + f * bx, f * by]
    }
}

fn draw(run: &Run, stage: &mut Stage) {
    // A grid a metre a square.
    for i in -7..=17 {
        let x = START[0] + i as f32 * SCALE;
        stage.line([x, 0.08], [x, 0.92], kit::pen::HAIR, ink::DIM, 0.25, 0.);
    }
    for j in -3..=10 {
        let y = START[1] - j as f32 * SCALE;
        stage.line([0.03, y], [1.57, y], kit::pen::HAIR, ink::DIM, 0.25, 0.);
    }
    let (a, bx, by) = (run.q(A).value(), run.q(BX).value(), run.q(BY).value());
    let (dx, dy) = (run.q(DX).value(), run.q(DY).value());
    let o = at(0., 0.);
    let corner = at(a, 0.);
    stage.arrow(o, corner, kit::pen::LINE, ink::COOL, 0.9, 0.2);
    stage.arrow(corner, at(a + bx, by), kit::pen::LINE, ink::COOL, 0.9, 0.2);
    stage.arrow(o, at(dx, dy), kit::pen::LINE, ink::GOLD, 1., 0.4);
    kit::ball(stage, o, 0.012, ink::MUTED, 0.);
    let [x, y] = walker(run);
    kit::ball(stage, at(x, y), 0.016, ink::WARM, 0.3);
    kit::note(stage, "blue: the legs walked; gold: the displacement");
}

/// The displacement against the turn: as long as both legs straight on, as short as their
/// difference turned right back.
fn plot(run: &Run) -> Plot {
    let (a, b) = (run.q(A), run.q(B));
    Graph::<Degree, Metre>::new(
        Axis::new("turn", 0., 180.),
        Axis::new("displacement", 0., (FIRST.max() + SECOND.max()).value()),
    )
    .law(|t| cosines(a, b, t))
    .now((run.q(TH), run.q(D)), ink::GOLD)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, bx, by) = (run.q(A).value(), run.q(BX).value(), run.q(BY).value());
    let (dx, dy) = (run.q(DX).value(), run.q(DY).value());
    algebra::places(
        run,
        &[
            A_SET.at(at(a / 4., -0.6)),
            A.at(at(a / 2., 0.)),
            B_SET.at(at(a + bx / 4., by / 4.)),
            B.at(at(a + bx / 2., by / 2.)),
            TH.at(at(a, 0.)),
            BX.at(at(a + bx / 2., 0.)),
            BY.at(at(a + bx, by / 2.)),
            DX.at(at(dx / 2., -0.5)),
            DY.at(at(dx, dy / 2.)),
            D.at(at(dx / 2., dy / 2.)),
        ],
    )
}

pub static POSITION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(position_form, rows, draw, plot, places)
};

pub const POSITION: crate::Lens = crate::Lens {
    scale: Some(1),
    params: POSITION_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("position", "4A", |_| {
        Box::new(Algebra::new(&POSITION_SPEC, POSITION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn walk(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&POSITION_SPEC, POSITION_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        m.step(crate::dt!(0.1));
        m
    }

    #[test]
    fn the_displacement_is_the_law_of_cosines_and_never_longer_than_the_path() {
        // 3 m then 4 m at a right angle: 5 m, worked here.
        let m = walk(&[3., 4., 90.], None);
        assert!((m.run.q(D).value() - 5.).abs() < 1e-9);
        for turn in [0., 30., 90., 150., 180.] {
            let m = walk(&[5., 4., turn], None);
            let c = (25f64 + 16. + 40. * turn.to_radians().cos()).sqrt();
            let d = m.run.q(D).value();
            assert!((d - c).abs() < 1e-9 && d <= 9. + 1e-9, "{turn}: {d}");
        }
        // Straight on, the path; turned right back, the difference.
        assert!((walk(&[5., 4., 0.], None).run.q(D).value() - 9.).abs() < 1e-9);
        assert!((walk(&[5., 4., 180.], None).run.q(D).value() - 1.).abs() < 1e-9);
    }

    #[test]
    fn without_the_legs_parts_or_their_sum_the_displacement_is_wrong() {
        let law = (25f64 + 16. + 40. * 60f64.to_radians().cos()).sqrt();
        // The legs' quantities, the vector part, their sum and Pythagoras's length.
        let parts = position_form().parts().len();
        assert_eq!(parts, 5);
        for k in 0..parts {
            let d = walk(&[5., 4., 60.], Some(k)).run.q(D).value();
            assert!((d - law).abs() > 0.1 * law, "{k}: {d}");
        }
    }
}
