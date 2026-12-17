//! A test for a disease given to many people, some of whom have it: how often it finds the
//! ill (sensitivity) and clears the well (specificity), and what a result says about the one
//! tested (the predictive values), each counted as a chance given something; and how many
//! times a positive raises the chance of being ill.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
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

const CHANCE_OF_A_POSITIVE: Letter<Pure> = Letter::new("chance of a positive");
const D: Letter<Pure> = Letter::new("D");
const NOT_D: Letter<Pure> = Letter::new("not D");
const PLUS: Letter<Pure> = Letter::new("+");
const MINUS: Letter<Pure> = Letter::new("−");

const PREVALENCE: Slider<Pure> = Slider::new(
    0,
    Range::new("share with the disease", 0.02, 0.5, 0.1).sym("p"),
);
const SENSITIVITY: Slider<Pure> = Slider::new(
    1,
    Range::new("chance of a positive, ill", 0.5, 0.99, 0.9).sym("s"),
);
const SPECIFICITY: Slider<Pure> = Slider::new(
    2,
    Range::new("chance of a negative, well", 0.5, 0.99, 0.9).sym("c"),
);
const PEOPLE: Slider<People> = Slider::new(
    3,
    Range::new("people tested a round", 100., 800., 500.).whole(),
);

pub const DIAG_PARAMS: &[Param] = &[
    PREVALENCE.param,
    SENSITIVITY.param,
    SPECIFICITY.param,
    PEOPLE.param,
];
/// The time between rounds of people, s.
const DIAG_TICK: f64 = 0.25;
/// The rounds before all start again.
const DIAG_ROUNDS: f64 = 120.;

const SENS: Letter<Pure> = Letter::new("sensitivity");
const SPEC: Letter<Pure> = Letter::new("specificity");
const PPV: Letter<Pure> = Letter::new("PPV");
const NPV: Letter<Pure> = Letter::new("NPV");
const LR: Letter<Pure> = Letter::new("PPV/p");

/// One person's formulas, run as an ensemble of people tested each round: ill, D, with
/// chance p from one throw; a positive from another, with chance s if ill and 1 − c if well.
/// Over everyone so far: the share of the ill found positive (sensitivity), of the well found
/// negative (specificity), of the positives ill (PPV), of the negatives well (NPV); and the
/// PPV over the share ill, how many times a positive raises the chance of being ill.
pub fn diag_form() -> Form {
    let b = Build::<Pure>::new();
    let p = b.slider(PREVALENCE, Letter::new("p"));
    let s = b.slider(SENSITIVITY, Letter::new("s"));
    let c = b.slider(SPECIFICITY, Letter::new("c"));
    b.many(500, crate::step!(DIAG_TICK));
    let who = b.site();
    let one = b.number(1.);
    let u = thrown(&b, Some(who), "U");
    let ill = b.named(b.less(u, p), D);
    let well = b.named(one - ill, NOT_D);
    let v = thrown(&b, Some(who), "V");
    b.join(v, u);
    let chance = b.named(ill * s + well * (one - c), CHANCE_OF_A_POSITIVE);
    let pos = b.named(b.less(v, chance), PLUS);
    let neg = b.named(one - pos, MINUS);
    count_rounds(&b);
    let sens = b.named(chance_given(&b, pos, ill), SENS);
    let spec = b.named(chance_given(&b, neg, well), SPEC);
    b.join(spec, sens);
    let ppv = b.named(chance_given(&b, ill, pos), PPV);
    b.join(ppv, sens);
    let npv = b.named(chance_given(&b, well, neg), NPV);
    b.join(npv, sens);
    b.named(ratio_of(&b, ppv, p), LR);
    b.root(ppv);
    b.finish()
}

/// The predictive values by Bayes: PPV = s·p/(s·p + (1 − c)(1 − p)),
/// NPV = c(1 − p)/(c(1 − p) + (1 − s)·p).
pub fn predictive(p: f64, s: f64, c: f64) -> (f64, f64) {
    let ppv = s * p / (s * p + (1. - c) * (1. - p));
    let npv = c * (1. - p) / (c * (1. - p) + (1. - s) * p);
    (ppv, npv)
}

fn diag_after(run: &mut Run) {
    run.resize(run.get_param(3).round() as usize);
    again_at(run, "rounds", DIAG_ROUNDS);
}

/// Each share against its law, spread by the people it is a share of (expected from the
/// sliders); the likelihood ratio's spread carried from the two shares it is made of.
fn diag_rows(run: &Run) -> Vec<Observable> {
    let (p, s, c) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let (ppv, npv) = predictive(p, s, c);
    let tested = (run.get("rounds") * run.members() as f64).max(1.);
    let ill = (tested * p).max(1.);
    let well = (tested * (1. - p)).max(1.);
    let pos = (tested * (s * p + (1. - c) * (1. - p))).max(1.);
    let neg = (tested - pos).max(1.);
    let share = |q: f64, of: f64| (q * (1. - q) / of).sqrt();
    // A share of a few people is not yet spread as the bell its spread describes: each waits
    // until n·q(1 − q) ≥ 5, the binomial's usual rule for that.
    let few = |q: f64, of: f64| of * q * (1. - q) < 5.;
    let lift = ppv / p;
    vec![
        Row::new("sensitivity: positive, given ill", run.q(SENS))
            .against(pure(s))
            .spread(pure(share(s, ill)))
            .row()
            .waiting_if(few(s, ill)),
        Row::new("specificity: negative, given well", run.q(SPEC))
            .against(pure(c))
            .spread(pure(share(c, well)))
            .row()
            .waiting_if(few(c, well)),
        Row::new("PPV: ill, given positive", run.q(PPV))
            .against(pure(ppv))
            .spread(pure(share(ppv, pos)))
            .row()
            .waiting_if(few(ppv, pos)),
        Row::new("NPV: well, given negative", run.q(NPV))
            .against(pure(npv))
            .spread(pure(share(npv, neg)))
            .row()
            .waiting_if(few(npv, neg)),
        Row::new("how much a positive raises the chance", run.q(LR))
            .against(pure(lift))
            .spread(pure(share(ppv, pos) / p))
            .row()
            .waiting_if(few(ppv, pos)),
        Count::new("people tested", tested.round() as u64, "people").row(),
    ]
}

/// The square of everyone: across, the ill (left, p of it) and the well; up, each side's
/// positives, so the positives' column is the PPV's picture.
const SQ: ([f32; 2], [f32; 2]) = ([0.15, 0.15], [0.95, 0.9]);

fn diag_draw(run: &Run, stage: &mut Stage) {
    let (p, s, c) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let (min, max) = SQ;
    let split = min[0] + (max[0] - min[0]) * p as f32;
    let h = max[1] - min[1];
    stage.rect(min, [split, max[1]], 0.002, ink::HOT, 0.12, 0.);
    stage.rect([split, min[1]], max, 0.002, ink::COOL, 0.12, 0.);
    stage.rect(
        [min[0], max[1] - h * s as f32],
        [split, max[1]],
        0.,
        ink::HOT,
        0.55,
        0.,
    );
    stage.rect(
        [split, max[1] - h * (1. - c) as f32],
        [max[0], max[1]],
        0.,
        ink::GOLD,
        0.45,
        0.,
    );
    stage.tag([min[0], min[1] - 0.03], "ill", ink::HOT, Anchor::Start);
    stage.tag([max[0], min[1] - 0.03], "well", ink::COOL, Anchor::End);
    stage.tag(
        [(min[0] + max[0]) / 2., max[1] + 0.05],
        "the dark parts test positive",
        ink::MUTED,
        Anchor::Middle,
    );
    // The positives, as one bar: the ill among them below.
    let ppv = run.get(PPV.name).clamp(0., 1.);
    let (bx, bw) = (1.15f32, 0.18f32);
    stage.rect([bx, min[1]], [bx + bw, max[1]], 0.002, ink::GOLD, 0.45, 0.);
    stage.rect(
        [bx, max[1] - h * ppv as f32],
        [bx + bw, max[1]],
        0.,
        ink::HOT,
        0.65,
        0.,
    );
    stage.tag(
        [bx + bw / 2., min[1] - 0.03],
        "the positives",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn diag_plot(run: &Run) -> Plot {
    let (s, c) = (run.get_param(1), run.get_param(2));
    Plot {
        x: Axis::new("share with the disease", 0., 0.5),
        y: Axis::new("PPV: ill, given positive", 0., 1.),
        series: vec![
            Series::measured(
                "counted",
                Trace::Dots,
                vec![[run.get_param(0), run.get(PPV.name)]],
                ink::HOT,
            ),
            Series::law("by Bayes", 0.01, 0.5, 60, |p| predictive(p, s, c).0),
        ],
    }
}

fn diag_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (min, max) = SQ;
    let split = min[0] + (max[0] - min[0]) * run.get_param(0) as f32;
    algebra::places(
        run,
        &[
            D.at([(min[0] + split) / 2., min[1] + 0.05]),
            NOT_D.at([(split + max[0]) / 2., min[1] + 0.05]),
            PLUS.at([(split + max[0]) / 2., max[1] - 0.05]),
            MINUS.at([(split + max[0]) / 2., min[1] + 0.2]),
            CHANCE_OF_A_POSITIVE.at([(split + max[0]) / 2., max[1] - 0.15]),
            SENS.at([(min[0] + split) / 2., max[1] - 0.05]),
            SPEC.at([max[0] - 0.05, min[1] + 0.3]),
            PPV.at([1.24, max[1] - 0.1]),
            NPV.at([1.24, min[1] + 0.1]),
            LR.at([1.24, (min[1] + max[1]) / 2.]),
        ],
    )
}

pub static DIAG_SPEC: Spec = Spec {
    after: Some(diag_after),
    ..Spec::new(diag_form, diag_rows, diag_draw, diag_plot, diag_places)
};

pub const DIAGNOSTIC_TESTS: Lens = Lens {
    formula: Some("positive-predictive-value"),
    params: DIAG_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("diagnostic-tests", |seed| {
        Box::new(Algebra::seeded(&DIAG_SPEC, DIAG_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_counted_shares_come_to_their_laws_and_a_rare_disease_s_positives_are_mostly_well() {
        for (k, v) in [[0.1, 0.9, 0.9], [0.3, 0.7, 0.95], [0.02, 0.99, 0.95]]
            .into_iter()
            .enumerate()
        {
            let mut m = Algebra::seeded(&DIAG_SPEC, DIAG_PARAMS, 3 + k as u64);
            m.set(&[v[0], v[1], v[2], 400.]);
            m.run.step(crate::dt!(100. * DIAG_TICK + 1e-9));
            for o in diag_rows(&m.run) {
                if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                    assert!(
                        (o.value() - p).abs() < 4. * sd,
                        "{v:?} {}: {} vs {p} ± {sd}",
                        o.name(),
                        o.value()
                    );
                }
            }
        }
        // One in fifty ill, a test right 95% of the time each way: most positives are well.
        assert!(predictive(0.02, 0.95, 0.95).0 < 0.3);
    }
}
