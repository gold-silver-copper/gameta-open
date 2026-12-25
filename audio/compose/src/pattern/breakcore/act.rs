//! An act: one operation on a thing with a span, at any scale (a bar's
//! sixteenths, a song's bars), done once or each time a lap of it comes
//! round with what it changes moving one way. (The owner's map of the old
//! engine, notes/gameta/breakcore-a-ontology-2026-12-11.md: a span, a
//! handful of operations that mean the same at every scale, and how they
//! combine. The loop, the threes and the staircase are one act each time;
//! a whole section crushed is a degrade on a span of bars.)

use super::Bar;
use crate::pattern::score::{Edit, Play};
use crate::pattern::time::{Q, Refused, Span};

/// What is done to a span.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Op {
    /// Its first step again, a lap long, lap after lap.
    Repeat,
    /// Its first step struck `n` times, each stroke `ratio` as long as
    /// the one before (none: evenly, a stutter; under 1, a roll), falling
    /// `fall` semitones a stroke.
    Strike {
        n: u16,
        ratio: Option<f32>,
        fall: f32,
    },
    /// Degraded: crushed to `bits`, each sample held `hold` times (by the
    /// strip: the tape plays on as it was).
    Crush { bits: f32, hold: f32 },
    /// Read backwards.
    Reverse,
    /// Shifted `by` semitones.
    Pitch(f32),
    /// Stretched in grains.
    Smear,
    /// Squeezed to a stop, braked by `power`.
    Stop { power: f32 },
    /// Masked by `cells` cells, open where `mask` has a bit.
    Gate { cells: u8, mask: u32 },
    /// Masked whole: the span silent on this tape (a cut; or what another
    /// source plays there, the other deck's swap or the kick's barrage).
    Rest,
}

/// What moves one way each time a lap comes round: the material read
/// `shift` steps further on, the pitch `pitch` semitones further, the crush
/// `deeper` bits deeper, the strokes `slower` times fewer, and how much of
/// the lap is kept and played round (`keep` of the lap before: the falling
/// fragments).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Each {
    pub lap: u32,
    pub shift: usize,
    pub pitch: f32,
    pub deeper: f32,
    pub slower: f32,
    pub keep: f32,
}

impl Each {
    /// Laps of `lap` steps, the material read `shift` on and the pitch
    /// `pitch` further each lap; nothing else moving.
    pub(super) fn laps(lap: u32, shift: usize, pitch: f32) -> Each {
        Each {
            lap,
            shift,
            pitch,
            deeper: 0.0,
            slower: 1.0,
            keep: 1.0,
        }
    }
}

/// An operation on the steps `from..from + len` of a span, once (`each`
/// none) or each time a lap of it comes round, and (`inside`) again within
/// each of those laps: the nest, an act inside each lap of another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Act {
    pub from: u32,
    pub len: u32,
    pub op: Op,
    pub each: Option<Each>,
    pub inside: Option<Each>,
}

/// What moves one way each time the act comes round again (a section's
/// return): its laps so many steps shorter, its pitch so many semitones
/// further its own way, its crush so many bits deeper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Again {
    pub shorter: u32,
    pub further: f32,
    pub deeper: f32,
}

/// The ear's bounds at a tempo, which an act come round again keeps: no
/// lap under 100 ms (under it a repeat is flutter, not rhythm), no ladder
/// past 12 semitones, no crush under 3 bits, and no strike sitting between
/// 40 and 100 ms (flutter: neither rhythm nor pitch) for more than a beat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bounds {
    pub least_lap: u32,
    pub ladder: f32,
    pub bits: f32,
    /// A sixteenth (ms).
    pub sixteenth: f64,
}

impl Bounds {
    /// At `bpm`, its steps sixteenths.
    pub(super) fn at(bpm: f64) -> Bounds {
        let sixteenth = 15_000.0 / bpm.max(1.0);
        Bounds {
            least_lap: (100.0 / sixteenth).ceil() as u32,
            ladder: 12.0,
            bits: 3.0,
            sixteenth,
        }
    }

    /// How long (ms) a strike of `n` strokes over `steps` sixteenths, each
    /// stroke `ratio` as long as the one before, sits between 40 and 100
    /// ms a stroke: flutter.
    pub(super) fn flutter(&self, n: u16, ratio: Option<f32>, steps: u32) -> f64 {
        let span = f64::from(steps) * self.sixteenth;
        let n = i32::from(n.max(1));
        let r = f64::from(ratio.unwrap_or(1.0));
        (0..n)
            .map(|k| match r < 1.0 {
                true => span * r.powi(k) * (1.0 - r) / (1.0 - r.powi(n)),
                false => span / f64::from(n),
            })
            .filter(|g| *g > 40.0 && *g < 100.0)
            .sum()
    }

    /// Whether a strike's flutter is a beat at most.
    pub(super) fn strikes(&self, n: u16, ratio: Option<f32>, steps: u32) -> bool {
        self.flutter(n, ratio, steps) <= 4.0 * self.sixteenth + 1e-9
    }

    /// Whether a gate of `cells` over `steps` sixteenths keeps out of
    /// flutter: its cells 100 ms or longer, or a beat of them at most (a
    /// gate of 32nd cells over two beats chopped the break every 42 ms, the
    /// standing check's figure a seventh time).
    pub(super) fn gates(&self, cells: u8, steps: u32) -> bool {
        let span = f64::from(steps) * self.sixteenth;
        span / f64::from(cells.max(1)) >= 100.0 || span <= 4.0 * self.sixteenth + 1e-9
    }
}

impl Act {
    /// Whether the ear's bounds hold the act: a strike its flutter a beat
    /// at most (a roll held in its 32nd stage for a beat and a half was the
    /// standing check's recurring figure).
    pub(super) fn fits(&self, b: Bounds) -> bool {
        match (self.op, self.each) {
            (Op::Strike { n, ratio, .. }, None) => b.strikes(n, ratio, self.len),
            (Op::Gate { cells, .. }, None) => b.gates(cells, self.len),
            _ => true,
        }
    }

    /// The act its `r`th time round again: each of what `a` moves moved
    /// `r` times, inside the bounds (never past where it started: a lap
    /// already under the bound stays as it was).
    pub(super) fn again(self, r: u32, a: Again, b: Bounds) -> Act {
        let rf = r as f32;
        let op = match self.op {
            Op::Crush { bits, hold } => Op::Crush {
                bits: (bits - a.deeper * rf).max(b.bits.min(bits)),
                hold,
            },
            op => op,
        };
        // (One thing moves: a ladder climbs on its laps as they were, a
        // plain repeat's laps shorten. Shortened, a ladder's laps grew in
        // number and the octave it may climb held each step back.)
        let each = self.each.map(|e| {
            let lap = match e.pitch == 0.0 {
                true => (e.lap)
                    .saturating_sub(a.shorter * r)
                    .max(b.least_lap.min(e.lap)),
                false => e.lap,
            };
            let laps = (self.len / lap.max(1)).max(2) - 1;
            let most = (b.ladder / laps as f32).max(e.pitch.abs());
            let pitch = match e.pitch == 0.0 {
                true => 0.0,
                false => e.pitch.signum() * (e.pitch.abs() + a.further * rf).min(most),
            };
            Each { lap, pitch, ..e }
        });
        Act { op, each, ..self }
    }

    /// What step `i` of the span plays where each lap keeps only its first
    /// part, so much less each lap: the step it reads, and into how many
    /// parts that step is cut and played round (1: whole). Outside the act,
    /// itself.
    pub(super) fn reads(&self, i: u32) -> (u32, u32) {
        let (Some(e), true) = (self.each, (self.from..self.from + self.len).contains(&i)) else {
            return (i, 1);
        };
        let j = (i - self.from) / e.lap.max(1);
        let start = self.from + j * e.lap;
        let keep = e.lap as f32 * e.keep.powi(j as i32);
        match keep >= 1.0 {
            true => (start + (i - start) % (keep as u32).max(1), 1),
            false => (start, (1.0 / keep.max(0.125)).round() as u32),
        }
    }

    /// The act on a bar of tape, its steps sixteenths: the slices it puts
    /// on the bar's ground (each lap reads the act's first, so many steps
    /// on) and its plays (each lap pitched so far). A take of `slices`.
    pub(super) fn on_bar(&self, ground: &mut Bar, slices: usize) -> Vec<Play> {
        let (from, to) = (self.from, self.from + self.len);
        let first = ground.get(from as usize).copied().unwrap_or(0);
        let read = |n: usize| n % slices.max(1);
        let pitched = |pitch: f32| match pitch == 0.0 {
            true => Vec::new(),
            false => vec![Edit::Pitch(pitch)],
        };
        let laps = |e: Each| (0u32..).zip((from..to).step_by(e.lap.max(1) as usize));
        match (self.op, self.each, self.inside) {
            // (Inside each lap, laps of its own: the outer lap's step moved
            // so far, the inner's so far again within it.)
            (Op::Repeat, Some(e), Some(inner)) => {
                let mut plays = Vec::new();
                for (j, k) in laps(e) {
                    let end = (k + e.lap).min(to);
                    for (i, ki) in (0u32..).zip((k..end).step_by(inner.lap.max(1) as usize)) {
                        let slice = read(first + e.shift * j as usize + inner.shift * i as usize);
                        if let Some(g) = ground.get_mut(ki as usize) {
                            *g = slice;
                        }
                        plays.push(Play {
                            reads: None,
                            step: ki,
                            steps: inner.lap.min(end - ki),
                            edits: pitched(e.pitch * j as f32 + inner.pitch * i as f32),
                        });
                    }
                }
                plays
            }
            // (Each lap struck so many times, fewer each lap where it
            // slows.)
            (Op::Strike { n, ratio, fall }, Some(e), _) => laps(e)
                .map(|(j, k)| {
                    if let Some(g) = ground.get_mut(k as usize) {
                        *g = first;
                    }
                    let strokes = (f32::from(n) / e.slower.powi(j as i32)).round().max(1.0) as u16;
                    let edits = match strokes > 1 {
                        true => vec![Edit::Strike {
                            n: strokes,
                            ratio,
                            fall,
                        }],
                        false => Vec::new(),
                    };
                    Play {
                        reads: None,
                        step: k,
                        steps: e.lap.min(to - k),
                        edits,
                    }
                })
                .collect(),
            // (A crush of crushes: the span's first lap again each lap,
            // the strip crushing it deeper each time.)
            (Op::Crush { .. }, Some(e), _) => laps(e)
                .map(|(_, k)| {
                    if let Some(g) = ground.get_mut(k as usize) {
                        *g = first;
                    }
                    Play {
                        reads: None,
                        step: k,
                        steps: e.lap.min(to - k),
                        edits: Vec::new(),
                    }
                })
                .collect(),
            (Op::Repeat, Some(e), None) => (0u32..)
                .zip((from..to).step_by(e.lap.max(1) as usize))
                .map(|(r, k)| {
                    let slice = match e.shift {
                        0 => first,
                        n => (first + n * r as usize) % slices.max(1),
                    };
                    if let Some(g) = ground.get_mut(k as usize) {
                        *g = slice;
                    }
                    let pitch = e.pitch * r as f32;
                    let edits = match pitch == 0.0 {
                        true => Vec::new(),
                        false => vec![Edit::Pitch(pitch)],
                    };
                    Play {
                        reads: None,
                        step: k,
                        steps: e.lap.min(to - k),
                        edits,
                    }
                })
                .collect(),
            // (Struck once over the span: a stutter or a roll.)
            (Op::Strike { n, ratio, fall }, None, _) => vec![Play {
                reads: None,
                step: from,
                steps: self.len,
                edits: vec![Edit::Strike { n, ratio, fall }],
            }],
            // (One edit over the span.)
            (Op::Reverse, None, _) => self.one(Edit::Reverse),
            (Op::Pitch(by), None, _) => self.one(Edit::Pitch(by)),
            (Op::Smear, None, _) => self.one(Edit::Smear(synth::tape::Cloud::SMEAR)),
            (Op::Stop { power }, None, _) => self.one(Edit::Brake(power)),
            (Op::Gate { cells, mask }, None, _) => self.one(Edit::Gate { cells, mask }),
            (Op::Rest, None, _) => self.one(Edit::Rest),
            // (A crush is the strip's: the tape plays on as it was; so a
            // lap of nothing.)
            (Op::Repeat | Op::Crush { .. }, None, _) => Vec::new(),
            (
                Op::Reverse
                | Op::Pitch(_)
                | Op::Smear
                | Op::Stop { .. }
                | Op::Gate { .. }
                | Op::Rest,
                Some(_),
                _,
            ) => Vec::new(),
        }
    }

    /// One play of the span with `edit`.
    fn one(&self, edit: Edit) -> Vec<Play> {
        vec![Play {
            reads: None,
            step: self.from,
            steps: self.len,
            edits: vec![edit],
        }]
    }

    /// Where the act degrades the sound, its steps `unit` long from `at`:
    /// each span, its bits and its hold (each lap its own, deeper by so
    /// much, where it comes round in laps).
    pub(super) fn degrades(&self, at: Q, unit: Q) -> Result<Vec<(Span, f32, f32)>, Refused> {
        let Op::Crush { bits, hold } = self.op else {
            return Ok(Vec::new());
        };
        let to = self.from + self.len;
        let span = |a: u32, b: u32| -> Result<Span, Refused> {
            Span::new(
                at.plus(unit.times(i64::from(a))?)?,
                at.plus(unit.times(i64::from(b))?)?,
            )
        };
        match self.each {
            None => Ok(vec![(span(self.from, to)?, bits, hold)]),
            Some(e) => (0u32..)
                .zip((self.from..to).step_by(e.lap.max(1) as usize))
                .map(|(j, k)| {
                    Ok((
                        span(k, (k + e.lap).min(to))?,
                        bits - e.deeper * j as f32,
                        hold,
                    ))
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each time: an act come round again moves one way only, return by
    /// return (its laps never longer, its pitch never nearer nothing, its
    /// crush never shallower), and never past the ear's bounds at the
    /// tempo where it did not start past them.
    #[test]
    fn an_act_come_round_again_moves_one_way_inside_the_bounds() {
        let move_ = Again {
            shorter: 1,
            further: 1.0,
            deeper: 1.0,
        };
        for bpm in (70..=260).step_by(10) {
            let b = Bounds::at(f64::from(bpm));
            let sixteenth = 15_000.0 / f64::from(bpm);
            for (lap, shift, pitch) in [
                (2, 0, 0.0),
                (3, 0, 1.0),
                (5, 0, -1.0),
                (2, 1, 3.0),
                (2, 1, -2.0),
            ] {
                for len in [4, 6, 8, 12, 16] {
                    let act = Act {
                        from: 0,
                        len,
                        op: Op::Crush {
                            bits: 5.0,
                            hold: 6.0,
                        },
                        each: Some(Each::laps(lap, shift, pitch)),
                        inside: None,
                    };
                    let mut was = act;
                    for r in 1..=5 {
                        let now = act.again(r, move_, b);
                        let (Some(e0), Some(e1)) = (was.each, now.each) else {
                            panic!("an act lost its laps");
                        };
                        assert!(e1.lap <= e0.lap, "{bpm} bpm: a lap grew on return {r}");
                        assert!(
                            e1.pitch.abs() >= e0.pitch.abs(),
                            "{bpm} bpm: a ladder fell back"
                        );
                        assert!(e1.pitch * pitch >= 0.0, "{bpm} bpm: a ladder turned round");
                        let ms = f64::from(e1.lap) * sixteenth;
                        assert!(
                            ms >= 100.0 || e1.lap == lap,
                            "{bpm} bpm: a lap of {ms:.0} ms"
                        );
                        let laps = (len / e1.lap.max(1)).max(2) - 1;
                        assert!(
                            e1.pitch.abs() * laps as f32 <= 12.0 || e1.pitch == pitch,
                            "{bpm} bpm: a ladder past an octave"
                        );
                        let (Op::Crush { bits: b0, .. }, Op::Crush { bits: b1, .. }) =
                            (was.op, now.op)
                        else {
                            panic!("a crush became something else");
                        };
                        assert!(b1 <= b0 && b1 >= 3.0, "{bpm} bpm: a crush to {b1} bits");
                        was = now;
                    }
                }
            }
        }
    }
}
