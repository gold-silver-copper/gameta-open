//! Two carts meet and stick, made of their formulas: while they touch, the sticky bumper
//! pushes the front cart on as hard as it holds the back one back, F and −F; each changes its
//! momentum by as much as the other loses, so the two momenta added stay what they were.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::added;
use crate::phys::dynamics::{accel, reaction};
use crate::phys::energy::momentum_of;
use crate::phys::kinematics::measure::kept;
use crate::phys::letters::{C, F, L, M1, M2, V1, V2, X1, X2};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const LEFT_MASS: Slider<Kilogram> = Slider::new(0, Range::new("left cart's mass", 0.5, 4., 2.));
const RIGHT_MASS: Slider<Kilogram> = Slider::new(1, Range::new("right cart's mass", 0.5, 4., 1.));
const SPEED: Slider<MetrePerSecond> = Slider::new(2, Range::new("left cart's speed", 0.3, 2., 1.2));

pub const MOMENTUM_CONSERVATION_PARAMS: &[Param] =
    &[LEFT_MASS.param, RIGHT_MASS.param, SPEED.param];

const U1: Letter<MetrePerSecond> = Letter::new("u₁");
const BACK: Letter<Newton> = Letter::new("−F");
const P1: Letter<KilogramMetrePerSecond> = Letter::new("p₁");
const P2: Letter<KilogramMetrePerSecond> = Letter::new("p₂");
const P: Letter<KilogramMetrePerSecond> = Letter::new("p");
const P0: Letter<KilogramMetrePerSecond> = Letter::new("m₁u₁");
const LEFT_FOR: Letter<KilogramMetrePerSecond> = Letter::new("m₁u₁ − p₁");

/// The bumper's reach, its stickiness; the gap they start with; a run's length.
const REACH: f64 = 0.2;
const STICKY: f64 = 60.;
const GAP: f64 = 1.;
const RUN: f64 = 4.5;

/// What a total momentum `total` leaves the last body when the others have `others`: the total
/// less theirs.
fn left_for<'b, T: Unit, const K: usize>(
    _b: &'b Build<T>,
    total: Vector<'b, <KilogramMetrePerSecond as Unit>::D, K>,
    others: &[Vector<'b, <KilogramMetrePerSecond as Unit>::D, K>],
) -> Vector<'b, <KilogramMetrePerSecond as Unit>::D, K> {
    others.iter().fold(total, |left, p| left - *p)
}

/// Momentum conserved, as a part of another lens's form: what the momentum `total` the bodies
/// began with leaves the last of them when the others have `others`, marked there as this
/// lens (its components taken away together).
pub fn momentum_left<'b, T: Unit, const K: usize>(
    b: &'b Build<T>,
    total: Vector<'b, <KilogramMetrePerSecond as Unit>::D, K>,
    others: &[Vector<'b, <KilogramMetrePerSecond as Unit>::D, K>],
) -> Vector<'b, <KilogramMetrePerSecond as Unit>::D, K> {
    b.entry("momentum-conservation", || {
        let p = left_for(b, total, others);
        if let Some((x, rest)) = p.xs.split_first() {
            b.mark(
                *x,
                "the momentum that is left",
                0.,
                Some("momentum-conservation"),
            );
            for o in rest {
                b.join(*o, *x);
                b.hush(*o);
            }
        }
        p
    })
}

static LAW: crate::law::Law = crate::law::Law::new("momentum-conservation");

/// Momentum conserved, as a law called: what the momentum `total` leaves the last body when
/// the others have `others`.
pub fn momentum_left_of<const K: usize>(
    total: QV<KilogramMetrePerSecond, K>,
    others: &[QV<KilogramMetrePerSecond, K>],
) -> QV<KilogramMetrePerSecond, K> {
    LAW.gives(others.iter().fold(total, |left, p| left - *p))
}

/// [`momentum_left`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let p = |x: f64| Vector::new(&b, [b.constant::<KilogramMetrePerSecond>(x, "p")]);
    momentum_left(&b, p(3.), &[p(1.)]);
    b.finish()
}

/// While x₂ − x₁ < L: F = c·(v₁ − v₂) on the right cart, −F on the left by the third law's own
/// law; v = ∫F/m dt by the second law's; x = ∫v dt; p = m·v each by momentum's, and their sum
/// by the vector sum's. Beside it what the momentum the left cart began with, m₁u₁, leaves the
/// right one when the left has p₁.
pub fn momentum_conservation_form() -> Form {
    let b = Build::<Second>::new();
    let m1 = b.slider(LEFT_MASS, M1);
    let m2 = b.slider(RIGHT_MASS, M2);
    let u1 = b.slider(SPEED, U1);
    let l = b.constant_as(REACH, L);
    let c = b.constant_as(STICKY, C);
    let gap = b.constant::<Metre>(GAP, "d₀");
    b.hush(gap);
    let x1 = b.integral_as(X1);
    let x2 = b.named(b.integral::<Metre>(Some(gap)), X2);
    let v1 = b.named(b.integral::<MetrePerSecond>(Some(u1)), V1);
    let v2 = b.integral_as(V2);
    let touching = b.less(x2 - x1, l);
    let f = b.named(b.scaled(b.mul(c, v1 - v2), &[touching]), F);
    let [back] = reaction(&b, Vector::new(&b, [f])).xs;
    let back = b.named(back, BACK);
    let a1 = accel(&b, back, m1);
    // Each cart's second law alone keeps the sum: two parts.
    let a2 = accel(&b, f, m2);
    b.feed(v1, a1);
    b.feed(v2, a2);
    b.feed(x1, v1);
    b.feed(x2, v2);
    let p1 = momentum_of(&b, m1, Vector::new(&b, [v1]));
    let p2 = momentum_of(&b, m2, Vector::new(&b, [v2]));
    let p0 = momentum_of(&b, m1, Vector::new(&b, [u1]));
    for q in [p2.xs[0], p0.xs[0]] {
        b.join(q, p1.xs[0]);
    }
    b.named(p1.xs[0], P1);
    b.named(p2.xs[0], P2);
    b.named(p0.xs[0], P0);
    let [p] = added(&b, p1, &[p2]).xs;
    let p = b.named(p, P);
    b.named(left_for(&b, p0, &[p1]).xs[0], LEFT_FOR);
    b.root(p);
    b.finish()
}

fn after(run: &mut Run) {
    if run.t() > RUN {
        run.restart();
    }
}

/// The momentum they began with, and the speed of the two stuck together, worked apart.
fn law(run: &Run) -> (Q<KilogramMetrePerSecond>, Q<MetrePerSecond>) {
    let v = &run.params;
    let (m1, m2, u) = (LEFT_MASS.read(v), RIGHT_MASS.read(v), SPEED.read(v));
    let p: Q<KilogramMetrePerSecond> = (m1 * u).to();
    (p, (p / (m1 + m2)).to())
}

fn rows(run: &Run) -> Vec<Observable> {
    let (p, together) = law(run);
    let mut out = vec![
        Row::new("both momenta added", run.q(P)).against(p).row(),
        // Conserved: what the left cart's leaves the right one is the right one's.
        Row::new("what the left cart leaves the right", run.q(LEFT_FOR))
            .against(run.q(P2))
            .row(),
    ];
    // Once stuck, they move as one.
    if (run.q(V1).value() - run.q(V2).value()).abs() < 1e-3 && run.t() > 0.5 {
        out.push(Row::new("together at", run.q(V2)).against(together).row());
    }
    out.push(Row::new("left cart", run.q(V1)).row());
    out.push(Row::new("right cart", run.q(V2)).row());
    out
}

const RAIL: f32 = 0.6;
const LEFT: f32 = 0.2;
const SCALE: f32 = 0.3;

fn draw(run: &Run, stage: &mut Stage) {
    kit::block(stage, [0.05, RAIL], [1.55, RAIL + 0.03], ink::WALL, 0.);
    let (x1, x2) = (run.q(X1).value() as f32, run.q(X2).value() as f32);
    let at = |x: f32| LEFT + x * SCALE;
    let h = |m: f64| 0.03 + 0.02 * m as f32;
    let (h1, h2) = (h(run.q(M1).value()), h(run.q(M2).value()));
    let reach = REACH as f32 * SCALE;
    kit::block(
        stage,
        [at(x1) - 0.08, RAIL - h1],
        [at(x1), RAIL - 0.005],
        ink::WARM,
        0.,
    );
    stage.rect(
        [at(x1), RAIL - 0.03],
        [at(x1) + reach, RAIL - 0.015],
        0.,
        ink::GOLD,
        0.6,
        0.,
    );
    kit::block(
        stage,
        [at(x2), RAIL - h2],
        [at(x2) + 0.08, RAIL - 0.005],
        ink::COOL,
        0.,
    );
    // Each cart's momentum as an arrow, and both added, to one scale.
    let per = 0.08;
    let (p1, p2, p) = (
        run.q(P1).value() as f32,
        run.q(P2).value() as f32,
        run.q(P).value() as f32,
    );
    for (x, q, c) in [
        (at(x1) - 0.04, p1, ink::WARM),
        (at(x2) + 0.04, p2, ink::COOL),
    ] {
        kit::push(stage, [x, RAIL - 0.17], [q * per, 0.], c);
    }
    kit::push(stage, [0.1, 0.2], [p * per, 0.], ink::GOLD);
    stage.tag([0.1, 0.16], "both momenta added", ink::GOLD, Anchor::Start);
    kit::note(stage, "arrows: momentum; the gold strip, a sticky bumper");
}

/// The two momenta added, against the time: level through the meeting.
fn plot(run: &Run) -> Plot {
    let (p, _) = law(run);
    let top = (LEFT_MASS.max() * SPEED.max())
        .to::<KilogramMetrePerSecond>()
        .value();
    let ps = |l: Letter<KilogramMetrePerSecond>| kept::<Second, KilogramMetrePerSecond>(run, l);
    Graph::<Second, KilogramMetrePerSecond>::new(
        Axis::new("time", 0., RUN),
        Axis::new("momentum", 0., top),
    )
    .level("they began with", p)
    .measured("left", Trace::Line, ps(P1), ink::WARM)
    .measured("right", Trace::Line, ps(P2), ink::COOL)
    .measured("both", Trace::Line, ps(P), ink::GOLD)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x1, x2) = (run.q(X1).value() as f32, run.q(X2).value() as f32);
    let at = |x: f32| LEFT + x * SCALE;
    algebra::places(
        run,
        &[
            M1.at([at(x1) - 0.04, RAIL - 0.03]),
            M2.at([at(x2) + 0.04, RAIL - 0.03]),
            U1.at([LEFT, RAIL - 0.12]),
            X1.at([at(x1) - 0.04, RAIL + 0.03]),
            X2.at([at(x2) + 0.04, RAIL + 0.03]),
            V1.at([at(x1) - 0.1, RAIL - 0.08]),
            V2.at([at(x2) + 0.1, RAIL - 0.08]),
            L.at([at(x1) + 0.03, RAIL - 0.05]),
            C.at([at(x1) + 0.03, RAIL - 0.08]),
            F.at([at(x2), RAIL - 0.1]),
            BACK.at([at(x1), RAIL - 0.1]),
            P1.at([at(x1) - 0.04, RAIL - 0.17]),
            P2.at([at(x2) + 0.04, RAIL - 0.17]),
            P.at([0.1, 0.2]),
            P0.at([0.1, 0.12]),
            LEFT_FOR.at([at(x2) + 0.04, RAIL - 0.24]),
        ],
    )
}

pub static MOMENTUM_CONSERVATION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(momentum_conservation_form, rows, draw, plot, places)
};

pub const MOMENTUM_CONSERVATION: crate::Lens = crate::Lens {
    scale: Some(0),
    params: MOMENTUM_CONSERVATION_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    formula: Some("momentum-conservation"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("momentum-conservation", "4A", |_| {
        Box::new(Algebra::new(
            &MOMENTUM_CONSERVATION_SPEC,
            MOMENTUM_CONSERVATION_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn met(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&MOMENTUM_CONSERVATION_SPEC, MOMENTUM_CONSERVATION_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..(3 * 60) {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn they_stick_and_go_on_with_the_momentum_they_began_with() {
        for (m1, m2, u) in [(2., 1., 1.2), (0.5, 4., 2.), (4., 0.5, 0.3)] {
            let r = met(&[m1, m2, u], None);
            // m₁u₁ and m₁u₁/(m₁ + m₂), worked here.
            assert!((r.run.q(P).value() - m1 * u).abs() < 1e-9);
            let v = m1 * u / (m1 + m2);
            assert!(
                (r.run.q(V1).value() - v).abs() < 1e-3 && (r.run.q(V2).value() - v).abs() < 1e-3,
                "{m1} {m2} {u}"
            );
        }
    }

    #[test]
    fn without_the_push_back_the_momentum_or_the_sum_the_sum_is_not_kept() {
        let form = momentum_conservation_form();
        for key in ["newton-third", "momentum", "vector-sum"] {
            let k = crate::phys::kinematics::measure::switch_of(&form, key);
            let r = met(&[2., 1., 1.2], k);
            assert!(
                k.is_some() && (r.run.q(P).value() - 2.4).abs() > 0.3,
                "{key}"
            );
        }
    }
}
