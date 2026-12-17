//! The constants of physics as quantities of their units, so a law written with them is
//! checked by the compiler. The SI's defining constants are exact (since 2019); the rest are
//! CODATA 2018 values.

use crate::units::*;

/// The speed of light in vacuum (exact).
pub const LIGHT: Q<MetrePerSecond> = Q::new(299_792_458.);
/// Planck's constant (exact).
pub const PLANCK: Q<JouleSecond> = Q::new(6.626_070_15e-34);
/// The elementary charge (exact).
pub const ELEMENTARY: Q<Coulomb> = Q::new(super::CHARGE);
/// Boltzmann's constant (exact).
pub const BOLTZMANN: Q<JoulePerKelvin> = Q::new(super::BOLTZMANN);
/// The molar gas constant (exact: Boltzmann's times Avogadro's).
pub const GAS: Q<JoulePerMoleKelvin> = Q::new(super::GAS);
/// The vacuum's permittivity.
pub const PERMITTIVITY: Q<FaradPerMetre> = Q::new(8.854_187_812_8e-12);
/// The vacuum's permeability.
pub const PERMEABILITY: Q<HenryPerMetre> = Q::new(1.256_637_062_12e-6);
/// Newton's constant of gravitation.
pub const GRAVITATION: Q<NewtonMetreSquaredPerKilogramSquared> = Q::new(6.674_30e-11);
/// The electron's mass.
pub const ELECTRON_MASS: Q<Kilogram> = Q::new(9.109_383_701_5e-31);
/// The proton's mass.
pub const PROTON_MASS: Q<Kilogram> = Q::new(PROTON_MASS_KG);
/// The Stefan–Boltzmann constant (exact, from the defining constants).
pub const STEFAN_BOLTZMANN: Q<WattPerSquareMetreKelvinFourth> = Q::new(5.670_374_419e-8);
/// Coulomb's constant, 1/(4π ε₀).
pub const COULOMB: Q<NewtonMetreSquaredPerCoulombSquared> = Q::new(8.987_551_786_2e9);
/// Standard gravity (exact by definition).
pub const STANDARD_GRAVITY: Q<MetrePerSecondSquared> = Q::new(9.806_65);
/// Fermi's coupling constant G_F/(ħc)³ (CODATA 2022, `nist:codata-2022`).
pub const FERMI_COUPLING: Q<PerGigaelectronVoltSquared> = Q::new(1.166_378_7e-5);
/// The magnitude of the quark-mixing matrix's element |V_ud|, as measured
/// (`enwiki:Cabibbo–Kobayashi–Maskawa_matrix`).
pub const V_UD: Q<Pure> = Q::new(0.974_35);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_constants_hold_their_relations() {
        // c² = 1/(ε₀ μ₀) to the precision of the measured two.
        let c2: Q<Si<<Velocity as Times<Velocity>>::Out>> = LIGHT * LIGHT;
        let inv = 1. / (PERMITTIVITY * PERMEABILITY).value();
        assert!((c2.value() / inv - 1.).abs() < 1e-9);
        // σ = 2π⁵k⁴/(15h³c²).
        let k = BOLTZMANN.value();
        let s = 2. * std::f64::consts::PI.powi(5) * k.powi(4)
            / (15. * PLANCK.value().powi(3) * LIGHT.value().powi(2));
        assert!((s / STEFAN_BOLTZMANN.value() - 1.).abs() < 1e-9);
    }

    #[test]
    fn fermis_coupling_and_v_ud_are_their_pinned_sources() {
        let read = |file: &str| {
            let path = format!("{}/../../corpus/{file}", env!("CARGO_MANIFEST_DIR"));
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
        };
        let nist = read("nist/allascii.txt");
        let line = nist
            .lines()
            .find(|l| l.starts_with("Fermi coupling constant"));
        assert!(line.is_some_and(|l| l.contains("1.166 3787 e-5") && l.ends_with("GeV^-2")));
        let gev2 = FERMI_COUPLING.to::<PerGigaelectronVoltSquared>().value();
        assert!((gev2 / 1.166_378_7e-5 - 1.).abs() < 1e-12);
        // |V_ud| in the matrix of measured magnitudes, as the article writes it.
        let ckm = read("enwiki/Cabibbo-Kobayashi-Maskawa_matrix.html");
        assert!(ckm.contains("0.97435"));
        assert!((V_UD.value() - 0.974_35).abs() < 1e-12);
    }
}
