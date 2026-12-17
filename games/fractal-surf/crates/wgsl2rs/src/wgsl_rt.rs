mod wgsl_rt {
    //! What the generated functions call for the places WGSL and Rust
    //! differ. Scalars only: vector forms are spelled out a component at a
    //! time where they are used.

    /// An index of either integer type, clamped into `0..len` (0 when
    /// `len` is 0): WGSL reads of an index out of range give some element
    /// in range, here the nearest.
    pub trait Index: Copy {
        fn clamp_to(self, len: usize) -> usize;
    }
    impl Index for u32 {
        #[inline]
        fn clamp_to(self, len: usize) -> usize {
            (self as usize).min(len.saturating_sub(1))
        }
    }
    impl Index for i32 {
        #[inline]
        fn clamp_to(self, len: usize) -> usize {
            if self < 0 { 0 } else { (self as usize).min(len.saturating_sub(1)) }
        }
    }

    /// `i` clamped into an array of `len` elements.
    #[inline]
    pub fn ix<I: Index>(i: I, len: usize) -> usize {
        i.clamp_to(len)
    }

    /// Element `i` of a runtime-sized array, clamped; `zero` if it is empty.
    #[inline]
    pub fn at<'a, T, I: Index>(s: &'a [T], i: I, zero: &'a T) -> &'a T {
        s.get(i.clamp_to(s.len())).unwrap_or(zero)
    }

    /// Word `i` of a buffer, 0 past its end.
    #[inline]
    pub fn word(words: &[u32], i: usize) -> u32 {
        words.get(i).copied().unwrap_or(0)
    }

    /// A buffer's words from `i` on, none past its end.
    #[inline]
    pub fn tail(words: &[u32], i: usize) -> &[u32] {
        words.get(i..).unwrap_or(&[])
    }

    // Integer division: by zero, or the least integer by -1, gives the
    // dividend, and their remainder 0 (WGSL 8.7).
    #[inline]
    pub fn div_i32(a: i32, b: i32) -> i32 {
        a.checked_div(b).unwrap_or(a)
    }
    #[inline]
    pub fn rem_i32(a: i32, b: i32) -> i32 {
        a.checked_rem(b).unwrap_or(0)
    }
    #[inline]
    pub fn div_u32(a: u32, b: u32) -> u32 {
        a.checked_div(b).unwrap_or(a)
    }
    #[inline]
    pub fn rem_u32(a: u32, b: u32) -> u32 {
        a.checked_rem(b).unwrap_or(0)
    }

    // `min` and `max` as WGSL words them: the second only if it is
    // strictly on the right side of the first.
    #[inline]
    pub fn min(a: f32, b: f32) -> f32 {
        if b < a { b } else { a }
    }
    #[inline]
    pub fn max(a: f32, b: f32) -> f32 {
        if a < b { b } else { a }
    }
    #[inline]
    pub fn clamp(x: f32, low: f32, high: f32) -> f32 {
        min(max(x, low), high)
    }
    #[inline]
    pub fn sign(x: f32) -> f32 {
        if x > 0.0 {
            1.0
        } else if x < 0.0 {
            -1.0
        } else {
            0.0
        }
    }
    #[inline]
    pub fn fract(x: f32) -> f32 {
        x - x.floor()
    }
    #[inline]
    pub fn mix(a: f32, b: f32, t: f32) -> f32 {
        a * (1.0 - t) + b * t
    }
    #[inline]
    pub fn step(edge: f32, x: f32) -> f32 {
        if edge <= x { 1.0 } else { 0.0 }
    }
    #[inline]
    pub fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
        let t = clamp((x - low) / (high - low), 0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
    #[inline]
    pub fn inverse_sqrt(x: f32) -> f32 {
        1.0 / x.sqrt()
    }

    /// `refract`'s discriminant, from the ratio of indices and the dot of
    /// the normal with the incident ray: negative means total reflection.
    #[inline]
    pub fn refract_k(eta: f32, d: f32) -> f32 {
        1.0 - eta * eta * (1.0 - d * d)
    }

    /// A float split into a fraction in `[0.5, 1)` (signed) and a power of
    /// two; zero and the non-finite come back as they are, with 0.
    #[inline]
    pub fn frexp(x: f32) -> (f32, i32) {
        if x == 0.0 || !x.is_finite() {
            return (x, 0);
        }
        // A subnormal is scaled up to a normal first.
        let (x, bias) = if x.abs() < f32::MIN_POSITIVE { (x * 16_777_216.0, -24) } else { (x, 0) };
        let bits = x.to_bits();
        let exponent = ((bits >> 23) & 0xff) as i32 - 126;
        (f32::from_bits((bits & 0x807f_ffff) | (126 << 23)), exponent + bias)
    }

    /// `x * 2^e`, in two steps so a subnormal result is reached without
    /// the power itself under- or overflowing.
    #[inline]
    pub fn ldexp(x: f32, e: i32) -> f32 {
        let e = e.clamp(-300, 300);
        let half = e / 2;
        x * 2.0f32.powi(half) * 2.0f32.powi(e - half)
    }

    // The place of the highest bit that differs from the sign (for the
    // unsigned: the highest set), or -1 if there is none.
    #[inline]
    pub fn first_leading_bit_u32(x: u32) -> u32 {
        if x == 0 { u32::MAX } else { 31 - x.leading_zeros() }
    }
    #[inline]
    pub fn first_leading_bit_i32(x: i32) -> i32 {
        let magnitude = if x < 0 { !x } else { x };
        first_leading_bit_u32(magnitude as u32) as i32
    }
    /// The place of the lowest set bit, or -1 (all ones) if there is none.
    #[inline]
    pub fn first_trailing_bit(x: u32) -> u32 {
        if x == 0 { u32::MAX } else { x.trailing_zeros() }
    }

    /// `count` bits of `x` from bit `offset`, both clamped into the word.
    #[inline]
    pub fn extract_bits_u32(x: u32, offset: u32, count: u32) -> u32 {
        let o = offset.min(32);
        let c = count.min(32 - o);
        if c == 0 { 0 } else { x.wrapping_shl(32 - c - o).wrapping_shr(32 - c) }
    }
    /// The same, sign-extended from the field's highest bit.
    #[inline]
    pub fn extract_bits_i32(x: i32, offset: u32, count: u32) -> i32 {
        let o = offset.min(32);
        let c = count.min(32 - o);
        if c == 0 { 0 } else { x.wrapping_shl(32 - c - o).wrapping_shr(32 - c) }
    }
    /// `x` with `count` bits from bit `offset` replaced by `new`'s lowest.
    #[inline]
    pub fn insert_bits_u32(x: u32, new: u32, offset: u32, count: u32) -> u32 {
        let o = offset.min(32);
        let c = count.min(32 - o);
        if c == 0 {
            return x;
        }
        let mask = u32::MAX.wrapping_shr(32 - c).wrapping_shl(o);
        (x & !mask) | (new.wrapping_shl(o) & mask)
    }
    #[inline]
    pub fn insert_bits_i32(x: i32, new: i32, offset: u32, count: u32) -> i32 {
        insert_bits_u32(x as u32, new as u32, offset, count) as i32
    }
}
