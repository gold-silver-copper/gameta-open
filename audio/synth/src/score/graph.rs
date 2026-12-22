//! A score compiled into the song graph ([`compile`]): each track its
//! instrument's node and a [`Channel`], each bus group a node, the
//! [`Mixdown`] on the song's two channels; and the [`Deck`] that plays one.
//!
//! A note strikes where the score has always struck it: at the start of the
//! first quantum whose end reaches its tick (a note's onset is never late,
//! and at most a quantum early), and lasts its ticks in whole frames.

use crate::mixer::{Config, Host, LiveWord, Render};
use crate::score::inst::{Laid, Lay, Timed};
use crate::score::mix::{Channel, GroupBus, Meter, Mixdown, Own, clamp_finite};
use crate::score::{BAR, Song, Sounding, TICKS};
use crate::song::{
    Beat, EngineFrame, Map, NodeRef, Note, Q, SongBuilder, SongFrame, Source, Tempo, TempoMap,
    Turn,
};
use dsp::SR;
use std::sync::Arc;

/// A score as a song of the graph, and the meters its channels and groups write.
pub struct Compiled {
    pub song: crate::song::Song,
    /// Each track's id, its fader's level and its meter, in track order
    /// (the track's place is its fader's live word).
    pub tracks: Vec<(u64, f32, Meter)>,
    pub groups: Vec<(String, Meter)>,
    /// The tempo it is played at, and its length in beats.
    pub bpm: f32,
    pub beats: f64,
    /// The tempo its map holds, in milli-beats a minute.
    mbpm: u32,
}

impl Compiled {
    /// The song frame of beat `beat`, to the nearest frame.
    fn frame(&self, beat: f64) -> u64 {
        let beat = if beat.is_finite() { beat.max(0.0) } else { 0.0 };
        (beat * 60.0 / f64::from(self.bpm.max(20.0)) * f64::from(SR)).round() as u64
    }

    /// Beat `beat` on the song's map, at its nearest frame.
    fn at(&self, beat: f64) -> Result<Beat, String> {
        beat_of(self.frame(beat), self.mbpm)
    }
}

/// Frame `f` as a beat on a map holding `mbpm` (exactly: it maps back to `f`).
fn beat_of(f: u64, mbpm: u32) -> Result<Beat, String> {
    let num = i64::try_from(f).map_err(|e| e.to_string())? * i64::from(mbpm);
    Beat::ratio(num, 60_000 * SR as u32).map_err(|e| format!("{e:?}"))
}

/// Where a score's notes strike: `ends[b]` is the last tick quantum `b`
/// reaches, for every quantum until the score's end.
struct Timing {
    ends: Vec<u32>,
    frames_per_tick: f64,
    mbpm: u32,
}

impl Timing {
    fn of(bpm: f32, beats: f64) -> Timing {
        let bpm = f64::from(bpm.max(20.0));
        let beats_per_frame = bpm / (60.0 * f64::from(SR));
        let mut ends = Vec::new();
        let mut beat = 0.0f64;
        loop {
            let end = beat + beats_per_frame * Q as f64;
            ends.push((end * f64::from(TICKS)) as u32);
            beat = end;
            if beat >= beats {
                break;
            }
        }
        Timing {
            ends,
            frames_per_tick: f64::from(SR) * 60.0 / (bpm * f64::from(TICKS)),
            mbpm: (bpm * 1000.0).round() as u32,
        }
    }

    fn beat(&self, f: u64) -> Result<Beat, String> {
        beat_of(f, self.mbpm)
    }

    /// A note's strike and its length, or none for one past the score's end.
    fn place(&self, n: &crate::score::Note) -> Result<Option<Timed>, String> {
        let b = self.ends.partition_point(|&end| end < n.at);
        if b == self.ends.len() {
            return Ok(None);
        }
        let start = b as u64 * Q as u64;
        let span = (f64::from(n.len.max(1)) * self.frames_per_tick).max(1.0) as u64;
        let (at, end) = (self.beat(start)?, self.beat(start + span)?);
        Ok(Some(Timed {
            at,
            len: end.checked_sub(at).map_err(|e| format!("{e:?}"))?,
            sound: n.sound,
            loud: clamp_finite(n.loud, 0.0, 1.0, 0.0),
        }))
    }
}

/// `song` as a song of the graph.
pub fn compile(song: &Song) -> Result<Compiled, String> {
    let bpm = clamp_finite(song.bpm, 20.0, 320.0, 120.0);
    let beats = f64::from(song.bars().max(1) * BAR);
    let timing = Timing::of(bpm, beats);
    let map = TempoMap::anchored(
        SR as u32,
        (Beat::ZERO, SongFrame(0)),
        &[(Beat::ZERO, Tempo::hold(timing.mbpm).map_err(|e| format!("{e:?}"))?)],
    )
    .map_err(|e| format!("{e:?}"))?;
    let mut s = SongBuilder::new(map);
    let any_solo = song.tracks.iter().any(|t| t.strip.solo);
    let echo_send = clamp_finite(song.bus.echo, 0.0, 1.0, 0.0);
    let grouped = |t: &crate::score::Track| {
        t.group.as_deref().filter(|g| song.groups.iter().any(|(n, _)| n == g)).is_some()
    };
    let mut tracks = Vec::with_capacity(song.tracks.len());
    let mut laid = Vec::with_capacity(song.tracks.len());
    for (word, t) in song.tracks.iter().enumerate() {
        let mut notes = Vec::new();
        for n in t.all_notes() {
            notes.extend(timing.place(&n)?);
        }
        let mut lay = Lay { s: &mut s, notes: &notes };
        let made = match &t.sound {
            Sounding::Built(inst) => inst.lay(&mut lay),
            Sounding::Own(own) => lay.own(own.clone()),
        };
        let meter = Meter::default();
        let channel = s.add(Channel {
            gain: made.gain,
            inserts: t.inserts,
            duck: t.duck,
            pan: t.pan,
            room: t.room,
            echo: if grouped(t) { 0.0 } else { echo_send * 0.35 },
            meter: meter.clone(),
        });
        (made.wire)(&mut s, channel);
        let word = u16::try_from(word).map_err(|_| "too many tracks".to_string())?;
        s.bind(channel, Channel::LEVEL, Source::live(word, Map::onto(0.0, 4.0)));
        let audible = !t.strip.mute && (!any_solo || t.strip.solo);
        let level = if audible { clamp_finite(t.strip.level, 0.0, 4.0, 0.0) } else { 0.0 };
        tracks.push((t.id, level, meter));
        laid.push((t, channel, made.onsets));
    }
    let mut groups = Vec::with_capacity(song.groups.len());
    let mut buses = Vec::with_capacity(song.groups.len());
    for (name, set) in &song.groups {
        let meter = Meter::default();
        buses.push((name, *set, s.add(GroupBus { set: *set, meter: meter.clone() })));
        groups.push((name.clone(), meter));
    }
    let mix = s.add(Mixdown { bpm, bus: song.bus });
    for (t, channel, _) in &laid {
        let bus = buses.iter().find(|(n, ..)| Some(n.as_str()) == t.group.as_deref());
        if let Some((.., bus)) = bus {
            s.wire(channel.pair(), bus.pair());
            sends(&mut s, *channel, mix, [false, t.room > 0.0, false]);
        } else {
            sends(&mut s, *channel, mix, [true, t.room > 0.0, echo_send > 0.0]);
        }
        if let Some(duck) = t.duck
            && let Some((.., onsets)) = laid.iter().find(|(src, ..)| src.id == duck.by)
        {
            onsets(&mut s, *channel);
        }
    }
    for (_, set, bus) in &buses {
        sends(&mut s, *bus, mix, [true, set.room > 0.0, set.echo > 0.0]);
    }
    s.output(mix, 0, 0);
    s.output(mix, 1, 1);
    Ok(Compiled {
        song: s.build().map_err(|e| format!("{e:?}"))?,
        tracks,
        groups,
        bpm,
        beats,
        mbpm: timing.mbpm,
    })
}

/// `from`'s dry, room and echo outputs (0 and 1, 2 and 3, 4 and 5), those
/// `on`, into the mixdown's.
fn sends<K: 'static>(s: &mut SongBuilder, from: NodeRef<K>, mix: NodeRef<Mixdown>, on: [bool; 3]) {
    for (c, on) in [0u16, 2, 4].into_iter().zip(on) {
        if on {
            s.wire(from.channels(c, c + 1), mix.channels(c, c + 1));
        }
    }
}

impl Lay<'_> {
    /// A custom voice as the track's node, its two outputs into the channel.
    pub(crate) fn own(&mut self, own: Own) -> Laid {
        let node = self.s.add(own);
        for n in self.notes {
            self.s.note(node, Note::new(n.at, n.len, n.sound).velocity(n.loud));
        }
        Laid {
            gain: 1.0,
            wire: Box::new(move |s: &mut SongBuilder, to: NodeRef<Channel>| s.wire(node.pair(), to.pair())),
            onsets: Box::new(move |s: &mut SongBuilder, to: NodeRef<Channel>| {
                s.onsets(node, to, |_| true);
            }),
        }
    }
}

/// A compiled score playing: offline, or on the music thread. It counts
/// beats as the score always has (a block's at a time) and stops counting
/// at the score's end, where its last notes ring on.
pub struct Deck {
    host: Host,
    render: Render,
    compiled: Compiled,
    words: Arc<[LiveWord]>,
    beat: f64,
    playing: bool,
    looped: Option<(f64, f64)>,
}

impl Deck {
    /// `song`, compiled, ready to play from its start.
    pub fn of(song: &Song) -> Result<Deck, String> {
        let compiled = compile(song)?;
        let cfg = Config {
            rate: SR as u32,
            channels: 2,
            live: compiled.tracks.len().max(1),
            ..Config::default()
        };
        let (mut host, engine) = Host::new(&cfg).map_err(|e| format!("{e:?}"))?;
        host.seek_at(&compiled.song, EngineFrame(0), SongFrame(0)).map_err(|e| format!("{e:?}"))?;
        let words = host.words();
        for ((_, level, _), w) in compiled.tracks.iter().zip(words.iter()) {
            w.set(level / 4.0);
        }
        Ok(Deck {
            host,
            render: Render::new(engine),
            compiled,
            words,
            beat: 0.0,
            playing: true,
            looped: None,
        })
    }

    /// Where the score is, in beats.
    pub fn beat(&self) -> f64 {
        self.beat
    }

    /// Whether it is still counting (not yet at its end).
    pub fn playing(&self) -> bool {
        self.playing
    }

    /// The score's length in bars.
    pub fn bars(&self) -> f64 {
        self.compiled.beats / f64::from(BAR)
    }

    /// Track `id`'s fader level (0..4) from the next quantum on: safe on the
    /// music thread.
    pub fn level(&self, id: u64, level: f32) {
        let at = self.compiled.tracks.iter().position(|t| t.0 == id);
        if let Some(w) = at.and_then(|i| self.words.get(i)) {
            w.set(clamp_finite(level, 0.0, 4.0, 0.0) / 4.0);
        }
    }

    /// Track `id`'s peak meter.
    pub fn meter(&self, id: u64) -> Option<f32> {
        self.compiled.tracks.iter().find(|t| t.0 == id).map(|t| t.2.get())
    }

    /// Bus group `name`'s peak meter.
    pub fn group_meter(&self, name: &str) -> Option<f32> {
        self.compiled.groups.iter().find(|g| g.0 == name).map(|g| g.1.get())
    }

    /// Jumps to `beat`, every node reset. It makes a plan, so it allocates:
    /// call it off the music thread.
    pub fn seek(&mut self, beat: f64) -> Result<(), String> {
        let beat = if beat.is_finite() { beat.max(0.0) } else { 0.0 };
        let frame = self.compiled.frame(beat);
        self.host.drain();
        let now = self.render.engine().now();
        self.host
            .seek_at(&self.compiled.song, now, SongFrame(frame))
            .map_err(|e| format!("{e:?}"))?;
        self.beat = beat;
        self.playing = true;
        Ok(())
    }

    /// Loops beats `from..to` from `from` on, or (none) plays on from here:
    /// a loop turn releases what still sounds and strikes its notes afresh.
    /// It makes a plan: call it off the music thread.
    pub fn looping(&mut self, between: Option<(f64, f64)>) -> Result<(), String> {
        let mut b = self.compiled.song.edit();
        match between {
            Some((from, to)) => b.looped(self.compiled.at(from)?, self.compiled.at(to)?, Turn::Restrike),
            None => b.unloop(),
        }
        self.compiled.song = b.build().map_err(|e| format!("{e:?}"))?;
        self.looped = between;
        match between {
            Some((from, _)) => self.seek(from),
            None => {
                self.host.drain();
                let now = self.render.engine().now();
                self.host.continue_at(&self.compiled.song, now).map_err(|e| format!("{e:?}"))
            }
        }
    }
}

impl crate::play::Render for Deck {
    fn render(&mut self, out: &mut [f32]) {
        let beats_per_frame = f64::from(self.compiled.bpm.max(20.0)) / (60.0 * f64::from(SR));
        for block in out.chunks_mut(2 * Q) {
            self.render.pull(block, 2);
            if self.playing {
                self.beat += beats_per_frame * (block.len() / 2) as f64;
                match self.looped {
                    Some((from, to)) if self.beat >= to => self.beat = from + (self.beat - to),
                    Some(_) => {}
                    None => self.playing = self.beat < self.compiled.beats,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::Render as _;
    use crate::score::{Instrument, Sound, Track};

    fn one(inst: Instrument, sound: Sound, len: u32) -> Song {
        let mut t = Track::new(1, "one", inst);
        t.set_notes(vec![crate::score::Note { at: 0, len, sound, loud: 0.85 }]);
        Song { bpm: 120.0, chords: vec![0; 2], tracks: vec![t], ..Song::default() }
    }

    fn peak(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0f32, |m, v| m.max(v.abs()))
    }

    #[test]
    fn a_note_strikes_on_the_quantum_its_tick_falls_in_never_late() {
        for bpm in [20.0, 97.3, 120.0, 174.0, 320.0] {
            let timing = Timing::of(bpm, 64.0);
            for at in (0..64 * TICKS).step_by(37) {
                let n = crate::score::Note { at, len: 1, sound: Sound::Pitch(60.0), loud: 1.0 };
                let Ok(Some(t)) = timing.place(&n) else { panic!("{at} not placed") };
                let exact = f64::from(at) * timing.frames_per_tick;
                let frame = t.at.to_f64() * 60.0 / f64::from(bpm.max(20.0)) * f64::from(SR);
                assert!(frame <= exact + 1e-6 && frame > exact - Q as f64 - 1.0, "{bpm} {at}: {frame} for {exact}");
                assert_eq!(frame.round() as u64 % Q as u64, 0);
            }
        }
    }

    #[test]
    fn built_in_instruments_and_out_of_range_pitches_sound_audibly() {
        let cases = [
            (Instrument::ChurchOrgan, Sound::Pitch(48.0)),
            (Instrument::OrganPedal, Sound::Pitch(36.0)),
            (Instrument::Horn, Sound::Pitch(55.0)),
            (Instrument::Brass, Sound::Pitch(62.0)),
            (Instrument::Flute, Sound::Pitch(72.0)),
            (Instrument::Ney, Sound::Pitch(64.0)),
            (Instrument::Choir, Sound::Pitch(88.0)),
            (Instrument::Strings, Sound::Pitch(60.0)),
            (Instrument::Glass, Sound::Pitch(72.0)),
            (Instrument::Bowl, Sound::Pitch(38.0)),
            (Instrument::Kempul, Sound::Pitch(35.0)),
            (Instrument::Gong, Sound::Pitch(60.0)),
            (Instrument::TempleBell, Sound::Pitch(80.0)),
            (Instrument::MusicBox, Sound::Pitch(72.0)),
            (Instrument::Bodhran, Sound::Drum(38)),
            (Instrument::Kit, Sound::Drum(0)),
        ];
        for (inst, sound) in cases {
            let mut deck = Deck::of(&one(inst, sound, TICKS)).unwrap_or_else(|e| panic!("{inst:?}: {e}"));
            let mut buf = vec![0.0f32; SR as usize * 2];
            deck.render(&mut buf);
            assert!(buf.iter().all(|x| x.is_finite()), "{inst:?} non-finite");
            assert!(peak(&buf) > 0.01, "{inst:?} ({sound:?}) too quiet: {}", peak(&buf));
            assert!(deck.meter(1).is_some_and(|m| m > 0.0));
        }
    }

    #[test]
    fn a_deck_plays_without_allocating_and_stops_counting_at_the_end() {
        let mut deck = Deck::of(&one(Instrument::Strings, Sound::Pitch(60.0), 2 * TICKS)).unwrap_or_else(|e| panic!("{e}"));
        let mut buf = vec![0.0f32; 2 * 512];
        let before = assert_no_alloc::violation_count();
        assert_no_alloc::assert_no_alloc(|| {
            for _ in 0..400 {
                deck.level(1, 0.5);
                deck.render(&mut buf);
            }
        });
        assert_eq!(assert_no_alloc::violation_count(), before);
        assert!(!deck.playing());
        let end = deck.bars() * f64::from(BAR);
        assert!(deck.beat() >= end && deck.beat() < end + 0.01, "{}", deck.beat());
    }

    #[test]
    fn a_muted_track_is_silent_and_a_kick_ducks_what_it_is_set_to_duck() {
        let mut song = one(Instrument::Strings, Sound::Pitch(60.0), 8 * TICKS);
        song.chords = vec![0; 2];
        let mut muted = song.clone();
        if let Some(t) = muted.tracks.first_mut() {
            t.strip.mute = true;
        }
        let mut buf = vec![0.0f32; SR as usize];
        let mut deck = Deck::of(&muted).unwrap_or_else(|e| panic!("{e}"));
        deck.render(&mut buf);
        assert!(peak(&buf) < 1e-6);
        let mut kick = Track::new(2, "kick", Instrument::Kit);
        kick.strip.mute = true;
        let k = crate::score::drum("k").unwrap_or(Sound::Drum(0));
        kick.set_notes((0..16).map(|i| crate::score::Note { at: i * TICKS / 2, len: TICKS / 4, sound: k, loud: 1.0 }).collect());
        song.tracks.push(kick);
        let mut level = |song: &Song| {
            let mut deck = Deck::of(song).unwrap_or_else(|e| panic!("{e}"));
            let mut sum = 0.0;
            for _ in 0..8 {
                deck.render(&mut buf);
                sum += deck.meter(1).unwrap_or(0.0);
            }
            sum
        };
        let open = level(&song);
        if let Some(t) = song.tracks.first_mut() {
            t.duck = Some(crate::score::Duck::by(2, 1.0, 0.5));
        }
        assert!(level(&song) < 0.8 * open);
    }
}
