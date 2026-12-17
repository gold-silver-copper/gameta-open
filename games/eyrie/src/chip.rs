//! eyrie's tiny software synth and tracker: no sample files, every sound a
//! formula, a song a few lines of text. It plays on the process's one [`Out`].
//!
//! The whole chip ([`Mixer`]: song, one-shot sounds, held voices, the echo)
//! is one deck on the music thread, so the audio callback never sees it:
//! songs are parsed on the caller's thread and handed over ready to play.
//! [`Audio::song_seconds`] counts what has been heard: what the chip made,
//! less what is still on its way to the speaker ([`Music::lag`] and
//! [`Out::latency`]).

use play::{Music, Out, Render};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Frames per second the chip makes (the [`Out`]'s rate).
pub const SAMPLE_RATE: u32 = play::SR as u32;
const MAX_VOICES: usize = 32;
/// How many held voices ([`Audio::sustain`]) can sound at once.
pub const SUSTAIN_SLOTS: usize = 8;
/// Seconds for a held voice to glide to a new pitch or volume.
const GLIDE: f32 = 0.03;
/// The chip's level beside fusion's music: its old output went straight to
/// the speaker at 32000/32768.
const LEVEL: f32 = 0.8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wave {
    Sine,
    Square,
    Saw,
    Triangle,
    Noise,
}

/// A sound effect or an instrument: one oscillator and one envelope.
#[derive(Clone, Copy, Debug)]
pub struct Sound {
    pub wave: Wave,
    /// Hz. An instrument gets this from the note instead.
    pub freq: f32,
    /// Change in pitch, in Hz per second. Negative gives lasers and kick drums.
    pub slide: f32,
    /// Seconds to reach full volume.
    pub attack: f32,
    /// Seconds to fade back to nothing.
    pub decay: f32,
    /// 0.0 to 1.0.
    pub volume: f32,
}

/// One looping column of a song. `notes` is space-separated tracker text, one
/// token per step: `C4`, `D#5`, or `.` for a rest. `x` plays `instrument.freq`
/// unchanged, for drums.
#[derive(Clone, Debug)]
pub struct Track {
    pub instrument: Sound,
    pub notes: String,
}

/// Tracks may differ in length: each loops on its own, which gives you
/// polyrhythm for free.
#[derive(Clone, Debug)]
pub struct Song {
    pub bpm: f32,
    pub steps_per_beat: u32,
    pub tracks: Vec<Track>,
}

/// Parses one tracker token into a frequency.
fn note_freq(token: &str, instrument_freq: f32) -> Option<f32> {
    if token == "x" {
        return Some(instrument_freq);
    }
    let mut chars = token.chars();
    let semitone = match chars.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = chars.collect();
    let (sharp, octave) = match rest.strip_prefix('#') {
        Some(octave) => (1, octave),
        None => (0, rest.as_str()),
    };
    let octave: i32 = octave.parse().ok()?;
    let midi = (octave + 1) * 12 + semitone + sharp;
    Some(440.0 * 2f32.powf((midi - 69) as f32 / 12.0))
}

struct Voice {
    sound: Sound,
    freq: f32,
    phase: f32,
    age: f32,
}

/// A voice that sounds until told otherwise. Pitch and volume glide toward
/// their targets, so changing them every frame does not click.
#[derive(Clone, Copy)]
struct Held {
    wave: Wave,
    freq: f32,
    volume: f32,
    target_freq: f32,
    target_volume: f32,
    phase: f32,
}

struct LoadedTrack {
    instrument: Sound,
    steps: Vec<Option<f32>>,
}

/// A song ready to play: notes turned into pitches, steps into samples.
pub struct Loaded {
    tracks: Vec<LoadedTrack>,
    step_samples: f32,
}

impl Loaded {
    pub fn new(song: &Song) -> Loaded {
        let steps_per_second = song.bpm / 60.0 * song.steps_per_beat as f32;
        Loaded {
            step_samples: SAMPLE_RATE as f32 / steps_per_second.max(0.01),
            tracks: song
                .tracks
                .iter()
                .map(|t| LoadedTrack {
                    instrument: t.instrument,
                    steps: t
                        .notes
                        .split_whitespace()
                        .map(|n| note_freq(n, t.instrument.freq))
                        .collect(),
                })
                .collect(),
        }
    }
}

/// Makes the chip's sound. It runs anywhere: on the music thread (as the
/// [`Render`] behind an [`Audio`]) or offline in a test ([`Mixer::fill`]).
pub struct Mixer {
    voices: Vec<Voice>,
    song: Option<Loaded>,
    until_step: f32,
    step: usize,
    echo: Vec<f32>,
    echo_at: usize,
    music_volume: f32,
    noise: dsp::White,
    held: [Option<Held>; SUSTAIN_SLOTS],
    /// Samples made since the song started, shared with [`Audio`].
    song_samples: Arc<AtomicU64>,
}

impl Default for Mixer {
    fn default() -> Mixer {
        Mixer {
            voices: Vec::with_capacity(MAX_VOICES),
            song: None,
            until_step: 0.0,
            step: 0,
            echo: vec![0.0; SAMPLE_RATE as usize / 4],
            echo_at: 0,
            music_volume: 0.6,
            noise: dsp::White::from_state(0x9E37_79B9),
            held: [None; SUSTAIN_SLOTS],
            song_samples: Arc::default(),
        }
    }
}

impl Mixer {
    pub fn play(&mut self, sound: Sound) {
        if self.voices.len() >= MAX_VOICES {
            self.voices.remove(0);
        }
        self.voices.push(Voice {
            freq: sound.freq,
            sound,
            phase: 0.0,
            age: 0.0,
        });
    }

    /// Starts, changes or (with `volume` 0) fades out the held voice in
    /// `slot` (below [`SUSTAIN_SLOTS`]; others are ignored). See [`Audio::sustain`].
    pub fn sustain(&mut self, slot: usize, wave: Wave, freq: f32, volume: f32) {
        let Some(voice) = self.held.get_mut(slot) else {
            return;
        };
        let volume = volume.clamp(0.0, 1.0);
        match voice {
            Some(v) => {
                v.wave = wave;
                v.target_freq = freq;
                v.target_volume = volume;
            }
            None if volume > 0.0 => {
                *voice = Some(Held {
                    wave,
                    freq,
                    volume: 0.0,
                    target_freq: freq,
                    target_volume: volume,
                    phase: 0.0,
                });
            }
            None => {}
        }
    }

    #[cfg(test)]
    fn set_song(&mut self, song: Option<&Song>) {
        self.load(song.map(Loaded::new));
    }

    /// Plays a song already loaded (parsed off the thread that renders),
    /// handing back the one it replaces for its owner to drop.
    pub fn load(&mut self, song: Option<Loaded>) -> Option<Loaded> {
        self.song_samples.store(0, Ordering::Relaxed);
        self.step = 0;
        self.until_step = 0.0;
        std::mem::replace(&mut self.song, song)
    }

    fn advance_song(&mut self) {
        self.until_step -= 1.0;
        if self.until_step > 0.0 {
            return;
        }
        // Out for the step and back after: playing its notes changes the voices.
        let Some(song) = self.song.take() else { return };
        self.until_step += song.step_samples;
        let step = self.step;
        self.step += 1;
        for track in &song.tracks {
            let at = step % track.steps.len().max(1);
            if let Some(Some(freq)) = track.steps.get(at) {
                self.play(Sound {
                    freq: *freq,
                    volume: track.instrument.volume * self.music_volume,
                    ..track.instrument
                });
            }
        }
        self.song = Some(song);
    }

    fn sample(&mut self) -> f32 {
        if self.song.is_some() {
            self.advance_song();
            self.song_samples.fetch_add(1, Ordering::Relaxed);
        }
        let dt = 1.0 / SAMPLE_RATE as f32;
        let mut mix = 0.0;
        let glide = dt / GLIDE;
        for slot in &mut self.held {
            let Some(v) = slot else { continue };
            v.freq += (v.target_freq - v.freq) * glide;
            v.volume += (v.target_volume - v.volume) * glide;
            mix += oscillator(v.wave, v.phase, &mut self.noise) * v.volume;
            v.phase = (v.phase + v.freq.max(0.0) * dt).fract();
            if v.target_volume <= 0.0 && v.volume < 1e-4 {
                *slot = None;
            }
        }
        for v in &mut self.voices {
            let attack = v.sound.attack.max(0.001);
            let envelope = if v.age < attack {
                v.age / attack
            } else {
                (1.0 - (v.age - attack) / v.sound.decay.max(0.001)).max(0.0)
            };
            let wave = oscillator(v.sound.wave, v.phase, &mut self.noise);
            mix += wave * envelope * envelope * v.sound.volume;
            v.phase = (v.phase + v.freq.max(0.0) * dt).fract();
            v.freq += v.sound.slide * dt;
            v.age += dt;
        }
        self.voices
            .retain(|v| v.age < v.sound.attack.max(0.001) + v.sound.decay.max(0.001));

        // One echo line makes a handful of oscillators sound like a room.
        let echoed = self.echo.get(self.echo_at).copied().unwrap_or(0.0);
        let out = mix + echoed * 0.35;
        if let Some(slot) = self.echo.get_mut(self.echo_at) {
            *slot = out;
        }
        self.echo_at = (self.echo_at + 1) % self.echo.len().max(1);
        // Soft clipping: loud moments saturate rather than crack.
        out / (1.0 + out.abs())
    }
}

#[cfg(test)]
impl Mixer {
    /// Seconds of the current song made so far (0 with no song).
    fn song_seconds(&self) -> f32 {
        self.song_samples.load(Ordering::Relaxed) as f32 / SAMPLE_RATE as f32
    }

    /// Fills `out` with mono 16-bit samples, offline.
    fn fill(&mut self, out: &mut [i16]) {
        for slot in out {
            *slot = (self.sample() * 32000.0) as i16;
        }
    }
}

impl Render for Mixer {
    fn render(&mut self, out: &mut [f32]) {
        for [l, r] in out.as_chunks_mut::<2>().0 {
            let s = self.sample() * LEVEL;
            *l = s;
            *r = s;
        }
    }
}

/// One sample of a waveform at `phase` (0.0..1.0).
fn oscillator(wave: Wave, phase: f32, noise: &mut dsp::White) -> f32 {
    match wave {
        Wave::Sine => (phase * std::f32::consts::TAU).sin(),
        Wave::Square => {
            if phase < 0.5 {
                0.6
            } else {
                -0.6
            }
        }
        Wave::Saw => (phase * 2.0 - 1.0) * 0.7,
        Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
        Wave::Noise => noise.sample() * 0.8,
    }
}

/// The handle a game keeps. Calls are cheap and never fail.
pub struct Audio {
    deck: Option<Music<Mixer>>,
    /// Samples of the song the chip has made, when it plays on an [`Out`].
    song_samples: Arc<AtomicU64>,
    /// When the song started, and its tempo: the clock when silent.
    song: Mutex<Option<(Instant, f32)>>,
}

impl Audio {
    /// The chip, playing on `out` (an [`Out::manual`] one, which never
    /// advances by itself, gives [`Audio::silent`]).
    pub fn start(out: &Out) -> Audio {
        if out.is_manual() {
            return Audio::silent();
        }
        let mixer = Mixer::default();
        let song_samples = Arc::clone(&mixer.song_samples);
        Audio {
            deck: Some(out.music(mixer)),
            song_samples,
            song: Mutex::new(None),
        }
    }

    /// No chip at all: songs keep time by the wall clock, sounds go nowhere.
    pub fn silent() -> Audio {
        Audio {
            deck: None,
            song_samples: Arc::default(),
            song: Mutex::new(None),
        }
    }

    /// A voice that sounds until you stop it: engines, rumble, drones, wind.
    /// Call it every frame with the pitch (Hz) and volume (0.0..1.0) you want
    /// now; both glide there over a few milliseconds, so there are no clicks.
    /// Volume 0 fades the voice out. `slot` (0..[`SUSTAIN_SLOTS`]) picks which.
    /// An engine: `sustain(0, Wave::Saw, 40.0 + throttle * 80.0, 0.2 + throttle * 0.3)`.
    pub fn sustain(&self, slot: usize, wave: Wave, freq: f32, volume: f32) {
        if let Some(deck) = &self.deck {
            deck.with(|m| m.sustain(slot, wave, freq, volume));
        }
    }

    /// How far into the current song the player has heard, in seconds; 0
    /// with no song. On an [`Out`] this counts the samples the chip has made
    /// less what is still between them and the speaker while a device plays
    /// (the music rendered ahead, [`Music::lag`], and the device's own
    /// [`Out::latency`] where it reports one), so animation stays locked to
    /// what is heard. Silent, it follows the wall clock from `set_song`, so
    /// animation runs the same either way.
    pub fn song_seconds(&self) -> f32 {
        let Some((started, _)) = self.song.lock().ok().and_then(|s| *s) else {
            return 0.0;
        };
        match &self.deck {
            Some(deck) => {
                // Under the deck's lock the count and the lag describe the same moment.
                let _held = deck.lock();
                let made = self.song_samples.load(Ordering::Relaxed) as f32 / SAMPLE_RATE as f32;
                let device = deck.out().latency().unwrap_or(0.0);
                let behind = deck.lag().map_or(0.0, |lag| lag + device);
                (made - behind).max(0.0)
            }
            None => started.elapsed().as_secs_f32(),
        }
    }

    /// [`Audio::song_seconds`] in beats of the song's tempo: the whole part is
    /// the beat number, the fraction how far through it.
    pub fn song_beats(&self) -> f32 {
        let bpm = self
            .song
            .lock()
            .ok()
            .and_then(|s| *s)
            .map_or(0.0, |(_, bpm)| bpm);
        self.song_seconds() * bpm / 60.0
    }

    pub fn play(&self, sound: Sound) {
        if let Some(deck) = &self.deck {
            deck.with(|m| m.play(sound));
        }
    }

    /// Starts looping a song, replacing any other. `None` stops the music.
    pub fn set_song(&self, song: Option<&Song>) {
        self.song_samples.store(0, Ordering::Relaxed);
        if let Ok(mut clock) = self.song.lock() {
            *clock = song.map(|s| (Instant::now(), s.bpm));
        }
        if let Some(deck) = &self.deck {
            // Parsed here, swapped in under the deck's lock; the old song is
            // dropped here too, never on the thread that renders.
            let loaded = song.map(Loaded::new);
            let old = deck.with(|m| m.load(loaded));
            drop(old);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drum() -> Sound {
        Sound {
            wave: Wave::Noise,
            freq: 0.0,
            slide: 0.0,
            attack: 0.0,
            decay: 0.1,
            volume: 1.0,
        }
    }

    #[test]
    fn a_song_makes_sound_and_never_clips() {
        let lead = Sound {
            wave: Wave::Saw,
            attack: 0.01,
            decay: 0.3,
            ..drum()
        };
        let song = Song {
            bpm: 140.0,
            steps_per_beat: 4,
            tracks: vec![
                Track {
                    instrument: drum(),
                    notes: "x . . . x . . .".to_string(),
                },
                Track {
                    instrument: lead,
                    notes: "C4 . D#4 . G4 . A#3 .".to_string(),
                },
            ],
        };
        let mut mixer = Mixer::default();
        mixer.set_song(Some(&song));
        let mut samples = vec![0i16; SAMPLE_RATE as usize];
        mixer.fill(&mut samples);
        let loudest = samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        assert!(loudest > 2000, "the song was silent");
        assert!(loudest <= 32000, "the song clipped");
    }

    #[test]
    fn a_held_voice_sounds_until_faded_and_the_clock_counts() {
        let mut mixer = Mixer::default();
        mixer.sustain(0, Wave::Sine, 110.0, 0.5);
        let mut samples = vec![0i16; SAMPLE_RATE as usize];
        mixer.fill(&mut samples);
        let loud = |s: &[i16]| s.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        let half = SAMPLE_RATE as usize / 2;
        assert!(
            loud(samples.get(half..).unwrap_or_default()) > 4000,
            "the drone was silent"
        );
        mixer.sustain(0, Wave::Sine, 220.0, 0.0);
        mixer.fill(&mut samples);
        // The echo rings for a while; the end of a second is quiet again.
        let tail = SAMPLE_RATE as usize * 9 / 10;
        assert!(
            loud(samples.get(tail..).unwrap_or_default()) < 200,
            "the drone did not stop"
        );
        assert_eq!(mixer.song_seconds(), 0.0);

        let tick = Sound {
            wave: Wave::Square,
            freq: 440.0,
            decay: 0.05,
            ..drum()
        };
        let song = Song {
            bpm: 120.0,
            steps_per_beat: 4,
            tracks: vec![Track {
                instrument: tick,
                notes: "x".into(),
            }],
        };
        mixer.set_song(Some(&song));
        mixer.fill(&mut samples);
        assert!((mixer.song_seconds() - 1.0).abs() < 1e-3);
    }

    #[test]
    fn notes_have_the_right_pitch() {
        let a4 = note_freq("A4", 0.0).unwrap_or(0.0);
        let c_sharp = note_freq("C#5", 0.0).unwrap_or(0.0);
        assert!((a4 - 440.0).abs() < 0.01);
        assert!((c_sharp - 554.37).abs() < 0.1);
        assert_eq!(note_freq(".", 0.0), None);
    }

    /// On the music thread the chip renders without allocating: one-shots,
    /// held voices and a song step reuse what the mixer already owns.
    #[test]
    fn rendering_allocates_nothing() {
        let mut mixer = Mixer::default();
        mixer.set_song(Some(&Song {
            bpm: 600.0,
            steps_per_beat: 4,
            tracks: vec![Track {
                instrument: drum(),
                notes: "x x x x".into(),
            }],
        }));
        mixer.sustain(1, Wave::Saw, 80.0, 0.3);
        let mut out = vec![0.0f32; 1024];
        mixer.render(&mut out);
        assert_no_alloc::reset_violation_count();
        assert_no_alloc::assert_no_alloc(|| {
            for _ in 0..40 {
                mixer.render(&mut out);
            }
        });
        assert_eq!(assert_no_alloc::violation_count(), 0);
        assert!(out.iter().any(|s| s.abs() > 0.01), "the chip was silent");
    }

    /// A held voice, as an engine drives it every frame, is taken on a
    /// silent `Audio` and on one with a deck, and sounds in the mixer.
    #[test]
    fn an_engine_holds_a_voice() {
        for throttle in [0.0, 0.5, 1.0] {
            let (freq, volume) = (40.0 + throttle * 80.0, 0.2 + throttle * 0.3);
            Audio::silent().sustain(0, Wave::Saw, freq, volume);
            Audio::start(&Out::silent()).sustain(SUSTAIN_SLOTS - 1, Wave::Saw, freq, volume);
        }
        let mut mixer = Mixer::default();
        mixer.sustain(0, Wave::Saw, 80.0, 0.45);
        let mut out = vec![0.0f32; 4096];
        mixer.render(&mut out);
        assert!(
            out.iter().any(|s| s.abs() > 0.01),
            "the held voice was silent"
        );
    }

    /// An `Audio` on a real (muted) output plays its song on the music
    /// thread, and the song clock counts what it has made.
    #[test]
    fn an_audio_on_a_muted_output_keeps_song_time() {
        let out = Out::silent();
        let audio = Audio::start(&out);
        audio.set_song(Some(&Song {
            bpm: 120.0,
            steps_per_beat: 4,
            tracks: vec![Track {
                instrument: drum(),
                notes: "x .".into(),
            }],
        }));
        audio.play(drum());
        audio.sustain(0, Wave::Sine, 220.0, 0.2);
        let start = Instant::now();
        while audio.song_seconds() < 0.2 && start.elapsed().as_secs_f32() < 5.0 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let t = audio.song_seconds();
        assert!(t >= 0.2, "the song clock stood still: {t}");
        assert!(
            t < start.elapsed().as_secs_f32() + 0.1,
            "the song clock ran ahead: {t}"
        );
        assert!(
            Audio::start(&Out::manual()).deck.is_none(),
            "a manual output is silent"
        );
    }
}
