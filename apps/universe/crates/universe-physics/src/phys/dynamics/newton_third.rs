//! Two skaters push off each other with a squeezed spring between them, made of its formulas:
//! the spring pushes the right skater on, F, and the left one back as hard, −F; each speeds up
//! by its own push over its own mass, and they glide apart, the lighter faster.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::along_axis;
use crate::math::number::negative_of;
use crate::phys::dynamics::accel;
use crate::phys::letters::{A1, A2, F, K, L, M1, M2, V1, V2, X1, X2};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const LEFT_MASS: Slider<Kilogram> =
    Slider::new(0, Range::new("left skater's mass", 20., 100., 70.));
const RIGHT_MASS: Slider<Kilogram> =
    Slider::new(1, Range::new("right skater's mass", 20., 100., 40.));

pub const NEWTON_THIRD_PARAMS: &[Param] = &[LEFT_MASS.param, RIGHT_MASS.param];

const SQUEEZE: Letter<Metre> = Letter::new("s");
const BACK: Letter<Newton> = Letter::new("−F");

/// The spring's stiffness, its length, how far it starts squeezed.
const STIFF: f64 = 2000.;
const LENGTH: f64 = 0.6;
const SQUEEZED: f64 = 0.2;
/// The spring's stiffness and how far it is squeezed, as quantities.
const STIFFNESS: Q<NewtonPerMetre> = Q::new(STIFF);
const SQUEEZING: Q<Metre> = Q::new(SQUEEZED);
/// Each run's length.
const RUN: f64 = 4.5;

/// The push back: as hard as the push `f`, the other way, each part the negatives' own law
/// (one part: taken away together).
fn pushed_back<'b, T: Unit, D: Dimension, const K: usize>(
    b: &'b Build<T>,
    f: Vector<'b, D, K>,
) -> Vector<'b, D, K> {
    let back = f.xs.map(|x| negative_of(b, x));
    if let Some((first, others)) = back.split_first() {
        for o in others {
            b.join(*o, *first);
        }
    }
    Vector::new(b, back)
}

/// Newton's third law, as a part of another lens's form: the push back on the body that
/// pushes with `f`, as hard and the other way, marked there as this lens (its components taken
/// away together).
pub fn reaction<'b, T: Unit, D: Dimension, const K: usize>(
    b: &'b Build<T>,
    f: Vector<'b, D, K>,
) -> Vector<'b, D, K> {
    b.entry("newton-third", || {
        let r = pushed_back(b, f);
        if let Some((x, others)) = r.xs.split_first() {
            b.mark(*x, "the push back, as hard", 0., Some("newton-third"));
            for o in others {
                b.join(*o, *x);
                b.hush(*o);
            }
        }
        r
    })
}

/// [`reaction`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    reaction(&b, Vector::new(&b, [b.constant::<Newton>(3., "F")]));
    b.finish()
}

/// s = (L − (x₂ − x₁)) while they touch; F = k·s on the right, an arrow along the ice by the
/// vector's own law, −F on the left by the third law's; a = F/m by the second law's;
/// v = ∫a dt, x = ∫v dt; they start L − 0.2 m apart.
pub fn newton_third_form() -> Form {
    let b = Build::<Second>::new();
    let m1 = b.slider(LEFT_MASS, M1);
    let m2 = b.slider(RIGHT_MASS, M2);
    let k = b.constant_as(STIFF, K);
    let l = b.constant_as(LENGTH, L);
    let start = b.constant::<Metre>(LENGTH - SQUEEZED, "d₀");
    b.hush(start);
    let x1 = b.integral_as(X1);
    let x2 = b.named(b.integral::<Metre>(Some(start)), X2);
    let v1 = b.integral_as(V1);
    let v2 = b.integral_as(V2);
    let gap = x2 - x1;
    let touching = b.less(gap, l);
    let s = b.named(b.scaled(l - gap, &[touching]), SQUEEZE);
    let push = along_axis::<Second, _, 1>(&b, b.mul(k, s), 0);
    let [f] = push.xs;
    let f = b.named(f, F);
    let [back] = pushed_back(&b, push).xs;
    let back = b.named(back, BACK);
    let a1 = b.named(accel(&b, back, m1), A1);
    let a2 = b.named(accel(&b, f, m2), A2);
    b.feed(v1, a1);
    b.feed(v2, a2);
    b.feed(x1, v1);
    b.feed(x2, v2);
    b.root(x2);
    b.finish()
}

fn after(run: &mut Run) {
    if run.t() > RUN {
        run.restart();
    }
}

/// The speeds they glide apart at, worked apart from the spring's energy ½ k s₀ shared so
/// that the two momenta add to nothing.
fn apart(m1: Q<Kilogram>, m2: Q<Kilogram>) -> (Q<MetrePerSecond>, Q<MetrePerSecond>) {
    let energy: Q<Joule> = (STIFFNESS * SQUEEZING * SQUEEZING * 0.5).to();
    let v2: Q<MetrePerSecond> = (energy * m1 * 2. / (m2 * (m1 + m2))).sqrt().to();
    let v1: Q<MetrePerSecond> = -(m2 * v2 / m1).to::<MetrePerSecond>();
    (v1, v2)
}

fn rows(run: &Run) -> Vec<Observable> {
    let v = &run.params;
    let (l1, l2) = apart(LEFT_MASS.read(v), RIGHT_MASS.read(v));
    // Each handed as much momentum as the other: the right one's against the left one's, turned.
    let p1: Q<KilogramMetrePerSecond> = (run.q(M1) * run.q(V1)).to();
    let p2: Q<KilogramMetrePerSecond> = (run.q(M2) * run.q(V2)).to();
    // Once the spring has let go of both, their speeds from then on.
    let pushed = run.q(SQUEEZE).value() <= 0.;
    let (left, right) = (
        Row::new("left skater", run.q(V1)),
        Row::new("right skater", run.q(V2)),
    );
    let (left, right) = if pushed {
        (left.against(l1).row(), right.against(l2).row())
    } else {
        (left.row(), right.row())
    };
    vec![
        left,
        right,
        Row::new("right skater's momentum", p2).against(-p1).row(),
        Row::new("push on the right", run.q(F)).row(),
        Row::new("push on the left", run.q(BACK)).row(),
    ]
}

const MIDDLE: f32 = 0.7;
const SCALE: f32 = 0.18;
const ICE: f32 = 0.7;

fn draw(run: &Run, stage: &mut Stage) {
    kit::wash(stage, [0.03, ICE], [1.57, 0.95], ink::COOL, 0.12);
    stage.line([0.03, ICE], [1.57, ICE], kit::pen::FINE, ink::COOL, 0.5, 0.);
    let (x1, x2) = (run.q(X1).value() as f32, run.q(X2).value() as f32);
    let at = |x: f32| MIDDLE + x * SCALE;
    let size = |m: f64| 0.06 + 0.0012 * m as f32;
    let (h1, h2) = (size(run.q(M1).value()), size(run.q(M2).value()));
    kit::block(
        stage,
        [at(x1) - 0.05, ICE - 2. * h1],
        [at(x1), ICE],
        ink::WARM,
        0.,
    );
    kit::block(
        stage,
        [at(x2), ICE - 2. * h2],
        [at(x2) + 0.05, ICE],
        ink::COOL,
        0.,
    );
    let s = run.q(SQUEEZE).value();
    if s > 0. {
        kit::Spring {
            from: [at(x1), ICE - 0.05],
            to: [at(x2), ICE - 0.05],
            coils: 6,
            radius: 0.02,
        }
        .draw(stage);
    }
    // The two pushes, each its sign as the model has it, to one scale.
    let per = 0.0002;
    let (f, back) = (run.q(F).value() as f32, run.q(BACK).value() as f32);
    kit::push(
        stage,
        [at(x2) + 0.025, ICE - 2. * h2 - 0.03],
        [f * per, 0.],
        ink::GOLD,
    );
    kit::push(
        stage,
        [at(x1) - 0.025, ICE - 2. * h1 - 0.03],
        [back * per, 0.],
        ink::GOLD,
    );
    for (x, v, c) in [
        (at(x1) - 0.025, run.q(V1).value(), ink::WARM),
        (at(x2) + 0.025, run.q(V2).value(), ink::COOL),
    ] {
        stage.tag(
            [x, ICE + 0.06],
            format!("{} m/s", crate::short(v)),
            c,
            Anchor::Middle,
        );
    }
    kit::note(
        stage,
        "gold: the spring's push on each, while it touches both",
    );
}

/// The left skater's speed against the right's mass: the heavier the other, the faster back.
fn plot(run: &Run) -> Plot {
    let m1 = LEFT_MASS.read(&run.params);
    let (top, _) = apart(Q::new(20.), Q::new(100.));
    Graph::<Kilogram, MetrePerSecond>::new(
        Axis::new("right skater", 20., 100.),
        Axis::new("left skater, after", top.value() * 1.1, 0.),
    )
    .law(|m2| apart(m1, m2).0)
    .measured(
        "now",
        Trace::Dots,
        [(RIGHT_MASS.read(&run.params), run.q(V1))],
        ink::WARM,
    )
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x1, x2) = (run.q(X1).value() as f32, run.q(X2).value() as f32);
    let at = |x: f32| MIDDLE + x * SCALE;
    algebra::places(
        run,
        &[
            M1.at([at(x1) - 0.025, ICE - 0.05]),
            M2.at([at(x2) + 0.025, ICE - 0.05]),
            F.at([at(x2) + 0.05, ICE - 0.2]),
            BACK.at([at(x1) - 0.05, ICE - 0.2]),
            SQUEEZE.at([(at(x1) + at(x2)) / 2., ICE - 0.05]),
            K.at([(at(x1) + at(x2)) / 2., ICE - 0.09]),
            L.at([(at(x1) + at(x2)) / 2., ICE - 0.12]),
            X1.at([at(x1), ICE + 0.1]),
            X2.at([at(x2), ICE + 0.1]),
            V1.at([at(x1) - 0.08, ICE + 0.06]),
            V2.at([at(x2) + 0.08, ICE + 0.06]),
            A1.at([at(x1) - 0.1, ICE - 0.15]),
            A2.at([at(x2) + 0.1, ICE - 0.15]),
        ],
    )
}

pub static NEWTON_THIRD_SPEC: Spec = Spec {
    h: crate::step!(1e-4),
    after: Some(after),
    ..Spec::new(newton_third_form, rows, draw, plot, places)
};

pub const NEWTON_THIRD: crate::Lens = crate::Lens {
    scale: Some(0),
    params: NEWTON_THIRD_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Push off again"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("newton-third", "4A", |_| {
        Box::new(Algebra::new(&NEWTON_THIRD_SPEC, NEWTON_THIRD_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn pushed(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&NEWTON_THIRD_SPEC, NEWTON_THIRD_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..60 {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn they_glide_apart_with_momenta_that_add_to_nothing() {
        for (m1, m2) in [(70., 40.), (50., 50.), (20., 100.)] {
            let r = pushed(&[m1, m2], None);
            let (v1, v2) = (r.run.q(V1).value(), r.run.q(V2).value());
            assert!((m1 * v1 + m2 * v2).abs() < 1e-6, "{m1} {m2}");
            // ½m₁v₁² + ½m₂v₂² = ½ k s₀², worked here.
            let e = 0.5 * STIFF * SQUEEZED * SQUEEZED;
            let w2 = (2. * e * m1 / (m2 * (m1 + m2))).sqrt();
            assert!((v2 - w2).abs() < 1e-3 * w2, "{v2} {w2}");
            assert!(r.run.q(SQUEEZE).value() == 0.);
        }
    }

    #[test]
    fn without_the_push_nothing_moves_and_without_one_second_law_only_one_moves() {
        let r = pushed(&[70., 40.], Some(0));
        assert!(r.run.q(V1).value().abs() < 1e-12 && r.run.q(V2).value().abs() < 1e-12);
        // Without the push back (the negatives' turn), or the second law on the left, only the
        // right one moves.
        for k in [1, 2] {
            let r = pushed(&[70., 40.], Some(k));
            assert!(r.run.q(V1).value().abs() < 1e-12 && r.run.q(V2).value() > 0.5);
        }
        // Without the second law on the right, only the left one moves.
        let r = pushed(&[70., 40.], Some(3));
        assert!(r.run.q(V2).value().abs() < 1e-12 && r.run.q(V1).value() < -0.1);
    }
}
