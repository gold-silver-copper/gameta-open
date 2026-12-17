//! The soundtrack: an original score written note by note for the demo's
//! scenes, played on the instruments of gameta's audio stack (`song`,
//! `instruments`, `mixer`, `play`). 120 BPM in A minor, one bar = 2 s.
//!
//! The engine's pump plays it; [`Music::ride`] ducks the pads and basses
//! on every kick by riding their strip levels.

use engine::music::{BAR, S16, Score, T, envelope, hit, humanize, onsets, pitch, seconds};
use score as song;
use score::inst as instruments;
use score::seq as mixer;
use score::{Note, Song, Sound, Track};

pub const BAR_SECONDS: f64 = 2.0;
pub const SONG_BARS: f64 = 94.0;
const BPM: f32 = 120.0;

// ---------------------------------------------------------------- arrangement

#[derive(Clone, Copy, Default, PartialEq)]
enum Kick {
    #[default]
    None,
    Half,
    Four,
    Break,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Pad {
    #[default]
    None,
    Dark,
    Air,
    Choir,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Lead {
    #[default]
    None,
    A,
    B,
    Anthem,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Prog {
    #[default]
    Main,
    Alt,
    Anthem,
    Break,
}

/// What plays in one bar.
#[derive(Clone, Copy, Default)]
struct Sec {
    kick: Kick,
    clap: bool,
    hats: u8,
    open: bool,
    ride: bool,
    sub: bool,
    reese: bool,
    pad: Pad,
    strings: bool,
    arp: bool,
    lead: Lead,
    bells: bool,
    acid: bool,
    glass: bool,
    toms: bool,
    prog: Prog,
    roll: bool,
    crash: bool,
    gong: bool,
    /// The last beat falls silent: a breath before the drop.
    breath: bool,
}

/// The score, bar by bar, in four acts that follow the pictures:
/// I Earth (0-27), II Data (28-49), III Descent (50-71), IV Climax
/// (72-93, a whole tone higher).
fn sec(bar: u32) -> Sec {
    let full = Sec {
        kick: Kick::Four,
        clap: true,
        hats: 2,
        sub: true,
        pad: Pad::Dark,
        arp: true,
        ..Sec::default()
    };
    let at = |b: &[u32]| b.contains(&bar);
    match bar {
        // I. The chrome logo: bells over air.
        0..=3 => Sec {
            pad: Pad::Air,
            bells: true,
            roll: bar == 3,
            ..Sec::default()
        },
        // The globe: the kick arrives.
        4..=9 => Sec {
            kick: if bar < 6 { Kick::Half } else { Kick::Four },
            hats: if bar >= 6 { 1 } else { 0 },
            sub: true,
            pad: Pad::Dark,
            bells: bar < 6,
            arp: bar >= 8,
            roll: bar == 9,
            crash: bar == 4,
            ..Sec::default()
        },
        // The globe unrolls; Mercator.
        10..=15 => Sec {
            open: bar >= 12,
            glass: bar >= 12,
            roll: bar == 15,
            crash: bar == 10,
            ..full
        },
        // The projection suite: one map a bar, the first theme.
        16..=27 => Sec {
            open: true,
            lead: Lead::A,
            roll: bar == 27,
            breath: bar == 27,
            crash: at(&[16, 20, 24]),
            ..full
        },
        // II. Air traffic: the second theme on the lifted progression.
        28..=33 => Sec {
            open: true,
            sub: false,
            reese: true,
            pad: Pad::Air,
            strings: true,
            lead: Lead::B,
            prog: Prog::Alt,
            crash: bar == 28,
            ..full
        },
        // Wind.
        34..=37 => Sec {
            hats: 1,
            pad: Pad::Air,
            strings: true,
            prog: Prog::Alt,
            roll: bar == 37,
            ..full
        },
        // Earthquakes.
        38..=41 => Sec {
            ride: true,
            glass: true,
            crash: bar == 38,
            ..full
        },
        // The hexagons rise.
        42..=45 => Sec {
            open: true,
            toms: true,
            reese: true,
            roll: bar == 45,
            crash: bar == 42,
            ..full
        },
        // Prisms and spikes.
        46..=49 => Sec {
            open: true,
            lead: Lead::B,
            prog: Prog::Alt,
            roll: bar == 49,
            crash: bar == 46,
            ..full
        },
        // III. The Himalaya: choir and strings, no drums.
        50..=57 => Sec {
            pad: Pad::Choir,
            strings: true,
            bells: bar >= 52,
            sub: bar >= 54,
            prog: Prog::Break,
            roll: bar >= 56,
            gong: bar == 50,
            ..Sec::default()
        },
        // Orbit: back in.
        58..=61 => Sec {
            open: true,
            lead: Lead::A,
            crash: bar == 58,
            ..full
        },
        // The dive: everything tightens, then a breath.
        62..=63 => Sec {
            kick: Kick::Half,
            reese: true,
            pad: Pad::Choir,
            roll: true,
            breath: bar == 63,
            ..Sec::default()
        },
        // Manhattan at night: breakbeat and acid.
        64..=71 => Sec {
            kick: Kick::Break,
            open: true,
            sub: false,
            reese: true,
            arp: false,
            acid: true,
            roll: bar == 71,
            breath: bar == 71,
            crash: at(&[64, 68]),
            ..full
        },
        // IV. Dymaxion: the anthem, a whole tone up.
        72..=79 => Sec {
            ride: true,
            hats: 1,
            pad: Pad::Air,
            strings: true,
            lead: Lead::Anthem,
            prog: Prog::Anthem,
            roll: bar == 79,
            crash: at(&[72, 76]),
            gong: bar == 72,
            ..full
        },
        // The tunnel.
        80..=81 => Sec {
            open: true,
            reese: true,
            acid: true,
            crash: bar == 80,
            ..full
        },
        // The atlas: everything.
        82..=87 => Sec {
            open: true,
            reese: true,
            lead: Lead::A,
            strings: true,
            glass: true,
            roll: bar == 87,
            crash: at(&[82, 86]),
            ..full
        },
        88..=93 => Sec {
            pad: Pad::Air,
            bells: true,
            strings: bar < 91,
            gong: bar == 88,
            ..Sec::default()
        },
        _ => Sec::default(),
    }
}

/// What the music is doing at a moment, for the pictures to hit on:
/// envelopes (1 at a hit, decaying) of the kick, snare, crash and lead,
/// the lead's pitch, and whether this is a breath.
#[derive(Clone, Copy, Default)]
pub struct Pulse {
    pub kick: f32,
    pub snare: f32,
    pub crash: f32,
    pub lead: f32,
    pub breath: bool,
}

struct Events {
    kick: Vec<f64>,
    snare: Vec<f64>,
    crash: Vec<f64>,
    lead: Vec<(f64, f32)>,
}


fn secs(ticks: u32) -> f64 {
    seconds(ticks, BPM)
}

fn events() -> &'static Events {
    static EVENTS: std::sync::OnceLock<Events> = std::sync::OnceLock::new();
    EVENTS.get_or_init(|| {
        let p = parts();
        let times = |notes: &[Note]| onsets(notes, BPM);
        let mut lead: Vec<(f64, f32)> = p
            .lead
            .iter()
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
            kick: times(&p.kick),
            snare: times(&p.snare),
            crash: p.crashes.iter().map(|&c| secs(c)).collect(),
            lead,
        }
    })
}

pub fn pulse(t: f64) -> Pulse {
    let e = events();
    let env = |list: &[f64], rate: f64| envelope(list, t, rate);
    let li = e.lead.partition_point(|x| x.0 <= t);
    let lead = li
        .checked_sub(1)
        .and_then(|j| e.lead.get(j))
        .map(|&(at, _)| (-(t - at) * 6.0).exp() as f32)
        .unwrap_or(0.0);
    let bar = (t / BAR_SECONDS).floor().max(0.0) as u32;
    let in_bar = (t / BAR_SECONDS).fract();
    Pulse {
        kick: env(&e.kick, 7.0),
        snare: env(&e.snare, 9.0),
        crash: env(&e.crash, 2.5),
        lead,
        breath: sec(bar).breath && in_bar >= 0.75,
    }
}

/// The bar's chord: bass root and a four-note pad voicing (MIDI).
fn chord(bar: u32, prog: Prog) -> (i32, [i32; 4]) {
    const AM7: (i32, [i32; 4]) = (33, [57, 60, 64, 67]);
    const FMAJ7: (i32, [i32; 4]) = (29, [57, 60, 64, 65]);
    const C: (i32, [i32; 4]) = (36, [55, 60, 64, 67]);
    const G: (i32, [i32; 4]) = (31, [55, 59, 62, 67]);
    const DM7: (i32, [i32; 4]) = (38, [57, 60, 62, 65]);
    const EM7: (i32, [i32; 4]) = (28, [55, 59, 62, 64]);
    let table = match prog {
        Prog::Main => [AM7, FMAJ7, C, G],
        Prog::Alt => [DM7, FMAJ7, G, AM7],
        Prog::Anthem => [FMAJ7, G, EM7, AM7],
        Prog::Break => [AM7, EM7, FMAJ7, C],
    };
    table.get((bar % 4) as usize).copied().unwrap_or(AM7)
}

// ---------------------------------------------------------------- notes

// The leads, as (sixteenth, length in sixteenths, MIDI) per bar of a
// four-bar phrase.
type Phrase = [&'static [(u32, u32, i32)]; 4];

const LEAD_A: Phrase = [
    &[(0, 3, 76), (3, 3, 81), (6, 2, 84), (8, 2, 83), (10, 2, 81), (12, 4, 76)],
    &[(0, 3, 77), (3, 3, 81), (6, 4, 84), (10, 2, 86), (12, 2, 84), (14, 2, 81)],
    &[(0, 3, 79), (3, 3, 84), (6, 2, 88), (8, 2, 86), (10, 2, 84), (12, 4, 79)],
    &[(0, 2, 79), (2, 2, 83), (4, 4, 86), (8, 2, 83), (10, 2, 81), (12, 2, 79), (14, 2, 76)],
];

const LEAD_B: Phrase = [
    &[(0, 4, 72), (4, 2, 77), (6, 4, 81), (10, 2, 79), (12, 2, 77), (14, 2, 76)],
    &[(0, 4, 74), (4, 2, 79), (6, 4, 83), (10, 2, 81), (12, 2, 79), (14, 2, 74)],
    &[(0, 4, 76), (4, 2, 79), (6, 2, 83), (8, 4, 88), (12, 2, 86), (14, 2, 83)],
    &[(0, 6, 81), (6, 2, 76), (8, 2, 81), (10, 2, 84), (12, 4, 83)],
];

const ANTHEM: Phrase = [
    &[(0, 4, 81), (4, 4, 84), (8, 2, 81), (10, 2, 79), (12, 4, 77)],
    &[(0, 6, 79), (6, 2, 81), (8, 4, 83), (12, 4, 86)],
    &[(0, 8, 88), (8, 4, 86), (12, 4, 83)],
    &[(0, 8, 84), (8, 4, 83), (12, 4, 81)],
];

/// The acid line: (semitones above the chord root, accent, slide) per sixteenth.
const ACID: [(i32, bool, bool); 16] = [
    (0, true, false),
    (0, false, false),
    (12, true, true),
    (0, false, false),
    (3, false, false),
    (0, true, false),
    (15, false, true),
    (12, false, false),
    (0, true, false),
    (7, false, false),
    (0, false, true),
    (12, true, false),
    (10, false, true),
    (0, false, false),
    (3, true, false),
    (5, false, true),
];

#[derive(Clone, Default)]
struct Parts {
    crashes: Vec<u32>,
    kick: Vec<Note>,
    snare: Vec<Note>,
    hats: Vec<Note>,
    perc: Vec<Note>,
    sub: Vec<Note>,
    reese: Vec<Note>,
    pad: Vec<Note>,
    air: Vec<Note>,
    choir: Vec<Note>,
    strings: Vec<Note>,
    arp: Vec<Note>,
    lead: Vec<Note>,
    bells: Vec<Note>,
    acid: Vec<Note>,
    gong: Vec<Note>,
    glass: Vec<Note>,
}

fn write_bar(p: &mut Parts, bar: u32) {
    let s = sec(bar);
    let b0 = bar * BAR;
    let at16 = |i: u32| b0 + i * S16;
    // The climax is a whole tone higher.
    let tr = if bar >= 72 { 2 } else { 0 };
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
            p.kick.extend(hit(at16(8), "k", 0.85));
        }
        Kick::Four => {
            for i in [0, 4, 8, 12] {
                p.kick.extend(hit(at16(i), "k", 0.95));
            }
        }
        Kick::Break => {
            for i in [0, 10] {
                p.kick.extend(hit(at16(i), "ak", 1.0));
            }
            p.kick.extend(hit(at16(7), "ak", 0.7));
            for i in [4, 12] {
                p.snare.extend(hit(at16(i), "as", 0.95));
            }
            for i in [6, 9, 15] {
                p.snare.extend(hit(at16(i), "ag", 0.45));
            }
        }
    }
    if s.clap && s.kick != Kick::Break {
        for i in [4, 12] {
            p.snare.extend(hit(at16(i), "cl", 0.85));
            p.snare.extend(hit(at16(i), "s", 0.5));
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
        _ => {}
    }
    if s.ride {
        for i in [0, 4, 8, 12] {
            p.perc.extend(hit(at16(i), "rd", 0.55));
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
            if s.kick == Kick::None && bar >= 96 {
                p.perc.extend(hit(at16(i), "timp", loud));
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
    if s.reese {
        for i in [2, 6, 10, 14] {
            p.reese.push(pitch(at16(i), 2 * S16, root + 12, 0.8));
        }
    }
    // Pads and strings: the chord across the bar.
    let held = BAR - S16 / 2;
    for &n in &voicing {
        match s.pad {
            Pad::Dark => p.pad.push(pitch(b0, held, n, 0.55)),
            Pad::Air => p.air.push(pitch(b0, held, n + 12, 0.5)),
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
    // Arp: chord tones, two octaves.
    if s.arp {
        let order = [0usize, 1, 2, 3, 2, 1, 3, 2];
        for i in 0..16 {
            let n = voicing.get(order.get(i as usize % 8).copied().unwrap_or(0)).copied().unwrap_or(57);
            let oct = if i >= 8 { 12 } else { 0 };
            p.arp.push(pitch(at16(i), S16, n + oct, if i % 4 == 0 { 0.8 } else { 0.6 }));
        }
    }
    // Bells: a slow, high arpeggio.
    if s.bells {
        for (i, k) in [(0u32, 0usize), (3, 2), (6, 1), (8, 3), (11, 2), (14, 1)] {
            let n = voicing.get(k).copied().unwrap_or(64);
            p.bells.push(pitch(at16(i), 3 * S16, n + 24, 0.55));
        }
    }
    if s.glass {
        for (i, k) in [(2u32, 3usize), (10, 2)] {
            let n = voicing.get(k).copied().unwrap_or(64);
            p.glass.push(pitch(at16(i), 6 * S16, n + 12, 0.5));
        }
    }
    // Leads.
    let phrase = match s.lead {
        Lead::A => Some(&LEAD_A),
        Lead::B => Some(&LEAD_B),
        Lead::Anthem => Some(&ANTHEM),
        Lead::None => None,
    };
    if let Some(ph) = phrase
        && let Some(line) = ph.get((bar % 4) as usize)
    {
        for &(i, len, n) in line.iter() {
            p.lead.push(pitch(at16(i), len * S16 - S16 / 4, n + tr, 0.75 * humanize(bar, i)));
        }
    }
    // Acid: a 303 line over the chord root, with accents and slides.
    if s.acid {
        let r = (root - 33).rem_euclid(12);
        let base = if r > 5 { 33 + r } else { 45 + r };
        for (i, &(semi, accent, slide)) in ACID.iter().enumerate() {
            let len = if slide { S16 + S16 / 2 } else { S16 * 3 / 4 };
            p.acid.push(pitch(at16(i as u32), len, base + semi, if accent { 1.0 } else { 0.6 }));
        }
    }
    if s.gong {
        p.gong.push(pitch(b0, 4 * BAR, 45 + tr, 0.8));
    }
}

/// Track ids that duck under the kick, with their resting level.
/// Levels the pump rides: (track, resting level, ducks under the kick,
/// swells through a build).
const RIDDEN: [(u64, f32, bool, bool); 10] = [
    (5, 0.85, true, false),
    (6, 0.6, true, false),
    (7, 0.7, true, true),
    (8, 0.5, true, true),
    (9, 0.9, false, true),
    (10, 0.75, false, true),
    (11, 0.42, true, true),
    (14, 0.9, true, false),
    (3, 0.62, false, true),
    (16, 0.65, false, true),
];

/// The whole score as a gameta song.
fn compose() -> Parts {
    let mut p = Parts::default();
    for bar in 0..SONG_BARS as u32 {
        write_bar(&mut p, bar);
    }
    // Breaths: the last beat of those bars falls silent, held notes cut.
    for bar in (0..SONG_BARS as u32).filter(|&b| sec(b).breath) {
        let (lo, hi) = (bar * BAR + 3 * T, (bar + 1) * BAR);
        for part in [
            &mut p.kick, &mut p.snare, &mut p.hats, &mut p.perc, &mut p.sub, &mut p.reese, &mut p.pad, &mut p.air,
            &mut p.choir, &mut p.strings, &mut p.arp, &mut p.lead, &mut p.bells, &mut p.acid, &mut p.gong, &mut p.glass,
        ] {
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

pub fn song() -> Song {
    let p = parts().clone();
    let bars = SONG_BARS as u32;
    let mut tracks = Vec::new();
    let mut add = |id: u64, name: &str, inst: &str, notes: Vec<Note>, pan: f32, room: f32, level: f32, mono: bool| {
        let Some(instrument) = instruments::Instrument::named(inst) else {
            eprintln!("music: no instrument {inst}");
            return;
        };
        let mut t = Track::new(id, name, instrument);
        t.pan = pan;
        t.room = room;
        t.mono = mono;
        t.strip.level = level;
        t.set_notes(notes);
        tracks.push(t);
    };
    add(1, "kick", "tight kit", p.kick, 0.0, 0.05, 0.95, false);
    add(2, "snare", "tight kit", p.snare, 0.05, 0.25, 0.7, false);
    add(3, "hats", "tight kit", p.hats, 0.25, 0.1, 0.62, false);
    add(4, "perc", "storm kit", p.perc, -0.1, 0.35, 0.6, false);
    add(5, "sub", "808 bass", p.sub, 0.0, 0.0, 0.85, true);
    add(6, "reese", "reese bass", p.reese, 0.0, 0.05, 0.6, true);
    add(7, "pad", "dark pads", p.pad, -0.15, 0.6, 0.7, false);
    add(8, "air", "air pads", p.air, 0.15, 0.7, 0.5, false);
    add(9, "choir", "choir pads", p.choir, 0.0, 0.8, 0.9, false);
    add(10, "strings", "strings", p.strings, 0.1, 0.6, 0.75, false);
    add(11, "arp", "saw pluck", p.arp, -0.35, 0.35, 0.42, false);
    add(12, "lead", "saw lead", p.lead, 0.05, 0.45, 0.5, true);
    add(13, "bells", "music box", p.bells, 0.35, 0.65, 0.42, false);
    add(14, "acid", "acid", p.acid, 0.0, 0.15, 0.9, true);
    add(15, "gong", "gong", p.gong, 0.0, 0.85, 0.5, false);
    add(16, "glass", "glass", p.glass, -0.3, 0.65, 0.65, false);
    Song {
        bpm: BPM,
        bus: song::Bus {
            lofi: 0.06,
            echo: 0.22,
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
        (28.0, 36.0)
    }

    fn ride(&self, beat: f64, seq: &mut mixer::Seq) {
        let bar = (beat / 4.0).floor().max(0.0) as u32;
        let phase = beat.fract() as f32;
        let s = sec(bar);
        let duck = if s.kick != Kick::None {
            1.0 - 0.6 * (-phase * 9.0).exp()
        } else {
            1.0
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

    /// Each part, soloed in a bar where the score has it play, is heard.
    #[test]
    fn every_part_sounds() {
        let parts: [(u64, u32); 16] = [
            (1, 10),
            (2, 10),
            (3, 10),
            (4, 10),
            (5, 10),
            (6, 28),
            (7, 10),
            (8, 0),
            (9, 50),
            (10, 28),
            (11, 10),
            (12, 16),
            (13, 0),
            (14, 64),
            (15, 50),
            (16, 12),
        ];
        let s = song();
        let mut quiet = Vec::new();
        for (id, bar) in parts {
            let mut seq = mixer::Seq::of(&s);
            seq.warm();
            for t in &mut seq.tracks {
                t.strip.mute = t.id != id;
            }
            seq.seek(f64::from(bar) * 4.0 - 0.25);
            let mut buf = vec![0.0f32; (SR * 2.0) as usize * 2];
            play::Render::render(&mut seq, &mut buf);
            let rms = (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt();
            println!("track {id} bar {bar}: rms {rms:.4}");
            if rms < 0.002 {
                quiet.push((id, rms));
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
        pump.seek_seconds(20.0);
        let mut buf = vec![0.0f32; SR as usize * 2];
        play::Render::render(&mut pump, &mut buf);
        let levels = spectrum.at(20.5);
        assert!(levels.iter().any(|l| *l > 0.05), "levels {levels:?}");
        assert!(spectrum.at(40.0).iter().all(|l| *l == 0.0));
    }

}
