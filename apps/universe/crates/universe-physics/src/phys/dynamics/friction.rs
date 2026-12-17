//! A crate on a floor pushed ever harder, made of its formulas: while it stands, the floor's
//! rubbing holds it with as much as the push, up to μs·N; once the push is more it slides,
//! and the rubbing is μk·N, less.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::algebra::at_most;
use crate::math::number::less_than;
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::dynamics::support;
use crate::phys::kinematics::measure::{paired, time};
use crate::phys::letters::{A, G, M, N, V, X};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const MASS: Slider<Kilogram> = Slider::new(0, Range::new("mass", 5., 40., 20.));
const STATIC: Slider<Pure> = Slider::new(1, Range::new("rubbing at rest (μs)", 0.2, 1., 0.6));
const KINETIC: Slider<Pure> = Slider::new(2, Range::new("rubbing sliding (μk)", 0.05, 0.5, 0.3));

pub const FRICTION_PARAMS: &[Param] = &[MASS.param, STATIC.param, KINETIC.param];

const MUS: Letter<Pure> = Letter::new("μ_s");
const MUK: Letter<Pure> = Letter::new("μ_k");
const FULL: Letter<Newton> = Letter::new("P₁");
const TAU: Letter<Second> = Letter::new("τ");
const P: Letter<Newton> = Letter::new("P");
const HOLD: Letter<Newton> = Letter::new("f_s");
const SLIDE: Letter<Newton> = Letter::new("μ_k·N");
const STANDS: Letter<Pure> = Letter::new("stands");
const F: Letter<Newton> = Letter::new("f");
const TINY: Letter<MetrePerSecond> = Letter::new("ε");

/// The push grows by this much a second (P₁ over τ = 1 s); a run's length.
const GROWS: f64 = 40.;
const RUN: Q<Second> = Q::new(8.);
/// The push's growth, P₁ over τ.
const P1: Q<Newton> = Q::new(GROWS);
const TAU_S: Q<Second> = Q::new(1.);

/// The rubbing a floor gives at the most standing, or sliding: its `mu` times the floor's
/// push `n`.
fn rub<'b, T: Unit>(
    b: &'b Build<T>,
    mu: N<'b, One>,
    n: N<'b, <Newton as Unit>::D>,
) -> N<'b, <Newton as Unit>::D> {
    b.scaled(n, &[mu])
}

/// Friction's own law, as a part of another lens's form: the rubbing μ·N of a floor pushing
/// back with `n` (μ the sliding one, or the standing one for the most it holds), marked there
/// as this lens.
pub fn rubbing<'b, T: Unit>(
    b: &'b Build<T>,
    mu: N<'b, One>,
    n: N<'b, <Newton as Unit>::D>,
) -> N<'b, <Newton as Unit>::D> {
    b.part("friction", "the rubbing, μ·N", 0., || rub(b, mu, n))
}

static LAW: crate::law::Law = crate::law::Law::new("friction");

/// Friction's own law, as a law called: the rubbing μ·N.
pub fn rubbing_of(mu: f64, n: Q<Newton>) -> Q<Newton> {
    LAW.gives(n * mu)
}

/// [`rubbing`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    rubbing(&b, b.number(0.3), b.constant::<Newton>(20., "N"));
    b.finish()
}

/// N = m·g, the floor's push by the normal force's own law; the push P growing; the most the
/// floor holds standing, μs·N, and its rubbing sliding, μk·N; whether P passes them and
/// whether it is still, by order's own law; the rubbing: P up to μs·N while it stands,
/// μk·N while it slides; a = (P − f)/m.
pub fn friction_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let mus = b.slider(STATIC, MUS);
    let muk = b.slider(KINETIC, MUK);
    let g = b.constant_as(STANDARD_GRAVITY.value(), G);
    let n = b.named(support(&b, m, g, b.zero()), N);
    let full = b.constant_as(GROWS, FULL);
    let tau = b.constant_as(1., TAU);
    let p = b.named(b.mul(full, b.t() / tau), P);
    let hold = b.named(rub(&b, mus, n), HOLD);
    let slide = b.named(rub(&b, muk, n), SLIDE);
    let v = b.integral_as(V);
    let x = b.integral_as(X);
    let tiny = b.constant_as(1e-6, TINY);
    // Standing while its speed is at most a hair, by the inequalities' own law.
    let stands = b.named(at_most(&b, v, tiny), STANDS);
    // min(P, μs N): P, less what it is over.
    let over = less_than(&b, hold, p);
    let held = p - b.scaled(p - hold, &[over]);
    let past = less_than(&b, slide, p);
    let rubbed = p - b.scaled(p - slide, &[past]);
    b.join(past, over);
    let one = b.number(1.);
    let moving = one - stands;
    let f = b.named(b.scaled(held, &[stands]) + b.scaled(rubbed, &[moving]), F);
    let a = b.named((p - f) / m, A);
    b.feed(v, a);
    b.feed(x, v);
    b.root(x);
    b.finish()
}

/// The push when it started to slide, from the speeds and pushes kept.
fn broke_free(run: &Run) -> Option<Q<Newton>> {
    let pushes = paired(run, V, P);
    pushes
        .into_iter()
        .find(|(v, _)| v.value() > 1e-6)
        .map(|(_, p)| p)
}

fn after(run: &mut Run) {
    if time(run) > RUN || run.q(X).value() > 6. {
        run.restart();
    }
}

/// The push and the slide worked apart from the cards: the push grows by P₁ a second; the crate
/// stands while it is under μs·N (the floor's rubbing as much as the push), then slides against
/// μk·N, its speed (P₁/2m)(t² − t₀²) − μk·g·(t − t₀) from the time t₀ it broke free.
fn law(run: &Run, t: Q<Second>) -> (Q<Newton>, Q<MetrePerSecond>) {
    let v = &run.params;
    let (m, mus, muk) = (MASS.read(v), STATIC.read(v), KINETIC.read(v));
    let weight: Q<Newton> = (m * STANDARD_GRAVITY).to();
    let free = TAU_S * (weight * mus.value() / P1).to::<Pure>().value();
    if t < free {
        (P1 * (t / TAU_S).to::<Pure>().value(), Q::new(0.))
    } else {
        let pushed: Q<MetrePerSecond> = (P1 / TAU_S / (m * 2.) * (t * t - free * free)).to();
        let rubbed: Q<MetrePerSecond> = (STANDARD_GRAVITY * (t - free)).to();
        (weight * muk.value(), pushed - rubbed * muk.value())
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let v = &run.params;
    // μs N, worked from the sliders apart from the cards.
    let n: Q<Newton> = (MASS.read(v) * STANDARD_GRAVITY).to();
    let hold = n * STATIC.read(v).value();
    let (rub, speed) = law(run, time(run));
    let mut out = vec![
        Row::new("push", run.q(P)).row(),
        Row::new("the floor's rubbing", run.q(F)).against(rub).row(),
        Row::new("speed", run.q(V)).against(speed).row(),
    ];
    if let Some(p) = broke_free(run) {
        out.insert(
            1,
            Row::new("push when it started to slide", p)
                .against(hold)
                .row(),
        );
    }
    out
}

const FLOOR: f32 = 0.7;
const LEFT: f32 = 0.45;
const SCALE: f32 = 0.15;

fn draw(run: &Run, stage: &mut Stage) {
    kit::support(stage, [0.03, FLOOR], [1.57, FLOOR], 1.);
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    let side = 0.05 + 0.003 * run.q(M).value() as f32;
    kit::block(
        stage,
        [x - side, FLOOR - 2. * side],
        [x + side, FLOOR],
        ink::WARM,
        0.,
    );
    let per = 0.0015;
    let (p, f) = (run.q(P).value() as f32, run.q(F).value() as f32);
    let y = FLOOR - side;
    kit::push(stage, [x - side - p * per, y], [p * per, 0.], ink::VIOLET);
    kit::push(stage, [x, FLOOR - 0.01], [-f * per, 0.], ink::HOT);
    let still = run.q(STANDS).value() > 0.5;
    stage.tag(
        [x, FLOOR - 2. * side - 0.04],
        if still { "standing" } else { "sliding" },
        ink::MUTED,
        Anchor::Middle,
    );
    kit::note(stage, "violet: the push; red: the floor's rubbing");
}

/// The rubbing against the push: as much as the push up to μs N, then μk N.
fn plot(run: &Run) -> Plot {
    let v = &run.params;
    let n: Q<Newton> = (MASS.read(v) * STANDARD_GRAVITY).to();
    let hold = n * STATIC.read(v).value();
    let top = (MASS.max() * STANDARD_GRAVITY).to::<Newton>().value();
    let pts = paired(run, P, F);
    Graph::<Newton, Newton>::new(Axis::new("push", 0., top), Axis::new("rubbing", 0., top))
        .law_named("at rest, up to μs N", |p| p.min(hold))
        .level("sliding, μk N", n * KINETIC.read(v).value())
        .measured("the crate", Trace::Line, pts, ink::HOT)
        .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    let side = 0.05 + 0.003 * run.q(M).value() as f32;
    algebra::places(
        run,
        &[
            P.at([x - side - 0.1, FLOOR - side]),
            FULL.at([x - side - 0.2, FLOOR - side - 0.04]),
            TAU.at([x - side - 0.25, FLOOR - side - 0.08]),
            F.at([x - 0.05, FLOOR + 0.02]),
            HOLD.at([x - 0.12, FLOOR + 0.05]),
            SLIDE.at([x + 0.05, FLOOR + 0.05]),
            STANDS.at([x, FLOOR - 2. * side - 0.04]),
            N.at([x + side + 0.03, FLOOR - 0.03]),
            M.at([x, FLOOR - side]),
            G.at([x + side + 0.03, FLOOR - 0.08]),
            MUS.at([x - 0.15, FLOOR + 0.08]),
            MUK.at([x + 0.15, FLOOR + 0.08]),
            A.at([x + side + 0.05, FLOOR - side]),
            V.at([x + side + 0.1, FLOOR - side]),
            X.at([x, FLOOR + 0.04]),
            TINY.at([x + side + 0.1, FLOOR - side - 0.05]),
        ],
    )
}

pub static FRICTION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(friction_form, rows, draw, plot, places)
};

pub const FRICTION: crate::Lens = crate::Lens {
    scale: Some(0),
    params: FRICTION_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("From the start"),
    formula: Some("static-friction"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("friction", "4A", |_| {
        Box::new(Algebra::new(&FRICTION_SPEC, FRICTION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn pushed(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&FRICTION_SPEC, FRICTION_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn it_breaks_free_at_mu_s_n_and_slides_against_mu_k_n() {
        let g = 9.806_65;
        for (m, s, k) in [(20., 0.6, 0.3), (5., 1., 0.05), (40., 0.2, 0.15)] {
            // μs m g and μk m g, worked here; pushed until 0.4 s past breaking free.
            let free = s * m * g / GROWS;
            let r = pushed(&[m, s, k], None, ((free + 0.4) * 60.) as usize);
            let p = broke_free(&r.run).map_or(0., Q::value);
            assert!((p - s * m * g).abs() < GROWS * 0.02, "{m} {s}: {p}");
            assert!((r.run.q(F).value() - k * m * g).abs() < 1e-9);
        }
    }

    #[test]
    fn without_the_floors_push_it_slides_at_once() {
        let r = pushed(&[20., 0.6, 0.3], Some(0), 60);
        assert!(broke_free(&r.run).map_or(1e9, Q::value) < 1.);
    }
}
