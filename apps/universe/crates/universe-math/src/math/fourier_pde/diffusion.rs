//! Walkers on a rod, each stepping left or right by chance, taken away at either end: how
//! many there are along the rod is the heat equation's temperature, started from the same
//! hot band and held at 0 at the ends, with D = Δ²/(2τ) for steps Δ every τ.

use super::heat_equation::band_heat;
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, ensemble};
use crate::math::number::floor_of;
use crate::math::probability::ensemble::columns_of;
use crate::math::probability::{density, mean_of, spread_of, thrown};
use crate::math::pure;
use crate::units::count::{Sites, Walkers};
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink, kit, short,
};
use std::f64::consts::PI;

/// The time between steps, s.
pub const DIFFUSE_TICK: f64 = 1. / 30.;

const SITES_ALONG_THE_ROD: Slider<Sites> = Slider::new(
    0,
    Range::new("sites along the rod", 30., 90., 50.)
        .whole()
        .sym("L"),
);
const WIDTH_OF_THE_BAND: Slider<Pure> =
    Slider::new(1, Range::new("width of the band", 0.1, 0.6, 0.3).sym("w"));
const WHERE_THE_BAND_IS: Slider<Pure> =
    Slider::new(2, Range::new("where the band is", 0.2, 0.6, 0.4).sym("x₀"));
const WALKERS: Slider<Walkers> = Slider::new(3, Range::new("walkers", 200., 2000., 1000.).whole());

pub const DIFFUSE_PARAMS: &[Param] = &[
    SITES_ALONG_THE_ROD.param,
    WIDTH_OF_THE_BAND.param,
    WHERE_THE_BAND_IS.param,
    WALKERS.param,
];

/// One walker's formulas, run as an ensemble of walkers on the L + 1 sites of a rod, a step
/// Δ = 1/L apart: it starts on the site nearest x₀ + w·(U₀ − ½), in the band (the whole site by
/// division's own law); each tick, while it is in, it steps to a neighbour, s = 2[V < ½] − 1
/// (each draw a coin's throw), and it is in while 0 < j < L; a free walk d of the same steps,
/// never taken away, beside it. Over every walker: the share still in (expectation's mean), and
/// the spread of the free walks (its spread).
pub fn diffuse_form() -> Form {
    let b = Build::<Pure>::new();
    let sites = b.slider(SITES_ALONG_THE_ROD, Letter::new("L"));
    let w = b.slider(WIDTH_OF_THE_BAND, Letter::new("w"));
    let x0 = b.slider(WHERE_THE_BAND_IS, Letter::new("x₀"));
    b.many(1000, crate::step!(DIFFUSE_TICK));
    let one = b.number(1.);
    let step = b.name::<Pure>(one / sites, "Δ");
    let who = b.site();
    let start_draw = thrown(&b, Some(who), "U₀");
    b.hush(start_draw);
    let half = b.number(0.5);
    let place = x0 + w * (start_draw - half);
    let start = b.name::<Pure>(floor_of(&b, sites * place + half), "start site");
    let j = b.hold::<Pure>(Some(start), "j");
    let inside = b.hold::<Pure>(Some(one), "in");
    let v = thrown(&b, Some(who), "V");
    b.join(v, start_draw);
    b.hush(v);
    let heads = b.name::<Pure>(b.less(v, half), "[V < ½]");
    let s = b.name::<Pure>(b.number(2.) * heads - one, "s");
    let next = b.name::<Pure>(j + inside * s, "j + s");
    b.next(j, next);
    let zero = b.zero::<One>();
    let stays = b.name::<Pure>(
        inside * b.less(zero, next) * b.less(next, sites),
        "still in",
    );
    b.next(inside, stays);
    b.name::<Pure>(j * step, "x");
    let d = b.hold::<Pure>(None, "d");
    b.next(d, d + step * s);
    let share = mean_of(&b, inside, "share still in");
    let walk = spread_of(&b, d, "spread of the free walks");
    b.join(walk, share);
    let ticks = b.hold::<Pure>(None, "steps");
    b.next(ticks, ticks + one);
    b.hush(ticks);
    b.root(share);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("diffusion-equation");

/// The spread of what is let go at a point and diffuses with `d` for a time `t`: √(2·D·t).
fn spread(d: f64, t: f64) -> f64 {
    crate::math::number::square_root_of(2. * d * t.max(0.))
}

/// The diffusion equation's own law, as a law called: the spread after a time `t` of what was
/// let go at one point and diffuses with `d`, √(2·D·t) (the root's own law).
pub fn spread_at(d: f64, t: f64) -> f64 {
    LAW.gives(spread(d, t))
}

/// The diffusion equation's own law, as a law called: what was let go at one point (all of it,
/// 1), at `x` from there after a time `t`, the bell of spread √(2·D·t) (the Gaussian's own law).
pub fn point_at(d: f64, t: f64, x: f64) -> f64 {
    LAW.gives(density(x, 0., spread(d, t)))
}

/// The heat equation's D for walkers of step Δ = 1/L every τ: Δ²/(2τ).
pub fn diffuse_d(sites: f64) -> f64 {
    let step = 1. / sites.max(1.);
    step * step / (2. * DIFFUSE_TICK)
}

/// The law's temperature now along the rod (the band's height 1), by place: the heat
/// equation's own rod, run.
fn law_now(run: &Run) -> Vec<[f64; 2]> {
    let (sites, w, x0) = (run.get_param(0), run.get_param(1), run.get_param(2));
    band_heat(diffuse_d(sites), w, x0, run.get("steps") * DIFFUSE_TICK)
}

/// The rod's temperature at `x`, between its two nearest pieces.
fn heat_at(rod: &[[f64; 2]], x: f64) -> f64 {
    let i = rod
        .partition_point(|p| p[0] <= x)
        .clamp(1, rod.len().max(2) - 1);
    match (rod.get(i - 1), rod.get(i)) {
        (Some(a), Some(b)) if b[0] > a[0] => a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]),
        _ => 0.,
    }
}

/// The share still in by the law: the heat left (the rod's pieces summed, Σ u Δx) over the
/// heat at the start, w.
fn law_share(run: &Run) -> f64 {
    let w = run.get_param(1).max(1e-9);
    let rod = law_now(run);
    let dx = rod.get(1).map_or(0., |p| p[0]);
    let left: f64 = rod.iter().map(|p| p[1]).sum::<f64>() * dx;
    (left / w).clamp(0., 1.)
}

fn diffuse_after(run: &mut Run) {
    run.resize(run.get_param(3).round() as usize);
    let d = diffuse_d(run.get_param(0));
    if d * PI * PI * run.get("steps") * DIFFUSE_TICK > 2.5 {
        run.again();
    }
}

/// The share of the free walks within `sd` of their start, each walk read as the cell its
/// steps leave it (after n steps of Δ a walk is on every other site, so it stands for the 2Δ
/// round it): the part of that cell inside ±sd. Counted as points, a walk on the edge is all in
/// or all out, and the share jumps with how the lattice meets √n.
fn within(run: &Run, sd: f64) -> f64 {
    let [d] = columns_of(run, ["d"]);
    let half = 1. / run.get_param(0).max(1.);
    let n = d.len().max(1) as f64;
    let inside = |x: &f64| ((x + half).min(sd) - (x - half).max(-sd)).max(0.) / (2. * half);
    d.iter().map(inside).sum::<f64>() / n
}

/// The steps after which the free walks, read by their cells, are within a hundredth of the
/// bell (their binomial shares, worked apart for every n from 20 to 1000, are), under their
/// chance spread of 1000 walks (0.015): before that they are not yet a bell.
const BELL_FROM: f64 = 20.;

/// The bell's area within one spread `sd` of its middle, the walks' D after `t`, by the
/// diffusion equation's own law.
fn bell_within(d: f64, t: f64, sd: f64) -> f64 {
    crate::math::calculus::area_of(|x| point_at(d, t, x), -sd, sd, 400)
}

fn diffuse_rows(run: &Run) -> Vec<Observable> {
    let m = run.members() as f64;
    let q = law_share(run);
    let n = run.get("steps");
    // The free walks' spread by the law: √(2·D·t) = Δ·√n for D = Δ²/(2τ), t = n·τ.
    let (d, t) = (diffuse_d(run.get_param(0)), n * DIFFUSE_TICK);
    let sd = spread_at(d, t);
    // The bell from the first step on (at the start every walk is at its start).
    let ones = n.max(1.);
    let bell = bell_within(
        d,
        ones * DIFFUSE_TICK,
        ones.sqrt() / run.get_param(0).max(1.),
    );
    vec![
        Row::new(
            "share still in",
            run.q(Letter::<Pure>::new("share still in")),
        )
        .against(pure(q))
        .spread(pure((q * (1. - q) / m).sqrt().max(0.5 / m)))
        .row(),
        Row::new(
            "spread of the free walks",
            run.q(Letter::<Pure>::new("spread of the free walks")),
        )
        .against(pure(sd))
        .spread(pure(sd / (2. * m).sqrt()))
        .row(),
        Row::new("the bell's share within one spread", pure(bell))
            .against(pure(within(run, sd)))
            .spread(pure((bell * (1. - bell) / m).sqrt()))
            .row()
            .waiting_if(n < BELL_FROM),
        Row::new("share still in, as heat", pure(q))
            .against(pure(run.get("share still in")))
            .spread(pure((q * (1. - q) / m).sqrt().max(0.5 / m)))
            .row(),
        Count::new("steps", (n).round().max(0.) as u64, "steps").row(),
    ]
}

/// The rod on the stage: its ends' x, the line the walkers pile on, and the rod's bar.
const LEFT: f32 = 0.12;
const RIGHT: f32 = 1.48;
const BASE: f32 = 0.66;
const BAR: (f32, f32) = (0.7, 0.76);
const BINS: usize = 50;

fn on_rod(x: f64) -> f32 {
    LEFT + (RIGHT - LEFT) * x.clamp(0., 1.) as f32
}

/// The walkers still in, by their place.
fn places_in(run: &Run) -> Vec<f64> {
    let [xs, ins] = columns_of(run, ["x", "in"]);
    xs.into_iter()
        .zip(ins)
        .filter(|(_, i)| *i > 0.5)
        .map(|(x, _)| x)
        .collect()
}

fn diffuse_draw(run: &Run, stage: &mut Stage) {
    let xs = places_in(run);
    let piles = ensemble::count(&xs, 0., 1., BINS);
    let m = run.members().max(1) as f64;
    let w = run.get_param(1).max(1e-9);
    // Walkers a bin at the start, the band's height 1: m/(w·bins).
    let per = m / (w * BINS as f64);
    let most = piles.iter().copied().fold(per * 1.15, f64::max);
    let tall = 0.5;
    let cell = (RIGHT - LEFT) / BINS as f32;
    let dot = (tall / (most as f32)).min(cell * 0.45);
    for (k, p) in piles.iter().enumerate() {
        let x = LEFT + cell * (k as f32 + 0.5);
        for i in 0..*p as usize {
            stage.disc(
                [x, BASE - dot * (i as f32 + 0.5)],
                dot * 0.42,
                ink::COOL,
                0.9,
                0.25,
            );
        }
        let share = (*p / per) as f32;
        stage.rect(
            [x - cell * 0.5, BAR.0],
            [x + cell * 0.5, BAR.1],
            0.,
            ink::heat(0.5 + 0.5 * share),
            0.95,
            0.3 * share.clamp(0., 1.),
        );
    }
    // The heat equation's temperature, on the walkers' scale.
    let rod = law_now(run);
    let law: Vec<[f32; 2]> = crate::curve(0., 1., 160, |x| heat_at(&rod, x))
        .iter()
        .map(|q| [on_rod(q[0]), BASE - dot * (q[1] * per) as f32])
        .collect();
    stage.path(&law, 0.0025, ink::INK, 0.9, 0.2);
    stage.line(
        [LEFT, BASE],
        [RIGHT, BASE],
        kit::pen::FINE,
        ink::MUTED,
        0.9,
        0.,
    );
    for x in [LEFT, RIGHT] {
        stage.rect(
            [x - 0.006, BASE - 0.52],
            [x + 0.006, BAR.1],
            0.002,
            ink::HOT,
            0.6,
            0.3,
        );
    }
    stage.tag(
        [RIGHT - 0.02, BASE - 0.48],
        format!("in {}", short(run.get("share still in"))),
        ink::COOL,
        Anchor::End,
    );
    stage.tag(
        [RIGHT - 0.02, BASE - 0.43],
        format!("heat left {}", short(law_share(run))),
        ink::MUTED,
        Anchor::End,
    );
}

fn diffuse_plot(run: &Run) -> Plot {
    let xs = places_in(run);
    let m = run.members().max(1) as f64;
    let w = run.get_param(1).max(1e-9);
    let bins = 25;
    let counts = ensemble::count(&xs, 0., 1., bins);
    let rod = law_now(run);
    // Walkers a bin, as the band's temperature: count·w·bins/m.
    let dens: Vec<[f64; 2]> = counts
        .iter()
        .enumerate()
        .map(|(k, c)| [(k as f64 + 0.5) / bins as f64, c * w * bins as f64 / m])
        .collect();
    Plot {
        x: Axis::new("along the rod", 0., 1.).word("lengths"),
        y: Axis::new("walkers, as temperature", 0., 1.3),
        series: vec![
            Series::measured("walkers", Trace::Bars, dens, ink::COOL),
            Series::law("heat, D = Δ²/(2τ)", 0., 1., 160, |x| heat_at(&rod, x)),
        ],
    }
}

fn diffuse_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (w, x0) = (run.get_param(1), run.get_param(2));
    let me = run.get("x");
    let at = |name: &str, q: [f32; 2]| run.form.named(name).map(|i| (i, q));
    [
        at("x", [on_rod(me), BASE - 0.02]),
        at("j + s", [on_rod(me), BASE - 0.08]),
        at("j", [on_rod(me), BASE - 0.12]),
        at("s", [on_rod(me) + 0.03, BASE - 0.05]),
        at("[V < ½]", [on_rod(me) - 0.03, BASE - 0.05]),
        at("Δ", [on_rod(me) + 0.05, BASE - 0.02]),
        at("start site", [on_rod(x0), BAR.1]),
        at("U₀", [on_rod(x0 - w / 4.), BAR.1]),
        at("x₀", [on_rod(x0), BAR.0]),
        at("w", [on_rod(x0 + w / 2.), BAR.0]),
        at("in", [on_rod(me), BAR.0]),
        at("still in", [RIGHT, BASE - 0.2]),
        at("share still in", [on_rod(0.5), BASE - 0.4]),
        at("spread of the free walks", [on_rod(0.5), BASE - 0.3]),
        at("d", [on_rod(0.5), BASE - 0.2]),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub static DIFFUSE_SPEC: Spec = Spec {
    after: Some(diffuse_after),
    ..Spec::new(
        diffuse_form,
        diffuse_rows,
        diffuse_draw,
        diffuse_plot,
        diffuse_places,
    )
};

pub const DIFFUSION_EQUATION: Lens = Lens {
    params: DIFFUSE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("diffusion-equation", |seed| {
        Box::new(Algebra::seeded(&DIFFUSE_SPEC, DIFFUSE_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn ran(values: &[f64], steps: f64, seed: u64) -> Algebra {
        let mut m = Algebra::seeded(&DIFFUSE_SPEC, DIFFUSE_PARAMS, seed);
        m.set(values);
        m.run
            .step(crate::Dt::new(steps * DIFFUSE_TICK + 1e-9).unwrap());
        m
    }

    #[test]
    fn the_walkers_still_in_are_the_heat_left_and_a_free_walk_spreads_as_root_n() {
        for (k, &(sites, w, x0)) in [(50., 0.3, 0.4), (30., 0.6, 0.5), (90., 0.1, 0.25)]
            .iter()
            .enumerate()
        {
            let step = 1. / sites;
            let m = ran(&[sites, w, x0, 2000.], 300., 4 + k as u64);
            assert_eq!(m.run.get("steps"), 300.);
            // The heat left of the band by the first few sines, each e^(−D(mπ)²t), apart.
            let (d, t) = (step * step / (2. * DIFFUSE_TICK), 300. * DIFFUSE_TICK);
            let (a, b) = (x0 - w / 2., x0 + w / 2.);
            let left: f64 = (1..=200)
                .map(|m| {
                    let q = m as f64 * PI;
                    let bm = 2. * ((q * a).cos() - (q * b).cos()) / q;
                    bm * (-d * q * q * t).exp() * (1. - q.cos()) / q
                })
                .sum();
            let want = left / w;
            let got = m.run.get("share still in");
            let sd = (want * (1. - want) / 2000.).sqrt().max(1e-3);
            // Within 4 chance spreads and what starting on sites, a step apart, moves.
            assert!(
                (got - want).abs() < 4. * sd + step,
                "{step}: {got} vs {want}"
            );
            let spread = m.run.get("spread of the free walks");
            let law = step * 300f64.sqrt();
            assert!((spread / law - 1.).abs() < 0.06, "{spread} vs {law}");
        }
    }

    #[test]
    fn what_is_let_go_at_a_point_stays_whole_and_spreads_as_its_law_says() {
        for (d, t) in [(0.01, 2.), (0.3, 0.5), (1.5, 4.)] {
            let s = spread_at(d, t);
            let (a, b) = (-8. * s, 8. * s);
            let whole = crate::math::calculus::area_of(|x| point_at(d, t, x), a, b, 2000);
            let second = crate::math::calculus::area_of(|x| x * x * point_at(d, t, x), a, b, 2000);
            assert!((whole - 1.).abs() < 1e-6, "{whole}");
            assert!((second / (2. * d * t) - 1.).abs() < 1e-4, "{second}");
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_spreading() {
        crate::math::vector_calculus::every_part_moves_a_row(
            &DIFFUSION_EQUATION,
            &DIFFUSE_SPEC,
            DIFFUSE_PARAMS,
        );
    }
}
