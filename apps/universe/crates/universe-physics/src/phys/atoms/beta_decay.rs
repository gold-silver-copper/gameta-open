//! Beta decay by Fermi's rule. A neutron in the nucleus becomes a proton (β⁻: an electron and an
//! antineutrino out) or a proton a neutron (β⁺: a positron and a neutrino); the two leptons share
//! the energy released, Q, and the electron's total energy W (in mₑc²) spreads as
//! F(Z, W)·p·W·(W₀ − W)²: the room the two leptons have, times the Fermi function F, the
//! daughter's charge pulling the electron in (or pushing the positron out) near the nucleus.
//! Summed over the spread, the Fermi integral f; the half-life is the comparative half-life ft
//! over f. For a 0⁺ → 0⁺ decay between two members of an isospin triplet the nucleus's part is
//! known, |M_F|² = 2, and ft = 2π³ ln 2 ħ / ((mₑc²)⁵ |M_F|² G_V²) is computed from the weak
//! coupling; for any other decay ft is a measured property of the nucleus (its log ft), and the
//! half-life is that number read through f. Every step is a lower concept's own law, called:
//! Q and mₑc² by mass–energy, the electron's momentum by the root, the daughter's pull by
//! Coulomb's law, the Fermi function's exponential, f by the integral's strips, ln 2 by the
//! logarithm, the powers by the power's law.

use super::binding_energy::{draw_named, name, nuclear_radius};
use super::decay_kinds::{Kind, daughter};
use super::kernel::uniform;
use crate::algebra::ensemble;
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::algebra::ways;
use crate::math::calculus::area_of;
use crate::math::functions::{exp, ln};
use crate::math::number::{power_of, real_power, square_root_of};
use crate::math::trigonometry::angle;
use crate::nuclides::{BETA, Beta, Emits, Nuclide, beta_of, branches_of, nuclide};
use crate::phys::constants::{ELECTRON_MASS, ELEMENTARY, FERMI_COUPLING, LIGHT, PLANCK, V_UD};
use crate::phys::electricity::push;
use crate::phys::relativity::energy_of_mass;
use crate::units::*;
use crate::{
    Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Switch, Trace, ink,
};
use std::f64::consts::{PI, TAU};

static LAW: Law = Law::new("beta-decay");

/// |M_F|² of a 0⁺ → 0⁺ decay within an isospin triplet: T(T + 1) − T_z T_z′ = 2.
const FERMI_MATRIX: f64 = 2.;

/// The superallowed 0⁺ → 0⁺ transitions of the table, whose ft the model computes: oxygen-14,
/// carbon-10 and aluminium-26's isomer.
const SUPERALLOWED: &[(u32, u32)] = &[(8, 14), (6, 10), (13, 26)];

/// A beta emitter of the table: the nuclide (Z, A) and its pinned branches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Emitter {
    pub z: u32,
    pub a: u32,
}

/// Every emitter the model takes: each nuclide of the table once, but those with a forbidden
/// branch that is not unique (its spread depends on the nucleus) and those whose masses the
/// table lacks.
pub fn emitters() -> Vec<Emitter> {
    let mut out: Vec<Emitter> = Vec::new();
    for b in BETA {
        let e = Emitter { z: b.z, a: b.a };
        if !out.contains(&e) && e.branches().all(shaped) && e.q().is_some() {
            out.push(e);
        }
    }
    out
}

const ONE: Q<Pure> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
const METRE: Q<Metre> = Q::new(1.);
const MEV: Q<MegaelectronVolt> = Q::new(1.);
/// The integral's strips across the spread.
const STRIPS: usize = 400;
/// How many decays are sampled.
pub const SAMPLED: usize = 400;
/// The factor the model earns against the superallowed half-lives measured: what it leaves
/// out (the radiative corrections, the nucleus's size in F) is a few per cent.
pub const EARNED: f64 = 1.15;

/// The electron's rest energy, by mass–energy's own law.
pub fn electron_rest() -> Q<MegaelectronVolt> {
    energy_of_mass(ELECTRON_MASS).to()
}

/// The electron's momentum, in mₑc, at total energy `w` (in mₑc²): √(W² − 1).
fn momentum(w: f64) -> f64 {
    square_root_of((w * w - 1.).max(0.))
}

/// ln of a complex number: (ln |z|, its angle), the modulus's logarithm by the logarithm's law
/// and the angle by inverse trigonometry's.
fn complex_ln(re: f64, im: f64) -> (f64, f64) {
    (0.5 * ln(re * re + im * im), angle(im, re))
}

/// Lanczos's coefficients for g = 7.
const LANCZOS: [f64; 9] = [
    0.999_999_999_999_809_9,
    676.520_368_121_885_1,
    -1_259.139_216_722_402_8,
    771.323_428_777_653_1,
    -176.615_029_162_140_6,
    12.507_343_278_686_905,
    -0.138_571_095_265_720_12,
    9.984_369_578_019_572e-6,
    1.505_632_735_149_311_6e-7,
];

/// ln Γ(z) of a complex z (Re z ≥ ½), by Lanczos's series: (Re, Im).
fn ln_gamma(re: f64, im: f64) -> (f64, f64) {
    let (zr, zi) = (re - 1., im);
    let (mut xr, mut xi) = (0., 0.);
    for (i, c) in LANCZOS.iter().enumerate() {
        if i == 0 {
            xr += c;
        } else {
            let dr = zr + i as f64;
            let d = dr * dr + zi * zi;
            (xr, xi) = (xr + c * dr / d, xi - c * zi / d);
        }
    }
    let (tr, ti) = (zr + 7.5, zi);
    let (lt, at) = complex_ln(tr, ti);
    let (lx, ax) = complex_ln(xr, xi);
    let (ar, ai) = (zr + 0.5, zi);
    (
        0.5 * ln(TAU) + ar * lt - ai * at - tr + lx,
        ar * at + ai * lt - ti + ax,
    )
}

/// The Fermi function: how much more (`charge` > 0, the daughter's protons pulling an electron)
/// or less (`charge` < 0, pushing a positron) often the lepton is found at the nucleus of `a`
/// nucleons than if it were free: F = 2(1 + S)/Γ(1 + 2S)² · (2pρ)^(2S − 2) · e^(πη) · |Γ(S + iη)|²,
/// S = √(1 − α²Z²), η = ±αZ W/p, ρ the nucleus's radius in ħ/(mₑc); αZ = Z e²/(4πε₀ ħc),
/// Coulomb's law between the daughter and the electron giving e²/(4πε₀).
pub fn fermi_function(charge: f64, a: u32, w: f64) -> f64 {
    let p = momentum(w).max(1e-9);
    // The push between two elementary charges a metre apart: e²/(4πε₀) in N m².
    let strength = push(ELEMENTARY, ELEMENTARY, METRE).value();
    let hbar_c = PLANCK.value() / TAU * LIGHT.value();
    let alpha_z = charge * strength / hbar_c;
    let s = square_root_of((1. - alpha_z * alpha_z).max(0.));
    let eta = alpha_z * w / p;
    let rho =
        nuclear_radius(a).to::<Metre>().value() * electron_rest().to::<Joule>().value() / hbar_c;
    let (moving, _) = ln_gamma(s, eta);
    let (still, _) = ln_gamma(1. + 2. * s, 0.);
    exp(ln(2. * (1. + s)) - 2. * still + (2. * s - 2.) * ln(2. * p * rho) + PI * eta + 2. * moving)
}

/// How the electrons spread over their total energy `w` (in mₑc²) up to `w0`, the daughter of
/// charge `charge` and `a` nucleons: F·p·W·(W₀ − W)², F left out when its charge is not felt.
pub fn spectrum(charge: f64, a: u32, w0: f64, w: f64, pull: bool) -> f64 {
    if w <= 1. || w >= w0 {
        return 0.;
    }
    let f = if pull {
        fermi_function(charge, a, w)
    } else {
        1.
    };
    f * momentum(w) * w * (w0 - w) * (w0 - w)
}

/// The Fermi integral f = ∫₁^W₀ F p W (W₀ − W)² dW, by the integral's strips.
pub fn fermi_integral(charge: f64, a: u32, w0: f64, pull: bool) -> Q<Pure> {
    ONE * area_of(|w| spectrum(charge, a, w0, w, pull), 1., w0, STRIPS)
}

/// How many units of angular momentum a branch's leptons carry away: 0 allowed, n for a
/// unique n-th forbidden one (`1U`, `3U`, ...); none when its spread is not the model's.
fn forbidden(b: &Beta) -> Option<u32> {
    match b.unique {
        "" => Some(0),
        u => u.strip_suffix('U')?.parse().ok(),
    }
}

/// Whether the model has the spread of a branch's electrons: allowed, or unique forbidden.
fn shaped(b: &Beta) -> bool {
    forbidden(b).is_some()
}

/// The unique n-th forbidden weight, built from the first's p² + q² (each lepton carrying
/// the one unit): the n units shared every way between the electron (a) and the neutrino
/// (b = n − a), each way weighted (2n+1)!/((2a+1)!(2b+1)!) = C(2n+2, 2a+1)/(2n+2) by
/// choosing's law: Σ p^(2a) q^(2b). For n = 1 it is p² + q², for n = 3
/// p⁶ + 7p⁴q² + 7p²q⁴ + q⁶.
pub fn unique_weight(n: u32, p: f64, k: f64) -> f64 {
    let top = u64::from(2 * n + 2);
    (0..=n)
        .map(|a| {
            ways(top, u64::from(2 * a + 1)) / top as f64
                * power_of(p * p, a)
                * power_of(k * k, n - a)
        })
        .sum()
}

/// The weight eq. (16) of the pinned paper (arXiv:2409.18115, CC BY 4.0) gives a unique
/// first-forbidden decay at the electron's momentum `p` and the neutrino's `k` (both in mₑc),
/// over the angle between them: |q|² (5/2 − β·p̂_ν + (p̂_ν·q̂)(β·q̂)/2), q = p_e + p_ν the
/// nucleus's recoil, β = p_e/W. Averaged over cos θ by the integral's strips and over its 5/2
/// (the scale ENSDF's log f₁ᵘt is given on), it is p² + k².
pub fn unique_shape(p: f64, k: f64) -> f64 {
    let w = square_root_of(p * p + 1.);
    let at = |c: f64| {
        let q2 = p * p + k * k + 2. * p * k * c;
        let along_nu = p / w * c;
        let both = (k + p * c) * (p / w) * (p + k * c);
        2.5 * q2 - along_nu * q2 + both / 2.
    };
    area_of(at, -1., 1., 64) / 2. / 2.5
}

/// A branch's spread of the electrons: the allowed one, F p W (W₀ − W)², times the unique
/// forbidden weight: the pinned amplitude's for a `1U` branch, the weight built from it for a
/// higher one.
fn branch_spectrum(charge: f64, a: u32, n: u32, w0: f64, w: f64, pull: bool) -> f64 {
    let s = spectrum(charge, a, w0, w, pull);
    match n {
        _ if s <= 0. => s,
        0 => s,
        1 => s * unique_shape(momentum(w), w0 - w),
        n => s * unique_weight(n, momentum(w), w0 - w),
    }
}

/// A branch's Fermi integral: over its own spread (fₙᵘ for a unique n-th forbidden one); none
/// for a branch whose spread the model does not have (forbidden, not unique).
pub fn branch_integral(e: &Emitter, b: &Beta, pull: bool) -> Option<Q<Pure>> {
    let w0 = e.endpoint(b)?.value();
    let n = forbidden(b)?;
    let (charge, a) = (e.charge(), e.a);
    Some(
        ONE * area_of(
            |w| branch_spectrum(charge, a, n, w0, w, pull),
            1.,
            w0,
            STRIPS,
        ),
    )
}

/// The superallowed comparative half-life, ft = 2π³ ln 2 ħ / ((mₑc²)⁵ |M_F|² G_V²).
pub fn superallowed_ft() -> Q<Second> {
    let me = electron_rest().value();
    let hbar = PLANCK.value() / TAU / (1e6 * ELECTRON_VOLT_J);
    // G_V = G_F |V_ud|, from GeV⁻² to MeV⁻².
    let g = FERMI_COUPLING.value() * 1e-6 * V_UD.value();
    SECOND * (2. * PI * PI * PI * ln(2.) * hbar / (power_of(me, 5) * FERMI_MATRIX * g * g))
}

impl Emitter {
    pub fn branches(&self) -> impl Iterator<Item = &'static Beta> {
        branches_of(self.z, self.a)
    }
    pub fn kind(&self) -> Kind {
        match self.branches().next().map(|b| b.emits) {
            Some(Emits::Positron) => Kind::BetaPlus,
            _ => Kind::BetaMinus,
        }
    }
    /// Whether its ft is computed: a superallowed 0⁺ → 0⁺ decay.
    pub fn superallowed(&self) -> bool {
        SUPERALLOWED.contains(&(self.z, self.a))
    }
    pub fn parent(&self) -> Option<Nuclide> {
        nuclide(self.z, self.a)
    }
    pub fn daughter(&self) -> Option<Nuclide> {
        let (z, a) = daughter(self.kind(), self.z, self.a);
        nuclide(z, a)
    }
    /// The daughter's charge as the lepton feels it: pulling an electron, pushing a positron.
    pub fn charge(&self) -> f64 {
        let (z, _) = daughter(self.kind(), self.z, self.a);
        match self.kind() {
            Kind::BetaPlus => -f64::from(z),
            _ => f64::from(z),
        }
    }
    /// The energy the leptons share when the decay goes to the daughter's ground state: the
    /// atoms' masses lost, by mass–energy's law, with the parent's own level, less two
    /// electrons' rest for β⁺.
    pub fn q(&self) -> Option<Q<MegaelectronVolt>> {
        let lost: Q<Kilogram> = (self.parent()?.mass() - self.daughter()?.mass()).to();
        let isomer = self.branches().next()?.parent_level();
        let q = energy_of_mass(lost).to::<MegaelectronVolt>() + isomer;
        Some(match self.kind() {
            Kind::BetaPlus => q - electron_rest() * 2.,
            _ => q,
        })
    }
    /// How the main branch's electrons spread over their total energy `w` up to `w0`: not a
    /// number for a branch whose spread the model does not have.
    pub fn spread(&self, w0: f64, w: f64, pull: bool) -> f64 {
        match self.main().map(forbidden) {
            Some(Some(n)) => branch_spectrum(self.charge(), self.a, n, w0, w, pull),
            Some(None) => f64::NAN,
            None => spectrum(self.charge(), self.a, w0, w, pull),
        }
    }
    /// The main branch's spread summed up to `w0`, by the integral's strips.
    pub fn spread_area(&self, w0: f64, pull: bool) -> f64 {
        area_of(|w| self.spread(w0, w, pull), 1., w0, STRIPS)
    }
    /// The branch most decays take.
    pub fn main(&self) -> Option<&'static Beta> {
        beta_of(self.z, self.a)
    }
    /// The endpoint W₀ of a branch, in mₑc².
    pub fn endpoint(&self, b: &Beta) -> Option<Q<Pure>> {
        let t: Q<Pure> = ((self.q()? - b.level()) / electron_rest()).to();
        Some(ONE + t)
    }
    /// The share of the decays the pinned branches take.
    pub fn listed(&self) -> Q<Pure> {
        self.branches().fold(Q::new(0.), |s, b| s + b.branch())
    }
    /// A branch's comparative half-life: computed for a superallowed decay, else its
    /// measured log ft read by the power's law.
    pub fn comparative(&self, b: &Beta) -> Q<Second> {
        if self.superallowed() {
            superallowed_ft()
        } else {
            SECOND * real_power(10., b.log_ft.parse().unwrap_or(f64::NAN))
        }
    }
}

/// The half-life by Fermi's rule: each branch decays at f/ft (times ln 2), and the branches
/// not pinned take the rest of the decays, so t½ = (their share) / Σ f/ft. The daughter's
/// charge felt or not.
fn timed(e: &Emitter, pull: bool) -> Option<Q<Second>> {
    let mut per_second = 0.;
    for b in e.branches() {
        per_second += branch_integral(e, b, pull)?.value() / e.comparative(b).value();
    }
    LAW.gives((per_second > 0.).then(|| SECOND * (e.listed().value() / per_second)))
}

/// Beta decay's own law: the half-life of `e` by Fermi's rule.
pub fn half_life(e: &Emitter) -> Option<Q<Second>> {
    timed(e, true)
}

/// The emitter of the table nearest A, then Z (which parts the nuclides of one A).
fn emitter_near(z: f64, a: f64) -> Option<Emitter> {
    emitters().into_iter().min_by(|x, y| {
        let d = |e: &Emitter| ((f64::from(e.a) - a).abs(), (f64::from(e.z) - z).abs());
        d(x).partial_cmp(&d(y)).unwrap_or(std::cmp::Ordering::Equal)
    })
}

/// The same, apart: the masses as printed, 931.494 102 42 MeV to the u, mₑc² = 0.510 998 950 MeV,
/// ħc = 197.326 980 4 MeV fm, α = 1/137.035 999, R = 1.2 fm A^(1/3), the Fermi function with
/// ln Γ by Stirling's series (shifted ten steps up), f by Simpson's rule over 2000 slices, and
/// the kinetic energy's mean and spread over the same shape.
pub struct Apart {
    pub f: Q<Pure>,
    pub mean: Q<MegaelectronVolt>,
    pub spread: Q<MegaelectronVolt>,
}

/// Re ln Γ(x + iy), apart: Stirling's series at z + 10, less ln z(z + 1)…(z + 9).
fn stirling(x: f64, y: f64) -> f64 {
    let mut shift = 0.;
    for k in 0..10 {
        shift += 0.5 * ((x + f64::from(k)).powi(2) + y * y).ln();
    }
    let (r, i) = (x + 10., y);
    let (m2, angle) = (r * r + i * i, i.atan2(r));
    let (lr, li) = (0.5 * m2.ln(), angle);
    // (z − ½) ln z − z + ½ ln 2π + 1/(12z) − 1/(360z³) + 1/(1260z⁵), real parts.
    let main = (r - 0.5) * lr - i * li - r + 0.5 * (2. * PI).ln();
    let inv = |n: i32| m2.powf(-f64::from(n) / 2.) * (f64::from(n) * angle).cos();
    main + inv(1) / 12. - inv(3) / 360. + inv(5) / 1260. - shift
}

/// The main branch, apart.
pub fn apart(e: &Emitter) -> Option<Apart> {
    apart_branch(e, e.main()?)
}

/// The half-life by Fermi's rule, apart: every branch's f apart over its ft (the superallowed
/// 2π³ ln 2 ħ/((mₑc²)⁵ · 2 · (G_F V_ud)²), ħ = 6.582 119 569e-22 MeV s, G_F = 1.166 3787e-11
/// MeV⁻², V_ud = 0.974 35; else 10 to its log ft), their share of the decays over the sum.
pub fn half_life_apart(e: &Emitter) -> Option<Q<Second>> {
    let g = 1.166_378_7e-11 * 0.974_35;
    let superallowed = 2. * PI.powi(3) * std::f64::consts::LN_2 * 6.582_119_569e-22
        / (0.510_998_950_f64.powi(5) * 2. * g * g);
    let (mut rate, mut share) = (0., 0.);
    for b in e.branches() {
        let ft = if e.superallowed() {
            superallowed
        } else {
            10f64.powf(b.log_ft.parse().unwrap_or(f64::NAN))
        };
        rate += apart_branch(e, b)?.f.value() / ft;
        share += b.branch.parse::<f64>().unwrap_or(f64::NAN) / 100.;
    }
    Some(SECOND * (share / rate))
}

/// The Fermi function apart: α = 1/137.035 999, R = 1.2 fm A^(1/3), ħc = 197.326 980 4 MeV fm,
/// mₑc² = 0.510 998 950 MeV, ln Γ by Stirling's series.
fn fermi_apart(charge: f64, a: u32, w: f64) -> f64 {
    let me = 0.510_998_950;
    let az = charge / 137.035_999;
    let rho = 1.2 * f64::from(a).cbrt() * me / 197.326_980_4;
    let p = (w * w - 1.).max(0.).sqrt();
    let s = (1. - az * az).sqrt();
    let eta = az * w / p.max(1e-9);
    ((2. * (1. + s)).ln() - 2. * stirling(1. + 2. * s, 0.)
        + (2. * s - 2.) * (2. * p * rho).ln()
        + PI * eta
        + 2. * stirling(s, eta))
    .exp()
}

/// A slow lepton's momentum, mₑc: where the daughter's pull (or push) matters most.
const SLOW: f64 = 0.1;

fn apart_branch(e: &Emitter, b: &Beta) -> Option<Apart> {
    let (p, d) = (e.parent()?, e.daughter()?);
    let me = 0.510_998_950;
    let isomer = b.parent_level.parse::<f64>().unwrap_or(f64::NAN) / 1e3;
    let mut q = (p.mass().value() - d.mass().value()) * 931.494_102_42 + isomer;
    if e.kind() == Kind::BetaPlus {
        q -= 2. * me;
    }
    let level = b.level.parse::<f64>().unwrap_or(f64::NAN) / 1e3;
    let w0 = 1. + (q - level) / me;
    let (charge, a) = (e.charge(), e.a);
    let shape = |w: f64| {
        let p = (w * w - 1.).max(0.).sqrt();
        if p <= 0. || w >= w0 {
            return 0.;
        }
        let f = fermi_apart(charge, a, w);
        // A unique n-th forbidden branch: weighted by Σ (2n+1)!/((2a+1)!(2b+1)!) p^2a q^2b,
        // a + b = n, the neutrino's q = W₀ − W.
        let Some(n) = forbidden(b).and_then(|n| i32::try_from(n).ok()) else {
            return f64::NAN;
        };
        let fact = |m: i32| (1..=m).map(f64::from).product::<f64>();
        let unique: f64 = (0..=n)
            .map(|i| {
                fact(2 * n + 1) / (fact(2 * i + 1) * fact(2 * (n - i) + 1))
                    * p.powi(2 * i)
                    * (w0 - w).powi(2 * (n - i))
            })
            .sum();
        f * p * w * (w0 - w) * (w0 - w) * unique
    };
    const N: usize = 2000;
    let h = (w0 - 1.) / N as f64;
    let (mut s0, mut s1, mut s2) = (0., 0., 0.);
    for k in 0..=N {
        let c = match k {
            0 | N => 1.,
            k if k % 2 == 1 => 4.,
            _ => 2.,
        } * h
            / 3.;
        let w = 1. + h * k as f64;
        let t = (w - 1.) * me;
        let y = c * shape(w);
        (s0, s1, s2) = (s0 + y, s1 + y * t, s2 + y * t * t);
    }
    let mean = s1 / s0;
    Some(Apart {
        f: ONE * s0,
        mean: MEV * mean,
        spread: MEV * (s2 / s0 - mean * mean).max(0.).sqrt(),
    })
}

/// What the model finds for one emitter.
#[derive(Clone, Copy, Debug)]
pub struct Found {
    /// The main branch's endpoint, as kinetic energy, and its Fermi integral.
    pub top: Q<MegaelectronVolt>,
    pub f: Q<Pure>,
    pub ft: Q<Second>,
    pub half_life: Q<Second>,
}

fn found(e: &Emitter, pull: bool) -> Option<Found> {
    let b = e.main()?;
    let w0 = e.endpoint(b)?;
    Some(Found {
        top: electron_rest() * (w0 - ONE).value(),
        f: branch_integral(e, b, pull)?,
        ft: e.comparative(b),
        half_life: timed(e, pull)?,
    })
}

/// The sliders: the emitter of the table nearest A, then Z.
const PROTONS: Slider<count::Charges> =
    Slider::new(0, Range::new("the parent's protons", 1., 83., 8.).whole());
const NUCLEONS: Slider<count::Nucleons> = Slider::new(
    1,
    Range::new("the parent's nucleons", 3., 214., 14.).whole(),
);

pub const BETA_DECAY_PARAMS: &[Param] = &[PROTONS.param, NUCLEONS.param];

pub struct BetaDecay {
    emitter: Option<Emitter>,
    /// The daughter's charge is felt by the lepton (the Fermi function; off: a free lepton).
    pull: bool,
    found: Option<Found>,
    /// Each sampled lepton's kinetic energy, MeV.
    electrons: Vec<f64>,
    shown: usize,
    t: Q<Second>,
}

/// The fastest lepton crosses the stage in this many seconds, after a pause.
const FLIGHT: Q<Second> = Q::new(1.2);
const PAUSE: Q<Second> = Q::new(0.3);
const BINS: usize = 16;

impl BetaDecay {
    pub(crate) fn new() -> Self {
        let mut m = Self {
            emitter: emitter_near(PROTONS.param.start(), NUCLEONS.param.start()),
            pull: true,
            found: None,
            electrons: Vec::new(),
            shown: 0,
            t: Q::new(0.),
        };
        m.again();
        m
    }

    fn again(&mut self) {
        self.found = self.emitter.and_then(|e| found(&e, self.pull));
        self.electrons = match (self.emitter, self.found) {
            (Some(e), Some(f)) => {
                let w0 = 1. + f.top.value() / electron_rest().value();
                sampled(&e, w0, self.pull, 77, SAMPLED)
            }
            _ => Vec::new(),
        };
    }

    fn mean(&self) -> Q<MegaelectronVolt> {
        MEV * (self.electrons.iter().sum::<f64>() / self.electrons.len().max(1) as f64)
    }
}

/// Up to `n` leptons' kinetic energies, MeV, each drawn by rejection from `e`'s spread up to
/// its end `w0` (in mₑc²) with the draws from `offset` on, round the stream past its last;
/// fewer if 400 000 draws run out.
pub fn sampled(e: &Emitter, w0: f64, pull: bool, offset: u64, n: usize) -> Vec<f64> {
    let me = electron_rest().value();
    let at = |w: f64| e.spread(w0, w, pull);
    let most = (1..200)
        .map(|k| at(1. + (w0 - 1.) * f64::from(k) / 200.))
        .fold(0., f64::max)
        * 1.1;
    (0..400_000u64)
        .filter_map(|k| {
            let at_k = (2 * k).wrapping_add(offset);
            let w = 1. + (w0 - 1.) * uniform(at_k);
            (uniform(at_k.wrapping_add(1)) * most < at(w)).then_some((w - 1.) * me)
        })
        .take(n)
        .collect()
}

/// A half-life written in a unit of its size: seconds below a day, days below a year, years.
fn written(t: Q<Second>) -> String {
    match t.value() {
        s if s < 86_400. => format!("{s} s", s = crate::short(s)),
        s if s < 3.155_76e7 => format!("{} days", crate::short(t.to::<Day>().value())),
        _ => format!("{} years", crate::short(t.to::<Year>().value())),
    }
}

/// A half-life row in a unit of its size: seconds below a day, years above.
fn time_row(name: &'static str, t: Q<Second>) -> Observable {
    if t.value() < 86_400. {
        Row::new(name, t).row()
    } else {
        Row::new(name, t.to::<Year>()).row()
    }
}

impl Model for BetaDecay {
    fn set(&mut self, values: &[f64]) {
        let e = emitter_near(PROTONS.read(values).value(), NUCLEONS.read(values).value());
        if e != self.emitter {
            self.emitter = e;
            self.shown = 0;
            self.t = Q::new(0.);
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.pull {
            self.pull = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.t = self.t + SECOND * dt.at_most(0.1).s();
        if self.t > FLIGHT + PAUSE * 2. {
            self.t = Q::new(0.);
            self.shown = (self.shown + 1) % self.electrons.len().max(1);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (Some(e), Some(f), Some(law)) = (
            self.emitter,
            self.found,
            self.emitter.as_ref().and_then(apart),
        ) else {
            return Vec::new();
        };
        let n = self.electrons.len().max(1) as f64;
        // The daughter's charge felt by a slow lepton: the Fermi function there.
        let slow = square_root_of(1. + SLOW * SLOW);
        let mut rows = vec![
            Row::new("the Fermi integral, f", f.f).against(law.f).row(),
            Row::new(
                "the daughter's pull on a slow lepton, F",
                ONE * fermi_function(e.charge(), e.a, slow),
            )
            .against(ONE * fermi_apart(e.charge(), e.a, slow))
            .row(),
            Row::new("leptons' mean kinetic energy", self.mean())
                .against(law.mean)
                .spread(law.spread / n.sqrt())
                .row(),
        ];
        // A superallowed decay's ft, computed from the weak coupling, against the one measured,
        // and the half-life it gives against the half-life measured.
        if let Some(b) = e.main().filter(|_| e.superallowed()) {
            rows.push(
                Row::new("comparative half-life, ft", f.ft)
                    .against(b.ft())
                    .within_factor(EARNED)
                    .row(),
            );
            rows.push(
                Row::new("half-life, by Fermi's rule", f.half_life)
                    .against(b.half_life())
                    .within_factor(EARNED)
                    .row(),
            );
        }
        rows
    }
    /// The energy the leptons share, the comparative half-life (computed for a superallowed
    /// decay, measured otherwise) and, where ft is measured, the half-life it gives.
    fn conditions(&self) -> Vec<Observable> {
        let (Some(e), Some(f)) = (self.emitter, self.found) else {
            return Vec::new();
        };
        let mut out = vec![Row::new("energy the leptons share", f.top).row()];
        if !e.superallowed() {
            out.push(Row::new("comparative half-life measured, ft", f.ft).row());
            out.push(time_row("half-life, from its measured ft", f.half_life));
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let (Some(e), Some(f)) = (self.emitter, self.found) else {
            return;
        };
        let (Some(p), Some(d)) = (e.parent(), e.daughter()) else {
            return;
        };
        let fm = 0.03_f32;
        let r = |n: &Nuclide| nuclear_radius(n.a).value() as f32 * fm;
        let centre = [0.42_f32, 0.5_f32];
        let fly = ((self.t - PAUSE).max(Q::new(0.)) / FLIGHT)
            .to::<Pure>()
            .value()
            .min(1.) as f32;
        if fly > 0.
            && let Some(t) = self.electrons.get(self.shown).copied()
        {
            draw_named(stage, centre, &d, r(&d), fm);
            // The shown lepton at its speed, its neutrino at c along a direction of its own.
            let me = electron_rest().value();
            let w = 1. + t / me;
            let speed = momentum(w) / w;
            let turn = TAU as f32 * uniform(5_000 + self.shown as u64) as f32;
            let back = turn + 2.2 + 1.8 * uniform(15_000 + self.shown as u64) as f32;
            let reach = 0.36 * fly;
            let at = |l: f32, a: f32| [centre[0] + l * a.cos(), centre[1] + l * a.sin()];
            let (c, lepton, nu) = match e.kind() {
                Kind::BetaPlus => (ink::HOT, "e⁺", "ν"),
                _ => (ink::COOL, "e⁻", "anti-ν"),
            };
            let x = at(reach * speed as f32, turn);
            kit::ball(stage, x, 0.01, c, 0.6);
            stage.tag([x[0], x[1] - 0.035], lepton, c, Anchor::Middle);
            let y = at(reach, back);
            stage.ring(y, 0.009, kit::pen::HAIR, ink::MUTED, 0.8, 0.);
            stage.tag([y[0], y[1] - 0.035], nu, ink::MUTED, Anchor::Middle);
        } else {
            draw_named(stage, centre, &p, r(&p), fm);
        }
        // The leptons' kinetic energies so far, against the spread the law gives.
        let hi = f.top.value().max(1e-9);
        let counts = ensemble::count(&self.electrons, 0., hi, BINS);
        let me = electron_rest().value();
        let w0 = 1. + hi / me;
        let shape = |t: f64| e.spread(w0, 1. + t / me, self.pull);
        let total: f64 = (0..400)
            .map(|k| shape(hi * (f64::from(k) + 0.5) / 400.))
            .sum();
        let law: Vec<f64> = (0..BINS)
            .map(|b| {
                let part: f64 = (0..25)
                    .map(|k| shape(hi * (b as f64 + (f64::from(k) + 0.5) / 25.) / BINS as f64))
                    .sum::<f64>()
                    * 400.
                    / 25.
                    / BINS as f64;
                self.electrons.len() as f64 * part / total.max(1e-30)
            })
            .collect();
        let (a, b) = ([0.95, 0.25], [1.42, 0.62]);
        ensemble::bars(stage, a, b, &counts, &law, ink::COOL);
        stage.tag([a[0], b[1] + 0.04], "0", ink::MUTED, Anchor::Middle);
        stage.tag(
            [b[0], b[1] + 0.04],
            format!("{hi} MeV", hi = crate::short(hi)),
            ink::MUTED,
            Anchor::Middle,
        );
        stage.tag(
            [(a[0] + b[0]) / 2., b[1] + 0.09],
            "the leptons' kinetic energies",
            ink::MUTED,
            Anchor::Middle,
        );
        kit::note(
            stage,
            format!(
                "{} → {} + {}: f = {}, ft = {} s, t½ = {}",
                name(&p),
                name(&d),
                match e.kind() {
                    Kind::BetaPlus => "e⁺ + ν",
                    _ => "e⁻ + anti-ν",
                },
                crate::short(f.f.value()),
                crate::short(f.ft.value()),
                written(f.half_life)
            ),
        );
    }
    fn plot(&self) -> Plot {
        let (Some(e), Some(f)) = (self.emitter, self.found) else {
            return Graph::<MegaelectronVolt, Pure>::new(
                Axis::new("kinetic energy", 0., 1.),
                Axis::new("leptons", 0., 1.),
            )
            .done();
        };
        let me = electron_rest().value();
        let hi = f.top.value().max(1e-9);
        let w0 = 1. + hi / me;
        let n = self.electrons.len() as f64;
        let w = hi / BINS as f64;
        // Each law's count a bin: the spread with the daughter's charge, and without it.
        let per_bin = |pull: bool| {
            let area = (e.spread_area(w0, pull) * me).max(1e-300);
            move |t: Q<MegaelectronVolt>| {
                ONE * (n * w * e.spread(w0, 1. + t.value() / me, pull) / area)
            }
        };
        let counts = ensemble::count(&self.electrons, 0., hi, BINS);
        Graph::<MegaelectronVolt, Pure>::new(
            Axis::new("lepton's kinetic energy", 0., hi),
            Axis::new("leptons in each bin", 0., n / 5.),
        )
        .law(per_bin(true))
        .law_named("without the daughter's charge", per_bin(false))
        .measured(
            "counted",
            Trace::Bars,
            counts
                .iter()
                .enumerate()
                .map(|(k, c)| (MEV * (w * (k as f64 + 0.5)), ONE * *c)),
            ink::COOL,
        )
        .done()
    }
    fn poke(&mut self) {
        self.t = Q::new(0.);
    }
}

pub const BETA_DECAY: crate::Lens = crate::Lens {
    scale: Some(-15),
    formula: Some("beta-spectrum"),
    params: BETA_DECAY_PARAMS,
    switches: &[Switch::part(
        "the daughter's charge on the lepton",
        "charges",
        &["the Fermi integral, f"],
    )],
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("beta-decay", "4E", |_| Box::new(BetaDecay::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_emitters_note_writes_its_numbers_as_the_rows_do() {
        // Seen in a real window: ⁴⁰K's note wrote t½ = 1728658045 years and ¹⁴O's ft = 3143.6318 s.
        for e in emitters() {
            let mut m = BetaDecay::new();
            m.emitter = Some(e);
            m.again();
            let mut stage = Stage::default();
            m.draw(&mut stage);
            for t in stage.tags {
                let digits = t.text.split(|c: char| !c.is_ascii_digit() && c != '.');
                for w in digits
                    .map(|w| w.trim_matches('.'))
                    .filter(|w| !w.is_empty())
                {
                    let n = if w.contains('.') {
                        w.replace('.', "").trim_start_matches('0').len()
                    } else {
                        w.trim_start_matches('0').trim_end_matches('0').len()
                    };
                    assert!(n <= 4, "{e:?}: {}", t.text);
                }
            }
        }
    }

    #[test]
    fn with_no_charge_the_fermi_integral_is_its_closed_form() {
        // Z = 0: f = ∫₁^W₀ p W (W₀ − W)² dW, worked apart in closed form, and for W₀ ≫ 1 near
        // Sargent's W₀⁵/30.
        for w0 in [1.5_f64, 3., 8.] {
            let p0 = (w0 * w0 - 1.).sqrt();
            let closed =
                p0 * (2. * w0.powi(4) - 9. * w0 * w0 - 8.) / 60. + w0 / 4. * (w0 + p0).ln();
            let f = fermi_integral(0., 14, w0, true).value();
            assert!((f / closed - 1.).abs() < 1e-3, "{w0}: {f} {closed}");
        }
        let f = fermi_integral(0., 14, 40., true).value();
        assert!((f / (40f64.powi(5) / 30.) - 1.).abs() < 0.05);
    }

    #[test]
    fn the_daughters_charge_pulls_electrons_and_pushes_positrons() {
        // F > 1 for an electron, < 1 for a positron, nearer 1 the faster the lepton.
        for w in [1.2, 2., 5.] {
            assert!(fermi_function(7., 14, w) > 1.);
            assert!(fermi_function(-7., 14, w) < 1.);
        }
        assert!(fermi_function(83., 214, 5.) < fermi_function(83., 214, 1.2));
        // A light daughter: near the first approximation 2πη/(1 − e^(−2πη)), η = Zα W/p.
        let x = TAU * 2. / (137.035_999 * 3f64.sqrt());
        let want = x / (1. - (-x).exp());
        assert!((fermi_function(1., 3, 2.) / want - 1.).abs() < 1e-2);
        // Lanczos's ln Γ: Γ(5) = 24, and |Γ(1 + i)|² = π / sinh π.
        assert!((ln_gamma(5., 0.).0 - 24f64.ln()).abs() < 1e-12);
        assert!((ln_gamma(1., 1.).0 * 2. - (PI / PI.sinh()).ln()).abs() < 1e-12);
        assert!((stirling(1., 1.) * 2. - (PI / PI.sinh()).ln()).abs() < 1e-9);
    }

    #[test]
    fn the_superallowed_comparative_half_life_is_the_weak_couplings() {
        // 2π³ ln 2 ħ/((mₑc²)⁵ · 2 · (G_F V_ud)²) with V_ud = 0.974 35: 3144 s, a few per cent
        // above the 3072 s the corrected measurements give (the radiative corrections are
        // left out).
        let ft = superallowed_ft().value();
        assert!((ft - 3144.).abs() < 3., "{ft}");
        // Every emitter's half-life through the called laws is the one worked apart.
        for e in emitters() {
            let (Some(t), Some(law)) = (half_life(&e), half_life_apart(&e)) else {
                panic!("{}-{}", e.z, e.a)
            };
            assert!(
                (t.value() / law.value() - 1.).abs() < 3e-3,
                "{}-{}",
                e.z,
                e.a
            );
        }
    }

    #[test]
    fn every_emitter_agrees_with_its_working_apart_and_the_superallowed_with_nature() {
        let all = emitters();
        // Every nuclide of the table.
        assert!(all.len() >= 15, "{all:?}");
        for e in &all {
            let (Some(f), Some(law)) = (found(e, true), apart(e)) else {
                panic!("{}-{}", e.z, e.a)
            };
            assert!(
                (f.f.value() / law.f.value() - 1.).abs() < 2e-3,
                "{}-{}",
                e.z,
                e.a
            );
        }
        // Oxygen-14, carbon-10 and aluminium-26's isomer: ft computed from the weak coupling,
        // and the half-life it gives, within the factor earned of what is measured.
        for (z, a) in SUPERALLOWED {
            let e = Emitter { z: *z, a: *a };
            let (Some(f), Some(b)) = (found(&e, true), e.main()) else {
                panic!("{z}-{a}")
            };
            let ft = (f.ft.value() / b.ft().value()).ln().abs();
            let t = (f.half_life.value() / b.half_life().value()).ln().abs();
            assert!(ft < EARNED.ln() && t < EARNED.ln(), "{z}-{a}: {ft} {t}");
        }
        // Every emitter: its pinned branches' log ft read through the model's f give the
        // half-life measured within a quarter (lead-214 and bismuth-214 are the farthest, every
        // branch alike an eighth short: the model's f at Z ≈ 84, not a branch left out).
        // Potassium-40's third-forbidden weight earns its own factor (its test below).
        for e in all.iter().filter(|e| (e.z, e.a) != (19, 40)) {
            let (Some(t), Some(b)) = (half_life(e), e.main()) else {
                panic!("{}-{}", e.z, e.a)
            };
            let r = t.value() / b.half_life().value();
            assert!((r.ln()).abs() < 1.25f64.ln(), "{}-{}: {r}", e.z, e.a);
        }
        // Carbon-14: Q = 0.156 MeV, log ft 9.04: about 5800 years (5700 measured).
        let t = half_life(&Emitter { z: 6, a: 14 }).map_or(0., |t| t.to::<Year>().value());
        assert!((t / 5700. - 1.).abs() < 0.05, "{t}");
    }

    /// A short sample plays back only the leptons it has, and an empty one shows none.
    /// The draws run round the stream past its last: an offset at its end draws as any other,
    /// and the first draws are those at the offset.
    #[test]
    fn draws_from_any_offset_run_round_the_stream() {
        let m = BetaDecay::new();
        let (Some(e), Some(f)) = (m.emitter, m.found) else {
            panic!("none")
        };
        let w0 = 1. + f.top.value() / electron_rest().value();
        assert_eq!(sampled(&e, w0, m.pull, u64::MAX, 3).len(), 3);
        assert_eq!(sampled(&e, w0, m.pull, 77, SAMPLED), m.electrons);
    }

    #[test]
    fn playback_keeps_to_the_sample_it_has() {
        let mut m = BetaDecay::new();
        m.electrons.truncate(3);
        for _ in 0..200 {
            m.step(crate::dt!(0.1));
            assert!(m.shown < 3, "{}", m.shown);
        }
        m.electrons.clear();
        m.t = FLIGHT;
        let mut stage = Stage::default();
        m.draw(&mut stage);
        assert!(!stage.tags.iter().any(|t| t.text == "e⁻" || t.text == "e⁺"));
    }

    #[test]
    fn the_leptons_spread_as_the_law_says_and_the_pull_moves_them() {
        let mut m = BetaDecay::new();
        let Some(f) = m.found else { panic!("none") };
        assert_eq!(m.electrons.len(), SAMPLED);
        assert!(
            m.electrons
                .iter()
                .all(|t| (0. ..=f.top.value()).contains(t))
        );
        let on = m.observables();
        for o in &on {
            assert!(o.off().is_none_or(|off| off <= 0.05), "{}", o.name());
        }
        m.switch(0, false);
        let off = m.observables();
        let row = off.iter().find(|o| o.name() == "the Fermi integral, f");
        assert!(row.and_then(|o| o.off()).is_some_and(|off| off > 0.05));
    }

    #[test]
    fn the_unique_weight_is_the_pinned_amplitude_over_the_angle() {
        // The pinned paper's eq. (16), as it prints it.
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/arxiv/2409.18115v2.html"
        );
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let eq = text.split("id=\"S0.E16\"").nth(1).unwrap_or_default();
        assert!(eq.contains(
            r"\frac{5}{2}-\boldsymbol{\beta}\cdot\mathbf{\hat{p}_{\nu}}+\frac{\mathbf{\hat{p}_{\nu}}\cdot\mathbf{\hat{q}}"
        ));
        assert!(eq.contains(r"\boldsymbol{\beta}\cdot\mathbf{\hat{q}}}{2}\right)"));
        // Over the angle it is p² + k², at any momenta.
        for (p, k) in [(0.3, 1.2), (1., 1.), (2.5, 0.4), (4., 3.)] {
            let s = unique_shape(p, k);
            assert!((s / (p * p + k * k) - 1.).abs() < 1e-3, "{p} {k}: {s}");
        }
    }

    #[test]
    fn strontium_and_yttrium_90_take_their_half_lives_from_their_unique_log_ft() {
        // The medicine chain: strontium-90 (28.91 years) into yttrium-90 (64.05 hours), each
        // first-forbidden unique; their ENSDF log f₁ᵘt read through the unique spread give
        // their half-lives within a tenth, where the allowed spread would be far off.
        for (z, measured) in [(38, 28.91 * 365.25 * 86_400.), (39, 64.05 * 3600.)] {
            let e = Emitter { z, a: 90 };
            assert!(emitters().contains(&e), "{z}");
            let (Some(t), Some(b)) = (half_life(&e), e.main()) else {
                panic!("{z}")
            };
            let r = t.value() / measured;
            assert!((r - 1.).abs() < 0.1, "{z}: {r}");
            let (Some(f1), Some(w0)) = (branch_integral(&e, b, true), e.endpoint(b)) else {
                panic!("{z}")
            };
            let f0 = fermi_integral(e.charge(), e.a, w0.value(), true);
            assert!(f1.value() / f0.value() > 1.3, "{z}");
        }
    }

    #[test]
    fn a_branch_whose_spread_the_model_lacks_has_no_integral() {
        // A first-forbidden branch that is not unique: its spread depends on the nucleus, so
        // the allowed one does not stand in for it.
        let e = Emitter { z: 38, a: 90 };
        let Some(b) = e.main() else { panic!("Sr-90") };
        let odd = Beta { unique: "1", ..*b };
        assert!(branch_integral(&e, &odd, true).is_none());
        assert!(branch_integral(&e, b, true).is_some());
    }

    #[test]
    fn potassium_40_takes_its_half_life_from_its_unique_third_forbidden_log_ft() {
        // The unique n-th forbidden weight: the n units the leptons carry away shared every
        // way, Σ (2n+1)!/((2a+1)!(2b+1)!) p^(2a) q^(2b), a + b = n; the first is the pinned
        // p² + q², the third p⁶ + 7p⁴q² + 7p²q⁴ + q⁶.
        for (p, k) in [(0.3, 1.2), (1., 1.), (2.5, 0.4)] {
            let one = unique_weight(1, p, k);
            assert!((one / unique_shape(p, k) - 1.).abs() < 1e-3, "{p} {k}");
            let (p2, k2) = (p * p, k * k);
            let three = p2 * p2 * p2 + 7. * p2 * p2 * k2 + 7. * p2 * k2 * k2 + k2 * k2 * k2;
            assert!(
                (unique_weight(3, p, k) / three - 1.).abs() < 1e-9,
                "{p} {k}"
            );
        }
        // Potassium-40 (β⁻ 89.28 %, ENSDF log f₃ᵘt 20.75): 1.248 Gyr measured. The model's
        // weight leaves out how the daughter's charge pulls the electron's higher waves (each
        // taken as the lowest's F), so it earns a factor 1.5 here, not the tenth of Sr-90's.
        let e = Emitter { z: 19, a: 40 };
        assert!(emitters().contains(&e));
        let t = half_life(&e).map_or(0., |t| t.to::<Year>().value());
        let r = t / 1.248e9;
        assert!(r.ln().abs() < 1.5f64.ln(), "{t} yr: {r}");
        let law = half_life_apart(&e).map_or(0., |t| t.to::<Year>().value());
        assert!((t / law - 1.).abs() < 3e-3, "{t} {law}");
    }
}
