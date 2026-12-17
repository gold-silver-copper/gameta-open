//! A lift speeding up or slowing, with a box on a scale on its floor and a bag on a rope from
//! its roof, made of their formulas: the floor squeezed until it pushes the box up, N, the rope
//! stretched until it pulls the bag up, T; each the weight pressing on it, answered, and the
//! push the lift's acceleration needs besides.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::added;
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::dynamics::{accel, reaction, weight_part};
use crate::phys::letters::{C, G, K, M1, M2, N};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const LIFT: Slider<MetrePerSecondSquared> =
    Slider::new(0, Range::new("lift's acceleration, up", -4., 4., 3.));
const BOX: Slider<Kilogram> = Slider::new(1, Range::new("box", 1., 20., 10.));
const BAG: Slider<Kilogram> = Slider::new(2, Range::new("bag", 1., 20., 5.));

pub const NORMAL_TENSION_PARAMS: &[Param] = &[LIFT.param, BOX.param, BAG.param];

const AL: Letter<MetrePerSecondSquared> = Letter::new("A");
const W1: Letter<Newton> = Letter::new("w₁");
const W2: Letter<Newton> = Letter::new("w₂");
const S1: Letter<Metre> = Letter::new("s₁");
const S2: Letter<Metre> = Letter::new("s₂");
const U1: Letter<MetrePerSecond> = Letter::new("u₁");
const U2: Letter<MetrePerSecond> = Letter::new("u₂");
const T: Letter<Newton> = Letter::new("T");
const B1: Letter<MetrePerSecondSquared> = Letter::new("b₁");
const B2: Letter<MetrePerSecondSquared> = Letter::new("b₂");
const NEED: Letter<Newton> = Letter::new("m₁(g + A)");
const PRESS: Letter<Newton> = Letter::new("−N");

/// The floor's and the rope's stiffness, and the damping that settles them.
const STIFF: f64 = 20000.;
const DAMPER: f64 = 600.;

/// The push a support gives a mass `m` it holds, where things fall at `g`, while the two
/// speed up together at `a` (up): m·(g + a).
fn holding<'b, T: Unit>(
    b: &'b Build<T>,
    m: N<'b, <Kilogram as Unit>::D>,
    g: N<'b, <MetrePerSecondSquared as Unit>::D>,
    a: N<'b, <MetrePerSecondSquared as Unit>::D>,
) -> N<'b, <Newton as Unit>::D> {
    b.mul(m, g + a)
}

/// The normal force's own law, as a part of another lens's form: the push a floor or a rope
/// gives a mass `m` it holds, where things fall at `g`, while both speed up at `a` (up),
/// N = m·(g + a), marked there as this lens.
pub fn support<'b, T: Unit>(
    b: &'b Build<T>,
    m: N<'b, <Kilogram as Unit>::D>,
    g: N<'b, <MetrePerSecondSquared as Unit>::D>,
    a: N<'b, <MetrePerSecondSquared as Unit>::D>,
) -> N<'b, <Newton as Unit>::D> {
    b.part("normal-tension", "the support's push", 0., || {
        holding(b, m, g, a)
    })
}

static LAW: crate::law::Law = crate::law::Law::new("normal-tension");

/// The normal force's own law, as a law called: N = m·(g + a).
pub fn support_of(
    m: Q<Kilogram>,
    g: Q<MetrePerSecondSquared>,
    a: Q<MetrePerSecondSquared>,
) -> Q<Newton> {
    LAW.gives((m * (g + a)).to())
}

/// [`support`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let m = b.constant::<Kilogram>(2., "m");
    let g = b.constant::<MetrePerSecondSquared>(9.8, "g");
    support(&b, m, g, b.constant::<MetrePerSecondSquared>(1., "a"));
    b.finish()
}

/// Each weight by weight's own law; the floor's push N and the rope's T from their squeeze
/// and stretch; on each, the weight down and the push up added head to tail (the vector
/// sum's), over the mass (the second law's), plus the lift's A; the box pressing on the floor,
/// −N, by the third law's; and the push the box needs, m₁(g + A), by this lens's own law.
pub fn normal_tension_form() -> Form {
    let b = Build::<Second>::new();
    let lift = b.slider(LIFT, AL);
    let m1 = b.slider(BOX, M1);
    let m2 = b.slider(BAG, M2);
    let g = b.constant_as(STANDARD_GRAVITY.value(), G);
    let k = b.constant_as(STIFF, K);
    let c = b.constant_as(DAMPER, C);
    let w1 = b.named(weight_part(&b, m1, g, W1, "the box's weight"), W1);
    let w2 = b.named(weight_part(&b, m2, g, W2, "the bag's weight"), W2);
    let s1 = b.integral_as(S1);
    let u1 = b.integral_as(U1);
    let s2 = b.integral_as(S2);
    let u2 = b.integral_as(U2);
    let n = b.named(b.mul(k, s1) + b.mul(c, u1), N);
    let t = b.named(b.mul(k, s2) + b.mul(c, u2), T);
    let one = |x| Vector::new(&b, [x]);
    let [f1] = added(&b, one(w1), &[one(-n)]).xs;
    let [f2] = added(&b, one(w2), &[one(-t)]).xs;
    let (a1, a2) = (accel(&b, f1, m1), accel(&b, f2, m2));
    // The sums' and the second law's cards stand in b₁ and b₂.
    for n in [f1, f2] {
        b.hush(n);
    }
    for n in [a1, a2] {
        b.hush(n);
    }
    let b1 = b.named(a1 + lift, B1);
    let b2 = b.named(a2 + lift, B2);
    b.feed(u1, b1);
    b.feed(s1, u1);
    b.feed(u2, b2);
    b.feed(s2, u2);
    let [press] = reaction(&b, one(n)).xs;
    b.named(press, PRESS);
    let need = b.named(holding(&b, m1, g, lift), NEED);
    b.hush(need);
    b.root(s1);
    b.finish()
}

/// The pushes the second law asks for, worked apart: m (g + A).
fn needed(run: &Run, m: Q<Kilogram>) -> Q<Newton> {
    (m * (STANDARD_GRAVITY + LIFT.read(&run.params))).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let v = &run.params;
    // The box and the bag have come to rest in the lift once their squeeze and stretch neither
    // move nor speed up (each under a millimetre a second, and a hundredth of g): until then
    // the floor and the rope still bounce and read nothing yet.
    let g = STANDARD_GRAVITY.value();
    let still = |u: f64, b: f64| u.abs() < 1e-3 && b.abs() < 0.01 * g;
    let resting =
        still(run.q(U1).value(), run.q(B1).value()) && still(run.q(U2).value(), run.q(B2).value());
    let rest = |o: Observable| o.waiting_if(!resting);
    vec![
        rest(
            Row::new("the floor pushes the box up", run.q(N))
                .against(needed(run, BOX.read(v)))
                .row(),
        ),
        rest(
            Row::new("the rope pulls the bag up", run.q(T))
                .against(needed(run, BAG.read(v)))
                .row(),
        ),
        // The box presses on the floor as hard, the other way.
        rest(
            Row::new("the box presses on the floor", run.q(PRESS))
                .against(-needed(run, BOX.read(v)))
                .row(),
        ),
        rest(
            Row::new("the push the box needs, m₁(g + A)", run.q(NEED))
                .against(run.q(N))
                .row(),
        ),
    ]
}

const CAB: ([f32; 2], [f32; 2]) = ([0.45, 0.12], [0.95, 0.88]);

fn draw(run: &Run, stage: &mut Stage) {
    let (a, b) = CAB;
    kit::outline(stage, a, b, kit::pen::LINE, ink::MUTED, 1.);
    stage.line(
        [(a[0] + b[0]) / 2., 0.0],
        [(a[0] + b[0]) / 2., a[1]],
        kit::pen::FINE,
        ink::MUTED,
        1.,
        0.,
    );
    // The box on the floor, the bag on its rope: squeezed and stretched as the model has them.
    let s1 = run.q(S1).value() as f32;
    let s2 = run.q(S2).value() as f32;
    let side = |m: f64| 0.04 + 0.004 * m as f32;
    let h1 = side(run.q(M1).value());
    kit::block(
        stage,
        [a[0] + 0.06, b[1] - 2. * h1 + s1],
        [a[0] + 0.06 + 2. * h1, b[1] + s1],
        ink::COOL,
        0.,
    );
    let h2 = side(run.q(M2).value());
    let rope = 0.35 + s2;
    let x2 = b[0] - 0.12;
    stage.line(
        [x2, a[1]],
        [x2, a[1] + rope],
        kit::pen::FINE,
        ink::INK,
        1.,
        0.,
    );
    kit::block(
        stage,
        [x2 - h2, a[1] + rope],
        [x2 + h2, a[1] + rope + 2. * h2],
        ink::WARM,
        0.,
    );
    // The pushes and the weights, to one scale.
    let per = 0.0015;
    let (n, t) = (run.q(N).value() as f32, run.q(T).value() as f32);
    let (w1, w2) = (run.q(W1).value() as f32, run.q(W2).value() as f32);
    let c1 = [a[0] + 0.06 + h1, b[1] - h1 + s1];
    kit::push(stage, [c1[0] - 0.015, c1[1]], [0., -n * per], ink::GOLD);
    kit::push(stage, [c1[0] + 0.015, c1[1]], [0., w1 * per], ink::HOT);
    let c2 = [x2, a[1] + rope + h2];
    kit::push(stage, [c2[0] - 0.015, c2[1]], [0., -t * per], ink::GOLD);
    kit::push(stage, [c2[0] + 0.015, c2[1]], [0., w2 * per], ink::HOT);
    let lift = run.q(AL).value() as f32;
    kit::push(stage, [0.3, 0.5], [0., -lift * 0.05], ink::VIOLET);
    kit::note(
        stage,
        "gold: the floor's push and the rope's pull; red: the weights",
    );
    stage.tag(
        [0.06, 0.12],
        "violet: the lift's acceleration",
        ink::VIOLET,
        Anchor::Start,
    );
}

/// The floor's push against the lift's acceleration: the box's weight at rest, more going up
/// faster.
fn plot(run: &Run) -> Plot {
    let m = BOX.read(&run.params);
    let top = (BOX.max() * (STANDARD_GRAVITY + LIFT.max())).to::<Newton>();
    Graph::<MetrePerSecondSquared, Newton>::new(
        Axis::new("lift's acceleration, up", -4., 4.),
        Axis::new("the floor's push", 0., top.value()),
    )
    .law(|a| (m * (STANDARD_GRAVITY + a)).to())
    .measured("now", Trace::Dots, [(run.q(AL), run.q(N))], ink::GOLD)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, b) = CAB;
    let h1 = 0.04 + 0.004 * run.q(M1).value() as f32;
    let h2 = 0.04 + 0.004 * run.q(M2).value() as f32;
    let x2 = b[0] - 0.12;
    let c1 = [a[0] + 0.06 + h1, b[1] - h1];
    let c2 = [x2, a[1] + 0.35 + h2];
    algebra::places(
        run,
        &[
            N.at([c1[0] - 0.03, c1[1] - 0.1]),
            W1.at([c1[0] + 0.03, c1[1] + 0.05]),
            M1.at(c1),
            S1.at([c1[0], b[1]]),
            U1.at([c1[0] + 0.05, b[1]]),
            B1.at([c1[0] + 0.08, c1[1]]),
            T.at([c2[0] - 0.03, c2[1] - 0.1]),
            W2.at([c2[0] + 0.03, c2[1] + 0.05]),
            M2.at(c2),
            S2.at([x2, a[1] + 0.2]),
            U2.at([x2 + 0.05, a[1] + 0.2]),
            B2.at([c2[0] + 0.06, c2[1]]),
            AL.at([0.3, 0.5]),
            G.at([0.3, 0.6]),
            K.at([a[0], b[1]]),
            C.at([a[0], b[1] - 0.04]),
        ],
    )
}

pub static NORMAL_TENSION_SPEC: Spec = Spec {
    h: crate::step!(1e-4),
    ..Spec::new(normal_tension_form, rows, draw, plot, places)
};

pub const NORMAL_TENSION: crate::Lens = crate::Lens {
    scale: Some(0),
    params: NORMAL_TENSION_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("normal-tension", "4A", |_| {
        Box::new(Algebra::new(&NORMAL_TENSION_SPEC, NORMAL_TENSION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn lift(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&NORMAL_TENSION_SPEC, NORMAL_TENSION_PARAMS);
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
    fn the_floor_and_the_rope_push_with_m_times_g_plus_a() {
        let g = 9.806_65;
        for (a, m1, m2) in [(2., 10., 5.), (-4., 20., 1.), (0., 1., 20.)] {
            let r = lift(&[a, m1, m2], None);
            // N = m₁(g + A), T = m₂(g + A), worked here.
            assert!((r.run.q(N).value() - m1 * (g + a)).abs() < 1e-3 * m1 * g);
            assert!((r.run.q(T).value() - m2 * (g + a)).abs() < 1e-3 * m2 * g);
        }
    }

    #[test]
    fn without_the_weight_or_the_push_back_the_box_is_not_held() {
        let g = 9.806_65;
        let r = lift(&[2., 10., 5.], Some(0));
        assert!((r.run.q(N).value() - 10. * 2.).abs() < 0.1);
        let k = crate::phys::kinematics::measure::switch_of(&normal_tension_form(), "vector-sum");
        let r = lift(&[2., 10., 5.], k);
        // Nothing added: the box only rides with the lift, the floor squeezed ever more.
        assert!(k.is_some() && r.run.q(S1).value() > 0.1, "{g}");
    }
}
