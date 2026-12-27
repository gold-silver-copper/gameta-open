//! Scratch, never merged: the string of BASE-strings.md, to see what it costs.
//!
//! One ring a period long, as [`KsString`]'s, but its join (what a string
//! loses, its stiffness, its tuning, a palm) is the string's FAR end, and the
//! bridge is half way round. Whatever hears it or touches it does so at two
//! places of the ring, as far before the bridge as behind it, with none of the
//! filters between. Tuned by [`KsString`]: its coefficients are taken as they are.

use super::{KsString, STIFF};
use crate::rest::{fallen, kept};
use crate::ring::{Ring, lagrange};

#[derive(Clone, Debug)]
pub struct FarRing {
    ring: Ring<f32>,
    whole: usize,
    /// Samples from the join to the bridge.
    bridge: usize,
    ap: f32,
    ap_x: f32,
    ap_y: f32,
    disperse: f32,
    disperse_x: [f32; STIFF],
    disperse_y: [f32; STIFF],
    damp: f32,
    prev: f32,
    palm: f32,
    palm_y: f32,
    wear: f32,
    wear_y: f32,
    loss: f32,
    follow: f32,
    follow_fall: f32,
    /// A pickup: the wave on its way to the bridge, and where each coil
    /// hears it come back.
    near: usize,
    ears: [(usize, f32); 2],
    /// The same, whole samples and parts of one kept apart.
    wholes: [usize; 2],
    parts: [f32; 2],
}

/// A place on the string: how far before and behind the bridge, and how a
/// reading there lies between two samples.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    to: usize,
    from: usize,
    w: f32,
}

impl FarRing {
    /// `s` as it is this moment, its wave and all.
    pub fn of(s: &KsString) -> FarRing {
        let bridge = s.whole / 2;
        let gap = s.ears.map(|(whole, _)| whole.saturating_sub(s.whole));
        let near = bridge.saturating_sub((gap[0] + gap[1]) / 4).max(1);
        FarRing {
            ring: s.ring.clone(),
            whole: s.whole,
            bridge,
            ap: s.ap,
            ap_x: s.ap_x,
            ap_y: s.ap_y,
            disperse: s.disperse,
            disperse_x: s.disperse_x,
            disperse_y: s.disperse_y,
            damp: s.damp,
            prev: s.prev,
            palm: s.palm,
            palm_y: s.palm_y,
            wear: s.wear,
            wear_y: s.wear_y,
            loss: s.loss,
            follow: s.follow,
            follow_fall: s.follow_fall,
            near,
            ears: [0, 1].map(|k| (near + gap[k], s.ears[k].1)),
            wholes: gap.map(|g| near + g),
            parts: s.ears.map(|(_, part)| part),
        }
    }

    /// How many samples sooner its pickup hears what [`KsString`]'s does.
    pub fn sooner(&self) -> usize {
        self.whole - self.near
    }

    /// The place `part` of the string (0..1) from its bridge.
    pub fn place(&self, part: f32) -> Place {
        let half = (0.5 * part * self.whole as f32).clamp(1.0, 0.5 * self.whole as f32 - 3.0);
        let k = half.floor();
        Place {
            to: self.bridge - k as usize,
            from: self.bridge + k as usize,
            w: half - k,
        }
    }

    /// One sample round: the far end turns the wave back.
    pub fn step(&mut self) {
        let out = self.ring.back(self.whole.saturating_sub(1));
        let lp = (1.0 - self.damp) * out + self.damp * self.prev;
        self.prev = out;
        let lp = if self.palm < 1.0 {
            self.palm_y = kept(self.palm_y + self.palm * (lp - self.palm_y));
            self.palm_y
        } else {
            lp
        };
        let lp = if self.wear < 1.0 {
            self.wear_y = kept(self.wear_y + self.wear * (lp - self.wear_y));
            self.wear_y
        } else {
            lp
        };
        let mut y = kept(self.ap * lp + self.ap_x - self.ap * self.ap_y);
        self.ap_x = lp;
        self.ap_y = y;
        if self.disperse != 0.0 {
            let a = self.disperse;
            for (x1, y1) in self.disperse_x.iter_mut().zip(&mut self.disperse_y) {
                let x = y;
                y = kept(a * x + *x1 - a * *y1);
                (*x1, *y1) = (x, y);
            }
        }
        self.follow = out.abs().max(fallen(self.follow, self.follow_fall));
        self.ring.push(kept(self.loss * y));
    }

    /// What comes to the bridge now.
    pub fn at_bridge(&self) -> f32 {
        self.ring.back(self.bridge)
    }

    /// The bridge gives it `x` back beside what a wall would.
    pub fn give(&mut self, x: f32) {
        let x = if x.is_finite() { x } else { 0.0 };
        self.ring
            .put(self.bridge, kept(self.ring.back(self.bridge) + x));
    }

    /// What its two coils hear.
    pub fn heard(&self) -> f32 {
        let came = self.ring.back(self.near);
        let [a, b] = self.ears;
        let one = |(whole, frac): (usize, f32)| came - lagrange(self.ring.taps(whole), frac);
        0.5 * (one(a) + one(b))
    }

    /// [`FarRing::heard`], from places kept apart.
    pub fn heard_apart(&self) -> f32 {
        let came = self.ring.back(self.near);
        let ([a, b], [x, y]) = (self.wholes, self.parts);
        let one = |whole: usize, part: f32| came - lagrange(self.ring.taps(whole), part);
        0.5 * (one(a, x) + one(b, y))
    }

    /// Something lies on it at `at` and takes `grip` of its motion there, as
    /// [`KsString::brush`] does at whole samples.
    pub fn touch(&mut self, at: Place, grip: f32) {
        let Place { to, from, w } = at;
        // (On its way to the bridge the place is `w` sooner, on its way back
        // as much later: both taps lean away from the bridge.)
        let read = |ring: &Ring<f32>, k: usize, next: usize| {
            (1.0 - w) * ring.back(k) + w * ring.back(next)
        };
        let speed = read(&self.ring, to, to - 1) - read(&self.ring, from, from + 1);
        let own = (1.0 - w) * (1.0 - w) + w * w;
        let given = grip * speed / (1.0 + grip * (own - 1.0));
        for (k, by) in [
            (to, -(1.0 - w) * given),
            (to - 1, -w * given),
            (from, (1.0 - w) * given),
            (from + 1, w * given),
        ] {
            self.ring.put(k, self.ring.back(k) + by);
        }
    }

    pub fn level(&self) -> f32 {
        self.follow
    }
}
