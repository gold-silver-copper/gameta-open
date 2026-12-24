//! The whole world: every level's lenses together, purest first, handed to the framework once.
//!
//! The levels are crates, each depending only on the one below (`universe-core`, the framework;
//! then `universe-math`, `universe-physics`, `universe-chemistry`, `universe-biology`,
//! `universe-psychology`, `universe-sociology`). This crate stands on the highest and re-exports
//! it, so `universe::math`, `universe::phys`, `universe::kit`, `universe::Lens` all resolve; it
//! adds the registry of every lens, the shelves of the home, and the reports across levels.

pub use universe_sociology::*;

pub mod census;
pub mod letters;
pub mod relate;
pub mod sliders;

/// Hand every lens of every level to the framework (once; a later call changes nothing). Each
/// function here that reads the registry does this first.
pub fn install() {
    let demos = std::env::var_os("UNIVERSE_DEMOS").is_some();
    let lists: Vec<&'static [Lens]> = math::LENSES
        .iter()
        .chain(phys::LENSES)
        .copied()
        .chain([
            chem::LENSES,
            bio::LENSES,
            psych::LENSES,
            socio::LENSES,
            if demos { phys::DEMOS } else { &[] },
            if demos { socio::DEMOS } else { &[] },
        ])
        .collect();
    universe_core::install(&lists);
}

/// The rules of mathematics, compiled once (none if one is not well made, which a test of
/// mathematics forbids).
pub fn rules() -> &'static [sym::Rewrite] {
    static RULES: std::sync::OnceLock<Vec<sym::Rewrite>> = std::sync::OnceLock::new();
    RULES.get_or_init(|| sym::compile(math::rules::all()).unwrap_or_default())
}

/// The derivation of node `i` of a formed lens's run from its parts, as they stand.
pub fn derivation(run: &algebra::Run, i: usize) -> sym::Derivation {
    let r = sym::Reading {
        form: &run.form,
        values: run.values(),
        weight: &run.weight,
    };
    let mut d = sym::derive(&r, i, rules());
    d.made_at = run.params.clone();
    d.refresh(run.values(), run.t());
    d
}

/// Every lens, purest first.
pub fn lenses() -> Vec<&'static Lens> {
    install();
    universe_core::lenses()
}

pub fn lens(key: &str) -> Option<&'static Lens> {
    install();
    universe_core::lens(key)
}

/// The lenses built directly from `key`.
pub fn built_on(key: &str) -> Vec<&'static Lens> {
    install();
    universe_core::built_on(key)
}

/// Everything `key` rests on, at any depth, each once, nearest first.
pub fn foundations(key: &str) -> Vec<&'static Lens> {
    install();
    universe_core::foundations(key)
}

/// The shelves of the home, in order: mathematics by branch, physics by branch, then each
/// science above whole. A shelf is its level's numeral and its name.
pub fn shelves() -> Vec<(&'static str, &'static str)> {
    let mut out: Vec<(&'static str, &'static str)> = math::branches()
        .iter()
        .map(|(name, _)| ("I", *name))
        .collect();
    out.extend(phys::branches().iter().map(|(name, _)| ("II", *name)));
    for (k, level) in Level::ALL.iter().enumerate().skip(2) {
        let numeral = ["I", "II", "III", "IV", "V", "VI"]
            .get(k)
            .copied()
            .unwrap_or("");
        out.push((numeral, level.name()));
    }
    out
}

/// The shelf a lens stands on: its branch of mathematics or of physics, or its science.
pub fn shelf(lens: &Lens) -> usize {
    let (m, p) = (math::branches().len(), phys::branches().len());
    let within = |b: &[(&str, Vec<&str>)]| {
        b.iter()
            .position(|(_, keys)| keys.contains(&lens.key))
            .unwrap_or(0)
    };
    match lens.level {
        Level::Mathematics => within(math::branches()),
        Level::Physics => m + within(phys::branches()),
        level => {
            m + p
                + Level::ALL
                    .iter()
                    .skip(2)
                    .position(|l| *l == level)
                    .unwrap_or(0)
        }
    }
}

/// Every lens whose model shows a picture in three dimensions (`Model::solid` is some at its
/// start), sorted, so a reel or a screen can ask without starting the lens. Kept in step with
/// the models by a test of the app (`has_solid_matches_every_lens`).
const SOLID_KEYS: &[&str] = &[
    "action-potential",
    "adiabatic",
    "agreement",
    "amino-acid",
    "arrhenius",
    "axon",
    "bacteria",
    "balanced-selection",
    "bond-vibration",
    "breath",
    "breath-ph",
    "buffer",
    "buoyancy",
    "carts",
    "cascade",
    "cell-cycle",
    "cell-division",
    "cell-in-a-bath",
    "cell-size",
    "circulation",
    "closed-pipe",
    "coin",
    "collisions",
    "colour",
    "cooling",
    "copying",
    "copying-cycles",
    "countercurrent",
    "dating",
    "decay-chain",
    "dihybrid",
    "doppler",
    "dose-response",
    "draining-tank",
    "drift",
    "drug-clearance",
    "echo",
    "effusion",
    "electron-geometry",
    "endocrine-axis",
    "enzyme",
    "enzyme-warmth",
    "epidemic",
    "feedback-inhibition",
    "fibre",
    "filtration",
    "focusing",
    "folding",
    "gas-speeds",
    "gene-expression",
    "haemoglobin",
    "hardy-weinberg",
    "herd-immunity",
    "hill-plot",
    "hilly-track",
    "hormone",
    "hunters-and-hunted",
    "idea",
    "induction",
    "inequality",
    "inhibition",
    "insulin",
    "kidney",
    "lac-operon",
    "lineweaver-burk",
    "linkage",
    "lung",
    "magnetic-circle",
    "mass-spectrometer",
    "matter-wave",
    "meetings",
    "membrane-potential",
    "mobility",
    "molecular-polarity",
    "muscle",
    "nernst",
    "noncompetitive",
    "one-gene-cross",
    "orbital",
    "orbitals",
    "osmosis",
    "partial-pressures",
    "pendulum",
    "photoelectric",
    "pipe-flow",
    "plates",
    "polariser",
    "pulley",
    "quantal-release",
    "radioactive-decay",
    "ramp",
    "real-gas",
    "receptor",
    "refractory",
    "resonance",
    "rumour",
    "rutherford",
    "selection",
    "settling",
    "shared-electron",
    "sn1",
    "sn2",
    "solubility",
    "sorting",
    "sound",
    "spreading-gas",
    "stress-axis",
    "surface-volume",
    "synapses",
    "terminal-speed",
    "thermal-contact",
    "thin-film",
    "three-forms",
    "venturi",
    "voters",
    "walking-town",
    "weak-acid",
    "x-linked",
];

/// Whether lens `key` has a picture in three dimensions (no model started to find out).
pub fn has_solid(key: &str) -> bool {
    SOLID_KEYS.binary_search(&key).is_ok()
}

/// The topics a lens may serve: "M" for mathematics, then the AAMC content categories, each
/// with a few words. Kept as data; no screen shows them.
pub const TOPICS: &[(&str, &str)] = &[
    ("M", "mathematics"),
    ("1A", "proteins and enzymes"),
    ("1B", "genes and their copying"),
    ("1C", "heredity and evolution"),
    ("1D", "metabolism"),
    ("2A", "cells"),
    ("2B", "microbes"),
    ("2C", "cell division"),
    ("3A", "nerves and hormones"),
    ("3B", "organ systems"),
    ("4A", "motion and forces"),
    ("4B", "fluids and gases"),
    ("4C", "charge and circuits"),
    ("4D", "light and sound"),
    ("4E", "atoms and nuclei"),
    ("5A", "water and solutions"),
    ("5B", "molecules and bonds"),
    ("5C", "separating"),
    ("5D", "biomolecules"),
    ("5E", "energy and rates"),
    ("6A", "sensing"),
    ("6B", "thinking and memory"),
    ("6C", "emotion and stress"),
    ("7A", "the individual"),
    ("7B", "groups"),
    ("7C", "learning"),
    ("8A", "self and identity"),
    ("8B", "social thinking"),
    ("8C", "social ties"),
    ("9A", "social structure"),
    ("9B", "populations"),
    ("10A", "inequality"),
];

/// Starting values a pinned source prints: the lens, the source's key, and each
/// parameter's name with the words in that source that give its value.
/// A parameter's name and the printed words that give its value.
pub type Printed = &'static [(&'static str, &'static str)];
pub const PRINTED: &[(&str, &str, Printed)] = &[
    (
        "kidney",
        "openstax:anatomy-and-physiology-2e:m46433",
        &[("filtration (GFR)", "about 125 mL/min filtrate")],
    ),
    (
        "circulation",
        "openstax:anatomy-and-physiology-2e:m46672",
        &[
            ("heart rate", "approximately 75 bpm"),
            ("stroke volume", "approximately 70 mL"),
        ],
    ),
    (
        "lung",
        "openstax:anatomy-and-physiology-2e:m46521",
        &[("oxygen in the air sac", "about 104 mm Hg")],
    ),
    (
        "filtration",
        "openstax:anatomy-and-physiology-2e:m46433",
        &[
            ("blood pressure in the glomerulus", "NFP = 55"),
            ("pressure in the capsule", "15 + 30] = 10 mm Hg"),
            (
                "blood's colloid osmotic pressure",
                "colloid osmotic pressure of 30 mm Hg",
            ),
        ],
    ),
];

/// The counts every report quotes, from the code and the gate.
pub fn counts() -> String {
    use std::fmt::Write;
    let all = lenses();
    let verdicts = gate::judge_all();
    let mut s = String::new();
    let ends: usize = all.iter().map(|l| l.built_from.len()).sum();
    let helper_ends = all
        .iter()
        .flat_map(|l| l.built_from)
        .filter(|k| gate::HELPERS.contains(k))
        .count();
    let proven: usize = verdicts.iter().map(|v| v.proven.len()).sum();
    let passing = verdicts.iter().filter(|v| v.passes()).count();
    let _ = writeln!(s, "lenses: {}", all.len());
    for level in Level::ALL {
        let n = all.iter().filter(|l| l.level == level).count();
        let _ = writeln!(s, "  {}: {n}", level.name());
    }
    let _ = writeln!(s, "mathematics by branch:");
    for (k, (_, name)) in shelves().iter().enumerate().take(math::branches().len()) {
        let n = all.iter().filter(|l| shelf(l) == k).count();
        let _ = writeln!(s, "  {name}: {n}");
    }
    let _ = writeln!(s, "physics by branch:");
    let m = math::branches().len();
    for (k, (_, name)) in shelves()
        .iter()
        .enumerate()
        .skip(m)
        .take(phys::branches().len())
    {
        let n = all.iter().filter(|l| shelf(l) == k).count();
        let _ = writeln!(s, "  {name}: {n}");
    }
    let _ = writeln!(s, "link ends (built_from entries): {ends}");
    let _ = writeln!(
        s,
        "  to numerical helpers ({}), not counted: {helper_ends}",
        gate::HELPERS.join(", ")
    );
    let _ = writeln!(s, "  counted links: {}", ends - helper_ends);
    let proven_in_passing: usize = verdicts
        .iter()
        .filter(|v| v.passes())
        .map(|v| v.proven.len())
        .sum();
    let _ = writeln!(
        s,
        "  links proven by a passing switch: {proven} (in lenses that pass the gate: {proven_in_passing})"
    );
    let only_helpers = all
        .iter()
        .filter(|l| {
            !l.built_from.is_empty() && l.built_from.iter().all(|k| gate::HELPERS.contains(k))
        })
        .count();
    let _ = writeln!(s, "lenses that pass the gate: {passing}");
    let _ = writeln!(
        s,
        "  of them built only from helpers (nothing to prove): {only_helpers}"
    );
    let _ = writeln!(
        s,
        "lenses exempted (gate::UNPROVEN): {}",
        gate::UNPROVEN.len()
    );
    let _ = writeln!(
        s,
        "lenses with no switch: {}",
        all.iter().filter(|l| l.switches.is_empty()).count()
    );
    let _ = writeln!(
        s,
        "lenses with a sourced equation: {}",
        all.iter().filter(|l| l.formula.is_some()).count()
    );
    s
}

#[cfg(test)]
mod tests;
