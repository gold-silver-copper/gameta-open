//! A ball thrown straight up, made of its formulas: its energy of motion, K = ½·m·v², and of
//! height, U = m·g·y, trade as it rises and falls, and their sum, E = K + U, stays what it was
//! thrown with.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::by_antiderivative;
use crate::math::number::plus_in;
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::energy::{kinetic, of_height};
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::letters::{DOWN, G, M, V, V0, Y};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const THROW: Slider<MetrePerSecond> = Slider::new(0, Range::new("thrown up at", 2., 15., 10.));
const MASS: Slider<Kilogram> = Slider::new(1, Range::new("ball", 0.1, 2., 0.5));

pub const ENERGY_CONSERVATION_PARAMS: &[Param] = &[THROW.param, MASS.param];

const K: Letter<Joule> = Letter::new("K_f");
const K0: Letter<Joule> = Letter::new("K_i");
const U0: Letter<Joule> = Letter::new("U_i");
const U: Letter<Joule> = Letter::new("U_f");
const E: Letter<Joule> = Letter::new("E");
const LEFT: Letter<Joule> = Letter::new("K_i + U_i − U_f");

/// What the last share must be for a total to stay what it was: the shares `before` added,
/// less the other shares `after`.
fn left_over<'b, T: Unit, D: Dimension>(
    b: &'b Build<T>,
    before: &[N<'b, D>],
    after: &[N<'b, D>],
) -> N<'b, D> {
    b.sum(before) - b.sum(after)
}

/// Energy conserved, as a part of another lens's form: what the last share must be for the
/// total to stay what it was, Σ before − Σ the other shares after (any one unit), marked
/// there as this lens.
pub fn energy_kept<'b, T: Unit, D: Dimension>(
    b: &'b Build<T>,
    before: &[N<'b, D>],
    after: &[N<'b, D>],
) -> N<'b, D> {
    b.part(
        "energy-conservation",
        "what the total leaves it",
        0.,
        || left_over(b, before, after),
    )
}

static LAW: crate::law::Law = crate::law::Law::new("energy-conservation");

/// Energy conserved, as a law called: what the last share must be, Σ before − Σ after.
pub fn kept_of(before: &[Q<Joule>], after: &[Q<Joule>]) -> Q<Joule> {
    let sum = |xs: &[Q<Joule>]| xs.iter().fold(Q::<Joule>::new(0.), |s, x| s + *x);
    LAW.gives(sum(before) - sum(after))
}

/// [`energy_kept`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let e = |x: f64| b.constant::<Joule>(x, "E");
    energy_kept(&b, &[e(3.), e(1.)], &[e(2.)]);
    b.finish()
}

/// v = ∫−g dt from v₀, y = ∫v dt; K = ½·m·v², U = m·g·y, E = K + U (addition's own law); and what the energy it
/// was thrown with leaves the motion at the height y.
pub fn energy_conservation_form() -> Form {
    let b = Build::<Second>::new();
    let v0 = b.slider(THROW, V0);
    let m = b.slider(MASS, M);
    let g = b.constant_as(STANDARD_GRAVITY.value(), G);
    let down = b.named(-g, DOWN);
    let v = b.named(b.integral::<MetrePerSecond>(Some(v0)), V);
    let y = b.integral_as(Y);
    b.feed(v, down);
    b.feed(y, v);
    let k = b.named(kinetic(&b, m, v), K);
    let u = b.named(of_height(&b, m, g, y), U);
    // What it is thrown with from the ground: ½·m·v₀² of motion, none of height (by the same
    // law, taken away with K).
    let k0 = b.named(kinetic(&b, m, v0), K0);
    b.join(k0, k);
    let u0 = b.constant_as(0., U0);
    let e = b.named(plus_in(&b, k, u), E);
    b.named(left_over(&b, &[k0, u0], &[u]), LEFT);
    b.root(e);
    b.finish()
}

fn after(run: &mut Run) {
    if run.q(Y).value() < 0. {
        run.restart();
    }
}

/// What it was thrown with, worked apart: ½ m v₀².
fn thrown(run: &Run) -> Q<Joule> {
    let v = &run.params;
    let v0 = THROW.read(v);
    (MASS.read(v) * v0 * v0).to::<Joule>() * 0.5
}

/// The motion and the height at time t, worked apart: v = v₀ − g t, y = v₀ t − ½ g t²; their
/// energies ½ m v² and m g y.
fn at(run: &Run) -> (Q<Joule>, Q<Joule>) {
    let v = &run.params;
    let (v0, m) = (THROW.read(v), MASS.read(v));
    let t = time::<Second>(run);
    let speed = v0 - (STANDARD_GRAVITY * t).to::<MetrePerSecond>();
    let high = (v0 * t).to::<Metre>() - (STANDARD_GRAVITY * t * t).to::<Metre>() * 0.5;
    (
        (m * speed * speed).to::<Joule>() * 0.5,
        (m * STANDARD_GRAVITY * high).to(),
    )
}

/// The weight's work from the ground to the height y, ∫₀ʸ −m·g dy, by the fundamental
/// theorem's own code from the antiderivative −m·g·y (none if it finds none).
fn weights_work(run: &Run) -> Option<Q<Joule>> {
    let pull = -(MASS.read(&run.params) * STANDARD_GRAVITY)
        .to::<Newton>()
        .value();
    by_antiderivative(|_| pull, |s| pull * s, 0., run.q(Y).value()).map(Q::new)
}

fn rows(run: &Run) -> Vec<Observable> {
    let (k, _) = at(run);
    let work = match weights_work(run) {
        // What the work turns into, worked apart: the energy of motion gained, K − ½·m·v₀².
        Some(w) => Row::new("the weight's work, ∫ −m·g dy", w)
            .against(k - thrown(run))
            .checks("fundamental-theorem")
            .row(),
        None => Row::new("the fundamental theorem finds no work", Q::<Joule>::new(0.)).row(),
    };
    vec![
        Row::new("motion and height together", run.q(E))
            .against(thrown(run))
            .row(),
        Row::new("energy of motion", run.q(K)).against(k).row(),
        Row::new("what the throw leaves the motion", run.q(LEFT))
            .against(run.q(K))
            .row(),
        // m g y as the form makes it: the law's own term, shown, not scored.
        Row::new("energy of height", run.q(U)).row(),
        Row::new("height", run.q(Y)).row(),
        work,
    ]
}

const GROUND: f32 = 0.9;
const X: f32 = 0.45;

fn scale(run: &Run) -> f32 {
    let v0 = THROW.read(&run.params).value();
    0.75 / (v0 * v0 / (2. * STANDARD_GRAVITY.value())).max(0.5) as f32
}

fn draw(run: &Run, stage: &mut Stage) {
    let k = scale(run);
    kit::support(stage, [0.1, GROUND], [0.8, GROUND], 1.);
    let y = run.q(Y).value().max(0.) as f32;
    kit::ball(stage, [X, GROUND - y * k - 0.02], 0.02, ink::COOL, 0.3);
    // Three bars to one scale: motion, height, and the two together.
    // The glass holds a sixth more than it was thrown with, which fills it to the line.
    let full = thrown(run) * (0.7 / 0.6);
    let bars = [
        (run.q(K), ink::GOLD, "motion"),
        (run.q(U), ink::COOL, "height"),
        (run.q(E), ink::INK, "together"),
    ];
    crate::phys::energy::columns(stage, (1.0, 0.15, 0.85), full, &bars);
    stage.line(
        [0.98, 0.85 - 0.6],
        [1.5, 0.85 - 0.6],
        kit::pen::HAIR,
        ink::MUTED,
        0.8,
        0.,
    );
    kit::note(stage, "the line: what it was thrown with");
}

/// The two energies against the height: one falls as the other rises.
fn plot(run: &Run) -> Plot {
    let v = &run.params;
    let (m, e0) = (MASS.read(v), thrown(run));
    let top = (e0 / (m * STANDARD_GRAVITY)).to::<Metre>();
    let (ys, ks) = (kept::<Second, Metre>(run, Y), kept::<Second, Joule>(run, K));
    Graph::<Metre, Joule>::new(
        Axis::new("height", 0., top.value().max(0.1)),
        Axis::new("energy", 0., e0.value() * 1.1),
    )
    .law_named("motion, by the height", |y| {
        e0 - (m * STANDARD_GRAVITY * y).to()
    })
    .level("thrown with", e0)
    .measured(
        "motion",
        Trace::Dots,
        ys.into_iter().zip(ks).map(|((_, y), (_, k))| (y, k)),
        ink::GOLD,
    )
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let k = scale(run);
    let y = GROUND - run.q(Y).value().max(0.) as f32 * k;
    algebra::places(
        run,
        &[
            Y.at([X - 0.06, y]),
            V.at([X + 0.06, y - 0.03]),
            DOWN.at([X + 0.06, y + 0.03]),
            G.at([X + 0.1, y + 0.05]),
            V0.at([X, GROUND]),
            M.at([X, y - 0.02]),
            K.at([1.05, 0.5]),
            U.at([1.21, 0.5]),
            E.at([1.37, 0.5]),
        ],
    )
}

pub static ENERGY_CONSERVATION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(energy_conservation_form, rows, draw, plot, places)
};

pub const ENERGY_CONSERVATION: crate::Lens = crate::Lens {
    scale: Some(0),
    params: ENERGY_CONSERVATION_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Throw again"),
    formula: Some("mechanical-energy"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("energy-conservation", "4A", |_| {
        Box::new(Algebra::new(
            &ENERGY_CONSERVATION_SPEC,
            ENERGY_CONSERVATION_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn thrown_up(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&ENERGY_CONSERVATION_SPEC, ENERGY_CONSERVATION_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        m
    }

    #[test]
    fn motion_and_height_together_stay_what_it_was_thrown_with() {
        for (v0, m) in [(10., 0.5), (2., 2.), (15., 0.1)] {
            let mut r = thrown_up(&[v0, m], None);
            // ½ m v₀², worked here.
            let e0 = 0.5 * m * v0 * v0;
            for _ in 0..120 {
                r.step(crate::dt!(1. / 60.));
                assert!(
                    (r.run.q(E).value() - e0).abs() < 1e-9 * e0.max(1.),
                    "{v0} {m}"
                );
            }
        }
    }

    #[test]
    fn without_either_energy_or_their_sum_the_total_wanders() {
        for k in 0..3 {
            let mut r = thrown_up(&[10., 0.5], Some(k));
            for _ in 0..30 {
                r.step(crate::dt!(1. / 60.));
            }
            assert!((r.run.q(E).value() - 25.).abs() > 2., "{k}");
        }
    }
}
