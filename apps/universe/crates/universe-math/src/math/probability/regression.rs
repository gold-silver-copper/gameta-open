//! Two tests of the same people: each score is what a person can do plus that day's luck.
//! Those who came top the first time come, on average, less far above the mean the second:
//! by the share of a score's spread that is ability, 1/(1 + s²), the slope of the second score
//! on the first.

use super::{bell_drawn, covariance_of, mean_of, spread_of};
use crate::Count;
use crate::Row;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::N;
use crate::algebra::{self, Algebra, Form, Run, Spec, Stat};
use crate::kit;
use crate::math::number::{square_root, squared};
use crate::math::probability::ensemble::{again_at, columns_of, count_rounds};
use crate::math::pure;
use crate::units::One;
use crate::units::Pure;
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Series, Stage, Trace, ink, short};
use crate::{Range, Slider};

const SLOPE: Letter<Pure> = Letter::new("slope of y on x");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");
const ABILITY: Letter<Pure> = Letter::new("ability");
const S_E1: Letter<Pure> = Letter::new("s·e₁");
const TOP_TENTHS_LINE: Letter<Pure> = Letter::new("top tenth's line");
const TOP: Letter<Pure> = Letter::new("top");
const TOP_TENTHS_FIRST: Letter<Pure> = Letter::new("top tenth's first");
const TOP_TENTHS_SECOND: Letter<Pure> = Letter::new("top tenth's second");
const SECOND_OVER_FIRST: Letter<Pure> = Letter::new("second over first");
const COV_X_Y: Letter<Pure> = Letter::new("cov(x, y)");
const VAR_X: Letter<Pure> = Letter::new("var(x)");

const LUCK: Slider<Pure> = Slider::new(
    0,
    Range::new("luck's spread, over ability's", 0.1, 2., 1.).sym("s"),
);

pub const REG_PARAMS: &[Param] = &[LUCK.param];
/// The people tested each round.
pub const CLASS: usize = 600;
/// The time between rounds, s.
const REG_TICK: f64 = 0.25;
/// The rounds before all start again.
pub const REG_ROUNDS: f64 = 160.;
/// How many spreads above the mean the top tenth begins: Φ⁻¹(0.9).
const TOP_TENTH: f64 = 1.281_551_565_545;

/// One person's formulas, run as an ensemble of people each round: their ability a, μ and a
/// draw of the bell, and two days' luck e₁, e₂, each a draw of the bell; the scores x = a +
/// s·e₁ and y = a + s·e₂; in the top tenth of the first test when x is past μ + 1.28√(1 +
/// s²). Over everyone, the slope of y on x, cov(x, y)/var(x), and the top tenth's mean second
/// score over its mean first, each from the mean.
pub fn reg_form() -> Form {
    let b = Build::<Pure>::new();
    let s = b.slider(LUCK, Letter::new("s"));
    b.many(CLASS, crate::step!(REG_TICK));
    let who = b.site();
    let mu = b.constant::<Pure>(MEAN, "μ");
    b.hush(mu);
    let drawn = bell_drawn(&b, Some(who));
    let a = b.named(mu + drawn, ABILITY);
    let e1 = bell_drawn(&b, Some(who));
    b.join(e1, drawn);
    let e1 = b.name::<Pure>(e1, "e₁");
    b.hush(e1);
    let e2 = bell_drawn(&b, Some(who));
    b.join(e2, drawn);
    let e2 = b.name::<Pure>(e2, "e₂");
    b.hush(e2);
    let luck1 = b.named(s * e1, S_E1);
    b.term(luck1, "the first day's luck");
    let x = b.named(a + luck1, X);
    let y = b.named(a + s * e2, Y);
    let one = b.number(1.);
    let ss = squared(&b, s);
    b.hush(ss);
    let wide = square_root(&b, one + ss);
    b.hush(wide);
    let line = b.named(mu + b.number(TOP_TENTH) * wide, TOP_TENTHS_LINE);
    let top = b.named(b.less(line, x), TOP);
    let rounds = count_rounds(&b);
    let people = b.gather(Stat::Sum, rounds, "people");
    b.hush(people);
    let keep = |of: N<'_, One>, held: &'static str, all: &'static str| {
        let h = b.hold::<Pure>(None, held);
        b.next(h, h + of);
        b.hush(h);
        let g = b.gather(Stat::Sum, h, all);
        b.hush(g);
        g
    };
    let cov = b.named(covariance_of(&b, x, y), COV_X_Y);
    let mx = mean_of(&b, keep_mean(&b, x, rounds, "Σx, a person"), "E[x]");
    b.hush(mx);
    let exx = mean_of(&b, keep_mean(&b, x * x, rounds, "Σx², a person"), "E[x²]");
    b.hush(exx);
    b.join(exx, mx);
    // How far the second scores spread, read as a row: no card of its own.
    let sy = spread_of(&b, y, "spread of the second scores");
    b.hush(sy);
    b.join(sy, mx);
    let var = b.named(exx - mx * mx, VAR_X);
    b.named(cov / var, SLOPE);
    let st = keep(top, "Σtop, a person", "Σtop");
    let stx = keep(top * x, "Σtop·x, a person", "Σtop·x");
    let sty = keep(top * y, "Σtop·y, a person", "Σtop·y");
    // The top tenth's mean scores, each from the mean μ.
    let first = (stx - mu * st) / st;
    let second = (sty - mu * st) / st;
    b.named(mu + first, TOP_TENTHS_FIRST);
    b.named(mu + second, TOP_TENTHS_SECOND);
    let back = b.named(second / first, SECOND_OVER_FIRST);
    let share = b.name::<Pure>(st / people, "share in the top");
    b.hush(share);
    b.root(back);
    b.finish()
}

/// Each member's `x` added up as `held`, over its rounds so far.
fn keep_mean<'b>(
    b: &'b Build<Pure>,
    x: N<'b, One>,
    rounds: N<'b, One>,
    held: &'static str,
) -> N<'b, One> {
    let h = b.hold::<Pure>(None, held);
    b.next(h, h + x);
    b.hush(h);
    h / rounds
}

pub fn reg_law(s: f64) -> f64 {
    1. / (1. + s * s)
}

fn reg_after(run: &mut Run) {
    again_at(run, "rounds", REG_ROUNDS);
}

fn reg_rows(run: &Run) -> Vec<Observable> {
    let rho = reg_law(run.get_param(0));
    let n = run.get("people").max(1.);
    let top = (n * 0.1).max(1.);
    vec![
        Row::new("top tenth's second over first", run.q(SECOND_OVER_FIRST))
            .against(pure(rho))
            .spread(pure(1.2 / top.sqrt()))
            .row(),
        Row::new("slope of the second score on the first", run.q(SLOPE))
            .against(pure(rho))
            .spread(pure(((1. - rho * rho) / n).sqrt().max(1e-4) * 1.5))
            .row(),
        Row::new(
            "share in the top tenth",
            run.q(Letter::<Pure>::new("share in the top")),
        )
        .against(pure(0.1))
        .spread(pure((0.09 / n).sqrt()))
        .row(),
        // Ability and the second day's luck: √(1 + s²) together.
        Row::new(
            "spread of the second scores",
            run.q(Letter::<Pure>::new("spread of the second scores")),
        )
        .against(pure((1. + run.get_param(0).powi(2)).sqrt()))
        .spread(pure(
            (1. + run.get_param(0).powi(2)).sqrt() / (2. * run.members().max(2) as f64).sqrt(),
        ))
        .row(),
        Count::new("people", (n).round().max(0.) as u64, "people").row(),
    ]
}

/// The scores' mean, the ability's.
const MEAN: f64 = 2.;

/// The scatter's box: first score across, second up, each R spreads either side of the mean.
const BOX: ([f32; 2], [f32; 2]) = ([0.32, 0.1], [1.1, 0.88]);
const R: f64 = 3.5;

fn on_box(run: &Run, x: f64, y: f64) -> [f32; 2] {
    let w = (1. + run.get_param(0).powi(2)).sqrt() * R;
    let (min, max) = BOX;
    let fx = ((x - MEAN + w) / (2. * w)).clamp(0., 1.) as f32;
    let fy = ((y - MEAN + w) / (2. * w)).clamp(0., 1.) as f32;
    [
        min[0] + (max[0] - min[0]) * fx,
        max[1] - (max[1] - min[1]) * fy,
    ]
}

fn reg_draw(run: &Run, stage: &mut Stage) {
    let (min, max) = BOX;
    stage.rect(min, max, 0.002, ink::WALL, 0.9, 0.);
    let w = (1. + run.get_param(0).powi(2)).sqrt() * R;
    stage.line(
        on_box(run, MEAN - w, MEAN - w),
        on_box(run, MEAN + w, MEAN + w),
        kit::pen::FINE,
        ink::DIM,
        0.9,
        0.,
    );
    let [xs, ys, tops] = columns_of(run, [X.name, Y.name, TOP.name]);
    for ((x, y), t) in xs.iter().zip(&ys).zip(&tops) {
        let top = *t > 0.5;
        stage.disc(
            on_box(run, *x, *y),
            0.0045,
            if top { ink::GOLD } else { ink::COOL },
            0.85,
            if top { 0.4 } else { 0.1 },
        );
    }
    let slope = run.get(SLOPE.name);
    stage.line(
        on_box(run, MEAN - w, MEAN - w * slope),
        on_box(run, MEAN + w, MEAN + w * slope),
        kit::pen::LINE,
        ink::VIOLET,
        0.9,
        0.3,
    );
    let line = run.get(TOP_TENTHS_LINE.name);
    stage.line(
        on_box(run, line, MEAN - w),
        on_box(run, line, MEAN + w),
        kit::pen::HAIR,
        ink::GOLD,
        0.7,
        0.,
    );
    // The top tenth's means: where they stood first, and where they came the second time.
    let (a, b) = (
        run.get(TOP_TENTHS_FIRST.name),
        run.get(TOP_TENTHS_SECOND.name),
    );
    if a.is_finite() && b.is_finite() {
        stage.arrow(
            on_box(run, a, a),
            on_box(run, a, b),
            kit::pen::LINE,
            ink::HOT,
            0.95,
            0.5,
        );
        stage.disc(on_box(run, a, b), 0.01, ink::HOT, 1., 0.6);
    }
    stage.tag(
        [max[0] + 0.03, 0.45],
        format!(
            "second over first {}",
            short(run.get(SECOND_OVER_FIRST.name))
        ),
        ink::HOT,
        Anchor::Start,
    );
    stage.tag(
        [max[0] + 0.03, 0.51],
        format!("1/(1 + s²) {}", short(reg_law(run.get_param(0)))),
        ink::MUTED,
        Anchor::Start,
    );
    stage.tag(
        [(min[0] + max[0]) / 2., max[1] + 0.04],
        "first score",
        ink::MUTED,
        Anchor::Middle,
    );
    stage.tag(
        [min[0] - 0.02, (min[1] + max[1]) / 2.],
        "second",
        ink::MUTED,
        Anchor::End,
    );
}

fn reg_plot(run: &Run) -> Plot {
    let s = run.get_param(0);
    Plot {
        x: Axis::new("luck's spread, over ability's", 0., 2.1),
        y: Axis::new("second over first", 0., 1.05),
        series: vec![
            Series::measured(
                "the top tenth",
                Trace::Dots,
                vec![[s, run.get(SECOND_OVER_FIRST.name)]],
                ink::HOT,
            ),
            Series::law("1/(1 + s²)", 0.05, 2.1, 80, reg_law),
        ],
    }
}

fn reg_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, b) = (
        run.get(TOP_TENTHS_FIRST.name),
        run.get(TOP_TENTHS_SECOND.name),
    );
    let line = run.get(TOP_TENTHS_LINE.name);
    let me = (run.get(X.name), run.get(Y.name));
    algebra::places(
        run,
        &[
            X.at(on_box(run, me.0, MEAN)),
            Y.at(on_box(run, MEAN, me.1)),
            ABILITY.at(on_box(run, me.0, me.1)),
            S_E1.at(on_box(run, (me.0 + MEAN) * 0.5, me.1)),
            TOP_TENTHS_LINE.at(on_box(run, line, MEAN)),
            TOP.at(on_box(run, line, line)),
            TOP_TENTHS_FIRST.at(on_box(run, a, a)),
            TOP_TENTHS_SECOND.at(on_box(run, a, b)),
            SECOND_OVER_FIRST.at([BOX.1[0] + 0.05, 0.45]),
            SLOPE.at(on_box(run, MEAN - 2., MEAN - 2. * run.get(SLOPE.name))),
            COV_X_Y.at(on_box(run, MEAN - 1., MEAN - 1.5)),
            VAR_X.at(on_box(run, MEAN + 1., MEAN - 1.5)),
        ],
    )
}

pub static REG_SPEC: Spec = Spec {
    after: Some(reg_after),
    ..Spec::new(reg_form, reg_rows, reg_draw, reg_plot, reg_places)
};

pub const REGRESSION: Lens = Lens {
    params: REG_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Test again"),
    ..crate::math::spine::lens_of("regression", |seed| {
        Box::new(Algebra::seeded(&REG_SPEC, REG_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn ran(s: f64, rounds: f64, seed: u64) -> Algebra {
        let mut m = Algebra::seeded(&REG_SPEC, REG_PARAMS, seed);
        m.set(&[s]);
        m.run
            .step(crate::Dt::new(rounds * REG_TICK + 1e-9).unwrap());
        m
    }

    #[test]
    fn the_top_fall_back_by_ability_s_share_of_the_spread() {
        for (k, &s) in [1., 0.3, 2.].iter().enumerate() {
            let m = ran(s, 120., 4 + k as u64);
            let n = 120. * CLASS as f64;
            assert_eq!(m.run.get("people"), n);
            // Ability's variance over a score's: 1/(1 + s²), the two scores sharing only it.
            let rho = 1. / (1. + s * s);
            let slope = m.run.get("slope of y on x");
            assert!((slope - rho).abs() < 0.02, "{s}: slope {slope} vs {rho}");
            let back = m.run.get("second over first");
            assert!((back - rho).abs() < 0.04, "{s}: {back} vs {rho}");
            assert!((m.run.get("share in the top") - 0.1).abs() < 0.01);
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_falling_back() {
        // Without ability the two scores share nothing: the top come back to the middle.
        let mut m = ran(1., 0., 3);
        m.switch(0, false);
        m.run.step(crate::dt!(60. * REG_TICK + 1e-9));
        assert!(m.run.get("second over first").abs() < 0.1);
        // Without the first day's luck the top are chosen by ability alone and keep their place.
        let mut m = ran(1., 0., 3);
        m.switch(1, false);
        m.run.step(crate::dt!(60. * REG_TICK + 1e-9));
        assert!(m.run.get("second over first") > 0.9);
    }
}
