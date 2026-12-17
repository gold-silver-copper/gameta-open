use super::thrown;
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::N;
use crate::algebra::{self, Algebra, Form, Run, Spec, Stat};
use crate::math::number::parts_taken;
use crate::math::probability::ensemble::{again_at, columns_of, count_rounds, log_rising};
use crate::math::pure;
use crate::units::Pure;
use crate::units::count::People;
use crate::units::{One, Unit};
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Series, Stage, Trace, ink, short};

const A_SMALL: Letter<Pure> = Letter::new("a");
const S: Letter<Pure> = Letter::new("s");
const F: Letter<Pure> = Letter::new("f");
const A: Letter<Pure> = Letter::new("A");
const NOT_A: Letter<Pure> = Letter::new("not A");
const A_AND_B: Letter<Pure> = Letter::new("A and B");
const CHANCE_OF_B: Letter<Pure> = Letter::new("chance of B");
const ALL_B: Letter<Pure> = Letter::new("all B");
const A_GIVEN_B: Letter<Pure> = Letter::new("A given B");

const SHARE_WITH_IT: Slider<Pure> =
    Slider::new(0, Range::new("share with it", 0.02, 0.5, 0.1).sym("a"));
const CHANCE_OF_A_POSITIVE_WITH_IT: Slider<Pure> = Slider::new(
    1,
    Range::new("chance of a positive, with it", 0.5, 1., 0.9).sym("s"),
);
const CHANCE_OF_A_POSITIVE_WITHOUT_IT: Slider<Pure> = Slider::new(
    2,
    Range::new("chance of a positive, without it", 0.02, 0.5, 0.1).sym("f"),
);
const PEOPLE_A_ROUND: Slider<People> =
    Slider::new(3, Range::new("people a round", 100., 800., 400.).whole());

pub const BAYES_PARAMS: &[Param] = &[
    SHARE_WITH_IT.param,
    CHANCE_OF_A_POSITIVE_WITH_IT.param,
    CHANCE_OF_A_POSITIVE_WITHOUT_IT.param,
    PEOPLE_A_ROUND.param,
];
/// The time between rounds of people, s.
const BAYES_TICK: f64 = 0.25;
/// The rounds before all start again.
pub const BAYES_ROUNDS: f64 = 120.;

/// Over every member and every round so far, the share of those with `given` that have
/// `a` too: n(A and B) over n(B), each member's counts held and gathered; with n(B).
fn share_given<'b, T: Unit>(
    b: &'b Build<T>,
    a: N<'b, One>,
    given: N<'b, One>,
) -> (N<'b, One>, N<'b, One>) {
    let nb = b.hold::<Pure>(None, "n(B)");
    b.next(nb, nb + given);
    b.hush(nb);
    let nab = b.hold::<Pure>(None, "n(A and B)");
    b.next(nab, nab + a * given);
    b.hush(nab);
    let all_b = b.gather(Stat::Sum, nb, ALL_B.name);
    let all_ab = b.gather(Stat::Sum, nab, "all A and B");
    (all_ab / all_b, all_b)
}

/// Conditional chance's own law, as a part of another lens's form (an ensemble, each member
/// 1 or 0 for `a` and for `given` every round): the share of the times `given` held that `a`
/// held too, P(A | B) = n(A and B)/n(B), marked there as this lens.
pub fn chance_given<'b, T: Unit>(b: &'b Build<T>, a: N<'b, One>, given: N<'b, One>) -> N<'b, One> {
    b.entry("conditional", || {
        let (g, _) = share_given(b, a, given);
        b.mark(g, "the chance, given", 0., Some("conditional"));
        g
    })
}

/// [`chance_given`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let half = b.number(0.5);
    let a = b.less(b.draw(None, "u"), half);
    let c = b.less(b.draw(None, "v"), half);
    chance_given(&b, a, c);
    b.finish()
}

/// One person's formulas, run as an ensemble of people tested each round: A (has it) with
/// chance a from one draw; B (a positive) from another, with chance s·A + f·(1 − A); each
/// counts its positives and its positives with A; over everyone, A given B is the share of
/// the positives that have it.
pub fn bayes_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(SHARE_WITH_IT, A_SMALL);
    let s = b.slider(CHANCE_OF_A_POSITIVE_WITH_IT, S);
    let fp = b.slider(CHANCE_OF_A_POSITIVE_WITHOUT_IT, F);
    b.many(400, crate::step!(BAYES_TICK));
    let who = b.site();
    let u = thrown(&b, Some(who), "U");
    let has = b.named(b.less(u, a), A);
    let one = b.number(1.);
    let not = b.named(one - has, NOT_A);
    let without = not * fp;
    b.term(without, "positives without it");
    let pb = b.named(has * s + without, CHANCE_OF_B);
    let v = thrown(&b, Some(who), "V");
    b.join(v, u);
    let pos = b.name::<Pure>(b.less(v, pb), "B");
    b.named(has * pos, A_AND_B);
    count_rounds(&b);
    let (g, _) = share_given(&b, has, pos);
    let g = b.named(g, A_GIVEN_B);
    b.root(g);
    b.finish()
}

pub fn bayes_law(a: f64, s: f64, f: f64) -> (f64, f64) {
    let b = a * s + (1. - a) * f;
    (if b > 0. { a * s / b } else { 0. }, b)
}

fn law_of(run: &Run) -> (f64, f64) {
    bayes_law(run.get_param(0), run.get_param(1), run.get_param(2))
}

fn bayes_after(run: &mut Run) {
    run.resize(run.get_param(3).round() as usize);
    again_at(run, "rounds", BAYES_ROUNDS);
    let tested = run.get("rounds") * run.members() as f64;
    log_rising(run, tested, A_GIVEN_B.name);
}

/// The two shares, each once there is something to share: the positives among the tested
/// once anyone is, those with it among the positives once there is a positive.
fn bayes_rows(run: &Run) -> Vec<Observable> {
    let (given, b) = law_of(run);
    let tested = run.get("rounds") * run.members() as f64;
    let positives = run.get(ALL_B.name);
    let mut rows = Vec::new();
    if positives > 0. {
        rows.push(
            // The positives with it, as parts of all the positives: fractions' own law.
            Row::new(
                "A given B",
                pure(parts_taken(
                    run.get("all A and B").round().max(0.) as u32,
                    positives,
                )),
            )
            .against(pure(given))
            .spread(pure((given * (1. - given) / positives).sqrt()))
            .row(),
        );
    }
    if tested > 0. {
        rows.push(
            Row::new("share of positives", pure(positives / tested))
                .against(pure(b))
                .spread(pure((b * (1. - b) / tested).sqrt()))
                .row(),
        );
    }
    rows.push(Count::new("people tested", tested.round().max(0.) as u64, "people").row());
    rows
}

/// A box on the stage: its top-left and bottom-right corners.
type Rect = ([f32; 2], [f32; 2]);

/// The square of everyone: across, A's share a; up, each column's chance of a positive.
const SQ: Rect = ([0.12, 0.16], [0.9, 0.88]);
/// The positives so far, as one bar: those with A beneath, those without above.
const BAR: Rect = ([1.12, 0.16], [1.32, 0.88]);

/// The column of A (true) or of not A, and its positive part, on the stage.
fn column(run: &Run, a_side: bool) -> (Rect, Rect) {
    let (min, max) = SQ;
    let a = run.get_param(0).clamp(0., 1.) as f32;
    let split = min[0] + (max[0] - min[0]) * a;
    let (x0, x1) = if a_side {
        (min[0], split)
    } else {
        (split, max[0])
    };
    let chance = run.get_param(if a_side { 1 } else { 2 }).clamp(0., 1.) as f32;
    let y = max[1] - (max[1] - min[1]) * chance;
    (([x0, min[1]], [x1, max[1]]), ([x0, y], [x1, max[1]]))
}

fn bayes_draw(run: &Run, stage: &mut Stage) {
    let [has, pos] = columns_of(run, [A.name, "B"]);
    let who = |a: bool, b: bool| {
        has.iter()
            .zip(&pos)
            .filter(|(x, y)| (**x > 0.5) == a && (**y > 0.5) == b)
            .count()
    };
    for a_side in [true, false] {
        let (whole, positive) = column(run, a_side);
        let tint = if a_side { ink::VIOLET } else { ink::DIM };
        stage.rect(whole.0, whole.1, 0.003, tint, 0.9, 0.);
        stage.rect(positive.0, positive.1, 0.003, ink::GOLD, 0.25, 0.);
        // This round's people, each in the part of the square its draws put it in.
        let pad = 0.008;
        let negative = (whole.0, [whole.1[0], positive.0[1]]);
        for (part, b) in [(positive, true), (negative, false)] {
            let n = who(a_side, b);
            let c = match (a_side, b) {
                (true, true) => ink::GOLD,
                (false, true) => ink::WARM,
                (true, false) => ink::VIOLET,
                (false, false) => ink::DIM,
            };
            stage.grid(
                [part.0[0] + pad, part.0[1] + pad],
                [part.1[0] - pad, part.1[1] - pad],
                n,
                |_| Some((c, 0.9, if b { 0.4 } else { 0. })),
            );
        }
        stage.tag(
            [whole.0[0] + 0.012, SQ.0[1] + 0.035],
            if a_side { "A" } else { "not A" },
            if a_side { ink::INK } else { ink::MUTED },
            Anchor::Start,
        );
    }
    stage.tag([SQ.0[0] - 0.02, SQ.1[1]], "B", ink::GOLD, Anchor::End);
    // Every positive so far: the share that has A, against Bayes.
    let given = run.get(A_GIVEN_B.name).clamp(0., 1.) as f32;
    let (min, max) = BAR;
    let y = max[1] - (max[1] - min[1]) * given;
    stage.rect([min[0], y], max, 0.003, ink::GOLD, 0.9, 0.5);
    stage.rect(min, [max[0], y], 0.003, ink::WARM, 0.6, 0.1);
    if given > 0.08 {
        stage.tag(
            [min[0] + 0.012, max[1] - 0.03],
            "A",
            ink::INK,
            Anchor::Start,
        );
    }
    if given < 0.92 {
        stage.tag(
            [min[0] + 0.012, min[1] + 0.035],
            "not A",
            ink::INK,
            Anchor::Start,
        );
    }
    let (law, _) = law_of(run);
    let ly = max[1] - (max[1] - min[1]) * law as f32;
    stage.line(
        [min[0] - 0.03, ly],
        [max[0] + 0.03, ly],
        0.0025,
        ink::INK,
        0.9,
        0.2,
    );
    stage.tag(
        [max[0] + 0.04, ly],
        format!("Bayes {}", short(law)),
        ink::INK,
        Anchor::Start,
    );
    stage.tag(
        [max[0] + 0.04, min[1] + 0.02],
        format!("{} positives", run.get(ALL_B.name)),
        ink::MUTED,
        Anchor::Start,
    );
    stage.tag(
        [max[0] + 0.04, max[1] - 0.02],
        format!("A given B {}", short(run.get(A_GIVEN_B.name))),
        ink::GOLD,
        Anchor::Start,
    );
}

fn bayes_plot(run: &Run) -> Plot {
    let (law, _) = law_of(run);
    let most = BAYES_ROUNDS * run.members() as f64;
    Plot {
        x: Axis::new("people tested", 0., most),
        y: Axis::new("A given B", 0., 1.),
        series: vec![
            Series::measured("so far", Trace::Line, run.log.clone(), ink::GOLD),
            Series::theory("a·s/(a·s + (1 − a)·f)", Trace::Level, vec![[0., law]]),
        ],
    }
}

fn bayes_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ((wa, pa), (wn, pn)) = (column(run, true), column(run, false));
    let mid = |r: Rect| [(r.0[0] + r.1[0]) / 2., (r.0[1] + r.1[1]) / 2.];
    let (min, max) = BAR;
    let given = run.get(A_GIVEN_B.name).clamp(0., 1.) as f32;
    let y = max[1] - (max[1] - min[1]) * given;
    algebra::places(
        run,
        &[
            A_SMALL.at([wa.1[0], SQ.0[1]]),
            S.at([mid(pa)[0], pa.0[1]]),
            F.at([mid(pn)[0], pn.0[1]]),
            A.at(mid((wa.0, [wa.1[0], pa.0[1]]))),
            NOT_A.at(mid((wn.0, [wn.1[0], pn.0[1]]))),
            A_AND_B.at(mid(pa)),
            CHANCE_OF_B.at(mid(pn)),
            ALL_B.at([(min[0] + max[0]) / 2., min[1]]),
            A_GIVEN_B.at([(min[0] + max[0]) / 2., (y + max[1]) / 2.]),
        ],
    )
}

pub static BAYES_SPEC: Spec = Spec {
    after: Some(bayes_after),
    ..Spec::new(bayes_form, bayes_rows, bayes_draw, bayes_plot, bayes_places)
};

pub const CONDITIONAL: Lens = Lens {
    formula: Some("conditional-probability"),
    params: BAYES_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("conditional", |seed| {
        Box::new(Algebra::seeded(&BAYES_SPEC, BAYES_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// A run of the lens at `values`, `rounds` rounds in.
    fn ran(values: &[f64], rounds: f64, seed: u64) -> Algebra {
        let mut m = Algebra::seeded(&BAYES_SPEC, BAYES_PARAMS, seed);
        m.set(values);
        m.run
            .step(crate::Dt::new(rounds * BAYES_TICK + 1e-9).unwrap());
        m
    }

    #[test]
    fn the_share_of_positives_that_have_it_comes_to_bayes() {
        for (k, &(a, s, f)) in [(0.1, 0.9, 0.1), (0.02, 0.99, 0.05), (0.4, 0.6, 0.3)]
            .iter()
            .enumerate()
        {
            let m = ran(&[a, s, f, 800.], 100., 7 + k as u64);
            assert_eq!(m.run.get("rounds"), 100.);
            let p = a * s / (a * s + (1. - a) * f);
            let positives = m.run.get("all B");
            let sd = (p * (1. - p) / positives).sqrt();
            let got = m.run.get("A given B");
            assert!(
                (got - p).abs() < 4. * sd,
                "{a} {s} {f}: {got} vs {p} ± {sd}"
            );
            let b = a * s + (1. - a) * f;
            let share = positives / 80_000.;
            assert!((share - b).abs() < 4. * (b * (1. - b) / 80_000.).sqrt());
        }
    }

    /// Before anyone is tested the share of positives is 0/0, and A given B is 0/0 until the
    /// first positive: at the defaults a 0 shown would read against a·s + (1 − a)·f =
    /// 0.1·0.9 + 0.9·0.1 = 0.18 and against 0.09/0.18 = 0.5. Neither is shown till then.
    #[test]
    fn no_share_is_shown_before_there_is_anything_to_share() {
        let m = ran(&[0.1, 0.9, 0.1, 400.], 0., 3);
        assert_eq!(m.run.get("rounds"), 0.);
        let rows = m.observables();
        for name in ["share of positives", "A given B"] {
            assert!(rows.iter().all(|o| o.name() != name), "{name}");
        }
        assert!(rows.iter().all(|o| o.value().is_finite()));
    }

    #[test]
    fn the_same_seed_gives_the_same_run() {
        let a = ran(&[0.2, 0.8, 0.2, 300.], 30., 11);
        let b = ran(&[0.2, 0.8, 0.2, 300.], 30., 11);
        assert_eq!(a.run.get("A given B"), b.run.get("A given B"));
        assert_eq!(a.run.get("all B"), b.run.get("all B"));
    }
}
