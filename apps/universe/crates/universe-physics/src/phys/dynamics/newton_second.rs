//! A trolley pulled along a track by a spring scale, made of its formulas: the pull and the
//! rubbing added are the force left over, F = P − f; the trolley's speed changes by F/m
//! every second, a = F/m; what it has it keeps, v = ∫a dt; x = ∫v dt.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::differential::euler_step;
use crate::math::linear::added;
use crate::phys::dynamics::carried_on;
use crate::phys::kinematics::measure::{change_over, kept, marks, time};
use crate::phys::kinematics::speeding;
use crate::phys::letters::{A, F, M, V, X};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const PULL: Slider<Newton> = Slider::new(0, Range::new("pull", 2., 10., 6.));
const MASS: Slider<Kilogram> = Slider::new(1, Range::new("mass", 1., 4., 2.));
const RUB: Slider<Newton> = Slider::new(2, Range::new("rubbing", 0., 1.5, 1.));

pub const NEWTON_SECOND_PARAMS: &[Param] = &[PULL.param, MASS.param, RUB.param];

const P: Letter<Newton> = Letter::new("P");
const FR: Letter<Newton> = Letter::new("f");

/// The track's length.
const TRACK: f64 = 8.;

/// a = F/m: the change of speed a second the force left over makes.
fn per_mass<'b>(
    f: N<'b, <Newton as Unit>::D>,
    m: N<'b, <Kilogram as Unit>::D>,
) -> N<'b, <MetrePerSecondSquared as Unit>::D> {
    f / m
}

/// Newton's second law, as a part of another lens's form: the acceleration a = F/m the force
/// left over `f` gives the mass `m`, marked there as this lens.
pub fn accel<'b>(
    b: &'b Build<Second>,
    f: N<'b, <Newton as Unit>::D>,
    m: N<'b, <Kilogram as Unit>::D>,
) -> N<'b, <MetrePerSecondSquared as Unit>::D> {
    b.part("newton-second", "the force over the mass", 0., || {
        per_mass(f, m)
    })
}

static LAW: crate::law::Law = crate::law::Law::new("newton-second");

/// Newton's second law, as a law called: the acceleration a = F/m a force `f` gives a mass `m`.
pub fn accel_of(f: Q<Newton>, m: Q<Kilogram>) -> Q<MetrePerSecondSquared> {
    LAW.gives((f / m).to())
}

/// [`accel`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    accel(
        &b,
        b.constant::<Newton>(2., "F"),
        b.constant::<Kilogram>(1., "m"),
    );
    b.finish()
}

/// F = P − f, a = F/m, v = ∫a dt, x = ∫v dt.
pub fn newton_second_form() -> Form {
    let b = Build::<Second>::new();
    let p = b.slider(PULL, P);
    let m = b.slider(MASS, M);
    let fr = b.slider(RUB, FR);
    let back = -fr;
    let [f] = added(&b, Vector::new(&b, [p]), &[Vector::new(&b, [back])]).xs;
    let f = b.named(f, F);
    let a = b.named(per_mass(f, m), A);
    let (_, v) = speeding(&b, None, a);
    let v = b.named(v, V);
    let x = b.named(carried_on(&b, None, v), X);
    b.root(x);
    b.finish()
}

/// The speed gained over the last second, from the speeds kept.
fn gained(run: &Run) -> Option<Q<MetrePerSecondSquared>> {
    let dv = change_over(&kept::<Second, MetrePerSecond>(run, V), SECOND)?;
    Some((dv / SECOND).to())
}

/// The time the gain is taken over, and the longest run.
const SECOND: Q<Second> = Q::new(1.);
const LONGEST: Q<Second> = Q::new(10.);

fn after(run: &mut Run) {
    if run.q(X).value() > TRACK || time(run) > LONGEST {
        run.restart();
    }
}

/// The second law, worked from the sliders apart from the cards: (P − f)/m.
fn law(run: &Run) -> Q<MetrePerSecondSquared> {
    let v = &run.params;
    ((PULL.read(v) - RUB.read(v)) / MASS.read(v)).to()
}

/// The step Euler's law is asked to take: a frame's.
const FRAME: f64 = 1. / 60.;
const STEP: Q<Second> = Q::new(FRAME);

fn rows(run: &Run) -> Vec<Observable> {
    let t = time::<Second>(run);
    let v = &run.params;
    let h = STEP;
    // A step on along its slope, Euler's own law, against the speed the law gives then.
    let next: Q<MetrePerSecond> =
        Q::<MetrePerSecond>::new(1.) * euler_step(run.q(V).value(), run.q(A).value(), h.value());
    let mut out = vec![
        Row::new("speed", run.q(V))
            .against((law(run) * t).to())
            .row(),
        Row::new("force left over", run.q(F))
            .against(PULL.read(v) - RUB.read(v))
            .row(),
        Row::new("along the track", run.q(X))
            .against((law(run) * t * t).to::<Metre>() * 0.5)
            .row(),
        Row::new("speed a step on, by Euler's step", next)
            .against((law(run) * (t + h)).to())
            .row(),
    ];
    if let Some(g) = gained(run) {
        out.insert(
            1,
            Row::new("speed gained a second", g).against(law(run)).row(),
        );
    }
    out
}

const LEFT: f32 = 0.1;
const SCALE: f32 = 0.17;
const RAIL: f32 = 0.6;

fn draw(run: &Run, stage: &mut Stage) {
    kit::block(stage, [0.06, RAIL], [1.54, RAIL + 0.03], ink::WALL, 0.);
    crate::phys::metre_ticks(stage, 0..=8, |m| LEFT + m as f32 * SCALE, RAIL + 0.03);
    for p in marks(run.history_of(X), 1.) {
        let x = LEFT + p[1] as f32 * SCALE;
        stage.line(
            [x, RAIL - 0.005],
            [x, RAIL + 0.03],
            kit::pen::FINE,
            ink::GOLD,
            0.8,
            0.,
        );
    }
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    // The trolley, as tall as its mass.
    let h = 0.03 + 0.02 * run.q(M).value() as f32;
    kit::block(
        stage,
        [x - 0.07, RAIL - h - 0.01],
        [x, RAIL - 0.01],
        ink::COOL,
        0.,
    );
    kit::ball(stage, [x - 0.055, RAIL - 0.005], 0.008, ink::INK, 0.);
    kit::ball(stage, [x - 0.015, RAIL - 0.005], 0.008, ink::INK, 0.);
    // The pull ahead, the rubbing behind, and what is left over, to one scale.
    let per = 0.025;
    let mid = RAIL - h / 2. - 0.01;
    let (p, f, net) = (
        run.q(P).value() as f32,
        run.q(FR).value() as f32,
        run.q(F).value() as f32,
    );
    kit::push(stage, [x, mid], [p * per, 0.], ink::VIOLET);
    kit::push(stage, [x - 0.07, mid], [-f * per, 0.], ink::HOT);
    kit::push(
        stage,
        [x - 0.035, RAIL - h - 0.05],
        [net * per, 0.],
        ink::GOLD,
    );
    kit::note(
        stage,
        "violet: the pull; red: the rubbing; gold: the force left over; marks every second",
    );
}

/// The speed against the time: a line as steep as F/m.
fn plot(run: &Run) -> Plot {
    let a = law(run);
    Graph::<Second, MetrePerSecond>::new(
        Axis::new("time", 0., 10.),
        Axis::new("speed", 0., (2. * TRACK * a.value()).sqrt().max(1.) * 1.1),
    )
    .law(|t| (a * t).to())
    .measured("the trolley", Trace::Line, kept(run, V), ink::COOL)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    let h = 0.03 + 0.02 * run.q(M).value() as f32;
    algebra::places(
        run,
        &[
            P.at([x + 0.12, RAIL - h / 2.]),
            FR.at([x - 0.12, RAIL - h / 2.]),
            F.at([x, RAIL - h - 0.05]),
            M.at([x - 0.035, RAIL - h / 2.]),
            A.at([x - 0.035, RAIL - h - 0.09]),
            V.at([x + 0.02, RAIL - h - 0.09]),
            X.at([x, RAIL + 0.02]),
        ],
    )
}

pub static NEWTON_SECOND_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(newton_second_form, rows, draw, plot, places)
};

pub const NEWTON_SECOND: crate::Lens = crate::Lens {
    scale: Some(0),
    params: NEWTON_SECOND_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("From the start"),
    formula: Some("newtons-second-law"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("newton-second", "4A", |_| {
        Box::new(Algebra::new(&NEWTON_SECOND_SPEC, NEWTON_SECOND_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn pulled(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&NEWTON_SECOND_SPEC, NEWTON_SECOND_PARAMS);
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
    fn the_speed_grows_by_the_force_left_over_over_the_mass() {
        for (p, m, f) in [(6., 2., 1.), (10., 4., 0.), (2., 4., 1.5)] {
            let r = pulled(&[p, m, f], None);
            // a = (P − f)/m, worked here.
            let a = (p - f) / m;
            assert!((gained(&r.run).map_or(0., Q::value) - a).abs() < 1e-9);
            assert!((r.run.q(V).value() - a * r.run.t()).abs() < 1e-9);
        }
    }

    #[test]
    fn without_any_of_its_parts_the_trolley_does_not_speed_up() {
        for k in 0..2 {
            let r = pulled(&[6., 2., 1.], Some(k));
            assert!(r.run.q(V).value().abs() < 1e-12, "{k}");
        }
    }
}
