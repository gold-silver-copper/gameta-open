//! The nylon guitar as a node: a Spanish guitar's six strings on one body
//! ([`dsp::Plucked`] strung as [`Lute::CLASSICAL`]), played by a hand.
//!
//! **Hit:** a [`Fingered`]: a note (a pitch and its [`Pluck`]: a note, a
//! tremolo, a slide or a hammer-on, muted, over the fingerboard (tasto), by
//! the bridge (ponticello), a rest stroke, an upstroke, a rasgueado), or a
//! golpe: the hand struck flat on the top, no string plucked.
//!
//! **Ownership:** a note is a string (a course), and the courses are the one
//! table of who holds what: a note's `Off` and its own values reach the
//! course its occurrence holds, and nothing else. A note takes the highest
//! string it can be stopped on (a line goes along one string): where
//! another note still holds that string, that is a steal, and counted. The
//! hand holds as many notes as the song's pool, counted once a frame's
//! strings are known: notes past that let go the notes held longest (each a
//! steal, counted); a note of a frame left with no string is lost, and
//! counted; a hit with no force changes nothing. A slide or a hammer-on goes on from the nearest ringing
//! note within a hand's reach, with no new stroke: that course is the new
//! note's, and the old note's `Off` and values no longer reach it. Notes
//! struck on one frame are strummed from the lowest string up (an upstroke
//! among them: from the highest down). A note rings until its `Off`, then
//! the hand stops its string.
//!
//! **Ports:** per note `PITCH` (semitones: the finger slides), `GAIN` (dB; a golpe's level too)
//! and `TIMBRE` (where its strokes pluck: -1 over the fingerboard, 0 where
//! its stroke says, 1 by the bridge).
//!
//! **Outputs:** one stereo pair (the body, the same on both).

use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL};
use super::{Listed, Outs, gain};
use dsp::{Lute, Pluck, Restore};
use crate::song::{
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Semitones, Shape, What,
};

/// What a note held until its `Off` is played as: longer than any song.
const HELD: u64 = u64::MAX / 4;

/// A stroke of the hand on a nylon guitar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fingered {
    /// A note at `pitch` (MIDI), plucked as `pluck` says.
    Note { pitch: f32, pluck: Pluck },
    /// The hand struck flat on the top by the bridge: the body rings.
    Golpe,
}

impl Fingered {
    /// A note at `pitch`, plucked plainly.
    pub fn at(pitch: f32) -> Fingered {
        Fingered::Note {
            pitch,
            pluck: Pluck::Note,
        }
    }

    /// Whether it goes on from a ringing note (a slide, a hammer-on).
    fn legato(&self) -> bool {
        matches!(
            self,
            Fingered::Note {
                pluck: Pluck::Slide | Pluck::Hammer,
                ..
            }
        )
    }
}

/// A nylon guitar: its strings' noise and its hand's timing from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nylon {
    pub seed: u32,
}

impl Nylon {
    pub fn new() -> Nylon {
        Nylon { seed: 0x1_07E }
    }
}

impl Default for Nylon {
    fn default() -> Nylon {
        Nylon::new()
    }
}

crate::song::kind!(Nylon {
    hit: Fingered,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A string stopped, the body ringing down: the bass longest.)
        tail: 8 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |n, prep| Nylons::new(n, prep),
    playable: |f| match f {
        Fingered::Note { pitch, .. } => pitch.is_finite() && (0.0..=127.0).contains(pitch),
        Fingered::Golpe => true,
    },
    plays: |_, f| match f {
        Fingered::Note { pitch, .. } => {
            let (lo, hi) = Lute::CLASSICAL.range();
            (lo..=hi).contains(pitch)
        }
        Fingered::Golpe => true,
    },
});

impl Listed for Nylon {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Fingered)> {
        let at = |pluck| Fingered::Note { pitch, pluck };
        vec![
            ("note", at(Pluck::Note)),
            ("tremolo", at(Pluck::Tremolo)),
            ("slide", at(Pluck::Slide)),
            ("hammer", at(Pluck::Hammer)),
            ("muted", at(Pluck::Muted)),
            ("tasto", at(Pluck::Tasto)),
            ("ponticello", at(Pluck::Ponticello)),
            ("rest stroke", at(Pluck::Rest)),
            ("upstroke", at(Pluck::Up)),
            ("rasgueado", at(Pluck::Rasgueado)),
            ("golpe", Fingered::Golpe),
        ]
    }

    fn range(&self) -> (f32, f32) {
        Lute::CLASSICAL.range()
    }

    fn polyphony(&self) -> Option<usize> {
        Some(Lute::CLASSICAL.courses().len())
    }

    fn mono(&self) -> bool {
        false
    }

    fn legato(&self, hit: &Fingered) -> bool {
        hit.legato()
    }

    fn shape_name(&self) -> &'static str {
        "strings: six on one body, a string a note"
    }
}

/// The node of a nylon guitar.
#[derive(Debug)]
pub struct Nylons {
    guitar: dsp::Plucked,
    made: dsp::Plucked,
    /// Frames it has been silent with no note held, and whether it is put
    /// back as made.
    silent: u32,
    settled: bool,
    out: Outs<2>,
}

impl Nylons {
    fn new(n: &Nylon, prep: Prepare) -> Nylons {
        let mut guitar = dsp::Plucked::new(prep.rate as f32, Lute::CLASSICAL, n.seed);
        // (Its hand holds the song's pool of notes.)
        guitar.hand(prep.pool);
        Nylons {
            made: guitar.clone(),
            guitar,
            silent: 0,
            settled: true,
            out: Outs::new(),
        }
    }
}

/// A note's own bend, level (a factor) and timbre at frame `at`.
fn shade(cx: &Run<'_>, occ: Occurrence, at: usize) -> (f32, f32, f32) {
    let pitch = cx.note_value(occ, Nylon::PITCH).at(at);
    let level = gain(cx.note_value(occ, Nylon::GAIN).at(at));
    let timbre = cx.note_value(occ, Port::<Nylon, Ratio>::new(2)).at(at);
    (pitch, level, timbre)
}

/// Every course `owner` holds given its values at frame `at`.
fn express(guitar: &mut dsp::Plucked, cx: &Run<'_>, owner: Option<u64>, at: usize) {
    for k in 0..guitar.courses_total() {
        let Some(held) = guitar.held_by(k) else {
            continue;
        };
        if owner.is_none_or(|o| o == held) {
            let (pitch, level, timbre) = shade(cx, Occurrence(held), at);
            guitar.express_course(k, pitch, level, timbre);
        }
    }
}

impl Node for Nylons {
    fn held(&self) -> Option<&dyn std::fmt::Debug> {
        Some(self)
    }

    fn reset(&mut self) {
        self.guitar.restore(&self.made);
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        let mut steals = 0u32;
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                match e.what {
                    What::On { hit, velocity, .. } => {
                        let Some(f) = cx.hit::<Fingered>(hit) else {
                            continue;
                        };
                        self.settled = false;
                        let (bend, level, timbre) = shade(cx, e.occ, i);
                        let Fingered::Note { pitch, pluck } = *f else {
                            self.guitar.knock(velocity, level);
                            continue;
                        };
                        // (Its hand holds the pool's notes: the guitar lets
                        // the oldest go once the frame's strings are known.)
                        let hz = dsp::hz(pitch);
                        let owner = Some(e.occ.0);
                        let shade = (level, timbre, bend);
                        self.guitar.play_at(pluck, hz, velocity, HELD, owner, shade);
                    }
                    What::Off => {
                        // (Its values on its last frame are its release's.)
                        express(&mut self.guitar, cx, Some(e.occ.0), i);
                        self.guitar.release_note(e.occ.0);
                    }
                    What::Onset { .. } => {}
                }
            }
            express(&mut self.guitar, cx, None, i);
            let y = if self.settled { 0.0 } else { self.guitar.run() };
            if !self.settled {
                let quiet = y.abs() < SETTLE_LEVEL && self.guitar.quiet();
                self.silent = if quiet {
                    self.silent.saturating_add(1)
                } else {
                    0
                };
                if self.silent >= SETTLE_FRAMES {
                    self.guitar.restore(&self.made);
                    (self.silent, self.settled) = (0, true);
                }
            }
            self.out.put(0, i, y);
            self.out.put(1, i, y);
        }
        steals = steals.saturating_add(self.guitar.steals());
        for _ in 0..steals {
            cx.steal();
        }
        self.out.send(cx);
        if self.settled {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
