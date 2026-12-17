//! Darts thrown at a square with a quarter circle in it: the share that lands inside is the
//! quarter circle's area over the square's, πr²/4, so four times it over r² is π.

use super::{mean_of, mean_so_far, thrown};
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::{self, Algebra, Form, Run, Spec, Stat};
use crate::kit;
use crate::math::number::squared;
use crate::math::probability::ensemble::{again_at, columns_of, count_rounds, log_rising};
use crate::math::pure;
use crate::math::trigonometry::within;
use crate::units::Pure;
use crate::units::count::Darts;
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Series, Stage, Trace, ink, short};
use std::f64::consts::PI;

const R: Letter<Pure> = Letter::new("r");
const R2: Letter<Pure> = Letter::new("r²");
const INSIDE: Letter<Pure> = Letter::new("inside");
const U: Letter<Pure> = Letter::new("U");
const V: Letter<Pure> = Letter::new("V");
const SHARE_INSIDE: Letter<Pure> = Letter::new("share inside");
const FOUR_SHARE_OVER_R2: Letter<Pure> = Letter::new("4·share/r²");
const DARTS: Letter<Pure> = Letter::new("darts");

const DARTS_A_ROUND: Slider<Darts> =
    Slider::new(0, Range::new("darts a round", 100., 2000., 500.).whole());
const RADIUS: Slider<Pure> = Slider::new(1, Range::new("radius", 0.3, 1., 0.8).sym("r"));

pub const DART_PARAMS: &[Param] = &[DARTS_A_ROUND.param, RADIUS.param];
/// The time between rounds, s.
const DART_TICK: f64 = 0.25;
/// The rounds before all start again.
pub const DART_ROUNDS: f64 = 160.;

/// One dart's formulas, run as an ensemble of darts each round: it lands at (U, V) in the
/// unit square, inside the quarter circle when U² + V² < r²; over every dart, the share inside
/// and π read from it, 4·share/r².
pub fn dart_form() -> Form {
    let b = Build::<Pure>::new();
    let r = b.slider(RADIUS, R);
    b.many(500, crate::step!(DART_TICK));
    let who = b.site();
    let u = thrown(&b, Some(who), U.name);
    let v = thrown(&b, Some(who), V.name);
    b.join(v, u);
    let inside = b.named(within(&b, u, v, r), INSIDE);
    let rounds = count_rounds(&b);
    b.gather(Stat::Sum, rounds, DARTS.name);
    let so_far = mean_so_far(&b, inside, "inside, a dart");
    let share = b.named(mean_of(&b, so_far, SHARE_INSIDE.name), SHARE_INSIDE);
    let four = b.number(4.);
    let rr = squared(&b, r);
    let rr = b.named(rr, R2);
    let pi = b.named(four * share / rr, FOUR_SHARE_OVER_R2);
    b.root(pi);
    b.finish()
}

fn dart_after(run: &mut Run) {
    run.resize(run.get_param(0).round() as usize);
    again_at(run, "rounds", DART_ROUNDS);
    let n = run.get(DARTS.name);
    log_rising(run, n, FOUR_SHARE_OVER_R2.name);
}

fn dart_rows(run: &Run) -> Vec<Observable> {
    let r = run.get_param(1);
    let q = PI * r * r / 4.;
    let n = run.get(DARTS.name).max(1.);
    let sd = (q * (1. - q) / n).sqrt();
    vec![
        Row::new("π from the darts, 4·share/r²", run.q(FOUR_SHARE_OVER_R2))
            .against(pure(PI))
            .spread(pure(4. * sd / (r * r)))
            .row(),
        Row::new("share inside", run.q(SHARE_INSIDE))
            .against(pure(q))
            .spread(pure(sd))
            .row(),
        Count::new(
            "darts",
            (run.get(DARTS.name)).round().max(0.) as u64,
            "darts",
        )
        .row(),
    ]
}

/// The unit square on the stage, (0, 0) at its bottom left.
const SQUARE: ([f32; 2], f32) = ([0.36, 0.88], 0.76);

fn on_square(x: f64, y: f64) -> [f32; 2] {
    let (corner, side) = SQUARE;
    [corner[0] + side * x as f32, corner[1] - side * y as f32]
}

fn dart_draw(run: &Run, stage: &mut Stage) {
    let r = run.get_param(1);
    stage.rect(
        on_square(0., 1.),
        on_square(1., 0.),
        0.002,
        ink::WALL,
        0.9,
        0.,
    );
    let arc: Vec<[f32; 2]> = (0..=90)
        .map(|i| {
            let a = PI / 2. * f64::from(i) / 90.;
            on_square(r * a.cos(), r * a.sin())
        })
        .collect();
    stage.path(&arc, kit::pen::LINE, ink::INK, 0.9, 0.3);
    let [us, vs, ins] = columns_of(run, [U.name, V.name, INSIDE.name]);
    for ((u, v), i) in us.iter().zip(&vs).zip(&ins) {
        let hit = *i > 0.5;
        stage.disc(
            on_square(*u, *v),
            0.004,
            if hit { ink::GOLD } else { ink::DIM },
            0.9,
            if hit { 0.3 } else { 0. },
        );
    }
    let p = on_square(1., 0.5);
    stage.tag(
        [p[0] + 0.03, p[1]],
        format!("π ≈ {}", short(run.get(FOUR_SHARE_OVER_R2.name))),
        ink::GOLD,
        Anchor::Start,
    );
    stage.tag(
        [p[0] + 0.03, p[1] + 0.05],
        format!("{} darts", run.get(DARTS.name)),
        ink::MUTED,
        Anchor::Start,
    );
    let o = on_square(0., 0.);
    stage.tag([o[0] - 0.01, o[1] + 0.035], "0", ink::MUTED, Anchor::End);
    let e = on_square(r, 0.);
    stage.tag([e[0], e[1] + 0.035], "r", ink::INK, Anchor::Middle);
}

fn dart_plot(run: &Run) -> Plot {
    let most = DART_ROUNDS * run.members() as f64;
    Plot {
        x: Axis::new("darts", 0., most),
        y: Axis::new("4·share/r²", 2.6, 3.7),
        series: vec![
            Series::measured("so far", Trace::Line, run.log.clone(), ink::GOLD),
            Series::theory("π", Trace::Level, vec![[0., PI]]),
        ],
    }
}

fn dart_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let r = run.get_param(1);
    let p = on_square(1., 0.5);
    algebra::places(
        run,
        &[
            R.at(on_square(r, 0.)),
            R2.at(on_square(r * 0.707, r * 0.707)),
            INSIDE.at(on_square(r * 0.25, r * 0.6)),
            U.at(on_square(0.9, 0.05)),
            V.at(on_square(0.05, 0.9)),
            SHARE_INSIDE.at([p[0] + 0.05, p[1] + 0.1]),
            FOUR_SHARE_OVER_R2.at([p[0] + 0.05, p[1]]),
            DARTS.at([p[0] + 0.05, p[1] + 0.05]),
        ],
    )
}

pub static DART_SPEC: Spec = Spec {
    after: Some(dart_after),
    ..Spec::new(dart_form, dart_rows, dart_draw, dart_plot, dart_places)
};

pub const CHANCE_AREA: Lens = Lens {
    params: DART_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Throw again"),
    ..crate::math::spine::lens_of("chance-area", |seed| {
        Box::new(Algebra::seeded(&DART_SPEC, DART_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn ran(values: &[f64], rounds: f64, seed: u64) -> Algebra {
        let mut m = Algebra::seeded(&DART_SPEC, DART_PARAMS, seed);
        m.set(values);
        m.run
            .step(crate::Dt::new(rounds * DART_TICK + 1e-9).unwrap());
        m
    }

    #[test]
    fn four_times_the_share_inside_over_r_squared_comes_to_pi() {
        for (k, &r) in [1., 0.8, 0.3].iter().enumerate() {
            let m = ran(&[2000., r], 100., 3 + k as u64);
            let n = 200_000.;
            assert_eq!(m.run.get("darts"), n);
            // The quarter circle's area over the square's, by a fine grid apart.
            let g = 2000;
            let inside = (0..g * g)
                .filter(|i| {
                    let (x, y) = (
                        (f64::from(i % g) + 0.5) / f64::from(g),
                        (f64::from(i / g) + 0.5) / f64::from(g),
                    );
                    x * x + y * y < r * r
                })
                .count() as f64
                / f64::from(g * g);
            let share = m.run.get("share inside");
            let sd = (inside * (1. - inside) / n).sqrt();
            assert!(
                (share - inside).abs() < 4. * sd + 1e-3,
                "{r}: {share} vs {inside}"
            );
            assert!((m.run.get("4·share/r²") - PI).abs() < 4. * 4. * sd / (r * r) + 0.01);
        }
    }
}
