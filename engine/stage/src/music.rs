//! Playing a demo's score on gameta's audio stack (`score`, `play`): the
//! [`Pump`] that rides the mix (kick ducking, swells,
//! the master's gain), measures twelve frequency bands for the pictures and
//! loops the explore mode's groove; the [`Player`] on the sound card; WAV
//! export; and the small helpers every score is written with.
//!
//! The mixer has no sidechain, so a score ducks its pads and basses on the
//! kick by riding their strip levels in [`Score::ride`].

use synth::score as song;
use synth::score::inst as instruments;
use synth::score::seq as mixer;
use synth::score::{Note, Song, Sound};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

pub const BANDS: usize = 12;
/// Band levels, roughly 0..1, from 40 Hz to 12 kHz.
pub type Levels = [f32; BANDS];
pub const SR: f32 = 44_100.0;
/// Ticks per beat, a bar of four beats, a sixteenth.
pub const T: u32 = 960;
pub const BAR: u32 = 4 * T;
pub const S16: u32 = T / 4;

/// A demo's soundtrack.
pub trait Score: Sync {
    /// The song (its tempo is the song's `bpm`).
    fn song(&self) -> Song;
    /// Its length in bars of four beats.
    fn bars(&self) -> f64;
    /// The bars the explore mode loops between.
    fn groove(&self) -> (f64, f64);
    /// Sets the strips' levels for the moment at `beat` (kick ducking,
    /// swells); called every 128 frames.
    fn ride(&self, beat: f64, seq: &mut mixer::Seq);
    /// The master's gain at `beat` (breaths, fades).
    fn gain(&self, _beat: f64) -> f32 {
        1.0
    }
    /// Its tempo map: the clock the pictures read.
    fn tempo(&self) -> crate::clock::TempoMap {
        crate::clock::TempoMap::steady(f64::from(self.song().bpm))
    }
}

/// Silent score of fixed tempo and bar length for non-musical tours.
pub struct Silent {
    pub bpm: f32,
    pub bars: f64,
}

impl Score for Silent {
    fn song(&self) -> Song {
        Song {
            bpm: self.bpm,
            ..Song::default()
        }
    }
    fn bars(&self) -> f64 {
        self.bars
    }
    fn groove(&self) -> (f64, f64) {
        (0.0, self.bars)
    }
    fn ride(&self, _: f64, _: &mut mixer::Seq) {}
}

/// Seconds of a bar at `bpm`.
pub fn bar_seconds(bpm: f32) -> f64 {
    240.0 / f64::from(bpm)
}

/// The length of `score` in seconds.
pub fn length(score: &dyn Score) -> f64 {
    score.bars() * bar_seconds(score.song().bpm)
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
/// and riding its strips as its own score does. Sections fade over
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
    fn song(&self) -> Song {
        let bar_ticks = song::BAR * song::TICKS;
        let mut out: Option<Song> = None;
        let mut tracks = Vec::new();
        for p in self.parts {
            let mut src = p.score.song();
            let src_tracks = std::mem::take(&mut src.tracks);
            if out.is_none() {
                out = Some(src);
            }
            let (from, to) = (
                (p.from * f64::from(bar_ticks)) as u32,
                (p.to * f64::from(bar_ticks)) as u32,
            );
            let shift = (p.at * f64::from(bar_ticks)) as i64 - i64::from(from);
            for mut track in src_tracks {
                let mut notes: Vec<Note> = Vec::new();
                for c in &track.clips {
                    let start = c.at * bar_ticks;
                    for n in c.notes.iter() {
                        let at = start + n.at;
                        if at >= from && at < to {
                            let moved = i64::from(at) + shift;
                            notes.push(Note {
                                at: u32::try_from(moved).unwrap_or(0),
                                len: n.len.min(to - at),
                                loud: n.loud * p.gain,
                                ..*n
                            });
                        }
                    }
                }
                if notes.is_empty() {
                    continue;
                }
                notes.sort_by_key(|n| n.at);
                let first_bar = notes.first().map(|n| n.at / bar_ticks).unwrap_or(0);
                let last_bar = notes
                    .iter()
                    .map(|n| (n.at + n.len) / bar_ticks + 1)
                    .max()
                    .unwrap_or(first_bar + 1);
                for n in &mut notes {
                    n.at -= first_bar * bar_ticks;
                }
                track.clips = vec![song::Clip {
                    at: first_bar,
                    bars: last_bar - first_bar,
                    notes: notes.into(),
                    frozen: true,
                }];
                tracks.push(track);
            }
        }
        let mut out = out.unwrap_or_default();
        out.bpm = self.bpm;
        out.tracks = tracks;
        out.chords = vec![0; self.bars().ceil() as usize];
        out
    }

    fn bars(&self) -> f64 {
        self.parts.iter().map(Section::end).fold(0.0, f64::max)
    }

    fn groove(&self) -> (f64, f64) {
        self.groove
    }

    fn ride(&self, beat: f64, seq: &mut mixer::Seq) {
        if let Some((p, own)) = self.at(beat) {
            p.score.ride(own, seq);
        }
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

/// A drum hit of gameta's drum `word` ("k", "s", "h", ...) at tick `at`,
/// humanized; `None` for a word the kits don't have.
pub fn hit(at: u32, word: &str, loud: f32) -> Option<Note> {
    instruments::drum(word).map(|sound| Note {
        at,
        len: S16,
        sound,
        loud: (loud * humanize(at, word.len() as u32)).clamp(0.0, 1.0),
    })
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

/// A named drum stroke from an instrument's kit.
pub fn stroke(inst: &str, word: &str) -> Option<Sound> {
    instruments::Instrument::named(inst)?
        .drum(word)
        .map(Sound::Drum)
}

/// Element `k` of `table`, wrapping modulo its length.
pub fn pick<X: Copy>(table: &[X], k: usize) -> Option<X> {
    table.get(k % table.len().max(1)).copied()
}

/// Mix specification for one track: `(id, name, instrument, pan, room, level, mono)`.
pub type TrackSpec = (u64, &'static str, &'static str, f32, f32, f32, bool);

/// Builds a configured [`song::Track`] from its mix specification and notes.
pub fn make_track(
    (id, name, inst, pan, room, level, mono): TrackSpec,
    notes: Vec<Note>,
) -> Option<song::Track> {
    let Some(instrument) = instruments::Instrument::named(inst) else {
        eprintln!("music: no instrument {inst}");
        return None;
    };
    let mut t = song::Track::new(id, name, instrument);
    t.pan = pan;
    t.room = room;
    t.mono = mono;
    t.strip.level = level;
    t.set_notes(notes);
    Some(t)
}

/// Builds a [`Song`] from track specs, per-id note lookup, tempo, bus and bar count.
pub fn build_song(
    bpm: f32,
    bus: song::Bus,
    bars: usize,
    specs: &[TrackSpec],
    mut notes_for: impl FnMut(u64) -> Vec<Note>,
) -> Song {
    let tracks = specs
        .iter()
        .filter_map(|&spec| make_track(spec, notes_for(spec.0)))
        .collect();
    Song {
        bpm,
        bus,
        chords: vec![0; bars],
        tracks,
        ..Song::default()
    }
}

/// Applies kick `duck` and build `swell` multipliers to a table of ridden strips.
pub fn ride_strips(
    seq: &mut mixer::Seq,
    ridden: &[(u64, f32, bool, bool)],
    duck: f32,
    swell: f32,
) {
    for &(id, level, ducks, swells) in ridden {
        if let Some(st) = seq.strip(id) {
            st.level = level * if ducks { duck } else { 1.0 } * if swells { swell } else { 1.0 };
        }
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
    pub fn hit(&mut self, id: u64, at: f64, len: f64, sound: Option<Sound>, loud: f32) {
        if let Some(sound) = sound {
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

/// Older demos' template synth/kit instrument names.
pub const TEMPLATE_INSTRUMENTS: [&str; 7] = [
    "saw pluck",
    "saw lead",
    "tight kit",
    "storm kit",
    "dark pads",
    "air pads",
    "808 bass",
];

/// Renders `score` (with ride and gain) from `from_seconds` for `duration_seconds`.
pub fn render_slice(score: &'static dyn Score, from_seconds: f64, duration_seconds: f64) -> Vec<f32> {
    let mut pump = Pump::new(score, Arc::new(Spectrum::default()));
    pump.seek_seconds(from_seconds);
    let mut buf = vec![0.0f32; (duration_seconds * f64::from(SR)) as usize * 2];
    synth::play::Render::render(&mut pump, &mut buf);
    buf
}

/// Renders track `id` of `song` soloed from `seek_beats` for `duration_seconds`.
pub fn solo_render(song: &Song, id: u64, seek_beats: f64, duration_seconds: f64) -> Vec<f32> {
    let mut seq = mixer::Seq::of(song);
    seq.warm();
    for tr in &mut seq.tracks {
        tr.strip.mute = tr.id != id;
    }
    seq.seek(seek_beats);
    let mut buf = vec![0.0f32; (duration_seconds * f64::from(SR)) as usize * 2];
    synth::play::Render::render(&mut seq, &mut buf);
    buf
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
    song: &Song,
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
        let buf = solo_render(song, id, beat, duration_seconds);
        let level = measure(&buf);
        if level < min_level {
            quiet.push((id, level));
        }
    }
    quiet
}

/// Renders `duration_seconds` of `score` from `seek_seconds` and returns its [`Spectrum`].
pub fn render_spectrum(
    score: &'static dyn Score,
    seek_seconds: f64,
    duration_seconds: f64,
) -> Spectrum {
    let spectrum = Arc::new(Spectrum::default());
    let mut pump = Pump::new(score, spectrum.clone());
    pump.seek_seconds(seek_seconds);
    let mut buf = [0.0f32; 512];
    let mut rem = (duration_seconds * f64::from(SR)) as usize * 2;
    while rem > 0 {
        let k = rem.min(buf.len());
        if let Some(slice) = buf.get_mut(..k) {
            slice.fill(0.0);
            synth::play::Render::render(&mut pump, slice);
        }
        rem -= k;
    }
    drop(pump);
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

    fn reset(&mut self) {
        self.state = [(0.0, 0.0); BANDS];
        self.energy = [0.0; BANDS];
        self.frames = 0;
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

/// The sequencer, ridden by its score, plus the band meter.
pub struct Pump {
    score: &'static dyn Score,
    seq: mixer::Seq,
    bpm: f32,
    frames_per_beat: f64,
    beats_per_sec: f64,
    /// Beats to loop between, in the explore mode.
    looped: Option<(f64, f64)>,
    bands: Bands,
    spectrum: Arc<Spectrum>,
}

impl Pump {
    pub fn new(score: &'static dyn Score, spectrum: Arc<Spectrum>) -> Pump {
        let song = score.song();
        let mut seq = mixer::Seq::of(&song);
        seq.looping = false;
        seq.warm();
        let bpm = f64::from(song.bpm);
        Pump {
            score,
            seq,
            bpm: song.bpm,
            frames_per_beat: 60.0 / bpm * f64::from(SR),
            beats_per_sec: bpm / 60.0,
            looped: None,
            bands: Bands::new(),
            spectrum,
        }
    }

    fn frame(&self) -> u64 {
        (self.seq.beat * self.frames_per_beat).max(0.0) as u64
    }

    /// Moves the song to `seconds`.
    pub fn seek_seconds(&mut self, seconds: f64) {
        self.seq.seek(seconds.max(0.0) * self.beats_per_sec);
    }
}

impl synth::play::Render for Pump {
    fn render(&mut self, out: &mut [f32]) {
        for chunk in out.chunks_mut(128) {
            if let Some((a, b)) = self.looped
                && self.seq.beat >= b
            {
                self.seq.seek(a);
            }
            self.score.ride(self.seq.beat, &mut self.seq);
            let g0 = self.score.gain(self.seq.beat);
            let before = self.frame();
            synth::play::Render::render(&mut self.seq, chunk);
            let g1 = self.score.gain(self.seq.beat);
            let step = (g1 - g0) / (chunk.len() / 2).max(1) as f32;
            for (j, fr) in chunk.chunks_mut(2).enumerate() {
                let g = g0 + step * j as f32;
                for x in fr.iter_mut() {
                    *x *= g;
                }
                if let [l, r] = fr {
                    self.bands.feed(0.5 * (*l + *r));
                }
            }
            if self.frame() / SLOT_FRAMES != before / SLOT_FRAMES {
                let levels = self.bands.take();
                self.spectrum.put(before, &levels);
            }
        }
    }
}

// ---------------------------------------------------------------- playback

/// The one music output of the program: a score plays on it, and a
/// screen that plays another swaps it in.
pub struct Player {
    out: synth::play::Out,
    music: Option<(synth::play::Music<Pump>, f32)>,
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
        let bpm = pump.bpm;
        self.music = None;
        self.music = Some((self.out.music(pump), bpm));
    }

    /// Plays `score` from `start_at` seconds.
    pub fn start(&mut self, score: &'static dyn Score, start_at: f64) {
        let mut pump = Pump::new(score, self.spectrum());
        pump.seek_seconds(start_at);
        self.play(pump);
    }

    /// Silence.
    pub fn stop(&mut self) {
        self.music = None;
    }

    /// Seconds of song now coming out of the speakers, if known.
    pub fn seconds(&self) -> Option<f64> {
        let (music, bpm) = self.music.as_ref()?;
        let beat = music.try_with(|p| p.seq.beat)?;
        let behind = music.lag().unwrap_or(0.0) + self.out.latency().unwrap_or(0.0);
        Some(beat * 60.0 / f64::from(*bpm) - f64::from(behind))
    }

    fn with(&self, f: impl FnOnce(&mut Pump)) {
        if let Some((music, _)) = &self.music {
            music.with(f);
        }
    }

    pub fn seek(&self, seconds: f64) {
        self.with(move |p| p.seek_seconds(seconds));
    }

    /// Loop bars `from..to` from now on (the explore mode's groove).
    pub fn loop_bars(&self, from: f64, to: f64) {
        self.with(move |p| {
            p.looped = Some((from * 4.0, to * 4.0));
            p.seq.seek(from * 4.0);
            p.seq.playing = true;
        });
    }

    pub fn unloop(&self) {
        self.with(|p| p.looped = None);
    }

    pub fn pause(&self, paused: bool) {
        self.with(move |p| p.seq.playing = !paused);
    }
}

/// Band levels at `seconds`, rendered offline (for screenshots, which have
/// no audio device).
pub fn offline_levels(score: &'static dyn Score, seconds: f64) -> Levels {
    let mut pump = Pump::new(score, Arc::new(Spectrum::default()));
    pump.seek_seconds(seconds - 0.3);
    let mut buf = [0.0f32; 512];
    for mut rem in [(0.3 * SR) as usize * 2, (0.05 * SR) as usize * 2] {
        pump.bands.reset();
        while rem > 0 {
            let k = rem.min(buf.len());
            if let Some(slice) = buf.get_mut(..k) {
                slice.fill(0.0);
                synth::play::Render::render(&mut pump, slice);
            }
            rem -= k;
        }
    }
    pump.bands.take()
}

/// Seconds the WAV runs on past the song, so its last notes ring out.
const WAV_TAIL: f64 = 4.0;

/// The whole soundtrack as the speakers hear it (the ride, the master's
/// gain and the output's curve), to a 44.1 kHz stereo WAV file.
pub fn write_wav(score: &'static dyn Score, path: &str) -> Result<(), String> {
    let mut pump = Pump::new(score, Arc::new(Spectrum::default()));
    let frames = ((length(score) + WAV_TAIL) * f64::from(SR)) as usize;
    let mut samples = vec![0.0f32; frames * 2];
    for chunk in samples.chunks_mut(4096) {
        synth::play::Render::render(&mut pump, chunk);
        for x in chunk.iter_mut() {
            *x = synth::play::soft(*x);
        }
    }
    synth::play::wav::write(std::path::Path::new(path), &samples).map_err(|e| format!("{path}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use synth::score::Track;

    /// One bar of kicks on gameta's kit, ducking nothing.
    struct Kicks;

    impl Score for Kicks {
        fn song(&self) -> Song {
            let notes: Vec<Note> = (0..16).filter_map(|i| hit(i * T, "k", 1.0)).collect();
            let mut tracks = Vec::new();
            if let Some(kit) = instruments::Instrument::named("tight kit") {
                let mut t = Track::new(1, "kick", kit);
                t.set_notes(notes);
                tracks.push(t);
            }
            Song {
                bpm: 120.0,
                chords: vec![0; 4],
                tracks,
                ..Song::default()
            }
        }
        fn bars(&self) -> f64 {
            4.0
        }
        fn groove(&self) -> (f64, f64) {
            (0.0, 4.0)
        }
        fn ride(&self, _beat: f64, _seq: &mut mixer::Seq) {}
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
