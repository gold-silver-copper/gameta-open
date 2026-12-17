//! Two flashes go off at once by the Earth's clocks, one at the Earth and one at the Moon, as a
//! ship flies past the point midway between them. The light of each runs to the ship at c;
//! the ship, flying toward the Moon, meets the Moon's light first and the Earth's later, and,
//! being as far from both flashes in its own frame, finds by its own clock that the Moon's
//! went off first, by γvD/c², the Lorentz transformation's t′ of the two events.

use super::kernel::{elapsed, seconds};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::linear::{act_on, map_of};
use crate::phys::constants::LIGHT;
use crate::phys::relativity::spacetime::Diagram;
use crate::phys::relativity::{boosted_time, law};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The ship's speed, a share of light's.
const SPEED: Slider<Pure> = Slider::new(
    0,
    Range::new("ship's speed, share of light's", 0.1, 0.7, 0.6),
);

pub const SIMULTANEITY_PARAMS: &[Param] = &[SPEED.param];

/// The Earth to the Moon, m.
const MOON: Q<Metre> = crate::phys::relativity::MOON;

const C: Letter<MetrePerSecond> = Letter::new("c");
const BETA: Letter<Pure> = Letter::new("β");
const V: Letter<MetrePerSecond> = Letter::new("v");
const D: Letter<Metre> = Letter::new("D");
const GONE: Letter<Metre> = Letter::new("ct");
const FROM_MOON: Letter<Metre> = Letter::new("D − ct");
const S: Letter<Metre> = Letter::new("s");
const TAU: Letter<Second> = Letter::new("τ");

/// v = β·c; the Earth's light at ct = ∫c dt, the Moon's at D − ct; the ship at s = D/2 + ∫v dt;
/// its clock τ, the time in its own frame of where it is now, (s − D/2, t) carried by Lorentz.
pub fn simultaneity_form() -> Form {
    let b = Build::<Second>::new();
    let c = b.constant_as(LIGHT.value(), C);
    let beta = b.slider(SPEED, BETA);
    let v = b.named(b.mul(beta, c), V);
    b.mark(v, "the ship's motion", 0., None);
    let d = b.constant_as(MOON.value(), D);
    let gone = b.integral_as(GONE);
    b.feed(gone, c);
    b.named(d - gone, FROM_MOON);
    let half = b.number(0.5);
    let start = b.mul(half, d);
    let s = b.integral::<Metre>(Some(start));
    b.named(s, S);
    b.feed(s, v);
    let tau = boosted_time(&b, v, (s - start, b.t()));
    b.named(tau, TAU);
    b.root(s);
    b.finish()
}

/// The Lorentz transformation's t′ between the flashes at the Earth and the Moon (both at
/// t = 0) for a ship at β: γvD/c².
fn first_by_law(beta: Q<Pure>) -> Q<Second> {
    let v = (LIGHT * beta.value()).to::<MetrePerSecond>();
    ((v * MOON / (LIGHT * LIGHT)) * law::gamma(v).value()).to()
}

/// What the run keeps: the ship's clock when the Moon's light met it, and when the Earth's
/// did, and the speed it flew at (`log` rows [τ, which, β], which = 0 the Moon's, 1 the Earth's).
/// When the light from the Moon (`which` 0) or the Earth (1) met the ship, by its clock.
fn met(run: &Run, which: f64) -> Option<Q<Second>> {
    run.log
        .iter()
        .find(|q| q[1] == which)
        .map(|q| seconds(q[0]))
}

/// The Moon's flash (D, 0) as the ship's frame has it: the boost as a linear map (a shear,
/// two stretches and a turn, worked out apart from β), made by the linear map's own law and
/// acting on (x, ct) by the matrix's: its time, ct′/c.
fn moon_flash_by_the_map(beta: Q<Pure>) -> Q<Second> {
    let b = beta.value();
    let g = 1. / (1. - b * b).max(1e-12).sqrt();
    let s1 = g * (1. + b * b).sqrt();
    let map = map_of(-b.atan(), s1, 1. / s1, -2. * b / (1. + b * b));
    let [_, ct] = act_on(map, [MOON.value(), 0.]);
    seconds(ct / LIGHT.value())
}

fn rows(run: &Run) -> Vec<Observable> {
    let mut out = vec![
        Row::new("ship's clock", run.q(TAU)).row(),
        Row::new("ship from the Earth", run.q(S)).row(),
        // Earlier than the Earth's flash at 0, by the Lorentz transformation's γvD/c².
        Row::new(
            "the Moon's flash, the ship's time of it",
            moon_flash_by_the_map(run.q(BETA)),
        )
        .against(-first_by_law(run.q(BETA)))
        .row(),
    ];
    if let (Some(moon), Some(earth)) = (met(run, 0.), met(run, 1.)) {
        // The Lorentz transformation, apart: the two events at t = 0, x = 0 and x = D are a
        // time γvD/c² apart in the ship's frame, the Moon's first.
        // Read from the slider, not from the form's v, which a switch may take away.
        let law = first_by_law(run.q(BETA));
        out.insert(
            0,
            Row::new("the Moon's flash first, by", earth - moon)
                .against(law)
                .row(),
        );
    }
    out
}

/// Each light meeting the ship, read off the ship's clock; the run again once both have.
fn after(run: &mut Run) {
    let s = run.q(S).value();
    let tau = run.q(TAU).value();
    // The ship's clock runs evenly: its rate is what it reads over the Earth's time.
    let rate = if run.t() > 0. { tau / run.t() } else { 1. };
    if met(run, 0.).is_none() && run.q(FROM_MOON).value() <= s {
        // Back to the meeting, along the closing speed c + v.
        let over = (s - run.q(FROM_MOON).value()) / (LIGHT + run.q(V)).value();
        run.log.push([tau - over * rate, 0.]);
    }
    if met(run, 1.).is_none() && run.q(GONE).value() >= s {
        let over = (run.q(GONE).value() - s) / (LIGHT - run.q(V)).value().max(1e-9);
        run.log.push([tau - over * rate, 1.]);
    }
    if met(run, 1.).is_some() && run.t() > 2.6 {
        run.log.clear();
        run.again();
    }
}

fn diagram() -> Diagram {
    Diagram {
        origin: [0.16, 0.9],
        size: 0.8,
        reach: (LIGHT * Q::<Second>::new(2.6)).to(),
    }
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let d = diagram();
    let t = elapsed(run);
    let ship = d.at(run.q(S), t);
    let earth_light = d.at(run.q(GONE), t);
    let moon_light = d.at(run.q(FROM_MOON), t);
    algebra::places(
        run,
        &[
            S.at([ship[0] + 0.04, ship[1]]),
            TAU.at([ship[0] + 0.08, ship[1]]),
            V.at([ship[0] + 0.04, ship[1] + 0.04]),
            BETA.at([ship[0] + 0.08, ship[1] + 0.04]),
            GONE.at(earth_light),
            C.at([earth_light[0] - 0.04, earth_light[1]]),
            FROM_MOON.at(moon_light),
            D.at(d.at(MOON, Q::new(0.))),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // A spacetime diagram: the Earth's and the Moon's paths (upright), the two flashes at
    // t = 0, their light toward the ship (gold), the ship's path, and through the ship's start
    // the line of what is "now" for the ship (ct = β(x − D/2)), which meets the Moon's path
    // after its flash: for the ship, the Moon's flash had already gone off.
    let d = diagram();
    d.axes(stage, Q::new(1e8));
    let t = elapsed(run);
    let top = Q::<Second>::new(2.6);
    let moon_path = [d.at(MOON, Q::new(0.)), d.at(MOON, top)];
    stage.line(
        moon_path[0],
        moon_path[1],
        kit::pen::LINE,
        ink::MUTED,
        0.8,
        0.,
    );
    stage.tag(
        [moon_path[1][0], moon_path[1][1] - 0.02],
        "Moon",
        ink::MUTED,
        Anchor::Middle,
    );
    stage.tag(
        [d.origin[0], d.origin[1] + 0.05],
        "Earth",
        ink::COOL,
        Anchor::Middle,
    );
    for x in [Q::<Metre>::new(0.), MOON] {
        kit::ball(stage, d.at(x, Q::new(0.)), 0.012, ink::GOLD, 1.5);
    }
    let earth_light = d.at(run.q(GONE).min(run.q(S)).max(Q::new(0.)), t);
    let moon_light = d.at(run.q(FROM_MOON).max(run.q(S)), t);
    stage.line(
        d.at(Q::new(0.), Q::new(0.)),
        earth_light,
        kit::pen::LINE,
        ink::GOLD,
        0.9,
        0.4,
    );
    stage.line(
        d.at(MOON, Q::new(0.)),
        moon_light,
        kit::pen::LINE,
        ink::GOLD,
        0.9,
        0.4,
    );
    let half = MOON / 2.;
    stage.line(
        d.at(half, Q::new(0.)),
        d.at(run.q(S), t),
        kit::pen::LINE,
        ink::INK,
        0.9,
        0.,
    );
    kit::ball(stage, d.at(run.q(S), t), 0.01, ink::INK, 0.5);
    // The ship's "now" through its start: ct = β(x − D/2), from the start to the Moon's path.
    let beta = run.q(BETA).value();
    let lift: Q<Second> = ((MOON - half) * beta / LIGHT).to();
    stage.line(
        d.at(half, Q::new(0.)),
        d.at(MOON, lift),
        kit::pen::FINE,
        ink::VIOLET,
        0.9,
        0.,
    );
    stage.tag(
        [d.at(MOON, lift)[0] + 0.02, d.at(MOON, lift)[1]],
        "the ship's \"now\"",
        ink::VIOLET,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    Graph::<Pure, Second>::new(
        Axis::new("ship's speed, share of light's", 0., 1.),
        Axis::new("the Moon's flash first, by", 0., 2.),
    )
    .law(first_by_law)
    .measured(
        "measured",
        Trace::Dots,
        met(run, 0.)
            .zip(met(run, 1.))
            .map(|(m, e)| (run.q(BETA), e - m)),
        ink::COOL,
    )
    .done()
}

pub static SIMULTANEITY_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    pace: |_| 0.5,
    after: Some(after),
    ..Spec::new(simultaneity_form, rows, draw, plot, places)
};

pub const SIMULTANEITY: crate::Lens = crate::Lens {
    scale: Some(8),
    params: SIMULTANEITY_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Flash again"),
    ..crate::phys::spine::lens_of("simultaneity", "4E", |_| {
        Box::new(Algebra::new(&SIMULTANEITY_SPEC, SIMULTANEITY_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn first_by(beta: f64, part: Option<usize>) -> f64 {
        let mut m = Algebra::new(&SIMULTANEITY_SPEC, SIMULTANEITY_PARAMS);
        m.set(&[beta]);
        if let Some(p) = part {
            m.switch(p, false);
        }
        for _ in 0..300 {
            m.step(crate::dt!(1. / 60.));
        }
        met(&m.run, 1.)
            .zip(met(&m.run, 0.))
            .map_or(f64::NAN, |(e, mo)| (e - mo).value())
    }

    #[test]
    fn the_ship_finds_the_moons_flash_first_by_gamma_v_d_over_c_squared() {
        for beta in [0.2f64, 0.5, 0.7] {
            // Closed form apart: γβD/c.
            let law = beta * 3.844e8 / 299_792_458. / (1. - beta * beta).sqrt();
            let got = first_by(beta, None);
            assert!((got / law - 1.).abs() < 1e-3, "{beta}: {got} {law}");
        }
    }

    #[test]
    fn without_the_ships_motion_or_its_lorentz_time_the_order_is_wrong() {
        let law = 0.6 * 3.844e8 / 299_792_458. / 0.8;
        assert!(first_by(0.6, Some(0)).abs() < 1e-3);
        let galileo = first_by(0.6, Some(1));
        assert!((galileo / law - 1.).abs() > 0.1, "{galileo}");
    }
}
