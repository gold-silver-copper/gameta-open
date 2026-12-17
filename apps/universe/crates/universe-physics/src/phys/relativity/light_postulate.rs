//! A ship flies past the Earth toward the Moon and, as it passes, flashes a lamp ahead. The
//! flash goes at light's speed c, whatever the lamp's speed: from the Earth it is timed at c,
//! it reaches the Moon after D/c, and it pulls ahead of the ship at c − v.

use super::kernel::{elapsed, seconds, share, speed};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::number::ratio;
use crate::phys::constants::{LIGHT, PERMEABILITY, PERMITTIVITY};
use crate::phys::kinematics::over_ground;
use crate::phys::magnetism::light_speed_of;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The ship's speed, a share of light's.
const SPEED: Slider<Pure> = Slider::new(
    0,
    Range::new("ship's speed, share of light's", 0., 0.95, 0.5),
);

pub const LIGHT_POSTULATE_PARAMS: &[Param] = &[SPEED.param];

/// The Earth to the Moon, m (the mean distance).
pub const MOON: Q<Metre> = Q::new(3.844e8);

const C: Letter<MetrePerSecond> = Letter::new("c");
const BETA: Letter<Pure> = Letter::new("β");
const V: Letter<MetrePerSecond> = Letter::new("v");
const GAP_RATE: Letter<MetrePerSecond> = Letter::new("c − v");
const X: Letter<Metre> = Letter::new("x");
const S: Letter<Metre> = Letter::new("s");
const AHEAD: Letter<Metre> = Letter::new("Δx");
const WAVE: Letter<MetrePerSecond> = Letter::new("1/√(μ₀ε₀)");

/// Light's speed from the fields it is a wave of, 1/√(μ₀ε₀), m/s, by the wave of fields' own law.
fn of_the_fields() -> f64 {
    light_speed_of(PERMEABILITY, PERMITTIVITY).value()
}

static LAW: Law = Law::new("light-postulate");

/// The light postulate's own law, as a law called: light's speed, the same for every frame and
/// every lamp.
pub fn light_speed() -> Q<MetrePerSecond> {
    LAW.gives(speed(of_the_fields()))
}

/// x = ∫dt/√(μ₀ε₀) (the flash, a wave of the fields), s = ∫v dt (the ship, v = β·c),
/// Δx = ∫(c − v) dt (how far the flash is ahead of the ship, as seen from the Earth).
pub fn light_postulate_form() -> Form {
    let b = Build::<Second>::new();
    let c = b.constant_as(LIGHT.value(), C);
    b.mark(c, "light's speed, the lamp's whatever", 0., None);
    let beta = b.slider(SPEED, BETA);
    let v = b.named(b.mul(beta, c), V);
    let x = b.integral_as(X);
    let s = b.integral_as(S);
    let ahead = b.integral_as(AHEAD);
    let wave = b.constant_as(of_the_fields(), WAVE);
    b.mark(wave, "light, a wave of the fields", 0., None);
    // The flash over the ship: its speed over the Earth, the Earth moving at −v past the ship.
    let [gap] = over_ground(&b, Vector::new(&b, [c]), Vector::new(&b, [-v])).xs;
    let gap = b.named(gap, GAP_RATE);
    b.feed(x, wave);
    b.feed(s, v);
    b.feed(ahead, gap);
    b.root(x);
    b.finish()
}

/// The time the flash left, and the time it is now (the run is let go again at the Moon).
fn now(run: &Run) -> Q<Second> {
    elapsed(run)
}

fn rows(run: &Run) -> Vec<Observable> {
    let t = now(run);
    let mut out = vec![
        Row::new("flash ahead of the ship", run.q(AHEAD))
            .against(((LIGHT - run.q(V)) * t).to())
            .row(),
        Row::new("ship's speed", run.q(V)).row(),
    ];
    if t.value() > 0.05 {
        out.push(
            // The flash's lead over the ship a share of the flash's own way: 1 − β, by the ratio.
            Row::new(
                "flash's lead, a share of its way",
                share(ratio(run.q(AHEAD).value(), run.q(X).value().max(1e-30))),
            )
            .against(share(1.) - run.q(BETA))
            .row(),
        );
        // Its speed as the Earth times it: how far it went over how long.
        out.insert(
            0,
            Row::new("flash's speed, timed from the Earth", (run.q(X) / t).to())
                .against(LIGHT)
                .row(),
        );
    }
    // Not at the Moon yet: past the time flown (judged once the law's time is passed).
    let arrival =
        |at: f64| Row::new("flash reached the Moon at", seconds(at)).against((MOON / LIGHT).to());
    out.push(match run.log.last().copied() {
        Some([at, _]) => arrival(at).row(),
        None => arrival(run.t()).row().not_by(),
    });
    out
}

/// At the Moon: when it got there, and the run let go again.
fn after(run: &mut Run) {
    if run.q(X) >= MOON {
        let t = elapsed(run).max(Q::new(1e-9));
        // Back to where it crossed the Moon's distance, along its own speed.
        let speed = (run.q(X) / t).to::<MetrePerSecond>();
        let at = (t - ((run.q(X) - MOON) / speed.max(Q::new(1e-9))).to::<Second>()).value();
        let beta = run.q(BETA).value();
        run.log.retain(|q| (q[1] - beta).abs() > 1e-3);
        run.log.push([at, beta]);
        run.again();
    }
}

/// The stage's x for a distance from the Earth.
fn at(x: Q<Metre>) -> f32 {
    0.16 + 1.2 * (x.value() / MOON.value()) as f32
}

const SHIP_Y: f32 = 0.42;
/// The ruler's step along the way: 50 000 km.
const RULE: Q<Metre> = Q::new(5e7);
const EARTH_Y: f32 = 0.66;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ship = at(run.q(S));
    let flash = at(run.q(X));
    algebra::places(
        run,
        &[
            C.at([flash, SHIP_Y - 0.06]),
            WAVE.at([flash, SHIP_Y + 0.12]),
            X.at([flash, SHIP_Y + 0.06]),
            V.at([ship, SHIP_Y - 0.06]),
            S.at([ship, SHIP_Y + 0.06]),
            BETA.at([ship - 0.05, SHIP_Y - 0.06]),
            AHEAD.at([(ship + flash) / 2., SHIP_Y - 0.1]),
            GAP_RATE.at([(ship + flash) / 2., SHIP_Y - 0.14]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The Earth and the Moon, to scale of their distance; the ship where the form has it; the
    // flash where the form has it; the stretch the flash is ahead of the ship.
    kit::ball(stage, [at(Q::new(0.)), 0.54], 0.045, ink::COOL, 0.5);
    kit::ball(stage, [at(MOON), 0.54], 0.016, ink::MUTED, 0.3);
    stage.tag([at(Q::new(0.)), 0.64], "Earth", ink::MUTED, Anchor::Middle);
    stage.tag([at(MOON), 0.6], "Moon", ink::MUTED, Anchor::Middle);
    stage.line(
        [at(Q::new(0.)), SHIP_Y],
        [at(MOON), SHIP_Y],
        kit::pen::HAIR,
        ink::DIM,
        0.6,
        0.,
    );
    let ship = at(run.q(S));
    let flash = at(run.q(X));
    stage.path(
        &[
            [ship - 0.03, SHIP_Y - 0.014],
            [ship + 0.02, SHIP_Y],
            [ship - 0.03, SHIP_Y + 0.014],
            [ship - 0.03, SHIP_Y - 0.014],
        ],
        kit::pen::LINE,
        ink::INK,
        0.9,
        0.,
    );
    stage.line(
        [ship + 0.02, SHIP_Y],
        [flash, SHIP_Y],
        kit::pen::LINE,
        ink::GOLD,
        0.5,
        0.3,
    );
    kit::ball(stage, [flash, SHIP_Y], 0.012, ink::GOLD, 1.2);
    // A ruler of the way, every 50 000 km.
    for k in 0..=7 {
        let x = at(RULE * f64::from(k));
        stage.line(
            [x, EARTH_Y + 0.1],
            [x, EARTH_Y + 0.12],
            kit::pen::HAIR,
            ink::MUTED,
            0.8,
            0.,
        );
        if k % 2 == 0 {
            stage.tag(
                [x, EARTH_Y + 0.16],
                format!("{} 000 km", k * 50),
                ink::MUTED,
                Anchor::Middle,
            );
        }
    }
    kit::note(
        stage,
        format!(
            "{} s since the ship passed the Earth and flashed",
            crate::short(now(run).value())
        ),
    );
}

fn plot(run: &Run) -> Plot {
    Graph::<Pure, Second>::new(
        Axis::new("ship's speed, share of light's", 0., 1.),
        Axis::new(
            "flash reached the Moon at",
            0.,
            2. * (MOON / LIGHT).to::<Second>().value(),
        ),
    )
    .law(|_| (MOON / LIGHT).to())
    .measured(
        "measured",
        Trace::Dots,
        run.log.iter().map(|[t, b]| (share(*b), seconds(*t))),
        ink::COOL,
    )
    .done()
}

pub static LIGHT_POSTULATE_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    // Seconds of the form's time a second of the viewer's: the flash takes about four seconds
    // to the Moon.
    pace: |_| 1. / 3.,
    after: Some(after),
    ..Spec::new(light_postulate_form, rows, draw, plot, places)
};

pub const LIGHT_POSTULATE: crate::Lens = crate::Lens {
    scale: Some(8),
    params: LIGHT_POSTULATE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Flash again"),
    ..crate::phys::spine::lens_of("light-postulate", "4E", |_| {
        Box::new(Algebra::new(&LIGHT_POSTULATE_SPEC, LIGHT_POSTULATE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_flash_goes_at_c_from_any_ship_and_reaches_the_moon_after_d_over_c() {
        // Closed forms apart: c = 299 792 458 m/s, D/c = 3.844e8 / 299 792 458 s.
        let (c, arrive) = (299_792_458., 3.844e8 / 299_792_458.);
        for beta in [0., 0.5, 0.9] {
            let mut m = Algebra::new(&LIGHT_POSTULATE_SPEC, LIGHT_POSTULATE_PARAMS);
            m.set(&[beta]);
            for _ in 0..60 {
                m.step(crate::dt!(1. / 60.));
            }
            let t = m.run.t();
            assert!((m.run.q(X).value() / t / c - 1.).abs() < 1e-9);
            let ahead = m.run.q(AHEAD).value();
            assert!((ahead - (1. - beta) * c * t).abs() < 1e-6 * c * t, "{beta}");
            for _ in 0..300 {
                m.step(crate::dt!(1. / 60.));
            }
            let got = m.run.log.last().map_or(0., |q| q[0]);
            assert!((got / arrive - 1.).abs() < 1e-3, "{beta}: {got}");
        }
    }

    #[test]
    fn without_light_or_without_subtracting_the_ship_a_row_breaks() {
        for part in 0..3 {
            let mut m = Algebra::new(&LIGHT_POSTULATE_SPEC, LIGHT_POSTULATE_PARAMS);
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
