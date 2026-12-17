//! Electrons, each prepared in the same mix of two levels, c₁ψ₁ + c₂ψ₂, have their energy
//! looked at, and at once looked at again. The first look finds E₁ with chance |c₁|² and E₂
//! otherwise, by chance alone; the look leaves the electron in the level it found, so the
//! second look finds the same, every time.

use crate::algebra::Vector;
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Stat};
use crate::kit::{self, Graph};
use crate::math::linear::projected;
use crate::math::number::square_root;
use crate::math::probability::thrown;
use crate::math::trigonometry::squared_size;
use crate::phys::quantum::expected_value;
use crate::units::*;
use crate::{Anchor, Axis, Count, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The first level's amplitude in the mix (c₂ = √(1 − c₁²)).
const AMPLITUDE: Slider<Pure> =
    Slider::new(0, Range::new("first level's amplitude c₁", 0., 1., 0.6));

pub const MEASUREMENT_PARAMS: &[Param] = &[AMPLITUDE.param];

/// Electrons looked at each round, and the round's length in the form's time.
pub const ELECTRONS: usize = 400;
const ROUND: f64 = 1.;

const C1: Letter<Pure> = Letter::new("c₁");
const P1: Letter<Pure> = Letter::new("|c₁|²");
const FIRST: Letter<Pure> = Letter::new("first look: E₁?");
const SECOND: Letter<Pure> = Letter::new("second look: E₁?");
const SAME: Letter<Pure> = Letter::new("the same?");
/// The two shadows added, along each level: the state again (the levels are all there is).
const BACK1: Letter<Pure> = Letter::new("shadows along E₁");
const BACK2: Letter<Pure> = Letter::new("shadows along E₂");

/// For each electron: |c₁|² = c₁²; the first look finds E₁ if a draw u₁ < |c₁|²; the second
/// is the first again (κ = 1, the state left in the level found), or else a fresh draw
/// u₂ < |c₁|²; the two agree or not; the round's counts gathered.
pub fn measurement_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.many(ELECTRONS, crate::step!(ROUND)));
    let c1 = b.slider(AMPLITUDE, C1);
    // The state (c₁, c₂), c₂ what c₁ leaves of one; its shadow on each level, and the chance of
    // each the shadow's size squared (real amplitudes: no imaginary part), the first's share of
    // both. The projection is one part, both shadows; the size squared one part, every time.
    let (zero, one) = (b.number(0.), b.number(1.));
    let c1_squared = squared_size(&b, c1, zero);
    let c2 = square_root(&b, one - c1_squared);
    let state = Vector::new(&b, [c1, c2]);
    let on1 = projected(&b, state, Vector::new(&b, [one, zero]));
    let on2 = projected(&b, state, Vector::new(&b, [zero, one]));
    let [x1, y1] = on1.xs;
    for n in on2.xs {
        b.join(n, x1);
    }
    let [x2, y2] = on2.xs;
    // The two shadows added make the state again: the levels are all a state can be found in.
    let back1 = b.named(x1 + x2, BACK1);
    let back2 = b.named(y1 + y2, BACK2);
    b.hush(back1);
    b.hush(back2);
    let (q1, q2) = (squared_size(&b, x1, zero), squared_size(&b, y2, zero));
    b.join(q1, c1_squared);
    b.join(q2, c1_squared);
    let p1 = b.named(q1 / (q1 + q2), P1);
    // Each look a throw of the coin: one part, both throws.
    let u1 = thrown(&b, None, "u₁");
    let first = b.named(b.less(u1, p1), FIRST);
    let u2 = thrown(&b, None, "u₂");
    b.join(u2, u1);
    let fresh = b.less(u2, p1);
    let kappa = b.constant::<Pure>(1., "κ");
    b.mark(kappa, "the state is now the level found", 0., None);
    let one = b.number(1.);
    let second = b.named(b.mul(kappa, first) + b.mul(one - kappa, fresh), SECOND);
    let same = b.named(
        b.mul(first, second) + b.mul(one - first, one - second),
        SAME,
    );
    let found = b.gather(Stat::Sum, first, "found at E₁");
    b.gather(Stat::Sum, same, "the same twice");
    b.root(found);
    b.finish()
}

fn pace(_: &Run) -> f64 {
    // A round about every two thirds of a second.
    1.5 * ROUND
}

fn rows(run: &Run) -> Vec<Observable> {
    let n = ELECTRONS as u64;
    let p = run.q(C1).value().powi(2);
    let found = run.get("found at E₁").round().max(0.) as u64;
    let same = run.get("the same twice").round().max(0.) as u64;
    // The level expected by the observable's own law, E₁'s 1 and E₂'s 2 by their chances,
    // against the level found on average this round.
    let found_share = found as f64 / n.max(1) as f64;
    vec![
        Row::new(
            "the level expected, of the level found on average",
            Q::<Pure>::new(1.) * expected_value(&[p, 1. - p], &[1., 2.]),
        )
        .against(Q::<Pure>::new(1.) * (2. - found_share))
        .spread(Q::<Pure>::new(1.) * (p * (1. - p) / n.max(1) as f64).sqrt().max(1e-9))
        .row(),
        // The two levels' shadows added, along each: the state (c₁, c₂) again.
        Row::new("both shadows, along E₁", run.q(BACK1))
            .against(Q::<Pure>::new(1.) * p.sqrt())
            .row(),
        Row::new("both shadows, along E₂", run.q(BACK2))
            .against(Q::<Pure>::new(1.) * (1. - p).max(0.).sqrt())
            .row(),
        // The chance each look finds E₁, as the form has it: the shadow's size squared, of both.
        Row::new("chance of E₁ each look", run.q(P1))
            .against(Q::<Pure>::new(1.) * p)
            .row(),
        Count::new("found at E₁, first look", found, "electrons")
            .of_trials(n, p)
            .row(),
        Count::new("found at E₂, first look", n - found.min(n), "electrons")
            .of_trials(n, 1. - p)
            .row(),
        Count::new("the same on the second look", same, "electrons")
            .of_trials(n, 1.)
            .row(),
    ]
}

/// The electrons on a grid of 20 by 20.
fn cell(i: usize) -> [f32; 2] {
    [
        0.14 + 0.034 * (i % 20) as f32,
        0.18 + 0.034 * (i / 20) as f32,
    ]
}

fn looks(run: &Run) -> Vec<(f64, f64)> {
    let (Some(a), Some(b)) = (run.form.named(FIRST.name), run.form.named(SECOND.name)) else {
        return Vec::new();
    };
    let c = run.columns(&[a, b]);
    match (c.first(), c.get(1)) {
        (Some(x), Some(y)) => x.iter().copied().zip(y.iter().copied()).collect(),
        _ => Vec::new(),
    }
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            FIRST.at(cell(0)),
            SECOND.at(cell(21)),
            SAME.at(cell(42)),
            C1.at([0.98, 0.3]),
            P1.at([1.1, 0.3]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // Each electron of this round: a dot in the colour of the level its first look found, a
    // ring in the colour its second look found; at the right the two levels' counts as bars,
    // with the share the chance |c₁|² gives marked on them.
    let colour = |e1: f64| if e1 > 0.5 { ink::COOL } else { ink::GOLD };
    for (i, (a, b)) in looks(run).into_iter().enumerate().take(ELECTRONS) {
        let at = cell(i);
        kit::ball(stage, at, 0.007, colour(a), 0.6);
        stage.ring(at, 0.012, kit::pen::HAIR, colour(b), 0.9, 0.);
    }
    let n = ELECTRONS as f64;
    let found = run.get("found at E₁") / n;
    let p = run.q(C1).value().powi(2);
    let (x0, foot, tall) = (0.98_f32, 0.86_f32, 0.6_f32);
    for (k, (share, law, c)) in [(found, p, ink::COOL), (1. - found, 1. - p, ink::GOLD)]
        .into_iter()
        .enumerate()
    {
        let x = x0 + 0.16 * k as f32;
        let top = foot - tall * share as f32;
        stage.rect([x, top], [x + 0.1, foot], kit::pen::LINE, c, 0.9, 0.2);
        let y = foot - tall * law as f32;
        stage.line(
            [x - 0.02, y],
            [x + 0.12, y],
            kit::pen::HAIR,
            ink::INK,
            0.8,
            0.,
        );
        stage.tag(
            [x + 0.05, foot + 0.04],
            if k == 0 { "E₁" } else { "E₂" },
            c,
            Anchor::Middle,
        );
    }
    stage.tag(
        [0.14, 0.12],
        "dot: first look; ring: second look; blue E₁, gold E₂",
        ink::MUTED,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let n = ELECTRONS as f64;
    Graph::<Pure, Pure>::new(
        Axis::new("first level's amplitude c₁", 0., 1.),
        Axis::new("share found at E₁", 0., 1.),
    )
    .law(|c| (c * c).to())
    .now(
        (run.q(C1), Q::<Pure>::new(1.) * (run.get("found at E₁") / n)),
        ink::COOL,
    )
    .done()
}

pub static MEASUREMENT_SPEC: Spec = Spec {
    pace,
    ..Spec::new(measurement_form, rows, draw, plot, places)
};

pub const MEASUREMENT: crate::Lens = crate::Lens {
    scale: Some(-9),
    params: MEASUREMENT_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("measurement", "4E", |_| {
        Box::new(Algebra::new(&MEASUREMENT_SPEC, MEASUREMENT_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_first_look_finds_e1_with_chance_c1_squared_and_the_second_agrees() {
        for c in [0.3, 0.6, 0.9] {
            let mut m = Algebra::seeded(&MEASUREMENT_SPEC, MEASUREMENT_PARAMS, 3);
            m.set(&[c]);
            let (mut found, mut rounds) = (0., 0.);
            for _ in 0..600 {
                m.step(crate::dt!(1. / 60.));
                found += m.run.get("found at E₁");
                rounds += 1.;
                assert_eq!(m.run.get("the same twice"), ELECTRONS as f64);
            }
            // The share over many rounds against c² (closed form), within its chance spread
            // (the rounds overlap, so the spread is taken as one round's, over the root of
            // the rounds there are at least).
            let share = found / (rounds * ELECTRONS as f64);
            let p: f64 = c * c;
            let sd = (p * (1. - p) / (ELECTRONS as f64 * 10.)).sqrt();
            assert!((share - p).abs() < 4. * sd + 1e-9, "{c}: {share} {p}");
        }
    }

    #[test]
    fn without_the_square_or_the_collapse_a_row_breaks() {
        for part in 0..2 {
            let mut m = Algebra::seeded(&MEASUREMENT_SPEC, MEASUREMENT_PARAMS, 5);
            m.switch(part, false);
            for _ in 0..60 {
                m.step(crate::dt!(1. / 60.));
            }
            let broken = m
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
