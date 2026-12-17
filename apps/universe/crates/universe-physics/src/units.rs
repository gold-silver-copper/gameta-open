//! The named dimensions and units: physics is where quantities first have them. Each unit is a
//! type with its dimension, its size in the coherent SI unit, and the symbol a student reads;
//! a formula or a row names the type, never the symbol.
//!
//! ```
//! use universe_physics::units::*;
//! use universe_physics::algebra::{Build, N};
//! let b = Build::<Second>::new();
//! let m = b.param::<Kilogram>(0, "m");
//! let a = b.param::<MetrePerSecondSquared>(1, "a");
//! let f: N<Force> = m * a;
//! b.name::<Newton>(f, "F");
//! assert_eq!(b.finish().check_units(), Ok(()));
//! ```
//!
//! A quantity made of a slider in grams and named in newtons is converted where it is named,
//! by a number no formula prints: 500 g times 2 m/s² reads 1 N, written F = m·a.
//!
//! ```
//! use universe_physics::units::*;
//! use universe_physics::algebra::{Build, Run};
//! let b = Build::<Second>::new();
//! let m = b.param::<Gram>(0, "m");
//! let a = b.param::<MetrePerSecondSquared>(1, "a");
//! let f = b.name::<Newton>(m * a, "F");
//! b.root(f);
//! let id = f.id;
//! let form = b.finish();
//! assert_eq!(form.check_units(), Ok(()));
//! assert_eq!(form.show(id), "F = m·a");
//! let run = Run::new(form, &[500., 2.], universe_physics::step!(0.01));
//! assert!((run.value(id) - 1.).abs() < 1e-12);
//! ```
//!
//! A length added to a time does not compile:
//!
//! ```compile_fail
//! use universe_physics::units::*;
//! use universe_physics::algebra::Build;
//! let b = Build::<Second>::new();
//! let x = b.param::<Metre>(0, "x");
//! let t = b.t();
//! let _ = x + t;
//! ```
//!
//! nor a mass times an acceleration read as anything but a force:
//!
//! ```compile_fail
//! use universe_physics::units::*;
//! use universe_physics::algebra::Build;
//! let b = Build::<Second>::new();
//! let m = b.param::<Kilogram>(0, "m");
//! let a = b.param::<MetrePerSecondSquared>(1, "a");
//! b.name::<Joule>(m * a, "F");
//! ```
//!
//! nor a speed fed into a speed (its rate must be an acceleration):
//!
//! ```compile_fail
//! use universe_physics::units::*;
//! use universe_physics::algebra::Build;
//! let b = Build::<Second>::new();
//! let v = b.integral::<MetrePerSecond>(None);
//! b.feed(v, v);
//! ```
//!
//! Quantities held by value multiply into their dimension's unnamed SI unit and are named
//! where they are read; grams and kilograms convert on the way:
//!
//! ```
//! use universe_physics::units::*;
//! let f: Q<Newton> = (Q::<Gram>::new(200.) * Q::<MetrePerSecondSquared>::new(10.)).to();
//! assert!((f.value() - 2.).abs() < 1e-12);
//! let t: Q<Second> = (Q::<Kilogram>::new(0.2) / Q::<NewtonPerMetre>::new(20.)).sqrt().to();
//! assert!((t.value() - 0.1).abs() < 1e-12);
//! ```
//!
//! but a mass times an acceleration is not an energy:
//!
//! ```compile_fail
//! use universe_physics::units::*;
//! let _: Q<Joule> = (Q::<Kilogram>::new(1.) * Q::<MetrePerSecondSquared>::new(1.)).to();
//! ```
//!
//! nor is a row of a product read before it is named:
//!
//! ```compile_fail
//! use universe_physics::Row;
//! use universe_physics::units::*;
//! let _ = Row::new("force", Q::<Kilogram>::new(1.) * Q::<MetrePerSecondSquared>::new(1.));
//! ```
//!
//! and a plot whose axis is a period cannot draw a law that gives a force:
//!
//! ```compile_fail
//! use universe_physics::kit::Graph;
//! use universe_physics::units::*;
//! use universe_physics::Axis;
//! let _ = Graph::<Kilogram, Second>::new(Axis::new("mass", 0., 1.), Axis::new("period", 0., 1.))
//!     .law(|m| (m * Q::<MetrePerSecondSquared>::new(9.8)).to::<Newton>());
//! ```
//!
//! nor a letter of a form be read in a unit of another dimension:
//!
//! ```compile_fail
//! use universe_physics::algebra::{Letter, Run};
//! use universe_physics::units::*;
//! const M: Letter<Kilogram> = Letter::new("m");
//! fn read(run: &Run) -> Q<Second> { run.q(M) }
//! ```
//!
//! nor the sine of a length:
//!
//! ```compile_fail
//! use universe_physics::units::*;
//! use universe_physics::algebra::Build;
//! let b = Build::<Second>::new();
//! let x = b.param::<Metre>(0, "x");
//! let _ = b.sin(x);
//! ```
//!
//! Vectors held by value ([`QV`]): a mass times an acceleration is a force along it, and the
//! force on a moving charge, q v × B, is in newtons:
//!
//! ```
//! use universe_physics::units::*;
//! let a = QV::<MetrePerSecondSquared, 2>::new([3., 4.]);
//! let f: QV<Newton, 2> = (Q::<Kilogram>::new(2.) * a).to();
//! assert_eq!(f.values(), [6., 8.]);
//! assert_eq!(f.norm().value(), 10.);
//! let v = QV::<MetrePerSecond, 3>::new([1., 0., 0.]);
//! let b = QV::<Tesla, 3>::new([0., 0., 2.]);
//! let f: QV<Newton, 3> = (Q::<Coulomb>::new(3.) * v.cross(b)).to();
//! assert_eq!(f.values(), [0., -6., 0.]);
//! let w: Q<Joule> = f.dot(QV::<Metre, 3>::new([0., -1., 0.])).to();
//! assert_eq!(w.value(), 6.);
//! ```
//!
//! Complex quantities ([`QC`]) and half dimensions ([`Sqrt`]): a wavefunction along a line is in
//! 1/√m, its square a chance per metre; an energy times it is in J/√m, as its kinetic term is:
//!
//! ```
//! use universe_physics::units::*;
//! let psi = QC::<PerRootMetre>::polar(2., 0.3);
//! let p: Q<PerMetre> = psi.abs2().to();
//! assert!((p.value() - 4.).abs() < 1e-12);
//! let e = Q::<Joule>::new(3.);
//! let hbar2_2m = Q::<Joule>::new(1.) * Q::<Metre>::new(1.) * Q::<Metre>::new(1.);
//! let d2psi = psi / (Q::<Metre>::new(1.) * Q::<Metre>::new(1.));
//! let _same_unit = e * psi + QC::real(hbar2_2m) * d2psi;
//! let i: QC<Ampere> = (QC::<Volt>::new(10., 0.) / QC::<Ohm>::new(0., 5.)).to();
//! assert!((i.im().value() + 2.).abs() < 1e-12);
//! ```
//!
//! but a wavefunction's square is not added to the wavefunction:
//!
//! ```compile_fail
//! use universe_physics::units::*;
//! let psi = QC::<PerRootMetre>::new(1., 0.);
//! let _ = psi + QC::real(psi.abs2());
//! ```
//!
//! but a velocity is not added to a force, nor a q v × B read as anything but a force:
//!
//! ```compile_fail
//! use universe_physics::units::*;
//! let _ = QV::<MetrePerSecond, 2>::new([1., 0.]) + QV::<Newton, 2>::new([0., 1.]);
//! ```
//!
//! ```compile_fail
//! use universe_physics::units::*;
//! let v = QV::<MetrePerSecond, 3>::new([1., 0., 0.]);
//! let b = QV::<Tesla, 3>::new([0., 0., 2.]);
//! let _: QV<Joule, 3> = (Q::<Coulomb>::new(3.) * v.cross(b)).to();
//! ```

pub use universe_math::units::*;

/// Length, mass, time, current, temperature, amount (exponents L M T I Θ N J).
pub type Length = Exp<P1, Z, Z, Z, Z, Z, Z>;
pub type Mass = Exp<Z, P1, Z, Z, Z, Z, Z>;
pub type Time = Exp<Z, Z, P1, Z, Z, Z, Z>;
pub type Current = Exp<Z, Z, Z, P1, Z, Z, Z>;
pub type Temperature = Exp<Z, Z, Z, Z, P1, Z, Z>;
pub type Amount = Exp<Z, Z, Z, Z, Z, P1, Z>;
pub type Area = Exp<P2, Z, Z, Z, Z, Z, Z>;
pub type Volume = Exp<P3, Z, Z, Z, Z, Z, Z>;
pub type PerLength = Exp<N1, Z, Z, Z, Z, Z, Z>;
pub type Frequency = Exp<Z, Z, N1, Z, Z, Z, Z>;
pub type PerTimeSquared = Exp<Z, Z, N2, Z, Z, Z, Z>;
pub type Velocity = Exp<P1, Z, N1, Z, Z, Z, Z>;
pub type Acceleration = Exp<P1, Z, N2, Z, Z, Z, Z>;
pub type Force = Exp<P1, P1, N2, Z, Z, Z, Z>;
pub type Energy = Exp<P2, P1, N2, Z, Z, Z, Z>;
pub type Power = Exp<P2, P1, N3, Z, Z, Z, Z>;
pub type Pressure = Exp<N1, P1, N2, Z, Z, Z, Z>;
pub type PressureGradient = Exp<N2, P1, N2, Z, Z, Z, Z>;
pub type Viscosity = Exp<N1, P1, N1, Z, Z, Z, Z>;
pub type Diffusivity = Exp<P2, Z, N1, Z, Z, Z, Z>;
pub type Density = Exp<N3, P1, Z, Z, Z, Z, Z>;
pub type LinearDensity = Exp<N1, P1, Z, Z, Z, Z, Z>;
pub type Stiffness = Exp<Z, P1, N2, Z, Z, Z, Z>;
pub type GravityParameter = Exp<P3, Z, N2, Z, Z, Z, Z>;
pub type Charge = Exp<Z, Z, P1, P1, Z, Z, Z>;
pub type ChargePerMass = Exp<Z, N1, P1, P1, Z, Z, Z>;
pub type Voltage = Exp<P2, P1, N3, N1, Z, Z, Z>;
pub type VoltageRate = Exp<P2, P1, N4, N1, Z, Z, Z>;
pub type Resistance = Exp<P2, P1, N3, N2, Z, Z, Z>;
pub type Capacitance = Exp<N2, N1, P4, P2, Z, Z, Z>;
pub type MagneticField = Exp<Z, P1, N2, N1, Z, Z, Z>;
pub type CoulombConstant = Exp<P3, P1, N4, N2, Z, Z, Z>;
pub type Concentration = Exp<N3, Z, Z, Z, Z, P1, Z>;
pub type ConcentrationSquared = Exp<N6, Z, Z, Z, Z, P2, Z>;
pub type ConcentrationRate = Exp<N3, Z, N1, Z, Z, P1, Z>;
pub type ConcentrationTime = Exp<N3, Z, P1, Z, Z, P1, Z>;
pub type ConcentrationSquaredTime = Exp<N6, Z, P1, Z, Z, P2, Z>;
pub type PerConcentration = Exp<P3, Z, Z, Z, Z, N1, Z>;
pub type SecondOrderRate = Exp<P3, Z, N1, Z, Z, N1, Z>;
pub type MolarAbsorptivity = Exp<P2, Z, Z, Z, Z, N1, Z>;
pub type PerEnergySquared = Exp<N4, N2, P4, Z, Z, Z, Z>;
pub type Molality = Exp<Z, N1, Z, Z, Z, P1, Z>;
pub type ConcentrationPerPressure = Exp<N2, N1, P2, Z, Z, P1, Z>;
pub type PressureVolumeSquaredPerAmountSquared = Exp<P5, P1, N2, Z, Z, N2, Z>;
pub type TemperaturePerMolality = Exp<Z, P1, Z, Z, P1, N1, Z>;
pub type MolarMass = Exp<Z, P1, Z, Z, Z, N1, Z>;
pub type MolarEnergy = Exp<P2, P1, N2, Z, Z, N1, Z>;
pub type Entropy = Exp<P2, P1, N2, Z, N1, Z, Z>;
pub type SpecificEnergy = Exp<P2, Z, N2, Z, Z, Z, Z>;
pub type VolumeRate = Exp<P3, Z, N1, Z, Z, Z, Z>;
pub type Compliance = Exp<P4, N1, P2, Z, Z, Z, Z>;
pub type FlowResistance = Exp<N4, P1, N1, Z, Z, Z, Z>;
pub type PerPressureTime = Exp<P1, N1, P1, Z, Z, Z, Z>;
pub type ElectricField = Exp<P1, P1, N3, N1, Z, Z, Z>;
pub type ThermalConductivity = Exp<P1, P1, N3, Z, N1, Z, Z>;
pub type VelocityPerTemperature = Exp<P1, Z, N1, Z, N1, Z, Z>;
pub type AmountRate = Exp<Z, Z, N1, Z, Z, P1, Z>;
pub type MassRate = Exp<Z, P1, N1, Z, Z, Z, Z>;
pub type DensityRate = Exp<N3, P1, N1, Z, Z, Z, Z>;
pub type CurrentDensity = Exp<N2, Z, Z, P1, Z, Z, Z>;
pub type MagneticFlux = Exp<P2, P1, N2, N1, Z, Z, Z>;
pub type TemperatureArea = Exp<P2, Z, Z, Z, P1, Z, Z>;
pub type MolarEntropy = Exp<P2, P1, N2, Z, N1, N1, Z>;
pub type ChargePerAmount = Exp<Z, Z, P1, P1, Z, N1, Z>;
pub type Irradiance = Exp<Z, P1, N3, Z, Z, Z, Z>;
pub type Action = Exp<P2, P1, N1, Z, Z, Z, Z>;
pub type ConductancePerArea = Exp<N4, N1, P3, P2, Z, Z, Z>;
pub type Slowness = Exp<N1, Z, P1, Z, Z, Z, Z>;
pub type GravitationalConstant = Exp<P3, N1, N2, Z, Z, Z, Z>;
pub type Resistivity = Exp<P3, P1, N3, N2, Z, Z, Z>;
pub type PerViscosityLength = Exp<P2, N1, P1, Z, Z, Z, Z>;
pub type Permittivity = Exp<N3, N1, P4, P2, Z, Z, Z>;
pub type CapacitancePerArea = Exp<N4, N1, P4, P2, Z, Z, Z>;
pub type Momentum = Exp<P1, P1, N1, Z, Z, Z, Z>;
pub type DipoleMoment = Exp<P1, Z, P1, P1, Z, Z, Z>;
pub type MomentOfInertia = Exp<P2, P1, Z, Z, Z, Z, Z>;
pub type PerTemperature = Exp<Z, Z, Z, Z, N1, Z, Z>;
pub type SpecificHeat = Exp<P2, Z, N2, Z, N1, Z, Z>;
pub type ElectricFlux = Exp<P3, P1, N3, N1, Z, Z, Z>;
pub type SurfaceCharge = Exp<N2, Z, P1, P1, Z, Z, Z>;
pub type MagneticMoment = Exp<P2, Z, Z, P1, Z, Z, Z>;
pub type Permeability = Exp<P1, P1, N2, N2, Z, Z, Z>;
pub type MagneticFieldStrength = Exp<N1, Z, Z, P1, Z, Z, Z>;
pub type Inductance = Exp<P2, P1, N2, N2, Z, Z, Z>;
pub type RadiationConstant = Exp<Z, P1, N3, Z, N4, Z, Z>;
pub type PerVolume = Exp<N3, Z, Z, Z, Z, Z, Z>;
/// A wavefunction's amplitude along a line: its square is a chance per metre.
pub type AmplitudeLine = Sqrt<PerLength>;
/// A wavefunction's amplitude in space: its square is a chance per cubic metre.
pub type AmplitudeSpace = Sqrt<PerVolume>;

/// The electronvolt, J, and the elementary charge, C (exact by definition since 2019).
pub const ELECTRON_VOLT_J: f64 = 1.602_176_634e-19;
pub const ELEMENTARY_CHARGE_C: f64 = 1.602_176_634e-19;
/// The proton's mass, kg (CODATA 2018).
pub const PROTON_MASS_KG: f64 = 1.672_621_923_69e-27;
/// The dalton (unified atomic mass unit), kg (CODATA 2018).
pub const DALTON_KG: f64 = 1.660_539_066_60e-27;
/// The debye, C·m (10⁻²¹ C·m² / s over the speed of light).
pub const DEBYE_CM: f64 = 1e-21 / 299_792_458.;

/// A unit type: `unit!(Name, Dimension, size in SI, "symbol")`, or with its kind (and the
/// zero of a shifted scale, in SI) after the symbol: `unit!(Hertz, Frequency, 1., "Hz", Cycles)`.
macro_rules! unit {
    ($($(#[$m:meta])* $name:ident, $dim:ty, $scale:expr, $symbol:literal $(, $kind:ident $(, $zero:expr)?)?;)*) => {
        $(
        $(#[$m])*
        pub struct $name;
        impl Unit for $name {
            type D = $dim;
            type K = unit!(@kind $($kind)?);
            const SCALE: f64 = $scale;
            const SYMBOL: &'static str = $symbol;
            $($(const ZERO: f64 = $zero;)?)?
        }
        impl Named for $name {}
    )*
        /// Every unit's symbol, as a student reads it.
        pub const SYMBOLS: &[&str] = &[$($symbol),*];
    };
    (@kind) => { KPlain };
    (@kind Cycles) => { KCycles };
    (@kind Angle) => { KAngle };
    (@kind Level) => { KLevel };
    (@kind Shifted) => { KShifted };
}

/// A rate in cycles a second as an angle a second, ω = 2π f: the one way between the two
/// (`.to()` refuses it, [`Kind::fits`]).
pub fn angular(f: Q<Hertz>) -> Q<RadianPerSecond> {
    Q::new(f.value() * std::f64::consts::TAU)
}

/// An angle a second as cycles a second, f = ω / 2π.
pub fn cycles(w: Q<RadianPerSecond>) -> Q<Hertz> {
    Q::new(w.value() / std::f64::consts::TAU)
}

/// A temperature read on a scale with a zero of its own (the Celsius scale): see [`Shifted`].
pub type CelsiusTemperature = Shifted<Temperature>;

/// The astronomical unit, m (exact by definition since 2012).
pub const AU_M: f64 = 1.495_978_707e11;
/// The Julian year, s.
pub const YEAR_S: f64 = 365.25 * 86_400.;

unit! {
    Metre, Length, 1., "m";
    Decimetre, Length, 0.1, "dm";
    Centimetre, Length, 1e-2, "cm";
    Millimetre, Length, 1e-3, "mm";
    Micrometre, Length, 1e-6, "µm";
    Nanometre, Length, 1e-9, "nm";
    AstronomicalUnit, Length, AU_M, "AU";
    Kilogram, Mass, 1., "kg";
    Gram, Mass, 1e-3, "g";
    Second, Time, 1., "s";
    Microsecond, Time, 1e-6, "µs";
    Day, Time, 86_400., "day";
    Year, Time, YEAR_S, "yr";
    SquareMetre, Area, 1., "m²";
    PerMetre, PerLength, 1., "1/m";
    PerAu, PerLength, 1. / AU_M, "1/AU";
    PerSecond, Frequency, 1., "1/s";
    PerMicrosecond, Frequency, 1e6, "1/µs";
    PerDay, Frequency, 1. / 86_400., "1/day";
    Hertz, Frequency, 1., "Hz", Cycles;
    /// An angle a second: 2π of them a cycle a second ([`Hertz`]).
    RadianPerSecond, Frequency, 1., "rad/s", Angle;
    PerSecondSquared, PerTimeSquared, 1., "1/s²";
    RadianPerSecondSquared, PerTimeSquared, 1., "rad/s²", Angle;
    MetrePerSecond, Velocity, 1., "m/s";
    KilometrePerSecond, Velocity, 1e3, "km/s";
    CentimetrePerMicrosecond, Velocity, 1e4, "cm/µs";
    AuPerYear, Velocity, AU_M / YEAR_S, "AU/yr";
    MetrePerSecondSquared, Acceleration, 1., "m/s²";
    CentimetrePerMicrosecondSquared, Acceleration, 1e10, "cm/µs²";
    AuPerYearSquared, Acceleration, AU_M / (YEAR_S * YEAR_S), "AU/yr²";
    AuCubedPerYearSquared, GravityParameter, AU_M * AU_M * AU_M / (YEAR_S * YEAR_S), "AU³/yr²";
    Newton, Force, 1., "N";
    Joule, Energy, 1., "J";
    Watt, Power, 1., "W";
    Pascal, Pressure, 1., "Pa";
    PascalPerMetre, PressureGradient, 1., "Pa/m";
    MilliPascalSecond, Viscosity, 1e-3, "mPa·s";
    SquareMetrePerSecond, Diffusivity, 1., "m²/s";
    KilogramPerCubicMetre, Density, 1., "kg/m³";
    GramPerMetre, LinearDensity, 1e-3, "g/m";
    NewtonPerMetre, Stiffness, 1., "N/m";
    Coulomb, Charge, 1., "C";
    Nanocoulomb, Charge, 1e-9, "nC";
    CoulombPerKilogram, ChargePerMass, 1., "C/kg";
    Ampere, Current, 1., "A";
    Volt, Voltage, 1., "V";
    VoltPerSecond, VoltageRate, 1., "V/s";
    Ohm, Resistance, 1., "Ω";
    Kiloohm, Resistance, 1e3, "kΩ";
    Farad, Capacitance, 1., "F";
    Microfarad, Capacitance, 1e-6, "µF";
    Picofarad, Capacitance, 1e-12, "pF";
    Millitesla, MagneticField, 1e-3, "mT";
    NewtonMetreSquaredPerCoulombSquared, CoulombConstant, 1., "N·m²/C²";
    KilogramMetrePerSecond, Momentum, 1., "kg·m/s";
    DaltonNanometrePerPicosecond, Momentum, DALTON_KG * 1e-9 / 1e-12, "Da nm/ps";
    KiloelectronVoltPerC, Momentum, 1e3 * ELECTRON_VOLT_J / 299_792_458., "keV/c";
    Debye, DipoleMoment, DEBYE_CM, "D";
    Atmosphere, Pressure, 101_325., "atm";
    AttomolePerSecond, AmountRate, 1e-18, "amol/s";
    Becquerel, Frequency, 1., "Bq";
    BohrRadius, Length, 5.291_772_109_03e-11, "Bohr radii";
    CentimetrePerSecond, Velocity, 1e-2, "cm/s";
    CentimetreWater, Pressure, 98.066_5, "cmH₂O";
    CentimetreWaterSecondPerLitre, FlowResistance, 98.066_5 / 1e-3, "cmH₂O s/L";
    CubicNanometre, Volume, 1e-27, "nm³";
    Dalton, Mass, DALTON_KG, "u";
    /// A sound level: ten times the common logarithm of a ratio of intensities; a level only.
    Decibel, LevelOf, 1., "dB", Level;
    /// A temperature on the Celsius scale: kelvin-sized, from 273.15 K ([`Q::absolute`]).
    DegreeCelsius, CelsiusTemperature, 1., "°C", Shifted, 273.15;
    ElectronVolt, Energy, ELECTRON_VOLT_J, "eV";
    ElementaryCharge, Charge, ELEMENTARY_CHARGE_C, "e";
    Femtometre, Length, 1e-15, "fm";
    Femtosecond, Time, 1e-15, "fs";
    Picosecond, Time, 1e-12, "ps";
    GramPerDecilitre, Density, 10., "g/dL";
    GramPerMillilitre, Density, 1e3, "g/mL";
    GramPerMole, MolarMass, 1e-3, "g/mol";
    Hour, Time, 3600., "h";
    JoulePerKelvin, Entropy, 1., "J/K";
    JoulePerKilogram, SpecificEnergy, 1., "J/kg";
    KelvinSquareNanometre, TemperatureArea, 1e-18, "K nm²";
    KilojoulePerMole, MolarEnergy, 1e3, "kJ/mol";
    Kilopascal, Pressure, 1e3, "kPa";
    Litre, Volume, 1e-3, "L";
    LitrePerCentimetreWater, Compliance, 1e-3 / 98.066_5, "L/cmH₂O";
    LitrePerMinute, VolumeRate, 1e-3 / 60., "L/min";
    LitrePerSecond, VolumeRate, 1e-3, "L/s";
    MegaelectronVolt, Energy, 1e6 * ELECTRON_VOLT_J, "MeV";
    MegametrePerSecond, Velocity, 1e6, "10⁶ m/s";
    Megapascal, Pressure, 1e6, "MPa";
    MicroamperePerSquareCentimetre, CurrentDensity, 1e-2, "µA/cm²";
    Micromolar, Concentration, 1e-3, "µM";
    MicromolarPerSecond, ConcentrationRate, 1e-3, "µM/s";
    MicromolarSecond, ConcentrationTime, 1e-3, "µM·s";
    MicromolarSquaredSecond, ConcentrationSquaredTime, 1e-6, "µM²·s";
    Microweber, MagneticFlux, 1e-6, "µWb";
    Milliampere, Current, 1e-3, "mA";
    Milligram, Mass, 1e-6, "mg";
    MilligramPerDecilitre, Density, 1e-2, "mg/dL";
    MilligramPerDecilitreHour, DensityRate, 1e-2 / 3600., "mg/dL/h";
    MilligramPerLitre, Density, 1e-3, "mg/L";
    MilligramPerMinute, MassRate, 1e-6 / 60., "mg/min";
    Millijoule, Energy, 1e-3, "mJ";
    Millilitre, Volume, 1e-6, "mL";
    MillilitrePerDecilitre, One, 1e-2, "mL/dL";
    MillilitrePerDecilitreSecondMmHg, PerPressureTime, 1e-2 / 133.322_387_415, "mL/dL/s/mmHg";
    MillilitrePerMinute, VolumeRate, 1e-6 / 60., "mL/min";
    MillilitrePerMmHg, Compliance, 1e-6 / 133.322_387_415, "mL/mmHg";
    MillilitrePerSecond, VolumeRate, 1e-6, "mL/s";
    MillimetreMercury, Pressure, 133.322_387_415, "mmHg";
    MillimetrePerSecond, Velocity, 1e-3, "mm/s";
    Millimolar, Concentration, 1., "mM";
    MillimolarSquared, ConcentrationSquared, 1., "mM²";
    Millimole, Amount, 1e-3, "mmol";
    Millinewton, Force, 1e-3, "mN";
    Millipascal, Pressure, 1e-3, "mPa";
    Millisecond, Time, 1e-3, "ms";
    Millivolt, Voltage, 1e-3, "mV";
    Milliwatt, Power, 1e-3, "mW";
    Minute, Time, 60., "min";
    MmHgSecondPerMillilitre, FlowResistance, 133.322_387_415 / 1e-6, "mmHg s/mL";
    NanogramPerLitre, Density, 1e-9, "ng/L";
    NanogramPerLitrePerMinute, DensityRate, 1e-9 / 60., "ng/L/min";
    NewtonMetre, Energy, 1., "N·m";
    PerCentimetre, PerLength, 100., "1/cm";
    PerHour, Frequency, 1. / 3600., "1/h";
    PerMicrometre, PerLength, 1e6, "1/µm";
    PerMicromolar, PerConcentration, 1e3, "1/µM";
    PerMicromolarSecond, SecondOrderRate, 1e3, "1/(µM s)";
    PerMillimolarCentimetre, MolarAbsorptivity, 100., "1/(mM cm)";
    PerGigaelectronVoltSquared, PerEnergySquared, 1. / (1e18 * ELECTRON_VOLT_J * ELECTRON_VOLT_J), "GeV⁻²";
    PerMinute, Frequency, 1. / 60., "1/min";
    PerPicosecond, Frequency, 1e12, "1/ps";
    PerYear, Frequency, 1. / YEAR_S, "1/year";
    Percent, One, 0.01, "%";
    PhotonsPerSecond, Frequency, 1., "photons/s";
    Picometre, Length, 1e-12, "pm";
    ProtonMass, Mass, PROTON_MASS_KG, "proton masses";
    SquareMicrometre, Area, 1e-12, "µm²";
    SquareMicrometrePerSecond, Diffusivity, 1e-12, "µm²/s";
    TenFourteenHertz, Frequency, 1e14, "10¹⁴ Hz", Cycles;
    TenMinusSeventeenKilogram, Mass, 1e-17, "10⁻¹⁷ kg";
    TenMinusTwentyOneGram, Mass, 1e-24, "10⁻²¹ g";
    TenThirteenHertz, Frequency, 1e13, "10¹³ Hz", Cycles;
    VoltPerMetre, ElectricField, 1., "V/m";
    WattPerMetreKelvin, ThermalConductivity, 1., "W/(m·K)";
    MetrePerSecondKelvin, VelocityPerTemperature, 1., "m/(s·K)";
    Wavenumber, PerLength, 100., "cm⁻¹";
    CubicMetre, Volume, 1., "m³";
    CubicMetrePerSecond, VolumeRate, 1., "m³/s";
    PascalSecond, Viscosity, 1., "Pa·s";
    JoulePerMole, MolarEnergy, 1., "J/mol";
    AmperePerSquareMetre, CurrentDensity, 1., "A/m²";
    CoulombMetre, DipoleMoment, 1., "C·m";
    CoulombPerMole, ChargePerAmount, 1., "C/mol";
    FaradPerMetre, Permittivity, 1., "F/m";
    FaradPerSquareMetre, CapacitancePerArea, 1., "F/m²";
    JoulePerMoleKelvin, MolarEntropy, 1., "J/(mol·K)";
    JouleSecond, Action, 1., "J·s";
    KilogramPerMole, MolarMass, 1., "kg/mol";
    LitrePerMoleSecond, SecondOrderRate, 1e-3, "L/(mol·s)";
    MetrePerSecondPascal, PerViscosityLength, 1., "m/(s·Pa)";
    MolePerLitre, Concentration, 1e3, "mol/L";
    MolePerKilogram, Molality, 1., "mol/kg";
    MolePerLitreKilopascal, ConcentrationPerPressure, 1., "mol/(L·kPa)";
    LitrePerMole, PerConcentration, 1e-3, "L/mol";
    LitreSquaredKilopascalPerMoleSquared, PressureVolumeSquaredPerAmountSquared, 1e-3, "L²·kPa/mol²";
    KelvinKilogramPerMole, TemperaturePerMolality, 1., "K·kg/mol";
    MolePerLitreSecond, ConcentrationRate, 1e3, "mol/(L·s)";
    MoleSquaredPerLitreSquared, ConcentrationSquared, 1e6, "mol²/L²";
    NewtonMetreSquaredPerKilogramSquared, GravitationalConstant, 1., "N·m²/kg²";
    OhmMetre, Resistivity, 1., "Ω·m";
    SecondPerMetre, Slowness, 1., "s/m";
    SiemensPerSquareMetre, ConductancePerArea, 1., "S/m²";
    Tesla, MagneticField, 1., "T";
    WattPerSquareMetre, Irradiance, 1., "W/m²";
    KilogramPerSecond, MassRate, 1., "kg/s";
    NewtonSecond, Momentum, 1., "N·s";
    KilogramSquareMetre, MomentOfInertia, 1., "kg·m²";
    KilogramSquareMetrePerSecond, Action, 1., "kg·m²/s";
    PerKelvin, PerTemperature, 1., "1/K";
    JoulePerKilogramKelvin, SpecificHeat, 1., "J/(kg·K)";
    VoltMetre, ElectricFlux, 1., "V·m";
    CoulombPerSquareMetre, SurfaceCharge, 1., "C/m²";
    AmpereSquareMetre, MagneticMoment, 1., "A·m²";
    BohrMagneton, MagneticMoment, 9.274_010_078_3e-24, "μ_B";
    HenryPerMetre, Permeability, 1., "H/m";
    AmperePerMetre, MagneticFieldStrength, 1., "A/m";
    Weber, MagneticFlux, 1., "Wb";
    Henry, Inductance, 1., "H";
    WattPerSquareMetreKelvinFourth, RadiationConstant, 1., "W/(m²·K⁴)";
    /// The power of a lens, one over its focal length in metres.
    Dioptre, PerLength, 1., "dioptre";
    /// Molecules counted one by one: an amount of 1/N_A mole each.
    MoleculeCount, Amount, 1. / crate::phys::AVOGADRO, "molecules";
    Kelvin, Temperature, 1., "K";
    Mole, Amount, 1., "mol";
    /// Radians a degree, as a factor.
    PerDegree, One, 180. / std::f64::consts::PI, "1/°";
    /// Metres a nanometre, as a factor.
    MetrePerNanometre, One, 1e9, "m/nm";
    /// Metres a micrometre, as a factor.
    MetrePerMicrometre, One, 1e6, "m/µm";
    PerCubicMetre, PerVolume, 1., "1/m³";
    /// A wavefunction along a line, in one over the root of a metre.
    PerRootMetre, AmplitudeLine, 1., "1/√m";
    /// A wavefunction in space, in one over the root of a cubic metre.
    PerRootCubicMetre, AmplitudeSpace, 1., "1/√m³";
}
