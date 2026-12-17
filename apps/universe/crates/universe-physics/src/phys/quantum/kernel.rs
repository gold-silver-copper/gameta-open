//! The numbers quantum's lenses keep as plain numbers in a fixed unit (the wave's search keeps
//! its energies in eV, as chemistry reads them) given their units once, here, and the
//! reduced Planck constant.

use crate::algebra::{Build, Letter, N, Run};
use crate::math::number::square_root;
use crate::phys::constants::{ELECTRON_MASS, PLANCK};
use crate::phys::quantum::chance;
use crate::units::*;
use crate::{Slider, Stage, ink, kit};

/// The reduced Planck constant, ħ = h/2π.
pub fn hbar() -> Q<JouleSecond> {
    PLANCK / std::f64::consts::TAU
}

/// An energy the search keeps in electronvolts.
pub fn electronvolts(e: f64) -> Q<ElectronVolt> {
    Q::new(e)
}

/// The run's time, the times and places a form logged, and the rows that have a number: as
/// relativity's forms keep them.
pub use crate::phys::relativity::kernel::{elapsed, metres, seconds, with_numbers};

/// The two parts of a wave a form keeps along its places.
pub const RE: Letter<Pure> = Letter::new("Re ψ");
pub const IM: Letter<Pure> = Letter::new("Im ψ");

/// The chance at each place now, |ψ|², of a form that keeps its wave as [`RE`] and [`IM`].
pub fn chances(run: &Run) -> Vec<f64> {
    let (Some(re), Some(im)) = (run.form.named(RE.name), run.form.named(IM.name)) else {
        return Vec::new();
    };
    let (r, i) = (run.along(re), run.along(im));
    r.iter().zip(&i).map(|(a, b)| chance(*a, *b)).collect()
}

/// A box's walls on the stage, from the corner `a` to the corner `b`, and its floor.
pub fn draw_box(stage: &mut Stage, (a, b): ([f32; 2], [f32; 2])) {
    kit::support(stage, [a[0], a[1]], [a[0], b[1]], -1.);
    kit::support(stage, [b[0], a[1]], [b[0], b[1]], 1.);
    stage.line(
        [a[0], b[1]],
        [b[0], b[1]],
        kit::pen::HAIR,
        ink::DIM,
        0.8,
        0.,
    );
}

/// The letters of an electron's wave number from its energy: ħ, m, E in eV and in joules, k.
pub const HBAR: Letter<JouleSecond> = Letter::new("ħ");
pub const M: Letter<Kilogram> = Letter::new("m");
pub const E_EV: Letter<ElectronVolt> = Letter::new("E");
pub const E_J: Letter<Joule> = Letter::new("E (J)");
pub const K: Letter<PerMetre> = Letter::new("k");

/// An electron's wave number k = √(2mE)/ħ in a form, from the energy its slider `energy` sets
/// (in joules; the energy, the root and the conversion hushed): ħ and k.
pub fn wavenumber_of<'b>(
    b: &'b Build<Second>,
    energy: Slider<ElectronVolt>,
) -> (
    N<'b, <JouleSecond as Unit>::D>,
    N<'b, <PerMetre as Unit>::D>,
) {
    let hbar = b.constant_as(hbar().value(), HBAR);
    let m = b.constant_as(ELECTRON_MASS.value(), M);
    let ev = b.slider(energy, E_EV);
    let to_j = b.convert(ELECTRON_VOLT_J);
    b.hush(to_j);
    let e = b.named(b.mul(ev, to_j), E_J);
    b.hush(e);
    let root = square_root(b, b.mul3(b.number(2.), m, e));
    b.hush(root);
    (hbar, b.named(root / hbar, K))
}

/// The size that makes the chances of a packet e^(−u²/2)·…, u = (x − `start`)/`spread`, at
/// `sites` places `dx` apart add to one.
pub fn packet_norm(sites: usize, dx: f64, start: f64, spread: f64) -> f64 {
    let s: f64 = (1..=sites)
        .map(|j| {
            let u = (j as f64 * dx - start) / spread;
            (-u * u).exp()
        })
        .sum();
    1. / s.sqrt()
}
