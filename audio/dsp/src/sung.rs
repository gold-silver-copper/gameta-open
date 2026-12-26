//! Sung voices: a glottis on a vocal tract, and a choir of them.
//!
//! The tract is a tube from the folds to the lips whose width changes
//! along it: a row of short sections, a wave each way, and at every
//! joint between two sections part of each wave goes on and part turns
//! back, by the two widths (Kelly and Lochbaum). The folds' end is all
//! but shut; the lips are an open end, which turns long waves back and
//! lets the rest out, and what they let out is what is heard. The
//! tube's shape is the vowel: aah, ooh, eeh and oh are four rows of
//! widths, and going from one to another is the widths moving, so the
//! tube's resonances (the formants) glide as they do in a mouth. The
//! choir's own vowel is not held still: each singer's mouth drifts a
//! little of the way towards a neighbouring vowel and back, slowly (once
//! in three to six seconds), so over a phrase the formants move and no
//! harmonic sits on one for long. (A vowel asked by name is held as
//! asked.)
//!
//! Over the soft palate a side tube branches off to the nose (a third
//! of the way from the folds to the lips, as Pink Trombone has it:
//! Thapen 2017, MIT; the junction is the textbook one of three tubes,
//! J. O. Smith). A choir sings its vowels with the palate raised (shut:
//! nothing goes up the nose); for its soft pads it is open a little, as
//! for a hum: a little of every wave goes up the nose and out of the
//! nostrils, which takes a dip out of the spectrum (the nose's own
//! resonance against the mouth's) and gives the sound its nasal colour.
//!
//! The folds let the breath through in a pulse a period: they open,
//! shut faster than they opened, and stay shut for the rest of it. How
//! much of the period they are open and how sharply they shut go with
//! the effort (the pressure under them): sung softly they are open two
//! thirds of the period and close gently, and breath hisses through
//! while they are open (breathy, dull); sung hard they are open under
//! half of it and snap shut (pressed, bright). How often they open is
//! the singer's to set (the folds' tension): it is a phase that goes
//! round, not two masses on springs. What is modelled of the folds is
//! the flow they give, what the pressure does to it, and its noise.
//!
//! A note starts with breath: the pressure comes up through folds not
//! yet together, then they catch, over some hundredths of a second.
//! It ends with the folds parting and the breath running out. A note
//! sung legato has neither: the singers go on, the pitch glides and the
//! tract moves. Vibrato is the singer's: five to six times a second, a
//! quarter to a third of a semitone, once a note has been held a
//! while.
//!
//! A choir is singers. Each part (bass, tenor, alto, soprano; a section
//! of men for chant) has its range and its length of tract, and so
//! many singers, each with a tract a little longer or shorter and a
//! little differently shaped (so no two have quite the same formants),
//! a vibrato of its own, a few cents off, a moment late, drifting a
//! little: by its part and its number, always the same singer (only
//! the breath's hiss is the seed's).
//!
//! Who sings which note. A part is its singers, so many and always the
//! same, and they divide over the notes the part sings at once: three
//! on one note, two and one on two, one each on three; with a note for
//! every singer the part has no room for another. Notes struck in the
//! same sample are a chord, and who sings which is settled for all of
//! them at once. A note is begun by the part whose range holds it and
//! that sings the fewest notes (of those, the one it lies nearest the
//! middle of): by the part's singers who hold no note, and where every
//! one holds one, by those whom the notes with the most singers give
//! up. A note no part has, or none has room for, is not sung.
//!
//! A note glided to is sung by those who sang the note it follows, all
//! of them, for as long as their part has the note: nobody is left on
//! the old pitch and nothing begins. A note follows a note that is
//! ending as it begins (in its last moments, or over this very sample
//! or the one before: notes that touch in the score), if it is asked to
//! (legato) or the choir glides of itself (a chant); of several that
//! end, a chord follows a chord voice by voice, the lowest the lowest,
//! nobody crossing, each as near as that allows. With no note ending, a
//! note asked legato follows the nearest note that sounds. A note is
//! followed only once it has been heard, and not after a hush. On the
//! same pitch the folds part a moment and catch again; asked legato,
//! the line stays on the vowel it is on.
//!
//! A singer is one throat: given a new note while it still sounds (its
//! own note over and dying away, or leaving a note the others hold) it
//! goes straight to it, the folds parting a moment, and nothing of it
//! is cut off or begun from nothing. After a rest of any written
//! length a note is a new breath.
//!
//! Not in the model: consonants and words, a nasal consonant (a mouth
//! shut with the nose open), the folds as masses, the tract's walls
//! giving, the head and the room.

use crate::noise::White;
use crate::osc::sin_turns;
use crate::tube::{self, C, own, pole};

/// The most sections a tract has.
const MOST: usize = 40;
/// The rate a tract is run at, at the least (Hz): a section is the way
/// sound goes in a sample of it.
const INSIDE: f32 = 40_000.0;
/// Samples between two looks at where the tract's widths are going.
const LOOKS: u32 = 32;
/// The notes that may be struck in one sample: more are not sung.
const ASKED: usize = 32;
/// The most singers a part has.
const CROWD: usize = 8;
/// A note is ending in its last so long (s): one begun then by singers
/// who glide of themselves is glided to; begun before, it is a chord.
const ENDING: f32 = 0.08;
/// A note begun within so many samples after another's written end
/// touches it (a tick of the score rounded to samples: under a tick at
/// any tempo a band plays); later there is a written rest between them.
const TOUCH: u64 = 2;
/// How loud a bass's tract rings on "aah" ([`rings`]): every vowel on
/// every tract is evened to it.
const RINGS: f32 = 6.99;
/// What a wave keeps of itself a section (the walls take the rest).
const WALLS: f32 = 0.9985;
/// The most sections the nose has; how long it is against the tract
/// (folds to lips), and where along the tract it branches off.
const NOSE: usize = 28;
const NOSE_LONG: f32 = 0.64;
const VELUM: f32 = 0.39;
/// What a wave keeps of itself a section of the nose: its soft, wide
/// walls take more than the mouth's.
const NOSE_WALLS: f32 = 0.99;
/// The nose's widths (cm^2) from the palate to the nostrils: it widens
/// into its cavities and narrows to the nostrils.
const NOSE_AREAS: [f32; 8] = [0.6, 1.8, 2.8, 3.0, 2.6, 2.0, 1.6, 1.4];
/// How far a held vowel's mouth drifts towards its neighbour, at the
/// least and the most (a share of the way), and how often it goes there
/// and back (Hz), at the least and the most.
const DRIFTS: (f32, f32) = (0.12, 0.3);
const WANDERS: (f32, f32) = (0.17, 0.33);

/// A vowel: the tract's widths for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vowel {
    Aah,
    Ooh,
    Eeh,
    Oh,
}

impl Vowel {
    /// The tract's cross-section (cm^2) at ten places from the folds to
    /// the lips.
    fn areas(self) -> [f32; 10] {
        match self {
            Vowel::Aah => [0.5, 0.3, 0.3, 0.5, 1.2, 3.0, 5.5, 7.0, 6.5, 5.0],
            Vowel::Ooh => [0.5, 2.6, 4.2, 3.2, 1.0, 0.5, 1.6, 4.2, 3.0, 0.3],
            Vowel::Eeh => [0.5, 2.8, 5.0, 5.4, 3.8, 1.6, 0.8, 0.7, 1.2, 3.0],
            Vowel::Oh => [0.5, 0.9, 1.0, 0.8, 0.5, 0.9, 3.2, 5.6, 4.6, 0.6],
        }
    }

    fn at(self) -> usize {
        match self {
            Vowel::Aah => 0,
            Vowel::Ooh => 1,
            Vowel::Eeh => 2,
            Vowel::Oh => 3,
        }
    }

    /// The two vowels a mouth holding this one drifts towards: aah
    /// rounds to oh or opens to eeh, ooh opens to oh or aah, eeh to aah
    /// or oh, oh to aah or ooh.
    fn near(self) -> [Vowel; 2] {
        match self {
            Vowel::Aah => [Vowel::Oh, Vowel::Eeh],
            Vowel::Ooh => [Vowel::Oh, Vowel::Aah],
            Vowel::Eeh => [Vowel::Aah, Vowel::Oh],
            Vowel::Oh => [Vowel::Aah, Vowel::Ooh],
        }
    }
}

/// A part of a choir: a kind of voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// The lowest and the highest note it sings (MIDI).
    pub low: f32,
    pub top: f32,
    /// How long its singers' tracts are, folds to lips (m), with what
    /// the air just outside the lips adds to it.
    pub long: f32,
}

impl Part {
    /// (Down to the C under the bass staff, which a choir's low basses
    /// have.)
    pub const BASS: Part = Part {
        low: 36.0,
        top: 64.0,
        long: 0.195,
    };
    pub const TENOR: Part = Part {
        low: 48.0,
        top: 69.0,
        long: 0.185,
    };
    pub const ALTO: Part = Part {
        low: 55.0,
        top: 76.0,
        long: 0.168,
    };
    pub const SOPRANO: Part = Part {
        low: 60.0,
        top: 81.0,
        long: 0.157,
    };
    /// Men in unison (a chant's): a baritone's range.
    pub const MEN: Part = Part {
        low: 43.0,
        top: 65.0,
        long: 0.19,
    };
}

/// A choir: its parts, how many sing each, and how it sings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choir {
    pub(crate) parts: &'static [Part],
    /// Singers a part (read through [`Choir::singers`]).
    pub(crate) singers: usize,
    /// The vowel it sings unless told another.
    pub(crate) vowel: Vowel,
    /// The effort of its softest and its hardest note, 0 to 1.
    pub(crate) effort: (f32, f32),
    /// It sings legato of itself: a note that begins as another ends
    /// is glided to.
    pub(crate) glides: bool,
    /// How far the soft palate is open (cm^2): what of each wave goes
    /// up the nose.
    pub(crate) nose: f32,
    /// What a listener gets of it: the choir and the chant as loud, a
    /// note alone, as the voices of their names were before they were
    /// singers; the pads 5 dB under the choir (the old pads were 9
    /// under, and all but unheard played softly).
    pub(crate) gain: f32,
}

impl Choir {
    /// A choir of four parts on "aah".
    pub const CHOIR: Choir = Choir {
        parts: &[Part::BASS, Part::TENOR, Part::ALTO, Part::SOPRANO],
        singers: 3,
        vowel: Vowel::Aah,
        effort: (0.25, 0.9),
        glides: false,
        nose: 0.0,
        gain: 2.5,
    };
    /// The same choir sung softly on "ooh", for held chords.
    pub const PADS: Choir = Choir {
        parts: &[Part::BASS, Part::TENOR, Part::ALTO, Part::SOPRANO],
        singers: 3,
        vowel: Vowel::Ooh,
        effort: (0.15, 0.55),
        glides: false,
        nose: 0.08,
        gain: 1.14,
    };
    /// Men chanting in unison on "oh", note to note in one breath.
    pub const CHANT: Choir = Choir {
        parts: &[Part::MEN],
        singers: 3,
        vowel: Vowel::Oh,
        effort: (0.3, 0.8),
        glides: true,
        nose: 0.0,
        gain: 2.6,
    };

    /// A choir of its own (a book's vocal): its parts, singers a part,
    /// vowel, softest and hardest effort, whether it glides, how open
    /// its nose is (cm^2) and its gain, as the choirs above.
    pub const fn of(
        parts: &'static [Part],
        singers: usize,
        vowel: Vowel,
        effort: (f32, f32),
        glides: bool,
        nose: f32,
        gain: f32,
    ) -> Choir {
        Choir {
            parts,
            singers,
            vowel,
            effort,
            glides,
            nose,
            gain,
        }
    }

    pub fn parts(&self) -> &'static [Part] {
        self.parts
    }

    /// Singers a part: eight at the most; none, and nobody sings.
    pub fn singers(&self) -> usize {
        self.singers.min(CROWD)
    }

    /// The lowest and the highest note any of its parts sings (MIDI).
    pub fn range(&self) -> (f32, f32) {
        let low = self.parts.iter().map(|p| p.low).fold(f32::MAX, f32::min);
        let top = self.parts.iter().map(|p| p.top).fold(f32::MIN, f32::max);
        (low, top)
    }

    /// The part that sings a note (MIDI): of those whose range holds
    /// it, the one it is nearest the middle of. None: no part has it.
    pub fn part(&self, note: f32) -> Option<usize> {
        let has = |p: &&Part| (p.low..=p.top).contains(&note);
        let off = |p: &Part| (note - 0.5 * (p.low + p.top)).abs();
        let parts = self.parts.iter().enumerate().filter(|(_, p)| has(p));
        parts
            .min_by(|a, b| off(a.1).total_cmp(&off(b.1)))
            .map(|(k, _)| k)
    }
}

/// How a note is sung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sing {
    /// Begun with breath, held, let go.
    Note,
    /// Glided to from the note before, in the same breath: the pitch
    /// and the tract move, nothing begins. With nobody singing, a note.
    Legato,
    /// A short "ha", however long the note is written.
    Staccato,
    /// Begun softly and sung harder as it goes: at its loudest two
    /// thirds through.
    Swell,
    /// On this vowel.
    On(Vowel),
    /// Begun on "aah" and turned to "ooh" half way through.
    Turn,
}

/// One singer: folds and a tract.
#[derive(Clone)]
struct Singer {
    /// The waves towards the lips and back, a section each; the
    /// sections' widths, where they are going, and the joints' shares.
    out: [f32; MOST],
    back: [f32; MOST],
    wide: [f32; MOST],
    aim: [f32; MOST],
    to: [f32; MOST],
    then: [f32; MOST],
    turns: u64,
    joint: [f32; MOST],
    n: usize,
    looked: u32,
    /// The vowel the mouth drifts towards (its widths and its evening),
    /// how far it goes and how often (turns a look), and where in its
    /// drift it is.
    near: [f32; MOST],
    near_even: f32,
    drift_to: f32,
    wander: f32,
    wandered: f32,
    /// The nose: its waves up and down, its joints' shares, how many
    /// sections it has; the section of the tract it branches off at, how
    /// far the palate is open; the nostrils' low-pass.
    up: [f32; NOSE],
    down: [f32; NOSE],
    nose_joint: [f32; NOSE],
    nose_n: usize,
    velum_at: usize,
    velum: f32,
    nostrils: f32,
    /// The lips' low-pass, and what they last let out (two samples,
    /// for the rate outside).
    lips: f32,
    said: (f32, f32),
    /// The folds: where in their period, how often (Hz) and where that
    /// is going; the flow's own smoothing.
    phase: f32,
    hz: f32,
    to_hz: f32,
    tilt: f32,
    /// The breath under them and the effort it is going to; how far the
    /// folds have caught.
    press: f32,
    effort: f32,
    swells: bool,
    caught: f32,
    /// Its vibrato: turn, rate (turns a sample), depth (semitones) and
    /// where that is going, samples until it starts; its drift.
    vib: f32,
    vib_rate: f32,
    depth: f32,
    depth_to: f32,
    waits: u32,
    drift: (f32, f32),
    drifts: (f32, f32),
    drifted: f32,
    /// The flow's and the lips' low-passes, as they are now.
    corners: f32,
    lip: f32,
    gap: f32,
    hiss: f32,
    /// Its own: cents off, samples late, how fast its folds catch.
    off: f32,
    late: u32,
    catches: f32,
    /// Samples since its note began, those it lasts and has left.
    t: u64,
    long: u64,
    hold: u64,
    noise: White,
    level: f32,
    level_to: f32,
    follow: f32,
    /// What evens each vowel's loudness on its tract; the evening as
    /// it is now (it moves with the tract), where it is going, and
    /// where it goes when its note turns to its second vowel.
    evens: [f32; 4],
    even: f32,
    eased: f32,
    even_to: f32,
    turned: f32,
    /// The note it sings: which (none: 0), its pitch (MIDI) and how it
    /// was asked; on the choir's clock, when it began and its written
    /// end; whether it was let go before that (a hush).
    id: u64,
    note: f32,
    sing: Sing,
    vowel: Vowel,
    from: u64,
    until: u64,
    cut: bool,
    /// A note it was given this sample, to begin once all are given.
    next: Option<Asked>,
    /// The note's own pitch (a ratio) and vibrato depth (times its own).
    push: f32,
    deep: f32,
    /// Per-note occurrence ownership and expression (linear gain, tilt
    /// timbre, 1-pole tilt state, and last shaped vowel).
    owner: Option<u64>,
    gain: f32,
    timbre: f32,
    tilt_lp: f32,
    shaped: f32,
}

impl Singer {
    fn new() -> Singer {
        Singer {
            out: [0.0; MOST],
            back: [0.0; MOST],
            wide: [1.0; MOST],
            aim: [1.0; MOST],
            to: [1.0; MOST],
            then: [1.0; MOST],
            turns: u64::MAX,
            joint: [0.0; MOST],
            n: 8,
            looked: 0,
            near: [1.0; MOST],
            near_even: 1.0,
            drift_to: 0.0,
            wander: 0.0,
            wandered: 0.0,
            up: [0.0; NOSE],
            down: [0.0; NOSE],
            nose_joint: [0.0; NOSE],
            nose_n: 0,
            velum_at: 3,
            velum: 0.0,
            nostrils: 0.0,
            lips: 0.0,
            said: (0.0, 0.0),
            phase: 0.0,
            hz: 220.0,
            to_hz: 220.0,
            push: 1.0,
            deep: 1.0,
            tilt: 0.0,
            press: 0.0,
            effort: 0.5,
            swells: false,
            caught: 0.0,
            vib: 0.0,
            vib_rate: 0.0,
            depth: 0.0,
            depth_to: 0.0,
            waits: 0,
            drift: (0.0, 0.0),
            drifts: (0.2, 0.3),
            drifted: 0.0,
            corners: 0.2,
            lip: 0.4,
            gap: 0.3,
            hiss: 0.0,
            off: 0.0,
            late: 0,
            catches: 0.01,
            t: 0,
            long: 1,
            hold: 0,
            noise: White::new(1),
            level: 0.0,
            level_to: 0.0,
            follow: 0.0,
            evens: [1.0; 4],
            even: 1.0,
            eased: 1.0,
            even_to: 1.0,
            turned: 1.0,
            id: 0,
            note: 0.0,
            sing: Sing::Note,
            vowel: Vowel::Aah,
            from: 0,
            until: 0,
            cut: true,
            next: None,
            owner: None,
            gain: 1.0,
            timbre: 0.0,
            tilt_lp: 0.0,
            shaped: -1.0,
        }
    }

    /// Its nose, as long for its tract as a nose is, branching off over
    /// its palate, open `velum` (cm^2) wide; nothing in it yet.
    fn nose(&mut self, velum: f32) {
        self.velum = velum;
        self.nose_n = ((NOSE_LONG * self.n as f32).round() as usize).clamp(2, NOSE);
        let last = self.n.saturating_sub(1).max(1);
        self.velum_at = ((VELUM * self.n as f32).round() as usize).clamp(1, last);
        self.nose_joint = nose_joints(self.nose_n, velum);
        (self.up, self.down, self.nostrils) = ([0.0; NOSE], [0.0; NOSE], 0.0);
    }

    /// The joints' shares, from the widths as they are.
    fn joints(&mut self) {
        let n = self.n.clamp(2, MOST);
        let here = self.wide.iter().take(n);
        let next = self.wide.iter().skip(1);
        for (joint, (a, b)) in self.joint.iter_mut().zip(here.zip(next)) {
            *joint = (a - b) / (a + b).max(1e-6);
        }
    }

    /// One sample of the tract's own rate: what the lips let out.
    fn tick(&mut self, inside: f32) -> f32 {
        let n = self.n.clamp(2, MOST);
        // The widths move to where they are going (and half way through
        // a turned note, to the vowel it turns to).
        if self.t == self.turns {
            self.to = self.then;
            self.even_to = self.turned;
        }
        self.looked += 1;
        if self.looked >= LOOKS {
            self.looked = 0;
            // (What moves slowly is worked out here: the drift, and
            // how sharp the flow's corners are: the folds' closing
            // takes its own short time, shorter the harder they are
            // driven.)
            let slow = LOOKS as f32 / inside;
            self.drift.0 = (self.drift.0 + self.drifts.0 * slow).fract();
            self.drift.1 = (self.drift.1 + self.drifts.1 * slow).fract();
            self.drifted = 0.02 * (sin_turns(self.drift.0) + sin_turns(self.drift.1));
            let e = self.press.clamp(0.0, 1.0);
            self.corners = pole(inside, 1200.0 + 9000.0 * e * e);
            self.lip = pole(inside, 3500.0);
            self.gap = pole(inside, 1800.0);
            // (A mouth is a tenth of a second and more going from a
            // vowel to another, and sets off and arrives gently: the
            // widths go after an aim that goes after the vowel. A held
            // vowel drifts towards its neighbour and back.)
            self.wandered = (self.wandered + self.wander).fract();
            let drifted = self.drift_to * (0.5 - 0.5 * sin_turns(self.wandered + 0.25));
            let moves = 1.0 - (-(LOOKS as f32) / (0.03 * inside)).exp();
            let mut moved = false;
            let going = self.aim.iter_mut().zip(self.to.iter().zip(&self.near));
            for (wide, (aim, (to, near))) in self.wide.iter_mut().zip(going).take(n) {
                let to = to + (near - to) * drifted;
                moved |= (to - *wide).abs() > 1e-4;
                *aim += (to - *aim) * moves;
                *wide += (*aim - *wide) * moves;
            }
            // (The evening of the vowel's loudness goes with them.)
            let even_to = self.even_to * (self.near_even / self.even_to.max(1e-9)).powf(drifted);
            self.eased += (even_to - self.eased) * moves;
            self.even += (self.eased - self.even) * moves;
            if moved {
                self.joints();
            }
        }
        // The breath: up as the note begins (for a swell, by how far
        // through it is), out as it ends.
        let through = self.t as f32 / self.long.max(1) as f32;
        let effort = match self.swells {
            true => self.effort * (0.35 + 0.65 * (through / 0.67).min(1.0).powi(2)),
            false => self.effort,
        };
        let singing = self.hold > 0 && self.t >= u64::from(self.late);
        let to = if singing { effort } else { 0.0 };
        let speed = if singing {
            1.0 / (0.02 * inside)
        } else {
            1.0 / (0.09 * inside)
        };
        self.press += (to - self.press) * speed;
        // The folds catch once there is breath, and part as it ends.
        let together = if singing && self.press > 0.3 * effort {
            1.0
        } else {
            0.0
        };
        let catches = if singing {
            self.catches
        } else {
            1.0 / (0.03 * inside)
        };
        self.caught += (together - self.caught) * catches;
        // How often they open: the note, glided to; the singer's own
        // few cents; vibrato once the note has been held; a drift.
        self.hz += (self.to_hz - self.hz) * (1.0 / (0.03 * inside));
        self.level += (self.level_to - self.level) * (1.0 / (0.03 * inside));
        if self.waits > 0 {
            self.waits -= 1;
        } else {
            self.depth += (self.depth_to - self.depth) * (1.0 / (0.25 * inside));
        }
        self.vib = (self.vib + self.vib_rate).fract();
        // (The drift: two slow turns of the singer's own, a few cents.)
        let semitones =
            self.depth * self.deep * sin_turns(self.vib) + 0.01 * self.off + self.drifted;
        let hz = self.hz * self.push * (1.0 + 0.057_762 * semitones);
        self.phase += hz / inside;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        // The flow through the folds this instant: open for a share of
        // the period that is less the harder it is sung, opening over
        // most of that and shutting over the rest, the faster the
        // harder.
        let e = self.press.clamp(0.0, 1.0);
        let open = 0.72 - 0.32 * e;
        let shuts = open * (0.3 - 0.2 * e);
        let opens = open - shuts;
        let p = self.phase;
        let flow = if p < opens {
            0.5 - 0.5 * sin_turns(0.25 + 0.5 * p / opens)
        } else if p < open {
            sin_turns(0.25 + 0.25 * (p - opens) / shuts)
        } else {
            0.0
        };
        // (Folds not yet together let the breath through all the time.)
        let through_folds = self.caught * flow + (1.0 - self.caught) * 0.5;
        let hiss = self.noise.sample() * (0.003 + 0.035 * (1.0 - e) * (1.0 - e)) * through_folds;
        // (The corners are the pulse's, sharper the harder it is sung;
        // the hiss is made in the gap itself, and is as dull however
        // hard.)
        let pulse = self.press * through_folds * self.caught;
        self.tilt += self.corners * (pulse - self.tilt);
        self.hiss += self.gap * (self.press * hiss - self.hiss);
        let source = self.tilt + self.hiss;
        // The tract. The folds' end: all but shut, a little less while
        // they are open.
        let (first, last) = (
            self.back.first().copied().unwrap_or(0.0),
            self.out.get(n - 1).copied().unwrap_or(0.0),
        );
        let at_folds = 0.85 - 0.25 * through_folds;
        // The lips: long waves turn back upside down, the rest is let
        // out.
        self.lips += self.lip * (last - self.lips);
        let turned = -self.lips;
        // Every joint: of the two waves that meet at it, what goes on
        // and what turns back.
        let mut w = [0.0f32; MOST];
        let coming = self.back.iter().skip(1);
        let meets = self.out.iter().zip(coming).zip(&self.joint).take(n - 1);
        for (w, ((out, back), joint)) in w.iter_mut().zip(meets) {
            *w = joint * (out - back);
        }
        // Over the soft palate the nose branches off: there three tubes
        // meet, and the pressure where they meet is their arriving
        // waves, each as much as its tube is wide.
        let nose = self.nose_n.clamp(0, NOSE);
        let mut breathed = 0.0;
        if self.velum > 1e-4 && nose >= 2 {
            let k = self.velum_at.clamp(1, n - 1) - 1;
            let at = |x: &[f32], i: usize| x.get(i).copied().unwrap_or(0.0);
            let (a, b, c) = (at(&self.out, k), at(&self.back, k + 1), at(&self.down, 0));
            let (wa, wb) = (at(&self.wide, k), at(&self.wide, k + 1));
            let all = (wa + wb + self.velum).max(1e-6);
            let met = 2.0 * (wa * a + wb * b + self.velum * c) / all;
            if let Some(w) = w.get_mut(k) {
                *w = met - a - b;
            }
            // The nose: a tube of its own, out of the nostrils.
            let mut wn = [0.0f32; NOSE];
            let coming = self.down.iter().skip(1);
            let meets = self
                .up
                .iter()
                .zip(coming)
                .zip(&self.nose_joint)
                .take(nose - 1);
            for (w, ((up, down), joint)) in wn.iter_mut().zip(meets) {
                *w = joint * (up - down);
            }
            let top = at(&self.up, nose - 1);
            self.nostrils += self.lip * (top - self.nostrils);
            self.up.copy_within(0..nose - 1, 1);
            self.down.copy_within(1..nose, 0);
            for (up, w) in self.up.iter_mut().skip(1).zip(&wn).take(nose - 1) {
                *up = (*up + w) * NOSE_WALLS;
            }
            for (down, w) in self.down.iter_mut().zip(&wn).take(nose - 1) {
                *down = (*down + w) * NOSE_WALLS;
            }
            if let Some(slot) = self.up.first_mut() {
                *slot = met - c;
            }
            if let Some(slot) = self.down.get_mut(nose - 1) {
                *slot = -self.nostrils;
            }
            breathed = top - self.nostrils;
        }
        self.out.copy_within(0..n - 1, 1);
        self.back.copy_within(1..n, 0);
        for (out, w) in self.out.iter_mut().skip(1).zip(&w).take(n - 1) {
            *out = (*out + w) * WALLS;
        }
        for (back, w) in self.back.iter_mut().zip(&w).take(n - 1) {
            *back = (*back + w) * WALLS;
        }
        if let Some(slot) = self.out.first_mut() {
            *slot = source + at_folds * first;
        }
        if let Some(slot) = self.back.get_mut(n - 1) {
            *slot = turned;
        }
        let said = last + turned + breathed;
        if !(said.is_finite() && source.is_finite() && self.press.is_finite()) {
            self.out = [0.0; MOST];
            self.back = [0.0; MOST];
            (self.up, self.down, self.nostrils) = ([0.0; NOSE], [0.0; NOSE], 0.0);
            (self.lips, self.tilt, self.press, self.caught) = (0.0, 0.0, 0.0, 0.0);
            self.hiss = 0.0;
            return 0.0;
        }
        self.hold = self.hold.saturating_sub(1);
        self.t += 1;
        self.follow = said.abs().max(self.follow * 0.9995);
        self.level * self.even * said
    }

    fn sounds(&self) -> bool {
        self.hold > 0 || self.follow > 1e-5 || self.press > 1e-3
    }
}

/// A note asked for.
#[derive(Clone, Copy)]
struct Asked {
    sing: Sing,
    /// Its pitch (MIDI and Hz).
    note: f32,
    hz: f32,
    effort: f32,
    /// How long it lasts: in samples, and in samples of the tract's
    /// rate.
    frames: u64,
    hold: u64,
    /// The gesture's length (a turn turns halfway through it, a swell
    /// rises over it) and how far into it the note begins (a note entered
    /// late), in samples of the tract's rate.
    long: u64,
    age: u64,
    vowel: Vowel,
    then: Option<Vowel>,
    /// What a listener gets of a singer of it, before its vowel's
    /// evening.
    level: f32,
    owner: Option<u64>,
    gain: f32,
    timbre: f32,
    push: f32,
    deep: f32,
    shape: f32,
}

/// A singer's tract for `vowel`: so many sections, each as wide as the
/// vowel is there, a little its own (`at`: its part and its number).
fn tract(inside: f32, part: &Part, at: (usize, usize), vowel: Vowel) -> (usize, [f32; MOST]) {
    let (p, j) = (at.0 as u32, at.1 as u32);
    let long = part.long * (1.0 + 0.06 * (2.0 * own(p, j, 1) - 1.0));
    let n = ((long * inside / C).round() as usize).clamp(4, MOST);
    let areas = vowel.areas();
    let mut wide = [1.0f32; MOST];
    for (k, wide) in wide.iter_mut().take(n).enumerate() {
        let x = (k as f32 + 0.5) / n as f32 * (areas.len() - 1) as f32;
        let (whole, part) = (x as usize, x.fract());
        let here = areas.get(whole).copied().unwrap_or(1.0);
        let next = areas.get(whole + 1).copied().unwrap_or(here);
        let bend = 1.0 + 0.16 * (own(p, j, 10 + whole as u32) - 0.5);
        *wide = (here + (next - here) * part) * bend;
    }
    (n, wide)
}

/// How loud a tract shaped `wide` rings to the folds' pulses: what its
/// lips let out of one tap at its folds, as far as a pulse's own
/// strength lies (which falls away over some 600 Hz), root mean square
/// over a twentieth of a second. A closed vowel's tract rings several
/// times as loud as an open one's; a singer sings them as loud as each
/// other, and is evened by this.
fn rings(inside: f32, n: usize, wide: [f32; MOST], velum: f32) -> f32 {
    let mut s = Singer::new();
    (s.n, s.wide, s.to, s.then, s.near) = (n, wide, wide, wide, wide);
    s.aim = wide;
    s.nose(velum);
    (s.level, s.level_to) = (1.0, 1.0);
    s.joints();
    if let Some(first) = s.out.first_mut() {
        *first = 1.0;
    }
    let falls = pole(inside, 600.0);
    let (mut a, mut b, mut sum) = (0.0f32, 0.0f32, 0.0f32);
    let len = (0.05 * inside) as usize;
    for _ in 0..len {
        a += falls * (s.tick(inside) - a);
        b += falls * (a - b);
        sum += b * b;
    }
    // (One tap is so much less of a pulse the more samples a second.)
    (sum / len.max(1) as f32).sqrt() * inside
}

/// The shares of the nose's joints, for `n` sections from a palate open
/// `velum` (cm^2) wide to the nostrils ([`NOSE_AREAS`]).
fn nose_joints(n: usize, velum: f32) -> [f32; NOSE] {
    let wide = |k: usize| {
        if k == 0 {
            return velum.max(1e-4);
        }
        let x = k as f32 / n.max(2) as f32 * (NOSE_AREAS.len() - 1) as f32;
        let (whole, part) = (x as usize, x.fract());
        let here = NOSE_AREAS.get(whole).copied().unwrap_or(1.4);
        let next = NOSE_AREAS.get(whole + 1).copied().unwrap_or(here);
        here + (next - here) * part
    };
    let mut joints = [0.0f32; NOSE];
    for (k, joint) in joints.iter_mut().enumerate().take(n.saturating_sub(1)) {
        let (a, b) = (wide(k), wide(k + 1));
        *joint = (a - b) / (a + b).max(1e-6);
    }
    joints
}

/// What a note asks of a singer, begun or glided to: where its tract
/// and its folds are to go, and for how long.
fn asks(s: &mut Singer, asked: &Asked, inside: f32, part: &Part, at: (usize, usize)) {
    let wide = tract(inside, part, at, asked.vowel).1;
    let then = asked.then.map(|v| tract(inside, part, at, v).1);
    s.to = wide;
    s.then = then.unwrap_or(wide);
    s.to_hz = asked.hz;
    s.effort = asked.effort;
    s.swells = asked.sing == Sing::Swell;
    (s.long, s.hold, s.t) = (asked.long, asked.hold, 0);
    s.turns = match then {
        Some(_) => asked.long / 2,
        None => u64::MAX,
    };
    let evens = |v: Vowel| s.evens.get(v.at()).copied().unwrap_or(1.0);
    // (The vowel the mouth drifts towards, the singer's own of the two
    // beside it; none for a vowel asked by name, one that turns, or a
    // short "ha".)
    let (p, j) = (at.0 as u32, at.1 as u32);
    let [one, other] = asked.vowel.near();
    let near = if own(p, j, 42) < 0.5 { one } else { other };
    s.near = tract(inside, part, at, near).1;
    s.near_even = evens(near);
    s.drift_to = match (then, asked.sing) {
        (Some(_), _) | (_, Sing::Staccato | Sing::On(_)) => 0.0,
        _ => DRIFTS.0 + (DRIFTS.1 - DRIFTS.0) * own(p, j, 43),
    };
    s.level_to = asked.level;
    s.even_to = evens(asked.vowel);
    s.turned = evens(asked.then.unwrap_or(asked.vowel));
    (s.note, s.sing) = (asked.note, asked.sing);
    s.vowel = asked.then.unwrap_or(asked.vowel);
    s.owner = asked.owner;
    s.gain = asked.gain;
    s.timbre = asked.timbre;
    if asked.owner.is_some() {
        s.push = asked.push;
        s.deep = asked.deep;
        s.shaped = -1.0;
        if asked.shape >= 0.0 {
            shape_singer(s, inside, part, at, asked.shape);
        }
    }
}

fn shape_singer(s: &mut Singer, inside: f32, part: &Part, at: (usize, usize), vowel: f32) {
    let vowel = if vowel.is_finite() {
        vowel.clamp(-1.0, 3.0)
    } else {
        -1.0
    };
    if vowel.to_bits() == s.shaped.to_bits() {
        return;
    }
    let was = s.shaped;
    s.shaped = vowel;
    if vowel < 0.0 && (was.is_nan() || was < 0.0) {
        return;
    }
    const ORDER: [Vowel; 4] = [Vowel::Aah, Vowel::Oh, Vowel::Ooh, Vowel::Eeh];
    let evens = |v: Vowel| s.evens.get(v.at()).copied().unwrap_or(1.0);
    if vowel < 0.0 {
        s.to = tract(inside, part, at, s.vowel).1;
        s.even_to = evens(s.vowel);
    } else {
        let low = (vowel.floor() as usize).min(2);
        let (Some(a), Some(b)) = (ORDER.get(low).copied(), ORDER.get(low + 1).copied()) else {
            return;
        };
        let t = (vowel - low as f32).clamp(0.0, 1.0);
        let (ta, tb) = (tract(inside, part, at, a).1, tract(inside, part, at, b).1);
        for ((to, x), y) in s.to.iter_mut().zip(ta).zip(tb) {
            *to = x + (y - x) * t;
        }
        s.even_to = evens(a) + (evens(b) - evens(a)) * t;
    }
    s.then = s.to;
    s.turns = u64::MAX;
}

/// A note entered `asked.age` into its gesture (a seek into it): the
/// singer is where it would be by then, singing, with no attack: breath
/// up, folds together, vibrato grown, a turn taken if its moment is past.
fn enters(s: &mut Singer, asked: &Asked) {
    s.t = asked.age;
    if s.turns != u64::MAX && asked.age >= s.turns {
        s.to = s.then;
        s.aim = s.then;
        s.turns = u64::MAX;
    }
    let through = s.t as f32 / s.long.max(1) as f32;
    s.press = match s.swells {
        true => s.effort * (0.35 + 0.65 * (through / 0.67).min(1.0).powi(2)),
        false => s.effort,
    };
    (s.caught, s.late, s.waits) = (1.0, 0, 0);
    (s.hz, s.level, s.depth) = (s.to_hz, s.level_to, s.depth_to);
    s.joints();
}

/// The folds part a moment before they catch again (a note sung again,
/// or a new one by a singer that still sounds): so many samples, the
/// singer's own.
fn parts_for(inside: f32, at: (usize, usize)) -> u32 {
    ((0.03 + 0.02 * own(at.0 as u32, at.1 as u32, 4)) * inside) as u32
}

/// A singer begins a note, as itself (`at`: its part and its number
/// among the part's `crowd`): from silence with breath; still sounding,
/// it goes straight to the note, the folds parting a moment.
fn begins(
    s: &mut Singer,
    asked: &Asked,
    inside: f32,
    (part, nose): (&Part, f32),
    at: (usize, usize),
    crowd: usize,
) {
    let sounds = s.follow > 1e-5 || s.press > 1e-3;
    asks(s, asked, inside, part, at);
    let (p, j) = (at.0 as u32, at.1 as u32);
    s.hz = asked.hz;
    (s.depth, s.depth_to) = (0.0, 0.25 + 0.08 * own(p, j, 8));
    s.waits = ((0.2 + 0.15 * own(p, j, 9)) * inside) as u32;
    if sounds {
        s.late = parts_for(inside, at);
        return;
    }
    (s.n, s.wide, s.looked) = (tract(inside, part, at, asked.vowel).0, s.to, LOOKS);
    s.aim = s.to;
    s.joints();
    s.out = [0.0; MOST];
    s.back = [0.0; MOST];
    (s.lips, s.tilt, s.press, s.caught, s.follow) = (0.0, 0.0, 0.0, 0.0, 0.0);
    (s.hiss, s.said) = (0.0, (0.0, 0.0));
    s.phase = own(p, j, 2);
    s.off = 16.0 * (own(p, j, 3) - 0.5);
    // (A moment late, each its own: ten to forty-five milliseconds,
    // so a part comes in as singers, not as one.)
    s.late = ((0.01 + 0.035 * own(p, j, 4)) * inside) as u32;
    s.catches = 1.0 / ((0.03 + 0.04 * own(p, j, 5)) * inside);
    // (Its vibrato's rate: the part's singers are spread over 4.8 to
    // 6.2 a second, no two near each other, each by its own make.)
    let crowd = crowd.max(1) as f32;
    let turn = own(p, 0, 6) * crowd + 0.6 * own(p, j + 1, 6);
    s.vib_rate = (4.8 + 1.4 * (j as f32 + turn).rem_euclid(crowd) / crowd) / inside;
    // (Its mouth's drift starts on the vowel, at a pace of its own.)
    let wanders = WANDERS.0 + (WANDERS.1 - WANDERS.0) * own(p, j, 44);
    (s.wander, s.wandered) = (wanders * LOOKS as f32 / inside, 0.0);
    // (Its nose, as long for its tract as a nose is, branching off over
    // its palate, which is open as wide as its choir's.)
    s.nose(nose * (0.7 + 0.6 * own(p, j, 41)));
    s.vib = own(p, j, 7);
    s.drift = (own(p, j, 30), own(p, j, 31));
    s.drifts = (0.17 + 0.1 * own(p, j, 32), 0.31 + 0.15 * own(p, j, 33));
    (s.level, s.even, s.eased) = (s.level_to, s.even_to, s.even_to);
    if asked.age > 0 {
        enters(s, asked);
    }
}

/// A choir singing: its singers, each with folds and a tract of its
/// own. Mono; nothing allocates after [`Singers::new`].
#[derive(Clone)]
pub struct Singers {
    choir: Choir,
    rate: f32,
    /// The tract's rate inside is the rate over this.
    over: u32,
    step: u32,
    /// The singers: `count` a part, part by part.
    singers: Vec<Singer>,
    count: usize,
    /// Samples run, and the notes given so far.
    now: u64,
    ids: u64,
    /// The vowel [`Singers::shape`] last sang the held notes on (under 0:
    /// their own; no number: not yet, for a note just asked).
    shaped: f32,
    /// The notes struck this sample, not yet given their singers.
    asked: [Option<Asked>; ASKED],
    waiting: usize,
    hand: usize,
    steals: u32,
    tilt_a: f32,
}

/// A note that sounds, as those who settle the next ones see it.
#[derive(Clone, Copy)]
struct Sounds {
    id: u64,
    note: f32,
    part: usize,
}

impl Singers {
    pub fn new(rate: f32, choir: Choir, seed: u32) -> Singers {
        let rate = tube::rate(rate);
        let over = ((rate / INSIDE).floor() as u32).max(1);
        let inside = rate / over as f32;
        let count = choir.singers();
        let all = choir.parts.len() * count;
        let mut singers: Vec<Singer> = (0..all).map(|_| Singer::new()).collect();
        for (k, singer) in singers.iter_mut().enumerate() {
            singer.noise = White::new(seed ^ (k as u32).wrapping_mul(7919).wrapping_add(13));
            // (Each vowel as loud as "aah" on a bass's tract rings: the
            // choirs' own gains are set against that.)
            let at = (k / count.max(1), k % count.max(1));
            let Some(part) = choir.parts.get(at.0) else {
                continue;
            };
            for vowel in [Vowel::Aah, Vowel::Ooh, Vowel::Eeh, Vowel::Oh] {
                let (n, wide) = tract(inside, part, at, vowel);
                let velum = choir.nose * (0.7 + 0.6 * own(at.0 as u32, at.1 as u32, 41));
                if let Some(evens) = singer.evens.get_mut(vowel.at()) {
                    *evens = RINGS / rings(inside, n, wide, velum).max(1e-9);
                }
            }
        }
        Singers {
            choir,
            rate,
            over,
            step: 0,
            singers,
            count,
            now: 0,
            ids: 0,
            shaped: -1.0,
            asked: [None; ASKED],
            waiting: 0,
            hand: usize::MAX,
            steals: 0,
            tilt_a: 1.0 - (-std::f32::consts::TAU * 1_500.0 / rate).exp(),
        }
    }

    pub fn choir(&self) -> &Choir {
        &self.choir
    }

    /// How the tract of singer `singer` of part `part` rings on
    /// `vowel`, with nothing sung: what its lips let out of one tap at
    /// its folds, `len` samples at its own rate (which is given too).
    #[cfg(test)]
    pub(crate) fn rings(
        &self,
        part: usize,
        singer: usize,
        vowel: Vowel,
        len: usize,
    ) -> (f32, Vec<f32>) {
        let inside = self.rate / self.over as f32;
        let mut s = Singer::new();
        let (n, wide) = tract(inside, &self.choir.parts[part], (part, singer), vowel);
        (s.n, s.wide, s.to, s.then, s.near) = (n, wide, wide, wide, wide);
        s.aim = wide;
        (s.level, s.level_to) = (1.0, 1.0);
        s.joints();
        s.out[0] = 1.0;
        (inside, (0..len).map(|_| s.tick(inside)).collect())
    }

    /// The pitch (MIDI, as it is now) and the level of every singer
    /// that sings, note by note (in the order of each note's first
    /// singer).
    #[cfg(test)]
    pub(crate) fn sung(&self) -> Vec<Vec<(f32, f32)>> {
        let pitch = |s: &Singer| (69.0 + 12.0 * (s.hz / 440.0).log2(), s.level * s.press);
        let mut ids: Vec<u64> = Vec::new();
        for s in self.singers.iter().filter(|s| s.hold > 0) {
            if !ids.contains(&s.id) {
                ids.push(s.id);
            }
        }
        let of = |id: u64| {
            self.singers
                .iter()
                .filter(move |s| s.hold > 0 && s.id == id)
        };
        ids.iter().map(|id| of(*id).map(pitch).collect()).collect()
    }

    /// The pitch each singer's folds are at (none: it sings nothing),
    /// singer by singer.
    #[cfg(test)]
    pub(crate) fn each(&self) -> Vec<Option<f32>> {
        let pitch = |s: &Singer| (s.hold > 0).then(|| 69.0 + 12.0 * (s.hz / 440.0).log2());
        self.singers.iter().map(pitch).collect()
    }

    /// Where every singer's pitch is going (MIDI), singing or not.
    #[cfg(test)]
    pub(crate) fn pitches(&self) -> Vec<f32> {
        let note = |s: &Singer| 69.0 + 12.0 * (s.to_hz / 440.0).log2();
        self.singers.iter().map(note).collect()
    }

    /// Only singer `j` of every part is heard from now on.
    #[cfg(test)]
    pub(crate) fn only(&mut self, j: usize) {
        let count = self.count.max(1);
        for (k, s) in self.singers.iter_mut().enumerate() {
            if k % count != j {
                (s.level, s.level_to) = (0.0, 0.0);
            }
        }
    }

    /// A note at `hz` (none that no part of the choir has), `vel` 0..1,
    /// lasting `hold` samples, sung as `sing` says. Who sings it is
    /// settled with the other notes of this sample, as the next is run.
    pub fn play(&mut self, sing: Sing, hz: f32, vel: f32, hold: u64) {
        self.play_from(sing, hz, vel, hold, 0, 0);
    }

    /// [`Singers::play`] with the gate and the gesture apart: held `hold`
    /// samples (or until [`Singers::let_go`]), its gesture written `span`
    /// long (0: the hold), entered `age` samples into it (0: from its
    /// start).
    pub fn play_from(&mut self, sing: Sing, hz: f32, vel: f32, hold: u64, span: u64, age: u64) {
        self.play_owned(
            sing,
            hz,
            vel,
            (hold, span, age),
            None,
            (1.0, 0.0, 0.0, 1.0, -1.0),
        );
    }

    /// [`Singers::play_from`] with a note occurrence owner and initial
    /// expression `(gain, timbre, pitch_semitones, vibrato, vowel)`.
    pub fn play_owned(
        &mut self,
        sing: Sing,
        hz: f32,
        vel: f32,
        (hold, span, age): (u64, u64, u64),
        owner: Option<u64>,
        (gain, timbre, pitch_semi, vibrato, shape): (f32, f32, f32, f32, f32),
    ) {
        // (A new note takes the shaped vowel too, at the next shape.)
        self.shaped = f32::NAN;
        let note = 69.0 + 12.0 * (hz / 440.0).log2();
        if self.choir.part(note).is_none() || !hz.is_finite() || self.count == 0 {
            return;
        }
        let (choir, rate) = (self.choir, self.rate);
        let vel = crate::unit(vel);
        let frames = match sing {
            Sing::Staccato => hold.min((0.12 * rate) as u64),
            _ => hold,
        }
        .max(1);
        let (vowel, then) = match sing {
            Sing::On(vowel) => (vowel, None),
            Sing::Turn => (Vowel::Aah, Some(Vowel::Ooh)),
            _ => (choir.vowel, None),
        };
        let p = if pitch_semi.is_finite() {
            pitch_semi.clamp(-12.0, 12.0)
        } else {
            0.0
        };
        let push = if p == 0.0 { 1.0 } else { 2f32.powf(p / 12.0) };
        let asked = Asked {
            sing,
            note,
            hz,
            effort: choir.effort.0 + (choir.effort.1 - choir.effort.0) * vel,
            frames,
            hold: (frames / u64::from(self.over).max(1)).max(1),
            long: (if span > 0 { span } else { frames } / u64::from(self.over).max(1)).max(1),
            age: age / u64::from(self.over).max(1),
            vowel,
            then,
            // What a listener gets of a singer: the lips let out more
            // of a high note than of a low one, and a low voice sings
            // as loud as a high one (found by measuring the parts'
            // notes). A note's loudness is that of those who sing it.
            level: choir.gain / (self.count as f32).sqrt() * (220.0 / hz).powf(0.8),
            owner,
            gain: if gain.is_finite() {
                gain.clamp(0.0, 16.0)
            } else {
                1.0
            },
            timbre: if timbre.is_finite() {
                timbre.clamp(-1.0, 1.0)
            } else {
                0.0
            },
            push,
            deep: if vibrato.is_finite() {
                vibrato.clamp(0.0, 4.0)
            } else {
                1.0
            },
            shape: if shape.is_finite() {
                shape.clamp(-1.0, 3.0)
            } else {
                -1.0
            },
        };
        if let Some(slot) = self.asked.get_mut(self.waiting) {
            *slot = Some(asked);
            self.waiting += 1;
        }
    }

    /// Limits how many simultaneous owned notes the choir may hold before
    /// stealing the oldest held note (counted in [`Singers::steals`]).
    pub fn hand(&mut self, notes: usize) {
        self.hand = notes.max(1);
    }

    /// Steals counted since the last call.
    pub fn steals(&mut self) -> u32 {
        std::mem::take(&mut self.steals)
    }

    /// Releases the note owned by `owner`: its singers breathe out while
    /// other held notes keep singing. This is the note's written end, not a
    /// hush: a note begun on it can be glided to. Returns true if found.
    pub fn release_note(&mut self, owner: u64) -> bool {
        let mut found = false;
        let now = self.now;
        for s in &mut self.singers {
            if s.owner == Some(owner) {
                s.owner = None;
                s.until = now;
                s.hold = 0;
                found = true;
            }
        }
        for a in self.asked.iter_mut().flatten() {
            if a.owner == Some(owner) {
                a.owner = None;
                a.hold = 1;
                found = true;
            }
        }
        found
    }

    /// Per-note expression for the singers owned by `owner`: pitch offset
    /// in semitones, linear gain, tilt timbre, vibrato depth multiplier,
    /// and vowel shape (-1..3).
    pub fn express_owner(
        &mut self,
        owner: u64,
        pitch_semi: f32,
        gain: f32,
        timbre: f32,
        vibrato: f32,
        vowel: f32,
    ) {
        let p = if pitch_semi.is_finite() {
            pitch_semi.clamp(-12.0, 12.0)
        } else {
            0.0
        };
        let push = if p == 0.0 { 1.0 } else { 2f32.powf(p / 12.0) };
        let gain = if gain.is_finite() {
            gain.clamp(0.0, 16.0)
        } else {
            1.0
        };
        let timbre = if timbre.is_finite() {
            timbre.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let deep = if vibrato.is_finite() {
            vibrato.clamp(0.0, 4.0)
        } else {
            1.0
        };
        let shape = if vowel.is_finite() {
            vowel.clamp(-1.0, 3.0)
        } else {
            -1.0
        };
        for a in self.asked.iter_mut().flatten() {
            if a.owner == Some(owner) {
                a.push = push;
                a.gain = gain;
                a.timbre = timbre;
                a.deep = deep;
                a.shape = shape;
            }
        }
        let (choir, count) = (self.choir, self.count.max(1));
        let inside = self.rate / self.over as f32;
        for (k, s) in self.singers.iter_mut().enumerate() {
            if s.owner != Some(owner) {
                continue;
            }
            s.push = push;
            s.gain = gain;
            s.timbre = timbre;
            s.deep = deep;
            let at = (k / count, k % count);
            if let Some(part) = choir.parts.get(at.0) {
                shape_singer(s, inside, part, at, shape);
            }
        }
    }

    /// Calls `f` for each distinct currently held owner and applies the
    /// returned `(pitch_semi, gain, timbre, vibrato, vowel)`.
    pub fn express_held(&mut self, mut f: impl FnMut(u64) -> (f32, f32, f32, f32, f32)) {
        for i in 0..self.singers.len() {
            let Some(owner) = self.singers.get(i).and_then(|s| s.owner) else {
                continue;
            };
            if self
                .singers
                .get(..i)
                .is_some_and(|pre| pre.iter().any(|s| s.owner == Some(owner)))
            {
                continue;
            }
            let (p, g, t, v, w) = f(owner);
            self.express_owner(owner, p, g, t, v, w);
        }
    }

    /// Whether every singer is silent and no note is waiting.
    pub fn quiet(&self) -> bool {
        self.waiting == 0 && !self.singers.iter().any(Singer::sounds)
    }

    /// The notes that sound and that `which` holds of, lowest first:
    /// how many, and they.
    fn sounding(&self, which: impl Fn(&Singer) -> bool) -> (usize, [Sounds; ASKED]) {
        let none = Sounds {
            id: 0,
            note: 0.0,
            part: 0,
        };
        let (mut len, mut all) = (0, [none; ASKED]);
        let count = self.count.max(1);
        for (k, s) in self.singers.iter().enumerate() {
            let known = all.iter().take(len).any(|n| n.id == s.id);
            if s.id == 0 || known || !which(s) {
                continue;
            }
            if let Some(slot) = all.get_mut(len) {
                *slot = Sounds {
                    id: s.id,
                    note: s.note,
                    part: k / count,
                };
                len += 1;
            }
        }
        if let Some(found) = all.get_mut(..len) {
            found.sort_unstable_by(|a, b| a.note.total_cmp(&b.note));
        }
        (len, all)
    }

    /// Those who sing note `id` go on to `asked`, glided to.
    fn follow(&mut self, id: u64, asked: &Asked) {
        let (choir, now, count) = (self.choir, self.now, self.count.max(1));
        let inside = self.rate / self.over as f32;
        self.ids += 1;
        for (k, s) in self.singers.iter_mut().enumerate() {
            let at = (k / count, k % count);
            let Some(part) = choir.parts.get(at.0).filter(|_| s.id == id) else {
                continue;
            };
            // (The same pitch again: the breath lets up and the folds
            // part a moment, each singer's own, and catch again.)
            let again = (s.note - asked.note).abs() < 0.05;
            // (Asked legato and no vowel, it stays on the vowel it is
            // on.)
            let vowel = match asked.sing {
                Sing::Legato => s.vowel,
                _ => asked.vowel,
            };
            let asked = &Asked { vowel, ..*asked };
            asks(s, asked, inside, part, at);
            s.late = if again { parts_for(inside, at) } else { 0 };
            (s.id, s.from, s.cut) = (self.ids, now, false);
            s.until = now.saturating_add(asked.frames);
        }
    }

    /// The notes struck this sample are given their singers.
    fn settle(&mut self) {
        let (choir, now, count) = (self.choir, self.now, self.count.max(1));
        let inside = self.rate / self.over as f32;
        let mut asked = self.asked;
        let waiting = self.waiting.min(ASKED);
        (self.asked, self.waiting) = ([None; ASKED], 0);
        let Some(notes) = asked.get_mut(..waiting) else {
            return;
        };
        let pitch = |a: &Option<Asked>| a.map_or(0.0, |a| a.note);
        notes.sort_unstable_by(|a, b| pitch(a).total_cmp(&pitch(b)));
        // Those glided to, and the notes that end as they begin and
        // have been heard: lowest to lowest, nobody crossing, each as
        // near as that allows (the least way in all, a note with nobody
        // to follow counting as two octaves).
        let ending = (ENDING * self.rate) as u64;
        let heard = |s: &Singer| !s.cut && s.from < now && s.caught > 0.5;
        let ends = |s: &Singer| {
            heard(s)
                && s.until <= now.saturating_add(ending)
                && now <= s.until.saturating_add(TOUCH)
        };
        let (enders, ended) = self.sounding(ends);
        let glides =
            |a: &Asked| a.sing == Sing::Legato || (choir.glides && a.sing != Sing::Staccato);
        let has = |part: usize, note: f32| {
            let part = choir.parts.get(part);
            part.is_some_and(|p| (p.low..=p.top).contains(&note))
        };
        const ALONE: f32 = 24.0;
        let mut way = [[0.0f32; ASKED + 1]; ASKED + 1];
        for i in 1..=waiting {
            for j in 0..=enders {
                let (Some(Some(a)), end) = (notes.get(i - 1), ended.get(j.wrapping_sub(1))) else {
                    continue;
                };
                let at = |i: usize, j: usize| way.get(i).and_then(|row| row.get(j)).copied();
                let alone = at(i - 1, j).unwrap_or(0.0) + if glides(a) { ALONE } else { 0.0 };
                let mut best = alone;
                if let (Some(end), true) = (end.filter(|_| j > 0), glides(a)) {
                    best = best.min(at(i, j - 1).unwrap_or(f32::MAX));
                    if has(end.part, a.note) {
                        let with = at(i - 1, j - 1).unwrap_or(0.0) + (end.note - a.note).abs();
                        best = best.min(with);
                    }
                } else if j > 0 {
                    best = best.min(at(i, j - 1).unwrap_or(f32::MAX));
                }
                if let Some(slot) = way.get_mut(i).and_then(|row| row.get_mut(j)) {
                    *slot = best;
                }
            }
        }
        let (mut i, mut j) = (waiting, enders);
        while i > 0 {
            let at = |i: usize, j: usize| way.get(i).and_then(|row| row.get(j)).copied();
            let here = at(i, j).unwrap_or(0.0);
            if j > 0 && at(i, j - 1).is_some_and(|skip| skip <= here) {
                j -= 1;
                continue;
            }
            let (Some(Some(a)), end) = (notes.get(i - 1).copied(), ended.get(j.wrapping_sub(1)))
            else {
                i -= 1;
                continue;
            };
            let with = end.filter(|end| j > 0 && glides(&a) && has(end.part, a.note));
            let together = |end: &&Sounds| {
                let cost = at(i - 1, j - 1).unwrap_or(0.0) + (end.note - a.note).abs();
                (cost - here).abs() < 1e-3
            };
            if let Some(end) = with.filter(together) {
                self.follow(end.id, &a);
                if let Some(slot) = notes.get_mut(i - 1) {
                    *slot = None;
                }
                j -= 1;
            }
            i -= 1;
        }
        // A note asked legato with no note ending: the nearest note
        // that sounds and has been heard.
        for slot in notes.iter_mut() {
            let Some(a) = slot.filter(|a| a.sing == Sing::Legato) else {
                continue;
            };
            let holds = |s: &Singer| heard(s) && now < s.until;
            let (len, held) = self.sounding(holds);
            let near = |x: &&Sounds, y: &&Sounds| {
                (x.note - a.note).abs().total_cmp(&(y.note - a.note).abs())
            };
            let held = held.iter().take(len).filter(|n| has(n.part, a.note));
            if let Some(id) = held.min_by(near).map(|n| n.id) {
                self.follow(id, &a);
                *slot = None;
            }
        }
        // The notes begun, lowest first: each by the part that has it
        // and sings the fewest notes (of those, the one it lies nearest
        // the middle of); by its singers that hold no note, and then by
        // those the notes with the most singers give up.
        for a in notes.iter().flatten() {
            if a.owner.is_some() && self.hand < usize::MAX {
                loop {
                    let mut distinct = 0usize;
                    let mut oldest: Option<(u64, u64)> = None;
                    for i in 0..self.singers.len() {
                        let Some(s) = self.singers.get(i) else {
                            continue;
                        };
                        let active = !s.cut && (s.hold > 0 || s.next.is_some());
                        let Some(o) = s.owner.filter(|_| active) else {
                            continue;
                        };
                        let seen = self.singers.get(..i).is_some_and(|pre| {
                            pre.iter().any(|q| {
                                q.owner == Some(o) && !q.cut && (q.hold > 0 || q.next.is_some())
                            })
                        });
                        if !seen {
                            distinct += 1;
                            if oldest.is_none_or(|(f, _)| s.from < f) {
                                oldest = Some((s.from, o));
                            }
                        }
                    }
                    if distinct < self.hand {
                        break;
                    }
                    let Some((_, victim)) = oldest else {
                        break;
                    };
                    let sounding = self
                        .singers
                        .iter()
                        .any(|s| s.owner == Some(victim) && s.sounds());
                    if sounding {
                        self.steals = self.steals.saturating_add(1);
                    }
                    for s in &mut self.singers {
                        if s.owner == Some(victim) {
                            s.owner = None;
                            s.cut = true;
                            s.hold = 0;
                            s.next = None;
                        }
                    }
                }
            }
            let holds = |s: &Singer| s.id != 0 && !s.cut && (now < s.until || s.next.is_some());
            let of = |part: usize| self.singers.iter().skip(part * count).take(count);
            let notes_of = |part: usize| {
                let mut ids = [0u64; CROWD];
                let mut len = 0;
                for s in of(part).filter(|s| holds(s)) {
                    let known = ids.iter().take(len).any(|id| *id == s.id);
                    if let Some(slot) = ids.get_mut(len).filter(|_| !known) {
                        *slot = s.id;
                        len += 1;
                    }
                }
                len
            };
            let off = |p: &Part| (a.note - 0.5 * (p.low + p.top)).abs();
            let parts = choir.parts.iter().enumerate();
            let room = parts.filter(|(k, _)| has(*k, a.note) && notes_of(*k) < count);
            let fewest = room.min_by(|x, y| {
                let notes = notes_of(x.0).cmp(&notes_of(y.0));
                notes.then(off(x.1).total_cmp(&off(y.1)))
            });
            let Some((which, _)) = fewest else {
                continue;
            };
            self.ids += 1;
            let id = self.ids;
            let Some(part) = self.singers.get_mut(which * count..(which + 1) * count) else {
                continue;
            };
            let mut mine = 0usize;
            let give = |s: &mut Singer| {
                (s.id, s.from, s.cut, s.next) = (id, now, false, Some(*a));
                s.owner = a.owner;
                s.until = now.saturating_add(a.frames);
                // (Whoever leaves a note sings it no longer.)
                s.hold = 0;
            };
            for s in part.iter_mut().filter(|s| !holds(s)) {
                give(s);
                mine += 1;
            }
            loop {
                // The note with the most singers gives one up while it
                // has two more than this one (and its last never).
                let with = |id: u64| part.iter().filter(|s| holds(s) && s.id == id).count();
                let richest = part.iter().filter(|s| holds(s) && s.id != id);
                let richest = richest.map(|s| (with(s.id), s.id)).max();
                let Some((_, from)) = richest.filter(|(n, _)| *n >= mine + 2) else {
                    break;
                };
                let Some(s) = part.iter_mut().rev().find(|s| holds(s) && s.id == from) else {
                    break;
                };
                give(s);
                mine += 1;
            }
        }
        for (k, s) in self.singers.iter_mut().enumerate() {
            let at = (k / count, k % count);
            if let (Some(a), Some(part)) = (s.next.take(), choir.parts.get(at.0)) {
                begins(s, &a, inside, (part, choir.nose), at, count);
            }
        }
    }

    /// Every singer stops, and no note follows what was sung.
    pub fn choke(&mut self) {
        (self.asked, self.waiting) = ([None; ASKED], 0);
        for s in &mut self.singers {
            (s.cut, s.hold, s.owner) = (true, 0, None);
        }
    }

    /// One sample.
    /// Every note it sings, from this sample: its pitch `ratio` times its
    /// note's, its vibrato `vibrato` times as deep (none to four times).
    pub fn express(&mut self, ratio: f32, vibrato: f32) {
        let ratio = if ratio.is_finite() {
            ratio.clamp(0.25, 4.0)
        } else {
            1.0
        };
        let vibrato = if vibrato.is_finite() {
            vibrato.clamp(0.0, 4.0)
        } else {
            1.0
        };
        for s in &mut self.singers {
            (s.push, s.deep) = (ratio, vibrato);
        }
    }

    /// The vowel every held note is sung on, from this sample: `vowel`
    /// from 0 to 3 through aah, oh, ooh and eeh (between two, between their
    /// mouths); under 0, the note's own (as its hit asked). The mouths move
    /// there as a singer's do.
    pub fn shape(&mut self, vowel: f32) {
        let vowel = if vowel.is_finite() {
            vowel.clamp(-1.0, 3.0)
        } else {
            -1.0
        };
        if vowel.to_bits() == self.shaped.to_bits() {
            return;
        }
        let was = self.shaped;
        // (A note asked this sample has its singers only as the next is
        // run: until then it is not shaped, and the shape is asked again.)
        self.shaped = if self.waiting > 0 { f32::NAN } else { vowel };
        // (Its own vowel, and not shaped before: the notes are as asked, a
        // turn turning.)
        if vowel < 0.0 && (was.is_nan() || was < 0.0) {
            return;
        }
        let (choir, count) = (self.choir, self.count.max(1));
        let inside = self.rate / self.over as f32;
        const ORDER: [Vowel; 4] = [Vowel::Aah, Vowel::Oh, Vowel::Ooh, Vowel::Eeh];
        for (k, s) in self.singers.iter_mut().enumerate() {
            if s.hold == 0 {
                continue;
            }
            let at = (k / count, k % count);
            let Some(part) = choir.parts.get(at.0) else {
                continue;
            };
            let evens = |v: Vowel| s.evens.get(v.at()).copied().unwrap_or(1.0);
            if vowel < 0.0 {
                s.to = tract(inside, part, at, s.vowel).1;
                s.even_to = evens(s.vowel);
            } else {
                let low = (vowel.floor() as usize).min(2);
                let (a, b) = (ORDER.get(low).copied(), ORDER.get(low + 1).copied());
                let (Some(a), Some(b)) = (a, b) else {
                    continue;
                };
                let t = (vowel - low as f32).clamp(0.0, 1.0);
                let (ta, tb) = (tract(inside, part, at, a).1, tract(inside, part, at, b).1);
                for ((to, x), y) in s.to.iter_mut().zip(ta).zip(tb) {
                    *to = x + (y - x) * t;
                }
                s.even_to = evens(a) + (evens(b) - evens(a)) * t;
            }
            s.then = s.to;
            s.turns = u64::MAX;
        }
    }

    /// Every note it holds let go now (and one asked for and not yet
    /// begun, at once when it begins): each singer breathes out.
    pub fn let_go(&mut self) {
        // (Its line ends: what is sung next is begun, with breath, not
        // glided to.)
        for s in self.singers.iter_mut().filter(|s| s.hold > 0) {
            (s.cut, s.hold, s.owner) = (true, 0, None);
        }
        for a in self.asked.iter_mut().flatten() {
            a.hold = 1;
        }
    }

    pub fn run(&mut self) -> f32 {
        if self.waiting > 0 {
            self.settle();
        }
        let inside = self.rate / self.over as f32;
        self.now += 1;
        self.step += 1;
        let ticks = self.step >= self.over;
        if ticks {
            self.step = 0;
        }
        let between = self.step as f32 / self.over as f32;
        let tilt_a = self.tilt_a;
        let mut out = 0.0;
        for s in self.singers.iter_mut() {
            if !s.sounds() {
                s.tilt_lp = 0.0;
                continue;
            }
            if ticks {
                s.said = (s.said.1, s.tick(inside));
            }
            let mut y = s.said.0 + (s.said.1 - s.said.0) * between;
            s.tilt_lp += tilt_a * (y - s.tilt_lp);
            if s.timbre != 0.0 {
                y = s.tilt_lp + (1.0 + s.timbre) * (y - s.tilt_lp);
            }
            out += y * s.gain;
        }
        out
    }
}
crate::restore_fields!(Singers {
    choir,
    rate,
    over,
    step,
    singers,
    count,
    now,
    ids,
    shaped,
    asked,
    waiting,
    hand,
    steals,
    tilt_a
});
crate::restore_fields!(Singer {
    out,
    back,
    wide,
    aim,
    to,
    then,
    turns,
    joint,
    n,
    looked,
    near,
    near_even,
    drift_to,
    wander,
    wandered,
    up,
    down,
    nose_joint,
    nose_n,
    velum_at,
    velum,
    nostrils,
    lips,
    said,
    phase,
    hz,
    to_hz,
    tilt,
    press,
    effort,
    swells,
    caught,
    vib,
    vib_rate,
    depth,
    depth_to,
    waits,
    drift,
    drifts,
    drifted,
    corners,
    lip,
    gap,
    hiss,
    off,
    late,
    catches,
    t,
    long,
    hold,
    noise,
    level,
    level_to,
    follow,
    evens,
    even,
    eased,
    even_to,
    turned,
    id,
    note,
    sing,
    vowel,
    from,
    until,
    cut,
    next,
    push,
    deep,
    owner,
    gain,
    timbre,
    tilt_lp,
    shaped
});
crate::restore_copy!(Choir);
crate::restore_copy!(Asked);
crate::restore_copy!(Sounds);
crate::restore_copy!(Part);
crate::restore_copy!(Vowel);
crate::restore_copy!(Sing);
