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
//! shut in some seventh of the time, and stay shut for the rest of it. How
//! much of the period they are open and how sharp its corners are go with
//! the effort (the pressure under them): sung softly they are open two
//! thirds of the period, the corners round, and breath hisses through
//! while they are open (breathy, dull); sung hard they are open under
//! half of it and snap shut (pressed, bright). Over them lie the false
//! folds: where a singer growls they close over every other pulse, and he
//! has the octave under his note.
//! How often they open is
//! the singer's to set (the folds' tension): it is a phase that goes
//! round, not two masses on springs. What is modelled of the folds is
//! the flow they give, what the pressure does to it, and its noise.
//!
//! Just over the folds is a narrow collar that opens at once into the
//! throat and rings by itself near 3 kHz: the singer's formant, by which
//! a strong voice carries; beside it two pockets that take a dip out over
//! 4 kHz. The lips let the more of the top go the wider they are open.
//!
//! A note starts with breath: the pressure comes up through folds not
//! yet together, then they catch, over some hundredths of a second.
//! It ends with the folds parting and the breath running out. A note
//! sung legato has neither: the singers go on, the pitch glides and the
//! tract moves: the pitch gathers, goes and settles, with some singers a
//! little past the note first. Vibrato is the singer's: some five times a
//! second, from a quarter of a semitone to more than one either way (a
//! choir's people let less than half of theirs), once a note has been held
//! a while.
//!
//! A choir is singers. Each part (bass, tenor, alto, soprano; a section
//! of men for chant) has its range and its length of tract, and so
//! many singers, each somebody (`Person`): a tract longer or shorter
//! and shaped his own way (so no two have quite the same formants), a
//! vibrato, a breath, a way of coming to a note, some cents off, a moment
//! late, drifting a little. The seed casts them: the same seed is the same
//! people, another is others. And nobody sings a note twice the same.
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
/// How wide the nostrils are (cm^2).
const NOSTRILS: f32 = 1.4;
/// How far a held vowel's mouth drifts towards its neighbour, at the
/// least and the most (a share of the way), and how often it goes there
/// and back (Hz), at the least and the most.
const DRIFTS: (f32, f32) = (0.12, 0.3);
/// The collar over the folds (the epilarynx), as a share of the tract: a
/// narrow tube that opens at once into the wide throat, and so rings by
/// itself near 3 kHz: the singer's formant.
const COLLAR: f32 = 0.13;
/// What the pockets either side of the collar (the piriform sinuses) take
/// out where they ring themselves: dB, and how sharply.
const POCKETS: (f32, f32) = (-14.0, 2.6);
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
    /// The tract's cross-section (cm^2): at ten places from the top of the
    /// collar ([`COLLAR`]) to the lips, and the collar's own. Found by
    /// fitting this tube's formants, and what it lets out by the band, to
    /// those of men singing long strong notes (VocalSet, CC-BY 4.0), as
    /// smooth as that allows.
    fn areas(self) -> ([f32; 10], f32) {
        match self {
            Vowel::Aah => (
                [1.23, 0.72, 0.45, 0.47, 1.04, 3.16, 5.76, 5.98, 5.42, 4.23],
                0.44,
            ),
            Vowel::Ooh => (
                [7.97, 1.61, 0.53, 0.74, 2.34, 3.43, 3.82, 2.1, 0.47, 0.25],
                0.5,
            ),
            Vowel::Eeh => (
                [1.2, 2.27, 4.76, 7.85, 7.68, 4.03, 2.34, 1.92, 1.21, 0.78],
                0.49,
            ),
            Vowel::Oh => (
                [1.2, 0.47, 0.29, 0.35, 0.88, 2.64, 4.16, 3.93, 2.15, 0.82],
                0.5,
            ),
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
    /// How its people sing.
    pub(crate) manner: Manner,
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
        manner: Manner::CHOIR,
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
        manner: Manner::CHOIR,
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
        manner: Manner::CHANT,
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
            manner: Manner::CHOIR,
        }
    }

    /// The same, its people singing as `manner` says.
    pub const fn manner(self, manner: Manner) -> Choir {
        Choir { manner, ..self }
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

/// How a choir's people sing, whoever they are: shares of their own habits,
/// and what is laid on all of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Manner {
    /// How much of a singer's own vibrato is let: a soloist all of it, a
    /// choir under half, a chant hardly any.
    pub swing: f32,
    /// How much of the habit of coming to a note from under it.
    pub scoop: f32,
    /// How far the breath goes past the folds unsung: 0 their own, 1 a
    /// whisper.
    pub air: f32,
    /// How far the false folds close over every other pulse (an octave
    /// under, as Tuvan and Tibetan basses have it): 0 none, 1 wholly.
    pub growl: f32,
    /// How old they are: 0 grown, 1 very old.
    pub age: f32,
}

impl Manner {
    pub const CHOIR: Manner = Manner {
        swing: 0.4,
        scoop: 0.25,
        air: 0.0,
        growl: 0.0,
        age: 0.0,
    };
    pub const CHANT: Manner = Manner {
        swing: 0.3,
        ..Manner::CHOIR
    };
    pub const SOLO: Manner = Manner {
        swing: 1.0,
        scoop: 1.0,
        ..Manner::CHOIR
    };
}

/// What whoever leads the singers asks of a note over their own ways: times
/// their own (1), but where it says otherwise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Led {
    /// How hard the breath is pressed (a quarter to twice).
    pub breath: f32,
    /// How much of it is heard: 0 none, 4 a whisper.
    pub air: f32,
    /// How far the false folds close: under 0 their own, else 0 to 1.
    pub growl: f32,
    pub vibrato_speed: f32,
    /// How far pitch and pulse stray: 0 dead still.
    pub unsteady: f32,
    /// Read where a note begins: how long the way is to it from the note
    /// before (s; under 0 their own, and no choir slides that does not of
    /// itself), how far from under they come, how slowly the folds catch,
    /// and, where a line begins, how big their throats are.
    pub slide: f32,
    pub scoop: f32,
    pub attack: f32,
    pub size: f32,
}

impl Led {
    pub const OWN: Led = Led {
        breath: 1.0,
        air: 1.0,
        growl: -1.0,
        vibrato_speed: 1.0,
        unsteady: 1.0,
        slide: -1.0,
        scoop: 1.0,
        attack: 1.0,
        size: 1.0,
    };

    /// Within what a throat can do; what is no number is their own.
    fn sound(self) -> Led {
        let own = Led::OWN;
        let held =
            |x: f32, lo: f32, hi: f32, or: f32| if x.is_finite() { x.clamp(lo, hi) } else { or };
        Led {
            breath: held(self.breath, 0.25, 2.0, own.breath),
            air: held(self.air, 0.0, 4.0, own.air),
            growl: held(self.growl, -1.0, 1.0, own.growl),
            vibrato_speed: held(self.vibrato_speed, 0.3, 2.5, own.vibrato_speed),
            unsteady: held(self.unsteady, 0.0, 4.0, own.unsteady),
            slide: held(self.slide, -1.0, 1.5, own.slide),
            scoop: held(self.scoop, 0.0, 4.0, own.scoop),
            attack: held(self.attack, 0.25, 4.0, own.attack),
            size: held(self.size, 0.75, 1.2, own.size),
        }
    }
}

/// Who a singer is: drawn once from the seed, his part and his number, and
/// the same for as long as he sings. The spreads are those of twenty singers
/// measured (VocalSet) and of the parts of a choir (Cuesta and others 2018).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Person {
    id: u32,
    /// The tract: its length (m), how the lengths of throat and mouth are
    /// shared (over 1: more throat), how each place is wider or narrower,
    /// and the collar.
    long: f32,
    throat: f32,
    bends: [f32; 10],
    collar: f32,
    /// Where the pockets by the collar ring (Hz), and the palate.
    pockets: f32,
    velum: f32,
    /// Cents off, how late (s), how long the folds take to catch (s).
    off: f32,
    late: f32,
    catches: f32,
    /// Vibrato: a second, semitones either way, how long he waits (s), how
    /// uneven it is.
    rate: f32,
    depth: f32,
    waits: f32,
    uneven: f32,
    /// From note to note: how quickly (a second) and how much he checks
    /// himself (1: comes to it and no further; under it: goes past first).
    moves: f32,
    checks: f32,
    /// How far under a note he comes to it from (semitones), and how
    /// quickly he is there (s).
    scoop: f32,
    rises: f32,
    /// Slow wandering of the pitch, and its fine unrest (semitones).
    drift: f32,
    unrest: f32,
    /// His breath's hiss, times; how uneven his pulses are.
    hiss: f32,
    rough: f32,
    /// Which of the two vowels beside his own his mouth leans to, how far,
    /// and how often (Hz).
    leans: bool,
    roams: f32,
    wanders: f32,
}

impl Person {
    fn of(seed: u32, part: &Part, (p, j): (usize, usize), crowd: usize, m: &Manner) -> Person {
        let a = seed.wrapping_mul(0x9E37).wrapping_add(p as u32);
        let own = |which: u32| own(a, j as u32, which);
        let between = |which: u32, lo: f32, hi: f32| lo + (hi - lo) * own(which);
        // (About the middle more often than not.)
        let near = |which: u32| own(which) + own(which + 100) - 1.0;
        // (Spread over a crowd so that no two are near each other: by turns.)
        let crowd = crowd.max(1) as f32;
        let turn = |which: u32| {
            let from = tube::own(a, u32::MAX, which) * crowd;
            (j as f32 + from + 0.6 * own(which)).rem_euclid(crowd) / crowd
        };
        let age = m.age.clamp(0.0, 1.0);
        let mut bends = [1.0f32; 10];
        for (k, bend) in bends.iter_mut().enumerate() {
            *bend = 1.0 + 0.3 * near(10 + k as u32);
        }
        let long = part.long * (0.94 + 0.12 * turn(1));
        Person {
            id: a ^ (j as u32).wrapping_mul(0x85EB_CA6B),
            long,
            throat: 1.0 + 0.1 * near(2),
            bends,
            // (A shorter tract's collar is wider for it: women ring less.)
            collar: between(3, 0.75, 1.3) * (0.19 / long).max(1.0).powi(2),
            pockets: 4500.0 * 0.19 / long * (1.0 + 0.08 * near(4)),
            velum: between(41, 0.7, 1.3),
            off: 24.0 * near(5),
            late: 0.006 + 0.034 * turn(6),
            catches: between(7, 0.03, 0.07) * (1.0 + 0.4 * age),
            rate: 4.6 + 1.5 * turn(8) - 0.8 * age,
            depth: (0.73 + 0.5 * near(9)) * m.swing.clamp(0.0, 4.0) * (1.0 + 0.5 * age),
            waits: between(30, 0.15, 0.4),
            uneven: between(31, 0.03, 0.12) + 0.15 * age,
            moves: between(32, 28.0, 42.0),
            checks: (1.25 - 0.65 * own(33)).min(1.0),
            scoop: 1.1 * own(34) * own(35) * m.scoop.clamp(0.0, 4.0),
            rises: between(36, 0.03, 0.09),
            drift: between(37, 0.02, 0.06) * (1.0 + age),
            unrest: between(38, 0.01, 0.03) * (1.0 + 4.0 * age),
            hiss: between(39, 0.6, 1.8) * (1.0 + 1.5 * age),
            rough: between(40, 0.01, 0.05) + 0.1 * age,
            leans: own(42) < 0.5,
            roams: between(43, DRIFTS.0, DRIFTS.1),
            wanders: between(44, WANDERS.0, WANDERS.1),
        }
    }

    /// A trait of his `sang`-th note, 0 to 1: nobody sings a note twice the
    /// same.
    fn today(&self, sang: u32, which: u32) -> f32 {
        own(self.id, sang, 200 + which)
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
#[derive(Clone, Debug)]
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
    /// Who sings, how many notes he has sung, and how his choir does.
    who: Person,
    sang: u32,
    manner: Manner,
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
    /// The pockets by the collar: a dip's coefficients and its state.
    dip: [f32; 4],
    dipped: (f32, f32),
    /// The folds: where in their period, how often (Hz) and where that
    /// is going; the flow's own smoothing.
    phase: f32,
    hz: f32,
    to_hz: f32,
    /// How fast the pitch goes there, how far under it he still is, its
    /// fine unrest, and how fast his vibrato turns just now (times).
    going: f32,
    under: f32,
    unrest: f32,
    turning: f32,
    /// This pulse: whether it is one the false folds close over, and how
    /// strong it is.
    odd: bool,
    pulse: f32,
    pulses: White,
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
    /// The flow's, the lips' and the nostrils' low-passes, as they are now.
    corners: f32,
    lip: f32,
    rim: f32,
    gap: f32,
    hiss: f32,
    /// Its own: cents off, samples late, how fast its folds catch.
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
    /// What is asked of him over his own ways; how much of his breath is
    /// heard past the folds (it goes there gently); how big his throat is.
    led: Led,
    air: f32,
    size: f32,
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
            who: Person::of(0, &Part::MEN, (0, 0), 1, &Manner::CHOIR),
            sang: 0,
            manner: Manner::CHOIR,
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
            dip: [1.0, 0.0, 0.0, 0.0],
            dipped: (0.0, 0.0),
            phase: 0.0,
            hz: 220.0,
            to_hz: 220.0,
            going: 0.0,
            under: 0.0,
            unrest: 0.0,
            turning: 1.0,
            odd: false,
            pulse: 1.0,
            pulses: White::new(1),
            push: 1.0,
            deep: 1.0,
            led: Led::OWN,
            air: 0.0,
            size: 1.0,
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
            rim: 0.4,
            gap: 0.3,
            hiss: 0.0,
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

    /// How much of his breath goes by unsung: his own, or less, and past
    /// that more and more of it.
    fn airs(&self) -> f32 {
        let (own, asked) = (self.manner.air, self.led.air);
        (own * asked.min(1.0) + (asked - 1.0).max(0.0) / 3.0).clamp(0.0, 1.0)
    }

    /// Him with a throat as big as is asked today.
    fn body(&self) -> Person {
        Person {
            long: self.who.long * self.size,
            pockets: self.who.pockets / self.size,
            ..self.who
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
            let strays = self.led.unsteady;
            self.drifted =
                strays * self.who.drift * (sin_turns(self.drift.0) + sin_turns(self.drift.1));
            // (The fine unrest: noise under some 12 Hz, as deep as it is
            // his. The vibrato's own pace wavers with it.)
            let easy = pole(1.0 / slow, 12.0);
            let deep = (2.0 / easy).sqrt() * 1.7;
            self.unrest += easy * (self.pulses.sample() * deep - self.unrest);
            let turns = 1.0 + strays * self.who.uneven * self.unrest.clamp(-2.0, 2.0);
            self.turning = self.led.vibrato_speed * turns.max(0.2);
            self.air += (self.airs() - self.air) * (1.0 - (-slow / 0.03).exp());
            if self.caught > 0.5 {
                let rises = if self.led.slide < 0.0 {
                    self.who.rises
                } else {
                    self.led.slide / 3.0
                };
                self.under *= (-slow / rises.max(0.005)).exp();
            }
            let e = self.press.clamp(0.0, 1.0);
            self.corners = pole(inside, 1200.0 + 9000.0 * e * e);
            let mouth = self.wide.get(self.n.clamp(2, MOST) - 1).copied();
            self.lip = pole(inside, turns_back(mouth.unwrap_or(1.0)));
            self.rim = pole(inside, turns_back(NOSTRILS));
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
        let pressed = (self.effort * self.led.breath).min(1.0);
        let effort = match self.swells {
            true => pressed * (0.35 + 0.65 * (through / 0.67).min(1.0).powi(2)),
            false => pressed,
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
        // (He goes there as a weight on a spring does: gathering, and by
        // his habit a little past it and back.)
        let moves = match self.led.slide {
            own if own < 0.0 => self.who.moves,
            // (Nine tenths of the way there by then.)
            long => 3.9 / long.max(0.02),
        };
        let checks = self.who.checks;
        let spring = moves / checks;
        self.going +=
            (spring * spring * (self.to_hz - self.hz) - 2.0 * moves * self.going) / inside;
        self.hz += self.going / inside;
        self.level += (self.level_to - self.level) * (1.0 / (0.03 * inside));
        if self.waits > 0 {
            self.waits -= 1;
        } else {
            self.depth += (self.depth_to - self.depth) * (1.0 / (0.25 * inside));
        }
        self.vib = (self.vib + self.vib_rate * self.turning).fract();
        // (The drift: two slow turns of the singer's own, a few cents.)
        let semitones =
            self.depth * self.deep * sin_turns(self.vib) + 0.01 * self.who.off + self.drifted
                - self.under
                + self.led.unsteady * self.who.unrest * self.unrest;
        let hz = self.hz * self.push * (1.0 + 0.057_762 * semitones);
        self.phase += hz / inside;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            // (Each pulse a little its own; every other one the false folds
            // close over, and the two together are as loud as before.)
            self.odd = !self.odd;
            let growl = match self.led.growl {
                own if own < 0.0 => self.manner.growl,
                asked => asked,
            };
            let growl = 0.95 * growl.clamp(0.0, 1.0);
            let shut = if self.odd { 1.0 - growl } else { 1.0 };
            let even = (0.5 + 0.5 * (1.0 - growl) * (1.0 - growl)).sqrt();
            let uneven = self.led.unsteady * self.who.rough + 0.12 * growl;
            self.pulse = (shut * (1.0 + uneven * self.pulses.sample()) / even).max(0.0);
        }
        // The flow through the folds this instant: open for a share of
        // the period that is less the harder it is sung, opening over
        // most of that and shutting over the rest, the faster the
        // harder.
        let e = self.press.clamp(0.0, 1.0);
        let open = 0.72 - 0.32 * e;
        let shuts = open * (0.18 - 0.05 * e);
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
        let air = self.air;
        let through_folds = self.caught * flow + (1.0 - self.caught) * 0.5;
        let hissed =
            (0.003 + 0.035 * (1.0 - e) * (1.0 - e)) * self.who.hiss * self.led.air.min(1.0)
                + 0.3 * air;
        let hiss =
            self.noise.sample() * hissed * (through_folds + 0.3 * air * (1.0 - through_folds));
        // (The corners are the pulse's, sharper the harder it is sung;
        // the hiss is made in the gap itself, and is as dull however
        // hard.)
        let pulse = self.press * through_folds * self.caught * self.pulse * (1.0 - air);
        self.tilt += self.corners * (pulse - self.tilt);
        self.hiss += self.gap * (self.press * hiss - self.hiss);
        let source = self.tilt + self.hiss;
        // The tract. The folds' end: all but shut, a little less while
        // they are open.
        let (first, last) = (
            self.back.first().copied().unwrap_or(0.0),
            self.out.get(n - 1).copied().unwrap_or(0.0),
        );
        let at_folds = 0.88 - 0.25 * through_folds;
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
            self.nostrils += self.rim * (top - self.nostrils);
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
        let heard = last + turned + breathed;
        // (The pockets by the collar take out a dip where they ring.)
        let [b0, b1, b2, a2] = self.dip;
        let said = b0 * heard + self.dipped.0;
        self.dipped.0 = b1 * (heard - said) + self.dipped.1;
        self.dipped.1 = b2 * heard - a2 * said;
        if !(said.is_finite() && source.is_finite() && self.press.is_finite()) {
            self.out = [0.0; MOST];
            self.back = [0.0; MOST];
            (self.up, self.down, self.nostrils) = ([0.0; NOSE], [0.0; NOSE], 0.0);
            (self.lips, self.tilt, self.press, self.caught) = (0.0, 0.0, 0.0, 0.0);
            (self.hiss, self.dipped) = (0.0, (0.0, 0.0));
            (self.hz, self.going) = (self.to_hz, 0.0);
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
#[derive(Clone, Copy, Debug)]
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
    led: Led,
}

/// A singer's tract for `vowel`: so many sections, each as wide as the
/// vowel is there, a little his own.
fn tract(inside: f32, who: &Person, vowel: Vowel) -> (usize, [f32; MOST]) {
    let n = ((who.long * inside / C).round() as usize).clamp(4, MOST);
    let (areas, collar) = vowel.areas();
    let mut wide = [1.0f32; MOST];
    for (k, wide) in wide.iter_mut().take(n).enumerate() {
        let at = (k as f32 + 0.5) / n as f32;
        if at < COLLAR {
            *wide = collar * who.collar;
            continue;
        }
        let up = ((at - COLLAR) / (1.0 - COLLAR)).powf(who.throat);
        let x = up * (areas.len() - 1) as f32;
        let (whole, part) = (x as usize, x.fract());
        let place = |k: usize| {
            let k = k.min(areas.len() - 1);
            let bend = who.bends.get(k).copied().unwrap_or(1.0);
            areas.get(k).copied().unwrap_or(1.0) * bend
        };
        let (here, next) = (place(whole), place(whole + 1));
        *wide = here + (next - here) * part;
    }
    (n, wide)
}

/// The dip the pockets by the collar make at `hz` ([`POCKETS`]): the
/// coefficients b0, b1 (which is a1 too), b2 and a2. None can be made at a
/// rate that does not reach it.
fn dip(inside: f32, hz: f32) -> [f32; 4] {
    if hz > 0.4 * inside {
        return [1.0, 0.0, 0.0, 0.0];
    }
    let w = std::f32::consts::TAU * hz / inside;
    let deep = 10f32.powf(POCKETS.0 / 40.0);
    let alpha = w.sin() / (2.0 * POCKETS.1);
    let a0 = 1.0 + alpha / deep;
    [
        (1.0 + alpha * deep) / a0,
        -2.0 * w.cos() / a0,
        (1.0 - alpha * deep) / a0,
        (1.0 - alpha / deep) / a0,
    ]
}

/// Up to where (Hz) an open end `wide` (cm^2) turns a wave back: a narrow
/// one keeps more of its top in, a wide one lets it go. (A one-pole that
/// comes as late as the end's own bit of outside air, .6 of its radius.)
fn turns_back(wide: f32) -> f32 {
    let radius = (wide.max(0.2) * 1e-4 / std::f32::consts::PI).sqrt();
    (C / (std::f32::consts::TAU * 1.2 * radius)).clamp(3000.0, 16_000.0)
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
    s.looked = LOOKS;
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
fn asks(s: &mut Singer, asked: &Asked, inside: f32) {
    s.sang = s.sang.wrapping_add(1);
    s.led = asked.led;
    let who = s.body();
    let wide = tract(inside, &who, asked.vowel).1;
    let then = asked.then.map(|v| tract(inside, &who, v).1);
    s.to = wide;
    s.then = then.unwrap_or(wide);
    s.to_hz = asked.hz;
    // (Nobody sings a note twice as hard.)
    let hard = 1.0 + 0.06 * (2.0 * who.today(s.sang, 2) - 1.0);
    s.effort = (asked.effort * hard).clamp(0.0, 1.0);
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
    let [one, other] = asked.vowel.near();
    let near = if who.leans { one } else { other };
    s.near = tract(inside, &who, near).1;
    s.near_even = evens(near);
    s.drift_to = match (then, asked.sing) {
        (Some(_), _) | (_, Sing::Staccato | Sing::On(_)) => 0.0,
        _ => who.roams,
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
            shape_singer(s, inside, asked.shape);
        }
    }
}

fn shape_singer(s: &mut Singer, inside: f32, vowel: f32) {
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
    if vowel < 0.0 && was < 0.0 {
        return;
    }
    const ORDER: [Vowel; 4] = [Vowel::Aah, Vowel::Oh, Vowel::Ooh, Vowel::Eeh];
    let evens = |v: Vowel| s.evens.get(v.at()).copied().unwrap_or(1.0);
    if vowel < 0.0 {
        s.to = tract(inside, &s.body(), s.vowel).1;
        s.even_to = evens(s.vowel);
    } else {
        let low = (vowel.floor() as usize).min(2);
        let (Some(a), Some(b)) = (ORDER.get(low).copied(), ORDER.get(low + 1).copied()) else {
            return;
        };
        let t = (vowel - low as f32).clamp(0.0, 1.0);
        let who = s.body();
        let (ta, tb) = (tract(inside, &who, a).1, tract(inside, &who, b).1);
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
    (s.going, s.under) = (0.0, 0.0);
    s.joints();
}

/// The folds part a moment before they catch again (a note sung again,
/// or a new one by a singer that still sounds): so many samples, the
/// singer's own, and this note's.
fn parts_for(inside: f32, s: &Singer) -> u32 {
    let own = own(s.who.id, 0, 4) + 0.3 * s.who.today(s.sang, 1);
    ((0.022 + 0.014 * own) * inside) as u32
}

/// A singer begins a note: from silence with breath; still sounding, it
/// goes straight to the note, the folds parting a moment.
fn begins(s: &mut Singer, asked: &Asked, inside: f32, nose: f32) {
    let sounds = s.follow > 1e-5 || s.press > 1e-3;
    // (A throat is as big as it is while it sounds.)
    if !sounds {
        s.size = asked.led.size;
    }
    asks(s, asked, inside);
    let (who, sang) = (s.body(), s.sang);
    // (Nor twice the same: how far from under, how late and where in their turn the folds are is this note's.)
    let today = |which: u32| 2.0 * who.today(sang, which) - 1.0;
    (s.hz, s.going) = (asked.hz, 0.0);
    s.under = match asked.sing {
        Sing::Staccato => 0.0,
        _ => who.scoop * asked.led.scoop * (1.0 + 0.6 * today(3)),
    };
    (s.depth, s.depth_to) = (0.0, who.depth * (1.0 + 0.15 * today(4)));
    s.waits = (who.waits * (1.0 + 0.3 * today(5)) * inside) as u32;
    // (A short "ha" is thrown: he is there at once, and his folds with
    // him.)
    let quick = match asked.sing {
        Sing::Staccato => 0.35,
        _ => 1.0,
    };
    let slow = who.catches * asked.led.attack * (1.0 + 0.25 * today(8)) * quick;
    s.catches = 1.0 / (slow * inside);
    if sounds {
        s.late = parts_for(inside, s);
        return;
    }
    (s.n, s.wide, s.looked) = (tract(inside, &who, asked.vowel).0, s.to, LOOKS);
    s.aim = s.to;
    s.joints();
    s.out = [0.0; MOST];
    s.back = [0.0; MOST];
    (s.lips, s.tilt, s.press, s.caught, s.follow) = (0.0, 0.0, 0.0, 0.0, 0.0);
    (s.hiss, s.said, s.dipped) = (0.0, (0.0, 0.0), (0.0, 0.0));
    s.dip = dip(inside, who.pockets);
    s.air = s.airs();
    s.phase = who.today(sang, 6);
    // (A moment late, each his own: a part comes in as singers, not as
    // one.)
    s.late = ((who.late + 0.002 * today(7)) * quick * inside) as u32;
    s.vib_rate = who.rate * (1.0 + 0.03 * today(9)) / inside;
    // (Its mouth's drift starts on the vowel, at a pace of its own.)
    (s.wander, s.wandered) = (who.wanders * LOOKS as f32 / inside, 0.0);
    // (Its nose, as long for its tract as a nose is, branching off over
    // its palate, which is open as wide as its choir's.)
    s.nose(nose * who.velum);
    s.vib = who.today(sang, 10);
    s.drift = (who.today(sang, 11), who.today(sang, 12));
    s.drifts = (
        0.17 + 0.1 * own(who.id, 0, 32),
        0.31 + 0.15 * own(who.id, 0, 33),
    );
    (s.level, s.even, s.eased) = (s.level_to, s.even_to, s.even_to);
    if asked.age > 0 {
        enters(s, asked);
    }
}

/// A choir singing: its singers, each with folds and a tract of its
/// own. Mono; nothing allocates after [`Singers::new`].
#[derive(Clone, Debug)]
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
#[derive(Clone, Copy, Debug)]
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
            singer.pulses = White::new(seed ^ (k as u32).wrapping_mul(6007).wrapping_add(29));
            // (Each vowel as loud as "aah" on a bass's tract rings: the
            // choirs' own gains are set against that.)
            let at = (k / count.max(1), k % count.max(1));
            let Some(part) = choir.parts.get(at.0) else {
                continue;
            };
            singer.manner = choir.manner;
            singer.who = Person::of(seed, part, at, count, &choir.manner);
            for vowel in [Vowel::Aah, Vowel::Ooh, Vowel::Eeh, Vowel::Oh] {
                let (n, wide) = tract(inside, &singer.who, vowel);
                let velum = choir.nose * singer.who.velum;
                if let Some(evens) = singer.evens.get_mut(vowel.at()) {
                    *evens = RINGS / rings(inside, n, wide, velum).max(1e-9);
                }
            }
        }
        // (A part listens to itself: its singers lie about the note, not to
        // one side of it.)
        for part in singers.chunks_mut(count.max(1)) {
            let mean = part.iter().map(|s| s.who.off).sum::<f32>() / part.len().max(1) as f32;
            for s in part {
                s.who.off -= mean;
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
        let who = self.singers[part * self.count + singer].who;
        let (n, wide) = tract(inside, &who, vowel);
        (s.n, s.wide, s.to, s.then, s.near) = (n, wide, wide, wide, wide);
        s.aim = wide;
        (s.level, s.level_to) = (1.0, 1.0);
        s.looked = LOOKS;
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

    /// Singer `k`'s own vibrato: semitones either way, and times a second.
    #[cfg(test)]
    pub(crate) fn shakes(&self, k: usize) -> (f32, f32) {
        (self.singers[k].who.depth, self.singers[k].who.rate)
    }

    /// The same people, their breath another day's.
    #[cfg(test)]
    pub(crate) fn breathes(&mut self, seed: u32) {
        for (k, s) in self.singers.iter_mut().enumerate() {
            s.noise = White::new(seed ^ (k as u32).wrapping_mul(7919).wrapping_add(13));
        }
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
            (hz, vel),
            (hold, span, age),
            None,
            (1.0, 0.0, 0.0, 1.0, -1.0),
            Led::OWN,
        );
    }

    /// [`Singers::play_from`] with a note occurrence owner and initial
    /// expression `(gain, timbre, pitch_semitones, vibrato, vowel)`, and how
    /// it is led ([`Led`]).
    pub fn play_owned(
        &mut self,
        sing: Sing,
        (hz, vel): (f32, f32),
        (hold, span, age): (u64, u64, u64),
        owner: Option<u64>,
        (gain, timbre, pitch_semi, vibrato, shape): (f32, f32, f32, f32, f32),
        led: Led,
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
            led: led.sound(),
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
        let inside = self.rate / self.over as f32;
        // (A throat is worked out anew only as often as it is looked at.)
        let looks = self.looks();
        for s in &mut self.singers {
            if s.owner != Some(owner) {
                continue;
            }
            s.push = push;
            s.gain = gain;
            s.timbre = timbre;
            s.deep = deep;
            if looks {
                shape_singer(s, inside, shape);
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

    /// Whether this is a sample at which the slower of what is asked of held
    /// notes is looked at (one in thirty-two).
    pub fn looks(&self) -> bool {
        self.now.is_multiple_of(u64::from(LOOKS))
    }

    /// Calls `f` for each held owner and leads his singers as it says; what
    /// is read where a note begins stays as it was.
    pub fn lead_held(&mut self, mut f: impl FnMut(u64) -> Led) {
        let mut last: Option<(u64, Led)> = None;
        for s in &mut self.singers {
            let Some(owner) = s.owner else { continue };
            let led = match last.filter(|l| l.0 == owner) {
                Some((_, led)) => led,
                None => f(owner).sound(),
            };
            last = Some((owner, led));
            s.led = Led {
                slide: s.led.slide,
                scoop: s.led.scoop,
                attack: s.led.attack,
                size: s.led.size,
                ..led
            };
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
        let now = self.now;
        let inside = self.rate / self.over as f32;
        self.ids += 1;
        for s in self.singers.iter_mut().filter(|s| s.id == id) {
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
            asks(s, asked, inside);
            s.late = if again { parts_for(inside, s) } else { 0 };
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
        let glides = |a: &Asked| {
            let slides = choir.glides || a.led.slide >= 0.0;
            a.sing == Sing::Legato || (slides && a.sing != Sing::Staccato)
        };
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
        for s in &mut self.singers {
            if let Some(a) = s.next.take() {
                begins(s, &a, inside, choir.nose);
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
        let inside = self.rate / self.over as f32;
        for s in self.singers.iter_mut().filter(|s| s.hold > 0) {
            s.shaped = f32::NAN;
            shape_singer(s, inside, vowel);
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
    who,
    sang,
    manner,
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
    dip,
    dipped,
    phase,
    hz,
    to_hz,
    going,
    under,
    unrest,
    turning,
    odd,
    pulse,
    pulses,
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
    rim,
    gap,
    hiss,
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
    led,
    air,
    size,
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
crate::restore_copy!(Person);
crate::restore_copy!(Manner);
crate::restore_copy!(Led);
crate::restore_copy!(Vowel);
crate::restore_copy!(Sing);
