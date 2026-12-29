//! The soundtrack: an original score written note by note for the demo's
//! scenes, played on the instruments of gameta's audio stack (`song`,
//! `instruments`, `mixer`, `play`). 120 BPM in A minor, one bar = 2 s.
//!
//! The engine's pump plays it; [`Music::ride`] ducks the pads and basses
//! on every kick by riding their strip levels.

use crate::shared::music as sm;
use engine::music::{BAR, S16, Score, hit, humanize, onsets, pitch, ride_seats, seconds};
use synth::sheet::{Bus, Note, Seat, Sheet, build_sheet};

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

fn secs(ticks: u32) -> f64 {
    seconds(ticks, BPM)
}

engine::follow! {
    once
    /// What the music is doing at a moment, for the pictures to hit on:
    /// envelopes (1 at a hit, decaying) of the kick, snare, crash and lead,
    /// and whether this is a breath.
    pub struct Pulse {
        kick: 7.0 = onsets(&p.kick, BPM),
        snare: 9.0 = onsets(&p.snare, BPM),
        crash: 2.5 = p.crashes.iter().map(|&c| secs(c)).collect(),
        lead: 6.0 = onsets(&p.lead, BPM),
    }
    given {
        let p = parts();
    }
    and |t, _e| {
        breath: bool = sec((t / BAR_SECONDS).floor().max(0.0) as u32).breath && (t / BAR_SECONDS).fract() >= 0.75,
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
            p.kick.push(hit(at16(0), "k", 0.95));
            p.kick.push(hit(at16(8), "k", 0.85));
        }
        Kick::Four => sm::hit_steps(&mut p.kick, b0, &[0, 4, 8, 12], "k", 0.95),
        Kick::Break => sm::breakbeat(&mut p.kick, &mut p.snare, b0),
    }
    if s.clap && s.kick != Kick::Break {
        sm::clap_snare(&mut p.snare, b0, 0.5);
    }
    match s.hats {
        1 => sm::hit_steps(&mut p.hats, b0, &[2, 6, 10, 14], "h", 0.7),
        2 => sm::hats_16(&mut p.hats, b0, s.open, 0.45, 0.7),
        _ => {}
    }
    if s.ride {
        sm::hit_steps(&mut p.perc, b0, &[0, 4, 8, 12], "rd", 0.55);
    }
    if s.crash {
        sm::crash_boom(&mut p.perc, b0, 0.8);
    }
    if s.toms {
        sm::toms_fill(&mut p.perc, b0);
    }
    if s.roll {
        sm::snare_roll(&mut p.snare, b0, 0.3, 0.6);
        if s.kick == Kick::None && bar >= 96 {
            for i in 0..16 {
                p.perc.push(hit(at16(i), "timp", 0.3 + 0.6 * i as f32 / 15.0));
            }
        }
    }
    // Bass.
    if s.sub {
        sm::sub_groove(&mut p.sub, b0, root);
    }
    if s.reese {
        sm::offbeat_reese(&mut p.reese, b0, root);
    }
    // Pads and strings: the chord across the bar.
    let held = BAR - S16 / 2;
    match s.pad {
        Pad::Dark => sm::chord_voicing(&mut p.pad, b0, held, &voicing, 0, 0.55),
        Pad::Air => sm::chord_voicing(&mut p.air, b0, held, &voicing, 12, 0.5),
        Pad::Choir => sm::chord_voicing(&mut p.choir, b0, held, &voicing, 0, 0.6),
        Pad::None => {}
    }
    if s.strings {
        sm::chord_voicing(&mut p.strings, b0, held, &voicing, 12, 0.45);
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
/// Levels the pump rides: (track, ducks under the kick,
/// swells through a build).
const RIDDEN: [(u64, bool, bool); 10] = [
    (5, true, false),
    (6, true, false),
    (7, true, true),
    (8, true, true),
    (9, false, true),
    (10, false, true),
    (11, true, true),
    (14, true, false),
    (3, false, true),
    (16, false, true),
];

/// The whole score as a gameta song.
fn compose() -> Parts {
    let mut p = Parts::default();
    for bar in 0..SONG_BARS as u32 {
        write_bar(&mut p, bar);
    }
    for bar in (0..SONG_BARS as u32).filter(|&b| sec(b).breath) {
        sm::cut_breath(
            [
                &mut p.kick, &mut p.snare, &mut p.hats, &mut p.perc, &mut p.sub, &mut p.reese,
                &mut p.pad, &mut p.air, &mut p.choir, &mut p.strings, &mut p.arp, &mut p.lead,
                &mut p.bells, &mut p.acid, &mut p.gong, &mut p.glass,
            ],
            bar,
        );
    }
    p
}

fn parts() -> &'static Parts {
    static PARTS: std::sync::OnceLock<Parts> = std::sync::OnceLock::new();
    PARTS.get_or_init(compose)
}

/// The band: (id, name, row, pan, room, level).
const TRACKS: [Seat; 16] = [
    (1, "kick", "tight kit", 0.0, 0.05, 1.421),
    (2, "snare", "tight kit", 0.05, 0.25, 1.047),
    (3, "hats", "tight kit", 0.25, 0.1, 0.928),
    (4, "perc", "kit", -0.1, 0.35, 0.848),
    (5, "sub", "subbass", 0.0, 0.0, 0.85),
    (6, "reese", "reese bass", 0.0, 0.05, 0.6),
    (7, "pad", "darkpad", -0.15, 0.6, 1.135),
    (8, "air", "air pads", 0.15, 0.7, 0.601),
    (9, "choir", "choir", 0.0, 0.8, 0.9),
    (10, "strings", "strings", 0.1, 0.6, 0.75),
    (11, "arp", "pluck", -0.35, 0.35, 0.42),
    (12, "lead", "saw lead", 0.05, 0.45, 0.5),
    (13, "bells", "music box", 0.35, 0.65, 0.42),
    (14, "acid", "acid", 0.0, 0.15, 0.9),
    (15, "gong", "gong", 0.0, 0.85, 0.5),
    (16, "glass", "glass", -0.3, 0.65, 0.553),
];

pub fn sheet() -> Sheet {
    let p = parts().clone();
    let notes = [
        p.kick, p.snare, p.hats, p.perc, p.sub, p.reese, p.pad, p.air, p.choir, p.strings, p.arp, p.lead, p.bells, p.acid, p.gong, p.glass,
    ];
    let mut notes = notes.into_iter();
    let bus = Bus {
        tape: 0.06,
        echo: 0.22,
        level: 1.0,
    };
    let mut sheet = build_sheet(BPM, bus, &TRACKS, |_| notes.next().unwrap_or_default());
    ride_seats(&mut sheet, &RIDDEN, SONG_BARS, ride);
    sheet
}

// ---------------------------------------------------------------- the mix

/// The duck under the kick and the swell through a build at `beat`.
fn ride(beat: f64) -> (f32, f32) {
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
    (duck, swell)
}

/// The score, as the engine plays it.
pub struct Music;

impl Score for Music {
    fn sheet(&self) -> Sheet {
        sheet()
    }

    fn bars(&self) -> f64 {
        SONG_BARS
    }

    fn groove(&self) -> (f64, f64) {
        (28.0, 36.0)
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{render_spectrum, rms, silent_parts};

    /// Each part, soloed in a bar where the score has it play, is heard.
    #[test]
    fn every_part_sounds() {
        let parts: [(u64, u32); 16] = [
            (1, 10), (2, 10), (3, 10), (4, 10), (5, 10), (6, 28), (7, 10), (8, 0),
            (9, 50), (10, 28), (11, 10), (12, 16), (13, 0), (14, 64), (15, 50), (16, 12),
        ];
        let s = sheet();
        let quiet = silent_parts(
            &s,
            parts.map(|(id, bar)| (id, Some(f64::from(bar) * 4.0 - 0.25))),
            2.0,
            0.002,
            rms,
        );
        assert!(quiet.is_empty(), "silent parts: {quiet:?}");
    }

    /// What the render thread renders reaches the pictures' analyser at
    /// the song time it belongs to.
    #[test]
    fn spectrum_follows_the_render() {
        let spectrum = render_spectrum(&Music, 20.0, 1.0);
        let levels = spectrum.at(20.5);
        assert!(levels.iter().any(|l| *l > 0.05), "levels {levels:?}");
        assert!(spectrum.at(40.0).iter().all(|l| *l == 0.0));
    }
}

#[test]
fn print_the_notes() {
    let s = sheet();
    let (mut sum, mut many) = (0xcbf2_9ce4_8422_2325_u64, 0);
    for p in &s.players {
        many += p.notes.len();
        for b in format!("{} {:?}", p.id, p.notes).bytes() {
            sum = (sum ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    panic!("SCORE {} {many} notes {sum:016x}", module_path!());
}
