//! All the sound, as code: tracker songs grown from the seed, and effects.

use crate::chip::{Song, Sound, Track, Wave};
use seed::Rng;

const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

fn token(midi: i32) -> String {
    let name = NAMES
        .get(midi.rem_euclid(12) as usize)
        .copied()
        .unwrap_or("C");
    format!("{name}{}", midi.div_euclid(12) - 1)
}

pub const fn sound(
    wave: Wave,
    freq: f32,
    slide: f32,
    attack: f32,
    decay: f32,
    volume: f32,
) -> Sound {
    Sound {
        wave,
        freq,
        slide,
        attack,
        decay,
        volume,
    }
}

const KICK: Sound = sound(Wave::Sine, 110.0, -260.0, 0.002, 0.3, 0.6);
const HAT: Sound = sound(Wave::Noise, 0.0, 0.0, 0.001, 0.025, 0.05);
const BASS: Sound = sound(Wave::Triangle, 0.0, 0.0, 0.01, 0.5, 0.34);
const PAD: Sound = sound(Wave::Saw, 0.0, 0.0, 0.6, 1.8, 0.045);
const ARP: Sound = sound(Wave::Square, 0.0, 0.0, 0.003, 0.16, 0.06);
const BELL: Sound = sound(Wave::Sine, 0.0, 0.0, 0.002, 1.1, 0.2);
const LEAD: Sound = sound(Wave::Triangle, 0.0, 0.0, 0.03, 0.6, 0.16);

pub const INTRO_BPM: f32 = 120.0;

/// A natural-minor degree, as semitones above the tonic.
fn degree(d: i32) -> i32 {
    const SCALE: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
    SCALE.get(d.rem_euclid(7) as usize).copied().unwrap_or(0) + d.div_euclid(7) * 12
}

struct Sheet(Vec<Option<i32>>);

impl Sheet {
    fn new(len: usize) -> Sheet {
        Sheet(vec![None; len])
    }
    fn put(&mut self, at: usize, midi: i32) {
        if let Some(s) = self.0.get_mut(at) {
            *s = Some(midi);
        }
    }
    fn notes(&self) -> String {
        self.0
            .iter()
            .map(|s| s.map_or(".".to_string(), token))
            .collect::<Vec<_>>()
            .join(" ")
    }
    fn hits(&self) -> String {
        self.0
            .iter()
            .map(|s| if s.is_some() { "x" } else { "." })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// `energy` 0..3 adds layers; `bars` of four beats, four steps a beat.
fn compose(seed: u64, bpm: f32, bars: usize, energy: usize) -> Song {
    let mut rng = Rng::new(seed);
    let tonic = 45 + rng.below(5) as i32; // A2 to C#3
    let steps = bars * 16;
    // A slow chord loop: i - VI - III - VII, or a seeded variant.
    let loops = [[0, 5, 2, 6], [0, 3, 5, 4], [0, 5, 3, 4], [0, 2, 5, 6]];
    let prog = loops
        .get(rng.below(loops.len()))
        .copied()
        .unwrap_or([0, 5, 2, 6]);
    let mut pad = [Sheet::new(steps), Sheet::new(steps), Sheet::new(steps)];
    let mut bass = Sheet::new(steps);
    let mut arp = Sheet::new(steps);
    let mut bell = Sheet::new(steps);
    let mut lead = Sheet::new(steps);
    let mut kick = Sheet::new(steps);
    let mut hat = Sheet::new(steps);
    for bar in 0..bars {
        let root = prog.get(bar % 4).copied().unwrap_or(0);
        let s0 = bar * 16;
        for (i, p) in pad.iter_mut().enumerate() {
            p.put(s0, tonic + 12 + degree(root + i as i32 * 2));
        }
        bass.put(s0, tonic + degree(root) - 12 + 12);
        if energy >= 1 {
            bass.put(s0 + 10, tonic + degree(root));
            for k in 0..8 {
                let d = root + [0, 2, 4, 7, 4, 2, 0, 4].get(k).copied().unwrap_or(0);
                arp.put(s0 + k * 2, tonic + 24 + degree(d));
            }
        }
        // Bells: a falling figure like birds calling.
        if bar % 2 == 1 || energy >= 2 {
            let start = rng.below(4) * 2;
            for k in 0..3 {
                bell.put(
                    s0 + start + k * 3,
                    tonic + 36 + degree(root + 4 - k as i32 * 2),
                );
            }
        }
        if energy >= 2 {
            kick.put(s0, 0);
            kick.put(s0 + 8, 0);
            for k in 0..8 {
                hat.put(s0 + k * 2 + 1, 0);
            }
            if bar % 4 >= 2 {
                let mut d = root + 7;
                for k in 0..4 {
                    lead.put(s0 + k * 4, tonic + 24 + degree(d));
                    d -= 1 + rng.below(2) as i32;
                }
            }
        }
        if energy == 1 && bar % 2 == 0 {
            kick.put(s0, 0);
        }
    }
    let mut tracks = vec![
        Track {
            instrument: PAD,
            notes: pad[0].notes(),
        },
        Track {
            instrument: PAD,
            notes: pad[1].notes(),
        },
        Track {
            instrument: PAD,
            notes: pad[2].notes(),
        },
        Track {
            instrument: BASS,
            notes: bass.notes(),
        },
        Track {
            instrument: BELL,
            notes: bell.notes(),
        },
    ];
    if energy >= 1 {
        tracks.push(Track {
            instrument: ARP,
            notes: arp.notes(),
        });
        tracks.push(Track {
            instrument: KICK,
            notes: kick.hits(),
        });
    }
    if energy >= 2 {
        tracks.push(Track {
            instrument: HAT,
            notes: hat.hits(),
        });
        tracks.push(Track {
            instrument: LEAD,
            notes: lead.notes(),
        });
    }
    Song {
        bpm,
        steps_per_beat: 4,
        tracks,
    }
}

/// The intro: it builds up across its twelve bars.
pub fn intro_song(seed: u64) -> Song {
    let mut song = compose(seed, INTRO_BPM, 12, 2);
    // Silence the drums for the first four bars by building them in.
    for t in &mut song.tracks {
        if t.instrument.wave == Wave::Noise || t.instrument.slide < 0.0 {
            let mut tokens: Vec<&str> = t.notes.split(' ').collect();
            for tok in tokens.iter_mut().take(64) {
                *tok = ".";
            }
            t.notes = tokens.join(" ");
        }
    }
    song
}

pub fn menu_song(seed: u64) -> Song {
    compose(seed ^ 0x3E, 84.0, 8, 0)
}

pub fn flight_song(seed: u64, season: usize, energy: usize) -> Song {
    compose(
        seed ^ (season as u64 * 77),
        90.0 + season as f32 * 4.0 + energy as f32 * 6.0,
        8,
        energy.min(2),
    )
}

pub fn results_song(seed: u64, won: bool) -> Song {
    compose(
        seed ^ 0xE4D,
        if won { 100.0 } else { 70.0 },
        4,
        usize::from(won),
    )
}

pub const CLICK: Sound = sound(Wave::Square, 880.0, 0.0, 0.001, 0.04, 0.12);
pub const SELECT: Sound = sound(Wave::Triangle, 660.0, 900.0, 0.002, 0.18, 0.25);
pub const LOCKED: Sound = sound(Wave::Sine, 1760.0, 0.0, 0.002, 0.12, 0.2);
pub const STRIKE: Sound = sound(Wave::Sine, 150.0, -380.0, 0.001, 0.35, 0.9);
pub const CHIME: Sound = sound(Wave::Triangle, 1320.0, 0.0, 0.002, 0.7, 0.3);
pub const PUFF: Sound = sound(Wave::Noise, 0.0, 0.0, 0.001, 0.25, 0.35);
pub const CONFUSED: Sound = sound(Wave::Square, 520.0, -500.0, 0.002, 0.25, 0.14);
pub const STOLEN: Sound = sound(Wave::Saw, 1900.0, -1500.0, 0.005, 0.4, 0.18);
pub const DROVE_OFF: Sound = sound(Wave::Triangle, 440.0, 660.0, 0.005, 0.5, 0.3);
pub const CRASH: Sound = sound(Wave::Noise, 0.0, 0.0, 0.001, 0.6, 0.6);
pub const CRASH_THUMP: Sound = sound(Wave::Sine, 90.0, -120.0, 0.001, 0.5, 0.8);
pub const WIN: Sound = sound(Wave::Triangle, 880.0, 0.0, 0.004, 1.2, 0.3);
pub const WINGBEAT: Sound = sound(Wave::Noise, 0.0, 0.0, 0.004, 0.07, 0.12);
/// A crow's call: a harsh falling caw.
pub const CAW: Sound = sound(Wave::Saw, 760.0, -900.0, 0.01, 0.22, 0.2);
/// A falcon's alarm: a quick high kek.
pub const KEK: Sound = sound(Wave::Square, 2400.0, -800.0, 0.002, 0.06, 0.08);
/// A rival has committed to a pass at you: a quick rising blip.
pub const WARN: Sound = sound(Wave::Square, 1100.0, 900.0, 0.002, 0.12, 0.12);
/// Your talons connected: a bright tick over the thump.
pub const HIT_CONFIRM: Sound = sound(Wave::Triangle, 1800.0, 600.0, 0.001, 0.09, 0.22);
