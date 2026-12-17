//! A crate pushed slowly up a smooth ramp, made of its formulas: the push answers the weight's
//! part along the slope, F = w·sin θ, and the work it does, W = ∫F·v dt, is m·g times the
//! height gained, however steep the ramp: the crate's potential energy, U = m·g·y.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::calculus::area_of;
use crate::math::linear::dot;
use crate::math::trigonometry::sine;
use crate::math::vector_calculus::{gradient_at, line_integral_of, potential_at};
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::dynamics::weight_part;
use crate::phys::energy::work_done;
use crate::phys::kinematics::measure::logged;
use crate::phys::letters::{F, FV, G, M, S, TO_RAD, V, Y};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const MASS: Slider<Kilogram> = Slider::new(0, Range::new("crate", 5., 50., 20.));
const SLOPE: Slider<Degree> = Slider::new(1, Range::new("ramp's slope", 10., 80., 30.));

pub const POTENTIAL_ENERGY_PARAMS: &[Param] = &[MASS.param, SLOPE.param];

const TH: Letter<Degree> = Letter::new("θ");
const WT: Letter<Newton> = Letter::new("w");
const W: Letter<Joule> = Letter::new("W");
const U: Letter<Joule> = Letter::new("U");
const PULL: Letter<Newton> = Letter::new("−w·sin θ");
const STORED: Letter<Joule> = Letter::new("−∫F_g·v dt");

/// The slow push's speed along the ramp; the height it is pushed to.
const CREEP: f64 = 0.5;
const TOP: f64 = 2.;

/// U = m·g·y.
fn of_height_at<'b>(
    b: &'b Build<Second>,
    m: N<'b, <Kilogram as Unit>::D>,
    g: N<'b, <MetrePerSecondSquared as Unit>::D>,
    y: N<'b, <Metre as Unit>::D>,
) -> N<'b, <Joule as Unit>::D> {
    b.mul3(m, g, y)
}

/// Potential energy's own law, as a part of another lens's form: m·g·y of the mass `m` at the
/// height `y` where things fall at `g`, marked there as this lens.
pub fn of_height<'b>(
    b: &'b Build<Second>,
    m: N<'b, <Kilogram as Unit>::D>,
    g: N<'b, <MetrePerSecondSquared as Unit>::D>,
    y: N<'b, <Metre as Unit>::D>,
) -> N<'b, <Joule as Unit>::D> {
    b.part("potential-energy", "the energy of height", 0., || {
        of_height_at(b, m, g, y)
    })
}

/// The energy kept against a force `f` (gravity's, a spring's, a field's) by a body moving at
/// `v` through it: the work the force does taken away, U = −∫F·v dt, F·v by the dot product's
/// own law.
fn stored<'b, const K: usize>(
    b: &'b Build<Second>,
    f: Vector<'b, <Newton as Unit>::D, K>,
    v: Vector<'b, <MetrePerSecond as Unit>::D, K>,
) -> N<'b, <Joule as Unit>::D> {
    let u = b.integral::<Joule>(None);
    b.feed(u, -dot(b, f, v));
    u
}

/// Potential energy's own law for any force, as a part of another lens's form: the energy a
/// body moving at `v` keeps against the force `f` on it, U = −∫F·v dt, marked there as this
/// lens.
pub fn stored_against<'b, const K: usize>(
    b: &'b Build<Second>,
    f: Vector<'b, <Newton as Unit>::D, K>,
    v: Vector<'b, <MetrePerSecond as Unit>::D, K>,
) -> N<'b, <Joule as Unit>::D> {
    b.part(
        "potential-energy",
        "the energy kept against the force",
        0.,
        || stored(b, f, v),
    )
}

static LAW: crate::law::Law = crate::law::Law::new("potential-energy");

/// Potential energy's own law, as a law called: m·g·y.
pub fn height_energy(m: Q<Kilogram>, g: Q<MetrePerSecondSquared>, y: Q<Metre>) -> Q<Joule> {
    LAW.gives((m * g * y).to())
}

/// Potential energy's own law for any force along a line, as a law called: the energy kept
/// going from `from` to `to` against the force `force(x)`, −∫F dx (the integral's own law),
/// in the units the force and the places are given in.
pub fn kept_along(force: impl Fn(f64) -> f64, from: f64, to: f64) -> f64 {
    LAW.gives(-area_of(force, from, to, 64))
}

/// [`of_height`] and [`stored_against`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let m = b.constant::<Kilogram>(1., "m");
    let g = b.constant::<MetrePerSecondSquared>(9.8, "g");
    of_height(&b, m, g, b.constant::<Metre>(2., "y"));
    let f = Vector::new(&b, [b.constant::<Newton>(-9.8, "F")]);
    stored_against(
        &b,
        f,
        Vector::new(&b, [b.constant::<MetrePerSecond>(1., "v")]),
    );
    b.finish()
}

/// w = m·g by weight's own law, F = w·sin θ (sin θ by the sine's), s = ∫v dt, y = s·sin θ,
/// W = ∫F·v dt by work's, U = m·g·y; and the energy kept against gravity's pull along the
/// slope, −w·sin θ, −∫F_g·v dt.
pub fn potential_energy_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let deg = b.slider(SLOPE, TH);
    let rad = b.constant_as(std::f64::consts::PI / 180., TO_RAD);
    b.hush(rad);
    let sin = sine(&b, b.mul(deg, rad));
    let g = b.constant_as(STANDARD_GRAVITY.value(), G);
    let w = weight_part(&b, m, g, WT, "the crate's weight");
    let f = b.named(b.scaled(w, &[sin]), F);
    let v = b.constant_as(CREEP, V);
    let s = b.integral_as(S);
    let y = b.named(b.scaled(s, &[sin]), Y);
    let fv = b.named(b.mul(f, v), FV);
    let work = b.named(work_done(&b, fv), W);
    b.named(of_height_at(&b, m, g, y), U);
    let pull = b.named(-f, PULL);
    let kept = stored(&b, Vector::new(&b, [pull]), Vector::new(&b, [v]));
    b.named(kept, STORED);
    b.feed(s, v);
    b.root(work);
    b.finish()
}

fn after(run: &mut Run) {
    if run.q(Y).value() > TOP {
        let (th, w) = (run.q(TH).value(), run.q(W).value());
        run.log.retain(|p| (p[0] - th).abs() > 1e-9);
        run.log.push([th, w]);
        run.restart();
    }
}

/// m g y, worked from the sliders and the height gained apart from the cards.
fn law(run: &Run) -> Q<Joule> {
    (MASS.read(&run.params) * STANDARD_GRAVITY * run.q(Y)).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let (mg, th) = (
        (MASS.read(&run.params) * STANDARD_GRAVITY)
            .to::<Newton>()
            .value(),
        SLOPE.read(&run.params).to::<Radian>().value(),
    );
    let (s, y) = (run.q(S).value(), run.q(Y).value());
    let joule: Q<Joule> = Q::new(1.);
    let newton: Q<Newton> = Q::new(1.);
    let potential = joule * potential_at(|_| [0., -mg], [0., 0.], [s * th.cos(), y], 16);
    let [_, up] = gradient_at(|p: [f64; 2]| mg * p[1], [s * th.cos(), y]);
    let uphill = newton * up;
    let push = mg * th.sin();
    let way = |u: f64| [u * th.cos(), u * th.sin()];
    let along = joule * line_integral_of(|_| [push * th.cos(), push * th.sin()], way, 0., s, 16);
    let ramp = joule * kept_along(|_| -push, 0., s);
    vec![
        Row::new("work done pushing", run.q(W))
            .against(law(run))
            .row(),
        Row::new(
            "energy of height, m·g·y",
            height_energy(MASS.read(&run.params), STANDARD_GRAVITY, run.q(Y)),
        )
        .against(run.q(W))
        .row(),
        Row::new("kept against the pull along the ramp, −∫F dx", ramp)
            .against(law(run))
            .row(),
        Row::new("kept against gravity's pull, −∫F_g·v dt", run.q(STORED))
            .against(law(run))
            .row(),
        // The height up the slope, s·sin θ, worked apart.
        Row::new("height gained", run.q(Y))
            .against((run.q(S) * SLOPE.read(&run.params).sin()).to())
            .row(),
        Row::new("pushed along", run.q(S)).row(),
        // m·g·y as the potential of gravity's pull, −∫F·dr from the foot, by the potential's own
        // law.
        Row::new("U, the potential of the weight's pull", potential)
            .against(run.q(U))
            .row(),
        // U's slope upward, by the gradient's own law: the weight.
        Row::new("U's slope upward, by the gradient", uphill)
            .against(run.q(WT))
            .row(),
        // The push along the slope, ∫F·dr along the ramp, by the line integral's own law.
        Row::new("the push's work along the ramp, ∫F·dr", along)
            .against(run.q(W))
            .row(),
    ]
}

const FOOT: [f32; 2] = [0.2, 0.85];
const SCALE: f32 = 0.3;

fn draw(run: &Run, stage: &mut Stage) {
    let th = run.q(TH).to::<Radian>().value() as f32;
    let top = TOP as f32 * SCALE;
    let run_len = top / th.tan();
    kit::support(stage, [0.05, FOOT[1]], [1.55, FOOT[1]], 1.);
    stage.path(
        &[
            FOOT,
            [FOOT[0] + run_len, FOOT[1] - top],
            [FOOT[0] + run_len, FOOT[1]],
            FOOT,
        ],
        kit::pen::LINE,
        ink::WALL,
        1.,
        0.,
    );
    let s = run.q(S).value() as f32 * SCALE;
    let c = [FOOT[0] + s * th.cos(), FOOT[1] - s * th.sin()];
    let side = 0.03 + 0.0008 * run.q(M).value() as f32;
    stage.disc([c[0], c[1] - side], side, ink::WARM, 1., 0.);
    // The height gained, on a ruler at the ramp's top end.
    let x = FOOT[0] + run_len + 0.05;
    for i in 0..=4 {
        let y = FOOT[1] - i as f32 * 0.5 * SCALE;
        stage.line([x, y], [x + 0.02, y], kit::pen::HAIR, ink::MUTED, 1., 0.);
        stage.tag(
            [x + 0.03, y + 0.01],
            format!("{} m", f64::from(i) * 0.5),
            ink::DIM,
            Anchor::Start,
        );
    }
    stage.line([c[0], c[1]], [x, c[1]], kit::pen::HAIR, ink::GOLD, 0.6, 0.);
    stage.tag(
        [0.06, 0.07],
        format!(
            "work done: {} J; m g y: {} J",
            crate::short(run.q(W).value()),
            crate::short(run.q(U).value())
        ),
        ink::GOLD,
        Anchor::Start,
    );
}

/// The work to the top against the slope: the same for every ramp.
fn plot(run: &Run) -> Plot {
    let u: Q<Joule> = (MASS.read(&run.params) * STANDARD_GRAVITY * Q::<Metre>::new(TOP)).to();
    let most = (MASS.max() * STANDARD_GRAVITY * Q::<Metre>::new(TOP))
        .to::<Joule>()
        .value();
    Graph::<Degree, Joule>::new(
        Axis::new("ramp's slope", 0., 90.),
        Axis::new("work to the top", 0., most),
    )
    .law(|_| u)
    .measured(
        "ramps",
        Trace::Dots,
        logged::<Degree, Joule>(run),
        ink::GOLD,
    )
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let th = run.q(TH).to::<Radian>().value() as f32;
    let s = run.q(S).value() as f32 * SCALE;
    let c = [FOOT[0] + s * th.cos(), FOOT[1] - s * th.sin()];
    algebra::places(
        run,
        &[
            M.at([c[0], c[1] - 0.04]),
            WT.at([c[0], c[1] + 0.06]),
            G.at([c[0] - 0.05, c[1] + 0.06]),
            F.at([c[0] - 0.08, c[1]]),
            TH.at([FOOT[0] + 0.08, FOOT[1] - 0.02]),
            V.at([c[0] + 0.05, c[1] - 0.08]),
            S.at([c[0] + 0.03, c[1] + 0.03]),
            Y.at([c[0] + 0.15, c[1]]),
            FV.at([0.3, 0.15]),
            W.at([0.45, 0.15]),
            U.at([0.6, 0.15]),
            PULL.at([c[0] + 0.08, c[1] + 0.06]),
            STORED.at([0.75, 0.15]),
        ],
    )
}

pub static POTENTIAL_ENERGY_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(potential_energy_form, rows, draw, plot, places)
};

pub const POTENTIAL_ENERGY: crate::Lens = crate::Lens {
    scale: Some(0),
    params: POTENTIAL_ENERGY_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("From the foot"),
    formula: Some("gravitational-potential-energy"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("potential-energy", "4A", |_| {
        Box::new(Algebra::new(
            &POTENTIAL_ENERGY_SPEC,
            POTENTIAL_ENERGY_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn pushed(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&POTENTIAL_ENERGY_SPEC, POTENTIAL_ENERGY_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..(2 * 60) {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_work_up_any_ramp_is_m_g_times_the_height() {
        for (m, th) in [(20., 30.), (50., 80.), (5., 10.)] {
            let r = pushed(&[m, th], None);
            // m g y, worked here.
            let u = m * 9.806_65 * r.run.q(Y).value();
            assert!(
                (r.run.q(W).value() - u).abs() < 1e-6 * u.max(1.),
                "{m} {th}"
            );
        }
    }

    #[test]
    fn without_the_weight_or_the_work_nothing_is_stored() {
        let form = potential_energy_form();
        for key in ["weight", "work"] {
            let k = crate::phys::kinematics::measure::switch_of(&form, key);
            let r = pushed(&[20., 30.], k);
            assert!(r.run.q(W).value().abs() < 1e-12 && r.run.q(Y).value() > 0.1);
        }
    }
}
