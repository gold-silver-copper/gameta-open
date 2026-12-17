//! The soundtrack: an original score written note by note for the dive,
//! played on gameta's instruments (`song`, `instruments`, `mixer`, `play`).
//! 120 BPM, one bar = 2 s, in D minor; the hadal act is a minor third
//! higher (F minor).
//!
//! It follows the light, a motif per act: bright and rhythmic at the
//! surface (marimba, the flute's motif, four on the floor); pressure
//! drones, sub bass, sparse timpani, a sonar ping and long glass notes as
//! it sinks; a phrygian motif on the kanun at the ridge and the sitar over
//! the vents' heavy groove; the anthem and the key change down the trench,
//! building in three steps to a climax where the surface motif returns;
//! and at the bottom near silence and one melody on the vibraphone.
//!
//! The mixer has no sidechain, so [`Music::ride`] ducks the pads and
//! basses on every kick by riding their strip levels.

use engine::music::{BAR, S16, Score, T, hit, humanize, pitch, seconds, since};
use score as song;
use score::inst as instruments;
use score::seq as mixer;
use score::{Note, Song, Sound, Track};

pub const BAR_SECONDS: f64 = 2.0;
pub const SONG_BARS: f64 = 104.0;
const BPM: f32 = 120.0;
/// The bars the explore mode loops: the vent groove.
pub const LOOP_BARS: (f64, f64) = (60.0, 68.0);
/// From this bar on the score is a minor third higher.
pub const KEY_CHANGE_BAR: u32 = 72;

// ---------------------------------------------------------------- arrangement

#[derive(Clone, Copy, Default, PartialEq)]
enum Kick {
    #[default]
    None,
    Half,
    Four,
    /// Four on the floor with pickups: the vents' pressure.
    Heavy,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Pad {
    #[default]
    None,
    Air,
    Dark,
    Choir,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Lead {
    #[default]
    None,
    /// The surface motif, on the flute.
    Surface,
    /// The deep motif, on glass.
    Deep,
    /// The ridge motif, phrygian, on the kanun (the sonar act).
    Ridge,
    /// The ridge motif again, on the sitar, over the vents' groove.
    Vents,
    /// The trench anthem, on the saw lead.
    Anthem,
    /// The last melody at the bottom, on the vibraphone.
    Last,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Prog {
    #[default]
    Surface,
    Deep,
    Ridge,
    Anthem,
    Bottom,
}

/// What plays in one bar.
#[derive(Clone, Copy, Default)]
struct Sec {
    kick: Kick,
    clap: bool,
    /// 0 none, 1 off-beat eighths, 2 sixteenths, 3 quiet ticks.
    hats: u8,
    open: bool,
    sub: bool,
    drone: bool,
    reese: bool,
    pad: Pad,
    strings: bool,
    /// 0 none, 1 sparse, 2 the full pattern.
    marimba: u8,
    pluck: bool,
    tanpura: bool,
    lead: Lead,
    /// The surface motif returns on the flute against the anthem.
    counter: bool,
    /// Sonar pings: 0 none, 1 a bar, 4 a beat.
    ping: u8,
    prog: Prog,
    toms: bool,
    timp: bool,
    roll: bool,
    crash: bool,
    gong: bool,
    /// The last beat falls silent: a breath before the drop.
    breath: bool,
}

/// The score, bar by bar, in four acts that follow the pictures:
/// I Surface (0-23), II Twilight (24-47), III The Ridge (48-71),
/// IV Hadal (72-103, a minor third higher).
fn sec(bar: u32) -> Sec {
    let at = |b: &[u32]| b.contains(&bar);
    match bar {
        // I. The logo over the swell: marimba and air.
        0..=3 => Sec {
            pad: Pad::Air,
            marimba: 1,
            roll: bar == 3,
            ..Sec::default()
        },
        // The beat arrives on the surface.
        4..=7 => Sec {
            kick: Kick::Four,
            hats: 1,
            sub: true,
            pad: Pad::Air,
            marimba: 2,
            crash: bar == 4,
            roll: bar == 7,
            breath: bar == 7,
            ..Sec::default()
        },
        // The breach: through the surface, the flute's motif.
        8..=15 => Sec {
            kick: Kick::Four,
            clap: true,
            hats: 2,
            sub: true,
            pad: Pad::Air,
            marimba: 2,
            lead: Lead::Surface,
            crash: at(&[8, 12]),
            gong: bar == 8,
            roll: bar == 15,
            ..Sec::default()
        },
        // The sunlit zone: everything bright.
        16..=23 => Sec {
            kick: Kick::Four,
            clap: true,
            hats: 2,
            open: true,
            sub: true,
            pad: Pad::Air,
            strings: bar >= 20,
            marimba: 2,
            pluck: true,
            lead: Lead::Surface,
            crash: at(&[16, 20]),
            roll: bar == 23,
            breath: bar == 23,
            ..Sec::default()
        },
        // II. The ocean from orbit: the deep motif, the first pings.
        24..=31 => Sec {
            kick: Kick::Half,
            hats: 3,
            drone: true,
            pad: Pad::Dark,
            lead: Lead::Deep,
            ping: 1,
            prog: Prog::Deep,
            crash: bar == 24,
            gong: bar == 24,
            ..Sec::default()
        },
        // The twilight zone: the light goes, the kick goes.
        32..=39 => Sec {
            kick: if bar < 36 { Kick::Half } else { Kick::None },
            hats: 3,
            drone: true,
            pad: Pad::Dark,
            lead: Lead::Deep,
            timp: bar >= 36,
            ping: 1,
            prog: Prog::Deep,
            ..Sec::default()
        },
        // The midnight zone: drones, and plucks the swarm lights up on.
        40..=47 => Sec {
            hats: 3,
            drone: true,
            tanpura: true,
            pad: Pad::Dark,
            pluck: true,
            timp: true,
            prog: Prog::Deep,
            gong: bar == 40,
            roll: bar >= 46,
            breath: bar == 47,
            ..Sec::default()
        },
        // III. The Mid-Atlantic Ridge, by sonar: a ping on every beat.
        48..=59 => Sec {
            kick: if bar < 52 { Kick::Half } else { Kick::Four },
            hats: 1,
            reese: true,
            drone: true,
            pad: Pad::Dark,
            toms: at(&[55, 59]),
            lead: if bar >= 52 { Lead::Ridge } else { Lead::None },
            ping: 4,
            prog: Prog::Ridge,
            crash: at(&[48, 52, 56]),
            roll: bar == 59,
            ..Sec::default()
        },
        // The black smokers: the heavy groove.
        60..=71 => Sec {
            kick: Kick::Heavy,
            clap: true,
            hats: 2,
            open: bar >= 64,
            sub: true,
            reese: true,
            tanpura: true,
            pad: Pad::Choir,
            strings: bar >= 64,
            lead: Lead::Vents,
            prog: Prog::Ridge,
            crash: at(&[60, 64, 68]),
            gong: bar == 60,
            roll: bar >= 70,
            breath: bar == 71,
            ..Sec::default()
        },
        // IV. The trench: the anthem, a minor third up.
        // IV. The trench: the anthem, a minor third up. It starts wide
        // and half-time over the whole trench seen from above...
        72..=75 => Sec {
            kick: Kick::Half,
            hats: 1,
            sub: true,
            pad: Pad::Choir,
            strings: true,
            lead: Lead::Anthem,
            ping: 1,
            prog: Prog::Anthem,
            crash: bar == 72,
            gong: bar == 72,
            roll: bar == 75,
            ..Sec::default()
        },
        // ...the beat drops as the Trieste goes under...
        76..=79 => Sec {
            kick: Kick::Four,
            clap: true,
            hats: 2,
            open: true,
            sub: true,
            reese: true,
            pad: Pad::Choir,
            strings: true,
            lead: Lead::Anthem,
            ping: 1,
            prog: Prog::Anthem,
            crash: at(&[76]),
            ..Sec::default()
        },
        // ...and the climax: everything, timpani, and the surface motif
        // from the first act returning on the flute against the anthem.
        80..=85 => Sec {
            kick: Kick::Four,
            clap: true,
            hats: 2,
            open: true,
            sub: true,
            reese: true,
            pad: Pad::Choir,
            strings: true,
            pluck: true,
            lead: Lead::Anthem,
            counter: true,
            timp: true,
            ping: 1,
            prog: Prog::Anthem,
            crash: at(&[80, 82, 84]),
            roll: bar == 85,
            ..Sec::default()
        },
        // The last of the fall: the drums drop out, a roll, a breath.
        86..=87 => Sec {
            drone: true,
            pad: Pad::Choir,
            strings: true,
            lead: Lead::Anthem,
            prog: Prog::Anthem,
            roll: true,
            breath: bar == 87,
            ..Sec::default()
        },
        // The bottom: near silence, one melody.
        88..=95 => Sec {
            drone: true,
            pad: if bar >= 92 { Pad::Dark } else { Pad::None },
            lead: Lead::Last,
            ping: if bar.is_multiple_of(2) { 1 } else { 0 },
            prog: Prog::Bottom,
            gong: bar == 88,
            ..Sec::default()
        },
        96..=103 => Sec {
            drone: bar < 100,
            pad: Pad::Air,
            lead: if bar < 100 { Lead::Last } else { Lead::None },
            prog: Prog::Bottom,
            gong: bar == 100,
            ..Sec::default()
        },
        _ => Sec::default(),
    }
}

/// The key the bar is in, in semitones above D minor.
fn transpose(bar: u32) -> i32 {
    if bar >= KEY_CHANGE_BAR { 3 } else { 0 }
}

/// The bar's chord: bass root and a four-note voicing (MIDI, D minor).
fn chord(bar: u32, prog: Prog) -> (i32, [i32; 4]) {
    const DM9: (i32, [i32; 4]) = (38, [57, 60, 64, 65]);
    const DM: (i32, [i32; 4]) = (38, [57, 62, 65, 69]);
    const BBMAJ7: (i32, [i32; 4]) = (34, [58, 62, 65, 69]);
    const BB: (i32, [i32; 4]) = (34, [58, 62, 65, 70]);
    const FADD9: (i32, [i32; 4]) = (41, [57, 60, 65, 67]);
    const CADD9: (i32, [i32; 4]) = (36, [55, 60, 62, 64]);
    const C: (i32, [i32; 4]) = (36, [55, 60, 64, 67]);
    const GM: (i32, [i32; 4]) = (43, [55, 58, 62, 67]);
    const A: (i32, [i32; 4]) = (33, [57, 61, 64, 69]);
    const ASUS: (i32, [i32; 4]) = (33, [57, 62, 64, 69]);
    const AM7: (i32, [i32; 4]) = (33, [55, 60, 64, 67]);
    let (table, span) = match prog {
        Prog::Surface => ([DM9, BBMAJ7, FADD9, CADD9], 1),
        Prog::Deep => ([DM, BB, GM, A], 2),
        Prog::Ridge => ([DM, C, BB, ASUS], 1),
        Prog::Anthem => ([BBMAJ7, C, AM7, DM], 1),
        Prog::Bottom => ([DM, DM, BB, DM], 2),
    };
    table.get(((bar / span) % 4) as usize).copied().unwrap_or(DM)
}

// ---------------------------------------------------------------- pulses

/// What the music is doing at a moment, for the pictures to hit on:
/// envelopes (1 at a hit, decaying) and whether this is a breath.
#[derive(Clone, Copy, Default)]
pub struct Pulse {
    pub kick: f32,
    pub snare: f32,
    pub crash: f32,
    /// Any lead note (the motifs, the anthem, the last melody).
    pub lead: f32,
    /// Seconds since the last sonar ping (large if none).
    pub ping_age: f32,
    /// A pluck or marimba note: the swarm flashes on them.
    pub pluck: f32,
    pub breath: bool,
}

struct Events {
    kick: Vec<f64>,
    snare: Vec<f64>,
    crash: Vec<f64>,
    lead: Vec<(f64, f32)>,
    ping: Vec<f64>,
    pluck: Vec<f64>,
}

fn secs(ticks: u32) -> f64 {
    seconds(ticks, BPM)
}

fn events() -> &'static Events {
    static EVENTS: std::sync::OnceLock<Events> = std::sync::OnceLock::new();
    EVENTS.get_or_init(|| {
        let p = parts();
        let times = |notes: &[&[Note]]| {
            let mut v: Vec<f64> = notes.iter().flat_map(|n| n.iter()).map(|n| secs(n.at)).collect();
            v.sort_by(f64::total_cmp);
            v.dedup();
            v
        };
        let mut lead: Vec<(f64, f32)> = [&p.flute, &p.glass, &p.lead, &p.vibes, &p.kanun, &p.sitar]
            .iter()
            .flat_map(|v| v.iter())
            .map(|n| {
                let midi = match n.sound {
                    Sound::Pitch(m) => m,
                    _ => 0.0,
                };
                (secs(n.at), midi)
            })
            .collect();
        lead.sort_by(|a, b| a.0.total_cmp(&b.0));
        Events {
            kick: times(&[&p.kick]),
            snare: times(&[&p.snare]),
            crash: p.crashes.iter().map(|&c| secs(c)).collect(),
            lead,
            ping: times(&[&p.ping]),
            pluck: times(&[&p.pluck, &p.marimba]),
        }
    })
}

pub fn pulse(t: f64) -> Pulse {
    let e = events();
    let env = |list: &[f64], rate: f64| since(list, t).map(|a| (-a * rate).exp() as f32).unwrap_or(0.0);
    let li = e.lead.partition_point(|x| x.0 <= t);
    let last = li.checked_sub(1).and_then(|j| e.lead.get(j));
    let bar = (t / BAR_SECONDS).floor().max(0.0) as u32;
    let in_bar = (t / BAR_SECONDS).fract();
    Pulse {
        kick: env(&e.kick, 7.0),
        snare: env(&e.snare, 9.0),
        crash: env(&e.crash, 2.5),
        lead: last.map(|&(at, _)| (-(t - at) * 5.0).exp() as f32).unwrap_or(0.0),
        ping_age: since(&e.ping, t).unwrap_or(99.0) as f32,
        pluck: env(&e.pluck, 10.0),
        breath: sec(bar).breath && in_bar >= 0.75,
    }
}

/// The lead notes from `t0` to `t1` seconds: (start, MIDI), for pictures
/// that draw the melody.
pub fn lead_notes(t0: f64, t1: f64) -> Vec<(f64, f32)> {
    let e = events();
    let a = e.lead.partition_point(|x| x.0 < t0);
    let b = e.lead.partition_point(|x| x.0 <= t1);
    e.lead.get(a..b).map(<[_]>::to_vec).unwrap_or_default()
}

// ---------------------------------------------------------------- notes

/// A melody as (sixteenth, length in sixteenths, MIDI) per bar of a phrase.
type Phrase = &'static [&'static [(u32, u32, i32)]];

/// The surface motif: syncopated, climbing to the fifth.
const SURFACE: Phrase = &[
    &[(0, 2, 74), (2, 2, 77), (4, 3, 81), (7, 1, 79), (8, 2, 77), (10, 2, 76), (12, 4, 74)],
    &[(0, 2, 74), (2, 2, 77), (4, 3, 82), (7, 1, 81), (8, 4, 77), (12, 2, 74), (14, 2, 72)],
    &[(0, 2, 72), (2, 2, 77), (4, 3, 81), (7, 1, 84), (8, 2, 81), (10, 2, 79), (12, 4, 77)],
    &[(0, 3, 76), (3, 3, 79), (6, 2, 84), (8, 2, 83), (10, 2, 81), (12, 4, 79)],
];

/// The deep motif: long notes over the slow progression, eight bars.
const DEEP: Phrase = &[
    &[(0, 8, 69), (8, 8, 72)],
    &[(0, 12, 74), (12, 4, 72)],
    &[(0, 8, 70), (8, 8, 77)],
    &[(0, 12, 74), (12, 4, 70)],
    &[(0, 8, 67), (8, 8, 70)],
    &[(0, 12, 74), (12, 4, 79)],
    &[(0, 8, 76), (8, 8, 73)],
    &[(0, 16, 69)],
];

/// The ridge motif: down the phrygian scale from the fifth and back up,
/// the flat second (E flat) the colour of the act.
const RIDGE: Phrase = &[
    &[(0, 3, 62), (3, 3, 69), (6, 2, 67), (8, 2, 65), (10, 2, 63), (12, 4, 62)],
    &[(0, 3, 62), (3, 3, 65), (6, 2, 67), (8, 4, 69), (12, 2, 70), (14, 2, 69)],
    &[(0, 3, 74), (3, 3, 72), (6, 2, 70), (8, 2, 69), (10, 2, 67), (12, 4, 69)],
    &[(0, 6, 62), (6, 2, 63), (8, 8, 62)],
];

/// The anthem down the trench.
const ANTHEM: Phrase = &[
    &[(0, 4, 77), (4, 4, 81), (8, 2, 79), (10, 2, 77), (12, 4, 74)],
    &[(0, 6, 76), (6, 2, 77), (8, 4, 79), (12, 4, 84)],
    &[(0, 8, 81), (8, 4, 79), (12, 4, 76)],
    &[(0, 8, 74), (8, 4, 76), (12, 4, 77)],
];

/// The last melody: the surface motif, slowed, alone.
const LAST: Phrase = &[
    &[(0, 6, 74), (6, 2, 77), (8, 8, 81)],
    &[(0, 8, 79), (8, 8, 77)],
    &[(0, 4, 76), (4, 4, 77), (8, 8, 74)],
    &[(0, 16, 69)],
    &[(0, 6, 74), (6, 2, 77), (8, 6, 82), (14, 2, 81)],
    &[(0, 8, 79), (8, 4, 77), (12, 4, 76)],
    &[(0, 8, 77), (8, 8, 76)],
    &[(0, 16, 74)],
];

#[derive(Clone, Default)]
struct Parts {
    crashes: Vec<u32>,
    kick: Vec<Note>,
    snare: Vec<Note>,
    hats: Vec<Note>,
    perc: Vec<Note>,
    sub: Vec<Note>,
    drone: Vec<Note>,
    reese: Vec<Note>,
    air: Vec<Note>,
    dark: Vec<Note>,
    choir: Vec<Note>,
    strings: Vec<Note>,
    marimba: Vec<Note>,
    pluck: Vec<Note>,
    tanpura: Vec<Note>,
    flute: Vec<Note>,
    glass: Vec<Note>,
    lead: Vec<Note>,
    vibes: Vec<Note>,
    ping: Vec<Note>,
    gong: Vec<Note>,
    kanun: Vec<Note>,
    sitar: Vec<Note>,
}

impl Parts {
    fn all(&mut self) -> [&mut Vec<Note>; 22] {
        [
            &mut self.kick,
            &mut self.snare,
            &mut self.hats,
            &mut self.perc,
            &mut self.sub,
            &mut self.drone,
            &mut self.reese,
            &mut self.air,
            &mut self.dark,
            &mut self.choir,
            &mut self.strings,
            &mut self.marimba,
            &mut self.pluck,
            &mut self.tanpura,
            &mut self.flute,
            &mut self.glass,
            &mut self.lead,
            &mut self.vibes,
            &mut self.ping,
            &mut self.gong,
            &mut self.kanun,
            &mut self.sitar,
        ]
    }
}

fn write_bar(p: &mut Parts, bar: u32) {
    let s = sec(bar);
    let b0 = bar * BAR;
    let at16 = |i: u32| b0 + i * S16;
    let tr = transpose(bar);
    let (root, voicing) = chord(bar, s.prog);
    let root = root + tr;
    let voicing = voicing.map(|n| n + tr);
    if s.crash {
        p.crashes.push(b0);
    }
    // Drums.
    match s.kick {
        Kick::None => {}
        Kick::Half => {
            p.kick.extend(hit(at16(0), "k", 0.95));
            p.kick.extend(hit(at16(10), "k", 0.7));
        }
        Kick::Four | Kick::Heavy => {
            for i in [0, 4, 8, 12] {
                p.kick.extend(hit(at16(i), "k", 0.95));
            }
            if s.kick == Kick::Heavy {
                for i in [7, 14, 15] {
                    p.kick.extend(hit(at16(i), "k", 0.6));
                }
            }
        }
    }
    if s.clap {
        for i in [4, 12] {
            p.snare.extend(hit(at16(i), "cl", 0.85));
            p.snare.extend(hit(at16(i), "s", 0.45));
        }
    }
    match s.hats {
        1 => {
            for i in [2, 6, 10, 14] {
                p.hats.extend(hit(at16(i), "h", 0.7));
            }
        }
        2 => {
            for i in 0..16 {
                let open = s.open && i % 4 == 2;
                let loud = if i % 2 == 0 { 0.45 } else { 0.7 };
                p.hats.extend(hit(at16(i), if open { "o" } else { "h" }, if open { 0.6 } else { loud }));
            }
        }
        3 => {
            for i in [3, 7, 11, 13, 15] {
                p.hats.extend(hit(at16(i), "h", 0.3));
            }
            p.hats.extend(hit(at16(6), "rim", 0.35));
        }
        _ => {}
    }
    if s.timp {
        p.perc.extend(hit(at16(0), "timp", 0.8));
        p.perc.extend(hit(at16(0), "boom", 0.55));
        if bar % 2 == 1 {
            p.perc.extend(hit(at16(11), "timp", 0.45));
        }
    }
    if s.crash {
        p.perc.extend(hit(at16(0), "cr", 0.9));
        p.perc.extend(hit(at16(0), "boom", 0.8));
    }
    if s.toms {
        for (i, w) in [(12, "t1"), (13, "t1"), (14, "t2"), (15, "t3")] {
            p.perc.extend(hit(at16(i), w, 0.8));
        }
    }
    if s.roll {
        // A snare roll that tightens and swells into the next bar.
        for i in 0..16 {
            let loud = 0.3 + 0.6 * i as f32 / 15.0;
            p.snare.extend(hit(at16(i), "s", loud));
            if i >= 8 {
                p.snare.extend(hit(at16(i) + S16 / 2, "s", loud * 0.9));
            }
        }
    }
    // Bass.
    if s.sub {
        p.sub.push(pitch(b0, 6 * S16, root, 0.95));
        for i in [6, 10, 14] {
            let oct = if i == 10 { 12 } else { 0 };
            p.sub.push(pitch(at16(i), 2 * S16, root + oct, 0.75));
        }
    }
    if s.drone {
        // The pressure: the root held under everything, an octave down.
        // At the bottom it is barely there: the melody is alone.
        let loud = if s.prog == Prog::Bottom { 0.2 } else { 0.85 };
        p.drone.push(pitch(b0, BAR - S16 / 2, root, loud));
    }
    if s.reese {
        for i in [0, 3, 6, 10, 14] {
            p.reese.push(pitch(at16(i), 2 * S16, root + 12, if i == 0 { 0.9 } else { 0.7 }));
        }
    }
    if s.tanpura {
        for (i, n) in [(0, root + 24), (4, root + 31), (8, root + 36), (12, root + 24)] {
            p.tanpura.push(pitch(at16(i), 4 * S16, n, 0.6));
        }
    }
    // Pads and strings: the chord across the bar.
    let held = BAR - S16 / 2;
    for &n in &voicing {
        match s.pad {
            Pad::Air => p.air.push(pitch(b0, held, n + 12, 0.5)),
            Pad::Dark => p.dark.push(pitch(b0, held, n, if s.prog == Prog::Bottom { 0.25 } else { 0.55 })),
            Pad::Choir => p.choir.push(pitch(b0, held, n, 0.6)),
            Pad::None => {}
        }
        if s.strings {
            p.strings.push(pitch(b0, held, n + 12, 0.45));
        }
    }
    if s.strings {
        p.strings.push(pitch(b0, held, root + 24, 0.5));
    }
    // Marimba: the chord tones rippling up, sparse then full.
    if s.marimba > 0 {
        let order = [0usize, 2, 1, 3, 2, 0, 3, 1];
        for i in 0..16u32 {
            if s.marimba == 1 && i % 4 == 1 {
                continue;
            }
            if s.marimba == 1 && i % 2 == 1 {
                continue;
            }
            let n = voicing.get(order.get(i as usize % 8).copied().unwrap_or(0)).copied().unwrap_or(62);
            let oct = if i % 8 >= 4 { 24 } else { 12 };
            p.marimba.push(pitch(at16(i), 2 * S16, n + oct, if i % 4 == 0 { 0.85 } else { 0.6 }));
        }
    }
    // Plucks: off-beat chord stabs that climb.
    if s.pluck {
        for (k, i) in [2u32, 5, 7, 10, 13, 15].iter().enumerate() {
            let n = voicing.get(k % 4).copied().unwrap_or(62);
            p.pluck.push(pitch(at16(*i), S16 + S16 / 2, n + 12, 0.6 + 0.05 * k as f32));
        }
    }
    // Sonar pings: one high note, the room and the echo make it a ping.
    let ping_n = 93 + tr;
    match s.ping {
        1 => p.ping.push(pitch(b0, 3 * S16, ping_n, if s.prog == Prog::Bottom { 0.4 } else { 0.7 })),
        4 => {
            for i in [0, 4, 8, 12] {
                p.ping.push(pitch(at16(i), 2 * S16, ping_n, if i == 0 { 0.7 } else { 0.45 }));
            }
        }
        _ => {}
    }
    // Leads.
    let (phrase, out, first): (Phrase, &mut Vec<Note>, u32) = match s.lead {
        Lead::Surface => (SURFACE, &mut p.flute, 8),
        Lead::Deep => (DEEP, &mut p.glass, 24),
        Lead::Ridge => (RIDGE, &mut p.kanun, 52),
        Lead::Vents => (RIDGE, &mut p.sitar, 60),
        Lead::Anthem => (ANTHEM, &mut p.lead, KEY_CHANGE_BAR),
        Lead::Last => (LAST, &mut p.vibes, 88),
        Lead::None => (&[], &mut p.sub, 0),
    };
    if let Some(line) = phrase.get((bar.saturating_sub(first) as usize) % phrase.len().max(1)) {
        for &(i, len, n) in line.iter() {
            let loud = if s.lead == Lead::Last { 0.7 } else { 0.75 * humanize(bar, i) };
            let oct = if matches!(s.lead, Lead::Ridge | Lead::Vents) { 12 } else { 0 };
            out.push(pitch(at16(i), len * S16 - S16 / 4, n + tr + oct, loud));
        }
    }
    if s.counter
        && let Some(line) = ANTHEM.get((bar - KEY_CHANGE_BAR) as usize % ANTHEM.len())
    {
        // The anthem doubled an octave up on glass: the climax shines.
        for &(i, len, n) in line.iter() {
            p.glass.push(pitch(at16(i), len * S16 - S16 / 4, n + tr + 12, 0.55));
        }
    }
    if s.counter
        && let Some(line) = SURFACE.get((bar as usize) % SURFACE.len())
    {
        for &(i, len, n) in line.iter() {
            p.flute.push(pitch(at16(i), len * S16 - S16 / 4, n + tr, 0.6 * humanize(bar, i + 7)));
        }
    }
    if s.gong {
        p.gong.push(pitch(b0, 4 * BAR, 38 + tr, if bar >= 88 { 0.35 } else { 0.8 }));
    }
}

/// Levels the pump rides: (track, resting level, ducks under the kick,
/// swells through a build).
const RIDDEN: [(u64, f32, bool, bool); 10] = [
    (5, 0.85, true, false),
    (7, 0.55, true, false),
    (8, 0.55, true, true),
    (9, 0.7, true, true),
    (10, 0.8, false, true),
    (11, 0.7, false, true),
    (12, 0.5, true, false),
    (13, 0.4, true, true),
    (3, 0.6, false, true),
    (14, 0.45, false, true),
];

/// The whole score.
fn compose() -> Parts {
    let mut p = Parts::default();
    for bar in 0..SONG_BARS as u32 {
        write_bar(&mut p, bar);
    }
    // Breaths: the last beat of those bars falls silent, held notes cut.
    for bar in (0..SONG_BARS as u32).filter(|&b| sec(b).breath) {
        let (lo, hi) = (bar * BAR + 3 * T, (bar + 1) * BAR);
        for part in p.all() {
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
    static PARTS: std::sync::OnceLock<Parts> = std::sync::OnceLock::new();
    PARTS.get_or_init(compose)
}

/// Track ids and the instruments they play, for the tests.
pub const TRACKS: [(u64, &str, &str); 22] = [
    (1, "kick", "tight kit"),
    (2, "snare", "tight kit"),
    (3, "hats", "tight kit"),
    (4, "perc", "storm kit"),
    (5, "sub", "808 bass"),
    (6, "drone", "subbass"),
    (7, "reese", "reese bass"),
    (8, "air", "air pads"),
    (9, "dark", "dark pads"),
    (10, "choir", "choir pads"),
    (11, "strings", "strings"),
    (12, "marimba", "marimba"),
    (13, "pluck", "saw pluck"),
    (14, "tanpura", "tanpura"),
    (15, "flute", "flute"),
    (16, "glass", "glass"),
    (17, "lead", "saw lead"),
    (18, "vibes", "vibes"),
    (19, "ping", "bell"),
    (20, "gong", "gong"),
    (21, "kanun", "kanun"),
    (22, "sitar", "sitar"),
];

pub fn song() -> Song {
    let mut p = parts().clone();
    let bars = SONG_BARS as u32;
    let mut tracks = Vec::new();
    // (pan, room, level, mono) per track id.
    let mix: [(f32, f32, f32, bool); 22] = [
        (0.0, 0.05, 0.95, false),
        (0.05, 0.25, 0.7, false),
        (0.25, 0.1, 0.6, false),
        (-0.1, 0.4, 0.6, false),
        (0.0, 0.0, 0.85, true),
        (0.0, 0.1, 0.8, true),
        (0.0, 0.05, 0.55, true),
        (0.15, 0.7, 0.55, false),
        (-0.15, 0.7, 0.7, false),
        (0.0, 0.8, 0.8, false),
        (0.1, 0.6, 0.7, false),
        (-0.3, 0.35, 0.5, false),
        (0.35, 0.4, 0.4, false),
        (-0.2, 0.6, 0.45, false),
        (0.05, 0.5, 0.55, true),
        (-0.25, 0.7, 0.6, false),
        (0.05, 0.45, 0.5, true),
        (0.2, 0.75, 0.65, false),
        (0.3, 0.9, 0.45, false),
        (0.0, 0.85, 0.5, false),
        (-0.2, 0.45, 0.55, false),
        (0.15, 0.5, 0.55, false),
    ];
    let notes = p.all();
    for (((id, name, inst), notes), (pan, room, level, mono)) in TRACKS.iter().zip(notes).zip(mix) {
        let Some(instrument) = instruments::Instrument::named(inst) else {
            eprintln!("music: no instrument {inst}");
            continue;
        };
        let mut t = Track::new(*id, *name, instrument);
        t.pan = pan;
        t.room = room;
        t.mono = mono;
        t.strip.level = level;
        t.set_notes(std::mem::take(notes));
        tracks.push(t);
    }
    Song {
        bpm: BPM,
        bus: song::Bus {
            lofi: 0.04,
            echo: 0.3,
            level: 1.0,
        },
        chords: vec![0; bars as usize],
        tracks,
        ..Song::default()
    }
}

// ---------------------------------------------------------------- the mix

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
        LOOP_BARS
    }

    fn ride(&self, beat: f64, seq: &mut mixer::Seq) {
        let bar = (beat / 4.0).floor().max(0.0) as u32;
        let phase = beat.fract() as f32;
        let s = sec(bar);
        let duck = match s.kick {
            Kick::None => 1.0,
            Kick::Half => 1.0 - 0.45 * (-((beat % 4.0) as f32) * 6.0).exp(),
            _ => 1.0 - 0.6 * (-phase * 9.0).exp(),
        };
        // Through a build the pads and hats rise from half to full.
        let in_bar = ((beat / 4.0).fract()) as f32;
        let swell = if s.roll { 0.45 + 0.65 * in_bar } else { 1.0 };
        for (id, level, ducks, swells) in RIDDEN {
            if let Some(st) = seq.strip(id) {
                st.level = level * if ducks { duck } else { 1.0 } * if swells { swell } else { 1.0 };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{Pump, SR, Spectrum};
    use std::sync::Arc;

    fn rms_solo(id: u64, bar: u32) -> f32 {
        let s = song();
        let mut seq = mixer::Seq::of(&s);
        seq.warm();
        for t in &mut seq.tracks {
            t.strip.mute = t.id != id;
        }
        seq.seek(f64::from(bar) * 4.0 - 0.25);
        let mut buf = vec![0.0f32; (SR * 2.0) as usize * 2];
        play::Render::render(&mut seq, &mut buf);
        (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt()
    }

    /// Every instrument the score names exists.
    #[test]
    fn every_instrument_exists() {
        for (_, _, inst) in TRACKS {
            assert!(instruments::Instrument::named(inst).is_some(), "no instrument {inst}");
        }
    }

    /// Each part, soloed in a bar where the score has it play, is heard.
    #[test]
    fn every_part_sounds() {
        let parts: [(u64, u32); 22] = [
            (1, 10),
            (2, 10),
            (3, 10),
            (4, 36),
            (5, 10),
            (6, 32),
            (7, 50),
            (8, 0),
            (9, 32),
            (10, 62),
            (11, 20),
            (12, 4),
            (13, 18),
            (14, 42),
            (15, 9),
            (16, 25),
            (17, 73),
            (18, 89),
            (19, 49),
            (20, 24),
            (21, 53),
            (22, 61),
        ];
        let mut quiet = Vec::new();
        for (id, bar) in parts {
            let rms = rms_solo(id, bar);
            println!("track {id} bar {bar}: rms {rms:.4}");
            if rms < 0.002 {
                quiet.push((id, rms));
            }
        }
        assert!(quiet.is_empty(), "silent parts: {quiet:?}");
    }

    /// The pings the pictures draw sonar rings on are in the score where
    /// the sonar scenes are, and nowhere at the surface.
    #[test]
    fn pings_follow_the_dive() {
        let e = events();
        assert!(e.ping.iter().all(|&t| t >= 24.0 * BAR_SECONDS));
        let ridge = e.ping.iter().filter(|&&t| (48.0 * BAR_SECONDS..60.0 * BAR_SECONDS).contains(&t)).count();
        assert_eq!(ridge, 12 * 4);
    }

    /// The climax is a minor third above the rest.
    #[test]
    fn the_anthem_is_in_the_new_key() {
        let anthem: Vec<f32> = lead_notes(72.0 * BAR_SECONDS, 76.0 * BAR_SECONDS - 0.01).iter().map(|n| n.1).collect();
        let first: Vec<f32> = ANTHEM.iter().flat_map(|b| b.iter()).map(|n| (n.2 + 3) as f32).collect();
        assert_eq!(anthem, first);
    }

    /// Each act has its own lead voice and its own motif: the flute's at
    /// the surface, glass in the twilight, the phrygian ridge motif on
    /// kanun then sitar at the ridge and the vents, the anthem and the
    /// vibraphone in the trench.
    #[test]
    fn each_act_has_its_own_motif() {
        let p = parts();
        let has = |v: &[Note], a: u32, b: u32| v.iter().any(|n| (a * BAR..b * BAR).contains(&n.at));
        assert!(has(&p.flute, 8, 24) && !has(&p.glass, 0, 24));
        assert!(has(&p.glass, 24, 48) && !has(&p.flute, 24, 48));
        assert!(has(&p.kanun, 48, 60) && has(&p.sitar, 60, 72));
        assert!(!has(&p.glass, 48, 72) && !has(&p.flute, 48, 72));
        assert!(has(&p.lead, 72, 88) && has(&p.vibes, 88, 104));
        let first = |phrase: Phrase| phrase.iter().flat_map(|b| b.iter()).map(|n| n.2 % 12).take(6).collect::<Vec<_>>();
        assert_ne!(first(RIDGE), first(DEEP));
        assert_ne!(first(RIDGE), first(SURFACE));
        // The flat second that colours the ridge's mode is in its motif.
        assert!(RIDGE.iter().flat_map(|b| b.iter()).any(|n| n.2 % 12 == 3));
    }

    /// The trench's last bars before the drop are the loudest of the dive,
    /// louder than the vents' groove, and the bottom a real hush.
    #[test]
    fn the_climax_peaks_and_the_bottom_is_a_hush() {
        let rms = |bar: u32| {
            let mut pump = Pump::new(&Music, Arc::new(Spectrum::default()));
            pump.seek_seconds(f64::from(bar) * BAR_SECONDS);
            let mut buf = vec![0.0f32; (SR * 8.0) as usize * 2];
            play::Render::render(&mut pump, &mut buf);
            (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt()
        };
        let (vents, climax, bottom) = (rms(64), rms(80), rms(88));
        println!("vents {vents:.3} climax {climax:.3} bottom {bottom:.3}");
        assert!(climax > vents * 1.05, "climax {climax} vents {vents}");
        assert!(bottom < climax * 0.2, "bottom {bottom} climax {climax}");
    }

    /// What the render thread renders reaches the pictures' analyser at
    /// the song time it belongs to.
    #[test]
    fn spectrum_follows_the_render() {
        let spectrum = Arc::new(Spectrum::default());
        let mut pump = Pump::new(&Music, spectrum.clone());
        pump.seek_seconds(20.0);
        let mut buf = vec![0.0f32; SR as usize * 2];
        play::Render::render(&mut pump, &mut buf);
        let levels = spectrum.at(20.5);
        assert!(levels.iter().any(|l| *l > 0.05), "levels {levels:?}");
        assert!(spectrum.at(40.0).iter().all(|l| *l == 0.0));
    }
}
