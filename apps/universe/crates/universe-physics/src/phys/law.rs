//! The pack's sourced equations, as functions in SI units.
//!
//! Each function computes what one pinned equation states; its [`Law`] carries the pack key a
//! lens names in `formula`, the quantity it gives and that quantity's unit. A lens checks its
//! model against these (a law-test needs a prediction that does not drive the model: use a
//! law here for the row the model is measured against, never inside the model's step).
//! `universe-app`'s pack test keeps every key in [`LAWS`] in the pack.
//!
//! Each law takes and gives quantities of their units ([`Q`]), so a row measured in one unit
//! cannot be set against a law that gives another:
//!
//! ```compile_fail
//! use universe_physics::Row;
//! use universe_physics::phys::law;
//! use universe_physics::units::*;
//! // A period in seconds against Coulomb's force in newtons.
//! let _ = Row::new("period", Q::<Second>::new(1.))
//!     .against(law::coulomb(Q::<Coulomb>::new(1.), Q::new(1.), Q::<Metre>::new(1.)));
//! ```
//!
//! ```compile_fail
//! use universe_physics::phys::law;
//! use universe_physics::units::*;
//! // A length where the law takes a mass.
//! let _ = law::spring_period(Q::<Metre>::new(0.2), Q::<NewtonPerMetre>::new(20.));
//! ```
//!
//! ```
//! use universe_physics::Row;
//! use universe_physics::phys::law;
//! use universe_physics::units::*;
//! // Grams or kilograms, the law converts: 200 g on 20 N/m swings in 0.63 s.
//! let row = Row::new("period", Q::<Second>::new(0.63))
//!     .against(law::spring_period(Q::<Gram>::new(200.), Q::<NewtonPerMetre>::new(20.)))
//!     .row();
//! assert!(row.off().is_some_and(|d| d < 0.01));
//! ```

use crate::phys::{FARADAY, GAS};
use crate::units::*;
use std::f64::consts::{LN_2, PI, TAU};

/// One sourced equation: its key in the pack, and what it gives, in which unit (from the
/// unit's type; a word where the law gives the unit of what it is handed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Law {
    pub key: &'static str,
    pub gives: &'static str,
    pub unit: Measure,
}

const fn law<U: Unit>(key: &'static str, gives: &'static str) -> Law {
    Law {
        key,
        gives,
        unit: U::MEASURE,
    }
}

const fn law_as(key: &'static str, gives: &'static str, what: &'static str) -> Law {
    Law {
        key,
        gives,
        unit: Measure::word(what),
    }
}

pub const IDEAL_GAS: Law = law::<Pascal>("ideal-gas", "pressure");
pub const POISEUILLE: Law = law::<CubicMetrePerSecond>("poiseuille", "flow");
pub const COULOMB: Law = law::<Newton>("coulomb", "force");
pub const SPRING_PERIOD: Law = law::<Second>("spring-period", "period");
pub const PENDULUM_PERIOD: Law = law::<Second>("pendulum-period", "period");
pub const NERNST_MEMBRANE: Law = law::<Volt>("nernst-membrane", "potential");
pub const OHMS_LAW: Law = law::<Ampere>("ohms-law", "current");
pub const RC_CHARGING: Law = law::<Coulomb>("rc-charging", "charge");
pub const FIRST_ORDER_RATE: Law = law_as("first-order-rate", "concentration", "as [A]₀");
pub const HALF_LIFE: Law = law::<Second>("half-life", "half-life");
pub const HENDERSON_HASSELBALCH: Law = law::<Pure>("henderson-hasselbalch", "pH");
pub const ARRHENIUS: Law = law_as("arrhenius", "rate constant", "as A");
pub const MICHAELIS_MENTEN: Law = law_as("michaelis-menten", "rate", "as Vmax");
pub const SNELL: Law = law::<Pure>("snell", "sine of the angle");
pub const BUOYANCY: Law = law::<Newton>("buoyancy", "force");
pub const DECIBEL: Law = law::<Decibel>("decibel", "sound level");

/// Every law here, for the pack test.
pub const LAWS: &[Law] = &[
    IDEAL_GAS,
    POISEUILLE,
    COULOMB,
    SPRING_PERIOD,
    PENDULUM_PERIOD,
    NERNST_MEMBRANE,
    OHMS_LAW,
    RC_CHARGING,
    FIRST_ORDER_RATE,
    HALF_LIFE,
    HENDERSON_HASSELBALCH,
    ARRHENIUS,
    MICHAELIS_MENTEN,
    SNELL,
    BUOYANCY,
    DECIBEL,
];

/// P = nRT / V: the pressure of `n` at `t` in `v`, each in any unit of its dimension.
pub fn ideal_gas<N: Unit<D = Amount>, T: Unit<D = Temperature>, V: Unit<D = Volume>>(
    n: Q<N>,
    t: Q<T>,
    v: Q<V>,
) -> Q<Pascal> {
    Q::new(n.si() * GAS * t.si() / v.si())
}

/// Q = π r⁴ ΔP / (8 η L): the flow through a pipe of radius `r` and length `l` under a
/// pressure drop `dp`, viscosity `eta`.
pub fn poiseuille<
    R: Unit<D = Length>,
    L: Unit<D = Length>,
    P: Unit<D = Pressure>,
    E: Unit<D = Viscosity>,
>(
    r: Q<R>,
    l: Q<L>,
    dp: Q<P>,
    eta: Q<E>,
) -> Q<CubicMetrePerSecond> {
    Q::new(PI * r.si().powi(4) * dp.si() / (8. * eta.si() * l.si()))
}

/// F = k q₁ q₂ / r²: the push (positive apart) between charges `q1`, `q2` at `r`.
pub fn coulomb<C: Unit<D = Charge>, R: Unit<D = Length>>(q1: Q<C>, q2: Q<C>, r: Q<R>) -> Q<Newton> {
    Q::new(crate::phys::constants::COULOMB.value() * q1.si() * q2.si() / (r.si() * r.si()))
}

/// T = 2π √(m / k): the period of a mass `m` on a spring of stiffness `k`.
pub fn spring_period<M: Unit<D = Mass>, K: Unit<D = Stiffness>>(m: Q<M>, k: Q<K>) -> Q<Second> {
    Q::new(TAU * (m.si() / k.si()).sqrt())
}

/// T = 2π √(L / g): the small-swing period of a pendulum `l` long in gravity `g`.
pub fn pendulum_period<L: Unit<D = Length>, G: Unit<D = Acceleration>>(
    l: Q<L>,
    g: Q<G>,
) -> Q<Second> {
    Q::new(TAU * (l.si() / g.si()).sqrt())
}

/// E = (RT / zF) ln(c_out / c_in): the potential inside at which an ion of charge `z` at `t`,
/// `outside` and `inside` in one unit, is balanced.
pub fn nernst<C: Unit, T: Unit<D = Temperature>>(
    z: f64,
    t: Q<T>,
    outside: Q<C>,
    inside: Q<C>,
) -> Q<Volt> {
    Q::new(GAS * t.si() / (z * FARADAY) * (outside.value() / inside.value()).ln())
}

/// I = V / R: the current through `r` under `v`.
pub fn ohms_law<V: Unit<D = Voltage>, R: Unit<D = Resistance>>(v: Q<V>, r: Q<R>) -> Q<Ampere> {
    Q::new(v.si() / r.si())
}

/// q = Q (1 − e^(−t/RC)): the charge (or the voltage) after `t` on a capacitor filling to
/// `full` with time constant `rc`.
pub fn rc_charging<C: Unit, T: Unit<D = Time>, R: Unit<D = Time>>(
    full: Q<C>,
    t: Q<T>,
    rc: Q<R>,
) -> Q<C> {
    full * (1. - (-t.si() / rc.si()).exp())
}

/// [A] = [A]₀ e^(−kt): what is left of `start` after `t` at rate `k`.
pub fn first_order<C: Unit, K: Unit<D = Frequency>, T: Unit<D = Time>>(
    start: Q<C>,
    k: Q<K>,
    t: Q<T>,
) -> Q<C> {
    start * (-k.si() * t.si()).exp()
}

/// t½ = ln 2 / k: the half-life at rate `k`.
pub fn half_life<K: Unit<D = Frequency>>(k: Q<K>) -> Q<Second> {
    Q::new(LN_2 / k.si())
}

/// pH = pKa + log([A⁻] / [HA]), the two in one unit.
pub fn henderson_hasselbalch<C: Unit>(pka: f64, base: Q<C>, acid: Q<C>) -> f64 {
    pka + (base.value() / acid.value()).log10()
}

/// k = A e^(−Ea / RT): the rate constant, in the unit of `a`, for a barrier `ea` at `t`.
pub fn arrhenius<R: Unit, E: Unit<D = MolarEnergy>, T: Unit<D = Temperature>>(
    a: Q<R>,
    ea: Q<E>,
    t: Q<T>,
) -> Q<R> {
    a * (-ea.si() / (GAS * t.si())).exp()
}

/// v = Vmax [S] / (Km + [S]), in the unit of `vmax`; `km` and `s` in one unit.
pub fn michaelis_menten<V: Unit, C: Unit>(vmax: Q<V>, km: Q<C>, s: Q<C>) -> Q<V> {
    vmax * (s.value() / (km + s).value())
}

/// n₁ sin θ₁ = n₂ sin θ₂: the sine of the angle in the second medium.
pub fn snell(n1: f64, n2: f64, sin1: f64) -> f64 {
    n1 * sin1 / n2
}

/// F = ρ V g: the push up of a liquid of density `rho` on `v` under it, in `g`.
pub fn buoyancy<P: Unit<D = Density>, V: Unit<D = Volume>, G: Unit<D = Acceleration>>(
    rho: Q<P>,
    v: Q<V>,
    g: Q<G>,
) -> Q<Newton> {
    Q::new(rho.si() * v.si() * g.si())
}

/// β = 10 log₁₀(I / I₀): the sound level of intensity `i` against `i0`, the two in one unit.
pub fn decibel<I: Unit>(i: Q<I>, i0: Q<I>) -> Q<Decibel> {
    Q::new(10. * (i.value() / i0.value()).log10())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laws_meet_values_worked_by_hand() {
        // 1 mol at 273.15 K in 22.414 L: one standard atmosphere.
        assert!(
            (ideal_gas(
                Q::<Mole>::new(1.),
                Q::<Kelvin>::new(273.15),
                Q::<CubicMetre>::new(0.022_414)
            )
            .value()
                / 101_325.
                - 1.)
                .abs()
                < 1e-3
        );
        // Potassium at 37 °C, 140 mM in, 5 mM out: about −89 mV.
        assert!(
            (nernst::<Millimolar, Kelvin>(1., Q::new(310.), Q::new(5.), Q::new(140.)).value()
                * 1e3
                + 89.)
                .abs()
                < 0.5
        );
        // Two 1 C charges a metre apart: k newtons.
        assert!(
            (coulomb(Q::<Coulomb>::new(1.), Q::new(1.), Q::<Metre>::new(1.)).value()
                - crate::phys::constants::COULOMB.value())
            .abs()
                < 1.
        );
        // Doubling the radius gives sixteen times the flow.
        assert!(
            (poiseuille(
                Q::<Metre>::new(2.),
                Q::<Metre>::new(1.),
                Q::<Pascal>::new(1.),
                Q::<PascalSecond>::new(1.)
            )
            .value()
                / poiseuille(
                    Q::<Metre>::new(1.),
                    Q::<Metre>::new(1.),
                    Q::<Pascal>::new(1.),
                    Q::<PascalSecond>::new(1.)
                )
                .value()
                - 16.)
                .abs()
                < 1e-9
        );
        assert!(
            (spring_period(Q::<Kilogram>::new(1.), Q::<NewtonPerMetre>::new(TAU * TAU)).value()
                - 1.)
                .abs()
                < 1e-12
        );
        assert!(
            (first_order(
                Q::<Millimolar>::new(1.),
                Q::<PerSecond>::new(0.5),
                half_life(Q::<PerSecond>::new(0.5))
            )
            .value()
                - 0.5)
                .abs()
                < 1e-12
        );
        assert!(
            (henderson_hasselbalch::<Millimolar>(4.76, Q::new(1.), Q::new(1.)) - 4.76).abs()
                < 1e-12
        );
        assert!(
            (michaelis_menten::<MicromolarPerSecond, Micromolar>(
                Q::new(2.),
                Q::new(3.),
                Q::new(3.)
            )
            .value()
                - 1.)
                .abs()
                < 1e-12
        );
        assert!((decibel::<Watt>(Q::new(100.), Q::new(1.)).value() - 20.).abs() < 1e-12);
        assert!(
            (rc_charging(
                Q::<Coulomb>::new(1.),
                Q::<Second>::new(1.),
                Q::<Second>::new(1.)
            )
            .value()
                - (1. - (-1f64).exp()))
            .abs()
                < 1e-12
        );
    }

    #[test]
    fn every_law_has_its_own_key() {
        for (i, a) in LAWS.iter().enumerate() {
            assert!(LAWS.iter().skip(i + 1).all(|b| b.key != a.key), "{}", a.key);
        }
    }
}
