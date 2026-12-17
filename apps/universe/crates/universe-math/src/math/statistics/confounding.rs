//! A third thing behind two others: on hot days (Z, half of them) both X and Y are likelier,
//! by k each. Across all days X and Y go together, a covariance and a regression slope; yet
//! on the hot days alone, and on the cold, Y comes as often with X as without it.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::probability::ensemble::{again_at, count_rounds};
use crate::math::probability::{chance_given, covariance_of, thrown};
use crate::math::pure;
use crate::math::statistics::regression_line_of;
use crate::units::Pure;
use crate::units::count::Days;
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const Z: Letter<Pure> = Letter::new("Z");
const X: Letter<Pure> = Letter::new("X");
const Y: Letter<Pure> = Letter::new("Y");
const K: Letter<Pure> = Letter::new("k");

const DRIVE: Slider<Pure> = Slider::new(
    0,
    Range::new("how much Z raises both chances", 0., 0.6, 0.4).sym("k"),
);
const DAYS: Slider<Days> = Slider::new(1, Range::new("days a round", 100., 800., 400.).whole());

pub const CONF_PARAMS: &[Param] = &[DRIVE.param, DAYS.param];
/// The time between rounds, s.
const CONF_TICK: f64 = 0.25;
/// The rounds before all start again.
const CONF_ROUNDS: f64 = 120.;
/// X's and Y's chances on a cold day.
const X_COLD: f64 = 0.2;
const Y_COLD: f64 = 0.1;

const Y_GIVEN_X: Letter<Pure> = Letter::new("P(Y | X)");
const Y_GIVEN_NOT_X: Letter<Pure> = Letter::new("P(Y | not X)");
const Y_GIVEN_X_HOT: Letter<Pure> = Letter::new("P(Y | X, Z)");
const Y_GIVEN_NOT_X_HOT: Letter<Pure> = Letter::new("P(Y | not X, Z)");
const COV: Letter<Pure> = Letter::new("cov(X, Y)");
const SLOPE: Letter<Pure> = Letter::new("slope of Y on X");

/// One day's formulas, run as an ensemble of days each round: hot, Z, by a coin of ½; X by a
/// throw of chance 0.2 + k·Z, Y by another of chance 0.1 + k·Z, X and Y not touching. Over
/// every day so far: Y's chance given X and given not X; the same on the hot days alone; the
/// covariance of X and Y, and the regression line's slope of Y on X.
pub fn conf_form() -> Form {
    let b = Build::<Pure>::new();
    let k = b.slider(DRIVE, K);
    b.many(400, crate::step!(CONF_TICK));
    let who = b.site();
    let one = b.number(1.);
    let (u, v, w) = (
        thrown(&b, Some(who), "U"),
        thrown(&b, Some(who), "V"),
        thrown(&b, Some(who), "W"),
    );
    b.join(v, u);
    b.join(w, u);
    for d in [u, v, w] {
        b.hush(d);
    }
    let hot = b.named(b.less(u, b.number(0.5)), Z);
    let x = b.named(b.less(v, b.number(X_COLD) + k * hot), X);
    let y = b.named(b.less(w, b.number(Y_COLD) + k * hot), Y);
    let not_x = one - x;
    let rounds = count_rounds(&b);
    let given = b.named(chance_given(&b, y, x), Y_GIVEN_X);
    let parts = [
        b.named(chance_given(&b, y, not_x), Y_GIVEN_NOT_X),
        b.named(chance_given(&b, y, x * hot), Y_GIVEN_X_HOT),
        b.named(chance_given(&b, y, not_x * hot), Y_GIVEN_NOT_X_HOT),
    ];
    for p in parts {
        b.join(p, given);
    }
    b.named(covariance_of(&b, x, y), COV);
    let (slope, intercept) = regression_line_of(&b, x, y, rounds);
    b.named(slope, SLOPE);
    // Read as a row: no card of its own.
    b.hush(b.name::<Pure>(intercept, "the line at X = 0"));
    b.root(given);
    b.finish()
}

fn conf_after(run: &mut Run) {
    run.resize(run.get_param(1).round().max(2.) as usize);
    again_at(run, "rounds", CONF_ROUNDS);
}

/// The laws, half the days hot: P(X) = 0.2 + k/2; Y given X mixes the two kinds of day by
/// how often each brings X; given Z it is Y's chance on that day, whatever X; the
/// covariance is ¼·k·k, and the slope it over X's variance.
pub fn conf_law(k: f64) -> [f64; 6] {
    let (x0, x1, y0, y1) = (X_COLD, X_COLD + k, Y_COLD, Y_COLD + k);
    let px = (x0 + x1) / 2.;
    let y_x = (x0 * y0 + x1 * y1) / (x0 + x1);
    let y_not_x = ((1. - x0) * y0 + (1. - x1) * y1) / ((1. - x0) + (1. - x1));
    let cov = 0.25 * (x1 - x0) * (y1 - y0);
    [y_x, y_not_x, y1, y1, cov, cov / (px * (1. - px))]
}

fn conf_rows(run: &Run) -> Vec<Observable> {
    let k = run.get_param(0);
    let law = conf_law(k);
    let days = (run.get("rounds") * run.members() as f64).max(1.);
    let (x0, x1) = (X_COLD, X_COLD + k);
    let px = (x0 + x1) / 2.;
    let share = |p: f64, of: f64| (p * (1. - p) / of.max(1.)).sqrt();
    // The covariance and slope of two coins: spread about √(P(X)P(not X)P(Y)P(not Y)/N).
    let py = (Y_COLD * 2. + k) / 2.;
    let cov_sd = (px * (1. - px) * py * (1. - py) / days).sqrt();
    vec![
        Row::new("Y given X", run.q(Y_GIVEN_X))
            .against(pure(law[0]))
            .spread(pure(share(law[0], days * px)))
            .row(),
        Row::new("Y given not X", run.q(Y_GIVEN_NOT_X))
            .against(pure(law[1]))
            .spread(pure(share(law[1], days * (1. - px))))
            .row(),
        Row::new("Y given X, on hot days", run.q(Y_GIVEN_X_HOT))
            .against(pure(law[2]))
            .spread(pure(share(law[2], days * x1 / 2.)))
            .row(),
        Row::new("Y given not X, on hot days", run.q(Y_GIVEN_NOT_X_HOT))
            .against(pure(law[3]))
            .spread(pure(share(law[3], days * (1. - x1) / 2.)))
            .row(),
        Row::new("covariance of X and Y", run.q(COV))
            .against(pure(law[4]))
            .spread(pure(cov_sd))
            .row(),
        Row::new("slope of Y on X", run.q(SLOPE))
            .against(pure(law[5]))
            .spread(pure(cov_sd / (px * (1. - px))))
            .row(),
        // X is 0 or 1: the line at X = 0 is Y's chance given not X.
        Row::new(
            "the regression line at X = 0",
            run.q(Letter::<Pure>::new("the line at X = 0")),
        )
        .against(pure(law[1]))
        .spread(pure(share(law[1], days * (1. - px))))
        .row(),
        Count::new("days", days.round() as u64, "days").row(),
    ]
}

/// Four bars: Y's chance given X and given not X, over all days and over the hot days.
const BARS: ([f32; 2], f32, f32) = ([0.2, 0.85], 0.6, 0.22);

fn conf_draw(run: &Run, stage: &mut Stage) {
    let ([x0, base], tall, w) = BARS;
    let bars = [
        ("all days, X", Y_GIVEN_X, ink::HOT),
        ("all days, not X", Y_GIVEN_NOT_X, ink::COOL),
        ("hot days, X", Y_GIVEN_X_HOT, ink::HOT),
        ("hot days, not X", Y_GIVEN_NOT_X_HOT, ink::COOL),
    ];
    for (i, (name, letter, c)) in bars.into_iter().enumerate() {
        let x = x0 + i as f32 * (w + 0.06) + if i >= 2 { 0.08 } else { 0. };
        let h = tall * run.get(letter.name).clamp(0., 1.) as f32;
        stage.rect([x, base - tall], [x + w, base], 0.002, c, 0.12, 0.);
        stage.rect([x, base - h], [x + w, base], 0., c, 0.7, 0.2);
        stage.tag([x + w / 2., base + 0.05], name, ink::MUTED, Anchor::Middle);
    }
    stage.tag(
        [x0, 0.08],
        "the chance of Y: with X and without, over all days and the hot days",
        ink::MUTED,
        Anchor::Start,
    );
}

fn conf_plot(run: &Run) -> Plot {
    Plot {
        x: Axis::new("how much Z raises both chances", 0., 0.6),
        y: Axis::new("slope of Y on X", 0., 1.),
        series: vec![
            Series::measured(
                "days",
                Trace::Dots,
                vec![[run.get_param(0), run.get(SLOPE.name)]],
                ink::HOT,
            ),
            Series::law("through Z alone", 0., 0.6, 40, |k| conf_law(k)[5]),
        ],
    }
}

fn conf_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ([x0, base], tall, w) = BARS;
    let col = |i: usize| x0 + i as f32 * (w + 0.06) + if i >= 2 { 0.08 } else { 0. } + w / 2.;
    algebra::places(
        run,
        &[
            Y_GIVEN_X.at([col(0), base - tall - 0.04]),
            Y_GIVEN_NOT_X.at([col(1), base - tall - 0.04]),
            Y_GIVEN_X_HOT.at([col(2), base - tall - 0.04]),
            Y_GIVEN_NOT_X_HOT.at([col(3), base - tall - 0.04]),
            Z.at([1.4, 0.2]),
            X.at([1.4, 0.3]),
            Y.at([1.4, 0.4]),
            COV.at([1.4, 0.55]),
            SLOPE.at([1.4, 0.65]),
            K.at([1.4, 0.75]),
        ],
    )
}

pub static CONF_SPEC: Spec = Spec {
    after: Some(conf_after),
    ..Spec::new(conf_form, conf_rows, conf_draw, conf_plot, conf_places)
};

pub const CONFOUNDING: Lens = Lens {
    params: CONF_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("confounding", |seed| {
        Box::new(Algebra::seeded(&CONF_SPEC, CONF_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// The days are counted in days.
    #[test]
    fn the_days_are_counted_in_days() {
        let m = Algebra::seeded(&CONF_SPEC, CONF_PARAMS, 1);
        let days = conf_rows(&m.run).into_iter().find(|o| o.name() == "days");
        assert_eq!(
            days.map(|o| o.measure()),
            Some(crate::units::Measure::word("days"))
        );
        let slider = CONF_PARAMS.get(1).map(|p| p.measure());
        assert_eq!(slider, Some(crate::units::measure::<Days>()));
    }

    #[test]
    fn x_and_y_go_together_through_z_and_not_given_it() {
        for (k, drive) in [0.4, 0., 0.6].into_iter().enumerate() {
            let mut m = Algebra::seeded(&CONF_SPEC, CONF_PARAMS, 101 + k as u64);
            m.set(&[drive, 400.]);
            m.run.step(crate::dt!(60. * CONF_TICK + 1e-9));
            for o in conf_rows(&m.run) {
                if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                    assert!(
                        (o.value() - p).abs() < 4. * sd,
                        "{drive} {}: {} vs {p}",
                        o.name(),
                        o.value()
                    );
                }
            }
        }
    }
}
