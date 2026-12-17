//! A spring held at a wall and pulled by a hand, made of its formulas: the spring pulls back
//! by its stiffness times its stretch, F = −k·x; the block at its end, slowed by oil, comes to
//! rest where the spring's pull and the hand's cancel.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::functions::along_line;
use crate::math::number::negative_of;
use crate::phys::dynamics::net_force;
use crate::phys::kinematics::displacement;
use crate::phys::kinematics::measure::logged;
use crate::phys::letters::{A, C, F, K, M, S, V, X};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const STIFFNESS: Slider<NewtonPerMetre> = Slider::new(0, Range::new("stiffness", 10., 100., 40.));
const HAND: Slider<Newton> = Slider::new(1, Range::new("hand's pull", 0., 20., 8.));

pub const HOOKE_PARAMS: &[Param] = &[STIFFNESS.param, HAND.param];

const P: Letter<Newton> = Letter::new("P");
const OIL: Letter<Newton> = Letter::new("Fo");
const NET: Letter<Newton> = Letter::new("ΣF");

/// The block's mass and the oil's drag a metre a second.
const MASS: f64 = 0.5;
const DRAG: f64 = 6.;

/// A spring's pull: its stiffness `k` times its stretch `x`, back toward where it is slack.
fn spring_pull<'b, T: Unit>(
    b: &'b Build<T>,
    k: N<'b, <NewtonPerMetre as Unit>::D>,
    x: N<'b, <Metre as Unit>::D>,
) -> N<'b, <Newton as Unit>::D> {
    negative_of(b, b.mul(k, x))
}

/// Hooke's law, as a part of another lens's form: a spring of stiffness `k` stretched by `x`
/// pulls back with F = −k·x, marked there as this lens.
pub fn pull<'b, T: Unit>(
    b: &'b Build<T>,
    k: N<'b, <NewtonPerMetre as Unit>::D>,
    x: N<'b, <Metre as Unit>::D>,
) -> N<'b, <Newton as Unit>::D> {
    b.part("hooke", "the spring's pull, −k·x", 0., || {
        spring_pull(b, k, x)
    })
}

/// [`pull`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let k = b.constant::<NewtonPerMetre>(40., "k");
    pull(&b, k, b.constant::<Metre>(0.1, "x"));
    b.finish()
}

/// The block's place x; the stretch s, from where the spring is slack to the block, by
/// position's own law; F = −k·s; the hand's, the spring's and the oil's pulls added, the force
/// felt, by force's; a = ΣF/m; v = ∫a dt, x = ∫v dt.
pub fn hooke_form() -> Form {
    let b = Build::<Second>::new();
    let k = b.slider(STIFFNESS, K);
    let p = b.slider(HAND, P);
    let m = b.constant_as(MASS, M);
    let c = b.constant_as(DRAG, C);
    let x = b.integral_as(X);
    let v = b.integral_as(V);
    let slack = Vector::new(&b, [b.zero()]);
    let [s] = displacement(&b, slack, Vector::new(&b, [x])).xs;
    let s = b.named(s, S);
    let f = b.named(spring_pull(&b, k, s), F);
    let oil = b.named(negative_of(&b, b.mul(c, v)), OIL);
    let one = |n| Vector::new(&b, [n]);
    let [net] = net_force(&b, one(p), &[one(f), one(oil)]).xs;
    let net = b.named(net, NET);
    let a = b.named(net / m, A);
    b.feed(v, a);
    b.feed(x, v);
    b.root(x);
    b.finish()
}

/// Where the block comes to rest, worked apart: x = P/k.
fn rest(run: &Run) -> Q<Metre> {
    (run.q(P) / run.q(K)).to()
}

/// Below this speed the block rests: the oil's drag and the force felt are no size to judge.
const RESTS: Q<MetrePerSecond> = Q::new(1e-6);

fn rows(run: &Run) -> Vec<Observable> {
    let newton: Q<Newton> = Q::new(1.);
    // The oil's drag and the force felt, worked apart from where the block is and how fast.
    let (x, v) = (run.q(X), run.q(V));
    let drag: Q<Newton> = (run.q(C) * v).to();
    let pulls: Q<Newton> = (run.q(K) * x).to();
    let moving = |o: Observable| {
        if v.value().abs() > RESTS.value() {
            o
        } else {
            o.unscored()
        }
    };
    // The block has come to rest in the oil once it neither moves nor is pushed on (what is
    // left of the force felt a hundredth of the pull): until then it still swings.
    let resting = v.value().abs() <= 1e-3
        && run.q(NET).value().abs() <= 0.01 * run.q(P).value().abs().max(1e-9);
    vec![
        Row::new("stretch", run.q(X))
            .against(rest(run))
            .row()
            .waiting_if(!resting),
        Row::new("the spring's pull", run.q(F))
            .against(-run.q(P))
            .row()
            .waiting_if(!resting),
        Row::new("speed", run.q(V)).row(),
        // The spring's pull a line through 0 in its stretch, slope −k, by the line's own law.
        Row::new(
            "the pull, a line in the stretch",
            newton * along_line(0., -run.q(K).value(), run.q(S).value()),
        )
        .against(run.q(F))
        .row(),
        moving(Row::new("the oil's drag", run.q(OIL)).against(-drag).row()),
        moving(
            Row::new("the force felt", run.q(NET))
                .against(run.q(P) - pulls - drag)
                .row(),
        ),
    ]
}

/// The wall, stage units a metre, the spring's length unstretched.
const WALL: f32 = 0.12;
const SCALE: f32 = 0.5;
const SLACK: f32 = 0.3;
const LINE: f32 = 0.45;

fn draw(run: &Run, stage: &mut Stage) {
    kit::support(stage, [WALL, LINE - 0.15], [WALL, LINE + 0.15], -1.);
    let x = run.q(X).value() as f32;
    let end = WALL + SLACK + x * SCALE;
    kit::Spring {
        from: [WALL, LINE],
        to: [end, LINE],
        coils: 12,
        radius: 0.03,
    }
    .draw(stage);
    kit::block(
        stage,
        [end, LINE - 0.05],
        [end + 0.1, LINE + 0.05],
        ink::COOL,
        0.,
    );
    // A ruler of the stretch from where the spring is slack, every ten centimetres.
    let zero = WALL + SLACK;
    for i in 0..=20 {
        let at = zero + i as f32 * 0.1 * SCALE;
        let long = i % 5 == 0;
        stage.line(
            [at, LINE + 0.12],
            [at, LINE + if long { 0.15 } else { 0.135 }],
            kit::pen::HAIR,
            ink::MUTED,
            1.,
            0.,
        );
        if long {
            stage.tag(
                [at, LINE + 0.19],
                format!("{} cm", i * 10),
                ink::DIM,
                Anchor::Middle,
            );
        }
    }
    // The hand's pull and the spring's, to one scale, each its sign as the model has it.
    let per = 0.012;
    let (p, f) = (run.q(P).value() as f32, run.q(F).value() as f32);
    let mid = [end + 0.05, LINE];
    // Each is slanted apart from the other, so a zero one is hidden here, not by its length.
    for (v, dy, c) in [(p, -0.02, ink::GOLD), (f, 0.02, ink::HOT)] {
        if v.abs() > 1e-3 {
            kit::push(stage, mid, [v * per, dy], c);
        }
    }
    kit::note(stage, "gold: the hand's pull; red: the spring's pull");
}

fn after(run: &mut Run) {
    // Off the ruler's end (no spring holds it): from the start again.
    if run.q(X).value() > 2. {
        run.restart();
        return;
    }
    // Where each pull came to rest, kept by the pull.
    if run.q(V).value().abs() < 1e-4 && run.t() > 1. {
        let (p, x) = (run.q(P).value(), run.q(X).value());
        run.log
            .retain(|q| (q[0] - x).abs() > 1e-6 || (q[1] + p).abs() > 1e-6);
        if run.log.iter().all(|q| (q[0] - x).abs() > 1e-3) {
            run.log.push([x, -p]);
        }
    }
}

/// The spring's pull against its stretch: a line down through nothing, as steep as k.
fn plot(run: &Run) -> Plot {
    let k = run.q(K);
    let most = (HAND.max() / STIFFNESS.min()).to::<Metre>().value();
    Graph::<Metre, Newton>::new(
        Axis::new("stretch", 0., most),
        Axis::new("the spring's pull", -HAND.max().value() * 1.1, 0.),
    )
    .law(|x| -(k * x).to::<Newton>())
    .measured(
        "at rest",
        Trace::Dots,
        logged::<Metre, Newton>(run),
        ink::HOT,
    )
    .now((run.q(X), run.q(F)), ink::COOL)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let end = WALL + SLACK + run.q(X).value() as f32 * SCALE;
    algebra::places(
        run,
        &[
            K.at([(WALL + end) / 2., LINE - 0.04]),
            S.at([(WALL + end) / 2., LINE + 0.04]),
            F.at([end + 0.02, LINE + 0.03]),
            P.at([end + 0.12, LINE - 0.03]),
            X.at([end, LINE + 0.12]),
            V.at([end + 0.05, LINE - 0.06]),
            A.at([end + 0.08, LINE - 0.06]),
            M.at([end + 0.05, LINE]),
            OIL.at([end + 0.05, LINE + 0.06]),
            C.at([end + 0.1, LINE + 0.06]),
        ],
    )
}

pub static HOOKE_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(hooke_form, rows, draw, plot, places)
};

pub const HOOKE: crate::Lens = crate::Lens {
    scale: Some(0),
    params: HOOKE_PARAMS,
    // Judged a second after letting go, while the block still moves.
    switches: &[crate::Switch::term(algebra::PARTS, algebra::EVERY_ROW).after(1.)],
    poke: Some("Let go again"),
    formula: Some("hookes-law"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("hooke", "4A", |_| {
        Box::new(Algebra::new(&HOOKE_SPEC, HOOKE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn pulled(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&HOOKE_SPEC, HOOKE_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    /// Every opposite the form takes (the spring's pull back, the oil's drag against the
    /// speed) is the negatives' own law, never a bare minus.
    #[test]
    fn every_opposite_is_the_negatives_law() {
        let form = hooke_form();
        for (i, n) in form.nodes.iter().enumerate() {
            if n.op == algebra::Op::Neg {
                let lens = n.part.and_then(|p| p.lens);
                assert_eq!(lens, Some("negatives"), "node {i} ({})", n.name);
            }
        }
    }

    #[test]
    fn the_spring_comes_to_rest_where_k_x_balances_the_pull() {
        for (k, p) in [(40., 8.), (100., 20.), (10., 1.)] {
            let m = pulled(&[k, p], None, 6 * 60);
            // x = P/k, worked here.
            assert!((m.run.q(X).value() - p / k).abs() < 1e-3 * (p / k).max(0.01));
            assert!((m.run.q(F).value() + p).abs() < 1e-2 * p.max(1.));
        }
    }

    #[test]
    fn without_its_stretch_the_block_runs_off_and_without_the_force_it_stays() {
        let m = pulled(&[40., 8.], Some(0), 90);
        // Only the oil holds it: it creeps at P/c.
        assert!((m.run.q(V).value() - 8. / DRAG).abs() < 1e-3);
        assert!(m.run.q(X).value() > 1.);
        // Without the negatives' turn the spring pushes on, not back: no rest where k·x = P.
        let m = pulled(&[40., 8.], Some(1), 90);
        assert!(m.run.q(X).value() > 1.);
        // The parts in order: the stretch, the spring's turn back, the oil's, the forces added.
        let m = pulled(&[40., 8.], Some(3), 90);
        assert!(m.run.q(X).value().abs() < 1e-12);
    }
}
