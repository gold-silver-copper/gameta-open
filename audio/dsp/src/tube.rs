//! A tube of air, as the brass, the woodwinds and the organ's pipes have
//! it: what the models take as given.

/// The speed of sound (m/s).
pub(crate) const C: f32 = 343.0;
/// Players (a mouth and a tube each) an instrument has: the notes it
/// sounds at once.
pub(crate) const PLAYERS: usize = 8;

/// What the player does for a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breath {
    /// Tongued, blown for as long as the note lasts, then stopped.
    Long,
    /// Tongued and short, however long the note is written.
    Staccato,
    /// Not tongued: the breath of the note before goes on, and the lips,
    /// the valves or the fingers move to this one. With nobody sounding,
    /// a long note.
    Slur,
}
crate::restore_copy!(Breath);

/// One set of controls for the instrument, including its ringing players.
#[derive(Clone, Copy)]
pub(crate) struct Expression {
    pub breath: f32,
    pub set: f32,
    pub vibrato: f32,
    pub ratio: f32,
}

impl Expression {
    pub fn new(breath: f32, embouchure: f32, vibrato: f32, ratio: f32) -> Self {
        let held =
            |x: f32, lo: f32, hi: f32, or: f32| if x.is_finite() { x.clamp(lo, hi) } else { or };
        Self {
            breath: held(breath, 0.25, 2.0, 1.0),
            set: held(embouchure, -1.0, 1.0, 0.0) * (2f32.powf(1.0 / 12.0) - 1.0),
            vibrato: held(vibrato, 0.0, 4.0, 1.0),
            ratio: held(ratio, 0.89, 1.123, 1.0),
        }
    }
}

/// The sample rate an instrument is made for: [`crate::rate`]'s, or
/// the nearest to it that one can be (8 kHz to 384 kHz): the buffers
/// are sized by it.
pub(crate) fn rate(rate: f32) -> f32 {
    crate::rate(rate).clamp(8000.0, 384_000.0)
}

/// What the walls of a tube of `radius` (m) leave of a wave of `hz`
/// that has gone `metres` along it: the share lost a metre is 3e-5
/// times the square root of the frequency, over the radius.
pub(crate) fn walls(hz: f32, radius: f32, metres: f32) -> f32 {
    (-3e-5 * hz.sqrt() / radius * metres).exp()
}

/// How far behind a one-pole low-pass of coefficient `a` leaves a sine
/// of `w` radians a sample, in radians, and what it leaves of it.
pub(crate) fn lag(a: f32, w: f32) -> (f32, f32) {
    let b = 1.0 - a;
    let gain = a / (1.0 + b * b - 2.0 * b * w.cos()).max(1e-9).sqrt();
    ((b * w.sin()).atan2(1.0 - b * w.cos()), gain)
}

/// A one-pole low-pass's coefficient for a corner of `hz`.
pub(crate) fn pole(rate: f32, hz: f32) -> f32 {
    1.0 - (-std::f32::consts::TAU * hz.min(0.45 * rate) / rate).exp()
}

/// A number from 0 to 1 that is one's own (a pipe's, a singer's): by
/// who it is (`a`, `b`) and which of its traits.
pub(crate) fn own(a: u32, b: u32, which: u32) -> f32 {
    let mut x =
        a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ which.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x >> 8) as f32 / (1u32 << 24) as f32
}
