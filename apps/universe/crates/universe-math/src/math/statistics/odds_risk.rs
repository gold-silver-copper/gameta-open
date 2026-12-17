//! People exposed to something or not, and an outcome each may meet: the chance of the
//! outcome in each group, counted as a chance given the group; the relative risk, the one
//! chance over the other; the odds ratio, the one group's odds over the other's; and its
//! logarithm, where its chance spread is even either side.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::functions::ln_of;
use crate::math::number::ratio_of;
use crate::math::probability::ensemble::{again_at, count_rounds};
use crate::math::probability::{chance_given, thrown};
use crate::math::pure;
use crate::units::Pure;
use crate::units::count::People;
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const E: Letter<Pure> = Letter::new("E");
const NOT_E: Letter<Pure> = Letter::new("not E");
const OUTCOME: Letter<Pure> = Letter::new("outcome");

const RISK_EXPOSED: Slider<Pure> = Slider::new(
    0,
    Range::new("chance of the outcome, exposed", 0.05, 0.6, 0.3).sym("p₁"),
);
const RISK_NOT_EXPOSED: Slider<Pure> = Slider::new(
    1,
    Range::new("chance of the outcome, not exposed", 0.05, 0.6, 0.1).sym("p₂"),
);
const PEOPLE: Slider<People> =
    Slider::new(2, Range::new("people a round", 100., 800., 400.).whole());

pub const OR_PARAMS: &[Param] = &[RISK_EXPOSED.param, RISK_NOT_EXPOSED.param, PEOPLE.param];
/// The time between rounds of people, s.
const OR_TICK: f64 = 0.25;
/// The rounds before all start again.
const OR_ROUNDS: f64 = 120.;
/// The share of the people exposed.
const EXPOSED: f64 = 0.5;

const P1: Letter<Pure> = Letter::new("p₁");
const P2: Letter<Pure> = Letter::new("p₂");
const RR: Letter<Pure> = Letter::new("RR");
const OR: Letter<Pure> = Letter::new("OR");
const LN_OR: Letter<Pure> = Letter::new("ln OR");

/// One person's formulas, run as an ensemble of people each round: exposed, E, by one throw
/// with chance ½; the outcome by another, with chance p₁ if exposed and p₂ if not. Over
/// everyone so far: the outcome's chance given exposed and given not, their ratio (the
/// relative risk), the odds p/(1 − p) of each and their ratio (the odds ratio), and its ln.
pub fn or_form() -> Form {
    let b = Build::<Pure>::new();
    let p1 = b.slider(RISK_EXPOSED, Letter::new("p₁ of the law"));
    let p2 = b.slider(RISK_NOT_EXPOSED, Letter::new("p₂ of the law"));
    b.many(400, crate::step!(OR_TICK));
    let who = b.site();
    let one = b.number(1.);
    let u = thrown(&b, Some(who), "U");
    let exposed = b.named(b.less(u, b.number(EXPOSED)), E);
    let not = b.named(one - exposed, NOT_E);
    let v = thrown(&b, Some(who), "V");
    b.join(v, u);
    let chance = exposed * p1 + not * p2;
    let outcome = b.named(b.less(v, chance), OUTCOME);
    count_rounds(&b);
    let r1 = b.named(chance_given(&b, outcome, exposed), P1);
    let r2 = b.named(chance_given(&b, outcome, not), P2);
    b.join(r2, r1);
    let rr = b.named(ratio_of(&b, r1, r2), RR);
    let q1 = b.name::<Pure>(one - r1, "q₁");
    let q2 = b.name::<Pure>(one - r2, "q₂");
    let odds1 = ratio_of(&b, r1, q1);
    b.join(odds1, rr);
    b.hush(odds1);
    let odds2 = ratio_of(&b, r2, q2);
    b.join(odds2, rr);
    b.hush(odds2);
    let or = ratio_of(&b, odds1, odds2);
    b.join(or, rr);
    let or = b.named(or, OR);
    b.named(ln_of(&b, or), LN_OR);
    b.root(or);
    b.finish()
}

fn or_after(run: &mut Run) {
    run.resize(run.get_param(2).round() as usize);
    again_at(run, "rounds", OR_ROUNDS);
}

/// The laws and their chance spreads for n₁ exposed and n₂ not (expected from the sliders):
/// each chance spreads √(p(1 − p)/n); the ln of the relative risk by √((1 − p₁)/(n₁p₁) +
/// (1 − p₂)/(n₂p₂)) and of the odds ratio by √(Σ 1/count) over the four counts (Woolf).
fn or_rows(run: &Run) -> Vec<Observable> {
    let (p1, p2) = (run.get_param(0), run.get_param(1));
    let tested = (run.get("rounds") * run.members() as f64).max(1.);
    let (n1, n2) = (
        (tested * EXPOSED).max(1.),
        (tested * (1. - EXPOSED)).max(1.),
    );
    let (q1, q2) = (1. - p1, 1. - p2);
    let rr = p1 / p2;
    let or = (p1 / q1) / (p2 / q2);
    let ln_rr_sd = (q1 / (n1 * p1) + q2 / (n2 * p2)).sqrt();
    let ln_or_sd = (1. / (n1 * p1) + 1. / (n1 * q1) + 1. / (n2 * p2) + 1. / (n2 * q2)).sqrt();
    let rows = vec![
        Row::new("the outcome's chance, exposed", run.q(P1))
            .against(pure(p1))
            .spread(pure((p1 * q1 / n1).sqrt()))
            .row(),
        Row::new("the outcome's chance, not exposed", run.q(P2))
            .against(pure(p2))
            .spread(pure((p2 * q2 / n2).sqrt()))
            .row(),
        Row::new("relative risk", run.q(RR))
            .against(pure(rr))
            .spread(pure(rr * ln_rr_sd))
            .row(),
        Row::new("odds ratio", run.q(OR))
            .against(pure(or))
            .spread(pure(or * ln_or_sd))
            .row(),
        Row::new("ln of the odds ratio", run.q(LN_OR))
            .against(pure(or.ln()))
            .spread(pure(ln_or_sd))
            .row(),
        Count::new("people", tested.round() as u64, "people").row(),
    ];
    // A ratio with no outcome yet in a group (or no one without it) is not a number: shown
    // once it is.
    rows.into_iter()
        .filter(|o| o.value().is_finite() && o.predicted().is_none_or(f64::is_finite))
        .collect()
}

/// Two bars, the exposed and the not, each filled to its share with the outcome.
const BARS: ([f32; 2], f32, f32) = ([0.3, 0.88], 0.62, 0.22);

fn or_draw(run: &Run, stage: &mut Stage) {
    let ([x, base], tall, w) = BARS;
    for (k, (name, share, c)) in [
        ("exposed", run.get(P1.name), ink::HOT),
        ("not exposed", run.get(P2.name), ink::COOL),
    ]
    .into_iter()
    .enumerate()
    {
        let x0 = x + k as f32 * (w + 0.18);
        stage.rect([x0, base - tall], [x0 + w, base], 0.002, c, 0.15, 0.);
        let h = tall * share.clamp(0., 1.) as f32;
        stage.rect([x0, base - h], [x0 + w, base], 0., c, 0.7, 0.2);
        stage.tag([x0 + w / 2., base + 0.05], name, ink::MUTED, Anchor::Middle);
    }
    stage.tag(
        [x, 0.1],
        format!(
            "relative risk {}, odds ratio {}",
            crate::short(run.get(RR.name)),
            crate::short(run.get(OR.name))
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn or_plot(run: &Run) -> Plot {
    let p2 = run.get_param(1);
    Plot {
        x: Axis::new("chance of the outcome, exposed", 0.05, 0.6),
        y: Axis::new("odds ratio", 0., 30.),
        series: vec![
            Series::measured(
                "counted",
                Trace::Dots,
                vec![[run.get_param(0), run.get(OR.name)]],
                ink::HOT,
            ),
            Series::law("the odds ratio's law", 0.05, 0.6, 60, |p1| {
                (p1 / (1. - p1)) / (p2 / (1. - p2))
            }),
            Series::law("relative risk", 0.05, 0.6, 60, |p1| p1 / p2),
        ],
    }
}

fn or_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ([x, base], tall, w) = BARS;
    algebra::places(
        run,
        &[
            E.at([x + w / 2., base - tall - 0.05]),
            NOT_E.at([x + w * 1.5 + 0.18, base - tall - 0.05]),
            OUTCOME.at([x + w + 0.09, base - 0.1]),
            P1.at([x + w / 2., base - 0.1]),
            P2.at([x + w * 1.5 + 0.18, base - 0.1]),
            RR.at([1.2, 0.3]),
            OR.at([1.2, 0.45]),
            LN_OR.at([1.2, 0.6]),
        ],
    )
}

pub static OR_SPEC: Spec = Spec {
    after: Some(or_after),
    ..Spec::new(or_form, or_rows, or_draw, or_plot, or_places)
};

pub const ODDS_RISK: Lens = Lens {
    formula: Some("odds-ratio"),
    params: OR_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("odds-risk", |seed| {
        Box::new(Algebra::seeded(&OR_SPEC, OR_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_counted_risks_and_odds_come_to_their_laws() {
        for (k, v) in [[0.3, 0.1], [0.5, 0.5], [0.06, 0.4]]
            .into_iter()
            .enumerate()
        {
            let mut m = Algebra::seeded(&OR_SPEC, OR_PARAMS, 11 + k as u64);
            m.set(&[v[0], v[1], 400.]);
            m.run.step(crate::dt!(100. * OR_TICK + 1e-9));
            let rows = or_rows(&m.run);
            // Every ratio is there and a number by now: none left out as not yet a number.
            for name in ["relative risk", "odds ratio", "ln of the odds ratio"] {
                assert!(
                    rows.iter().any(|o| o.name() == name
                        && o.value().is_finite()
                        && o.predicted().is_some_and(f64::is_finite)),
                    "{v:?}: no {name}"
                );
            }
            for o in rows {
                if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                    assert!(
                        (o.value() - p).abs() < 4. * sd,
                        "{v:?} {}: {}",
                        o.name(),
                        o.value()
                    );
                }
            }
        }
    }
}
