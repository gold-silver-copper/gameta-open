//! The coupled bowed-string family as nodes: four physical strings over a
//! bridge on a ~320-mode wood body ([`dsp::cello::Cello`]), in all four
//! sizes — violin, viola, cello, and double bass ([`dsp::cello::Size`]).
//!
//! **[`CellistPart`]** is a player and the lines it is given
//! (`&[dsp::cello::Ask]`), planned whole by [`dsp::cello::Cellist`] before a
//! sound is made: fingering and position, how much bow a note has, when the
//! bow leans to the next string and the finger comes down on it. All of it
//! is off the audio thread; [`Node::run`] and [`Node::reset`] allocate
//! nothing. [`CelloPreset::plays`] writes loose notes for one.
//!
//! **Outputs:** one stereo pair (the body's two microphones).

use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL, Tilt};
use super::{Outs, gain};
use crate::instruments::{Family as Group, Kind as Role};
use crate::song::{
    Activity, Beat, Class, Db, Node, NodeRef, Note, Ratio, Run, Seconds, Shape, SongBuilder, What,
};
use dsp::cello::{Ask, Bowing, STRINGS, Section, Size, Turns};
use dsp::{Resampler, Restore};
use std::sync::Arc;

/// Internal oversampling factor for sharp Helmholtz string corners.
const OVER: usize = 2;

/// A coupled bowed-string row: name, role, description, and physical [`Size`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CelloPreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub size: &'static Size,
    /// Nominal microphone gain bringing physical body output to line level.
    pub gain: f32,
}

pub const VIOLIN: CelloPreset = CelloPreset {
    name: "violin",
    kind: Role::Lead,
    says: "the highest bowed string: it sings, vibrato on held notes",
    size: &Size::VIOLIN,
    gain: 85.0,
};
pub const VIOLA: CelloPreset = CelloPreset {
    name: "viola",
    kind: Role::Lead,
    says: "a bigger violin a fifth lower: warm, dark, a little nasal",
    size: &Size::VIOLA,
    gain: 37.0,
};
pub const CELLO: CelloPreset = CelloPreset {
    name: "cello",
    kind: Role::Lead,
    says: "a big bowed string held between the knees: warm and low",
    size: &Size::CELLO,
    gain: 23.8,
};
pub const BASS: CelloPreset = CelloPreset {
    name: "double bass",
    kind: Role::Bass,
    says: "the largest bowed string: deep, and slow to speak",
    size: &Size::BASS,
    gain: 24.0,
};

/// The violin as a fiddler plays it: the bow nearer the bridge and so
/// pressed harder, no vibrato, the finger sliding up into each note.
pub const FIDDLE: CelloPreset = CelloPreset {
    name: "fiddle",
    says: "a folk violin: bright, no vibrato, scooping up into notes",
    size: &Size::FIDDLE,
    ..VIOLIN
};
/// Low cellos and basses bowed together over the fingerboard, for chords: a
/// player a line ([`CellistPart`]).
pub const BOWED_LOW: CelloPreset = CelloPreset {
    name: "bowed low",
    kind: Role::Pad,
    says: "dark sul-tasto low cellos and basses: deep, warm, no rosin bite",
    size: &Size::LOW,
    gain: 73.0,
};

pub const PRESETS: &[CelloPreset] = &[VIOLIN, VIOLA, CELLO, BASS, FIDDLE];

/// Whose hands play where none are named: the body, and its player's unsteadiness.
pub const SEED: u32 = 0xCE11_0001;

/// Notes that begin this near each other are a chord (seconds).
const TOGETHER: f64 = 0.03;

impl CelloPreset {
    /// A note of `pitch`, `bowing` its way and as hard as `velocity` has it (0 to 1),
    /// the finger rocking it as this player's does.
    pub fn drawn(pitch: f32, bowing: Bowing, velocity: f32) -> Ask {
        Ask {
            loud: 20.0 * (0.28 + 0.72 * velocity.clamp(0.0, 1.2)).log10(),
            vibrato: 0.8,
            bowing,
            ..Ask::new(0.0, 0.0, pitch)
        }
    }

    /// The strokes there is a word for, each as it is asked for at `pitch`: the plain
    /// one first.
    pub fn strokes(pitch: f32, velocity: f32) -> [(&'static str, Ask); 11] {
        let drawn = |bowing| Self::drawn(pitch, bowing, velocity);
        let plain = drawn(Bowing::Long);
        [
            ("note", plain),
            (
                "accent",
                Ask {
                    accent: 1.0,
                    ..plain
                },
            ),
            ("airy", Ask { tone: 0.6, ..plain }),
            ("pressed", Ask { tone: 1.5, ..plain }),
            (
                "vibrato",
                Ask {
                    vibrato: 1.0,
                    ..plain
                },
            ),
            ("staccato", drawn(Bowing::Staccato)),
            ("tremolo", drawn(Bowing::Tremolo)),
            ("pizzicato", drawn(Bowing::Pizzicato)),
            ("ponticello", drawn(Bowing::Ponticello)),
            ("tasto", drawn(Bowing::Tasto)),
            ("slide up", drawn(Bowing::Slide(2))),
        ]
    }

    /// A player of it added, with `notes` to play (when each begins and how long it is
    /// written, and what is asked of it). It holds one line: a note ends where the next
    /// begins. Notes that begin together are a chord, a cello to each.
    pub fn plays(
        &self,
        s: &mut SongBuilder,
        seed: u32,
        mut notes: Vec<(Beat, Beat, Ask)>,
    ) -> Result<NodeRef<CellistPart>, String> {
        let rate = f64::from(s.map().rate());
        let when = |s: &SongBuilder, at: Beat| {
            let frame = s.map().frame(at).map_err(|e| format!("{at:?}: {e:?}"))?;
            Ok::<f64, String>(frame.0 as f64 / rate)
        };
        notes.sort_by_key(|n| n.0);
        let mut end = Beat::ZERO;
        let mut asks: Vec<Ask> = Vec::new();
        let (lo, hi) = self.range();
        for (at, len, ask) in notes {
            if !(lo..=hi).contains(&ask.pitch) {
                return Err(format!("\"{}\" does not reach {}", self.name, ask.pitch));
            }
            let until = at.checked_add(len).map_err(|e| format!("{at:?}: {e:?}"))?;
            end = end.max(until);
            let on = when(s, at)?;
            let len = (when(s, until)? - on).max(0.03);
            asks.push(Ask { at: on, len, ..ask });
        }
        let mut lines: Vec<Vec<Ask>> = vec![Vec::new()];
        let mut rest = asks.as_slice();
        while let Some(first) = rest.first() {
            let n = rest.partition_point(|a| a.at < first.at + TOGETHER);
            let (now, later) = rest.split_at(n);
            let next = later.first().map_or(f64::INFINITY, |a| a.at);
            let mut now = now.to_vec();
            now.sort_by(|a, b| a.pitch.total_cmp(&b.pitch));
            for (k, a) in now.into_iter().enumerate() {
                if k == lines.len() {
                    lines.push(Vec::new());
                }
                if let Some(line) = lines.get_mut(k) {
                    line.push(Ask {
                        len: a.len.min((next - a.at).max(0.03)),
                        ..a
                    });
                }
            }
            rest = later;
        }
        let node = s.add(CellistPart::of_lines(*self, lines).seed(seed));
        // (The one note over all of it that tells its player where the song is.)
        if end > Beat::ZERO {
            s.note(node, Note::new(Beat::ZERO, end, ()));
        }
        Ok(node)
    }

    pub fn named(name: &str) -> Option<&'static CelloPreset> {
        PRESETS.iter().find(|p| p.name == name)
    }

    pub fn family(&self) -> Group {
        Group::Bowed
    }

    /// Playable MIDI compass derived from the size's open strings and
    /// fingerboard reach.
    pub fn range(&self) -> (f32, f32) {
        let lo = self.size.midi(0);
        let hi = self.size.midi(STRINGS - 1) + f32::from(self.size.player.up);
        (lo, hi)
    }

    /// Where a song's part is put: its lowest and highest note (MIDI). It is
    /// played an octave lower rather than over it, though the instrument
    /// reaches further ([`CelloPreset::range`]).
    pub fn sings(&self) -> (f32, f32) {
        let lo = self.size.midi(0);
        (
            lo,
            self.size.midi(STRINGS - 1) + f32::from(self.size.player.sings),
        )
    }
}

/// A whole-part bowed string performance planned upfront by
/// [`dsp::cello::Cellist`].
///
/// Construct from any `&[Ask]` (planned for violin, viola, cello, or double
/// bass), add it to a `SongBuilder`, and route its stereo pair to a desk
/// strip. All DP fingering, bow budgeting, and optional [`dsp::cello::Ear`]
/// rehearsal happen once in `prepare`; audio-thread stepping and reset
/// allocate nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct CellistPart {
    pub preset: CelloPreset,
    /// What is played: a chord is several lines, and a cello to each. (Two bows on
    /// one cello were heard, blind, where a chord stands alone: notes went missing.)
    pub lines: Arc<[Vec<Ask>]>,
    pub seed: u32,
    /// What is turned while it is played, known before it is planned.
    pub turns: Turns,
}

impl CellistPart {
    pub fn new(preset: CelloPreset, asks: Vec<Ask>) -> CellistPart {
        CellistPart::of_lines(preset, vec![asks])
    }

    pub fn of_lines(preset: CelloPreset, lines: Vec<Vec<Ask>>) -> CellistPart {
        CellistPart {
            preset,
            lines: lines.into(),
            seed: SEED,
            turns: Turns::default(),
        }
    }

    pub fn violin(asks: Vec<Ask>) -> CellistPart {
        CellistPart::new(VIOLIN, asks)
    }

    pub fn viola(asks: Vec<Ask>) -> CellistPart {
        CellistPart::new(VIOLA, asks)
    }

    pub fn cello(asks: Vec<Ask>) -> CellistPart {
        CellistPart::new(CELLO, asks)
    }

    pub fn bass(asks: Vec<Ask>) -> CellistPart {
        CellistPart::new(BASS, asks)
    }

    pub fn seed(mut self, seed: u32) -> CellistPart {
        self.seed = seed;
        self
    }
}

crate::song::kind!(CellistPart {
    hit: (),
    ports: {
        GAIN: Db = Block(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bright",
    },
    planned: {
        "bow-force": Ratio = (0.4, 2.2, 1.0): "how hard the bow leans on the string once the stroke has begun, which is always firm: 1 is the player's own",
        "bow-place": Ratio = (-1.0, 1.0, 0.0): "where it is drawn: -1 over the fingerboard, 1 by the bridge",
        "vibrato": Ratio = (0.0, 4.0, 1.0),
        "mute": Ratio = (0.0, 1.0, 0.0),
        "vibrato-speed": Ratio = (0.5, 1.6, 1.0),
        "unsteady": Ratio = (0.0, 4.0, 1.0),
        "attack": Ratio = (-1.0, 1.0, 0.0),
        "age": Ratio = (-1.0, 1.0, 0.0),
        "box": Ratio = (-0.5, 0.5, 0.0): "the body: -0.5 half an octave smaller, 0.5 as much larger",
        "box-bright": Ratio = (-1.0, 1.0, 0.0): "how its body speaks: -1 veiled, 0 its own way, 1 hard and bright",
        "box-ring": Ratio = (-1.3, 1.3, 0.0): "how long its body rings: -1.3 dry, 0 its own way, 1.3 long",
        "slide": Seconds = (0.0, 2.0, 0.0),
        "string": Ratio = (-1.0, 3.0, -1.0) own 0.0 "the player chooses":
            "the string a note is fingered on, 0 the lowest",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: 8 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |p, prep| CellistNode::turned(p.preset, prep.rate as f32, p.seed, &p.lines, &p.turns),
    playable: |_| true,
});

/// Runtime audio node stepping a pre-planned [`dsp::cello::Cellist`] at its
/// size's oversampling ([`Size::over`]: 2× or none) with zero audio-thread
/// allocations.
pub struct CellistNode {
    preset_gain: f32,
    /// Whether it is run at twice the rate.
    over: bool,
    rate: f64,
    players: Section,
    made: Section,
    down: [Resampler<OVER>; 2],
    tilt: Tilt,
    tilt_made: Tilt,
    silent: u32,
    settled: bool,
    out: Outs<2>,
}

impl CellistNode {
    /// Plans `lines` upfront on `preset.size` at its own rate, with what is
    /// turned while they are played, and builds a zero-alloc [`Node`].
    pub fn turned(
        preset: CelloPreset,
        rate: f32,
        seed: u32,
        lines: &[Vec<Ask>],
        turns: &Turns,
    ) -> CellistNode {
        let over_rate = rate * if preset.size.over > 1 { OVER } else { 1 } as f32;
        let players = Section::planned(preset.size, over_rate, seed, lines, turns);
        let tilt = Tilt::new(rate, 1_500.0);
        CellistNode {
            preset_gain: preset.gain,
            over: preset.size.over > 1,
            rate: f64::from(rate),
            made: players.clone(),
            players,
            down: [Resampler::new(), Resampler::new()],
            tilt_made: tilt,
            tilt,
            silent: 0,
            settled: true,
            out: Outs::new(),
        }
    }

    /// Who plays it.
    pub fn players(&self) -> &Section {
        &self.players
    }
}

/// A part is one note over all of it: its `On` says how far into the piece
/// it is taken up (a song begun, a seek, a loop's turn).
impl Node for CellistNode {
    fn reset(&mut self) {
        self.players.restore(&self.made);
        for d in &mut self.down {
            d.clear();
        }
        self.tilt = self.tilt_made;
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let level = gain(cx.value(CellistPart::GAIN).at(0));
        let timbre = cx.value(CellistPart::TIMBRE).at(0);
        self.tilt.set(timbre);

        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                if let What::On { elapsed, .. } = e.what {
                    self.reset();
                    self.players.take_up(elapsed as f64 / self.rate);
                    self.settled = (self.players.players().iter()).all(|p| p.lies().is_empty());
                }
            }
            let [l, r] = if self.settled {
                [0.0, 0.0]
            } else {
                let heard = if self.over {
                    for heard in self.players.run_pair() {
                        self.down[0].push(heard[0]);
                        self.down[1].push(heard[1]);
                    }
                    [self.down[0].down(), self.down[1].down()]
                } else {
                    self.players.run()
                };
                let g = self.preset_gain * level;
                self.tilt.run(heard.map(|x| x * g))
            };
            if !self.settled {
                let quiet =
                    l.abs() < SETTLE_LEVEL && r.abs() < SETTLE_LEVEL && self.players.quiet();
                self.silent = if quiet {
                    self.silent.saturating_add(1)
                } else {
                    0
                };
                if self.silent >= SETTLE_FRAMES {
                    self.settled = true;
                }
            }
            self.out.put(0, i, l);
            self.out.put(1, i, r);
        }
        self.out.send(cx);
        if self.settled {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
