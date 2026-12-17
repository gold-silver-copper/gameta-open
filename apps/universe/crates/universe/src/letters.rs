//! The names of the letters in the pinned equations: for each equation (by its pack key),
//! each letter's name and unit, for the law card to show beside the equation. A letter that
//! is a lens's slider is named by the slider instead, with its value; these name the rest.
//! Names and units only.

use crate::units::*;

/// A letter of an equation, its name and its unit (from the unit's type; a word where the
/// letter counts something).
pub type Letter = (&'static str, &'static str, Measure);

const TEMPERATURE: Letter = ("T", "temperature", measure::<Kelvin>());
const GAS_CONSTANT: Letter = ("R", "gas constant", measure::<JoulePerMoleKelvin>());
const BOLTZMANN: Letter = ("k_B", "Boltzmann's constant", measure::<JoulePerKelvin>());
const TIME: Letter = ("t", "time", measure::<Second>());
const HBAR: Letter = ("ℏ", "reduced Planck's constant", measure::<JouleSecond>());
const POSITION: Letter = ("x", "position", measure::<Metre>());

/// Each equation's letters, by the equation's key in the pack.
pub const NAMED: &[(&str, &[Letter])] = &[
    (
        "mwc",
        &[
            ("Y", "sites filled", Measure::word("share")),
            ("α", "oxygen", Measure::word("relaxed shape's K")),
            ("n", "sites a molecule", Measure::PURE),
            ("L", "tense over relaxed, empty", Measure::PURE),
            ("c", "tense site's hold over relaxed", Measure::PURE),
        ],
    ),
    (
        "odds-ratio",
        &[
            ("O", "odds ratio, OR", Measure::PURE),
            ("R", "odds ratio, OR", Measure::PURE),
            ("q_1", "chance not, first group", Measure::PURE),
            ("q_2", "chance not, second group", Measure::PURE),
        ],
    ),
    (
        "chi-square-statistic",
        &[
            ("O", "observed count", Measure::PURE),
            ("E", "expected count", Measure::PURE),
        ],
    ),
    (
        "markov-step",
        &[
            ("p_rj", "hop chance, r to j", Measure::PURE),
            ("r", "a state", Measure::PURE),
        ],
    ),
    (
        "stationary-distribution",
        &[("P", "hop matrix", Measure::PURE)],
    ),
    (
        "handshaking",
        &[
            ("deg", "degree of a vertex", Measure::PURE),
            ("v", "a vertex", Measure::PURE),
        ],
    ),
    (
        "law-of-large-numbers",
        &[
            ("X", "share of heads", Measure::PURE),
            ("X_1", "first throw", Measure::word("1 heads, 0 tails")),
            ("X_n", "last throw", Measure::word("1 heads, 0 tails")),
            ("n", "throws", Measure::PURE),
        ],
    ),
    (
        "normal-distribution",
        &[
            (
                "f",
                "share of walkers",
                Measure::word("per step of distance"),
            ),
            ("x", "distance", Measure::word("steps")),
            ("μ", "mean distance", Measure::word("steps")),
            ("σ", "spread", Measure::word("steps")),
        ],
    ),
    (
        "derivative",
        &[
            ("f", "the curve", Measure::PURE),
            ("a", "the point", Measure::PURE),
            ("h", "the step", Measure::PURE),
        ],
    ),
    (
        "riemann-sum",
        &[
            ("A", "area", Measure::PURE),
            ("f", "the curve", Measure::PURE),
            ("x", "along", Measure::PURE),
            ("x_i", "a piece's point", Measure::PURE),
        ],
    ),
    (
        "spring-period",
        &[
            ("T", "period", measure::<Second>()),
            ("m", "mass", measure::<Kilogram>()),
            ("k", "stiffness", measure::<NewtonPerMetre>()),
        ],
    ),
    ("logistic", &[("P", "population", Measure::PURE), TIME]),
    (
        "geometric-sequence",
        &[
            ("a_n", "n-th term", Measure::PURE),
            ("a_1", "first term", Measure::PURE),
            ("r", "ratio", Measure::PURE),
            ("n", "term number", Measure::PURE),
        ],
    ),
    (
        "exponential-growth",
        &[
            ("y", "amount", Measure::PURE),
            ("y_0", "amount at the start", Measure::PURE),
            ("k", "growth rate", measure::<PerSecond>()),
            TIME,
        ],
    ),
    (
        "maxwell-boltzmann",
        &[
            ("f", "share of molecules", measure::<SecondPerMetre>()),
            ("v", "speed", measure::<MetrePerSecond>()),
            ("m", "a molecule's mass", measure::<Kilogram>()),
            BOLTZMANN,
            TEMPERATURE,
        ],
    ),
    (
        "ideal-gas",
        &[
            ("P", "pressure", measure::<Pascal>()),
            ("V", "volume", measure::<CubicMetre>()),
            ("n", "amount", measure::<Mole>()),
            GAS_CONSTANT,
            TEMPERATURE,
        ],
    ),
    (
        "radioactive-decay",
        &[
            ("N_t", "nuclei left", Measure::PURE),
            ("N_0", "nuclei at the start", Measure::PURE),
            ("λ", "decay constant", measure::<PerSecond>()),
            TIME,
        ],
    ),
    (
        "boltzmann",
        &[
            ("p_i", "share in state i", Measure::PURE),
            ("ε_i", "energy of state i", measure::<Joule>()),
            BOLTZMANN,
            TEMPERATURE,
        ],
    ),
    (
        "pendulum-period",
        &[
            ("T", "period", measure::<Second>()),
            ("L", "length", measure::<Metre>()),
            ("g", "gravity's pull", measure::<MetrePerSecondSquared>()),
        ],
    ),
    (
        "escape-velocity",
        &[
            (
                "G",
                "gravitational constant",
                measure::<NewtonMetreSquaredPerKilogramSquared>(),
            ),
            ("M", "the body's mass", measure::<Kilogram>()),
            ("R", "the body's radius", measure::<Metre>()),
        ],
    ),
    (
        "drag-force",
        &[
            ("F_D", "drag force", measure::<Newton>()),
            ("C", "drag coefficient", Measure::PURE),
            ("A", "area across the flow", measure::<SquareMetre>()),
        ],
    ),
    (
        "centre-of-mass",
        &[
            ("M", "total mass", measure::<Kilogram>()),
            ("m_j", "each mass", measure::<Kilogram>()),
            ("r", "each mass's place", measure::<Metre>()),
        ],
    ),
    (
        "kepler-third",
        &[
            ("T", "period", measure::<Second>()),
            (
                "G",
                "gravitational constant",
                measure::<NewtonMetreSquaredPerKilogramSquared>(),
            ),
            ("M", "the star's mass", measure::<Kilogram>()),
            ("a", "the orbit's half-length", measure::<Metre>()),
        ],
    ),
    (
        "torque",
        &[(
            "r",
            "place the force acts, from the axis",
            measure::<Metre>(),
        )],
    ),
    (
        "moment-of-inertia",
        &[
            ("m_j", "mass of piece j", measure::<Kilogram>()),
            (
                "r_j",
                "distance of piece j from the axis",
                measure::<Metre>(),
            ),
        ],
    ),
    (
        "rotational-second-law",
        &[
            ("τ_net", "net torque", measure::<NewtonMetre>()),
            ("τ_i", "torque i", measure::<NewtonMetre>()),
        ],
    ),
    (
        "rotational-kinetic-energy",
        &[("K", "kinetic energy of turning", measure::<Joule>())],
    ),
    (
        "angular-momentum-quantization",
        &[
            ("L", "orbital angular momentum", measure::<JouleSecond>()),
            HBAR,
        ],
    ),
    ("spin", &[HBAR]),
    (
        "binding-energy",
        &[
            ("E_b", "binding energy", measure::<MegaelectronVolt>()),
            ("m", "mass defect", measure::<Dalton>()),
            ("c", "speed of light", measure::<MetrePerSecond>()),
        ],
    ),
    (
        "hydrogen-energy",
        &[
            ("E_n", "energy of level n", measure::<ElectronVolt>()),
            ("m_e", "electron's mass", measure::<Kilogram>()),
            (
                "k",
                "Coulomb's constant",
                measure::<NewtonMetreSquaredPerCoulombSquared>(),
            ),
            ("E_0", "ionization energy", measure::<ElectronVolt>()),
        ],
    ),
    ("time-dilation", &[TIME]),
    (
        "length-contraction",
        &[
            ("L", "length seen moving", measure::<Metre>()),
            ("L_0", "length at rest", measure::<Metre>()),
        ],
    ),
    (
        "lorentz-transformation",
        &[
            ("y", "place across, y", measure::<Metre>()),
            ("z", "place across, z", measure::<Metre>()),
        ],
    ),
    (
        "relativistic-velocity-addition",
        &[
            ("u_x", "velocity along x", measure::<MetrePerSecond>()),
            ("u_y", "velocity along y", measure::<MetrePerSecond>()),
            ("u_z", "velocity along z", measure::<MetrePerSecond>()),
        ],
    ),
    ("mass-energy", &[("E_0", "rest energy", measure::<Joule>())]),
    (
        "planck",
        &[
            ("E", "energy of a quantum", measure::<Joule>()),
            ("h", "Planck's constant", measure::<JouleSecond>()),
            ("f", "frequency", measure::<Hertz>()),
        ],
    ),
    (
        "compton",
        &[("m_0", "electron's rest mass", measure::<Kilogram>())],
    ),
    (
        "uncertainty",
        &[
            POSITION,
            ("p", "momentum", measure::<KilogramMetrePerSecond>()),
            HBAR,
        ],
    ),
    (
        "born-rule",
        &[("P", "probability", Measure::PURE), POSITION],
    ),
    (
        "expectation-value",
        &[
            POSITION,
            ("P", "probability density", measure::<PerMetre>()),
        ],
    ),
    (
        "schrodinger",
        &[
            HBAR,
            TIME,
            ("U", "potential energy", measure::<Joule>()),
            ("i", "imaginary unit", Measure::PURE),
        ],
    ),
    (
        "particle-in-box",
        &[
            ("E_n", "energy of level n", measure::<Joule>()),
            ("n", "quantum number", Measure::PURE),
            HBAR,
            ("m", "mass", measure::<Kilogram>()),
            ("L", "box's width", measure::<Metre>()),
        ],
    ),
    (
        "tunnelling",
        &[
            ("T", "transmission probability", Measure::PURE),
            (
                "β",
                "fall of the wave in the barrier",
                measure::<PerMetre>(),
            ),
            ("γ", "factor of E over U₀", Measure::PURE),
        ],
    ),
    (
        "bohr-energy",
        &[
            ("E_n", "energy of level n", measure::<ElectronVolt>()),
            ("E_0", "ionization energy", measure::<ElectronVolt>()),
        ],
    ),
    (
        "average-velocity",
        &[
            ("x_1", "place at the start", measure::<Metre>()),
            ("x_2", "place at the end", measure::<Metre>()),
            ("t_1", "time at the start", measure::<Second>()),
            ("t_2", "time at the end", measure::<Second>()),
            TIME,
        ],
    ),
    (
        "free-fall",
        &[
            ("y", "height", measure::<Metre>()),
            ("g", "gravity's pull", measure::<MetrePerSecondSquared>()),
            TIME,
        ],
    ),
    (
        "centripetal-acceleration",
        &[
            (
                "a_c",
                "acceleration toward the middle",
                measure::<MetrePerSecondSquared>(),
            ),
            ("v", "speed", measure::<MetrePerSecond>()),
            ("r", "radius", measure::<Metre>()),
        ],
    ),
    (
        "terminal-velocity",
        &[
            ("v_T", "terminal speed", measure::<MetrePerSecond>()),
            ("g", "gravity's pull", measure::<MetrePerSecondSquared>()),
            ("C", "drag coefficient", Measure::PURE),
            ("A", "area across the flow", measure::<SquareMetre>()),
        ],
    ),
    (
        "projectile-range",
        &[
            ("R", "range", measure::<Metre>()),
            ("g", "gravity's pull", measure::<MetrePerSecondSquared>()),
        ],
    ),
    (
        "kinetic-friction",
        &[
            ("f_k", "rubbing force", measure::<Newton>()),
            ("N", "push of the ramp", measure::<Newton>()),
        ],
    ),
    (
        "elastic-collision",
        &[
            ("v_1,f", "cart 1's speed after", measure::<MetrePerSecond>()),
            ("v_2f", "cart 2's speed after", measure::<MetrePerSecond>()),
        ],
    ),
    (
        "rc-charging",
        &[
            ("q", "charge", measure::<Coulomb>()),
            TIME,
            ("C", "capacitance", measure::<Farad>()),
            ("ε", "battery's voltage", measure::<Volt>()),
            ("R", "resistance", measure::<Ohm>()),
            ("Q", "final charge", measure::<Coulomb>()),
            ("τ", "time constant", measure::<Second>()),
        ],
    ),
    (
        "resistance",
        &[
            ("R", "resistance", measure::<Ohm>()),
            ("V", "voltage", measure::<Volt>()),
            ("I", "current", measure::<Ampere>()),
            ("ρ", "resistivity", measure::<OhmMetre>()),
            ("L", "length", measure::<Metre>()),
            ("A", "cross-section", measure::<SquareMetre>()),
        ],
    ),
    (
        "parallel-resistors",
        &[
            ("R_P", "the pair's resistance", measure::<Ohm>()),
            ("R_1", "first wire's resistance", measure::<Ohm>()),
            ("R_2", "second wire's resistance", measure::<Ohm>()),
            ("R_3", "third wire's resistance", measure::<Ohm>()),
            ("R_N−1", "next to last wire's resistance", measure::<Ohm>()),
            ("R_N", "last wire's resistance", measure::<Ohm>()),
            ("R_i", "a wire's resistance", measure::<Ohm>()),
        ],
    ),
    (
        "ohms-law",
        &[
            ("I", "current", measure::<Ampere>()),
            ("R", "resistance", measure::<Ohm>()),
        ],
    ),
    (
        "standing-wave",
        &[
            ("f_n", "n-th frequency", measure::<Hertz>()),
            ("n", "harmonic", Measure::PURE),
            ("v", "wave speed", measure::<MetrePerSecond>()),
            ("L", "length", measure::<Metre>()),
            ("f_1", "lowest frequency", measure::<Hertz>()),
        ],
    ),
    (
        "double-slit",
        &[
            ("θ", "angle", measure::<Degree>()),
            ("m", "bright fringe's order", Measure::PURE),
            ("λ", "wavelength", measure::<Metre>()),
        ],
    ),
    (
        "closed-pipe",
        &[
            ("f_n", "n-th frequency", measure::<Hertz>()),
            ("n", "harmonic", Measure::PURE),
            ("v", "speed of sound", measure::<MetrePerSecond>()),
        ],
    ),
    (
        "doppler",
        &[
            ("f_o", "frequency heard", measure::<Hertz>()),
            ("f_s", "siren's frequency", measure::<Hertz>()),
            ("v", "speed of sound", measure::<MetrePerSecond>()),
            ("v_o", "listener's speed", measure::<MetrePerSecond>()),
            ("v_s", "siren's speed", measure::<MetrePerSecond>()),
        ],
    ),
    (
        "decibel",
        &[
            ("β", "sound level", measure::<Decibel>()),
            ("I", "intensity", measure::<WattPerSquareMetre>()),
            ("I_0", "faintest heard", measure::<WattPerSquareMetre>()),
        ],
    ),
    (
        "poiseuille",
        &[
            ("Q", "flow", measure::<CubicMetrePerSecond>()),
            ("p_1", "pressure in", measure::<Pascal>()),
            ("p_2", "pressure out", measure::<Pascal>()),
            ("r", "radius", measure::<Metre>()),
            ("η", "viscosity", measure::<PascalSecond>()),
            ("l", "length", measure::<Metre>()),
        ],
    ),
    (
        "bernoulli",
        &[
            ("p", "pressure", measure::<Pascal>()),
            ("ρ", "density", measure::<KilogramPerCubicMetre>()),
            ("v", "speed", measure::<MetrePerSecond>()),
            ("g", "gravity's pull", measure::<MetrePerSecondSquared>()),
            ("h", "height", measure::<Metre>()),
        ],
    ),
    (
        "snell",
        &[
            ("n_1", "first index", Measure::PURE),
            ("n_2", "second index", Measure::PURE),
            ("θ_1", "angle in the first", measure::<Degree>()),
            ("θ_2", "angle in the second", measure::<Degree>()),
        ],
    ),
    (
        "thin-lens",
        &[
            ("d_o", "object's distance", measure::<Metre>()),
            ("d_i", "image's distance", measure::<Metre>()),
            ("f", "focal length", measure::<Metre>()),
        ],
    ),
    (
        "critical-angle",
        &[("θ_c", "critical angle", measure::<Degree>())],
    ),
    (
        "coulomb",
        &[
            (
                "ε_0",
                "permittivity of free space",
                measure::<FaradPerMetre>(),
            ),
            ("q_1", "first charge", measure::<Coulomb>()),
            ("q_2", "second charge", measure::<Coulomb>()),
            ("r_12", "distance", measure::<Metre>()),
        ],
    ),
    (
        "potential-energy",
        &[
            ("U", "potential energy", measure::<Joule>()),
            ("q", "charge", measure::<Coulomb>()),
        ],
    ),
    (
        "cyclotron-radius",
        &[
            ("r", "radius", measure::<Metre>()),
            ("m", "mass", measure::<Kilogram>()),
            ("v", "speed", measure::<MetrePerSecond>()),
            ("q", "charge", measure::<Coulomb>()),
            ("B", "magnetic field", measure::<Tesla>()),
        ],
    ),
    (
        "photoelectric",
        &[
            ("K_max", "fastest electron's energy", measure::<Joule>()),
            ("h", "Planck's constant", measure::<JouleSecond>()),
            ("f", "light's frequency", measure::<Hertz>()),
            ("ϕ", "work function", measure::<Joule>()),
        ],
    ),
    (
        "arrhenius",
        &[
            ("k", "rate constant", Measure::PURE),
            ("A", "frequency factor", Measure::PURE),
            ("E_a", "activation energy", measure::<JoulePerMole>()),
            GAS_CONSTANT,
            TEMPERATURE,
        ],
    ),
    (
        "first-order-rate",
        &[
            ("A", "concentration of A", measure::<MolePerLitre>()),
            TIME,
            ("k", "rate constant", measure::<PerSecond>()),
        ],
    ),
    (
        "reaction-quotient",
        &[
            ("Q_c", "reaction quotient", Measure::PURE),
            ("m", "A's coefficient", Measure::PURE),
            ("n", "B's coefficient", Measure::PURE),
            ("x", "C's coefficient", Measure::PURE),
            ("y", "D's coefficient", Measure::PURE),
        ],
    ),
    (
        "nernst-cell",
        &[
            ("E_cell", "cell voltage", measure::<Volt>()),
            GAS_CONSTANT,
            TEMPERATURE,
            ("n", "electrons moved", Measure::PURE),
            ("F", "Faraday constant", measure::<CoulombPerMole>()),
            ("Q", "reaction quotient", Measure::PURE),
        ],
    ),
    (
        "henderson-hasselbalch",
        &[(
            "K_a",
            "acid's ionization constant",
            measure::<MolePerLitre>(),
        )],
    ),
    (
        "solubility-product",
        &[
            ("K_sp", "solubility product", Measure::PURE),
            ("p", "metal ions a formula unit", Measure::PURE),
            ("q", "anions a formula unit", Measure::PURE),
        ],
    ),
    (
        "graham",
        &[
            ("u_rmsA", "A's rms speed", measure::<MetrePerSecond>()),
            ("u_rmsB", "B's rms speed", measure::<MetrePerSecond>()),
            GAS_CONSTANT,
            TEMPERATURE,
            ("M_A", "A's molar mass", measure::<KilogramPerMole>()),
            ("M_B", "B's molar mass", measure::<KilogramPerMole>()),
        ],
    ),
    (
        "raoult",
        &[
            (
                "P_A",
                "A's vapour pressure over the solution",
                measure::<Pascal>(),
            ),
            ("X_A", "A's mole fraction", Measure::PURE),
        ],
    ),
    (
        "nernst-membrane",
        &[
            ("E", "potential", measure::<Volt>()),
            GAS_CONSTANT,
            TEMPERATURE,
            ("z", "ion's charge", Measure::PURE),
            ("F", "Faraday constant", measure::<CoulombPerMole>()),
        ],
    ),
    (
        "rydberg",
        &[
            ("λ", "wavelength", measure::<Metre>()),
            ("k", "hydrogen's energy constant", measure::<Joule>()),
            ("h", "Planck's constant", measure::<JouleSecond>()),
            ("c", "speed of light", measure::<MetrePerSecond>()),
            ("n_1", "lower level", Measure::PURE),
            ("n_2", "upper level", Measure::PURE),
        ],
    ),
    (
        "acid-ionization",
        &[(
            "K_a",
            "acid's ionization constant",
            measure::<MolePerLitre>(),
        )],
    ),
    (
        "conjugate-hydrolysis",
        &[
            (
                "K_a",
                "acid's ionization constant",
                measure::<MolePerLitre>(),
            ),
            (
                "K_b",
                "base's ionization constant",
                measure::<MolePerLitre>(),
            ),
            (
                "K_w",
                "water's ion product",
                measure::<MoleSquaredPerLitreSquared>(),
            ),
        ],
    ),
    (
        "silicon-nitride-stoichiometry",
        &[("s", "solid", Measure::PURE), ("g", "gas", Measure::PURE)],
    ),
    (
        "calorimeter-energy",
        &[
            ("q_substance M", "heat into the metal", measure::<Joule>()),
            ("q_substance W", "heat into the water", measure::<Joule>()),
        ],
    ),
    (
        "sn1-rate",
        &[("k", "rate constant", measure::<PerSecond>())],
    ),
    (
        "sn2-rate",
        &[("k", "rate constant", measure::<LitrePerMoleSecond>())],
    ),
    (
        "ir-wavenumber",
        &[
            ("v", "wavenumber", measure::<PerCentimetre>()),
            ("λ", "wavelength", measure::<Centimetre>()),
        ],
    ),
    (
        "hess-formation",
        &[
            (
                "H_reaction",
                "the reaction's enthalpy change",
                measure::<KilojoulePerMole>(),
            ),
            ("n", "moles in the equation", Measure::PURE),
            (
                "H_f",
                "enthalpy of formation",
                measure::<KilojoulePerMole>(),
            ),
        ],
    ),
    (
        "bond-dipole",
        &[("μ", "dipole moment", measure::<CoulombMetre>())],
    ),
    (
        "michaelis-menten",
        &[
            ("v", "rate", measure::<MolePerLitreSecond>()),
            ("p", "product", measure::<MolePerLitre>()),
            TIME,
            ("V_max", "fastest rate", measure::<MolePerLitreSecond>()),
            ("a", "substrate", measure::<MolePerLitre>()),
            ("K_m", "Michaelis constant", measure::<MolePerLitre>()),
            ("k_cat", "turnover number", measure::<PerSecond>()),
        ],
    ),
    (
        "enzyme-inhibition",
        &[
            ("v", "rate", measure::<MolePerLitreSecond>()),
            ("V", "fastest rate", measure::<MolePerLitreSecond>()),
            ("a", "substrate", measure::<MolePerLitre>()),
            ("K_m", "Michaelis constant", measure::<MolePerLitre>()),
            ("i", "inhibitor", measure::<MolePerLitre>()),
            (
                "K_ic",
                "competitive inhibition constant",
                measure::<MolePerLitre>(),
            ),
            (
                "K_iu",
                "uncompetitive inhibition constant",
                measure::<MolePerLitre>(),
            ),
        ],
    ),
    (
        "half-life",
        &[("k", "rate of decay", measure::<PerSecond>())],
    ),
    (
        "goldman",
        &[
            ("E_m,K_xNa_1−xCl", "membrane potential", measure::<Volt>()),
            GAS_CONSTANT,
            TEMPERATURE,
            ("F", "Faraday constant", measure::<CoulombPerMole>()),
            (
                "P_Na",
                "permeability to sodium",
                measure::<MetrePerSecond>(),
            ),
            (
                "P_K",
                "permeability to potassium",
                measure::<MetrePerSecond>(),
            ),
            (
                "P_Cl",
                "permeability to chloride",
                measure::<MetrePerSecond>(),
            ),
        ],
    ),
    (
        "hodgkin-huxley",
        &[
            ("I", "current", measure::<AmperePerSquareMetre>()),
            (
                "C_m",
                "membrane capacitance",
                measure::<FaradPerSquareMetre>(),
            ),
            ("V_m", "membrane voltage", measure::<Volt>()),
            TIME,
            ("g", "most conductance", measure::<SiemensPerSquareMetre>()),
            ("n", "potassium gate", Measure::PURE),
            ("m", "sodium gate", Measure::PURE),
            ("h", "sodium inactivation gate", Measure::PURE),
            ("V_K", "potassium's level", measure::<Volt>()),
            ("V_Na", "sodium's level", measure::<Volt>()),
            ("V_l", "leak's level", measure::<Volt>()),
        ],
    ),
    (
        "hardy-weinberg",
        &[
            ("f", "share of the genotype", Measure::PURE),
            ("A_i", "an allele", Measure::PURE),
            ("A_j", "another allele", Measure::PURE),
            ("p_i", "share of its allele", Measure::PURE),
            ("p_j", "share of the other", Measure::PURE),
        ],
    ),
    (
        "starling",
        &[
            ("J_v", "fluid filtered", measure::<CubicMetrePerSecond>()),
            (
                "L_p",
                "the wall's hydraulic conductance",
                measure::<MetrePerSecondPascal>(),
            ),
            ("S", "filtering area", measure::<SquareMetre>()),
            (
                "P_c",
                "blood pressure in the capillary",
                measure::<MillimetreMercury>(),
            ),
            ("P_i", "pressure outside", measure::<MillimetreMercury>()),
            ("σ", "reflection coefficient", Measure::PURE),
        ],
    ),
    ("nth-root", &[("a", "the number", Measure::PURE)]),
    (
        "distributive-property",
        &[
            ("a", "the factor", Measure::PURE),
            ("b", "the first added", Measure::PURE),
            ("c", "the second added", Measure::PURE),
        ],
    ),
    (
        "arithmetic-sequence",
        &[
            ("a_n", "n-th term", Measure::PURE),
            ("a_1", "first term", Measure::PURE),
            ("n", "term number", Measure::PURE),
        ],
    ),
    (
        "polynomial",
        &[
            ("a_n", "leading coefficient", Measure::PURE),
            ("n", "degree", Measure::PURE),
            ("a_2", "coefficient of x²", Measure::PURE),
            ("a_1", "coefficient of x", Measure::PURE),
            ("a_0", "constant term", Measure::PURE),
            ("x", "the input", Measure::PURE),
        ],
    ),
    (
        "difference-of-squares",
        &[
            ("a", "first number", Measure::PURE),
            ("b", "second number", Measure::PURE),
        ],
    ),
    (
        "rational-function",
        &[
            ("f", "the function", Measure::PURE),
            ("P", "the top", Measure::PURE),
            ("Q", "the bottom", Measure::PURE),
            ("x", "the input", Measure::PURE),
            ("a_p", "top's leading coefficient", Measure::PURE),
            ("p", "top's degree", Measure::PURE),
            ("a_p−1", "top's next coefficient", Measure::PURE),
            ("a_1", "top's coefficient of x", Measure::PURE),
            ("a_0", "top's constant", Measure::PURE),
            ("b_q", "bottom's leading coefficient", Measure::PURE),
            ("q", "bottom's degree", Measure::PURE),
            ("b_q−1", "bottom's next coefficient", Measure::PURE),
            ("b_1", "bottom's coefficient of x", Measure::PURE),
            ("b_0", "bottom's constant", Measure::PURE),
        ],
    ),
    ("summation", &[("a_k", "k-th term", Measure::PURE)]),
    (
        "rational-exponent",
        &[
            ("a", "the number", Measure::PURE),
            ("m", "the power", Measure::PURE),
            ("n", "the root", Measure::PURE),
        ],
    ),
    (
        "combination",
        &[
            ("n", "how many there are", Measure::PURE),
            ("r", "how many chosen", Measure::PURE),
        ],
    ),
    (
        "binomial-theorem",
        &[
            ("x", "first term", Measure::PURE),
            ("y", "second term", Measure::PURE),
            ("n", "the power", Measure::PURE),
            ("k", "term number", Measure::PURE),
        ],
    ),
    (
        "function-notation",
        &[
            ("h", "the output", Measure::PURE),
            ("f", "the function", Measure::PURE),
        ],
    ),
    (
        "average-rate-of-change",
        &[
            ("y", "the output", Measure::PURE),
            ("f", "the function", Measure::PURE),
            ("x", "the input", Measure::PURE),
            ("x_2", "second input", Measure::PURE),
            ("x_1", "first input", Measure::PURE),
        ],
    ),
    (
        "inverse-function",
        &[
            ("f", "the function", Measure::PURE),
            ("x", "the input", Measure::PURE),
            ("y", "the output", Measure::PURE),
        ],
    ),
    (
        "slope",
        &[
            ("m", "slope", Measure::PURE),
            ("y", "the output", Measure::PURE),
            ("x", "the input", Measure::PURE),
            ("y_2", "second output", Measure::PURE),
            ("y_1", "first output", Measure::PURE),
            ("x_2", "second input", Measure::PURE),
            ("x_1", "first input", Measure::PURE),
        ],
    ),
    (
        "polynomial-function",
        &[
            ("f", "the function", Measure::PURE),
            ("x", "the input", Measure::PURE),
            ("a_n", "leading coefficient", Measure::PURE),
            ("n", "degree", Measure::PURE),
            ("a_n-1", "next coefficient", Measure::PURE),
            ("a_2", "coefficient of x²", Measure::PURE),
            ("a_1", "coefficient of x", Measure::PURE),
            ("a_0", "constant term", Measure::PURE),
        ],
    ),
    (
        "exponential-function",
        &[
            ("f", "the function", Measure::PURE),
            ("x", "the input", Measure::PURE),
            ("a", "the starting value", Measure::PURE),
            ("b", "the growth factor", Measure::PURE),
        ],
    ),
    (
        "logarithm-definition",
        &[
            ("b", "the base", Measure::PURE),
            ("x", "the number", Measure::PURE),
            ("y", "its logarithm", Measure::PURE),
        ],
    ),
    (
        "vector-magnitude",
        &[("x", "across", Measure::PURE), ("y", "up", Measure::PURE)],
    ),
    (
        "dot-product",
        &[
            ("u_1", "u's first component", Measure::PURE),
            ("v_1", "v's first component", Measure::PURE),
            ("u_2", "u's second component", Measure::PURE),
            ("v_2", "v's second component", Measure::PURE),
        ],
    ),
    (
        "cross-product-magnitude",
        &[("θ", "angle between", Measure::PURE)],
    ),
    (
        "plane-equation",
        &[
            ("a", "normal's first component", Measure::PURE),
            ("b", "normal's second component", Measure::PURE),
            ("c", "normal's third component", Measure::PURE),
            ("x", "a point, across", Measure::PURE),
            ("y", "a point, up", Measure::PURE),
            ("z", "a point, out", Measure::PURE),
            ("x_0", "given point, across", Measure::PURE),
            ("y_0", "given point, up", Measure::PURE),
            ("z_0", "given point, out", Measure::PURE),
        ],
    ),
    (
        "determinant-2x2",
        &[
            ("a_1", "a's first component", Measure::PURE),
            ("a_2", "a's second component", Measure::PURE),
            ("b_1", "b's first component", Measure::PURE),
            ("b_2", "b's second component", Measure::PURE),
        ],
    ),
    (
        "matrix-product",
        &[
            ("A", "first matrix", Measure::PURE),
            ("B", "second matrix", Measure::PURE),
            ("a_11", "A's entry, row 1, column 1", Measure::PURE),
            ("a_12", "A's entry, row 1, column 2", Measure::PURE),
            ("a_13", "A's entry, row 1, column 3", Measure::PURE),
            ("a_21", "A's entry, row 2, column 1", Measure::PURE),
            ("a_22", "A's entry, row 2, column 2", Measure::PURE),
            ("a_23", "A's entry, row 2, column 3", Measure::PURE),
            ("b_11", "B's entry, row 1, column 1", Measure::PURE),
            ("b_12", "B's entry, row 1, column 2", Measure::PURE),
            ("b_13", "B's entry, row 1, column 3", Measure::PURE),
            ("b_21", "B's entry, row 2, column 1", Measure::PURE),
            ("b_22", "B's entry, row 2, column 2", Measure::PURE),
            ("b_23", "B's entry, row 2, column 3", Measure::PURE),
            ("b_31", "B's entry, row 3, column 1", Measure::PURE),
            ("b_32", "B's entry, row 3, column 2", Measure::PURE),
            ("b_33", "B's entry, row 3, column 3", Measure::PURE),
        ],
    ),
    (
        "row-echelon",
        &[
            ("A", "the matrix", Measure::PURE),
            ("a_11", "entry, row 1, column 1", Measure::PURE),
            ("a_12", "entry, row 1, column 2", Measure::PURE),
            ("a_13", "entry, row 1, column 3", Measure::PURE),
            ("a_21", "entry, row 2, column 1", Measure::PURE),
            ("a_22", "entry, row 2, column 2", Measure::PURE),
            ("a_23", "entry, row 2, column 3", Measure::PURE),
            ("a_31", "entry, row 3, column 1", Measure::PURE),
            ("a_32", "entry, row 3, column 2", Measure::PURE),
            ("a_33", "entry, row 3, column 3", Measure::PURE),
            ("b_12", "echelon entry, row 1, column 2", Measure::PURE),
            ("b_13", "echelon entry, row 1, column 3", Measure::PURE),
            ("b_23", "echelon entry, row 2, column 3", Measure::PURE),
        ],
    ),
    (
        "complex-product",
        &[
            ("z_1", "first number", Measure::PURE),
            ("z_2", "second number", Measure::PURE),
            ("r_1", "first's size", Measure::PURE),
            ("r_2", "second's size", Measure::PURE),
            ("θ_1", "first's angle", Measure::PURE),
            ("θ_2", "second's angle", Measure::PURE),
            ("i", "the imaginary unit", Measure::PURE),
        ],
    ),
    (
        "de-moivre",
        &[
            ("z", "the number", Measure::PURE),
            ("r", "its size", Measure::PURE),
            ("θ", "its angle", Measure::PURE),
            ("n", "the power", Measure::PURE),
            ("i", "the imaginary unit", Measure::PURE),
        ],
    ),
    (
        "complex-roots",
        &[
            ("z", "the number", Measure::PURE),
            ("r", "its size", Measure::PURE),
            ("θ", "its angle", Measure::PURE),
            ("n", "which root", Measure::PURE),
            ("k", "root number", Measure::PURE),
            ("i", "the imaginary unit", Measure::PURE),
        ],
    ),
    (
        "number-e-limit",
        &[
            ("r", "the rate", Measure::PURE),
            ("n", "steps per unit time", Measure::PURE),
            ("t", "time", Measure::PURE),
            ("m", "steps per unit rate", Measure::PURE),
        ],
    ),
    (
        "chain-rule",
        &[
            ("h", "the composite", Measure::PURE),
            ("f", "the outside", Measure::PURE),
            ("g", "the inside", Measure::PURE),
            ("x", "the input", Measure::PURE),
        ],
    ),
    (
        "mean-value-theorem",
        &[
            ("f", "the function", Measure::PURE),
            ("c", "the point between", Measure::PURE),
        ],
    ),
    (
        "lhopital",
        &[
            ("f", "the top", Measure::PURE),
            ("g", "the bottom", Measure::PURE),
            ("x", "the input", Measure::PURE),
        ],
    ),
    (
        "simpsons-rule",
        &[
            ("S_n", "Simpson's sum", Measure::PURE),
            ("f", "the function", Measure::PURE),
            ("x_0", "first point", Measure::PURE),
            ("x_1", "second point", Measure::PURE),
            ("x_2", "third point", Measure::PURE),
            ("x_3", "fourth point", Measure::PURE),
            ("x_4", "fifth point", Measure::PURE),
            ("x_n−2", "third-last point", Measure::PURE),
            ("x_n−1", "second-last point", Measure::PURE),
            ("x_n", "last point", Measure::PURE),
        ],
    ),
    (
        "fundamental-theorem",
        &[
            ("f", "the function", Measure::PURE),
            ("F", "its antiderivative", Measure::PURE),
            ("a", "lower bound", Measure::PURE),
            ("x", "the variable", Measure::PURE),
        ],
    ),
    (
        "improper-integral",
        &[
            ("f", "the function", Measure::PURE),
            ("x", "the variable", Measure::PURE),
            ("t", "upper bound", Measure::PURE),
        ],
    ),
    (
        "disk-method",
        &[
            ("V", "volume", Measure::PURE),
            ("f", "the curve", Measure::PURE),
            ("x", "the variable", Measure::PURE),
        ],
    ),
    (
        "antiderivative",
        &[
            ("f", "the function", Measure::PURE),
            ("F", "its antiderivative", Measure::PURE),
            ("C", "a constant", Measure::PURE),
            ("x", "the variable", Measure::PURE),
        ],
    ),
    (
        "substitution",
        &[
            ("f", "the outside", Measure::PURE),
            ("g", "the inside", Measure::PURE),
            ("u", "the new variable", Measure::PURE),
            ("F", "antiderivative of f", Measure::PURE),
            ("C", "a constant", Measure::PURE),
            ("x", "the variable", Measure::PURE),
        ],
    ),
    (
        "integration-by-parts",
        &[
            ("u", "the first part", Measure::PURE),
            ("v", "the second part", Measure::PURE),
            ("b", "upper bound", Measure::PURE),
        ],
    ),
    (
        "arc-length",
        &[
            ("s", "arc length", Measure::PURE),
            ("r", "radius", Measure::PURE),
            ("θ", "angle", Measure::PURE),
        ],
    ),
    (
        "geometric-series-sum",
        &[
            ("S_n", "the sum of the first n terms", Measure::PURE),
            ("n", "the number of terms", Measure::PURE),
        ],
    ),
    (
        "vector-line-integral",
        &[
            ("s", "arc length", Measure::PURE),
            ("t", "the curve's parameter", Measure::PURE),
            ("r", "the point on the curve", Measure::PURE),
            ("b", "the parameter's end", Measure::PURE),
        ],
    ),
    ("second-order-rate", &[("t", "time", Measure::PURE)]),
    (
        "greens-theorem-flux",
        &[
            ("P_x", "P's slope in x", Measure::PURE),
            ("Q_y", "Q's slope in y", Measure::PURE),
            ("A", "area", Measure::PURE),
            ("s", "arc length", Measure::PURE),
        ],
    ),
    (
        "greens-theorem-circulation",
        &[
            ("Q_x", "Q's slope in x", Measure::PURE),
            ("P_y", "P's slope in y", Measure::PURE),
            ("A", "area", Measure::PURE),
            ("P", "the field's x part", Measure::PURE),
            ("Q", "the field's y part", Measure::PURE),
            ("x", "across", Measure::PURE),
            ("y", "up", Measure::PURE),
        ],
    ),
    (
        "line-integral-fundamental",
        &[
            ("f", "the potential", Measure::PURE),
            ("a", "the path's start", Measure::PURE),
        ],
    ),
    (
        "change-of-variables",
        &[
            ("x", "the first old coordinate", Measure::PURE),
            ("y", "the second old coordinate", Measure::PURE),
            ("A", "area", Measure::PURE),
            ("u", "the first new coordinate", Measure::PURE),
            ("v", "the second new coordinate", Measure::PURE),
            ("g", "x from u and v", Measure::PURE),
            ("h", "y from u and v", Measure::PURE),
        ],
    ),
    (
        "matrix-inverse",
        &[
            ("A", "the matrix", Measure::PURE),
            ("I", "the identity", Measure::PURE),
        ],
    ),
    (
        "direction-field",
        &[
            ("f", "the slope rule", Measure::PURE),
            ("x", "the input", Measure::PURE),
        ],
    ),
    (
        "eulers-method",
        &[
            ("x_n", "the nth input", Measure::PURE),
            ("x_0", "the first input", Measure::PURE),
            ("n", "steps taken", Measure::PURE),
            ("y_n", "the nth estimate", Measure::PURE),
            ("y_n−1", "the estimate before", Measure::PURE),
            ("x_n−1", "the input before", Measure::PURE),
            ("f", "the slope rule", Measure::PURE),
        ],
    ),
    (
        "separable-equation",
        &[
            ("f", "the factor in x", Measure::PURE),
            ("g", "the factor in y", Measure::PURE),
            ("x", "the input", Measure::PURE),
        ],
    ),
    ("first-order-linear", &[("x", "the input", Measure::PURE)]),
    (
        "characteristic-equation",
        &[
            ("λ", "a root", Measure::PURE),
            ("a", "the second derivative's coefficient", Measure::PURE),
            ("b", "the first derivative's coefficient", Measure::PURE),
            ("c", "the function's coefficient", Measure::PURE),
        ],
    ),
    (
        "damped-driven",
        &[
            ("m", "mass", Measure::PURE),
            ("x", "position", Measure::PURE),
            ("b", "damping", Measure::PURE),
            ("k", "spring constant", Measure::PURE),
            ("f", "the push", Measure::PURE),
        ],
    ),
    (
        "limit-definition",
        &[
            ("f", "the function", Measure::PURE),
            ("x", "the point", Measure::PURE),
            ("L", "the limit", Measure::PURE),
        ],
    ),
    (
        "continuity",
        &[
            ("f", "the function", Measure::PURE),
            ("x", "the point", Measure::PURE),
            ("a", "the point x comes to", Measure::PURE),
        ],
    ),
    (
        "product-rule",
        &[
            ("f", "the first factor", Measure::PURE),
            ("g", "the second factor", Measure::PURE),
            ("x", "the point", Measure::PURE),
        ],
    ),
    (
        "linear-approximation",
        &[
            ("L", "the line", Measure::PURE),
            ("f", "the function", Measure::PURE),
            ("a", "the point", Measure::PURE),
            ("x", "where it is read", Measure::PURE),
        ],
    ),
    (
        "conditional-probability",
        &[
            ("P", "chance", Measure::PURE),
            ("A", "the first event", Measure::PURE),
            ("B", "the given event", Measure::PURE),
        ],
    ),
    (
        "expected-value",
        &[
            ("μ", "mean", Measure::PURE),
            ("x", "a value", Measure::PURE),
            ("P", "its chance", Measure::PURE),
        ],
    ),
    (
        "sir",
        &[
            ("S", "not yet sick", Measure::PURE),
            ("I", "sick", Measure::PURE),
            ("R", "recovered", Measure::PURE),
            ("N", "townsfolk", Measure::PURE),
            TIME,
            ("β", "meeting and catching rate", measure::<PerDay>()),
            ("γ", "recovery rate", measure::<PerDay>()),
        ],
    ),
    ("beer-lambert-law", &[("A", "absorbance", Measure::PURE)]),
    (
        "molar-absorptivity",
        &[
            ("A", "absorbance", Measure::PURE),
            ("l", "path length", measure::<Centimetre>()),
        ],
    ),
    (
        "keesom-energy",
        &[
            ("U", "mean energy of the pair", measure::<Joule>()),
            (
                "μ_1",
                "first molecule's dipole moment",
                measure::<CoulombMetre>(),
            ),
            (
                "μ_2",
                "second molecule's dipole moment",
                measure::<CoulombMetre>(),
            ),
            (
                "ε_0",
                "permittivity of free space",
                measure::<FaradPerMetre>(),
            ),
            ("ε_r", "relative permittivity", Measure::PURE),
            BOLTZMANN,
        ],
    ),
    (
        "bond-energy",
        &[
            ("H", "enthalpy, ΔH°", measure::<KilojoulePerMole>()),
            ("g", "gas", Measure::word("phase")),
        ],
    ),
    (
        "specific-rotation",
        &[("α", "observed rotation", measure::<Degree>())],
    ),
    (
        "electrolysis-charge",
        &[
            ("Q", "charge passed", measure::<Coulomb>()),
            ("n", "electrons passed", measure::<Mole>()),
        ],
    ),
    (
        "water-ion-product",
        &[(
            "K_w",
            "ion-product constant for water",
            measure::<MoleSquaredPerLitreSquared>(),
        )],
    ),
    ("free-energy-quotient", &[TEMPERATURE]),
    (
        "entropy-microstates",
        &[
            ("S_f", "entropy after", measure::<JoulePerKelvin>()),
            ("S_i", "entropy before", measure::<JoulePerKelvin>()),
            ("k", "Boltzmann's constant", measure::<JoulePerKelvin>()),
            ("W_f", "microstates after", Measure::word("microstates")),
            ("W_i", "microstates before", Measure::word("microstates")),
        ],
    ),
    (
        "stokes-drag",
        &[
            ("F_s", "drag on the sphere", measure::<Newton>()),
            ("η", "viscosity", measure::<PascalSecond>()),
            ("v", "speed", measure::<MetrePerSecond>()),
        ],
    ),
    (
        "osmotic-pressure",
        &[(
            "M",
            "molar concentration of solute",
            measure::<MolePerLitre>(),
        )],
    ),
    (
        "dalton-partial-pressure",
        &[
            ("P_A", "partial pressure of gas A", measure::<Megapascal>()),
            ("X_A", "mole fraction of gas A", Measure::PURE),
            ("P_Total", "total pressure", measure::<Megapascal>()),
            ("n_Total", "total amount of gas", measure::<Mole>()),
        ],
    ),
    (
        "molar-mass",
        &[
            ("ℳ", "molar mass", measure::<GramPerMole>()),
            ("n", "amount of substance", measure::<Mole>()),
        ],
    ),
    (
        "henry",
        &[
            (
                "C_g",
                "dissolved gas's concentration",
                measure::<MolePerLitre>(),
            ),
            (
                "k",
                "Henry's law constant",
                measure::<MolePerLitreKilopascal>(),
            ),
            ("P_g", "gas's partial pressure", measure::<Kilopascal>()),
        ],
    ),
    (
        "van-der-waals",
        &[
            ("P", "pressure", measure::<Megapascal>()),
            ("V", "volume", measure::<Litre>()),
            (
                "a",
                "pull between molecules",
                measure::<LitreSquaredKilopascalPerMoleSquared>(),
            ),
            ("b", "molecules' own volume", measure::<LitrePerMole>()),
            GAS_CONSTANT,
        ],
    ),
    (
        "gas-molarity",
        &[
            ("M", "molar concentration", measure::<MolePerLitre>()),
            ("n", "amount of gas", measure::<Mole>()),
            ("V", "volume", measure::<Litre>()),
            ("P", "partial pressure", measure::<Kilopascal>()),
            GAS_CONSTANT,
            TEMPERATURE,
        ],
    ),
    (
        "partition-coefficient",
        &[(
            "P_oct/wat",
            "partition coefficient, octanol over water",
            Measure::PURE,
        )],
    ),
    (
        "boiling-point-elevation",
        &[("T_b", "boiling point rise", measure::<Kelvin>())],
    ),
    (
        "freezing-point-depression",
        &[
            ("T_f", "freezing point lowering", measure::<Kelvin>()),
            (
                "K_f",
                "freezing point depression constant",
                measure::<KelvinKilogramPerMole>(),
            ),
        ],
    ),
    (
        "beta-spectrum",
        &[
            ("N", "leptons in each energy bin", Measure::word("leptons")),
            ("C_L", "shape factor", Measure::PURE),
            ("F", "Fermi function", Measure::PURE),
            ("Z", "daughter's protons", Measure::word("protons")),
            (
                "T",
                "lepton's kinetic energy",
                measure::<MegaelectronVolt>(),
            ),
            ("E", "lepton's total energy", measure::<MegaelectronVolt>()),
            ("p", "lepton's momentum", Measure::word("m_e c")),
            (
                "Q",
                "energy the leptons share",
                measure::<MegaelectronVolt>(),
            ),
        ],
    ),
];

/// Letters of an equation that mean another thing than the lens's slider written alike (the
/// source's s an arc length, the lens's s a share of the field): named, not taken for the slider.
const NOT_SLIDER: &[(&str, &str)] = &[("greens-theorem-flux", "s")];

/// Whether `letter` of `formula` is not the slider of the same letter.
pub fn not_slider(formula: &str, letter: &str) -> bool {
    NOT_SLIDER
        .iter()
        .any(|(f, l)| *f == formula && *l == letter)
}

/// Whether a slider's letter and a law's letter are one letter: the slider written as a
/// student reads it (a₁, v₀, θ₁₂), the law's subscript as the law card reads it (a_1, v_0).
pub fn same(slider: &str, law: &str) -> bool {
    if slider == law {
        return true;
    }
    let mut out = String::new();
    let mut low = false;
    for c in slider.chars() {
        let sub = match c {
            '₀'..='₉' => char::from_digit(c as u32 - '₀' as u32, 10),
            _ => None,
        };
        match sub {
            Some(d) => {
                if !low {
                    out.push('_');
                    low = true;
                }
                out.push(d);
            }
            None => {
                low = false;
                out.push(c);
            }
        }
    }
    out == law
}

/// The letters of a pinned law, each once: its names in reading order, then the symbols the
/// pack pins that the reading leaves out. The law card and the census read a law by this.
pub fn of_law(f: &atlas_format::Formula) -> Vec<String> {
    let mut out = f.equation.math.letters();
    for s in &f.symbols {
        if !out.contains(&s.symbol) {
            out.push(s.symbol.clone());
        }
    }
    out
}

/// The slider, among the letters `syms` of a lens's sliders, that sets `letter` of the law
/// `formula`.
pub fn slider(syms: &[&str], formula: &str, letter: &str) -> Option<usize> {
    syms.iter()
        .position(|s| !s.is_empty() && same(s, letter) && !not_slider(formula, letter))
}

/// The name and unit of `letter` in the equation `formula`, when given.
pub fn named(formula: &str, letter: &str) -> Option<(&'static str, &'static str)> {
    NAMED
        .iter()
        .find(|(k, _)| *k == formula)
        .and_then(|(_, list)| list.iter().find(|(l, _, _)| *l == letter))
        .map(|(_, name, unit)| (*name, unit.symbol))
}
