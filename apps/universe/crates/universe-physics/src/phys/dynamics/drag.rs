//! A cyclist coasting on a level road, made of its formulas: the air pushes back with
//! D = ½·ρ·CA·v², the square of the speed; the second law slows the rider by D/m, fast at
//! first and ever more gently.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::differential::first_order;
use crate::math::number::squared;
use crate::phys::dynamics::accel;
use crate::phys::kinematics::measure::{kept, ln, time};
use crate::phys::letters::{A, M, RHO, V, V0, X};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const START: Slider<MetrePerSecond> =
    Slider::new(0, Range::new("speed at the start", 5., 20., 14.));
const AREA: Slider<SquareMetre> = Slider::new(1, Range::new("drag area (C A)", 0.2, 1., 0.5));
const MASS: Slider<Kilogram> = Slider::new(2, Range::new("rider and bicycle", 50., 120., 80.));

pub const DRAG_PARAMS: &[Param] = &[START.param, AREA.param, MASS.param];

const CA: Letter<SquareMetre> = Letter::new("CA");
const D: Letter<Newton> = Letter::new("D");
const KAPPA: Letter<PerSecond> = Letter::new("κ·v₀");
const NONE: Letter<PerSecond> = Letter::new("0");
const W: Letter<Pure> = Letter::new("v₀/v");

/// The air's density; a run's length.
const AIR: Q<KilogramPerCubicMetre> = Q::new(1.2);
const RUN: Q<Second> = Q::new(30.);

/// The air's drag on a body as this lens makes it: D = ½·ρ·CA·v², the speed squared by the
/// power's own law, named by `l`. A lens whose
/// body moves through air is made of this.
pub fn drag_of<'b>(
    b: &'b Build<Second>,
    rho: N<'b, <KilogramPerCubicMetre as Unit>::D>,
    ca: N<'b, <SquareMetre as Unit>::D>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
    l: Letter<Newton>,
) -> N<'b, <Newton as Unit>::D> {
    let half = b.number(0.5);
    b.named(b.mul4(half, rho, ca, squared(b, v)), l)
}

/// [`drag_of`] as a part of another lens, marked there as this lens: its own law, run.
pub fn drag_part<'b>(
    b: &'b Build<Second>,
    rho: N<'b, <KilogramPerCubicMetre as Unit>::D>,
    ca: N<'b, <SquareMetre as Unit>::D>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
    l: Letter<Newton>,
    name: &'static str,
) -> N<'b, <Newton as Unit>::D> {
    b.part("drag", name, 0., || drag_of(b, rho, ca, v, l))
}

/// D = ½·ρ·CA·v², a = −D/m by the second law's own law, v = ∫a dt from v₀, x = ∫v dt; and
/// v₀/v, which grows in a line, κ·v₀ a second (κ = ρ·CA/2m): the first-order linear
/// equation y′ = q − p·y with q = κ·v₀ and nothing pulling back.
pub fn drag_form() -> Form {
    let b = Build::<Second>::new();
    let v0 = b.slider(START, V0);
    let ca = b.slider(AREA, CA);
    let m = b.slider(MASS, M);
    let rho = b.constant_as(AIR.value(), RHO);
    let v = b.named(b.integral::<MetrePerSecond>(Some(v0)), V);
    let x = b.integral_as(X);
    let d = drag_of(&b, rho, ca, v, D);
    let a = b.named(-accel(&b, d, m), A);
    b.feed(v, a);
    b.feed(x, v);
    let two = b.number(2.);
    let kappa = b.named(b.mul(rho, ca) / b.mul(two, m) * v0, KAPPA);
    let none = b.constant_as(0., NONE);
    b.hush(none);
    let one = b.number(1.);
    let w = b.named(b.integral::<Pure>(Some(one)), W);
    b.feed(w, first_order(&b, none, kappa, w));
    b.root(v);
    b.finish()
}

fn after(run: &mut Run) {
    if time(run) > RUN {
        run.restart();
    }
}

/// The speed and the way gone at time t, worked apart: with κ = ρ·CA/2m,
/// v = v₀/(1 + κ v₀ t) and x = ln(1 + κ v₀ t)/κ.
fn coasting(run: &Run, t: Q<Second>) -> (Q<MetrePerSecond>, Q<Metre>) {
    let v = &run.params;
    let (v0, ca, m) = (START.read(v), AREA.read(v), MASS.read(v));
    let kappa: Q<PerMetre> = (AIR * ca / (m * 2.)).to();
    let grow: Q<Pure> = (kappa * v0 * t).to();
    let speed = v0 / (1. + grow.value());
    let way: Q<Metre> = (ln(grow + Q::new(1.)) / kappa).to();
    (speed, way)
}

fn rows(run: &Run) -> Vec<Observable> {
    let (v, x) = coasting(run, time::<Second>(run));
    vec![
        Row::new("speed", run.q(V)).against(v).row(),
        Row::new("coasted", run.q(X)).against(x).row(),
        Row::new("the air's push", run.q(D)).row(),
        // v₀/v in a line, by the first-order linear law, against the speed the run has.
        Row::new("v₀/v, a line in time", run.q(W))
            .against((run.q(V0) / run.q(V)).to())
            .row(),
    ]
}

const ROAD: f32 = 0.72;

fn draw(run: &Run, stage: &mut Stage) {
    // The road moves under the rider: a mark every 5 m, as far as the model has gone.
    kit::block(stage, [0.03, ROAD], [1.57, ROAD + 0.04], ink::WALL, 0.);
    let x = run.q(X).value() as f32;
    let per = 0.02;
    for k in 0..40 {
        let m = (x / 5.).floor() * 5. + (k as f32 - 10.) * 5.;
        let at = 0.5 + (m - x) * per;
        if (0.03..1.57).contains(&at) {
            stage.line(
                [at, ROAD],
                [at, ROAD + 0.04],
                kit::pen::FINE,
                ink::DIM,
                0.9,
                0.,
            );
            if (m as i64) % 25 == 0 && m >= 0. {
                stage.tag(
                    [at, ROAD + 0.08],
                    format!("{m} m", m = crate::short(m)),
                    ink::DIM,
                    Anchor::Middle,
                );
            }
        }
    }
    // The rider: two wheels and a body as wide as the drag area.
    let w = 0.04 + 0.06 * run.q(CA).value() as f32;
    kit::ball(
        stage,
        [0.44, ROAD - 0.035],
        0.035,
        kit::shade(ink::INK, 0.5),
        0.,
    );
    kit::ball(
        stage,
        [0.56, ROAD - 0.035],
        0.035,
        kit::shade(ink::INK, 0.5),
        0.,
    );
    kit::block(
        stage,
        [0.5 - w / 2., ROAD - 0.17],
        [0.5 + w / 2., ROAD - 0.07],
        ink::WARM,
        0.,
    );
    // The air's push, back, as long as the model's D.
    let d = run.q(D).value() as f32;
    kit::push(
        stage,
        [0.5 - w / 2., ROAD - 0.12],
        [-d * 0.004, 0.],
        ink::HOT,
    );
    let law = Some(coasting(run, time::<Second>(run)).0);
    kit::Dial::of(([1.25, 0.35], 0.12), Q::new(20.), run.q(V), law, ink::COOL)
        .below()
        .draw(stage);
    kit::note(stage, "red: the air's push");
}

/// The speed against the time: falling fast at first, then ever more gently.
fn plot(run: &Run) -> Plot {
    Graph::<Second, MetrePerSecond>::new(
        Axis::new("time", 0., RUN.value()),
        Axis::new("speed", 0., START.max().value()),
    )
    .law(|t| coasting(run, t).0)
    .measured("the rider", Trace::Line, kept(run, V), ink::COOL)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            D.at([0.35, ROAD - 0.12]),
            RHO.at([0.2, ROAD - 0.25]),
            CA.at([0.5, ROAD - 0.17]),
            M.at([0.5, ROAD - 0.1]),
            A.at([0.6, ROAD - 0.2]),
            V.at([1.25, 0.35]),
            V0.at([1.1, 0.2]),
            X.at([0.5, ROAD + 0.04]),
        ],
    )
}

pub static DRAG_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(drag_form, rows, draw, plot, places)
};

/// Where this lens offers its law as a part of another's form: its one entry point,
/// [`drag_part`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let rho = b.constant_as(1.2, RHO);
    let ca = b.constant_as(0.5, CA);
    let v = b.constant_as(1., V);
    drag_part(&b, rho, ca, v, D, "drag");
    b.finish()
}
pub const DRAG: crate::Lens = crate::Lens {
    scale: Some(0),
    params: DRAG_PARAMS,
    formula: Some("drag-force"),
    switches: algebra::FROM_PARTS,
    poke: Some("From the start"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("drag", "4A", |_| {
        Box::new(Algebra::new(&DRAG_SPEC, DRAG_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn coasted(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&DRAG_SPEC, DRAG_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..(10 * 60) {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_rider_slows_as_the_closed_form_of_square_drag() {
        for (v0, ca, m) in [(14., 0.5, 80.), (20., 1., 50.), (5., 0.2, 120.)] {
            let r = coasted(&[v0, ca, m], None);
            let t = r.run.t();
            // κ = ρ CA / 2m; v = v₀/(1 + κ v₀ t), worked here.
            let k = 1.2 * ca / (2. * m);
            let v = v0 / (1. + k * v0 * t);
            assert!((r.run.q(V).value() - v).abs() < 1e-4 * v0, "{v0} {ca} {m}");
            let x = (1. + k * v0 * t).ln() / k;
            assert!((r.run.q(X).value() - x).abs() < 1e-3 * x);
        }
    }

    #[test]
    fn without_the_second_law_it_never_slows() {
        let k = crate::phys::kinematics::measure::switch_of(&drag_form(), "newton-second");
        assert!(k.is_some());
        assert!((coasted(&[14., 0.5, 80.], k).run.q(V).value() - 14.).abs() < 1e-9);
    }
}
