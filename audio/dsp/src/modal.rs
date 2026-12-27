//! A modal resonator bank: bells, bars, plates, bodies.

use crate::rest::kept;
use std::f64::consts::TAU;

/// One mode: a decaying sine, kept as a phasor that turns and shrinks a
/// little every sample. In double precision, so a low mode is in tune
/// (a single-precision two-pole filter detunes modes far below the rate).
#[derive(Clone, Copy, Debug, Default)]
struct Mode {
    freq: f32,
    t60: f32,
    amp: f64,
    /// The per-sample turn and shrink: r·cos w and r·sin w.
    c: f64,
    s: f64,
    /// The same as last set, and the turn's angle w: what
    /// [`Modal::lean`] leans from.
    set: (f64, f64),
    w: f64,
    re: f64,
    im: f64,
}

/// `N` resonant modes rung by an input: an impulse strikes them, noise
/// bows or scrapes them, any sound is coloured by them. Strike it, damp
/// it, bend its pitch while it rings, and read how loud it still is (to
/// retire or steal a voice).
#[derive(Clone, Copy, Debug)]
pub struct Modal<const N: usize> {
    rate: f32,
    modes: [Mode; N],
    bend: f32,
}

impl<const N: usize> Modal<N> {
    /// Each mode is `(freq Hz, t60 seconds, amp)`: an impulse of 1 rings it
    /// at about `amp` peak, falling 60 dB in `t60`. Modes at or above
    /// Nyquist are silent.
    pub fn new(rate: f32, modes: [(f32, f32, f32); N]) -> Modal<N> {
        let mut bank = Modal {
            rate,
            modes: [Mode::default(); N],
            bend: 1.0,
        };
        for (i, (f, t60, amp)) in modes.into_iter().enumerate() {
            bank.set(i, f, t60, amp);
        }
        bank
    }

    fn coefs(&self, m: &mut Mode, t60: f32) {
        let rate = f64::from(self.rate);
        let w = TAU * f64::from(m.freq * self.bend) / rate;
        if !(w > 0.0 && w < std::f64::consts::PI * 0.98) {
            (m.c, m.s, m.set, m.w) = (0.0, 0.0, (0.0, 0.0), 0.0);
            return;
        }
        let r = 0.001f64.powf(1.0 / (f64::from(t60.max(1e-4)) * rate));
        (m.c, m.s) = (r * w.cos(), r * w.sin());
        (m.set, m.w) = ((m.c, m.s), w);
    }

    /// Leans mode `i`'s pitch `part` of itself off where it was set (held
    /// to a twentieth either way: a plate's modes wandering, a string
    /// drifting), keeping its ring time. Cheap enough to do every few
    /// samples for every mode: no sine is worked out, the turn it has is
    /// turned a little further. [`Modal::set`], [`Modal::bend`] and
    /// [`Modal::damp`] put it back where it was set.
    pub fn lean(&mut self, i: usize, part: f32) {
        if let Some(m) = self.modes.get_mut(i) {
            let part = if part.is_finite() { part } else { 0.0 };
            let d = (m.w * f64::from(part.clamp(-0.05, 0.05))).clamp(-0.99, 0.99);
            // (As long as it was, and never longer: a turn of d is d
            // across and this much along.)
            let keep = (1.0 - d * d).sqrt();
            m.c = m.set.0 * keep - m.set.1 * d;
            m.s = m.set.1 * keep + m.set.0 * d;
        }
    }

    /// Changes mode `i`, keeping what it rings with. (A mode whose pitch,
    /// ring or `amp` is no number is a silent one.)
    pub fn set(&mut self, i: usize, freq: f32, t60: f32, amp: f32) {
        let (freq, t60, amp) = if freq.is_finite() && t60.is_finite() && amp.is_finite() {
            (freq, t60, amp)
        } else {
            (0.0, 0.0, 0.0)
        };
        let mut m = self.modes.get(i).copied().unwrap_or_default();
        (m.freq, m.t60, m.amp) = (freq, t60, f64::from(amp));
        self.coefs(&mut m, t60);
        if let Some(slot) = self.modes.get_mut(i) {
            *slot = m;
        }
    }

    /// Bends every mode's pitch by `ratio` while it rings (a struck drum's
    /// pitch falling, a slide), keeping the ring times.
    pub fn bend(&mut self, ratio: f32) {
        self.bend = ratio;
        for i in 0..N {
            if let Some(mut m) = self.modes.get(i).copied() {
                let t60 = m.t60;
                self.coefs(&mut m, t60);
                if let Some(slot) = self.modes.get_mut(i) {
                    *slot = m;
                }
            }
        }
    }

    /// Shortens every mode's ring to at most `t60` from now (a damper, a
    /// hand on the bar), keeping its pitch, also while it is bent
    /// ([`Modal::bend`]). [`Modal::set`] or a new strike with fresh modes
    /// undoes it.
    pub fn damp(&mut self, t60: f32) {
        for i in 0..N {
            if let Some(mut m) = self.modes.get(i).copied() {
                let t = m.t60.min(t60);
                m.t60 = t;
                self.coefs(&mut m, t);
                if let Some(slot) = self.modes.get_mut(i) {
                    *slot = m;
                }
            }
        }
    }

    /// Strikes every mode at once with an impulse of `force`.
    pub fn strike(&mut self, force: f32) {
        for m in &mut self.modes {
            m.re += m.amp * f64::from(force);
        }
    }

    /// Stops everything at once.
    pub fn silence(&mut self) {
        for m in &mut self.modes {
            (m.re, m.im) = (0.0, 0.0);
        }
    }

    /// How loud it still rings: the sum of every mode's amplitude.
    pub fn level(&self) -> f32 {
        self.modes
            .iter()
            .map(|m| (m.re * m.re + m.im * m.im).sqrt())
            .sum::<f64>() as f32
    }

    pub fn run(&mut self, x: f32) -> f32 {
        let x = f64::from(x);
        let mut out = 0.0;
        for m in &mut self.modes {
            let re = m.c * m.re - m.s * m.im + m.amp * x;
            let im = m.s * m.re + m.c * m.im;
            (m.re, m.im) = (kept(re), kept(im));
            out += m.im;
        }
        out as f32
    }
}

impl<const N: usize> crate::Restore for Modal<N> {
    fn restore(&mut self, made: &Self) {
        *self = *made;
    }
}
