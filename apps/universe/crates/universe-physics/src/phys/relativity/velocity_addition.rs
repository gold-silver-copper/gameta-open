//! A ship flying from the Earth at v sends a probe ahead at u′ (as the ship measures it) and
//! a flash of light. From the Earth the probe goes at u = (v + u′)/(1 + vu′/c²), never as fast
//! as the flash; the ship, carrying the probe's path through the Lorentz transformation, finds
//! it going at u′ again.

use super::kernel::{elapsed, speed, with_numbers};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::limit_of;
use crate::math::functions::rational;
use crate::phys::constants::LIGHT;
use crate::phys::relativity::{boosted, clock_rate, law};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The ship's speed and the probe's from the ship, each a share of light's.
const SHIP: Slider<Pure> = Slider::new(
    0,
    Range::new("ship's speed, share of light's", 0., 0.95, 0.6),
);
const PROBE: Slider<Pure> = Slider::new(
    1,
    Range::new(
        "probe's speed from the ship, share of light's",
        0.05,
        0.95,
        0.6,
    ),
);

pub const VELOCITY_ADDITION_PARAMS: &[Param] = &[SHIP.param, PROBE.param];

/// The Earth to the Moon, m: the way the probe flies.
const MOON: Q<Metre> = crate::phys::relativity::MOON;

const C: Letter<MetrePerSecond> = Letter::new("c");
const BETA: Letter<Pure> = Letter::new("β");
const BETA_P: Letter<Pure> = Letter::new("β′");
const V: Letter<MetrePerSecond> = Letter::new("v");
const U_P: Letter<MetrePerSecond> = Letter::new("u′");
const U: Letter<MetrePerSecond> = Letter::new("u");
const GAMMA: Letter<Pure> = Letter::new("γ");
const S: Letter<Metre> = Letter::new("s");
const P: Letter<Metre> = Letter::new("p");
const F: Letter<Metre> = Letter::new("ct");
const X_P: Letter<Metre> = Letter::new("x′");
const T_P: Letter<Second> = Letter::new("t′");

/// v = β·c, u′ = β′·c, u = c·(β + β′)/(1 + ββ′); the ship s = ∫v dt, the probe p = ∫u dt, the
/// flash ct = ∫c dt; the probe in the ship's frame (x′, t′), (p, t) carried by Lorentz.
pub fn velocity_addition_form() -> Form {
    let b = Build::<Second>::new();
    let c = b.constant_as(LIGHT.value(), C);
    let beta = b.slider(SHIP, BETA);
    let beta_p = b.slider(PROBE, BETA_P);
    let v = b.named(b.mul(beta, c), V);
    b.named(b.mul(beta_p, c), U_P);
    // As the probe's share of light's speed, the sum over 1 + ββ′: a rational function of β′.
    let one = b.number(1.);
    let share = rational(&b, beta_p, &[beta, one], &[one, beta]);
    let u = b.named(b.mul(share, c), U);
    let s = b.integral_as(S);
    let p = b.integral_as(P);
    let f = b.integral_as(F);
    b.feed(s, v);
    b.feed(p, u);
    b.feed(f, c);
    // How slow the ship's clock runs, as the Earth reads it.
    b.named(b.number(1.) / clock_rate(&b, v), GAMMA);
    let (xp, tp) = boosted(&b, v, (p, b.t()));
    b.named(xp, X_P);
    b.named(tp, T_P);
    b.root(p);
    b.finish()
}

fn rows(run: &Run) -> Vec<Observable> {
    let t = elapsed(run);
    // The law apart, from the sliders.
    let (v, up) = (
        (LIGHT * run.q(BETA).value()).to::<MetrePerSecond>(),
        (LIGHT * run.q(BETA_P).value()).to::<MetrePerSecond>(),
    );
    // As the probe's speed from the ship comes toward light's, the sum comes toward light's.
    let toward = limit_of(|b| law::added(v, (LIGHT * b).to()).value(), 1., 0.5, 30);
    let mut out = vec![
        Row::new("probe's speed, card u", run.q(U)).row(),
        Row::new("γ", run.q(GAMMA)).against(law::gamma(v)).row(),
        Row::new("probe's speed as u′ nears c", speed(toward))
            .against(LIGHT)
            .row(),
    ];
    if t.value() > 0.05 {
        out.insert(
            0,
            Row::new("probe's speed, timed from the Earth", (run.q(P) / t).to())
                .against(law::added(v, up))
                .row(),
        );
        // The probe ahead of the ship in the ship's frame: γ(u − v)t, apart.
        out.insert(
            1,
            Row::new("probe ahead, the ship's frame", run.q(X_P))
                .against(((law::added(v, up) - v) * law::gamma(v).value() * t).to())
                .row(),
        );
        out.insert(
            2,
            Row::new(
                "probe's speed, timed from the ship",
                (run.q(X_P) / run.q(T_P)).to(),
            )
            .against(up)
            .row(),
        );
    }
    with_numbers(out)
}

fn after(run: &mut Run) {
    if run.q(F) >= MOON {
        run.again();
    }
}

fn at(x: Q<Metre>) -> f32 {
    0.16 + 1.2 * (x.value() / MOON.value()) as f32
}

const ROW: f32 = 0.5;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (s, p, f) = (at(run.q(S)), at(run.q(P)), at(run.q(F)));
    algebra::places(
        run,
        &[
            S.at([s, ROW + 0.07]),
            V.at([s, ROW - 0.07]),
            BETA.at([s - 0.05, ROW - 0.07]),
            P.at([p, ROW + 0.13]),
            U.at([p, ROW - 0.13]),
            U_P.at([p - 0.05, ROW - 0.13]),
            BETA_P.at([p - 0.1, ROW - 0.13]),
            X_P.at([p + 0.06, ROW + 0.13]),
            T_P.at([p + 0.11, ROW + 0.13]),
            F.at([f, ROW - 0.2]),
            C.at([f, ROW - 0.25]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The way to the Moon; the ship, the probe ahead of it and the flash ahead of both, each
    // where the form has it, with the stretch each has gone since they set off together.
    let (s, p, f) = (at(run.q(S)), at(run.q(P)), at(run.q(F)));
    kit::ball(stage, [at(Q::new(0.)), ROW], 0.04, ink::COOL, 0.5);
    kit::ball(stage, [at(MOON), ROW], 0.015, ink::MUTED, 0.3);
    stage.line(
        [at(Q::new(0.)), ROW],
        [at(MOON), ROW],
        kit::pen::HAIR,
        ink::DIM,
        0.6,
        0.,
    );
    for (x, dy, color) in [
        (s, 0.04, ink::INK),
        (p, -0.04, ink::GREEN),
        (f, -0.12, ink::GOLD),
    ] {
        stage.line(
            [at(Q::new(0.)), ROW + dy],
            [x, ROW + dy],
            kit::pen::FINE,
            color,
            0.6,
            0.,
        );
    }
    stage.path(
        &[
            [s - 0.03, ROW + 0.04 - 0.014],
            [s + 0.02, ROW + 0.04],
            [s - 0.03, ROW + 0.04 + 0.014],
            [s - 0.03, ROW + 0.04 - 0.014],
        ],
        kit::pen::LINE,
        ink::INK,
        0.9,
        0.,
    );
    kit::ball(stage, [p, ROW - 0.04], 0.009, ink::GREEN, 0.8);
    kit::ball(stage, [f, ROW - 0.12], 0.01, ink::GOLD, 1.2);
    stage.tag(
        [0.06, 0.9],
        "ink: the ship; green: its probe; gold: its flash",
        ink::MUTED,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    // The probe's speed from the Earth against its speed from the ship, at this ship's speed:
    // the law bends below light's speed, which the Earth never sees passed.
    let v = (LIGHT * run.q(BETA).value()).to::<MetrePerSecond>();
    Graph::<Pure, Pure>::new(
        Axis::new("probe's speed from the ship, share of light's", 0., 1.),
        Axis::new("probe's speed from the Earth, share of light's", 0., 1.2),
    )
    .law(|b| law::share_of_light(law::added(v, (LIGHT * b.value()).to())))
    .level("light's", Q::new(1.))
    .now((run.q(BETA_P), law::share_of_light(run.q(U))), ink::COOL)
    .done()
}

pub static VELOCITY_ADDITION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    pace: |_| 0.4,
    after: Some(after),
    ..Spec::new(velocity_addition_form, rows, draw, plot, places)
};

pub const VELOCITY_ADDITION: crate::Lens = crate::Lens {
    scale: Some(8),
    formula: Some("relativistic-velocity-addition"),
    params: VELOCITY_ADDITION_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("velocity-addition", "4E", |_| {
        Box::new(Algebra::new(
            &VELOCITY_ADDITION_SPEC,
            VELOCITY_ADDITION_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_earth_times_the_probe_below_light_and_the_ship_at_u_prime() {
        let c = 299_792_458.;
        for (a, b) in [(0.6f64, 0.6f64), (0.9, 0.9), (0.3, 0.1)] {
            let mut m = Algebra::new(&VELOCITY_ADDITION_SPEC, VELOCITY_ADDITION_PARAMS);
            m.set(&[a, b]);
            for _ in 0..60 {
                m.step(crate::dt!(1. / 60.));
            }
            // Closed form apart: (a + b)/(1 + ab) of c.
            let t = m.run.t();
            let u = m.run.q(P).value() / t / c;
            assert!(
                (u - (a + b) / (1. + a * b)).abs() < 1e-9 && u < 1.,
                "{a} {b}"
            );
            let from_ship = m.run.q(X_P).value() / m.run.q(T_P).value() / c;
            assert!((from_ship - b).abs() < 1e-6, "{a} {b}: {from_ship}");
        }
    }

    #[test]
    fn without_the_division_or_lorentz_a_row_breaks() {
        for part in 0..2 {
            let mut m = Algebra::new(&VELOCITY_ADDITION_SPEC, VELOCITY_ADDITION_PARAMS);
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
