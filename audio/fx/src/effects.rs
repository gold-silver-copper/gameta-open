//! The effects: each a part and one registration. Their classes follow one
//! rule: a stage that sets the balance (level and pan, width, dynamics,
//! equalisation) is `Mix`, kept in a dry render; one that colours, moves,
//! cuts or places the sound (drive, filters, delays, rooms, modulation,
//! tape, amps, sends) is `Effect`, left out of it. One dynamics stage is the
//! exception: the gate, whose use in a song is to cut (chops, a stutter), is
//! `Effect`, so a dry render plays what it would cut; the compressor, the
//! follower, the ducker and the limiter, which set the balance, are `Mix`.
//! A placement on a mix stage that is the wet's (a take put on a side, a band
//! folded to mono) is not a kind of its own: the song marks the port
//! (`SongBuilder::drop_bound_dry`), and a dry render holds it at its default.
//! Parts with a free-running clock (the room's
//! wander, the chorus's, phaser's and ensemble's sweeps) run on engine time:
//! on through a seek or a loop, as a hardware unit's would; a sweep locked
//! to the song is a song-clock source on a port.
//!
//! A path beside a drive or a width that is to sum with it (a parallel drive
//! bus, a dry blend) goes through the part's dry twin, registered here too:
//! `source -> DriveDry` beside `source -> Drive`, given the same `CROSSOVER`.
//! The drive's and width's crossovers turn the phase even when neutral; a dry
//! path without the twin cancels them at the crossover. Every other part's
//! twin is a plain delay of its latency, which the graph already adds.

use crate::effect;
use dsp::Dry;
use dsp::filter::Mode;

effect!(
    /// A mono drive: an oversampled tanh over a crossover, the sub kept clean.
    pub Drive = dsp::Drive, Effect, dsp::Drive::new;
    DRIVE: Ratio, CROSSOVER: Hz, TONE: Ratio
);
effect!(
    /// A stereo drive (one per side, one table).
    pub StereoDrive = dsp::Stereo<dsp::Drive>, Effect, |r| dsp::Stereo::new(|| dsp::Drive::new(r));
    DRIVE: Ratio = dsp::Stereo::both(dsp::Drive::DRIVE),
    CROSSOVER: Hz = dsp::Stereo::both(dsp::Drive::CROSSOVER),
    TONE: Ratio = dsp::Stereo::both(dsp::Drive::TONE)
);
effect!(
    /// A drive's dry twin: the path beside a [`Drive`] that sums with it
    /// coherently (give it the drive's `CROSSOVER`).
    pub DriveDry = dsp::DriveDry, Mix, |r| dsp::Drive::new(r).twin();
    CROSSOVER: Hz = dsp::Drive::CROSSOVER.moved(0)
);
effect!(
    /// A stereo drive's dry twin (give it the drive's `CROSSOVER`).
    pub StereoDriveDry = dsp::Stereo<dsp::DriveDry>, Mix,
    |r| dsp::Stereo::new(|| dsp::Drive::new(r).twin());
    CROSSOVER: Hz = dsp::Stereo::both(dsp::Drive::CROSSOVER.moved(0))
);
effect!(
    /// A state-variable low-pass whose cutoff and Q move every sample.
    pub Filter = dsp::Svf, Effect, |r| dsp::Svf::new(r, 1_000.0, 0.707);
    CUTOFF: Hz, Q: Ratio
);
effect!(
    /// A stereo state-variable low-pass (a side each, one table): a tape
    /// teased under a falling corner, a band muffled.
    pub LowPass = dsp::Stereo<dsp::Svf>, Effect,
    |r| dsp::Stereo::new(|| dsp::Svf::new(r, 1_000.0, 0.707));
    CUTOFF: Hz = dsp::Stereo::both(dsp::Svf::CUTOFF),
    Q: Ratio = dsp::Stereo::both(dsp::Svf::Q)
);
effect!(
    /// A stereo state-variable high-pass: the lows taken out of a build.
    pub HighPass = dsp::Stereo<dsp::Svf>, Effect,
    |r| dsp::Stereo::new(|| dsp::Svf::new(r, 200.0, 0.707).mode(dsp::SvfMode::High));
    CUTOFF: Hz = dsp::Stereo::both(dsp::Svf::CUTOFF),
    Q: Ratio = dsp::Stereo::both(dsp::Svf::Q)
);
effect!(
    /// A stereo state-variable band-pass: a tape heard through a narrow band.
    pub BandPass = dsp::Stereo<dsp::Svf>, Effect,
    |r| dsp::Stereo::new(|| dsp::Svf::new(r, 1_000.0, 0.707).mode(dsp::SvfMode::Band));
    CUTOFF: Hz = dsp::Stereo::both(dsp::Svf::CUTOFF),
    Q: Ratio = dsp::Stereo::both(dsp::Svf::Q)
);
effect!(
    /// A transistor ladder low-pass.
    pub Ladder = dsp::Ladder, Effect, |r| dsp::Ladder::new(r, 1_000.0, 0.0);
    CUTOFF: Hz, RES: Ratio, DRIVE: Gain
);
effect!(
    /// A parametric EQ band (a bell).
    pub Band = dsp::Biquad, Mix, |r| dsp::Biquad::new(Mode::Peak, r);
    FREQ: Hz, Q: Ratio, GAIN: Db
);
effect!(
    /// A sample-true stereo gate, keyable.
    pub Gate = dsp::Gate, Effect, dsp::Gate::new;
    THRESHOLD: Db, HYSTERESIS: Db, HOLD: Seconds, ATTACK: Seconds, RELEASE: Seconds
);
effect!(
    /// A stereo echo with a high-passed feedback path.
    pub Echo = dsp::Echo, Effect, dsp::Echo::new;
    TIME: Seconds, FEEDBACK: Ratio, LOW: Hz, TONE: Hz, PING: Ratio
);
effect!(
    /// A stereo room.
    pub Room = dsp::Reverb, Effect, dsp::Reverb::new;
    DECAY: Seconds, DAMP: Ratio, BASS: Ratio, PREDELAY: Seconds, EARLY: Ratio, LOW_CUT: Hz,
    FREEZE: Ratio, SIZE: Ratio
);
effect!(
    /// A mono crusher.
    pub Crush = dsp::Crush, Effect, dsp::Crush::new;
    RATE: Hz, BITS: Ratio
);
effect!(
    /// Stereo width over a crossover.
    pub Width = dsp::Width, Mix, dsp::Width::new;
    WIDTH: Ratio, CROSSOVER: Hz, WIDEN: Ratio, LOW: Ratio
);
effect!(
    /// A width's dry twin: the path beside a [`Width`] that sums with it
    /// coherently (give it the width's `CROSSOVER`).
    pub WidthDry = dsp::WidthDry, Mix, |r| dsp::Width::new(r).twin();
    CROSSOVER: Hz = dsp::Width::CROSSOVER.moved(0)
);
effect!(
    /// A stereo compressor, keyable.
    pub Compressor = dsp::Compressor, Mix, dsp::Compressor::new;
    THRESHOLD: Db, RATIO: Ratio, ATTACK: Seconds, RELEASE: Seconds, KNEE: Db, MAKEUP: Db
);
effect!(
    /// A three-band compressor that presses both ways (a bass bus's).
    pub Ott = dsp::Ott, Effect, dsp::Ott::new;
    DEPTH: Gain, TIME: Ratio, UP: Gain, DOWN: Gain, LOW: Db, MID: Db, HIGH: Db, OUT: Db
);
effect!(
    /// A stereo envelope follower with a control signal.
    pub Follower = dsp::Follower, Mix, dsp::Follower::new;
    ATTACK: Seconds, RELEASE: Seconds, MODE: Ratio
);
effect!(
    /// A stereo ducker driven by onsets.
    pub Ducker = dsp::Ducker, Mix, dsp::Ducker::new;
    DEPTH: Ratio, RELEASE: Seconds
);
effect!(
    /// Gain, balance and a mono sum.
    pub Utility = dsp::Utility, Mix, |_| dsp::Utility::default();
    GAIN: Db, BALANCE: Ratio, MONO: Ratio
);
effect!(
    /// The master chain: low cut, low shelf, glue, a clip at twice the rate,
    /// a true-peak limiter ([`dsp::Master`]): what a song's mix goes out
    /// through ([`crate::desk::master`] sets it).
    pub Master = dsp::Master, Mix, dsp::master;
    LOW_CUT: Hz = dsp::master::keys::LOW_CUT,
    LOW_Q: Ratio = dsp::master::keys::LOW_Q,
    SHELF_HZ: Hz = dsp::master::keys::SHELF_HZ,
    SHELF_Q: Ratio = dsp::master::keys::SHELF_Q,
    SHELF_DB: Db = dsp::master::keys::SHELF_DB,
    GLUE_DB: Db = dsp::master::keys::GLUE_DB,
    RATIO: Ratio = dsp::master::keys::RATIO,
    ATTACK: Seconds = dsp::master::keys::ATTACK,
    RELEASE: Seconds = dsp::master::keys::RELEASE,
    KNEE: Db = dsp::master::keys::KNEE,
    MAKEUP: Db = dsp::master::keys::MAKEUP,
    DRIVE: Ratio = dsp::master::keys::DRIVE,
    CLIP_CEILING: Db = dsp::master::keys::CLIP_CEILING,
    CEILING: Db = dsp::master::keys::CEILING,
    LIMIT_RELEASE: Seconds = dsp::master::keys::LIMIT_RELEASE
);
effect!(
    /// A send into a return (a room, an echo): a gain and a balance whose
    /// path is all effect, so a dry song leaves it silent ([`dsp::Send`]).
    pub Send = dsp::Send, Effect, |_| dsp::Send::default();
    GAIN: Db = dsp::Utility::GAIN.moved(0),
    BALANCE: Ratio = dsp::Utility::BALANCE.moved(0)
);
effect!(
    /// A look-ahead true-peak limiter.
    pub Limiter = dsp::Limiter, Mix, dsp::Limiter::new;
    CEILING: Db, RELEASE: Seconds
);
effect!(
    /// A stereo phaser.
    pub Phaser = dsp::Phaser, Effect, dsp::Phaser::new;
    RATE: Hz, DEPTH: Ratio, CENTER: Hz, FEEDBACK: Ratio, MIX: Ratio
);
effect!(
    /// A stereo chorus or flanger.
    pub Chorus = dsp::Chorus, Effect, dsp::Chorus::new;
    RATE: Hz, DEPTH: Ratio, DELAY: Seconds, FEEDBACK: Ratio, MIX: Ratio
);
effect!(
    /// A string machine's ensemble.
    pub Ensemble = dsp::Ensemble, Effect, dsp::Ensemble::new;
    AMOUNT: Ratio, DEPTH: Ratio
);
effect!(
    /// A tape's colour.
    pub Tape = dsp::Tape, Effect, dsp::Tape::new;
    AMOUNT: Ratio
);
effect!(
    /// A worn record's dust: crackle and hiss over what plays.
    pub Dust = dsp::Dust, Effect, dsp::Dust::new;
    DENSITY: Hz, LEVEL: Db, HISS: Db
);
effect!(
    /// A guitar amp (its triodes at four times the rate).
    pub Amp = dsp::Amp, Effect, dsp::Amp::new;
    GAIN: Ratio, TIGHT: Ratio, BOOST: Db, BASS: Ratio, MID: Ratio, TREBLE: Ratio,
    PRESENCE: Ratio, LEVEL: Gain
);
effect!(
    /// A guitar amp into its cab on each side (a double-tracked guitar's two
    /// takes, each through its own), one table for both.
    pub StereoRig = dsp::Stereo<dsp::Rig>, Effect,
    |r| dsp::Stereo::new(|| dsp::Series(dsp::Amp::new(r), dsp::Cab::new(r)));
    GAIN: Ratio = dsp::Stereo::both(dsp::Rig::first(dsp::Amp::GAIN)),
    TIGHT: Ratio = dsp::Stereo::both(dsp::Rig::first(dsp::Amp::TIGHT)),
    BOOST: Db = dsp::Stereo::both(dsp::Rig::first(dsp::Amp::BOOST)),
    BASS: Ratio = dsp::Stereo::both(dsp::Rig::first(dsp::Amp::BASS)),
    MID: Ratio = dsp::Stereo::both(dsp::Rig::first(dsp::Amp::MID)),
    TREBLE: Ratio = dsp::Stereo::both(dsp::Rig::first(dsp::Amp::TREBLE)),
    PRESENCE: Ratio = dsp::Stereo::both(dsp::Rig::first(dsp::Amp::PRESENCE)),
    LEVEL: Gain = dsp::Stereo::both(dsp::Rig::first(dsp::Amp::LEVEL)),
    MIC: Ratio = dsp::Stereo::both(dsp::Rig::second(dsp::Cab::MIC)),
    CONE: Ratio = dsp::Stereo::both(dsp::Rig::second(dsp::Cab::CONE)),
    LOW: Hz = dsp::Stereo::both(dsp::Rig::second(dsp::Cab::LOW))
);
effect!(
    /// A guitar amp into its cab.
    pub Rig = dsp::Rig, Effect, |r| dsp::Series(dsp::Amp::new(r), dsp::Cab::new(r));
    GAIN: Ratio = dsp::Rig::first(dsp::Amp::GAIN),
    TIGHT: Ratio = dsp::Rig::first(dsp::Amp::TIGHT),
    BOOST: Db = dsp::Rig::first(dsp::Amp::BOOST),
    BASS: Ratio = dsp::Rig::first(dsp::Amp::BASS),
    MID: Ratio = dsp::Rig::first(dsp::Amp::MID),
    TREBLE: Ratio = dsp::Rig::first(dsp::Amp::TREBLE),
    PRESENCE: Ratio = dsp::Rig::first(dsp::Amp::PRESENCE),
    LEVEL: Gain = dsp::Rig::first(dsp::Amp::LEVEL),
    MIC: Ratio = dsp::Rig::second(dsp::Cab::MIC),
    CONE: Ratio = dsp::Rig::second(dsp::Cab::CONE),
    LOW: Hz = dsp::Rig::second(dsp::Cab::LOW)
);
