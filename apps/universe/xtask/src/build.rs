//! `cargo xtask build`: the pinned corpus to `content/atlas.pack`, offline
//! and deterministic. Everything a student reads is copied from a pinned
//! file; the hand tables below pick records and never name anything: a
//! relation's name is its property's pinned label.

use crate::fetch::LINK_MAP;
use crate::lock::{Entry, Lock};
use crate::xml::{self, El};
use crate::{Result, cnxml, math, wiki};
use atlas_format::{ConceptKind as K, *};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Wikidata properties that become `Ontology` edges, under their pinned labels.
const ONTOLOGY: [&str; 6] = ["P279", "P361", "P527", "P1269", "P2579", "P4934"];
/// The property of a `Negative` edge; a formula's symbol and what it stands for.
const DIFFERENT: &str = "P1889";
pub const IN_FORMULA: &str = "P7235";
/// An item's defining formula (TeX).
const DEFINING: &str = "P2534";
pub const REPRESENTS: &str = "P9758";
/// Names in a formula that apply an operation, and the operation's item.
const OPERATIONS: [(&str, u64); 3] = [("ln", 204037), ("log", 11197), ("exp", 168698)];
/// External identifiers kept on a concept: (property, namespace).
const IDS: [(&str, &str); 5] =
    [("P486", "mesh"), ("P2892", "umls"), ("P4732", "goldbook"), ("P1645", "codata"), ("P8393", "qudt")];
/// Classes (P31 or P279 values) that say what kind of thing an item is.
pub const KINDS: [(u64, ConceptKind); 12] = [
    (214070, K::Law),
    (11345, K::Law),
    (173227, K::Constant),
    (107715, K::Quantity),
    (9357058, K::Quantity),
    (110653654, K::Quantity),
    (30337748, K::Quantity),
    (47279819, K::Operation),
    (11348, K::Operation),
    (1665984, K::Field),
    (11790203, K::Field),
    (11862829, K::Field),
];
/// An OpenStax book's subject.
pub const FIELDS: [(&str, Field); 13] = [
    ("anatomy-and-physiology-2e", Field::Biology),
    ("chemistry-2e", Field::Chemistry),
    ("organic-chemistry", Field::Chemistry),
    ("biology-2e", Field::Biology),
    ("precalculus-2e", Field::Mathematics),
    ("college-algebra-2e", Field::Mathematics),
    ("calculus-volume-1", Field::Mathematics),
    ("calculus-volume-2", Field::Mathematics),
    ("calculus-volume-3", Field::Mathematics),
    ("introductory-statistics-2e", Field::Mathematics),
    ("university-physics-volume-1", Field::Physics),
    ("university-physics-volume-2", Field::Physics),
    ("university-physics-volume-3", Field::Physics),
];
/// The statements a field is read from, each tried in this order: studied
/// by, part of, facet of, instance of, subclass of; and how many are followed.
pub const UP: [&str; 5] = ["P2579", "P361", "P1269", "P31", "P279"];
pub const STEPS: usize = 3;
/// Where a walk up `UP` ends: the four disciplines and the sub-disciplines
/// whose own statements put them under exactly one (thermodynamics is part of
/// physics; statistical mechanics, a branch of chemistry and a subclass of
/// mechanics, is not here, nor biophysics, a subclass of biology and of
/// physics), and one class, a subclass of mathematical object.
pub const FIELD_OF: [(u64, Field); 15] = [
    (395, Field::Mathematics),      // mathematics
    (3968, Field::Mathematics),     // algebra
    (211294, Field::Mathematics),   // elementary algebra
    (12483, Field::Mathematics),    // statistics
    (5862903, Field::Mathematics),  // probability theory
    (47279819, Field::Mathematics), // type of mathematical function
    (413, Field::Physics),          // physics
    (11473, Field::Physics),        // thermodynamics
    (2329, Field::Chemistry),       // chemistry
    (11372, Field::Chemistry),      // physical chemistry
    (7877, Field::Chemistry),       // electrochemistry
    (420, Field::Biology),          // biology
    (521, Field::Biology),          // physiology
    (1154774, Field::Biology),      // electrophysiology
    (207011, Field::Biology),       // neuroscience
];
/// What a formula states: a pinned item, or a term of its own source's glossary (the definition's id).
#[derive(Clone, Copy)]
enum Of {
    Item(u64),
    Term(&'static str),
}
/// Letters whose quantity the formula's own passage names in words the legend reader does not
/// take (a sentence before the equation, a name not after `is`): the law, the letter as the law
/// card names it, the passage's own words that name it, and the pinned item of that quantity.
/// The build refuses an entry whose words no sentence of the passage holds, whose letter the
/// equation does not have, or whose item is not pinned; the sentence is the evidence.
const LETTER_WORDS: &[(&str, &str, &str, u64)] = &[
    ("molar-mass", "ℳ", "molar mass", 145623),
    ("pendulum-period", "L", "length", 36253),
    ("pendulum-period", "g", "acceleration due to gravity", 30006),
    ("pendulum-period", "T", "period", 2642727),
    ("maxwell-boltzmann", "T", "temperature", 264647),
    ("snell", "n_1", "index of refraction", 174102),
    ("snell", "n_2", "index of refraction", 174102),
    ("resistance", "R", "resistance", 25358),
    ("resistance", "ρ", "resistivity", 108193),
    ("resistance", "L", "length", 36253),
    ("resistance", "A", "area", 11500),
    ("resistance", "V", "voltage", 25428),
    ("resistance", "I", "current", 11651),
    ("double-slit", "θ", "angle", 11352),
    ("decibel", "β", "sound intensity level", 106368657),
    ("spring-period", "m", "mass", 11423),
    ("ohms-law", "V", "voltage", 25428),
    ("ohms-law", "I", "current", 11651),
    ("ohms-law", "R", "resistance", 25358),
    ("cyclotron-radius", "r", "radius of curvature", 1136069),
    ("cyclotron-radius", "m", "mass", 11423),
    ("cyclotron-radius", "q", "charge", 1111),
    ("cyclotron-radius", "v", "speed", 3711325),
    ("cyclotron-radius", "B", "magnetic field", 11408),
    ("kinetic-friction", "μ_k", "coefficient of kinetic friction", 73695445),
    ("critical-angle", "θ_c", "critical angle", 1973955),
    ("kepler-third", "a", "semi-major axis", 171594),
    ("kepler-third", "M", "mass", 11423),
    ("newtons-second-law", "a", "acceleration", 11376),
    ("newtons-second-law", "F", "net force", 868425),
    ("newtons-second-law", "m", "mass", 11423),
    ("weight", "w", "weight", 25288),
    ("weight", "m", "mass", 11423),
    ("centripetal-force", "F_c", "centripetal force", 172881),
    ("centripetal-force", "m", "mass", 11423),
    ("centripetal-force", "v", "velocity", 11465),
    ("centripetal-force", "ω", "angular velocity", 161635),
    ("centripetal-force", "r", "radius of curvature", 1136069),
    ("kinetic-energy", "K", "kinetic energy", 46276),
    ("kinetic-energy", "m", "mass", 11423),
    ("kinetic-energy", "v", "speed", 3711325),
    ("power", "P", "power", 25342),
    ("power", "W", "work", 42213),
    ("momentum", "p", "momentum", 41273),
    ("momentum", "m", "mass", 11423),
    ("momentum", "v", "velocity", 11465),
    ("impulse", "J", "impulse", 837940),
    ("impulse", "F", "force", 11402),
    ("torque", "τ", "torque", 48103),
    ("torque", "F", "force", 11402),
    ("moment-of-inertia", "I", "moment of inertia", 165618),
    ("rotational-kinetic-energy", "I", "moment of inertia", 165618),
    ("rotational-kinetic-energy", "ω", "angular velocity", 161635),
    ("rotational-kinetic-energy", "K", "kinetic energy", 46276),
    ("rotational-second-law", "I", "moment of inertia", 165618),
    ("rotational-second-law", "α", "angular acceleration", 186300),
    ("capacitance", "C", "capacitance", 164399),
    ("capacitance", "Q", "charge", 1111),
    ("capacitance", "V", "voltage", 25428),
    ("dielectric-constant", "κ", "dielectric constant", 4027242),
    ("dielectric-constant", "C_0", "capacitance", 164399),
    ("length-contraction", "L_0", "length", 36253),
    ("length-contraction", "v", "velocity", 11465),
    ("relativistic-momentum", "p", "momentum", 41273),
    ("relativistic-momentum", "u", "velocity", 11465),
    ("mass-energy", "m", "mass", 11423),
    ("mass-energy", "c", "speed of light", 2111),
    ("mass-energy", "E_0", "rest energy", 11663629),
    ("planck", "f", "frequency", 11652),
    ("de-broglie", "p", "momentum", 41273),
    ("de-broglie", "λ", "wavelength", 41364),
    ("bohr-energy", "n", "quantum number", 232431),
    ("born-rule", "P", "probability", 9492),
    ("born-rule", "t", "time", 11471),
    ("binding-energy", "E_b", "binding energy", 420754),
    ("impedance", "Z", "impedance", 179043),
    ("capacitor-energy", "C", "capacitance", 164399),
    ("capacitor-energy", "Q", "charge", 1111),
    ("capacitor-energy", "V", "potential difference", 3707379),
    ("current", "I", "electrical current", 11651),
    ("current", "Q", "charge", 1111),
    ("current", "t", "time", 11471),
    ("electric-power", "P", "power", 25342),
    ("electric-power", "I", "current", 11651),
    ("electric-power", "V", "voltage", 25428),
    ("terminal-voltage", "V_terminal", "terminal voltage", 12716127),
    ("terminal-voltage", "ε", "emf", 185329),
    ("terminal-voltage", "r", "internal resistance", 2527701),
    ("terminal-voltage", "I", "current", 11651),
    ("force-on-wire", "F", "force", 11402),
    ("force-on-wire", "B", "magnetic field", 11408),
    ("generator-emf", "A", "area", 11500),
    ("generator-emf", "ω", "angular velocity", 161635),
    ("generator-emf", "B", "magnetic field", 11408),
    ("generator-emf", "ε", "emf", 185329),
    ("rl-current", "I", "current", 11651),
    ("lc-frequency", "ω", "angular frequency", 834020),
    ("lorentz-force", "v", "velocity", 11465),
    ("magnetic-torque", "μ", "magnetic dipole moment", 71008556),
    ("magnetic-torque", "τ", "torque", 48103),
    ("poynting", "S", "Poynting vector", 504186),
    ("law-of-reflection", "θ_r", "angle of reflection", 12717920),
    ("law-of-reflection", "θ_i", "angle of incidence", 1196575),
    ("relativistic-doppler", "v", "velocity", 11465),
    ("rayleigh-criterion", "D", "diameter", 37221),
    ("rayleigh-criterion", "θ", "angle", 11352),
    ("solenoid-field", "I", "current", 11651),
    ("solenoid-field", "B", "magnetic field", 11408),
    ("transformer", "V_S", "voltage", 25428),
    ("transformer", "V_P", "voltage", 25428),
    ("thin-lens", "f", "focal length", 193540),
    ("poiseuille", "l", "length", 36253),
    ("poiseuille", "r", "radius", 173817),
    ("poiseuille", "η", "viscosity", 128709),
    ("poiseuille", "Q", "flow rate", 1134348),
    ("poiseuille", "p_1", "pressure", 39552),
    ("poiseuille", "p_2", "pressure", 39552),
    ("buoyancy", "ρ_fl", "density", 29539),
    ("buoyancy", "ρ_obj", "density", 29539),
    ("coulomb", "q_1", "charges", 1111),
    ("coulomb", "q_2", "charges", 1111),
    ("bernoulli", "p", "pressure", 39552),
    ("bernoulli", "h", "height", 208826),
    ("bernoulli", "v", "speed", 3711325),
    ("closed-pipe", "v", "speed of sound", 124003),
    ("potential-energy", "V", "potential difference", 3707379),
    ("potential-energy", "q", "charge", 1111),
    ("free-fall", "g", "acceleration of gravity", 30006),
    ("hookes-law", "F", "force", 11402),
    ("hookes-law", "x", "displacement", 190291),
    ("terminal-velocity", "ρ", "density", 29539),
    ("terminal-velocity", "A", "area", 11500),
    ("terminal-velocity", "C", "drag coefficient", 1778961),
    ("terminal-velocity", "m", "mass", 11423),
    ("work", "F", "force", 11402),
    ("work", "W_AB", "work", 42213),
    ("spring-potential-energy", "U", "potential energy", 155640),
    ("spring-potential-energy", "k", "spring constant", 338261),
    ("momentum-conservation", "p", "momentum", 41273),
    ("rocket-equation", "m", "mass", 11423),
    ("rocket-equation", "v", "velocity", 11465),
    ("compton", "λ", "wavelength", 41364),
    ("uncertainty", "p", "momentum", 41273),
    ("uncertainty", "ℏ", "reduced Planck constant", 2115969),
    ("schrodinger", "U", "potential energy", 155640),
    ("angular-momentum", "r", "position vector", 192388),
    ("angular-momentum", "p", "linear momentum", 41273),
    ("wire-field", "B", "magnetic field", 11408),
    ("pressure-definition", "p", "pressure", 39552),
    ("pressure-definition", "F", "force", 11402),
    ("pressure-definition", "A", "area", 11500),
    ("first-law", "E_int", "internal energy", 180241),
    ("first-law", "Q", "heat", 44432),
    ("first-law", "W", "work", 42213),
    ("flow-continuity", "A_1", "cross-sectional area", 11500),
    ("flow-continuity", "A_2", "cross-sectional area", 11500),
    ("flow-continuity", "v_2", "speed", 3711325),
    ("specific-heat", "Q", "heat transfer", 44432),
    ("specific-heat", "T", "temperature", 264647),
    ("specific-heat", "c", "specific heat", 487756),
    ("pascal-principle", "F_1", "force", 11402),
    ("pascal-principle", "F_2", "force", 11402),
    ("pascal-principle", "A_1", "area", 11500),
    ("pascal-principle", "A_2", "area", 11500),
    ("latent-heat", "Q", "heat", 44432),
    ("latent-heat", "m", "mass", 11423),
    ("physical-pendulum", "I", "moment of inertia", 165618),
    ("physical-pendulum", "T", "period", 2642727),
    ("thermal-expansion", "L", "length", 36253),
    ("thermal-expansion", "α", "coefficient of linear expansion", 45760),
    ("thermal-expansion", "T", "temperature", 264647),
    ("newton-gravitation", "F", "force", 11402),
    ("intensity", "A", "area", 11500),
    ("wave-speed", "v", "wave speed", 13824),
    ("wave-speed", "λ", "wavelength", 41364),
    ("wave-speed", "T", "period", 2642727),
    ("viscosity", "η", "viscosity", 128709),
    ("viscosity", "F", "force", 11402),
    ("dipole-torque", "τ", "torque", 48103),
    ("rc-charging", "Q", "charge", 1111),
    ("rc-charging", "τ", "time constant", 1335249),
    ("rc-charging", "t", "time", 11471),
    ("doppler", "v_o", "speed", 3711325),
    ("doppler", "v_s", "speed", 3711325),
    ("projectile-range", "v_0", "initial speed", 3711325),
    ("projectile-range", "g", "acceleration of gravity", 30006),
    ("photoelectric", "K_max", "kinetic energy", 46276),
    ("photoelectric", "f", "frequency", 11652),
    ("photoelectric", "ϕ", "work function", 783800),
];

/// The formulas: key, source, the equation element's id, what it states (`atlas-model`
/// computes those it has a model of; the others are the laws of the lenses of `universe`).
const FORMULAS: &[(&str, &str, &str, Of)] = &[
    ("nernst-cell", "openstax:chemistry-2e:m68824", "fs-idm642366960", Of::Item(751124)),
    ("nernst-membrane", "enwiki:Nernst_equation", "mwB4E", Of::Item(751124)),
    ("goldman", "enwiki:Goldman_equation", "mw5Q", Of::Item(1535911)),
    ("michaelis-menten", "enwiki:Michaelis–Menten_kinetics", "mwAYk", Of::Item(613955)),
    ("enzyme-inhibition", "enwiki:Michaelis–Menten_kinetics", "mwCbk", Of::Item(613955)),
    ("hodgkin-huxley", "enwiki:Hodgkin–Huxley_model", "mwASA", Of::Item(995215)),
    ("rms-speed", "openstax:chemistry-2e:m68758", "fs-idp16162192", Of::Term("fs-idm271276336")),
    ("arrhenius", "openstax:chemistry-2e:m68793", "fs-idm62676240", Of::Term("fs-idm187159584")),
    ("henderson-hasselbalch", "openstax:chemistry-2e:m68808", "fs-idp2699408", Of::Term("fs-idm71412016")),
    ("radioactive-decay", "openstax:chemistry-2e:m68854", "fs-idm4205984", Of::Term("fs-idp79161920")),
    (
        "pendulum-period",
        "openstax:university-physics-volume-1:m58364",
        "fs-id1167131398670",
        Of::Term("fs-id1167131496711"),
    ),
    (
        "standing-wave",
        "openstax:university-physics-volume-1:m58373",
        "fs-id1165037038368",
        Of::Term("fs-id1165037224065"),
    ),
    (
        "maxwell-boltzmann",
        "openstax:university-physics-volume-2:m58394",
        "fs-id1172098450860",
        Of::Term("fs-id1172100565153"),
    ),
    (
        "parallel-resistors",
        "openstax:university-physics-volume-2:m58454",
        "fs-id1172100996799",
        Of::Term("fs-id1172098490738"),
    ),
    (
        "rc-charging",
        "openstax:university-physics-volume-2:m58457",
        "fs-id1172099597073",
        Of::Term("fs-id1172097224916"),
    ),
    ("doppler", "openstax:university-physics-volume-1:m58381", "fs-id1165039113947", Of::Term("fs-id1165039195039")),
    (
        "projectile-range",
        "openstax:university-physics-volume-1:m58291",
        "fs-id1165167682002",
        Of::Term("fs-id1165166779036"),
    ),
    ("reaction-quotient", "openstax:chemistry-2e:m68798", "fs-idp44297776", Of::Term("fs-idp74361936")),
    ("thin-lens", "openstax:university-physics-volume-3:m58530", "fs-id1167134488369", Of::Term("fs-id1167131220532")),
    (
        "photoelectric",
        "openstax:university-physics-volume-3:m58762",
        "fs-id1163713268834",
        Of::Term("fs-id1163713168168"),
    ),
    ("hardy-weinberg", "enwiki:Hardy–Weinberg_principle", "mwBKE", Of::Item(49974)),
    ("mwc", "enwiki:Monod–Wyman–Changeux_model", "mwNw", Of::Item(6059102)),
    ("poiseuille", "openstax:university-physics-volume-1:m58359", "fs-id1170959765405", Of::Term("fs-id1170957530015")),
    ("buoyancy", "openstax:university-physics-volume-1:m58356", "fs-id1170958860960", Of::Term("fs-id1170958644891")),
    ("ideal-gas", "openstax:chemistry-2e:m68751", "fs-idp190457648", Of::Term("fs-idm111878496")),
    // Graham's law, as the kinetic molecular theory's module derives it.
    ("graham", "openstax:chemistry-2e:m68758", "fs-idm136528624", Of::Term("fs-idm198763536")),
    ("snell", "openstax:university-physics-volume-3:m58510", "fs-id1172100546250", Of::Term("fs-id1172101036494")),
    ("coulomb", "openstax:university-physics-volume-2:m58415", "fs-id1172101794041", Of::Term("fs-id1172101749287")),
    // Resistance, as the resistivity module defines it and finds it in a wire.
    ("resistance", "openstax:university-physics-volume-2:m58731", "fs-id1170903794024", Of::Term("fs-id1170902256099")),
    // The solubility product, for a salt of any formula.
    ("solubility-product", "openstax:chemistry-2e:m68811", "fs-idp13510864", Of::Term("fs-idp3053344")),
    // A bond's energy: the enthalpy of breaking it in the gas.
    ("bond-energy", "openstax:chemistry-2e:m68741", "fs-idm36464112", Of::Term("fs-idp10319376")),
    ("specific-rotation", "openstax:organic-chemistry:m00052", "eq-00001", Of::Item(2191631)),
    ("molar-absorptivity", "openstax:organic-chemistry:m00177", "eq-00002", Of::Item(900239)),
    // Colligative properties, each its own law (raoult is the lowering they stand on).
    ("freezing-point-depression", "openstax:chemistry-2e:m68783", "fs-idp41100400", Of::Term("fs-idp141097600")),
    ("boiling-point-elevation", "openstax:chemistry-2e:m68783", "fs-idp43526688", Of::Term("fs-idp188855296")),
    ("effective-nuclear-charge", "openstax:chemistry-2e:m68735", "fs-idm124657104", Of::Term("fs-idm98337504")),
    ("bond-order", "openstax:chemistry-2e:m68747", "fs-idp20436816", Of::Term("fs-idm57102096")),
    ("free-energy-quotient", "openstax:chemistry-2e:m68819", "fs-idm55093920", Of::Term("fs-idm119810368")),
    ("molar-mass", "openstax:chemistry-2e:m68752", "fs-idm479492256", Of::Item(145623)),
    ("entropy-microstates", "openstax:chemistry-2e:m68817", "fs-idm76606496", Of::Term("fs-idm228328464")),
    ("copper-silver-redox", "openstax:chemistry-2e:m68710", "fs-idm10324592", Of::Term("fs-idm73913072")),
    ("partition-coefficient", "enwiki:Partition_coefficient", "mwlQ", Of::Item(898797)),
    ("beer-lambert-law", "enwiki:Beer–Lambert_law", "mwCg", Of::Item(217351)),
    ("keesom-energy", "enwiki:Intermolecular_force", "mw6A", Of::Item(3077001)),
    ("beta-spectrum", "enwiki:Beta_decay", "mwCgQ", Of::Item(306786)),
    ("fermi-function", "enwiki:Beta_decay", "mwClI", Of::Item(306786)),
    // Electrochemistry, acids and bases.
    ("standard-cell-free-energy", "openstax:chemistry-2e:m68824", "fs-idm655964560", Of::Term("fs-idp41925664")),
    ("electrolysis-charge", "openstax:chemistry-2e:m68827", "fs-idm389355760", Of::Term("fs-idm213056464")),
    ("charge-current-time", "openstax:chemistry-2e:m68827", "fs-idm199736560", Of::Term("fs-idm117181824")),
    ("water-ion-product", "openstax:chemistry-2e:m68803", "fs-idp99842048", Of::Term("fs-idp9778624")),
    ("ph", "openstax:chemistry-2e:m68804", "fs-idm104306928", Of::Term("fs-idm103907536")),
    ("ph-poh-sum", "openstax:chemistry-2e:m68804", "fs-idm65790448", Of::Term("fs-idp46966768")),
    // A gas's concentration from its partial pressure, as Le Châtelier's module states it.
    ("gas-molarity", "openstax:chemistry-2e:m68799", "fs-idm212442528", Of::Term("fs-idp108249008")),
    // Stokes's drag on a small sphere, as the drag module prints it.
    ("stokes-drag", "openstax:university-physics-volume-1:m58306", "fs-id1165035633045", Of::Item(824561)),
    // Gases and solutions.
    ("osmotic-pressure", "openstax:chemistry-2e:m68783", "fs-idp52754144", Of::Term("fs-idp141114480")),
    ("dalton-partial-pressure", "openstax:chemistry-2e:m68752", "fs-idp18188304", Of::Term("fs-idp142977184")),
    ("henry", "openstax:chemistry-2e:m68782", "fs-idm57709472", Of::Term("fs-idp6753792")),
    ("van-der-waals", "openstax:chemistry-2e:m68759", "fs-idm122220784", Of::Term("fs-idm15517248")),
    (
        "mass-spectrometer",
        "openstax:university-physics-volume-2:m58745",
        "fs-id1171357884629",
        Of::Term("fs-id1171361248391"),
    ),
    (
        "double-slit",
        "openstax:university-physics-volume-3:m58538",
        "fs-id1170904073124",
        Of::Term("fs-id1170902349147"),
    ),
    ("derivative", "openstax:calculus-volume-1:m53495", "fs-id1169739188551", Of::Term("fs-id1169739111084")),
    ("riemann-sum", "openstax:calculus-volume-1:m53624", "fs-id1170572229819", Of::Term("fs-id1170571577580")),
    ("exponential-growth", "openstax:calculus-volume-1:m53651", "fs-id1167793951818", Of::Term("fs-id1167794146834")),
    ("doubling-time", "openstax:calculus-volume-1:m53651", "fs-id1167793281080", Of::Term("fs-id1167793423300")),
    ("half-life", "openstax:calculus-volume-1:m53651", "fs-id1167793546938", Of::Term("fs-id1167793541831")),
    ("logistic", "openstax:calculus-volume-2:m53710", "fs-id1170571555572", Of::Term("fs-id1170571688565")),
    ("geometric-sequence", "openstax:precalculus-2e:m49446", "eip-520", Of::Term("fs-id1165137611024")),
    ("arithmetic-sequence", "openstax:precalculus-2e:m49445", "fs-id1165137471353", Of::Term("fs-id1165137415238")),
    ("summation", "openstax:precalculus-2e:m49447", "fs-id1165137938486", Of::Term("fs-id1165135471133")),
    ("combination", "openstax:precalculus-2e:m49448", "fs-id1165135531485", Of::Term("fs-id1165137645178")),
    ("binomial-theorem", "openstax:precalculus-2e:m49449", "fs-id1165137828132", Of::Term("fs-id1165135161212")),
    ("function-notation", "openstax:precalculus-2e:m49301", "fs-id1165135332760", Of::Term("fs-id1165137932580")),
    ("average-rate-of-change", "openstax:precalculus-2e:m49306", "fs-id1165134060431", Of::Term("fs-id1165133052921")),
    ("inverse-function", "openstax:precalculus-2e:m49320", "fs-id1165134302408", Of::Term("fs-id1165137441703")),
    ("slope", "openstax:precalculus-2e:m49324", "fs-id1165137757690", Of::Term("fs-id1165137635132")),
    ("polynomial-function", "openstax:precalculus-2e:m49346", "fs-id1165131937978", Of::Term("fs-id1165132943528")),
    ("rational-function", "openstax:precalculus-2e:m49351", "fs-id1165137411279", Of::Term("fs-id1165135192626")),
    ("exponential-function", "openstax:precalculus-2e:m49361", "fs-id1165137851784", Of::Term("fs-id1165137838635")),
    ("logarithm-definition", "openstax:precalculus-2e:m49363", "eip-604", Of::Term("fs-id1165137780762")),
    ("distributive-property", "openstax:college-algebra-2e:m51239", "fs-id2822021", Of::Term("fs-id1710372")),
    ("nth-root", "openstax:college-algebra-2e:m51242", "fs-id1507540", Of::Term("fs-id1496935")),
    ("rational-exponent", "openstax:college-algebra-2e:m51242", "fs-id1530691", Of::Term("fs-id1496935")),
    ("polynomial", "openstax:college-algebra-2e:m51246", "fs-id1167339177022", Of::Term("fs-id1167339281041")),
    (
        "difference-of-squares",
        "openstax:college-algebra-2e:m51246",
        "Equation_01_04_02",
        Of::Term("fs-id1167339281008"),
    ),
    ("vector-magnitude", "openstax:calculus-volume-3:m53900", "fs-id1167793924820", Of::Term("fs-id1167793299540")),
    ("dot-product", "openstax:calculus-volume-3:m53902", "fs-id1163724036465", Of::Term("fs-id1163724066387")),
    (
        "cross-product-magnitude",
        "openstax:calculus-volume-3:m53903",
        "fs-id1163724074696",
        Of::Term("fs-id1163723198295"),
    ),
    ("plane-equation", "openstax:calculus-volume-3:m53870", "fs-id1163723154554", Of::Term("fs-id1163724121822")),
    ("matrix-product", "openstax:precalculus-2e:m49433", "fs-id1165134113874", Of::Term("fs-id1165135639180")),
    ("row-echelon", "openstax:precalculus-2e:m49434", "fs-id1165133409788", Of::Term("fs-id1165134493421")),
    ("determinant-2x2", "openstax:calculus-volume-3:m53903", "fs-id1163723093355", Of::Term("fs-id1163723289188")),
    ("polar-form", "openstax:precalculus-2e:m49408", "fs-id1165137442107", Of::Term("fs-id1165133162992")),
    ("complex-product", "openstax:precalculus-2e:m49408", "fs-id1165137844291", Of::Term("fs-id1165133162992")),
    ("de-moivre", "openstax:precalculus-2e:m49408", "fs-id1165135299806", Of::Term("fs-id1165135344846")),
    ("complex-roots", "openstax:precalculus-2e:m49408", "fs-id1165134281475", Of::Term("fs-id1165135344846")),
    ("number-e-limit", "openstax:calculus-volume-1:m53481", "fs-id1170572451284", Of::Term("fs-id1170572294549")),
    ("chain-rule", "openstax:calculus-volume-1:m53581", "fs-id1169738948938", Of::Term("fs-id1169739296745")),
    ("simpsons-rule", "openstax:calculus-volume-2:m53685", "fs-id1165041953720", Of::Term("fs-id1165040720689")),
    ("mean-value-theorem", "openstax:calculus-volume-1:m53612", "fs-id1165043066505", Of::Term("fs-id1165042595459")),
    (
        "implicit-differentiation",
        "openstax:calculus-volume-1:m53585",
        "fs-id1169738185005",
        Of::Term("fs-id1169738191096"),
    ),
    ("lhopital", "openstax:calculus-volume-1:m53619", "fs-id1165043020148", Of::Term("fs-id1165042539243")),
    ("fundamental-theorem", "openstax:calculus-volume-1:m53632", "fs-id1170572230004", Of::Term("fs-id1170572379128")),
    ("improper-integral", "openstax:calculus-volume-2:m53686", "fs-id1165043372378", Of::Term("fs-id1165039564320")),
    ("disk-method", "openstax:calculus-volume-1:m53642", "fs-id1167794099899", Of::Term("fs-id1167794199249")),
    ("antiderivative", "openstax:calculus-volume-1:m53621", "fs-id1165043093355", Of::Term("fs-id1165042617549")),
    ("substitution", "openstax:calculus-volume-1:m53634", "fs-id1170573306241", Of::Term("fs-id1170573497284")),
    ("integration-by-parts", "openstax:calculus-volume-2:m53656", "fs-id1165042231112", Of::Term("fs-id1165040639374")),
    ("partial-fractions", "openstax:calculus-volume-2:m53681", "fs-id1165040736457", Of::Term("fs-id1165041981454")),
    ("direction-field", "openstax:calculus-volume-2:m53701", "fs-id1170573436389", Of::Term("fs-id1170571051486")),
    ("eulers-method", "openstax:calculus-volume-2:m53701", "fs-id1170573525577", Of::Term("fs-id1170571042387")),
    ("separable-equation", "openstax:calculus-volume-2:m53704", "fs-id1170573370116", Of::Term("fs-id1170571243500")),
    ("first-order-linear", "openstax:calculus-volume-2:m53713", "fs-id1170571712108", Of::Term("fs-id1170572386140")),
    (
        "characteristic-equation",
        "openstax:calculus-volume-3:m54040",
        "fs-id1170572386185",
        Of::Term("fs-id1170572626683"),
    ),
    ("damped-driven", "openstax:calculus-volume-3:m54044", "fs-id1170573399103", Of::Term("fs-id1170573544065")),
    ("matrix-inverse", "openstax:precalculus-2e:m49435", "fs-id1165137634184", Of::Term("fs-id1165134179626")),
    ("geometric-series-sum", "openstax:precalculus-2e:m49447", "fs-id1165137871953", Of::Term("fs-id1165134031386")),
    ("vector-line-integral", "openstax:calculus-volume-3:m54012", "fs-id1167793635294", Of::Term("fs-id1167793580206")),
    ("greens-theorem-flux", "openstax:calculus-volume-3:m53982", "fs-id1167793796153", Of::Term("fs-id1167793776600")),
    (
        "greens-theorem-circulation",
        "openstax:calculus-volume-3:m53982",
        "fs-id1167793370454",
        Of::Term("fs-id1167793776600"),
    ),
    (
        "line-integral-fundamental",
        "openstax:calculus-volume-3:m53987",
        "fs-id1167794058636",
        Of::Term("fs-id1167794200222"),
    ),
    ("change-of-variables", "openstax:calculus-volume-3:m53970", "fs-id1167794207063", Of::Term("fs-id1167794222596")),
    ("arc-length", "openstax:precalculus-2e:m49371", "Equation_05_01_01", Of::Term("fs-id1165135487250")),
    ("limit-definition", "openstax:calculus-volume-1:m53493", "fs-id1170571542392", Of::Term("fs-id1170572386184")),
    ("continuity", "openstax:calculus-volume-1:m53489", "fs-id1170573419105", Of::Term("fs-id1170571119822")),
    ("product-rule", "openstax:calculus-volume-1:m53575", "fs-id1169739326645", Of::Term("fs-id1169736592467")),
    ("linear-approximation", "openstax:calculus-volume-1:m53605", "fs-id1165043318352", Of::Term("fs-id1165043380416")),
    ("conditional-probability", "openstax:introductory-statistics-2e:m46942", "fs-idp72159184", Of::Term("condprob")),
    ("expected-value", "openstax:introductory-statistics-2e:m46959", "eip-226", Of::Term("expectedv")),
    (
        "sample-standard-deviation",
        "openstax:introductory-statistics-2e:m46922",
        "eip-id1172772662272",
        Of::Term("stddev"),
    ),
    ("sample-mean", "openstax:introductory-statistics-2e:m46928", "id10578364", Of::Term("mean")),
    ("standard-error", "openstax:introductory-statistics-2e:m46994", "element-455", Of::Term("stdmean")),
    ("t-statistic", "openstax:introductory-statistics-2e:m47001", "eip-828", Of::Term("studenttdist")),
    ("chi-square-statistic", "openstax:introductory-statistics-2e:m47064", "element-252", Of::Item(2336256)),
    ("regression-line", "openstax:introductory-statistics-2e:m47117", "element-710", Of::Item(7520804)),
    ("regression-slope", "openstax:introductory-statistics-2e:m47117", "element-414", Of::Item(7520804)),
    ("handshaking", "enwiki:Handshaking_lemma", "mwaw", Of::Item(954454)),
    ("sensitivity", "enwiki:Sensitivity_and_specificity", "mwQA", Of::Item(3808900)),
    ("specificity", "enwiki:Sensitivity_and_specificity", "mweA", Of::Item(3808900)),
    ("positive-predictive-value", "enwiki:Positive_and_negative_predictive_values", "mwVw", Of::Item(3553769)),
    ("negative-predictive-value", "enwiki:Positive_and_negative_predictive_values", "mwzg", Of::Item(3553769)),
    ("odds-ratio", "enwiki:Odds_ratio", "mwAfc", Of::Item(1862216)),
    ("relative-risk", "enwiki:Relative_risk", "mwbQ", Of::Item(2142611)),
    ("markov-step", "enwiki:Discrete-time_Markov_chain", "mwAzQ", Of::Item(16109430)),
    ("stationary-distribution", "enwiki:Discrete-time_Markov_chain", "mwB4Q", Of::Item(16109430)),
    ("law-of-cosines", "openstax:precalculus-2e:m49405", "fs-id1165137436222", Of::Term("fs-id1165135690077")),
    ("sinusoid", "openstax:precalculus-2e:m49387", "fs-id1165135512530", Of::Term("fs-id1165135160153")),
    ("first-order-rate", "openstax:chemistry-2e:m68791", "fs-idm380890320", Of::Term("fs-idm46847680")),
    ("decibel", "openstax:university-physics-volume-1:m58377", "fs-id1165037977280", Of::Term("fs-id1165037056018")),
    (
        "spring-period",
        "openstax:university-physics-volume-1:m58361",
        "fs-id1167134573788",
        Of::Term("fs-id1167134434639"),
    ),
    ("ohms-law", "openstax:university-physics-volume-2:m58732", "fs-id1170904054935", Of::Term("fs-id1170902405808")),
    ("raoult", "openstax:chemistry-2e:m68783", "fs-idp102905728", Of::Term("fs-idp141116656")),
    ("rydberg", "openstax:chemistry-2e:m68732", "fs-idp54922944", Of::Term("fs-idm13416416")),
    (
        "cyclotron-radius",
        "openstax:university-physics-volume-2:m58740",
        "fs-id1171360345678",
        Of::Term("fs-id1171360267190"),
    ),
    (
        "elastic-collision",
        "openstax:university-physics-volume-1:m58321",
        "fs-id1167134535828",
        Of::Term("fs-id1167134866786"),
    ),
    ("bernoulli", "openstax:university-physics-volume-1:m58358", "fs-id1170959793113", Of::Term("fs-id1170959795981")),
    (
        "closed-pipe",
        "openstax:university-physics-volume-1:m58378",
        "fs-id1165039448025",
        Of::Term("fs-id1165039353779"),
    ),
    (
        "potential-energy",
        "openstax:university-physics-volume-2:m58430",
        "fs-id1167585099525",
        Of::Term("fs-id1167583516026"),
    ),
    (
        "kinetic-friction",
        "openstax:university-physics-volume-1:m58304",
        "fs-id1165038157609",
        Of::Term("fs-id1165038337854"),
    ),
    ("second-order-rate", "openstax:chemistry-2e:m68791", "fs-idm72168352", Of::Term("fs-idm46847680")),
    (
        "critical-angle",
        "openstax:university-physics-volume-3:m58511",
        "fs-id1172100904648",
        Of::Term("fs-id1172100637979"),
    ),
    ("gibbs-k", "openstax:chemistry-2e:m68819", "fs-idm55951760", Of::Term("fs-idm119807952")),
    (
        "kepler-third",
        "openstax:university-physics-volume-1:m58350",
        "fs-id1168329126738",
        Of::Term("fs-id1168329137868"),
    ),
    ("logarithm-product", "openstax:calculus-volume-1:m53481", "fs-id1170572482744", Of::Item(11197)),
    ("logarithm", "openstax:precalculus-2e:m49363", "fs-id1165137433829", Of::Term("fs-id1165137780762")),
    ("pythagorean-identity", "openstax:precalculus-2e:m49372", "Equation_05_02_03", Of::Term("fs-id1165137812230")),
    ("sine-function", "openstax:precalculus-2e:m49372", "Equation_05_02_02", Of::Term("fs-id1165137812240")),
    ("boltzmann", "enwiki:Boltzmann_distribution", "mwKQ", Of::Item(834200)),
    ("normal-distribution", "enwiki:Normal_distribution", "mwAdo", Of::Item(133871)),
    ("law-of-large-numbers", "enwiki:Law_of_large_numbers", "mw9Q", Of::Item(207952)),
    ("sir", "enwiki:Compartmental_models_(epidemiology)", "mwAQs", Of::Item(2572354)),
    ("starling", "enwiki:Starling_equation", "mwFg", Of::Item(615297)),
    ("acid-ionization", "openstax:chemistry-2e:m68805", "fs-idp97870288", Of::Term("fs-idp86058640")),
    ("conjugate-hydrolysis", "openstax:chemistry-2e:m68805", "fs-idm141982832", Of::Term("fs-idp86060672")),
    ("silicon-nitride-stoichiometry", "openstax:chemistry-2e:m68714", "fs-idm22587536", Of::Term("fs-idp182610272")),
    ("calorimeter-energy", "openstax:chemistry-2e:m68726", "fs-idm194903168", Of::Term("fs-idm56359488")),
    ("sn1-rate", "openstax:organic-chemistry:m00125", "eq-00001", Of::Item(3394849)),
    ("sn2-rate", "openstax:organic-chemistry:m00123", "eq-00001", Of::Item(3394849)),
    ("ir-wavenumber", "openstax:organic-chemistry:m00140", "eq-00001", Of::Item(192510)),
    ("hess-formation", "openstax:chemistry-2e:m68727", "fs-idp120716832", Of::Term("fs-idp102385264")),
    ("bond-dipole", "openstax:chemistry-2e:m68742", "fs-idp16382464", Of::Term("fs-idp60998304")),
    (
        "average-velocity",
        "openstax:university-physics-volume-1:m58282",
        "fs-id1168329006610",
        Of::Term("fs-id1168326791706"),
    ),
    ("free-fall", "openstax:university-physics-volume-1:m58286", "fs-id1168327858521", Of::Term("fs-id1168328329319")),
    (
        "centripetal-acceleration",
        "openstax:university-physics-volume-1:m58292",
        "fs-id1165168974380",
        Of::Term("fs-id1165168910019"),
    ),
    (
        "newtons-second-law",
        "openstax:university-physics-volume-1:m58297",
        "fs-id1165039079819",
        Of::Term("fs-id1165039477315"),
    ),
    ("weight", "openstax:university-physics-volume-1:m58298", "fs-id1165038327492", Of::Term("fs-id1165036785178")),
    ("hookes-law", "openstax:university-physics-volume-1:m58300", "fs-id1165037987518", Of::Term("fs-id1165038364576")),
    (
        "static-friction",
        "openstax:university-physics-volume-1:m58304",
        "fs-id1165036866864",
        Of::Term("fs-id1165036846773"),
    ),
    (
        "centripetal-force",
        "openstax:university-physics-volume-1:m58305",
        "fs-id1165039069818",
        Of::Term("fs-id1165039353624"),
    ),
    ("drag-force", "openstax:university-physics-volume-1:m58306", "fs-id1165035612959", Of::Term("fs-id1165039331836")),
    (
        "terminal-velocity",
        "openstax:university-physics-volume-1:m58306",
        "fs-id1165035866534",
        Of::Term("fs-id1165039337073"),
    ),
    (
        "kinetic-energy",
        "openstax:university-physics-volume-1:m58308",
        "fs-id1165038054728",
        Of::Term("fs-id1165036767566"),
    ),
    ("work", "openstax:university-physics-volume-1:m58719", "fs-id1165039458306", Of::Term("fs-id1165039354076")),
    ("power", "openstax:university-physics-volume-1:m58310", "fs-id1165037065048", Of::Term("fs-id1165038198752")),
    (
        "gravitational-potential-energy",
        "openstax:university-physics-volume-1:m58312",
        "fs-id1165039441699",
        Of::Term("fs-id1165039070256"),
    ),
    (
        "spring-potential-energy",
        "openstax:university-physics-volume-1:m58312",
        "fs-id1165039398969",
        Of::Term("fs-id1165039070256"),
    ),
    (
        "mechanical-energy",
        "openstax:university-physics-volume-1:m58314",
        "fs-id1165038052468",
        Of::Term("fs-id1165038016114"),
    ),
    ("momentum", "openstax:university-physics-volume-1:m58318", "fs-id1167133540210", Of::Term("fs-id1167133546182")),
    ("impulse", "openstax:university-physics-volume-1:m58319", "fs-id1167131333490", Of::Term("fs-id1167131561374")),
    (
        "momentum-conservation",
        "openstax:university-physics-volume-1:m58320",
        "fs-id1167134447033",
        Of::Term("fs-id1167134540321"),
    ),
    (
        "centre-of-mass",
        "openstax:university-physics-volume-1:m58323",
        "fs-id1167134861656",
        Of::Term("fs-id1167134733981"),
    ),
    (
        "rocket-equation",
        "openstax:university-physics-volume-1:m58324",
        "fs-id1167133539448",
        Of::Term("fs-id1167132409972"),
    ),
    ("torque", "openstax:university-physics-volume-1:m58331", "fs-id1167133544606", Of::Term("fs-id1167133606821")),
    (
        "moment-of-inertia",
        "openstax:university-physics-volume-1:m58329",
        "fs-id1167133439500",
        Of::Term("fs-id1167132283419"),
    ),
    (
        "rotational-kinetic-energy",
        "openstax:university-physics-volume-1:m58329",
        "fs-id1167133565679",
        Of::Term("fs-id1167132283430"),
    ),
    (
        "rotational-second-law",
        "openstax:university-physics-volume-1:m58332",
        "fs-id1167134508536",
        Of::Term("fs-id1167131118823"),
    ),
    (
        "electric-potential",
        "openstax:university-physics-volume-2:m58430",
        "fs-id1167585159704",
        Of::Term("fs-id1167583516026"),
    ),
    (
        "capacitance",
        "openstax:university-physics-volume-2:m58448",
        "fs-id1167134569412",
        Of::Term("fs-id1167134725627"),
    ),
    (
        "parallel-plate-capacitor",
        "openstax:university-physics-volume-2:m58448",
        "fs-id1167131458057",
        Of::Term("fs-id1167134626997"),
    ),
    (
        "dielectric-constant",
        "openstax:university-physics-volume-2:m58451",
        "fs-id1167131579636",
        Of::Term("fs-id1167134870204"),
    ),
    (
        "time-dilation",
        "openstax:university-physics-volume-3:m58563",
        "fs-id1167793999292",
        Of::Term("fs-id1167794070887"),
    ),
    (
        "length-contraction",
        "openstax:university-physics-volume-3:m58565",
        "fs-id1167793849579",
        Of::Term("fs-id1167794058670"),
    ),
    (
        "lorentz-transformation",
        "openstax:university-physics-volume-3:m58568",
        "fs-id1167794094175",
        Of::Term("fs-id1167793277662"),
    ),
    (
        "relativistic-velocity-addition",
        "openstax:university-physics-volume-3:m58569",
        "fs-id1167793938240",
        Of::Term("fs-id1167793583897"),
    ),
    (
        "relativistic-momentum",
        "openstax:university-physics-volume-3:m58571",
        "fs-id1167793953179",
        Of::Term("fs-id1167794041889"),
    ),
    (
        "relativistic-energy",
        "openstax:university-physics-volume-3:m58572",
        "fs-id1167794126844",
        Of::Term("fs-id1167794127467"),
    ),
    (
        "mass-energy",
        "openstax:university-physics-volume-3:m58572",
        "fs-id1167793475392",
        Of::Term("fs-id1167794216002"),
    ),
    ("planck", "openstax:university-physics-volume-3:m58761", "fs-id1163713050889", Of::Term("fs-id1163713284371")),
    ("compton", "openstax:university-physics-volume-3:m58763", "fs-id1163713439811", Of::Term("fs-id1163713439065")),
    (
        "bohr-energy",
        "openstax:university-physics-volume-3:m58764",
        "fs-id1163713535556",
        Of::Term("fs-id1163713513327"),
    ),
    ("de-broglie", "openstax:university-physics-volume-3:m58765", "fs-id1163711940183", Of::Term("fs-id1163711969341")),
    ("born-rule", "openstax:university-physics-volume-3:m58576", "fs-id1170904030971", Of::Term("fs-id1170902117892")),
    (
        "expectation-value",
        "openstax:university-physics-volume-3:m58576",
        "fs-id1170904189252",
        Of::Term("fs-id1170904131214"),
    ),
    (
        "uncertainty",
        "openstax:university-physics-volume-3:m58578",
        "fs-id1170901907603",
        Of::Term("fs-id1170901497750"),
    ),
    (
        "schrodinger",
        "openstax:university-physics-volume-3:m58579",
        "fs-id1170902110094",
        Of::Term("fs-id1170904080909"),
    ),
    (
        "particle-in-box",
        "openstax:university-physics-volume-3:m58580",
        "fs-id1170902745126",
        Of::Term("fs-id1170903086192"),
    ),
    ("tunnelling", "openstax:university-physics-volume-3:m58582", "fs-id1170901632138", Of::Term("fs-id1170901985110")),
    (
        "alpha-barrier-width",
        "openstax:university-physics-volume-3:m58582",
        "fs-id1170902793216",
        Of::Term("fs-id1170901787444"),
    ),
    (
        "hydrogen-energy",
        "openstax:university-physics-volume-3:m58584",
        "fs-id1170902869741",
        Of::Term("fs-id1170902867693"),
    ),
    (
        "angular-momentum-quantization",
        "openstax:university-physics-volume-3:m58584",
        "fs-id1170902866146",
        Of::Term("fs-id1170902685108"),
    ),
    ("spin", "openstax:university-physics-volume-3:m58586", "fs-id1170903806651", Of::Term("fs-id1170902242710")),
    (
        "nuclear-radius",
        "openstax:university-physics-volume-3:m58607",
        "fs-id1170902765145",
        Of::Term("fs-id1170903038102"),
    ),
    (
        "binding-energy",
        "openstax:university-physics-volume-3:m58608",
        "fs-id1170903055023",
        Of::Term("fs-id1170902660658"),
    ),
    (
        "alpha-decay",
        "openstax:university-physics-volume-3:m58610",
        "fs-id1170904089614",
        Of::Term("fs-id1170903902083"),
    ),
    ("beta-decay", "openstax:university-physics-volume-3:m58610", "fs-id1170902161633", Of::Term("fs-id1170904203953")),
    ("impedance", "openstax:university-physics-volume-2:m58658", "fs-id1172101939380", Of::Term("fs-id1172101751224")),
    (
        "rlc-resonance",
        "openstax:university-physics-volume-2:m58492",
        "fs-id1172100657430",
        Of::Term("fs-id1172100846569"),
    ),
    ("adiabatic", "openstax:university-physics-volume-2:m58401", "fs-id1172096146381", Of::Item(182453)),
    ("ampere-law", "openstax:university-physics-volume-2:m58465", "fs-id1166167040161", Of::Term("fs-id1166167104735")),
    (
        "angular-momentum",
        "openstax:university-physics-volume-1:m58336",
        "fs-id1165038011605",
        Of::Term("fs-id1165037215309"),
    ),
    (
        "beat-frequency",
        "openstax:university-physics-volume-1:m58380",
        "fs-id1165039458512",
        Of::Term("fs-id1165039346339"),
    ),
    (
        "biot-savart",
        "openstax:university-physics-volume-2:m58460",
        "fs-id1166166987338",
        Of::Term("fs-id1166167093070"),
    ),
    ("wire-field", "openstax:university-physics-volume-2:m58461", "fs-id1166168121933", Of::Item(171340)),
    ("wien", "openstax:university-physics-volume-3:m58761", "fs-id1163713051452", Of::Item(214336)),
    ("capacitor-energy", "openstax:university-physics-volume-2:m58450", "fs-id1167133774352", Of::Item(5322)),
    (
        "heat-conduction",
        "openstax:university-physics-volume-2:m58389",
        "fs-id1170904051426",
        Of::Term("fs-id1170902231537"),
    ),
    (
        "stefan-boltzmann",
        "openstax:university-physics-volume-2:m58389",
        "fs-id1170902275068",
        Of::Term("fs-id1170902184086"),
    ),
    (
        "damped-oscillator",
        "openstax:university-physics-volume-1:m58365",
        "fs-id1167134928721",
        Of::Term("fs-id1167131406610"),
    ),
    (
        "pressure-definition",
        "openstax:university-physics-volume-1:m58353",
        "fs-id1170959029664",
        Of::Term("fs-id1170958068101"),
    ),
    ("hydrostatic-pressure", "openstax:university-physics-volume-1:m58353", "fs-id1170957963962", Of::Item(1149672)),
    ("current", "openstax:university-physics-volume-2:m58729", "fs-id1170902770244", Of::Term("fs-id1170902761072")),
    (
        "dipole-torque",
        "openstax:university-physics-volume-2:m58418",
        "fs-id1172098694416",
        Of::Term("fs-id1172100639086"),
    ),
    (
        "electric-field",
        "openstax:university-physics-volume-2:m58722",
        "fs-id1172101805360",
        Of::Term("fs-id1172102127925"),
    ),
    (
        "electric-power",
        "openstax:university-physics-volume-2:m58734",
        "fs-id1170903888872",
        Of::Term("fs-id1170902155009"),
    ),
    ("em-wave", "openstax:university-physics-volume-2:m58498", "fs-id1171241429995", Of::Item(533281)),
    ("speed-of-light", "openstax:university-physics-volume-2:m58498", "fs-id1171241156254", Of::Item(2111)),
    (
        "terminal-voltage",
        "openstax:university-physics-volume-2:m58453",
        "fs-id1167584693154",
        Of::Term("fs-id1167583717953"),
    ),
    ("faraday", "openstax:university-physics-volume-2:m58472", "fs-id1171241164885", Of::Term("fs-id1171241204212")),
    ("first-law", "openstax:university-physics-volume-2:m58397", "fs-id1172098267633", Of::Term("fs-id1172100653515")),
    ("flow-continuity", "openstax:university-physics-volume-1:m58357", "fs-id1170960187399", Of::Item(217219)),
    ("force-on-wire", "openstax:university-physics-volume-2:m58742", "fs-id1171360522050", Of::Item(172137)),
    ("gauss-law", "openstax:university-physics-volume-2:m58424", "fs-id1172098294896", Of::Item(173356)),
    (
        "generator-emf",
        "openstax:university-physics-volume-2:m58481",
        "fs-id1171241052401",
        Of::Term("fs-id1171241114615"),
    ),
    ("grating", "openstax:university-physics-volume-3:m62592", "fs-id1172100784648", Of::Term("fs-id1172101007854")),
    (
        "escape-velocity",
        "openstax:university-physics-volume-1:m58347",
        "fs-id1168326928051",
        Of::Term("fs-id1168329467336"),
    ),
    (
        "specific-heat",
        "openstax:university-physics-volume-2:m58387",
        "fs-id1170902049267",
        Of::Term("fs-id1170902191164"),
    ),
    (
        "carnot-efficiency",
        "openstax:university-physics-volume-2:m58406",
        "fs-id1167585009004",
        Of::Term("fs-id1167585151238"),
    ),
    (
        "pascal-principle",
        "openstax:university-physics-volume-1:m58355",
        "fs-id1170959778996",
        Of::Term("fs-id1170959657635"),
    ),
    ("inductance", "openstax:university-physics-volume-2:m58748", "fs-id1167133822340", Of::Term("fs-id1167133334241")),
    ("rl-current", "openstax:university-physics-volume-2:m58752", "fs-id1167131496869", Of::Item(1836061)),
    (
        "kirchhoff-junction",
        "openstax:university-physics-volume-2:m58455",
        "fs-id1172096076856",
        Of::Term("fs-id1172100960254"),
    ),
    (
        "kirchhoff-loop",
        "openstax:university-physics-volume-2:m58455",
        "fs-id1172098379534",
        Of::Term("fs-id1172098431592"),
    ),
    (
        "lc-frequency",
        "openstax:university-physics-volume-2:m58754",
        "fs-id1167132310896",
        Of::Term("fs-id1167132282493"),
    ),
    ("lorentz-force", "openstax:university-physics-volume-2:m58496", "fs-id1171242564239", Of::Item(172137)),
    (
        "displacement-current",
        "openstax:university-physics-volume-2:m58496",
        "fs-id1171242561521",
        Of::Term("fs-id1171240253588"),
    ),
    (
        "magnification",
        "openstax:university-physics-volume-3:m58528",
        "fs-id1167134815877",
        Of::Term("fs-id1167134947954"),
    ),
    (
        "mirror-equation",
        "openstax:university-physics-volume-3:m58528",
        "fs-id1167134562965",
        Of::Term("fs-id1167131216329"),
    ),
    (
        "magnetic-torque",
        "openstax:university-physics-volume-2:m58743",
        "fs-id1171360288680",
        Of::Term("fs-id1171360430628"),
    ),
    ("lens-power", "openstax:university-physics-volume-3:m58531", "fs-id1167134898180", Of::Term("fs-id1167131255888")),
    ("latent-heat", "openstax:university-physics-volume-2:m58388", "fs-id1170904161940", Of::Item(207721)),
    (
        "physical-pendulum",
        "openstax:university-physics-volume-1:m58364",
        "fs-id1167129979902",
        Of::Term("fs-id1167134992245"),
    ),
    ("malus", "openstax:university-physics-volume-3:m58525", "fs-id1172100999223", Of::Term("fs-id1172098269312")),
    ("poynting", "openstax:university-physics-volume-2:m58500", "fs-id1171242344911", Of::Term("fs-id1171240142790")),
    (
        "radiation-pressure",
        "openstax:university-physics-volume-2:m58501",
        "fs-id1171242562849",
        Of::Term("fs-id1171242133112"),
    ),
    ("quantum-oscillator", "openstax:university-physics-volume-3:m58581", "fs-id1170902648181", Of::Item(677864)),
    (
        "law-of-reflection",
        "openstax:university-physics-volume-3:m58509",
        "fs-id1172098486907",
        Of::Term("fs-id1172100887138"),
    ),
    ("relativistic-doppler", "openstax:university-physics-volume-3:m58570", "fs-id1167794005771", Of::Item(579900)),
    (
        "rayleigh-criterion",
        "openstax:university-physics-volume-3:m58548",
        "fs-id1172102052235",
        Of::Term("fs-id1172101758061"),
    ),
    (
        "driven-amplitude",
        "openstax:university-physics-volume-1:m58366",
        "fs-id1167134586964",
        Of::Term("fs-id1167131294649"),
    ),
    (
        "entropy-change",
        "openstax:university-physics-volume-2:m58407",
        "fs-id1167584952313",
        Of::Term("fs-id1167584769967"),
    ),
    (
        "series-resistors",
        "openstax:university-physics-volume-2:m58454",
        "fs-id1172100735092",
        Of::Term("fs-id1172098490738"),
    ),
    (
        "single-slit-minima",
        "openstax:university-physics-volume-3:m58543",
        "fs-id1172098449014",
        Of::Term("fs-id1172100556199"),
    ),
    (
        "solenoid-field",
        "openstax:university-physics-volume-2:m58466",
        "fs-id1166166975561",
        Of::Term("fs-id1166167375969"),
    ),
    ("spacetime-interval", "openstax:university-physics-volume-3:m58568", "fs-id1167793549811", Of::Item(2623005)),
    (
        "thermal-expansion",
        "openstax:university-physics-volume-2:m58386",
        "fs-id1170902865876",
        Of::Term("fs-id1170902747066"),
    ),
    (
        "transformer",
        "openstax:university-physics-volume-2:m58494",
        "fs-id1172102001994",
        Of::Term("fs-id1172102136494"),
    ),
    (
        "newton-gravitation",
        "openstax:university-physics-volume-1:m58345",
        "fs-id1168327894017",
        Of::Term("fs-id1168328193986"),
    ),
    ("intensity", "openstax:university-physics-volume-1:m58371", "fs-id1165037078307", Of::Term("fs-id1165036792557")),
    ("wave-speed", "openstax:university-physics-volume-1:m58368", "fs-id1165037219904", Of::Term("fs-id1165038030038")),
    ("mean-free-path", "openstax:university-physics-volume-2:m58392", "fs-id1172098606378", Of::Item(756307)),
    ("parallel-currents", "openstax:university-physics-volume-2:m58462", "fs-id1166168220766", Of::Item(2359410)),
    ("viscosity", "openstax:university-physics-volume-1:m58359", "fs-id1170960187113", Of::Item(128709)),
    ("constant-acceleration", "openstax:university-physics-volume-1:m58285", "fs-id1168329101865", Of::Item(376908)),
    ("speed-of-sound", "openstax:university-physics-volume-1:m58376", "fs-id1165038054145", Of::Item(124003)),
    ("refractive-index", "openstax:university-physics-volume-3:m58505", "fs-id1172098267414", Of::Item(174102)),
    (
        "equipartition",
        "openstax:university-physics-volume-2:m58393",
        "fs-id1172100959365",
        Of::Term("fs-id1172098284452"),
    ),
    ("thin-film", "openstax:university-physics-volume-3:m58540", "fs-id1170903085172", Of::Term("fs-id1170903096776")),
    ("newton-cooling", "enwiki:Newton's_law_of_cooling", "mwAq8", Of::Item(2902868)),
    ("fick", "enwiki:Fick's_laws_of_diffusion", "mwSw", Of::Item(856634)),
    ("torricelli", "enwiki:Torricelli's_law", "mwGw", Of::Item(728969)),
    ("helmholtz-energy", "enwiki:Helmholtz_free_energy", "mwpg", Of::Item(865821)),
    ("partition-function", "enwiki:Partition_function_(statistical_mechanics)", "mwOw", Of::Item(230963)),
    ("einstein-diffusion", "enwiki:Einstein_relation_(kinetic_theory)", "mwJg", Of::Item(900855)),
    ("decay-chain", "enwiki:Bateman_equation", "mwwA", Of::Item(15473654)),
    ("q-value", "enwiki:Q_value_(nuclear_science)", "mwKQ", Of::Item(7265671)),
    ("rutherford-scattering", "enwiki:Rutherford_scattering_experiments", "mwAxI", Of::Item(841185)),
    ("quadratic-formula", "openstax:college-algebra-2e:m51256", "fs-id2440094", Of::Term("fs-id2841872")),
    ("cramers-rule", "openstax:college-algebra-2e:m49436", "fs-id1375892", Of::Term("fs-id1674058")),
    ("absolute-value", "openstax:college-algebra-2e:m51262", "fs-id1165135190749", Of::Item(120812)),
    ("exponential-notation", "openstax:college-algebra-2e:m51239", "fs-id1341215", Of::Term("fs-id2561704")),
    ("linear-equation", "openstax:college-algebra-2e:m51253", "fs-id2519610", Of::Term("fs-id2382163")),
    ("string-wave-speed", "enwiki:String_vibration", "mwLA", Of::Item(3252739)),
    ("surface-tension", "enwiki:Surface_tension", "mw_Q", Of::Item(170749)),
    ("atwood", "enwiki:Atwood_machine", "mwvw", Of::Item(758291)),
    ("acoustic-impedance", "enwiki:Acoustic_impedance", "mwCbI", Of::Item(975684)),
];
/// Conditions of the link between two items (either way): the source and words that pick its
/// sentence (the sentence itself is the quote), and the formula that holds under it, if one does.
const CONDITIONS: [(u64, u64, &str, &str, Option<&str>); 2] = [
    (751124, 383566, "enwiki:Nernst_equation", "permeable to only one ion", Some("nernst-membrane")),
    (751124, 383566, "enwiki:Nernst_equation", "permeable to more than one ion", None),
];

/// A stretch of a source before it is a [`Passage`].
pub struct Part {
    pub locator: String,
    pub title: String,
    pub blocks: Vec<Block>,
}

/// What a converter needs and what it reports: link targets and what it dropped.
#[derive(Default)]
pub struct Ctx {
    pub links: BTreeMap<String, ConceptId>,
    /// Redirect titles, and the words each concept may be linked by through one.
    pub redirects: BTreeSet<String>,
    pub names: BTreeMap<ConceptId, BTreeSet<String>>,
    pub dropped: BTreeMap<String, usize>,
}

impl Ctx {
    pub fn drop(&mut self, what: &str) {
        *self.dropped.entry(what.to_string()).or_default() += 1;
    }
    /// The concept a link to `title` worded `words` stands for. Through a
    /// redirect, only if the words name that concept.
    pub fn link(&self, title: &str, text: &[Inline]) -> Option<ConceptId> {
        let to = *self.links.get(title)?;
        let mut words = String::new();
        plain(text, &mut words);
        let named = !self.redirects.contains(title) || self.names.get(&to).is_some_and(|n| named(n, &words));
        named.then_some(to)
    }
}

/// Whether words are one of the names, or one of them with a plural `s`.
fn named(names: &BTreeSet<String>, words: &str) -> bool {
    let w = norm(words);
    names.contains(&w) || w.strip_suffix('s').is_some_and(|w| names.contains(w))
}

/// Appends source text, every run of white space as one blank.
pub fn push_text(out: &mut Vec<Inline>, t: &str) {
    if t.is_empty() {
        return;
    }
    let mut s = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.starts_with(char::is_whitespace) {
        s.insert(0, ' ');
    }
    if t.ends_with(char::is_whitespace) && s != " " {
        s.push(' ');
    }
    if let Some(Inline::Text(last)) = out.last_mut() {
        if last.ends_with(' ') && s.starts_with(' ') {
            s.remove(0);
        }
        last.push_str(&s);
    } else {
        out.push(Inline::Text(s));
    }
}

/// A run of inlines trimmed at both ends, or nothing if it holds no words.
pub fn finish(mut run: Vec<Inline>) -> Option<Vec<Inline>> {
    if let Some(Inline::Text(t)) = run.first_mut() {
        *t = t.trim_start().to_string();
    }
    if let Some(Inline::Text(t)) = run.last_mut() {
        *t = t.trim_end().to_string();
    }
    run.retain(|i| !matches!(i, Inline::Text(t) if t.is_empty()));
    let mut text = String::new();
    plain(&run, &mut text);
    let math = run.iter().any(|i| matches!(i, Inline::Math(_)));
    (math || !text.trim().is_empty()).then_some(run)
}

#[derive(Debug, Default, Deserialize)]
pub struct Crosswalk {
    #[serde(default, rename = "line")]
    pub lines: Vec<CrossLine>,
}

/// A line of `crosswalk.toml`: a term of a source meant as a pinned item.
#[derive(Clone, Debug, Deserialize)]
pub struct CrossLine {
    pub term: String,
    pub source: String,
    pub concept: String,
    pub evidence: String,
    pub proposed_by: String,
    #[serde(default)]
    pub approved_by: String,
}

impl Crosswalk {
    pub fn read(root: &Path) -> Result<Crosswalk> {
        match std::fs::read_to_string(root.join("crosswalk.toml")) {
            Ok(t) => toml::from_str(&t).map_err(|e| format!("crosswalk.toml: {e}")),
            // None is an empty crosswalk; one that cannot be read is not.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Crosswalk::default()),
            Err(e) => Err(format!("crosswalk.toml: {e}")),
        }
    }
}

/// What the build dropped from each source, for the report.
pub type Dropped = BTreeMap<String, BTreeMap<String, usize>>;

pub fn write(root: &Path) -> Result<()> {
    let (pack, dropped) = build(root)?;
    let bytes = pack.to_bytes().map_err(|e| e.to_string())?;
    let path = root.join(crate::PACK);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let p = &pack;
    let n = [p.sources.len(), p.passages.len(), p.concepts.len(), p.formulas.len(), p.edges.len(), p.constants.len()];
    println!("{}: {} bytes; sources, passages, concepts, formulas, edges, constants: {n:?}", crate::PACK, bytes.len());
    for (source, what) in &dropped {
        let list: Vec<String> = what.iter().map(|(w, n)| format!("{w} ×{n}")).collect();
        println!("dropped from {source}: {}", list.join(", "));
    }
    Ok(())
}

/// The value at a JSON pointer, or null.
pub fn at<'a>(v: &'a Value, path: &str) -> &'a Value {
    v.pointer(path).unwrap_or(&Value::Null)
}

fn qid(s: &str) -> Option<u64> {
    s.strip_prefix('Q')?.parse().ok()
}

/// A pinned Wikidata item.
struct Item<'a>(&'a Value);

impl<'a> Item<'a> {
    fn label(&self) -> String {
        let l = at(self.0, "/labels/en/value").as_str();
        l.unwrap_or_default().into()
    }
    fn aliases(&self) -> Vec<String> {
        let list = at(self.0, "/aliases/en").as_array();
        let list = list.map(|l| l.iter().filter_map(|a| at(a, "/value").as_str()));
        list.into_iter().flatten().map(str::to_string).collect()
    }
    fn claims(&self, prop: &str) -> Vec<&'a Value> {
        let list = at(self.0, &format!("/claims/{prop}")).as_array();
        let live = list.map(|l| l.iter().filter(|c| at(c, "/rank").as_str() != Some("deprecated")));
        live.into_iter().flatten().collect()
    }
    fn targets(&self, prop: &str) -> Vec<u64> {
        let ids = self.claims(prop).into_iter();
        ids.filter_map(|c| target(at(c, "/mainsnak"))).collect()
    }
}

/// The item a snak names.
fn target(snak: &Value) -> Option<u64> {
    qid(at(snak, "/datavalue/value/id").as_str()?)
}

fn referenced(claim: &Value) -> bool {
    at(claim, "/references").as_array().is_some_and(|r| !r.is_empty())
}

/// Everything the build reads, parsed once.
struct Corpus {
    lock: Lock,
    /// The items that are concepts; with them, those pinned only as ancestors.
    items: BTreeMap<u64, Value>,
    up: BTreeMap<u64, Value>,
    /// Property id (`P279`) to its pinned entity.
    props: BTreeMap<String, Value>,
    /// Link title to item, through redirects; the titles that are redirects.
    titles: BTreeMap<String, u64>,
    redirects: BTreeSet<String>,
    /// Source key to its parsed XML.
    docs: BTreeMap<String, El>,
    nist: String,
    /// An ENSDF dataset's identification record, by its source key.
    ensdf: BTreeMap<String, String>,
}

fn load(root: &Path) -> Result<Corpus> {
    let lock = Lock::read(root)?;
    let (mut items, mut up) = (BTreeMap::new(), BTreeMap::new());
    let mut props = BTreeMap::new();
    let mut docs = BTreeMap::new();
    let mut titles = BTreeMap::new();
    let mut redirects = BTreeSet::new();
    let mut nist = String::new();
    let mut ensdf = BTreeMap::new();
    for e in &lock.sources {
        let text = e.text(root)?;
        let fail = |why: String| format!("{}: {why}", e.key);
        if let Some(q) = e.key.strip_prefix("wikidata:") {
            let v: Value = serde_json::from_str(&text).map_err(|x| fail(x.to_string()))?;
            let item = at(&v, &format!("/entities/{q}")).clone();
            if at(&item, "/lastrevid").as_u64().map(|n| n.to_string()) != Some(e.revision.clone()) {
                return Err(fail("the file is not the pinned revision".into()));
            }
            if q.starts_with('P') {
                props.insert(q.to_string(), item);
            } else {
                let q = qid(q).ok_or_else(|| fail("bad QID".into()))?;
                if !e.ancestor {
                    items.insert(q, item.clone());
                }
                up.insert(q, item);
            }
        } else if e.key == LINK_MAP {
            let v: BTreeMap<String, Value> = serde_json::from_str(&text).map_err(|x| fail(x.to_string()))?;
            for (t, m) in v {
                if let Some(q) = at(&m, "/item").as_str().and_then(qid) {
                    if at(&m, "/target").as_str() != Some(t.as_str()) {
                        redirects.insert(t.clone());
                    }
                    titles.insert(t, q);
                }
            }
        } else if e.key.starts_with("openstax:") || e.key.starts_with("enwiki:") {
            docs.insert(e.key.clone(), xml::parse(&text).map_err(fail)?);
        } else if e.key == "nist:codata-2022" {
            nist = text;
        } else if e.key.starts_with("nndc:") {
            let id = text.lines().find(|l| l.contains(" DECAY")).ok_or_else(|| fail("no dataset record".into()))?;
            ensdf.insert(e.key.clone(), id.to_string());
        }
    }
    Ok(Corpus { lock, items, up, props, titles, redirects, docs, nist, ensdf })
}

/// `openstax:chemistry-2e:m68824` as (`chemistry-2e`, `m68824`).
fn module_of(key: &str) -> Option<(&str, &str)> {
    key.strip_prefix("openstax:")?.split_once(':')
}

/// The collection's chapter holding a module: (number, title). A chapter is
/// a subcollection that holds modules itself (a unit holds chapters).
fn chapter(collection: &El, module: &str) -> Option<(usize, String)> {
    let all = collection.descendants();
    fn holds(sub: &El) -> Option<Vec<&El>> {
        let content = sub.child("content");
        content.map(|c| c.elements().filter(|m| m.name == "module").collect())
    }
    let chapters = all.into_iter().filter(|s| s.name == "subcollection");
    let chapters = chapters.filter(|s| holds(s).is_some_and(|m| !m.is_empty()));
    chapters.enumerate().find_map(|(i, sub)| {
        let here = holds(sub)?.iter().any(|m| m.attr("document") == Some(module));
        here.then(|| (i + 1, sub.child("title").map(El::text).unwrap_or_default()))
    })
}

pub fn norm(s: &str) -> String {
    squeeze(&s.replace('’', "'")).to_lowercase()
}

/// A glossary term without a trailing symbol: `Faraday’s constant (F)` is
/// (`Faraday’s constant`, `F`).
fn term_symbol(term: &str) -> (&str, Option<&str>) {
    if let Some(open) = term.rfind(" (")
        && let Some(sym) = term.get(open + 2..).and_then(|s| s.strip_suffix(')'))
        && is_symbol(sym)
    {
        return (term.get(..open).unwrap_or(term), Some(sym));
    }
    (term, None)
}

/// A formula symbol is one letter, optionally with a subscript: `T`, `N_A`,
/// `N_{\mathrm{A}}`; never an expression such as `\log_a x`.
pub fn is_symbol(s: &str) -> bool {
    let (base, sub) = s.split_once('_').map_or((s, None), |(b, s)| (b, Some(s)));
    let mut chars = base.chars();
    let letter = chars.next().is_some_and(char::is_alphabetic) && chars.next().is_none();
    letter && sub.is_none_or(|s| !s.is_empty() && !s.contains(char::is_whitespace))
}

impl Corpus {
    /// A property's pinned English label.
    fn relation(&self, prop: &str) -> Result<String> {
        let label = self.props.get(prop).map(|v| Item(v).label()).filter(|l| !l.is_empty());
        label.ok_or_else(|| format!("property {prop}: not pinned, or no English label"))
    }
}

/// A claim of item `q` with object `obj` as its evidence: the subject's,
/// property's and object's pinned labels (`Nernst equation — subclass of —
/// equation`); for a formula's symbol, `in defining formula: E, symbol represents`.
fn statement(c: &Corpus, sid: SourceId, q: u64, cl: &Value, obj: u64) -> Result<Evidence> {
    let label = |q: u64| c.up.get(&q).map(|v| Item(v).label()).unwrap_or_default();
    let prop = at(cl, "/mainsnak/property").as_str().unwrap_or_default();
    let mut rel = c.relation(prop)?;
    if prop == IN_FORMULA {
        let sym = at(cl, "/mainsnak/datavalue/value").as_str().unwrap_or_default();
        rel = format!("{rel}: {sym}, {}", c.relation(REPRESENTS)?);
    }
    Ok(Evidence {
        source: sid,
        locator: at(cl, "/id").as_str().unwrap_or_default().to_string(),
        quote: format!("{} — {rel} — {}", label(q), label(obj)),
    })
}

/// The only pinned item whose English label is `name` (an alias never counts).
pub fn by_label(items: &BTreeMap<u64, Value>, name: &str) -> Option<u64> {
    let n = norm(name);
    let mut hits = items.iter().filter(|(_, v)| norm(&Item(v).label()) == n);
    match (hits.next(), hits.next()) {
        (Some((q, _)), None) => Some(*q),
        _ => None,
    }
}

/// The item a source's term means and on what basis: its unique label, else
/// a crosswalk line for it; `None` keeps it local.
pub fn identify(items: &BTreeMap<u64, Value>, cw: &Crosswalk, name: &str, source: &str) -> Option<(u64, Identity)> {
    if let Some(q) = by_label(items, name) {
        return Some((q, Identity::Label));
    }
    let l = cw.lines.iter().find(|l| norm(&l.term) == norm(name) && l.source == source)?;
    let q = qid(&l.concept).filter(|q| items.contains_key(q))?;
    Some((q, Identity::Crosswalk { proposed_by: l.proposed_by.clone(), approved_by: l.approved_by.clone() }))
}

type Edges = BTreeMap<(ConceptId, ConceptId, EdgeKind), Vec<(Evidence, bool)>>;

fn edge(edges: &mut Edges, from: ConceptId, to: ConceptId, kind: EdgeKind, ev: Evidence, refd: bool) {
    if from != to {
        let list = edges.entry((from, to, kind)).or_default();
        if !list.iter().any(|(e, _)| *e == ev) {
            list.push((ev, refd));
        }
    }
}

pub fn build(root: &Path) -> Result<(Pack, Dropped)> {
    let c = load(root)?;
    let crosswalk = Crosswalk::read(root)?;

    // Concepts: the pinned items, then each glossary term and chapter.
    let linked: BTreeSet<u64> = c.titles.values().copied().collect();
    let mut drafts: BTreeMap<ConceptKey, Concept> = BTreeMap::new();
    for (&q, v) in &c.items {
        let it = Item(v);
        let ids = IDS.iter().flat_map(|(p, ns)| {
            let found = it.claims(p).into_iter();
            found.filter_map(|cl| {
                let id = at(cl, "/mainsnak/datavalue/value").as_str()?;
                Some((ns.to_string(), id.to_string()))
            })
        });
        let concept = Concept {
            key: ConceptKey::Wikidata(q),
            label: it.label(),
            aliases: it.aliases(),
            kind: kind(&c.items, q, 0),
            field: Field::Unknown,
            field_evidence: Vec::new(),
            identity: match linked.contains(&q) {
                true => Identity::Sitelink,
                false => Identity::SharedId,
            },
            ids: ids.collect(),
        };
        drafts.insert(concept.key.clone(), concept);
    }
    // (module, definition id) -> concept; module -> (chapter concept, number, title).
    let mut glossary: BTreeMap<(String, String), ConceptKey> = BTreeMap::new();
    let mut chapters: BTreeMap<String, (ConceptKey, usize, String)> = BTreeMap::new();
    let mut resolve = |name: &str, source: &str, local: String, field: Field, kind| {
        let (key, identity) = match identify(&c.items, &crosswalk, name, source) {
            Some((q, basis)) => (ConceptKey::Wikidata(q), basis),
            None => (ConceptKey::Local(local), Identity::Local),
        };
        let d = drafts.entry(key.clone()).or_insert_with(|| Concept {
            key: key.clone(),
            label: name.to_string(),
            aliases: Vec::new(),
            kind,
            field,
            field_evidence: Vec::new(),
            identity: identity.clone(),
            ids: Vec::new(),
        });
        if d.field == Field::Unknown {
            d.field = field;
        }
        // A crosswalk is shown wherever the concept is; a label outranks a shared id.
        if matches!(identity, Identity::Crosswalk { .. }) || d.identity == Identity::SharedId {
            d.identity = identity;
        }
        key
    };
    for (key, doc) in &c.docs {
        let Some((book, module)) = module_of(key) else {
            continue;
        };
        let field = FIELDS.iter().find(|(b, _)| *b == book);
        let field = field.map_or(Field::Unknown, |(_, f)| *f);
        for (id, term, _) in cnxml::glossary(doc) {
            let local = format!("{key}#{id}");
            let k = resolve(term_symbol(&term).0, key, local, field, ConceptKind::Idea);
            glossary.insert((key.clone(), id), k);
        }
        let coll = format!("openstax:{book}");
        if let Some((n, title)) = c.docs.get(&coll).and_then(|d| chapter(d, module)) {
            let local = format!("{coll}#chapter-{n}");
            let k = resolve(&title, &coll, local, field, ConceptKind::Field);
            chapters.insert(key.clone(), (k, n, title));
        }
    }

    // Sources, in key order.
    let shown = c.lock.sources.iter();
    let shown = shown.filter(|e| !e.key.starts_with("licence:") && e.key != LINK_MAP);
    let mut sources: Vec<Source> = shown.map(|e| source(&c, e)).collect::<Result<_>>()?;
    sources.sort_by(|a, b| a.key.cmp(&b.key));
    let sid = |key: &str| -> Result<SourceId> {
        let i = sources.binary_search_by(|s| s.key.as_str().cmp(key));
        i.map(|i| SourceId(i as u32)).map_err(|_| format!("no source {key}"))
    };

    // A field no book gave: by the item's own statements, the chain as evidence.
    let taught = drafts.iter().filter_map(|(k, d)| match k {
        ConceptKey::Wikidata(q) if d.field != Field::Unknown => Some((*q, d.field)),
        _ => None,
    });
    let taught: BTreeMap<u64, Field> = taught.collect();
    for (k, d) in drafts.iter_mut() {
        let ConceptKey::Wikidata(q) = k else { continue };
        if d.field != Field::Unknown {
            continue;
        }
        let (field, chain) = walk(&c.up, &taught, *q)?;
        d.field = field;
        for (from, cl, to) in chain {
            if !c.up.contains_key(&to) {
                return Err(format!("Q{to}: gives {} its field, not pinned", d.label));
            }
            d.field_evidence.push(statement(&c, sid(&format!("wikidata:Q{from}"))?, from, cl, to)?);
        }
    }
    let concepts: Vec<Concept> = drafts.into_values().collect();
    let cid = |k: &ConceptKey| -> Option<ConceptId> {
        let i = concepts.binary_search_by(|x| x.key.cmp(k)).ok()?;
        Some(ConceptId(i as u32))
    };
    let wd = |q: u64| cid(&ConceptKey::Wikidata(q));

    // Passages.
    let mut ctx = Ctx::default();
    for (t, q) in &c.titles {
        if let Some(id) = wd(*q) {
            ctx.links.insert(t.clone(), id);
        }
    }
    // The words a link through a redirect may have: the concept's labels, and
    // the terms an article about it sets in bold.
    ctx.redirects = c.redirects.clone();
    let labels: BTreeMap<ConceptId, BTreeSet<String>> = (concepts.iter().enumerate())
        .map(|(i, con)| {
            (ConceptId(i as u32), std::iter::once(&con.label).chain(&con.aliases).map(|n| norm(n)).collect())
        })
        .collect();
    ctx.names = labels.clone();
    for doc in c.docs.iter().filter(|(k, _)| k.starts_with("enwiki:")).map(|(_, d)| d) {
        let Some(about) = c.titles.get(&wiki::title(doc)).and_then(|q| wd(*q)) else {
            continue;
        };
        for part in wiki::parts(doc, &mut Ctx::default())? {
            let m = marked(&part.blocks);
            let terms = m.strong.iter().filter_map(|(s, e)| m.text.get(*s..*e)).map(norm);
            ctx.names.entry(about).or_default().extend(terms);
        }
    }
    let mut dropped = Dropped::new();
    let mut shown_chapters = BTreeSet::new();
    let mut passages: Vec<Passage> = Vec::new();
    let mut add = |source: &str, part: Part, about: Vec<ConceptId>| -> Result<()> {
        let mut locator = part.locator.clone();
        let mut n = 1;
        while passages.iter().any(|p| p.key == format!("{source}#{locator}")) {
            n += 1;
            locator = format!("{}-{n}", part.locator);
        }
        passages.push(Passage {
            key: format!("{source}#{locator}"),
            locator,
            source: sid(source)?,
            title: part.title,
            about,
            blocks: part.blocks,
        });
        Ok(())
    };
    for (key, doc) in &c.docs {
        ctx.dropped.clear();
        if key.starts_with("enwiki:") {
            let about = c.titles.get(&wiki::title(doc)).and_then(|q| wd(*q));
            let about: Vec<ConceptId> = about.into_iter().collect();
            for part in wiki::parts(doc, &mut ctx).map_err(|e| format!("{key}: {e}"))? {
                add(key, part, about.clone())?;
            }
        } else if module_of(key).is_some() {
            let mut terms = BTreeMap::new();
            let mut defs = BTreeMap::new();
            for (id, term, _) in cnxml::glossary(doc) {
                if let Some(k) = glossary.get(&(key.clone(), id.clone())).and_then(cid) {
                    terms.insert(norm(term_symbol(&term).0), k);
                    defs.insert(id, k);
                }
            }
            for part in cnxml::parts(doc, &mut ctx).map_err(|e| format!("{key}: {e}"))? {
                let about = match defs.get(&part.locator) {
                    Some(id) => vec![*id],
                    None => terms_in(&part.blocks, &terms),
                };
                add(key, part, about)?;
            }
            if let Some((k, n, title)) = chapters.get(key) {
                let coll = key.rsplit_once(':').map(|(c, _)| c).unwrap_or_default();
                let locator = format!("chapter-{n}");
                if shown_chapters.insert(format!("{coll}#{locator}")) {
                    let blocks = vec![Block::Heading { level: 1, text: vec![Inline::Text(title.clone())] }];
                    let part = Part { locator, title: String::new(), blocks };
                    add(coll, part, cid(k).into_iter().collect())?;
                }
            }
        }
        if !ctx.dropped.is_empty() {
            dropped.insert(key.clone(), std::mem::take(&mut ctx.dropped));
        }
    }
    passages.sort_by(|a, b| a.key.cmp(&b.key));

    // Edges, each with its evidence and whether that is a referenced statement.
    let mut edges = Edges::new();
    for (&q, v) in &c.items {
        let (it, Some(from)) = (Item(v), wd(q)) else {
            continue;
        };
        let s = sid(&format!("wikidata:Q{q}"))?;
        for prop in ONTOLOGY.iter().chain(&[DIFFERENT]) {
            let kind = match *prop == DIFFERENT {
                true => EdgeKind::Negative,
                false => EdgeKind::Ontology { relation: c.relation(prop)? },
            };
            for cl in it.claims(prop) {
                let Some((t, to)) = target(at(cl, "/mainsnak")).and_then(|t| Some((t, wd(t)?))) else {
                    continue;
                };
                let ev = statement(&c, s, q, cl, t)?;
                edge(&mut edges, from, to, kind.clone(), ev, referenced(cl));
            }
        }
        for (_, t, cl) in symbols(&it) {
            if let Some(to) = wd(t) {
                let ev = statement(&c, s, q, cl, t)?;
                edge(&mut edges, from, to, EdgeKind::FormulaSymbol, ev, referenced(cl));
            }
        }
    }
    // Authored links: the sentence each body link stands in; for words that
    // are not the concept's label, the sentence that sets them in bold.
    for p in passages.iter().filter(|p| p.key.starts_with("enwiki:")) {
        let Some(&from) = p.about.first() else {
            continue;
        };
        for (to, words, quote) in link_sentences(&p.blocks) {
            let ev = Evidence { source: p.source, locator: p.locator.clone(), quote };
            edge(&mut edges, from, to, EdgeKind::AuthoredLink, ev, false);
            let w = norm(&words);
            if labels.get(&to).is_some_and(|l| named(l, &w)) || !ctx.names.get(&to).is_some_and(|b| b.contains(&w)) {
                continue;
            }
            let about = passages.iter().filter(|d| d.about.contains(&to));
            let defined = about.filter_map(|d| Some((d, marked(&d.blocks).bold_sentence(&w)?))).next();
            if let Some((d, quote)) = defined {
                let ev = Evidence { source: d.source, locator: d.locator.clone(), quote };
                edge(&mut edges, from, to, EdgeKind::AuthoredLink, ev, false);
            }
        }
    }
    // Taught in: glossary term, its module, the module's chapter.
    for ((module, id), k) in &glossary {
        let Some((ck, n, title)) = chapters.get(module) else {
            continue;
        };
        let gp = passages.iter().find(|p| p.key == format!("{module}#{id}"));
        let (Some(from), Some(to), Some(gp)) = (cid(k), cid(ck), gp) else {
            continue;
        };
        // The whole entry, term and meaning, as the passage prints it.
        let term = squeeze(&gp.plain());
        let coll = module.rsplit_once(':').map(|(c, _)| c).unwrap_or_default();
        let ev = Evidence { source: gp.source, locator: id.clone(), quote: term };
        edge(&mut edges, from, to, EdgeKind::TaughtIn, ev, false);
        let ev = Evidence { source: sid(coll)?, locator: format!("chapter-{n}"), quote: title.clone() };
        edge(&mut edges, from, to, EdgeKind::TaughtIn, ev, false);
    }

    // Formulas, their symbols and the operations they apply.
    let mut formulas = Vec::new();
    for &(key, source, element, of) in FORMULAS {
        let s = sid(source)?;
        let doc = c.docs.get(source).ok_or_else(|| format!("{key}: no {source}"))?;
        let all = doc.descendants();
        let el = all.iter().find(|e| e.attr("id") == Some(element));
        let el = el.ok_or_else(|| format!("{key}: no element {element} in {source}"))?;
        // The element's own math, or the first inside it (a list's first item).
        let inside = std::iter::once(*el).chain(el.descendants());
        let m = inside.into_iter().find(|m| m.is_math());
        let equation = math::equation(m.ok_or_else(|| format!("{key}: {element} is no equation"))?)?;
        let prints = |p: &Passage| {
            p.source == s
                && p.blocks.iter().any(|b| match b {
                    Block::Equation(e) => *e == equation,
                    // A display equation the source set inside its sentence.
                    Block::Paragraph(run) => run.iter().any(|i| matches!(i, Inline::Math(e) if *e == equation)),
                    // A display equation the source set in an item of a list.
                    Block::List { items, .. } => {
                        items.iter().flatten().any(|i| matches!(i, Inline::Math(e) if *e == equation))
                    }
                    _ => false,
                })
        };
        let (pi, passage) = passages
            .iter()
            .enumerate()
            .find(|(_, p)| prints(p))
            .ok_or_else(|| format!("{key}: no passage prints {element}"))?;
        let concept = match of {
            Of::Item(law) => wd(law).ok_or_else(|| format!("{key}: Q{law} is not pinned"))?,
            Of::Term(id) => {
                let term = glossary.get(&(source.to_string(), id.to_string())).and_then(cid);
                term.ok_or_else(|| format!("{key}: no glossary term {id} in {source}"))?
            }
        };
        let mut names = Vec::new();
        math::leaves(&equation.math, &mut names);
        // Symbols: Wikidata's P7235 with P9758, and glossary terms that name one.
        let mut found = Found::new();
        let letters = equation.math.letters();
        let at = |sym: &str| letters.iter().find(|l| unspaced(l) == unspaced(sym)).cloned();
        if let Of::Item(law) = of
            && let Some(v) = c.items.get(&law)
        {
            let ws = sid(&format!("wikidata:Q{law}"))?;
            for (sym, t, cl) in symbols(&Item(v)) {
                if let (Some(to), Some(sym)) = (wd(t), at(&sym)) {
                    let ev = statement(&c, ws, law, cl, t)?;
                    claim(&mut found, sym, to, ev);
                }
            }
        }
        for (id, term, _) in cnxml::glossary(doc) {
            let (_, Some(sym)) = term_symbol(&term) else {
                continue;
            };
            let to = glossary.get(&(source.to_string(), id.clone())).and_then(cid);
            let Some(to) = to.filter(|_| names.contains(&sym)) else {
                continue;
            };
            let ev = Evidence { source: s, locator: id, quote: term.clone() };
            edge(&mut edges, concept, to, EdgeKind::FormulaSymbol, ev.clone(), false);
            claim(&mut found, sym.to_string(), to, ev);
        }
        // Legends: the source's own sentence after the equation saying what a letter is.
        for (sym, to, ev) in legend_symbols(passage, &equation, &concepts) {
            let Some(sym) = at(&sym) else { continue };
            if let std::collections::btree_map::Entry::Vacant(slot) = found.entry(sym) {
                edge(&mut edges, concept, to, EdgeKind::FormulaSymbol, ev.clone(), false);
                slot.insert((to, vec![ev]));
            }
        }
        // The passage's own words for a letter, where the legend reader does not take them.
        for &(_, letter, words, q) in LETTER_WORDS.iter().filter(|(k, ..)| *k == key) {
            // The law card's letter; a vector's letter (a with its arrow) is read by its base.
            let base = letter.split('_').next().unwrap_or(letter);
            let sym = at(letter).or_else(|| names.contains(&base).then(|| letter.to_string()));
            let sym = sym.ok_or_else(|| format!("{key}: the equation has no letter {letter}"))?;
            if found.contains_key(&sym) {
                continue;
            }
            let to = wd(q).ok_or_else(|| format!("{key}: Q{q} (for {letter}) is not pinned"))?;
            // The passage that prints the equation first, then the others of its module.
            let same = passages.iter().filter(|p| p.source == passage.source);
            let said = std::iter::once(passage).chain(same).find_map(|p| {
                let m = marked(&p.blocks);
                m.sentences().into_iter().find_map(|(a, b)| {
                    let t = m.text.get(a..b)?;
                    t.to_lowercase().contains(&words.to_lowercase()).then(|| (p, squeeze(t)))
                })
            });
            let (p, sentence) = said.ok_or_else(|| format!("{key}: no sentence of its module says {words:?}"))?;
            let ev = Evidence { source: p.source, locator: p.locator.clone(), quote: sentence };
            edge(&mut edges, concept, to, EdgeKind::FormulaSymbol, ev.clone(), false);
            found.insert(sym, (to, vec![ev]));
        }
        // Defining formulas: a quantity or a constant whose item is defined by this same
        // equation is what its left letter stands for, where one item alone is.
        let mut defined: BTreeMap<String, Vec<(ConceptId, Evidence)>> = BTreeMap::new();
        for (&q, v) in &c.items {
            let Some(to) = wd(q) else { continue };
            let kind = concepts.get(to.0 as usize).map(|c| c.kind);
            if !matches!(kind, Some(ConceptKind::Quantity | ConceptKind::Constant)) {
                continue;
            }
            for cl in Item(v).claims(DEFINING) {
                let tex = at_str(cl, "/mainsnak/datavalue/value");
                let Some(sym) = defines(&tex, &equation.math) else { continue };
                let ws = sid(&format!("wikidata:Q{q}"))?;
                let label = Item(v).label();
                let ev = Evidence {
                    source: ws,
                    locator: at_str(cl, "/id"),
                    quote: format!("{label} — {} — {tex}", c.relation(DEFINING)?),
                };
                defined.entry(sym).or_default().push((to, ev));
            }
        }
        for (sym, list) in defined {
            let mut items: Vec<ConceptId> = list.iter().map(|(to, _)| *to).collect();
            items.sort();
            items.dedup();
            if let ([to], false) = (items.as_slice(), found.contains_key(&sym)) {
                found.insert(sym, (*to, list.into_iter().map(|(_, ev)| ev).collect()));
            }
        }
        for (op, q) in OPERATIONS {
            if let Some(to) = wd(q).filter(|_| names.contains(&op)) {
                let ev = Evidence { source: s, locator: passage.locator.clone(), quote: equation.plain.clone() };
                edge(&mut edges, concept, to, EdgeKind::UsesOperation, ev, false);
            }
        }
        let symbols = found.into_iter();
        let symbols = symbols.map(|(symbol, (concept, evidence))| Symbol { symbol, concept, evidence });
        formulas.push(Formula {
            key: key.to_string(),
            concept,
            passage: PassageId(pi as u32),
            equation,
            conditions: Vec::new(),
            symbols: symbols.collect(),
            model: crate::model::model(key).map(|m| m.key.to_string()),
        });
    }

    formulas.sort_by(|a, b| a.key.cmp(&b.key));

    // Conditions: each the sentence of the pinned text that holds the words.
    let mut conditions: BTreeMap<(ConceptId, ConceptId), Vec<Evidence>> = BTreeMap::new();
    for (a, b, source, words, formula) in CONDITIONS {
        let s = sid(source)?;
        let found = passages.iter().filter(|p| p.source == s).find_map(|p| {
            let m = marked(&p.blocks);
            Some(Evidence { source: s, locator: p.locator.clone(), quote: m.sentence(m.text.find(words)?)? })
        });
        let ev = found.ok_or_else(|| format!("condition: no sentence in {source} says {words:?}"))?;
        if let Some(f) = formulas.iter_mut().find(|f| Some(f.key.as_str()) == formula) {
            f.conditions.push(ev.clone());
        }
        if let (Some(a), Some(b)) = (wd(a), wd(b)) {
            conditions.entry((a, b)).or_default().push(ev);
        }
    }
    let mut out_edges = Vec::new();
    for ((from, to, kind), list) in edges {
        let families: BTreeSet<&str> = list
            .iter()
            .filter_map(|(e, _)| sources.get(e.source.0 as usize))
            .map(|s| s.key.split(':').next().unwrap_or_default())
            .collect();
        let attested = families.len() >= 2 || list.iter().any(|(_, r)| *r);
        let cond = conditions.get(&(from, to)).or_else(|| conditions.get(&(to, from)));
        let link = kind == EdgeKind::AuthoredLink;
        out_edges.push(Edge {
            from,
            to,
            kind,
            conditions: cond.filter(|_| link).cloned().unwrap_or_default(),
            evidence: list.into_iter().map(|(e, _)| e).collect(),
            status: if attested { Status::Attested } else { Status::SingleSource },
        });
    }
    for (a, b) in conditions.keys() {
        let stands = out_edges
            .iter()
            .any(|e| e.kind == EdgeKind::AuthoredLink && [(*a, *b), (*b, *a)].contains(&(e.from, e.to)));
        if !stands {
            return Err("a condition has no link between its two concepts".into());
        }
    }

    // Constants: every constant concept, from the CODATA table.
    let mut constants = Vec::new();
    let nist = sid("nist:codata-2022")?;
    let table = codata(&c.nist);
    for (i, con) in concepts.iter().enumerate() {
        if con.kind != ConceptKind::Constant {
            continue;
        }
        let names: Vec<String> = std::iter::once(&con.label).chain(&con.aliases).map(|n| norm(n)).collect();
        let row = table.iter().find(|r| names.contains(&norm(&r.0)));
        let (name, printed, exact, unit) =
            row.cloned().ok_or_else(|| format!("constant {}: not in the CODATA table", con.label))?;
        let digits: String = printed.replace("...", "").split_whitespace().collect();
        let value: f64 = digits.parse().map_err(|_| format!("constant {name}: value {printed:?}"))?;
        constants.push(Constant { concept: ConceptId(i as u32), name, value, printed, unit, exact, source: nist });
    }

    let pack = Pack { sources, passages, concepts, formulas, edges: out_edges, constants };
    pack.check().map_err(|e| e.to_string())?;
    Ok((pack, dropped))
}

fn at_str(v: &Value, path: &str) -> String {
    at(v, path).as_str().unwrap_or_default().to_string()
}

/// A name without its spaces, braces and underscores: `E_a`, `Ea` and `E_{a}` alike.
fn unspaced(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace() && !matches!(c, '_' | '{' | '}')).collect()
}

/// What the source's legend says the letters of `equation` are: in the sentences after the
/// equation in the passage that prints it, each clause "X is (the) words" (after "where" or
/// "In this equation,") whose words begin with the label or another name of exactly one
/// concept (a Wikidata item before a source's own term; a quantity, a constant, or a term of
/// two words or more). Each with the sentence as its evidence.
pub(crate) fn legend_symbols(
    p: &Passage,
    equation: &Equation,
    concepts: &[Concept],
) -> Vec<(String, ConceptId, Evidence)> {
    let m = marked(&p.blocks);
    let Some(start) = m.text.find(&equation.plain) else {
        return Vec::new();
    };
    let from = start + equation.plain.len();
    let names = |c: &Concept| -> Vec<String> {
        let label = term_symbol(&c.label).0.to_string();
        std::iter::once(label).chain(c.aliases.iter().cloned()).map(|n| norm(&n)).collect()
    };
    let fit = |c: &Concept| {
        matches!(c.kind, ConceptKind::Quantity | ConceptKind::Constant)
            || (c.kind == ConceptKind::Idea && term_symbol(&c.label).0.split_whitespace().count() >= 2)
    };
    let concept_of = |words: &str| -> Option<ConceptId> {
        let w: Vec<&str> = words.split_whitespace().collect();
        (1..=w.len().min(8)).rev().find_map(|n| {
            let want = norm(&w.get(..n)?.join(" "));
            let hits: Vec<(usize, &Concept)> =
                concepts.iter().enumerate().filter(|(_, c)| fit(c) && names(c).contains(&want)).collect();
            let items: Vec<&(usize, &Concept)> =
                hits.iter().filter(|(_, c)| matches!(c.key, ConceptKey::Wikidata(_))).collect();
            match (items.as_slice(), hits.as_slice()) {
                ([one], _) => Some(ConceptId(one.0 as u32)),
                ([], [one]) => Some(ConceptId(one.0 as u32)),
                _ => None,
            }
        })
    };
    let mut out = Vec::new();
    // The first three sentences that begin after the equation, in order, each once.
    let after: Vec<(usize, usize)> = m.sentences().into_iter().filter(|(s, _)| *s >= from).take(3).collect();
    for (s, e) in after {
        let Some(sentence) = m.text.get(s..e).map(squeeze) else { continue };
        let lead = ["where ", "in which ", "In this equation, ", "Here, ", "and "];
        let mut body = sentence.as_str();
        for l in lead {
            body = body.strip_prefix(l).unwrap_or(body);
        }
        for clause in body.split([',', ';']) {
            let clause = clause.trim().trim_start_matches("and ").trim();
            let Some((left, right)) = clause.split_once(" is ") else { continue };
            let right = right.trim();
            let right =
                ["the ", "a ", "an ", "its ", "their "].iter().fold(right, |r, a| r.strip_prefix(a).unwrap_or(r));
            let right = right.split(['(', '.']).next().unwrap_or(right);
            if let Some(to) = concept_of(right) {
                let ev = Evidence { source: p.source, locator: p.locator.clone(), quote: sentence.clone() };
                out.push((left.trim().to_string(), to, ev));
            }
        }
    }
    out
}

/// The letter a Wikidata defining formula (TeX) defines in `math`, when the two are the same
/// equation: its left side and its first right side, read as the same tokens in the same order
/// (letters with their subscripts, numbers, operators, fractions, powers, roots and brackets
/// kept); the letter is its left side, alone, and a letter of `math`.
pub(crate) fn defines(tex: &str, math: &Math) -> Option<String> {
    let theirs = tex_shape(tex)?;
    let ours = math_shape(math);
    let first = |t: &[Shape]| -> Option<(Vec<Shape>, Vec<Shape>)> {
        let mut sides = t.split(|x| *x == Shape::Op("=".into()));
        let (l, r) = (sides.next()?, sides.next()?);
        let mut r = r.to_vec();
        while matches!(r.last(), Some(Shape::Op(o)) if o == "." || o == ",") {
            r.pop();
        }
        Some((l.to_vec(), r))
    };
    let (tl, tr) = first(&theirs)?;
    let (ol, or) = first(&ours)?;
    let [Shape::Letter(sym)] = tl.as_slice() else { return None };
    let named = math.letters().iter().any(|l| unspaced(l) == unspaced(sym));
    (tl == ol && tr == or && !tr.is_empty() && named).then(|| sym.clone())
}

/// A token of an equation's shape, the same read from TeX or from a pinned tree.
#[derive(Clone, Debug, PartialEq)]
enum Shape {
    /// A letter with its subscript, as `E_cell`.
    Letter(String),
    Number(String),
    /// An operator or a function's name: `=`, `+`, `-`, `/`, `(`, `ln`.
    Op(String),
    /// A bracket's words, as `[K+]_o`.
    Bracket(String),
    /// The start, middle and end of a fraction; the start and end of a power and of a root;
    /// the start of a power's or a subscript's base of more than one token, not in brackets
    /// (`{ab}^2`, not `ab^2`), ended by `Done`.
    Base,
    Over,
    Under,
    Done,
    Power,
    Root,
}

/// A subscript's words: its letters, digits and signs, without braces, spaces or `\mathrm`.
fn sub_words(t: &str) -> String {
    let t = t.replace("\\mathrm", "").replace("\\text", "").replace("\\rm", "");
    t.chars().filter(|c| !c.is_whitespace() && !matches!(c, '{' | '}' | '\\')).collect()
}

/// An equation's shape from its TeX (none where it holds what is not read here).
fn tex_shape(tex: &str) -> Option<Vec<Shape>> {
    fn group(cs: &[char], at: &mut usize) -> Option<String> {
        // A braced group, or one character, after `at`.
        while cs.get(*at).is_some_and(|c| c.is_whitespace()) {
            *at += 1;
        }
        if cs.get(*at) != Some(&'{') {
            let c = cs.get(*at)?;
            *at += 1;
            return Some(c.to_string());
        }
        let (mut depth, start) = (0, *at + 1);
        while let Some(c) = cs.get(*at) {
            depth += i32::from(*c == '{') - i32::from(*c == '}');
            *at += 1;
            if depth == 0 {
                return Some(cs.get(start..*at - 1)?.iter().collect());
            }
        }
        None
    }
    fn walk(cs: &[char], out: &mut Vec<Shape>) -> Option<()> {
        let mut at = 0;
        while let Some(&c) = cs.get(at) {
            at += 1;
            match c {
                c if c.is_whitespace() => {}
                '\\' => {
                    let mut name = String::new();
                    while let Some(c) = cs.get(at).filter(|c| c.is_alphabetic()) {
                        name.push(*c);
                        at += 1;
                    }
                    if name.is_empty() {
                        // `\,`, `\;`: a space.
                        at += 1;
                        continue;
                    }
                    match name.as_str() {
                        "frac" => {
                            let (a, b) = (group(cs, &mut at)?, group(cs, &mut at)?);
                            out.push(Shape::Over);
                            walk(&a.chars().collect::<Vec<_>>(), out)?;
                            out.push(Shape::Under);
                            walk(&b.chars().collect::<Vec<_>>(), out)?;
                            out.push(Shape::Done);
                        }
                        "sqrt" => {
                            let a = group(cs, &mut at)?;
                            out.push(Shape::Root);
                            walk(&a.chars().collect::<Vec<_>>(), out)?;
                            out.push(Shape::Done);
                        }
                        "mathrm" | "text" | "rm" | "mathit" => {
                            let a = group(cs, &mut at)?;
                            walk(&a.chars().collect::<Vec<_>>(), out)?;
                        }
                        "left" | "right" | "cdot" | "times" => {}
                        "ln" | "log" | "exp" | "sin" | "cos" | "tan" => out.push(Shape::Op(name)),
                        _ => out.push(Shape::Letter(greek(&name)?.to_owned())),
                    }
                }
                '{' => {
                    // A braced group: where it is the base of a power, the group is kept.
                    at -= 1;
                    let inner = group(cs, &mut at)?;
                    let start = out.len();
                    walk(&inner.chars().collect::<Vec<_>>(), out)?;
                    let next = cs.get(at..).and_then(|r| r.iter().find(|c| !c.is_whitespace()));
                    if !one_operand(out.get(start..)?) {
                        match next {
                            Some('^') => {
                                out.insert(start, Shape::Base);
                                out.push(Shape::Done);
                            }
                            Some('_') => return None,
                            _ => {}
                        }
                    }
                }
                '}' => {}
                '_' => {
                    let sub = sub_words(&group(cs, &mut at)?);
                    match out.last_mut() {
                        Some(Shape::Letter(l) | Shape::Bracket(l)) => *l = format!("{l}_{sub}"),
                        Some(Shape::Op(o)) if o == "log" => *o = format!("log_{sub}"),
                        _ => return None,
                    }
                }
                '^' => {
                    let a = group(cs, &mut at)?;
                    out.push(Shape::Power);
                    walk(&a.chars().collect::<Vec<_>>(), out)?;
                    out.push(Shape::Done);
                }
                '[' => {
                    let mut words = String::new();
                    let mut depth = 1;
                    while let Some(&c) = cs.get(at) {
                        at += 1;
                        depth += i32::from(c == '[') - i32::from(c == ']');
                        if depth == 0 {
                            break;
                        }
                        words.push(c);
                    }
                    out.push(Shape::Bracket(format!("[{}]", sub_words(&words))));
                }
                c if c.is_alphabetic() => out.push(Shape::Letter(c.to_string())),
                c if c.is_ascii_digit() || c == '.' && cs.get(at).is_some_and(char::is_ascii_digit) => {
                    let mut n = c.to_string();
                    while let Some(c) = cs.get(at).filter(|c| c.is_ascii_digit() || **c == '.') {
                        n.push(*c);
                        at += 1;
                    }
                    out.push(Shape::Number(n));
                }
                '−' => out.push(Shape::Op("-".into())),
                c => out.push(Shape::Op(c.to_string())),
            }
        }
        Some(())
    }
    let mut out = Vec::new();
    walk(&tex.chars().collect::<Vec<_>>(), &mut out)?;
    Some(out)
}

/// Whether tokens are one operand as written: one token, or one pair of brackets round the rest.
fn one_operand(t: &[Shape]) -> bool {
    let op = |s: Option<&Shape>, o: &str| matches!(s, Some(Shape::Op(x)) if x == o);
    t.len() <= 1 || (op(t.first(), "(") && op(t.last(), ")")) || (op(t.first(), "|") && op(t.last(), "|"))
}

/// A pinned equation's shape, read as [`tex_shape`] reads TeX.
fn math_shape(m: &Math) -> Vec<Shape> {
    fn flat(m: &Math) -> String {
        match m {
            Math::Row(v) => v.iter().map(flat).collect(),
            Math::Ident(t) | Math::Number(t) | Math::Text(t) | Math::Operator(t) => t.clone(),
            Math::Sub { base, sub } => format!("{}_{}", flat(base), flat(sub)),
            _ => String::new(),
        }
    }
    fn walk(m: &Math, out: &mut Vec<Shape>, bracket: &mut Option<String>) {
        if let Some(words) = bracket {
            // Inside a bracket, its words until it closes.
            match m {
                Math::Operator(o) if o.trim() == "]" => {
                    out.push(Shape::Bracket(format!("[{}]", sub_words(words))));
                    *bracket = None;
                }
                Math::Row(v) => v.iter().for_each(|x| walk(x, out, bracket)),
                _ => words.push_str(&flat(m)),
            }
            return;
        }
        match m {
            Math::Row(v) => v.iter().for_each(|x| walk(x, out, bracket)),
            Math::Operator(o) | Math::Text(o) => match o.trim() {
                "" | "\u{2061}" | "⋅" | "·" | "×" => {}
                "[" => *bracket = Some(String::new()),
                "−" | "-" => out.push(Shape::Op("-".into())),
                "ln" | "log" | "exp" | "sin" | "cos" | "tan" => out.push(Shape::Op(o.trim().into())),
                t if t.chars().count() == 1 && t.chars().all(char::is_alphabetic) => out.push(Shape::Letter(t.into())),
                t => out.push(Shape::Op(t.into())),
            },
            Math::Ident(t) => match t.trim() {
                "ln" | "log" | "exp" | "sin" | "cos" | "tan" => out.push(Shape::Op(t.trim().into())),
                t => t.chars().for_each(|c| out.push(Shape::Letter(c.to_string()))),
            },
            Math::Number(n) => out.push(Shape::Number(n.trim().into())),
            Math::Space(_) => {}
            Math::Fraction { over, under } => {
                out.push(Shape::Over);
                walk(over, out, bracket);
                out.push(Shape::Under);
                walk(under, out, bracket);
                out.push(Shape::Done);
            }
            Math::Root { index: None, body } => {
                out.push(Shape::Root);
                walk(body, out, bracket);
                out.push(Shape::Done);
            }
            Math::Sup { base, sup } => {
                let start = out.len();
                walk(base, out, bracket);
                if !out.get(start..).is_some_and(one_operand) {
                    out.insert(start, Shape::Base);
                    out.push(Shape::Done);
                }
                out.push(Shape::Power);
                walk(sup, out, bracket);
                out.push(Shape::Done);
            }
            Math::Sub { base, sub } => {
                let start = out.len();
                walk(base, out, bracket);
                let sub = sub_words(&flat(sub));
                if !out.get(start..).is_some_and(one_operand) {
                    // A grouped base's subscript: kept apart, as TeX's is never read.
                    out.insert(start, Shape::Base);
                    out.push(Shape::Done);
                    out.push(Shape::Op(format!("_{sub}")));
                    return;
                }
                match out.last_mut() {
                    Some(Shape::Letter(l) | Shape::Bracket(l)) => *l = format!("{l}_{sub}"),
                    Some(Shape::Op(o)) if o == "log" => *o = format!("log_{sub}"),
                    _ => out.push(Shape::Op(format!("_{sub}"))),
                }
            }
            // What is not read here never matches TeX's shape.
            _ => out.push(Shape::Op(format!("{m:?}"))),
        }
    }
    let mut out = Vec::new();
    walk(m, &mut out, &mut None);
    out
}

/// An item's P7235 statements as (symbol, the item P9758 says it stands for, statement).
fn symbols<'a>(it: &Item<'a>) -> Vec<(String, u64, &'a Value)> {
    let mut out = Vec::new();
    for cl in it.claims(IN_FORMULA) {
        let tex = at(cl, "/mainsnak/datavalue/value").as_str().unwrap_or_default();
        let Some(sym) = tex_letter(tex).filter(|s| is_symbol(s)) else {
            continue;
        };
        let quals = at(cl, &format!("/qualifiers/{REPRESENTS}")).as_array();
        for t in quals.into_iter().flatten().filter_map(target) {
            out.push((sym.clone(), t, cl));
        }
    }
    out
}

/// The symbols of a pinned equation, each the concept it stands for and the evidence that says
/// so.
pub(crate) type Found = BTreeMap<String, (ConceptId, Vec<Evidence>)>;

/// Evidence that `sym` stands for `to`, added to what was found where `to` is the concept
/// first found for it (evidence of another is no evidence for that one).
pub(crate) fn claim(found: &mut Found, sym: String, to: ConceptId, ev: Evidence) {
    let entry = found.entry(sym).or_insert((to, Vec::new()));
    if entry.0 == to {
        entry.1.push(ev);
    }
}

/// The Greek letters by their TeX names, as TeX prints them (`\phi` ϕ, `\varphi` φ).
const GREEK: [(&str, &str); 37] = [
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "δ"),
    ("epsilon", "ε"),
    ("varepsilon", "ε"),
    ("zeta", "ζ"),
    ("eta", "η"),
    ("theta", "θ"),
    ("vartheta", "θ"),
    ("iota", "ι"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("mu", "μ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("pi", "π"),
    ("rho", "ρ"),
    ("sigma", "σ"),
    ("tau", "τ"),
    ("upsilon", "υ"),
    ("phi", "ϕ"),
    ("varphi", "φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("omega", "ω"),
    ("Gamma", "Γ"),
    ("Delta", "Δ"),
    ("Theta", "Θ"),
    ("Lambda", "Λ"),
    ("Xi", "Ξ"),
    ("Pi", "Π"),
    ("Sigma", "Σ"),
    ("Phi", "Φ"),
    ("Psi", "Ψ"),
    ("Omega", "Ω"),
    ("ell", "ℓ"),
];

/// A Greek letter from its TeX name.
fn greek(name: &str) -> Option<&'static str> {
    GREEK.iter().find(|(n, _)| *n == name).map(|(_, g)| *g)
}

/// A letter as Wikidata writes it in TeX, as the law card names it: `\boldsymbol{F}` is F,
/// `\lambda` is λ, `v_{0}` is v_0, `\mathbf{E}_\text{f}` is E_f. None for what is no plain
/// letter (`\Delta l`, `\hat{n}`, `\bar{v}`: another quantity than the letter's).
pub fn tex_letter(tex: &str) -> Option<String> {
    // Wrappers that only set the letter's face.
    const FACE: [&str; 7] = ["boldsymbol", "mathbf", "vec", "mathrm", "mathit", "text", "underline"];
    let mut out = String::new();
    let mut rest = tex.trim();
    while let Some(c) = rest.chars().next() {
        if c == '\\' {
            let name: String = rest.chars().skip(1).take_while(char::is_ascii_alphabetic).collect();
            rest = rest.get(1 + name.len()..).unwrap_or_default();
            if let Some(g) = greek(&name) {
                out.push_str(g);
            } else if !FACE.contains(&name.as_str()) {
                return None;
            }
        } else if matches!(c, '{' | '}' | ' ') {
            rest = rest.get(1..).unwrap_or_default();
        } else if c == '_' || c.is_alphanumeric() {
            out.push(c);
            rest = rest.get(c.len_utf8()..).unwrap_or_default();
        } else {
            return None;
        }
    }
    Some(out)
}

/// A chain of statements: each its subject, the claim and its object.
pub type Chain<'a> = Vec<(u64, &'a Value, u64)>;

/// An item's field by its own statements: `UP` followed through pinned items,
/// at most `STEPS` statements, to an item a book teaches (`taught`) or one of
/// `FIELD_OF`. The field reached in the fewest statements, with the first
/// chain that reaches it; two fields as near, or none, give `Unknown`. A class
/// of `KINDS` says what kind of thing an item is (an equation, a quantity), not
/// who studies it: it ends a walk if `FIELD_OF` names it and is never walked through.
pub fn walk<'a>(up: &'a BTreeMap<u64, Value>, taught: &BTreeMap<u64, Field>, q: u64) -> Result<(Field, Chain<'a>)> {
    let mut level: Vec<(u64, Chain)> = vec![(q, Vec::new())];
    let mut seen = BTreeSet::from([q]);
    for _ in 0..STEPS {
        let (mut found, mut next) = (Vec::new(), Vec::new());
        for (from, path) in &level {
            let it = up.get(from).map(Item).ok_or_else(|| format!("Q{from}: on Q{q}'s way to a field, not pinned"))?;
            for cl in UP.iter().flat_map(|p| it.claims(p)) {
                let Some(t) = target(at(cl, "/mainsnak")) else { continue };
                let path: Chain = path.iter().copied().chain([(*from, cl, t)]).collect();
                match taught.get(&t).or_else(|| FIELD_OF.iter().find(|(i, _)| *i == t).map(|(_, f)| f)) {
                    Some(f) => found.push((*f, path)),
                    None if KINDS.iter().all(|(k, _)| *k != t) && seen.insert(t) => next.push((t, path)),
                    None => {}
                }
            }
        }
        if let Some((f, path)) = found.first() {
            let one = found.iter().all(|(g, _)| g == f);
            return Ok(if one { (*f, path.clone()) } else { (Field::Unknown, Vec::new()) });
        }
        level = next;
    }
    Ok((Field::Unknown, Vec::new()))
}

/// An item's kind from its classes, following `subclass of` among pinned items.
fn kind(items: &BTreeMap<u64, Value>, q: u64, depth: u8) -> ConceptKind {
    let Some(it) = items.get(&q).map(Item) else {
        return ConceptKind::Idea;
    };
    let classes = it.targets("P31").into_iter().chain(it.targets("P279"));
    for c in classes {
        if let Some((_, k)) = KINDS.iter().find(|(k, _)| *k == c) {
            return *k;
        }
    }
    let up = it.targets("P279").into_iter().filter(|c| items.contains_key(c) && depth < 3);
    up.map(|c| kind(items, c, depth + 1)).find(|k| *k != ConceptKind::Idea).unwrap_or(ConceptKind::Idea)
}

fn source(c: &Corpus, e: &Entry) -> Result<Source> {
    let doc_title = |key: &str| -> String {
        let Some(d) = c.docs.get(key) else {
            return String::new();
        };
        if key.starts_with("enwiki:") {
            return wiki::title(d);
        }
        let all = d.descendants();
        let t = all.iter().find(|x| x.name == "title");
        t.map(|t| squeeze(&t.text())).unwrap_or_default()
    };
    let (title, kind) = match e.key.split(':').next().unwrap_or_default() {
        "openstax" => match module_of(&e.key) {
            Some((book, _)) => {
                let book = doc_title(&format!("openstax:{book}"));
                (format!("{book}, {}", doc_title(&e.key)), SourceKind::Textbook)
            }
            None => (doc_title(&e.key), SourceKind::Textbook),
        },
        "enwiki" => (format!("Wikipedia, {}", doc_title(&e.key)), SourceKind::Encyclopedia),
        "wikidata" => {
            let q = e.key.trim_start_matches("wikidata:");
            let item = qid(q).and_then(|n| c.up.get(&n)).or_else(|| c.props.get(q));
            let label = item.map(|v| Item(v).label());
            (format!("Wikidata, {} ({q})", label.unwrap_or_default()), SourceKind::Graph)
        }
        // An ENSDF dataset: its identification record names it (`14C B- DECAY`).
        "nndc" => {
            let id = c.ensdf.get(&e.key).map_or("", String::as_str);
            (format!("ENSDF, {}", squeeze(id.get(9..39).unwrap_or_default())), SourceKind::Data)
        }
        _ => {
            let head = c.nist.lines().map(str::trim).filter(|l| !l.is_empty()).take(2);
            (head.collect::<Vec<_>>().join(", "), SourceKind::Data)
        }
    };
    if e.licence.is_empty() || e.licence_url.is_empty() {
        return Err(format!("{}: no licence was fetched", e.key));
    }
    Ok(Source {
        key: e.key.clone(),
        title,
        credit: e.credit.clone(),
        url: e.url.clone(),
        revision: e.revision.clone(),
        retrieved: e.retrieved.clone(),
        sha256: e.sha256.clone(),
        licence: Licence { name: e.licence.clone(), url: e.licence_url.clone() },
        kind,
    })
}

/// The rows of the CODATA table: (name, value as printed, exact, unit).
pub fn codata(text: &str) -> Vec<(String, String, bool, String)> {
    let rows = text.lines().skip_while(|l| !l.starts_with("----")).skip(1);
    let row = |l: &str| {
        let name = l.get(..60)?.trim().to_string();
        let value = l.get(60..85)?.trim().to_string();
        let unc = l.get(85..110).unwrap_or_default().trim();
        let unit = l.get(110..).unwrap_or_default().trim().to_string();
        (!name.is_empty()).then(|| (name, value, unc == "(exact)", unit))
    };
    rows.filter_map(row).collect()
}

/// The concepts of the glossary terms a passage marks with `<term>`.
fn terms_in(blocks: &[Block], terms: &BTreeMap<String, ConceptId>) -> Vec<ConceptId> {
    fn walk(i: &[Inline], terms: &BTreeMap<String, ConceptId>, out: &mut BTreeSet<ConceptId>) {
        for x in i {
            match x {
                Inline::Term(t) => {
                    let mut s = String::new();
                    plain(t, &mut s);
                    out.extend(terms.get(&norm(term_symbol(&s).0)));
                }
                Inline::Emphasis(t) | Inline::Strong(t) | Inline::Subscript(t) | Inline::Superscript(t) => {
                    walk(t, terms, out)
                }
                Inline::Link { text, .. } => walk(text, terms, out),
                Inline::Text(_) | Inline::Math(_) => {}
            }
        }
    }
    let mut out = BTreeSet::new();
    for b in blocks {
        runs(b).into_iter().for_each(|r| walk(r, terms, &mut out));
    }
    out.into_iter().collect()
}

/// The runs of inline text of a block.
pub fn runs(b: &Block) -> Vec<&Vec<Inline>> {
    match b {
        Block::Paragraph(t) | Block::Heading { text: t, .. } => vec![t],
        Block::List { items, .. } => items.iter().collect(),
        Block::Definition { term, meaning } => vec![term, meaning],
        Block::Equation(_) => Vec::new(),
    }
}

/// Sentence spans of a text: a sentence ends at a line break, at `.`, `!` or
/// `?` followed by white space and a capital, a digit or the end, or at `.`
/// followed at once by a capitalised word (`E<sub>ion</sub>.The`).
pub fn sentences(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (n, &(i, ch)) in chars.iter().enumerate() {
        if !matches!(ch, '.' | '!' | '?' | '\n') {
            continue;
        }
        let rest = chars.get(n + 1..).unwrap_or_default();
        let next = rest.first().map(|c| c.1);
        let after = rest.iter().find(|c| !c.1.is_whitespace()).map(|c| c.1);
        let capital = after.is_none_or(|a| a.is_uppercase() || a.is_ascii_digit());
        let word = rest.get(1).is_some_and(|c| c.1.is_lowercase());
        let glued = ch == '.' && next.is_some_and(char::is_uppercase) && word;
        if ch == '\n' || glued || (next.is_none_or(char::is_whitespace) && capital) {
            let end = i + ch.len_utf8();
            out.push((start, end));
            start = end;
        }
    }
    if start < text.len() {
        out.push((start, text.len()));
    }
    out
}

/// Each link of a passage's blocks: its concept, its words and its quote.
pub fn link_sentences(blocks: &[Block]) -> Vec<(ConceptId, String, String)> {
    let m = marked(blocks);
    let quote = |(s, e, to): &(usize, usize, ConceptId)| Some((*to, m.text.get(*s..*e)?.to_string(), m.quote(*s)?));
    m.links.iter().filter_map(quote).collect()
}

/// Words that point back to what came before when they open a sentence.
const ANAPHORA: [&str; 13] =
    ["it", "its", "this", "these", "those", "that", "such", "which", "they", "their", "he", "she", "here"];

/// What a line of a passage's text is. A sentence never runs across lines.
#[derive(Clone, Copy, PartialEq)]
enum Line {
    Equation,
    Item,
    Prose,
}

/// A passage's text as `Passage::plain` writes it, so that a quote cut from
/// it is found in the passage, with its lines, links and bold words as spans.
#[derive(Default)]
pub struct Marked {
    pub text: String,
    lines: Vec<(usize, usize, Line)>,
    links: Vec<(usize, usize, ConceptId)>,
    pub strong: Vec<(usize, usize)>,
}

pub fn marked(blocks: &[Block]) -> Marked {
    fn walk(i: &[Inline], m: &mut Marked) {
        for x in i {
            let at = m.text.len();
            match x {
                Inline::Link { text, to } => {
                    walk(text, m);
                    m.links.push((at, m.text.len(), *to));
                }
                Inline::Strong(t) => {
                    walk(t, m);
                    m.strong.push((at, m.text.len()));
                }
                Inline::Emphasis(t) | Inline::Subscript(t) | Inline::Superscript(t) | Inline::Term(t) => walk(t, m),
                // A TeX source's own line breaks are not the passage's lines.
                Inline::Math(e) => m.text.push_str(&e.plain.replace('\n', " ")),
                Inline::Text(t) => m.text.push_str(t),
            }
        }
    }
    let mut m = Marked::default();
    for b in blocks {
        let start = m.text.len();
        match b {
            Block::Equation(e) => m.text.push_str(&e.plain.replace('\n', " ")),
            Block::List { items, .. } => {
                for item in items {
                    let s = m.text.len();
                    walk(item, &mut m);
                    m.lines.push((s, m.text.len(), Line::Item));
                    m.text.push('\n');
                }
            }
            Block::Definition { term, meaning } => {
                walk(term, &mut m);
                m.text.push_str(": ");
                walk(meaning, &mut m);
            }
            Block::Heading { text, .. } | Block::Paragraph(text) => walk(text, &mut m),
        }
        let kind = match b {
            Block::Equation(_) => Some(Line::Equation),
            Block::List { .. } => None,
            _ => Some(Line::Prose),
        };
        m.lines.extend(kind.map(|k| (start, m.text.len(), k)));
        m.text.push('\n');
    }
    m
}

fn first_word(t: &str) -> String {
    let w = t.split_whitespace().next().unwrap_or_default();
    w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

impl Marked {
    fn sentences(&self) -> Vec<(usize, usize)> {
        let all = sentences(&self.text).into_iter();
        all.filter(|(s, e)| self.text.get(*s..*e).is_some_and(|t| !t.trim().is_empty())).collect()
    }
    fn line(&self, at: usize) -> Option<usize> {
        self.lines.iter().position(|(s, e, _)| *s <= at && at < *e)
    }
    /// A list item, or a line opening with `where`, after an equation.
    fn legend(&self, line: usize) -> bool {
        let opens = |l: &(usize, usize, Line)| self.text.get(l.0..l.1).is_some_and(|t| first_word(t) == "where");
        let l = self.lines.get(line);
        l.is_some_and(|l| l.2 == Line::Item || (l.2 == Line::Prose && opens(l)))
    }
    /// Where the equations just before `line` begin, with the sentence that
    /// introduces them when a line of prose stands before them; or, when the
    /// line before is prose ending in `where`, where its last sentence begins.
    fn intro(&self, sents: &[(usize, usize)], mut line: usize) -> Option<usize> {
        let last = |p: &(usize, usize, Line)| sents.iter().rev().find(|(s, _)| *s >= p.0 && *s < p.1).map(|s| s.0);
        let before = self.lines.get(line.checked_sub(1)?)?;
        let words = self.text.get(before.0..before.1).unwrap_or_default().split_whitespace();
        if before.2 == Line::Prose && words.last().is_some_and(|w| w.trim_end_matches(':') == "where") {
            return last(before);
        }
        if before.2 != Line::Equation {
            return None;
        }
        while line > 0 && self.lines.get(line - 1).map(|l| l.2) == Some(Line::Equation) {
            line -= 1;
        }
        let eq = self.lines.get(line)?.0;
        let before = line.checked_sub(1).and_then(|p| self.lines.get(p)).filter(|p| p.2 == Line::Prose);
        Some(before.and_then(last).unwrap_or(eq))
    }
    /// The quote for the words at `at`: their sentence; in a legend, from the
    /// equation's introduction to the end of the item; for a sentence that
    /// points back, from the sentence (or equation and introduction) before.
    fn quote(&self, at: usize) -> Option<String> {
        let sents = self.sentences();
        let n = sents.iter().position(|(s, e)| *s <= at && at < *e)?;
        let (mut start, mut end) = *sents.get(n)?;
        let here = self.line(at)?;
        let mut first = here;
        while first > 0 && self.legend(first) && self.legend(first - 1) {
            first -= 1;
        }
        if let Some(s) = self.legend(here).then(|| self.intro(&sents, first)).flatten() {
            start = s;
            if self.lines.get(here).map(|l| l.2) == Some(Line::Item) {
                end = self.lines.get(here)?.1;
            }
        } else if let Some(prev) = n.checked_sub(1).and_then(|p| sents.get(p))
            && self.text.get(start..end).is_some_and(|t| ANAPHORA.contains(&first_word(t).as_str()))
        {
            let line = self.line(prev.0)?;
            start = match self.lines.get(line).map(|l| l.2) {
                Some(Line::Equation) => self.intro(&sents, line + 1).unwrap_or(prev.0),
                _ => prev.0,
            };
        }
        Some(squeeze(self.text.get(start..end)?))
    }
    /// The sentence the words at `at` stand in.
    pub fn sentence(&self, at: usize) -> Option<String> {
        let (s, e) = self.sentences().into_iter().find(|(s, e)| *s <= at && at < *e)?;
        Some(squeeze(self.text.get(s..e)?))
    }
    /// The sentence that sets `term` (normalised) in bold.
    pub fn bold_sentence(&self, term: &str) -> Option<String> {
        let (at, _) = self.strong.iter().find(|(s, e)| self.text.get(*s..*e).is_some_and(|t| norm(t) == term))?;
        self.sentence(*at)
    }
}
