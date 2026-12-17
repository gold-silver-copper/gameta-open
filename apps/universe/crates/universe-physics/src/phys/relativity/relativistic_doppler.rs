//! A lamp flying away from an observer (or toward it, at a speed below zero) gives light of
//! one wavelength in its own frame. The observer sees it longer: stretched by 1 + β as the
//! lamp moves on between crests (the Doppler shift of any wave), and by γ more since the
//! lamp's clock, which sets the crests, runs slow: λ_obs = λ_s√((1 + β)/(1 − β)), β = v/c.

use super::kernel::with_numbers;
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::ratio_of;
use crate::phys::constants::LIGHT;
use crate::phys::relativity::boosted_time;
use crate::phys::wavelength_color;
use crate::phys::waves::stretched;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The lamp's speed away from the observer, a share of light's; its own wavelength.
const SPEED: Slider<Pure> = Slider::new(
    0,
    Range::new("lamp's speed away, share of light's", -0.6, 0.6, 0.5),
);
const OWN: Slider<Nanometre> =
    Slider::new(1, Range::new("lamp's own wavelength", 400., 650., 500.));

pub const RELATIVISTIC_DOPPLER_PARAMS: &[Param] = &[SPEED.param, OWN.param];

const BETA: Letter<Pure> = Letter::new("β");
const C: Letter<MetrePerSecond> = Letter::new("c");
const V: Letter<MetrePerSecond> = Letter::new("v");
const LAMBDA_S: Letter<Nanometre> = Letter::new("λ_s");
const OWN_PERIOD: Letter<Second> = Letter::new("T₀");
const PERIOD_SEEN: Letter<Second> = Letter::new("T");
const LAMBDA: Letter<Nanometre> = Letter::new("λ_obs");
const TIMES: Letter<Pure> = Letter::new("λ_obs/λ_s");

/// v = β·c; the lamp's crests a period T₀ = λ_s/c apart by its own clock; that period's end,
/// (0, T₀) in the lamp's frame, carried by Lorentz into the observer's, which the lamp leaves at
/// v: (x, T); the stretch 1 + v/c as it moves on between crests, λ_obs = c·T·(1 + v/c).
pub fn relativistic_doppler_form() -> Form {
    let b = Build::<Second>::new();
    let beta = b.slider(SPEED, BETA);
    let own = b.slider(OWN, LAMBDA_S);
    let c = b.constant_as(LIGHT.value(), C);
    let v = b.named(b.mul(beta, c), V);
    let to_m = b.convert(1e-9);
    b.hush(to_m);
    let own_period = b.named(b.scaled(own, &[to_m]) / c, OWN_PERIOD);
    let seen = boosted_time(&b, -v, (b.zero(), own_period));
    let seen = b.named(seen, PERIOD_SEEN);
    // The lamp moves on between crests: the wave it sends, c·T, stretched by Doppler's law.
    let to_nm = b.convert(1e9);
    b.hush(to_nm);
    let lambda = b.named(
        b.scaled(stretched(&b, b.mul(c, seen), beta), &[to_nm]),
        LAMBDA,
    );
    b.named(ratio_of(&b, lambda, own), TIMES);
    b.root(lambda);
    b.finish()
}

/// The law apart: λ_obs = λ_s√((1 + β)/(1 − β)), β = v/c.
pub fn seen_wavelength(own: Q<Nanometre>, beta: Q<Pure>) -> Q<Nanometre> {
    let b = beta.value();
    own * ((1. + b) / (1. - b)).sqrt()
}

/// The rows that have a number (see [`with_numbers`]).
fn rows(run: &Run) -> Vec<Observable> {
    let law = seen_wavelength(run.q(LAMBDA_S), run.q(BETA));
    with_numbers(vec![
        Row::new("wavelength seen", run.q(LAMBDA))
            .against(law)
            .row(),
        Row::new(
            "frequency seen",
            (LIGHT / run.q(LAMBDA)).to::<TenFourteenHertz>(),
        )
        .against((LIGHT / law).to())
        .row(),
        Row::new("stretched by", run.q(TIMES))
            .against((law / run.q(LAMBDA_S)).to())
            .row(),
        Row::new(
            "lamp's own frequency",
            (LIGHT / run.q(LAMBDA_S)).to::<TenFourteenHertz>(),
        )
        .row(),
    ])
}

/// The picture's clock: crests leave the lamp every `PERIOD` of the lamp's own time, and go
/// out at `SPEED_DRAWN` stage units a second (light's speed, drawn).
const PERIOD: f64 = 0.5;
const SPEED_DRAWN: f64 = 0.16;
const OBSERVER: [f32; 2] = [0.14, 0.5];
const LAMP_START: f64 = 0.7;

fn after(run: &mut Run) {
    if run.t() > 4. {
        run.again();
    }
}

/// The lamp's place at time `t` (stage units along the line), and the crests now: each
/// crest's centre (where the lamp was when it left) and radius.
fn crests(run: &Run) -> (f64, Vec<(f64, f64)>) {
    let beta = run.q(BETA).value();
    // The lamp's clock as the observer reads it: γ of its own period.
    let own = run.q(OWN_PERIOD).value();
    let gamma = if own > 0. {
        run.q(PERIOD_SEEN).value() / own
    } else {
        1.
    };
    let t = run.t();
    let lamp = |t: f64| LAMP_START + beta * SPEED_DRAWN * t;
    // In the observer's frame the lamp's crests leave every γ·PERIOD.
    let every = gamma * PERIOD;
    let n = (t / every).floor() as i64;
    let rings = (0..=n)
        .rev()
        .take(14)
        .map(|k| {
            let te = k as f64 * every;
            (lamp(te), SPEED_DRAWN * (t - te))
        })
        .collect();
    (lamp(t), rings)
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (lamp, _) = crests(run);
    algebra::places(
        run,
        &[
            LAMBDA_S.at([lamp as f32, 0.6]),
            BETA.at([lamp as f32 + 0.06, 0.6]),
            V.at([lamp as f32 + 0.12, 0.6]),
            C.at([lamp as f32 + 0.18, 0.6]),
            PERIOD_SEEN.at([lamp as f32 + 0.06, 0.4]),
            TIMES.at([OBSERVER[0], 0.7]),
            LAMBDA.at([OBSERVER[0], 0.6]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The lamp where it is, in its own light's colour; the crests it has sent, each a ring
    // about where the lamp was when it left, as wide as light has gone since; the observer at
    // the left in the colour it sees.
    let (lamp, rings) = crests(run);
    let own = run.q(LAMBDA_S).value();
    let seen = run.q(LAMBDA).value();
    for (x, r) in &rings {
        stage.ring(
            [*x as f32, OBSERVER[1]],
            *r as f32,
            kit::pen::HAIR,
            ink::MUTED,
            0.7,
            0.,
        );
    }
    let colour = |nm: f64| {
        if (380. ..=750.).contains(&nm) {
            wavelength_color(nm)
        } else {
            ink::DIM
        }
    };
    kit::ball(stage, [lamp as f32, OBSERVER[1]], 0.02, colour(own), 1.2);
    kit::ball(stage, OBSERVER, 0.02, colour(seen), 1.2);
    stage.tag(
        [OBSERVER[0], OBSERVER[1] + 0.05],
        format!("seen {seen} nm", seen = crate::short(seen)),
        colour(seen),
        Anchor::Middle,
    );
    stage.tag(
        [lamp as f32, OBSERVER[1] + 0.05],
        format!("own {own} nm", own = crate::short(own)),
        colour(own),
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let own = run.q(LAMBDA_S);
    Graph::<Pure, Nanometre>::new(
        Axis::new("lamp's speed away, share of light's", -0.6, 0.6),
        Axis::new("wavelength seen", 0., 1400.),
    )
    .law(|b| seen_wavelength(own, b))
    .now((run.q(BETA), run.q(LAMBDA)), ink::COOL)
    .done()
}

pub static RELATIVISTIC_DOPPLER_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(relativistic_doppler_form, rows, draw, plot, places)
};

pub const RELATIVISTIC_DOPPLER: crate::Lens = crate::Lens {
    scale: Some(-7),
    formula: Some("relativistic-doppler"),
    params: RELATIVISTIC_DOPPLER_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("relativistic-doppler", "4E", |_| {
        Box::new(Algebra::new(
            &RELATIVISTIC_DOPPLER_SPEC,
            RELATIVISTIC_DOPPLER_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_wavelength_seen_is_stretched_by_the_root_of_one_plus_over_one_minus_beta() {
        for (beta, own) in [(0.3f64, 500.), (-0.5, 600.), (0.6, 400.)] {
            let mut m = Algebra::new(&RELATIVISTIC_DOPPLER_SPEC, RELATIVISTIC_DOPPLER_PARAMS);
            m.set(&[beta, own]);
            m.step(crate::dt!(1. / 60.));
            // Closed form apart.
            let law = own * ((1. + beta) / (1. - beta)).sqrt();
            let got = m.run.q(LAMBDA).value();
            assert!((got / law - 1.).abs() < 1e-12, "{beta}: {got} {law}");
        }
    }

    #[test]
    fn without_lorentz_or_the_moving_on_a_row_breaks() {
        for part in 0..2 {
            let mut m = Algebra::new(&RELATIVISTIC_DOPPLER_SPEC, RELATIVISTIC_DOPPLER_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            let off = m.observables().first().and_then(|o| o.off()).unwrap_or(0.);
            assert!(off > 0.05, "part {part}: {off}");
        }
    }
}
