//! An epidemic in a town of people who meet: one person's formulas, run as an ensemble.
//! Every tick each person meets one other, paired by chance; a well person who meets a sick
//! one catches it with chance β·Δt, and a sick person gets well with chance γ·Δt. Over the
//! town the sick, the well and the recovered are counted, and the new cases and recoveries
//! of every tick are added up beside the counts the SIR equations' terms β·S·I/N and γ·I
//! give for the town as it was at that tick.

use crate::algebra::{Algebra, Form, Letter, Run, Spec, Stat};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Series, Stage, Trace, ink, kit};

pub const PEOPLE: usize = 900;
/// The time between meetings, days.
pub const DT: f64 = 0.1;
/// How many are sick at the start.
pub const FIRST_SICK: f64 = 5.;
/// The days the town is watched before it starts again.
pub const DAYS: f64 = 90.;
/// The town's counts: the well, the sick and the recovered.
const S: Letter<Pure> = Letter::new("S");
const I: Letter<Pure> = Letter::new("I");
const R: Letter<Pure> = Letter::new("R");

pub const TOWN_PARAMS: &[Param] = &[
    Param::new("catching rate β", 0.1, 1., 0.5).of::<PerDay>(),
    Param::new("recovery rate γ", 0.05, 0.5, 0.1).of::<PerDay>(),
];

/// One person's formulas.
pub fn town_form() -> Form {
    let mut f = Form::new();
    f.many(PEOPLE, crate::step!(DT));
    let beta = f.param(0, "β");
    let gamma = f.param(1, "γ");
    let dt = f.constant(DT, "Δt");
    let one = f.c(1.);
    let j = f.site();
    let first = f.constant(FIRST_SICK + 0.5, "I₀");
    let sick0 = f.less(j, first);
    let well0 = f.difference(one, sick0);
    let s = f.hold(Some(well0), "s");
    let i_ = f.hold(Some(sick0), "i");
    let r = f.hold(None, "r");
    let met = f.partner();
    let other = f.other(i_, met, "");
    let meets = f.product(&[s, other]);
    f.name(meets, "meets the sick");
    f.term(meets, "meetings");
    let u1 = f.draw(None, "");
    let catch_chance = f.product(&[beta, dt]);
    let passed = f.less(u1, catch_chance);
    let catches = f.product(&[meets, passed]);
    f.name(catches, "catches it");
    let u2 = f.draw(None, "");
    let heal_chance = f.product(&[gamma, dt]);
    let heals = f.less(u2, heal_chance);
    let gets_well = f.product(&[i_, heals]);
    f.name(gets_well, "gets well");
    let s_next = f.difference(s, catches);
    f.feed(s, s_next);
    let gained = f.sum(&[i_, catches]);
    let i_next = f.difference(gained, gets_well);
    f.feed(i_, i_next);
    let r_next = f.sum(&[r, gets_well]);
    f.feed(r, r_next);
    let big_s = f.gather(Stat::Sum, s, S.name);
    let big_i = f.gather(Stat::Sum, i_, I.name);
    f.gather(Stat::Sum, r, R.name);
    let new = f.gather(Stat::Sum, catches, "");
    let well = f.gather(Stat::Sum, gets_well, "");
    // Every tick's new cases and recoveries added up, and beside them what the SIR terms
    // give for the town as it was: β·Δt·S·I/(N − 1) (one partner each, any of the other
    // N − 1) and γ·Δt·I, with the chance variance each tick adds.
    let people = f.constant(PEOPLE as f64, "N");
    let n1 = f.difference(people, one);
    let si = f.product(&[catch_chance, big_s, big_i]);
    let expect_new = f.quotient(si, n1);
    let expect_well = f.product(&[heal_chance, big_i]);
    let total = |f: &mut Form, add: usize, name: &'static str| {
        let h = f.hold(None, name);
        let next = f.sum(&[h, add]);
        f.feed(h, next);
        h
    };
    total(&mut f, new, "all new cases");
    total(&mut f, expect_new, "all β·S·I/N");
    total(&mut f, well, "all recoveries");
    total(&mut f, expect_well, "all γ·I");
    f.root = big_i;
    f
}

/// The SIR equations, dS/dt = −β·S·I/N, dI/dt = β·S·I/N − γ·I, dR/dt = γ·I, from the
/// town's start, in small steps (RK4) to `days`: (t, S, I, R) every tenth of a day.
pub fn sir(beta: f64, gamma: f64, days: f64) -> Vec<[f64; 4]> {
    let n = PEOPLE as f64;
    let rate = |y: [f64; 3]| {
        let inf = beta * y[0] * y[1] / n;
        [-inf, inf - gamma * y[1], gamma * y[1]]
    };
    let add =
        |y: [f64; 3], d: [f64; 3], h: f64| [y[0] + h * d[0], y[1] + h * d[1], y[2] + h * d[2]];
    let h = 0.01;
    let mut y = [n - FIRST_SICK, FIRST_SICK, 0.];
    let mut out = vec![[0., y[0], y[1], y[2]]];
    let steps = (days / h).round() as usize;
    for k in 1..=steps {
        let k1 = rate(y);
        let k2 = rate(add(y, k1, h / 2.));
        let k3 = rate(add(y, k2, h / 2.));
        let k4 = rate(add(y, k3, h));
        for ((((o, a), b), c), d) in y.iter_mut().zip(k1).zip(k2).zip(k3).zip(k4) {
            *o += h / 6. * (a + 2. * b + 2. * c + d);
        }
        if k % 10 == 0 {
            out.push([k as f64 * h, y[0], y[1], y[2]]);
        }
    }
    out
}

/// Where person m lives: a square grid of houses.
fn home(m: usize) -> [f32; 2] {
    let side = (PEOPLE as f64).sqrt().ceil() as usize;
    let (c, r) = (m % side, m / side);
    let gap = 0.78 / side as f32;
    [0.08 + gap * (c as f32 + 0.5), 0.14 + gap * (r as f32 + 0.5)]
}

fn town_after(run: &mut Run) {
    if run.t() >= DAYS {
        run.again();
    }
    if run.spots.len() != run.members() {
        run.spots = (0..run.members()).map(home).collect();
    }
}

/// Two days of the town a second of the viewer's.
fn town_pace(_: &Run) -> f64 {
    2.
}

/// The chance spreads of the added counts: new cases are counted from rare chances (each
/// meeting with the sick passes with β·Δt), so as a Poisson count, their variance their
/// expected number; each sick person gets well with chance γ·Δt, a binomial count.
fn town_rows(run: &Run) -> Vec<Observable> {
    let new = run.get("all β·S·I/N");
    let well = run.get("all γ·I");
    let heal = run.get_param(1) * DT;
    vec![
        Observable::new("new cases, all ticks", run.get("all new cases"))
            .against(new)
            .spread(new.sqrt()),
        Observable::new("recoveries, all ticks", run.get("all recoveries"))
            .against(well)
            .spread((well * (1. - heal)).sqrt()),
        Observable::new("sick now", run.get("I")),
        Observable::new("time", run.t()).of::<Day>(),
    ]
}

fn state_ink(s: f64, i: f64) -> crate::Rgb {
    if i > 0.5 {
        ink::HOT
    } else if s > 0.5 {
        ink::COOL
    } else {
        ink::DIM
    }
}

/// The town: every person at home in the colour of their state (well and never sick,
/// sick, recovered), the watched one ringed with the partner met next; beside it the
/// counts over the days against the SIR equations' curves.
fn town_draw(run: &Run, stage: &mut Stage) {
    let (Some(si), Some(ii)) = (run.form.named("s"), run.form.named("i")) else {
        return;
    };
    let c = run.columns(&[si, ii]);
    let (ss, is) = (c.first(), c.get(1));
    let watched = run.watched();
    for (m, p) in run.spots.iter().enumerate() {
        let s = ss.and_then(|v| v.get(m)).copied().unwrap_or(0.);
        let i = is.and_then(|v| v.get(m)).copied().unwrap_or(0.);
        stage.disc(
            *p,
            0.0085,
            state_ink(s, i),
            0.95,
            if i > 0.5 { 0.7 } else { 0.2 },
        );
    }
    if let Some(p) = run.spots.get(watched) {
        let partner = run
            .form
            .nodes
            .iter()
            .position(|n| n.op == crate::algebra::Op::Other)
            .map_or(0., |k| run.value(k));
        let met = run
            .form
            .nodes
            .iter()
            .position(|n| n.op == crate::algebra::Op::Partner)
            .map(|k| run.value(k) as usize);
        if let Some(q) = met
            .and_then(|k| k.checked_sub(1))
            .and_then(|k| run.spots.get(k))
        {
            let col = if partner > 0.5 { ink::HOT } else { ink::GOLD };
            stage.line(*p, *q, kit::pen::HAIR, col, 0.7, 0.);
            stage.ring(*q, 0.013, 0.0015, col, 0.9, 0.3);
        }
        stage.ring(*p, 0.014, 0.0025, ink::GOLD, 1., 0.5);
    }
    // The counts over the days against the equations.
    let f = kit::Frame::in_box([0.95, 0.2], [1.55, 0.86], (0., DAYS), (0., PEOPLE as f64));
    stage.rect(f.min, f.max, 0.001, ink::WALL, 0.05, 0.);
    let law = sir(run.get_param(0), run.get_param(1), DAYS);
    for (k, col) in [(1, ink::COOL), (2, ink::HOT), (3, ink::DIM)] {
        let pts: Vec<[f64; 2]> = law
            .iter()
            .map(|q| [q[0], q.get(k).copied().unwrap_or(0.)])
            .collect();
        f.curve(stage, &pts, 0.0014, ink::mix(col, ink::INK, 0.5), 0.8);
    }
    for (l, col) in [(S, ink::COOL), (I, ink::HOT), (R, ink::DIM)] {
        let h = run.history_of(l);
        f.curve(stage, &h, 0.0026, col, 1.);
        if let Some(&q) = h.last() {
            let [x, y] = f.at(q);
            stage.tag([x + 0.012, y], l.name, col, Anchor::Start);
        }
    }
    stage.tag([f.min[0], f.max[1] + 0.04], "0", ink::MUTED, Anchor::Middle);
    stage.tag(
        [f.max[0], f.max[1] + 0.04],
        format!("{DAYS} days"),
        ink::MUTED,
        Anchor::Middle,
    );
    kit::note(
        stage,
        format!("{PEOPLE} people, each meeting one other a tick"),
    );
}

fn town_plot(run: &Run) -> Plot {
    let law = sir(run.get_param(0), run.get_param(1), DAYS);
    Plot {
        x: Axis::new("day", 0., DAYS).of::<crate::units::Day>(),
        y: Axis::new("people", 0., PEOPLE as f64),
        series: vec![
            Series::measured("sick", Trace::Line, run.history_of(I), ink::HOT),
            Series::measured("well", Trace::Line, run.history_of(S), ink::COOL),
            Series::theory(
                "SIR: I",
                Trace::Line,
                law.iter().map(|q| [q[0], q[2]]).collect(),
            ),
            Series::theory(
                "SIR: S",
                Trace::Line,
                law.iter().map(|q| [q[0], q[1]]).collect(),
            ),
        ],
    }
}

fn town_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let me = run.spots.get(run.watched()).copied().unwrap_or([0.4, 0.5]);
    let counts = [1.25, 0.55];
    let n = |name: &str, q: [f32; 2]| run.form.named(name).map(|i| (i, q));
    [
        "s",
        "i",
        "r",
        "partner",
        "meets the sick",
        "catches it",
        "gets well",
        "β",
        "γ",
        "Δt",
        "j",
        "I₀",
    ]
    .iter()
    .filter_map(|k| n(k, me))
    .chain(
        [
            "S",
            "I",
            "R",
            "N",
            "all new cases",
            "all β·S·I/N",
            "all recoveries",
            "all γ·I",
        ]
        .iter()
        .filter_map(|k| n(k, counts)),
    )
    .collect()
}

pub static TOWN_SPEC: Spec = Spec {
    h: crate::step!(DT),
    pace: town_pace,
    after: Some(town_after),
    ..Spec::new(town_form, town_rows, town_draw, town_plot, town_places)
};

/// The town, to be looked at (not one of the app's lenses): shown when the app is started
/// with `UNIVERSE_DEMOS` set.
pub const TOWN: crate::Lens = crate::Lens {
    formula: Some("sir"),
    params: TOWN_PARAMS,
    switches: crate::algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::Lens::new(
        "demo-town",
        "Epidemic: a town of people meeting",
        crate::Level::Sociology,
        "9B",
        |seed| Box::new(Algebra::seeded(&TOWN_SPEC, TOWN_PARAMS, seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn people_meeting_make_the_sir_equations_terms() {
        let mut m = Algebra::seeded(&TOWN_SPEC, TOWN_PARAMS, 19);
        // Sixty days, tick by tick.
        m.run.step(crate::dt!(60. * (1. + 1e-9)));
        assert_eq!(m.run.tick, 600);
        let n = PEOPLE as f64;
        let (s, i, r) = (m.run.get("S"), m.run.get("I"), m.run.get("R"));
        assert_eq!(s + i + r, n);
        // Every tick's new cases and recoveries, added up, are the SIR terms' counts for the
        // town as it was, within their chance spread.
        for o in town_rows(&m.run) {
            if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                assert!(p > 100., "{}: {p}", o.name());
                assert!(
                    (o.value() - p).abs() < 3. * sd,
                    "{}: {} vs {p} ± {sd}",
                    o.name(),
                    o.value()
                );
            }
        }
        // And the town follows the equations: most have had it, as the equations say.
        let law = sir(0.5, 0.1, 60.);
        let end = law.last().copied().unwrap_or_default();
        assert!(
            (r + i - (end[2] + end[3])).abs() < 0.05 * n,
            "{} vs {}",
            r + i,
            end[2] + end[3]
        );
        // Without meetings nobody new falls sick.
        m.switch(0, false);
        m.run.step(crate::dt!(30. * (1. + 1e-9)));
        assert_eq!(m.run.get("all new cases"), 0.);
        assert!(m.run.get("S") >= n - FIRST_SICK - 1.);
    }
}
