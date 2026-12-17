//! The ship flies from the Earth to the Moon again, and measures the way itself: the Moon
//! comes toward it at v for as long as its own slow clock reads, so the way it measures is
//! v·τ, shorter than the Earth's by the same root: D′ = D·√(1 − β²).

use super::kernel::{metres, share};
use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::phys::constants::LIGHT;
use crate::phys::relativity::{clock_rate, law};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The ship's speed, a share of light's.
const SPEED: Slider<Pure> = Slider::new(
    0,
    Range::new("ship's speed, share of light's", 0.1, 0.99, 0.8),
);

pub const LENGTH_CONTRACTION_PARAMS: &[Param] = &[SPEED.param];

/// The Earth to the Moon, m.
const MOON: Q<Metre> = crate::phys::relativity::MOON;

const C: Letter<MetrePerSecond> = Letter::new("c");
const BETA: Letter<Pure> = Letter::new("β");
const V: Letter<MetrePerSecond> = Letter::new("v");
const RATE: Letter<Pure> = Letter::new("dτ/dt");
const D: Letter<Metre> = Letter::new("D");
const D_SHIP: Letter<Metre> = Letter::new("D′");
const S: Letter<Metre> = Letter::new("s");
const S_SHIP: Letter<Metre> = Letter::new("s′");

/// A length `l0` at rest, measured from a frame it moves through at the rate `rate` of that
/// frame's clocks: shorter by that share.
fn shrunk<'b, T: Unit, D: Dimension>(b: &'b Build<T>, l0: N<'b, D>, rate: N<'b, One>) -> N<'b, D> {
    b.scaled(l0, &[rate])
}

/// Length contraction's own law, as a part of another lens's form: a length `l0` at rest,
/// measured moving at `v`, l0·√(1 − v²/c²), marked there as this lens (taken away, it is 1:
/// a length of one, not contracted).
pub fn contracted_length<'b, T: Unit, D: Dimension>(
    b: &'b Build<T>,
    l0: N<'b, D>,
    v: N<'b, Velocity>,
) -> N<'b, D> {
    b.entry("length-contraction", || {
        let l = shrunk(b, l0, clock_rate(b, v));
        b.mark(
            l,
            "a moving length, shorter",
            0.,
            Some("length-contraction"),
        );
        l
    })
}

/// [`contracted_length`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let v = b.constant::<MetrePerSecond>(1e8, "v");
    contracted_length(&b, b.constant::<Metre>(1., "L₀"), v);
    b.finish()
}

/// v = β·c, dτ/dt = √(1 − β²) (the ship's slow clock), D′ = D·(dτ/dt);
/// s = ∫v dt (the way as the Earth measures it), s′ = ∫v·(dτ/dt) dt (as the ship does).
pub fn length_contraction_form() -> Form {
    let b = Build::<Second>::new();
    let c = b.constant_as(LIGHT.value(), C);
    let beta = b.slider(SPEED, BETA);
    let v = b.named(b.mul(beta, c), V);
    let rate = b.named(clock_rate(&b, v), RATE);
    let d = b.constant_as(MOON.value(), D);
    b.named(shrunk(&b, d, rate), D_SHIP);
    let s = b.integral_as(S);
    let s_ship = b.integral_as(S_SHIP);
    b.feed(s, v);
    b.feed(s_ship, b.mul(v, rate));
    b.root(s_ship);
    b.finish()
}

fn rows(run: &Run) -> Vec<Observable> {
    let v = run.q(V);
    let mut out = vec![
        Row::new("way gone, measured aboard", run.q(S_SHIP))
            .against(law::contracted(run.q(S), v))
            .row(),
        Row::new("way gone, measured from the Earth", run.q(S)).row(),
        // D′ is the card's own: a row of its own, scored against nothing.
        Row::new("the way, from the cards", run.q(D_SHIP)).row(),
    ];
    // The trip at the speed set now, once it has reached the Moon.
    let now = run.q(BETA).value();
    if let Some([there, beta]) = run.log.iter().find(|q| (q[1] - now).abs() <= 1e-3).copied() {
        let v = (LIGHT * beta).to::<MetrePerSecond>();
        out.push(
            Row::new("whole way, measured aboard", metres(there))
                .against(law::contracted(MOON, v))
                .row(),
        );
    }
    out
}

/// At the Moon: the way the ship measured, and the trip again.
fn after(run: &mut Run) {
    if run.q(S) >= MOON {
        let over = ((run.q(S) - MOON) / run.q(V)).to::<Second>().value();
        let rate = run.q(RATE).value();
        let there = run.q(S_SHIP).value() - over * run.q(V).value() * rate;
        let beta = run.q(BETA).value();
        run.log.retain(|q| (q[1] - beta).abs() > 1e-3);
        run.log.push([there, beta]);
        run.again();
    }
}

/// The stage's x of a distance along the way, from `from`.
fn at(from: f32, x: f64) -> f32 {
    from + 1.1 * (x / MOON.value()) as f32
}

const EARTH_ROW: f32 = 0.36;
const SHIP_ROW: f32 = 0.7;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ship = at(0.2, run.q(S).value());
    let ship_earth = 0.2 - 1.1 * (run.q(S_SHIP).value() / MOON.value()) as f32;
    let moon_ship = ship_earth + 1.1 * (run.q(D_SHIP).value() / MOON.value()) as f32;
    algebra::places(
        run,
        &[
            D.at([at(0.2, MOON.value() / 2.), EARTH_ROW + 0.07]),
            S.at([ship, EARTH_ROW - 0.06]),
            V.at([ship + 0.06, EARTH_ROW - 0.06]),
            BETA.at([ship + 0.1, EARTH_ROW - 0.06]),
            C.at([ship + 0.14, EARTH_ROW - 0.06]),
            S_SHIP.at([(ship_earth + 0.2) / 2., SHIP_ROW - 0.06]),
            D_SHIP.at([(ship_earth + moon_ship) / 2., SHIP_ROW + 0.07]),
            RATE.at([0.2, SHIP_ROW - 0.1]),
        ],
    )
}

/// A ship at `x`, pointing right.
fn ship(stage: &mut Stage, x: f32, y: f32) {
    stage.path(
        &[
            [x - 0.03, y - 0.014],
            [x + 0.02, y],
            [x - 0.03, y + 0.014],
            [x - 0.03, y - 0.014],
        ],
        kit::pen::LINE,
        ink::INK,
        0.9,
        0.,
    );
}

/// The way from a body at `a` to one at `b` on row `y`, ruled, with its length written.
fn way(stage: &mut Stage, a: f32, b: f32, y: f32, length: Q<Metre>) {
    stage.line(
        [a, y + 0.04],
        [b, y + 0.04],
        kit::pen::HAIR,
        ink::MUTED,
        0.8,
        0.,
    );
    for x in [a, b] {
        stage.line(
            [x, y + 0.03],
            [x, y + 0.05],
            kit::pen::HAIR,
            ink::MUTED,
            0.8,
            0.,
        );
    }
    stage.tag(
        [(a + b) / 2., y + 0.1],
        format!("{} km", crate::short(length.value() / 1e3)),
        ink::MUTED,
        Anchor::Middle,
    );
}

fn draw(run: &Run, stage: &mut Stage) {
    // Above, as the Earth sees it: the Earth and the Moon still, the ship flying. Below, as the
    // ship sees it: the ship still, the Earth going away behind it at v by the way the ship
    // has measured, the Moon coming toward it at the way's length aboard ahead of the Earth.
    let (earth, moon) = (0.2, at(0.2, MOON.value()));
    kit::ball(stage, [earth, EARTH_ROW], 0.04, ink::COOL, 0.5);
    kit::ball(stage, [moon, EARTH_ROW], 0.015, ink::MUTED, 0.3);
    ship(stage, at(0.2, run.q(S).value()), EARTH_ROW);
    way(stage, earth, moon, EARTH_ROW, MOON);
    stage.tag(
        [0.06, EARTH_ROW - 0.14],
        "from the Earth",
        ink::COOL,
        Anchor::Start,
    );
    let behind = 0.2 - 1.1 * (run.q(S_SHIP).value() / MOON.value()) as f32;
    let ahead = behind + 1.1 * (run.q(D_SHIP).value() / MOON.value()) as f32;
    kit::ball(stage, [behind, SHIP_ROW], 0.04, ink::COOL, 0.5);
    kit::ball(stage, [ahead, SHIP_ROW], 0.015, ink::MUTED, 0.3);
    ship(stage, 0.2, SHIP_ROW);
    way(stage, behind, ahead, SHIP_ROW, run.q(D_SHIP));
    stage.tag(
        [0.06, SHIP_ROW - 0.14],
        "from the ship",
        ink::GOLD,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    Graph::<Pure, Metre>::new(
        Axis::new("ship's speed, share of light's", 0.1, 1.),
        Axis::new("whole way, measured aboard", 0., MOON.value() * 1.05),
    )
    .law(|b| law::contracted(MOON, (LIGHT * b.value()).to()))
    .measured(
        "measured",
        Trace::Dots,
        run.log.iter().map(|[x, b]| (share(*b), metres(*x))),
        ink::COOL,
    )
    .done()
}

pub static LENGTH_CONTRACTION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    pace: |_| 0.4,
    after: Some(after),
    ..Spec::new(length_contraction_form, rows, draw, plot, places)
};

pub const LENGTH_CONTRACTION: crate::Lens = crate::Lens {
    scale: Some(8),
    formula: Some("length-contraction"),
    params: LENGTH_CONTRACTION_PARAMS,
    offer: Some(offered),
    switches: algebra::FROM_PARTS,
    poke: Some("Fly again"),
    ..crate::phys::spine::lens_of("length-contraction", "4E", |_| {
        Box::new(Algebra::new(
            &LENGTH_CONTRACTION_SPEC,
            LENGTH_CONTRACTION_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_ship_measures_the_way_shorter_by_the_root() {
        for beta in [0.3, 0.8, 0.99] {
            let mut m = Algebra::new(&LENGTH_CONTRACTION_SPEC, LENGTH_CONTRACTION_PARAMS);
            m.set(&[beta]);
            for _ in 0..1200 {
                m.step(crate::dt!(1. / 60.));
            }
            // Closed form apart: D′ = D √(1 − β²), D = 384 400 km.
            let law = 3.844e8 * (1. - beta * beta).sqrt();
            let there = m.run.log.last().map_or(0., |q| q[0]);
            assert!((there / law - 1.).abs() < 1e-3, "{beta}: {there} {law}");
            assert!((m.run.q(D_SHIP).value() / law - 1.).abs() < 1e-9);
        }
    }

    #[test]
    fn without_the_slow_clock_a_row_breaks() {
        for part in 0..1 {
            let mut m = Algebra::new(&LENGTH_CONTRACTION_SPEC, LENGTH_CONTRACTION_PARAMS);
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
