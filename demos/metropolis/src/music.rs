//! The soundtrack: an original score written note by note for the demo,
//! played on gameta's instruments (`song`, `instruments`, `mixer`,
//! `play`). 124 BPM in F minor, a whole tone up for the last act.
//!
//! Each city has its motif: Tokyo's dawn on marimba and vibes, Paris's
//! filtered French house on electric piano and brass, New York's organ
//! stabs and acid, Dubai's anthem in the Hijaz mode with an oud.
//!
//! The mixer has no sidechain, so [`Music::ride`] ducks the pads and
//! basses on every kick by riding their strip levels.

use engine::music::{BAR, S16, Score, T, envelope, hit, humanize, onsets, pitch, seconds};
use score as song;
use score::inst as instruments;
use score::seq as mixer;
use score::{Note, Song, Track};

pub const BPM: f32 = 124.0;
pub const BAR_SECONDS: f64 = 240.0 / 124.0;
pub const SONG_BARS: f64 = 112.0;
/// Where the key goes up a whole tone.
pub const KEY_CHANGE: u32 = 84;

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
    Tokyo,
    Paris,
    Anthem,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Prog {
    #[default]
    Dawn,
    Paris,
    Deep,
    Anthem,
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
    bass: bool,
    reese: bool,
    pad: Pad,
    strings: bool,
    arp: bool,
    lead: Lead,
    vibes: bool,
    marimba: bool,
    epiano: bool,
    organ: bool,
    brass: bool,
    oud: bool,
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

/// The score bar by bar, in four acts that follow the pictures:
/// I Tokyo at dawn (0-27), II Paris by day (28-55), III New York at dusk
/// (56-83), IV Dubai at night (84-111, a whole tone higher).
fn sec(bar: u32) -> Sec {
    let house = Sec {
        kick: Kick::Four,
        clap: true,
        hats: 2,
        sub: true,
        pad: Pad::Dark,
        ..Sec::default()
    };
    let at = |b: &[u32]| b.contains(&bar);
    match bar {
        // I. The logo rises: vibes over air at first light.
        0..=7 => Sec {
            pad: Pad::Air,
            vibes: true,
            glass: bar >= 4,
            roll: bar == 7,
            ..Sec::default()
        },
        // The globe, the dive: the kick arrives.
        8..=11 => Sec {
            kick: Kick::Half,
            sub: true,
            pad: Pad::Air,
            vibes: true,
            marimba: bar >= 10,
            roll: bar == 11,
            crash: bar == 8,
            ..Sec::default()
        },
        // Shinjuku at sunrise: the Tokyo motif on marimba.
        12..=19 => Sec {
            hats: 1,
            clap: bar >= 16,
            marimba: true,
            glass: true,
            crash: at(&[12, 16]),
            roll: bar == 19,
            ..house
        },
        // The railways: the whole band, the Tokyo theme on top.
        20..=27 => Sec {
            open: true,
            bass: true,
            arp: true,
            marimba: true,
            lead: Lead::Tokyo,
            crash: at(&[20, 24]),
            roll: bar == 27,
            breath: bar == 27,
            ..house
        },
        // II. The flight to Paris: a breakdown on strings and piano.
        28..=31 => Sec {
            hats: 1,
            pad: Pad::Air,
            strings: true,
            epiano: true,
            prog: Prog::Paris,
            roll: bar == 31,
            crash: bar == 28,
            ..Sec::default()
        },
        // Paris at noon: French house.
        32..=39 => Sec {
            open: true,
            bass: true,
            sub: false,
            epiano: true,
            strings: bar >= 36,
            prog: Prog::Paris,
            crash: at(&[32, 36]),
            ..house
        },
        // The Etoile: the Paris theme on brass.
        40..=47 => Sec {
            open: true,
            bass: true,
            sub: false,
            epiano: true,
            brass: true,
            lead: Lead::Paris,
            arp: bar >= 44,
            prog: Prog::Paris,
            crash: at(&[40, 44]),
            ..house
        },
        // The isochrone spreads: thinner, then a build and a breath.
        48..=55 => Sec {
            clap: bar >= 52,
            hats: if bar < 52 { 1 } else { 2 },
            epiano: true,
            glass: true,
            strings: true,
            pad: Pad::Air,
            prog: Prog::Paris,
            roll: bar >= 54,
            breath: bar == 55,
            crash: bar == 48,
            ..house
        },
        // III. The flight to New York.
        56..=59 => Sec {
            kick: Kick::Half,
            sub: true,
            pad: Pad::Dark,
            organ: bar >= 58,
            prog: Prog::Deep,
            crash: bar == 56,
            roll: bar == 59,
            ..Sec::default()
        },
        // Manhattanhenge: deep house, organ stabs.
        60..=67 => Sec {
            organ: true,
            open: bar >= 64,
            prog: Prog::Deep,
            crash: at(&[60, 64]),
            ..house
        },
        // Night falls: strings and the reese, then the acid.
        68..=75 => Sec {
            organ: true,
            open: true,
            reese: true,
            strings: true,
            acid: bar >= 72,
            lead: if bar >= 72 { Lead::None } else { Lead::Paris },
            prog: Prog::Deep,
            crash: at(&[68, 72]),
            roll: bar == 75,
            ..house
        },
        // Heights, then the subway beneath: breakbeat and acid.
        76..=83 => Sec {
            kick: Kick::Break,
            open: true,
            sub: false,
            reese: true,
            acid: true,
            organ: bar < 80,
            prog: Prog::Deep,
            crash: at(&[76, 80]),
            roll: bar >= 82,
            breath: bar == 83,
            ..house
        },
        // IV. The flight to Dubai, a whole tone up: gong, choir, the oud.
        84..=87 => Sec {
            pad: Pad::Choir,
            oud: true,
            strings: bar >= 86,
            prog: Prog::Anthem,
            gong: bar == 84,
            roll: bar == 87,
            ..Sec::default()
        },
        // The Burj Khalifa: the anthem.
        88..=95 => Sec {
            ride: bar >= 92,
            reese: true,
            strings: true,
            pad: Pad::Air,
            lead: Lead::Anthem,
            oud: bar >= 92,
            arp: true,
            prog: Prog::Anthem,
            crash: at(&[88, 92]),
            gong: bar == 88,
            roll: bar == 95,
            ..house
        },
        // Four cities at once: everything.
        96..=103 => Sec {
            open: true,
            reese: true,
            strings: true,
            lead: Lead::Anthem,
            brass: true,
            arp: true,
            toms: at(&[99, 103]),
            glass: true,
            prog: Prog::Anthem,
            crash: at(&[96, 100]),
            roll: bar == 103,
            breath: bar == 103,
            ..house
        },
        // The outro: the four motifs' instruments, softly, over air.
        104..=111 => Sec {
            pad: Pad::Air,
            vibes: bar < 108,
            oud: (106..110).contains(&bar),
            epiano: bar < 106,
            strings: bar < 109,
            prog: Prog::Anthem,
            gong: bar == 104,
            ..Sec::default()
        },
        _ => Sec::default(),
    }
}

/// What the music is doing at a moment, for the pictures to hit on:
/// envelopes (1 at a hit, decaying) of the kick, snare, crash and lead,
/// and whether this is a breath.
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
    lead: Vec<f64>,
}

fn secs(ticks: u32) -> f64 {
    seconds(ticks, BPM)
}

fn events() -> &'static Events {
    static EVENTS: std::sync::OnceLock<Events> = std::sync::OnceLock::new();
    EVENTS.get_or_init(|| {
        let p = parts();
        let times = |notes: &[Note]| onsets(notes, BPM);
        let mut lead = p.lead.clone();
        lead.extend(p.marimba.iter().cloned());
        lead.extend(p.oud.iter().cloned());
        Events {
            kick: times(&p.kick),
            snare: times(&p.snare),
            crash: p.crashes.iter().map(|&c| secs(c)).collect(),
            lead: times(&lead),
        }
    })
}

pub fn pulse(t: f64) -> Pulse {
    let e = events();
    let env = |list: &[f64], rate: f64| envelope(list, t, rate);
    let bar = (t / BAR_SECONDS).floor().max(0.0) as u32;
    let in_bar = (t / BAR_SECONDS).fract();
    Pulse {
        kick: env(&e.kick, 7.0),
        snare: env(&e.snare, 9.0),
        crash: env(&e.crash, 2.5),
        lead: env(&e.lead, 6.0),
        breath: sec(bar).breath && in_bar >= 0.75,
    }
}

/// The bar's chord: bass root and a four-note voicing (MIDI), F minor.
fn chord(bar: u32, prog: Prog) -> (i32, [i32; 4]) {
    const FM9: (i32, [i32; 4]) = (29, [56, 60, 63, 67]);
    const DB9: (i32, [i32; 4]) = (25, [56, 60, 63, 65]);
    const EBSUS: (i32, [i32; 4]) = (27, [56, 58, 63, 65]);
    const CM7: (i32, [i32; 4]) = (24, [55, 58, 63, 67]);
    const ABMAJ7: (i32, [i32; 4]) = (32, [55, 60, 63, 67]);
    const FM7: (i32, [i32; 4]) = (29, [56, 60, 63, 65]);
    const BBM9: (i32, [i32; 4]) = (34, [56, 60, 61, 65]);
    const EB7: (i32, [i32; 4]) = (27, [55, 58, 61, 67]);
    const BBM7: (i32, [i32; 4]) = (34, [56, 61, 65, 68]);
    const EBADD9: (i32, [i32; 4]) = (27, [55, 58, 63, 65]);
    const DBMAJ: (i32, [i32; 4]) = (25, [56, 61, 65, 68]);
    const EB: (i32, [i32; 4]) = (27, [55, 58, 63, 67]);
    const FMAJ: (i32, [i32; 4]) = (29, [57, 60, 65, 69]);
    let table = match prog {
        Prog::Dawn => [DB9, EBSUS, FM9, CM7],
        Prog::Paris => [ABMAJ7, FM7, BBM9, EB7],
        Prog::Deep => [FM9, BBM7, EBADD9, CM7],
        Prog::Anthem => [DBMAJ, EB, CM7, FMAJ],
    };
    table.get((bar % 4) as usize).copied().unwrap_or(FM9)
}

// ---------------------------------------------------------------- notes

// Melodies, as (sixteenth, length in sixteenths, MIDI) per bar of a
// four-bar phrase.
type Phrase = [&'static [(u32, u32, i32)]; 4];

/// Tokyo: F minor pentatonic, a dawn figure that climbs.
const TOKYO: Phrase = [
    &[
        (0, 2, 72),
        (2, 2, 75),
        (4, 2, 77),
        (6, 2, 80),
        (8, 4, 79),
        (12, 2, 77),
        (14, 2, 75),
    ],
    &[(0, 3, 75), (3, 3, 72), (6, 2, 70), (8, 4, 72), (12, 4, 68)],
    &[
        (0, 2, 72),
        (2, 2, 75),
        (4, 2, 77),
        (6, 2, 82),
        (8, 2, 80),
        (10, 2, 77),
        (12, 4, 79),
    ],
    &[(0, 6, 77), (6, 2, 75), (8, 4, 72), (12, 2, 75), (14, 2, 77)],
];

/// Paris: in A flat, a theme that leans on the sixth.
const PARIS: Phrase = [
    &[(0, 4, 75), (4, 2, 72), (6, 2, 75), (8, 4, 80), (12, 4, 79)],
    &[(0, 4, 77), (4, 2, 72), (6, 2, 77), (8, 4, 80), (12, 4, 79)],
    &[(0, 4, 73), (4, 2, 77), (6, 2, 80), (8, 4, 85), (12, 4, 84)],
    &[(0, 6, 79), (6, 2, 80), (8, 4, 82), (12, 4, 79)],
];

/// Dubai: F in the Hijaz mode (F G-flat A B-flat C D-flat E-flat).
const ANTHEM: Phrase = [
    &[(0, 4, 77), (4, 2, 78), (6, 2, 81), (8, 4, 82), (12, 4, 81)],
    &[(0, 2, 78), (2, 2, 77), (4, 4, 75), (8, 4, 73), (12, 4, 72)],
    &[(0, 4, 72), (4, 2, 73), (6, 2, 77), (8, 4, 81), (12, 4, 84)],
    &[(0, 8, 82), (8, 4, 81), (12, 4, 77)],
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
    bass: Vec<Note>,
    reese: Vec<Note>,
    pad: Vec<Note>,
    air: Vec<Note>,
    choir: Vec<Note>,
    strings: Vec<Note>,
    arp: Vec<Note>,
    lead: Vec<Note>,
    vibes: Vec<Note>,
    marimba: Vec<Note>,
    epiano: Vec<Note>,
    organ: Vec<Note>,
    brass: Vec<Note>,
    oud: Vec<Note>,
    acid: Vec<Note>,
    gong: Vec<Note>,
    glass: Vec<Note>,
}

impl Parts {
    fn all_mut(&mut self) -> [&mut Vec<Note>; 22] {
        [
            &mut self.kick,
            &mut self.snare,
            &mut self.hats,
            &mut self.perc,
            &mut self.sub,
            &mut self.bass,
            &mut self.reese,
            &mut self.pad,
            &mut self.air,
            &mut self.choir,
            &mut self.strings,
            &mut self.arp,
            &mut self.lead,
            &mut self.vibes,
            &mut self.marimba,
            &mut self.epiano,
            &mut self.organ,
            &mut self.brass,
            &mut self.oud,
            &mut self.acid,
            &mut self.gong,
            &mut self.glass,
        ]
    }
}

fn phrase_notes(out: &mut Vec<Note>, ph: &Phrase, bar: u32, b0: u32, tr: i32, loud: f32) {
    if let Some(line) = ph.get((bar % 4) as usize) {
        for &(i, len, n) in line.iter() {
            out.push(pitch(
                b0 + i * S16,
                len * S16 - S16 / 4,
                n + tr,
                loud * humanize(bar, i),
            ));
        }
    }
}

fn write_bar(p: &mut Parts, bar: u32) {
    let s = sec(bar);
    let b0 = bar * BAR;
    let at16 = |i: u32| b0 + i * S16;
    let tr = if bar >= KEY_CHANGE { 2 } else { 0 };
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
            p.snare.extend(hit(at16(i), "s", 0.45));
        }
    }
    match s.hats {
        1 => {
            for i in [2, 6, 10, 14] {
                p.hats
                    .extend(hit(at16(i), if s.open { "o" } else { "h" }, 0.65));
            }
        }
        2 => {
            for i in 0..16 {
                let open = s.open && i % 4 == 2;
                let loud = if i % 2 == 0 { 0.4 } else { 0.68 };
                p.hats.extend(hit(
                    at16(i),
                    if open { "o" } else { "h" },
                    if open { 0.6 } else { loud },
                ));
            }
            // A shaker on the off sixteenths in New York.
            if s.prog == Prog::Deep {
                for i in [1, 3, 5, 7, 9, 11, 13, 15] {
                    p.perc.extend(hit(at16(i), "sh", 0.45));
                }
            }
        }
        _ => {}
    }
    if s.ride {
        for i in [0, 4, 8, 12] {
            p.perc.extend(hit(at16(i), "rd", 0.5));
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
            let loud = 0.2 + 0.45 * i as f32 / 15.0;
            p.snare.extend(hit(at16(i), "s", loud));
            if i >= 8 {
                p.snare.extend(hit(at16(i) + S16 / 2, "s", loud * 0.9));
            }
            if s.kick == Kick::None {
                p.perc.extend(hit(at16(i), "timp", loud * 0.45));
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
    if s.bass {
        // House octaves on the off-beats.
        for i in [2, 6, 10, 14] {
            p.bass.push(pitch(at16(i), S16 * 3 / 2, root + 12, 0.85));
        }
        p.bass.push(pitch(at16(15), S16 / 2, root + 24, 0.6));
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
    // Electric piano: French house chords on the off-beats.
    if s.epiano {
        for i in [2, 6, 9, 14] {
            for &n in &voicing {
                p.epiano.push(pitch(at16(i), S16 * 2, n, 0.6));
            }
        }
    }
    // Organ stabs, New York house.
    if s.organ {
        for i in [0, 3, 6, 10, 12] {
            for &n in &voicing {
                p.organ
                    .push(pitch(at16(i), S16, n + 12, if i == 0 { 0.8 } else { 0.62 }));
            }
        }
    }
    if s.brass {
        for i in [0, 7] {
            for &n in voicing.iter().skip(1) {
                p.brass.push(pitch(at16(i), S16 * 3, n + 12, 0.65));
            }
        }
    }
    // Arp: chord tones, two octaves.
    if s.arp {
        let order = [0usize, 1, 2, 3, 2, 1, 3, 2];
        for i in 0..16 {
            let n = voicing
                .get(order.get(i as usize % 8).copied().unwrap_or(0))
                .copied()
                .unwrap_or(60);
            let oct = if i >= 8 { 12 } else { 0 };
            p.arp.push(pitch(
                at16(i),
                S16,
                n + oct,
                if i % 4 == 0 { 0.8 } else { 0.6 },
            ));
        }
    }
    // Vibes: a slow high arpeggio of the chord, like light coming up.
    if s.vibes {
        for (i, k) in [(0u32, 0usize), (3, 2), (6, 1), (8, 3), (11, 2), (14, 1)] {
            let n = voicing.get(k).copied().unwrap_or(64);
            p.vibes.push(pitch(at16(i), 3 * S16, n + 12, 0.6));
        }
    }
    if s.marimba {
        if s.lead == Lead::Tokyo {
            // Under the lead, the marimba keeps an ostinato of the chord.
            for i in [0u32, 2, 3, 6, 8, 10, 11, 14] {
                let n = voicing.get((i % 4) as usize).copied().unwrap_or(64);
                p.marimba.push(pitch(at16(i), S16 * 2, n + 12, 0.6));
            }
        } else {
            phrase_notes(&mut p.marimba, &TOKYO, bar, b0, tr, 0.7);
        }
    }
    if s.glass {
        for (i, k) in [(2u32, 3usize), (10, 2)] {
            let n = voicing.get(k).copied().unwrap_or(64);
            p.glass.push(pitch(at16(i), 6 * S16, n + 12, 0.5));
        }
    }
    // Leads.
    match s.lead {
        Lead::Tokyo => phrase_notes(&mut p.lead, &TOKYO, bar, b0, tr + 12, 0.72),
        Lead::Paris => phrase_notes(&mut p.brass, &PARIS, bar, b0, tr, 0.75),
        Lead::Anthem => phrase_notes(&mut p.lead, &ANTHEM, bar, b0, tr, 0.78),
        Lead::None => {}
    }
    if s.oud {
        // The oud plays the anthem an octave down, with grace notes.
        if let Some(line) = ANTHEM.get((bar % 4) as usize) {
            for &(i, len, n) in line.iter() {
                let at = at16(i);
                if len >= 4 && i >= 1 {
                    p.oud
                        .push(pitch(at - S16 / 2, S16 / 2, n - 12 + tr + 1, 0.5));
                }
                p.oud.push(pitch(at, len * S16 - S16 / 4, n - 12 + tr, 0.8));
                if len >= 4 {
                    p.oud.push(pitch(at + S16 * 2, S16, n - 12 + tr, 0.55));
                }
            }
        }
    }
    // Acid: a 303 line over the chord root, with accents and slides.
    if s.acid {
        let base = 41 + (root - 29).rem_euclid(12);
        for (i, &(semi, accent, slide)) in ACID.iter().enumerate() {
            let len = if slide { S16 + S16 / 2 } else { S16 * 3 / 4 };
            p.acid.push(pitch(
                at16(i as u32),
                len,
                base + semi,
                if accent { 1.0 } else { 0.6 },
            ));
        }
    }
    if s.gong {
        p.gong.push(pitch(b0, 4 * BAR, 41 + tr, 0.8));
    }
}

/// Levels the pump rides: (track, resting level, ducks under the kick,
/// swells through a build).
const RIDDEN: [(u64, f32, bool, bool); 13] = [
    (5, 0.85, true, false),
    (6, 0.62, true, false),
    (7, 0.55, true, false),
    (8, 0.7, true, true),
    (9, 0.5, true, true),
    (10, 0.85, false, true),
    (11, 0.7, false, true),
    (12, 0.38, true, true),
    (16, 0.55, true, false),
    (17, 0.5, true, false),
    (18, 0.45, true, false),
    (20, 0.8, true, false),
    (3, 0.6, false, true),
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
        for part in p.all_mut() {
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

/// The tracks: (id, name, instrument, pan, room, level, mono).
pub const TRACKS: [(u64, &str, &str, f32, f32, f32, bool); 22] = [
    (1, "kick", "tight kit", 0.0, 0.05, 0.95, false),
    (2, "snare", "tight kit", 0.05, 0.25, 0.68, false),
    (3, "hats", "tight kit", 0.25, 0.1, 0.6, false),
    (4, "perc", "storm kit", -0.1, 0.35, 0.58, false),
    (5, "sub", "808 bass", 0.0, 0.0, 0.85, true),
    (6, "bass", "bass", 0.0, 0.05, 0.62, true),
    (7, "reese", "reese bass", 0.0, 0.05, 0.55, true),
    (8, "pad", "dark pads", -0.15, 0.6, 0.7, false),
    (9, "air", "air pads", 0.15, 0.7, 0.5, false),
    (10, "choir", "choir pads", 0.0, 0.8, 0.85, false),
    (11, "strings", "strings", 0.1, 0.6, 0.7, false),
    (12, "arp", "saw pluck", -0.35, 0.35, 0.38, false),
    (13, "lead", "saw lead", 0.05, 0.45, 0.48, true),
    (14, "vibes", "vibes", 0.3, 0.6, 0.6, false),
    (15, "marimba", "marimba", -0.25, 0.4, 0.62, false),
    (16, "epiano", "epiano", -0.1, 0.4, 0.55, false),
    (17, "organ", "organ", 0.1, 0.35, 0.5, false),
    (18, "brass", "brass", 0.15, 0.4, 0.45, false),
    (19, "oud", "oud", -0.2, 0.5, 0.75, true),
    (20, "acid", "acid", 0.0, 0.15, 0.8, true),
    (21, "gong", "gong", 0.0, 0.85, 0.5, false),
    (22, "glass", "glass", -0.3, 0.65, 0.6, false),
];

pub fn song() -> Song {
    let p = parts().clone();
    let bars = SONG_BARS as u32;
    let notes: [Vec<Note>; 22] = [
        p.kick, p.snare, p.hats, p.perc, p.sub, p.bass, p.reese, p.pad, p.air, p.choir, p.strings,
        p.arp, p.lead, p.vibes, p.marimba, p.epiano, p.organ, p.brass, p.oud, p.acid, p.gong,
        p.glass,
    ];
    let mut tracks = Vec::new();
    for ((id, name, inst, pan, room, level, mono), notes) in TRACKS.iter().zip(notes) {
        let Some(instrument) = instruments::Instrument::named(inst) else {
            eprintln!("music: no instrument {inst}");
            continue;
        };
        let mut t = Track::new(*id, *name, instrument);
        t.pan = *pan;
        t.room = *room;
        t.mono = *mono;
        t.strip.level = *level;
        t.set_notes(notes);
        tracks.push(t);
    }
    Song {
        bpm: BPM,
        bus: song::Bus {
            lofi: 0.05,
            echo: 0.2,
            level: 0.92,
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
        (88.0, 96.0)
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
                st.level =
                    level * if ducks { duck } else { 1.0 } * if swells { swell } else { 1.0 };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{Pump, SR, Spectrum};
    use score::Sound;
    use std::sync::Arc;

    /// Each part, soloed in a bar where the score has it play, is heard.
    #[test]
    fn every_part_sounds() {
        let parts: [(u64, u32); 22] = [
            (1, 20),
            (2, 20),
            (3, 20),
            (4, 12),
            (5, 20),
            (6, 32),
            (7, 70),
            (8, 20),
            (9, 2),
            (10, 85),
            (11, 30),
            (12, 22),
            (13, 22),
            (14, 2),
            (15, 14),
            (16, 33),
            (17, 61),
            (18, 41),
            (19, 85),
            (20, 77),
            (21, 84),
            (22, 14),
        ];
        let s = song();
        assert_eq!(s.tracks.len(), 22, "every instrument exists");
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
            if rms < 0.004 {
                quiet.push((id, rms));
            }
        }
        assert!(quiet.is_empty(), "silent parts: {quiet:?}");
    }

    /// The breaths are silent: the last beat of a breath bar has almost
    /// nothing in it, the bar after comes back.
    #[test]
    fn breaths_are_silent() {
        let s = song();
        for bar in [27u32, 55, 83, 103] {
            assert!(sec(bar).breath, "bar {bar} breathes");
            let mut seq = mixer::Seq::of(&s);
            seq.warm();
            seq.seek(f64::from(bar) * 4.0 + 3.3);
            let mut buf = vec![0.0f32; (SR * 0.25) as usize * 2];
            play::Render::render(&mut seq, &mut buf);
            let quiet = (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt();
            let mut loud = vec![0.0f32; (SR * 0.5) as usize * 2];
            seq.seek(f64::from(bar + 1) * 4.0);
            play::Render::render(&mut seq, &mut loud);
            let back = (loud.iter().map(|x| x * x).sum::<f32>() / loud.len() as f32).sqrt();
            assert!(
                quiet < back * 0.5,
                "bar {bar}: breath {quiet:.4} vs after {back:.4}"
            );
        }
    }

    /// The last act is a whole tone higher: the same chord table sounds two
    /// semitones up.
    #[test]
    fn key_change_is_a_whole_tone() {
        let p = parts();
        let lowest = |from: u32, to: u32| {
            p.gong
                .iter()
                .filter(|n| n.at >= from * BAR && n.at < to * BAR)
                .filter_map(|n| match n.sound {
                    Sound::Pitch(m) => Some(m),
                    _ => None,
                })
                .fold(f32::MAX, f32::min)
        };
        assert_eq!(lowest(84, 85), 43.0);
        let oud: Vec<f32> = p
            .oud
            .iter()
            .filter(|n| n.at >= 84 * BAR && n.at < 85 * BAR && n.len > S16)
            .filter_map(|n| match n.sound {
                Sound::Pitch(m) => Some(m),
                _ => None,
            })
            .collect();
        assert_eq!(oud.first().copied(), Some(67.0));
    }

    /// What the render thread renders reaches the pictures' analyser at
    /// the song time it belongs to.
    #[test]
    fn spectrum_follows_the_render() {
        let spectrum = Arc::new(Spectrum::default());
        let mut pump = Pump::new(&Music, spectrum.clone());
        pump.seek_seconds(40.0);
        let mut buf = vec![0.0f32; SR as usize * 2];
        play::Render::render(&mut pump, &mut buf);
        let levels = spectrum.at(40.5);
        assert!(levels.iter().any(|l| *l > 0.05), "levels {levels:?}");
        assert!(spectrum.at(80.0).iter().all(|l| *l == 0.0));
    }
}
