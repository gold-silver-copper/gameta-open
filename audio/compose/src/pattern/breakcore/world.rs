//! Worlds: what a song is a song of. One typed choice sets together what
//! the old app's styles and rulebooks set together: the tempo band, the
//! band and its modes, the breaks and how they went to tape, the low end,
//! the form's norm and its openings, how hard the editor works, the master.

use super::contrast::{self, Band};
use super::{BassLine, BcGroup, Family, KickSound, Kind, Kits, Opening, Sec};
use crate::pattern::draw::{Key, Takes};
use crate::pattern::score::Chain;
use crate::pattern::time::Refused;
use Family::{Amen, Doom, Gravity, HalfTime, Machine, Noise, Stomp, Trap};
use KickSound::{Boom, DistortedPunch, Gabber, Hard, Punch, Speedcore, Terror};
use Kind::{
    Barrage, Crush, Cut, Gate, Loop, Repitch, Reverse, Roll, Smear, Staircase, Stop, Stutter, Swap,
    Threes,
};
use Kits::{Stage, Tight, Tr808, Tr909};
use Opening::{BassFirst, Cold, HookFirst, Mislead, Rise};
use Sec::{Assault, Breakdown, Build, End, FalseEnd, Finale, Half, Outro, Slam, Switch};
use dsp::MasterSettings;
use dsp::lowend::Cure;
use synth::fx::desk::{Space, Staged};
use synth::instruments::node::band::{self, BandPreset};

/// A world. Append in editor order; draw keys live in the recipes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum World {
    /// Dark, industrial: bowed strings, gabber, 185 to 205.
    Dark,
    /// Witch house: glass and the witch voice over dark pads, the 808,
    /// slower (160 to 176), the breaks dark and worn.
    Witch,
    /// Metal: the thall writer's riff, attacked by the breaks (125 to
    /// 145): the stomp leading, slams where everything hits together.
    Metal,
    /// Melodic, IDM: a music box, vibes or an electric piano over keys
    /// comping and air pads (185 to 200), the amen leading, smeared and
    /// reversed more than crushed.
    Melodic,
    /// Blackgaze: a wall of tremolo-picked guitars high up in a major key,
    /// a bass under it, a line on top, a long room (160 to 180), the blast
    /// leading the breaks.
    Gaze,
    /// War metal: tremolo-picked power chords crawling by semitones in a
    /// phrygian or locrian key, the blast leading, fast (215 to 245).
    War,
    Mashcore,
    Lolicore,
    Neurofunk,
    Raggacore,
}

impl World {
    /// In editor order. The separate "drawn" choice selects from these.
    pub const ALL: [Self; 10] = [
        Self::Dark,
        Self::Witch,
        Self::Metal,
        Self::Melodic,
        Self::Gaze,
        Self::War,
        Self::Mashcore,
        Self::Lolicore,
        Self::Neurofunk,
        Self::Raggacore,
    ];

    pub(super) const NAMES: &'static [&'static str] = &{
        let mut names = ["drawn"; Self::ALL.len() + 1];
        // Fill from the end so the first slot stays "drawn".
        let mut worlds = Self::ALL.as_slice();
        let mut slots = names.as_mut_slice();
        while let ([more @ .., world], [rest @ .., name]) = (worlds, slots) {
            assert!(*world as usize == more.len());
            *name = world.spec().name;
            worlds = more;
            slots = rest;
        }
        names
    };
}

impl Key for World {
    fn key(self) -> u64 {
        self.spec().key
    }
}

type Choices<T> = &'static [(T, u32)];

/// A band's theme plays under the finale and a drawn section; another
/// writer's riff is attacked under every hard section and owns the bass.
#[derive(Clone, Copy)]
pub(super) enum Writer {
    Band(&'static Band),
    Thall,
    Wall {
        harmony: fn(&Takes<BcGroup>) -> Result<contrast::Harmony, Refused>,
        theme: fn(&contrast::Harmony) -> Result<contrast::Theme, Refused>,
    },
}

#[derive(Clone, Copy)]
pub(super) enum Rewrite {
    Plain,
    SlamBuilds,
    HalfAssaults,
}

pub(super) struct WorldSpec {
    name: &'static str,
    key: u64,
    /// The song's tempo, from and to.
    pub tempo: (u32, u32),
    pub writer: Writer,
    /// Which break leads, as drawn (witch house led by its own: the trap
    /// and half-time breaks, slowed; doom's crawl now and then).
    pub leads: Choices<Family>,
    /// Which break has the switch, as drawn (never the lead's).
    pub others: Choices<Family>,
    /// Override the break family's own kits.
    pub kits: Option<Choices<Kits>>,
    /// How the breaks go to tape over the family sheet: the room send
    /// range (dB) and the highest the tone's corner may be (Hz).
    pub room: (f64, f64),
    pub tone: f64,
    /// How hard the editor works: its sections' heat scaled.
    pub heat: f64,
    pub kicks: Choices<KickSound>,
    /// How its editor's hand leans: a kind's weight times this (dark leans
    /// on the crush, the kick barrage, the repitch and threes; witch house
    /// on threes, the loop and the smear).
    pub lean: &'static [(Kind, f64)],
    pub openings: Choices<Opening>,
    /// How often a hard section of its songs is a bar or a few short or
    /// over (the bars off, each with its weight): the cut-up worlds often
    /// and by more, the heavy ones now and then, and the worlds that sing
    /// (witch house, the melodic, blackgaze) never: their phrases are whole.
    pub odd: Choices<i64>,
    /// Its norm's name.
    pub norm_name: &'static str,
    /// The form's norm after the opening, the finale last but one (it
    /// takes what the song is short of) and the end last.
    pub norm: &'static [(Sec, i64)],
    /// The levels (dB) its parts are mixed at, each set against his
    /// exports of the nearest world by `examples/ears.rs` (gen1/STEPS.md
    /// carries the readings).
    pub levels: Levels,
    /// The sub's strip (dB).
    pub sub: f32,
    /// Where the break decks are cut below (Hz): metal's at 300 Hz (the
    /// gabber is the kick, and the riff's body is the guitars').
    pub break_floor: Option<f32>,
    /// Where the break decks' top is rolled off (Hz): witch house's darker,
    /// its 1.2 to 4 kHz 4 to 6 dB over all four of his witch exports'.
    pub open: f32,
    pub play: Treatment,
}

/// Production and arrangement shared by related worlds.
pub(super) struct Treatment {
    /// How the theme went to tape: a big room, a light compressor, a little
    /// drive and wear; a riff driven as its own bus drives it, in a
    /// smaller room.
    pub theme_chain: Chain,
    /// Whether the sub glides into each next note (the witch 808).
    pub glides: bool,
    pub sound: BandPreset,
    pub rewrite: Rewrite,
    /// Alternative to the riff in drops and switches.
    pub drop_bass: BassLine,
    pub low_pair: (Cure, f32),
    pub crush: bool,
    pub sing_drops: bool,
    pub long_room: bool,
    /// The whole mix's trim into the master (dB): war and melodic 0.4 to
    /// 1.5 LU over his on the morning check's seeds, and their master's glue
    /// gave back what came off inside the mix.
    pub trim: f32,
    /// How deep the song's arc is, in decibels into the master. Each
    /// world's master holds its hard sections together by its own glue: a
    /// decibel taken off before it is some 0.2 of one after it in metal's,
    /// 0.4 in the dark one (more the further down, as the glue lets go)
    /// and 0.9 in witch house's. So each is set for the same arc heard:
    /// the finale some 2 LU over the first hard section, by the `arc`
    /// example on seeds 1 to 6. (At 6 dB the dark worlds read 3.2 LU and
    /// war 3.8, and the whole song 1.5 to 2 LU quieter; metal at 8 read
    /// 1.9.)
    pub arc: Arc,
    /// The instruments writer's typed breakcore masters
    /// (`s5/master-report.md`: the clip's drive, not the glue, held every
    /// peak 3 dB under the ceiling); war metal on the dark one (its glue
    /// from -12 dB), blackgaze on the dark one, each read against his
    /// exports with `examples/ears.rs`.
    pub master: MasterSettings,
}

impl Treatment {
    /// The room the desk sends into, and what of it is cut below (Hz):
    /// blackgaze's six seconds, large, nothing under 400 Hz (the lab's).
    /// The stage under the strips is a studio's live room except in
    /// blackgaze, whose six seconds no live room rings. Only reverb there;
    /// nothing stands anywhere.
    pub(super) fn room(&self) -> (Space, f32, Option<Staged>) {
        if self.long_room {
            (Space::LONG, 400.0, None)
        } else {
            let space = Space {
                decay: 1.8,
                damp: 0.5,
                ..Space::default()
            };
            (space, 300.0, Some(Staged::live()))
        }
    }
}

/// A world's arc, in decibels into the master: how far under the finale
/// its first hard section goes in, how far the last one before the finale,
/// and how much further down than its own level a breakdown goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Arc {
    pub first: f32,
    pub last: f32,
    pub down: f32,
}

/// The levels (dB) a world's parts are mixed at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Levels {
    /// The theme's lead stem and its band's.
    pub lead: f32,
    pub band: f32,
    /// The live pad and the hook tape.
    pub pad: f32,
    pub hook: f32,
    /// Added to every break deck's own level.
    pub decks: f32,
    /// The theme's stems' room send.
    pub room: f32,
    /// How much of a quiet section's own level (into the master) the world
    /// keeps: his metal exports hold 0.4 to 3 LU between sections, the
    /// others 5 to 7.
    pub quiet: f32,
}

impl Levels {
    pub const PLAIN: Levels = Levels {
        lead: -6.0,
        band: -7.0,
        pad: -14.0,
        hook: -4.0,
        decks: 0.0,
        room: -12.0,
        quiet: 1.0,
    };
}

const DRIVEN: Chain = Chain {
    room: -16.0,
    decay: 0.9,
    size: 0.5,
    threshold: -18.0,
    ratio: 4.0,
    makeup: 6.0,
    drive: 0.5,
    wear: 0.1,
    tone: 10_000.0,
};

// (The wall goes to tape driven, its room the desk's.)
const WALL: Chain = Chain {
    room: -14.0,
    decay: 1.5,
    size: 0.8,
    threshold: -20.0,
    ratio: 3.0,
    makeup: 4.0,
    drive: 0.3,
    wear: 0.05,
    tone: 11_000.0,
};

const STUDIO: Treatment = Treatment {
    sound: band::SUB_808,
    rewrite: Rewrite::Plain,
    drop_bass: BassLine::Follow,
    low_pair: (Cure::Off, 0.0),
    glides: false,
    crush: false,
    sing_drops: false,
    long_room: false,
    trim: 0.0,
    theme_chain: Chain {
        room: -8.0,
        decay: 2.2,
        size: 0.8,
        threshold: -22.0,
        ratio: 2.0,
        makeup: 3.0,
        drive: 0.05,
        wear: 0.15,
        tone: 12_000.0,
    },
    arc: Arc {
        first: 4.5,
        last: 1.5,
        down: 2.0,
    },
    master: MasterSettings::BREAKCORE_DARK,
};

const LYRIC: Treatment = Treatment {
    sing_drops: true,
    arc: Arc {
        first: 3.6,
        last: 1.2,
        down: 2.0,
    },
    master: MasterSettings::BREAKCORE_MELODIC,
    ..STUDIO
};

const HEAVY: Treatment = Treatment {
    rewrite: Rewrite::SlamBuilds,
    crush: true,
    theme_chain: DRIVEN,
    arc: Arc {
        first: 8.5,
        last: 2.8,
        down: 4.0,
    },
    master: MasterSettings::BREAKCORE_METAL,
    ..STUDIO
};

impl World {
    pub(super) const fn spec(self) -> &'static WorldSpec {
        match self {
            Self::Dark => &WorldSpec {
                name: "dark",
                key: 1,
                tempo: (185, 205),
                writer: Writer::Band(&contrast::DARK),
                leads: &[(Amen, 6), (Machine, 2), (Noise, 2), (Gravity, 1)],
                others: &[(Machine, 3), (Amen, 3), (Doom, 1), (Noise, 1), (Gravity, 1)],
                kits: None,
                room: (-16.0, -6.0),
                tone: 13_000.0,
                heat: 1.0,
                // (The old app's dark kicks: gabber, the distorted punch,
                // speedcore's and terror's square walls now and then.)
                kicks: &[
                    (Gabber, 4),
                    (Hard, 2),
                    (DistortedPunch, 3),
                    (Speedcore, 2),
                    (Terror, 1),
                ],
                lean: &[(Crush, 2.0), (Barrage, 2.0), (Repitch, 1.3), (Threes, 1.4)],
                openings: &[(Mislead, 2), (Cold, 1), (Rise, 1)],
                odd: &[(0, 6), (1, 1), (2, 1)],
                norm_name: "dark norm",
                norm: &[
                    (Sec::Drop, 32),
                    (Switch, 16),
                    (Assault, 16),
                    (Breakdown, 16),
                    (Build, 4),
                    (FalseEnd, 2),
                    (Finale, 32),
                    (End, 2),
                ],
                // (Dark's breaks 1.5 dB up by the morning check: its 600 Hz to
                // 4 kHz read 1.4 to 4.9 dB under his on seeds 101, 202, 303.)
                levels: Levels {
                    decks: 1.5,
                    ..Levels::PLAIN
                },
                // (e0: dark's a dB down, its 60 to 120 Hz 1.3 to 2.4 dB over his;
                // metal's 3 up, its 20 to 60 Hz 1.2 to 4.7 under once the sub
                // kept off the riff's low semitones.)
                sub: -3.5,
                // (Dark's breaks from 150 Hz (e0): its 60 to 600 Hz read 0.2 to
                // 2.4 dB over his on six seeds where its 600 Hz to 1.2 kHz read
                // under.)
                break_floor: Some(150.0),
                open: 4_000.0,
                play: Treatment {
                    crush: true,
                    low_pair: (Cure::Duck, 2.0),
                    trim: -0.5,
                    ..STUDIO
                },
            },
            Self::Witch => &WorldSpec {
                name: "witch house",
                key: 2,
                tempo: (160, 176),
                writer: Writer::Band(&contrast::WITCH),
                leads: &[(Trap, 4), (HalfTime, 3), (Doom, 1)],
                others: &[(Doom, 3), (Trap, 2), (HalfTime, 2), (Machine, 1)],
                kits: Some(&[(Tr808, 1)]),
                // (More of the room, the top gone.)
                room: (-10.0, -4.0),
                tone: 6_000.0,
                heat: 0.6,
                // (Witch house's 808: the long boom, or a punch.)
                kicks: &[(Boom, 3), (Punch, 1)],
                lean: &[(Threes, 1.4), (Loop, 1.3), (Smear, 1.5)],
                openings: &[(Mislead, 2), (BassFirst, 1), (HookFirst, 1)],
                odd: &[(0, 1)],
                norm_name: "witch norm",
                // (The witch norm: presentation, breakdown, presentation again
                // with the other break, a half-time interlude, the climax, an
                // outro that fades.)
                norm: &[
                    (Sec::Drop, 16),
                    (Breakdown, 16),
                    (Switch, 16),
                    (Half, 8),
                    (Finale, 16),
                    (Outro, 16),
                    (End, 2),
                ],
                // (Witch house's tune 4 dB under the others', its pad 5 and its
                // hook 4, its breaks 6: its 250 Hz to 1.2 kHz read 5 to 10 dB
                // over his witch exports, its snare 8 dB forward of his.)
                // (Its tune 3 dB and its breaks 2 more down by the second ears
                // review: 1.2 to 4 kHz still 4 to 6 dB over his witch exports.)
                levels: Levels {
                    lead: -13.0,
                    band: -11.0,
                    pad: -19.0,
                    hook: -8.0,
                    decks: -8.0,
                    room: -12.0,
                    quiet: 1.0,
                },
                // (Witch 3 dB up by the morning check: its 60 to 250 Hz read 2 to
                // 4 dB under his witch exports on seeds 101, 202 and 303.)
                sub: -3.0,
                break_floor: None,
                open: 2_800.0,
                play: Treatment {
                    rewrite: Rewrite::HalfAssaults,
                    drop_bass: BassLine::Sub,
                    glides: true,
                    low_pair: (Cure::Duck, 2.5),
                    arc: Arc {
                        first: 2.2,
                        last: 0.7,
                        down: 2.0,
                    },
                    master: MasterSettings::BREAKCORE_WITCH,
                    ..STUDIO
                },
            },
            Self::Metal => &WorldSpec {
                name: "metal",
                key: 3,
                tempo: (125, 145),
                writer: Writer::Thall,
                // (Stomp led 11 of 12 seeds at 3 to 1: the blast leads too.)
                leads: &[(Stomp, 2), (Doom, 1), (Gravity, 1)],
                others: &[(Doom, 2), (Gravity, 2), (Amen, 1), (Stomp, 1)],
                kits: None,
                room: (-14.0, -6.0),
                tone: 10_000.0,
                heat: 0.9,
                kicks: &[(Hard, 2), (DistortedPunch, 2), (Gabber, 1)],
                lean: &[(Repitch, 1.4), (Stop, 1.3), (Barrage, 1.5), (Threes, 1.2)],
                // (Never the band alone.)
                openings: &[(Cold, 2), (Rise, 1)],
                odd: &[(0, 5), (1, 1), (2, 1)],
                norm_name: "thall norm",
                // (The thall norm: presentation, slam, presentation, the
                // switch, the riff alone, a slam into the climax, a slam, the
                // climax again, out.)
                norm: &[
                    (Sec::Drop, 8),
                    (Slam, 4),
                    (Sec::Drop, 8),
                    (Switch, 8),
                    (Breakdown, 8),
                    (Slam, 2),
                    (Finale, 16),
                    (Slam, 4),
                    (Finale, 8),
                    (Outro, 4),
                    (End, 2),
                ],
                // (Metal's riff as loud as the break, less 2 dB: its bite read
                // 1 to 2 dB over his metal exports'.)
                // (War metal's wall as metal's riff; his war metal exports hold
                // 0.4 to 3 LU between sections too.)
                // (Metal's riff a dB up and war's wall down by the
                // morning check: metal's 250 Hz to 1.2 kHz read 3 dB under his;
                // war 1.5 down, 0.4 to 0.7 LU over his loudest metal.)
                // (e0: metal's riff a dB more and its breaks 1.5 down, its 250 to
                // 600 Hz 0.5 to 2 dB under his on six seeds, its snare and 4 to 8
                // kHz 0.3 to 2.4 over.)
                levels: Levels {
                    lead: 0.0,
                    band: -3.0,
                    decks: -1.5,
                    quiet: 0.4,
                    ..Levels::PLAIN
                },
                sub: -1.0,
                break_floor: Some(300.0),
                open: 4_000.0,
                play: HEAVY,
            },
            Self::Melodic => &WorldSpec {
                name: "melodic",
                key: 4,
                tempo: (185, 200),
                writer: Writer::Band(&contrast::MELODIC),
                leads: &[(Amen, 3), (HalfTime, 1), (Machine, 1)],
                others: &[(Machine, 2), (Amen, 2), (HalfTime, 1), (Trap, 1)],
                kits: None,
                room: (-16.0, -8.0),
                tone: 12_000.0,
                heat: 0.8,
                // (A melodic song's kick booms or punches; it is not driven.)
                kicks: &[(Boom, 1), (Punch, 1)],
                lean: &[
                    (Smear, 1.8),
                    (Reverse, 1.6),
                    (Barrage, 0.25),
                    (Staircase, 2.0),
                    (Loop, 1.6),
                ],
                openings: &[(Mislead, 2), (HookFirst, 2), (Rise, 1)],
                odd: &[(0, 1)],
                norm_name: "melodic norm",
                // (The melodic norm: the drop, the switch, the theme's breakdown,
                // a build, a false end, the finale, an outro that fades.)
                norm: &[
                    (Sec::Drop, 32),
                    (Switch, 16),
                    (Breakdown, 16),
                    (Build, 4),
                    (FalseEnd, 2),
                    (Finale, 24),
                    (Outro, 8),
                    (End, 2),
                ],
                // (Melodic's tune a dB down by the morning check: 0.2 to 1.5 LU
                // over his on seeds 101, 202 and 303; the rest is its trim.)
                levels: Levels {
                    lead: -1.0,
                    ..Levels::PLAIN
                },
                sub: 1.0,
                break_floor: None,
                open: 4_000.0,
                // (e0: melodic 1.5 and dark 0.5, 0.3 to 1.6 LU over his on six
                // seeds.)
                play: Treatment {
                    trim: -1.5,
                    ..LYRIC
                },
            },
            Self::Gaze => &WorldSpec {
                name: "blackgaze",
                key: 5,
                tempo: (160, 180),
                writer: Writer::Wall {
                    harmony: contrast::gaze_harmony,
                    theme: contrast::gaze,
                },
                leads: &[(Gravity, 3), (Amen, 1)],
                others: &[(Amen, 2), (HalfTime, 1), (Gravity, 1)],
                kits: Some(&[(Stage, 1)]),
                // (A big room on the drums too.)
                room: (-10.0, -4.0),
                tone: 12_000.0,
                heat: 0.7,
                kicks: &[(Punch, 2), (Hard, 1)],
                lean: &[(Smear, 1.5), (Reverse, 1.4), (Roll, 1.3)],
                // (The wall alone first, or risen into.)
                openings: &[(Mislead, 2), (Rise, 1)],
                odd: &[(0, 1)],
                norm_name: "gaze norm",
                // (The gaze norm: the wall attacked, the switch, the wall alone,
                // the climax long, an outro into the room.)
                norm: &[
                    (Sec::Drop, 16),
                    (Switch, 16),
                    (Breakdown, 8),
                    (Build, 4),
                    (Finale, 24),
                    (Outro, 8),
                    (End, 2),
                ],
                // (The wall nearly as loud into the room as to its fader: the
                // lab's gaze band.)
                // (The wall 3 dB under the other leads: at -6 its 1.2 to 4 kHz
                // read 3 dB over his blackgaze export's.)
                // (The second ears review: the wall a thin bright buzz over a
                // blast that did not punch, 20 to 120 Hz starved: the wall 3 dB
                // more down and less into the room, the blast up.)
                // (The instruments writer's recipe against his blackgaze export,
                // s5/gaze-recipe.md: the wall about 11 dB under the kick and
                // nearly dry, the bass and the line about 10 under, the sub level
                // with the kick, the blast standing over the wall.)
                levels: Levels {
                    lead: -15.0,
                    band: -10.0,
                    hook: -6.0,
                    room: -22.0,
                    decks: 1.5,
                    ..Levels::PLAIN
                },
                sub: 0.0,
                break_floor: Some(200.0),
                // (Blackgaze's blast keeps its air: rolled off at 4 kHz it left
                // 8 to 20 kHz 6 dB under his; at 12 kHz its 4 to 8 kHz stood 6 dB
                // over.)
                open: 7_000.0,
                play: Treatment {
                    theme_chain: WALL,
                    long_room: true,
                    ..STUDIO
                },
            },
            Self::War => &WorldSpec {
                name: "war metal",
                key: 6,
                tempo: (215, 245),
                writer: Writer::Wall {
                    harmony: contrast::war_harmony,
                    theme: contrast::war,
                },
                leads: &[(Gravity, 3), (Stomp, 1)],
                others: &[(Gravity, 1), (Doom, 1), (Amen, 1)],
                kits: Some(&[(Stage, 1)]),
                room: (-16.0, -8.0),
                tone: 9_000.0,
                heat: 0.9,
                kicks: &[(Hard, 2), (DistortedPunch, 2), (Speedcore, 1)],
                lean: &[(Barrage, 1.6), (Stutter, 1.3), (Crush, 1.3)],
                openings: &[(Cold, 2), (Rise, 1)],
                odd: &[(0, 6), (1, 1), (2, 1)],
                norm_name: "war norm",
                // (The war norm: the blast through, the switch, the assault, a
                // breakdown, the climax.)
                norm: &[
                    (Sec::Drop, 16),
                    (Switch, 8),
                    (Assault, 16),
                    (Breakdown, 8),
                    (Finale, 24),
                    (End, 2),
                ],
                levels: Levels {
                    lead: -3.5,
                    band: -4.5,
                    decks: -1.5,
                    quiet: 0.4,
                    ..Levels::PLAIN
                },
                // (War's low end is the wall's bass and the kick: the 808 under
                // them only answers.)
                sub: -4.0,
                break_floor: Some(300.0),
                open: 4_000.0,
                play: Treatment {
                    theme_chain: DRIVEN,
                    crush: true,
                    arc: Arc {
                        first: 4.0,
                        last: 1.3,
                        down: 2.5,
                    },
                    trim: -1.0,
                    ..STUDIO
                },
            },
            Self::Mashcore => &WorldSpec {
                name: "mashcore",
                key: 7,
                tempo: (198, 215),
                writer: Writer::Band(&contrast::MASH),
                leads: &[(Machine, 3), (Amen, 3), (Noise, 2)],
                others: &[(Noise, 2), (Gravity, 2), (Amen, 2), (Machine, 2)],
                kits: Some(&[(Tight, 2), (Tr909, 2), (Stage, 1)]),
                room: (-18.0, -10.0),
                tone: 11500.0,
                heat: 1.35,
                kicks: &[(Gabber, 3), (Speedcore, 2), (Terror, 1)],
                lean: &[(Swap, 4.0), (Barrage, 2.5), (Crush, 2.0), (Cut, 1.5)],
                openings: &[(Cold, 3), (HookFirst, 2)],
                odd: &[(0, 3), (1, 1), (2, 1), (3, 1)],
                norm_name: "mashcore norm",
                norm: &[
                    (Sec::Drop, 16),
                    (Switch, 16),
                    (Assault, 16),
                    (FalseEnd, 2),
                    (Build, 4),
                    (Finale, 24),
                    (End, 2),
                ],
                levels: Levels {
                    decks: 1.0,
                    hook: -1.0,
                    ..Levels::PLAIN
                },
                sub: -3.0,
                break_floor: Some(150.0),
                open: 5600.0,
                play: Treatment {
                    theme_chain: DRIVEN,
                    low_pair: (Cure::Duck, 2.5),
                    ..STUDIO
                },
            },
            Self::Lolicore => &WorldSpec {
                name: "lolicore",
                key: 8,
                tempo: (202, 215),
                writer: Writer::Band(&contrast::LOLI),
                leads: &[(Machine, 3), (Amen, 2)],
                others: &[(Trap, 2), (Machine, 3), (Amen, 2)],
                kits: Some(&[(Tr909, 3), (Tight, 1)]),
                room: (-17.0, -9.0),
                tone: 13000.0,
                heat: 1.18,
                kicks: &[(Hard, 3), (Gabber, 2)],
                lean: &[
                    (Stutter, 2.4),
                    (Staircase, 3.0),
                    (Repitch, 2.5),
                    (Roll, 1.8),
                ],
                openings: &[(HookFirst, 4), (Rise, 1)],
                odd: &[(0, 3), (1, 1), (2, 1), (3, 1)],
                norm_name: "lolicore norm",
                norm: &[
                    (Sec::Drop, 16),
                    (Switch, 16),
                    (Breakdown, 8),
                    (Build, 4),
                    (Finale, 32),
                    (Outro, 8),
                    (End, 2),
                ],
                levels: Levels {
                    lead: -4.0,
                    band: -9.0,
                    decks: 1.0,
                    ..Levels::PLAIN
                },
                sub: -2.5,
                break_floor: Some(130.0),
                open: 6200.0,
                play: LYRIC,
            },
            Self::Neurofunk => &WorldSpec {
                name: "neurofunk",
                key: 9,
                tempo: (172, 176),
                writer: Writer::Band(&contrast::NEURO),
                leads: &[(Machine, 4), (HalfTime, 1)],
                others: &[(HalfTime, 3), (Amen, 2), (Machine, 1)],
                kits: Some(&[(Tight, 5), (Tr909, 1)]),
                room: (-24.0, -16.0),
                tone: 14000.0,
                heat: 0.77,
                kicks: &[(Punch, 4), (Hard, 1)],
                lean: &[(Gate, 2.5), (Stop, 1.9), (Roll, 1.6), (Crush, 0.15)],
                openings: &[(BassFirst, 4), (Rise, 1)],
                odd: &[(0, 6), (1, 1), (2, 1)],
                norm_name: "neurofunk norm",
                norm: &[
                    (Sec::Drop, 16),
                    (Half, 8),
                    (Switch, 16),
                    (Breakdown, 8),
                    (Build, 4),
                    (Finale, 24),
                    (End, 2),
                ],
                levels: Levels {
                    room: -20.0,
                    decks: 1.0,
                    pad: -18.0,
                    ..Levels::PLAIN
                },
                sub: -3.0,
                break_floor: Some(110.0),
                open: 7500.0,
                play: Treatment {
                    sound: band::REESE,
                    glides: true,
                    low_pair: (Cure::Duck, 1.5),
                    ..STUDIO
                },
            },
            Self::Raggacore => &WorldSpec {
                name: "raggacore",
                key: 10,
                tempo: (185, 198),
                writer: Writer::Band(&contrast::RAGGA),
                leads: &[(Amen, 6), (HalfTime, 1)],
                others: &[(HalfTime, 4), (Trap, 2), (Amen, 1)],
                kits: Some(&[(Stage, 3), (Tr808, 1)]),
                room: (-14.0, -7.0),
                tone: 9500.0,
                heat: 0.95,
                kicks: &[(Boom, 4), (Punch, 1)],
                lean: &[(Threes, 3.5), (Reverse, 2.2), (Loop, 3.0), (Barrage, 0.15)],
                openings: &[(Mislead, 2), (HookFirst, 2)],
                odd: &[(0, 6), (1, 1), (2, 1)],
                norm_name: "raggacore norm",
                norm: &[
                    (Sec::Drop, 16),
                    (Switch, 16),
                    (Half, 8),
                    (Breakdown, 8),
                    (Sec::Drop, 16),
                    (Finale, 16),
                    (End, 2),
                ],
                levels: Levels {
                    band: -4.0,
                    room: -9.0,
                    ..Levels::PLAIN
                },
                sub: 0.0,
                break_floor: Some(95.0),
                open: 5200.0,
                play: Treatment {
                    glides: true,
                    ..LYRIC
                },
            },
        }
    }
}
