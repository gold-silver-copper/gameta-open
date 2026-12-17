//! The master stage: what every mix goes through last so it sounds finished,
//! as dense as its kind of music is made and never over its ceiling. A series
//! of parts: a low cut, a low shelf, a glue compressor that listens to the
//! band without its lows, a soft clip at twice the rate, and the true-peak
//! limiter.

use crate::combine::{Oversampled, Series, Stereo};
use crate::dynamics::{Compressor, Limiter};
use crate::filter::{Biquad, Mode};
use crate::part::{Part, Table};
use crate::shape::AdaaSoftClip;

/// What the glue listens to has its lows cut under this (Hz), as a mix bus's
/// compressor is set: a long low note or a kick's thump does not push the
/// whole band down. What it presses is still the whole band.
const SIDE_CUT: f32 = 90.0;
/// dB under the limiter's ceiling the clip's own ceiling sits at full drive.
const DRIVE_DB: f32 = 3.0;

/// The glue: a [`Compressor`] keyed by its own input with the lows cut.
#[derive(Clone, Debug)]
pub struct Glue {
    comp: Compressor,
    side: [Biquad; 2],
}

impl Glue {
    pub fn new(rate: f32) -> Glue {
        Glue {
            comp: Compressor::new(rate),
            side: [Biquad::highpass(rate, SIDE_CUT, 0.7); 2],
        }
    }
}

impl Part for Glue {
    type Frame = [f32; 2];
    const PARAMS: Table = Compressor::TABLE;

    fn set(&mut self, p: &[f32]) {
        self.comp.set(p);
    }

    fn track(&mut self, p: &[f32]) {
        self.comp.track(p);
    }

    fn run(&mut self, [l, r]: [f32; 2]) -> [f32; 2] {
        let [sl, sr] = &mut self.side;
        let key = [sl.run(l), sr.run(r)];
        self.comp.run_keyed([l, r], key)
    }

    fn reset(&mut self) {
        self.comp.reset();
        self.side.iter_mut().for_each(Biquad::reset);
    }

    fn quiet(&self) -> bool {
        self.comp.quiet() && self.side.iter().all(Biquad::quiet)
    }
}

/// A soft clip whose ceiling is `CEILING` dB, driven by `DRIVE` 0..1: at 0 it
/// is not there (the sound passes as it is); driven, what lies within 6 dB
/// under its ceiling is bent, with antiderivative antialiasing. Run at twice
/// the rate ([`Oversampled`]), so what it adds over half the rate is taken
/// out before it comes back down.
#[derive(Clone, Debug, Default)]
pub struct Clip {
    top: f32,
    clip: AdaaSoftClip,
}

crate::params!(Clip {
    DRIVE: Ratio = Block(0.0, 1.0, 0.0),
    CEILING: Db = Block(-24.0, 0.0, -1.0),
});

impl Part for Clip {
    type Frame = f32;
    const PARAMS: Table = Clip::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [drive, ceiling, ..] = *p {
            self.top = if drive > 0.0 {
                10f32.powf((ceiling - drive * DRIVE_DB) / 20.0)
            } else {
                0.0
            };
            if self.top == 0.0 {
                self.clip.reset();
            }
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        if self.top <= 0.0 {
            return x;
        }
        self.clip.run(x / self.top) * self.top
    }

    fn reset(&mut self) {
        self.clip.reset();
    }

    fn quiet(&self) -> bool {
        self.clip.quiet()
    }
}

/// The master's two filters: low cut, then low shelf.
type Tone = Series<Stereo<Biquad>, Stereo<Biquad>>;
/// Its filters, then the glue.
type Glued = Series<Tone, Glue>;
/// Those, then the clip at twice the rate.
type Clipped = Series<Glued, Stereo<Oversampled<2, Clip>>>;

/// The master chain: low cut, low shelf, glue, clip at twice the rate,
/// limiter. Its latency is the clip's oversampler's and the limiter's.
pub type Master = Series<Clipped, Limiter>;

// (`MasterSettings::values` gives every one of the master's parameters.)
const _: () = assert!(<Master as Part>::PARAMS.len() == 16);

/// The master's parameters, each by the key of the part it belongs to.
pub mod keys {
    use super::*;
    use crate::part::{Key, unit};

    const fn tone<U>(k: Key<Tone, U>) -> Key<Master, U> {
        Master::first(Clipped::first(Glued::first(k)))
    }
    const fn glue<U>(k: Key<Compressor, U>) -> Key<Master, U> {
        Master::first(Clipped::first(Glued::second(k.moved::<Glue>(0))))
    }
    const fn clip<U>(k: Key<Clip, U>) -> Key<Master, U> {
        Master::first(Clipped::second(Stereo::both(Oversampled::inner(k))))
    }

    pub const LOW_CUT: Key<Master, unit::Hz> = tone(Tone::first(Stereo::both(Biquad::FREQ)));
    pub const LOW_Q: Key<Master, unit::Ratio> = tone(Tone::first(Stereo::both(Biquad::Q)));
    pub const SHELF_HZ: Key<Master, unit::Hz> = tone(Tone::second(Stereo::both(Biquad::FREQ)));
    pub const SHELF_Q: Key<Master, unit::Ratio> = tone(Tone::second(Stereo::both(Biquad::Q)));
    pub const SHELF_DB: Key<Master, unit::Db> = tone(Tone::second(Stereo::both(Biquad::GAIN)));
    pub const GLUE_DB: Key<Master, unit::Db> = glue(Compressor::THRESHOLD);
    pub const RATIO: Key<Master, unit::Ratio> = glue(Compressor::RATIO);
    pub const ATTACK: Key<Master, unit::Seconds> = glue(Compressor::ATTACK);
    pub const RELEASE: Key<Master, unit::Seconds> = glue(Compressor::RELEASE);
    pub const KNEE: Key<Master, unit::Db> = glue(Compressor::KNEE);
    pub const MAKEUP: Key<Master, unit::Db> = glue(Compressor::MAKEUP);
    pub const DRIVE: Key<Master, unit::Ratio> = clip(Clip::DRIVE);
    pub const CLIP_CEILING: Key<Master, unit::Db> = clip(Clip::CEILING);
    pub const CEILING: Key<Master, unit::Db> = Master::second(Limiter::CEILING);
    pub const LIMIT_RELEASE: Key<Master, unit::Seconds> = Master::second(Limiter::RELEASE);
}

/// A master at `rate`, set as `settings` says (drive it with
/// [`MasterSettings::values`]).
pub fn master(rate: f32) -> Master {
    let low = Stereo::new(|| Biquad::new(Mode::Highpass, rate));
    let shelf = Stereo::new(|| Biquad::new(Mode::LowShelf, rate));
    let clip = Stereo::new(|| Oversampled::new(Clip::default()));
    Series(
        Series(Series(Series(low, shelf), Glue::new(rate)), clip),
        Limiter::new(rate),
    )
}

/// How a [`Master`] is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasterSettings {
    /// Rumble cut (Hz): below the lowest note anything plays.
    pub low_cut: f32,
    /// A low shelf at `shelf_hz` of `shelf_db` dB (weight, or less mud).
    pub shelf_hz: f32,
    pub shelf_db: f32,
    /// The glue compressor's threshold (dB, of the band with its lows cut),
    /// ratio, soft knee (dB wide) and make-up gain (dB). At a ratio of 1 the
    /// glue does nothing.
    pub glue_db: f32,
    pub ratio: f32,
    pub knee: f32,
    pub makeup_db: f32,
    /// How hard the soft clip before the limiter is driven, 0..1: 0 is none
    /// at all; more lowers the clip's ceiling under the limiter's, by 3 dB at 1.
    pub drive: f32,
    /// The limiter's ceiling (dB of true peak).
    pub ceiling_db: f32,
}

impl MasterSettings {
    /// A band mix pressed lightly, no clip, true peaks under -1 dB.
    pub const BAND: MasterSettings = MasterSettings {
        low_cut: 28.0,
        shelf_hz: 90.0,
        shelf_db: 0.0,
        glue_db: -10.5,
        ratio: 2.5,
        knee: 6.0,
        makeup_db: 0.0,
        drive: 0.0,
        ceiling_db: -1.0,
    };

    /// A melodic world pressed for breakcore (the owner's melodic exports:
    /// about -10 LUFS, a crest of 9 to 10 dB): glued hard, its clip driven,
    /// two decibels more sub.
    pub const MELODIC: MasterSettings = MasterSettings {
        shelf_db: 2.0,
        glue_db: -22.0,
        ratio: 4.0,
        makeup_db: 11.0,
        drive: 1.0,
        ..MasterSettings::BAND
    };

    /// A dark world (industrial, war metal, speedcore: a crest of 7.5 to
    /// 8.5 dB, driven): glued as the melodic is, pushed three decibels
    /// further into its clip and limiter, three decibels more sub.
    pub const DARK: MasterSettings = MasterSettings {
        shelf_db: 3.0,
        glue_db: -22.0,
        ratio: 4.0,
        makeup_db: 14.0,
        drive: 1.0,
        ..MasterSettings::BAND
    };

    /// Breakcore's worlds, each set against the owner's exports of it
    /// (their whole songs' and their drops' loudness and crest, read on
    /// the music writer's songs). In each the clip does the pressing: the
    /// glue (from -12 dB) and the limiter all but rest. The clip's drive is
    /// what sets the crest: more drive lowers its ceiling, and so the
    /// song's peaks, with its body, so less of it is both louder and
    /// punchier.
    ///
    /// Dark: two thirds driven (at full drive its drops sat at a crest
    /// of 6 to 7 dB and the whole song under 8, against his 8 to 9),
    /// four and a half decibels more sub.
    pub const BREAKCORE_DARK: MasterSettings = MasterSettings {
        glue_db: -12.0,
        makeup_db: 3.5,
        shelf_db: 4.5,
        drive: 0.66,
        ..MasterSettings::DARK
    };
    /// Melodic: half driven, half a decibel less made up (its drops at
    /// a crest of 9 dB, his 7.7 to 9; the whole song 9.7 to 10.7, his 9.4
    /// to 10.8).
    pub const BREAKCORE_MELODIC: MasterSettings = MasterSettings {
        glue_db: -12.0,
        makeup_db: 3.0,
        drive: 0.5,
        ..MasterSettings::MELODIC
    };
    /// Witch house: driven fully, as his are pressed hardest of all (its
    /// drops at a crest of 6 dB, his 5 to 6).
    pub const BREAKCORE_WITCH: MasterSettings = MasterSettings {
        glue_db: -12.0,
        makeup_db: 9.0,
        ..MasterSettings::MELODIC
    };
    /// Metal: the dark master three decibels less made up.
    pub const BREAKCORE_METAL: MasterSettings = MasterSettings {
        makeup_db: 11.0,
        ..MasterSettings::DARK
    };

    /// The master's values, in its table's order (each written through the
    /// key of the part it belongs to, so a stage moved in the chain cannot
    /// set another's).
    pub fn values(&self) -> [f32; 16] {
        use keys::*;
        let s = self;
        let mut v = Master::PARAMS.defaults();
        for (key, x) in [
            (LOW_CUT.index(), s.low_cut),
            (LOW_Q.index(), 0.7),
            (SHELF_HZ.index(), s.shelf_hz),
            (SHELF_Q.index(), 0.7),
            (SHELF_DB.index(), s.shelf_db),
            (GLUE_DB.index(), s.glue_db),
            (RATIO.index(), s.ratio),
            (ATTACK.index(), 0.012),
            (RELEASE.index(), 0.18),
            (KNEE.index(), s.knee),
            (MAKEUP.index(), s.makeup_db),
            (DRIVE.index(), s.drive),
            (CLIP_CEILING.index(), s.ceiling_db),
            (CEILING.index(), s.ceiling_db),
            (LIMIT_RELEASE.index(), 0.12),
        ] {
            if let Some(slot) = v.get_mut(usize::from(key)) {
                *slot = x;
            }
        }
        std::array::from_fn(|i| v.get(i).copied().unwrap_or(0.0))
    }
}
