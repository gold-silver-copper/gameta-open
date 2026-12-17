//! A rod laid along a ruler, made of its formulas: how many units fit along it is its length
//! over the unit, n = L/u, and that count times the unit gives the length back, n·u.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::{ratio_of, shift, times_in};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

const LENGTH: Slider<Metre> = Slider::new(0, Range::new("rod's length", 0.1, 1.5, 0.8));
const UNIT: Slider<Metre> = Slider::new(1, Range::new("unit's size", 0.02, 0.5, 0.1));

pub const QUANTITIES_PARAMS: &[Param] = &[LENGTH.param, UNIT.param];

const L: Letter<Metre> = Letter::new("L");
const U: Letter<Metre> = Letter::new("u");
const N: Letter<Pure> = Letter::new("n");
const BACK: Letter<Metre> = Letter::new("n·u");

/// A quantity: the number `n` times the unit `unit`, by multiplication's own law.
fn times_unit<'b, T: Unit, D: Dimension>(b: &'b Build<T>, n: N<'b, One>, unit: N<'b, D>) -> N<'b, D>
where
    One: Times<D, Out = D>,
{
    times_in(b, n, unit)
}

/// A quantity's own law, as a part of another lens's form: the number `n` times the unit
/// `unit`, marked there as this lens.
pub fn quantity_of<'b, T: Unit, D: Dimension>(
    b: &'b Build<T>,
    n: N<'b, One>,
    unit: N<'b, D>,
) -> N<'b, D>
where
    One: Times<D, Out = D>,
{
    b.part("quantities", "a number times a unit", 0., || {
        times_unit(b, n, unit)
    })
}

static LAW: crate::law::Law = crate::law::Law::new("quantities");

/// A quantity's own law, as a law called: the number `n` times the unit `unit`.
pub fn quantity(n: f64, unit: f64) -> f64 {
    LAW.gives(n * unit)
}

/// [`quantity_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    quantity_of(&b, b.number(3.), b.constant::<Metre>(0.1, "u"));
    b.finish()
}

/// n = L/u, by the ratio's own law, and n·u.
pub fn quantities_form() -> Form {
    let b = Build::<Second>::new();
    let l = b.slider(LENGTH, L);
    let u = b.slider(UNIT, U);
    let n = b.named(ratio_of(&b, l, u), N);
    let back = b.named(times_unit(&b, n, u), BACK);
    b.root(back);
    b.finish()
}

fn rows(run: &Run) -> Vec<Observable> {
    let (l, u) = (run.q(L), run.q(U));
    let centimetre: Q<Centimetre> = Q::new(1.);
    vec![
        Row::new("units along the rod", run.q(N))
            .against((l / u).to())
            .row(),
        Row::new("count times unit", run.q(BACK)).against(l).row(),
        // Its metres' point moved two places, by decimals' own law.
        Row::new("the rod in centimetres", centimetre * shift(l.value(), 2))
            .against(l.to::<Centimetre>())
            .row(),
    ]
}

/// The stage's left end of the rod and stage units a metre.
const LEFT: f32 = 0.1;
const SCALE: f32 = 0.9;

fn draw(run: &Run, stage: &mut Stage) {
    let (l, u, n) = (run.q(L).value(), run.q(U).value(), run.q(N).value());
    let x = |m: f64| LEFT + m as f32 * SCALE;
    // The rod.
    kit::block(stage, [x(0.), 0.36], [x(l), 0.44], ink::WARM, 0.);
    // The ruler: a tick at every whole unit, numbered, to the rod's end and one past.
    stage.line(
        [x(0.), 0.52],
        [x(1.6), 0.52],
        kit::pen::LINE,
        ink::MUTED,
        1.,
        0.,
    );
    let whole = (1.6 / u).floor() as usize;
    for k in 0..=whole.min(80) {
        let at = x(k as f64 * u);
        stage.line([at, 0.52], [at, 0.56], kit::pen::FINE, ink::MUTED, 1., 0.);
        if whole <= 20 || k % 5 == 0 {
            stage.tag([at, 0.6], format!("{k}"), ink::DIM, Anchor::Middle);
        }
    }
    // The units laid along the rod, one after another, as many as the count says.
    let shown = n.max(0.);
    let full = shown.floor() as usize;
    for k in 0..full.min(80) {
        let (a, b) = (x(k as f64 * u), x((k + 1) as f64 * u));
        stage.rect([a + 0.002, 0.28], [b - 0.002, 0.32], 0., ink::COOL, 0.8, 0.);
    }
    let rest = shown - full as f64;
    if rest > 1e-6 && full < 80 {
        let a = x(full as f64 * u);
        stage.rect(
            [a + 0.002, 0.28],
            [x((full as f64 + rest) * u), 0.32],
            0.,
            ink::COOL,
            0.4,
            0.,
        );
    }
    stage.tag(
        [x(0.), 0.24],
        format!("{} units of {} m", crate::short(n), crate::short(u)),
        ink::COOL,
        Anchor::Start,
    );
    stage.tag(
        [x(0.), 0.72],
        format!("L = {} m", crate::short(l)),
        ink::WARM,
        Anchor::Start,
    );
}

/// The count against the unit's size: fewer units of a bigger one, the same rod.
fn plot(run: &Run) -> Plot {
    let l = run.q(L);
    let top = (LENGTH.max() / UNIT.min()).to::<Pure>().value();
    Graph::<Metre, Pure>::new(
        Axis::new("unit's size", UNIT.min().value(), UNIT.max().value()),
        Axis::new("units along the rod", 0., top),
    )
    .law(|u| (l / u.max(UNIT.min())).to())
    .now((run.q(U), run.q(N)), ink::COOL)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (l, u) = (run.q(L).value() as f32, run.q(U).value() as f32);
    algebra::places(
        run,
        &[
            L.at([LEFT + l * SCALE, 0.4]),
            U.at([LEFT + u * SCALE / 2., 0.54]),
            N.at([LEFT + l * SCALE / 2., 0.3]),
            BACK.at([LEFT + l * SCALE, 0.3]),
        ],
    )
}

pub static QUANTITIES_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(quantities_form, rows, draw, plot, places)
};

pub const QUANTITIES: crate::Lens = crate::Lens {
    scale: Some(0),
    params: QUANTITIES_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("quantities", "4A", |_| {
        Box::new(Algebra::new(&QUANTITIES_SPEC, QUANTITIES_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn rod(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&QUANTITIES_SPEC, QUANTITIES_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        m.step(crate::dt!(0.1));
        m
    }

    #[test]
    fn a_rod_of_0_8_m_is_eight_tenths_of_a_metre_and_80_cm() {
        let m = rod(&[0.8, 0.1], None);
        assert!((m.run.q(N).value() - 8.).abs() < 1e-12);
        assert!((m.run.q(BACK).value() - 0.8).abs() < 1e-12);
        let m = rod(&[1.2, 0.03], None);
        assert!((m.run.q(N).value() - 40.).abs() < 1e-9);
        assert!((m.run.q(L).to::<Centimetre>().value() - 120.).abs() < 1e-9);
    }

    #[test]
    fn without_the_ratio_the_rod_is_not_given_back() {
        let ratio = rod(&[0.8, 0.1], Some(0));
        assert!((ratio.run.q(N).value() - 1.).abs() < 1e-12);
        assert!((ratio.run.q(BACK).value() - 0.1).abs() < 1e-12);
    }
}
