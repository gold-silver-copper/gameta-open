//! Many studies, each the mean of n draws of a bell of spread 1 set against the claim that
//! its centre is 0: its z, and its p-value, the bell's area at least as far from 0 as z on
//! either side. When the claim is true the p-values are even on 0..1, so a share α of them
//! fall at or below α; when it is false, more.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Stat};
use crate::math::calculus::{area_of, area_under};
use crate::math::number::{size_of, square_root};
use crate::math::probability::ensemble::{again_at, columns_of, count_rounds};
use crate::math::probability::{
    bell_drawn, bell_of, chance_between, density, mean_of, rejects, share_below,
};
use crate::math::pure;
use crate::units::count::{Draws, Samples};
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const XBAR: Letter<Pure> = Letter::new("x̄");
const Z_NODE: Letter<Pure> = Letter::new("z*");
const THE_CLAIMS_BELL: Letter<Pure> = Letter::new("the claim's bell");
const P_ALPHA: Letter<Pure> = Letter::new("p ≤ α");
const REJECTED: Letter<Pure> = Letter::new("rejected");
const SHARE_WITH_P_ALPHA: Letter<Pure> = Letter::new("share with p ≤ α");
const SHARE_REJECTED: Letter<Pure> = Letter::new("share rejected");
const DELTA: Letter<Pure> = Letter::new("δ");

const DRAWS_IN_A_STUDY: Slider<Draws> = Slider::new(
    0,
    Range::new("draws in a study", 2., 50., 10.)
        .whole()
        .sym("n"),
);
const TRUE_CENTRE: Slider<Pure> = Slider::new(
    1,
    Range::new("the true centre, from the claim", 0., 1., 0.2).sym("δ"),
);
const Z_NEEDED: Slider<Pure> =
    Slider::new(2, Range::new("z needed to reject", 1., 3., 1.96).sym("z*"));
const STUDIES: Slider<Samples> =
    Slider::new(3, Range::new("studies at once", 100., 800., 400.).whole());

pub const P_PARAMS: &[Param] = &[
    DRAWS_IN_A_STUDY.param,
    TRUE_CENTRE.param,
    Z_NEEDED.param,
    STUDIES.param,
];
/// The time between rounds of studies, s.
const P_TICK: f64 = 0.5;
/// How far out the bell's tail is added up: past 8 spreads it holds less than 10⁻¹⁵.
const FAR: f64 = 8.;
/// The rounds before all start again.
const P_ROUNDS: f64 = 120.;

const N_DRAWS: Letter<Draws> = Letter::new("n");
const Z: Letter<Pure> = Letter::new("z");
const P: Letter<Pure> = Letter::new("p");
const ALPHA: Letter<Pure> = Letter::new("α");

/// The p-value's own law, as a part of another lens's form: the chance, under the claim's
/// density `f` along `x`, of a statistic at least as far out as `stat` (one tail, out to
/// `far`; double it for both), marked there as this lens.
pub fn p_value_of<'b, T: Unit>(
    b: &'b Build<T>,
    f: N<'b, One>,
    x: N<'b, One>,
    stat: N<'b, One>,
    far: N<'b, One>,
) -> N<'b, One> {
    b.entry("p-value", || {
        let p = chance_between(b, f, x, stat, far);
        b.mark(p, "the chance of one as far", 0., Some("p-value"));
        p
    })
}

static LAW: crate::law::Law = crate::law::Law::new("p-value");

/// The p-value's own law, as a law called: the chance, under the claim's density `f`, of a
/// statistic at least as far out as `stat` (one tail, out to `far`).
pub fn p_value(f: impl Fn(f64) -> f64, stat: f64, far: f64) -> f64 {
    LAW.gives(area_of(f, stat, far, 400))
}

/// [`p_value_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let x = b.axis::<Pure>(0);
    p_value_of(&b, x, x, b.number(1.), b.number(2.));
    b.finish()
}

/// One study's formulas, run as an ensemble of studies done afresh each round: its mean of n
/// draws of a bell of spread 1 about δ is δ plus a bell draw over √n; its z = mean·√n
/// against the claim 0; its p-value, twice the bell's area beyond |z|. The claim is rejected
/// at z* by the test, and α is twice the bell's area beyond z*. Over the studies so far, the
/// share with p ≤ α and the share the test rejected.
pub fn p_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.slider(DRAWS_IN_A_STUDY, N_DRAWS);
    let delta = b.slider(TRUE_CENTRE, DELTA);
    let zc = b.slider(Z_NEEDED, Z_NODE);
    b.many(400, crate::step!(P_TICK));
    let who = b.site();
    let root_n = square_root(&b, n);
    b.hush(root_n);
    let draw = bell_drawn(&b, Some(who));
    b.hush(draw);
    let mean = b.named(delta + draw / root_n, XBAR);
    let z = b.named(mean * root_n, Z);
    let size = size_of(&b, z);
    b.hush(size);
    let x = b.name::<Pure>(b.axis::<Pure>(0), "x");
    let bell = bell_of(&b, x, b.number(0.), b.number(1.));
    let bell = b.named(bell, THE_CLAIMS_BELL);
    let two = b.number(2.);
    let far = size + b.number(FAR);
    let one_tail = chance_between(&b, bell, x, size, far);
    b.hush(one_tail);
    let p = b.named(two * one_tail, P);
    let alpha = area_under(&b, bell, x, zc, zc + b.number(FAR));
    b.hush(alpha);
    let alpha = b.named(two * alpha, ALPHA);
    let small = b.named(b.less(p, alpha), P_ALPHA);
    // The test's own rule: the claim 0 outside the mean ± z*·(1/√n).
    let rejected = b.name::<Pure>(
        rejects(&b, mean, b.number(0.), b.number(1.) / root_n, zc),
        REJECTED.name,
    );
    let rounds = count_rounds(&b);
    let held_small = b.hold::<Pure>(None, "p ≤ α, a study");
    b.next(held_small, held_small + small);
    b.hush(held_small);
    let held_rejected = b.hold::<Pure>(None, "rejected, a study");
    b.next(held_rejected, held_rejected + rejected);
    b.hush(held_rejected);
    let share_small = mean_of(&b, held_small / rounds, SHARE_WITH_P_ALPHA.name);
    let share_rejected = mean_of(&b, held_rejected / rounds, SHARE_REJECTED.name);
    b.join(share_rejected, share_small);
    b.gather(Stat::Sum, rounds, "studies");
    b.root(share_small);
    b.finish()
}

fn p_after(run: &mut Run) {
    run.resize(run.get_param(3).round().max(2.) as usize);
    again_at(run, "rounds", P_ROUNDS);
}

/// The share of studies rejecting at z*: its z is a bell of spread 1 about δ√n, so
/// Φ(−z* + δ√n) + Φ(−z* − δ√n); α when δ = 0.
pub fn rejecting(n: f64, delta: f64, zc: f64) -> f64 {
    let shift = delta * n.max(1.).sqrt();
    share_below(-zc + shift) + share_below(-zc - shift)
}

fn p_rows(run: &Run) -> Vec<Observable> {
    let (n, delta, zc) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let law = rejecting(n, delta, zc);
    let done = (run.get("rounds") * run.members() as f64).max(1.);
    let sd = (law * (1. - law) / done).sqrt();
    vec![
        Row::new("share with p ≤ α", run.q(SHARE_WITH_P_ALPHA))
            .against(pure(law))
            .spread(pure(sd))
            .row(),
        Row::new("share the test rejected", run.q(SHARE_REJECTED))
            .against(pure(law))
            .spread(pure(sd))
            .row(),
        // The form's α, both tails of the bell past z* added up, against Φ.
        Row::new("α, both tails past z*", run.q(ALPHA))
            .against(pure(2. * share_below(-zc)))
            .row(),
        Count::new("studies", done.round() as u64, "studies").row(),
    ]
}

/// The bell of the claim across, its two tails past z* shaded; the studies' z as dots under
/// it, gold where p ≤ α.
const BELL: ([f32; 2], f32, f32) = ([0.15, 0.62], 1.3, 0.4);

fn on_z(z: f64) -> f32 {
    let ([x0, _], w, _) = BELL;
    x0 + w * ((z + 4.) / 8.).clamp(0., 1.) as f32
}

fn p_draw(run: &Run, stage: &mut Stage) {
    let ([x0, base], w, tall) = BELL;
    let zc = run.get_param(2);
    let peak = 1. / (2. * std::f64::consts::PI).sqrt();
    let pts: Vec<[f32; 2]> = (0..=120)
        .map(|k| {
            let z = -4. + 8. * f64::from(k) / 120.;
            let h = density(z, 0., 1.) / peak;
            [on_z(z), base - tall * h as f32]
        })
        .collect();
    stage.path(&pts, 0.003, ink::INK, 0.9, 0.2);
    for side in [-1., 1.] {
        let edge = on_z(side * zc);
        stage.line([edge, base - tall], [edge, base], 0.002, ink::GOLD, 0.8, 0.);
    }
    stage.line([x0, base], [x0 + w, base], 0.002, ink::WALL, 1., 0.);
    let [zs, ps] = columns_of(run, ["z", "p"]);
    let alpha = run.get(ALPHA.name);
    for (i, (z, p)) in zs.iter().zip(&ps).take(200).enumerate() {
        let y = base + 0.03 + 0.25 * (i % 50) as f32 / 50.;
        let col = if *p <= alpha { ink::GOLD } else { ink::VIOLET };
        stage.disc([on_z(*z), y], 0.004, col, 0.8, 0.2);
    }
    stage.tag(
        [x0, 0.08],
        format!("gold: p ≤ α = {}", crate::short(alpha)),
        ink::MUTED,
        Anchor::Start,
    );
}

fn p_plot(run: &Run) -> Plot {
    let [ps] = columns_of(run, ["p"]);
    let bars = algebra::ensemble::density_bars(&ps, 0., 1., 20);
    Plot {
        x: Axis::new("p-value", 0., 1.),
        y: Axis::new("share a unit", 0., 4.),
        series: vec![
            Series::measured("studies", Trace::Bars, bars, ink::VIOLET),
            Series::theory("even, when the claim is true", Trace::Level, vec![[0., 1.]]),
        ],
    }
}

fn p_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ([_, base], _, tall) = BELL;
    let zc = run.get_param(2);
    algebra::places(
        run,
        &[
            XBAR.at([on_z(-3.), base + 0.12]),
            Z.at([on_z(-2.), base + 0.12]),
            P.at([on_z(2.8), base + 0.12]),
            ALPHA.at([on_z(zc + 0.6), base - tall * 0.3]),
            Z_NODE.at([on_z(zc), base - tall - 0.03]),
            THE_CLAIMS_BELL.at([on_z(0.), base - tall - 0.03]),
            P_ALPHA.at([on_z(3.2), base + 0.2]),
            REJECTED.at([on_z(-3.2), base + 0.2]),
            SHARE_WITH_P_ALPHA.at([on_z(1.), 0.12]),
            SHARE_REJECTED.at([on_z(-1.), 0.12]),
            DELTA.at([on_z(-3.5), base - tall]),
            N_DRAWS.at([on_z(-3.5), base - tall + 0.08]),
        ],
    )
}

pub static P_SPEC: Spec = Spec {
    after: Some(p_after),
    ..Spec::new(p_form, p_rows, p_draw, p_plot, p_places)
};

pub const P_VALUE: Lens = Lens {
    params: P_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("p-value", |seed| {
        Box::new(Algebra::seeded(&P_SPEC, P_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn p_values_fall_below_alpha_a_share_alpha_of_the_time_when_the_claim_holds() {
        for (k, v) in [[10., 0., 1.96], [10., 0.5, 1.96], [30., 0.2, 1.]]
            .into_iter()
            .enumerate()
        {
            let mut m = Algebra::seeded(&P_SPEC, P_PARAMS, 31 + k as u64);
            m.set(&[v[0], v[1], v[2], 400.]);
            m.run.step(crate::dt!(20. * P_TICK + 1e-9));
            for o in p_rows(&m.run) {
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
        assert!((rejecting(10., 0., 1.96) - 0.05).abs() < 1e-3);
    }

    /// The form's α is both tails past z*: 0.05 at z* = 1.96 (a study that counted one tail
    /// would show 0.025).
    #[test]
    fn alpha_is_both_tails_of_the_form() {
        let mut m = Algebra::seeded(&P_SPEC, P_PARAMS, 5);
        m.set(&[10., 0., 1.96, 400.]);
        m.run.step(crate::dt!(P_TICK + 1e-9));
        let rows = p_rows(&m.run);
        let alpha = rows.iter().find(|o| o.name() == "α, both tails past z*");
        assert!(
            alpha.is_some_and(|o| (o.value() - 0.05).abs() < 1e-3
                && o.predicted().is_some_and(|p| (p - 0.05).abs() < 1e-3)),
            "{alpha:?}"
        );
    }

    /// The α row reads the form's α: the form's two tails made one (its factor 2 set to 1),
    /// the row shows one tail, 0.025, while its law stays both, 0.05.
    #[test]
    fn the_alpha_row_follows_the_forms_tails() {
        let mut m = Algebra::seeded(&P_SPEC, P_PARAMS, 5);
        m.set(&[10., 0., 1.96, 400.]);
        let alpha = m.run.form.named(ALPHA.name);
        let two = alpha.and_then(|i| m.run.form.nodes.get(i)).and_then(|n| {
            n.args.iter().copied().find(|&a| {
                m.run
                    .form
                    .nodes
                    .get(a)
                    .is_some_and(|n| n.op == algebra::Op::Const(2.))
            })
        });
        let Some(node) = two.and_then(|i| m.run.form.nodes.get_mut(i)) else {
            panic!("the form's α is no product of 2 and one tail");
        };
        node.op = algebra::Op::Const(1.);
        m.run.step(crate::dt!(P_TICK + 1e-9));
        let row = p_rows(&m.run)
            .into_iter()
            .find(|o| o.name() == "α, both tails past z*");
        assert!(
            row.is_some_and(|o| (o.value() - 0.025).abs() < 1e-3
                && o.predicted().is_some_and(|p| (p - 0.05).abs() < 1e-3)),
            "{row:?}"
        );
    }

    /// The bell drawn is the Gaussian's own law: asked wrong, the picture moves.
    #[test]
    fn the_bell_drawn_is_the_gaussians_law() {
        let m = Algebra::seeded(&P_SPEC, P_PARAMS, 5);
        let drawn = || {
            let mut s = Stage::default();
            p_draw(&m.run, &mut s);
            s
        };
        assert_ne!(drawn(), crate::law::wrong("gaussian", drawn));
    }
}
