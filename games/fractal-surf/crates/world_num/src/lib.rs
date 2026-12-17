//! Numeric conversions, each in one place with its contract.
//!
//! The workspace denies bare `as` casts that can truncate, wrap, lose a
//! sign or lose precision. Every conversion the game needs is one of the
//! functions below instead: its name says what it means, and its doc says
//! the range it is exact or correct in. Rust's `as` saturates float to
//! integer and sends NaN to zero; the functions here keep those semantics
//! and say so.

/// `n` as an `f32`: a count of samples, vertices, sections or pieces.
/// Exact for every `n` below 2^24 (16.7 million).
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "counts stay far below 2^24, where f32 is exact"
)]
pub const fn count(n: usize) -> f32 {
    n as f32
}

/// `i` as an `f32`: a grid cell, a step, a signed offset. Exact for every
/// `|i|` below 2^24.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "cells stay far below 2^24, where f32 is exact"
)]
pub const fn int(i: i32) -> f32 {
    i as f32
}

/// `n` as an `f32`, for a `u32` count or index (see [`count`]).
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "counts stay far below 2^24, where f32 is exact"
)]
pub const fn count32(n: u32) -> f32 {
    n as f32
}

/// `i / n`: how far step `i` is through `n` steps. Zero when `n` is zero,
/// so a degenerate sampling yields a point rather than NaN.
#[must_use]
pub fn ratio(i: usize, n: usize) -> f32 {
    if n == 0 { 0.0 } else { count(i) / count(n) }
}

/// The `n + 1` evenly spaced parameters `0, 1/n, …, 1`, both ends
/// included: the samples of a curve cut into `n` pieces. One sample at 0
/// when `n` is zero.
pub fn steps(n: usize) -> impl DoubleEndedIterator<Item = f32> + Clone {
    (0..=n).map(move |i| ratio(i, n))
}

/// The integer at or below `x`, saturating at `i32`'s range; NaN gives 0.
#[must_use]
#[expect(clippy::cast_possible_truncation, reason = "saturating, as documented")]
pub fn floor_i32(x: f32) -> i32 {
    x.floor() as i32
}

/// The integer at or below `x` as a count or index: negative and NaN give
/// 0, and it saturates at `usize::MAX`.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "saturating at zero and at the top, as documented"
)]
pub fn floor_usize(x: f32) -> usize {
    x.floor() as usize
}

/// The integer at or above `x` as a count (see [`floor_usize`]).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "saturating at zero and at the top, as documented"
)]
pub fn ceil_usize(x: f32) -> usize {
    x.ceil() as usize
}

/// The nearest integer to `x` as a count (see [`floor_usize`]).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "saturating at zero and at the top, as documented"
)]
pub fn round_usize(x: f32) -> usize {
    x.round() as usize
}

/// The integer at or below `x` as a `u32` (see [`floor_usize`]).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "saturating at zero and at the top, as documented"
)]
pub fn floor_u32(x: f32) -> u32 {
    x.floor() as u32
}

/// The index of the cell `x` falls in, among `len` cells of unit width
/// starting at zero: clamped into `0..len`. Zero when `len` is zero.
#[must_use]
pub fn cell_index(x: f32, len: usize) -> usize {
    floor_usize(x).min(len.saturating_sub(1))
}

/// The low 32 bits of `x`, on purpose: a hash or seed folded to 32 bits.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "keeping the low bits is the point"
)]
pub const fn low32(x: u64) -> u32 {
    x as u32
}

/// The bits of `x` read as unsigned, on purpose: a cell or seed fed to a
/// hash.
#[must_use]
pub const fn bits32(x: i32) -> u32 {
    x.cast_unsigned()
}

/// A vertex or element index as `u32`, the width GPU index buffers use.
/// Saturates at `u32::MAX`; meshes stay far below 4 billion vertices.
#[must_use]
pub fn index32(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

/// A `u32` index or count as `usize`: lossless on every target the game
/// builds for (32- and 64-bit).
#[must_use]
pub fn usize32(i: u32) -> usize {
    usize::try_from(i).unwrap_or(usize::MAX)
}

/// The 24 high bits of `x` as a uniform float in `[0, 1)`: the
/// representable floats `k / 2^24`, each equally likely.
#[must_use]
pub fn unit_from_bits(x: u64) -> f32 {
    count32(low32(x >> 40)) * (1.0 / 16_777_216.0)
}

/// A world-space `f64` (a period, a storey height, a local offset) as the
/// `f32` the geometry works in: rounded to the nearest `f32`. Exact enough
/// for every distance the game uses, all far below 2^24 metres.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "rounding to the nearest f32 is the point"
)]
pub const fn narrow(x: f64) -> f32 {
    x as f32
}

/// The integer at or below a world-space `x`, saturating at `i32`'s range;
/// NaN gives 0. A cell of a lattice laid over `f64` space.
#[must_use]
#[expect(clippy::cast_possible_truncation, reason = "saturating, as documented")]
pub fn floor_i32_f64(x: f64) -> i32 {
    x.floor() as i32
}

/// Transcendental functions that give the same bits on every platform.
///
/// `f32::sin` and friends call the platform's C maths library (glibc,
/// Apple's libm, the MSVC runtime), which may differ in the last bit; the
/// generator compares such values against thresholds, so a shared seed
/// could build a different world on another machine. These call the
/// pure-Rust `libm` instead (`references/papers/determinism/`). `sqrt`
/// and the arithmetic operators are exactly rounded by IEEE 754 and need
/// no replacement; `to_radians` and `to_degrees` are one multiplication.
pub trait Portable: Sized {
    fn psin(self) -> Self;
    fn pcos(self) -> Self;
    fn psin_cos(self) -> (Self, Self);
    fn ptan(self) -> Self;
    fn pasin(self) -> Self;
    fn pacos(self) -> Self;
    fn patan(self) -> Self;
    fn patan2(self, x: Self) -> Self;
    fn ptanh(self) -> Self;
    fn pexp(self) -> Self;
    fn pln(self) -> Self;
    fn ppowf(self, n: Self) -> Self;
    /// `self` to an integer power by repeated multiplication (each step
    /// exactly rounded), as `powi` promises nothing about.
    fn ppowi(self, n: i32) -> Self;
    fn phypot(self, other: Self) -> Self;
}

impl Portable for f32 {
    fn psin(self) -> Self {
        libm::sinf(self)
    }
    fn pcos(self) -> Self {
        libm::cosf(self)
    }
    fn psin_cos(self) -> (Self, Self) {
        libm::sincosf(self)
    }
    fn ptan(self) -> Self {
        libm::tanf(self)
    }
    fn pasin(self) -> Self {
        libm::asinf(self)
    }
    fn pacos(self) -> Self {
        libm::acosf(self)
    }
    fn patan(self) -> Self {
        libm::atanf(self)
    }
    fn patan2(self, x: Self) -> Self {
        libm::atan2f(self, x)
    }
    fn ptanh(self) -> Self {
        libm::tanhf(self)
    }
    fn pexp(self) -> Self {
        libm::expf(self)
    }
    fn pln(self) -> Self {
        libm::logf(self)
    }
    fn ppowf(self, n: Self) -> Self {
        libm::powf(self, n)
    }
    fn ppowi(self, n: i32) -> Self {
        let mut result = 1.0;
        for _ in 0..n.unsigned_abs() {
            result *= self;
        }
        if n < 0 { 1.0 / result } else { result }
    }
    fn phypot(self, other: Self) -> Self {
        libm::hypotf(self, other)
    }
}

impl Portable for f64 {
    fn psin(self) -> Self {
        libm::sin(self)
    }
    fn pcos(self) -> Self {
        libm::cos(self)
    }
    fn psin_cos(self) -> (Self, Self) {
        libm::sincos(self)
    }
    fn ptan(self) -> Self {
        libm::tan(self)
    }
    fn pasin(self) -> Self {
        libm::asin(self)
    }
    fn pacos(self) -> Self {
        libm::acos(self)
    }
    fn patan(self) -> Self {
        libm::atan(self)
    }
    fn patan2(self, x: Self) -> Self {
        libm::atan2(self, x)
    }
    fn ptanh(self) -> Self {
        libm::tanh(self)
    }
    fn pexp(self) -> Self {
        libm::exp(self)
    }
    fn pln(self) -> Self {
        libm::log(self)
    }
    fn ppowf(self, n: Self) -> Self {
        libm::pow(self, n)
    }
    fn ppowi(self, n: i32) -> Self {
        let mut result = 1.0;
        for _ in 0..n.unsigned_abs() {
            result *= self;
        }
        if n < 0 { 1.0 / result } else { result }
    }
    fn phypot(self, other: Self) -> Self {
        libm::hypot(self, other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions_keep_their_contracts() {
        assert_eq!(ratio(3, 0), 0.0);
        assert!(steps(4).eq([0.0, 0.25, 0.5, 0.75, 1.0]));
        assert_eq!(floor_usize(-3.5), 0);
        assert_eq!(floor_usize(f32::NAN), 0);
        assert_eq!(cell_index(9.7, 4), 3);
        assert_eq!(cell_index(1.0, 0), 0);
        assert!(unit_from_bits(u64::MAX) < 1.0);
    }
}
