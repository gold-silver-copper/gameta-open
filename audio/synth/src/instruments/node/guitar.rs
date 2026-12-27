//! The guitar family as a node: the electric and acoustic guitars and the
//! bass guitar, each a preset of dsp's modelled guitar ([`dsp::Guitar`]).
//!
//! **Hit:** a [`Pick`]: a pitch, the hands' [`Touch`] (picked, dead,
//! harmonic, bent, slid, up, tremolo, fingered, muted) and whether it is
//! played legato.
//!
//! **Ownership:** a note is a string (a string a take), and the strings are
//! the one table of who owns what: a note's `Off` and its own values reach
//! the strings its occurrence owns, and nothing else. Pitch decides which
//! string a note takes, never which note a command reaches. On a tuned
//! instrument the hand chooses among the courses that reach the note,
//! re-picking a repeated pitch and otherwise preferring a free course.
//! Taking a held string at a different pitch counts a steal. An unstrung
//! keyboard part has the polyphony of the song. A bend or a
//! slide struck as a note is a pick of a string of its own (by the same
//! rule), then that string moved. A preset that chokes ([`dsp::GuitarPatch`]
//! `choke`) stops every string held when a new note is struck, as one
//! fretting hand on a riff. A legato note on a preset that glides slides the
//! latest held string to its pitch and takes it: the string is the new
//! note's, and the old note's `Off` and values no longer reach it. Without
//! glide a pickup guitar hammers on or pulls off instead. Notes
//! struck on one frame strum: a downstroke from the lowest to the highest
//! string, an upstroke the other way, `strum` seconds apart, whatever order
//! they were written in (every note of the frame, however many). A string is
//! held until its note's `Off`; a note
//! written shorter than the preset's `palm` is palm-muted (the span is the
//! hint).
//!
//! **Ports:** per note `PITCH` (semitones, a bend of its own beside any
//! touch) and `GAIN` (dB); for the node `BRIGHT` (added to the preset's
//! brightness), `RING` and `MUTE` (times the preset's ring and palm
//! pressure) and `DRIVE` (dB into what follows). What the hands do, per
//! note: `PALM`, `VIBRATO`, `FEEDBACK` while it is held, `PICK_PLACE` and
//! `PICK_HARDNESS` as it is struck, and `SLIDE`, the seconds a legato note
//! takes to its pitch (0 hammered, under 0 as the preset has it).
//!
//! **Outputs:** two, each take dry (a preset of one take gives it on both).
//! The amp and cab are not in the node: [`rigged`] wires a rig after it (an
//! amp a take) set to the preset's voicing, so a song can share one amp across
//! guitars, run a clean and a dirty path in parallel, or replace the amp.

use crate::instruments::{Family, Kind};
use dsp::{GuitarPatch, Touch, Voicing};
use crate::fx::{Rig, StereoRig};
use crate::song::{
    Activity, Class, Curve, Db, Node, NodeRef, Occurrence, Pair, Plain, Prepare, Ratio, Run, Seconds,
    Semitones, Shape, SongBuilder, Value, What,
};

use super::{Outs, Step, gain, steps};

/// A guitar's preset: its name, family, band role and description, and the
/// guitar it is ([`GuitarPatch`]; its voicing is the rig [`rigged`] wires
/// after it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuitarPreset {
    pub name: &'static str,
    pub family: Family,
    pub kind: Kind,
    pub says: &'static str,
    pub patch: GuitarPatch,
}

/// A single-take string patch through `voicing` (none: clean); each note
/// rings its own length, as its note is held.
const fn strung(voicing: Option<Voicing>, gain: f32) -> GuitarPatch {
    GuitarPatch {
        voicing,
        palm: 0.0,
        double: 0.0,
        strum: 0.003,
        choke: false,
        gain,
        ..GuitarPatch::RHYTHM
    }
}

/// What a guitar's strings wear off their top, in dB a second at 1 kHz: one
/// real guitar's low strings lose some 20 to 40 a second at 1.5 kHz and at
/// 2.5 (EG-IPT, zenodo 15205644), these lost 8 to 20.
const WEAR: f32 = 3.5;

/// Rhythm guitars: tight and bright.
pub const GUITAR: GuitarPreset = GuitarPreset {
    name: "guitar",
    family: Family::Guitar,
    kind: Kind::Chords,
    says: "distorted strings, tight and bright: the plain riff sound",
    patch: GuitarPatch {
        touch: 46.0,
        bright: 0.55,
        wear: WEAR,
        ring: 8.0,
        palm: 0.2,
        mute: 1100.0,
        pickup: true,
        ..strung(Some(Voicing::RHYTHM), 0.9)
    },
};

/// The chug guitars: heard by a pickup (a pick is a pulse, a note
/// shorter than `palm` is muted by a hand on the string as hard as
/// `mute` says, a stopped chug is stopped), a rig each.
/// Thall: an 8-string's low end kept through a saturated amp.
pub const THALL: GuitarPreset = GuitarPreset {
    name: "thall",
    family: Family::Guitar,
    kind: Kind::Chords,
    says: "a very low eight-string through an amp pushed hard",
    patch: GuitarPatch {
        touch: 87.0,
        bright: 0.9,
        wear: WEAR,
        ring: 9.0,
        palm: 0.22,
        mute: 1500.0,
        pickup: true,
        ..strung(Some(Voicing::HEAVY), 1.0)
    },
};

/// An 8-string, tight and huge: each track is two takes, and a new
/// stroke stops the last, so a chug ends where it is written.
pub const EIGHT_STRING: GuitarPreset = GuitarPreset {
    name: "eight string",
    family: Family::Guitar,
    kind: Kind::Chords,
    says: "low and huge, double-tracked left and right, chugs stop dead",
    patch: GuitarPatch {
        touch: 54.0,
        bright: 0.55,
        wear: WEAR,
        ring: 9.0,
        palm: 0.22,
        double: 4.0,
        late: 0.003,
        choke: true,
        pickup: true,
        ..strung(Some(Voicing::LOW), 1.0)
    },
};

/// A baritone, tight and huge: two takes, scooped, and a new stroke
/// stops the last. ("eight string" above is the same idea, voiced
/// another way; it stays because black metal's guitar, which was liked,
/// draws it.)
pub const BARITONE: GuitarPreset = GuitarPreset {
    name: "baritone",
    family: Family::Guitar,
    kind: Kind::Chords,
    says: "a low guitar, double-tracked, scooped mids, cut short",
    patch: GuitarPatch {
        touch: 75.0,
        bright: 0.8,
        wear: WEAR,
        ring: 9.0,
        palm: 0.22,
        mute: 600.0,
        pickup: true,
        double: 4.0,
        late: 0.003,
        choke: true,
        ..strung(Some(Voicing::WIDE), 1.0)
    },
};

/// Djent: a light palm, mids forward, no boom.
pub const DJENT: GuitarPreset = GuitarPreset {
    name: "djent",
    family: Family::Guitar,
    kind: Kind::Chords,
    says: "a lightly muted chug, nasal and forward, with no boom",
    patch: GuitarPatch {
        touch: 67.0,
        bright: 0.85,
        wear: WEAR,
        ring: 8.0,
        palm: 0.22,
        mute: 800.0,
        pickup: true,
        choke: true,
        ..strung(Some(Voicing::TIGHT), 1.0)
    },
};

/// Sludge: a heavy hand, a dark string, a loose amp flat out.
pub const SLUDGE: GuitarPreset = GuitarPreset {
    name: "sludge",
    family: Family::Guitar,
    kind: Kind::Chords,
    says: "a heavy hand on dark strings, a loose amp turned right up",
    patch: GuitarPatch {
        touch: 81.0,
        bright: 0.6,
        wear: WEAR,
        ring: 11.0,
        palm: 0.22,
        mute: 350.0,
        pickup: true,
        ..strung(Some(Voicing::LOOSE), 1.0)
    },
};

/// Scooped: lows and highs, the mids out.
pub const SCOOPED: GuitarPreset = GuitarPreset {
    name: "scooped",
    family: Family::Guitar,
    kind: Kind::Chords,
    says: "lows and highs with the middle taken out: a hollow roar",
    patch: GuitarPatch {
        touch: 76.0,
        bright: 0.85,
        wear: WEAR,
        ring: 8.0,
        palm: 0.2,
        mute: 600.0,
        pickup: true,
        ..strung(Some(Voicing::SCOOPED), 1.0)
    },
};

pub const LEAD: GuitarPreset = GuitarPreset {
    name: "lead",
    family: Family::Guitar,
    kind: Kind::Lead,
    says: "a singing distorted guitar: long sustain and vibrato",
    patch: GuitarPatch {
        touch: 55.0,
        bright: 0.72,
        wear: WEAR,
        ring: 10.0,
        vibrato: (5.5, 0.35),
        glide: 0.05,
        pickup: true,
        ..strung(Some(Voicing::LEAD), 0.8)
    },
};

/// The same lead picked harder and brighter: black metal's tremolo lead.
/// ("lead" stays beside it because thall's lead, which was liked, draws
/// it.)
pub const PICKED_LEAD: GuitarPreset = GuitarPreset {
    name: "picked lead",
    family: Family::Guitar,
    kind: Kind::Lead,
    says: "a sharper singing guitar, every stroke of the pick heard",
    patch: GuitarPatch {
        touch: 55.0,
        bright: 0.85,
        wear: WEAR,
        ring: 10.0,
        pickup: true,
        vibrato: (5.5, 0.35),
        glide: 0.05,
        ..strung(Some(Voicing::LEAD), 0.8)
    },
};

/// The lead guitar: one string in the middle (a new note stops the last),
/// a hard note bent up into from under it, a vibrato that comes in as a
/// note is held: black metal's lead.
pub const LEAD_GUITAR: GuitarPreset = GuitarPreset {
    name: "lead guitar",
    family: Family::Guitar,
    kind: Kind::Lead,
    says: "one singing string: hard notes scooped up into, vibrato as it holds",
    patch: GuitarPatch {
        touch: 55.0,
        bright: 0.8,
        wear: WEAR,
        ring: 10.0,
        pickup: true,
        vibrato: (5.5, 0.25),
        glide: 0.033,
        choke: true,
        scoop: true,
        single: true,
        // (The old row's: vibrato from a quarter second, full a third on.)
        vibrato_in: (0.25, 0.33),
        ..strung(Some(Voicing::LEAD), 0.8)
    },
};

/// Two clean takes, a few cents apart.
pub const CLEAN: GuitarPreset = GuitarPreset {
    name: "clean",
    family: Family::Guitar,
    kind: Kind::Lead,
    says: "an undistorted guitar, double-tracked a little apart, soft",
    patch: GuitarPatch {
        bright: 0.6,
        ring: 3.0,
        double: 9.0,
        vibrato: (5.0, 0.15),
        glide: 0.04,
        // (No amp after it: as loud raw as the rows through one.)
        ..strung(None, 2.8)
    },
};

/// A bass through a bass amp's clean channel (its low end kept: the
/// doom's floor), picked, as its pickup hears it: round played
/// softly, growling at 1.5 to 4 kHz played hard.
pub const BASSGTR: GuitarPreset = GuitarPreset {
    name: "bassgtr",
    family: Family::Guitar,
    kind: Kind::Bass,
    says: "a picked electric bass, full, its amp growling when dug in",
    patch: GuitarPatch {
        bright: 0.5,
        place: 0.14,
        // (Let go at once: thall's bass is heard by its clank.)
        slip: 0.0,
        // (As one real bass rings: its lows 7 dB a second, 53 at 2.5 kHz.)
        wear: 8.0,
        ring: 9.0,
        palm: 0.15,
        mute: 1200.0,
        pickup: true,
        ..strung(Some(Voicing::BASS), 0.86)
    },
};

pub const PRESETS: &[GuitarPreset] = &[
    GUITAR,
    THALL,
    EIGHT_STRING,
    BARITONE,
    DJENT,
    SLUDGE,
    SCOOPED,
    LEAD,
    PICKED_LEAD,
    LEAD_GUITAR,
    CLEAN,
    BASSGTR,
];

/// The leads as a player's hand plays them ([`GuitarPatch::hand`]): a little
/// slower and never twice the same.
pub const PLAYED: &[GuitarPreset] = &[
    by_hand(LEAD),
    by_hand(PICKED_LEAD),
    by_hand(LEAD_GUITAR),
    by_hand(CLEAN),
];

const fn by_hand(lead: GuitarPreset) -> GuitarPreset {
    let (hz, wide) = lead.patch.vibrato;
    GuitarPreset {
        patch: GuitarPatch {
            hand: 1.0,
            vibrato: (0.88 * hz, 1.2 * wide),
            ..lead.patch
        },
        ..lead
    }
}

impl GuitarPreset {
    /// The preset of `name`.
    pub fn named(name: &str) -> Option<&'static GuitarPreset> {
        PRESETS.iter().find(|p| p.name == name)
    }
}

/// The note a guitar is asked to play: a pitch (MIDI, fractional for
/// microtones) played with `touch`, legato or not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub pitch: f32,
    pub touch: Touch,
    pub legato: bool,
}

impl Pick {
    /// A pitch picked (a downstroke), not legato.
    pub fn at(pitch: f32) -> Pick {
        Pick {
            pitch,
            touch: Touch::Picked,
            legato: false,
        }
    }

    pub fn touch(self, touch: Touch) -> Pick {
        Pick { touch, ..self }
    }

    pub fn legato(self) -> Pick {
        Pick {
            legato: true,
            ..self
        }
    }
}

/// The lowest note the guitars are strung for (Hz): their strings hold a
/// bend down from there.
const LOWEST: f32 = 28.0;
/// Frames a string keeps sounding after its note is let go (its hand's stop,
/// [`dsp::Guitar::release`]), at the highest rate a song is made at: what
/// the pool is sized over.
const TAIL: u32 = 24_000;

/// A guitar node: its patch (a catalogue row's, [`GuitarPreset::patch`], or
/// one written for a song), how it is strung, and its seed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guitar {
    pub patch: GuitarPatch,
    /// Its lowest open string (Hz): no written note is under it (one is
    /// refused at `build`), a harmonic too low to touch there goes to the
    /// string an octave under, and a fall can go some way under it.
    pub lowest: f32,
    /// Physical courses. `None` is a keyboard part without a fixed neck;
    /// tuning it chooses the standard bank unless given an explicit count.
    pub strings: Option<u16>,
    /// What its strings' noise and its player's timing are drawn from.
    pub seed: u32,
}

impl Guitar {
    pub fn with(patch: GuitarPatch) -> Guitar {
        Guitar {
            patch,
            lowest: LOWEST,
            strings: None,
            seed: 0x5EED,
        }
    }

    /// The preset of `name`, if there is one.
    pub fn named(name: &str) -> Option<Guitar> {
        GuitarPreset::named(name).map(|p| Guitar::with(p.patch))
    }

    /// How many takes it plays at once: two where it is doubled, a side each;
    /// one is the same on both sides, to the bit.
    pub fn takes(&self) -> usize {
        if self.patch.double != 0.0 && !self.patch.single { 2 } else { 1 }
    }

    /// Strung with its lowest open string at MIDI note `lowest` (a drop
    /// tuning, a seven or eight-string: 30 is an eight-string's F#).
    pub fn tuned(self, lowest: f32) -> Guitar {
        Guitar {
            lowest: dsp::hz(lowest),
            strings: self.strings.or(Some(dsp::guitar::STRINGS as u16)),
            ..self
        }
    }

    /// With `n` strings (none: refused at `build`).
    pub fn strings(self, n: u16) -> Guitar {
        Guitar {
            strings: Some(n),
            ..self
        }
    }

    /// Can these simultaneous pitches (MIDI, any order) sound on distinct
    /// courses within 24 frets? This is a range check, not a guarantee of
    /// hand span. Repeated pitches are re-picks, not extra courses. Assign
    /// from low to high: taking the lowest feasible course cannot strand a
    /// higher pitch that could have used it. For score writers, off thread.
    pub fn can_play_chord(&self, pitches: &[f32]) -> bool {
        if pitches.iter().any(|p| !(0.0..=127.0).contains(p) || dsp::hz(*p) < self.lowest) {
            return false;
        }
        let mut notes = pitches.to_vec();
        notes.sort_unstable_by(f32::total_cmp);
        notes.dedup();
        if self.patch.single && notes.len() > 1 {
            return false;
        }
        let Some(strings) = self.strings.map(usize::from) else {
            return true;
        };
        let mut courses = (0..strings).map(|i| dsp::guitar::open_hz(self.lowest, strings, i));
        notes.into_iter().all(|note| {
            let hz = dsp::hz(note);
            courses.find(|open| hz <= 4.0001 * open).is_some_and(|open| hz >= 0.99999 * open)
        })
    }

    /// Whether it plays `pick` as written: it has strings, a patch of one
    /// course has no second string to it (no octave string, no second
    /// take), and the note is on its strings (at or over its lowest).
    fn plays_as_written(&self, pick: &Pick) -> bool {
        let p = self.patch;
        let one_course = !p.single || (p.octave <= 0.0 && p.double == 0.0);
        one_course && self.strings != Some(0) && dsp::hz(pick.pitch) >= self.lowest
    }

    pub fn seed(self, seed: u32) -> Guitar {
        Guitar { seed, ..self }
    }
}

crate::song::kind!(Guitar {
    hit: Pick,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        BRIGHT: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bright",
        RING: Ratio = Block(0.1, 4.0, 1.0) [Decay] as "ring",
        MUTE: Ratio = Block(0.25, 4.0, 1.0) [Timbre],
        PALM: Ratio = Held(-1.0, 1.0, -1.0) [Timbre, Decay] as "palm"
            own 0.0 "a short note is muted, a long one is not":
            "how much of the palm lies on the strings: 0 none, 1 all its weight",
        PICK_PLACE: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "pick-place":
            "where the pick strikes: -1 by the bridge, thin, 0 its own, 1 over the neck, round",
        PICK_HARDNESS: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "pick-hardness":
            "how hard the pick is: -1 felt, 0 its own, 1 metal",
        SLIDE: Seconds = Strike(-1.0, 2.0, -1.0) [Pitch] as "slide" own 0.0 "every note is picked",
        VIBRATO: Ratio = Held(0.0, 4.0, 1.0) [Vibrato] as "vibrato",
        FEEDBACK: Ratio = Held(0.0, 1.0, 0.0) [Drive] as "feedback":
            "how near the amp the strings are: 0 none of it gets back, 1 they sing on by themselves",
        DRIVE: Db = Block(-24.0, 12.0, 0.0) [Drive] as "drive",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: TAIL,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |g, prep| GuitarNode::new(g, prep),
    playable: |p| p.pitch.is_finite() && (0.0..=127.0).contains(&p.pitch),
    plays: |g, p| g.plays_as_written(p),
});

struct GuitarNode {
    guitar: dsp::Guitar,
    /// The guitar as made: what a reset puts it back to.
    made: dsp::Guitar,
    voiced: [f32; 3],
    /// Which strings' values move within a stretch without events.
    moves: Vec<bool>,
    out: Outs<2>,
}

/// What is done to string `k` for its note `owner`, `i` frames into the slice.
/// Whether it stands still all through the slice.
fn hands(cx: &Run<'_>, guitar: &mut dsp::Guitar, k: usize, owner: u64, i: usize) -> bool {
    let occ = Occurrence(owner);
    let mut still = true;
    let mut held = |v: Value<'_>| {
        still &= matches!(v, Value::One(Plain::Static(_)));
        v.at(i)
    };
    let pitch = held(cx.note_value(occ, Guitar::PITCH));
    let level = gain(held(cx.note_value(occ, Guitar::GAIN)));
    let palm = held(cx.note_value(occ, Guitar::PALM));
    let vibrato = held(cx.note_value(occ, Guitar::VIBRATO));
    let feedback = held(cx.note_value(occ, Guitar::FEEDBACK));
    guitar.express_string(k, pitch, level);
    guitar.handle_string(k, palm, vibrato, feedback);
    still
}

impl GuitarNode {
    fn new(g: &Guitar, prep: Prepare) -> GuitarNode {
        let rate = prep.rate as f32;
        // (As many strings as it is given; none given, the song's pool, all
        // of it: then the written notes never steal.)
        let strings = match g.strings {
            Some(n) => usize::from(n),
            None => prep.pool.max(1),
        };
        let guitar = dsp::Guitar::for_node(rate, g.patch, g.lowest, g.seed, strings);
        let guitar = if g.strings.is_none() { guitar.as_keys() } else { guitar };
        GuitarNode {
            made: guitar.clone(),
            moves: vec![false; guitar.strings_total()],
            guitar,
            voiced: [0.0, 1.0, 1.0],
            out: Outs::new(),
        }
    }
}

impl Node for GuitarNode {
    fn reset(&mut self) {
        self.guitar.restore(&self.made);
        self.voiced = [0.0, 1.0, 1.0];
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let voiced = [
            cx.value(Guitar::BRIGHT).at(0),
            cx.value(Guitar::RING).at(0),
            cx.value(Guitar::MUTE).at(0),
        ];
        if voiced.map(f32::to_bits) != self.voiced.map(f32::to_bits) {
            self.voiced = voiced;
            let [b, r, m] = voiced;
            self.guitar.voice(b, r, m);
        }
        self.guitar.drive(gain(cx.value(Guitar::DRIVE).at(0)));
        let GuitarNode {
            guitar, out, moves, ..
        } = self;
        steps(cx, |step| match step {
            Step::Frames(a, b) => {
                // (Each string its owner's values: the strings are the one
                // table of who holds what, and between two events nobody
                // takes one. What stands still is said once.)
                let mut any = false;
                for (k, moves) in moves.iter_mut().enumerate() {
                    *moves = guitar
                        .held_by(k)
                        .is_some_and(|owner| !hands(cx, guitar, k, owner, a));
                    any |= *moves;
                }
                for i in a..b {
                    if any {
                        for (k, _) in moves.iter().enumerate().filter(|m| *m.1) {
                            if let Some(owner) = guitar.held_by(k) {
                                hands(cx, guitar, k, owner, i);
                            }
                        }
                    }
                    let [l, r] = guitar.run_takes();
                    out.put(0, i, l);
                    out.put(1, i, r);
                }
            }
            Step::Event(e) => match e.what {
                What::On {
                    hit,
                    velocity,
                    span,
                    elapsed,
                } => {
                    let Some(p) = cx.hit::<Pick>(hit) else {
                        return;
                    };
                    let span = if span == 0 { u64::MAX / 4 } else { span };
                    let hz = dsp::hz(p.pitch);
                    guitar.hold_pick(dsp::guitar::Pick {
                        place: cx.note_value(e.occ, Guitar::PICK_PLACE).at(e.at as usize),
                        hardness: cx.note_value(e.occ, Guitar::PICK_HARDNESS).at(e.at as usize),
                        slide: cx.note_value(e.occ, Guitar::SLIDE).at(e.at as usize),
                    });
                    // (A late entry, after a seek, enters as the note is by
                    // now: no onset played again.)
                    guitar.start(e.occ.0, p.touch, (hz, velocity), span, p.legato, elapsed);
                }
                What::Off => {
                    guitar.release(e.occ.0);
                }
                What::Onset { .. } => {}
            },
        });
        for _ in 0..self.guitar.steals() {
            cx.steal();
        }
        self.out.send(cx);
        if self.guitar.quiet() {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}

/// Adds a guitar with a rig after it set to the preset's voicing (an amp a
/// take), and gives back the guitar (to write its notes to) and its sound:
/// the rig's outputs, the guitar as the preset sounds, in a dry song too ([`SongBuilder::keep_dry`]); a clean preset's
/// sound is the guitar's own (it has no rig).
pub fn rigged(s: &mut SongBuilder, guitar: Guitar) -> (NodeRef<Guitar>, Pair) {
    let g = s.add(guitar);
    let Some(v) = guitar.patch.voicing else {
        return (g, g.pair());
    };
    // (The rig's table: the amp's nine, then the cab's three.)
    let [
        gain,
        tight,
        boost,
        bass,
        mid,
        treble,
        presence,
        master,
        level,
        mic,
        cone,
        low,
    ] = v.values();
    // (The amp is the preset's sound, not an effect on it: kept in a dry
    // song.)
    macro_rules! set {
        ($rig:ident, $r:expr) => {{
            s.keep_dry($r);
            for (port, value) in [
                ($rig::GAIN, gain),
                ($rig::TIGHT, tight),
                ($rig::BASS, bass),
                ($rig::MID, mid),
                ($rig::TREBLE, treble),
                ($rig::PRESENCE, presence),
                ($rig::MASTER, master),
                ($rig::MIC, mic),
                ($rig::CONE, cone),
            ] {
                s.bind($r, port, Curve::constant(value));
            }
            s.bind($r, $rig::BOOST, Curve::constant(boost));
            s.bind($r, $rig::LEVEL, Curve::constant(level));
            s.bind($r, $rig::LOW, Curve::constant(low));
        }};
    }
    // (One take is the same on both sides: one amp plays it, heard on both.)
    if guitar.takes() == 1 {
        let r = s.add(Rig::new());
        s.audio(g, 0, r, 0);
        set!(Rig, r);
        return (g, r.channels(0, 0));
    }
    let r = s.add(StereoRig::new());
    s.wire(g.pair(), r.pair());
    set!(StereoRig, r);
    (g, r.pair())
}

#[test]
fn a_cluster_has_to_fit_on_distinct_courses() {
    for n in [6, 7, 8] {
        let g = Guitar::with(THALL.patch).strings(n).tuned(30.0);
        assert!(!g.can_play_chord(&[30.0, 31.0]));
        assert!(!g.can_play_chord(&[30.0, 37.0, 42.0, 43.0]));
        assert!(g.can_play_chord(&[35.0, 34.0]));
        assert!(g.can_play_chord(&[42.0, 37.0, 31.0]));
        assert!(g.can_play_chord(&[30.0, 37.0, 43.0]));
    }
}
