//! A stretch of tube whose width changes: a brass bell and what stands in it.
//!
//! It is cut into slices as long as a wave goes in a sample. At every joint of
//! two slices part of each wave goes on and part turns back, by the two widths;
//! at one of them a hollow body may open beside the way. The last slice is open
//! to the air: long waves turn back upside down, the rest is let out. The
//! widths may change while it sounds.

use crate::rest::kept;
use crate::ring::Ring;
use crate::tube::{C, over, pole, times};
use std::f32::consts::PI;

/// Under what (Hz) a pressure is as good as standing: under every note.
const STANDS: f32 = 20.0;
/// How many frequencies [`Flare::answers`] is asked at once.
pub(crate) const ASKED: usize = 8;

crate::restored! {
    /// A shape, as the waves in it find it.
    #[derive(Clone, Debug)]
    struct Shape {
        /// What each joint turns back, and what a slice after it leaves of a wave.
        joints: Vec<f32>,
        rubs: Vec<f32>,
        /// The shares of the areas that meet where the hollow body opens.
        meet: [f32; 3],
        /// The step from the last slice out to the rim, the open end's low-pass
        /// there, and how loud its pressure is heard.
        rim: f32,
        end: f32,
        heard: f32,
        /// What comes through the walls of what stands in it: how much of a wave,
        /// and the low-pass of what does not, twice over.
        walls: [f32; 2],
    }
}

impl Shape {
    /// `part` of the way on to `to`.
    fn goes(&mut self, to: &Shape, part: f32) {
        let on = |now: &mut f32, to: &f32| *now += (to - *now) * part;
        let whole =
            |now: &mut [f32], to: &[f32]| now.iter_mut().zip(to).for_each(|(n, t)| on(n, t));
        whole(&mut self.joints, &to.joints);
        whole(&mut self.rubs, &to.rubs);
        whole(&mut self.meet, &to.meet);
        whole(&mut self.walls, &to.walls);
        on(&mut self.rim, &to.rim);
        on(&mut self.end, &to.end);
        on(&mut self.heard, &to.heard);
    }
}

crate::restored! {
    /// A bell: whoever plays the instrument has the same.
    #[derive(Clone, Debug)]
    pub(crate) struct Flare {
        /// Its shape, the one it is on its way to, and the samples until then. (A
        /// shape that jumped would be a click in every wave there is in it.)
        now: Shape,
        to: Shape,
        left: u32,
        /// The hollow body: the joint it opens at, the samples down it and back.
        at: usize,
        long: usize,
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
        let even = Shape {
            joints: vec![0.0; slices],
            rubs: vec![1.0; slices],
            meet: [1.0, 1.0, 0.0],
            rim: 0.0,
            end: 1.0,
            heard: 1.0,
            walls: [0.0, 1.0],
        };
        Flare {
            now: even.clone(),
            to: even,
            left: 0,
            at: at.clamp(1, slices - 1),
            long: long.max(2),
            short: (0.0, 1.0),
        }
    }

    /// Given its shape: the area of each slice (from the one before it on) and
    /// what that leaves of a wave, the body's area, the radius of its mouth
    /// where `wide` is that of the open one, and what comes through the walls
    /// (how much of a wave, and over what in Hz). It is on its way there for `left`
    /// samples.
    pub fn shape(
        &mut self,
        rate: f32,
        left: u32,
        mut slices: impl Iterator<Item = (f32, f32)>,
        body: f32,
        (rim, wide): (f32, f32),
        (through, over): (f32, f32),
    ) {
        // (An open end turns back all of a long wave and less of a short one:
        // Levine and Schwinger's end, as one pole with nothing at the top.)
        let end = 1.0 / (1.0 + 2.0 * 1.2266 * rim * rate / C);
        // (What is heard far off goes as the air moved, not as the pressure at
        // the rim: a narrow way out gives less of the same pressure.)
        (self.to.end, self.to.heard) = (end, rim / wide);
        self.to.walls = [through, pole(rate, over)];
        let mut before = slices.next().map_or(1.0, |s| s.0);
        let joints = self.to.joints.iter_mut().zip(&mut self.to.rubs);
        for (k, ((joint, rub), (area, leaves))) in joints.zip(slices).enumerate() {
            (*joint, *rub) = ((before - area) / (before + area), leaves);
            if k == self.at {
                self.to.meet = [before, area, body].map(|a| 2.0 * a / (before + area + body));
            }
            before = area;
        }
        self.to.rim = (before - disc(rim)) / (before + disc(rim));
        self.left = left;
        if left == 0 {
            crate::Restore::restore(&mut self.now, &self.to);
        }
    }

    /// A sample on its way.
    #[inline]
    pub fn goes(&mut self) {
        if self.left > 0 {
            // (The last of it is all of what is left: it ends where it was to.)
            self.now.goes(&self.to, 1.0 / self.left as f32);
            self.left -= 1;
            if self.left == 0 {
                crate::Restore::restore(&mut self.now, &self.to);
            }
        }
    }

    /// Shaped as it is by itself: what its walls take of a wave they are not to
    /// take of a standing pressure.
    pub fn stands(&mut self, rate: f32) {
        let left: f32 = self.to.rubs.iter().product();
        self.short = (1.0 - left * left, pole(rate, STANDS));
    }

    /// What it makes of sines of `turns` radians a sample, there where it is going.
    pub fn answers(&self, turns: [f32; ASKED]) -> Answers {
        let shape = &self.to;
        let late = turns.map(|w| (w.cos(), -w.sin()));
        let last = shape.joints.len().saturating_sub(1);
        // What an open end of pole `a` sends back upside down.
        let low = |a: f32, z: (f32, f32)| over((a, 0.0), (1.0 - (1.0 - a) * z.0, (a - 1.0) * z.1));
        let turned = late.map(|z| {
            let all = (
                1.0 - 2.0 * shape.end,
                shape.end * (1.0 + z.0),
                shape.end * z.1,
            );
            over((all.1, all.2), (1.0 - all.0 * z.0, -all.0 * z.1))
        });
        let mut back = turned.map(|(re, im)| {
            let past = (1.0 - shape.rim * re, -shape.rim * im);
            over((shape.rim - re, -im), past)
        });
        // (What is let out is the pressure there is at the rim.)
        let mut out = back.map(|(re, im)| (1.0 + re, im));
        for (k, (joint, rub)) in shape.joints.iter().zip(&shape.rubs).enumerate().rev() {
            for ((back, out), (z, w)) in
                (back.iter_mut().zip(&mut out)).zip(late.iter().zip(&turns))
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
                    let [a, b, c] = shape.meet;
                    let both = (b * on.0 + c * aside.0, b * on.1 + c * aside.1);
                    over((a - both.0, -both.1), (a + both.0, both.1))
                } else {
                    let (re, im) = (joint * far.0, joint * far.1);
                    over((joint + far.0, far.1), (1.0 + re, im))
                };
                let goes = over((1.0 + here.0, here.1), (1.0 + far.0, far.1));
                *out = times(times(*out, to), goes);
                *back = here;
            }
        }
        let (short, stands) = self.short;
        for (back, z) in back.iter_mut().zip(late) {
            let (re, im) = low(stands, z);
            *back = (back.0 - short * re, back.1 - short * im);
        }
        let [through, wide] = shape.walls;
        for ((out, z), w) in out.iter_mut().zip(late).zip(turns) {
            let (re, im) = low(wide, z);
            let (sin, cos) = (w * last as f32).sin_cos();
            let leaks = times((1.0 - re, -im), (1.0 - re, -im));
            let leaks = times(leaks, (cos, -sin));
            *out = (
                shape.heard * out.0 + through * leaks.0,
                shape.heard * out.1 + through * leaks.1,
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
        was: f32,
        /// What leaks, on its way: as late at the rim as what goes through.
        passes: Ring<f32>,
        leaks: [f32; 2],
        stands: f32,
        /// What it lets out.
        pub lets: f32,
    }
}

impl Within {
    pub fn new(flare: &Flare) -> Within {
        let none = vec![0.0; flare.now.joints.len()];
        Within {
            out: none.clone(),
            back: none.clone(),
            adds: none,
            hollow: vec![0.0; flare.long],
            passes: Ring::new(flare.now.joints.len()),
            ..Within::default()
        }
    }

    /// Nothing moves in it.
    pub fn still(&mut self) {
        for x in [&mut self.out, &mut self.back, &mut self.hollow] {
            x.fill(0.0);
        }
        self.passes.clear();
        (self.end, self.was, self.leaks) = (0.0, 0.0, [0.0; 2]);
        (self.stands, self.lets) = (0.0, 0.0);
    }

    /// One sample: what comes back for the wave that `arrived` at it.
    pub fn run(&mut self, flare: &Flare, arrived: f32) -> f32 {
        let Some(last) = self.out.len().checked_sub(1) else {
            return 0.0;
        };
        let shape = &flare.now;
        let at = |x: &[f32], k: usize| x.get(k).copied().unwrap_or(0.0);
        if let Some(first) = self.out.first_mut() {
            *first = arrived;
        }
        let waves = self.out.iter().zip(&self.back).zip(&shape.joints);
        for (adds, ((out, back), joint)) in self.adds.iter_mut().zip(waves) {
            *adds = joint * (out - back);
        }
        // Where the body opens three tubes meet: the pressure they share.
        let (out, back) = (at(&self.out, flare.at), at(&self.back, flare.at));
        if let (Some(hollow), Some(adds)) =
            (self.hollow.get_mut(self.slot), self.adds.get_mut(flare.at))
        {
            let from = 0.6 * *hollow;
            let [a, b, c] = shape.meet;
            let shared = a * out + b * back + c * from;
            *adds = shared - out - back;
            *hollow = kept(shared - from);
        }
        self.slot = (self.slot + 1) % self.hollow.len().max(1);
        let [through, wide] = shape.walls;
        self.passes.push(arrived);
        let mut leaks = 0.0;
        if through > 0.0 {
            leaks = self.passes.back(last);
            for low in &mut self.leaks {
                *low += wide * (leaks - *low);
                leaks -= *low;
            }
        }
        let returned = at(&self.back, 0) + at(&self.adds, 0);
        let reached = (at(&self.out, last) + at(&self.adds, last)) * at(&shape.rubs, last);
        self.out.copy_within(..last, 1);
        self.back.copy_within(1.., 0);
        // (From one slice on, as slices: so a processor takes many at a time.)
        if let (Some(out), Some(adds)) = (self.out.get_mut(1..), self.adds.get(1..)) {
            for ((out, adds), rub) in out.iter_mut().zip(&self.adds).zip(&shape.rubs) {
                *out = (*out + adds) * rub;
            }
            for ((back, adds), rub) in self.back.iter_mut().zip(adds).zip(&shape.rubs) {
                *back = (*back + adds) * rub;
            }
        }
        // (The step to the rim and the open end just after it, solved together.)
        let (step, end) = (shape.rim, shape.end);
        let left = end * self.was + (1.0 - 2.0 * end) * self.end;
        let past = ((1.0 + step) * reached + step * left) / (1.0 - step * end);
        (self.was, self.end) = (past, kept(end * past + left));
        if let Some(back) = self.back.last_mut() {
            *back = (step * reached - (1.0 - step) * self.end) * at(&shape.rubs, last);
        }
        self.lets = shape.heard * (past - self.end) + through * leaks;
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
