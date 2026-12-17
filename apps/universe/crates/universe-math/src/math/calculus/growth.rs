use super::Method;
use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::term_of;
use crate::math::calculus::compounded;
use crate::math::{pure, val};
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, curve,
    ink,
};

const RATE: Slider<Pure> = Slider::new(0, Range::new("rate", 0.1, 2., 0.7).sym("k"));
const STEP: Slider<Pure> = Slider::new(1, Range::new("step", 0.01, 1., 0.02).log().sym("h"));

pub const GROWTH_PARAMS: &[Param] = &[RATE.param, STEP.param];

const Y: Letter<Pure> = Letter::new("y");
const DY_OVER_DT: Letter<Pure> = Letter::new("dy/dt");
const R: Letter<Pure> = Letter::new("r");
const K: Letter<Pure> = Letter::new("k");
const AS_N_GROWS: Letter<Pure> = Letter::new("as n grows");

/// Growth as a form: y = ∫ k·y dt from 1, taken in steps of h, each step multiplying by
/// 1 + k·h. The y in k·y is the growth in proportion to what is there: taken away, the rate
/// is k whatever is there, and the quantity climbs a straight line.
pub fn growth_form() -> Form {
    let b = Build::<Pure>::new();
    let k = b.slider(RATE, K);
    let h = b.slider(STEP, Letter::new("h"));
    let one = b.constant::<Pure>(1., "y₀");
    let [y, there, rate] = feeding(&b, k, one);
    let y = b.named(y, Y);
    b.mark(y, "moved on in small steps", 0., Some("small-step"));
    b.factor(there, "in proportion to what is there");
    b.named(rate, DY_OVER_DT);
    b.named(b.number(1.) + k * h, R);
    // One unit of time in n equal steps multiplies by (1 + k/n)ⁿ; as n grows, its limit, the
    // number e's own law.
    let n = b.name::<Pure>(b.axis::<Pure>(0), "n");
    b.named(compounded(&b, k, n), AS_N_GROWS);
    b.root(y);
    b.finish()
}

/// How long the growth runs before starting again, s.
const SPAN: f64 = 5.;

/// Plain steps of the slider's size; from the start again when the time is up.
fn growth_after(run: &mut Run) {
    run.steps.method = Method::Euler;
    run.steps.h = crate::Step::new(run.slider(STEP).value().max(1e-3)).unwrap_or(run.steps.h);
    if run.t() > SPAN {
        run.restart();
    }
}

/// When the quantity first reached twice its start, read off its steps.
fn doubled(run: &Run) -> Option<f64> {
    run.steps.trace().windows(2).find_map(|w| match w {
        [a, b] if a[1] < 2. && b[1] >= 2. => {
            Some(a[0] + (2. - a[1]) / (b[1] - a[1]).max(1e-300) * (b[0] - a[0]))
        }
        _ => None,
    })
}

fn growth_law(run: &Run, t: f64) -> f64 {
    (run.slider(RATE).value() * t).exp()
}

fn growth_rows(run: &Run) -> Vec<Observable> {
    let r = run.get("r");
    let steps = (run.t() / run.steps.h.s()).round().max(0.) as u32;
    let t = run.t();
    let mut out = vec![
        Row::new("quantity", run.q(Y))
            .against(pure(growth_law(run, t)))
            .row(),
        Row::new("time", pure(t)).row(),
        Row::new("each step multiplies by", run.q(R)).row(),
        // The steps so far, each times r: the geometric sequence's own law, against rᵐ.
        Row::new("y by its steps, rᵐ", pure(term_of(1., r, steps)))
            .against(pure(r.powf(f64::from(steps))))
            .row(),
        Row::new(
            "y at t = 1 in ever more steps",
            pure(val(run, "as n grows")),
        )
        .against(pure(growth_law(run, 1.)))
        .row(),
    ];
    // Not doubled yet: not by now, judged once the law's doubling time has passed.
    let law = pure(std::f64::consts::LN_2 / run.slider(RATE).value());
    out.push(match doubled(run) {
        Some(d) => Row::new("doubled after", pure(d)).against(law).row(),
        None => Row::new("doubled after", pure(t))
            .against(law)
            .row()
            .not_by(),
    });
    out
}

/// The picture's place of (t, y).
fn growth_at(run: &Run, t: f64, y: f64) -> [f32; 2] {
    let top = growth_law(run, SPAN).max(2.);
    Frame::in_box([0.15, 0.12], [1.45, 0.9], (0., SPAN), (0., top)).at([t, y.min(1.2 * top)])
}

fn growth_draw(run: &Run, stage: &mut Stage) {
    // The steps as a staircase, the law's curve over them.
    let at = |t: f64, y: f64| growth_at(run, t, y);
    let pts = run.steps.trace();
    for w in pts.windows(2) {
        if let [a, b] = w {
            stage.line(at(a[0], a[1]), at(b[0], a[1]), 0.003, ink::VIOLET, 0.9, 0.3);
            stage.line(at(b[0], a[1]), at(b[0], b[1]), 0.003, ink::VIOLET, 0.9, 0.3);
        }
    }
    let law: Vec<[f32; 2]> = (0..=60)
        .map(|i| {
            let t = SPAN * f64::from(i) / 60.;
            at(t, growth_law(run, t))
        })
        .collect();
    stage.path(&law, 0.002, ink::INK, 0.8, 0.1);
    stage.line(at(0., 0.), at(SPAN, 0.), 0.002, ink::WALL, 1., 0.);
    if let Some(p) = pts.last() {
        stage.disc(at(p[0], p[1]), 0.012, ink::VIOLET, 1., 1.);
    }
    stage.tag(
        [0.15, 0.07],
        format!(
            "steps of {} s, each times {}",
            crate::short(run.steps.h.s()),
            crate::short(run.get("r"))
        ),
        ink::MUTED,
        Anchor::Start,
    );
}

fn growth_plot(run: &Run) -> Plot {
    let law = curve(0., SPAN, 80, |t| growth_law(run, t));
    Plot {
        x: Axis::new("time", 0., SPAN),
        y: Axis::fit("quantity", law.iter().map(|p| p[1])),
        series: vec![
            Series::measured("steps", Trace::Line, run.steps.trace(), ink::VIOLET),
            Series::theory("the curve", Trace::Line, law),
        ],
    }
}

/// The quantity at the newest step, its rate just ahead, the ratio on the step before.
fn growth_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (t, y) = (run.t(), run.get("y"));
    let p = growth_at(run, t, y);
    algebra::places(
        run,
        &[
            Y.at(p),
            DY_OVER_DT.at([p[0] + 0.04, p[1] - 0.04]),
            R.at([p[0] - 0.04, p[1] + 0.03]),
            K.at([0.15, 0.85]),
            AS_N_GROWS.at(growth_at(run, 1., growth_law(run, 1.))),
        ],
    )
}

pub static GROWTH_SPEC: Spec = Spec {
    h: crate::step!(0.02),
    after: Some(growth_after),
    ..Spec::new(
        growth_form,
        growth_rows,
        growth_draw,
        growth_plot,
        growth_places,
    )
};

pub const GROWTH: Lens = Lens {
    formula: Some("exponential-growth"),
    params: GROWTH_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("From the start"),
    ..crate::math::spine::lens_of("growth", |_| {
        Box::new(Algebra::new(&GROWTH_SPEC, GROWTH_PARAMS))
    })
};

/// A quantity from `y0` fed at k·y, in proportion to what is there: (y, y as it feeds back,
/// its rate).
fn feeding<'b>(b: &'b Build<Pure>, k: N<'b, One>, y0: N<'b, One>) -> [N<'b, One>; 3] {
    let y = b.integral::<Pure>(Some(y0));
    let there = b.scaled(y, &[]);
    let rate = k * there;
    b.feed(y, rate);
    [y, there, rate]
}

/// Growth's own law stepped, as a part of another lens's form: a quantity from `y0` growing at
/// k·y, in proportion to what is there, marked there as this lens.
pub fn growing<'b>(b: &'b Build<Pure>, k: N<'b, One>, y0: N<'b, One>) -> N<'b, One> {
    b.part("growth", "growing in proportion to itself", 0., || {
        let [y, ..] = feeding(b, k, y0);
        y
    })
}

static LAW: crate::law::Law = crate::law::Law::new("growth");

/// Growth's own law, as a law called: y₀·e^(k·t), what y′ = k·y grows to from `y0` in a
/// time `t`.
pub fn grow(y0: f64, k: f64, t: f64) -> f64 {
    LAW.gives(y0 * crate::math::functions::exp(k * t))
}

/// Growth's own law, as a part of another lens's form: y₀·e^(k·t) of a quantity of any
/// unit, the rate `k` times the time `t` a pure number, marked there as this lens.
pub fn grown_in<'b, T, D, R, S>(
    b: &'b crate::algebra::Build<T>,
    y0: crate::algebra::N<'b, D>,
    k: crate::algebra::N<'b, R>,
    t: crate::algebra::N<'b, S>,
) -> crate::algebra::N<'b, D>
where
    T: crate::units::Unit,
    D: crate::units::Dimension + crate::units::Times<crate::units::One, Out = D>,
    R: crate::units::Times<S, Out = crate::units::One>,
{
    b.part("growth", "grown", 0., || {
        y0 * crate::math::functions::exp_of(b, k * t)
    })
}

/// [`grown_in`], [`grown_on`] and [`growing`], called once each ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    grown_in(&b, b.number(1.), b.number(0.5), b.number(2.));
    grown_on(&b, b.number(1.), b.number(-0.5));
    growing(&b, b.number(0.5), b.number(1.));
    b.finish()
}

/// Growth's own law in the form's own time, as a part of another lens's form: y₀·e^(rate·t),
/// t the form's time and `rate` per that time (a negative rate dying), marked there as this
/// lens.
pub fn grown_on<'b, T, D, R>(
    b: &'b crate::algebra::Build<T>,
    y0: crate::algebra::N<'b, D>,
    rate: crate::algebra::N<'b, R>,
) -> crate::algebra::N<'b, D>
where
    T: crate::units::Unit,
    D: crate::units::Dimension + crate::units::Times<crate::units::One, Out = D>,
    R: crate::units::Times<T::D, Out = crate::units::One>,
{
    b.part("growth", "grown", 0., || {
        y0 * crate::math::functions::exp_of(b, rate * b.t())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;
    #[test]
    fn the_formed_steps_come_to_the_exponential_and_without_proportion_climb_a_line() {
        let mut g = Algebra::new(&GROWTH_SPEC, GROWTH_PARAMS);
        g.set(&[0.7, 0.01]);
        for _ in 0..180 {
            g.step(crate::dt!(1. / 60.));
        }
        let t = g.run.t();
        assert!((g.run.get("y") / (0.7 * t).exp() - 1.).abs() < 0.02);
        let d = doubled(&g.run).unwrap_or(f64::NAN);
        assert!(
            (d / (std::f64::consts::LN_2 / 0.7) - 1.).abs() < 0.02,
            "{d}"
        );
        // One unit of time in ever more steps comes to e^k, worked out apart.
        for k in [0.1, 0.7, 2.] {
            g.set(&[k, 0.01]);
            let v = g
                .observables()
                .iter()
                .find(|o| o.name() == "y at t = 1 in ever more steps")
                .map_or(f64::NAN, |o| o.value());
            assert!((v / k.exp() - 1.).abs() < 1e-5, "{k}: {v}");
        }
        g.set(&[0.7, 0.01]);
        g.switch(1, false);
        for _ in 0..180 {
            g.step(crate::dt!(1. / 60.));
        }
        let t = g.run.t();
        assert!(
            (g.run.get("y") - (1. + 0.7 * t)).abs() < 0.02,
            "{}",
            g.run.get("y")
        );
    }
}
