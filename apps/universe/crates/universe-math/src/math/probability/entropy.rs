use super::{mean_of, thrown};
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::N;
use crate::algebra::{self, Algebra, Form, Run, Spec, Stat, ensemble};
use crate::math::algebra::summed;
use crate::math::functions::{ln, ln_of};
use crate::math::number::to_the_real;
use crate::math::probability::ensemble::{again_at, columns_of, count_rounds, log_rising};
use crate::math::pure;
use crate::units::Pure;
use crate::units::count::States;
use crate::units::{One, Unit};
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Series, Stage, Trace, ink, short};

const X: Letter<Pure> = Letter::new("X");
const U: Letter<Pure> = Letter::new("U");
const CHANCE_UP_TO_K: Letter<Pure> = Letter::new("chance up to k");
const CHANCE_UP_TO_K_LT_U: Letter<Pure> = Letter::new("[chance up to k < U]");
const W: Letter<Pure> = Letter::new("w");
const SURPRISE: Letter<Pure> = Letter::new("−ln p(X)");
const N: Letter<States> = Letter::new("n");
const ONE_MINUS_W_N: Letter<Pure> = Letter::new("1 − wⁿ");
const P_X: Letter<Pure> = Letter::new("p(X)");
const H: Letter<Pure> = Letter::new("H");
const DRAWS: Letter<Pure> = Letter::new("draws");

const OUTCOMES: Slider<States> =
    Slider::new(0, Range::new("outcomes", 2., 8., 5.).whole().sym("n"));
const EACH_CHANCE_OVER_THE_ONE_BEFORE: Slider<Pure> = Slider::new(
    1,
    Range::new("each chance over the one before", 0.1, 0.98, 0.6).sym("w"),
);

pub const ENTROPY_PARAMS: &[Param] = &[OUTCOMES.param, EACH_CHANCE_OVER_THE_ONE_BEFORE.param];
/// The draws each round.
const ENTROPY_DRAWS: usize = 500;
/// The time between rounds, s.
const ENTROPY_TICK: f64 = 0.25;
/// The rounds before all start again.
pub const ENTROPY_ROUNDS: f64 = 120.;

/// The surprise of an outcome of chance `p`: −ln p.
fn surprise_at<'b, T: Unit>(b: &'b Build<T>, p: N<'b, One>) -> N<'b, One> {
    -ln_of(b, p)
}

/// Entropy's own law, as a part of another lens's form: the surprise of an outcome of
/// chance `p`, −ln p, whose mean over the outcomes is the entropy; marked there as this lens.
pub fn surprise_of<'b, T: Unit>(b: &'b Build<T>, p: N<'b, One>) -> N<'b, One> {
    b.entry("entropy", || {
        let s = surprise_at(b, p);
        b.mark(s, "the surprise", 0., Some("entropy"));
        s
    })
}

static LAW: crate::law::Law = crate::law::Law::new("entropy");

/// Entropy's own law, as a law called: H = −Σ pᵢ ln pᵢ over the chances `ps` (a chance of 0
/// adds nothing).
pub fn entropy_of(ps: &[f64]) -> f64 {
    LAW.gives(ps.iter().filter(|p| **p > 0.).map(|p| -p * ln(*p)).sum())
}

/// [`surprise_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    surprise_of(&b, b.number(0.5));
    b.finish()
}

/// One draw's formulas, run as an ensemble of draws each round: outcome i has the chance
/// pᵢ = wⁱ⁻¹(1 − w)/(1 − wⁿ), so the chance of an outcome up to k is (1 − wᵏ)/(1 − wⁿ); the
/// outcome X is 1 and one more for each k below n whose chance up to k is under the draw U;
/// its surprise is −ln p_X; over every draw the mean surprise is the entropy.
pub fn entropy_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.slider(OUTCOMES, N);
    let w = b.slider(EACH_CHANCE_OVER_THE_ONE_BEFORE, W);
    b.many(ENTROPY_DRAWS, crate::step!(ENTROPY_TICK));
    let who = b.site();
    let draw = thrown(&b, Some(who), "a draw");
    b.hush(draw);
    let u = b.hold::<Pure>(Some(draw), U.name);
    b.next(u, draw);
    let one = b.number(1.);
    let wn = to_the_real(&b, w, n);
    let whole = b.named(one - wn, ONE_MINUS_W_N);
    let k = b.index();
    let wk = to_the_real(&b, w, k);
    b.join(wk, wn);
    let below = b.named((one - wk) / whole, CHANCE_UP_TO_K);
    let up = b.named(b.less(below, u), CHANCE_UP_TO_K_LT_U);
    let more = summed(&b, n - one, up);
    let x = b.named(one + more, X);
    let wx = to_the_real(&b, w, x - one);
    b.join(wx, wn);
    let p = b.named(wx * (one - w) / whole, P_X);
    let surprise = b.named(surprise_at(&b, p), SURPRISE);
    b.factor(surprise, "the surprise");
    let held = b.hold::<Pure>(None, "surprise, a draw");
    b.next(held, held + surprise);
    b.hush(held);
    let rounds = count_rounds(&b);
    b.gather(Stat::Sum, rounds, DRAWS.name);
    let h = b.named(mean_of(&b, held / rounds, H.name), H);
    b.root(h);
    b.finish()
}

pub fn chances(n: f64, w: f64) -> Vec<f64> {
    let n = n.round().max(1.) as i32;
    let z = (1. - w.powi(n)) / (1. - w);
    (0..n).map(|i| w.powi(i) / z).collect()
}

/// The law: H = −Σ pᵢ ln pᵢ, and the most it could be, ln n, when every outcome is alike;
/// and the variance of one surprise, Σ pᵢ(ln pᵢ)² − H².
pub fn entropy_law(n: f64, w: f64) -> (f64, f64, f64) {
    let p = chances(n, w);
    let h: f64 = p.iter().map(|q| -q * q.ln()).sum();
    let sq: f64 = p.iter().map(|q| q * q.ln().powi(2)).sum();
    (h, (p.len() as f64).ln(), (sq - h * h).max(0.))
}

fn law_of(run: &Run) -> (f64, f64, f64) {
    entropy_law(run.get_param(0), run.get_param(1))
}

fn entropy_after(run: &mut Run) {
    again_at(run, "rounds", ENTROPY_ROUNDS);
    let draws = run.get(DRAWS.name);
    log_rising(run, draws, H.name);
}

fn entropy_rows(run: &Run) -> Vec<Observable> {
    let (h, most, var) = law_of(run);
    let draws = run.get(DRAWS.name).max(1.);
    vec![
        Row::new("H, mean surprise", run.q(H))
            .against(pure(h))
            .spread(pure((var / draws).sqrt()))
            .row(),
        Row::new("most it can be, ln n", pure(most)).row(),
        Count::new(
            "draws",
            (run.get(DRAWS.name)).round().max(0.) as u64,
            "draws",
        )
        .row(),
    ]
}

/// The chances, as bars above a line; under it each outcome's surprise as a block as wide
/// as its chance: their area is the entropy.
const LEFT: f32 = 0.16;
const RIGHT: f32 = 1.44;
const BASE: f32 = 0.44;
const TALL: f32 = 0.3;
/// Stage height per unit of surprise.
const PER_NAT: f32 = 0.15;

fn entropy_draw(run: &Run, stage: &mut Stage) {
    let p = chances(run.get_param(0), run.get_param(1));
    let n = p.len().max(1);
    let [xs] = columns_of(run, [X.name]);
    let counted = xs.len().max(1) as f64;
    let shares: Vec<f64> = ensemble::count(&xs, 0.5, n as f64 + 0.5, n)
        .iter()
        .map(|c| c / counted)
        .collect();
    ensemble::bars(
        stage,
        [LEFT, BASE - TALL],
        [RIGHT, BASE],
        &shares,
        &p,
        ink::VIOLET,
    );
    // The law's chance over each mark, on the bars' scale.
    let top = shares.iter().chain(&p).copied().fold(1e-9, f64::max) as f32;
    let cell = (RIGHT - LEFT) / n as f32;
    for (i, q) in p.iter().enumerate() {
        let lh = TALL * *q as f32 / top;
        stage.tag(
            [LEFT + cell * (i as f32 + 0.5), BASE - lh - 0.03],
            short(*q),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    stage.line([LEFT, BASE], [RIGHT, BASE], 0.002, ink::MUTED, 0.9, 0.);
    // Under the line: each outcome's surprise −ln pᵢ, as wide as its chance.
    let mut at = LEFT;
    let width = RIGHT - LEFT;
    for (i, q) in p.iter().enumerate() {
        let w = width * *q as f32;
        let s = -q.ln() as f32 * PER_NAT;
        let c = if i % 2 == 0 { ink::GOLD } else { ink::WARM };
        stage.rect(
            [at + 0.002, BASE + 0.03],
            [at + w - 0.002, BASE + 0.03 + s],
            0.002,
            c,
            0.6,
            0.2,
        );
        at += w;
    }
    let (h, most, _) = law_of(run);
    let measured = run.get(H.name);
    let y = |v: f64| BASE + 0.03 + v as f32 * PER_NAT;
    stage.line([LEFT, y(h)], [RIGHT, y(h)], 0.0025, ink::INK, 0.9, 0.2);
    stage.line(
        [LEFT, y(measured)],
        [RIGHT, y(measured)],
        0.002,
        ink::VIOLET,
        0.9,
        0.4,
    );
    stage.line([LEFT, y(most)], [RIGHT, y(most)], 0.0015, ink::DIM, 0.9, 0.);
    stage.tag(
        [RIGHT + 0.01, y(h)],
        format!("H {}", short(h)),
        ink::INK,
        Anchor::Start,
    );
    stage.tag(
        [RIGHT + 0.01, y(most) + 0.035],
        format!("ln n {}", short(most)),
        ink::MUTED,
        Anchor::Start,
    );
}

fn entropy_plot(run: &Run) -> Plot {
    let (h, most, _) = law_of(run);
    Plot {
        x: Axis::new("draws", 0., ENTROPY_ROUNDS * ENTROPY_DRAWS as f64),
        y: Axis::new("H, mean surprise", 0., (most * 1.2).max(0.1)),
        series: vec![
            Series::measured("so far", Trace::Line, run.log.clone(), ink::VIOLET),
            Series::theory("−Σ p ln p", Trace::Level, vec![[0., h]]),
            Series::theory("ln n", Trace::Level, vec![[0., most]]).tinted(ink::DIM),
        ],
    }
}

fn entropy_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = chances(run.get_param(0), run.get_param(1));
    let first = p.first().copied().unwrap_or(1.);
    let cell = (RIGHT - LEFT) / p.len().max(1) as f32;
    let (h, _, _) = law_of(run);
    let first_w = (RIGHT - LEFT) * first as f32;
    algebra::places(
        run,
        &[
            X.at([LEFT + cell * 0.5, BASE - 0.05]),
            U.at([LEFT + cell * 1.5, BASE - 0.05]),
            CHANCE_UP_TO_K.at([LEFT + cell * 2.5, BASE - 0.1]),
            CHANCE_UP_TO_K_LT_U.at([LEFT + cell * 1.5, BASE - 0.15]),
            W.at([LEFT + cell * 1.5, BASE - 0.2]),
            N.at([RIGHT - cell * 0.5, BASE - 0.05]),
            ONE_MINUS_W_N.at([RIGHT - cell * 0.5, BASE - 0.12]),
            P_X.at([LEFT + first_w * 0.5, BASE + 0.05]),
            SURPRISE.at([
                LEFT + first_w * 0.5,
                BASE + 0.03 + (-first.ln() as f32) * PER_NAT,
            ]),
            H.at([(LEFT + RIGHT) / 2., BASE + 0.03 + h as f32 * PER_NAT]),
            DRAWS.at([RIGHT, BASE + 0.03]),
        ],
    )
}

pub static ENTROPY_SPEC: Spec = Spec {
    after: Some(entropy_after),
    ..Spec::new(
        entropy_form,
        entropy_rows,
        entropy_draw,
        entropy_plot,
        entropy_places,
    )
};

pub const ENTROPY: Lens = Lens {
    params: ENTROPY_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("entropy", |seed| {
        Box::new(Algebra::seeded(&ENTROPY_SPEC, ENTROPY_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn ran(values: &[f64], rounds: f64, seed: u64) -> Algebra {
        let mut m = Algebra::seeded(&ENTROPY_SPEC, ENTROPY_PARAMS, seed);
        m.set(values);
        m.run
            .step(crate::Dt::new(rounds * ENTROPY_TICK + 1e-9).unwrap());
        m
    }

    #[test]
    fn the_mean_surprise_comes_to_minus_the_sum_of_p_ln_p() {
        for (k, &(n, w)) in [(5., 0.6), (2., 0.98), (8., 0.1), (8., 0.98)]
            .iter()
            .enumerate()
        {
            let m = ran(&[n, w], 100., 2 + k as u64);
            let draws = 100. * ENTROPY_DRAWS as f64;
            assert_eq!(m.run.get("draws"), draws);
            // The chances, summed one by one apart from the form: each w times the one before.
            let mut p: Vec<f64> = vec![1.];
            for _ in 1..n as usize {
                let last = p.last().copied().unwrap_or(1.);
                p.push(last * w);
            }
            let z: f64 = p.iter().sum();
            let h: f64 = p.iter().map(|q| q / z).map(|q| -q * q.ln()).sum();
            let got = m.run.get("H");
            assert!((got - h).abs() < 0.02, "{n} {w}: {got} vs {h}");
            assert!(got <= n.ln() + 0.02);
        }
    }
}
