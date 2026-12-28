//! Plucked strings in courses on a body: an oud, a kanun, a tres, a
//! tambura, a classical guitar.
//!
//! The string is the guitar's ([`KsString`]: a loop a period long,
//! picked at a place along it, retuned while it rings). What is here is
//! what is around it.
//!
//! A course is one, two or three strings a few cents apart on one
//! bridge (an oud's pairs, a kanun's threes; a tres's pairs are an
//! octave apart). Every sample the bridge is moved by what its strings
//! bring to it together, and gives each a share of that back turned
//! over. So what the strings do together is given up to the bridge
//! quickly (it is what the body makes sound of), and what they do
//! against each other stays on the strings. Strings a little apart in
//! pitch go in and out of step: the note starts loud and falls fast,
//! then rings on long and softer, beating as it goes. Nothing is added
//! for that: no second voice detuned beside the first, no chorus.
//!
//! The neck. On a fretless neck (an oud) a stopped string ends at the
//! flesh of a finger: it rings about half as long and is duller, and it
//! may end anywhere, so a quarter tone is a place like another and a
//! slide is the finger moving along the ringing string. On frets (a
//! tres, a tambura) a stopped string ends at metal and rings nearly as
//! an open one. A kanun has no neck: every note is an open course of
//! its own.
//!
//! Who plays which note. A course is one thing with one state: it has
//! one note at a time (its pitch, how it was plucked, how long it is
//! held yet), and a new note on it takes the string from the last. A
//! note is told from another by all three, not by its pitch alone.
//!
//! - On a neck a note is plucked on the highest course whose open
//!   string is at or under it (on the open string, if it is its
//!   pitch); notes struck together take a course each, the highest
//!   note first, and one with no course left is not played.
//! - A kanun has one course for a pitch: a note is plucked on the
//!   course tuned to it if there is one (played again, it is the same
//!   strings), else on one that is silent, else on the one plucked
//!   longest ago; of two notes of one pitch struck together the one
//!   struck last is the note.
//! - A strum goes up by pitch: of notes struck together the lowest is
//!   met first.
//! - A slide or a hammered note goes on with the nearest note that
//!   rings (where it sounds now, a slide on its way included) and that
//!   nothing let go (a hush, a note taken away), on that note's own
//!   course: if that course has the new pitch and it is within an
//!   octave. It takes that course before the plucked notes of the
//!   same sample take theirs. Else (the nearest note's course has not
//!   the pitch, nothing rings, no neck) it is a plucked note: the
//!   nearest or nothing, so a low string that drones under a melody
//!   is never slid to the melody's note.
//! - A strum takes no longer than its shortest note: every note of a
//!   chord is plucked while it is written (a very short chord is
//!   struck nearly at once), and held from the sample it was asked. A
//!   tremolo's further strokes land only while it is held, and the
//!   strokes of notes struck together stay together (one hand).
//! - A string is stopped until the finger has left it: a slide to an
//!   open string is a stopped string on the way.
//! - A note's end and a hush end a slide where it is, and the flesh on
//!   a string (a stopping finger, a muting hand) is laid anew for each
//!   note, a slide's own way excepted.
//!
//! The pluck is a plectrum at a place along the string (an oud's long
//! quill near the bridge, a kanun's ring picks further in): the string
//! is pulled aside there and let go, and what that gives its bridge is
//! a pulse a period, as wide as the place is far along ([`KsString::pulse`],
//! the stroke a guitar's pickup hears: a bridge is pushed as the
//! string's end moves). The partials that stand still at that place
//! are not set going, and the box is knocked once as the string lets go. It is
//! harder and sharper the harder it is played; the strings of a course
//! are met one just after the other. A tremolo is the plectrum going
//! down and up on one course for as long as the note is held, a dozen
//! strokes a second and as uneven as a hand; a chord struck at once is
//! strummed across the courses from the lowest.
//!
//! The body is what the bridge's motion becomes for a listener: a few
//! resonances that are the box's and not the note's (its air and the
//! first modes of its top), and the rest of the string's sound with its
//! top taken off (a bowl back and a thin top give little above some
//! kHz: an oud is dark and dry).
//!
//! A classical guitar ([`Lute::CLASSICAL`]) is played with the fingers.
//!
//! - Its one string a course swings two ways, and they are the course's
//!   two strings, met at once: across the top (what the bridge takes
//!   quickly, the prompt sound) and along it (what rings on, the
//!   aftersound). A free stroke gives the second a share; a rest
//!   stroke (apoyando) pushes the string into the top and gives it
//!   less, so it is louder and shorter.
//! - The finger meets the string at a place ([`Pluck::Tasto`] over the
//!   fingerboard is round, [`Pluck::Ponticello`] by the bridge is
//!   glassy) and is flesh played softly and nail played hard: the
//!   flesh rounds the stroke's corners, the nail is sharp and clicks.
//! - The strings not played answer the bridge (sympathetic ringing):
//!   what the others bring to it moves them, so an open string whose
//!   partials a note shares rings on under it. Strings are only run
//!   while the bridge moves; nothing is allocated for it.
//! - A rasgueado is four fingers flicked across the strings one after
//!   the other, each a strum; a golpe ([`Pluck::Golpe`]) is the hand
//!   on the top.
//!
//! Not in the model: the plectrum's noise on wound strings, the room.

use crate::guitar::{TREMOLO, UNEVEN, UP_FORCE, UP_TIP};
use crate::hz;
use crate::modal::Modal;
use crate::noise::White;
use crate::rest::{fallen, kept};
use crate::string::{Edge, KsString};
use crate::tube::{self, own, pole};

/// The most strings a course has.
const STRINGS: usize = 3;
/// The notes that may be struck in one sample (a strum's): more are
/// not played.
const STRUCK: usize = 12;
/// Samples between two looks at a slide.
const RETUNE: u32 = 32;
/// Seconds a stopped string rings once the finger lifts, and a string
/// under the side of the hand (a muted stroke).
const LIFTED: f32 = 0.09;
const MUTED: f32 = 0.22;
/// Seconds a slide takes, and between the strings of a course under
/// the plectrum.
const SLIDES: f32 = 0.11;
const ACROSS: f32 = 0.0015;
/// The furthest a finger slides or hammers along a string from a note
/// that rings (semitones): further, the note is plucked.
const REACH: f32 = 12.0;
/// Where a finger plucks over the fingerboard (sul tasto) and by the
/// bridge (sul ponticello), as a part of the string from the bridge.
const TASTO: f32 = 0.30;
const PONTICELLO: f32 = 0.06;
/// A rest stroke: how much harder it lands, how much sharper (of the
/// range from soft to hard), and what of the share the second string
/// is given it leaves it.
const REST: (f32, f32, f32) = (1.4, 0.08, 0.5);
/// A rasgueado's fingers after the first (a, m, i), and the seconds
/// between two.
const FLICKS: u8 = 3;
const FLICK: f32 = 0.03;
/// Seconds a nail's click lasts, and the band it is in (Hz).
const CLICK: f32 = 0.0005;
const CLICKS: (f32, f32) = (3000.0, 6000.0);
/// The bridge's motion under which it is still: the strings not played
/// are not run for it.
const STILL: f32 = 1e-6;

/// A course as it is strung: its open pitch (MIDI), how many strings,
/// the cents from its lowest string to its highest, and whether its
/// second string is an octave under the first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Course {
    pub open: f32,
    pub strings: usize,
    pub cents: f32,
    pub octave: bool,
}

/// What a string ends at when a note is not its open pitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Neck {
    /// A finger's flesh on bare wood: any pitch, duller and shorter.
    Fretless,
    /// A fret.
    Fretted,
    /// No neck: a course for every note, all open (so many sound at
    /// once).
    Open(usize),
}

/// An instrument of the family: how it is strung, plucked and built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lute {
    pub(crate) courses: &'static [Course],
    pub(crate) neck: Neck,
    /// The lowest and the highest note it plays (MIDI).
    pub(crate) range: (f32, f32),
    /// Seconds an open course at A3 rings: what its strings do together
    /// (given to the bridge), and what stays on them.
    pub(crate) ring: (f32, f32),
    /// The strings, 0 dull (gut, nylon) to 1 bright (steel), and an open one's
    /// stiffness ([`KsString::stiffen`]).
    pub(crate) bright: f32,
    pub(crate) stiff: f32,
    /// What they lie on by the bridge, if they do.
    pub(crate) edge: Edge,
    /// Seconds a string rings once its note is let go: under the finger that lifts or
    /// the hand that stops it, or, with nobody to stop it, on.
    pub(crate) lifted: f32,
    /// Where the plectrum meets the string, as a part of it from the
    /// bridge, and how hard it is played softly and played hard (0 a
    /// fingertip, 1 a hard point).
    pub(crate) at: f32,
    pub(crate) hard: (f32, f32),
    /// Seconds between the courses of a strum.
    pub(crate) strum: f32,
    /// Seconds between the strings of a course under the plectrum (a
    /// single string's two ways of swinging are met at once), and what
    /// of a stroke its second string is given (1: as much as the first).
    pub(crate) across: f32,
    pub(crate) along: f32,
    /// How loud a nail clicks played hard (0: no nail).
    pub(crate) nail: f32,
    /// What of the bridge's motion the strings not played are given (0:
    /// they are still).
    pub(crate) sympathy: f32,
    /// The body's resonances (Hz, seconds they ring, how strong), and
    /// the rest of the bridge's sound: what is under this many Hz, so
    /// strong.
    pub(crate) body: [(f32, f32, f32); 4],
    pub(crate) top: f32,
    pub(crate) direct: f32,
    /// How hard the box is knocked by a string let go.
    pub(crate) knock: f32,
    pub(crate) gain: f32,
}

impl Lute {
    /// A single course of nothing in particular, with no stiffness worth telling and
    /// lying on nothing, stopped as it is let go: what a row does not say otherwise.
    const PLAIN: Lute = Lute {
        courses: &[Course::of(45.0, 1, 0.0)],
        neck: Neck::Open(8),
        range: (45.0, 81.0),
        ring: (2.0, 2.0),
        bright: 0.8,
        stiff: 0.0,
        edge: Edge::NONE,
        lifted: LIFTED,
        at: 0.15,
        hard: (0.3, 0.8),
        strum: 0.01,
        across: ACROSS,
        along: 1.0,
        nail: 0.0,
        sympathy: 0.0,
        body: [
            (120.0, 0.2, 0.3),
            (240.0, 0.12, 0.3),
            (480.0, 0.08, 0.2),
            (900.0, 0.05, 0.1),
        ],
        top: 6000.0,
        direct: 0.7,
        knock: 0.3,
        gain: 0.3,
    };
    /// A West African kora: twenty-one strings of nylon over a high bridge on half a
    /// gourd, plucked by thumbs and forefingers and left to ring; a leaf of metal on
    /// the bridge rattles under a hard stroke. (How long its partials ring: a folk
    /// harp's, measured; VCSL, CC0.)
    pub const KORA: Lute = Lute {
        neck: Neck::Open(12),
        courses: &[Course::of(41.0, 1, 0.0)],
        range: (41.0, 84.0),
        ring: (2.3, 2.3),
        bright: 0.55,
        stiff: 2.0e-4,
        edge: Edge {
            place: 0.03,
            under: 0.02,
            holds: 0.6,
        },
        lifted: 4.0,
        at: 0.22,
        hard: (0.2, 0.65),
        strum: 0.015,
        body: [
            (140.0, 0.12, 0.5),
            (330.0, 0.08, 0.35),
            (620.0, 0.05, 0.2),
            (1150.0, 0.03, 0.12),
        ],
        top: 4500.0,
        ..Lute::PLAIN
    };
    /// A Japanese koto: thirteen strings over movable bridges on a long hollow board,
    /// plucked near the end with ivory. (How long its partials ring and how stiff its
    /// strings are: a dan tranh's, its relative, measured; VCSL, CC0.)
    pub const KOTO: Lute = Lute {
        neck: Neck::Open(13),
        courses: &[Course::of(50.0, 1, 0.0)],
        range: (45.0, 88.0),
        ring: (4.0, 4.0),
        bright: 0.8,
        stiff: 1.2e-4,
        lifted: 4.0,
        at: 0.09,
        hard: (0.7, 1.0),
        strum: 0.015,
        body: [
            (125.0, 0.15, 0.3),
            (260.0, 0.12, 0.4),
            (560.0, 0.07, 0.3),
            (1150.0, 0.05, 0.3),
        ],
        top: 7500.0,
        knock: 0.5,
        ..Lute::PLAIN
    };
    /// A sitar: steel over a broad flat bridge that each swing comes down on, so a note
    /// buzzes till it has all but gone; high frets, a wire pick by the bridge. Its open
    /// strings answer. (How it lies on its bridge is by what is written of it, not
    /// measured: no recording free to use was found.)
    pub const SITAR: Lute = Lute {
        neck: Neck::Fretted,
        courses: &[
            Course::of(36.0, 1, 0.0),
            Course::of(43.0, 1, 0.0),
            Course::of(48.0, 1, 0.0),
            Course::of(54.0, 1, 0.0),
        ],
        range: (36.0, 90.0),
        ring: (3.6, 3.6),
        bright: 0.92,
        stiff: 6.0e-5,
        edge: Edge {
            place: 0.04,
            under: 0.006,
            holds: 0.7,
        },
        at: 0.11,
        hard: (0.75, 1.0),
        sympathy: 0.002,
        body: [
            (110.0, 0.2, 0.3),
            (230.0, 0.12, 0.35),
            (480.0, 0.08, 0.25),
            (900.0, 0.05, 0.15),
        ],
        top: 7000.0,
        ..Lute::PLAIN
    };
    /// A tanpura: long wire strings lying on a flat bridge with a thread under each,
    /// stroked in the middle with a fingertip and left to ring: a drone whose high
    /// partials come up after the stroke. (As the sitar's, by what is written.)
    pub const TANPURA: Lute = Lute {
        neck: Neck::Open(8),
        courses: &[Course::of(36.0, 1, 0.0)],
        range: (33.0, 84.0),
        ring: (6.5, 6.5),
        bright: 0.9,
        stiff: 5.0e-5,
        edge: Edge {
            place: 0.05,
            under: 0.0,
            holds: 0.7,
        },
        lifted: 7.0,
        at: 0.4,
        hard: (0.1, 0.45),
        body: [
            (95.0, 0.25, 0.35),
            (200.0, 0.15, 0.35),
            (420.0, 0.1, 0.25),
            (850.0, 0.05, 0.15),
        ],
        ..Lute::PLAIN
    };
    /// A tumbao's bass: an upright plucked with the side of a finger, short and round.
    pub const TUMBAO: Lute = Lute {
        neck: Neck::Fretless,
        courses: &[
            Course::of(28.0, 1, 0.0),
            Course::of(33.0, 1, 0.0),
            Course::of(38.0, 1, 0.0),
            Course::of(43.0, 1, 0.0),
        ],
        range: (28.0, 67.0),
        ring: (1.1, 1.1),
        bright: 0.4,
        at: 0.25,
        hard: (0.05, 0.4),
        body: [
            (62.0, 0.3, 0.6),
            (105.0, 0.2, 0.5),
            (190.0, 0.1, 0.25),
            (360.0, 0.05, 0.1),
        ],
        top: 1500.0,
        ..Lute::PLAIN
    };
    /// An Arabic oud: five pairs and a single bass string, C2 F2 A2 D3
    /// G3 C4, gut and wound, a quill near the bridge, a bowl back.
    pub const OUD: Lute = Lute {
        courses: &[
            Course::of(36.0, 1, 0.0),
            Course::of(41.0, 2, 3.0),
            Course::of(45.0, 2, 3.0),
            Course::of(50.0, 2, 2.5),
            Course::of(55.0, 2, 2.5),
            Course::of(60.0, 2, 2.0),
        ],
        neck: Neck::Fretless,
        range: (36.0, 79.0),
        ring: (1.0, 4.5),
        bright: 0.6,
        at: 0.125,
        hard: (0.15, 0.55),
        strum: 0.012,
        across: ACROSS,
        along: 1.0,
        nail: 0.0,
        sympathy: 0.0,
        body: [
            (112.0, 0.22, 0.5),
            (196.0, 0.14, 0.45),
            (325.0, 0.09, 0.3),
            (540.0, 0.05, 0.15),
        ],
        top: 1800.0,
        direct: 0.35,
        knock: 0.12,
        gain: 1.0,
        ..Lute::PLAIN
    };
    /// A kanun: a course of three for every note, A2 to E6, nylon,
    /// ring picks, a shallow box with skins under the bridge.
    pub const KANUN: Lute = Lute {
        courses: &[Course::of(45.0, 3, 4.0)],
        neck: Neck::Open(10),
        range: (45.0, 88.0),
        ring: (1.3, 5.0),
        bright: 0.8,
        at: 0.17,
        hard: (0.6, 1.0),
        strum: 0.02,
        across: ACROSS,
        along: 1.0,
        nail: 0.0,
        sympathy: 0.0,
        body: [
            (205.0, 0.12, 0.3),
            (370.0, 0.1, 0.4),
            (610.0, 0.07, 0.35),
            (980.0, 0.04, 0.2),
        ],
        top: 6500.0,
        direct: 0.7,
        knock: 0.5,
        gain: 0.22,
        ..Lute::PLAIN
    };
    /// A Cuban tres: three pairs of steel on a small guitar's box, G4
    /// with the G under it, C4 in unison, E4 with the E under it (the
    /// courses are told by their upper string, which is what is
    /// fingered; here from the lowest: C, E, G).
    pub const TRES: Lute = Lute {
        courses: &[
            Course::of(60.0, 2, 3.0),
            Course::octaves(64.0),
            Course::octaves(67.0),
        ],
        neck: Neck::Fretted,
        range: (60.0, 88.0),
        ring: (2.6, 7.0),
        bright: 0.9,
        at: 0.14,
        hard: (0.6, 1.0),
        strum: 0.009,
        across: ACROSS,
        along: 1.0,
        nail: 0.0,
        sympathy: 0.0,
        body: [
            (128.0, 0.2, 0.25),
            (235.0, 0.14, 0.3),
            (410.0, 0.08, 0.2),
            (720.0, 0.05, 0.1),
        ],
        top: 6000.0,
        direct: 0.9,
        knock: 0.5,
        gain: 0.16,
        ..Lute::PLAIN
    };
    /// A Balkan tambura: four pairs of steel in unison, D3 G3 B3 E4, a
    /// long neck on a small bowl.
    pub const TAMBURA: Lute = Lute {
        courses: &[
            Course::of(50.0, 2, 3.0),
            Course::of(55.0, 2, 3.0),
            Course::of(59.0, 2, 2.5),
            Course::of(64.0, 2, 2.5),
        ],
        neck: Neck::Fretted,
        range: (50.0, 83.0),
        ring: (1.6, 5.0),
        bright: 0.95,
        at: 0.1,
        hard: (0.55, 1.0),
        strum: 0.008,
        across: ACROSS,
        along: 1.0,
        nail: 0.0,
        sympathy: 0.0,
        body: [
            (190.0, 0.12, 0.3),
            (340.0, 0.1, 0.4),
            (560.0, 0.06, 0.3),
            (900.0, 0.04, 0.2),
        ],
        top: 7000.0,
        direct: 0.9,
        knock: 0.5,
        gain: 0.3292,
        ..Lute::PLAIN
    };
    /// A classical (Spanish) guitar: six single strings of nylon, E2 A2
    /// D3 G3 B3 E4 (the trebles plain, the basses wound), nineteen
    /// frets, played with the fingers (flesh softly, nail hard) on a
    /// spruce top. Its body's modes are a classical guitar's (Fletcher
    /// and Rossing): the air (A0) by 100 Hz, the top's main mode
    /// (T(1,1)) by 205 Hz and its third by 255 Hz, and T(2,1) by 410 Hz;
    /// the open strings answer what is played.
    pub const CLASSICAL: Lute = Lute {
        courses: &[
            Course::of(40.0, 2, 0.0),
            Course::of(45.0, 2, 0.0),
            Course::of(50.0, 2, 0.0),
            Course::of(55.0, 2, 0.0),
            Course::of(59.0, 2, 0.0),
            Course::of(64.0, 2, 0.0),
        ],
        neck: Neck::Fretted,
        range: (40.0, 83.0),
        ring: (1.4, 6.0),
        bright: 0.32,
        at: 0.13,
        hard: (0.22, 0.8),
        strum: 0.01,
        across: 0.0,
        along: 0.35,
        nail: 0.08,
        sympathy: 0.003,
        body: [
            (100.0, 0.18, 0.55),
            (205.0, 0.14, 0.9),
            (255.0, 0.1, 0.4),
            (410.0, 0.06, 0.3),
        ],
        top: 5000.0,
        direct: 0.6,
        knock: 0.25,
        gain: 0.3344,
        ..Lute::PLAIN
    };

    pub fn range(&self) -> (f32, f32) {
        self.range
    }

    pub fn courses(&self) -> &'static [Course] {
        self.courses
    }

    pub fn neck(&self) -> Neck {
        self.neck
    }

    /// The body's resonances (Hz).
    pub fn body(&self) -> [f32; 4] {
        self.body.map(|(hz, ..)| hz)
    }

    /// Where the plectrum meets the string, as a part of it from the
    /// bridge.
    pub fn plucked_at(&self) -> f32 {
        self.at
    }
}

impl Course {
    const fn of(open: f32, strings: usize, cents: f32) -> Course {
        Course {
            open,
            strings,
            cents,
            octave: false,
        }
    }

    /// A pair an octave apart (the high string is the course's pitch:
    /// what is fingered and written).
    const fn octaves(open: f32) -> Course {
        Course {
            open,
            strings: 2,
            cents: 2.0,
            octave: true,
        }
    }
}

/// How a note is plucked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pluck {
    /// One stroke of the plectrum.
    Note,
    /// The plectrum going down and up on the course for as long as the
    /// note is held.
    Tremolo,
    /// The finger slid along a ringing string to this note, from the
    /// nearest note that rings: no stroke. With nothing to slide from,
    /// or no neck, a note.
    Slide,
    /// The note changed on a ringing string with no stroke (a finger
    /// hammered on or pulled off). With nothing ringing, or no neck, a
    /// note.
    Hammer,
    /// Plucked with the side of the hand on the strings by the bridge.
    Muted,
    /// Plucked over the fingerboard (sul tasto): round, a flute's.
    Tasto,
    /// Plucked by the bridge (sul ponticello): thin and glassy.
    Ponticello,
    /// A rest stroke (apoyando): the finger pushes the string into the
    /// top and comes to rest on the next one: louder, firmer, shorter.
    Rest,
    /// A stroke upwards: of notes struck together the highest is met
    /// first.
    Up,
    /// A rasgueado: four fingers flicked across the strings one after
    /// the other (e, a, m, i), each a strum, while the note is held.
    Rasgueado,
    /// The hand struck flat on the top by the bridge: the body rings, no
    /// string is plucked, and its pitch is nothing.
    Golpe,
}

/// How a player picks and how the instrument is strung, against its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picking {
    /// What plucks: -1 a fingertip, 0 its own, 1 a hard point.
    pub hard: f32,
    /// Its strings: -1 dull (old gut), 0 its own, 1 bright (new steel).
    pub bright: f32,
    /// Times as long as it rings.
    pub ring: f32,
    /// Times as far apart as a course's strings are tuned.
    pub spread: f32,
}

impl Picking {
    pub const OWN: Picking = Picking {
        hard: 0.0,
        bright: 0.0,
        ring: 1.0,
        spread: 1.0,
    };

    fn held(self) -> Picking {
        Picking {
            hard: crate::held(self.hard, -1.0, 1.0, 0.0),
            bright: crate::held(self.bright, -1.0, 1.0, 0.0),
            ring: crate::held(self.ring, 0.1, 4.0, 1.0),
            spread: crate::held(self.spread, 0.0, 8.0, 1.0),
        }
    }
}

/// `own` (0 .. 1) turned by `by`: -1 all the way to 0, 1 to 1.
fn turned(own: f32, by: f32) -> f32 {
    own + by * if by < 0.0 { own } else { 1.0 - own }
}

/// A note struck and not yet given its course.
#[derive(Clone, Copy, Debug)]
struct Struck {
    /// How it is plucked, the note (MIDI), how hard, how long.
    pluck: Pluck,
    note: f32,
    vel: f32,
    hold: u64,
    /// Whose it is (if anyone's), and its owner's level and timbre as it
    /// is struck ([`Plucked::play_at`]).
    owner: Option<u64>,
    shade: (f32, f32, f32),
    picking: Picking,
}
crate::restore_copy!(Struck);
crate::restore_copy!(Picking);

crate::restored! {
    /// A course as it sounds.
    #[derive(Clone, Debug)]
    struct Sounding {
        strings: Vec<KsString>,
        /// How it is strung (for a course of every note: as the note has
        /// it).
        course: Course,
        /// Each string's own cents off, and what the bridge gives back of
        /// what they bring it together.
        cents: [f32; STRINGS],
        gives: f32,
        /// The note (MIDI) it plays, where a slide is heading, and how far
        /// that is in looks.
        note: f32,
        to: f32,
        slides: u32,
        stopped: bool,
        muted: bool,
        vel: f32,
        /// Samples until each string is next met by the plectrum (none: it
        /// is not), and how hard against the note's own.
        meets: [Option<u32>; STRINGS],
        force: f32,
        /// Where the plectrum meets it (a part of the string from the
        /// bridge), how much sharper than the note's own, and what of a
        /// stroke its second string is given; where its stroke itself puts
        /// it, and its owner's timbre that moves it from there.
        place: f32,
        placed: f32,
        timbre: f32,
        firm: f32,
        along: f32,
        picking: Picking,
        /// A rasgueado's fingers yet to flick.
        flicks: u8,
        /// What its strings bring the bridge this sample, and whether they
        /// are run this sample.
        sent: f32,
        runs: bool,
        /// A tremolo: the stroke goes on; whether the next is an upstroke.
        tremolo: bool,
        up: bool,
        /// How its note was plucked; whether its first stroke has landed
        /// (the note is held from then); whether a tremolo's next stroke is
        /// the one on its way.
        pluck: Pluck,
        /// Whose its note is ([`Plucked::play`]; none: no one said), and the
        /// note as it was struck (MIDI), which a bend is counted from; its
        /// owner's level (a factor) and bend (semitones) as last given.
        owner: Option<u64>,
        base: f32,
        gain: f32,
        bent: f32,
        struck: bool,
        again: bool,
        /// Whether something let its note go (a hush, the note taken
        /// away): such a note is not gone on from.
        cut: bool,
        /// Samples the note is held yet; samples since it was struck.
        hold: u64,
        looked: u32,
        age: u64,
        hand: White,
    }
}

impl Sounding {
    fn level(&self) -> f32 {
        let strings = self.strings.iter().take(self.course.strings);
        strings.map(KsString::level).fold(0.0, f32::max)
    }

    fn sounds(&self) -> bool {
        self.hold > 0 || self.level() > 1e-4 || self.meets.iter().any(Option::is_some)
    }

    /// Nothing plays it: no note is held on it and no stroke is on its
    /// way (it may ring on).
    fn idle(&self) -> bool {
        self.hold == 0 && self.meets.iter().all(Option::is_none)
    }

    /// Its note ends here: the tremolo, a slide where it is, a stroke
    /// of the tremolo's on its way (a note's first stroke still lands).
    fn ends(&mut self) {
        (self.again, self.tremolo) = (false, false);
        (self.slides, self.to, self.hold) = (0, self.note, 0);
    }

    /// A hand stops it: its note is over, no stroke lands, its strings
    /// are still in a moment, and nothing goes on from it.
    fn stop(&mut self, lifted: f32) {
        self.ends();
        (self.meets, self.struck, self.cut) = ([None; STRINGS], true, true);
        // (Under the hand, as a muted stroke's string is: where the
        // strings not played answer the bridge, it is open again once
        // it is still, and not damped for good.)
        self.muted = true;
        for string in &mut self.strings {
            string.damp(lifted);
        }
    }
}

/// A level given as a factor: 0 .. 4, none for no number.
fn level(gain: f32) -> f32 {
    crate::held(gain, 0.0, 4.0, 0.0)
}

/// Where a stroke placed at `at` plucks with `timbre` (-1 .. 1): toward
/// the fingerboard's place ([`TASTO`]) under 0, the bridge's
/// ([`PONTICELLO`]) over it.
fn shaded(at: f32, timbre: f32) -> f32 {
    match timbre < 0.0 {
        true => at + (TASTO - at) * -timbre,
        false => at + (PONTICELLO - at) * timbre,
    }
}

/// How sharp a finger's stroke is for a string at `hz`, played `hard`
/// (0 the flesh of a fingertip, 1 the nail), as [`KsString::pulse`]
/// takes it: a fingertip is as wide on a low string as on a high one, so
/// its stroke's corner is rounded at some of the note's harmonics (the
/// flesh's at a few, the nail's at a few dozen), not at some Hz.
fn fingered(hard: f32, hz: f32, rate: f32) -> f32 {
    let hard = hard.clamp(0.0, 1.0);
    let corner = hz * (1.0 + 60.0 * hard * hard * hard);
    let soft = pole(rate, corner);
    ((soft - 0.05) / 0.95).clamp(0.0, 1.0)
}

/// The resonances of `lute`'s body, `size` times as big.
fn boxed(lute: &Lute, rate: f32, size: f32) -> [(f32, f32, f32); 4] {
    lute.body.map(|(hz, t60, gain)| {
        let t60 = t60 * size;
        let keeps = 0.001f32.powf(1.0 / (t60.max(1e-3) * rate));
        (hz / size, t60, gain * (1.0 - keeps))
    })
}

/// The plectrum is on its way to `c`'s strings, the first in `wait`
/// samples, the others `across` apart (an upstroke meets them the
/// other way).
fn meets_in(c: &mut Sounding, wait: u32, across: u32) {
    let strings = c.course.strings;
    for (j, meets) in c.meets.iter_mut().enumerate().take(strings) {
        let nth = if c.up { strings - 1 - j } else { j };
        *meets = Some(wait + nth as u32 * across);
    }
}

crate::restored! {
    /// An instrument of plucked courses on a body. Mono; allocates only in
    /// [`Plucked::new`].
    #[derive(Clone, Debug)]
    pub struct Plucked {
        lute: Lute,
        rate: f32,
        seed: u32,
        courses: Vec<Sounding>,
        body: Modal<4>,
        /// How big the body is, times its own.
        size: f32,
        /// The body's own high cut on the rest of the bridge's sound (two
        /// poles: a thin top gives up its highs fast).
        top: (f32, f32),
        direct: f32,
        /// What of the box's motion is steady (under 20 Hz): it gives the
        /// air none of it.
        steady: f32,
        slow: f32,
        /// The notes struck this sample, to be given their courses
        /// together: the stroke, the note (MIDI), how hard, how long.
        struck: [Option<Struck>; STRUCK],
        waiting: usize,
        clock: u64,
        /// The nail's click: how loud it is now, how fast it falls, its
        /// noise and its band (two poles: under its low edge, under its
        /// high).
        click: f32,
        click_falls: f32,
        grain: White,
        band: (f32, f32),
        edges: (f32, f32),
        /// How much the bridge moves (a level that falls).
        stir: f32,
        /// A hand struck on the top, to be heard next sample (a golpe).
        knocked: f32,
        /// Notes lost since asked ([`Plucked::lost`]).
        lost: u32,
    }
}

impl Plucked {
    pub fn new(rate: f32, lute: Lute, seed: u32) -> Plucked {
        let rate = tube::rate(rate);
        // (An octave string sounds an octave under its course.)
        let lowest = hz(lute.range.0 - 15.0);
        let (count, each) = match lute.neck {
            Neck::Open(count) => (count.clamp(1, 32), true),
            _ => (lute.courses.len(), false),
        };
        let template = lute.courses.first().copied();
        let mut courses = Vec::with_capacity(count);
        for k in 0..count {
            let course = match each {
                true => template,
                false => lute.courses.get(k).copied(),
            };
            let Some(course) = course else {
                continue;
            };
            let course = Course {
                strings: course.strings.clamp(1, STRINGS),
                ..course
            };
            let seed = seed ^ (k as u32).wrapping_mul(2_654_435_761).wrapping_add(17);
            let string = |j: usize| {
                let seed = seed.wrapping_add(j as u32 * 7919);
                let mut string =
                    KsString::new(rate, lowest, hz(course.open), 1.0, lute.bright, seed);
                // (Only what lies on something by its bridge has to know where that is.)
                if lute.edge != Edge::NONE {
                    string.join(1.0);
                    string.lay_on(lute.edge);
                }
                string
            };
            courses.push(Sounding {
                strings: (0..course.strings).map(string).collect(),
                course,
                cents: [0.0; STRINGS],
                gives: 0.0,
                note: course.open,
                to: course.open,
                slides: 0,
                stopped: false,
                muted: false,
                vel: 0.0,
                meets: [None; STRINGS],
                force: 1.0,
                place: lute.at,
                firm: 0.0,
                along: lute.along,
                picking: Picking::OWN,
                flicks: 0,
                sent: 0.0,
                runs: false,
                tremolo: false,
                up: false,
                pluck: Pluck::Note,
                owner: None,
                placed: lute.at,
                timbre: 0.0,
                gain: 1.0,
                bent: 0.0,
                base: course.open,
                struck: true,
                again: false,
                cut: true,
                hold: 0,
                looked: 0,
                age: 0,
                hand: White::new(seed ^ 0x5bd1_e995),
            });
        }
        // (A resonance driven all the time is as strong as its `gain`
        // says, however long it rings.)
        let modes = boxed(&lute, rate, 1.0);
        let mut plucked = Plucked {
            lute,
            rate,
            seed,
            courses,
            body: Modal::new(rate, modes),
            top: (0.0, 0.0),
            direct: pole(rate, lute.top),
            size: 1.0,
            steady: 0.0,
            slow: pole(rate, 20.0),
            struck: [None; STRUCK],
            waiting: 0,
            clock: 0,
            click: 0.0,
            click_falls: (-1.0 / (CLICK * rate)).exp(),
            grain: White::new(seed ^ 0x2c1b_3c6d),
            band: (0.0, 0.0),
            edges: (pole(rate, CLICKS.0), pole(rate, CLICKS.1)),
            stir: 0.0,
            knocked: 0.0,
            lost: 0,
        };
        // (Strings that answer the bridge before anything is played on
        // them ring as their open strings do.)
        if lute.sympathy > 0.0 {
            for k in 0..plucked.courses.len() {
                plucked.tune(k, true);
            }
        }
        plucked
    }

    /// Every course that sounds or is about to be plucked: the note it
    /// is on or going to (MIDI), and the samples until the plectrum
    /// first meets it (none: it is not on its way).
    #[cfg(test)]
    pub(crate) fn courses(&self) -> Vec<(f32, Option<u32>)> {
        let sounding = self
            .courses
            .iter()
            .filter(|c| c.level() > 1e-3 || c.meets.iter().any(Option::is_some));
        let wait = |c: &Sounding| c.meets.iter().flatten().min().copied();
        sounding.map(|c| (c.to, wait(c))).collect()
    }

    /// A note at `hz` (none outside the instrument's range), `vel`
    /// 0..1, held `hold` samples, plucked as `pluck` says. Notes of one
    /// sample are a chord: strummed, each on a course of its own. `tag`
    /// is whose note it is, to let it go later ([`Plucked::release_note`]).
    pub fn play(&mut self, pluck: Pluck, hz: f32, vel: f32, hold: u64, tag: Option<u64>) {
        let shade = (1.0, 0.0, 0.0);
        self.play_at(pluck, hz, vel, hold, tag, shade, Picking::OWN);
    }

    /// [`Plucked::play`], its owner's level (a factor), timbre (-1 by the
    /// fingerboard .. 1 by the bridge) and bend (semitones) as it is
    /// struck, on its first sample: as [`Plucked::express_course`] gives
    /// them after; and how it is picked.
    #[allow(clippy::too_many_arguments)]
    pub fn play_at(
        &mut self,
        pluck: Pluck,
        hz: f32,
        vel: f32,
        hold: u64,
        tag: Option<u64>,
        (gain, timbre, bend): (f32, f32, f32),
        picking: Picking,
    ) {
        let note = 69.0 + 12.0 * (hz / 440.0).log2();
        let (low, top) = self.lute.range;
        if !(note.is_finite() && (low - 0.01..=top + 0.01).contains(&note)) {
            return;
        }
        let vel = crate::unit(vel);
        // (With no force the plectrum moves nothing.)
        if vel <= 0.0 {
            return;
        }
        if pluck == Pluck::Golpe {
            self.knocked += 4.0 * vel * level(gain);
            return;
        }
        if let Some(slot) = self.struck.get_mut(self.waiting) {
            let shade = (
                level(gain),
                crate::unit(0.5 + 0.5 * timbre) * 2.0 - 1.0,
                bend,
            );
            let hold = hold.max(1);
            *slot = Some(Struck {
                pluck,
                note,
                vel,
                hold,
                owner: tag,
                shade,
                picking: picking.held(),
            });
            self.waiting += 1;
        } else {
            self.lost += 1;
        }
    }

    /// Seconds a string at `note` rings, for an open string's `open`
    /// seconds at A3: a high string is shorter, and one a finger stops
    /// shorter again.
    fn rings(&self, open: f32, note: f32, stopped: bool) -> f32 {
        let by_pitch = (220.0 / hz(note)).sqrt().clamp(0.35, 1.8);
        let by_neck = match (stopped, self.lute.neck) {
            (true, Neck::Fretless) => 0.55,
            (true, _) => 0.8,
            (false, _) => 1.0,
        };
        open * by_pitch * by_neck
    }

    /// Course `k`'s strings are set to their note: tuned (each its own
    /// cents off), ringing as long as the neck lets them, as bright;
    /// and, for a new note (`lays`), the flesh on them laid for it.
    fn tune(&mut self, k: usize, lays: bool) {
        let (lute, rate) = (self.lute, self.rate);
        let Some(c) = self.courses.get(k) else {
            return;
        };
        let (note, stopped, muted, strings) = (c.note, c.stopped, c.muted, c.course.strings);
        let Picking { bright, ring, .. } = c.picking;
        let prompt = self.rings(lute.ring.0 * ring, note, stopped);
        let after = self.rings(lute.ring.1 * ring, note, stopped);
        let Some(c) = self.courses.get_mut(k) else {
            return;
        };
        let hz = hz(note);
        // (What the bridge takes of what the strings bring it together,
        // a pass: the difference of the two rings. One string alone has
        // the one ring.)
        let pass = |t60: f32| 0.001f32.powf(1.0 / (t60.max(0.01) * hz));
        // (What every string gives the whole bridge, which the strings
        // not played answer, is part of that.)
        c.gives = match strings {
            1 => 0.0,
            n => ((pass(after) - pass(prompt)).max(0.0) / n as f32 - lute.sympathy).max(0.0),
        };
        let t60 = match (muted, strings) {
            (true, _) => MUTED,
            (false, 1) => prompt,
            (false, _) => after,
        };
        let dull = match (stopped, lute.neck) {
            (true, Neck::Fretless) => 0.8,
            (true, _) => 0.95,
            (false, _) => 1.0,
        };
        // (Flesh takes the top of the wave each time it comes by: a hand
        // by the bridge most of it, a fingertip that stops the string
        // on bare wood some. Laid for each note, where the note is
        // going; a slide's way keeps it.)
        let flesh = match (muted, stopped, lute.neck) {
            (true, ..) => 2,
            (false, true, Neck::Fretless) => 1,
            _ => 0,
        };
        let octave = c.course.octave;
        let under = match flesh {
            2 => Some((crate::hz(c.to) * 2.5).min(0.2 * rate)),
            1 => Some((crate::hz(c.to) * 12.0).min(0.3 * rate)),
            _ => None,
        };
        for (j, (string, cents)) in c.strings.iter_mut().zip(c.cents).enumerate() {
            let over = if octave && j == 1 { 0.5 } else { 1.0 };
            string.set_bright(turned(lute.bright, bright) * dull);
            if lays {
                string.palm_on(under);
                if lute.stiff > 0.0 {
                    // (Stopped at half its length, four times as stiff; with no
                    // neck every note has a string of its own.)
                    let short = match lute.neck {
                        Neck::Open(_) => 1.0,
                        _ => ((note - c.course.open) / 12.0).exp2().max(1.0),
                    };
                    string.stiffen(lute.stiff * short * short);
                }
            }
            string.tune(hz * over * (cents / 1200.0).exp2(), t60);
        }
    }

    /// The course a plucked note takes, of those `free` says may be
    /// taken: on a neck the highest whose open string is at or under
    /// it; with a course for every pitch, the one tuned to it, else one
    /// that is silent, else the one plucked longest ago.
    fn course_for(&self, note: f32, free: impl Fn(usize) -> bool) -> Option<usize> {
        let courses = || self.courses.iter().enumerate().filter(|(k, _)| free(*k));
        if let Neck::Open(_) = self.lute.neck {
            let tuned = courses().find(|(_, c)| (c.course.open - note).abs() < 0.01 && c.age > 0);
            let idle = || courses().find(|(_, c)| !c.sounds());
            let oldest = || courses().min_by_key(|(_, c)| c.age);
            return tuned.or_else(idle).or_else(oldest).map(|(k, _)| k);
        }
        let under = |c: &Sounding| c.course.open <= note + 0.01;
        courses().rfind(|(_, c)| under(c)).map(|(k, _)| k)
    }

    /// The course a slid or hammered note goes on with: that of the
    /// note nearest it (where that sounds now) of those that ring and
    /// were not let go, if it is within a hand's reach on the neck,
    /// `free`, and its course has the new pitch. Else none: the note
    /// is plucked. (The nearest or nothing: a low string that drones
    /// under a melody is not what a melody's slide is on.)
    fn follows(&self, note: f32, free: impl Fn(usize) -> bool) -> Option<usize> {
        if let Neck::Open(_) = self.lute.neck {
            return None;
        }
        let rings = |(_, c): &(usize, &Sounding)| c.level() > 1e-3 && c.struck && !c.cut;
        let courses = self.courses.iter().enumerate().filter(rings);
        let off = |c: &Sounding| (c.note - note).abs();
        let (k, c) = courses.min_by(|a, b| off(a.1).total_cmp(&off(b.1)))?;
        let has = free(k) && c.course.open <= note + 0.01 && off(c) <= REACH;
        has.then_some(k)
    }

    /// The notes struck this sample are given their courses: the slid
    /// and hammered ones first (each goes on with the note nearest
    /// it), then the plucked ones from the highest down, each a course
    /// of its own; and the plucked are strummed from the lowest up.
    fn settle(&mut self) {
        let mut struck = self.struck;
        let waiting = self.waiting.min(STRUCK);
        (self.struck, self.waiting) = ([None; STRUCK], 0);
        let Some(notes) = struck.get_mut(..waiting) else {
            return;
        };
        let pitch = |n: &Option<Struck>| n.map_or(0.0, |n| n.note);
        let (rate, lute) = (self.rate, self.lute);
        let necked = !matches!(lute.neck, Neck::Open(_));
        // (One course a pitch: of a kanun's notes of one pitch struck
        // together, the last struck is the note.)
        for later in 1..notes.len() {
            let now = notes.get(later).copied().flatten();
            let (Some(now), Some(before)) = (now, notes.get_mut(..later)) else {
                continue;
            };
            for earlier in before.iter_mut().filter(|_| !necked) {
                if earlier.is_some_and(|e| (e.note - now.note).abs() < 0.01) {
                    *earlier = None;
                }
            }
        }
        notes.sort_unstable_by(|a, b| pitch(b).total_cmp(&pitch(a)));
        let mut taken = [false; 64];
        // (Each note's course, and whether it goes on with that
        // course's note.)
        let mut on: [Option<(usize, bool)>; STRUCK] = [None; STRUCK];
        for legato in [true, false] {
            for (slot, Struck { pluck, note, .. }) in on.iter_mut().zip(notes.iter().flatten()) {
                let free = |k: usize| !taken.get(k).copied().unwrap_or(true);
                let moved = matches!(pluck, Pluck::Slide | Pluck::Hammer);
                let found = match (legato, slot.is_some()) {
                    (_, true) => continue,
                    (true, _) if moved => self.follows(*note, free).map(|k| (k, true)),
                    (true, _) => continue,
                    (false, _) => self.course_for(*note, free).map(|k| (k, false)),
                };
                if let Some(taken) = found.and_then(|(k, _)| taken.get_mut(k)) {
                    *taken = true;
                }
                *slot = found;
            }
        }
        // (The plucked notes' places in the strum: by pitch, the lowest
        // first. They are sorted from the highest.)
        let plucked = on.iter().flatten().filter(|(_, goes_on)| !goes_on).count();
        let mut above = plucked;
        // (A strum takes no longer than its shortest note; and one
        // hand strikes it: its notes' tremolos are one hand's.)
        let struck = on.iter().zip(notes.iter()).filter_map(|(on, n)| {
            let (_, goes_on) = (*on)?;
            (!goes_on).then_some(n.as_ref()?.hold)
        });
        let shortest = struck.min().unwrap_or(u64::MAX);
        let apart = (lute.strum * rate).min(shortest as f32 / plucked.max(1) as f32);
        // (A stroke upwards meets the highest first.)
        let upwards = notes.iter().flatten().any(|n| n.pluck == Pluck::Up);
        self.clock += 1;
        let hand = self.seed ^ (self.clock as u32).wrapping_mul(0x9E37_79B9);
        for (found, struck) in on.into_iter().zip(notes.iter().flatten()) {
            // (A note the frame's courses left none for is lost.)
            let Some((k, goes_on)) = found else {
                self.lost += 1;
                continue;
            };
            let Struck {
                pluck,
                note,
                vel,
                hold,
                owner: tag,
                shade: (gain, timbre, bend),
                picking,
            } = *struck;
            self.clock += 1;
            let clock = self.clock;
            let Some(c) = self.courses.get_mut(k) else {
                continue;
            };
            let open = c.course.open;
            // (A string a finger slides along is stopped until the
            // finger has left it.)
            let slid = goes_on && pluck == Pluck::Slide;
            c.stopped = necked && (slid || (note - open).abs() > 0.02);
            // (A note still held is cut short by another on its string: lost.
            // Not by its own pitch struck again, nor by a slide or a hammer
            // that goes on from it.)
            let held = c.hold > 0 && !c.cut && c.owner.is_some_and(|o| Some(o) != tag);
            self.lost += u32::from(held && !goes_on && (c.base - note).abs() > 0.01);
            (c.vel, c.hold, c.age) = (vel, hold, clock);
            (c.pluck, c.cut, c.again) = (pluck, false, false);
            (c.owner, c.base) = (tag, note);
            (c.gain, c.bent) = (gain, bend);
            c.tremolo = pluck == Pluck::Tremolo;
            c.muted = pluck == Pluck::Muted;
            c.up = upwards && !goes_on;
            c.placed = match pluck {
                Pluck::Tasto => TASTO,
                Pluck::Ponticello => PONTICELLO,
                _ => lute.at,
            };
            (c.timbre, c.place) = (timbre, shaded(c.placed, timbre));
            let rest = pluck == Pluck::Rest;
            c.firm = if rest { REST.1 } else { 0.0 };
            c.picking = picking;
            c.along = lute.along * if rest { REST.2 } else { 1.0 };
            c.flicks = if pluck == Pluck::Rasgueado { FLICKS } else { 0 };
            if !necked {
                // (Its strings are the note's own: a little off each
                // other, as that course is tuned.)
                c.course.open = note;
                c.stopped = false;
            }
            let (strings, spread) = (c.course.strings, c.course.cents);
            let id = (note * 8.0) as i32 as u32;
            for (j, cents) in c.cents.iter_mut().enumerate().take(strings) {
                let place = j as f32 - 0.5 * (strings as f32 - 1.0);
                let by = spread / (strings as f32 - 1.0).max(1.0);
                let which = if necked { k as u32 } else { id };
                *cents = place * by * picking.spread + 0.8 * (own(which, j as u32, 3) - 0.5);
            }
            if goes_on {
                // The finger moves on the ringing string (a slide), or
                // another comes down on it (hammered): no stroke.
                c.to = note;
                c.slides = match pluck {
                    Pluck::Slide => ((SLIDES * rate) as u32 / RETUNE).max(1),
                    _ => 0,
                };
                if c.slides == 0 {
                    c.note = note;
                }
                (c.meets, c.struck) = ([None; STRINGS], true);
                self.tune(k, true);
                continue;
            }
            // A stroke, at its place in the strum.
            above = above.saturating_sub(1);
            let place = match upwards {
                true => plucked.saturating_sub(1 + above),
                false => above,
            };
            let wait = (place as f32 * apart) as u32;
            (c.note, c.to, c.slides, c.struck) = (note, note, 0, false);
            c.force = if rest { REST.0 } else { 1.0 };
            c.hand = White::new(hand);
            meets_in(c, wait, (lute.across * rate) as u32);
            self.tune(k, true);
            if bend != 0.0 {
                self.bend_course(k, bend);
            }
        }
    }

    /// A body `size` times as big: all its resonances that much lower, and
    /// they ring that much longer.
    pub fn sized(&mut self, size: f32) {
        let size = crate::held(size, 0.25, 4.0, 1.0);
        if size.to_bits() == self.size.to_bits() {
            return;
        }
        self.size = size;
        let modes = boxed(&self.lute, self.rate, size);
        for (i, (hz, t60, gain)) in modes.into_iter().enumerate() {
            self.body.set(i, hz, t60, gain);
        }
    }

    /// How many courses it has.
    pub fn courses_total(&self) -> usize {
        self.courses.len()
    }

    /// Whose note course `k` plays, if it is someone's and still plays it
    /// (held, or its first stroke on its way, and nothing let it go).
    pub fn held_by(&self, k: usize) -> Option<u64> {
        let c = self.courses.get(k)?;
        let on = c.hold > 0 || c.meets.iter().any(Option::is_some);
        if on && !c.cut { c.owner } else { None }
    }

    /// Course `k`'s note at `pitch` semitones from where it was struck
    /// (its owner's bend: a finger's slide, or a thumbnail's press with no
    /// neck), at `gain` (a factor),
    /// and plucked where `timbre` says (-1 over the fingerboard, 0 where
    /// its stroke plucks, 1 by the bridge) by its strokes from here: its
    /// owner's own values, given each sample. A bend is moved only where
    /// it is not as last given.
    pub fn express_course(&mut self, k: usize, pitch: f32, gain: f32, timbre: f32) {
        let Some(c) = self.courses.get_mut(k) else {
            return;
        };
        c.gain = level(gain);
        if timbre.to_bits() != c.timbre.to_bits() {
            c.timbre = crate::unit(0.5 + 0.5 * timbre) * 2.0 - 1.0;
            c.place = shaded(c.placed, c.timbre);
        }
        if pitch.to_bits() == c.bent.to_bits() {
            return;
        }
        c.bent = pitch;
        self.bend_course(k, pitch);
    }

    /// Nothing sounds, nothing is on its way, and the box is still.
    pub fn quiet(&self) -> bool {
        let still = self.stir < 1e-6 && self.steady.abs() < 1e-6 && self.click < 1e-6;
        self.waiting == 0
            && self.knocked == 0.0
            && still
            && self.courses.iter().all(|c| !c.sounds())
    }

    /// Whether a course plays `owner`'s note still, or it is about to be given
    /// one.
    pub fn holds(&self, owner: u64) -> bool {
        (0..self.courses.len()).any(|k| self.held_by(k) == Some(owner))
            || (self.struck.iter().flatten()).any(|s| s.owner == Some(owner))
    }

    /// The notes lost since it was last asked: cut short while held by another
    /// on their string, or left without a course of their frame's.
    pub fn lost(&mut self) -> u32 {
        if self.waiting > 0 {
            self.settle();
        }
        std::mem::take(&mut self.lost)
    }

    /// The course that plays the note whose owner is `owner`, if one does still:
    /// its note is held or its first stroke is on its way, and nothing
    /// let it go. (Notes struck this sample are given their courses
    /// first.)
    fn named(&mut self, owner: u64) -> Option<usize> {
        if self.waiting > 0 {
            self.settle();
        }
        (0..self.courses.len()).find(|k| self.held_by(*k) == Some(owner))
    }

    /// Course `k`'s finger slides to `to` semitones from where its note was
    /// struck (0: back there): a note's bend, on a neck. Never under its
    /// string's open pitch nor over the instrument's top. Nothing for a `to`
    /// that is no number (an octave is the furthest it goes). An instrument
    /// with no neck is pressed by a thumbnail behind the bridge: up from its
    /// open pitch, never under it.
    fn bend_course(&mut self, k: usize, to: f32) {
        let top = self.lute.range.1;
        let (Some(to), Some(c)) = (crate::bend(to), self.courses.get_mut(k)) else {
            return;
        };
        let at = (c.base + to).clamp(c.course.open, top.max(c.base));
        // (A string a finger moves along is stopped until the finger is
        // off it.)
        (c.to, c.slides, c.stopped) = (at, 1, true);
    }

    /// The note whose owner is `owner` is let go before its written end: the hand
    /// stops its course. Nothing where no course plays that note any
    /// more (another note has its string). Whether it was stopped.
    pub fn release_note(&mut self, owner: u64) -> bool {
        let lifted = self.lute.lifted;
        let Some(c) = self.named(owner).and_then(|k| self.courses.get_mut(k)) else {
            return false;
        };
        c.stop(lifted);
        true
    }

    /// One sample.
    pub fn run(&mut self) -> f32 {
        if self.waiting > 0 {
            self.settle();
        }
        let (rate, lute) = (self.rate, self.lute);
        let (mut bridge, mut knock) = (0.0, std::mem::take(&mut self.knocked));
        // (The strings not played answer the bridge while it moves.)
        let stirs = lute.sympathy > 0.0 && self.stir > STILL;
        for k in 0..self.courses.len() {
            let Some(c) = self.courses.get_mut(k) else {
                continue;
            };
            let answers = stirs && c.idle();
            c.runs = c.sounds() || answers;
            if !c.runs {
                continue;
            }
            // (A string the finger or the hand has left is open again,
            // once its note is all but gone: it is the open string that
            // answers.)
            if answers && (c.stopped || c.muted) && c.level() < 1e-3 {
                (c.note, c.to, c.slides) = (c.course.open, c.course.open, 0);
                (c.stopped, c.muted, c.cut) = (false, false, true);
                self.tune(k, true);
            }
            let Some(c) = self.courses.get_mut(k) else {
                continue;
            };
            // The plectrum meets a string (an upstroke pulls it the
            // other way, with the pick's tip), at its place; the second
            // string of a course is given its share.
            let hard = lute.hard.0 + (lute.hard.1 - lute.hard.0) * c.vel + c.firm;
            let hard = turned(hard.clamp(0.0, 1.0), c.picking.hard);
            let hard = if c.up { hard + UP_TIP } else { hard };
            let hard = match lute.nail > 0.0 {
                true => fingered(hard, hz(c.note), rate),
                false => hard,
            };
            let amp = (0.25 + 0.75 * c.vel) * c.force * if c.up { -1.0 } else { 1.0 };
            // (Played harder, more of the nail than of the flesh.)
            let nail = lute.nail * c.vel * c.vel * (3.0 - 2.0 * c.vel);
            let (strings, place, along) = (c.course.strings, c.place, c.along);
            let mut met = false;
            for (j, (string, meets)) in c.strings.iter_mut().zip(&mut c.meets).enumerate() {
                if j >= strings {
                    break;
                }
                match meets {
                    Some(0) => {
                        let share = if j == 0 { 1.0 } else { along };
                        string.pulse(amp * share, place, hard.clamp(0.0, 1.0));
                        (*meets, met) = (None, true);
                        knock += (amp * share).abs();
                        self.click = self.click.max(nail * amp.abs());
                    }
                    Some(left) => *left -= 1,
                    None => {}
                }
            }
            c.struck |= met;
            // A tremolo: once the stroke has gone through the course,
            // the next is on its way, the other way, a little uneven.
            let through = c.meets.iter().all(Option::is_none);
            if through {
                c.again = false;
            }
            // A rasgueado: the next finger, the same way, as uneven
            // as the hand is (the same for every course it strums).
            if met && through && c.flicks > 0 && c.hold > 1 {
                c.flicks -= 1;
                let (early, soft) = (c.hand.sample(), c.hand.sample());
                let between = FLICK * rate * (1.0 + 2.0 * UNEVEN * early);
                c.force = 0.85 + 0.15 * soft.abs();
                meets_in(c, between.max(1.0) as u32, (lute.across * rate) as u32);
                c.again = true;
            } else if met && through && c.tremolo && c.hold > 1 {
                c.up = !c.up;
                let (early, soft) = (c.hand.sample(), c.hand.sample());
                let between = rate / TREMOLO * (1.0 + UNEVEN * early);
                c.force = (if c.up { UP_FORCE } else { 1.0 }) * (1.0 + UNEVEN * soft);
                meets_in(c, between.max(1.0) as u32, (ACROSS * rate) as u32);
                c.again = true;
            }
            // A slide: the finger on its way.
            c.looked += 1;
            let retune = c.looked >= RETUNE && c.slides > 0;
            if c.looked >= RETUNE {
                c.looked = 0;
            }
            let mut arrives = false;
            if retune {
                c.note += (c.to - c.note) / c.slides as f32;
                c.slides -= 1;
                // (The finger arrives: at an open string, it is off.)
                arrives = c.slides == 0;
                if arrives {
                    c.note = c.to;
                    c.stopped = (c.note - c.course.open).abs() > 0.02;
                }
            }
            // The note's end: a finger lifts off a stopped string (an
            // open one rings on), a tremolo's hand and a slide stop.
            let ends = c.hold == 1;
            c.hold = c.hold.saturating_sub(1);
            let lifts = ends && (c.stopped || c.muted);
            if ends {
                if c.again {
                    c.meets = [None; STRINGS];
                }
                c.ends();
            }
            if retune && !ends {
                self.tune(k, arrives);
            }
            let Some(c) = self.courses.get_mut(k) else {
                continue;
            };
            if lifts {
                for string in &mut c.strings {
                    string.damp(lute.lifted);
                }
            }
            // What the strings bring the bridge.
            let mut sum = 0.0;
            for string in c.strings.iter_mut().take(strings) {
                sum += string.arrive();
            }
            c.sent = sum;
            bridge += sum * c.gain;
        }
        // The bridge: what a course's strings bring it together it
        // takes, and gives each its share back turned over; and what
        // all the strings bring it moves every string that is run (so
        // one rings another that shares its partials, and gives up a
        // little of itself for it).
        let all = lute.sympathy * bridge;
        for c in self.courses.iter_mut().filter(|c| c.runs) {
            let strings = c.course.strings;
            for string in c.strings.iter_mut().take(strings) {
                string.leave(-c.gives * c.sent - all);
            }
        }
        self.stir = fallen(self.stir, 0.999).max(bridge.abs());
        // The nail's click: a moment of noise high in the band.
        let mut click = 0.0;
        if self.click > 1e-6 {
            let n = self.grain.sample() * self.click;
            self.band.0 += self.edges.0 * (n - self.band.0);
            self.band.1 += self.edges.1 * (n - self.band.0 - self.band.1);
            click = self.band.1;
            self.click *= self.click_falls;
        } else {
            (self.click, self.band) = (0.0, (0.0, 0.0));
        }
        // The plectrum lets go of a string it had pulled aside: the
        // bridge is let go with it, and the box knocks.
        let knock = lute.knock * knock * 0.02 * rate;
        // The body: its resonances, and the rest with its top off.
        self.top.0 = kept(self.top.0 + self.direct * (bridge - self.top.0));
        self.top.1 = kept(self.top.1 + self.direct * (self.top.0 - self.top.1));
        let moved = lute.direct * self.top.1 + self.body.run(bridge + knock) + click;
        // (What is steady in that is no sound: a box gives the air only
        // its motion's change.)
        self.steady = kept(self.steady + self.slow * (moved - self.steady));
        let said = moved - self.steady;
        if !said.is_finite() {
            (self.top, self.steady, self.stir) = ((0.0, 0.0), 0.0, 0.0);
            self.body.silence();
            return 0.0;
        }
        lute.gain * said
    }
}
crate::restore_copy!(Lute);
crate::restore_copy!(Pluck);
crate::restore_copy!(Course);
crate::restore_copy!(Neck);
