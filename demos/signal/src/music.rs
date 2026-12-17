//! The soundtrack: an original electronic score for SIGNAL on gameta's
//! instruments, built like a network: short packets of sound in odd
//! meters, at 140 quarter notes a minute, with the eighth note as its
//! pulse.
//!
//! - I, the cable (5/8, D Phrygian): sub pulses and sonar pings on the
//!   dark seafloor; each ping answered by its echo; music-box figures
//!   falling down the slope, ratcheting like a crushed bell.
//! - II, the network (7/8 as 2+2+3, D Phrygian): a modelled kick on the
//!   groups (never four on the floor), glitching hats, an acid line, and
//!   the square lead's packet motif; it tightens into stutters over Egypt.
//! - III, the day (7/8, D Dorian): the groove opens; stabs and a glass
//!   pad, music-box arpeggios swelling as the world wakes.
//! - IV, the sky (11/8 as 3+3+3+2, E Lydian): glass arpeggios round the
//!   satellites; then the packet: a ping when it leaves London, a pong
//!   when it reaches Sydney, and back. Last, the round trip in real time:
//!   each ping and its pong as far apart as the latency itself (about
//!   209 ms), close to an eighth note but not on it, so you hear the
//!   delay drift against the beat.

use engine::clock::{Tempo, TempoMap};
use engine::music::{Score, T, envelope, humanize, onsets};
use score as song;
use score::inst as instruments;
use score::seq as mixer;
use score::{Note, Song, Sound, Track};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const BPM: f32 = 140.0;
/// Ticks in an eighth note.
const E8: u32 = T / 2;
const E16: u32 = T / 4;

/// The sections' meters: bars of `eighths`, `bars` of them.
pub const METERS: [(u32, u32); 4] = [(5, 44), (7, 32), (7, 30), (11, 29)];

/// The bars, in order: (first tick, eighths).
fn bars() -> &'static [(u32, u32)] {
    static B: OnceLock<Vec<(u32, u32)>> = OnceLock::new();
    B.get_or_init(|| {
        let mut out = Vec::new();
        let mut at = 0;
        for (eighths, n) in METERS {
            for _ in 0..n {
                out.push((at, eighths));
                at += eighths * E8;
            }
        }
        out
    })
}

/// How many bars (of the score's meters) there are.
#[cfg(test)]
fn bar_count() -> usize {
    bars().len()
}

fn total_ticks() -> u32 {
    bars().last().map_or(0, |(a, e)| a + e * E8)
}

/// Seconds at tick `t`.
pub fn secs(t: u32) -> f64 {
    engine::music::seconds(t, BPM)
}

fn tick_of(s: f64) -> u32 {
    (s.max(0.0) * f64::from(BPM) / 60.0 * f64::from(T)).round() as u32
}

/// Seconds where bar `i` (of the score's meters) starts.
pub fn bar_start(i: usize) -> f64 {
    bars().get(i).map_or(secs(total_ticks()), |b| secs(b.0))
}

/// The round trip from London to Sydney (seconds), as the route measured
/// it when the data loaded (the value of today's data before that).
static RTT: OnceLock<f64> = OnceLock::new();
pub const DEFAULT_RTT: f64 = 0.2086;

pub fn set_rtt(s: f64) {
    let _ = RTT.set(s.clamp(0.1, 0.5));
}

pub fn rtt() -> f64 {
    RTT.get().copied().unwrap_or(DEFAULT_RTT)
}

/// The packet's journey in the picture, slowed: it leaves London this many
/// seconds into its scene, and the round trip takes `PACKET_SECONDS`.
pub const PACKET_LEAVES: f64 = 1.5;
pub const PACKET_SECONDS: f64 = 20.0;

// ---------------------------------------------------------------- the scenes' bars

/// The first bar of each scene (in the order of the timeline's scenes).
pub const SCENE_BARS: [usize; 13] = [0, 9, 18, 32, 44, 52, 68, 76, 96, 106, 113, 123, 127];

// ---------------------------------------------------------------- the tracks

const SUB: u64 = 1;
const PING: u64 = 2;
const BOX: u64 = 3;
const SQUARE: u64 = 4;
const ACID: u64 = 5;
const KICK: u64 = 6;
const HAT: u64 = 7;
const OPEN: u64 = 8;
const CLAP: u64 = 9;
const PAD: u64 = 10;
const STAB: u64 = 11;
const REESE: u64 = 12;
const GLASS: u64 = 13;
const SYNTH: u64 = 14;
const VIBES: u64 = 15;

/// The tracks: (id, name, instrument, pan, room, level, mono).
pub const TRACKS: [(u64, &str, &str, f32, f32, f32, bool); 15] = [
    (SUB, "sub", "subbass", 0.0, 0.0, 0.62, true),
    (PING, "ping", "bell", 0.0, 0.75, 0.42, false),
    (BOX, "glitch bells", "music box", 0.25, 0.45, 0.45, false),
    (SQUARE, "square", "square lead", -0.15, 0.4, 0.34, true),
    (ACID, "acid", "acid", 0.05, 0.15, 0.32, true),
    (KICK, "kick", "kick", 0.0, 0.05, 0.75, false),
    (HAT, "hat", "hat", 0.3, 0.2, 0.42, false),
    (OPEN, "open hat", "open hat", -0.3, 0.3, 0.3, false),
    (CLAP, "clap", "clap", 0.1, 0.45, 0.38, false),
    (PAD, "pad", "glass", 0.0, 0.8, 0.3, false),
    (STAB, "stab", "stab", -0.2, 0.5, 0.3, false),
    (REESE, "reese", "reese bass", 0.0, 0.1, 0.34, true),
    (GLASS, "glass", "struck glass", 0.35, 0.7, 0.34, false),
    (SYNTH, "synth", "synth lead", 0.2, 0.55, 0.3, true),
    (VIBES, "vibes", "vibes", -0.35, 0.6, 0.34, false),
];

#[derive(Default)]
struct Parts {
    notes: BTreeMap<u64, Vec<Note>>,
    /// The packet's pings and pongs, seconds.
    pings: Vec<f64>,
}

impl Parts {
    fn tone(&mut self, id: u64, at: u32, len: u32, midi: f32, loud: f32) {
        self.notes.entry(id).or_default().push(Note {
            at,
            len: len.max(1),
            sound: Sound::Pitch(midi),
            loud: loud.clamp(0.0, 1.0),
        });
    }

    /// A drum hit, tuned by `tune` semitones.
    fn hit(&mut self, id: u64, at: u32, _tune: f32, loud: f32) {
        let w = humanize(at, id as u32);
        self.notes.entry(id).or_default().push(Note {
            at,
            len: E16,
            sound: Sound::Drum(0),
            loud: (loud * w).clamp(0.0, 1.0),
        });
    }

    fn of(&self, id: u64) -> &[Note] {
        self.notes.get(&id).map_or(&[], Vec::as_slice)
    }
}

/// A deterministic coin with probability `p` for (a, b).
fn coin(a: u32, b: u32, p: f32) -> bool {
    engine::hud::hash(a.wrapping_add(0x51), b) as f32 / u32::MAX as f32 <= p
}

// D Phrygian (D Eb F G A Bb C), D Dorian (D E F G A B C), E Lydian (E F# G# A# B C# D#).
const PHRYGIAN: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];
const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const LYDIAN: [i32; 7] = [0, 2, 4, 6, 7, 9, 11];

/// Degree `d` (any integer) of `mode` on `root` (MIDI).
fn deg(root: i32, mode: &[i32; 7], d: i32) -> f32 {
    let o = d.div_euclid(7);
    let i = d.rem_euclid(7) as usize;
    (root + 12 * o + mode.get(i).copied().unwrap_or(0)) as f32
}

/// The packet motif: degrees, a bar of seven eighths (None a rest).
const PACKET: [[Option<i32>; 7]; 2] = [
    [Some(0), None, Some(4), Some(3), None, Some(1), Some(0)],
    [Some(0), None, Some(4), Some(5), Some(7), None, Some(6)],
];

/// The network's chords, two bars each (root degree; D Phrygian).
const NET_CHORDS: [i32; 4] = [0, 1, -1, -2];
/// The day's chords, two bars each (root degree; D Dorian): i, IV, III, VII.
const DAY_CHORDS: [i32; 4] = [0, 3, 2, -1];

fn chord(root: i32, mode: &[i32; 7], d: i32, voices: &[i32]) -> Vec<f32> {
    voices.iter().map(|v| deg(root, mode, d + v)).collect()
}

/// I. The cable: 5/8, pulses and pings in the dark.
fn cable(p: &mut Parts, i: usize, at: u32) {
    let d = 50; // D3
    let beat = |e: u32| at + e * E8;
    let ib = i as u32;
    // The sub: a pulse on the bar, a second on the three-two split once
    // the slope starts.
    p.tone(SUB, beat(0), E8 * 2, 26.0, 0.8);
    if i >= 18 {
        p.tone(SUB, beat(3), E8, 26.0, 0.55);
    }
    // Sonar: a ping, and its echo off the bottom later in the bar.
    let every = if i < 9 { 2 } else { 1 };
    if ib.is_multiple_of(every) {
        let m = if i >= 32 { 81.0 } else { 74.0 };
        p.tone(PING, beat(0), E8 * 4, m, 0.6);
        let echo = if i < 18 { 3 } else { 4 };
        p.tone(PING, beat(echo) + E16, E8 * 2, m, 0.22);
    }
    // The pad: a cluster on D that opens down the slope.
    if i >= 9 && (i - 9).is_multiple_of(3) {
        let len = E8 * 5 * 3;
        let voices: &[i32] = if i < 18 { &[0, 2, 4] } else { &[0, 1, 4, 6] };
        for m in chord(d, &PHRYGIAN, 0, voices) {
            p.tone(PAD, at, len, m, 0.45);
        }
    }
    // Glitch bells falling down the slope: a ratchet, each repeat faster.
    if (18..32).contains(&i) {
        let k = (i - 18) as i32;
        let top = 14 - k / 2;
        for (j, e) in [0u32, 2, 3].iter().enumerate() {
            let m = deg(62, &PHRYGIAN, top - j as i32 * 2);
            let n = 1 + (ib + j as u32) % 3;
            for r in 0..n {
                let step = E16 >> r.min(2);
                p.tone(BOX, beat(*e) + r * step, step, m, 0.55 - r as f32 * 0.12);
            }
        }
    }
    // Ticks: sparse, then busier.
    let density = match i {
        0..9 => 0.15,
        9..18 => 0.3,
        _ => 0.45,
    };
    for s in 0..10u32 {
        if coin(ib, s, density) {
            let tune = (engine::hud::hash(ib, s + 99) % 13) as f32 - 6.0;
            p.hit(HAT, at + s * E16, tune, 0.5);
        }
    }
    // The kick on the groups, from the slope's foot.
    if i >= 24 {
        p.hit(KICK, beat(0), 0.0, 0.8);
        if i >= 32 {
            p.hit(KICK, beat(3), 0.0, 0.55);
        }
    }
    // The plain: the reese drone, and data in glass.
    if i >= 32 {
        if (i - 32).is_multiple_of(2) {
            p.tone(REESE, at, E8 * 10, 38.0, 0.5 + 0.03 * (i - 32) as f32);
        }
        for s in 0..10u32 {
            let step = [0, 4, 2, 6, 1].get(s as usize % 5).copied().unwrap_or(0);
            let m = deg(74, &PHRYGIAN, step + if s >= 5 { 7 } else { 0 });
            p.tone(GLASS, at + s * E16, E16, m, 0.18 + 0.025 * (i - 32) as f32);
        }
    }
}

/// II and III. The network and the day: 7/8 in 2+2+3.
fn network(p: &mut Parts, i: usize, at: u32, day: bool) {
    let mode = if day { &DORIAN } else { &PHRYGIAN };
    let n = if day { i - 76 } else { i - 44 } as u32;
    let beat = |e: u32| at + e * E8;
    let egypt = (68..76).contains(&i);
    let breakdown = (74..76).contains(&i);
    let chords = if day { &DAY_CHORDS } else { &NET_CHORDS };
    let root = chords.get((n / 2) as usize % 4).copied().unwrap_or(0);
    // The kick on the group starts (eighths 0, 2, 4), a push at 6.
    if !breakdown {
        for e in [0u32, 2, 4] {
            p.hit(KICK, beat(e), 0.0, if e == 0 { 0.9 } else { 0.7 });
        }
        if n % 4 == 3 {
            p.hit(KICK, beat(6) + E16, 0.0, 0.5);
        }
    }
    // The clap on the long group's middle, never on two and four.
    if !breakdown && (n >= 2 || day) {
        p.hit(CLAP, beat(5), 0.0, 0.7);
    }
    // Hats: sixteenths with drop-outs, glitching in pitch; stutters over Egypt.
    for s in 0..14u32 {
        let on = if egypt { true } else { coin(n + i as u32 * 7, s, if day { 0.75 } else { 0.6 }) };
        if on && !(breakdown && s % 2 == 1) {
            let tune = if egypt { (s as f32 * 1.5) - 8.0 } else { ((engine::hud::hash(n, s) % 5) as f32 - 2.0) * 2.0 };
            let loud = if s % 2 == 0 { 0.6 } else { 0.38 };
            p.hit(HAT, at + s * E16, tune, loud);
            if egypt && s >= 10 {
                p.hit(HAT, at + s * E16 + E16 / 2, tune + 3.0, 0.3);
            }
        }
    }
    if n % 2 == 1 {
        p.hit(OPEN, beat(3), 0.0, 0.45);
    }
    // The sub on each group; the acid line in sixteenths over it.
    let bass = deg(26, mode, root);
    for (e, len) in [(0u32, 2u32), (2, 2), (4, 3)] {
        p.tone(SUB, beat(e), E8 * len - E16, bass, 0.75);
    }
    let acid_on = !day || n >= 4;
    if acid_on && !breakdown {
        let figure = [0, 0, 7, 0, 3, 0, 8, 7, 0, 10, 0, 5, 12, 3];
        for (s, d) in figure.iter().enumerate() {
            if coin(n, s as u32 + 40, 0.72) || s % 4 == 0 {
                let semis = [0, 1, 3, 5, 7, 8, 10, 12].iter().position(|x| x == d).map(|k| k as i32).unwrap_or(0);
                let m = deg(38, mode, root + semis);
                p.tone(ACID, at + s as u32 * E16, E16, m, 0.6 + 0.3 * (s % 3 == 0) as u8 as f32);
            }
        }
    }
    // The square lead's packet motif, from the web on.
    let lead_on = if day { n >= 8 } else { n >= 8 && !breakdown };
    if lead_on {
        let line = PACKET.get((n % 2) as usize).copied().unwrap_or([None; 7]);
        let top = if day { 74 } else { 62 };
        for (e, d) in line.iter().enumerate() {
            if let Some(d) = d {
                p.tone(SQUARE, beat(e as u32), E8 - E16 / 2, deg(top, mode, *d + root.min(0)), 0.7);
            }
        }
    }
    // Stabs on the off-groups, and the pad holding the chord.
    if n.is_multiple_of(2) {
        let voices: &[i32] = if day { &[0, 2, 4, 6, 8] } else { &[0, 2, 4, 7] };
        for m in chord(50, mode, root, voices) {
            p.tone(PAD, at, E8 * 14, m, 0.4);
        }
    }
    if day || n >= 8 {
        for m in chord(62, mode, root, &[0, 2, 4]) {
            p.tone(STAB, beat(1) + E16, E16 * 2, m, 0.55);
            p.tone(STAB, beat(6), E16, m, 0.45);
        }
    }
    // The world waking: music-box arpeggios with ratchets.
    if day {
        let rise = (n as f32 / 20.0).min(1.0);
        for s in 0..14u32 {
            if coin(n, s + 77, 0.35 + 0.5 * rise) {
                let d = root + [0, 2, 4, 7, 9, 11, 14]
                    .get((s as usize * 3) % 7)
                    .copied()
                    .unwrap_or(0);
                let reps = if coin(n, s + 300, 0.25) { 3 } else { 1 };
                for r in 0..reps {
                    p.tone(BOX, at + s * E16 + r * (E16 / reps), E16 / reps, deg(74, mode, d), 0.5 - 0.1 * r as f32);
                }
            }
        }
        if n >= 12 {
            for (e, d) in [(0u32, 4), (2, 6), (4, 7), (5, 9)] {
                p.tone(VIBES, beat(e), E8 * 2, deg(62, mode, root + d), 0.45);
            }
        }
        if i >= 96 {
            p.tone(REESE, at, E8 * 7, deg(26, mode, root), 0.55);
        }
    } else if (52..68).contains(&i) {
        // New cables light up: a glass ping as each year turns.
        p.tone(GLASS, beat(0), E8, deg(86, mode, (n as i32 * 3) % 7), 0.35);
    }
}

/// IV. The sky and the packet: 11/8 in 3+3+3+2, E Lydian.
fn sky(p: &mut Parts, i: usize, at: u32) {
    let n = (i - 106) as u32;
    let mode = &LYDIAN;
    let beat = |e: u32| at + e * E8;
    let packet = (113..123).contains(&i);
    let outro = i >= 127;
    let groups = [0u32, 3, 6, 9];
    // The sub on the groups; the kick only outside the packet's flight.
    for (k, e) in groups.iter().enumerate() {
        let len = if k == 3 { 2 } else { 3 };
        p.tone(SUB, beat(*e), E8 * len - E16, deg(28, mode, if n % 4 >= 2 { 5 } else { 0 }), if packet { 0.45 } else { 0.7 });
        if !packet && !(123..127).contains(&i) {
            p.hit(KICK, beat(*e), 0.0, if k == 0 { 0.85 } else { 0.6 });
        }
    }
    // Glass arpeggios like orbits: a figure of 22 sixteenths.
    if !outro || n < 25 {
        for s in 0..22u32 {
            let step = [0, 4, 7, 11, 14, 11, 7, 4]
                .get(s as usize % 8)
                .copied()
                .unwrap_or(0);
            let d = step + if s >= 11 { 1 } else { 0 };
            let loud = if packet { 0.18 } else { 0.32 };
            p.tone(GLASS, at + s * E16, E16, deg(64, mode, d), loud * if s % 3 == 0 { 1.3 } else { 1.0 });
        }
    }
    // The pad on E Lydian.
    if n.is_multiple_of(2) {
        for m in chord(52, mode, if n % 4 >= 2 { 5 } else { 0 }, &[0, 2, 4, 6]) {
            p.tone(PAD, at, E8 * 22, m, 0.42);
        }
    }
    // Hats, sparse, open.
    if !packet {
        for s in 0..22u32 {
            if coin(n, s + 500, 0.4) {
                p.hit(HAT, at + s * E16, ((s % 7) as f32 - 3.0) * 1.5, 0.4);
            }
        }
    }
    // The synth's long line over the sky.
    if (106..113).contains(&i) || outro {
        let line = [7, 9, 11, 14, 11, 9, 7];
        if let Some(d) = line.get(n as usize % 7) {
            p.tone(SYNTH, beat(0), E8 * 9, deg(64, mode, *d), 0.55);
        }
    }
    if outro {
        let fade = 1.0 - (n.saturating_sub(21) as f32 / 8.0).min(1.0);
        for (e, d) in [(0u32, 0), (3, 4), (6, 7), (9, 9)] {
            p.tone(VIBES, beat(e), E8 * 3, deg(64, mode, d), 0.4 * fade);
        }
    }
}

/// The packet in the picture's slowed time, and the round trip in real time.
fn packet(p: &mut Parts) {
    let mode = &LYDIAN;
    let start = bar_start(SCENE_BARS[10]);
    let leave = start + PACKET_LEAVES;
    let half = PACKET_SECONDS * 0.5;
    // The ping leaves London; a rising music-box line rides with it.
    let ping = |p: &mut Parts, s: f64, m: f32, loud: f32| {
        p.tone(PING, tick_of(s), E8 * 6, m, loud);
        p.pings.push(s);
    };
    ping(p, leave, 88.0, 0.75);
    ping(p, leave + half, 76.0, 0.75);
    ping(p, leave + PACKET_SECONDS, 88.0, 0.85);
    for k in 0..40u32 {
        let x = f64::from(k) / 40.0;
        let s = leave + x * PACKET_SECONDS;
        let d = if x < 0.5 { (x * 2.0 * 14.0) as i32 } else { ((1.0 - x) * 2.0 * 14.0) as i32 };
        p.tone(BOX, tick_of(s), E16, deg(64, mode, d), 0.35);
    }
    // In real time: a ping on each bar, its pong the round trip later.
    let rt = rtt();
    for b in 0..4 {
        let s = bar_start(SCENE_BARS[11] + b);
        ping(p, s, 88.0, 0.8);
        ping(p, s + rt, 88.0, 0.6);
        if b == 3 {
            for k in 1..6 {
                ping(p, s + rt * f64::from(k) * 2.0, 88.0, 0.55 - 0.08 * k as f32);
                ping(p, s + rt * (f64::from(k) * 2.0 + 1.0), 88.0, 0.45 - 0.07 * k as f32);
            }
        }
    }
}

fn parts() -> &'static Parts {
    static P: OnceLock<Parts> = OnceLock::new();
    P.get_or_init(|| {
        let mut p = Parts::default();
        for (i, (at, _)) in bars().iter().enumerate() {
            match i {
                0..44 => cable(&mut p, i, *at),
                44..76 => network(&mut p, i, *at, false),
                76..106 => network(&mut p, i, *at, true),
                _ => sky(&mut p, i, *at),
            }
        }
        packet(&mut p);
        for v in p.notes.values_mut() {
            v.sort_by_key(|n| n.at);
        }
        p.pings.sort_by(f64::total_cmp);
        p
    })
}

fn song() -> Song {
    let p = parts();
    let bars = (f64::from(total_ticks()) / f64::from(engine::music::BAR)).ceil() as u32 + 1;
    let mut tracks = Vec::new();
    for (id, name, inst, pan, room, level, mono) in TRACKS {
        let Some(instrument) = instruments::Instrument::named(inst) else {
            eprintln!("music: no instrument {inst}");
            continue;
        };
        let mut t = Track::new(id, name, instrument);
        t.pan = pan;
        t.room = room;
        t.mono = mono;
        t.strip.level = level;
        t.set_notes(p.of(id).to_vec());
        tracks.push(t);
    }
    Song {
        bpm: BPM,
        bus: song::Bus {
            lofi: 0.15,
            echo: 0.12,
            level: 0.8,
        },
        chords: vec![0; bars as usize],
        tracks,
        ..Song::default()
    }
}

// ---------------------------------------------------------------- pulse

/// What the music is doing, for the pictures: envelopes 1 on an onset.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pulse {
    pub kick: f32,
    pub ping: f32,
    pub hat: f32,
    pub lead: f32,
}

struct Events {
    kick: Vec<f64>,
    ping: Vec<f64>,
    hat: Vec<f64>,
    lead: Vec<f64>,
}

fn events() -> &'static Events {
    static E: OnceLock<Events> = OnceLock::new();
    E.get_or_init(|| {
        let p = parts();
        let of = |ids: &[u64]| {
            let all: Vec<Note> = ids.iter().flat_map(|&id| p.of(id).iter().cloned()).collect();
            onsets(&all, BPM)
        };
        Events {
            kick: of(&[KICK]),
            ping: of(&[PING]),
            hat: of(&[HAT, OPEN, CLAP]),
            lead: of(&[SQUARE, BOX, SYNTH]),
        }
    })
}

pub fn pulse(t: f64) -> Pulse {
    let e = events();
    Pulse {
        kick: envelope(&e.kick, t, 8.0),
        ping: envelope(&e.ping, t, 3.0),
        hat: envelope(&e.hat, t, 14.0),
        lead: envelope(&e.lead, t, 6.0),
    }
}

/// The packet's pings and pongs, seconds.
pub fn pings() -> &'static [f64] {
    &parts().pings
}

// ---------------------------------------------------------------- the score

pub struct Music;

/// Seconds the song lasts.
pub fn length() -> f64 {
    secs(total_ticks())
}

impl Score for Music {
    fn song(&self) -> Song {
        song()
    }

    fn bars(&self) -> f64 {
        f64::from(total_ticks()) / f64::from(engine::music::BAR)
    }

    /// Eight bars of the day's groove, in four-four bars.
    fn groove(&self) -> (f64, f64) {
        let b = |i: usize| bar_start(i) / engine::music::bar_seconds(BPM);
        (b(84), b(92))
    }

    fn ride(&self, _beat: f64, _seq: &mut mixer::Seq) {}

    fn gain(&self, beat: f64) -> f32 {
        let t = beat * 60.0 / f64::from(BPM);
        let end = length();
        (((end - t) / 4.0).clamp(0.0, 1.0) * (t / 0.3).clamp(0.0, 1.0)) as f32
    }

    fn tempo(&self) -> TempoMap {
        let mut tempos = Vec::new();
        let mut bar = 0.0;
        for (eighths, n) in METERS {
            tempos.push(Tempo {
                bar,
                bpm: f64::from(BPM),
                beats: f64::from(eighths) * 0.5,
            });
            bar += f64::from(n);
        }
        TempoMap { tempos }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{Pump, SR, Spectrum};
    use std::sync::Arc;

    fn render(from: f64, secs: f64) -> Vec<f32> {
        let mut pump = Pump::new(&Music, Arc::new(Spectrum::default()));
        pump.seek_seconds(from);
        let mut buf = vec![0.0f32; (secs * f64::from(SR)) as usize * 2];
        play::Render::render(&mut pump, &mut buf);
        buf
    }

    fn rms(buf: &[f32]) -> f32 {
        (buf.iter().map(|x| x * x).sum::<f32>() / buf.len().max(1) as f32).sqrt()
    }

    #[test]
    fn the_clock_agrees_with_the_bars() {
        let map = Music.tempo();
        assert_eq!(bar_count(), 135);
        for i in [0, 9, 44, 76, 106, 127, 134] {
            assert!((map.seconds_at(i as f64) - bar_start(i)).abs() < 1e-6, "bar {i}");
        }
        let len = engine::music::length(&Music);
        assert!((len - length()).abs() < 1e-6);
        assert!((150.0..240.0).contains(&len), "{len}");
        // The meters: five, seven, eleven eighths.
        assert!((map.clock(bar_start(3) + 0.01).beat - 0.01 * 140.0 / 60.0).abs() < 1e-6);
        assert!((bar_start(45) - bar_start(44) - 1.5).abs() < 1e-9, "7/8 at 140 is 1.5 s");
    }

    /// None of the other demos' template sounds; no four on the floor.
    #[test]
    fn no_template_instruments() {
        for (_, _, inst, ..) in TRACKS {
            assert!(
                !["saw pluck", "saw lead", "tight kit", "storm kit", "dark pads", "air pads", "808 bass"].contains(&inst),
                "{inst}"
            );
        }
        assert!((BPM - 122.0).abs() > 5.0, "not the house tempo");
        // No steady kick: in every bar with three or more kicks, the gaps
        // between them (round to the next bar) are uneven.
        let p = parts();
        let kicks: Vec<u32> = p.of(KICK).iter().map(|n| n.at).collect();
        for (at, eighths) in bars() {
            let end = at + eighths * E8;
            let mut k: Vec<u32> = kicks.iter().copied().filter(|t| t >= at && *t < end).collect();
            k.dedup();
            if k.len() < 3 {
                continue;
            }
            let mut gaps: Vec<u32> = k.windows(2).filter_map(|w| Some(w.get(1)? - w.first()?)).collect();
            gaps.push(end + k.first().map_or(0, |f| f - at) - k.last().copied().unwrap_or(0));
            assert!(gaps.iter().any(|g| Some(g) != gaps.first()), "an even kick in the bar at {at}: {gaps:?}");
        }
    }

    #[test]
    fn every_part_sounds() {
        let s = song();
        assert_eq!(s.tracks.len(), TRACKS.len(), "every instrument exists");
        let mut quiet = Vec::new();
        for (id, ..) in TRACKS {
            let first = parts().of(id).first().map(|n| secs(n.at));
            let Some(t) = first else {
                quiet.push((id, 0.0));
                continue;
            };
            let mut seq = mixer::Seq::of(&s);
            seq.warm();
            for tr in &mut seq.tracks {
                tr.strip.mute = tr.id != id;
            }
            seq.seek((t - 0.02).max(0.0) * f64::from(BPM) / 60.0);
            let mut buf = vec![0.0f32; (SR * 2.0) as usize * 2];
            play::Render::render(&mut seq, &mut buf);
            let level = buf.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            println!("track {id} at {t:.1}s: peak {level:.4}");
            if level < 0.02 {
                quiet.push((id, level));
            }
        }
        assert!(quiet.is_empty(), "silent parts: {quiet:?}");
    }

    /// In real time, each pong comes one round trip after its ping.
    #[test]
    fn the_latency_is_heard() {
        let s0 = bar_start(SCENE_BARS[11]);
        let pings = pings();
        assert!(pings.iter().any(|p| (p - s0).abs() < 1e-3));
        assert!(pings.iter().any(|p| (p - s0 - rtt()).abs() < 2e-3), "pong after the round trip");
        // The slowed packet: out, there, back.
        let leave = bar_start(SCENE_BARS[10]) + PACKET_LEAVES;
        for k in [0.0, 0.5, 1.0] {
            assert!(pings.iter().any(|p| (p - leave - k * PACKET_SECONDS).abs() < 2e-3));
        }
        assert!(leave + PACKET_SECONDS < bar_start(SCENE_BARS[11]), "back before the real-time scene");
    }

    #[test]
    fn levels_hold_and_build() {
        let buf = render(0.0, length() + 1.0);
        let at = |s: f64| ((s * f64::from(SR)) as usize * 2).min(buf.len());
        let slice = |a: f64, b: f64| buf.get(at(a)..at(b)).unwrap_or(&[]);
        let peak = buf.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let acts = [(0.0, bar_start(44)), (bar_start(44), bar_start(76)), (bar_start(76), bar_start(106)), (bar_start(106), length())];
        let lv: Vec<f32> = acts.iter().map(|(a, b)| rms(slice(*a, *b))).collect();
        println!("peak {peak:.3}, acts {lv:?}");
        assert!(peak < 0.98, "peak {peak}");
        assert!(lv.first() < lv.get(1) && lv.first() < lv.get(2), "the cable is the quiet act: {lv:?}");
        assert!(rms(slice(length() + 0.2, length() + 1.0)) < 0.01, "silence at the end");
    }
}
