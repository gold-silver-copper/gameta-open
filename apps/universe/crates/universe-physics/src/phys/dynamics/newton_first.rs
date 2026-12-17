//! A puck sliding on an air table between two fans, made of its formulas: the fans push
//! against each other, F = F₁ − F₂; with the pushes equal nothing is left over and the puck
//! keeps the velocity it was given, its place carried on by it, x = ∫v dt.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::added;
use crate::phys::dynamics::net_force;
use crate::phys::kinematics::average_velocity;
use crate::phys::kinematics::measure::{change_over, kept, marks, time};
use crate::phys::letters::{A, F, F1, F2, M, V, V0, X};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const SPEED: Slider<MetrePerSecond> = Slider::new(0, Range::new("speed given", 0.1, 1.5, 0.6));
const BACK: Slider<Newton> = Slider::new(1, Range::new("fan pushing back", 0., 1., 0.5));
const ON: Slider<Newton> = Slider::new(2, Range::new("fan pushing on", 0., 1., 0.5));

pub const NEWTON_FIRST_PARAMS: &[Param] = &[SPEED.param, BACK.param, ON.param];

const FB: Letter<Newton> = Letter::new("−F₂");

/// The puck's mass; the table's length.
const MASS: Q<Kilogram> = Q::new(0.2);
const TABLE: f64 = 3.;

/// The place a body moving at `v` comes to: carried on by its velocity, x = ∫v dt from `x0`
/// (from 0 without one).
fn carried<'b>(
    b: &'b Build<Second>,
    x0: Option<N<'b, <Metre as Unit>::D>>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
) -> N<'b, <Metre as Unit>::D> {
    let x = b.integral::<Metre>(x0);
    b.feed(x, v);
    x
}

/// Newton's first law, as a part of another lens's form: the place a body moving at `v` comes
/// to, carried on by its velocity from `x0`, x = ∫v dt, marked there as this lens.
pub fn carried_on<'b>(
    b: &'b Build<Second>,
    x0: Option<N<'b, <Metre as Unit>::D>>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
) -> N<'b, <Metre as Unit>::D> {
    b.part(
        "newton-first",
        "the place carried on by the velocity",
        0.,
        || carried(b, x0, v),
    )
}

/// [`carried_on`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    carried_on(&b, None, b.constant::<MetrePerSecond>(0.5, "v"));
    b.finish()
}

/// The near fan's push, a force along the table (force's own law), and the far fan's, F₂,
/// back: F = F₁ − F₂; a = F/m; the velocity it was given and the velocity the force adds,
/// ∫a dt, added head to tail (the vector sum's own law); x = ∫v dt.
pub fn newton_first_form() -> Form {
    let b = Build::<Second>::new();
    let v0 = b.slider(SPEED, V0);
    let f2 = b.slider(BACK, F2);
    let f1 = b.slider(ON, F1);
    let back = b.named(-f2, FB);
    b.term(back, "the push back");
    let [on] = net_force(&b, Vector::new(&b, [f1]), &[]).xs;
    let f = b.named(b.sum(&[on, back]), F);
    let m = b.constant_as(MASS.value(), M);
    let a = b.named(f / m, A);
    let gained = b.integral::<MetrePerSecond>(None);
    b.feed(gained, a);
    let [v] = added(&b, Vector::new(&b, [v0]), &[Vector::new(&b, [gained])]).xs;
    let v = b.named(v, V);
    let x = b.named(carried(&b, None, v), X);
    b.root(x);
    b.finish()
}

/// How far it went in the last second: none before a whole second.
fn last_second(run: &Run) -> Option<Q<Metre>> {
    change_over(&kept(run, X), SECOND)
}

/// The time it is watched over, and the longest run.
const SECOND: Q<Second> = Q::new(1.);
const LONGEST: Q<Second> = Q::new(12.);

fn after(run: &mut Run) {
    let x = run.q(X).value();
    if !(-0.5..=TABLE).contains(&x) || time(run) > LONGEST {
        run.restart();
    }
}

/// The fans' pushes added, worked from the sliders apart from the cards: F₁ − F₂.
fn left_over(run: &Run) -> Q<Newton> {
    ON.read(&run.params) - BACK.read(&run.params)
}

/// The place at time t, worked apart: v₀ t + ½ (F/m) t²; with nothing left over, v₀ t.
fn place(run: &Run, t: Q<Second>) -> Q<Metre> {
    let a: Q<MetrePerSecondSquared> = (left_over(run) / MASS).to();
    (SPEED.read(&run.params) * t).to::<Metre>() + (a * t * t).to::<Metre>() * 0.5
}

fn rows(run: &Run) -> Vec<Observable> {
    // With nothing left over, the speed it was given, kept: the first law.
    let t = time::<Second>(run);
    let a: Q<MetrePerSecondSquared> = (left_over(run) / MASS).to();
    let mut out = vec![
        Row::new("speed", run.q(V))
            .against(SPEED.read(&run.params) + (a * t).to())
            .row(),
        Row::new("force left over", run.q(F))
            .against(left_over(run))
            .row(),
    ];
    if let Some(d) = last_second(run) {
        out.insert(
            1,
            Row::new("gone in the last second", d)
                .against(place(run, t) - place(run, t - SECOND))
                .row(),
        );
    }
    // The mean speed since the start, by velocity's own law.
    if t.value() > 0. {
        out.push(
            Row::new("speed, place over time", average_velocity(run.q(X), t))
                .against((place(run, t) / t).to())
                .row(),
        );
    }
    out
}

const LEFT: f32 = 0.2;
const SCALE: f32 = 0.4;
const TOP: f32 = 0.5;

fn draw(run: &Run, stage: &mut Stage) {
    // The air table, a dot of air every few centimetres, a fan at each end.
    kit::block(
        stage,
        [LEFT - 0.05, TOP + 0.04],
        [LEFT + 3.2 * SCALE, TOP + 0.07],
        ink::WALL,
        0.,
    );
    for i in 0..40 {
        let x = LEFT + i as f32 * 0.032;
        stage.disc([x, TOP + 0.055], 0.002, ink::DIM, 0.8, 0.);
    }
    crate::phys::metre_ticks(stage, 0..=3, |m| LEFT + m as f32 * SCALE, TOP + 0.07);
    // The puck where the model has it, and its place every second.
    for p in marks(run.history_of(X), 1.) {
        let x = LEFT + p[1] as f32 * SCALE;
        stage.line(
            [x, TOP + 0.04],
            [x, TOP + 0.02],
            kit::pen::FINE,
            ink::GOLD,
            0.9,
            0.,
        );
    }
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    stage.disc([x, TOP + 0.015], 0.025, kit::shade(ink::INK, 0.4), 1., 0.);
    // The fans' pushes on it, each as long as its push, and what is left over.
    let per = 0.15;
    let (f1, f2, f) = (
        run.q(F1).value() as f32,
        run.q(FB).value() as f32,
        run.q(F).value() as f32,
    );
    let c = [x, TOP - 0.06];
    kit::push(stage, c, [f1 * per, 0.], ink::VIOLET);
    kit::push(stage, c, [f2 * per, 0.], ink::VIOLET);
    kit::push(stage, [x, TOP - 0.11], [f * per, 0.], ink::GOLD);
    kit::note(
        stage,
        "violet: the two fans' pushes; gold: what is left over; marks every second",
    );
}

/// The place against the time: a straight line while nothing is left over.
fn plot(run: &Run) -> Plot {
    Graph::<Second, Metre>::new(Axis::new("time", 0., 12.), Axis::new("place", 0., TABLE))
        .law(|t| place(run, t))
        .measured("the puck", Trace::Line, kept(run, X), ink::COOL)
        .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    algebra::places(
        run,
        &[
            F1.at([x + 0.08, TOP - 0.06]),
            F2.at([x - 0.08, TOP - 0.08]),
            FB.at([x - 0.08, TOP - 0.06]),
            F.at([x, TOP - 0.11]),
            M.at([x, TOP + 0.015]),
            A.at([x + 0.04, TOP - 0.11]),
            V.at([x + 0.04, TOP]),
            V0.at([LEFT, TOP]),
            X.at([x, TOP + 0.05]),
        ],
    )
}

pub static NEWTON_FIRST_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(newton_first_form, rows, draw, plot, places)
};

pub const NEWTON_FIRST: crate::Lens = crate::Lens {
    scale: Some(0),
    params: NEWTON_FIRST_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Push it off again"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("newton-first", "4A", |_| {
        Box::new(Algebra::new(&NEWTON_FIRST_SPEC, NEWTON_FIRST_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn slid(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&NEWTON_FIRST_SPEC, NEWTON_FIRST_PARAMS);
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
    fn with_nothing_left_over_it_keeps_its_velocity() {
        let m = slid(&[0.6, 0.5, 0.5], None);
        assert!((m.run.q(V).value() - 0.6).abs() < 1e-12);
        assert!((m.run.q(X).value() - 0.6 * m.run.t()).abs() < 1e-9);
        assert!((last_second(&m.run).map_or(0., Q::value) - 0.6).abs() < 1e-9);
        // Something left over: it speeds up at F/m, worked here.
        let m = slid(&[0.6, 0.3, 0.5], None);
        assert!((m.run.q(V).value() - (0.6 + 0.2 / MASS.value() * m.run.t())).abs() < 1e-9);
    }

    #[test]
    fn without_the_push_back_or_the_force_it_breaks() {
        let m = slid(&[0.6, 0.5, 0.5], Some(0));
        assert!((m.run.q(V).value() - 0.6).abs() > 0.5);
        let k = crate::phys::kinematics::measure::switch_of(&newton_first_form(), "force");
        let m = slid(&[0.6, 0.5, 0.5], k);
        assert!(k.is_some() && m.run.q(V).value() < 0.5);
    }
}
