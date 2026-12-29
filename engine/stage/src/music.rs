//! Playing a demo's score on the audio engine. A [`Score`] gives a [`Sheet`]: its
//! players, their notes, and how their levels are ridden. [`Pump`] is the engine with
//! that sheet's song in it, the master's gain, and twelve frequency bands measured for
//! the pictures; [`Player`] plays it on the sound card. Then WAV export, and the small
//! helpers every score is written with.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use synth::mixer::{Host, Reader, Refusal, Render as Engine};
use synth::sheet::{self, Note, Seat, Sheet, Sound, TICKS};
use synth::song::{EngineFrame, Song, SongFrame, Turn};

pub const BANDS: usize = 12;
/// Band levels, roughly 0..1, from 40 Hz to 12 kHz.
pub type Levels = [f32; BANDS];
pub const SR: f32 = 44_100.0;
/// Ticks per beat, a bar of four beats, a sixteenth.
pub const T: u32 = TICKS;
pub const BAR: u32 = 4 * T;
pub const S16: u32 = T / 4;

/// A demo's soundtrack.
pub trait Score: Sync {
    /// What is played (its tempo is the sheet's `bpm`).
    fn sheet(&self) -> Sheet;
    /// Its length in bars of four beats.
    fn bars(&self) -> f64;
    /// The bars the explore mode loops between.
    fn groove(&self) -> (f64, f64);
    /// The master's gain at `beat` (breaths, fades).
    fn gain(&self, _beat: f64) -> f32 {
        1.0
    }
    /// What is played from now on, at `beat`, where that has changed since it was last
    /// asked: a score that follows the world. Asked once a frame; what goes on sounding
    /// is not struck again.
    fn news(&self, _beat: f64) -> Option<Sheet> {
        None
    }
    /// Its tempo map: the clock the pictures read.
    fn tempo(&self) -> crate::clock::TempoMap {
        crate::clock::TempoMap::steady(f64::from(self.sheet().bpm))
    }
}

/// Silent score of fixed tempo and bar length for non-musical tours.
pub struct Silent {
    pub bpm: f32,
    pub bars: f64,
}

impl Score for Silent {
    fn sheet(&self) -> Sheet {
        Sheet {
            bpm: self.bpm,
            level: 0.0,
            tape: 0.0,
            groups: Vec::new(),
            players: Vec::new(),
        }
    }
    fn bars(&self) -> f64 {
        self.bars
    }
    fn groove(&self) -> (f64, f64) {
        (0.0, self.bars)
    }
}

/// Seconds of a bar at `bpm`.
pub fn bar_seconds(bpm: f32) -> f64 {
    240.0 / f64::from(bpm)
}

/// The length of `score` in seconds.
pub fn length(score: &dyn Score) -> f64 {
    score.bars() * bar_seconds(score.sheet().bpm)
}

// ---------------------------------------------------------------- sections

/// Bars `from..to` of `score`, played from bar `at` of a [`Sections`]
/// score, at its level `gain`.
#[derive(Clone, Copy)]
pub struct Section {
    pub score: &'static dyn Score,
    pub from: f64,
    pub to: f64,
    pub at: f64,
    pub gain: f32,
}

impl Section {
    fn end(&self) -> f64 {
        self.at + (self.to - self.from)
    }
}

/// A score built from sections of others, laid end to end on one tempo
/// map: a mixed timeline (JOURNEY) follows its layers musically, each
/// layer's own music under it, every section at the common tempo (`bpm`)
/// and ridden as its own score is. Sections fade over
/// `blend` bars at the joins, and the whole fades out over its last bar.
pub struct Sections {
    pub bpm: f32,
    pub parts: &'static [Section],
    pub blend: f64,
    pub groove: (f64, f64),
}

impl Sections {
    /// The section playing at `beat`, and the beat in its own score.
    fn at(&self, beat: f64) -> Option<(&Section, f64)> {
        let bar = beat / 4.0;
        self.parts
            .iter()
            .rev()
            .find(|p| bar >= p.at)
            .map(|p| (p, (bar - p.at + p.from) * 4.0))
    }
}

impl Score for Sections {
    fn sheet(&self) -> Sheet {
        let ticks = |bars: f64| (bars * f64::from(BAR)) as u32;
        let mut out: Option<Sheet> = None;
        let mut players = Vec::new();
        for p in self.parts {
            let mut src = p.score.sheet();
            let (from, to, at) = (ticks(p.from), ticks(p.to), ticks(p.at));
            for mut player in std::mem::take(&mut src.players) {
                player.notes.retain(|n| (from..to).contains(&n.at));
                if player.notes.is_empty() {
                    continue;
                }
                for n in &mut player.notes {
                    n.len = n.len.min(to - n.at);
                    n.at = n.at - from + at;
                    n.loud *= p.gain;
                }
                player.ride = sheet::cut(&player.ride, from, to)
                    .into_iter()
                    .map(|(t, by)| (t - from + at, by))
                    .collect();
                // (Two sections' players are never the same one.)
                player.id = players.len() as u64 + 1;
                players.push(player);
            }
            out.get_or_insert(src);
        }
        let mut out = out.unwrap_or_else(|| {
            Silent {
                bpm: self.bpm,
                bars: 0.0,
            }
            .sheet()
        });
        out.bpm = self.bpm;
        out.players = players;
        out
    }

    fn bars(&self) -> f64 {
        self.parts.iter().map(Section::end).fold(0.0, f64::max)
    }

    fn groove(&self) -> (f64, f64) {
        self.groove
    }

    fn gain(&self, beat: f64) -> f32 {
        let bar = beat / 4.0;
        let Some((p, own)) = self.at(beat) else {
            return 0.0;
        };
        let blend = self.blend.max(1e-3);
        let edge = ((bar - p.at) / blend)
            .min((p.end() - bar) / blend)
            .clamp(0.0, 1.0);
        let next = self
            .parts
            .iter()
            .any(|q| q.at >= p.end() - 1e-6 && q.at < p.end() + 1e-6);
        let fade_out = if next {
            edge.max(0.5)
        } else {
            ((self.bars() - bar) / 1.0).clamp(0.0, 1.0)
        };
        let fade_in = if p.at <= 1e-6 { 1.0 } else { edge.max(0.5) };
        p.score.gain(own) * (fade_in.min(fade_out)) as f32
    }

    fn tempo(&self) -> crate::clock::TempoMap {
        crate::clock::TempoMap::steady(f64::from(self.bpm))
    }
}

// ---------------------------------------------------------------- notes

/// A loudness wobble of 0.9..1 that is the same every run for (a, b).
pub fn humanize(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    0.9 + 0.1 * (x as f32 / u32::MAX as f32)
}

/// A pitched note at tick `at` lasting `len` ticks.
pub fn pitch(at: u32, len: u32, midi: i32, loud: f32) -> Note {
    Note {
        at,
        len,
        sound: Sound::Pitch(midi as f32),
        loud: loud.clamp(0.0, 1.0),
    }
}

/// A drum hit of a kit's drum `word` ("k", "s", "h", ...) at tick `at`, humanized.
pub fn hit(at: u32, word: &'static str, loud: f32) -> Note {
    Note {
        at,
        len: S16,
        sound: Sound::Stroke(word),
        loud: (loud * humanize(at, word.len() as u32)).clamp(0.0, 1.0),
    }
}

/// Seconds at tick `ticks` of a song at `bpm`.
pub fn seconds(ticks: u32, bpm: f32) -> f64 {
    f64::from(ticks) / f64::from(T) * 60.0 / f64::from(bpm)
}

/// When `notes` start, in seconds, sorted, each moment once.
pub fn onsets(notes: &[Note], bpm: f32) -> Vec<f64> {
    let mut v: Vec<f64> = notes.iter().map(|n| seconds(n.at, bpm)).collect();
    v.sort_by(f64::total_cmp);
    v.dedup();
    v
}

/// Seconds since the last moment of `list` (sorted) at or before `t`.
pub fn since(list: &[f64], t: f64) -> Option<f64> {
    let i = list.partition_point(|&x| x <= t);
    i.checked_sub(1).and_then(|j| list.get(j)).map(|&x| t - x)
}

/// An envelope that is 1 at each moment of `list` and decays at `rate`.
pub fn envelope(list: &[f64], t: f64, rate: f64) -> f32 {
    since(list, t)
        .map(|a| (-a * rate).exp() as f32)
        .unwrap_or(0.0)
}

// ---------------------------------------------------------------- what the music is doing

/// What a score is doing at a moment, for the pictures to move on. Of each group of
/// notes `Events` keeps when they start (seconds, sorted) and `pulse(t)` gives how
/// strong they are: 1 as one starts, falling at the group's rate a second.
///
/// ```ignore
/// engine::follow! {
///     once
///     pub struct Pulse {
///         kick: 7.0 = of(&[HEART, TIMPANI]),
///     }
///     given { let of = |ids: &[u64]| parts().onsets_of(ids, BPM); }
///     // What is kept besides, for whoever asks `events()`:
///     keeping { heart: Vec<f64> = of(&[HEART]), }
///     // What a pulse says that is no such envelope:
///     and |t, e| { breath: bool = t > 10.0, }
/// }
/// ```
///
/// With `once` the lists are made the first time they are asked for; a score that is
/// written anew says itself what its `events()` are.
#[macro_export]
macro_rules! follow {
    (once $($all:tt)*) => {
        $crate::follow! { $($all)* }

        fn events() -> &'static Events {
            static EVENTS: std::sync::OnceLock<Events> = std::sync::OnceLock::new();
            EVENTS.get_or_init(Events::listen)
        }
    };
    (
        $(#[$doc:meta])*
        pub struct Pulse {
            $($(#[$says:meta])* $name:ident: $rate:literal = $list:expr,)+
        }
        given { $($given:tt)* }
        $(keeping { $($kept:ident: $kept_as:ty = $keeps:expr,)+ })?
        $(and |$t:ident, $e:ident| { $($(#[$tells:meta])* $own:ident: $own_as:ty = $is:expr,)+ })?
    ) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Default, Debug)]
        pub struct Pulse {
            $($(#[$says])* pub $name: f32,)+
            $($($(#[$tells])* pub $own: $own_as,)+)?
        }

        struct Events {
            $($name: Vec<f64>,)+
            $($($kept: $kept_as,)+)?
        }

        impl Events {
            fn listen() -> Events {
                $($given)*
                Events {
                    $($name: $list,)+
                    $($($kept: $keeps,)+)?
                }
            }
        }

        /// What the music is doing `t` seconds in.
        pub fn pulse(t: f64) -> Pulse {
            let events = events();
            $(let ($t, $e) = (t, &events);)?
            Pulse {
                $($name: $crate::music::envelope(&events.$name, t, $rate),)+
                $($($own: $is,)+)?
            }
        }
    };
}

/// Ticks at `beats` beats (or seconds at 60 BPM).
pub fn tick(beats: f64) -> u32 {
    (beats.max(0.0) * f64::from(T)).round() as u32
}

/// Element `k` of `table`, wrapping modulo its length.
pub fn pick<X: Copy>(table: &[X], k: usize) -> Option<X> {
    table.get(k % table.len().max(1)).copied()
}

/// The players of `sheet` in `ridden` (id, ducked, swelled) ridden to bar `bars` by the
/// duck and the swell that `at` gives at each beat.
pub fn ride_seats(
    sheet: &mut Sheet,
    ridden: &[(u64, bool, bool)],
    bars: f64,
    at: impl Fn(f64) -> (f32, f32),
) {
    for (ducks, swells) in [(true, false), (false, true), (true, true)] {
        let mine = ridden.iter().filter(|r| (r.1, r.2) == (ducks, swells));
        let ids: Vec<u64> = mine.map(|r| r.0).collect();
        sheet.ride(&ids, bars * 4.0, |beat| {
            let (duck, swell) = at(beat);
            (if ducks { duck } else { 1.0 }) * (if swells { swell } else { 1.0 })
        });
    }
}

/// Notes keyed by track id, for building a score across parts.
#[derive(Clone, Default)]
pub struct Parts {
    notes: BTreeMap<u64, Vec<Note>>,
}

impl Parts {
    pub fn push(&mut self, id: u64, note: Note) {
        self.notes.entry(id).or_default().push(note);
    }

    /// A pitched note at `at` beats lasting `len` beats.
    pub fn tone(&mut self, id: u64, at: f64, len: f64, midi: f32, loud: f32) {
        self.push(
            id,
            Note {
                at: tick(at),
                len: tick(len).max(1),
                sound: Sound::Pitch(midi),
                loud: loud.clamp(0.0, 1.0),
            },
        );
    }

    /// A pitched note at `at` beats lasting `len` beats, humanized by `(tick(at), id)`.
    pub fn tone_human(&mut self, id: u64, at: f64, len: f64, midi: f32, loud: f32) {
        let t = tick(at);
        self.push(
            id,
            Note {
                at: t,
                len: tick(len).max(1),
                sound: Sound::Pitch(midi),
                loud: (loud * humanize(t, id as u32)).clamp(0.0, 1.0),
            },
        );
    }

    /// A drum stroke at `at` beats lasting `len` beats, humanized by `(tick(at), id)`.
    pub fn hit(&mut self, id: u64, at: f64, len: f64, sound: Sound, loud: f32) {
        let t = tick(at);
        self.push(
            id,
            Note {
                at: t,
                len: tick(len),
                sound,
                loud: (loud * humanize(t, id as u32)).clamp(0.0, 1.0),
            },
        );
    }

    pub fn of(&self, id: u64) -> &[Note] {
        self.notes.get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn values_mut(&mut self) -> std::collections::btree_map::ValuesMut<'_, u64, Vec<Note>> {
        self.notes.values_mut()
    }

    pub fn iter_mut(&mut self) -> std::collections::btree_map::IterMut<'_, u64, Vec<Note>> {
        self.notes.iter_mut()
    }

    /// Sorts every track's notes by onset tick.
    pub fn sort(&mut self) {
        for part in self.notes.values_mut() {
            part.sort_by_key(|n| n.at);
        }
    }

    /// Player `with` plays all that `id` does, `up` semitones over it.
    pub fn share(&mut self, id: u64, with: u64, up: f32) {
        let mut notes = self.of(id).to_vec();
        for n in &mut notes {
            if let Sound::Pitch(midi) = &mut n.sound {
                *midi += up;
            }
        }
        self.notes.insert(with, notes);
    }

    /// Sorted, deduplicated onset times in seconds across `ids` at `bpm`.
    pub fn onsets_of(&self, ids: &[u64], bpm: f32) -> Vec<f64> {
        let mut v: Vec<f64> = ids
            .iter()
            .flat_map(|&id| self.of(id).iter().map(|n| seconds(n.at, bpm)))
            .collect();
        v.sort_by(f64::total_cmp);
        v.dedup();
        v
    }

    /// Pitch classes (`0..12`) of notes on `ids` starting in `[a_tick, b_tick)`.
    pub fn classes(&self, ids: &[u64], a_tick: u32, b_tick: u32) -> Vec<i32> {
        ids.iter()
            .flat_map(|&id| self.of(id).iter())
            .filter(|n| n.at >= a_tick && n.at < b_tick)
            .filter_map(|n| match n.sound {
                Sound::Pitch(m) => Some((m.round() as i32).rem_euclid(12)),
                _ => None,
            })
            .collect()
    }
}

/// Rows that are the older demos' common sound, which a newer one keeps off.
const TEMPLATE_INSTRUMENTS: [&str; 7] = [
    "pluck",
    "saw lead",
    "tight kit",
    "kit",
    "darkpad",
    "air pads",
    "subbass",
];

/// A seat that keeps a template row all the same: (demo, seat, row, why).
type Kept = (&'static str, &'static str, &'static str, &'static str);

/// The seats the listener would not give up. They can only become fewer: one whose seat
/// has another row by now breaks the law ([`off_template`]).
const KEPT: [Kept; 3] = [
    (
        "signal",
        "sub",
        "subbass",
        "heard four rounds, 2026-12-28: the others knock thinner or hollow",
    ),
    (
        "signal",
        "synth",
        "saw lead",
        "heard four rounds, 2026-12-28: the others are dark or pinched",
    ),
    (
        "voyagers",
        "synth",
        "saw lead",
        "heard four rounds, 2026-12-28: the others are uneven, hollow or dim on top",
    ),
];

/// Where `demo`'s `seats` break the law that a newer demo keeps off the template rows: a
/// seat on one that is not among [`KEPT`], and a kept one that is needed no more.
pub fn off_template(demo: &str, seats: &[Seat]) -> Vec<String> {
    breaches(demo, seats, &KEPT)
}

fn breaches(demo: &str, seats: &[Seat], kept: &[Kept]) -> Vec<String> {
    let kept: Vec<_> = kept.iter().filter(|k| k.0 == demo).collect();
    let on_one = seats
        .iter()
        .filter(|s| TEMPLATE_INSTRUMENTS.contains(&s.2))
        .filter(|s| !kept.iter().any(|k| (k.1, k.2) == (s.1, s.2)))
        .map(|s| format!("{demo}, {}: a template row, {}", s.1, s.2));
    let idle = kept
        .iter()
        .filter(|k| !seats.iter().any(|s| (s.1, s.2) == (k.1, k.2)))
        .map(|k| format!("{demo}, {}: no longer on {}, strike it from KEPT", k.1, k.2));
    on_one.chain(idle).collect()
}

/// Renders `score` (with its gain) from `from_seconds` for `duration_seconds`.
pub fn render_slice(
    score: &'static dyn Score,
    from_seconds: f64,
    duration_seconds: f64,
) -> Vec<f32> {
    match Pump::new(score, Arc::default()) {
        Ok(mut pump) => pump.slice(from_seconds, duration_seconds),
        Err(e) => {
            eprintln!("music: {e}");
            Vec::new()
        }
    }
}

/// Renders `sheet` from `seek_beats` for `duration_seconds`.
pub fn render_sheet(sheet: &Sheet, seek_beats: f64, duration_seconds: f64) -> Vec<f32> {
    let from = seek_beats * 60.0 / f64::from(sheet.bpm);
    match Pump::of(sheet, None, Arc::default()) {
        Ok(mut pump) => pump.slice(from, duration_seconds),
        Err(e) => {
            eprintln!("music: {e}");
            Vec::new()
        }
    }
}

/// Renders player `id` of `sheet` alone from `seek_beats` for `duration_seconds`.
pub fn solo_render(sheet: &Sheet, id: u64, seek_beats: f64, duration_seconds: f64) -> Vec<f32> {
    render_sheet(&sheet.only(id), seek_beats, duration_seconds)
}

/// Root-mean-square amplitude of a sample slice.
pub fn rms(buf: &[f32]) -> f32 {
    (buf.iter().map(|x| x * x).sum::<f32>() / buf.len().max(1) as f32).sqrt()
}

/// Peak absolute amplitude of a sample slice.
pub fn peak(buf: &[f32]) -> f32 {
    buf.iter().fold(0.0f32, |m, v| m.max(v.abs()))
}

/// Solos each `(id, seek_beats)` for `duration_seconds` and returns any part
/// missing a seek beat or measuring below `min_level`.
pub fn silent_parts(
    sheet: &Sheet,
    parts: impl IntoIterator<Item = (u64, Option<f64>)>,
    duration_seconds: f64,
    min_level: f32,
    mut measure: impl FnMut(&[f32]) -> f32,
) -> Vec<(u64, f32)> {
    let mut quiet = Vec::new();
    for (id, seek) in parts {
        let Some(beat) = seek else {
            quiet.push((id, 0.0));
            continue;
        };
        let buf = solo_render(sheet, id, beat, duration_seconds);
        let level = measure(&buf);
        if level < min_level {
            quiet.push((id, level));
        }
    }
    quiet
}

/// [`silent_parts`] of every player of `sheet`, each from just before their first note.
pub fn silent_players(
    sheet: &Sheet,
    duration_seconds: f64,
    min_level: f32,
    measure: impl FnMut(&[f32]) -> f32,
) -> Vec<(u64, f32)> {
    let first = |notes: &[Note]| notes.first().map(|n| f64::from(n.at) / f64::from(T) - 0.02);
    let parts = sheet.players.iter().map(|p| (p.id, first(&p.notes)));
    silent_parts(sheet, parts, duration_seconds, min_level, measure)
}

/// Renders `duration_seconds` of `score` from `seek_seconds` and returns its [`Spectrum`].
pub fn render_spectrum(
    score: &'static dyn Score,
    seek_seconds: f64,
    duration_seconds: f64,
) -> Spectrum {
    let spectrum = Arc::new(Spectrum::default());
    match Pump::new(score, spectrum.clone()) {
        Ok(mut pump) => drop(pump.slice(seek_seconds, duration_seconds)),
        Err(e) => eprintln!("music: {e}"),
    }
    Arc::into_inner(spectrum).unwrap_or_default()
}

// ---------------------------------------------------------------- analysis

/// Twelve band-pass filters (40 Hz .. 12 kHz) and their levels.
struct Bands {
    state: [(f32, f32); BANDS],
    /// Precomputed `(g, a1, a2)` per band where `a1 = 1 / (1 + g * (g + 1.4))`, `a2 = g * a1`.
    coef: [(f32, f32, f32); BANDS],
    energy: [f32; BANDS],
    frames: u32,
}

impl Bands {
    fn new() -> Bands {
        let mut coef = [(0.0, 0.0, 0.0); BANDS];
        for (i, c) in coef.iter_mut().enumerate() {
            let f = 40.0 * (12000.0f32 / 40.0).powf(i as f32 / (BANDS - 1) as f32);
            let g = (std::f32::consts::PI * f / SR).tan();
            let a1 = 1.0 / (1.0 + g * (g + 1.4));
            *c = (g, a1, g * a1);
        }
        Bands {
            state: [(0.0, 0.0); BANDS],
            coef,
            energy: [0.0; BANDS],
            frames: 0,
        }
    }

    fn feed(&mut self, x: f32) {
        for ((s, &(g, a1, a2)), e) in self
            .state
            .iter_mut()
            .zip(&self.coef)
            .zip(self.energy.iter_mut())
        {
            let v3 = x - s.1;
            let v1 = a1 * s.0 + a2 * v3;
            let v2 = s.1 + g * v1;
            s.0 = 2.0 * v1 - s.0;
            s.1 = 2.0 * v2 - s.1;
            *e += v1 * v1;
        }
        self.frames += 1;
    }

    /// The levels since the last take, roughly 0..1, and a fresh start.
    fn take(&mut self) -> Levels {
        let n = self.frames.max(1) as f32;
        let mut out = [0.0; BANDS];
        for (o, e) in out.iter_mut().zip(self.energy.iter_mut()) {
            *o = ((*e / n).sqrt() * 6.0).min(1.5);
            *e = 0.0;
        }
        self.frames = 0;
        out
    }
}

const SLOT_FRAMES: u64 = 512;
const SLOTS: usize = 1024;

/// Band levels by song position, written by the render thread a little
/// ahead of the speakers, read by the pictures at the time they show.
pub struct Spectrum {
    ring: Box<[[AtomicU32; BANDS]]>,
}

impl Default for Spectrum {
    fn default() -> Spectrum {
        Spectrum {
            ring: (0..SLOTS)
                .map(|_| std::array::from_fn(|_| AtomicU32::new(0)))
                .collect(),
        }
    }
}

impl Spectrum {
    fn put(&self, frame: u64, levels: &Levels) {
        let slot = (frame / SLOT_FRAMES) as usize % SLOTS;
        if let Some(row) = self.ring.get(slot) {
            for (a, l) in row.iter().zip(levels) {
                a.store(l.to_bits(), Ordering::Relaxed);
            }
        }
    }

    pub fn at(&self, seconds: f64) -> Levels {
        let slot = ((seconds.max(0.0) * f64::from(SR)) as u64 / SLOT_FRAMES) as usize % SLOTS;
        let mut out = [0.0; BANDS];
        if let Some(row) = self.ring.get(slot) {
            for (o, a) in out.iter_mut().zip(row) {
                *o = f32::from_bits(a.load(Ordering::Relaxed));
            }
        }
        out
    }
}

// ---------------------------------------------------------------- the mix

/// What the window's side and the music thread's side of a [`Pump`] both read.
struct Shared {
    /// Seconds of the song at the engine frame rendered last.
    page: Reader,
    /// Seconds between a note's start and its sound.
    late: f64,
    paused: AtomicBool,
}

impl Shared {
    /// Seconds of song that the last frame rendered sounds like, if any has been.
    fn seconds(&self) -> Option<f64> {
        let page = self.page.read()?;
        (page.plans > 0).then(|| page.song_frame as f64 / f64::from(SR) - self.late)
    }
}

/// The music thread's side: the engine, the master's gain over it, and the band meter.
pub struct Deck {
    engine: Engine,
    shared: Arc<Shared>,
    gain: Option<&'static dyn Score>,
    beats_per_sec: f64,
    /// How far open it is: a pause shuts it in ten milliseconds.
    open: f32,
    bands: Bands,
    spectrum: Arc<Spectrum>,
}

/// Frames rendered at one go: a gain is straight across them.
const STRETCH: usize = 128;

impl synth::play::Render for Deck {
    fn render(&mut self, out: &mut [f32]) {
        let shut = self.shared.paused.load(Ordering::Relaxed);
        let goal = if shut { 0.0 } else { 1.0 };
        for chunk in out.chunks_mut(2 * STRETCH) {
            if shut && self.open == 0.0 {
                chunk.fill(0.0);
                continue;
            }
            self.engine.pull(chunk, 2);
            let after = self.shared.seconds().unwrap_or(0.0).max(0.0);
            let frames = chunk.len() / 2;
            let before = (after - frames as f64 / f64::from(SR)).max(0.0);
            let gain = |t: f64| self.gain.map_or(1.0, |s| s.gain(t * self.beats_per_sec));
            let (g0, g1) = (gain(before), gain(after));
            let step = (g1 - g0) / frames.max(1) as f32;
            for (j, fr) in chunk.chunks_mut(2).enumerate() {
                self.open += (goal - self.open).clamp(-1.0 / 441.0, 1.0 / 441.0);
                let g = (g0 + step * j as f32) * self.open;
                for x in fr.iter_mut() {
                    *x *= g;
                }
                if let [l, r] = fr {
                    self.bands.feed(0.5 * (*l + *r));
                }
            }
            let slot = |t: f64| (t * f64::from(SR)) as u64 / SLOT_FRAMES;
            if slot(after) != slot(before) {
                let levels = self.bands.take();
                self.spectrum.put((before * f64::from(SR)) as u64, &levels);
            }
        }
    }
}

/// The engine with a sheet's song in it. What changes the song (a seek, a loop) is done
/// here, off the music thread, and handed to the [`Deck`] finished.
pub struct Pump {
    host: Host,
    song: Song,
    deck: Deck,
}

fn refused(e: Refusal) -> String {
    format!("the engine: {e:?}")
}

impl Pump {
    /// `score` from its start, its bands written into `spectrum`.
    pub fn new(score: &'static dyn Score, spectrum: Arc<Spectrum>) -> Result<Pump, String> {
        Pump::of(&score.sheet(), Some(score), spectrum)
    }

    /// `sheet` from its start, under the master's gain of `gain`.
    fn of(
        sheet: &Sheet,
        gain: Option<&'static dyn Score>,
        spectrum: Arc<Spectrum>,
    ) -> Result<Pump, String> {
        let song = sheet.song(SR as u32)?;
        let (host, engine) = sheet::start(&song, 0)?;
        let shared = Arc::new(Shared {
            page: host.reader(),
            late: song.latency() as f64 / f64::from(SR),
            paused: AtomicBool::new(false),
        });
        let deck = Deck {
            engine,
            shared,
            gain,
            beats_per_sec: f64::from(sheet.bpm) / 60.0,
            open: 1.0,
            bands: Bands::new(),
            spectrum,
        };
        Ok(Pump { host, song, deck })
    }

    /// Moves the song to `seconds`.
    pub fn seek_seconds(&mut self, seconds: f64) -> Result<(), String> {
        jump(&mut self.host, &self.song, seconds).map_err(refused)
    }

    /// `duration` seconds of it as heard from `from` seconds on.
    fn slice(&mut self, from: f64, duration: f64) -> Vec<f32> {
        if let Err(e) = self.seek_seconds(from) {
            eprintln!("music: {e}");
            return Vec::new();
        }
        let samples = |seconds: f64| (seconds * f64::from(SR)).round() as usize * 2;
        let late = samples(self.deck.shared.late);
        let mut buf = vec![0.0f32; late + samples(duration)];
        for chunk in buf.chunks_mut(4096) {
            synth::play::Render::render(&mut self.deck, chunk);
            self.host.drain();
        }
        buf.drain(..late);
        buf
    }
}

/// `song` at `seconds`, from the next frame the engine renders.
fn jump(host: &mut Host, song: &Song, seconds: f64) -> Result<(), Refusal> {
    let now = host.read().map_or(0, |r| r.frame);
    // (Two frames early: what starts just there is struck, however it was rounded.)
    let to = ((seconds.max(0.0) * f64::from(SR)) as u64).saturating_sub(2);
    host.seek_at(song, EngineFrame(now), SongFrame(to))
}

// ---------------------------------------------------------------- playback

/// What plays now: its deck on the music thread, and what changes its song.
struct Playing {
    deck: synth::play::Music<Deck>,
    shared: Arc<Shared>,
    host: Host,
    song: Song,
    score: Option<&'static dyn Score>,
    beats_per_sec: f64,
    /// The ticks it goes round between, if it does.
    round: Option<(u32, u32)>,
    /// Where it was sent and has not gone yet (a paused engine takes no more than a few
    /// jumps, and only the last is wanted).
    sent: Option<f64>,
}

impl Playing {
    /// `song` going round where this one does.
    fn rounded(&self, song: &Song) -> Result<Song, String> {
        let mut song = song.edit();
        match self.round {
            Some((from, to)) => song.looped(sheet::beat(from), sheet::beat(to), Turn::Hold),
            None => song.unloop(),
        }
        song.build().map_err(|e| format!("{e:?}"))
    }

    /// Goes round between two ticks, or no more.
    fn go_round(&mut self, round: Option<(u32, u32)>) {
        self.round = round;
        match self.rounded(&self.song) {
            Ok(song) => self.song = song,
            Err(e) => eprintln!("music: {e}"),
        }
    }

    /// Plays on from `sheet`, what sounds sounding on.
    fn change(&mut self, sheet: &Sheet) -> Result<(), String> {
        let song = self.rounded(&sheet.song(SR as u32)?)?;
        let now = self.host.read().map_or(0, |r| r.frame);
        self.host
            .continue_at(&song, EngineFrame(now))
            .map_err(refused)?;
        self.song = song;
        Ok(())
    }

    /// Goes where it was sent and takes in its score's news, unless it is paused.
    fn go(&mut self) {
        self.host.drain();
        if self.shared.paused.load(Ordering::Relaxed) {
            return;
        }
        if let Some(to) = self.sent {
            match jump(&mut self.host, &self.song, to) {
                Ok(()) => self.sent = None,
                // (Asked again with the next frame's.)
                Err(Refusal::Backpressure) => return,
                Err(e) => {
                    eprintln!("music: {}", refused(e));
                    self.sent = None;
                }
            }
        }
        let at = self.host.read().map_or(0, |r| r.song_frame) as f64 / f64::from(SR);
        if let Some(sheet) = self.score.and_then(|s| s.news(at * self.beats_per_sec))
            && let Err(e) = self.change(&sheet)
        {
            eprintln!("music: {e}");
        }
    }
}

/// The one music output of the program: a score plays on it, and a
/// screen that plays another swaps it in.
pub struct Player {
    out: synth::play::Out,
    music: Option<Playing>,
    spectrum: Arc<Spectrum>,
}

impl Player {
    /// The sound card (silent at real time with `mute`, with `GAMETA_MUTE`
    /// set, or when no device opens).
    pub fn new(mute: bool) -> Player {
        Player {
            out: if mute {
                synth::play::Out::silent()
            } else {
                synth::play::Out::start()
            },
            music: None,
            spectrum: Arc::new(Spectrum::default()),
        }
    }

    /// What the playing score's band levels are written into.
    pub fn spectrum(&self) -> Arc<Spectrum> {
        self.spectrum.clone()
    }

    /// Plays `pump` (made for [`Player::spectrum`]) instead of whatever
    /// played.
    pub fn play(&mut self, pump: Pump) {
        let Pump { host, song, deck } = pump;
        self.music = None;
        self.music = Some(Playing {
            shared: deck.shared.clone(),
            score: deck.gain,
            beats_per_sec: deck.beats_per_sec,
            deck: self.out.music(deck),
            host,
            song,
            round: None,
            sent: None,
        });
    }

    /// Silence.
    pub fn stop(&mut self) {
        self.music = None;
    }

    /// Seconds of song now coming out of the speakers, if known.
    pub fn seconds(&mut self) -> Option<f64> {
        let latency = self.out.latency().unwrap_or(0.0);
        let music = self.music.as_mut()?;
        music.go();
        // (Under the deck's lock, so the lag is that of the frame read.)
        let (at, lag) = {
            let _held = music.deck.lock()?;
            (music.shared.seconds()?, music.deck.lag().unwrap_or(0.0))
        };
        Some(music.sent.unwrap_or(at) - f64::from(lag + latency))
    }

    pub fn seek(&mut self, seconds: f64) {
        if let Some(music) = &mut self.music {
            music.sent = Some(seconds);
            music.go();
        }
    }

    /// Loop bars `from..to` from now on (the explore mode's groove).
    pub fn loop_bars(&mut self, from: f64, to: f64) {
        if let Some(music) = &mut self.music {
            let tick = |bars: f64| (bars * f64::from(BAR)).round() as u32;
            music.go_round(Some((tick(from), tick(to))));
            music.shared.paused.store(false, Ordering::Relaxed);
            music.sent = Some(from * 4.0 / music.beats_per_sec);
            music.go();
        }
    }

    /// No more loop, from the next [`Player::seek`] on.
    pub fn unloop(&mut self) {
        if let Some(music) = &mut self.music {
            music.go_round(None);
        }
    }

    pub fn pause(&mut self, paused: bool) {
        if let Some(music) = &mut self.music {
            music.shared.paused.store(paused, Ordering::Relaxed);
            music.go();
        }
    }
}

/// Band levels at `seconds`, rendered offline (for screenshots, which have
/// no audio device).
pub fn offline_levels(score: &'static dyn Score, seconds: f64) -> Levels {
    let mut pump = match Pump::new(score, Arc::default()) {
        Ok(pump) => pump,
        Err(e) => {
            eprintln!("music: {e}");
            return Levels::default();
        }
    };
    // (Three tenths to sound in, then the twentieth that is measured.)
    let heard = pump.slice(seconds - 0.3, 0.35);
    let mut bands = Bands::new();
    let measured = heard.len().saturating_sub((0.05 * SR) as usize * 2);
    for (i, f) in heard.chunks(2).enumerate() {
        if i * 2 == measured {
            bands.take();
        }
        if let [l, r] = f {
            bands.feed(0.5 * (*l + *r));
        }
    }
    bands.take()
}

/// Seconds the WAV runs on past the song, so its last notes ring out.
const WAV_TAIL: f64 = 4.0;

/// The whole soundtrack as the speakers hear it (the master's gain and the output's
/// curve), to a 44.1 kHz stereo WAV file.
pub fn write_wav(score: &'static dyn Score, path: &str) -> Result<(), String> {
    let mut pump = Pump::new(score, Arc::default())?;
    let mut samples = pump.slice(0.0, length(score) + WAV_TAIL);
    synth::play::soften(&mut samples);
    synth::play::wav::write(std::path::Path::new(path), &samples)
        .map_err(|e| format!("{path}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A template row is told, but in the very seat that keeps it; and a seat that keeps
    /// one it has no more is told too.
    #[test]
    fn a_template_row_is_kept_by_name_and_only_while_it_is_there() {
        let kept: [Kept; 1] = [("one", "sub", "subbass", "heard")];
        let seat = |name, row| (1, name, row, 0.0, 0.0, 0.5);
        let told = |demo, seats: &[Seat]| breaches(demo, seats, &kept).len();
        assert_eq!(
            told("one", &[seat("sub", "subbass"), seat("horn", "horn")]),
            0
        );
        assert_eq!(
            told("one", &[seat("sub", "subbass"), seat("bass", "subbass")]),
            1
        );
        assert_eq!(
            told("one", &[seat("sub", "subbass"), seat("harp", "pluck")]),
            1
        );
        assert_eq!(told("one", &[seat("sub", "sub")]), 1);
        assert_eq!(told("one", &[seat("sub", "saw lead")]), 2);
        assert_eq!(told("two", &[seat("sub", "subbass")]), 1);
        assert_eq!(told("two", &[seat("sub", "sub")]), 0);
    }

    /// One bar of kicks on gameta's kit, ducking nothing.
    struct Kicks;

    impl Score for Kicks {
        fn sheet(&self) -> Sheet {
            let bus = sheet::Bus {
                tape: 0.0,
                echo: 0.0,
                level: 1.0,
            };
            let seats = [(1, "kick", "tight kit", 0.0, 0.0, 0.8)];
            sheet::build_sheet(120.0, bus, &seats, |_| {
                (0..16).map(|i| hit(i * T, "k", 1.0)).collect()
            })
        }
        fn bars(&self) -> f64 {
            4.0
        }
        fn groove(&self) -> (f64, f64) {
            (0.0, 4.0)
        }
    }

    /// What the render thread renders reaches the pictures' analyser at
    /// the song time it belongs to.
    #[test]
    fn spectrum_follows_the_render() {
        let spectrum = render_spectrum(&Kicks, 2.0, 1.0);
        let levels = spectrum.at(2.5);
        assert!(levels.iter().any(|l| *l > 0.05), "levels {levels:?}");
        assert!(spectrum.at(7.0).iter().all(|l| *l == 0.0));
        assert!(offline_levels(&Kicks, 2.5).iter().any(|l| *l > 0.05));
    }

    /// Sent to just where a kick is struck, it is struck: at every beat, however its
    /// place falls between two frames.
    #[test]
    fn a_jump_onto_a_stroke_strikes_it() {
        let mut sheet = Kicks.sheet();
        sheet.bpm = 97.0;
        for beat in 0..16 {
            let first = render_sheet(&sheet, f64::from(beat), 0.05);
            assert!(peak(&first) > 0.05, "beat {beat}: {}", peak(&first));
        }
    }

    #[test]
    fn envelopes_decay_from_each_hit() {
        let list = onsets(
            &[
                pitch(T, 1, 60, 1.0),
                pitch(0, 1, 60, 1.0),
                pitch(T, 1, 62, 1.0),
            ],
            120.0,
        );
        assert_eq!(list, vec![0.0, 0.5]);
        assert_eq!(since(&list, 0.75), Some(0.25));
        assert_eq!(since(&[], 1.0), None);
        assert!((envelope(&list, 0.5, 7.0) - 1.0).abs() < 1e-6);
        assert!(envelope(&list, 0.9, 7.0) < 0.1);
        assert_eq!(length(&Kicks), 8.0);
    }
}
