//! A box on a smooth floor pulled by a rope at an angle, made of its formulas: the rope's pull
//! in its parts along the floor and up, T cos θ and T sin θ; up and down, the weight, the
//! floor's push and the rope's lift added to nothing, so the floor pushes less; along the
//! floor the pull's part alone speeds it up.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::algebra::solved_pair;
use crate::math::linear::{added, toward};
use crate::math::trigonometry::cos;
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::dynamics::{support_of, weight_part};
use crate::phys::kinematics::measure::time;
use crate::phys::letters::{AX, AY, C, FY, G, K, M, N, S, TO_RAD, U, VX, X};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const PULL: Slider<Newton> = Slider::new(0, Range::new("rope's pull", 0., 30., 20.));
const ANGLE: Slider<Degree> = Slider::new(1, Range::new("rope's angle", 0., 60., 30.));
const MASS: Slider<Kilogram> = Slider::new(2, Range::new("mass", 3., 10., 5.));

pub const FREE_BODY_PARAMS: &[Param] = &[PULL.param, ANGLE.param, MASS.param];

const T: Letter<Newton> = Letter::new("T");
const TH: Letter<Degree> = Letter::new("θ");
const W: Letter<Newton> = Letter::new("w");
const TX: Letter<Newton> = Letter::new("T cos θ");
const TY: Letter<Newton> = Letter::new("T sin θ");
const HELD: Letter<MetrePerSecondSquared> = Letter::new("N/m");

/// The floor's stiffness and damping; a run's length.
const STIFF: f64 = 20000.;
const DAMPER: f64 = 600.;
const RUN: f64 = 3.;

/// Tx = T cos θ, Ty = T sin θ; down: Fy = w − N − Ty with N = k·s + c·u, s = ∫u dt,
/// u = ∫(Fy/m) dt; along: ax = Tx/m, vx = ∫ax dt, x = ∫vx dt.
static LAW: crate::law::Law = crate::law::Law::new("free-body");

/// The free-body diagram's own law, as a law called: what a surface must push across itself
/// (along `out`, one long) to hold a body the other `forces` press into it: the forces' parts
/// across, added and turned back, −Σ F·out.
pub fn held_across(forces: &[QV<Newton, 2>], out: [f64; 2]) -> Q<Newton> {
    let across = QV::<Pure, 2>::new(out);
    let pressed = forces.iter().fold(Q::<Newton>::new(0.), |sum, f| {
        sum + f.dot(across).to::<Newton>()
    });
    LAW.gives(-pressed)
}

pub fn free_body_form() -> Form {
    let b = Build::<Second>::new();
    let t = b.slider(PULL, T);
    let deg = b.slider(ANGLE, TH);
    let m = b.slider(MASS, M);
    let rad = b.constant_as(std::f64::consts::PI / 180., TO_RAD);
    b.hush(rad);
    let th = b.mul(deg, rad);
    let g = b.constant_as(STANDARD_GRAVITY.value(), G);
    let k = b.constant_as(STIFF, K);
    let c = b.constant_as(DAMPER, C);
    let w = b.named(weight_part(&b, m, g, W, "the box's weight"), W);
    // The rope's pull an arrow at θ (the vector's own law): along the floor and up.
    let [tx, ty] = toward(&b, t, th).xs;
    let tx = b.named(tx, TX);
    let ty = b.named(ty, TY);
    let s = b.integral_as(S);
    let u = b.integral_as(U);
    let n = b.named(b.mul(k, s) + b.mul(c, u), N);
    // Down and up: the weight, the floor's push and the rope's lift, added head to tail.
    let down = |x| Vector::new(&b, [x]);
    let [fy] = added(&b, down(w), &[down(-n), down(-ty)]).xs;
    let fy = b.named(fy, FY);
    let ay = b.named(fy / m, AY);
    // Along: m·ax = T cos θ; up, held: m·(N/m) = m·g − T sin θ; the two solved together.
    let none = b.zero();
    let [ax, held] = solved_pair(&b, [[m, none], [none, m]], [tx, b.mul(m, g) - ty]);
    let ax = b.named(ax, AX);
    b.named(held, HELD);
    let vx = b.integral_as(VX);
    let x = b.integral_as(X);
    b.feed(u, ay);
    b.feed(s, u);
    b.feed(vx, ax);
    b.feed(x, vx);
    b.root(x);
    b.finish()
}

fn after(run: &mut Run) {
    if run.t() > RUN {
        run.restart();
    }
}

/// The floor's push and the speed, worked apart: N = m g − T sin θ, v = (T cos θ/m) t.
fn law(run: &Run) -> (Q<Newton>, Q<MetrePerSecond>) {
    let v = &run.params;
    let (t, th, m) = (PULL.read(v), ANGLE.read(v), MASS.read(v));
    let n = (m * STANDARD_GRAVITY).to::<Newton>() - t * th.sin();
    let speed = (t * th.cos() / m * time::<Second>(run)).to();
    (n, speed)
}

/// The box's weight and the rope's lift, worked apart from the sliders.
fn weight(run: &Run) -> Q<Newton> {
    (MASS.read(&run.params) * STANDARD_GRAVITY).to()
}
fn lift(run: &Run) -> Q<Newton> {
    let v = &run.params;
    PULL.read(v) * ANGLE.read(v).sin()
}

/// Below this speed the floor's squeeze rests: its speeding up is no size to judge.
const RESTS: Q<MetrePerSecond> = Q::new(1e-6);

/// The row while the squeeze moves, unscored once it rests.
fn moving(run: &Run, o: Observable) -> Observable {
    if run.q(U).abs() > RESTS {
        o
    } else {
        o.unscored()
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let (n, v) = law(run);
    vec![
        Row::new("the floor pushes up", run.q(N)).against(n).row(),
        // The second law up and down while the floor's squeeze still moves: (w − N − T sin θ)/m,
        // worked apart from the sliders and the floor's push.
        moving(
            run,
            Row::new("speeding up and down", run.q(AY))
                .against(((weight(run) - run.q(N) - lift(run)) / MASS.read(&run.params)).to())
                .row(),
        ),
        Row::new("speed along the floor", run.q(VX))
            .against(v)
            .row(),
        Row::new("weight", run.q(W)).row(),
        // The rope's part along, T cos θ, by the cosine's own law.
        Row::new(
            "the rope's pull along, T cos θ",
            run.q(T) * cos(run.q(TH).to::<Radian>().value()),
        )
        .against(run.q(TX))
        .row(),
        // What the floor must push: the support's law, less what the rope lifts.
        Row::new(
            "the floor's push, the support less the lift",
            support_of(run.q(M), STANDARD_GRAVITY, Q::new(0.)) - run.q(TY),
        )
        .against(run.q(N))
        .row(),
        Row::new(
            "the floor's push, the two equations solved",
            (run.q(HELD) * run.q(M)).to(),
        )
        .against(run.q(N))
        .row(),
    ]
}

const FLOOR: f32 = 0.75;
const LEFT: f32 = 0.2;
const SCALE: f32 = 0.08;

fn draw(run: &Run, stage: &mut Stage) {
    kit::support(stage, [0.03, FLOOR], [1.57, FLOOR], 1.);
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    let side = 0.05 + 0.006 * run.q(M).value() as f32;
    let s = run.q(S).value() as f32;
    let (a, b) = ([x - side, FLOOR - 2. * side + s], [x + side, FLOOR + s]);
    kit::block(stage, a, b, ink::COOL, 0.);
    let c = [x, FLOOR - side + s];
    // The rope from the box's front, at its angle; the forces on the box, to one scale.
    let th = run.q(TH).to::<Radian>().value() as f32;
    let rope = [b[0] + 0.25 * th.cos(), c[1] - 0.25 * th.sin()];
    stage.line([b[0], c[1]], rope, kit::pen::FINE, ink::INK, 1., 0.);
    let per = 0.004;
    let (t, n, w) = (
        run.q(T).value() as f32,
        run.q(N).value() as f32,
        run.q(W).value() as f32,
    );
    let pull = [t * per * th.cos(), -t * per * th.sin()];
    kit::push(stage, c, pull, ink::VIOLET);
    kit::push(stage, [c[0] - 0.01, c[1]], [0., w * per], ink::HOT);
    kit::push(stage, [c[0] + 0.01, c[1]], [0., -n * per], ink::GOLD);
    kit::note(
        stage,
        "violet: the rope's pull; red: the weight; gold: the floor's push",
    );
}

/// The floor's push against the rope's angle: less the steeper the rope.
fn plot(run: &Run) -> Plot {
    let v = &run.params;
    let (t, m) = (PULL.read(v), MASS.read(v));
    let w = (m * STANDARD_GRAVITY).to::<Newton>();
    Graph::<Degree, Newton>::new(
        Axis::new("rope's angle", 0., 60.),
        Axis::new(
            "the floor's push",
            0.,
            (MASS.max() * STANDARD_GRAVITY).to::<Newton>().value(),
        ),
    )
    .law(|th| w - t * th.sin())
    .measured("now", Trace::Dots, [(run.q(TH), run.q(N))], ink::GOLD)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    let side = 0.05 + 0.006 * run.q(M).value() as f32;
    let c = [x, FLOOR - side];
    algebra::places(
        run,
        &[
            T.at([c[0] + 0.12, c[1] - 0.08]),
            TH.at([c[0] + side + 0.05, c[1] - 0.01]),
            TX.at([c[0] + 0.12, c[1]]),
            TY.at([c[0] + 0.05, c[1] - 0.12]),
            N.at([c[0] + 0.01, c[1] - 0.15]),
            W.at([c[0] - 0.01, c[1] + 0.15]),
            M.at(c),
            G.at([c[0] - 0.05, c[1] + 0.15]),
            FY.at([c[0] - 0.08, c[1]]),
            AY.at([c[0] - 0.08, c[1] + 0.04]),
            AX.at([c[0] + 0.08, c[1] + 0.04]),
            VX.at([c[0] + 0.08, c[1] + 0.08]),
            X.at([c[0], FLOOR + 0.03]),
            S.at([c[0] - side, FLOOR]),
            U.at([c[0] - side - 0.04, FLOOR]),
            K.at([c[0] + side, FLOOR]),
            C.at([c[0] + side + 0.04, FLOOR]),
        ],
    )
}

pub static FREE_BODY_SPEC: Spec = Spec {
    h: crate::step!(1e-4),
    after: Some(after),
    ..Spec::new(free_body_form, rows, draw, plot, places)
};

pub const FREE_BODY: crate::Lens = crate::Lens {
    scale: Some(0),
    params: FREE_BODY_PARAMS,
    // Judged 0.15 s from the start, while the floor's squeeze still moves.
    switches: &[crate::Switch::term(algebra::PARTS, algebra::EVERY_ROW).after(0.15)],
    poke: Some("From the start"),
    ..crate::phys::spine::lens_of("free-body", "4A", |_| {
        Box::new(Algebra::new(&FREE_BODY_SPEC, FREE_BODY_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn pulled(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&FREE_BODY_SPEC, FREE_BODY_PARAMS);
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
    fn the_floor_pushes_less_by_the_ropes_lift_and_the_box_speeds_up_by_its_pull_along() {
        let g = 9.806_65;
        for (t, th, m) in [(20., 30., 5.), (30., 60., 10.), (5., 0., 3.)] {
            let r = pulled(&[t, th, m], None);
            let a = f64::to_radians(th);
            // N = mg − T sin θ, v = (T cos θ/m) t, worked here.
            assert!((r.run.q(N).value() - (m * g - t * a.sin())).abs() < 1e-3 * m * g);
            let v = t * a.cos() / m * r.run.t();
            assert!((r.run.q(VX).value() - v).abs() < 1e-9 + 1e-9 * v);
        }
    }

    #[test]
    fn without_its_parts_the_box_falls_through_or_stands_still() {
        // No solving: it stays put; no weight or no sum: it is not held up as the law says.
        let form = free_body_form();
        let at = |key| crate::phys::kinematics::measure::switch_of(&form, key);
        let r = pulled(&[20., 30., 5.], at("linear-system"));
        assert!(r.run.q(VX).value().abs() < 1e-12);
        for k in [at("weight"), at("vector-sum")] {
            let r = pulled(&[20., 30., 5.], k);
            let n = r.run.q(N).value();
            assert!((n - (5. * 9.806_65 - 10.)).abs() > 5., "{k:?}: {n}");
        }
    }
}
