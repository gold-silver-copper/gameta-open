//! An electron in a box, in an even mix of its two lowest waves, ψ = (ψ₁e^(−iE₁t/ħ) +
//! ψ₂e^(−iE₂t/ħ))/√2. Where it is found is a matter of chance, as likely as |ψ|² there (the
//! Born rule): the two waves' phases turn at different rates, so their sum sloshes from side
//! to side, and the chance of finding it in the left half is ½ + (4/3π)cos((E₂ − E₁)t/ħ).

use super::kernel::{elapsed, seconds};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::number::squared;
use crate::math::probability::chance_in;
use crate::math::trigonometry::cosine;
use crate::math::trigonometry::size_squared;
use crate::math::vector_calculus::double_integral;
use crate::phys::constants::{ELECTRON_MASS, PLANCK};
use crate::phys::quantum::wave_momentum;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::PI;

/// The box's width.
const WIDTH: Slider<Nanometre> = Slider::new(0, Range::new("width of the box", 0.6, 2., 1.));

pub const WAVEFUNCTION_PARAMS: &[Param] = &[WIDTH.param];

const P1: Letter<KilogramMetrePerSecond> = Letter::new("p₁");
const HBAR: Letter<JouleSecond> = Letter::new("ħ");
const M: Letter<Kilogram> = Letter::new("m");
const L_NM: Letter<Nanometre> = Letter::new("L");
const L: Letter<Metre> = Letter::new("L (m)");
const E1: Letter<Joule> = Letter::new("E₁");
const OMEGA: Letter<RadianPerSecond> = Letter::new("ω");
const PHASE: Letter<Pure> = Letter::new("cos ωt");
const OVERLAP: Letter<Pure> = Letter::new("4/3π");
const LEFT: Letter<Pure> = Letter::new("P(left)");

/// p₁ = h/2L, E₁ = p₁²/2m = h²/(8mL²), ω = (E₂ − E₁)/ħ = 3E₁/ħ; the two phases' beat cos ωt; P(left) = ½ +
/// (4/3π)·cos ωt.
pub fn wavefunction_form() -> Form {
    let b = Build::<Second>::new();
    let hbar = b.constant_as(PLANCK.value() / std::f64::consts::TAU, HBAR);
    let m = b.constant_as(ELECTRON_MASS.value(), M);
    let nm = b.slider(WIDTH, L_NM);
    let to_m = b.convert(1e-9);
    b.hush(to_m);
    let l = b.named(b.mul(nm, to_m), L);
    // The lowest wave fits the box in half a wavelength: λ₁ = 2L, its momentum h/λ₁, its
    // energy p₁²/2m.
    let two = b.number(2.);
    let p1 = b.named(wave_momentum(&b, b.mul(two, l)), P1);
    let e1 = b.named(squared(&b, p1) / b.mul(two, m), E1);
    let three = b.number(3.);
    let omega = b.named(b.mul(three, e1) / hbar, OMEGA);
    let t = b.t();
    // Two complex phases, beating.
    let phase = b.named(cosine(&b, b.mul(omega, t)), PHASE);
    // How far the chance in the left half swings either way: half the gap between the ends.
    let overlap = b.constant_as((left_half(1.) - left_half(-1.)) / 2., OVERLAP);
    b.mark(overlap, "∫ψ₁ψ₂ over the left half", 0., None);
    let half = b.number(0.5);
    let left = b.named(half + b.mul(overlap, phase), LEFT);
    b.root(left);
    b.finish()
}

fn pace(run: &Run) -> f64 {
    // Two sloshes in about three seconds.
    let omega = run.q(OMEGA).value().max(1.);
    2. * std::f64::consts::TAU / omega / 3.
}

/// |ψ|² at place `x` (a share of the box) at time `t`: ½(ψ₁² + ψ₂² + 2ψ₁ψ₂cos ωt), each ψₙ =
/// √(2/L)sin(nπx/L), in units of 1/L.
fn density(x: f64, cos: f64) -> f64 {
    let (a, b) = ((PI * x).sin(), (2. * PI * x).sin());
    a * a + b * b + 2. * a * b * cos
}

/// The Born rule, apart: |ψ|² summed over the left half by the midpoint rule.
fn left_by_born(cos: f64) -> f64 {
    let n = 2000;
    (0..n)
        .map(|i| density((i as f64 + 0.5) / n as f64 * 0.5, cos))
        .sum::<f64>()
        * 0.5
        / n as f64
}

const ONE: Q<Pure> = Q::new(1.);

static LAW: Law = Law::new("wavefunction");

/// The Born rule, the wavefunction's own law, as a law called: the chance |ψ|² = Re ψ² + Im ψ²
/// at a place where ψ is `re` + i·`im`.
pub fn chance(re: f64, im: f64) -> f64 {
    LAW.gives(size_squared(re, im))
}

/// The chance of finding it in the left half at the slosh's two ends, the two waves in step
/// (`sign` 1) or against it (−1), ψ = (ψ₁ ± ψ₂)/√2, each ψₙ = √2·sin(nπx/L), by the Born rule
/// and the density's own law over the half.
fn left_half(sign: f64) -> f64 {
    let psi = |u: f64| (PI * u).sin() + sign * (2. * PI * u).sin();
    chance_in(|u| chance(psi(u), 0.), 0., 0.5)
}

/// The chance in the left half averaged over a whole slosh: ∬|ψ|² over the half and over a
/// turn of the phases between the waves, τ = ωt from 0 to 2π, by the double integral's own law,
/// |ψ|² by the Born rule (ψ = (ψ₁ + ψ₂e^(−iτ))/√2), over 2π.
fn left_on_average() -> f64 {
    let psi = |u: f64, tau: f64| {
        let (a, b) = (
            std::f64::consts::SQRT_2 * (PI * u).sin(),
            std::f64::consts::SQRT_2 * (2. * PI * u).sin(),
        );
        chance(
            (a + b * tau.cos()) / std::f64::consts::SQRT_2,
            -b * tau.sin() / std::f64::consts::SQRT_2,
        )
    };
    double_integral(psi, [0., 0.5], [0., std::f64::consts::TAU], 60) / std::f64::consts::TAU
}

fn rows(run: &Run) -> Vec<Observable> {
    // The phase apart, from the box's width: ω = 3h/(8mL²)·2π.
    let l = run.q(L_NM);
    let omega: Q<RadianPerSecond> =
        (PLANCK * (3. * std::f64::consts::TAU) / (ELECTRON_MASS * (l * l) * 8.)).to();
    let cos = (omega * elapsed(run)).to::<Radian>().cos();
    let most = run.history_of(LEFT).iter().map(|p| p[1]).fold(0., f64::max);
    vec![
        // Over a whole slosh it is in either half as often.
        Row::new(
            "chance in the left half, over a whole slosh",
            (ONE * left_on_average()).to::<Percent>(),
        )
        .against((ONE * 0.5).to())
        .row(),
        Row::new("chance in the left half", run.q(LEFT).to::<Percent>())
            .against((ONE * left_by_born(cos)).to())
            .row(),
        // The most it has been, over the sloshes kept: ½ + 4/3π by the Born rule.
        Row::new("most in the left half", (ONE * most).to::<Percent>())
            .against((ONE * left_by_born(1.)).to())
            .row(),
        // 2π/ω from the card, against the period worked apart from the width.
        Row::new(
            "slosh's period",
            (Q::<Pure>::new(std::f64::consts::TAU) / run.q(OMEGA)).to::<Femtosecond>(),
        )
        .against((Q::<Radian>::new(std::f64::consts::TAU) / omega).to())
        .row(),
    ]
}

fn after(run: &mut Run) {
    // Kept to a few sloshes, so the phase is read exactly.
    let omega = run.q(OMEGA).value().max(1.);
    if run.t() * omega > 20. * PI {
        run.again();
    }
}

const BOX: ([f32; 2], [f32; 2]) = ([0.2, 0.2], [1.1, 0.8]);

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, b) = BOX;
    algebra::places(
        run,
        &[
            L.at([(a[0] + b[0]) / 2., b[1] + 0.06]),
            L_NM.at([(a[0] + b[0]) / 2. - 0.1, b[1] + 0.06]),
            E1.at([1.3, 0.3]),
            OMEGA.at([1.3, 0.38]),
            PHASE.at([1.3, 0.46]),
            OVERLAP.at([a[0] + 0.1, a[1] - 0.04]),
            LEFT.at([a[0] + 0.2, a[1] - 0.04]),
            P1.at([1.3, 0.22]),
            HBAR.at([1.36, 0.22]),
            M.at([1.42, 0.22]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The box's walls; the chance of finding the electron at each place, |ψ|² from the two
    // waves at the beat's phase now (the form's cos ωt), filled; the left half's share as a
    // bar, as the form gives it.
    let (a, b) = BOX;
    super::kernel::draw_box(stage, BOX);
    let cos = run.q(PHASE).value();
    let pts: Vec<[f32; 2]> = (0..=160)
        .map(|i| {
            let x = f64::from(i) / 160.;
            [
                a[0] + (b[0] - a[0]) * x as f32,
                b[1] - 0.14 * density(x, cos) as f32,
            ]
        })
        .collect();
    kit::glow_path(stage, &pts, 0.002, ink::COOL, 0.9);
    let mid = (a[0] + b[0]) / 2.;
    stage.line(
        [mid, a[1] + 0.05],
        [mid, b[1]],
        kit::pen::HAIR,
        ink::DIM,
        0.6,
        0.,
    );
    let left = run.q(LEFT).value().clamp(0., 1.) as f32;
    stage.rect(
        [a[0], 0.1],
        [a[0] + (b[0] - a[0]) * left, 0.14],
        kit::pen::HAIR,
        ink::GOLD,
        0.9,
        0.3,
    );
    stage.rect([a[0], 0.1], [b[0], 0.14], kit::pen::HAIR, ink::DIM, 0.6, 0.);
    stage.tag(
        [a[0], 0.08],
        format!(
            "found in the left half: {}%",
            crate::short(100. * run.q(LEFT).value())
        ),
        ink::GOLD,
        Anchor::Start,
    );
    stage.tag([mid, b[1] + 0.12], "|ψ|²", ink::COOL, Anchor::Middle);
}

fn plot(run: &Run) -> Plot {
    let omega = run.q(OMEGA).value().max(1.);
    let pts = run.history_of(LEFT);
    let end = 20. * PI / omega;
    Graph::<Second, Pure>::new(
        Axis::new("time", 0., end),
        Axis::new("chance in the left half", 0., 1.),
    )
    .law(|t| ONE * left_by_born((omega * t.value()).cos()))
    .measured(
        "from the cards",
        Trace::Line,
        pts.iter().map(|p| (seconds(p[0]), ONE * p[1])),
        ink::COOL,
    )
    .done()
}

pub static WAVEFUNCTION_SPEC: Spec = Spec {
    h: crate::step!(1e-18),
    pace,
    after: Some(after),
    ..Spec::new(wavefunction_form, rows, draw, plot, places)
};

pub const WAVEFUNCTION: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("born-rule"),
    params: WAVEFUNCTION_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("wavefunction", "4E", |_| {
        Box::new(Algebra::new(&WAVEFUNCTION_SPEC, WAVEFUNCTION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_chance_in_the_left_half_is_the_born_rules_and_sloshes_at_the_beat() {
        for w in [0.6, 1., 2.] {
            let mut m = Algebra::new(&WAVEFUNCTION_SPEC, WAVEFUNCTION_PARAMS);
            m.set(&[w]);
            for _ in 0..50 {
                m.step(crate::dt!(1. / 60.));
                // Closed form apart: ½ + (4/3π)cos ωt, ω = 3h/(8mL²)·2π.
                let l = w * 1e-9;
                let omega = 3. * 6.626_070_15e-34 / (8. * 9.109_383_701_5e-31 * l * l) * 2. * PI;
                let law = 0.5 + 4. / (3. * PI) * (omega * m.run.t()).cos();
                let got = m.run.q(LEFT).value();
                assert!((got - law).abs() < 1e-6, "{w}: {got} {law}");
                assert!((left_by_born((omega * m.run.t()).cos()) - law).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn without_each_part_a_row_breaks() {
        for part in 0..4 {
            let mut m = Algebra::new(&WAVEFUNCTION_SPEC, WAVEFUNCTION_PARAMS);
            m.switch(part, false);
            let mut broken = false;
            for _ in 0..120 {
                m.step(crate::dt!(1. / 60.));
                broken |= m
                    .observables()
                    .iter()
                    .any(|o| o.off().is_some_and(|off| off > 0.05));
            }
            assert!(broken, "part {part}");
        }
    }
}
