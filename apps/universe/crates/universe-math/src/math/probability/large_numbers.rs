use super::*;
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::N;
use crate::algebra::{self, Algebra, Form, Run, Spec};
use crate::math::probability::ensemble::{again_at, columns_of};
use crate::math::series::settles_from;
use crate::math::{counted, pure};
use crate::units::One;
use crate::units::Pure;
use crate::units::count::People;
use crate::units::count::Throws;
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Series, Stage, Trace, curve, ink, kit};

const J: Letter<Pure> = Letter::new("j");
const HEAD: Letter<Pure> = Letter::new("head");
const H: Letter<Pure> = Letter::new("h");
const N: Letter<Pure> = Letter::new("n");
const SHARE: Letter<Pure> = Letter::new("share");
const MEAN_SHARE: Letter<Pure> = Letter::new("mean share");
const SPREAD_OF_THE_SHARES: Letter<Pure> = Letter::new("spread of the shares");

pub const LARGE_NUMBERS: Lens = Lens {
    formula: Some("law-of-large-numbers"),
    params: SETTLE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("large-numbers", |seed| {
        Box::new(Algebra::seeded(&SETTLE_SPEC, SETTLE_PARAMS, seed))
    })
};

const THROWERS: Slider<People> = Slider::new(0, Range::new("throwers", 20., 1000., 800.).whole());
const CHANCE_OF_HEADS: Slider<Pure> = Slider::new(1, Range::new("chance of heads", 0.1, 0.9, 0.5));

pub const SETTLE_PARAMS: &[Param] = &[THROWERS.param, CHANCE_OF_HEADS.param];
const SETTLE_TICK: f64 = 1. / 30.;
/// The throws each thrower makes before all start again.
pub const SETTLE_THROWS: f64 = 400.;

const P: Letter<Pure> = Letter::new("p");

/// The share so far of `hit` (1 or 0 each tick, or any value: its mean so far) in member's
/// ticks: Σ`hit` held as `name`, over the ticks counted as `count`.
fn so_far<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    hit: N<'b, One>,
    name: &'static str,
    count: &'static str,
) -> N<'b, One> {
    let h = b.hold::<Pure>(None, name);
    let more = h + hit;
    b.next(h, more);
    let n = b.hold::<Pure>(None, count);
    let after = n + b.number(1.);
    b.next(n, after);
    more / after
}

/// The law of large numbers, as a part of another lens's form: the mean so far of `x` (a
/// hit's share, 1 or 0 each tick) over the member's ticks, its sum held as `held`, marked
/// there as this lens.
pub fn mean_so_far<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    x: N<'b, One>,
    held: &'static str,
) -> N<'b, One> {
    b.entry("large-numbers", || {
        let s = so_far(b, x, held, "ticks");
        b.mark(s, "the mean so far", 0., Some("large-numbers"));
        s
    })
}

static LAW: crate::law::Law = crate::law::Law::new("large-numbers");

/// The law of large numbers, as a law called: the mean of the values so far, `xs` (0 for none).
pub fn mean_so_far_of(xs: &[f64]) -> f64 {
    LAW.gives(xs.iter().sum::<f64>() / xs.len().max(1) as f64)
}

/// [`mean_so_far`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let u = b.draw(None, "u");
    mean_so_far(&b, u, "Σu");
    b.finish()
}

/// One thrower's formulas, run as an ensemble of throwers: a throw of chance p from its own
/// dice every tick, its heads h ← h + [U(j) < p] in n throws, its share h/n; over all
/// throwers the mean and spread of the share.
pub fn settle_form() -> Form {
    let b = Build::<Pure>::new();
    let p = b.slider(CHANCE_OF_HEADS, P);
    b.many(800, crate::step!(SETTLE_TICK));
    let who = b.site();
    b.factor(who, "independent coins");
    let u = thrown(&b, Some(who), "");
    let head = b.named(b.less(u, p), HEAD);
    let share = b.named(so_far(&b, head, H.name, N.name), SHARE);
    mean_of(&b, share, MEAN_SHARE.name);
    let spread = spread_of(&b, share, SPREAD_OF_THE_SHARES.name);
    b.root(spread);
    b.finish()
}

/// The stage's frame for throws across and the share up.
fn settle_at(n: f64, share: f64) -> [f32; 2] {
    [
        0.14 + (n / SETTLE_THROWS) as f32 * 1.0,
        0.9 - share as f32 * 0.76,
    ]
}

fn settle_after(run: &mut Run) {
    run.resize(run.get_param(0).round() as usize);
    again_at(run, N.name, SETTLE_THROWS);
    let n = run.get(N.name);
    if n < 0.5 {
        run.log.clear();
    }
    if run.log.last().is_none_or(|q| q[0] < n) {
        let sd = run.get(SPREAD_OF_THE_SHARES.name);
        run.log.push([n, sd]);
    }
    let [shares] = columns_of(run, [SHARE.name]);
    run.spots = shares.iter().map(|s| settle_at(n, *s)).collect();
}

/// The law: the shares centre on p, spread √(p(1 − p)/n); with the chance spreads of the
/// mean and the spread of N throwers.
fn settle_law(run: &Run) -> (f64, f64) {
    let (p, n) = (run.get_param(1), run.get(N.name).max(1.));
    (p, (p * (1. - p) / n).sqrt())
}

/// The tolerance the shares' spread is held to: an eighth of one throw's spread, √(p(1 − p))/8,
/// so by the law (√(p(1 − p)/N) = ε) the spread comes within it for good at throw 64.
fn settle_eps(run: &Run) -> f64 {
    let p = run.get_param(1);
    (p * (1. - p)).sqrt() / 8.
}

/// The law's throw from which the spread stays within ε: p(1 − p)/ε².
const SETTLED_AT: f64 = 64.;

/// Where the spread so far settles, by the sequence limit's own law: the first throw from
/// which every spread logged is within ε of 0.
fn settled_from(run: &Run) -> f64 {
    settles_from(&run.log, 0., settle_eps(run))
}

fn settle_rows(run: &Run) -> Vec<Observable> {
    let (p, sd) = settle_law(run);
    let m = run.members() as f64;
    let n = run.get(N.name);
    // The sequence limit's ε–N, judged once the run is well past the law's N; the throw where the
    // spread last leaves ε moves by about N·√(2/(m − 1)) between runs.
    let from = Row::new(
        "from which throw the spread stays within ε",
        counted::<Throws>(settled_from(run)),
    );
    let from = if n >= 2.5 * SETTLED_AT {
        from.against(counted(SETTLED_AT))
            .spread(counted(SETTLED_AT * (2. / (m - 1.).max(1.)).sqrt()))
            .row()
    } else {
        from.row()
    };
    vec![
        Row::new("spread of the shares", run.q(SPREAD_OF_THE_SHARES))
            .against(pure(sd))
            .spread(pure(sd / (2. * (m - 1.)).sqrt()))
            .row(),
        Row::new("mean share", run.q(MEAN_SHARE))
            .against(pure(p))
            .spread(pure(sd / m.sqrt()))
            .row(),
        from,
        Count::new("throws", n.round().max(0.) as u64, "throws").row(),
    ]
}

/// The throwers as dots at their share after the throws so far, the measured spread
/// either side of p as it narrowed, the law's two spreads, and the watched thrower's way.
fn settle_draw(run: &Run, stage: &mut Stage) {
    let p = run.get_param(1);
    stage.line(
        settle_at(0., 0.),
        settle_at(SETTLE_THROWS, 0.),
        0.001,
        ink::DIM,
        0.8,
        0.,
    );
    stage.line(
        settle_at(0., 1.),
        settle_at(SETTLE_THROWS, 1.),
        0.001,
        ink::DIM,
        0.8,
        0.,
    );
    stage.line(
        settle_at(0., p),
        settle_at(SETTLE_THROWS, p),
        0.0014,
        ink::INK,
        0.6,
        0.,
    );
    for side in [-1., 1.] {
        let law: Vec<[f32; 2]> = curve(1., SETTLE_THROWS, 160, |n| {
            p + side * (p * (1. - p) / n).sqrt()
        })
        .iter()
        .map(|q| settle_at(q[0], q[1].clamp(0., 1.)))
        .collect();
        stage.path(&law, 0.0016, ink::INK, 0.8, 0.2);
        let measured: Vec<[f32; 2]> = run
            .log
            .iter()
            .map(|q| settle_at(q[0], (p + side * q[1]).clamp(0., 1.)))
            .collect();
        stage.path(&measured, 0.0022, ink::VIOLET, 0.9, 0.4);
    }
    let h = run.history_of(SHARE);
    let n = run.get(N.name) as usize;
    let k = h.len();
    let pts: Vec<[f32; 2]> = h
        .iter()
        .skip(k.saturating_sub(n))
        .enumerate()
        .map(|(i, q)| settle_at((i + 1 + n.saturating_sub(k.min(n))) as f64, q[1]))
        .collect();
    stage.path(&pts, 0.0016, ink::GOLD, 0.7, 0.2);
    let watched = run.watched();
    for (i, q) in run.spots.iter().enumerate() {
        if i != watched {
            stage.disc(*q, 0.004, ink::COOL, 0.8, 0.4);
        }
    }
    if let Some(q) = run.spots.get(watched) {
        kit::ball(stage, *q, 0.009, ink::GOLD, 0.6);
    }
    // The throw from which the spread has stayed within ε, by the sequence limit's law.
    let from = settled_from(run);
    if from <= run.get(N.name) {
        let (a, b) = (settle_at(from, 0.), settle_at(from, 1.));
        stage.line(a, b, 0.0014, ink::GREEN, 0.7, 0.);
        stage.tag(
            [b[0] + 0.01, b[1] - 0.02],
            format!("within ε from throw {}", crate::short(from)),
            ink::GREEN,
            Anchor::Start,
        );
    }
    for (v, t) in [(0., "0"), (1., "1")] {
        let a = settle_at(0., v);
        stage.tag([a[0] - 0.02, a[1]], t, ink::MUTED, Anchor::End);
    }
    stage.tag(
        [0.06, 0.06],
        format!(
            "{} throwers, {} throws each",
            run.members(),
            run.get(N.name)
        ),
        ink::MUTED,
        Anchor::Start,
    );
}

fn settle_plot(run: &Run) -> Plot {
    let p = run.get_param(1);
    Plot {
        x: Axis::new("throws", 0., SETTLE_THROWS),
        y: Axis::new("spread of the shares", 0., 0.5),
        series: vec![
            Series::measured("throwers", Trace::Line, run.log.clone(), ink::VIOLET),
            Series::law("√(p(1 − p)/n)", 1., SETTLE_THROWS, 160, |n| {
                (p * (1. - p) / n).sqrt()
            }),
            Series::theory("ε", Trace::Level, vec![[0., settle_eps(run)]]),
        ],
    }
}

fn settle_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let me = run.spots.get(run.watched()).copied().unwrap_or([0.6, 0.5]);
    let n = run.get(N.name);
    let (p, sd) = settle_law(run);
    algebra::places(
        run,
        &[
            J.at(me),
            HEAD.at(me),
            H.at(me),
            N.at(me),
            SHARE.at(me),
            P.at(settle_at(0., p)),
            MEAN_SHARE.at(settle_at(n, p)),
            SPREAD_OF_THE_SHARES.at(settle_at(n, (p + sd).min(1.))),
        ],
    )
}

pub static SETTLE_SPEC: Spec = Spec {
    after: Some(settle_after),
    ..Spec::new(
        settle_form,
        settle_rows,
        settle_draw,
        settle_plot,
        settle_places,
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_shares_settle_on_the_chance_as_one_over_the_root_of_the_throws() {
        let mut m = Algebra::seeded(&SETTLE_SPEC, SETTLE_PARAMS, 21);
        m.set(&[400., 0.3]);
        for throws in [10., 90., 300.] {
            // A throw a frame, as the app shows them, so the spread is logged at each.
            while m.run.get("n") < throws {
                m.step(crate::dt!(SETTLE_TICK + 1e-9));
            }
            assert_eq!(m.run.get("n"), throws);
            for o in settle_rows(&m.run) {
                if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                    assert!(
                        (o.value() - p).abs() < 3. * sd,
                        "{throws} {}: {} vs {p} ± {sd}",
                        o.name(),
                        o.value()
                    );
                }
            }
        }
        m.switch(0, false);
        m.run.step(crate::dt!(50. * SETTLE_TICK + 1e-9));
        assert!(m.run.get("spread of the shares") < 1e-12);
    }
}
