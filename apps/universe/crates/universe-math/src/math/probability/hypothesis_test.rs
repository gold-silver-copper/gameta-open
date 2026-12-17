use super::{interval_holds, thrown};
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::N;
use crate::algebra::{self, Algebra, Form, Run, Spec, Stat};
use crate::math::algebra::summed;
use crate::math::number::square_root;
use crate::math::probability::ensemble::{again_at, columns_of, count_rounds};
use crate::math::pure;
use crate::units::Pure;
use crate::units::count::Throws;
use crate::units::{One, Unit};
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Series, Stage, Trace, ink, short};

const P0: Letter<Pure> = Letter::new("p₀");
const Z_SMALL: Letter<Pure> = Letter::new("z");
const H: Letter<Pure> = Letter::new("h");
const U_LT_P: Letter<Pure> = Letter::new("[U < p]");
const SPREAD_UNDER_P0: Letter<Pure> = Letter::new("spread under p₀");
const Z: Letter<Pure> = Letter::new("z*");
const REJECTED: Letter<Pure> = Letter::new("rejected");
const SHARE_REJECTED: Letter<Pure> = Letter::new("share rejected");

const THE_COIN_S_OWN_CHANCE: Slider<Pure> = Slider::new(
    0,
    Range::new("the coin's own chance", 0.3, 0.7, 0.6).sym("p"),
);
const THROWS_A_STUDY: Slider<Throws> = Slider::new(
    1,
    Range::new("throws a study", 10., 200., 50.)
        .whole()
        .sym("n"),
);
const Z_NEEDED_TO_REJECT: Slider<Pure> =
    Slider::new(2, Range::new("z needed to reject", 1., 3., 1.96).sym("z*"));

pub const TEST_PARAMS: &[Param] = &[
    THE_COIN_S_OWN_CHANCE.param,
    THROWS_A_STUDY.param,
    Z_NEEDED_TO_REJECT.param,
];
/// The studies each round.
const STUDIES: usize = 400;
/// The time between rounds, s.
const TEST_TICK: f64 = 0.5;
/// The rounds before all start again.
pub const TEST_ROUNDS: f64 = 60.;
/// The chance the hypothesis claims.
pub const CLAIMED: f64 = 0.5;

/// The test of a share against a claim: z = (share − claim)/se, and 1 when the claim falls
/// outside the interval share ± z*·se (so |z| > z*), else 0.
fn test_of<'b, T: Unit>(
    b: &'b Build<T>,
    share: N<'b, One>,
    claim: N<'b, One>,
    se: N<'b, One>,
    zc: N<'b, One>,
) -> (N<'b, One>, N<'b, One>) {
    let z = (share - claim) / se;
    let holds = interval_holds(b, share, claim, zc * se);
    (z, b.number(1.) - holds)
}

/// The hypothesis test's own law, as a part of another lens's form: 1 when the claim
/// `claim` is rejected by a share `share` of spread `se` under it at `zc` spreads (the claim
/// outside share ± zc·se), else 0, marked there as this lens.
pub fn rejects<'b, T: Unit>(
    b: &'b Build<T>,
    share: N<'b, One>,
    claim: N<'b, One>,
    se: N<'b, One>,
    zc: N<'b, One>,
) -> N<'b, One> {
    b.entry("hypothesis-test", || {
        let (_, r) = test_of(b, share, claim, se, zc);
        b.mark(r, "the claim rejected", 0., Some("hypothesis-test"));
        r
    })
}

/// [`rejects`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let u = b.draw(None, "u");
    rejects(&b, u, b.number(0.5), b.number(0.1), b.number(1.96));
    b.finish()
}

/// One study's formulas, run as an ensemble of studies each round: n throws of a coin of
/// chance p, its heads h = Σ k=1..n [U < p]; under the claim p₀ its share h/n spreads
/// √(p₀(1 − p₀)/n), so z = (h/n − p₀)/√(p₀(1 − p₀)/n); the claim is rejected when |z| > z*;
/// over every study, the share rejected.
pub fn test_form() -> Form {
    let b = Build::<Pure>::new();
    let p = b.slider(THE_COIN_S_OWN_CHANCE, Letter::new("p"));
    let n = b.slider(THROWS_A_STUDY, Letter::new("n"));
    let zc = b.slider(Z_NEEDED_TO_REJECT, Z);
    b.many(STUDIES, crate::step!(TEST_TICK));
    let p0 = b.constant::<Pure>(CLAIMED, P0.name);
    let who = b.site();
    let u = thrown(&b, Some(who), "U");
    let head = b.named(b.less(u, p), U_LT_P);
    let h = b.named(summed(&b, n, head), H);
    let share = b.name::<Pure>(h / n, "h/n");
    let one = b.number(1.);
    let se = b.named(square_root(&b, p0 * (one - p0) / n), SPREAD_UNDER_P0);
    let (z, reject) = test_of(&b, share, p0, se, zc);
    b.named(z, Z_SMALL);
    let reject = b.named(reject, REJECTED);
    let count = b.hold::<Pure>(None, "rejected, a study");
    b.next(count, count + reject);
    b.hush(count);
    let rounds = count_rounds(&b);
    let all = b.gather(Stat::Sum, rounds, "studies");
    let no = b.gather(Stat::Sum, count, "all rejected");
    b.hush(no);
    let rate = b.named(no / all, SHARE_REJECTED);
    b.root(rate);
    b.finish()
}

/// The law: the chance a study of n throws of a coin of chance p rejects the claim, from
/// the binomial's chances of its heads.
pub fn rejected(p: f64, n: f64, zc: f64) -> f64 {
    let n = n.round().max(1.) as usize;
    let se = (CLAIMED * (1. - CLAIMED) / n as f64).sqrt();
    let mut pmf = (1. - p).powi(n as i32);
    let mut out = 0.;
    for h in 0..=n {
        let z = (h as f64 / n as f64 - CLAIMED) / se;
        if z.abs() > zc {
            out += pmf;
        }
        pmf *= (n - h) as f64 / (h + 1) as f64 * p / (1. - p);
    }
    out
}

fn law_of(run: &Run) -> f64 {
    rejected(run.get_param(0), run.get_param(1), run.get_param(2))
}

fn test_after(run: &mut Run) {
    again_at(run, "rounds", TEST_ROUNDS);
    // The share rejected at each chance tried, the last for each.
    let (p, studies) = (run.get_param(0), run.get("studies"));
    if studies > 0.5 {
        let rate = run.get(SHARE_REJECTED.name);
        match run.log.iter_mut().find(|q| (q[0] - p).abs() < 1e-9) {
            Some(q) => q[1] = rate,
            None => run.log.push([p, rate]),
        }
    }
}

fn test_rows(run: &Run) -> Vec<Observable> {
    let law = law_of(run);
    let studies = run.get("studies").max(1.);
    vec![
        Row::new("share rejected", run.q(SHARE_REJECTED))
            .against(pure(law))
            .spread(pure((law * (1. - law) / studies).sqrt().max(0.5 / studies)))
            .row(),
        Count::new(
            "studies",
            (run.get("studies")).round().max(0.) as u64,
            "studies",
        )
        .row(),
    ]
}

/// The axis of z across the stage, and the line the studies stand on.
const Z_SPAN: f64 = 6.;
const LEFT: f32 = 0.12;
const RIGHT: f32 = 1.48;
const BASE: f32 = 0.78;
/// Bins of z a dot column covers.
const BIN: f64 = 0.25;

fn on_z(z: f64) -> f32 {
    LEFT + (RIGHT - LEFT) * ((z + Z_SPAN) / (2. * Z_SPAN)).clamp(0., 1.) as f32
}

fn test_draw(run: &Run, stage: &mut Stage) {
    let zc = run.get_param(2);
    // Where the claim is rejected, either side.
    for (a, b) in [(-Z_SPAN, -zc), (zc, Z_SPAN)] {
        stage.rect(
            [on_z(a), BASE - 0.62],
            [on_z(b), BASE],
            0.002,
            ink::HOT,
            0.15,
            0.,
        );
    }
    // The z axis, a strip under the studies with its numbers.
    stage.rect(
        [LEFT, BASE],
        [RIGHT, BASE + 0.07],
        0.001,
        ink::WALL,
        0.5,
        0.,
    );
    stage.line([LEFT, BASE], [RIGHT, BASE], 0.002, ink::MUTED, 0.9, 0.);
    stage.tag([RIGHT - 0.01, BASE + 0.045], "z", ink::INK, Anchor::End);
    for z in -5..=5 {
        let x = on_z(f64::from(z));
        stage.line([x, BASE], [x, BASE + 0.012], 0.0015, ink::DIM, 0.9, 0.);
        stage.tag(
            [x, BASE + 0.045],
            format!("{z}"),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    // This round's studies, each a dot over its z, piled in bins.
    let [zs] = columns_of(run, [Z_SMALL.name]);
    let bins = (2. * Z_SPAN / BIN) as usize;
    let bin_of = |z: f64| {
        let k = ((z + Z_SPAN) / BIN).floor();
        (0. ..bins as f64).contains(&k).then_some(k as usize)
    };
    let mut tallest = vec![0usize; bins];
    for k in zs.iter().filter_map(|z| bin_of(*z)) {
        if let Some(t) = tallest.get_mut(k) {
            *t += 1;
        }
    }
    // The dots as large as lets the tallest pile stand inside the picture.
    let most = tallest.iter().copied().max().unwrap_or(1).max(1) as f32;
    let dot = (0.56 / (2. * most + 1.2)).min(0.0095);
    let mut piles = vec![0usize; bins];
    let cell = (RIGHT - LEFT) / bins as f32;
    for z in &zs {
        let Some(k) = bin_of(*z) else {
            continue;
        };
        let Some(pile) = piles.get_mut(k) else {
            continue;
        };
        let x = LEFT + cell * (k as f32 + 0.5);
        let y = BASE - dot * (2. * *pile as f32 + 1.2);
        *pile += 1;
        let out = z.abs() > zc;
        stage.disc(
            [x, y],
            dot * 0.8,
            if out { ink::HOT } else { ink::COOL },
            0.9,
            if out { 0.5 } else { 0.2 },
        );
    }
    // The bell the claim expects, on the dots' scale: a study's z under p₀.
    let per = zs.len() as f64 * BIN;
    let bell: Vec<[f32; 2]> = (0..=160)
        .map(|i| {
            let z = -Z_SPAN + 2. * Z_SPAN * f64::from(i) / 160.;
            let d = (-z * z / 2.).exp() / (2. * std::f64::consts::PI).sqrt();
            [on_z(z), BASE - 2. * dot * (d * per) as f32]
        })
        .collect();
    stage.path(&bell, 0.002, ink::INK, 0.8, 0.2);
    let rate = run.get(SHARE_REJECTED.name);
    stage.tag(
        [on_z(zc) + 0.01, BASE - 0.58],
        format!("rejected {}", short(rate)),
        ink::HOT,
        Anchor::Start,
    );
    stage.tag(
        [on_z(zc) + 0.01, BASE - 0.53],
        format!("law {}", short(law_of(run))),
        ink::MUTED,
        Anchor::Start,
    );
}

fn test_plot(run: &Run) -> Plot {
    let (n, zc) = (run.get_param(1), run.get_param(2));
    let mut tried = run.log.clone();
    tried.sort_by(|a, b| a[0].total_cmp(&b[0]));
    Plot {
        x: Axis::new("the coin's own chance", 0.3, 0.7),
        y: Axis::new("share rejected", 0., 1.),
        series: vec![
            Series::measured("at each chance tried", Trace::Dots, tried, ink::HOT),
            Series::law("Σ over |z| > z* of the binomial", 0.3, 0.7, 81, |p| {
                rejected(p, n, zc)
            }),
        ],
    }
}

fn test_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let zc = run.get_param(2);
    let p = run.get_param(0);
    let n = run.get_param(1).max(1.);
    let mean_z = (p - CLAIMED) / (CLAIMED * (1. - CLAIMED) / n).sqrt();
    algebra::places(
        run,
        &[
            P0.at([on_z(0.), BASE + 0.02]),
            Z_SMALL.at([on_z(mean_z.clamp(-5., 5.)), BASE - 0.05]),
            H.at([on_z(mean_z.clamp(-5., 5.)), BASE - 0.15]),
            U_LT_P.at([on_z(mean_z.clamp(-5., 5.)) + 0.06, BASE - 0.1]),
            SPREAD_UNDER_P0.at([on_z(1.), BASE - 0.3]),
            Z.at([on_z(zc), BASE - 0.4]),
            REJECTED.at([on_z(zc + 0.8), BASE - 0.05]),
            SHARE_REJECTED.at([on_z(zc) + 0.1, BASE - 0.56]),
        ],
    )
}

pub static TEST_SPEC: Spec = Spec {
    after: Some(test_after),
    ..Spec::new(test_form, test_rows, test_draw, test_plot, test_places)
};

pub const HYPOTHESIS_TEST: Lens = Lens {
    params: TEST_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("hypothesis-test", |seed| {
        Box::new(Algebra::seeded(&TEST_SPEC, TEST_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn ran(values: &[f64], rounds: f64, seed: u64) -> Algebra {
        let mut m = Algebra::seeded(&TEST_SPEC, TEST_PARAMS, seed);
        m.set(values);
        m.run
            .step(crate::Dt::new(rounds * TEST_TICK + 1e-9).unwrap());
        m
    }

    /// The binomial's chance of h heads in n, from the counts of ways apart from the lens.
    fn binomial(n: usize, h: usize, p: f64) -> f64 {
        let ways = (0..h).fold(1., |w, i| w * (n - i) as f64 / (i + 1) as f64);
        ways * p.powi(h as i32) * (1. - p).powi((n - h) as i32)
    }

    #[test]
    fn the_share_rejected_comes_to_the_binomial_s_tail() {
        for (k, &(p, n, zc)) in [(0.5, 50., 1.96), (0.6, 50., 1.96), (0.55, 200., 1.)]
            .iter()
            .enumerate()
        {
            let m = ran(&[p, n, zc], 50., 8 + k as u64);
            let studies = 50. * STUDIES as f64;
            assert_eq!(m.run.get("studies"), studies);
            // |h/n − 1/2| > z*·√(1/(4n)) ⇔ |2h − n| > z*·√n.
            let law: f64 = (0..=n as usize)
                .filter(|&h| (2. * h as f64 - n).abs() > zc * n.sqrt())
                .map(|h| binomial(n as usize, h, p))
                .sum();
            assert!((rejected(p, n, zc) - law).abs() < 1e-9);
            let got = m.run.get("share rejected");
            let sd = (law * (1. - law) / studies).sqrt();
            assert!(
                (got - law).abs() < 4. * sd,
                "{p} {n} {zc}: {got} vs {law} ± {sd}"
            );
        }
        // A fair coin is rejected about as often as the tails beyond 1.96 hold: near 5 in 100.
        assert!((rejected(0.5, 200., 1.96) - 0.05).abs() < 0.015);
    }
}
