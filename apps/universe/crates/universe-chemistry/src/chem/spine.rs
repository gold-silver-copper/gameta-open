//! Chemistry's spine: every concept of chemistry, the concepts it is made of (lower in this spine, or in
//! physics' or mathematics'), and its branch. The lenses take their titles and parts from it (`lens_of`), so
//! it is their one source.

use crate::Lens;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Branch {
    Stoichiometry,
    Atoms,
    Bonds,
    Spectroscopy,
    Gases,
    Solutions,
    Thermochemistry,
    Kinetics,
    Equilibrium,
    AcidsBases,
    Electrochemistry,
}

/// A concept of chemistry: its key, its title, its branch and what it is made of.
#[derive(Clone, Copy, Debug)]
pub struct Concept {
    pub key: &'static str,
    pub title: &'static str,
    pub branch: Branch,
    pub parts: &'static [&'static str],
}

const fn c(
    key: &'static str,
    title: &'static str,
    branch: Branch,
    parts: &'static [&'static str],
) -> Concept {
    Concept {
        key,
        title,
        branch,
        parts,
    }
}

use Branch as B;
#[rustfmt::skip]
pub static SPINE: &[Concept] = &[
    // The atoms counted one more at a time; their mean mass, and the moles of a sample, each a
    // ratio.
    c("moles", "Counting atoms by weighing them: the mole", B::Stoichiometry, &["counting", "ratio"]),
    // The reaction stepped batch by batch; each weighed mass an amount by the mole's law.
    c("limiting-reagent", "Limiting reactant and yield", B::Stoichiometry, &["mass-action", "moles"]),
    // Coulomb's push between the bead and an electron (taken away: the bead's charge pulls nothing
    // back); the energy kept against it by potential energy's law; each step's lean by the
    // Boltzmann factor.
    c("redox", "Electrons from copper to silver: oxidation and reduction", B::Stoichiometry, &["charges", "potential-energy", "boltzmann-factor"]),
    c("hydrogen", "Hydrogen's levels and its light", B::Atoms, &["matter-wave", "spectra"]),
    c("orbital", "Where hydrogen's electron is found", B::Atoms, &["hydrogen-atom", "laguerre"]),
    c("orbitals", "Hydrogen's orbitals from their formulas", B::Atoms, &["orbital"]),
    c("hund", "Hund's rule: the most parallel spins", B::Atoms, &["exclusion", "spin"]),
    c("periodic-trends", "Periodic trends: ionization energy and size", B::Atoms, &["hydrogen-atom", "exclusion", "bohr", "charges"]),
    c("mass-spec", "A molecule's mass spectrum: its isotopes sorted", B::Atoms, &["electric-potential", "magnetic-force"]),
    c("electron-geometry", "Electron domains spread out", B::Bonds, &["small-step", "charges", "dot-product", "inverse-trig", "pythagoras"]),
    c("molecular-polarity", "Which bond dipoles cancel?", B::Bonds, &["electron-geometry", "vector-sum", "pythagoras", "electric-dipole"]),
    c("shared-electron", "Two protons share an electron", B::Bonds, &["orbital", "multiple-integral", "simple-harmonic"]),
    c("molecular-orbitals", "Molecular orbitals: bonding and antibonding", B::Bonds, &["shared-electron", "spin"]),
    c("hybridisation", "Hybrid orbitals: sp, sp², sp³", B::Bonds, &["electron-geometry", "orbitals", "multiple-integral", "accumulation", "dot-product"]),
    c("bond-vibration", "A bond vibrates", B::Bonds, &["oscillator", "simple-harmonic", "centre-of-mass"]),
    c("bond-enthalpy", "The energy that breaks a bond", B::Bonds, &["potential-energy", "bond-vibration", "spectra"]),
    c("intermolecular-forces", "Molecules hold each other", B::Bonds, &["charges", "potential-energy", "boltzmann-factor", "simple-harmonic", "spectra"]),
    c("chirality", "A molecule and its mirror image", B::Bonds, &["cross-product", "polariser"]),
    // Photons taken by chance as they go (the exponential), each centimetre's chance by the
    // logarithm's ln 10, the absorbance read by the logarithm's log base 10.
    c("beer-lambert", "Light through a solution", B::Spectroscopy, &["exponential", "log-function", "logarithm"]),
    c("ir-band", "A polar bond makes an infrared band", B::Spectroscopy, &["bond-vibration", "simple-harmonic", "resonance", "em-wave"]),
    c("nmr-multiplet", "Neighbouring spins split an NMR line", B::Spectroscopy, &["binomial", "superposition", "exponential-function", "fourier-transform"]),
    c("uv-vis", "A conjugated chain takes ultraviolet and visible light", B::Spectroscopy, &["matter-wave", "spectra", "beer-lambert"]),
    c("effusion", "Two gases leak through a pinhole", B::Gases, &["gas-speeds"]),
    c("partial-pressures", "Partial pressures: each gas pushes as if alone", B::Gases, &["pressure"]),
    c("real-gas", "A real gas: van der Waals", B::Gases, &["pressure", "intermolecular-forces"]),
    // The crowd of molecules leaving and coming back, and the ideal gas law that turns the vapour's
    // count into its pressure.
    c("vapour", "Vapour above a solution", B::Solutions, &["two-state", "pressure"]),
    c("distillation", "A vapour richer than its liquid", B::Solutions, &["vapour"]),
    // The vapour lens's lowering, and the pure liquid's pressure at T as the Boltzmann factor of
    // the latent heat a molecule takes (phase change's Q = m L of one molecule). The boiling point
    // on the kelvin scale.
    c("boiling-elevation", "Solute raises the boiling point", B::Solutions, &["vapour", "boltzmann-factor", "phase-change", "temperature"]),
    // The vapour lens's lowering; the liquid's pull against the ice as the Boltzmann factor of the
    // latent heat a molecule gives up (phase change's Q = m L of one molecule); the melting point
    // on the kelvin scale.
    c("freezing-depression", "Solute lowers the freezing point", B::Solutions, &["vapour", "boltzmann-factor", "phase-change", "temperature"]),
    c("osmosis", "Osmotic pressure: a membrane one kind cannot pass", B::Solutions, &["pressure"]),
    c("henry", "Henry's law: a gas dissolves as its pressure", B::Solutions, &["pressure", "two-state", "boltzmann-factor"]),
    c("solubility", "A salt dissolves until it can't", B::Solutions, &["mass-action"]),
    // The solute's molecules crossing by chance (two-state), each crossing leaning by the Boltzmann
    // factor of the energy it loses in the organic layer, split both ways by the root.
    c("extraction", "A solute shared between two liquids", B::Solutions, &["two-state", "boltzmann-factor", "roots"]),
    c("chromatography", "Spots climb a plate", B::Solutions, &["two-state"]),
    // The molecules' walk (diffusion), the voltage's field along the gel (the potential's law) that
    // pulls them, and the liquid's viscous drag that holds them back.
    c("gel", "Molecules race through a gel", B::Solutions, &["diffusion", "electric-potential", "viscosity"]),
    // The machinery that steps the two temperatures; the heat through the bomb's wall by
    // conduction's law (taken away by its switch: the bath never warms); each side's warming by
    // heat capacity's law.
    c("calorimetry", "A calorimeter measures a heat pulse", B::Thermochemistry, &["small-step", "conduction", "heat-capacity"]),
    // The three calorimeters, and the two steps' heats joined by addition's law.
    c("hess-cycle", "Hess’s law: two paths, one enthalpy change", B::Thermochemistry, &["calorimetry", "addition"]),
    // The ways counted by choosing (taken away: one way, no entropy), their logarithm by the
    // logarithm's law, the entropy k ln W by Boltzmann's.
    c("entropy-of-mixing", "Two liquids mixing: the entropy of the ways", B::Thermochemistry, &["choosing", "log-function", "boltzmann-entropy"]),
    // The gas whose collisions are judged against the barrier, held at the temperature set on the
    // kelvin scale by temperature's own law.
    c("arrhenius", "Collisions over a barrier", B::Kinetics, &["gas-speeds", "temperature"]),
    // A sample decaying as nuclei do; ln[A] by the logarithm's own law, its slope by the regression
    // line's.
    c("first-order", "A first-order reaction", B::Kinetics, &["radioactive-decay", "log-function", "regression-line"]),
    // The meetings counted in a gas, each over the barrier by the Boltzmann factor's own law.
    c("second-order", "A second-order reaction: pairs must meet", B::Kinetics, &["meetings", "boltzmann-factor", "mass-action"]),
    c("sn1", "SN1: departure before capture", B::Kinetics, &["first-order", "mass-action"]),
    c("sn2", "SN2: two reactants, one step", B::Kinetics, &["meetings", "mass-action"]),
    // The meetings counted in a gas, each over the barrier by the Boltzmann factor's own law.
    c("equilibrium", "An equilibrium: Q comes to K", B::Equilibrium, &["meetings", "boltzmann-factor", "mass-action"]),
    // The equilibrium it speeds; each step faster by the Boltzmann factor's own law of the barrier
    // lowered; where C settles (its halfway mark) by the quadratic's own roots.
    c("catalyst", "A catalyst: sooner, not further", B::Kinetics, &["equilibrium", "boltzmann-factor", "quadratic"]),
    // Each base's holding, a crowd of two states; the base taken, a coin; the right base's better
    // hold, the Boltzmann factor of the gap (taken away: held no better).
    c("copying", "A strand copied, base by base", B::Kinetics, &["two-state", "coin", "boltzmann-factor"]),
    // The reacting mixture, and its free energy's logarithms by the logarithm's law. The reacting
    // mixture; its free energy by Helmholtz's law (its entropy taken away: G is the energy alone),
    // its logarithms by the logarithm's law.
    c("free-energy", "Which way a reaction runs", B::Equilibrium, &["equilibrium", "log-function", "helmholtz"]),
    // The equilibrium it warms, each step's rate carried to the temperature by Arrhenius's own law
    // (one Boltzmann factor each).
    c("warmth-shift", "Warmth moves an equilibrium", B::Equilibrium, &["equilibrium", "arrhenius", "boltzmann-factor"]),
    // The equilibrium pushed, and the gas's pressure, by the ideal gas law's own code, that sets
    // the volume it is held in.
    c("le-chatelier", "Le Châtelier's principle: a pushed equilibrium shifts back", B::Equilibrium, &["equilibrium", "pressure"]),
    // The ions meeting and parting, held; pH and pOH by the logarithm's own law, called.
    c("water-ionization", "Water's own ions: Kw", B::AcidsBases, &["equilibrium", "logarithm"]),
    // The steps in time; Ka, h and the pH by the power's, the quadratic's and the logarithm's own
    // laws, called.
    c("weak-acid", "A weak acid ionizes in water", B::AcidsBases, &["small-step", "power", "quadratic", "logarithm"]),
    // The machinery that steps the molecules; Ka as a power of ten and the pH as a logarithm, each
    // that concept's own law, called.
    c("buffer", "A buffer: a weak acid and added base", B::AcidsBases, &["mass-action", "power", "logarithm"]),
    // The machinery that meets the ions; the meter's reading by the logarithm's own law.
    c("titration", "An acid met by a base, drop by drop", B::AcidsBases, &["mass-action", "logarithm"]),
    c("weak-titration", "A weak acid meets a strong base", B::AcidsBases, &["weak-acid"]),
    // The machinery that steps the hops, and the voltage's pull on them: the Boltzmann factor's own
    // law, called for each hop's energy; its switch takes that pull away.
    c("nernst", "One ion, one channel: the Nernst potential", B::Electrochemistry, &["mass-action", "boltzmann-factor", "roots"]),
    // The reaction whose free energy drives the cell, held; the voltage's lean on each step, the
    // Boltzmann factor's own law, called, split both ways by the root.
    c("galvanic-cell", "A cell's voltage, balanced", B::Electrochemistry, &["free-energy", "boltzmann-factor", "roots"]),
    // The ion and its channel, held: the hops balance where the cell's voltage is.
    c("concentration-cell", "A concentration cell: E and ΔG", B::Electrochemistry, &["nernst", "free-energy"]),
    // The wire's counted electrons (held); the battery's terminals and the current, each that
    // concept's own law, called.
    c("electrolysis", "Electrolysis: the metal a charge plates", B::Electrochemistry, &["ohm", "emf", "electric-current"]),
    // The wire's counted electrons (held); the current and the metal its charge plates, the
    // current's and electrolysis's own laws, called.
    c("plating", "Metal plated by a current", B::Electrochemistry, &["ohm", "electric-current", "electrolysis"]),
];

/// A lens of chemistry, its title and what it is made of read from the spine: the spine is their
/// one source. A key not in the spine does not compile (the lens is a `const`, so the search runs,
/// and fails, at compile time).
pub const fn lens_of(
    key: &'static str,
    topic: &'static str,
    make: fn(u64) -> Box<dyn crate::Model>,
) -> Lens {
    let mut found: Option<&Concept> = None;
    let mut rest = SPINE;
    while let [c, tail @ ..] = rest {
        if same(c.key.as_bytes(), key.as_bytes()) {
            found = Some(c);
            break;
        }
        rest = tail;
    }
    assert!(found.is_some(), "a lens of a key not in the spine");
    match found {
        Some(c) => Lens {
            built_from: c.parts,
            ..Lens::new(c.key, c.title, crate::Level::Chemistry, topic, make)
        },
        None => Lens::new(key, "", crate::Level::Chemistry, topic, make),
    }
}

/// Two byte strings alike, at compile time.
const fn same(mut a: &[u8], mut b: &[u8]) -> bool {
    while let ([x, xs @ ..], [y, ys @ ..]) = (a, b) {
        if *x != *y {
            return false;
        }
        (a, b) = (xs, ys);
    }
    a.is_empty() && b.is_empty()
}

/// The concept with key `key`.
pub fn concept(key: &str) -> Option<&'static Concept> {
    SPINE.iter().find(|c| c.key == key)
}

impl Branch {
    /// The branch's name, as the order of the sciences shows it.
    pub fn name(self) -> &'static str {
        match self {
            Branch::Stoichiometry => "the mole and stoichiometry",
            Branch::Atoms => "atoms and their electrons",
            Branch::Bonds => "bonds and molecules",
            Branch::Spectroscopy => "spectroscopy",
            Branch::Gases => "gases",
            Branch::Solutions => "solutions and separations",
            Branch::Thermochemistry => "thermochemistry",
            Branch::Kinetics => "rates of reaction",
            Branch::Equilibrium => "equilibrium",
            Branch::AcidsBases => "acids and bases",
            Branch::Electrochemistry => "electrochemistry",
        }
    }
}

impl Concept {
    /// Its rung: one above the highest of the chemistry concepts it is made of.
    pub fn rung(&self) -> u16 {
        static RUNGS: std::sync::OnceLock<std::collections::HashMap<&str, u16>> =
            std::sync::OnceLock::new();
        RUNGS
            .get_or_init(|| {
                crate::heights(&SPINE.iter().map(|c| (c.key, c.parts)).collect::<Vec<_>>())
            })
            .get(self.key)
            .copied()
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phys::spine as phys;
    use universe_physics::math::spine as math;

    #[test]
    fn every_part_is_lower_in_chemistry_or_in_physics_or_mathematics() {
        for (i, c) in SPINE.iter().enumerate() {
            for p in c.parts {
                let lower = SPINE.iter().take(i).any(|d| d.key == *p);
                let below = phys::concept(p).is_some() || math::concept(p).is_some();
                let helper = crate::gate::HELPERS.contains(p);
                assert!(lower || below || helper, "{} <- {p}", c.key);
            }
        }
    }

    #[test]
    fn every_chemistry_lens_is_placed_once() {
        for l in crate::chem::LENSES {
            assert_eq!(
                SPINE.iter().filter(|c| c.key == l.key).count(),
                1,
                "{}",
                l.key
            );
        }
        assert_eq!(SPINE.len(), crate::chem::LENSES.len());
    }
}
