//! A stretch of tube whose width changes: a brass bell and what stands in it.
//!
//! It is cut into slices as long as a wave goes in a sample. At every joint of
//! two slices part of each wave goes on and part turns back, by the two widths;
//! at one of them a hollow body may open beside the way. The last slice is open
//! to the air: long waves turn back upside down, the rest is let out. The
//! widths may change while it sounds.

use crate::rest::kept;
use crate::tube::{C, over, pole, times};
use std::f32::consts::PI;

/// Under what (Hz) a pressure is as good as standing: under every note.
const STANDS: f32 = 20.0;
/// How many frequencies [`Flare::answers`] is asked at once.
pub(crate) const ASKED: usize = 8;

crate::restored! {
    /// Its shape, as its waves find it: whoever plays the instrument has the same.
    #[derive(Clone, Debug)]
    pub(crate) struct Flare {
        /// What each joint turns back, and what a slice after it leaves of a wave.
        joints: Vec<f32>,
        rubs: Vec<f32>,
        /// The hollow body: the joint it opens at, the samples down it and back,
        /// and the shares of the areas that meet there.
        at: usize,
        long: usize,
        meet: [f32; 3],
        /// The open end's low-pass, and how loud its pressure is heard.
        end: f32,
        heard: f32,
        /// How much of what an open bell lets out comes through the walls of what
        /// stands in it, from the body on, and that bell's own low-pass.
        walls: (f32, f32),
        /// What the rubbing takes of a standing pressure, which rubs at nothing:
        /// given back under the low-pass of [`STANDS`].
        short: (f32, f32),
    }
}

/// What it does with a sine: what comes back and what is let out (each a
/// complex number), of so many frequencies.
pub(crate) type Answers = [[(f32, f32); ASKED]; 2];

impl Flare {
    /// `slices` of it, with a body at joint `at`, `long` samples both ways.
    pub fn new(slices: usize, at: usize, long: usize) -> Flare {
        let slices = slices.max(2);
        Flare {
            joints: vec![0.0; slices],
            rubs: vec![1.0; slices],
            at: at.clamp(1, slices - 1),
            long: long.max(2),
            meet: [1.0, 1.0, 0.0],
            end: 1.0,
            heard: 1.0,
            walls: (0.0, 1.0),
            short: (0.0, 1.0),
        }
    }

    /// Given its shape: the area of each slice (from the one before it on) and
    /// what that leaves of a wave, the body's area, the radius of its mouth
    /// where `wide` is that of the open one, and what comes through the walls.
    pub fn shape(
        &mut self,
        rate: f32,
        mut slices: impl Iterator<Item = (f32, f32)>,
        body: f32,
        (rim, wide): (f32, f32),
        through: f32,
    ) {
        // (An open end turns back all of a long wave and less of a short one:
        // Levine and Schwinger's end, as one pole.)
        let end = |radius: f32| 1.0 / (1.0 + 1.2266 * radius * rate / C);
        // (What is heard far off goes as the air moved, not as the pressure at
        // the rim: a narrow way out gives less of the same pressure.)
        (self.end, self.heard) = (end(rim), rim / wide);
        self.walls = (through, end(wide));
        let mut before = slices.next().map_or(1.0, |s| s.0);
        let joints = self.joints.iter_mut().zip(&mut self.rubs);
        for (k, ((joint, rub), (area, leaves))) in joints.zip(slices).enumerate() {
            (*joint, *rub) = ((before - area) / (before + area), leaves);
            if k == self.at {
                self.meet = [before, area, body].map(|a| 2.0 * a / (before + area + body));
            }
            before = area;
        }
        let left: f32 = self.rubs.iter().product();
        self.short = (1.0 - left * left, pole(rate, STANDS));
    }

    /// What it makes of sines of `turns` radians a sample.
    pub fn answers(&self, turns: [f32; ASKED]) -> Answers {
        let late = turns.map(|w| (w.cos(), -w.sin()));
        let last = self.joints.len().saturating_sub(1);
        // What an open end of pole `a` sends back upside down.
        let low = |a: f32, z: (f32, f32)| over((a, 0.0), (1.0 - (1.0 - a) * z.0, (a - 1.0) * z.1));
        let turned = late.map(|z| low(self.end, z));
        let mut back = turned.map(|(re, im)| (-re, -im));
        let mut out = turned.map(|(re, im)| (1.0 - re, -im));
        let mut past = out;
        for (k, (joint, rub)) in self.joints.iter().zip(&self.rubs).enumerate().rev() {
            for (((back, out), past), (z, w)) in
                (back.iter_mut().zip(&mut out).zip(&mut past)).zip(late.iter().zip(&turns))
            {
                let gone = (z.0 * rub, z.1 * rub);
                // (The last slice is as long as half the others: its end lets
                // go of a wave as it comes, and sends back the next sample.)
                let to = if k == last { (*rub, 0.0) } else { gone };
                let far = times(times(*back, to), gone);
                let here = if k == self.at {
                    let deep = w * self.long as f32;
                    let hollow = (0.6 * deep.cos(), -0.6 * deep.sin());
                    // (By what each lets through: the tube on, and the body.)
                    let lets = |r: (f32, f32)| over((1.0 - r.0, -r.1), (1.0 + r.0, r.1));
                    let (on, aside) = (lets(far), lets(hollow));
                    let [a, b, c] = self.meet;
                    let both = (b * on.0 + c * aside.0, b * on.1 + c * aside.1);
                    over((a - both.0, -both.1), (a + both.0, both.1))
                } else {
                    let (re, im) = (joint * far.0, joint * far.1);
                    over((joint + far.0, far.1), (1.0 + re, im))
                };
                let goes = over((1.0 + here.0, here.1), (1.0 + far.0, far.1));
                *out = times(times(*out, to), goes);
                if k == self.at {
                    *past = *out;
                }
                *back = here;
            }
        }
        let (short, stands) = self.short;
        for (back, z) in back.iter_mut().zip(late) {
            let (re, im) = low(stands, z);
            *back = (back.0 - short * re, back.1 - short * im);
        }
        let (through, wide) = self.walls;
        for ((out, past), z) in out.iter_mut().zip(past).zip(late) {
            let reached = over(*out, past);
            let kept = low(wide, z);
            let leaks = times(reached, (1.0 - kept.0, -kept.1));
            *out = (
                self.heard * out.0 + through * leaks.0,
                self.heard * out.1 + through * leaks.1,
            );
        }
        [back, out]
    }
}

crate::restored! {
    /// The waves in one.
    #[derive(Clone, Debug, Default)]
    pub(crate) struct Within {
        /// On their way out and back, a slice each, and what each joint adds.
        out: Vec<f32>,
        back: Vec<f32>,
        adds: Vec<f32>,
        hollow: Vec<f32>,
        slot: usize,
        end: f32,
        leak: f32,
        stands: f32,
        /// What it lets out.
        pub lets: f32,
    }
}

impl Within {
    pub fn new(flare: &Flare) -> Within {
        let none = vec![0.0; flare.joints.len()];
        Within {
            out: none.clone(),
            back: none.clone(),
            adds: none,
            hollow: vec![0.0; flare.long],
            ..Within::default()
        }
    }

    /// Nothing moves in it.
    pub fn still(&mut self) {
        for x in [&mut self.out, &mut self.back, &mut self.hollow] {
            x.fill(0.0);
        }
        (self.end, self.leak, self.stands, self.lets) = (0.0, 0.0, 0.0, 0.0);
    }

    /// One sample: what comes back for the wave that `arrived` at it.
    pub fn run(&mut self, flare: &Flare, arrived: f32) -> f32 {
        let Some(last) = self.out.len().checked_sub(1) else {
            return 0.0;
        };
        let at = |x: &[f32], k: usize| x.get(k).copied().unwrap_or(0.0);
        if let Some(first) = self.out.first_mut() {
            *first = arrived;
        }
        let waves = self.out.iter().zip(&self.back).zip(&flare.joints);
        for (adds, ((out, back), joint)) in self.adds.iter_mut().zip(waves) {
            *adds = joint * (out - back);
        }
        // Where the body opens three tubes meet: the pressure they share.
        let (out, back) = (at(&self.out, flare.at), at(&self.back, flare.at));
        if let (Some(hollow), Some(adds)) =
            (self.hollow.get_mut(self.slot), self.adds.get_mut(flare.at))
        {
            let from = 0.6 * *hollow;
            let [a, b, c] = flare.meet;
            let shared = a * out + b * back + c * from;
            *adds = shared - out - back;
            *hollow = kept(shared - from);
        }
        self.slot = (self.slot + 1) % self.hollow.len().max(1);
        self.leak += flare.walls.1 * (out - self.leak);
        let returned = at(&self.back, 0) + at(&self.adds, 0);
        let reached = (at(&self.out, last) + at(&self.adds, last)) * at(&flare.rubs, last);
        self.out.copy_within(..last, 1);
        self.back.copy_within(1.., 0);
        let on = self.adds.iter().zip(&flare.rubs);
        for (out, (adds, rub)) in self.out.iter_mut().skip(1).zip(on) {
            *out = (*out + adds) * rub;
        }
        let home = self.adds.iter().skip(1).zip(&flare.rubs);
        for (back, (adds, rub)) in self.back.iter_mut().zip(home) {
            *back = (*back + adds) * rub;
        }
        self.end = kept(self.end + flare.end * (reached - self.end));
        if let Some(back) = self.back.last_mut() {
            *back = -self.end * at(&flare.rubs, last);
        }
        self.lets = flare.heard * (reached - self.end) + flare.walls.0 * (out - self.leak);
        self.stands += flare.short.1 * (arrived - self.stands);
        returned - flare.short.0 * self.stands
    }
}

/// A disc's area, and the radius of one.
pub(crate) fn disc(radius: f32) -> f32 {
    PI * radius * radius
}
pub(crate) fn radius(area: f32) -> f32 {
    (area / PI).sqrt()
}
