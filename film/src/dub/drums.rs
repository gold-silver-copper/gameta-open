//! A song's drums: its groove (where the extra kicks fall, the hats, the
//! ghost snares, the shuffle, which fills it plays) from the drums' own
//! seed and its style, and the bar each section asks for. Half time (the
//! kick on one, the snare on three) is the floor of every drop; the
//! second half of a brostep or melodic drop goes double time (the snare on
//! two and four).

use super::bass::Ending;
use super::compose::Kind;
use super::styles::{Dice, Style};
use synth::score::TICKS;

const S: u32 = TICKS / 4;

/// Which track a hit goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Kick,
    /// The snare: the big one and the kit's together.
    Snare,
    /// A ghost or roll snare: the kit's alone.
    Ghost,
    Hats,
    /// Crashes, toms and fills.
    Fx,
}

/// A drum hit: its lane, the kit's word, ticks from the bar's start, how loud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drum {
    pub lane: Lane,
    pub word: &'static str,
    pub at: u32,
    pub loud: f32,
}

/// The song's groove.
#[derive(Clone, Debug, PartialEq)]
pub struct Groove {
    style: Style,
    /// The drop's extra kicks (sixteenths), bar A and bar B, each half.
    kicks: [[u32; 2]; 2],
    /// Hats every this many sixteenths (3 is triplet eighths).
    hats: u32,
    swing: f32,
    ghosts: bool,
    toms: bool,
    shaker: bool,
    /// The big snare's tuning, from the same dice.
    pub snare: crate::voices::SnareTone,
}

impl Groove {
    pub fn new(style: Style, seed: u64) -> Groove {
        let mut d = Dice(seed ^ 0xd2_0035);
        let extras: &[u32] = match style {
            Style::Riddim => &[3, 10, 11, 14],
            Style::Brostep => &[3, 6, 7, 10, 11, 14],
            Style::Melodic => &[10, 11, 14, 6],
            Style::Deep => &[7, 10, 14, 11],
        };
        let mut k = || [d.pick(extras, 10), d.pick(extras, 14)];
        let kicks = [k(), k()];
        let hats = match style {
            Style::Riddim => d.pick(&[2, 4, 3], 2),
            Style::Brostep => d.pick(&[1, 2], 1),
            Style::Melodic => 2,
            Style::Deep => d.pick(&[1, 2], 1),
        };
        let swing = if style == Style::Deep { d.range(0.12, 0.3) } else { d.range(0.0, 0.08) };
        let snare = crate::voices::SnareTone {
            body: d.range(165.0, 230.0),
            ring: d.range(0.12, 0.26),
            clap: d.range(0.4, 1.0),
            plate: match style {
                Style::Deep => d.range(0.8, 0.9),
                _ => d.range(0.68, 0.84),
            },
        };
        Groove {
            style,
            kicks,
            hats,
            swing,
            ghosts: style == Style::Brostep || d.chance(0.3),
            toms: d.chance(0.5),
            shaker: style == Style::Deep || d.chance(0.25),
            snare,
        }
    }

    /// Bar `k` of `bars` of a `kind` section; `half` the drop's half (1:
    /// after the switch-up), `ending` how a drop's bar ends.
    pub fn bar(&self, kind: Kind, k: u32, bars: u32, half: u32, ending: Ending) -> Vec<Drum> {
        let mut out = Vec::new();
        let mut hit = |lane: Lane, word: &'static str, at: u32, loud: f32| out.push(Drum { lane, word, at, loud });
        let last = k + 1 == bars;
        match kind {
            Kind::Intro => {
                // the beat comes in for the second half
                if k * 2 >= bars {
                    self.groove(&mut hit, k, 0, 0.8, if last { Ending::Fill } else { Ending::Full }, false);
                } else if k * 4 >= bars && self.shaker {
                    self.hats(&mut hit, 0, 16, 0.5, true);
                }
            }
            Kind::Outro => {
                // the beat, thinning in its last quarter: a DJ mixes out over it
                if k * 4 < bars * 3 {
                    self.groove(&mut hit, k, 0, 0.85, if k % 4 == 3 { Ending::Fill } else { Ending::Full }, false);
                } else {
                    hit(Lane::Kick, "k", 0, 0.75);
                    self.hats(&mut hit, 0, 16, 0.6, false);
                }
            }
            Kind::Break => {
                if k.is_multiple_of(4) {
                    hit(Lane::Kick, "k", 0, 0.65);
                }
                if k % 2 == 1 {
                    hit(Lane::Snare, "s", 8 * S, 0.55);
                }
                if self.shaker && k * 2 >= bars {
                    self.hats(&mut hit, 0, 16, 0.4, true);
                }
            }
            Kind::Build => {
                // a snare roll thickening to the drop, the kick under it,
                // the last beat left silent
                let step = match bars - k {
                    1 => 1,
                    2 => 2,
                    3 | 4 => 4,
                    _ => 8,
                };
                let mut s = 0;
                while s < 16 {
                    if !(last && s >= 12) {
                        let v = 0.35 + 0.5 * (k as f32 + s as f32 / 16.0) / bars as f32;
                        hit(Lane::Ghost, "s", s * S, v);
                        if step >= 4 {
                            hit(Lane::Snare, "s", s * S, v * 0.8);
                        }
                    }
                    s += step;
                }
                if k * 2 >= bars {
                    for s in [0, 4, 8, 12] {
                        if !(last && s >= 12) {
                            hit(Lane::Kick, "k", s * S, 0.8);
                        }
                    }
                }
            }
            Kind::Drop => {
                if k == 0 || (half == 1 && ending != Ending::Stop && k == bars / 2) {
                    hit(Lane::Fx, "cr", 0, 0.9);
                    hit(Lane::Kick, "boom", 0, 0.8);
                } else if k.is_multiple_of(8) && self.style == Style::Melodic {
                    hit(Lane::Fx, "cr", 0, 0.6);
                }
                let double = half == 1 && self.style.doubles();
                self.groove(&mut hit, k, half, 1.0, ending, double);
            }
        }
        out
    }

    /// The hats from sixteenth `from` to `to`, shuffled; a shaker instead
    /// of a hat if `shaker`.
    fn hats(&self, hit: &mut impl FnMut(Lane, &'static str, u32, f32), from: u32, to: u32, loud: f32, shaker: bool) {
        let word = if shaker { "sh" } else { "h" };
        if self.hats == 3 {
            // triplet eighths
            let mut t = from * S;
            let mut i = 0;
            while t < to * S {
                hit(Lane::Hats, word, t, loud * if i % 3 == 0 { 0.3 } else { 0.18 });
                t += TICKS / 3;
                i += 1;
            }
            return;
        }
        let mut s = from;
        while s < to {
            let shuffle = if s % 2 == 1 { (self.swing * S as f32) as u32 } else { 0 };
            hit(Lane::Hats, word, s * S + shuffle, loud * if s.is_multiple_of(4) { 0.3 } else { 0.17 });
            s += self.hats;
        }
        if self.style == Style::Deep && !shaker {
            for s in [6, 14] {
                if (from..to).contains(&s) {
                    hit(Lane::Hats, "sh", s * S, loud * 0.25);
                }
            }
        }
    }

    /// A bar of the groove: half time (or double), its extras, its hats,
    /// ending in a fill, a big fill or a stop.
    fn groove(&self, hit: &mut impl FnMut(Lane, &'static str, u32, f32), k: u32, half: u32, loud: f32, ending: Ending, double: bool) {
        let cut = match ending {
            Ending::Full => 16,
            Ending::Fill => 12,
            Ending::Big | Ending::Stop => 8,
        };
        let pattern = self.kicks.get(half.min(1) as usize).copied().unwrap_or([10, 14]);
        let extra = if k.is_multiple_of(2) { pattern[0] } else { pattern[1] };
        let mut kicks = vec![0];
        let mut snares = vec![8];
        if double {
            kicks = vec![0, 8, extra.clamp(9, 15) - 4];
            snares = vec![4, 12];
        } else {
            kicks.push(extra);
        }
        for s in kicks {
            if s < cut {
                hit(Lane::Kick, "k", s * S, loud * if s == 0 { 1.0 } else { 0.85 });
            }
        }
        for s in snares {
            if s < cut || (ending == Ending::Stop && s == 8) {
                hit(Lane::Snare, "s", s * S, loud);
            }
        }
        if self.ghosts && !double {
            for s in [6, 14] {
                if s < cut {
                    hit(Lane::Ghost, "as", s * S, loud * 0.3);
                }
            }
        }
        if ending != Ending::Stop {
            self.hats(hit, 0, cut, loud, false);
        }
        match ending {
            Ending::Full => {}
            Ending::Fill => {
                if self.toms {
                    for (i, w) in ["t1", "t1", "t2", "t3"].into_iter().enumerate() {
                        hit(Lane::Fx, w, (12 + i as u32) * S, loud * (0.55 + 0.1 * i as f32));
                    }
                } else {
                    for i in 0..4 {
                        hit(Lane::Ghost, "as", (12 + i) * S, loud * (0.4 + 0.12 * i as f32));
                    }
                }
            }
            Ending::Big => {
                // two beats: snare sixteenths into thirty-seconds, rising
                for i in 0..12u32 {
                    let at = if i < 4 { (8 + i) * S } else { 12 * S + (i - 4) * S / 2 };
                    hit(Lane::Ghost, "s", at, loud * (0.4 + 0.05 * i as f32));
                }
                if self.toms {
                    hit(Lane::Fx, "t3", 14 * S, loud * 0.8);
                }
            }
            Ending::Stop => {
                // the snare on three rings alone into its room, then a roll
                for i in 0..8u32 {
                    hit(Lane::Ghost, "as", 12 * S + i * S / 2, loud * (0.35 + 0.08 * i as f32));
                }
            }
        }
    }
}
