//! An electron in a well of finite depth V₀. Inside, its wave goes as cos kx, k = √(2mE)/ħ;
//! outside, where its energy is short of the wall's, it dies away as e^(−κx), κ =
//! √(2m(V₀ − E))/ħ, leaking into the walls. The two must join smoothly at the walls, k·tan(ka/2)
//! = κ, which only some energies do: the lowest is found by Newton's steps.

use super::kernel::hbar;
use super::kernel::with_numbers;
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::calculus::newton_root;
use crate::math::functions::exp;
use crate::math::number::square_root;
use crate::math::trigonometry::{cosine, sine};
use crate::phys::constants::ELECTRON_MASS;
use crate::phys::quantum::box_lowest_of;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The well's depth and width.
const DEPTH: Slider<ElectronVolt> = Slider::new(0, Range::new("well's depth", 0.3, 5., 1.));
const WIDTH: Slider<Nanometre> = Slider::new(1, Range::new("well's width", 0.4, 2., 1.));

pub const FINITE_WELL_PARAMS: &[Param] = &[DEPTH.param, WIDTH.param];

const HBAR: Letter<JouleSecond> = Letter::new("ħ");
const M: Letter<Kilogram> = Letter::new("m");
const V0_EV: Letter<ElectronVolt> = Letter::new("V₀");
const V0: Letter<Joule> = Letter::new("V₀ (J)");
const A_NM: Letter<Nanometre> = Letter::new("a");
const A: Letter<Metre> = Letter::new("a (m)");
const E_TRY: Letter<Joule> = Letter::new("E′");
const MISMATCH: Letter<PerMetre> = Letter::new("k sin − κ cos");
const START: Letter<Joule> = Letter::new("E₀");
const BOX: Letter<Joule> = Letter::new("E_box");
const E: Letter<Joule> = Letter::new("E");
const K: Letter<PerMetre> = Letter::new("k");
const KAPPA: Letter<PerMetre> = Letter::new("κ");

const JOULE: Q<Joule> = Q::new(1.);

/// The join at the wall for a trial energy E′: k·sin(ka/2) − κ·cos(ka/2), zero where the
/// inside wave and the leaking one meet smoothly; its root E by Newton's steps from E₀ =
/// E_box·V₀/(E_box + V₀); at the root the inside and outside rates k and κ.
pub fn finite_well_form() -> Form {
    let b = Build::<Second>::new();
    let hbar = b.constant_as(hbar().value(), HBAR);
    let m = b.constant_as(ELECTRON_MASS.value(), M);
    let v0ev = b.slider(DEPTH, V0_EV);
    let to_j = b.convert(ELECTRON_VOLT_J);
    b.hush(to_j);
    let v0 = b.named(b.mul(v0ev, to_j), V0);
    let anm = b.slider(WIDTH, A_NM);
    let to_m = b.convert(1e-9);
    b.hush(to_m);
    let a = b.named(b.mul(anm, to_m), A);
    let two = b.number(2.);
    let half = b.number(0.5);
    // k = √(2mE)/ħ inside, κ = √(2m(V₀ − E))/ħ outside: the root is one part, however often
    // it is taken.
    let first = std::cell::Cell::new(None);
    let rate = |energy| {
        let r = square_root(&b, b.mul3(two, m, energy));
        match first.get() {
            Some(f) => b.join(r, f),
            None => first.set(Some(r)),
        }
        r / hbar
    };
    let e_try = b.axis::<Joule>(0);
    b.named(e_try, E_TRY);
    let k_try = rate(e_try);
    let kappa_try = rate(v0 - e_try);
    // κ: how fast the wave dies away outside, e^(−κx).
    let ka = b.mul3(half, k_try, a);
    let g = b.named(
        b.mul(k_try, sine(&b, ka)) - b.mul(kappa_try, cosine(&b, ka)),
        MISMATCH,
    );
    // Newton's steps start below both the infinite box's level and the depth (a start, which
    // no row sees: where the steps begin, not where they end).
    let boxed = b.named(box_lowest_of(&b, hbar, a, m), BOX);
    let start = b.named(b.mul(boxed, v0) / (boxed + v0), START);
    let e = b.named(newton_root(&b, g, e_try, start), E);
    b.named(rate(e), K);
    b.named(rate(v0 - e), KAPPA);
    b.root(e);
    b.finish()
}

/// A nanometre.
const NANOMETRE: Q<Metre> = Q::new(1e-9);

static LAW: Law = Law::new("finite-well");

/// A shallow well's own law, as a law called: how fast the wave dies away inside a wall `v0`
/// high at the energy `e` below its top, κ = √(2m(V₀ − E))/ħ.
pub fn dying_rate(v0: Q<ElectronVolt>, e: Q<ElectronVolt>) -> Q<PerMetre> {
    dying_rate_of(ELECTRON_MASS, v0.to(), e.to())
}

/// The finite well's own law for a particle of any mass `m`, as a law called: how fast its
/// wave dies away inside a wall of height `v0` above its energy `e`, κ = √(2m(V₀ − E))/ħ (0
/// where the wall is not above it).
pub fn dying_rate_of(m: Q<Kilogram>, v0: Q<Joule>, e: Q<Joule>) -> Q<PerMetre> {
    let gap = (v0 - e).max(Q::new(0.));
    LAW.gives((m * gap * 2.).sqrt().to::<KilogramMetrePerSecond>() / hbar())
        .to()
}

/// The lowest level apart, by halving: the root of k·tan(ka/2) − κ below the infinite
/// box's ground level and V₀.
pub fn ground_by_halving(v0: Q<ElectronVolt>, a: Q<Nanometre>) -> Q<ElectronVolt> {
    let (v, w) = (v0.to::<Joule>().value(), a.to::<Metre>().value());
    let (m, hb) = (ELECTRON_MASS.value(), hbar().value());
    let g = |e: f64| {
        let k = (2. * m * e).sqrt() / hb;
        let kappa = (2. * m * (v - e)).max(0.).sqrt() / hb;
        k * (k * w / 2.).sin() - kappa * (k * w / 2.).cos()
    };
    // ka/2 runs from 0 to π/2 over the ground state: below that the root lies.
    let top = (hb * std::f64::consts::PI / w).powi(2) / (2. * m);
    let (mut lo, mut hi) = (v * 1e-9, top.min(v));
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if g(mid) > 0. {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    (JOULE * (0.5 * (lo + hi))).to()
}

/// How far it leaks into the wall, apart: 1/κ at an energy `e`.
fn leak(v0: Q<ElectronVolt>, e: Q<ElectronVolt>) -> Q<Nanometre> {
    let gap = (v0 - e).to::<Joule>().max(Q::new(1e-40));
    (hbar() / (ELECTRON_MASS * gap * 2.).sqrt()).to()
}

/// The lowest level of an infinitely deep box as wide, (πħ/a)²/2m.
fn box_lowest(a: Q<Nanometre>) -> Q<ElectronVolt> {
    let p = hbar() * std::f64::consts::PI / a;
    (p * p / (ELECTRON_MASS * 2.)).to()
}

/// The rows that have a number (see [`with_numbers`]).
fn rows(run: &Run) -> Vec<Observable> {
    let (v0, a) = (run.q(V0_EV), run.q(A_NM));
    let ground = ground_by_halving(v0, a);
    with_numbers(vec![
        Row::new("lowest level", run.q(E).to::<ElectronVolt>())
            .against(ground)
            .row(),
        Row::new(
            "leaks into the wall by 1/κ",
            (Q::<Pure>::new(1.) / run.q(KAPPA)).to::<Nanometre>(),
        )
        .against(leak(v0, ground))
        .row(),
        // Into the wall the chance dies away as e^(−2κx): a nanometre in, by the exponential.
        Row::new(
            "chance a nanometre into the wall, of at its face",
            Q::<Pure>::new(1.) * exp(-2. * (run.q(KAPPA) * NANOMETRE).to::<Pure>().value()),
        )
        .against(
            Q::<Pure>::new(1.) * (-2. * (NANOMETRE / leak(v0, ground)).to::<Pure>().value()).exp(),
        )
        .row(),
        // Inside, the wave's length 2π/k at the level found. Apart: 2πħ/√(2mE) at the level by
        // halving.
        Row::new(
            "the wave's length inside",
            (Q::<Pure>::new(std::f64::consts::TAU) / run.q(K)).to::<Nanometre>(),
        )
        .against(
            (hbar() * std::f64::consts::TAU / (ELECTRON_MASS * ground.to::<Joule>() * 2.).sqrt())
                .to(),
        )
        .row(),
        // The box's level the steps start from, as they read it.
        Row::new("the infinite box's lowest", run.q(BOX).to::<ElectronVolt>())
            .against(box_lowest(a))
            .row(),
    ])
}

/// The well on the stage: its walls' x, its floor and its top's y, and the stage's scale.
const MID: f32 = 0.78;
const FLOOR: f32 = 0.85;
const TOP: f32 = 0.25;

fn geometry(run: &Run) -> (f32, f32) {
    // Half the width on the stage, a nanometre 0.25 units; the depth as tall as the drawing.
    let half = 0.25 * run.q(A_NM).value() as f32 / 2.;
    let per_ev = (FLOOR - TOP) / run.q(V0_EV).value().max(1e-9) as f32;
    (half, per_ev)
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (half, per_ev) = geometry(run);
    let level = FLOOR - per_ev * run.q(E).to::<ElectronVolt>().value() as f32;
    algebra::places(
        run,
        &[
            E.at([MID, level - 0.04]),
            K.at([MID - 0.05, level + 0.05]),
            KAPPA.at([MID + half + 0.1, level + 0.05]),
            V0.at([MID + half + 0.2, TOP]),
            V0_EV.at([MID + half + 0.3, TOP]),
            A.at([MID, FLOOR + 0.05]),
            A_NM.at([MID + 0.08, FLOOR + 0.05]),
            MISMATCH.at([MID - half - 0.2, TOP]),
            E_TRY.at([MID - half - 0.3, TOP]),
            HBAR.at([0.12, 0.9]),
            M.at([0.18, 0.9]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The well's walls to scale; the lowest level as a line at its energy; on it the wave as
    // the form's k and κ make it: cos kx inside, joined to e^(−κx) dying into each wall.
    let (half, per_ev) = geometry(run);
    let (l, r) = (MID - half, MID + half);
    let wall = [
        [0.1, TOP],
        [l, TOP],
        [l, FLOOR],
        [r, FLOOR],
        [r, TOP],
        [1.46, TOP],
    ];
    stage.path(&wall, kit::pen::LINE, ink::INK, 0.9, 0.);
    let e = run.q(E).to::<ElectronVolt>().value();
    let level = FLOOR - per_ev * e as f32;
    stage.line(
        [0.1, level],
        [1.46, level],
        kit::pen::HAIR,
        ink::GOLD,
        0.6,
        0.,
    );
    let (k, kappa) = (run.q(K).value(), run.q(KAPPA).value());
    let a = run.q(A).value();
    let m_per_stage = a / f64::from(2. * half).max(1e-9);
    let edge = (k * a / 2.).cos();
    let pts: Vec<[f32; 2]> = (0..=240)
        .map(|i| {
            let sx = 0.1 + (1.36 * i as f32 / 240.);
            let x = f64::from(sx - MID) * m_per_stage;
            let psi = if x.abs() <= a / 2. {
                (k * x).cos()
            } else {
                edge * (-kappa * (x.abs() - a / 2.)).exp()
            };
            [sx, level - 0.12 * psi as f32]
        })
        .collect();
    kit::glow_path(stage, &pts, 0.002, ink::COOL, 0.9);
    stage.tag(
        [0.1, 0.1],
        format!(
            "lowest level {e} eV; it leaks {} nm into each wall",
            crate::short(1e9 / kappa.max(1e-30)),
            e = crate::short(e)
        ),
        ink::MUTED,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let a = run.q(A_NM);
    Graph::<ElectronVolt, ElectronVolt>::new(
        Axis::new("well's depth", 0., 5.),
        Axis::new("lowest level", 0., 1.6),
    )
    .law(|v| ground_by_halving(v.max(Q::new(0.01)), a))
    .now((run.q(V0_EV), run.q(E).to()), ink::COOL)
    .done()
}

pub static FINITE_WELL_SPEC: Spec = Spec::new(finite_well_form, rows, draw, plot, places);

pub const FINITE_WELL: crate::Lens = crate::Lens {
    scale: Some(-9),
    params: FINITE_WELL_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("finite-well", "4E", |_| {
        Box::new(Algebra::new(&FINITE_WELL_SPEC, FINITE_WELL_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// Newton's seed reads the very box level the row shows: that one node (BOX) asked wrong
    /// alone, in the running form, both the seed and the row move.
    #[test]
    fn the_newton_seed_reads_the_box_level_the_row_shows() {
        let mut m = Algebra::new(&FINITE_WELL_SPEC, FINITE_WELL_PARAMS);
        let form = &m.run.form;
        let Some((i, part)) = form
            .named(BOX.name)
            .and_then(|i| Some((i, form.nodes.get(i)?.part?)))
        else {
            panic!("no box level marked as matter-wave's");
        };
        let node = crate::law::Node {
            instance: form.instance.0,
            node: i,
            at: part.at,
            joined: false,
        };
        let read = |m: &mut Algebra| {
            m.step(crate::dt!(1. / 60.));
            let row = m
                .observables()
                .into_iter()
                .find(|o| o.name() == "the infinite box's lowest")
                .map_or(f64::NAN, |o| o.value());
            (m.run.q(START).value(), row)
        };
        let (seed, row) = read(&mut m);
        let (wrong_seed, wrong_row) = crate::law::wrong_node("matter-wave", node, || read(&mut m));
        assert!((wrong_seed / seed - 1.).abs() > 0.05, "{seed} {wrong_seed}");
        assert!((wrong_row / row - 1.3).abs() < 1e-6, "{row} {wrong_row}");
    }

    #[test]
    fn newtons_steps_find_the_level_that_joins_the_waves_below_the_infinite_boxs() {
        for (v0, a) in [(0.3, 1.), (1., 1.), (5., 0.4), (2., 2.)] {
            let mut m = Algebra::new(&FINITE_WELL_SPEC, FINITE_WELL_PARAMS);
            m.set(&[v0, a]);
            m.step(crate::dt!(1. / 60.));
            let e = m.run.q(E).to::<ElectronVolt>().value();
            let law = ground_by_halving(Q::new(v0), Q::new(a)).value();
            assert!((e / law - 1.).abs() < 1e-6, "{v0} {a}: {e} {law}");
            // Closed form apart: below the infinite box's h²/(8ma²) and the depth.
            let inf = 6.626_070_15e-34f64.powi(2)
                / (8. * 9.109_383_701_5e-31 * (a * 1e-9f64).powi(2))
                / 1.602_176_634e-19;
            assert!(e < inf && e < v0, "{v0} {a}: {e} {inf}");
        }
    }

    #[test]
    fn without_the_leak_or_newtons_steps_a_row_breaks() {
        for part in 0..2 {
            let mut m = Algebra::new(&FINITE_WELL_SPEC, FINITE_WELL_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            let broken = m
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
