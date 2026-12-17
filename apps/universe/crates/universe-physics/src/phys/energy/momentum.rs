//! A cart on an air track pushed by a fan for two seconds, made of its formulas: the push over
//! the mass speeds it up, a = F/m, and its momentum is its mass times its velocity, p = m·v;
//! after the same push every cart has the same momentum, the heavy one slower.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::along_axis;
use crate::phys::dynamics::accel;
use crate::phys::kinematics::measure::{logged, time};
use crate::phys::letters::{A, F, M, V, X};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const MASS: Slider<Kilogram> = Slider::new(0, Range::new("cart's mass", 0.2, 2., 0.5));
const PUSH: Slider<Newton> = Slider::new(1, Range::new("fan's push", 0.1, 1., 0.5));

pub const MOMENTUM_PARAMS: &[Param] = &[MASS.param, PUSH.param];

const TAU: Letter<Second> = Letter::new("τ");
const ON: Letter<Newton> = Letter::new("push now");
const P: Letter<KilogramMetrePerSecond> = Letter::new("p");

/// How long the fan pushes; how long a run lasts.
const FOR: f64 = 2.;
const RUN: f64 = 4.5;

/// The momentum of a mass `m` moving at the velocity `v`: the mass times the velocity, each
/// component.
fn mass_times<'b, T: Unit, const K: usize>(
    b: &'b Build<T>,
    m: N<'b, <Kilogram as Unit>::D>,
    v: Vector<'b, <MetrePerSecond as Unit>::D, K>,
) -> Vector<'b, <KilogramMetrePerSecond as Unit>::D, K> {
    Vector::new(b, v.xs.map(|x| b.mul(m, x)))
}

/// Momentum's own law, as a part of another lens's form: p = m·v of a mass `m` moving at the
/// velocity `v` (any number of components), marked there as this lens (its components taken
/// away together).
pub fn momentum_of<'b, T: Unit, const K: usize>(
    b: &'b Build<T>,
    m: N<'b, <Kilogram as Unit>::D>,
    v: Vector<'b, <MetrePerSecond as Unit>::D, K>,
) -> Vector<'b, <KilogramMetrePerSecond as Unit>::D, K> {
    b.entry("momentum", || {
        let p = mass_times(b, m, v);
        if let Some((x, others)) = p.xs.split_first() {
            b.mark(*x, "the mass times the velocity", 0., Some("momentum"));
            for o in others {
                b.join(*o, *x);
                b.hush(*o);
            }
        }
        p
    })
}

static LAW: crate::law::Law = crate::law::Law::new("momentum");

/// Momentum's own law, as a law called: p = m·v.
pub fn momentum<const K: usize>(
    m: Q<Kilogram>,
    v: QV<MetrePerSecond, K>,
) -> QV<KilogramMetrePerSecond, K> {
    LAW.gives((m * v).to())
}

/// [`momentum_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let m = b.constant::<Kilogram>(2., "m");
    momentum_of(
        &b,
        m,
        Vector::new(&b, [b.constant::<MetrePerSecond>(3., "v")]),
    );
    b.finish()
}

/// The push while t < τ; a = push/m by the second law's own law; v = ∫a dt; x = ∫v dt; the
/// velocity an arrow along the track, by the vector's; p = m·v.
pub fn momentum_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let f = b.slider(PUSH, F);
    let tau = b.constant_as(FOR, TAU);
    let on = b.named(b.scaled(f, &[b.less(b.t(), tau)]), ON);
    let a = b.named(accel(&b, on, m), A);
    let v = b.integral_as(V);
    let x = b.integral_as(X);
    let along = along_axis::<Second, _, 1>(&b, v, 0);
    let [p] = mass_times(&b, m, along).xs;
    let p = b.named(p, P);
    b.feed(v, a);
    b.feed(x, v);
    b.root(p);
    b.finish()
}

fn after(run: &mut Run) {
    if run.t() > RUN {
        let (m, p) = (run.q(M).value(), run.q(P).value());
        run.log.retain(|q| (q[0] - m).abs() > 1e-9);
        run.log.push([m, p]);
        run.restart();
    }
}

/// The push given so far, worked apart: F·t while the fan runs, F·τ after.
fn given(run: &Run) -> Q<KilogramMetrePerSecond> {
    let t = time::<Second>(run).min(Q::new(FOR));
    (PUSH.read(&run.params) * t).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    vec![
        Row::new("momentum", run.q(P)).against(given(run)).row(),
        Row::new("speed", run.q(V)).row(),
    ]
}

const RAIL: f32 = 0.6;
const LEFT: f32 = 0.15;
const SCALE: f32 = 0.3;

fn draw(run: &Run, stage: &mut Stage) {
    kit::block(stage, [0.05, RAIL], [1.55, RAIL + 0.03], ink::WALL, 0.);
    crate::phys::metre_ticks(stage, 0..=4, |m| LEFT + m as f32 * SCALE, RAIL + 0.03);
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    let h = 0.03 + 0.04 * run.q(M).value() as f32;
    kit::block(
        stage,
        [x - 0.08, RAIL - h],
        [x, RAIL - 0.005],
        ink::COOL,
        0.,
    );
    // The fan on the cart while it runs, and the cart's momentum as an arrow.
    let on = run.q(ON).value() as f32;
    kit::push(
        stage,
        [x - 0.04, RAIL - h - 0.03],
        [on * 0.15, 0.],
        ink::VIOLET,
    );
    let p = run.q(P).value() as f32;
    kit::push(
        stage,
        [x - 0.04, RAIL - h - 0.08],
        [p * 0.15, 0.],
        ink::GOLD,
    );
    kit::note(
        stage,
        "violet: the fan's push while it runs; gold: the cart's momentum",
    );
}

/// The momentum after the push against the mass: the same for every cart.
fn plot(run: &Run) -> Plot {
    let got = (PUSH.read(&run.params) * Q::<Second>::new(FOR)).to::<KilogramMetrePerSecond>();
    Graph::<Kilogram, KilogramMetrePerSecond>::new(
        Axis::new("cart's mass", 0., MASS.max().value()),
        Axis::new(
            "momentum after the push",
            0.,
            (PUSH.max() * Q::<Second>::new(FOR))
                .to::<KilogramMetrePerSecond>()
                .value()
                * 1.1,
        ),
    )
    .law(|_| got)
    .measured(
        "carts",
        Trace::Dots,
        logged::<Kilogram, KilogramMetrePerSecond>(run),
        ink::GOLD,
    )
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    let h = 0.03 + 0.04 * run.q(M).value() as f32;
    algebra::places(
        run,
        &[
            M.at([x - 0.04, RAIL - h / 2.]),
            F.at([x + 0.05, RAIL - h - 0.03]),
            ON.at([x + 0.1, RAIL - h - 0.03]),
            TAU.at([x + 0.15, RAIL - h - 0.03]),
            A.at([x + 0.02, RAIL - h]),
            V.at([x + 0.04, RAIL - 0.02]),
            X.at([x - 0.04, RAIL + 0.02]),
            P.at([x + 0.05, RAIL - h - 0.08]),
        ],
    )
}

pub static MOMENTUM_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(momentum_form, rows, draw, plot, places)
};

pub const MOMENTUM: crate::Lens = crate::Lens {
    scale: Some(0),
    params: MOMENTUM_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    formula: Some("momentum"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("momentum", "4A", |_| {
        Box::new(Algebra::new(&MOMENTUM_SPEC, MOMENTUM_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn pushed(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&MOMENTUM_SPEC, MOMENTUM_PARAMS);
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
    fn every_cart_leaves_the_push_with_f_tau_of_momentum() {
        for (m, f) in [(0.5, 0.5), (2., 1.), (0.2, 0.1)] {
            let r = pushed(&[m, f], None);
            // F τ, and v = F τ/m, worked here.
            assert!(
                (r.run.q(P).value() - f * FOR).abs() < 2e-3 * f * FOR,
                "{m} {f}"
            );
            assert!((r.run.q(V).value() - f * FOR / m).abs() < 2e-3 * f * FOR / m);
        }
    }

    #[test]
    fn without_the_second_law_or_the_arrow_it_has_none() {
        for k in [0, 1] {
            assert!(pushed(&[0.5, 0.5], Some(k)).run.q(P).value().abs() < 1e-12);
        }
    }
}
