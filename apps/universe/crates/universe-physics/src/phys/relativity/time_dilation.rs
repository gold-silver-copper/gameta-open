//! A ship flies from the Earth to the Moon with a light clock aboard: a flash going across the
//! ship between two mirrors. Seen from the Earth the flash goes along a slant at c while the
//! ship moves on at v, so across the ship it goes only √(c² − v²) (Pythagoras), and the ship's
//! clock runs slow by that share: τ = ∫ √(c² − v²)/c dt = t/γ.

use super::kernel::{elapsed, metres, seconds, share};
use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::square_root;
use crate::math::trigonometry::leg_squared;
use crate::phys::constants::LIGHT;
use crate::phys::relativity::{law, light_speed};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The ship's speed, a share of light's.
const SPEED: Slider<Pure> = Slider::new(
    0,
    Range::new("ship's speed, share of light's", 0.1, 0.99, 0.8),
);

pub const TIME_DILATION_PARAMS: &[Param] = &[SPEED.param];

/// The Earth to the Moon, m.
const MOON: Q<Metre> = crate::phys::relativity::MOON;

const C: Letter<MetrePerSecond> = Letter::new("c");
const BETA: Letter<Pure> = Letter::new("β");
const V: Letter<MetrePerSecond> = Letter::new("v");
const ACROSS: Letter<MetrePerSecond> = Letter::new("c⊥");
const RATE: Letter<Pure> = Letter::new("dτ/dt");
const GAMMA: Letter<Pure> = Letter::new("γ");
const TAU: Letter<Second> = Letter::new("τ");
const S: Letter<Metre> = Letter::new("s");

/// Light's slant at `c` while the ship moves on at `v`: across the ship it goes only
/// c⊥ = √(c² − v²), Pythagoras's other side, and the ship's clock runs at c⊥/c of the Earth's.
fn slowed<'b, T: Unit>(
    b: &'b Build<T>,
    c: N<'b, Velocity>,
    v: N<'b, Velocity>,
) -> (N<'b, Velocity>, N<'b, One>) {
    let across = square_root(b, leg_squared(b, c, v));
    (across, across / c)
}

/// Light's speed, the light postulate's: the flash's along its slant, as the Earth times it.
fn light<T: Unit>(b: &Build<T>) -> N<'_, Velocity> {
    b.constant::<MetrePerSecond>(light_speed().value(), "c")
}

/// Time dilation's own law, as a part of another lens's form: the rate dτ/dt = √(1 − v²/c²)
/// at which a clock moving at `v` runs, marked there as this lens (taken away, it is 1).
pub fn clock_rate<'b, T: Unit>(b: &'b Build<T>, v: N<'b, Velocity>) -> N<'b, One> {
    b.entry("time-dilation", || {
        let (_, rate) = slowed(b, light(b), v);
        b.mark(rate, "a moving clock's rate", 1., Some("time-dilation"));
        rate
    })
}

/// [`clock_rate`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    clock_rate(&b, b.constant::<MetrePerSecond>(1e8, "v"));
    b.finish()
}

/// v = β·c, c⊥ = √(c² − v²), dτ/dt = c⊥/c, γ = 1/(dτ/dt); τ = ∫(dτ/dt) dt (the ship's
/// clock), s = ∫v dt (the ship's way).
pub fn time_dilation_form() -> Form {
    let b = Build::<Second>::new();
    let c = b.named(light(&b), C);
    let beta = b.slider(SPEED, BETA);
    let v = b.named(b.mul(beta, c), V);
    let (across, rate) = slowed(&b, c, v);
    b.named(across, ACROSS);
    b.named(rate, RATE);
    // The ship's clock runs at 1/γ of the Earth's.
    b.named(b.number(1.) / rate, GAMMA);
    let tau = b.integral_as(TAU);
    let s = b.integral_as(S);
    b.feed(tau, rate);
    b.feed(s, v);
    b.root(tau);
    b.finish()
}

fn rows(run: &Run) -> Vec<Observable> {
    let t = elapsed(run);
    let v = run.q(V);
    // γ is the card's own: a row of its own, scored against nothing.
    let mut out = vec![
        Row::new("ship's clock", run.q(TAU))
            .against(law::dilated(t, v))
            .row(),
        Row::new("Earth's clock", t).row(),
        Row::new("γ", run.q(GAMMA)).row(),
    ];
    // The trip at the speed set now, once it has reached the Moon.
    let now = run.q(BETA).value();
    if let Some([at_moon, beta]) = run.log.iter().find(|q| (q[1] - now).abs() <= 1e-3).copied() {
        let v = (LIGHT * beta).to::<MetrePerSecond>();
        out.push(
            Row::new("ship's clock at the Moon", seconds(at_moon))
                .against(law::dilated((MOON / v).to::<Second>(), v))
                .row(),
        );
    }
    out
}

/// At the Moon: the ship's clock there, and the trip again.
fn after(run: &mut Run) {
    if run.q(S) >= MOON {
        // Back to the instant it reached the Moon, along its speeds.
        let over = ((run.q(S) - MOON) / run.q(V)).to::<Second>().value();
        let tau = run.q(TAU).value() - over * run.q(RATE).value();
        let beta = run.q(BETA).value();
        run.log.retain(|q| (q[1] - beta).abs() > 1e-3);
        run.log.push([tau, beta]);
        run.again();
    }
}

fn at(x: Q<Metre>) -> f32 {
    0.16 + 1.2 * (x.value() / MOON.value()) as f32
}

const SHIP_Y: f32 = 0.6;

/// A dial at `c` whose hand turns once a second of `t`, the seconds written under it.
fn dial(stage: &mut Stage, c: [f32; 2], t: Q<Second>, color: crate::Rgb, name: &str) {
    stage.ring(c, 0.07, kit::pen::LINE, color, 0.9, 0.);
    for k in 0..12 {
        let a = std::f32::consts::TAU * k as f32 / 12.;
        stage.line(
            [c[0] + 0.06 * a.sin(), c[1] - 0.06 * a.cos()],
            [c[0] + 0.07 * a.sin(), c[1] - 0.07 * a.cos()],
            kit::pen::HAIR,
            color,
            0.8,
            0.,
        );
    }
    let a = std::f32::consts::TAU * t.value().fract() as f32;
    stage.line(
        c,
        [c[0] + 0.06 * a.sin(), c[1] - 0.06 * a.cos()],
        kit::pen::LINE,
        color,
        1.,
        0.3,
    );
    stage.tag(
        [c[0], c[1] + 0.11],
        format!("{name} {} s", crate::short(t.value())),
        color,
        Anchor::Middle,
    );
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ship = at(run.q(S));
    algebra::places(
        run,
        &[
            TAU.at([0.62, 0.26]),
            RATE.at([0.62, 0.14]),
            GAMMA.at([0.74, 0.14]),
            ACROSS.at([ship, SHIP_Y - 0.08]),
            V.at([ship + 0.05, SHIP_Y]),
            BETA.at([ship + 0.05, SHIP_Y + 0.04]),
            S.at([ship, SHIP_Y + 0.08]),
            C.at([ship - 0.05, SHIP_Y - 0.08]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The way from the Earth to the Moon with the ship where the form has it; aboard, the
    // light clock: its flash between the mirrors at the height the ship's clock gives it (a
    // crossing a tenth of a second of τ), its slant path as the Earth sees it trailing behind.
    let ship = at(run.q(S));
    kit::ball(stage, [at(Q::new(0.)), SHIP_Y], 0.045, ink::COOL, 0.5);
    kit::ball(stage, [at(MOON), SHIP_Y], 0.016, ink::MUTED, 0.3);
    stage.line(
        [at(Q::new(0.)), SHIP_Y],
        [at(MOON), SHIP_Y],
        kit::pen::HAIR,
        ink::DIM,
        0.6,
        0.,
    );
    let (top, bottom) = (SHIP_Y - 0.06, SHIP_Y + 0.06);
    for y in [top, bottom] {
        stage.line(
            [ship - 0.025, y],
            [ship + 0.025, y],
            kit::pen::LINE,
            ink::INK,
            0.9,
            0.,
        );
    }
    // The flash's height at the ship's time τ: across and back each tenth of a second.
    let height = |tau: f64| {
        let f = (tau / 0.1).rem_euclid(2.);
        (if f < 1. { f } else { 2. - f }) as f32
    };
    let tau = run.q(TAU).value();
    let trail: Vec<[f32; 2]> = run
        .paired_history(S, TAU)
        .iter()
        .rev()
        .take(600)
        .map(|[x, t]| [at(metres(*x)), bottom - (bottom - top) * height(*t)])
        .collect();
    stage.path(&trail, kit::pen::FINE, ink::GOLD, 0.6, 0.2);
    kit::ball(
        stage,
        [ship, bottom - (bottom - top) * height(tau)],
        0.008,
        ink::GOLD,
        1.2,
    );
    dial(stage, [0.3, 0.26], elapsed(run), ink::COOL, "Earth");
    dial(stage, [0.5, 0.26], run.q(TAU), ink::GOLD, "ship");
    stage.tag(
        [0.06, 0.93],
        "gold: the flash in the ship's light clock, its path as the Earth sees it",
        ink::MUTED,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    // The ship's clock at the Moon against the ship's speed: the law t/γ with t = D/v.
    Graph::<Pure, Second>::new(
        Axis::new("ship's speed, share of light's", 0.1, 1.),
        Axis::new("ship's clock at the Moon", 0., 6.),
    )
    .law(|b| {
        let v = (LIGHT * b.value()).to::<MetrePerSecond>();
        law::dilated((MOON / v).to::<Second>(), v)
    })
    .measured(
        "measured",
        Trace::Dots,
        run.log.iter().map(|[tau, b]| (share(*b), seconds(*tau))),
        ink::COOL,
    )
    .done()
}

pub static TIME_DILATION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    // A second of the form's time a second of the viewer's, slowed for fast ships so the trip
    // takes at least three seconds.
    pace: |_| 0.4,
    after: Some(after),
    ..Spec::new(time_dilation_form, rows, draw, plot, places)
};

pub const TIME_DILATION: crate::Lens = crate::Lens {
    scale: Some(8),
    formula: Some("time-dilation"),
    params: TIME_DILATION_PARAMS,
    offer: Some(offered),
    switches: algebra::FROM_PARTS,
    poke: Some("Fly again"),
    ..crate::phys::spine::lens_of("time-dilation", "4E", |_| {
        Box::new(Algebra::new(&TIME_DILATION_SPEC, TIME_DILATION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_ships_clock_runs_slow_by_the_root_of_one_less_beta_squared() {
        for beta in [0.3, 0.8, 0.99] {
            let mut m = Algebra::new(&TIME_DILATION_SPEC, TIME_DILATION_PARAMS);
            m.set(&[beta]);
            for _ in 0..120 {
                m.step(crate::dt!(1. / 60.));
            }
            // Closed form apart: τ = t √(1 − β²).
            let (t, tau) = (m.run.t(), m.run.q(TAU).value());
            let law = t * (1. - beta * beta).sqrt();
            assert!((tau - law).abs() < 1e-6 * t, "{beta}: {tau} {law}");
            let g = m.run.q(GAMMA).value();
            assert!((g * (1. - beta * beta).sqrt() - 1.).abs() < 1e-9);
        }
        // At 0.8 c the Moon is 1.603 s away and the ship's clock reads 0.6 of that there.
        let mut m = Algebra::new(&TIME_DILATION_SPEC, TIME_DILATION_PARAMS);
        m.set(&[0.8]);
        for _ in 0..600 {
            m.step(crate::dt!(1. / 60.));
        }
        let there = m.run.log.last().map_or(0., |q| q[0]);
        let law = 3.844e8 / (0.8 * 299_792_458.) * 0.6;
        assert!((there / law - 1.).abs() < 1e-3, "{there} {law}");
    }

    #[test]
    fn without_pythagoras_or_the_root_a_row_breaks() {
        // The parts in the form's order: Pythagoras, the root.
        for part in 0..2 {
            let mut m = Algebra::new(&TIME_DILATION_SPEC, TIME_DILATION_PARAMS);
            m.switch(part, false);
            for _ in 0..60 {
                m.step(crate::dt!(1. / 60.));
            }
            let broken = m
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
