//! A ball dropped from a height, made of its formulas: its height y = ∫v dt from h, its speed
//! v = ∫−g dt. Beside it the one time the height and the pull can make: √(g·h) is a speed,
//! and the height over it a time; whatever the height and the pull, the fall takes the same
//! number of those.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::{fraction, fraction_in, square_root};
use crate::phys::kinematics::measure::{crossing, kept, logged, time};
use crate::phys::kinematics::quantity_of;
use crate::phys::letters::{DOWN, G, H, V, Y};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const HEIGHT: Slider<Metre> = Slider::new(0, Range::new("height", 0.5, 10., 2.));
const PULL: Slider<MetrePerSecondSquared> =
    Slider::new(1, Range::new("gravity's pull", 1.6, 25., 9.8));

pub const DIMENSIONS_PARAMS: &[Param] = &[HEIGHT.param, PULL.param];

const C: Letter<MetrePerSecond> = Letter::new("√(g·h)");
const TAU: Letter<Second> = Letter::new("h/√(g·h)");
const TF: Letter<Second> = Letter::new("√2·h/√(g·h)");

/// The time a length and a speed make: the length over the speed, by fractions' own law.
fn over_speed<'b, T: Unit>(
    b: &'b Build<T>,
    length: N<'b, <Metre as Unit>::D>,
    speed: N<'b, <MetrePerSecond as Unit>::D>,
) -> N<'b, <Second as Unit>::D> {
    fraction_in(b, length, speed)
}

/// Dimensions' own law, as a part of another lens's form: the one time a length and a speed
/// can make, the length over the speed, marked there as this lens.
pub fn time_scale<'b, T: Unit>(
    b: &'b Build<T>,
    length: N<'b, <Metre as Unit>::D>,
    speed: N<'b, <MetrePerSecond as Unit>::D>,
) -> N<'b, <Second as Unit>::D> {
    b.part("dimensions", "a length over a speed: a time", 0., || {
        over_speed(b, length, speed)
    })
}

static LAW: crate::law::Law = crate::law::Law::new("dimensions");

/// Dimensions' own law, as a law called: the time a length and a speed make, the length over
/// the speed.
pub fn time_scale_of(length: Q<Metre>, speed: Q<MetrePerSecond>) -> Q<Second> {
    LAW.gives(fraction(length, speed).to())
}

/// [`time_scale`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let l = b.constant::<Metre>(2., "l");
    time_scale(&b, l, b.constant::<MetrePerSecond>(4., "v"));
    b.finish()
}

/// y = ∫v dt from h, v = ∫−g dt; √(g·h) by the root's own law, h/√(g·h), and the fall's
/// time as √2 of that unit, by the quantity's own law.
pub fn dimensions_form() -> Form {
    let b = Build::<Second>::new();
    let h = b.slider(HEIGHT, H);
    let g = b.slider(PULL, G);
    let y = b.named(b.integral::<Metre>(Some(h)), Y);
    let v = b.integral_as(V);
    let down = b.named(-g, DOWN);
    b.feed(v, down);
    b.feed(y, v);
    let c = b.named(square_root(&b, b.mul(g, h)), C);
    let tau = b.named(over_speed(&b, h, c), TAU);
    b.named(quantity_of(&b, b.number(ROOT_TWO.value()), tau), TF);
    b.root(y);
    b.finish()
}

/// When the ball last reached the ground, from the heights kept.
fn landed(run: &Run) -> Option<Q<Second>> {
    crossing(&kept::<Second, Metre>(run, Y), Q::new(0.), false)
}

/// After a landing, a second on the ground, then dropped again; each fall kept by its height.
fn after(run: &mut Run) {
    if let Some(t) = landed(run) {
        let h = run.q(H);
        run.log.retain(|p| p[0] != h.value());
        run.log.push([h.value(), t.value()]);
        if time::<Second>(run) > t + AFTER {
            run.restart();
        }
    }
}

/// How long the ball lies on the ground before it is dropped again.
const AFTER: Q<Second> = Q::new(1.);

/// The last fall's time from this height, before a landing the one before; none before the
/// first landing from it.
fn fall_time(run: &Run) -> Option<Q<Second>> {
    let h = run.q(H);
    landed(run).or_else(|| {
        logged::<Metre, Second>(run)
            .into_iter()
            .rev()
            .find(|(at, _)| *at == h)
            .map(|(_, t)| t)
    })
}

/// The number the dimensions cannot give: √2, from y = h − ½gt².
const ROOT_TWO: Q<Pure> = Q::new(std::f64::consts::SQRT_2);

fn rows(run: &Run) -> Vec<Observable> {
    let tau = run.q(TAU);
    let mut out = vec![Row::new("h/√(g·h)", tau).row()];
    if let Some(t) = fall_time(run) {
        let share: Q<Pure> = (t / tau).to();
        out.insert(0, Row::new("time to fall", t).row());
        out.push(
            Row::new("fall time over h/√(g·h)", share)
                .against(ROOT_TWO)
                .row(),
        );
        // √2 units of h/√(g·h), against the fall as the run timed it.
        out.push(Row::new("√2 of h/√(g·h)", run.q(TF)).against(t).row());
    }
    // With the root taken away there is no speed to divide by: no time to show.
    out.retain(|o| o.value().is_finite());
    out
}

/// The ground's height on the stage and stage units a metre.
fn scale(run: &Run) -> f32 {
    0.7 / run.q(H).value().max(0.5) as f32
}
const GROUND: f32 = 0.86;
const X: f32 = 0.55;

fn draw(run: &Run, stage: &mut Stage) {
    let k = scale(run);
    let (h, y) = (run.q(H).value() as f32, run.q(Y).value().max(0.) as f32);
    kit::support(stage, [0.2, GROUND], [0.9, GROUND], 1.);
    // A ruler of the height, every metre (every tenth below two).
    let step = if h > 2. { 1. } else { 0.1 };
    let n = (h / step).round() as usize;
    for i in 0..=n.min(100) {
        let m = i as f32 * step;
        let at = GROUND - m * k;
        let long = i % if step < 1. { 5 } else { 1 } == 0;
        stage.line(
            [0.3, at],
            [if long { 0.34 } else { 0.32 }, at],
            kit::pen::HAIR,
            ink::MUTED,
            1.,
            0.,
        );
        if long {
            stage.tag(
                [0.28, at + 0.01],
                format!("{} m", crate::short(f64::from(m))),
                ink::DIM,
                Anchor::End,
            );
        }
    }
    stage.line(
        [X - 0.06, GROUND - h * k],
        [X + 0.06, GROUND - h * k],
        kit::pen::FINE,
        ink::MUTED,
        0.8,
        0.,
    );
    kit::ball(stage, [X, GROUND - y * k - 0.02], 0.02, ink::COOL, 0.3);
    stage.tag(
        [X + 0.12, 0.2],
        format!(
            "√(g·h) = {} m/s, h/√(g·h) = {} s",
            crate::short(run.q(C).value()),
            crate::short(run.q(TAU).value())
        ),
        ink::MUTED,
        Anchor::Start,
    );
}

/// Each fall's time against √(h/g): one line through them all.
fn plot(run: &Run) -> Plot {
    let g = run.q(G);
    let most = (HEIGHT.max() / PULL.min()).sqrt().to::<Second>().value();
    Graph::<Second, Second>::new(
        Axis::new("h/√(g·h)", 0., most),
        Axis::new("time to fall", 0., most * 1.5),
    )
    .law(|tau| tau * std::f64::consts::SQRT_2)
    .measured(
        "falls",
        Trace::Dots,
        logged::<Metre, Second>(run)
            .into_iter()
            .map(|(h, t)| ((h / g).sqrt().to(), t)),
        ink::COOL,
    )
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let k = scale(run);
    let (h, y) = (run.q(H).value() as f32, run.q(Y).value().max(0.) as f32);
    algebra::places(
        run,
        &[
            H.at([X - 0.06, GROUND - h * k]),
            Y.at([X, GROUND - y * k]),
            V.at([X + 0.04, GROUND - y * k]),
            DOWN.at([X, GROUND - y * k + 0.05]),
            G.at([X + 0.04, GROUND - y * k + 0.08]),
            C.at([X + 0.25, 0.2]),
            TAU.at([X + 0.45, 0.2]),
            TF.at([X + 0.45, 0.3]),
        ],
    )
}

pub static DIMENSIONS_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(dimensions_form, rows, draw, plot, places)
};

pub const DIMENSIONS: crate::Lens = crate::Lens {
    scale: Some(0),
    params: DIMENSIONS_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Drop it again"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("dimensions", "4A", |_| {
        Box::new(Algebra::new(&DIMENSIONS_SPEC, DIMENSIONS_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn dropped(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&DIMENSIONS_SPEC, DIMENSIONS_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..240 {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    fn share(m: &Algebra) -> f64 {
        rows(&m.run).get(2).map_or(0., |r| r.value())
    }

    #[test]
    fn every_fall_takes_root_two_of_the_time_the_dimensions_make() {
        // From y = h − ½gt² = 0: t = √(2h/g), worked here.
        for (h, g) in [(2., 9.8), (8., 1.6), (0.5, 25.)] {
            let m = dropped(&[h, g], None);
            let t = fall_time(&m.run).map_or(0., Q::value);
            let law: f64 = (2. * h / g).sqrt();
            assert!((t / law - 1.).abs() < 1e-3, "{h} {g}: {t} {law}");
            assert!((share(&m) - 2f64.sqrt()).abs() < 2e-3);
        }
    }

    #[test]
    fn without_the_root_the_share_is_lost_and_without_the_quantity_the_time() {
        // The parts in the order made: the root, the quotient h/√(g·h), the quantity.
        let s = share(&dropped(&[2., 9.8], Some(0)));
        assert!(s.is_nan() || (s - 2f64.sqrt()).abs() >= 0.3, "{s}");
        let m = dropped(&[2., 9.8], Some(2));
        let t = fall_time(&m.run).map_or(0., Q::value);
        assert!((m.run.q(TF).value() - t).abs() > 0.3, "{t}");
    }

    /// Before its first landing the ball has no fall time: dropped 2 m under 9.8 m/s² it
    /// lands at √(2·2/9.8) = 0.639 s; at 0.3 s no row reads a time to fall of 0.
    #[test]
    fn before_it_lands_no_fall_time_is_shown() {
        let mut m = Algebra::new(&DIMENSIONS_SPEC, DIMENSIONS_PARAMS);
        for _ in 0..18 {
            m.step(crate::dt!(1. / 60.));
        }
        let rows = m.observables();
        assert!(
            !rows
                .iter()
                .any(|o| o.name() == "time to fall" || o.name() == "fall time over h/√(g·h)"),
            "{rows:?}"
        );
    }
}
