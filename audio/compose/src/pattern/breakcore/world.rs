//! Worlds: what a song is a song of. One typed choice sets together what
//! the old app's styles and rulebooks set together: the tempo band, the
//! band and its modes, the breaks and how they went to tape, the low end,
//! the form's norm and its openings, how hard the editor works, the master.

use super::contrast::{self, Band};
use super::{Family, KickSound, Kind, Kits, Opening, Sec};
use crate::pattern::draw::Key;
use crate::pattern::score::Chain;
use dsp::MasterSettings;

/// One declaration fixes the public choice, and editor label together.
/// Append only: editor indices and the corresponding one-based draw keys
/// are part of saved settings and seeded songs respectively.
macro_rules! worlds {
    ($($(#[$doc:meta])* $world:ident($name:literal),)+) => {
        /// A world.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum World { $($(#[$doc])* $world,)+ }

        impl World {
            /// In editor order. The separate "drawn" choice selects from these.
            pub const ALL: [Self; [$(stringify!($world)),+].len()] = [$(Self::$world),+];
            pub(super) const NAMES: &'static [&'static str] = &["drawn", $($name),+];
        }
    };
}

worlds! {
    /// Dark, industrial: bowed strings, gabber, 185 to 205.
    Dark("dark"),
    /// Witch house: glass and the witch voice over dark pads, the 808,
    /// slower (160 to 176), the breaks dark and worn.
    Witch("witch house"),
    /// Metal: the thall writer's riff, attacked by the breaks (125 to
    /// 145): the stomp leading, slams where everything hits together.
    Metal("metal"),
    /// Melodic, IDM: a music box, vibes or an electric piano over keys
    /// comping and air pads (185 to 200), the amen leading, smeared and
    /// reversed more than crushed.
    Melodic("melodic"),
    /// Blackgaze: a wall of tremolo-picked guitars high up in a major key,
    /// a bass under it, a line on top, a long room (160 to 180), the blast
    /// leading the breaks.
    Gaze("blackgaze"),
    /// War metal: tremolo-picked power chords crawling by semitones in a
    /// phrygian or locrian key, the blast leading, fast (215 to 245).
    War("war metal"),
    Mashcore("mashcore"),
    Lolicore("lolicore"),
    Neurofunk("neurofunk"),
    Raggacore("raggacore"),
}

impl Key for World {
    fn key(self) -> u64 {
        self as u64 + 1
    }
}

/// How a world's breaks go to tape, over what each family's own sheet
/// says: the range of the room's send (dB), and the highest the tone's
/// corner may be (Hz).
pub(super) struct Recording {
    pub room: (f64, f64),
    pub tone: f64,
}

impl World {
    /// The song's tempo, from and to.
    pub(super) fn tempo(self) -> (u32, u32) {
        match self {
            World::Dark => (185, 205),
            World::Witch => (160, 176),
            World::Metal => (125, 145),
            World::Melodic => (185, 200),
            World::Gaze => (160, 180),
            World::Mashcore => (198, 215),
            World::Lolicore => (202, 215),
            World::Neurofunk => (172, 176),
            World::Raggacore => (185, 198),
            World::War => (215, 245),
        }
    }

    pub(super) fn band(self) -> &'static Band {
        match self {
            World::Dark => &contrast::DARK,
            World::Witch => &contrast::WITCH,
            // (Its harmony is the riff's drone; the band only lends it
            // modes.)
            World::Metal => &contrast::DARK,
            // (Its harmony and band are its own writer's: this lends modes.)
            World::Melodic | World::Gaze => &contrast::MELODIC,
            World::Mashcore => &contrast::MASH,
            World::Lolicore => &contrast::LOLI,
            World::Neurofunk => &contrast::NEURO,
            World::Raggacore => &contrast::RAGGA,
            World::War => &contrast::DARK,
        }
    }

    /// Which break leads, as drawn (witch house led by its own: the trap
    /// and half-time breaks, slowed; doom's crawl now and then).
    pub(super) fn leads(self) -> &'static [(Family, u32)] {
        match self {
            World::Dark => &[
                (Family::Amen, 6),
                (Family::Machine, 2),
                (Family::Noise, 2),
                (Family::Gravity, 1),
            ],
            World::Witch => &[(Family::Trap, 4), (Family::HalfTime, 3), (Family::Doom, 1)],
            // (Stomp led 11 of 12 seeds at 3 to 1: the blast leads too.)
            World::Metal => &[(Family::Stomp, 2), (Family::Doom, 1), (Family::Gravity, 1)],
            World::Melodic => &[
                (Family::Amen, 3),
                (Family::HalfTime, 1),
                (Family::Machine, 1),
            ],
            World::Gaze => &[(Family::Gravity, 3), (Family::Amen, 1)],
            World::Mashcore => &[(Family::Machine, 3), (Family::Amen, 3), (Family::Noise, 2)],
            World::Lolicore => &[(Family::Machine, 3), (Family::Amen, 2)],
            World::Neurofunk => &[(Family::Machine, 4), (Family::HalfTime, 1)],
            World::Raggacore => &[(Family::Amen, 6), (Family::HalfTime, 1)],
            World::War => &[(Family::Gravity, 3), (Family::Stomp, 1)],
        }
    }

    /// Which break has the switch, as drawn (never the lead's).
    pub(super) fn others(self) -> &'static [(Family, u32)] {
        match self {
            World::Dark => &[
                (Family::Machine, 3),
                (Family::Amen, 3),
                (Family::Doom, 1),
                (Family::Noise, 1),
                (Family::Gravity, 1),
            ],
            World::Witch => &[
                (Family::Doom, 3),
                (Family::Trap, 2),
                (Family::HalfTime, 2),
                (Family::Machine, 1),
            ],
            World::Metal => &[
                (Family::Doom, 2),
                (Family::Gravity, 2),
                (Family::Amen, 1),
                (Family::Stomp, 1),
            ],
            World::Melodic => &[
                (Family::Machine, 2),
                (Family::Amen, 2),
                (Family::HalfTime, 1),
                (Family::Trap, 1),
            ],
            World::Gaze => &[
                (Family::Amen, 2),
                (Family::HalfTime, 1),
                (Family::Gravity, 1),
            ],
            World::Mashcore => &[
                (Family::Noise, 2),
                (Family::Gravity, 2),
                (Family::Amen, 2),
                (Family::Machine, 2),
            ],
            World::Lolicore => &[(Family::Trap, 2), (Family::Machine, 3), (Family::Amen, 2)],
            World::Neurofunk => &[
                (Family::HalfTime, 3),
                (Family::Amen, 2),
                (Family::Machine, 1),
            ],
            World::Raggacore => &[(Family::HalfTime, 4), (Family::Trap, 2), (Family::Amen, 1)],
            World::War => &[(Family::Gravity, 1), (Family::Doom, 1), (Family::Amen, 1)],
        }
    }

    /// The kits a break of `f` is played on.
    pub(super) fn kits(self, f: Family) -> &'static [(Kits, u32)] {
        match self {
            World::Dark => f.kits(),
            World::Witch => &[(Kits::Tr808, 1)],
            World::Metal | World::Melodic => f.kits(),
            World::Mashcore => &[(Kits::Tight, 2), (Kits::Tr909, 2), (Kits::Stage, 1)],
            World::Lolicore => &[(Kits::Tr909, 3), (Kits::Tight, 1)],
            World::Neurofunk => &[(Kits::Tight, 5), (Kits::Tr909, 1)],
            World::Raggacore => &[(Kits::Stage, 3), (Kits::Tr808, 1)],
            World::Gaze | World::War => &[(Kits::Stage, 1)],
        }
    }

    pub(super) fn recording(self) -> Recording {
        match self {
            World::Dark => Recording {
                room: (-16.0, -6.0),
                tone: 13_000.0,
            },
            // (More of the room, the top gone.)
            World::Witch => Recording {
                room: (-10.0, -4.0),
                tone: 6_000.0,
            },
            World::Metal => Recording {
                room: (-14.0, -6.0),
                tone: 10_000.0,
            },
            World::Melodic => Recording {
                room: (-16.0, -8.0),
                tone: 12_000.0,
            },
            // (A big room on the drums too.)
            World::Gaze => Recording {
                room: (-10.0, -4.0),
                tone: 12_000.0,
            },
            World::Mashcore => Recording {
                room: (-18.0, -10.0),
                tone: 11500.0,
            },
            World::Lolicore => Recording {
                room: (-17.0, -9.0),
                tone: 13000.0,
            },
            World::Neurofunk => Recording {
                room: (-24.0, -16.0),
                tone: 14000.0,
            },
            World::Raggacore => Recording {
                room: (-14.0, -7.0),
                tone: 9500.0,
            },
            World::War => Recording {
                room: (-16.0, -8.0),
                tone: 9_000.0,
            },
        }
    }

    /// How hard the editor works: its sections' heat scaled.
    pub(super) fn heat(self) -> f64 {
        match self {
            World::Dark => 1.0,
            World::Witch => 0.6,
            World::Metal => 0.9,
            World::Melodic => 0.8,
            World::Gaze => 0.7,
            World::Mashcore => 1.35,
            World::Lolicore => 1.18,
            World::Neurofunk => 0.77,
            World::Raggacore => 0.95,
            World::War => 0.9,
        }
    }

    pub(super) fn kicks(self) -> &'static [(KickSound, u32)] {
        match self {
            // (The old app's dark kicks: gabber, the distorted punch,
            // speedcore's and terror's square walls now and then.)
            World::Dark => &[
                (KickSound::Gabber, 4),
                (KickSound::Hard, 2),
                (KickSound::DistortedPunch, 3),
                (KickSound::Speedcore, 2),
                (KickSound::Terror, 1),
            ],
            // (Witch house's 808: the long boom, or a punch.)
            World::Witch => &[(KickSound::Boom, 3), (KickSound::Punch, 1)],
            World::Metal => &[
                (KickSound::Hard, 2),
                (KickSound::DistortedPunch, 2),
                (KickSound::Gabber, 1),
            ],
            // (A melodic song's kick booms or punches; it is not driven.)
            World::Melodic => &[(KickSound::Boom, 1), (KickSound::Punch, 1)],
            World::Gaze => &[(KickSound::Punch, 2), (KickSound::Hard, 1)],
            World::Mashcore => &[
                (KickSound::Gabber, 3),
                (KickSound::Speedcore, 2),
                (KickSound::Terror, 1),
            ],
            World::Lolicore => &[(KickSound::Hard, 3), (KickSound::Gabber, 2)],
            World::Neurofunk => &[(KickSound::Punch, 4), (KickSound::Hard, 1)],
            World::Raggacore => &[(KickSound::Boom, 4), (KickSound::Punch, 1)],
            World::War => &[
                (KickSound::Hard, 2),
                (KickSound::DistortedPunch, 2),
                (KickSound::Speedcore, 1),
            ],
        }
    }

    /// How its editor's hand leans: a kind's weight times this (dark leans
    /// on the crush, the kick barrage, the repitch and threes; witch house
    /// on threes, the loop and the smear).
    pub(super) fn lean(self) -> &'static [(Kind, f64)] {
        match self {
            World::Dark => &[
                (Kind::Crush, 2.0),
                (Kind::Barrage, 2.0),
                (Kind::Repitch, 1.3),
                (Kind::Threes, 1.4),
            ],
            World::Witch => &[(Kind::Threes, 1.4), (Kind::Loop, 1.3), (Kind::Smear, 1.5)],
            World::Metal => &[
                (Kind::Repitch, 1.4),
                (Kind::Stop, 1.3),
                (Kind::Barrage, 1.5),
                (Kind::Threes, 1.2),
            ],
            World::Melodic => &[
                (Kind::Smear, 1.8),
                (Kind::Reverse, 1.6),
                (Kind::Barrage, 0.25),
                (Kind::Staircase, 2.0),
                (Kind::Loop, 1.6),
            ],
            World::Gaze => &[(Kind::Smear, 1.5), (Kind::Reverse, 1.4), (Kind::Roll, 1.3)],
            World::Mashcore => &[
                (Kind::Swap, 4.0),
                (Kind::Barrage, 2.5),
                (Kind::Crush, 2.0),
                (Kind::Cut, 1.5),
            ],
            World::Lolicore => &[
                (Kind::Stutter, 2.4),
                (Kind::Staircase, 3.0),
                (Kind::Repitch, 2.5),
                (Kind::Roll, 1.8),
            ],
            World::Neurofunk => &[
                (Kind::Gate, 2.5),
                (Kind::Stop, 1.9),
                (Kind::Roll, 1.6),
                (Kind::Crush, 0.15),
            ],
            World::Raggacore => &[
                (Kind::Threes, 3.5),
                (Kind::Reverse, 2.2),
                (Kind::Loop, 3.0),
                (Kind::Barrage, 0.15),
            ],
            World::War => &[
                (Kind::Barrage, 1.6),
                (Kind::Stutter, 1.3),
                (Kind::Crush, 1.3),
            ],
        }
    }

    /// Whether the theme plays under every section the breaks fight in
    /// (another writer's riff, attacked), not only under the finale.
    pub(super) fn under(self) -> bool {
        matches!(self, World::Metal | World::Gaze | World::War)
    }

    /// How the theme went to tape: a big room, a light compressor, a little
    /// drive and wear; a riff driven as its own bus drives it, in a
    /// smaller room.
    pub(super) fn theme_chain(self) -> Chain {
        match self {
            World::Dark
            | World::Witch
            | World::Melodic
            | World::Lolicore
            | World::Raggacore
            | World::Neurofunk => Chain {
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
            // (The wall goes to tape driven, its room the desk's.)
            World::Gaze => Chain {
                room: -14.0,
                decay: 1.5,
                size: 0.8,
                threshold: -20.0,
                ratio: 3.0,
                makeup: 4.0,
                drive: 0.3,
                wear: 0.05,
                tone: 11_000.0,
            },
            World::Metal | World::War | World::Mashcore => Chain {
                room: -16.0,
                decay: 0.9,
                size: 0.5,
                threshold: -18.0,
                ratio: 4.0,
                makeup: 6.0,
                drive: 0.5,
                wear: 0.1,
                tone: 10_000.0,
            },
        }
    }

    /// The sub's strip (dB).
    pub(super) fn sub(self) -> f32 {
        match self {
            // (Witch 3 dB up by the morning check: its 60 to 250 Hz read 2 to
            // 4 dB under his witch exports on seeds 101, 202 and 303.)
            World::Witch => -3.0,
            // (e0: dark's a dB down, its 60 to 120 Hz 1.3 to 2.4 dB over his;
            // metal's 3 up, its 20 to 60 Hz 1.2 to 4.7 under once the sub
            // kept off the riff's low semitones.)
            World::Dark => -3.5,
            // (War's low end is the wall's bass and the kick: the 808 under
            // them only answers.)
            World::Gaze => 0.0,
            World::Metal => -1.0,
            World::Mashcore => -3.0,
            World::Lolicore => -2.5,
            World::Neurofunk => -3.0,
            World::Raggacore => 0.0,
            World::War => -4.0,
            World::Melodic => 1.0,
        }
    }

    /// The levels (dB) its parts are mixed at, each set against his
    /// exports of the nearest world by `examples/ears.rs` (gen1/STEPS.md
    /// carries the readings).
    pub(super) fn levels(self) -> Levels {
        match self {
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
            World::Metal => Levels {
                lead: 0.0,
                band: -3.0,
                decks: -1.5,
                quiet: 0.4,
                ..Levels::PLAIN
            },
            World::Mashcore => Levels {
                decks: 1.0,
                hook: -1.0,
                ..Levels::PLAIN
            },
            World::Lolicore => Levels {
                lead: -4.0,
                band: -9.0,
                decks: 1.0,
                ..Levels::PLAIN
            },
            World::Neurofunk => Levels {
                room: -20.0,
                decks: 1.0,
                pad: -18.0,
                ..Levels::PLAIN
            },
            World::Raggacore => Levels {
                band: -4.0,
                room: -9.0,
                ..Levels::PLAIN
            },
            World::War => Levels {
                lead: -3.5,
                band: -4.5,
                decks: -1.5,
                quiet: 0.4,
                ..Levels::PLAIN
            },
            // (Witch house's tune 4 dB under the others', its pad 5 and its
            // hook 4, its breaks 6: its 250 Hz to 1.2 kHz read 5 to 10 dB
            // over his witch exports, its snare 8 dB forward of his.)
            // (Its tune 3 dB and its breaks 2 more down by the second ears
            // review: 1.2 to 4 kHz still 4 to 6 dB over his witch exports.)
            World::Witch => Levels {
                lead: -13.0,
                band: -11.0,
                pad: -19.0,
                hook: -8.0,
                decks: -8.0,
                room: -12.0,
                quiet: 1.0,
            },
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
            World::Gaze => Levels {
                lead: -15.0,
                band: -10.0,
                hook: -6.0,
                room: -22.0,
                decks: 1.5,
                ..Levels::PLAIN
            },
            // (Dark's breaks 1.5 dB up by the morning check: its 600 Hz to
            // 4 kHz read 1.4 to 4.9 dB under his on seeds 101, 202, 303.)
            World::Dark => Levels {
                decks: 1.5,
                ..Levels::PLAIN
            },
            // (Melodic's tune a dB down by the morning check: 0.2 to 1.5 LU
            // over his on seeds 101, 202 and 303; the rest is its trim.)
            World::Melodic => Levels {
                lead: -1.0,
                ..Levels::PLAIN
            },
        }
    }

    /// Where the break decks are cut below (Hz): metal's at 300 Hz (the
    /// gabber is the kick, and the riff's body is the guitars').
    pub(super) fn break_floor(self) -> Option<f32> {
        match self {
            World::Metal | World::War => Some(300.0),
            // (Dark's breaks from 150 Hz (e0): its 60 to 600 Hz read 0.2 to
            // 2.4 dB over his on six seeds where its 600 Hz to 1.2 kHz read
            // under.)
            World::Gaze => Some(200.0),
            World::Dark => Some(150.0),
            World::Mashcore => Some(150.0),
            World::Lolicore => Some(130.0),
            World::Neurofunk => Some(110.0),
            World::Raggacore => Some(95.0),
            World::Witch | World::Melodic => None,
        }
    }

    /// The room the desk sends into, and what of it is cut below (Hz):
    /// blackgaze's six seconds, large, nothing under 400 Hz (the lab's).
    pub(super) fn space(self) -> (synth::fx::desk::Space, f32) {
        use synth::fx::desk::Space;
        match self {
            // (The lab's gaze band's room, its numbers: a constant both
            // could share is asked of the desk's writer, gen1/requests.md.)
            World::Gaze => (Space::LONG, 400.0),
            _ => (
                Space {
                    decay: 1.8,
                    damp: 0.5,
                    ..Space::default()
                },
                300.0,
            ),
        }
    }

    /// The room the band stands in under its strips: a studio's live room
    /// for every world but blackgaze, whose six seconds no live room rings
    /// (it keeps the long reverb, and nothing stands anywhere).
    pub(super) fn stage(self) -> Option<synth::fx::desk::Staged> {
        match self {
            World::Gaze => None,
            _ => Some(synth::fx::desk::Staged::live()),
        }
    }

    /// Whether the sub glides into each next note (the witch 808).
    pub(super) fn glides(self) -> bool {
        matches!(self, World::Witch | World::Raggacore | World::Neurofunk)
    }

    pub(super) fn openings(self) -> &'static [(Opening, u32)] {
        match self {
            World::Dark => &[
                (Opening::Mislead, 2),
                (Opening::Cold, 1),
                (Opening::Rise, 1),
            ],
            World::Witch => &[
                (Opening::Mislead, 2),
                (Opening::BassFirst, 1),
                (Opening::HookFirst, 1),
            ],
            // (Never the band alone.)
            World::Metal => &[(Opening::Cold, 2), (Opening::Rise, 1)],
            World::Melodic => &[
                (Opening::Mislead, 2),
                (Opening::HookFirst, 2),
                (Opening::Rise, 1),
            ],
            // (The wall alone first, or risen into.)
            World::Gaze => &[(Opening::Mislead, 2), (Opening::Rise, 1)],
            World::Mashcore => &[(Opening::Cold, 3), (Opening::HookFirst, 2)],
            World::Lolicore => &[(Opening::HookFirst, 4), (Opening::Rise, 1)],
            World::Neurofunk => &[(Opening::BassFirst, 4), (Opening::Rise, 1)],
            World::Raggacore => &[(Opening::Mislead, 2), (Opening::HookFirst, 2)],
            World::War => &[(Opening::Cold, 2), (Opening::Rise, 1)],
        }
    }

    /// How often a hard section of its songs is a bar or a few short or
    /// over (the bars off, each with its weight): the cut-up worlds often
    /// and by more, the heavy ones now and then, and the worlds that sing
    /// (witch house, the melodic, blackgaze) never: their phrases are whole.
    pub(super) fn odd(self) -> &'static [(i64, u32)] {
        match self {
            World::Mashcore | World::Lolicore => &[(0, 3), (1, 1), (2, 1), (3, 1)],
            World::Dark | World::War | World::Raggacore | World::Neurofunk => {
                &[(0, 6), (1, 1), (2, 1)]
            }
            World::Metal => &[(0, 5), (1, 1), (2, 1)],
            World::Witch | World::Melodic | World::Gaze => &[(0, 1)],
        }
    }

    /// Its norm's name.
    pub(super) fn norm_name(self) -> &'static str {
        match self {
            World::Dark => "dark norm",
            World::Witch => "witch norm",
            World::Metal => "thall norm",
            World::Melodic => "melodic norm",
            World::Gaze => "gaze norm",
            World::Mashcore => "mashcore norm",
            World::Lolicore => "lolicore norm",
            World::Neurofunk => "neurofunk norm",
            World::Raggacore => "raggacore norm",
            World::War => "war norm",
        }
    }

    /// The form's norm after the opening, the finale last but one (it
    /// takes what the song is short of) and the end last.
    pub(super) fn norm(self) -> &'static [(Sec, i64)] {
        match self {
            World::Dark => &[
                (Sec::Drop, 32),
                (Sec::Switch, 16),
                (Sec::Assault, 16),
                (Sec::Breakdown, 16),
                (Sec::Build, 4),
                (Sec::FalseEnd, 2),
                (Sec::Finale, 32),
                (Sec::End, 2),
            ],
            // (The witch norm: presentation, breakdown, presentation again
            // with the other break, a half-time interlude, the climax, an
            // outro that fades.)
            World::Witch => &[
                (Sec::Drop, 16),
                (Sec::Breakdown, 16),
                (Sec::Switch, 16),
                (Sec::Half, 8),
                (Sec::Finale, 16),
                (Sec::Outro, 16),
                (Sec::End, 2),
            ],
            // (The thall norm: presentation, slam, presentation, the
            // switch, the riff alone, a slam into the climax, a slam, the
            // climax again, out.)
            World::Metal => &[
                (Sec::Drop, 8),
                (Sec::Slam, 4),
                (Sec::Drop, 8),
                (Sec::Switch, 8),
                (Sec::Breakdown, 8),
                (Sec::Slam, 2),
                (Sec::Finale, 16),
                (Sec::Slam, 4),
                (Sec::Finale, 8),
                (Sec::Outro, 4),
                (Sec::End, 2),
            ],
            // (The melodic norm: the drop, the switch, the theme's breakdown,
            // a build, a false end, the finale, an outro that fades.)
            World::Melodic => &[
                (Sec::Drop, 32),
                (Sec::Switch, 16),
                (Sec::Breakdown, 16),
                (Sec::Build, 4),
                (Sec::FalseEnd, 2),
                (Sec::Finale, 24),
                (Sec::Outro, 8),
                (Sec::End, 2),
            ],
            // (The gaze norm: the wall attacked, the switch, the wall alone,
            // the climax long, an outro into the room.)
            World::Gaze => &[
                (Sec::Drop, 16),
                (Sec::Switch, 16),
                (Sec::Breakdown, 8),
                (Sec::Build, 4),
                (Sec::Finale, 24),
                (Sec::Outro, 8),
                (Sec::End, 2),
            ],
            World::Mashcore => &[
                (Sec::Drop, 16),
                (Sec::Switch, 16),
                (Sec::Assault, 16),
                (Sec::FalseEnd, 2),
                (Sec::Build, 4),
                (Sec::Finale, 24),
                (Sec::End, 2),
            ],
            World::Lolicore => &[
                (Sec::Drop, 16),
                (Sec::Switch, 16),
                (Sec::Breakdown, 8),
                (Sec::Build, 4),
                (Sec::Finale, 32),
                (Sec::Outro, 8),
                (Sec::End, 2),
            ],
            World::Neurofunk => &[
                (Sec::Drop, 16),
                (Sec::Half, 8),
                (Sec::Switch, 16),
                (Sec::Breakdown, 8),
                (Sec::Build, 4),
                (Sec::Finale, 24),
                (Sec::End, 2),
            ],
            World::Raggacore => &[
                (Sec::Drop, 16),
                (Sec::Switch, 16),
                (Sec::Half, 8),
                (Sec::Breakdown, 8),
                (Sec::Drop, 16),
                (Sec::Finale, 16),
                (Sec::End, 2),
            ],
            // (The war norm: the blast through, the switch, the assault, a
            // breakdown, the climax.)
            World::War => &[
                (Sec::Drop, 16),
                (Sec::Switch, 8),
                (Sec::Assault, 16),
                (Sec::Breakdown, 8),
                (Sec::Finale, 24),
                (Sec::End, 2),
            ],
        }
    }

    /// Its master: the instruments writer's typed breakcore masters
    /// (`s5/master-report.md`: the clip's drive, not the glue, held every
    /// peak 3 dB under the ceiling); war metal on the dark one (its glue
    /// from -12 dB), blackgaze on the melodic one, each read against his
    /// exports with `examples/ears.rs`.
    /// The whole mix's trim into the master (dB): war and melodic 0.4 to
    /// 1.5 LU over his on the morning check's seeds, and their master's glue
    /// gave back what came off inside the mix.
    pub(super) fn trim(self) -> f32 {
        match self {
            World::War => -1.0,
            // (e0: melodic 1.5 and dark 0.5, 0.3 to 1.6 LU over his on six
            // seeds.)
            World::Melodic => -1.5,
            World::Dark => -0.5,
            _ => 0.0,
        }
    }

    /// How deep the song's arc is, in decibels into the master. Each
    /// world's master holds its hard sections together by its own glue: a
    /// decibel taken off before it is some 0.2 of one after it in metal's,
    /// 0.4 in the dark one (more the further down, as the glue lets go)
    /// and 0.9 in witch house's. So each is set for the same arc heard:
    /// the finale some 2 LU over the first hard section, by the `arc`
    /// example on seeds 1 to 6. (At 6 dB the dark worlds read 3.2 LU and
    /// war 3.8, and the whole song 1.5 to 2 LU quieter; metal at 8 read
    /// 1.9.)
    pub(super) fn arc(self) -> Arc {
        match self {
            World::Metal => Arc {
                first: 8.5,
                last: 2.8,
                down: 4.0,
            },
            World::War => Arc {
                first: 4.0,
                last: 1.3,
                down: 2.5,
            },
            World::Dark | World::Gaze | World::Mashcore | World::Neurofunk => Arc {
                first: 4.5,
                last: 1.5,
                down: 2.0,
            },
            World::Melodic | World::Lolicore | World::Raggacore => Arc {
                first: 3.6,
                last: 1.2,
                down: 2.0,
            },
            World::Witch => Arc {
                first: 2.2,
                last: 0.7,
                down: 2.0,
            },
        }
    }

    pub(super) fn master(self) -> MasterSettings {
        match self {
            World::Dark | World::War | World::Gaze | World::Mashcore | World::Neurofunk => {
                MasterSettings::BREAKCORE_DARK
            }
            World::Metal => MasterSettings::BREAKCORE_METAL,
            World::Melodic | World::Lolicore | World::Raggacore => {
                MasterSettings::BREAKCORE_MELODIC
            }
            World::Witch => MasterSettings::BREAKCORE_WITCH,
        }
    }

    /// Where the break decks' top is rolled off (Hz): witch house's darker,
    /// its 1.2 to 4 kHz 4 to 6 dB over all four of his witch exports'.
    pub(super) fn open(self) -> f32 {
        match self {
            World::Mashcore => 5600.0,
            World::Lolicore => 6200.0,
            World::Neurofunk => 7500.0,
            World::Raggacore => 5200.0,
            World::Witch => 2_800.0,
            // (Blackgaze's blast keeps its air: rolled off at 4 kHz it left
            // 8 to 20 kHz 6 dB under his; at 12 kHz its 4 to 8 kHz stood 6 dB
            // over.)
            World::Gaze => 7_000.0,
            _ => 4_000.0,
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
