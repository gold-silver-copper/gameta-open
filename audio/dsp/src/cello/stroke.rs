//! What the bow (or a finger) does for a note.

/// The way a note is drawn, or plucked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bowing {
    /// A bow drawn for as long as the note lasts, then lifted.
    #[default]
    Long,
    /// A short detached stroke: the bow bites, moves a moment and stops
    /// on the string, however long the note is written.
    Staccato,
    /// The bow back and forth for as long as the note lasts, as fast as an
    /// arm goes ([`Bowing::turns`]). (Written stroke by stroke, each note
    /// one stroke, it keeps the song's time.)
    Tremolo,
    /// Plucked with a finger; no bow.
    Pizzicato,
    /// A long bow close to the bridge (sul ponticello): thin and glassy.
    Ponticello,
    /// A long bow over the fingerboard (sul tasto): soft and flute-like.
    Tasto,
    /// A long bow, the finger that stops the note sliding along the string
    /// until it sounds this many semitones higher (lower, below zero;
    /// [`Bowing::FAR`] at most, and never past the open string), in the
    /// time the note is written to last.
    Slide(i8),
}

/// How a bowing is drawn against a plain long bow: how far from the bridge,
/// how hard for that place and speed, how fast, and how much of the hair lies
/// on the string (times each).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawing {
    pub place: f32,
    pub weight: f32,
    pub speed: f32,
    pub flat: f32,
}

/// Strokes a second of a tremolo the arm plays by itself, but never more
/// than leave each stroke this many periods of its note (a low string
/// takes its time to speak: a double bass's tremolo is slower).
const TREMOLO: f32 = 13.0;
const PERIODS: f32 = 6.0;

impl Bowing {
    /// The furthest a slide goes, in semitones: an octave.
    pub const FAR: i8 = crate::FAR;

    pub fn drawing(self) -> Drawing {
        let (place, weight, speed, flat) = match self {
            Bowing::Long | Bowing::Slide(_) | Bowing::Pizzicato => (1.0, 1.0, 1.0, 1.0),
            Bowing::Staccato => (1.0, 1.15, 1.0, 1.0),
            // (Every stroke a new start: a bow pressed as a long one is
            // starts it flat.)
            Bowing::Tremolo => (1.0, 1.0, 0.7, 1.0),
            // (Half way to the bridge, pressed, on the edge of the hair: it is
            // the weight that sharpens the string's corner there. A light bow
            // is no brighter than a long one's. Where it lets go more than
            // once a period all the same, that is the glass in it, and no arm
            // mends it: [`Bowing::mended`].)
            // TODO: the glass itself is still missing on the small ones. By the
            // bridge the share over the fifth partial is 0.52 on a violin and
            // 0.72 on a viola, under a plain long bow's 0.55 and 0.76 (a
            // cello's is 0.79 over 0.38, a bass's 0.91 over 0.42): brighter
            // than over the board, but not than a plain bow.
            Bowing::Ponticello => (0.5, 1.2, 1.2, 0.5),
            // (Light, or a string out there lets go twice a period; and no further,
            // or its upper partials grow until it is no softer than by the bridge.)
            Bowing::Tasto => (1.2, 0.5, 0.75, 1.0),
        };
        Drawing {
            place,
            weight,
            speed,
            flat,
        }
    }

    /// Whether a player whose string lets go more than once a period brings it
    /// round ([`super::Feel`]).
    pub fn mended(self) -> bool {
        self != Bowing::Ponticello
    }

    /// How many strokes a second an arm draws of a tremolo on a note of
    /// `hz`.
    pub fn turns(hz: f32) -> f32 {
        TREMOLO.min(hz / PERIODS)
    }
}

/// A finger that pulls a string aside and lets it go, sample by sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pluck {
    /// Seconds since the finger met the string (over the whole of it once
    /// it is past).
    since: f32,
    /// How hard it pulls before it lets go (N).
    force: f32,
}

/// How long a finger takes to pull the string aside, and how long the
/// string takes to roll off its tip (seconds).
pub const PULLS: f32 = 0.012;
const ROLLS: f32 = 0.0004;

/// How hard a plucking finger pulls, `since` it met the string (seconds; a share of its
/// most), and none once the string is off it.
pub fn pulled(since: f32) -> Option<f32> {
    if since < PULLS {
        let s = since / PULLS;
        Some(s * s * (3.0 - 2.0 * s))
    } else if since < PULLS + ROLLS {
        let s = (since - PULLS) / ROLLS;
        Some(1.0 - s * s * (3.0 - 2.0 * s))
    } else {
        None
    }
}

impl Pluck {
    pub const NONE: Pluck = Pluck {
        since: 1.0,
        force: 0.0,
    };

    pub fn new(force: f32) -> Pluck {
        Pluck { since: 0.0, force }
    }

    /// Its pull now (N), `dt` seconds after the last.
    pub fn step(&mut self, dt: f32) -> f32 {
        let Some(held) = pulled(self.since) else {
            return 0.0;
        };
        self.since += dt;
        self.force * held
    }

    /// Whether the finger is still at the string.
    pub fn pulls(&self) -> bool {
        self.since < PULLS + ROLLS
    }
}

crate::restore_copy!(Bowing);
crate::restore_copy!(Pluck);
