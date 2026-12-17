//! A puck on ice pulled by two ropes, made of its formulas: the first pull along the ice, the
//! second turned by an angle, its parts across and up; the forces added head to tail are the
//! one force the puck feels, and it speeds up along that force.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{added, along_axis, toward};
use crate::phys::kinematics::measure::{angle_of, heading as heading_of, time};
use crate::phys::kinematics::speeding;
use crate::phys::letters::{AX, AY, F1, F2, FX, FY, M, TO_RAD, VX, VY, X, Y};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

const FIRST: Slider<Newton> = Slider::new(0, Range::new("first pull", 0., 10., 6.));
const SECOND: Slider<Newton> = Slider::new(1, Range::new("second pull", 0., 10., 4.));
const TURN: Slider<Degree> = Slider::new(2, Range::new("second rope's angle", 0., 180., 60.));

pub const FORCE_PARAMS: &[Param] = &[FIRST.param, SECOND.param, TURN.param];

const TH: Letter<Degree> = Letter::new("θ");
const F2X: Letter<Newton> = Letter::new("F₂x");
const F2Y: Letter<Newton> = Letter::new("F₂y");

/// The puck's mass.
const MASS: f64 = 2.;
/// How long a run lasts before the puck is set back.
const RUN: f64 = 2.3;

/// The one force a body feels from the pushes and pulls on it: `first` and the `rest` added
/// head to tail from none, by the vector sum's own law.
fn felt<'b, T: Unit, const K: usize>(
    b: &'b Build<T>,
    first: Vector<'b, <Newton as Unit>::D, K>,
    rest: &[Vector<'b, <Newton as Unit>::D, K>],
) -> Vector<'b, <Newton as Unit>::D, K> {
    let none = Vector::new(b, [(); K].map(|()| b.zero()));
    let all: Vec<_> = std::iter::once(first).chain(rest.iter().copied()).collect();
    added(b, none, &all)
}

/// Force's own law, as a part of another lens's form: the one force a body feels from the
/// pushes and pulls on it, `first` and the `rest` added as vectors, marked there as this lens
/// (its components taken away together).
pub fn net_force<'b, T: Unit, const K: usize>(
    b: &'b Build<T>,
    first: Vector<'b, <Newton as Unit>::D, K>,
    rest: &[Vector<'b, <Newton as Unit>::D, K>],
) -> Vector<'b, <Newton as Unit>::D, K> {
    b.entry("force", || {
        let f = felt(b, first, rest);
        if let Some((x, others)) = f.xs.split_first() {
            b.mark(*x, "the force felt", 0., Some("force"));
            for o in others {
                b.join(*o, *x);
                b.hush(*o);
            }
        }
        f
    })
}

/// [`net_force`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let f = |x: f64| Vector::new(&b, [b.constant::<Newton>(x, "F")]);
    net_force(&b, f(2.), &[f(-1.)]);
    b.finish()
}

/// The first pull an arrow along the ice, the second an arrow at θ (F₂x, F₂y), by the
/// vector's own law; the force felt, the two added (Fx, Fy); a = F/m; v = ∫a dt by
/// acceleration's own law; x = ∫v dt.
pub fn force_form() -> Form {
    let b = Build::<Second>::new();
    let f1 = b.slider(FIRST, F1);
    let f2 = b.slider(SECOND, F2);
    let deg = b.slider(TURN, TH);
    let rad = b.constant_as(std::f64::consts::PI / 180., TO_RAD);
    b.hush(rad);
    let th = b.mul(deg, rad);
    let first = along_axis::<Second, _, 2>(&b, f1, 0);
    let second = toward(&b, f2, th);
    for o in second.xs {
        b.join(o, first.xs[0]);
    }
    b.named(second.xs[0], F2X);
    b.named(second.xs[1], F2Y);
    let [fx, fy] = felt(&b, first, &[second]).xs;
    let fx = b.named(fx, FX);
    let fy = b.named(fy, FY);
    let m = b.constant_as(MASS, M);
    let ax = b.named(fx / m, AX);
    let ay = b.named(fy / m, AY);
    let (rx, vx) = speeding(&b, None, ax);
    let (ry, vy) = speeding(&b, None, ay);
    b.join(ry, rx);
    let vx = b.named(vx, VX);
    let vy = b.named(vy, VY);
    let x = b.integral_as(X);
    let y = b.integral_as(Y);
    b.feed(x, vx);
    b.feed(y, vy);
    b.root(x);
    b.finish()
}

/// The pulls added by the law of cosines, and their direction, worked apart from the parts.
fn net(run: &Run) -> (Q<Newton>, Q<Degree>) {
    let v = &run.params;
    let (a, b, t) = (FIRST.read(v), SECOND.read(v), TURN.read(v));
    let size = (a * a + b * b + a * b * (2. * t.cos()))
        .sqrt()
        .to::<Newton>();
    (size, angle_of(b * t.sin(), a + b * t.cos()).to())
}

/// The direction it has moved since let go.
fn heading(run: &Run) -> Option<Q<Degree>> {
    let moved = QV::of([run.q(X), run.q(Y)]);
    (moved.norm().value() > 1e-6).then(|| heading_of(moved).to())
}

fn after(run: &mut Run) {
    let p = at(run);
    if run.t() > RUN || !(0.05..1.55).contains(&p[0]) || !(0.05..0.95).contains(&p[1]) {
        run.restart();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let (size, along) = net(run);
    // The parts added are the law of cosines' sum by themselves: shown, not scored.
    let felt = QV::of([run.q(FX), run.q(FY)]).norm();
    let mut out = vec![Row::new("the force felt", felt).row()];
    if let Some(h) = heading(run) {
        out.push(Row::new("the way it moves", h).against(along).row());
    }
    // From rest, ½ (F/m) t² along the force, worked apart.
    let t = time::<Second>(run);
    let gone: Q<Metre> = (size / Q::<Kilogram>::new(MASS) * t * t).to::<Metre>() * 0.5;
    out.push(
        Row::new("moved", QV::of([run.q(X), run.q(Y)]).norm())
            .against(gone)
            .row(),
    );
    out
}

const PUCK: [f32; 2] = [0.55, 0.62];
const SCALE: f32 = 0.05;
/// Stage units a newton for the arrows.
const PER_N: f32 = 0.03;

fn at(run: &Run) -> [f32; 2] {
    [
        PUCK[0] + run.q(X).value() as f32 * SCALE,
        PUCK[1] - run.q(Y).value() as f32 * SCALE,
    ]
}

fn draw(run: &Run, stage: &mut Stage) {
    kit::wash(stage, [0.03, 0.05], [1.57, 0.95], ink::COOL, 0.08);
    let p = at(run);
    let (f1, f2x, f2y) = (run.q(F1).value(), run.q(F2X).value(), run.q(F2Y).value());
    let (fx, fy) = (run.q(FX).value(), run.q(FY).value());
    let tip = |dx: f64, dy: f64| [p[0] + dx as f32 * PER_N, p[1] - dy as f32 * PER_N];
    // The ropes, each as long as its pull, and the force they add to.
    stage.arrow(p, tip(f1, 0.), kit::pen::LINE, ink::VIOLET, 0.9, 0.2);
    stage.arrow(p, tip(f2x, f2y), kit::pen::LINE, ink::VIOLET, 0.9, 0.2);
    stage.line(
        tip(f1, 0.),
        tip(f1 + f2x, f2y),
        kit::pen::HAIR,
        ink::VIOLET,
        0.6,
        0.,
    );
    stage.arrow(p, tip(fx, fy), kit::pen::LINE, ink::GOLD, 1., 0.4);
    stage.ring(PUCK, 0.006, kit::pen::HAIR, ink::DIM, 0.8, 0.);
    stage.disc(p, 0.03, kit::shade(ink::INK, 0.4), 1., 0.);
    stage.ring(p, 0.03, kit::pen::FINE, ink::MUTED, 1., 0.);
    kit::note(stage, "violet: the two pulls; gold: the force they add to");
    stage.tag(
        [0.06, 0.12],
        format!("a {MASS} kg puck on ice"),
        ink::DIM,
        Anchor::Start,
    );
}

/// The force felt against the angle between the ropes.
fn plot(run: &Run) -> Plot {
    let v = &run.params;
    let (a, b) = (FIRST.read(v), SECOND.read(v));
    Graph::<Degree, Newton>::new(
        Axis::new("second rope's angle", 0., 180.),
        Axis::new("the force felt", 0., (FIRST.max() + SECOND.max()).value()),
    )
    .law(|t| (a * a + b * b + a * b * (2. * t.cos())).sqrt().to())
    .now(
        (TURN.read(v), QV::of([run.q(FX), run.q(FY)]).norm()),
        ink::GOLD,
    )
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = at(run);
    let (f1, f2x, f2y) = (run.q(F1).value(), run.q(F2X).value(), run.q(F2Y).value());
    let (fx, fy) = (run.q(FX).value(), run.q(FY).value());
    let tip = |dx: f64, dy: f64| [p[0] + dx as f32 * PER_N, p[1] - dy as f32 * PER_N];
    algebra::places(
        run,
        &[
            F1.at(tip(f1, 0.)),
            F2.at(tip(f2x, f2y)),
            TH.at(tip(1., 0.5)),
            F2X.at(tip(f2x, 0.)),
            F2Y.at(tip(0., f2y)),
            FX.at(tip(fx, 0.)),
            FY.at(tip(fx, fy)),
            M.at(p),
            AX.at(tip(fx / 2., fy / 2.)),
            AY.at(tip(fx / 2., fy / 2. + 0.5)),
            VX.at(tip(-1., 0.)),
            VY.at(tip(0., -1.)),
            X.at([p[0], 0.9]),
            Y.at([0.08, p[1]]),
        ],
    )
}

pub static FORCE_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(force_form, rows, draw, plot, places)
};

pub const FORCE: crate::Lens = crate::Lens {
    scale: Some(0),
    params: FORCE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("force", "4A", |_| {
        Box::new(Algebra::new(&FORCE_SPEC, FORCE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn pulled(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&FORCE_SPEC, FORCE_PARAMS);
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
    fn the_puck_moves_along_the_pulls_added() {
        // 6 N and 4 N at a right angle: √52 N along atan(4/6), worked here.
        let m = pulled(&[6., 4., 90.], None);
        let h = heading(&m.run).map_or(0., Q::value);
        assert!((h - (4f64 / 6.).atan().to_degrees()).abs() < 1e-6, "{h}");
        let felt = m.run.q(FX).value().hypot(m.run.q(FY).value());
        assert!((felt - 52f64.sqrt()).abs() < 1e-9);
        // From rest, x = ½ (F/m) t².
        let t = m.run.t();
        assert!((m.run.q(X).value() - 0.5 * 6. / MASS * t * t).abs() < 1e-6);
    }

    #[test]
    fn without_the_parts_or_their_sum_it_goes_the_wrong_way() {
        let along = (4f64 / 6.).atan().to_degrees();
        for k in [0, 1, 2] {
            let m = pulled(&[6., 4., 90.], Some(k));
            let h = heading(&m.run).map_or(-90., Q::value);
            assert!((h - along).abs() > 10., "{k}: {h}");
        }
    }
}
