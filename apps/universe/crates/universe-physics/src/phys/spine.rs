//! The spine of physics as data: every concept up to a strong undergraduate foundation, in the
//! order physics is built on the finished mathematics (kinematics; forces; energy and momentum;
//! rotation; gravitation; oscillations; fluids; heat, kinetic theory and statistical mechanics;
//! waves and sound; electricity; magnetism and Maxwell's equations; optics; special relativity;
//! quantum mechanics; atoms and nuclei). Each concept is made of the concepts its lens holds
//! and runs (its `parts`, keys of mathematics' spine, [`universe_math::math::spine`], or of
//! lower physics: what its lens's `built_from` is): every link a part whose code runs; it names the
//! quantities its lens reads (by their unit types, so a unit the spine needs and `units.rs`
//! lacks does not compile) and the sourced equations it is measured against (keys of the pack).
//!
//! What exists is never written here: a concept's lens is looked up ([`Concept::lens`]), and
//! its laws are checked against the pack by the caller that holds it
//! ([`Concept::laws_missing`]). A concept's rung is one more than the highest physics concept
//! it is made of (mathematics lies wholly beneath, so it adds no height). The
//! integrator keeps this table; a writer who holds a new part asks for its line to change.

use crate::Lens;
use crate::units::*;
#[cfg(test)]
use universe_math::math::spine as math;

/// A branch of physics, in the order it is built; each is built only from branches at or
/// before it (and from mathematics).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Branch {
    Kinematics,
    Dynamics,
    Energy,
    Rotation,
    Gravitation,
    Oscillations,
    Fluids,
    Thermal,
    Waves,
    Electricity,
    Magnetism,
    Optics,
    Relativity,
    Quantum,
    Atoms,
}

impl Branch {
    pub const ALL: [Branch; 15] = [
        Branch::Kinematics,
        Branch::Dynamics,
        Branch::Energy,
        Branch::Rotation,
        Branch::Gravitation,
        Branch::Oscillations,
        Branch::Fluids,
        Branch::Thermal,
        Branch::Waves,
        Branch::Electricity,
        Branch::Magnetism,
        Branch::Optics,
        Branch::Relativity,
        Branch::Quantum,
        Branch::Atoms,
    ];
    /// Its name, short, as the home's shelf shows it.
    pub fn shelf(self) -> &'static str {
        match self {
            Branch::Dynamics => "forces",
            Branch::Energy => "energy and momentum",
            Branch::Thermal => "heat",
            Branch::Waves => "waves and sound",
            Branch::Magnetism => "magnetism",
            Branch::Relativity => "relativity",
            Branch::Quantum => "quantum",
            b => b.name(),
        }
    }
    /// Its folder under `phys/`, holding its lenses and their list.
    pub fn dir(self) -> &'static str {
        match self {
            Branch::Kinematics => "kinematics",
            Branch::Dynamics => "dynamics",
            Branch::Energy => "energy",
            Branch::Rotation => "rotation",
            Branch::Gravitation => "gravitation",
            Branch::Oscillations => "oscillations",
            Branch::Fluids => "fluids",
            Branch::Thermal => "thermal",
            Branch::Waves => "waves",
            Branch::Electricity => "electricity",
            Branch::Magnetism => "magnetism",
            Branch::Optics => "optics",
            Branch::Relativity => "relativity",
            Branch::Quantum => "quantum",
            Branch::Atoms => "atoms",
        }
    }
    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Branch::Kinematics => "kinematics",
            Branch::Dynamics => "forces and Newton's laws",
            Branch::Energy => "energy and momentum",
            Branch::Rotation => "rotation",
            Branch::Gravitation => "gravitation",
            Branch::Oscillations => "oscillations",
            Branch::Fluids => "fluids",
            Branch::Thermal => "heat, kinetic theory and statistical mechanics",
            Branch::Waves => "waves and sound",
            Branch::Electricity => "electrostatics and circuits",
            Branch::Magnetism => "magnetism and Maxwell's equations",
            Branch::Optics => "optics",
            Branch::Relativity => "special relativity",
            Branch::Quantum => "quantum mechanics",
            Branch::Atoms => "atoms and nuclei",
        }
    }
}

/// A concept of the spine.
#[derive(Clone, Copy, Debug)]
pub struct Concept {
    /// Its key; the key of the lens that shows it, once written.
    pub key: &'static str,
    pub title: &'static str,
    pub branch: Branch,
    /// The concepts its lens holds and runs (of mathematics, or of physics and lower): its
    /// lens's `built_from`, no more and no less.
    pub parts: &'static [&'static str],
    /// The quantities its lens reads, by their units' types.
    pub units: &'static [Measure],
    /// The sourced equations (keys of the pack) its lens is measured against.
    pub laws: &'static [&'static str],
}

#[allow(clippy::too_many_arguments)]
const fn c(
    key: &'static str,
    title: &'static str,
    branch: Branch,
    parts: &'static [&'static str],
    units: &'static [Measure],
    laws: &'static [&'static str],
) -> Concept {
    Concept {
        key,
        title,
        branch,
        parts,
        units,
        laws,
    }
}

impl Concept {
    /// Its height: one more than the highest concept of this spine it is built from (1 for
    /// none), computed from the links.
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
    /// The lens that shows it, if written.
    pub fn lens(&self) -> Option<&'static Lens> {
        super::lenses().find(|l| l.key == self.key)
    }
    /// Its laws not in the pack (`pinned` says which keys the pack holds).
    pub fn laws_missing(&self, pinned: impl Fn(&str) -> bool) -> Vec<&'static str> {
        self.laws.iter().copied().filter(|k| !pinned(k)).collect()
    }
    /// Every concept it rests on, made of or used, of either level.
    pub fn beneath(&self) -> impl Iterator<Item = &'static str> {
        self.parts.iter().copied()
    }
}

/// The lens that shows concept `key`: its key, title and parts are the concept's, so the
/// spine is their one source. A key not in the spine does not compile (the lens is a `const`,
/// so the search runs, and fails, at compile time).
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
            ..Lens::new(c.key, c.title, crate::Level::Physics, topic, make)
        },
        None => Lens::new(key, "", crate::Level::Physics, topic, make),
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

/// The spine, as a table a report can print: each concept with its rung, what it is built
/// from, and what of it exists. `pinned` says which law keys the pack holds.
pub fn table(pinned: impl Fn(&str) -> bool) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    for b in Branch::ALL {
        let _ = writeln!(s, "\n{}", b.name());
        for c in SPINE.iter().filter(|c| c.branch == b) {
            let lens = if c.lens().is_some() { "lens" } else { "-" };
            let _ = write!(
                s,
                "  {:>2} {:<26} {:<4} made of [{}]",
                c.rung(),
                c.key,
                lens,
                c.parts.join(", "),
            );
            let laws = c.laws_missing(&pinned);
            if !laws.is_empty() {
                let _ = write!(s, "; laws to pin {laws:?}");
            }
            let _ = writeln!(s);
        }
    }
    s
}

/// The lenses of physics the spine does not place, each with why it is retired.
pub static RETIRED: &[(&str, &str)] = &[];

/// The units of a concept's quantities, by type: `u![Metre, Second]`.
macro_rules! u {
    ($($t:ty),* $(,)?) => { &[$(<$t as Unit>::MEASURE),*] };
}

use Branch as B;
#[rustfmt::skip]
pub static SPINE: &[Concept] = &[
    // kinematics
    c("quantities", "Quantities: a number times a unit", B::Kinematics, &["ratio", "decimals", "multiplication"], u![Metre, Second, Kilogram], &[]),
    c("dimensions", "Dimensions: only like adds to like", B::Kinematics, &["small-step", "roots", "quantities", "fractions"], u![Metre, Second, Kilogram, MetrePerSecond], &[]),
    c("position", "Position and displacement", B::Kinematics, &["vector", "vector-sum", "pythagoras", "quantities"], u![Metre], &[]),
    c("velocity", "Velocity: how fast the place changes", B::Kinematics, &["small-step", "vector", "position", "dimensions", "line"], u![Metre, Second, MetrePerSecond], &["average-velocity"]),
    c("acceleration", "Acceleration: how fast the velocity changes", B::Kinematics, &["small-step", "velocity", "derivative-rules"], u![MetrePerSecond, MetrePerSecondSquared], &[]),
    c("constant-acceleration", "Motion at a constant acceleration", B::Kinematics, &["small-step", "acceleration", "accumulation", "antiderivatives", "quadratic"], u![Metre, MetrePerSecond, MetrePerSecondSquared, Second], &["constant-acceleration"]),
    c("free-fall", "Free fall", B::Kinematics, &["small-step", "constant-acceleration", "roots", "quadratic"], u![Metre, MetrePerSecond, MetrePerSecondSquared, Second], &["free-fall"]),
    c("relative-motion", "Relative motion: frames that move", B::Kinematics, &["small-step", "velocity", "vector-sum"], u![MetrePerSecond], &[]),
    c("projectile", "A thrown ball", B::Kinematics, &["small-step", "vector", "pythagoras", "cosine-tangent", "sine", "free-fall", "relative-motion", "quadratic"], u![Metre, MetrePerSecond, Degree, Second], &["projectile-range"]),
    c("circular-motion", "Going round: uniform circular motion", B::Kinematics, &["small-step", "vector", "power", "sine", "velocity", "acceleration", "trig-derivatives", "radians"], u![Metre, RadianPerSecond, MetrePerSecondSquared, Second], &["centripetal-acceleration"]),
    // forces and Newton's laws
    c("force", "Force: a push or a pull, a vector", B::Dynamics, &["small-step", "vector", "vector-sum", "acceleration"], u![Newton], &[]),
    c("newton-first", "Inertia: Newton's first law", B::Dynamics, &["small-step", "vector-sum", "force", "velocity"], u![Newton, MetrePerSecond], &[]),
    c("newton-second", "F = ma: Newton's second law", B::Dynamics, &["small-step", "vector-sum", "acceleration", "newton-first", "euler-method"], u![Newton, Kilogram, MetrePerSecondSquared], &["newtons-second-law"]),
    c("newton-third", "Action and reaction: Newton's third law", B::Dynamics, &["small-step", "vector", "newton-second", "negatives"], u![Newton], &[]),
    c("weight", "Weight: mass times g", B::Dynamics, &["small-step", "multiplication", "newton-second", "free-fall"], u![Newton, Kilogram, MetrePerSecondSquared], &["weight"]),
    c("normal-tension", "Normal force and tension", B::Dynamics, &["small-step", "weight", "vector-sum", "newton-second", "newton-third"], u![Newton], &[]),
    c("free-body", "Free-body diagrams: the forces added", B::Dynamics, &["small-step", "weight", "vector", "linear-system", "vector-sum", "cosine-tangent", "normal-tension"], u![Newton], &[]),
    c("hooke", "Hooke's law: a spring's pull", B::Dynamics, &["small-step", "position", "force", "line", "negatives"], u![Newton, NewtonPerMetre, Metre], &["hookes-law"]),
    c("friction", "Friction: static and kinetic", B::Dynamics, &["small-step", "normal-tension", "order", "inequalities"], u![Newton], &["kinetic-friction", "static-friction"]),
    c("ramp", "A block on a ramp", B::Dynamics, &["small-step", "vector-sum", "vector", "free-body", "friction", "sine", "cosine-tangent"], u![Newton, Degree, MetrePerSecondSquared, Kilogram], &["kinetic-friction"]),
    c("pulley", "Two weights over a pulley", B::Dynamics, &["small-step", "vector-sum", "free-body", "linear-system", "roots"], u![Kilogram, Newton, MetrePerSecondSquared], &["atwood"]),
    c("drag", "Drag: a force that grows with speed", B::Dynamics, &["small-step", "power", "newton-second", "first-order-linear"], u![Newton, MetrePerSecond, KilogramPerCubicMetre, SquareMetre], &["drag-force"]),
    c("terminal-speed", "A falling body reaches its terminal speed", B::Dynamics, &["small-step", "drag", "weight", "roots", "limit"], u![MetrePerSecond, Kilogram, Second], &["terminal-velocity"]),
    c("centripetal-force", "The force that bends a path round", B::Dynamics, &["small-step", "power", "roots", "pythagoras", "newton-second", "inverse-trig", "vector", "circular-motion", "radians"], u![Newton, Metre, MetrePerSecond, Kilogram], &["centripetal-force"]),
    // energy and momentum
    c("work", "Work: force along the way", B::Energy, &["small-step", "vector", "force", "dot-product", "accumulation", "position", "line-integral"], u![Joule, Newton, Metre], &["work"]),
    c("kinetic-energy", "Kinetic energy: the work–energy theorem", B::Energy, &["small-step", "power", "newton-second", "work", "antiderivatives", "chain-rule"], u![Joule, Kilogram, MetrePerSecond], &["kinetic-energy"]),
    c("potential-energy", "Potential energy", B::Energy, &["small-step", "weight", "sine", "work", "dot-product", "potential", "gradient", "line-integral"], u![Joule, Metre, Newton], &["gravitational-potential-energy"]),
    c("spring-energy", "The energy a spring keeps", B::Energy, &["small-step", "hooke", "newton-second", "power", "kinetic-energy", "potential-energy", "antiderivatives"], u![Joule, NewtonPerMetre, Metre], &["spring-potential-energy"]),
    c("energy-conservation", "Energy conserved", B::Energy, &["small-step", "addition", "kinetic-energy", "potential-energy", "fundamental-theorem"], u![Joule], &["mechanical-energy"]),
    c("hilly-track", "A bead on a hilly track", B::Energy, &["small-step", "cosine-tangent", "power", "roots", "graph", "energy-conservation"], u![Joule, MetrePerSecond, Metre], &[]),
    c("potential-well", "Equilibrium and stability in a potential well", B::Energy, &["small-step", "power", "roots", "potential-energy", "taylor", "extrema", "linearization"], u![Joule, Metre, Newton], &[]),
    c("mechanical-power", "Mechanical power: work a second", B::Energy, &["small-step", "vector", "dot-product", "work"], u![Watt, Joule, Second], &["power"]),
    c("dissipation", "Energy lost to friction", B::Energy, &["small-step", "friction", "newton-second", "kinetic-energy", "energy-conservation", "accumulation"], u![Joule], &[]),
    c("momentum", "Momentum", B::Energy, &["small-step", "newton-second", "vector"], u![KilogramMetrePerSecond, Kilogram, MetrePerSecond], &["momentum"]),
    c("impulse", "Impulse: a force over a time", B::Energy, &["small-step", "sine", "newton-second", "momentum", "accumulation", "fundamental-theorem"], u![NewtonSecond, Newton, Second], &["impulse"]),
    c("momentum-conservation", "Momentum conserved", B::Energy, &["small-step", "newton-third", "newton-second", "momentum", "vector-sum"], u![KilogramMetrePerSecond], &["momentum-conservation"]),
    c("carts", "Two carts meet", B::Energy, &["small-step", "vector-sum", "momentum-conservation", "kinetic-energy", "linear-system", "quadratic"], u![Kilogram, MetrePerSecond, Joule], &["elastic-collision"]),
    c("collisions", "Collisions: momentum handed on", B::Energy, &["vector-sum", "kinetic-energy", "dot-product", "roots", "momentum-conservation", "random-walk"], u![KilogramMetrePerSecond, Joule], &[]),
    c("centre-of-mass", "The centre of mass", B::Energy, &["small-step", "newton-second", "newton-third", "vector-sum", "sums", "multiple-integral", "momentum-conservation"], u![Metre, Kilogram], &["centre-of-mass"]),
    c("rocket", "A rocket: mass thrown back", B::Energy, &["small-step", "newton-second", "logarithm", "separable", "momentum-conservation"], u![MetrePerSecond, Kilogram, KilogramPerSecond], &["rocket-equation"]),
    // rotation
    c("angular-motion", "Angle, angular speed and angular acceleration", B::Rotation, &["small-step", "circular-motion", "circle", "radians"], u![Radian, RadianPerSecond, RadianPerSecondSquared], &[]),
    c("torque", "Torque: a force's turn", B::Rotation, &["vector", "force", "position", "cross-product", "sine"], u![NewtonMetre, Newton, Metre], &["torque"]),
    c("seesaw", "Static equilibrium: a seesaw balances", B::Rotation, &["small-step", "torque", "moment-of-inertia", "free-body", "linear-system"], u![NewtonMetre, Kilogram, Metre], &[]),
    c("moment-of-inertia", "Moment of inertia", B::Rotation, &["angular-motion", "power", "sums", "kinetic-energy", "area-volume", "multiple-integral"], u![KilogramSquareMetre, Kilogram, Metre], &["moment-of-inertia"]),
    c("rotational-second-law", "Torque turns: τ = Iα", B::Rotation, &["small-step", "torque", "moment-of-inertia", "angular-motion", "newton-second"], u![NewtonMetre, KilogramSquareMetre, RadianPerSecondSquared], &["rotational-second-law"]),
    c("rolling", "Rolling: energy in turning and going", B::Rotation, &["small-step", "moment-of-inertia", "power", "sine", "kinetic-energy", "energy-conservation", "addition"], u![Joule, RadianPerSecond, MetrePerSecond], &["rotational-kinetic-energy"]),
    c("angular-momentum", "Angular momentum and its conservation", B::Rotation, &["small-step", "pythagoras", "inverse-trig", "vector", "newton-second", "momentum", "cross-product", "torque", "rotational-second-law"], u![KilogramSquareMetrePerSecond, KilogramSquareMetre, RadianPerSecond], &["angular-momentum"]),
    c("precession", "A spinning top precesses", B::Rotation, &["small-step", "moment-of-inertia", "angular-momentum", "pythagoras", "cross-product"], u![KilogramSquareMetrePerSecond, NewtonMetre, RadianPerSecond], &[]),
    c("inertia-tensor", "The inertia tensor and its principal axes", B::Rotation, &["vector", "moment-of-inertia", "eigen", "inverse-trig", "matrix", "order", "angular-momentum", "spectral"], u![KilogramSquareMetre], &[]),
    // gravitation
    c("universal-gravitation", "Newton's law of gravitation", B::Gravitation, &["power", "vector", "newton-second", "centripetal-force", "rational-function"], u![Newton, Kilogram, Metre, NewtonMetreSquaredPerKilogramSquared], &["newton-gravitation"]),
    c("gravitational-field", "The gravitational field", B::Gravitation, &["pythagoras", "universal-gravitation", "inverse-trig", "vector", "vector-sum", "gradient"], u![MetrePerSecondSquared], &[]),
    c("gravitational-potential", "Gravitational potential energy and escape", B::Gravitation, &["small-step", "roots", "power", "gravitational-field", "improper", "potential", "potential-energy"], u![Joule, JoulePerKilogram, MetrePerSecond], &["escape-velocity"]),
    c("shell-theorem", "A sphere pulls as if from its centre", B::Gravitation, &["sine", "cosine-tangent", "power", "roots", "sums", "gravitational-field", "multiple-integral", "divergence-theorem", "change-coordinates"], u![MetrePerSecondSquared, Kilogram, Metre], &[]),
    c("orbit", "A planet keeps Kepler's time", B::Gravitation, &["small-step", "universal-gravitation", "roots", "pythagoras", "inverse-trig", "vector", "angular-momentum", "gravitational-potential", "conics", "polar", "euler-method"], u![AstronomicalUnit, Year, AuPerYear], &["kepler-third"]),
    // oscillations
    c("simple-harmonic", "Simple harmonic motion", B::Oscillations, &["small-step", "hooke", "newton-second", "roots", "oscillator", "trig-derivatives"], u![Metre, Second, Hertz, RadianPerSecond], &["spring-period"]),
    c("hanging-spring", "A mass hung on a spring", B::Oscillations, &["small-step", "weight", "hooke", "newton-second", "simple-harmonic"], u![Kilogram, NewtonPerMetre, Metre, Second], &["spring-period"]),
    c("pendulum", "A pendulum: wide swings and small", B::Oscillations, &["small-step", "oscillator", "simple-harmonic", "sine", "linearization", "taylor", "weight", "angular-motion"], u![Metre, Degree, Second], &["pendulum-period"]),
    c("physical-pendulum", "A swinging body: the physical pendulum", B::Oscillations, &["small-step", "moment-of-inertia", "pendulum"], u![KilogramSquareMetre, Metre, Second], &["physical-pendulum"]),
    c("oscillation-energy", "Energy in an oscillation", B::Oscillations, &["small-step", "kinetic-energy", "spring-energy", "power", "simple-harmonic", "identities"], u![Joule, Metre], &[]),
    c("damped", "Damped oscillations", B::Oscillations, &["small-step", "simple-harmonic", "damped-driven", "newton-second", "characteristic", "growth"], u![Second, KilogramPerSecond, Metre], &["damped-oscillator"]),
    c("resonance", "Resonance: a spring pushed in rhythm", B::Oscillations, &["oscillator", "sine", "cosine-tangent", "damped-driven", "complex-product"], u![Hertz, Metre, Second], &["driven-amplitude"]),
    c("coupled", "Coupled oscillators: normal modes", B::Oscillations, &["small-step", "hooke", "eigen", "simple-harmonic", "superposition", "linear-ode-systems"], u![Hertz, Metre, NewtonPerMetre], &[]),
    // fluids
    c("density-pressure", "Density and pressure", B::Fluids, &["weight", "fractions", "force", "ratio"], u![KilogramPerCubicMetre, Pascal, Newton, SquareMetre], &["pressure-definition"]),
    c("depth", "Pressure grows with depth", B::Fluids, &["small-step", "density-pressure", "accumulation", "weight", "line"], u![Pascal, Metre, KilogramPerCubicMetre], &["hydrostatic-pressure"]),
    c("hydraulic-press", "Pascal's principle: the hydraulic press", B::Fluids, &["small-step", "power", "density-pressure", "depth", "ratio"], u![Newton, SquareMetre, Pascal], &["pascal-principle"]),
    c("buoyancy", "A block finds its level", B::Fluids, &["small-step", "depth", "area-volume"], u![Newton, KilogramPerCubicMetre, CubicMetre], &["buoyancy"]),
    c("flow-continuity", "Flow: what goes in comes out", B::Fluids, &["small-step", "power", "flux", "velocity", "density-pressure"], u![CubicMetrePerSecond, SquareMetre, MetrePerSecond], &["flow-continuity"]),
    c("bernoulli", "Bernoulli's equation", B::Fluids, &["small-step", "addition", "power", "flow-continuity", "depth", "energy-conservation", "line-integral"], u![Pascal, MetrePerSecond, Metre], &["bernoulli"]),
    c("venturi", "A liquid speeds through a narrow place", B::Fluids, &["small-step", "bernoulli", "ratio", "cosine-tangent", "power"], u![Pascal, MetrePerSecond, SquareMetre], &["bernoulli"]),
    c("draining-tank", "A tank empties through a hole", B::Fluids, &["small-step", "bernoulli", "separable"], u![Metre, Second, MetrePerSecond], &["bernoulli", "torricelli"]),
    c("viscosity", "Viscosity: layers dragging layers", B::Fluids, &["small-step", "partial-derivative", "ratio"], u![PascalSecond, Newton, MetrePerSecond], &["viscosity"]),
    c("pipe-flow", "A liquid in a pipe", B::Fluids, &["small-step", "viscosity", "power", "multiple-integral", "depth"], u![CubicMetrePerSecond, Pascal, PascalSecond, Metre], &["poiseuille"]),
    c("surface-tension", "Surface tension", B::Fluids, &["power", "density-pressure", "area-volume", "potential-energy"], u![NewtonPerMetre, Pascal, Metre], &["surface-tension"]),
    c("navier-stokes", "The Navier–Stokes equation", B::Fluids, &["small-step", "viscosity", "laplacian", "partial-derivative", "gradient"], u![MetrePerSecond, Pascal, PascalSecond], &[]),
    // heat, kinetic theory and statistical mechanics
    c("temperature", "Temperature and thermal equilibrium", B::Thermal, &["small-step", "line", "first-order-linear"], u![Kelvin, DegreeCelsius], &["celsius-kelvin"]),
    c("thermal-expansion", "Thermal expansion", B::Thermal, &["small-step", "temperature", "linearization"], u![Metre, PerKelvin, Kelvin], &["thermal-expansion"]),
    c("heat-capacity", "Heat and heat capacity", B::Thermal, &["small-step", "work", "linear-equation", "temperature"], u![Joule, JoulePerKilogramKelvin, Kelvin, Kilogram], &["specific-heat"]),
    c("phase-change", "Latent heat: melting and boiling", B::Thermal, &["small-step", "heat-capacity", "order", "linear-equation"], u![Joule, JoulePerKilogram, Kelvin], &["latent-heat"]),
    c("conduction", "Heat conducted through a wall", B::Thermal, &["small-step", "fick", "heat-capacity", "heat-equation"], u![Watt, WattPerMetreKelvin, Kelvin, Metre], &["heat-conduction"]),
    c("cooling", "A hot block cools through a bar", B::Thermal, &["fick", "small-step", "conduction", "first-order-linear", "growth"], u![Kelvin, Second, Watt], &["newton-cooling"]),
    c("thermal-radiation", "Heat radiated: the Stefan–Boltzmann law", B::Thermal, &["small-step", "power", "temperature"], u![WattPerSquareMetre, Kelvin], &["stefan-boltzmann"]),
    c("gas-speeds", "A gas finds its speeds", B::Thermal, &["collisions", "roots", "gaussian", "density", "random-walk", "temperature"], u![MetrePerSecond, Kelvin, Dalton], &["maxwell-boltzmann", "rms-speed"]),
    c("thermal-contact", "Heat: hot and cold come to one temperature", B::Thermal, &["collisions", "heat-capacity", "expectation"], u![Kelvin, Joule], &[]),
    c("pressure", "Pressure: a gas pushing on its lid", B::Thermal, &["gas-speeds", "momentum", "expectation", "density-pressure", "large-numbers"], u![Pascal, Kelvin, CubicMetre, Mole], &["ideal-gas"]),
    c("meetings", "How often molecules meet", B::Thermal, &["gas-speeds", "poisson", "exponential"], u![Metre, Second, PerSecond], &["mean-free-path"]),
    c("equipartition", "Equipartition: energy shared among the motions", B::Thermal, &["gas-speeds", "roots", "expectation", "gaussian", "density"], u![Joule, Kelvin], &["equipartition"]),
    c("first-law", "The first law: heat, work and internal energy", B::Thermal, &["small-step", "pressure", "line-integral", "work", "heat-capacity", "energy-conservation", "accumulation"], u![Joule, Pascal, CubicMetre], &["first-law"]),
    c("adiabatic", "Squeezing a gas warms it", B::Thermal, &["pressure", "equipartition", "logarithm", "exponential-function", "separable", "exponent-laws", "first-law"], u![Pascal, CubicMetre, Kelvin], &["adiabatic"]),
    c("heat-engine", "Heat engines and Carnot's cycle", B::Thermal, &["small-step", "adiabatic", "division", "log-function", "first-law", "ratio", "exponential-function", "accumulation"], u![Joule, Kelvin, Pascal, CubicMetre], &["carnot-efficiency"]),
    c("second-law", "Entropy and the second law", B::Thermal, &["small-step", "conduction", "logarithm", "accumulation", "heat-engine"], u![JoulePerKelvin, Joule, Kelvin], &["entropy-change"]),
    c("spreading-gas", "A gas spreads into the empty half", B::Thermal, &["random-walk", "entropy", "binomial", "pressure", "large-numbers"], u![Second, Pascal], &[]),
    c("boltzmann-entropy", "Entropy counts the ways: S = k ln W", B::Thermal, &["spreading-gas", "choosing", "log-function", "entropy", "second-law"], u![JoulePerKelvin], &["boltzmann-entropy"]),
    c("boltzmann-factor", "The Boltzmann factor: chance falls with energy", B::Thermal, &["choosing", "boltzmann-entropy", "exponential-function", "density", "expectation", "potential-energy"], u![Joule, Kelvin], &["boltzmann"]),
    c("settling", "Grains settle in water", B::Thermal, &["random-walk", "boltzmann-factor", "weight", "buoyancy"], u![Micrometre, Kelvin], &["boltzmann"]),
    c("partition-function", "The partition function", B::Thermal, &["boltzmann-factor", "power", "sums", "log-function", "geometric-series"], u![Joule, Kelvin], &["partition-function"]),
    c("helmholtz", "Free energy: energy against entropy", B::Thermal, &["log-function", "partial-derivative", "partition-function", "extrema"], u![Joule, JoulePerKelvin, Kelvin], &["helmholtz-energy"]),
    c("diffusion", "Brownian motion: specks kicked by water", B::Thermal, &["random-walk", "equipartition", "roots", "gaussian", "density", "diffusion-equation"], u![SquareMetrePerSecond, Micrometre, Second], &["einstein-diffusion"]),
    c("fick", "Flow through a layer", B::Thermal, &["random-walk", "gradient", "diffusion", "diffusion-equation"], u![SquareMetrePerSecond, Millimolar, Micrometre], &["fick"]),
    // waves and sound
    c("wave-motion", "A travelling wave", B::Waves, &["sine", "simple-harmonic", "wave-equation", "transformations"], u![Metre, Hertz, MetrePerSecond], &["wave-speed"]),
    c("string-wave", "The speed of a wave on a string", B::Waves, &["small-step", "roots", "newton-second", "wave-equation", "partial-derivative"], u![MetrePerSecond, Newton, GramPerMetre], &["string-wave-speed"]),
    c("wave-energy", "Energy and intensity of a wave", B::Waves, &["string-wave", "wave-motion", "partial-derivative", "power", "accumulation", "oscillation-energy"], u![WattPerSquareMetre, Watt], &["intensity"]),
    c("interference", "Interference: waves add", B::Waves, &["pythagoras", "wave-motion", "superposition", "identities"], u![Metre, Radian], &[]),
    c("standing-wave", "A string finds its standing waves", B::Waves, &["wave-equation", "string-wave", "sine", "interference", "separation"], u![Hertz, Metre, MetrePerSecond], &["standing-wave"]),
    c("beats", "Two notes beating", B::Waves, &["superposition", "identities", "interference"], u![Hertz, Second], &["beat-frequency"]),
    c("sound-waves", "Sound: a wave of pressure", B::Waves, &["small-step", "roots", "wave-equation", "density-pressure"], u![Pascal, MetrePerSecond, Hertz], &["speed-of-sound"]),
    c("sound", "Sound fades with distance", B::Waves, &["poisson", "roots", "cosine-tangent", "sine", "dot-product", "log-function", "area-volume"], u![Decibel, WattPerSquareMetre, Metre], &["decibel"]),
    c("closed-pipe", "A pipe closed at one end rings", B::Waves, &["wave-equation", "standing-wave", "sound-waves", "separation"], u![Hertz, Metre], &["closed-pipe"]),
    c("doppler", "A siren driving past", B::Waves, &["sine", "sound-waves", "relative-motion", "rational-function"], u![Hertz, MetrePerSecond], &["doppler"]),
    c("echo", "An echo from inside the body", B::Waves, &["wave-equation", "exponential-function", "ratio", "sound-waves"], u![Microsecond, Millimetre, MetrePerSecond], &["acoustic-impedance"]),
    c("dispersion", "Dispersion: group and phase velocity", B::Waves, &["roots", "cosine-tangent", "identities", "interference", "taylor", "fourier-transform", "pythagoras"], u![MetrePerSecond, PerMetre, RadianPerSecond], &["group-velocity"]),
    c("wave-spectrum", "A wave as a sum of sines", B::Waves, &["sine", "fourier", "discrete-fourier"], u![Hertz, Metre], &[]),
    // electrostatics and circuits
    c("electric-charge", "Electric charge, conserved and counted", B::Electricity, &["small-step", "addition", "division", "counting", "negatives", "quantities"], u![Coulomb, ElementaryCharge], &["charge-quantization"]),
    c("charges", "Two charges push apart", B::Electricity, &["small-step", "electric-charge", "sine", "power", "weight", "vector", "vector-sum", "dot-product", "newton-second"], u![Newton, Coulomb, Metre], &["coulomb"]),
    c("electric-field", "The electric field", B::Electricity, &["pythagoras", "charges", "inverse-trig", "vector", "vector-sum"], u![VoltPerMetre, Coulomb], &["electric-field"]),
    c("gauss-law", "Gauss's law", B::Electricity, &["vector", "electric-field", "flux", "accumulation", "divergence-theorem", "divergence"], u![VoltMetre, Coulomb, FaradPerMetre], &["gauss-law"]),
    c("electric-potential", "Electric potential and voltage", B::Electricity, &["small-step", "electric-field", "line-integral", "potential-energy", "potential", "gradient"], u![Volt, Joule, Coulomb], &["electric-potential"]),
    c("plates", "A charge between two plates", B::Electricity, &["small-step", "electric-potential", "line"], u![Volt, VoltPerMetre, Metre, Joule], &["potential-energy"]),
    c("conductors", "Conductors: the charge goes to the outside", B::Electricity, &["small-step", "power", "gauss-law", "electric-potential", "divergence-theorem", "laplacian"], u![CoulombPerSquareMetre, Volt], &[]),
    c("laplace-potential", "Potential found from Laplace's equation", B::Electricity, &["small-step", "conductors", "laplace-equation", "separation"], u![Volt, Metre], &[]),
    c("capacitance", "Capacitance", B::Electricity, &["power", "gauss-law", "electric-potential", "ratio", "multiple-integral"], u![Farad, Coulomb, Volt, FaradPerMetre], &["capacitance", "parallel-plate-capacitor"]),
    c("electric-dipole", "A dipole in a field", B::Electricity, &["small-step", "electric-field", "vector", "torque", "cross-product", "taylor"], u![CoulombMetre, NewtonMetre, VoltPerMetre], &["dipole-torque"]),
    c("dielectrics", "Dielectrics: a capacitor filled", B::Electricity, &["ratio", "electric-dipole", "gauss-law", "electric-potential", "capacitance"], u![Farad, Pure], &["dielectric-constant"]),
    c("electric-current", "Current: charge a second", B::Electricity, &["small-step", "power", "vector", "flux", "electric-charge"], u![Ampere, Coulomb, Second], &["current"]),
    c("ohm", "Ohm's law: electrons knocked about", B::Electricity, &["random-walk", "roots", "electric-potential", "electric-current", "ratio", "line"], u![Ohm, Volt, Ampere, OhmMetre], &["resistance", "ohms-law"]),
    c("series-wires", "Two wires end to end", B::Electricity, &["addition", "ohm"], u![Ohm, Volt, Ampere], &["ohms-law", "series-resistors"]),
    c("parallel-wires", "Two wires side by side", B::Electricity, &["ohm", "fractions"], u![Ohm, Ampere], &["parallel-resistors"]),
    c("electric-power", "Electric power: a wire warms", B::Electricity, &["small-step", "multiplication", "ohm", "power", "mechanical-power"], u![Watt, Volt, Ampere, Ohm], &["electric-power"]),
    c("emf", "A battery: its EMF and inner resistance", B::Electricity, &["linear-equation", "ohm"], u![Volt, Ohm, Ampere], &["terminal-voltage"]),
    c("kirchhoff", "Kirchhoff's rules: a network solved", B::Electricity, &["small-step", "ohm", "linear-system", "series-wires", "elimination", "inverse-matrix", "parallel-wires", "emf"], u![Ampere, Volt, Ohm], &["kirchhoff-junction", "kirchhoff-loop"]),
    c("rc-circuit", "A capacitor filling", B::Electricity, &["small-step", "capacitance", "ohm", "first-order-linear", "growth"], u![Coulomb, Second, Ohm, Farad, Volt], &["rc-charging"]),
    c("capacitor-energy", "The energy a capacitor keeps", B::Electricity, &["small-step", "rc-circuit", "capacitance", "ohm", "power", "accumulation"], u![Joule, Farad, Volt], &["capacitor-energy"]),
    // magnetism and Maxwell's equations
    c("magnetic-force", "The magnetic force on a moving charge", B::Magnetism, &["vector", "cross-product", "electric-field"], u![Newton, Tesla, Coulomb, MetrePerSecond], &["lorentz-force"]),
    c("magnetic-circle", "A charge circles in a magnetic field", B::Magnetism, &["small-step", "vector", "magnetic-force", "cross-product", "dot-product", "inverse-trig", "pythagoras", "circle", "centripetal-force"], u![Metre, Tesla, CoulombPerKilogram, MetrePerSecond], &["cyclotron-radius"]),
    c("mass-spectrometer", "Ions sorted by mass", B::Magnetism, &["magnetic-circle", "ratio", "roots"], u![Dalton, Millitesla, Volt, Metre], &["cyclotron-radius"]),
    c("force-on-wire", "The force on a current", B::Magnetism, &["small-step", "electric-current", "vector", "magnetic-force", "accumulation", "newton-second", "line-integral"], u![Newton, Ampere, Tesla, Metre], &["force-on-wire"]),
    c("motor", "A loop turned: the motor", B::Magnetism, &["small-step", "vector", "force-on-wire", "sine", "torque", "cross-product", "order"], u![NewtonMetre, AmpereSquareMetre, Tesla], &["magnetic-torque"]),
    c("biot-savart", "The field of a current: Biot–Savart", B::Magnetism, &["pythagoras", "cross-product", "power", "line-integral", "accumulation", "improper", "vector", "force-on-wire"], u![Tesla, Ampere, Metre, HenryPerMetre], &["biot-savart", "wire-field"]),
    c("ampere-law", "Ampère's law", B::Magnetism, &["vector", "pythagoras", "biot-savart", "cross-product", "line-integral", "accumulation", "stokes", "curl"], u![Tesla, Ampere, Metre], &["ampere-law"]),
    c("solenoid", "The solenoid", B::Magnetism, &["small-step", "biot-savart", "accumulation", "ampere-law", "line-integral"], u![Tesla, Ampere, PerMetre], &["solenoid-field"]),
    c("parallel-currents", "Two currents pull together", B::Magnetism, &["small-step", "biot-savart", "vector", "force-on-wire", "cross-product"], u![Newton, Ampere, Metre], &["parallel-currents"]),
    c("magnetic-materials", "Magnetic materials", B::Magnetism, &["solenoid", "exponential-function", "coin", "expectation", "large-numbers", "vector-sum", "motor"], u![Tesla, AmperePerMetre, Pure], &[]),
    c("faraday", "Faraday's law: a changing flux drives a current", B::Magnetism, &["sine", "solenoid", "vector", "flux", "stokes"], u![Weber, Volt, Second], &["faraday"]),
    c("induction", "A magnet falls through a coil", B::Magnetism, &["small-step", "power", "faraday", "ohm", "dot-product"], u![Volt, Microweber, Ampere, MetrePerSecond], &["faraday", "lenz"]),
    c("generator", "A generator: a coil turned in a field", B::Magnetism, &["sine", "trig-derivatives", "faraday", "motor"], u![Volt, RadianPerSecond, Tesla], &["generator-emf"]),
    c("inductance", "Inductance: the RL circuit", B::Magnetism, &["small-step", "ohm", "faraday", "first-order-linear", "growth"], u![Henry, Ampere, Second, Ohm], &["inductance", "rl-current"]),
    c("transformer", "The transformer", B::Magnetism, &["small-step", "sine", "inductance", "ratio"], u![Volt, Pure], &["transformer"]),
    c("lc-circuit", "An LC circuit rings", B::Magnetism, &["small-step", "capacitance", "inductance", "power", "simple-harmonic", "oscillator", "characteristic"], u![Henry, Farad, Hertz, Coulomb], &["lc-frequency"]),
    c("ac-circuits", "Alternating current: impedance and resonance", B::Magnetism, &["small-step", "euler-formula", "ohm", "capacitance", "inductance", "complex-product", "roots", "lc-circuit", "resonance", "rc-circuit", "damped-driven"], u![Ohm, Hertz, Volt, Ampere], &["impedance", "rlc-resonance"]),
    c("displacement-current", "Displacement current", B::Magnetism, &["small-step", "capacitance", "ohm", "gauss-law", "vector", "flux", "ampere-law"], u![Ampere, VoltMetre], &["displacement-current"]),
    c("maxwell", "Maxwell's equations", B::Magnetism, &["small-step", "order", "sine", "curl", "divergence", "gauss-law", "faraday", "stokes", "divergence-theorem", "displacement-current"], u![VoltPerMetre, Tesla, Coulomb, Ampere], &["maxwell-equations"]),
    c("em-wave", "Light: a wave of electric and magnetic fields", B::Magnetism, &["small-step", "roots", "power", "cosine-tangent", "curl", "maxwell", "wave-equation", "laplacian", "wave-motion"], u![MetrePerSecond, VoltPerMetre, Tesla, Nanometre], &["speed-of-light", "em-wave"]),
    c("poynting", "Light carries energy and pushes", B::Magnetism, &["small-step", "em-wave", "sine", "vector", "cross-product", "wave-energy", "expectation"], u![WattPerSquareMetre, Pascal], &["poynting", "radiation-pressure"]),
    // optics
    c("polariser", "Light through turned filters", B::Optics, &["coin", "projection", "cosine-tangent", "sine", "pythagoras", "power", "em-wave"], u![Degree, Percent], &["malus"]),
    c("reflection", "Reflection: the angle returned", B::Optics, &["vector", "dot-product", "cross-product", "order", "inverse-trig", "linear-map", "em-wave"], u![Degree], &["law-of-reflection"]),
    c("refraction", "Light takes the quickest way", B::Optics, &["small-step", "em-wave", "sine", "inverse-trig", "pythagoras", "extrema"], u![Degree, Pure], &["snell", "refractive-index"]),
    c("fibre", "Light kept inside a fibre", B::Optics, &["refraction", "inverse-trig"], u![Degree, Pure], &["critical-angle"]),
    c("prism", "A prism splits the colours", B::Optics, &["power", "dispersion", "sine", "refraction", "roots", "inverse-trig"], u![Degree, Nanometre], &[]),
    c("mirror", "A curved mirror makes an image", B::Optics, &["vector-sum", "reflection", "pythagoras", "rational-function", "conics"], u![Centimetre, Pure], &["mirror-equation", "magnification"]),
    c("thin-lens", "A lens makes an image", B::Optics, &["refraction", "rational-function", "linearization", "pythagoras", "roots"], u![Centimetre, Dioptre, Pure], &["thin-lens", "magnification"]),
    c("optical-instruments", "Lenses together: eye, microscope, telescope", B::Optics, &["thin-lens", "linear-map", "matrix-product"], u![Centimetre, Dioptre, Pure], &["lens-power"]),
    c("huygens", "Huygens' principle: every point a source", B::Optics, &["sine", "interference", "superposition", "vector-sum", "power", "em-wave"], u![Nanometre, Radian], &[]),
    c("double-slit", "Light through two slits", B::Optics, &["pythagoras", "huygens", "superposition", "power", "identities"], u![Nanometre, Millimetre, Degree], &["double-slit"]),
    c("single-slit", "Light through one slit", B::Optics, &["vector-sum", "huygens", "sine", "vector", "power", "accumulation", "fourier-transform"], u![Nanometre, Micrometre, Degree], &["single-slit-minima"]),
    c("grating", "The diffraction grating", B::Optics, &["sine", "double-slit", "roots-of-unity", "power", "geometric-series", "sums"], u![Nanometre, Degree, PerMetre], &["grating"]),
    c("thin-film", "Light off a thin film", B::Optics, &["superposition", "interference", "refraction", "identities"], u![Nanometre, Pure], &["thin-film"]),
    c("resolution", "How fine a lens can see", B::Optics, &["thin-lens", "single-slit", "sine", "cosine-tangent", "accumulation", "power", "change-coordinates", "fourier-transform"], u![Radian, Nanometre, Millimetre], &["rayleigh-criterion"]),
    // special relativity
    c("light-postulate", "Light's speed is the same for everyone", B::Relativity, &["small-step", "em-wave", "relative-motion", "ratio"], u![MetrePerSecond], &["relativity-postulates"]),
    c("time-dilation", "Moving clocks run slow", B::Relativity, &["small-step", "light-postulate", "pythagoras", "roots"], u![Second, MetrePerSecond, Pure], &["time-dilation"]),
    c("length-contraction", "Moving rods are shorter", B::Relativity, &["small-step", "time-dilation"], u![Metre, Pure], &["length-contraction"]),
    c("lorentz", "The Lorentz transformation", B::Relativity, &["small-step", "length-contraction", "matrix", "linear-map", "determinant"], u![Metre, Second, Pure], &["lorentz-transformation"]),
    c("simultaneity", "At the same time is not the same for all", B::Relativity, &["small-step", "lorentz", "linear-map", "matrix"], u![Second, Metre], &[]),
    c("velocity-addition", "Speeds add, but never past light's", B::Relativity, &["small-step", "rational-function", "time-dilation", "limit", "lorentz"], u![MetrePerSecond], &["relativistic-velocity-addition"]),
    c("spacetime-interval", "Spacetime and the interval", B::Relativity, &["sine", "lorentz", "dot-product", "conics", "spectral"], u![Metre, Second], &["spacetime-interval"]),
    c("relativistic-momentum", "Momentum and energy at speed", B::Relativity, &["small-step", "power", "roots", "momentum", "lorentz", "kinetic-energy", "taylor"], u![KilogramMetrePerSecond, Joule, MegaelectronVolt], &["relativistic-momentum", "relativistic-energy"]),
    c("mass-energy", "Mass is energy: E = mc²", B::Relativity, &["small-step", "time-dilation", "power", "relativistic-momentum", "multiplication"], u![Joule, Kilogram, MegaelectronVolt], &["mass-energy"]),
    c("relativistic-doppler", "Light's colour from a moving source", B::Relativity, &["lorentz", "doppler", "ratio"], u![Hertz, Nanometre, Pure], &["relativistic-doppler"]),
    // quantum mechanics
    c("blackbody", "A glowing body: Planck's quanta", B::Quantum, &["power", "em-wave", "boltzmann-factor", "geometric-series", "extrema", "improper", "thermal-radiation", "power-series"], u![Kelvin, Nanometre, JouleSecond, WattPerSquareMetre], &["planck", "wien"]),
    c("photoelectric", "Light frees electrons", B::Quantum, &["poisson", "power", "blackbody", "line"], u![ElectronVolt, TenFourteenHertz, Volt], &["photoelectric"]),
    c("compton", "Photons carry momentum: Compton's shift", B::Quantum, &["photoelectric", "cosine-tangent", "mass-energy", "vector", "momentum-conservation", "dot-product", "roots"], u![Picometre, Degree], &["compton"]),
    c("de-broglie", "Matter is a wave too: de Broglie", B::Quantum, &["roots", "ratio", "compton", "interference"], u![Nanometre, KilogramMetrePerSecond, JouleSecond], &["de-broglie"]),
    c("uncertainty", "The uncertainty principle", B::Quantum, &["de-broglie", "power", "roots", "gaussian", "covariance", "fourier-transform"], u![Metre, KilogramMetrePerSecond, JouleSecond], &["uncertainty"]),
    c("wavefunction", "The wavefunction: chance as a wave", B::Quantum, &["de-broglie", "power", "cosine-tangent", "density", "complex", "multiple-integral"], u![PerMetre, Metre], &["born-rule"]),
    c("schrodinger", "The Schrödinger equation", B::Quantum, &["small-step", "roots", "power", "exponential-function", "cosine-tangent", "sine", "wavefunction", "energy-conservation", "partial-derivative", "separation"], u![Joule, ElectronVolt, Metre, Second], &["schrodinger"]),
    c("matter-wave", "A wave of matter in a box", B::Quantum, &["small-step", "schrodinger", "fourier", "separation"], u![ElectronVolt, Nanometre, Femtosecond], &["particle-in-box"]),
    c("finite-well", "A shallow well: the wave leaks out", B::Quantum, &["matter-wave", "roots", "cosine-tangent", "sine", "exponential-function", "newton-method"], u![ElectronVolt, Nanometre], &[]),
    c("tunnelling", "Tunnelling through a barrier", B::Quantum, &["small-step", "roots", "order", "power", "exponential-function", "cosine-tangent", "sine", "wavefunction", "finite-well"], u![ElectronVolt, Nanometre, Percent], &["tunnelling"]),
    c("quantum-oscillator", "The quantum oscillator", B::Quantum, &["matter-wave", "roots", "gaussian", "polynomials", "simple-harmonic"], u![ElectronVolt, RadianPerSecond, Nanometre], &["quantum-oscillator"]),
    c("operators", "Observables as operators: expected values", B::Quantum, &["de-broglie", "power", "roots", "cosine-tangent", "sine", "expectation", "schrodinger", "spectral", "orthogonal-functions"], u![ElectronVolt, Metre], &["expectation-value"]),
    c("measurement", "Superposition and measurement", B::Quantum, &["complex", "roots", "projection", "coin", "operators"], u![Pure], &[]),
    c("quantum-angular-momentum", "Angular momentum in quanta", B::Quantum, &["roots", "inverse-trig", "pythagoras", "operators", "cosine-tangent", "sine", "eigen", "legendre", "power-series", "orthogonal-functions", "angular-momentum", "spherical-harmonics"], u![JouleSecond], &["angular-momentum-quantization"]),
    c("spin", "Spin: two states", B::Quantum, &["cosine-tangent", "coin", "power", "expectation", "matrix", "complex-eigen", "two-state", "quantum-angular-momentum"], u![JouleSecond, ElectronVolt, Tesla], &["spin"]),
    // atoms and nuclei
    c("rutherford", "A charge flung past a nucleus", B::Atoms, &["small-step", "charges", "roots", "polar", "inverse-trig", "angular-momentum", "momentum-conservation", "conics"], u![Femtometre, MegaelectronVolt, Degree], &["coulomb", "rutherford-scattering"]),
    c("bohr", "Bohr's atom", B::Atoms, &["de-broglie", "fractions", "power", "centripetal-force", "charges", "roots", "pythagoras"], u![ElectronVolt, BohrRadius, Nanometre], &["bohr-energy", "rydberg"]),
    c("spectra", "Line spectra", B::Atoms, &["bohr", "power", "fractions", "grating"], u![Nanometre, ElectronVolt], &["rydberg"]),
    c("hydrogen-atom", "The hydrogen atom from Schrödinger's equation", B::Atoms, &["matter-wave", "quantum-angular-momentum", "roots", "bohr", "schrodinger", "laguerre", "spherical-harmonics", "power", "exponential-function"], u![ElectronVolt, BohrRadius], &["hydrogen-energy"]),
    c("exclusion", "The exclusion principle: shells fill", B::Atoms, &["sums", "power", "spin", "counting", "hydrogen-atom"], u![ElectronVolt, Pure], &["pauli-exclusion"]),
    c("laser", "Stimulated emission: the laser", B::Atoms, &["small-step", "mass-action", "spectra", "boltzmann-factor"], u![Nanometre, Watt, PerSecond], &["stimulated-emission"]),
    c("binding-energy", "The nucleus: its size and binding energy", B::Atoms, &["mass-energy", "roots", "power"], u![MegaelectronVolt, Femtometre, Dalton], &["binding-energy", "nuclear-radius"]),
    c("radioactive-decay", "Radioactive decay, nucleus by nucleus", B::Atoms, &["exponential", "growth", "poisson", "binding-energy", "alpha-decay"], u![Second, Becquerel, Pure], &["radioactive-decay", "half-life"]),
    c("decay-chain", "A nucleus whose daughter decays too", B::Atoms, &["radioactive-decay", "exponential", "linear-ode-systems", "alpha-decay", "beta-decay"], u![Minute, Pure], &["decay-chain"]),
    c("dating", "A thing's age from what is left", B::Atoms, &["radioactive-decay", "logarithm", "beta-decay"], u![Year, Percent], &["radioactive-decay"]),
    c("decay-kinds", "Alpha and beta decay", B::Atoms, &["binding-energy", "tunnelling", "alpha-decay", "beta-decay", "mass-energy"], u![MegaelectronVolt], &["alpha-decay", "beta-decay"]),
    c("alpha-decay", "Alpha decay: the half-life from tunnelling", B::Atoms, &["binding-energy", "charges", "potential-energy", "accumulation", "finite-well", "tunnelling", "kinetic-energy", "log-function", "centre-of-mass"], u![MegaelectronVolt, Femtometre, Second, Year], &["half-life", "alpha-barrier-width"]),
    c("beta-decay", "Beta decay: the half-life from Fermi's rule", B::Atoms, &["mass-energy", "roots", "charges", "exponential-function", "accumulation", "log-function", "power"], u![MegaelectronVolt, Second, Pure], &["beta-spectrum", "fermi-function"]),
    c("fission-fusion", "Fission and fusion", B::Atoms, &["binding-energy", "ratio"], u![MegaelectronVolt, Dalton], &["q-value"]),
];

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::{HashMap, HashSet};

    #[test]
    fn every_concept_is_built_only_from_concepts_beneath_it() {
        let mut keys = HashSet::new();
        for c in SPINE {
            assert!(keys.insert(c.key), "{} twice", c.key);
            assert!(
                math::concept(c.key).is_none(),
                "{} is a key of mathematics too",
                c.key
            );
        }
        for c in SPINE {
            for k in c.beneath() {
                if math::concept(k).is_some() {
                    continue;
                }
                let Some(f) = concept(k) else {
                    panic!("{} rests on {k}, in neither spine", c.key);
                };
                assert!(
                    f.branch <= c.branch,
                    "{} ({:?}) is built from {k} of a later branch ({:?})",
                    c.key,
                    c.branch,
                    f.branch
                );
            }
        }
    }

    #[test]
    fn the_spine_has_no_cycle() {
        fn visit<'a>(k: &'a str, open: &mut HashMap<&'a str, bool>, path: &mut Vec<&'a str>) {
            match open.get(k) {
                Some(true) => panic!("a cycle: {} → {k}", path.join(" → ")),
                Some(false) => return,
                None => {}
            }
            open.insert(k, true);
            path.push(k);
            for f in concept(k).into_iter().flat_map(Concept::beneath) {
                if concept(f).is_some() {
                    visit(f, open, path);
                }
            }
            path.pop();
            open.insert(k, false);
        }
        let mut open = HashMap::new();
        for c in SPINE {
            visit(c.key, &mut open, &mut Vec::new());
        }
        assert_eq!(open.len(), SPINE.len());
    }

    #[test]
    fn every_lens_of_physics_is_placed_or_retired_and_made_by_its_concept() {
        let mut wrong = Vec::new();
        for l in super::super::lenses() {
            if RETIRED.iter().any(|(k, _)| *k == l.key) {
                continue;
            }
            let Some(c) = concept(l.key) else {
                wrong.push(format!("{} is neither in the spine nor retired", l.key));
                continue;
            };
            if (l.title, l.built_from) != (c.title, c.parts) {
                wrong.push(format!("{} is not made by lens_of", l.key));
            }
            if let Some(f) = l.formula.filter(|f| !c.laws.contains(f)) {
                wrong.push(format!("{} is measured against {f}, not named", l.key));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        for (k, why) in RETIRED {
            assert!(concept(k).is_none() && !why.is_empty(), "{k}");
        }
    }

    #[test]
    fn each_branch_folder_holds_only_its_own_concepts() {
        assert_eq!(super::super::LENSES.len(), Branch::ALL.len());
        for (list, b) in super::super::LENSES.iter().zip(Branch::ALL) {
            for l in *list {
                let at = concept(l.key).map(|c| c.branch);
                assert_eq!(at, Some(b), "{} is listed in phys/{}", l.key, b.dir());
            }
        }
    }

    #[test]
    fn a_concept_is_made_of_what_its_lens_holds() {
        let mut wrong = Vec::new();
        for c in SPINE {
            let Some(l) = c.lens() else { continue };
            let (mut parts, mut held) = (c.parts.to_vec(), l.built_from.to_vec());
            parts.sort_unstable();
            held.sort_unstable();
            if parts != held {
                wrong.push(format!("{}: made of {parts:?}, holds {held:?}", c.key));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn every_concept_names_its_quantities() {
        for c in SPINE {
            assert!(!c.units.is_empty(), "{} reads no quantity", c.key);
        }
    }

    #[test]
    fn the_table_prints_every_concept() {
        let t = table(|_| false);
        for c in SPINE {
            assert!(t.contains(c.key), "{}", c.key);
        }
    }
}
