//! Balls through four rows of pegs, a coin of chance p at each: the counts in the five bins
//! against the binomial's expected counts. Pearson's χ² = Σ(O − E)²/E adds the squared misses;
//! with the binomial true it follows the χ² law of 4 degrees of freedom, so its p-value falls
//! at or below α a share α of the rounds.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Stat};
use crate::math::algebra::summed;
use crate::math::functions::exp_of;
use crate::math::number::squared;
use crate::math::probability::ensemble::{again_at, count_rounds, is_state};
use crate::math::probability::{binomial, binomial_chance, mean_of, thrown};
use crate::math::pure;
use crate::math::statistics::p_value_of;
use crate::units::count::People;
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const K: Letter<Pure> = Letter::new("k");
const N: Letter<Pure> = Letter::new("N");
const P_ALPHA: Letter<Pure> = Letter::new("p ≤ α");
const SHARE_WITH_P_ALPHA: Letter<Pure> = Letter::new("share with p ≤ α");
const MEAN_CHI_2: Letter<Pure> = Letter::new("mean χ²");
const X: Letter<Pure> = Letter::new("x");
const ALPHA: Letter<Pure> = Letter::new("α");

const ALPHA_SLIDER: Slider<Pure> = Slider::new(
    0,
    Range::new("α, the share let through", 0.01, 0.2, 0.2).sym("α"),
);
const BALLS: Slider<People> =
    Slider::new(1, Range::new("balls a round", 200., 2000., 500.).whole());
const CHANCE_RIGHT: Slider<Pure> =
    Slider::new(2, Range::new("chance right", 0.2, 0.8, 0.5).sym("p"));

pub const CHI_PARAMS: &[Param] = &[ALPHA_SLIDER.param, BALLS.param, CHANCE_RIGHT.param];
/// The time between rounds, s.
const CHI_TICK: f64 = 0.05;
/// The rounds before all start again.
const CHI_ROUNDS: f64 = 1200.;
/// Rows of pegs, so bins 0..=ROWS.
const ROWS: f64 = 4.;
/// How far out the χ² density is added up beyond the statistic.
const FAR: f64 = 60.;

const CHI: Letter<Pure> = Letter::new("χ²");
const P: Letter<Pure> = Letter::new("p");

/// One ball's formulas, run as an ensemble of balls each round: its rights k, four coins of
/// chance p added up. Over the balls: O(i), the balls in bin i, against
/// E(i) = N·C(4, i)·pⁱ·(1 − p)⁴⁻ⁱ by the binomial; χ² = Σ(O − E)²/E; its p-value, the χ² density of 4 degrees of freedom,
/// x·e^(−x/2)/4, beyond it. Over the rounds so far, the share with p ≤ α and the mean χ².
pub fn chi_form() -> Form {
    let b = Build::<Pure>::new();
    let alpha = b.slider(ALPHA_SLIDER, ALPHA);
    let half = b.slider(CHANCE_RIGHT, Letter::new("p"));
    b.many(500, crate::step!(CHI_TICK));
    let who = b.site();
    let rows = b.number(ROWS);
    let u = thrown(&b, Some(who), "U(k)");
    b.hush(u);
    let k = b.named(summed(&b, rows, b.less(u, half)), K);
    let balls = b.gather(Stat::Sum, b.number(1.), N.name);
    b.hush(balls);
    let mut chi: Option<N<'_, One>> = None;
    let mut terms = Vec::new();
    let mut first = None;
    for (i, name) in BIN_NAMES.into_iter().enumerate() {
        let at = i as f64;
        let in_bin = is_state(&b, k, at);
        let observed = b.gather(Stat::Sum, in_bin, name);
        let chance = binomial_chance(&b, rows, b.number(at), half);
        b.hush(chance);
        let expected = balls * chance;
        let miss = squared(&b, observed - expected);
        b.hush(miss);
        match first {
            None => first = Some((chance, miss)),
            Some((c, m)) => {
                b.join(chance, c);
                b.join(miss, m);
            }
        }
        let term = miss / expected;
        chi = Some(chi.map_or(term, |c| c + term));
        terms.push(term);
    }
    let chi = b.named(chi.unwrap_or(b.number(0.)), CHI);
    let at = b.named(b.axis::<Pure>(0), X);
    let fall = exp_of(&b, -(at / b.number(2.)));
    b.hush(fall);
    let law = b.named(at * fall / b.number(4.), DENSITY);
    let p = b.named(p_value_of(&b, law, at, chi, chi + b.number(FAR)), P);
    let small = b.named(b.less(p, alpha), P_ALPHA);
    let rounds = count_rounds(&b);
    let held_small = b.hold::<Pure>(None, "p ≤ α so far");
    b.next(held_small, held_small + small);
    b.hush(held_small);
    let held_chi = b.hold::<Pure>(None, "χ² so far");
    b.next(held_chi, held_chi + chi);
    b.hush(held_chi);
    let held_p = b.hold::<Pure>(None, "p so far");
    b.next(held_p, held_p + p);
    b.hush(held_p);
    let share = mean_of(&b, held_small / rounds, SHARE_WITH_P_ALPHA.name);
    let mean_chi = mean_of(&b, held_chi / rounds, MEAN_CHI_2.name);
    b.join(mean_chi, share);
    let mean_p = mean_of(&b, held_p / rounds, "mean p");
    b.join(mean_p, share);
    // Each bin's part of χ², (O − E)²/E, over the rounds so far: read as rows, no cards.
    for (term, name) in terms.into_iter().zip(BIN_PARTS) {
        let held = b.hold::<Pure>(None, "a bin's part so far");
        b.next(held, held + term);
        b.hush(held);
        let mean = mean_of(&b, held / rounds, name);
        b.join(mean, share);
        b.hush(mean);
    }
    b.root(chi);
    b.finish()
}

/// The bins' counts, by name.
const DENSITY: Letter<Pure> = Letter::new("the χ² density, 4 degrees");
const BIN_NAMES: [&str; 5] = ["O(0)", "O(1)", "O(2)", "O(3)", "O(4)"];
/// Each bin's (O − E)²/E over the rounds, by its row's name.
const BIN_PARTS: [&str; 5] = [
    "bin 0's (O − E)²/E over the rounds",
    "bin 1's (O − E)²/E over the rounds",
    "bin 2's (O − E)²/E over the rounds",
    "bin 3's (O − E)²/E over the rounds",
    "bin 4's (O − E)²/E over the rounds",
];

fn chi_after(run: &mut Run) {
    run.resize(run.get_param(1).round().max(16.) as usize);
    again_at(run, "rounds", CHI_ROUNDS);
}

/// With the binomial true, χ² of 5 bins with no fitted chance is χ² of 4 degrees of freedom:
/// mean 4, variance 8; its p-value is even on 0..1.
fn chi_rows(run: &Run) -> Vec<Observable> {
    let (alpha, right) = (run.get_param(0), run.get_param(2));
    // Nothing is measured before the first round.
    let none = run.get("rounds") < 0.5;
    let rounds = run.get("rounds").max(1.);
    let mut out = vec![
        Row::new("share of rounds with p ≤ α", run.q(SHARE_WITH_P_ALPHA))
            .against(pure(alpha))
            .spread(pure((alpha * (1. - alpha) / rounds).sqrt()))
            .row(),
        Row::new("mean χ² over the rounds", run.q(MEAN_CHI_2))
            .against(pure(4.))
            .spread(pure((8. / rounds).sqrt()))
            .row(),
        Row::new(
            "mean p-value over the rounds",
            run.q(Letter::<Pure>::new("mean p")),
        )
        .against(pure(0.5))
        .spread(pure((1. / (12. * rounds)).sqrt()))
        .row(),
        Row::new("χ², this round", run.q(CHI)).row(),
    ];
    // A bin's part of χ² is 1 − p on average, p its chance by the binomial, C(4, k)·pᵏ·(1 −
    // p)⁴⁻ᵏ, worked apart; it spreads as a χ² of one degree, √2·(1 − p) a round.
    let ways = [1., 4., 6., 4., 1.];
    for (k, name) in BIN_PARTS.into_iter().enumerate() {
        let chance = ways.get(k).copied().unwrap_or(0.)
            * (0..k).fold(1., |p, _| p * right)
            * (k..4).fold(1., |p, _| p * (1. - right));
        out.push(
            Row::new(name, run.q(Letter::<Pure>::new(name)))
                .against(pure(1. - chance))
                .spread(pure((2. / rounds).sqrt() * (1. - chance)))
                .row(),
        );
    }
    let mut out: Vec<Observable> = out.into_iter().map(|o| o.waiting_if(none)).collect();
    out.push(Count::new("rounds", rounds.round() as u64, "rounds").row());
    out
}

/// The five bins as bars of this round's counts, the binomial's expected counts as marks.
const BARS: ([f32; 2], f32, f32) = ([0.2, 0.8], 0.22, 0.55);

fn chi_draw(run: &Run, stage: &mut Stage) {
    let ([x0, base], w, tall) = BARS;
    let n = run.members() as f64;
    // Bars in balls, to the most balls a round the slider allows.
    let top = 2000. * 0.4;
    for (i, name) in BIN_NAMES.iter().enumerate() {
        let x = x0 + i as f32 * w;
        let o = run.get(name);
        let e = n * binomial(4, i as u64, run.get_param(2));
        let h = tall * (o / top).min(1.) as f32;
        stage.rect(
            [x, base - h],
            [x + w * 0.7, base],
            0.,
            ink::VIOLET,
            0.75,
            0.2,
        );
        let he = tall * (e / top).min(1.) as f32;
        stage.line(
            [x - 0.01, base - he],
            [x + w * 0.7 + 0.01, base - he],
            0.003,
            ink::GOLD,
            0.9,
            0.3,
        );
        stage.tag(
            [x + w * 0.35, base + 0.04],
            format!("{i}"),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    stage.tag(
        [x0, 0.08],
        format!(
            "χ² {}, p {}; gold: the binomial's expected counts",
            crate::short(run.get(CHI.name)),
            crate::short(run.get(P.name))
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn chi_plot(run: &Run) -> Plot {
    let chi = run.get(CHI.name);
    Plot {
        x: Axis::new("χ²", 0., 20.),
        y: Axis::new("the χ² density, 4 degrees", 0., 0.2),
        series: vec![
            Series::law("the χ² density, 4 degrees", 0., 20., 100, |x| {
                x * (-x / 2.).exp() / 4.
            }),
            Series::measured("this round", Trace::Dots, vec![[chi, 0.01]], ink::GOLD),
        ],
    }
}

fn chi_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ([x0, base], w, tall) = BARS;
    let bins = BIN_NAMES.iter().enumerate().map(|(i, n)| {
        Letter::<Pure>::new(n).at([x0 + i as f32 * w + w * 0.35, base - tall - 0.04])
    });
    let spots: Vec<_> = bins
        .chain([
            K.at([x0 + 2. * w, base + 0.1]),
            N.at([x0 + 4.5 * w, base + 0.1]),
            CHI.at([x0 + 5.2 * w, base - tall]),
            P.at([x0 + 5.2 * w, base - tall + 0.1]),
            DENSITY.at([x0 + 5.2 * w, base - tall + 0.2]),
            P_ALPHA.at([x0 + 5.2 * w, base - tall + 0.3]),
            SHARE_WITH_P_ALPHA.at([x0 + 5.2 * w, base - 0.1]),
            MEAN_CHI_2.at([x0 + 5.2 * w, base]),
            X.at([x0 + 5.2 * w, base + 0.1]),
            ALPHA.at([x0 + 5.2 * w, base + 0.2]),
        ])
        .collect();
    algebra::places(run, &spots)
}

pub static CHI_SPEC: Spec = Spec {
    after: Some(chi_after),
    ..Spec::new(chi_form, chi_rows, chi_draw, chi_plot, chi_places)
};

pub const CHI_SQUARE: Lens = Lens {
    formula: Some("chi-square-statistic"),
    params: CHI_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("chi-square", |seed| {
        Box::new(Algebra::seeded(&CHI_SPEC, CHI_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn a_true_binomial_s_chi_square_has_four_degrees_and_p_below_alpha_alpha_of_the_time() {
        let mut m = Algebra::seeded(&CHI_SPEC, CHI_PARAMS, 51);
        m.set(&[0.1, 400., 0.3]);
        m.run.step(crate::dt!(150. * CHI_TICK + 1e-9));
        for o in chi_rows(&m.run) {
            if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                assert!(
                    (o.value() - p).abs() < 4. * sd,
                    "{}: {}",
                    o.name(),
                    o.value()
                );
            }
        }
        let total: f64 = BIN_NAMES.iter().map(|n| m.run.get(n)).sum();
        assert_eq!(total, 400.);
    }
}
