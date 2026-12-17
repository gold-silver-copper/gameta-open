//! An electron's wave packet, a Gaussian of width Δx₀. Its momentum is spread too, by the
//! width of the packet's Fourier transform, Δp = ħ/(2Δx₀), the least the uncertainty
//! principle allows; and as it runs the momentum's spread carries the packet wider,
//! Δx = √(Δx₀² + (Δp·t/m)²), so Δx·Δp only grows from ħ/2.

use super::kernel::{elapsed, hbar, metres, seconds};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::fourier_pde::transform_of;
use crate::math::number::{square_root, squared};
use crate::math::probability::{covariance, density};
use crate::phys::constants::ELECTRON_MASS;
use crate::phys::quantum::wave_momentum;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The packet's width at the start.
const WIDTH: Slider<Nanometre> =
    Slider::new(0, Range::new("packet's width at the start", 0.05, 0.5, 0.2));

pub const UNCERTAINTY_PARAMS: &[Param] = &[WIDTH.param];

/// How long a run lasts, s.
const RUN: f64 = 4e-15;

const M: Letter<Kilogram> = Letter::new("m");
const DX0_NM: Letter<Nanometre> = Letter::new("Δx₀");
const DX0: Letter<Metre> = Letter::new("Δx₀ (m)");
const DP: Letter<KilogramMetrePerSecond> = Letter::new("Δp");
const DX: Letter<Metre> = Letter::new("Δx");
const PRODUCT: Letter<JouleSecond> = Letter::new("Δx·Δp");

/// Δp = h/(4πΔx₀) = ħ/(2Δx₀), de Broglie's; Δx = √(Δx₀² + (Δp·t/m)²); their product.
pub fn uncertainty_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.constant_as(ELECTRON_MASS.value(), M);
    let nm = b.slider(WIDTH, DX0_NM);
    let to_m = b.convert(1e-9);
    b.hush(to_m);
    let dx0 = b.named(b.mul(nm, to_m), DX0);
    // The packet's waves spread over Δk = 1/2Δx₀ (its Fourier transform's width), each of
    // wavelength 2π/k: de Broglie's momentum of the wavelength 2π/Δk is the momentum's spread.
    let four_pi = b.number(2. * std::f64::consts::TAU);
    let dp = b.named(wave_momentum(&b, b.mul(four_pi, dx0)), DP);
    let t = b.t();
    let drift = b.mul(dp, t) / m;
    // Spreads add as squares: the square is one part, however often it is taken.
    let (start, spread) = (squared(&b, dx0), squared(&b, drift));
    b.join(spread, start);
    let dx = b.named(square_root(&b, start + spread), DX);
    b.named(b.mul(dx, dp), PRODUCT);
    b.root(dx);
    b.finish()
}

/// The spreading law apart: Δx₀√(1 + (ħt/(2mΔx₀²))²).
fn width_law(dx0: Q<Nanometre>, t: Q<Second>) -> Q<Nanometre> {
    let k: Q<Pure> = (hbar() * t / (ELECTRON_MASS * (dx0 * dx0) * 2.)).to();
    dx0 * (1. + k.value() * k.value()).sqrt()
}

/// The packet's place-wave, the root of the Gaussian chance of place of spread `s` (nm),
/// Fourier-transformed at k = 1/2s, its size over √s.
fn transformed(s: f64) -> Q<Pure> {
    let wave = |x: f64| density(x, 0., s).sqrt();
    let [re, im] = transform_of(wave, -8. * s, 8. * s, 0.5 / s, 800);
    Q::<Pure>::new(1.) * (re.hypot(im) / s.sqrt())
}

fn rows(run: &Run) -> Vec<Observable> {
    let t = elapsed(run);
    let hbar = hbar();
    let dx0 = run.q(DX0_NM);
    // The momentum's spread apart: the least the principle allows, ħ/(2Δx₀), read in keV/c,
    // a unit of its size (3×10⁻²⁵ kg·m/s is half a keV/c).
    let dp_law: Q<KiloelectronVoltPerC> =
        (hbar / dx0.to::<Metre>()).to::<KiloelectronVoltPerC>() / 2.;
    // The packet's place now, x₀ + v·t, over the start's places and speeds a spread either
    // way (place and speed not tied): its spread the root of its covariance with itself.
    let dv = (run.q(DP) / ELECTRON_MASS).to::<MetrePerSecond>().value();
    let x0 = dx0.to::<Metre>().value();
    let places: Vec<f64> = [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)]
        .iter()
        .map(|(a, b)| a * x0 + b * dv * t.value())
        .collect();
    let by_covariance = Q::<Metre>::new(1.) * covariance(&places, &places).max(0.).sqrt();
    vec![
        Row::new(
            "packet's width, its spreads' covariance",
            by_covariance.to::<Nanometre>(),
        )
        .against(width_law(dx0, t))
        .row(),
        Row::new("packet's width now", run.q(DX).to::<Nanometre>())
            .against(width_law(dx0, t))
            .row(),
        Row::new("momentum's spread", run.q(DP).to())
            .against(dp_law)
            .row(),
        // Apart: (2π)^(−1/4)·2√π·e^(−1/4), the Gaussian's transform a spread out.
        Row::new(
            "the packet's transform at 1/2Δx₀, in √Δx₀",
            transformed(run.q(DX0_NM).value()),
        )
        .against(
            Q::<Pure>::new(1.)
                * (std::f64::consts::TAU.powf(-0.25)
                    * 2.
                    * std::f64::consts::PI.sqrt()
                    * (-0.25f64).exp()),
        )
        .row(),
        // The product's law apart: the least, ħ/2, times the packet's growth.
        Row::new(
            "Δx·Δp, in ħ/2",
            (run.q(PRODUCT) / (hbar * 0.5)).to::<Pure>(),
        )
        .against((width_law(dx0, t) / dx0).to())
        .row(),
    ]
}

fn after(run: &mut Run) {
    if run.t() > RUN {
        run.again();
    }
}

/// The stage's x of a place on the line, nm from the middle.
fn at(x: f64) -> f32 {
    0.55 + 0.25 * x as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let dx = run.q(DX).to::<Nanometre>().value();
    algebra::places(
        run,
        &[
            DX.at([at(dx), 0.62]),
            DX0.at([at(-run.q(DX0_NM).value()), 0.66]),
            DX0_NM.at([at(-run.q(DX0_NM).value()) - 0.08, 0.66]),
            DP.at([1.3, 0.62]),
            PRODUCT.at([1.3, 0.3]),
            M.at([1.38, 0.22]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The chance of finding the electron along the line, a Gaussian as wide as the form's
    // Δx now (its area kept), and the start's as a faint line; at the right, the chance of
    // its momentum, a Gaussian as wide as Δp, to the scale of the widest the slider allows.
    let dx = run.q(DX).to::<Nanometre>().value();
    let dx0 = run.q(DX0_NM).value();
    let base = 0.6f32;
    let curve = |w: f64| -> Vec<[f32; 2]> {
        (0..=160)
            .map(|i| {
                let x = -2. + 4. * f64::from(i) / 160.;
                let y = (-x * x / (2. * w * w)).exp() / w.max(1e-9) * 0.03;
                [at(x), base - y.min(0.5) as f32]
            })
            .collect()
    };
    stage.path(&curve(dx0), kit::pen::HAIR, ink::DIM, 0.8, 0.);
    stage.path(&curve(dx), kit::pen::LINE, ink::COOL, 0.95, 0.4);
    stage.line(
        [at(-2.), base],
        [at(2.), base],
        kit::pen::HAIR,
        ink::MUTED,
        0.8,
        0.,
    );
    for nm in [-2i32, -1, 0, 1, 2] {
        stage.tag(
            [at(f64::from(nm)), base + 0.04],
            format!("{nm} nm"),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    let most = hbar().value() / (2. * WIDTH.min().to::<Metre>().value());
    let w = run.q(DP).value() / most;
    let pts: Vec<[f32; 2]> = (0..=80)
        .map(|i| {
            let p = -1. + 2. * f64::from(i) / 80.;
            let y = (-p * p / (2. * w * w).max(1e-12)).exp();
            [1.3 + 0.12 * p as f32, base - 0.2 * y as f32]
        })
        .collect();
    stage.path(&pts, kit::pen::LINE, ink::GOLD, 0.95, 0.3);
    stage.tag([1.3, base + 0.04], "momentum", ink::GOLD, Anchor::Middle);
    kit::note(
        stage,
        format!("{} fs after the start", crate::short(run.t() * 1e15)),
    );
}

fn plot(run: &Run) -> Plot {
    let dx0 = run.q(DX0_NM);
    let pts = run.history_of(DX);
    Graph::<Second, Nanometre>::new(
        Axis::new("time", 0., RUN),
        Axis::new("packet's width", 0., 2.5),
    )
    .law(|t| width_law(dx0, t))
    .measured(
        "measured",
        Trace::Line,
        pts.iter().map(|p| (seconds(p[0]), metres(p[1]).to())),
        ink::COOL,
    )
    .done()
}

pub static UNCERTAINTY_SPEC: Spec = Spec {
    h: crate::step!(1e-17),
    pace: |_| RUN / 4.,
    after: Some(after),
    ..Spec::new(uncertainty_form, rows, draw, plot, places)
};

pub const UNCERTAINTY: crate::Lens = crate::Lens {
    scale: Some(-10),
    formula: Some("uncertainty"),
    params: UNCERTAINTY_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("uncertainty", "4E", |_| {
        Box::new(Algebra::new(&UNCERTAINTY_SPEC, UNCERTAINTY_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_packet_starts_at_the_least_product_and_spreads_as_the_law_says() {
        let hbar = 1.054_571_817e-34;
        for w in [0.05, 0.2, 0.5] {
            let mut m = Algebra::new(&UNCERTAINTY_SPEC, UNCERTAINTY_PARAMS);
            m.set(&[w]);
            m.step(crate::dt!(1e-6));
            let start = m.run.q(PRODUCT).value() / (hbar / 2.);
            assert!((start - 1.).abs() < 1e-3, "{w}: {start}");
            for _ in 0..120 {
                m.step(crate::dt!(1. / 60.));
            }
            // Closed form apart: Δx = Δx₀√(1 + (ħt/(2mΔx₀²))²).
            let (t, x0) = (m.run.t(), w * 1e-9);
            let k = hbar * t / (2. * 9.109_383_701_5e-31 * x0 * x0);
            let law = x0 * (1. + k * k).sqrt();
            assert!((m.run.q(DX).value() / law - 1.).abs() < 1e-9, "{w}");
            assert!(m.run.q(PRODUCT).value() >= hbar / 2. * (1. - 1e-9));
        }
    }

    #[test]
    fn without_the_transform_the_squares_or_the_root_a_row_breaks() {
        for part in 0..3 {
            let mut m = Algebra::new(&UNCERTAINTY_SPEC, UNCERTAINTY_PARAMS);
            m.switch(part, false);
            for _ in 0..120 {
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
