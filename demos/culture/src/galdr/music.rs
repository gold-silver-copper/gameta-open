//! The soundtrack: an original ritual score for GALDR on gameta's
//! instruments, 72 BPM in four (a bar is 3.33 s), 60 bars (3:20), in D:
//! Dorian for the wayfinding, the helm, the prism and the hall, Aeolian
//! (its sixth flattened) for Ragnarök.
//!
//! - Drones under everything: the sub on D, the dark choir on open fifths,
//!   the horn calling in fifths like a bronze lur.
//! - Drums of a ritual: the tapan's deep boom, the bodhran's thud, tap and
//!   rim, the timpani at the turns.
//! - Bowed strings: a cello ostinato that drives the helm's rings, a viola
//!   tune over the prism and the hall, a fiddle doubling it at the hearth.
//! - Bells: the temple bell when a stave lights, the vibes scattering the
//!   prism's spectrum.
//!
//! The pictures read the score back as envelopes ([`pulse`]): the runes
//! glow on the bells and the horn, the hearth flares on the drums, the
//! corona breathes with the choir.

use engine::music::{Parts as NoteMap, Score, build_song, envelope, humanize, stroke};
use synth::score as song;
use synth::score::seq as mixer;
use synth::score::{Note, Song, Sound};

pub const BPM: f32 = 72.0;
/// The song in bars of four.
pub const BARS: f64 = 60.0;
/// Seconds in a bar.
pub const BAR_SECONDS: f64 = 240.0 / 72.0;
/// Bars in a scene (five scenes).
pub const SCENE_BARS: f64 = 12.0;
/// Totality: the eclipse's moment, a big hit.
pub const TOTALITY_BAR: f64 = 52.0;

// ---------------------------------------------------------------- tracks

const SUB: u64 = 1;
const HORN: u64 = 2;
const CELLO: u64 = 3;
const VIOLA: u64 = 4;
const FIDDLE: u64 = 5;
const CHOIR: u64 = 6;
const DCHOIR: u64 = 7;
const TAPAN: u64 = 8;
const BODHRAN: u64 = 9;
const TIMPANI: u64 = 10;
const TBELL: u64 = 11;
const VIBES: u64 = 12;

/// The tracks: (id, name, instrument, pan, room, level, mono).
pub const TRACKS: [(u64, &str, &str, f32, f32, f32, bool); 12] = [
    (SUB, "sub", "subbass", 0.0, 0.0, 0.5, true),
    (HORN, "horn", "horn", -0.2, 0.75, 0.42, false),
    (CELLO, "cello", "cello", -0.15, 0.55, 0.5, false),
    (VIOLA, "viola", "viola", 0.2, 0.6, 0.45, false),
    (FIDDLE, "fiddle", "fiddle", 0.3, 0.6, 0.32, false),
    (CHOIR, "choir", "choir", 0.0, 0.85, 0.42, false),
    (DCHOIR, "dark choir", "dark choir", 0.0, 0.85, 0.4, false),
    (TAPAN, "tapan", "tapan", 0.0, 0.45, 0.6, false),
    (BODHRAN, "bodhran", "bodhran", 0.15, 0.45, 0.55, false),
    (TIMPANI, "timpani", "timpani", -0.05, 0.6, 0.5, false),
    (TBELL, "temple bell", "temple bell", -0.3, 0.8, 0.42, false),
    (VIBES, "vibes", "vibes", 0.35, 0.75, 0.4, false),
];

#[derive(Clone, Default)]
struct Parts(NoteMap);

impl Parts {
    fn tone(&mut self, id: u64, beat: f64, len: f64, midi: f32, loud: f32) {
        self.0.tone(id, beat, len, midi, loud);
    }

    fn hit(&mut self, id: u64, beat: f64, sound: Option<Sound>, loud: f32) {
        self.0.hit(id, beat, 0.5, sound, loud);
    }

    fn of(&self, id: u64) -> &[Note] {
        self.0.of(id)
    }
}

// ---------------------------------------------------------------- the key

const DORIAN: [f32; 7] = [0.0, 2.0, 3.0, 5.0, 7.0, 9.0, 10.0];
const AEOLIAN: [f32; 7] = [0.0, 2.0, 3.0, 5.0, 7.0, 8.0, 10.0];
/// D2.
const ROOT: f32 = 38.0;

/// Which scene bar `bar` is in (0..5).
pub fn scene_of(bar: f64) -> usize {
    ((bar / SCENE_BARS).floor().max(0.0) as usize).min(4)
}

/// Degree `d` (any integer, 7 an octave) of the key at bar `bar`, `octave`
/// octaves above D2.
fn degree(bar: f64, d: i32, octave: i32) -> f32 {
    let scale = if scene_of(bar) == 4 { &AEOLIAN } else { &DORIAN };
    let o = d.div_euclid(7);
    let step = scale.get(d.rem_euclid(7) as usize).copied().unwrap_or(0.0);
    ROOT + 12.0 * (o + octave) as f32 + step
}

/// The chord under bar `bar`: i, VII, VI, VII (Dm, C, Bb or B dim, C) as
/// degrees, a bar each.
fn chord(bar: f64) -> [i32; 3] {
    match (bar as u32) % 4 {
        0 => [0, 2, 4],
        1 => [-1, 1, 3],
        2 => [-2, 0, 2],
        _ => [-1, 1, 3],
    }
}

// ---------------------------------------------------------------- composing

struct Kit {
    boom: Option<Sound>,
    thud: Option<Sound>,
    tap: Option<Sound>,
    rim: Option<Sound>,
}

fn compose() -> Parts {
    let mut p = Parts::default();
    let kit = Kit {
        boom: stroke("tapan", "boom"),
        thud: stroke("bodhran", "boom"),
        tap: stroke("bodhran", "tap"),
        rim: stroke("bodhran", "rim"),
    };
    for b in 0..BARS as u32 {
        let bar = f64::from(b);
        let local = b % SCENE_BARS as u32;
        // The drone: the sub on D every two bars, but for the end.
        if b.is_multiple_of(2) && b < 58 {
            let swell = [0.5, 0.65, 0.45, 0.75, 0.7]
                .get(scene_of(bar))
                .copied()
                .unwrap_or(0.6);
            p.tone(SUB, bar * 4.0, 8.2, 26.0, swell);
        }
        // Every scene opens on the timpani and the temple bell.
        if local == 0 {
            p.tone(TIMPANI, bar * 4.0, 2.0, 26.0, 0.85);
            p.tone(TBELL, bar * 4.0, 6.0, degree(bar, 7, 1), 0.6);
        }
        match scene_of(bar) {
            0 => wayfinder(&mut p, local, bar, &kit),
            1 => helm(&mut p, local, bar, &kit),
            2 => prism(&mut p, local, bar, &kit),
            3 => hall(&mut p, local, bar, &kit),
            _ => ragnarok(&mut p, local, bar, &kit),
        }
    }
    p.0.sort();
    p
}

/// A horn call in fifths from beat `at`: D, A, D an octave up, A.
fn horn_call(p: &mut Parts, at: f64, bar: f64, loud: f32) {
    for (i, (beat, len, d)) in [(0.0, 1.5, 0), (1.5, 0.5, 4), (2.0, 3.0, 7), (5.0, 2.5, 4)]
        .into_iter()
        .enumerate()
    {
        p.tone(HORN, at + beat, len, degree(bar, d, 1), loud * humanize(bar as u32, i as u32));
    }
}

/// I: Vegvísir. Fifths in the dark choir, the horn calling over water, the
/// temple bell tracing the staves; the bodhran comes in to walk on.
fn wayfinder(p: &mut Parts, local: u32, bar: f64, kit: &Kit) {
    let at = |beat: f64| bar * 4.0 + beat;
    if local.is_multiple_of(2) {
        p.tone(DCHOIR, at(0.0), 8.0, degree(bar, 0, 1), 0.45);
        p.tone(DCHOIR, at(0.0), 8.0, degree(bar, 4, 1), 0.38);
    }
    if local % 4 == 2 {
        horn_call(p, at(0.0), bar, 0.55);
    }
    // The bell walks the eight staves: a note for each, round the circle.
    if local >= 3 {
        for k in 0..2u32 {
            let d = [7, 9, 11, 8, 12, 9, 10, 7]
                .get(((local * 2 + k) % 8) as usize)
                .copied()
                .unwrap_or(7);
            p.tone(TBELL, at(f64::from(k) * 2.0), 3.0, degree(bar, d, 1), 0.38);
        }
    }
    if local >= 6 {
        p.hit(TAPAN, at(0.0), kit.boom, 0.55);
        p.hit(BODHRAN, at(2.0), kit.thud, 0.45);
        if local >= 9 {
            p.hit(BODHRAN, at(1.0), kit.tap, 0.3);
            p.hit(BODHRAN, at(3.0), kit.tap, 0.3);
            p.hit(BODHRAN, at(3.5), kit.rim, 0.25);
        }
    }
    if local == 11 {
        for s in 0..12u32 {
            let x = f64::from(s) / 12.0;
            p.tone(TIMPANI, at(2.0 + x * 2.0), 0.3, 26.0, 0.2 + 0.5 * x as f32);
        }
    }
}

/// II: Ægishjálmur. The cello's ostinato turns like the rings, the drums
/// drive, the horn answers.
fn helm(p: &mut Parts, local: u32, bar: f64, kit: &Kit) {
    let at = |beat: f64| bar * 4.0 + beat;
    let c = chord(bar);
    let root = c.first().copied().unwrap_or(0);
    // Eighths: root, octave, fifth, octave, and back down.
    for (k, d) in (0u32..).zip([0, 7, 4, 7, 2, 7, 4, 2]) {
        p.tone(
            CELLO,
            at(f64::from(k) * 0.5),
            0.45,
            degree(bar, root + d, 0),
            0.5 * humanize(local, k),
        );
    }
    p.hit(TAPAN, at(0.0), kit.boom, 0.85);
    p.hit(TAPAN, at(2.5), kit.boom, 0.6);
    p.hit(TAPAN, at(3.0), kit.boom, 0.5);
    for k in 0..8u32 {
        let beat = f64::from(k) * 0.5;
        let (s, loud) = match k {
            0 | 4 => (kit.thud, 0.6),
            3 | 7 => (kit.rim, 0.4),
            _ => (kit.tap, 0.3),
        };
        p.hit(BODHRAN, at(beat), s, loud * humanize(local + 40, k));
    }
    if local.is_multiple_of(4) {
        p.tone(TIMPANI, at(0.0), 1.0, 26.0, 0.6);
    }
    if local % 4 == 1 {
        horn_call(p, at(0.0), bar, 0.6);
    }
    if local >= 6 {
        for (d, loud) in c.iter().zip([0.4, 0.32, 0.3]) {
            p.tone(CHOIR, at(0.0), 4.0, degree(bar, *d, 1), loud);
        }
    }
}

/// III: the Bifrost prism. Light: the vibes split each chord into its
/// colours, the viola sings, the bodhran only touches the rim.
fn prism(p: &mut Parts, local: u32, bar: f64, kit: &Kit) {
    let at = |beat: f64| bar * 4.0 + beat;
    let c = chord(bar);
    let root = c.first().copied().unwrap_or(0);
    // Sixteenths up and down the chord: the spectrum.
    for k in 0..16u32 {
        let up = [0, 2, 4, 7, 9, 11, 14, 11, 9, 7, 4, 2, 4, 7, 9, 7];
        let d = up.get(k as usize).copied().unwrap_or(0);
        p.tone(
            VIBES,
            at(f64::from(k) * 0.25),
            0.6,
            degree(bar, root + d, 2),
            0.34 * humanize(local, k),
        );
    }
    for (d, loud) in c.iter().zip([0.36, 0.3, 0.28]) {
        p.tone(CHOIR, at(0.0), 4.0, degree(bar, *d, 1), loud);
    }
    if local >= 2 {
        let tune: [(f64, f64, i32); 4] = if local.is_multiple_of(2) {
            [(0.0, 1.5, 4), (1.5, 0.5, 5), (2.0, 1.0, 7), (3.0, 1.0, 5)]
        } else {
            [(0.0, 2.0, 4), (2.0, 1.0, 2), (3.0, 0.5, 1), (3.5, 0.5, 0)]
        };
        for (i, (beat, len, d)) in (0u32..).zip(tune) {
            p.tone(VIOLA, at(beat), len, degree(bar, d, 2), 0.45 * humanize(local, i));
        }
    }
    p.hit(BODHRAN, at(0.0), kit.rim, 0.3);
    p.hit(BODHRAN, at(2.5), kit.rim, 0.22);
    if local % 4 == 3 {
        p.tone(TBELL, at(0.0), 4.0, degree(bar, 11, 1), 0.35);
    }
}

/// IV: the skaldic hall. The full ritual: tapan and bodhran, the cello's
/// drone, the viola's tune doubled by a fiddle, the horn and choir.
fn hall(p: &mut Parts, local: u32, bar: f64, kit: &Kit) {
    let at = |beat: f64| bar * 4.0 + beat;
    let c = chord(bar);
    let root = c.first().copied().unwrap_or(0);
    p.tone(CELLO, at(0.0), 2.0, degree(bar, root, 0), 0.5);
    p.tone(CELLO, at(2.0), 2.0, degree(bar, root + 4, 0), 0.45);
    for (beat, loud) in [(0.0, 0.95), (0.75, 0.5), (1.5, 0.65), (2.5, 0.8), (3.0, 0.5), (3.5, 0.55)] {
        p.hit(TAPAN, at(beat), kit.boom, loud);
    }
    for k in 0..16u32 {
        let (s, loud) = match k % 4 {
            0 => (kit.thud, 0.55),
            2 => (kit.tap, 0.38),
            _ => (kit.tap, 0.2),
        };
        p.hit(BODHRAN, at(f64::from(k) * 0.25), s, loud * humanize(local + 80, k));
    }
    // A dance tune in Dorian, two bars long, the fiddle on it an octave up.
    let tune: [(f64, f64, i32); 6] = if local.is_multiple_of(2) {
        [(0.0, 1.0, 7), (1.0, 0.5, 8), (1.5, 0.5, 9), (2.0, 1.0, 11), (3.0, 0.5, 9), (3.5, 0.5, 8)]
    } else {
        [(0.0, 1.5, 7), (1.5, 0.5, 5), (2.0, 0.5, 4), (2.5, 0.5, 5), (3.0, 0.5, 4), (3.5, 0.5, 2)]
    };
    if local >= 2 {
        for (i, (beat, len, d)) in (0u32..).zip(tune) {
            p.tone(VIOLA, at(beat), len, degree(bar, d, 1), 0.5 * humanize(local, i));
            if local >= 6 {
                p.tone(FIDDLE, at(beat), len, degree(bar, d, 2), 0.4 * humanize(local + 9, i));
            }
        }
    }
    if local.is_multiple_of(4) {
        p.tone(TIMPANI, at(0.0), 1.0, 26.0, 0.7);
        p.tone(TIMPANI, at(2.0), 1.0, 33.0, 0.5);
    }
    if local % 4 == 2 {
        horn_call(p, at(0.0), bar, 0.55);
    }
    for (d, loud) in c.iter().zip([0.42, 0.35, 0.32]) {
        p.tone(CHOIR, at(0.0), 4.0, degree(bar, *d, 1), loud);
    }
}

/// V: Ragnarök. The dark choir in Aeolian, the drums in half time and a
/// timpani roll to totality; then the outro: bells and the choir, fading.
fn ragnarok(p: &mut Parts, local: u32, bar: f64, kit: &Kit) {
    let at = |beat: f64| bar * 4.0 + beat;
    let b = bar as u32;
    let totality = TOTALITY_BAR as u32;
    if local.is_multiple_of(2) && b < 58 {
        p.tone(DCHOIR, at(0.0), 8.0, degree(bar, 0, 1), 0.5);
        p.tone(DCHOIR, at(0.0), 8.0, degree(bar, 4, 1), 0.42);
        p.tone(DCHOIR, at(0.0), 8.0, degree(bar, 5, 0), 0.3);
    }
    if b < totality {
        p.hit(TAPAN, at(0.0), kit.boom, 0.8);
        p.hit(TAPAN, at(3.0), kit.boom, 0.5);
        p.hit(BODHRAN, at(2.0), kit.thud, 0.5);
        p.tone(CELLO, at(0.0), 4.0, degree(bar, 0, 0), 0.5);
        p.tone(CELLO, at(0.0), 4.0, degree(bar, 5, -1), 0.4);
        if b + 2 >= totality {
            // A roll over the two bars before totality, swelling.
            let base = if b + 2 == totality { 0.0 } else { 0.5 };
            for s in 0..16u32 {
                let x = base + f64::from(s) / 32.0;
                p.tone(TIMPANI, at(f64::from(s) * 0.25), 0.3, 26.0, (0.15 + 0.6 * x) as f32);
            }
        }
        if local % 4 == 1 {
            horn_call(p, at(0.0), bar, 0.6);
        }
    }
    if b == totality {
        p.tone(TIMPANI, at(0.0), 3.0, 26.0, 1.0);
        p.hit(TAPAN, at(0.0), kit.boom, 1.0);
        p.tone(SUB, at(0.0), 8.0, 26.0, 0.9);
        p.tone(TBELL, at(0.0), 8.0, degree(bar, 7, 1), 0.7);
        for (d, loud) in [(0, 0.5), (2, 0.42), (4, 0.4), (7, 0.3)] {
            p.tone(CHOIR, at(0.0), 8.0, degree(bar, d, 1), loud);
        }
        horn_call(p, at(0.0), bar, 0.75);
    }
    if b > totality && b < 58 {
        // The outro: the bell walks down, the vibes glint like embers.
        p.tone(TBELL, at(0.0), 4.0, degree(bar, 7 - (b - totality) as i32 % 5, 1), 0.4);
        for k in 0..4u32 {
            let d = [9, 11, 7, 4].get(k as usize).copied().unwrap_or(7);
            p.tone(VIBES, at(f64::from(k) + 0.5), 1.0, degree(bar, d, 2), 0.22 * humanize(b, k));
        }
        if b < 56 {
            p.hit(BODHRAN, at(0.0), kit.thud, 0.35);
        }
    }
    if b == 58 {
        p.tone(TBELL, at(0.0), 8.0, degree(bar, 0, 1), 0.5);
        p.tone(DCHOIR, at(0.0), 8.0, degree(bar, 0, 1), 0.4);
        p.tone(SUB, at(0.0), 8.0, 26.0, 0.4);
    }
}

fn parts() -> &'static Parts {
    static PARTS: std::sync::OnceLock<Parts> = std::sync::OnceLock::new();
    PARTS.get_or_init(compose)
}

pub fn song() -> Song {
    let p = parts();
    build_song(
        BPM,
        song::Bus {
            lofi: 0.0,
            echo: 0.18,
            level: 0.8,
        },
        BARS as usize + 1,
        &TRACKS,
        |id| p.of(id).to_vec(),
    )
}

// ---------------------------------------------------------------- pulse

/// What the music is doing at a moment, for the pictures: envelopes, 1 on
/// an onset and decaying. `kick` the drums, `lead` the horn and the
/// strings' tunes, `drone` the sub and the choirs, `bell` the bells.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pulse {
    pub kick: f32,
    pub lead: f32,
    pub drone: f32,
    pub bell: f32,
}

struct Events {
    kick: Vec<f64>,
    lead: Vec<f64>,
    drone: Vec<f64>,
    bell: Vec<f64>,
}

fn events() -> &'static Events {
    static EVENTS: std::sync::OnceLock<Events> = std::sync::OnceLock::new();
    EVENTS.get_or_init(|| {
        let p = parts();
        let of = |ids: &[u64]| p.0.onsets_of(ids, BPM);
        Events {
            kick: of(&[TAPAN, TIMPANI]),
            lead: of(&[HORN, VIOLA, FIDDLE]),
            drone: of(&[SUB, CHOIR, DCHOIR]),
            bell: of(&[TBELL, VIBES]),
        }
    })
}

/// The pulse at `t` seconds into the song.
pub fn pulse(t: f64) -> Pulse {
    let e = events();
    Pulse {
        kick: envelope(&e.kick, t, 5.0),
        lead: envelope(&e.lead, t, 2.0),
        drone: envelope(&e.drone, t, 0.6),
        bell: envelope(&e.bell, t, 2.5),
    }
}

/// The score, as the engine plays it.
pub struct Music;

impl Score for Music {
    fn song(&self) -> Song {
        song()
    }

    fn bars(&self) -> f64 {
        BARS
    }

    /// The hall's dance (bars 40 to 44).
    fn groove(&self) -> (f64, f64) {
        (40.0, 44.0)
    }

    fn ride(&self, _beat: f64, _seq: &mut mixer::Seq) {}

    fn gain(&self, beat: f64) -> f32 {
        let bar = beat / 4.0;
        let fade_in = (beat / 1.0).clamp(0.0, 1.0);
        let fade_out = ((BARS - bar) / 2.0).clamp(0.0, 1.0);
        (fade_in * fade_out) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{SR, T, TEMPLATE_INSTRUMENTS, peak, render_slice, rms, silent_parts, tick};

    #[test]
    fn length_and_tempo() {
        let secs = engine::music::length(&Music);
        assert!((secs - BARS * BAR_SECONDS).abs() < 1e-9);
        assert!((180.0..=210.0).contains(&secs), "{secs}");
        assert_eq!(SCENE_BARS * 5.0, BARS);
    }

    /// The song builds: every track's instrument exists, every drum stroke
    /// is one its kit has, no template sounds.
    #[test]
    fn the_song_builds() {
        let s = song();
        assert_eq!(s.tracks.len(), TRACKS.len(), "every instrument exists");
        assert!((s.bpm - BPM).abs() < 1e-6);
        for (inst, word) in [("tapan", "boom"), ("bodhran", "boom"), ("bodhran", "tap"), ("bodhran", "rim")] {
            assert!(stroke(inst, word).is_some(), "{inst} {word}");
        }
        for (_, _, inst, ..) in TRACKS {
            assert!(!TEMPLATE_INSTRUMENTS.contains(&inst), "{inst}");
        }
        for (id, ..) in TRACKS {
            let notes = parts().of(id);
            assert!(!notes.is_empty(), "track {id} plays");
            assert!(notes.windows(2).all(|w| w[0].at <= w[1].at), "sorted");
            assert!(notes.iter().all(|n| n.at < tick(BARS * 4.0)), "inside the song");
            assert!(notes.iter().all(|n| (0.0..=1.0).contains(&n.loud)));
        }
        assert_eq!(song().tracks.len(), song().tracks.len());
    }

    /// Dorian before Ragnarök, Aeolian in it.
    #[test]
    fn the_modes() {
        let tonal = [HORN, CELLO, VIOLA, FIDDLE, CHOIR, DCHOIR, TBELL, VIBES];
        let check = |a: f64, b: f64, set: &[i32]| {
            let c = parts().0.classes(&tonal, tick(a * 4.0), tick(b * 4.0));
            assert!(!c.is_empty());
            for k in c {
                assert!(set.contains(&k), "bars {a}-{b}: pitch class {k}");
            }
        };
        check(0.0, 48.0, &[2, 4, 5, 7, 9, 11, 0]);
        check(48.0, BARS, &[2, 4, 5, 7, 9, 10, 0]);
    }

    /// Each part, soloed where the score first has it play, is heard.
    #[test]
    fn every_part_sounds() {
        let s = song();
        let quiet = silent_parts(
            &s,
            TRACKS.iter().map(|&(id, ..)| {
                (id, parts().of(id).first().map(|n| f64::from(n.at) / f64::from(T) - 0.02))
            }),
            2.0,
            0.001,
            rms,
        );
        assert!(quiet.is_empty(), "silent parts: {quiet:?}");
    }

    /// The whole song below clipping; the hall louder than the wayfinder's
    /// opening.
    #[test]
    fn whole_song_levels() {
        let secs = BARS * BAR_SECONDS;
        let buf = render_slice(&Music, 0.0, secs);
        let at = |s: f64| ((s * f64::from(SR)) as usize * 2).min(buf.len());
        let slice = |a: f64, b: f64| buf.get(at(a)..at(b)).unwrap_or(&[]);
        let pk = peak(&buf);
        assert!(pk < 0.98 && pk > 0.05, "peak {pk}");
        assert!(buf.iter().all(|x| x.is_finite()));
        let open = rms(slice(0.0, 3.0 * BAR_SECONDS));
        let hall = rms(slice(40.0 * BAR_SECONDS, 46.0 * BAR_SECONDS));
        println!("open {open:.4} hall {hall:.4} peak {pk:.3}");
        assert!(hall > open, "the hall {hall} over the opening {open}");
    }
}
