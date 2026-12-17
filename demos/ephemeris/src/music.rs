//! The soundtrack: an original score written note by note for the demo's
//! scenes, played on the instruments of gameta's audio stack (`song`,
//! `instruments`, `mixer`, `play`). 120 BPM, one bar = 2 s, 118 bars.
//!
//! D minor (with Dorian and Lydian colours) for the first three acts; the
//! fourth is a minor third higher, F minor. Each act has its motif:
//! I "the sky" (a slow, wide flute line), II "the wanderers" (a syncopated
//! saw line, played backwards while Mars loops retrograde, then stretched
//! to half speed for precession), III "earthrise" (a horn call, answered
//! by the brass over Jupiter), and IV the anthem, with the sky motif as
//! its counter-melody at the climax. Totality is the score's hush: after
//! the breath, no drums, the sky motif broad on horn and brass. The
//! oldest light brings the flute's sky motif back one last time.
//!
//! Jupiter's moons sound in their Laplace resonance, periods 1 : 2 : 4:
//! Io every two sixteenths, Europa every four, Ganymede every eight, and
//! Callisto on its own nineteen (16.69 days against Io's 1.77).
//!
//! The orrery's eight voices repeat at the planets' real periods, scaled:
//! the inner planets at one Earth year = 13 sixteenths (Mercury 3,
//! Venus 8, Mars 24), so Venus and Earth meet every 104 sixteenths after
//! 13 and 8 turns (their 13:8 resonance); the outer at Jupiter = 2 beats
//! (Saturn 5, Uranus 14, Neptune 28), so Jupiter and Saturn meet every 10
//! beats after 5 and 2 (the great 5:2 inequality).
//!
//! The mixer has no sidechain, so [`Music::ride`] ducks the pads and
//! basses on every kick by riding their strip levels; [`Music::gain`]
//! gates the master on a breath and fades the end.

use engine::music::{BAR, S16, Score, T, humanize, pitch, since};
use score as song;
use score::inst as instruments;
use score::seq as mixer;
use score::{Note, Song, Track};

pub const BAR_SECONDS: f64 = 2.0;
pub const SONG_BARS: f64 = 118.0;
const BPM: f32 = 120.0;
/// The bar of the key change, and how far up it goes (D minor to F minor).
const LIFT_BAR: u32 = 86;
const LIFT: i32 = 3;
/// The orrery's planets are in conjunction on this bar's downbeat.
const ORRERY: u32 = 62;
/// Jupiter's moons start together on this bar.
const JOVE: u32 = 70;

// ---------------------------------------------------------------- tracks

/// One track of the band: its name, instrument, pan, room, resting level,
/// mono, whether it ducks under the kick, and whether it swells through a
/// build.
struct Tr {
    name: &'static str,
    inst: &'static str,
    pan: f32,
    room: f32,
    level: f32,
    mono: bool,
    duck: bool,
    swell: bool,
}

const fn tr(name: &'static str, inst: &'static str, pan: f32, room: f32, level: f32) -> Tr {
    Tr {
        name,
        inst,
        pan,
        room,
        level,
        mono: false,
        duck: false,
        swell: false,
    }
}

const fn ducks(t: Tr) -> Tr {
    Tr { duck: true, ..t }
}

const fn swells(t: Tr) -> Tr {
    Tr { swell: true, ..t }
}

const fn mono(t: Tr) -> Tr {
    Tr { mono: true, ..t }
}

const KICK: usize = 0;
const SNARE: usize = 1;
const HATS: usize = 2;
const PERC: usize = 3;
const SUB: usize = 4;
const PULSE: usize = 5;
const PAD: usize = 6;
const AIR: usize = 7;
const CHOIR: usize = 8;
const STRINGS: usize = 9;
const ARP: usize = 10;
const LEAD: usize = 11;
const BELLS: usize = 12;
const FLUTE: usize = 13;
const GONG: usize = 14;
const GLASS: usize = 15;
const HORN: usize = 16;
const BRASS: usize = 17;
const DRONE: usize = 18;
const PLANET: usize = 19;
const MOON: usize = PLANET + 8;
const PARTS: usize = MOON + 4;

/// The band; a track's id is its place here plus one.
const TRACKS: [Tr; PARTS] = [
    tr("kick", "tight kit", 0.0, 0.05, 0.95),
    tr("snare", "tight kit", 0.05, 0.3, 0.62),
    swells(tr("hats", "tight kit", 0.25, 0.12, 0.55)),
    tr("perc", "storm kit", -0.1, 0.4, 0.6),
    mono(ducks(tr("sub", "808 bass", 0.0, 0.0, 0.8))),
    mono(ducks(tr("pulse", "reese bass", 0.0, 0.05, 0.42))),
    ducks(swells(tr("pad", "dark pads", -0.2, 0.6, 0.62))),
    ducks(swells(tr("air", "air pads", 0.2, 0.75, 0.5))),
    swells(tr("choir", "choir pads", 0.0, 0.85, 0.85)),
    swells(tr("strings", "strings", 0.1, 0.65, 0.62)),
    ducks(swells(tr("arp", "saw pluck", -0.35, 0.4, 0.36))),
    mono(tr("lead", "saw lead", 0.05, 0.45, 0.44)),
    tr("bells", "bell", 0.35, 0.7, 0.4),
    mono(tr("flute", "flute", -0.05, 0.6, 0.75)),
    tr("gong", "gong", 0.0, 0.9, 0.5),
    tr("glass", "glass", -0.3, 0.7, 0.5),
    mono(tr("horn", "horn", -0.15, 0.6, 0.55)),
    mono(tr("brass", "brass", 0.15, 0.5, 0.4)),
    tr("drone", "organ pedal", 0.0, 0.5, 0.6),
    tr("mercury", "music box", 0.55, 0.5, 0.3),
    tr("venus", "vibes", -0.4, 0.55, 0.45),
    tr("earth", "struck marimba", 0.3, 0.45, 0.4),
    tr("mars", "kanun", -0.55, 0.4, 0.45),
    tr("jupiter", "struck saron", 0.15, 0.5, 0.3),
    tr("saturn", "struck bonang", -0.2, 0.6, 0.7),
    tr("uranus", "struck glass", 0.45, 0.8, 0.3),
    tr("neptune", "struck gong", -0.3, 0.8, 0.4),
    tr("io", "harpsichord keys", 0.5, 0.45, 0.85),
    tr("europa", "clean keys", -0.45, 0.55, 0.42),
    tr("ganymede", "vibes", 0.2, 0.6, 0.45),
    tr("callisto", "struck organ", -0.2, 0.7, 0.9),
];

/// Io, Europa, Ganymede, Callisto: period and length in sixteenths, the
/// octave above the voicing, and the order they walk the chord's tones.
const MOONS: [(i64, u32, i32, [usize; 4]); 4] = [
    (2, 1, 24, [0, 2, 1, 3]),
    (4, 2, 12, [1, 3, 0, 2]),
    (8, 4, 0, [0, 1, 2, 3]),
    (19, 8, -12, [0, 3, 0, 2]),
];

/// A planet of the orrery: how often it sounds (sixteenths), where in that
/// period it sounds, the octave above the chord voicing, its note length
/// (sixteenths) and the order it walks the chord's tones in.
struct Planet {
    period: i64,
    phase: i64,
    octave: i32,
    len: u32,
    order: [usize; 4],
}

/// Mercury..Neptune. Inner planets: one Earth year (365.25 d) = 13
/// sixteenths, so Mercury 88 d -> 3.1, Venus 224.7 d -> 8.0, Mars 687 d ->
/// 24.5. Outer planets: Jupiter (11.86 y) = 2 beats, so Saturn 29.46 y ->
/// 4.97 beats, Uranus 84.0 y -> 14.2, Neptune 164.8 y -> 27.8. Jupiter
/// sounds on the backbeat so that it is not heard as Venus.
const PLANETS: [Planet; 8] = [
    Planet {
        period: 3,
        phase: 0,
        octave: 24,
        len: 2,
        order: [0, 1, 2, 3],
    },
    Planet {
        period: 8,
        phase: 0,
        octave: 12,
        len: 4,
        order: [3, 1, 2, 0],
    },
    Planet {
        period: 13,
        phase: 0,
        octave: 0,
        len: 6,
        order: [0, 2, 3, 1],
    },
    Planet {
        period: 24,
        phase: 0,
        octave: -12,
        len: 3,
        order: [0, 2, 0, 3],
    },
    Planet {
        period: 8,
        phase: 4,
        octave: 0,
        len: 6,
        order: [0, 3, 1, 2],
    },
    Planet {
        period: 20,
        phase: 0,
        octave: 12,
        len: 10,
        order: [2, 0, 3, 1],
    },
    Planet {
        period: 56,
        phase: 0,
        octave: 24,
        len: 24,
        order: [3, 2, 1, 0],
    },
    Planet {
        period: 112,
        phase: 0,
        octave: 0,
        len: 48,
        order: [0, 0, 0, 0],
    },
];

// ---------------------------------------------------------------- arrangement

#[derive(Clone, Copy, Default, PartialEq)]
enum Kick {
    #[default]
    None,
    /// The first gentle beat: one and three, softly.
    Soft,
    Half,
    Four,
    /// Lub-dub, under the black hole.
    Heart,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Lead {
    #[default]
    None,
    /// Motif I on the flute.
    Sky,
    /// Motif II.
    Wander,
    /// Motif II backwards.
    Retro,
    /// Motif IV, the saw doubled by brass.
    Anthem,
    /// Motif I's opening, resolving.
    Outro,
    /// Motif I broad, at half speed, on horn and brass: totality.
    Corona,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Horn {
    #[default]
    None,
    /// Motif II at half speed.
    Slow,
    /// Motif III.
    Rise,
    /// Motif III on the brass, an octave up: Jupiter.
    Jove,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Prog {
    #[default]
    Logo,
    Sky,
    Wander,
    Eclipse,
    Precess,
    Rise,
    Orbit,
    Saturn,
    Build,
    Anthem,
    Hole,
    Outro,
    Corona,
    Jupiter,
    Light,
}

/// What plays in one bar.
#[derive(Clone, Copy, Default)]
struct Sec {
    kick: Kick,
    clap: bool,
    /// The snare on three only.
    halftime: bool,
    /// 1: offbeat eighths, 2: sixteenths.
    hats: u8,
    open: bool,
    ride: bool,
    shaker: bool,
    /// 1: the root held, 2: the groove.
    sub: u8,
    /// A rolling sixteenth bass between the kicks.
    pulse: bool,
    drone: bool,
    dark: bool,
    air: bool,
    choir: bool,
    /// 1: held, 2: tremolo.
    strings: u8,
    /// 1: soft eighths, 2: the full pattern.
    arp: u8,
    lead: Lead,
    horn: Horn,
    bells: bool,
    glass: bool,
    /// Which planets sound, Mercury in bit 0.
    orbits: u8,
    /// Which of Jupiter's moons sound, Io in bit 0.
    moons: u8,
    /// The strings play motif I in long notes under the lead.
    counter: bool,
    prog: Prog,
    roll: bool,
    toms: bool,
    crash: bool,
    gong: bool,
    /// The last beat falls silent: a breath before the drop.
    breath: bool,
}

/// The score, bar by bar, in four acts that follow the pictures:
/// I The sky (0-27), II The wanderers (28-55), III The system (56-85),
/// IV Outward (86-117, a minor third higher).
fn sec(bar: u32) -> Sec {
    let groove = Sec {
        kick: Kick::Four,
        clap: true,
        hats: 2,
        sub: 2,
        dark: true,
        arp: 2,
        ..Sec::default()
    };
    let at = |b: &[u32]| b.contains(&bar);
    match bar {
        // I. The logo: bells over air, a gong far away.
        0..=3 => Sec {
            air: true,
            bells: true,
            glass: bar >= 2,
            gong: bar == 0,
            prog: Prog::Logo,
            ..Sec::default()
        },
        // First light: the pads open; a soft pulse from bar 8.
        4..=11 => Sec {
            air: true,
            dark: bar >= 6,
            sub: if bar >= 6 { 1 } else { 0 },
            strings: if bar >= 8 { 1 } else { 0 },
            arp: if bar >= 8 { 1 } else { 0 },
            bells: true,
            prog: Prog::Sky,
            ..Sec::default()
        },
        // Constellations: the first gentle beat and motif I.
        12..=19 => Sec {
            kick: Kick::Soft,
            shaker: true,
            sub: 1,
            dark: true,
            air: true,
            arp: 1,
            lead: Lead::Sky,
            bells: true,
            prog: Prog::Sky,
            ..Sec::default()
        },
        // The planisphere, the all-sky map: it builds, then a breath.
        20..=27 => Sec {
            clap: bar >= 24,
            hats: if bar >= 24 { 2 } else { 1 },
            shaker: bar < 24,
            sub: if bar >= 24 { 2 } else { 1 },
            arp: if bar >= 24 { 2 } else { 1 },
            dark: bar >= 24,
            air: true,
            strings: if bar >= 24 { 1 } else { 0 },
            lead: Lead::Sky,
            bells: bar < 24,
            glass: true,
            prog: Prog::Sky,
            roll: bar == 27,
            breath: bar == 27,
            crash: at(&[20, 24]),
            ..groove
        },
        // II. The planets tonight: the drop, the full groove; motif II's
        // first statement from bar 32.
        28..=35 => Sec {
            open: true,
            pulse: true,
            bells: bar < 32,
            glass: bar >= 32,
            lead: if bar >= 32 { Lead::Wander } else { Lead::None },
            prog: Prog::Wander,
            crash: at(&[28, 32]),
            ..groove
        },
        // Retrograde: motif II forwards, then backwards as Mars loops.
        36..=43 => Sec {
            open: true,
            pulse: true,
            ride: bar >= 40,
            lead: if bar < 40 { Lead::Wander } else { Lead::Retro },
            prog: Prog::Wander,
            crash: at(&[36, 40]),
            ..groove
        },
        // The eclipse: tension, tremolo strings, then totality's breath.
        44..=47 => Sec {
            hats: 1,
            ride: true,
            sub: 1,
            arp: 0,
            choir: true,
            strings: 2,
            glass: true,
            toms: bar >= 46,
            prog: Prog::Eclipse,
            roll: bar >= 46,
            breath: bar == 47,
            ..groove
        },
        // Totality: the hush after the breath. No drums; choir, strings
        // and the sky motif broad on horn and brass, a gong.
        48..=49 => Sec {
            sub: 1,
            drone: true,
            choir: true,
            air: true,
            strings: 1,
            lead: Lead::Corona,
            prog: Prog::Corona,
            crash: bar == 48,
            gong: bar == 48,
            ..Sec::default()
        },
        // Precession: half time, motif II stretched on the horn; a roll
        // hands over to the next act.
        50..=55 => Sec {
            kick: Kick::Half,
            clap: false,
            halftime: true,
            hats: 1,
            sub: 1,
            arp: 0,
            air: true,
            strings: 1,
            horn: Horn::Slow,
            prog: Prog::Precess,
            roll: bar == 55,
            ..groove
        },
        // III. Earthrise: choir, no drums; Uranus and Neptune far out.
        56..=61 => Sec {
            sub: 1,
            choir: true,
            air: true,
            strings: if bar >= 58 { 1 } else { 0 },
            horn: Horn::Rise,
            bells: bar >= 58,
            orbits: 0b1100_0000,
            prog: Prog::Rise,
            roll: bar == 61,
            gong: bar == 56,
            ..Sec::default()
        },
        // The orrery: drums back, the planets join from the outside in.
        62..=69 => Sec {
            clap: bar >= 66,
            hats: if bar >= 66 { 2 } else { 1 },
            shaker: bar < 66,
            arp: 0,
            orbits: match bar {
                62..=63 => 0b1111_0000,
                64..=65 => 0b1111_1100,
                66..=67 => 0b1111_1110,
                _ => 0b1111_1111,
            },
            prog: Prog::Orbit,
            crash: at(&[62, 66]),
            ..groove
        },
        // Jupiter: the four moons in their resonance, joining inside out;
        // the horn call returns on the brass.
        70..=75 => Sec {
            clap: bar >= 72,
            hats: 1,
            arp: 0,
            air: true,
            moons: match bar {
                70 => 0b0001,
                71 => 0b0011,
                72 => 0b0111,
                _ => 0b1111,
            },
            horn: if bar >= 72 { Horn::Jove } else { Horn::None },
            prog: Prog::Jupiter,
            crash: at(&[70, 72]),
            ..groove
        },
        // Saturn: the full groove, motif I returns over the two resonances.
        76..=81 => Sec {
            open: true,
            arp: 0,
            lead: Lead::Sky,
            orbits: 0b0011_0110,
            prog: Prog::Saturn,
            crash: at(&[76, 80]),
            ..groove
        },
        // Leaving the Sun: every planet, a build, a breath.
        82..=85 => Sec {
            pulse: true,
            arp: 0,
            strings: 2,
            glass: true,
            orbits: 0b1111_1111,
            toms: bar == 85,
            prog: Prog::Build,
            roll: bar >= 84,
            breath: bar == 85,
            ..groove
        },
        // IV. The neighbourhood: the anthem, a minor third up. It grows:
        // the lead alone, then brass, choir and the sky motif under it.
        86..=93 => Sec {
            open: true,
            ride: bar >= 90,
            pulse: true,
            air: true,
            strings: 1,
            counter: bar >= 90,
            choir: bar >= 90,
            glass: bar >= 90,
            lead: Lead::Anthem,
            bells: bar < 90,
            orbits: 0b0000_0110,
            prog: Prog::Anthem,
            roll: bar == 89,
            crash: at(&[86, 90]),
            gong: bar == 86,
            ..groove
        },
        // The galaxy: the anthem on, strings over it, thinning at the end.
        94..=99 => Sec {
            kick: if bar >= 98 { Kick::Half } else { Kick::Four },
            hats: 1,
            ride: bar < 98,
            air: true,
            strings: 1,
            lead: Lead::Anthem,
            glass: true,
            prog: Prog::Anthem,
            crash: bar == 94,
            ..groove
        },
        // Sagittarius A*: choir, a low drone, a heartbeat; Neptune.
        100..=105 => Sec {
            kick: Kick::Heart,
            sub: 1,
            drone: true,
            choir: true,
            glass: bar >= 102,
            orbits: 0b1000_0000,
            prog: Prog::Hole,
            gong: bar == 100,
            ..Sec::default()
        },
        // The oldest light: the stars go out; air and a drone, then the
        // flute's sky motif one last time over the choir; a swell.
        106..=111 => Sec {
            drone: bar < 108,
            air: true,
            glass: bar < 108,
            choir: bar >= 108,
            strings: if bar >= 109 { 1 } else { 0 },
            sub: if bar >= 108 { 1 } else { 0 },
            lead: if bar >= 108 { Lead::Sky } else { Lead::None },
            prog: Prog::Light,
            roll: bar == 111,
            ..Sec::default()
        },
        // The outro: resolve, bells, fade.
        112..=117 => Sec {
            air: true,
            sub: if bar < 116 { 1 } else { 0 },
            strings: if bar < 116 { 1 } else { 0 },
            lead: Lead::Outro,
            bells: true,
            prog: Prog::Outro,
            gong: bar == 112 || bar == 116,
            ..Sec::default()
        },
        _ => Sec::default(),
    }
}

// ---------------------------------------------------------------- harmony

/// A chord: bass root and a four-note voicing (MIDI, untransposed D minor).
type Chord = (i32, [i32; 4]);

const DM9: Chord = (38, [57, 60, 64, 65]);
const BB9: Chord = (34, [57, 60, 62, 65]);
const GM9: Chord = (31, [57, 58, 62, 65]);
const A7SUS: Chord = (33, [55, 57, 62, 64]);
const A7: Chord = (33, [55, 57, 61, 64]);
const CADD9: Chord = (36, [55, 60, 62, 64]);
const G6: Chord = (31, [55, 59, 62, 64]);
const F9: Chord = (29, [57, 60, 64, 67]);
/// E-flat major seventh, sharp eleven: the Phrygian shadow.
const EB7: Chord = (39, [57, 58, 62, 67]);
const C7SUS: Chord = (36, [55, 58, 60, 65]);
const C7: Chord = (36, [55, 58, 60, 64]);
/// D major: the Picardy third at the end.
const DMAJ: Chord = (38, [57, 62, 64, 66]);

/// A progression: its chords, the bar it starts on, and bars per chord.
fn table(prog: Prog) -> (&'static [Chord], u32, u32) {
    match prog {
        Prog::Logo => (&[DM9, DM9, BB9, A7SUS], 0, 1),
        Prog::Sky => (&[DM9, BB9, GM9, A7SUS, DM9, BB9, GM9, A7], 4, 2),
        Prog::Wander => (&[DM9, CADD9, G6, BB9], 28, 1),
        Prog::Eclipse => (&[GM9, EB7, A7SUS, A7], 44, 1),
        Prog::Corona => (&[BB9, F9], 48, 1),
        Prog::Precess => (&[DM9, CADD9, G6], 50, 2),
        Prog::Rise => (&[BB9, F9, GM9, A7SUS], 56, 1),
        Prog::Orbit => (&[DM9, EB7, DM9, CADD9], 62, 2),
        Prog::Jupiter => (&[BB9, BB9, F9, CADD9, BB9, A7SUS], 70, 1),
        Prog::Saturn => (&[DM9, BB9, GM9], 76, 2),
        Prog::Build => (&[GM9, A7, BB9, C7], 82, 1),
        Prog::Anthem => (&[BB9, CADD9, DM9, F9], 86, 1),
        Prog::Hole => (&[DM9, EB7, DM9], 100, 2),
        // The sky motif's harmony again, ending on A7 so the outro's B-flat
        // arrives as a deceptive cadence.
        Prog::Light => (&[DM9, A7SUS, DM9, DM9, BB9, A7], 106, 1),
        Prog::Outro => (&[BB9, BB9, C7SUS, C7, DMAJ, DMAJ], 112, 1),
    }
}

/// Bars since the progression of `bar` began.
fn step(bar: u32, prog: Prog) -> u32 {
    bar.saturating_sub(table(prog).1)
}

/// The bar's chord, in the key of the bar.
fn chord(bar: u32, prog: Prog) -> Chord {
    let (chords, _, per) = table(prog);
    let i = (step(bar, prog) / per.max(1)) as usize % chords.len().max(1);
    let (root, voicing) = chords.get(i).copied().unwrap_or(DM9);
    let up = lift(bar);
    (root + up, voicing.map(|n| n + up))
}

/// Semitones above D minor at `bar`.
fn lift(bar: u32) -> i32 {
    if bar >= LIFT_BAR { LIFT } else { 0 }
}

// ---------------------------------------------------------------- motifs

/// A melody: per bar, (sixteenth, length in sixteenths, MIDI) in D minor.
type Phrase = &'static [&'static [(u32, u32, i32)]];

/// Motif I, the sky: slow and wide, over the Sky progression.
const SKY: Phrase = &[
    &[(0, 6, 74), (6, 2, 76), (8, 8, 81)],
    &[(0, 4, 79), (4, 4, 77), (8, 8, 76)],
    &[(0, 6, 74), (6, 2, 77), (8, 8, 84)],
    &[(0, 4, 81), (4, 4, 79), (8, 8, 77)],
    &[(0, 6, 74), (6, 2, 77), (8, 6, 82), (14, 2, 81)],
    &[(0, 8, 79), (8, 4, 77), (12, 4, 74)],
    &[(0, 6, 76), (6, 2, 79), (8, 8, 74)],
    &[(0, 8, 73), (8, 4, 76), (12, 4, 69)],
];

/// Motif II, the wanderers: syncopated, three-three-two.
const WANDER: Phrase = &[
    &[
        (0, 2, 74),
        (2, 2, 77),
        (4, 3, 81),
        (7, 1, 79),
        (8, 2, 77),
        (10, 3, 76),
        (13, 3, 74),
    ],
    &[
        (0, 2, 72),
        (2, 2, 76),
        (4, 3, 79),
        (7, 1, 81),
        (8, 2, 79),
        (10, 3, 76),
        (13, 3, 74),
    ],
    &[
        (0, 2, 71),
        (2, 2, 74),
        (4, 3, 79),
        (7, 1, 83),
        (8, 4, 81),
        (12, 4, 76),
    ],
    &[
        (0, 3, 77),
        (3, 3, 81),
        (6, 2, 84),
        (8, 4, 82),
        (12, 2, 81),
        (14, 2, 77),
    ],
];

/// Motif III, earthrise: a horn call over the Rise progression.
const RISE: Phrase = &[
    &[(0, 8, 65), (8, 8, 70)],
    &[(0, 12, 72), (12, 4, 69)],
    &[(0, 8, 70), (8, 4, 74), (12, 4, 72)],
    &[(0, 16, 69)],
];

/// Motif IV, the anthem, over the Anthem progression.
const ANTHEM: Phrase = &[
    &[(0, 4, 69), (4, 4, 74), (8, 6, 77), (14, 2, 76)],
    &[(0, 6, 76), (6, 2, 74), (8, 4, 72), (12, 4, 79)],
    &[(0, 8, 81), (8, 4, 77), (12, 4, 74)],
    &[(0, 6, 76), (6, 2, 77), (8, 8, 72)],
    &[(0, 4, 69), (4, 4, 74), (8, 6, 77), (14, 2, 79)],
    &[(0, 6, 81), (6, 2, 79), (8, 4, 84), (12, 4, 81)],
    &[(0, 8, 86), (8, 4, 84), (12, 4, 81)],
    &[(0, 4, 81), (4, 4, 79), (8, 8, 77)],
];

/// Motif I's opening, then home to the major third.
const OUTRO: Phrase = &[
    &[(0, 6, 74), (6, 2, 76), (8, 8, 81)],
    &[(0, 4, 79), (4, 4, 77), (8, 8, 76)],
    &[(0, 8, 77), (8, 8, 79)],
    &[(0, 8, 79), (8, 8, 76)],
    &[(0, 30, 78)],
    &[],
];

/// One bar of a melody, as a phrase has it.
type Line = Vec<(u32, u32, i32)>;

/// The notes of bar `i` of `phrase`.
fn line(phrase: Phrase, i: u32) -> Line {
    let n = phrase.len().max(1);
    phrase
        .get(i as usize % n)
        .map(|l| l.to_vec())
        .unwrap_or_default()
}

/// Bar `i` of `phrase` played backwards (the whole phrase reversed in time).
fn retro(phrase: Phrase, i: u32) -> Line {
    let n = phrase.len().max(1) as u32;
    let total = n * 16;
    let want = i % n;
    let mut out = Vec::new();
    for (b, l) in phrase.iter().enumerate() {
        for &(s, len, m) in l.iter() {
            let start = total.saturating_sub(b as u32 * 16 + s + len);
            if start / 16 == want {
                out.push((start % 16, len, m));
            }
        }
    }
    out
}

/// Bar `i` of `phrase` at half speed: each bar of it lasts two.
fn stretched(phrase: Phrase, i: u32) -> Line {
    let half = i % 2;
    line(phrase, i / 2)
        .into_iter()
        .filter(|&(s, _, _)| s / 8 == half)
        .map(|(s, len, m)| ((s % 8) * 2, len * 2, m))
        .collect()
}

// ---------------------------------------------------------------- notes

/// Every part's notes, by track, and the crashes' ticks.
#[derive(Clone)]
struct Parts {
    crashes: Vec<u32>,
    notes: Vec<Vec<Note>>,
}

impl Parts {
    fn new() -> Parts {
        Parts {
            crashes: Vec::new(),
            notes: vec![Vec::new(); PARTS],
        }
    }

    fn put(&mut self, part: usize, note: Note) {
        if let Some(v) = self.notes.get_mut(part) {
            v.push(note);
        }
    }

    fn hit(&mut self, part: usize, at: u32, word: &str, loud: f32) {
        if let Some(n) = engine::music::hit(at, word, loud) {
            self.put(part, n);
        }
    }

    fn of(&self, part: usize) -> &[Note] {
        self.notes.get(part).map(Vec::as_slice).unwrap_or(&[])
    }
}

fn write_bar(p: &mut Parts, bar: u32) {
    let s = sec(bar);
    let b0 = bar * BAR;
    let at16 = |i: u32| b0 + i * S16;
    let up = lift(bar);
    let (root, voicing) = chord(bar, s.prog);
    let tone = |k: usize| voicing.get(k % 4).copied().unwrap_or(root + 24);
    if s.crash {
        p.crashes.push(b0);
        p.hit(PERC, b0, "cr", 0.9);
        p.hit(PERC, b0, "boom", 0.75);
    }
    // Drums.
    match s.kick {
        Kick::None => {}
        Kick::Soft => {
            p.hit(KICK, at16(0), "k", 0.6);
            p.hit(KICK, at16(8), "k", 0.45);
            if bar % 2 == 1 {
                p.hit(SNARE, at16(12), "g", 0.45);
            }
        }
        Kick::Half => {
            p.hit(KICK, at16(0), "k", 0.95);
            p.hit(KICK, at16(10), "k", 0.7);
        }
        Kick::Four => {
            for i in [0, 4, 8, 12] {
                p.hit(KICK, at16(i), "k", 0.95);
            }
        }
        Kick::Heart => {
            for (i, loud) in [(0, 0.9), (3, 0.6), (8, 0.85), (11, 0.55)] {
                p.hit(KICK, at16(i), "k", loud);
            }
        }
    }
    if s.clap {
        for i in [4, 12] {
            p.hit(SNARE, at16(i), "cl", 0.8);
            p.hit(SNARE, at16(i), "s", 0.5);
        }
    }
    if s.halftime {
        p.hit(SNARE, at16(8), "s", 0.85);
        p.hit(SNARE, at16(8), "cl", 0.6);
        p.hit(SNARE, at16(15), "s", 0.25);
    }
    match s.hats {
        1 => {
            for i in [2, 6, 10, 14] {
                p.hit(HATS, at16(i), "h", 0.65);
            }
        }
        2 => {
            for i in 0..16 {
                let open = s.open && i % 4 == 2;
                let loud = if i % 2 == 0 { 0.4 } else { 0.65 };
                p.hit(
                    HATS,
                    at16(i),
                    if open { "o" } else { "h" },
                    if open { 0.55 } else { loud },
                );
            }
        }
        _ => {}
    }
    if s.shaker {
        for i in 0..8 {
            p.hit(
                HATS,
                at16(i * 2 + 1),
                "sh",
                if i % 2 == 1 { 0.7 } else { 0.45 },
            );
        }
    }
    if s.ride {
        for i in [0, 4, 8, 12] {
            p.hit(PERC, at16(i), "rd", 0.5);
        }
    }
    if s.toms {
        for (i, w) in [
            (10, "t1"),
            (11, "t1"),
            (12, "t2"),
            (13, "t2"),
            (14, "t3"),
            (15, "t3"),
        ] {
            p.hit(PERC, at16(i), w, 0.75);
        }
    }
    if s.roll {
        // A roll that tightens and swells into the next bar; timpani where
        // there is no beat.
        let word = if s.kick == Kick::None { "timp" } else { "s" };
        for i in 0..16 {
            let loud = 0.25 + 0.6 * i as f32 / 15.0;
            p.hit(SNARE, at16(i), word, loud);
            if i >= 8 {
                p.hit(SNARE, at16(i) + S16 / 2, word, loud * 0.9);
            }
        }
    }
    // Bass.
    match s.sub {
        1 => p.put(SUB, pitch(b0, BAR - S16, root, 0.7)),
        2 => {
            for (i, len, oct, loud) in [
                (0, 3, 0, 0.95),
                (3, 1, 0, 0.6),
                (6, 2, 0, 0.75),
                (8, 3, 0, 0.9),
                (11, 2, 12, 0.7),
                (14, 2, 0, 0.7),
            ] {
                p.put(SUB, pitch(at16(i), len * S16 - S16 / 4, root + oct, loud));
            }
        }
        _ => {}
    }
    if s.pulse {
        for i in (0..16).filter(|i| i % 4 != 0) {
            let loud = if i % 4 == 2 { 0.8 } else { 0.55 };
            p.put(PULSE, pitch(at16(i), S16 * 3 / 4, root + 12, loud));
        }
    }
    if s.drone {
        // A pedal on the tonic and its fifth, under every chord.
        for n in [26 + up, 33 + up] {
            p.put(DRONE, pitch(b0, BAR, n, 0.8));
        }
    }
    // Pads and strings: the chord across the bar.
    let held = BAR - S16 / 2;
    for &n in &voicing {
        if s.dark {
            p.put(PAD, pitch(b0, held, n, 0.55));
        }
        if s.air {
            p.put(AIR, pitch(b0, held, n + 12, 0.5));
        }
        if s.choir {
            p.put(CHOIR, pitch(b0, held, n, 0.6));
        }
    }
    match s.strings {
        1 => {
            for &n in &voicing {
                p.put(STRINGS, pitch(b0, held, n + 12, 0.45));
            }
            p.put(STRINGS, pitch(b0, held, root + 24, 0.5));
        }
        2 => {
            // Tremolo, rising through the bar.
            for i in 0..16 {
                let loud = 0.3 + 0.3 * i as f32 / 15.0;
                for k in [0, 2, 3] {
                    p.put(STRINGS, pitch(at16(i), S16, tone(k) + 12, loud));
                }
            }
        }
        _ => {}
    }
    // The arp: rising threes against the four, two octaves.
    match s.arp {
        1 => {
            for i in 0..8 {
                p.put(ARP, pitch(at16(i * 2), S16, tone(i as usize % 4) + 12, 0.4));
            }
        }
        2 => {
            for i in 0..16u32 {
                let (g, k) = (i / 3, i % 3);
                let oct = if g % 2 == 1 { 24 } else { 12 };
                let loud = if k == 0 { 0.8 } else { 0.55 };
                p.put(ARP, pitch(at16(i), S16, tone((g + k) as usize) + oct, loud));
            }
        }
        _ => {}
    }
    // Bells: stars, an irregular twinkle that changes every bar.
    if s.bells {
        let star: [(u32, usize); 5] = if bar.is_multiple_of(2) {
            [(0, 3), (5, 1), (7, 2), (10, 0), (13, 2)]
        } else {
            [(2, 2), (6, 3), (9, 1), (12, 3), (15, 0)]
        };
        for (i, k) in star {
            p.put(
                BELLS,
                pitch(at16(i), 4 * S16, tone(k) + 24, 0.5 * humanize(bar, i)),
            );
        }
    }
    if s.glass {
        for (i, k) in [(4u32, 2usize), (12, 3)] {
            p.put(GLASS, pitch(at16(i), 8 * S16, tone(k) + 12, 0.45));
        }
    }
    // Leads.
    let st = step(bar, s.prog);
    let notes: Vec<(usize, Line, i32, f32)> = match s.lead {
        Lead::None => vec![],
        // In the last horizon the motif starts two bars in, from its top.
        Lead::Sky if s.prog == Prog::Light => {
            vec![(FLUTE, line(SKY, st.saturating_sub(2)), 0, 0.8)]
        }
        Lead::Sky => vec![(FLUTE, line(SKY, st), 0, 0.8)],
        Lead::Corona => vec![
            (HORN, stretched(SKY, st), -12, 0.85),
            (BRASS, stretched(SKY, st), 0, 0.6),
        ],
        Lead::Wander => vec![(LEAD, line(WANDER, st), 0, 0.75)],
        Lead::Retro => vec![(LEAD, retro(WANDER, st), 0, 0.75)],
        Lead::Anthem => vec![
            (LEAD, line(ANTHEM, st), 0, 0.8),
            (BRASS, line(ANTHEM, st), -12, 0.7),
        ],
        Lead::Outro => vec![(FLUTE, line(OUTRO, st), 0, 0.7)],
    };
    let horn = match s.horn {
        Horn::None => vec![],
        Horn::Slow => vec![(HORN, stretched(WANDER, st), -12, 0.65)],
        Horn::Rise => vec![(HORN, line(RISE, st), 0, 0.7)],
        Horn::Jove => vec![
            (BRASS, line(RISE, st.saturating_sub(2)), 0, 0.7),
            (HORN, line(RISE, st.saturating_sub(2)), -12, 0.6),
        ],
    };
    // The counter-melody: motif I's long notes, an octave down, on strings.
    let counter = if s.counter {
        let l: Line = line(SKY, bar % 8)
            .into_iter()
            .filter(|&(i, _, _)| i == 0 || i == 8)
            .map(|(i, _, n)| (i, 8, n))
            .collect();
        vec![(STRINGS, l, -12, 0.7)]
    } else {
        vec![]
    };
    for (part, l, oct, loud) in notes.into_iter().chain(horn).chain(counter) {
        for (i, len, n) in l {
            p.put(
                part,
                pitch(
                    at16(i),
                    len * S16 - S16 / 4,
                    n + oct + up,
                    loud * humanize(bar, i),
                ),
            );
        }
    }
    // The orrery: each planet on its own period, counted from the
    // conjunction, walking the chord's tones.
    for i in 0..16u32 {
        let g = i64::from(bar * 16 + i) - i64::from(ORRERY * 16);
        let hits: Vec<(usize, &Planet)> = PLANETS
            .iter()
            .enumerate()
            .filter(|(k, pl)| s.orbits & (1 << k) != 0 && (g - pl.phase).rem_euclid(pl.period) == 0)
            .collect();
        // Two or more meeting: a conjunction, louder.
        let loud = if hits.len() > 1 { 0.9 } else { 0.7 };
        for (k, pl) in hits {
            let turn = (g - pl.phase).div_euclid(pl.period).rem_euclid(4) as usize;
            let n = if k == 7 {
                root + 12
            } else {
                tone(pl.order.get(turn).copied().unwrap_or(0)) + pl.octave
            };
            p.put(
                PLANET + k,
                pitch(at16(i), pl.len * S16, n, loud * humanize(bar, i + k as u32)),
            );
        }
    }
    // Jupiter's moons, counted from their shared start, periods 1:2:4.
    for i in 0..16u32 {
        let g = i64::from(bar * 16 + i) - i64::from(JOVE * 16);
        for (k, &(period, len, octave, order)) in MOONS.iter().enumerate() {
            if s.moons & (1 << k) == 0 || g.rem_euclid(period) != 0 {
                continue;
            }
            let turn = g.div_euclid(period).rem_euclid(4) as usize;
            let n = tone(order.get(turn).copied().unwrap_or(0)) + octave;
            let loud = if k == 0 { 0.7 } else { 0.8 };
            p.put(
                MOON + k,
                pitch(
                    at16(i),
                    len * S16,
                    n,
                    loud * humanize(bar, i + 40 + k as u32),
                ),
            );
        }
    }
    if s.gong {
        p.put(GONG, pitch(b0, 4 * BAR, root + 12, 0.8));
    }
}

/// The whole score.
fn compose() -> Parts {
    let mut p = Parts::new();
    for bar in 0..SONG_BARS as u32 {
        write_bar(&mut p, bar);
    }
    // Breaths: the last beat of those bars falls silent, held notes cut.
    for bar in (0..SONG_BARS as u32).filter(|&b| sec(b).breath) {
        let (lo, hi) = (bar * BAR + 3 * T, (bar + 1) * BAR);
        for part in p.notes.iter_mut() {
            part.retain(|n| n.at < lo || n.at >= hi);
            for n in part.iter_mut() {
                if n.at < lo && n.at + n.len > lo {
                    n.len = lo - n.at;
                }
            }
        }
    }
    p
}

fn parts() -> &'static Parts {
    static PARTS_CELL: std::sync::OnceLock<Parts> = std::sync::OnceLock::new();
    PARTS_CELL.get_or_init(compose)
}

pub fn song() -> Song {
    let p = parts();
    let bars = SONG_BARS as u32;
    let mut tracks = Vec::new();
    for (i, t) in TRACKS.iter().enumerate() {
        let Some(instrument) = instruments::Instrument::named(t.inst) else {
            eprintln!("music: no instrument {}", t.inst);
            continue;
        };
        let mut track = Track::new(i as u64 + 1, t.name, instrument);
        track.pan = t.pan;
        track.room = t.room;
        track.mono = t.mono;
        track.strip.level = t.level;
        track.set_notes(p.of(i).to_vec());
        tracks.push(track);
    }
    Song {
        bpm: BPM,
        bus: song::Bus {
            lofi: 0.04,
            echo: 0.2,
            level: 0.85,
        },
        chords: vec![0; bars as usize],
        tracks,
        ..Song::default()
    }
}

// ---------------------------------------------------------------- pulse

/// What the music is doing at a moment, for the pictures to hit on:
/// envelopes (1 at a hit, decaying) and whether this is a breath.
#[derive(Clone, Copy, Default)]
pub struct Pulse {
    pub kick: f32,
    pub snare: f32,
    pub crash: f32,
    pub lead: f32,
    /// Envelope of the bells / high plucks (stars twinkle on them).
    pub bell: f32,
    /// Envelopes of the orrery's planet voices, Mercury..Neptune (index
    /// 0..8); 0 where they don't play.
    pub orbit: [f32; 8],
    /// Envelopes of Jupiter's moons' voices, Io..Callisto.
    pub moons: [f32; 4],
    pub breath: bool,
}

struct Events {
    kick: Vec<f64>,
    snare: Vec<f64>,
    crash: Vec<f64>,
    lead: Vec<f64>,
    bell: Vec<f64>,
    orbit: Vec<Vec<f64>>,
    moons: Vec<Vec<f64>>,
}

fn secs(ticks: u32) -> f64 {
    engine::music::seconds(ticks, BPM)
}

fn events() -> &'static Events {
    static EVENTS: std::sync::OnceLock<Events> = std::sync::OnceLock::new();
    EVENTS.get_or_init(|| {
        let p = parts();
        let times = |ids: &[usize]| {
            let mut v: Vec<f64> = ids
                .iter()
                .flat_map(|&id| p.of(id).iter().map(|n| secs(n.at)))
                .collect();
            v.sort_by(f64::total_cmp);
            v.dedup();
            v
        };
        Events {
            kick: times(&[KICK]),
            snare: times(&[SNARE]),
            crash: p.crashes.iter().map(|&c| secs(c)).collect(),
            lead: times(&[LEAD, FLUTE, HORN]),
            bell: times(&[BELLS]),
            orbit: (0..8).map(|k| times(&[PLANET + k])).collect(),
            moons: (0..4).map(|k| times(&[MOON + k])).collect(),
        }
    })
}

pub fn pulse(t: f64) -> Pulse {
    let e = events();
    let env = |list: &[f64], rate: f64| {
        since(list, t)
            .map(|a| (-a * rate).exp() as f32)
            .unwrap_or(0.0)
    };
    let bar = (t / BAR_SECONDS).floor().max(0.0) as u32;
    let in_bar = (t / BAR_SECONDS).fract();
    let mut orbit = [0.0; 8];
    for (o, list) in orbit.iter_mut().zip(&e.orbit) {
        *o = env(list, 5.0);
    }
    let mut moons = [0.0; 4];
    for (o, list) in moons.iter_mut().zip(&e.moons) {
        *o = env(list, 9.0);
    }
    Pulse {
        kick: env(&e.kick, 7.0),
        snare: env(&e.snare, 9.0),
        crash: env(&e.crash, 2.5),
        lead: env(&e.lead, 6.0),
        bell: env(&e.bell, 4.0),
        orbit,
        moons,
        breath: sec(bar).breath && in_bar >= 0.75,
    }
}

/// The master's gain at `beat`: shut on a breath's last beat, a lift
/// through the climax, and the fade over the last two bars.
fn master(beat: f64) -> f32 {
    let bar = (beat / 4.0).floor().max(0.0) as u32;
    let in_bar = beat - f64::from(bar) * 4.0;
    let breath = if sec(bar).breath && in_bar >= 3.0 {
        (1.0 - (in_bar - 3.0) / 0.08).max(0.03)
    } else {
        1.0
    };
    // The climax: the anthem enters a little held back, and the second
    // half (with choir and the counter-melody) rides two decibels above it.
    let climax = match bar {
        86..=89 => 0.93,
        90..=97 => 1.1,
        _ => 1.0,
    };
    let end = SONG_BARS * 4.0;
    let fade = ((end - beat) / 8.0).clamp(0.0, 1.0);
    (breath * climax * fade) as f32
}

/// The score, as the engine plays it.
pub struct Music;

impl Score for Music {
    fn song(&self) -> Song {
        song()
    }

    fn bars(&self) -> f64 {
        SONG_BARS
    }

    fn groove(&self) -> (f64, f64) {
        (86.0, 94.0)
    }

    fn ride(&self, beat: f64, seq: &mut mixer::Seq) {
        let bar = (beat / 4.0).floor().max(0.0) as u32;
        let phase = beat.fract() as f32;
        let s = sec(bar);
        let duck = match s.kick {
            Kick::None => 1.0,
            Kick::Soft | Kick::Heart => 1.0 - 0.3 * (-phase * 9.0).exp(),
            Kick::Half | Kick::Four => 1.0 - 0.6 * (-phase * 9.0).exp(),
        };
        // Through a build the pads and hats rise from half to full.
        let in_bar = ((beat / 4.0).fract()) as f32;
        let swell = if s.roll { 0.45 + 0.65 * in_bar } else { 1.0 };
        for (i, t) in TRACKS.iter().enumerate() {
            if let Some(st) = seq.strip(i as u64 + 1) {
                st.level = t.level * if t.duck { duck } else { 1.0 } * if t.swell { swell } else { 1.0 };
            }
        }
    }

    fn gain(&self, beat: f64) -> f32 {
        master(beat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{Pump, SR, Spectrum};
    use score::Sound;
    use std::sync::Arc;

    fn rms(buf: &[f32]) -> f32 {
        (buf.iter().map(|x| x * x).sum::<f32>() / buf.len().max(1) as f32).sqrt()
    }

    /// Each part, soloed in a bar where the score has it play, is heard.
    #[test]
    fn every_part_sounds() {
        let s = song();
        assert_eq!(s.tracks.len(), PARTS, "every instrument exists");
        let mut quiet = Vec::new();
        for part in 0..PARTS {
            let Some(first) = parts().of(part).iter().map(|n| n.at / BAR).min() else {
                quiet.push((TRACKS.get(part).map(|t| t.name), 0.0));
                continue;
            };
            let mut seq = mixer::Seq::of(&s);
            seq.warm();
            for t in &mut seq.tracks {
                t.strip.mute = t.id != part as u64 + 1;
            }
            seq.seek(f64::from(first) * 4.0 - 0.25);
            // Four bars (Neptune is slow); heard = its loudest tenth of a
            // second, so a sparse part counts as much as a busy one.
            let mut buf = vec![0.0f32; (SR * 8.0) as usize * 2];
            play::Render::render(&mut seq, &mut buf);
            let level = buf
                .chunks((SR * 0.1) as usize * 2)
                .map(rms)
                .fold(0.0, f32::max);
            println!(
                "{:>8} from bar {first:>3}: rms {level:.4}",
                TRACKS.get(part).map_or("?", |t| t.name)
            );
            if level < 0.003 {
                quiet.push((TRACKS.get(part).map(|t| t.name), level));
            }
        }
        assert!(quiet.is_empty(), "silent parts: {quiet:?}");
    }

    /// What the render thread renders reaches the pictures' analyser at
    /// the song time it belongs to.
    #[test]
    fn spectrum_follows_the_render() {
        let spectrum = Arc::new(Spectrum::default());
        let mut pump = Pump::new(&Music, spectrum.clone());
        pump.seek_seconds(30.0);
        let mut buf = vec![0.0f32; SR as usize * 2];
        play::Render::render(&mut pump, &mut buf);
        let levels = spectrum.at(30.5);
        assert!(levels.iter().any(|l| *l > 0.05), "levels {levels:?}");
        assert!(spectrum.at(60.0).iter().all(|l| *l == 0.0));
    }

    /// Before each drop the last beat is near silence, and the drop's
    /// downbeat is loud.
    #[test]
    fn breaths_fall_silent_before_the_drops() {
        let breaths: Vec<u32> = (0..SONG_BARS as u32).filter(|&b| sec(b).breath).collect();
        assert_eq!(breaths, [27, 47, 85]);
        for bar in breaths {
            let mut pump = Pump::new(&Music, Arc::new(Spectrum::default()));
            pump.seek_seconds(f64::from(bar) * BAR_SECONDS);
            let beat = (SR * 0.5) as usize * 2;
            let mut buf = vec![0.0f32; beat * 5];
            play::Render::render(&mut pump, &mut buf);
            let played = rms(buf.get(..beat * 3).unwrap_or(&[]));
            let breath = rms(buf.get(beat * 3 + beat / 4..beat * 4).unwrap_or(&[]));
            let drop = rms(buf.get(beat * 4..).unwrap_or(&[]));
            println!("bar {bar}: beats 1-3 {played:.4}, breath {breath:.4}, drop {drop:.4}");
            assert!(
                breath < 0.01 && breath < played * 0.1,
                "bar {bar}: the breath is heard"
            );
            assert!(
                drop > breath * 10.0 && drop > played * 0.8,
                "bar {bar}: the drop is weak"
            );
        }
    }

    /// The orrery plays the real resonances: 13 Venus to 8 Earth between
    /// two of their meetings, 5 Jupiter to 2 Saturn in ten beats.
    #[test]
    fn the_orrery_keeps_the_resonances() {
        let count = |k: usize, from: u32, to: u32| {
            parts()
                .of(PLANET + k)
                .iter()
                .filter(|n| (from..to).contains(&n.at))
                .count()
        };
        // Venus and Earth meet every 104 sixteenths from the conjunction;
        // the third cycle (bars 81.5-88) has both playing throughout.
        let meet = ORRERY * BAR + 3 * 104 * S16;
        assert_eq!(
            (
                count(1, meet, meet + 104 * S16),
                count(2, meet, meet + 104 * S16)
            ),
            (13, 8)
        );
        let start = ORRERY * BAR;
        assert_eq!(
            (
                count(4, start, start + 10 * T),
                count(5, start, start + 10 * T)
            ),
            (5, 2)
        );
    }

    /// Jupiter's moons keep their Laplace resonance: in any span of
    /// eight sixteenths Io sounds four times, Europa twice, Ganymede once;
    /// Callisto comes round every nineteen.
    #[test]
    fn the_moons_keep_the_laplace_resonance() {
        let start = 74 * BAR;
        let count = |k: usize, from: u32, len: u32| {
            parts()
                .of(MOON + k)
                .iter()
                .filter(|n| (from..from + len).contains(&n.at))
                .count()
        };
        // Bars 74-75, where all four play.
        for w in 0..4 {
            let from = start + w * 8 * S16;
            assert_eq!(
                (
                    count(0, from, 8 * S16),
                    count(1, from, 8 * S16),
                    count(2, from, 8 * S16)
                ),
                (4, 2, 1),
                "window {w}"
            );
        }
        let callisto: Vec<u32> = parts()
            .of(MOON + 3)
            .iter()
            .map(|n| n.at)
            .filter(|&a| a >= start)
            .take(4)
            .collect();
        for pair in callisto.windows(2) {
            if let [a, b] = pair {
                assert_eq!(b - a, 19 * S16);
            }
        }
    }

    /// The climax is in a new key: the anthem's notes from bar 80 sit a
    /// minor third above the score's D minor.
    #[test]
    fn the_key_lifts_at_the_climax() {
        let pcs = |from: u32, to: u32| {
            let mut h = [0u32; 12];
            for part in [PAD, LEAD, SUB] {
                for n in parts()
                    .of(part)
                    .iter()
                    .filter(|n| (from * BAR..to * BAR).contains(&n.at))
                {
                    if let Sound::Pitch(m) = n.sound
                        && let Some(c) = h.get_mut((m as i32).rem_euclid(12) as usize)
                    {
                        *c += 1;
                    }
                }
            }
            h
        };
        let before = pcs(28, 44);
        let after = pcs(86, 94);
        // D and A carry Act II; F and C the climax, and D is gone from it.
        let get = |h: &[u32; 12], i: usize| h.get(i).copied().unwrap_or(0);
        assert!(get(&before, 2) > 0 && get(&before, 9) > 0);
        assert!(get(&after, 5) > get(&after, 2) && get(&after, 0) > 0);
        assert_eq!(get(&after, 2), 0, "no D natural in F minor's anthem");
    }
}
