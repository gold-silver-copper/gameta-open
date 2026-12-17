use super::thrown;
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::N;
use crate::algebra::{self, Algebra, Form, Run, Spec, Stat, ensemble};
use crate::math::calculus::{area_of, area_under};
use crate::math::number::to_the_real;
use crate::math::probability::ensemble::{again_at, columns_of, count_rounds};
use crate::math::pure;
use crate::units::One;
use crate::units::Pure;
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Series, Stage, Trace, ink, short};

const B: Letter<Pure> = Letter::new("b");
const F_X: Letter<Pure> = Letter::new("f(x)");
const X_SMALL: Letter<Pure> = Letter::new("x");
const F_DX_A_TO_B: Letter<Pure> = Letter::new("∫ f dx, a to b");
const TOTAL_AREA: Letter<Pure> = Letter::new("total area");
const X: Letter<Pure> = Letter::new("X");
const U: Letter<Pure> = Letter::new("U");
const A_LT_X_LT_B: Letter<Pure> = Letter::new("[a < X < b]");
const SHARE_IN_A_B: Letter<Pure> = Letter::new("share in a..b");
const DRAWS_NODE: Letter<Pure> = Letter::new("draws");

const HOW_STEEP_THE_DENSITY_IS: Slider<Pure> = Slider::new(
    0,
    Range::new("how steep the density is", 1., 4., 2.).sym("k"),
);
const FROM: Slider<Pure> = Slider::new(1, Range::new("from", 0., 0.4, 0.2).sym("a"));
const WIDTH: Slider<Pure> = Slider::new(2, Range::new("width", 0.1, 0.6, 0.3).sym("w"));

pub const DENSITY_PARAMS: &[Param] = &[HOW_STEEP_THE_DENSITY_IS.param, FROM.param, WIDTH.param];
/// The draws each round.
const DRAWS: usize = 300;
/// The time between rounds, s.
const DENSITY_TICK: f64 = 0.25;
/// The rounds before all start again.
pub const DENSITY_ROUNDS: f64 = 120.;

const K: Letter<Pure> = Letter::new("k");
const A: Letter<Pure> = Letter::new("a");
const W: Letter<Pure> = Letter::new("w");

/// One draw's formulas, run as an ensemble of draws each round: X = U^(1/k), whose density
/// on 0..1 is f(x) = k·x^(k − 1); whether it falls in a..b, b = a + w; over every draw the share
/// that fell there, beside the area under f from a to b, ∫ₐᵇ f dx, and under all of it.
pub fn density_form() -> Form {
    let f = Build::<Pure>::new();
    let k = f.slider(HOW_STEEP_THE_DENSITY_IS, K);
    let a = f.slider(FROM, A);
    let w = f.slider(WIDTH, W);
    f.many(DRAWS, crate::step!(DENSITY_TICK));
    let b = f.named(a + w, B);
    f.hush(b);
    let who = f.site();
    let u = thrown(&f, Some(who), U.name);
    f.hush(u);
    let one = f.number(1.);
    let x = f.named(to_the_real(&f, u, one / k), X);
    let inside = f.named(f.less(a, x) * f.less(x, b), A_LT_X_LT_B);
    let count = f.hold::<Pure>(None, "in, a draw");
    f.next(count, count + inside);
    f.hush(count);
    let rounds = count_rounds(&f);
    let all = f.gather(Stat::Sum, rounds, DRAWS_NODE.name);
    f.hush(all);
    let hits = f.gather(Stat::Sum, count, "all in");
    f.hush(hits);
    f.named(hits / all, SHARE_IN_A_B);
    // The density, a function of the coordinate x.
    let at = f.named(f.axis::<Pure>(0), X_SMALL);
    let power = to_the_real(&f, at, k - one);
    f.join(power, x);
    let density = f.named(k * power, F_X);
    let chance = area_under(&f, density, at, a, b);
    f.named(chance, F_DX_A_TO_B);
    let total = area_under(&f, density, at, f.number(0.), one);
    f.join(total, chance);
    let total = f.named(total, TOTAL_AREA);
    f.root(total);
    f.finish()
}

/// The density's own law, as a part of another lens's form: the chance a draw falls between
/// `lo` and `hi`, the area under its density `f` along its axis `x` there, marked there as
/// this lens.
pub fn chance_between<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    f: N<'b, One>,
    x: N<'b, One>,
    lo: N<'b, One>,
    hi: N<'b, One>,
) -> N<'b, One> {
    b.entry("density", || {
        let c = area_under(b, f, x, lo, hi);
        b.mark(c, "the chance, an area", 0., Some("density"));
        c
    })
}

static LAW: crate::law::Law = crate::law::Law::new("density");

/// The density's own law, as a law called: the chance a draw falls between `lo` and `hi`,
/// the area under its density `f` there.
pub fn chance_in(f: impl Fn(f64) -> f64, lo: f64, hi: f64) -> f64 {
    LAW.gives(area_of(f, lo, hi, 400))
}

/// [`chance_between`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let x = b.axis::<Pure>(0);
    chance_between(&b, x, x, b.number(0.), b.number(1.));
    b.finish()
}

pub fn density_law(k: f64, a: f64, w: f64) -> f64 {
    (a + w).powf(k) - a.powf(k)
}

fn law_of(run: &Run) -> f64 {
    density_law(run.get_param(0), run.get_param(1), run.get_param(2))
}

fn density_after(run: &mut Run) {
    again_at(run, "rounds", DENSITY_ROUNDS);
}

fn density_rows(run: &Run) -> Vec<Observable> {
    let law = law_of(run);
    let draws = run.get(DRAWS_NODE.name).max(1.);
    vec![
        Row::new("share in a..b", run.q(SHARE_IN_A_B))
            .against(pure(law))
            .spread(pure((law * (1. - law) / draws).sqrt()))
            .row(),
        Row::new("area from a to b", run.q(F_DX_A_TO_B))
            .against(pure(law))
            .row(),
        Row::new("area under all of f", run.q(TOTAL_AREA))
            .against(pure(1.))
            .row(),
        Count::new(
            "draws",
            (run.get(DRAWS_NODE.name)).round().max(0.) as u64,
            "draws",
        )
        .row(),
    ]
}

/// The picture's frame: x from 0 to 1 across, the density up, its top at TOP.
const LEFT: f32 = 0.3;
const RIGHT: f32 = 1.2;
const BASE: f32 = 0.84;
const TALL: f32 = 0.62;
const BINS: usize = 20;

fn on(run: &Run, x: f64, y: f64) -> [f32; 2] {
    let top = run.get_param(0).max(1.);
    [
        LEFT + (RIGHT - LEFT) * x as f32,
        BASE - TALL * (y / top) as f32,
    ]
}

/// The density as the form gives it, at x.
fn density_at(run: &Run, x: f64) -> f64 {
    run.value_of_x(F_X, x)
}

fn density_draw(run: &Run, stage: &mut Stage) {
    let (a, w) = (run.get_param(1), run.get_param(2));
    let b = a + w;
    // This round's draws as a density: the share in each bin over its width.
    let [xs] = columns_of(run, [X.name]);
    let n = xs.len().max(1) as f64;
    let bin = 1. / BINS as f64;
    for (j, count) in ensemble::count(&xs, 0., 1., BINS).into_iter().enumerate() {
        let lo = j as f64 * bin;
        let height = count / n / bin;
        let inside = lo + bin / 2. > a && lo + bin / 2. < b;
        stage.rect(
            on(run, lo + bin * 0.08, height),
            on(run, lo + bin * 0.92, 0.),
            0.002,
            if inside { ink::GOLD } else { ink::VIOLET },
            if inside { 0.75 } else { 0.4 },
            0.2,
        );
    }
    // The area under f from a to b, filled.
    let strips = 48;
    for i in 0..strips {
        let x0 = a + w * i as f64 / strips as f64;
        let x1 = a + w * (i + 1) as f64 / strips as f64;
        let y = density_at(run, (x0 + x1) / 2.);
        stage.rect(on(run, x0, y), on(run, x1, 0.), 0., ink::GOLD, 0.22, 0.);
    }
    let curve: Vec<[f32; 2]> = (0..=120)
        .map(|i| {
            let x = f64::from(i) / 120.;
            on(run, x, density_at(run, x))
        })
        .collect();
    stage.path(&curve, 0.003, ink::INK, 0.95, 0.3);
    stage.line(on(run, 0., 0.), on(run, 1., 0.), 0.002, ink::MUTED, 0.9, 0.);
    for (x, t) in [(0., "0"), (1., "1")] {
        let p = on(run, x, 0.);
        stage.tag([p[0], p[1] + 0.04], t, ink::MUTED, Anchor::Middle);
    }
    for (x, t) in [(a, "a"), (b, "b")] {
        let p = on(run, x, 0.);
        stage.line(p, [p[0], p[1] + 0.02], 0.002, ink::GOLD, 0.9, 0.);
        stage.tag([p[0], p[1] + 0.04], t, ink::GOLD, Anchor::Middle);
    }
    let mid = on(run, a + w / 2., density_at(run, a + w / 2.) / 2.);
    stage.tag(
        [mid[0], mid[1]],
        short(run.get(F_DX_A_TO_B.name)),
        ink::INK,
        Anchor::Middle,
    );
    let top = on(run, a + w / 2., density_at(run, b));
    stage.tag(
        [top[0], top[1] - 0.05],
        format!("share {}", short(run.get(SHARE_IN_A_B.name))),
        ink::GOLD,
        Anchor::Middle,
    );
}

fn density_plot(run: &Run) -> Plot {
    let k = run.get_param(0);
    let [xs] = columns_of(run, [X.name]);
    let dens = ensemble::density_bars(&xs, 0., 1., BINS);
    Plot {
        x: Axis::new("x", 0., 1.),
        y: Axis::new("density", 0., k * 1.15),
        series: vec![
            Series::measured("this round", Trace::Bars, dens, ink::VIOLET),
            Series::law("k·x^(k − 1)", 0., 1., 100, |x| k * x.powf(k - 1.)),
        ],
    }
}

fn density_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, w) = (run.get_param(1), run.get_param(2));
    let b = a + w;
    let mid = a + w / 2.;
    algebra::places(
        run,
        &[
            A.at(on(run, a, 0.)),
            B.at(on(run, b, 0.)),
            W.at(on(run, mid, 0.)),
            F_X.at(on(run, 0.85, density_at(run, 0.85))),
            K.at(on(run, 0.95, density_at(run, 0.95))),
            X_SMALL.at(on(run, 0.7, 0.)),
            F_DX_A_TO_B.at(on(run, mid, density_at(run, mid) * 0.3)),
            TOTAL_AREA.at(on(run, 0.8, density_at(run, 0.8) * 0.3)),
            X.at(on(run, 0.6, density_at(run, 0.6) * 0.8)),
            U.at(on(run, 0.5, density_at(run, 0.5) * 0.8)),
            A_LT_X_LT_B.at(on(run, mid, density_at(run, mid) * 0.7)),
            SHARE_IN_A_B.at(on(run, mid, density_at(run, b) + 0.1)),
            DRAWS_NODE.at([RIGHT, BASE]),
        ],
    )
}

pub static DENSITY_SPEC: Spec = Spec {
    after: Some(density_after),
    ..Spec::new(
        density_form,
        density_rows,
        density_draw,
        density_plot,
        density_places,
    )
};

pub const DENSITY: Lens = Lens {
    params: DENSITY_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("density", |seed| {
        Box::new(Algebra::seeded(&DENSITY_SPEC, DENSITY_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn ran(values: &[f64], rounds: f64, seed: u64) -> Algebra {
        let mut m = Algebra::seeded(&DENSITY_SPEC, DENSITY_PARAMS, seed);
        m.set(values);
        m.run
            .step(crate::Dt::new(rounds * DENSITY_TICK + 1e-9).unwrap());
        m
    }

    #[test]
    fn the_share_that_falls_in_a_range_is_the_area_under_the_density() {
        for (s, &(k, a, w)) in [(2., 0.2, 0.3), (1., 0., 0.6), (4., 0.4, 0.6)]
            .iter()
            .enumerate()
        {
            let m = ran(&[k, a, w], 100., 6 + s as u64);
            let draws = 100. * DRAWS as f64;
            assert_eq!(m.run.get("draws"), draws);
            // The chance of a..b from the chance of X below x, xᵏ (U below xᵏ).
            let law = (a + w).powf(k) - a.powf(k);
            let area = m.run.get("∫ f dx, a to b");
            assert!((area - law).abs() < 1e-9, "{k}: {area} vs {law}");
            assert!((m.run.get("total area") - 1.).abs() < 1e-9);
            let share = m.run.get("share in a..b");
            let sd = (law * (1. - law) / draws).sqrt();
            assert!(
                (share - law).abs() < 4. * sd,
                "{k}: {share} vs {law} ± {sd}"
            );
        }
    }
}
