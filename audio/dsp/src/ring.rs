//! The one delay ring and its one fractional reader.
//!
//! A ring holds the last `len` values pushed. It is mirrored: every value is
//! written twice, `len` apart, so the last `n` values always lie in one
//! contiguous slice ([`Ring::window`]) and no read wraps. An FIR filter's
//! history, a delay line, a reverb's lines and a waveguide's tube are all one
//! of these.

use crate::filter::TINY;

/// The last `len` values pushed, oldest first in every window. The default
/// ring is empty: it holds nothing, takes pushes and gives zeros (a place
/// to leave while a ring is moved, allocating nothing).
#[derive(Clone, Debug, Default)]
pub struct Ring<T> {
    buf: Vec<T>,
    len: usize,
    /// Where the next value is written (and `len` after it).
    at: usize,
}

impl<T: Copy + Default> Ring<T> {
    /// Holds `len` values (at least 4), all zero. It allocates here and
    /// never again.
    pub fn new(len: usize) -> Ring<T> {
        let len = len.max(4);
        Ring {
            buf: vec![T::default(); 2 * len],
            len,
            at: 0,
        }
    }

    /// How many values it holds (fixed when it is made; a ring is never
    /// emptier or fuller).
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn push(&mut self, x: T) {
        if let Some(slot) = self.buf.get_mut(self.at) {
            *slot = x;
        }
        if let Some(slot) = self.buf.get_mut(self.at + self.len) {
            *slot = x;
        }
        self.at += 1;
        if self.at >= self.len {
            self.at = 0;
        }
    }

    /// The value pushed `ago` pushes back (0 is the latest; past the
    /// oldest it is the oldest).
    #[inline]
    pub fn back(&self, ago: usize) -> T {
        let Some(oldest) = self.len.checked_sub(1) else {
            return T::default();
        };
        let ago = ago.min(oldest);
        self.buf
            .get(self.at + self.len - 1 - ago)
            .copied()
            .unwrap_or_default()
    }

    /// Writes `x` over the value pushed `ago` pushes back (0 the latest;
    /// `len - 1` the oldest, the one the next push replaces, so `len - 1 - k`
    /// is the slot that will be the oldest `k` pushes from now). Past the
    /// oldest, nothing is written.
    pub fn put(&mut self, ago: usize, x: T) {
        if ago >= self.len {
            return;
        }
        let i = self.at + self.len - 1 - ago;
        let mirror = if i >= self.len {
            i - self.len
        } else {
            i + self.len
        };
        for j in [i, mirror] {
            if let Some(slot) = self.buf.get_mut(j) {
                *slot = x;
            }
        }
    }

    /// The last `n` values (at most `len`), oldest first, in one slice.
    pub fn window(&self, n: usize) -> &[T] {
        let n = n.min(self.len);
        let end = self.at + self.len;
        self.buf.get(end - n..end).unwrap_or(&[])
    }

    /// Every value back to zero, in place.
    pub fn clear(&mut self) {
        self.buf.fill(T::default());
        self.at = 0;
    }
}

impl<T: Copy + Default + PartialEq> Ring<T> {
    /// Whether every value it holds is zero.
    pub fn silent(&self) -> bool {
        self.window(self.len).iter().all(|x| *x == T::default())
    }
}

impl Ring<f32> {
    /// The value `ago` samples back, a fraction of a sample and all: the
    /// one fractional reader, a four-point third-order Lagrange
    /// interpolator (exact on cubics, flat to a few tenths of a dB up to a
    /// quarter of the rate). `ago` is held to 1 ..= `len - 3` (a delay that
    /// is no number is 1).
    #[inline]
    pub fn read(&self, ago: f32) -> f32 {
        let (whole, frac) = self.place(ago);
        lagrange(self.taps(whole), frac)
    }

    /// Where [`Ring::read`] reads for `ago`: whole samples back, and how much
    /// further. (For a reader that stays there: many places read by one loop.)
    #[inline]
    pub(crate) fn place(&self, ago: f32) -> (usize, f32) {
        let most = self.len.saturating_sub(3).max(1) as f32;
        let ago = ago.max(1.0).min(most);
        let whole = ago as usize;
        (whole, ago - whole as f32)
    }

    /// The four values [`lagrange`] reads at a [`Ring::place`] (zeros where the
    /// ring holds none).
    #[inline]
    pub(crate) fn taps(&self, whole: usize) -> [f32; 4] {
        let Some(base) = (self.at + self.len).checked_sub(whole + 3) else {
            return [0.0; 4];
        };
        match self.buf.get(base..base + 4) {
            Some(&[t3, t2, t1, t0]) => [t0, t1, t2, t3],
            _ => [0.0; 4],
        }
    }
}

/// The one cubic: the third-order Lagrange polynomial through four values
/// a sample apart (`taps`, at -1, 0, 1 and 2), read `frac` (0 ..= 1) past
/// the second. Exact on the taps: at `frac` 0 it is `taps[1]` itself.
#[inline]
pub fn lagrange([t0, t1, t2, t3]: [f32; 4], frac: f32) -> f32 {
    let x = frac + 1.0;
    -t0 * (x - 1.0) * (x - 2.0) * (x - 3.0) / 6.0 + t1 * x * (x - 2.0) * (x - 3.0) / 2.0
        - t2 * x * (x - 1.0) * (x - 3.0) / 2.0
        + t3 * x * (x - 1.0) * (x - 2.0) / 6.0
}

/// The sum of `a` times `b`, sample for sample, as far as the shorter
/// goes: summed in eight lanes (which a processor does four or eight at a time),
/// the lanes then one after another, then what is left over. Always in this
/// order, so it is the same to the last bit wherever it is reckoned.
pub(crate) fn dot(a: &[f32], b: &[f32]) -> f32 {
    let both = a.len().min(b.len());
    let (a, b) = (a.get(..both).unwrap_or(&[]), b.get(..both).unwrap_or(&[]));
    let ((a8, a_rest), (b8, b_rest)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    let rest: f32 = a_rest.iter().zip(b_rest).map(|(x, y)| x * y).sum();
    let mut lanes = [0.0f32; 8];
    for (x, y) in a8.iter().zip(b8) {
        for ((lane, x), y) in lanes.iter_mut().zip(x).zip(y) {
            *lane += x * y;
        }
    }
    lanes.iter().sum::<f32>() + rest
}

crate::restored! {
    /// A ring of samples that counts the frames it has been written only
    /// silence (a value under [`TINY`] is written as exact zero): past its length,
    /// it holds nothing. A delay line's state, for knowing when it is quiet.
    #[derive(Clone, Debug)]
    pub(crate) struct QuietRing {
        pub(crate) ring: Ring<f32>,
        still: usize,
    }
}

impl QuietRing {
    pub(crate) fn new(len: usize) -> QuietRing {
        let ring = Ring::new(len);
        let still = ring.len();
        QuietRing { ring, still }
    }

    pub(crate) fn push(&mut self, x: f32) {
        if x.abs() < TINY {
            self.ring.push(0.0);
            self.still = self.still.saturating_add(1);
        } else {
            self.ring.push(x);
            self.still = 0;
        }
    }

    /// Whether it holds nothing but zero.
    pub(crate) fn silent(&self) -> bool {
        self.still >= self.ring.len()
    }

    pub(crate) fn clear(&mut self) {
        self.ring.clear();
        self.still = self.ring.len();
    }
}

impl<T: Copy> crate::Restore for Ring<T> {
    /// What it holds copied back in place (the two are as long).
    fn restore(&mut self, made: &Self) {
        for (x, m) in self.buf.iter_mut().zip(&made.buf) {
            *x = *m;
        }
        (self.len, self.at) = (made.len, made.at);
    }
}
