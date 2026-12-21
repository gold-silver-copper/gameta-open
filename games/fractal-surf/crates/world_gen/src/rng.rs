//! The generator's one hash: SplitMix64's (Steele, Lea and Flood 2014,
//! `references/papers/determinism/`), defined here so the world depends on
//! no crate and no hash-map order.
//!
//! Every float it hands out is in `[0, 1)`: one of the 2^24 values `k / 2^24`
//! an `f32` represents exactly, each equally likely, so `x * n` floors to an
//! index below `n`.

/// The golden-ratio increment SplitMix64 steps by.
const GOLDEN: u64 = 0x9e37_79b9_7f4a_7c15;

/// Stafford's mix13: SplitMix64's output function, a bijection on `u64`
/// that spreads every input bit over every output bit.
const fn finalize(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// One SplitMix64 step from `value`: a well-mixed `u64` for a key.
const fn mix64(value: u64) -> u64 {
    finalize(value.wrapping_add(GOLDEN))
}

/// A uniform number in `[0, 1)` from a seed and a salt, without a stream:
/// one roll, the same every time it is asked. The salt is mixed before it meets the seed, so
/// salts that differ in a few bits give unrelated rolls.
pub fn unit_hash(seed: u64, salt: u64) -> f32 {
    crate::num::unit_from_bits(finalize(seed ^ mix64(salt)))
}

/// The one of `options` a roll in `[0, 1)` lands on, each as likely as
/// another; `None` of none.
pub fn pick<T: Copy>(options: &[T], roll: f32) -> Option<T> {
    let index = crate::num::cell_index(roll * crate::num::count(options.len()), options.len());
    options.get(index).copied()
}
