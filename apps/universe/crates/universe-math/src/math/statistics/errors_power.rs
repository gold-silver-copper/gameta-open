//! A test run in two worlds at once: one where its claim (centre 0) is true, one where the
//! centre lies δ from it. Rejecting the true claim is a type I error, as often as α; keeping
//! the false one a type II error, β; the test's power, 1 − β, grows with δ and with n.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Stat};
use crate::math::number::{size_of, square_root};
use crate::math::probability::ensemble::{again_at, count_rounds};
use crate::math::probability::{
    bell_drawn, bell_of, density, mean_of, rejects, share_below, spread_of,
};
use crate::math::pure;
use crate::math::statistics::{p_value_of, rejecting};
use crate::units::Pure;
use crate::units::count::{Draws, Samples};
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const X_CLAIM_TRUE: Letter<Pure> = Letter::new("x̄, claim true");
const A_TYPE_I_ERROR: Letter<Pure> = Letter::new("a type I error");
const X_CLAIM_FALSE: Letter<Pure> = Letter::new("x̄, claim false");
const Z_CLAIM_FALSE: Letter<Pure> = Letter::new("z, claim false");
const P_CLAIM_FALSE: Letter<Pure> = Letter::new("p, claim false");
const THE_FALSE_CLAIM_REJECTED: Letter<Pure> = Letter::new("the false claim rejected");
const THE_CLAIMS_BELL: Letter<Pure> = Letter::new("the claim's bell");
const X: Letter<Pure> = Letter::new("x");
const N: Letter<Draws> = Letter::new("n");
const DELTA_SMALL: Letter<Pure> = Letter::new("δ");
const Z: Letter<Pure> = Letter::new("z*");

const DRAWS_IN_A_STUDY: Slider<Draws> = Slider::new(
    0,
    Range::new("draws in a study", 2., 50., 10.)
        .whole()
        .sym("n"),
);
const DELTA: Slider<Pure> = Slider::new(
    1,
    Range::new("how far the false claim is off", 0.1, 1.5, 0.6).sym("δ"),
);
const Z_NEEDED: Slider<Pure> =
    Slider::new(2, Range::new("z needed to reject", 1., 3., 1.96).sym("z*"));
const STUDIES: Slider<Samples> =
    Slider::new(3, Range::new("studies at once", 100., 800., 400.).whole());

pub const POWER_PARAMS: &[Param] = &[
    DRAWS_IN_A_STUDY.param,
    DELTA.param,
    Z_NEEDED.param,
    STUDIES.param,
];
/// The time between rounds of studies, s.
const POWER_TICK: f64 = 0.5;
/// The rounds before all start again.
const POWER_ROUNDS: f64 = 120.;
/// How far out the bell's tail is added up beyond a statistic.
const FAR: f64 = 8.;

const ALPHA: Letter<Pure> = Letter::new("α");
const TYPE_ONE: Letter<Pure> = Letter::new("type I errors");
const POWER: Letter<Pure> = Letter::new("power");

/// One study's formulas, run as an ensemble of studies done afresh each round, in both
/// worlds: the mean of n draws of a bell of spread 1 is a bell draw over √n about the
/// centre, 0 in the first world, δ in the second. In the first, the claim 0 is rejected
/// when it lies outside the mean ± z*/√n (a type I error); in the second, when the p-value
/// of z = mean·√n, twice the bell's area beyond |z|, is at most α, z*'s own p-value. Over
/// the studies so far, the share of type I errors and the power.
pub fn power_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.slider(DRAWS_IN_A_STUDY, N);
    let delta = b.slider(DELTA, DELTA_SMALL);
    let zc = b.slider(Z_NEEDED, Z);
    b.many(400, crate::step!(POWER_TICK));
    let who = b.site();
    let one = b.number(1.);
    let two = b.number(2.);
    let root_n = square_root(&b, n);
    b.hush(root_n);
    let first = bell_drawn(&b, Some(who));
    b.hush(first);
    let true_mean = b.named(first / root_n, X_CLAIM_TRUE);
    let wrongly = b.name::<Pure>(
        rejects(&b, true_mean, b.number(0.), one / root_n, zc),
        A_TYPE_I_ERROR.name,
    );
    let off = bell_drawn(&b, Some(who));
    b.hush(off);
    let false_mean = b.named(delta + off / root_n, X_CLAIM_FALSE);
    let z = b.named(false_mean * root_n, Z_CLAIM_FALSE);
    let size = size_of(&b, z);
    b.hush(size);
    // How far the false claim's z strays, read as a row: no card of its own.
    let strays = spread_of(&b, z, "spread of z, the claim false");
    b.hush(strays);
    let x = b.named(b.axis::<Pure>(0), X);
    let bell = b.named(bell_of(&b, x, b.number(0.), one), THE_CLAIMS_BELL);
    let one_tail = p_value_of(&b, bell, x, size, size + b.number(FAR));
    b.hush(one_tail);
    let p = b.named(two * one_tail, P_CLAIM_FALSE);
    let alpha = p_value_of(&b, bell, x, zc, zc + b.number(FAR));
    b.hush(alpha);
    let alpha = b.named(two * alpha, ALPHA);
    let found = b.named(b.less(p, alpha), THE_FALSE_CLAIM_REJECTED);
    let rounds = count_rounds(&b);
    let held_wrong = b.hold::<Pure>(None, "type I errors, a study");
    b.next(held_wrong, held_wrong + wrongly);
    b.hush(held_wrong);
    let held_found = b.hold::<Pure>(None, "rejections, a study");
    b.next(held_found, held_found + found);
    b.hush(held_found);
    let type_one = b.named(mean_of(&b, held_wrong / rounds, TYPE_ONE.name), TYPE_ONE);
    let power = b.named(mean_of(&b, held_found / rounds, POWER.name), POWER);
    b.join(power, type_one);
    b.join(strays, type_one);
    b.gather(Stat::Sum, rounds, "studies");
    b.root(power);
    b.finish()
}

fn power_after(run: &mut Run) {
    run.resize(run.get_param(3).round().max(2.) as usize);
    again_at(run, "rounds", POWER_ROUNDS);
}

/// The type I errors' share is α = 2Φ(−z*); the power, Φ(−z* + δ√n) + Φ(−z* − δ√n); β the
/// rest.
fn power_rows(run: &Run) -> Vec<Observable> {
    let (n, delta, zc) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let alpha = 2. * share_below(-zc);
    let power = rejecting(n, delta, zc);
    let done = (run.get("rounds") * run.members() as f64).max(1.);
    let sd = |q: f64| (q * (1. - q) / done).sqrt();
    vec![
        Row::new("type I errors: a true claim rejected", run.q(TYPE_ONE))
            .against(pure(alpha))
            .spread(pure(sd(alpha)))
            .row(),
        Row::new("power: a false claim rejected", run.q(POWER))
            .against(pure(power))
            .spread(pure(sd(power)))
            .row(),
        Row::new("β, type II errors", pure(1. - run.get(POWER.name)))
            .against(pure(1. - power))
            .spread(pure(sd(power)))
            .row(),
        // The claim's bell past z* on both sides, and the false claim's z strays as one draw
        // of the bell does, by 1.
        Row::new("α, the bell's two tails past z*", run.q(ALPHA))
            .against(pure(alpha))
            .row(),
        Row::new(
            "spread of z, the claim false",
            run.q(Letter::<Pure>::new("spread of z, the claim false")),
        )
        .against(pure(1.))
        .spread(pure(1. / (2. * run.members().max(2) as f64).sqrt()))
        .row(),
        Count::new("studies", done.round() as u64, "studies").row(),
    ]
}

/// Two bells across, the claim's at 0 and the truth's at δ√n, the rejection region past ±z*.
const AXIS: ([f32; 2], f32, f32) = ([0.15, 0.7], 1.3, 0.45);

fn on_z(z: f64) -> f32 {
    let ([x0, _], w, _) = AXIS;
    x0 + w * ((z + 4.) / 10.).clamp(0., 1.) as f32
}

fn power_draw(run: &Run, stage: &mut Stage) {
    let ([x0, base], w, tall) = AXIS;
    let (n, delta, zc) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let shift = delta * n.max(1.).sqrt();
    // Each bell by the Gaussian's own law, its top drawn at the axis's full height.
    let top = 1. / (2. * std::f64::consts::PI).sqrt();
    let bell = |centre: f64| -> Vec<[f32; 2]> {
        (0..=120)
            .map(|k| {
                let z = -4. + 10. * f64::from(k) / 120.;
                let h = density(z, centre, 1.) / top;
                [on_z(z), base - tall * h as f32]
            })
            .collect()
    };
    stage.path(&bell(0.), 0.003, ink::INK, 0.9, 0.2);
    stage.path(&bell(shift), 0.003, ink::HOT, 0.9, 0.2);
    for side in [-1., 1.] {
        let edge = on_z(side * zc);
        stage.line(
            [edge, base - tall - 0.02],
            [edge, base],
            0.002,
            ink::GOLD,
            0.8,
            0.,
        );
    }
    stage.line([x0, base], [x0 + w, base], 0.002, ink::WALL, 1., 0.);
    stage.tag(
        [x0, 0.08],
        format!(
            "the claim's bell (white) and the truth's (red); power {}",
            crate::short(run.get(POWER.name))
        ),
        ink::MUTED,
        Anchor::Start,
    );
}

fn power_plot(run: &Run) -> Plot {
    let (n, zc) = (run.get_param(0), run.get_param(2));
    Plot {
        x: Axis::new("how far the false claim is off", 0., 1.5),
        y: Axis::new("power: a false claim rejected", 0., 1.),
        series: vec![
            Series::measured(
                "studies",
                Trace::Dots,
                vec![[run.get_param(1), run.get(POWER.name)]],
                ink::HOT,
            ),
            Series::law("the power law", 0., 1.5, 60, |d| rejecting(n, d, zc)),
        ],
    }
}

fn power_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ([_, base], _, tall) = AXIS;
    let zc = run.get_param(2);
    algebra::places(
        run,
        &[
            X_CLAIM_TRUE.at([on_z(-3.), base + 0.08]),
            A_TYPE_I_ERROR.at([on_z(-3.), base + 0.16]),
            X_CLAIM_FALSE.at([on_z(4.), base + 0.08]),
            Z_CLAIM_FALSE.at([on_z(4.), base + 0.16]),
            P_CLAIM_FALSE.at([on_z(4.), base + 0.24]),
            THE_FALSE_CLAIM_REJECTED.at([on_z(1.5), base + 0.24]),
            ALPHA.at([on_z(zc + 0.4), base - tall * 0.2]),
            THE_CLAIMS_BELL.at([on_z(0.), base - tall - 0.04]),
            TYPE_ONE.at([on_z(-1.), 0.12]),
            POWER.at([on_z(2.), 0.12]),
            X.at([on_z(5.5), base]),
            N.at([on_z(-3.5), base - tall]),
            DELTA_SMALL.at([on_z(-3.5), base - tall + 0.08]),
            Z.at([on_z(zc), base - tall - 0.05]),
        ],
    )
}

pub static POWER_SPEC: Spec = Spec {
    after: Some(power_after),
    ..Spec::new(power_form, power_rows, power_draw, power_plot, power_places)
};

pub const ERRORS_POWER: Lens = Lens {
    params: POWER_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("errors-power", |seed| {
        Box::new(Algebra::seeded(&POWER_SPEC, POWER_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// The two bells drawn are the Gaussian's own law: asked wrong, the picture moves.
    #[test]
    fn the_bells_drawn_are_the_gaussians_law() {
        let m = Algebra::seeded(&POWER_SPEC, POWER_PARAMS, 5);
        let drawn = || {
            let mut s = Stage::default();
            power_draw(&m.run, &mut s);
            s
        };
        assert_ne!(drawn(), crate::law::wrong("gaussian", drawn));
    }

    #[test]
    fn a_true_claim_is_rejected_alpha_of_the_time_and_a_false_one_with_the_power() {
        for (k, v) in [[10., 0.6, 1.96], [30., 0.3, 1.5], [4., 1.2, 2.5]]
            .into_iter()
            .enumerate()
        {
            let mut m = Algebra::seeded(&POWER_SPEC, POWER_PARAMS, 61 + k as u64);
            m.set(&[v[0], v[1], v[2], 400.]);
            m.run.step(crate::dt!(20. * POWER_TICK + 1e-9));
            for o in power_rows(&m.run) {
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
