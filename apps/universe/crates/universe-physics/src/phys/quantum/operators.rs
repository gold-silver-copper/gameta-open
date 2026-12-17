//! An electron in a box, in a mix of its two lowest waves, ψ = c₁ψ₁e^(−iE₁t/ħ) +
//! c₂ψ₂e^(−iE₂t/ħ). Each observable is an operator; its expected value is ∫ψ*·(operator ψ) dx.
//! In the waves of the box the place operator has the element x₁₂ = ∫ψ₁xψ₂ dx = −16L/(9π²)
//! between the two levels, so ⟨x⟩ = L/2 + 2c₁c₂x₁₂cos ωt, ω = (E₂ − E₁)/ħ; the momentum
//! follows it, ⟨p⟩ = m·d⟨x⟩/dt; the energy is the levels' energies weighed by their chances,
//! ⟨E⟩ = |c₁|²E₁ + |c₂|²E₂.

use super::kernel::{hbar, metres, seconds};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::fourier_pde::inner_of;
use crate::math::linear::spectral_of;
use crate::math::number::{square_root, square_root_of, squared};
use crate::math::probability::mean;
use crate::math::trigonometry::{cosine, sin, sine};
use crate::phys::constants::{ELECTRON_MASS, PLANCK};
use crate::phys::quantum::{phase_rate, wave_momentum};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::{PI, TAU};

/// The second level's share of the mix, and the box's width.
const SHARE: Slider<Pure> = Slider::new(0, Range::new("chance of the second level", 0., 1., 0.5));
const WIDTH: Slider<Nanometre> = Slider::new(1, Range::new("width of the box", 0.6, 2., 1.));

pub const OPERATORS_PARAMS: &[Param] = &[SHARE.param, WIDTH.param];

const HBAR: Letter<JouleSecond> = Letter::new("ħ");
const M: Letter<Kilogram> = Letter::new("m");
const L_NM: Letter<Nanometre> = Letter::new("L");
const L: Letter<Metre> = Letter::new("L (m)");
const E1: Letter<Joule> = Letter::new("E₁");
const E2: Letter<Joule> = Letter::new("E₂");
const P2: Letter<Pure> = Letter::new("|c₂|²");
const P1: Letter<Pure> = Letter::new("|c₁|²");
const C1C2: Letter<Pure> = Letter::new("c₁c₂");
const OMEGA: Letter<RadianPerSecond> = Letter::new("ω");
const PHASE: Letter<Pure> = Letter::new("ωt");
const X12: Letter<Metre> = Letter::new("x₁₂");
const X: Letter<Metre> = Letter::new("⟨x⟩");
const P: Letter<KilogramMetrePerSecond> = Letter::new("⟨p⟩");
const E: Letter<Joule> = Letter::new("⟨E⟩");

/// E₁ = h²/(8mL²), E₂ = 4E₁; |c₁|² = 1 − |c₂|², c₁c₂ = √(|c₁|²|c₂|²); ω = (E₂ − E₁)/ħ;
/// x₁₂ = −16L/(9π²); ⟨x⟩ = L/2 + 2c₁c₂x₁₂cos ωt; ⟨p⟩ = −2c₁c₂x₁₂·m·ω·sin ωt;
/// ⟨E⟩ = |c₁|²E₁ + |c₂|²E₂.
pub fn operators_form() -> Form {
    let b = Build::<Second>::new();
    let hbar = b.constant_as(PLANCK.value() / TAU, HBAR);
    let m = b.constant_as(ELECTRON_MASS.value(), M);
    b.hush(m);
    let nm = b.slider(WIDTH, L_NM);
    let to_m = b.convert(1e-9);
    b.hush(to_m);
    let l = b.named(b.mul(nm, to_m), L);
    // The lowest wave fits the box in half a wavelength: its momentum h/2L, de Broglie's, its
    // energy p²/2m = h²/(8mL²).
    let two = b.number(2.);
    let p1_ = wave_momentum(&b, b.mul(two, l));
    let e1 = b.named(squared(&b, p1_) / b.mul(two, m), E1);
    let four = b.number(4.);
    let e2 = b.named(b.mul(four, e1), E2);
    let p2 = b.slider(SHARE, P2);
    let one = b.number(1.);
    let p1 = b.named(one - p2, P1);
    b.hush(p1);
    let c1c2 = b.named(square_root(&b, b.mul(p1, p2)), C1C2);
    b.hush(c1c2);
    let omega = b.named((e2 - e1) / hbar, OMEGA);
    let phase = b.named(b.mul(omega, b.t()), PHASE);
    // Each level's phase turns.
    let k = b.constant::<Pure>(place_between(), "∫ψ₁·x·ψ₂ dx, in L");
    b.hush(k);
    let x12 = b.named(b.mul(k, l), X12);
    let two = b.number(2.);
    let half = b.number(0.5);
    let swing = b.mul3(two, c1c2, x12);
    let x = b.named(b.mul(half, l) + b.mul(swing, cosine(&b, phase)), X);
    b.named(-b.mul(b.mul3(swing, m, omega), sine(&b, phase)), P);
    // Each energy weighed by its chance.
    b.named(b.mul(p1, e1) + b.mul(p2, e2), E);
    b.root(x);
    b.finish()
}

/// The place operator's element between the box's two lowest waves, x₁₂ = ⟨ψ₁, x·ψ₂⟩ over a
/// box of one (the orthogonal functions' own law), ψₙ = √2·sin(nπx) (the sine's): a share of L.
fn place_between() -> f64 {
    let wave = |n: f64| move |x: f64| square_root_of(2.) * sin(n * PI * x);
    let (one, two) = (wave(1.), wave(2.));
    inner_of(one, |x| x * two(x), 0., 1., 2000)
}

/// The spectral theorem's own code run on the place operator in the two levels,
/// [[L/2, x₁₂], [x₁₂, L/2]] (the same across its diagonal, from the run's L and x₁₂): the
/// farthest place a mix of the two can be expected at, and ⟨x⟩ of the mix it finds, q·(X q);
/// none when it finds nothing.
fn farthest_mix(l: f64, x12: f64) -> Option<(f64, f64)> {
    let m = [[l / 2., x12], [x12, l / 2.]];
    let ([top, _], [q, _]) = spectral_of(m)?;
    let held = q[0] * (m[0][0] * q[0] + m[0][1] * q[1]) + q[1] * (m[1][0] * q[0] + m[1][1] * q[1]);
    Some((top, held))
}

/// ψ apart, at place `u` (a share of the box) and time `t`, in units of 1/√L, as its real
/// and imaginary parts and their slopes along the box (per share of it).
fn psi(u: f64, t: f64, share: f64, l: f64) -> ([f64; 2], [f64; 2]) {
    let mut v = [0.; 2];
    let mut d = [0.; 2];
    for [c, wave, slope, a] in levels(u, t, share, l) {
        v[0] += c * wave * a.cos();
        v[1] += c * wave * a.sin();
        d[0] += c * slope * a.cos();
        d[1] += c * slope * a.sin();
    }
    (v, d)
}

/// The two levels at place `u` and time `t`, each as its amplitude's share c, its wave and its
/// slope along the box (per share of it) and its phase.
fn levels(u: f64, t: f64, share: f64, l: f64) -> [[f64; 4]; 2] {
    let hbar = PLANCK.value() / TAU;
    let e1 = PLANCK.value().powi(2) / (8. * ELECTRON_MASS.value() * l * l);
    let (c1, c2) = ((1. - share).max(0.).sqrt(), share.max(0.).sqrt());
    [(1., c1), (2., c2)].map(|(n, c)| {
        [
            c,
            2f64.sqrt() * (n * PI * u).sin(),
            2f64.sqrt() * n * PI * (n * PI * u).cos(),
            -n * n * e1 * t / hbar,
        ]
    })
}

/// (u − ½)·|ψ|² at `u`, level by level: Σ cₙcₘ·(u − ½)·ψₙ·ψₘ·cos(φₘ − φₙ) over n ≠ m, a level
/// with itself adding exactly none (its |ψₙ|² is even about the middle, so it is centred).
fn off_middle(u: f64, t: f64, share: f64, l: f64) -> f64 {
    let ls = levels(u, t, share, l);
    ls.iter()
        .enumerate()
        .flat_map(|(i, n)| {
            ls.iter()
                .enumerate()
                .filter(move |(j, _)| *j != i)
                .map(move |(_, m)| n[0] * m[0] * (u - 0.5) * n[1] * m[1] * (m[3] - n[3]).cos())
        })
        .sum()
}

/// Im(ψ*·∂ψ/∂x) at `u`, the momentum's density over ħ/L, level by level:
/// Σ cₙcₘ·ψₙ·ψₘ′·sin(φₘ − φₙ), each level with itself adding exactly none (a single
/// level carries no momentum).
fn momentum_density(u: f64, t: f64, share: f64, l: f64) -> f64 {
    let ls = levels(u, t, share, l);
    ls.iter()
        .flat_map(|n| {
            ls.iter()
                .map(move |m| n[0] * m[0] * n[1] * m[2] * (m[3] - n[3]).sin())
        })
        .sum()
}

/// The expected place, momentum and energy apart: ∫ψ*·x·ψ (from the middle, the levels' cross
/// terms: each level alone is centred), ∫ψ*·(−iħ∂/∂x)ψ and (ħ²/2m)∫|∂ψ/∂x|² over the box, by the
/// midpoint rule.
pub fn expected(t: f64, share: f64, l: f64) -> (Q<Metre>, Q<KilogramMetrePerSecond>, Q<Joule>) {
    let n = 2000;
    let du = 1. / n as f64;
    let (mut x, mut p, mut e) = (0., 0., 0.);
    for i in 0..n {
        let u = (i as f64 + 0.5) * du;
        let (_, d) = psi(u, t, share, l);
        x += off_middle(u, t, share, l) * du;
        p += momentum_density(u, t, share, l) * du;
        e += (d[0] * d[0] + d[1] * d[1]) * du;
    }
    let l = metres(l);
    let per = hbar() / l;
    (
        l * (0.5 + x),
        (per * p).to(),
        (per * per / (ELECTRON_MASS * 2.) * e).to(),
    )
}

fn pace(run: &Run) -> f64 {
    // Two sloshes in about three seconds.
    2. * TAU / run.q(OMEGA).value().max(1.) / 3.
}

fn after(run: &mut Run) {
    if run.t() * run.q(OMEGA).value().max(1.) > 20. * PI {
        run.again();
    }
}

static LAW: Law = Law::new("operators");

/// Observables as operators, their own law, as a law called: an observable's expected value,
/// each of its values weighed by the chance of finding it, Σ pᵢ·vᵢ.
pub fn expected_value(chances: &[f64], values: &[f64]) -> f64 {
    LAW.gives(chances.iter().zip(values).map(|(p, v)| p * v).sum())
}

/// The expected place as the mean of many looks: the box cut where the chance |ψ|² has added
/// up to each of `n` equal shares (each look as likely), their places' mean by expectation's
/// own law, in metres.
fn place_by_looks(t: f64, share: f64, l: f64, n: usize) -> f64 {
    let steps = 4000;
    let du = 1. / steps as f64;
    let mut looks = Vec::with_capacity(n);
    let mut added = 0.;
    for i in 0..steps {
        let u = (i as f64 + 0.5) * du;
        let (v, _) = psi(u, t, share, l);
        added += (v[0] * v[0] + v[1] * v[1]) * du;
        while looks.len() < n && added >= (looks.len() as f64 + 0.5) / n as f64 {
            looks.push(u * l);
        }
    }
    mean(&looks)
}

fn rows(run: &Run) -> Vec<Observable> {
    let (x, p, e) = expected(run.t(), run.q(P2).value(), run.q(L).value());
    let unit = hbar() / run.q(L).max(Q::new(1e-30));
    // The levels' phases turn at E/ħ, Schrödinger's: they come back in step every 2π over
    // the difference.
    let beat = phase_rate(run.q(E2)) - phase_rate(run.q(E1));
    let period = (Q::<Radian>::new(std::f64::consts::TAU) / beat).to::<Femtosecond>();
    let lv = run.q(L).value();
    let theorem = match farthest_mix(lv, run.q(X12).value()) {
        Some((found, held)) => vec![
            Row::new(
                "farthest ⟨x⟩ of a mix, the spectral theorem's",
                (Q::<Metre>::new(1.) * found).to::<Nanometre>(),
            )
            .row(),
            Row::new(
                "⟨x⟩ of the mix it finds",
                (Q::<Metre>::new(1.) * held).to::<Nanometre>(),
            )
            .against((Q::<Metre>::new(1.) * (lv / 2. + 16. * lv / (9. * PI * PI))).to())
            .checks("spectral")
            .row(),
        ],
        None => vec![Row::new("the spectral theorem finds no mix", Q::<Nanometre>::new(0.)).row()],
    };
    let mut out = theorem;
    out.extend([
        Row::new("the slosh's period, by the levels' phases", period)
            .against((Q::<Radian>::new(std::f64::consts::TAU) / run.q(OMEGA)).to())
            .row(),
        Row::new("expected place ⟨x⟩", run.q(X).to::<Nanometre>())
            .against(x.to())
            .row(),
        // How far the slosh has carried it from the box's middle.
        Row::new(
            "⟨x⟩ from the box's middle",
            (run.q(X) - run.q(L) * 0.5).to::<Nanometre>(),
        )
        .against((x - run.q(L) * 0.5).to())
        .row(),
        // The same as the mean of many looks, each where the chance puts it.
        Row::new(
            "the mean of 400 looks at its place",
            Q::<Metre>::new(1.).to::<Nanometre>()
                * place_by_looks(run.t(), run.q(P2).value(), run.q(L).value(), 400),
        )
        .against(x.to())
        .row(),
        // In ħ/L, a size its law can be judged at.
        Row::new(
            "expected momentum ⟨p⟩, in ħ/L",
            (run.q(P) / unit).to::<Pure>(),
        )
        .against((p / unit).to::<Pure>())
        .row(),
        Row::new("expected energy ⟨E⟩", run.q(E).to::<ElectronVolt>())
            .against(e.to())
            .row(),
    ]);
    out
}

const BOX: ([f32; 2], [f32; 2]) = ([0.2, 0.25], [1.0, 0.75]);
const LADDER: [f32; 2] = [1.18, 1.34];

fn ladder_y(run: &Run, e: Q<Joule>) -> f32 {
    let top = run.q(E2).value().max(1e-30) * 1.15;
    BOX.1[1] - (BOX.1[1] - BOX.0[1]) * (e.value() / top) as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, b) = BOX;
    let span = b[0] - a[0];
    let at = |x: f64| a[0] + span * (x / run.q(L).value().max(1e-30)) as f32;
    let floor = b[1] + 0.04;
    algebra::places(
        run,
        &[
            X.at([at(run.q(X).value()), floor]),
            P.at([at(run.q(X).value()) + 0.06, floor]),
            X12.at([a[0] + 0.1, a[1] - 0.06]),
            C1C2.at([a[0] + 0.25, a[1] - 0.06]),
            PHASE.at([a[0] + 0.4, a[1] - 0.06]),
            OMEGA.at([a[0] + 0.55, a[1] - 0.06]),
            L.at([(a[0] + b[0]) / 2., b[1] + 0.12]),
            L_NM.at([(a[0] + b[0]) / 2. - 0.12, b[1] + 0.12]),
            E1.at([LADDER[0], ladder_y(run, run.q(E1))]),
            E2.at([LADDER[0], ladder_y(run, run.q(E2))]),
            E.at([LADDER[1], ladder_y(run, run.q(E))]),
            P1.at([LADDER[1], ladder_y(run, run.q(E1)) + 0.04]),
            P2.at([LADDER[1], ladder_y(run, run.q(E2)) - 0.04]),
            HBAR.at([1.36, 0.12]),
            M.at([1.42, 0.12]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The box's walls; the chance of finding the electron at each place, |ψ|² now; on the
    // floor the expected place, and from it a bar as long as the expected momentum (its side
    // the momentum's sign); at the right the two levels and the expected energy between them.
    let (a, b) = BOX;
    super::kernel::draw_box(stage, BOX);
    let (t, share, l) = (run.t(), run.q(P2).value(), run.q(L).value());
    let pts: Vec<[f32; 2]> = (0..=160)
        .map(|i| {
            let u = f64::from(i) / 160.;
            let (v, _) = psi(u, t, share, l);
            [
                a[0] + (b[0] - a[0]) * u as f32,
                b[1] - 0.09 * (v[0] * v[0] + v[1] * v[1]) as f32,
            ]
        })
        .collect();
    kit::glow_path(stage, &pts, 0.002, ink::COOL, 0.9);
    let x = a[0] + (b[0] - a[0]) * (run.q(X).value() / l.max(1e-30)) as f32;
    kit::ball(stage, [x, b[1]], 0.012, ink::GOLD, 1.2);
    // The momentum's bar: the most it can be, 16ħ/(6L) with c₁c₂ = ½, fills a fifth of the box.
    let most = 16. * PLANCK.value() / TAU / (6. * l.max(1e-30));
    let bar = 0.2 * (b[0] - a[0]) * (run.q(P).value() / most) as f32;
    stage.line(
        [x, b[1] + 0.02],
        [x + bar, b[1] + 0.02],
        kit::pen::LINE,
        ink::GREEN,
        0.9,
        0.2,
    );
    // The levels.
    for e in [run.q(E1), run.q(E2)] {
        let y = ladder_y(run, e);
        stage.line(
            [LADDER[0], y],
            [LADDER[1], y],
            kit::pen::LINE,
            ink::COOL,
            0.8,
            0.,
        );
    }
    let y = ladder_y(run, run.q(E));
    stage.line(
        [LADDER[0], y],
        [LADDER[1], y],
        kit::pen::LINE,
        ink::GOLD,
        0.9,
        0.3,
    );
    stage.tag(
        [LADDER[1] + 0.02, y],
        format!(
            "⟨E⟩ {} eV",
            crate::short(run.q(E).to::<ElectronVolt>().value())
        ),
        ink::GOLD,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let omega = run.q(OMEGA).value().max(1.);
    let (share, l) = (run.q(P2).value(), run.q(L).value());
    let pts = run.history_of(X);
    let end = seconds(20. * PI / omega).to::<Femtosecond>().value();
    Graph::<Femtosecond, Nanometre>::new(
        Axis::new("time", 0., end),
        Axis::new(
            "expected place ⟨x⟩",
            0.,
            metres(l).to::<Nanometre>().value(),
        ),
    )
    .law(|t| expected(t.to::<Second>().value(), share, l).0.to())
    .measured(
        "from the cards",
        Trace::Line,
        pts.iter().map(|p| (seconds(p[0]).to(), metres(p[1]).to())),
        ink::COOL,
    )
    .done()
}

pub static OPERATORS_SPEC: Spec = Spec {
    h: crate::step!(1e-18),
    pace,
    after: Some(after),
    ..Spec::new(operators_form, rows, draw, plot, places)
};

pub const OPERATORS: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("expectation-value"),
    params: OPERATORS_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("operators", "4E", |_| {
        Box::new(Algebra::new(&OPERATORS_SPEC, OPERATORS_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_cards_give_the_integrals_of_psi_and_ehrenfests_momentum() {
        for (share, w) in [(0.5, 1.), (0.2, 0.6), (0.9, 2.)] {
            let mut m = Algebra::new(&OPERATORS_SPEC, OPERATORS_PARAMS);
            m.set(&[share, w]);
            for _ in 0..40 {
                m.step(crate::dt!(1. / 60.));
                let (x, p, e) = expected(m.run.t(), share, w * 1e-9);
                let got = (m.run.q(X), m.run.q(P), m.run.q(E));
                assert!(
                    (got.0.value() - x.value()).abs() < 1e-5 * w * 1e-9,
                    "{share} {w}"
                );
                let p_most = 1.1e-34 / (w * 1e-9);
                assert!(
                    (got.1.value() - p.value()).abs() < 1e-4 * p_most,
                    "{share} {w}"
                );
                assert!((got.2.value() / e.value() - 1.).abs() < 1e-5, "{share} {w}");
            }
        }
        // Closed forms apart: E₁ = h²/(8mL²) at 1 nm is 0.376 eV; the even mix's ⟨E⟩ is
        // 2.5·E₁, and at t = 0 ⟨x⟩ = L/2 − 16L/(9π²).
        let (x, _, e) = expected(0., 0.5, 1e-9);
        let e1 = 6.626_070_15e-34_f64.powi(2) / (8. * 9.109_383_701_5e-31 * 1e-18);
        assert!((e.value() / (2.5 * e1) - 1.).abs() < 1e-5);
        assert!((x.value() / (1e-9 * (0.5 - 16. / (9. * PI * PI))) - 1.).abs() < 1e-5);
    }

    #[test]
    fn without_each_part_a_row_breaks() {
        for part in 0..3 {
            let mut m = Algebra::new(&OPERATORS_SPEC, OPERATORS_PARAMS);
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
