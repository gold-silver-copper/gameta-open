//! The letters the lenses of physics name their quantities by, each with its unit: one
//! table, so a letter that means the same in many forms is written once.

use crate::algebra::Letter;
use crate::units::{
    Centimetre, Joule, Kelvin, Kilogram, KilogramPerCubicMetre, KilogramPerSecond,
    KilogramSquareMetre, Metre, MetrePerSecond, MetrePerSecondSquared, Newton, NewtonMetre,
    NewtonPerMetre, PerDegree, Pure, Radian, RadianPerSecond, Second, Watt,
};

pub const A: Letter<MetrePerSecondSquared> = Letter::new("a");
pub const A1: Letter<MetrePerSecondSquared> = Letter::new("a₁");
pub const A2: Letter<MetrePerSecondSquared> = Letter::new("a₂");
pub const AX: Letter<MetrePerSecondSquared> = Letter::new("ax");
pub const AY: Letter<MetrePerSecondSquared> = Letter::new("ay");
pub const C: Letter<KilogramPerSecond> = Letter::new("c");
pub const DOWN: Letter<MetrePerSecondSquared> = Letter::new("−g");
pub const F: Letter<Newton> = Letter::new("F");
pub const F1: Letter<Newton> = Letter::new("F₁");
pub const F2: Letter<Newton> = Letter::new("F₂");
pub const FV: Letter<Watt> = Letter::new("F·v");
pub const FX: Letter<Newton> = Letter::new("Fx");
pub const FY: Letter<Newton> = Letter::new("Fy");
pub const G: Letter<MetrePerSecondSquared> = Letter::new("g");
pub const H: Letter<Metre> = Letter::new("h");
pub const HALF: Letter<Pure> = Letter::new("½");
pub const HEAT: Letter<Joule> = Letter::new("Q");
pub const I: Letter<KilogramSquareMetre> = Letter::new("I");
pub const K: Letter<NewtonPerMetre> = Letter::new("k");
pub const L: Letter<Metre> = Letter::new("L");
pub const M: Letter<Kilogram> = Letter::new("m");
pub const M1: Letter<Kilogram> = Letter::new("m₁");
pub const M2: Letter<Kilogram> = Letter::new("m₂");
pub const N: Letter<Newton> = Letter::new("N");
pub const OMEGA: Letter<RadianPerSecond> = Letter::new("ω");
pub const P: Letter<Watt> = Letter::new("P");
pub const R: Letter<Metre> = Letter::new("r");
pub const RHO: Letter<KilogramPerCubicMetre> = Letter::new("ρ");
pub const S: Letter<Metre> = Letter::new("s");
pub const T: Letter<Kelvin> = Letter::new("T");
pub const TAU: Letter<NewtonMetre> = Letter::new("τ");
pub const TH: Letter<Radian> = Letter::new("θ");
pub const TIME: Letter<Second> = Letter::new("τ");
pub const TO_RAD: Letter<PerDegree> = Letter::new("π/180");
pub const U: Letter<MetrePerSecond> = Letter::new("u");
pub const V: Letter<MetrePerSecond> = Letter::new("v");
pub const V0: Letter<MetrePerSecond> = Letter::new("v₀");
pub const V1: Letter<MetrePerSecond> = Letter::new("v₁");
pub const V2: Letter<MetrePerSecond> = Letter::new("v₂");
pub const VX: Letter<MetrePerSecond> = Letter::new("vx");
pub const VY: Letter<MetrePerSecond> = Letter::new("vy");
pub const W: Letter<RadianPerSecond> = Letter::new("ω");
pub const X: Letter<Metre> = Letter::new("x");
pub const X0_CM: Letter<Centimetre> = Letter::new("x₀");
pub const X1: Letter<Metre> = Letter::new("x₁");
pub const X2: Letter<Metre> = Letter::new("x₂");
pub const Y: Letter<Metre> = Letter::new("y");
