//! The music side of DUBSTEP: an endless DJ set. The [`Player`] runs on
//! the music thread: the song playing, the next one mixed in over its
//! outro (both playing for 16 bars, beat-matched, the new one's highs
//! faded in over the first eight, the lows swapped on the ninth, the old
//! one's highs faded out over the last eight), a held build, a part made
//! again, a jump to a new song; and what it measures as it plays (the
//! [`Meters`] the visuals read). The [`Jukebox`] is what the window holds:
//! it makes every song ahead on a worker thread (never on the music
//! thread), hands it to the player, takes the window's [`Control`]s and
//! answers what is playing ([`Jukebox::snapshot`]).

use super::compose::{self, Made, Plan, Reroll, Seeds, stem};
use crate::voices::{Riser, Sweep, Voice};
use dsp::{Biquad, Part as DspPart, SR, Svf};
use std::sync::Arc;
use synth::mixer::{Host, Render as Engine};
use synth::sheet::{self, STEMS, Sound};
use synth::song::{EngineFrame, Song, SongFrame};

pub const BANDS: usize = 24;
pub const WAVE: usize = 128;

/// What the visuals read of the music: the bands' levels (0..1), the last
/// stretch of waveform, and where in which song the player is.
#[derive(Clone)]
pub struct Meters {
    pub bands: [f32; BANDS],
    pub wave: [f32; WAVE],
    pub seed: u64,
    pub beat: f32,
    /// How loud each part of the band is right now, 0..1, each part on its
    /// own (so a visual can follow the snare alone).
    pub stems: Stems,
    /// How far a build has risen, 0..1 (1 the instant of the drop, falling
    /// over its first beat); 0 outside builds.
    pub build: f32,
    /// Which song this is (a part made again is a new one): the cues the
    /// snapshot carries are this one's.
    pub id: u64,
    /// The seeds of the song shown.
    pub seeds: Seeds,
    /// A build is being held: `beat` and the cues are the held build's.
    pub holding: bool,
    /// How far a mix into the next song has come, 0..1 (0: no mix).
    pub mixing: f32,
}

/// Each part of the band's level, 0..1.
#[derive(Clone, Copy, Default, Debug)]
pub struct Stems {
    pub kick: f32,
    pub snare: f32,
    pub bass: f32,
    pub lead: f32,
    pub pad: f32,
}

/// What the window asks of the music.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    /// A new song now (an impact and a cut on the next bar).
    NewSong,
    /// Held: build (the music rises and holds); let go: drop on the next bar.
    Build(bool),
    /// A new part for the song playing, the rest kept (on the next bar).
    Reroll(Part),
    /// Remember the song playing (its seeds) as a favourite.
    Save,
}

/// A part of a song that can be made again on its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Bass,
    Drums,
    Melody,
}

impl Part {
    fn reroll(self) -> Reroll {
        match self {
            Part::Bass => Reroll::Bass,
            Part::Drums => Reroll::Drums,
            Part::Melody => Reroll::Melody,
        }
    }
}

/// What the visuals read each frame: the meters, the song playing's cues
/// and name, and where in it the music is.
#[derive(Clone)]
pub struct Snapshot {
    pub meters: Meters,
    pub cues: Arc<compose::Cues>,
    pub name: String,
    pub bpm: f32,
}

/// Frames rendered at a time, at most: what the gains and the meters
/// move by.
const SPAN: usize = 64;
/// Bars a mix lasts.
const MIX_BARS: f64 = 16.0;

/// The channels a deck's engine puts out: the mix's two, and the stems.
const CHANNELS: usize = STEMS as usize + stem::ALL;

/// A song's engine, and where in it is heard.
struct Track {
    host: Host,
    engine: Engine,
    /// The song frame heard next, and between which it goes round.
    at: u64,
    round: Option<(u64, u64)>,
    /// Frames its engine has put out.
    out: u64,
    /// Frames from a note's start to its sound.
    late: u64,
}

impl Track {
    /// `song` standing at `beat` of `bpm`: what it puts out next is that beat.
    fn new(song: &Song, beat: f64, bpm: f32) -> Result<Track, String> {
        let at = (beat * beat_frames(bpm)).round() as u64;
        let (host, engine) = sheet::start(song, at)?;
        let late = song.latency();
        let round = song.looped().map(|l| (l.start, l.end));
        let mut track = Track { host, engine, at, round, out: 0, late };
        track.run_in();
        Ok(track)
    }

    /// Runs the engine to where its first note sounds: nothing of that is heard.
    fn run_in(&mut self) {
        let mut unheard = [0.0; CHANNELS];
        for _ in 0..self.late {
            self.engine.pull(&mut unheard, CHANNELS);
        }
        self.out += self.late;
    }

    /// Moves it to `beat`, while it stands.
    fn go(&mut self, song: &Song, beat: f64, bpm: f32) -> Result<(), String> {
        let at = (beat * beat_frames(bpm)).round() as u64;
        // (From the next whole quantum: what is left of this one is of no use.)
        while !self.out.is_multiple_of(synth::song::Q as u64) {
            self.engine.pull(&mut [0.0; CHANNELS], CHANNELS);
            self.out += 1;
        }
        self.host.seek_at(song, EngineFrame(self.out), SongFrame(at)).map_err(|e| format!("{e:?}"))?;
        self.at = at;
        self.run_in();
        Ok(())
    }

    /// Plays on from `song` at the next bar line that is still to come for the engine;
    /// gives back how many frames it will have put out by then.
    fn change(&mut self, song: &Song, bpm: f32) -> Result<u64, String> {
        let bar = 4.0 * beat_frames(bpm);
        let line = |k: f64| (k * bar).round() as u64;
        let mut k = (self.at as f64 / bar).floor() + 1.0;
        while line(k) < self.at + self.late + 2 * synth::song::Q as u64 {
            k += 1.0;
        }
        let heard = self.out + (line(k) - self.at);
        self.host.drain();
        self.host.continue_at(song, EngineFrame(heard - self.late)).map_err(|e| format!("{e:?}"))?;
        Ok(heard)
    }

    /// Its next frames into `out`, `CHANNELS` each.
    fn pull(&mut self, out: &mut [f32]) {
        let frames = (out.len() / CHANNELS) as u64;
        self.engine.pull(out, CHANNELS);
        self.out += frames;
        self.at += frames;
        if let Some((from, to)) = self.round
            && self.at >= to
        {
            self.at = from + (self.at - to);
        }
    }

    fn beat(&self, bpm: f32) -> f64 {
        self.at as f64 / beat_frames(bpm)
    }
}

/// Frames in a beat at `bpm`.
fn beat_frames(bpm: f32) -> f64 {
    60.0 / f64::from(bpm.max(1.0)) * f64::from(SR)
}

/// A song on the player, and how much of its lows and highs is heard.
pub struct Deck {
    made: Made,
    song: Track,
    /// The held build, standing at its start.
    tension: Track,
    /// The song with a part made again, from when this many frames are out.
    changed: Option<(u64, Made)>,
    /// The drop it stands at, for when a held build is let go.
    drop: Option<f64>,
    /// Each stem's level now.
    stems: [f32; stem::ALL],
    /// Two low-passes a side: the lows, the highs being what is left.
    split: [[Biquad; 2]; 2],
    gains: (f32, f32),
}

impl Deck {
    /// `made` ready to play from `beat`.
    pub fn new(made: Made, beat: f64) -> Result<Deck, String> {
        let lp = Biquad::lowpass(SR, 160.0, std::f32::consts::FRAC_1_SQRT_2);
        let song = Track::new(&made.song, beat, made.bpm)?;
        let tension = Track::new(&made.tension, 0.0, made.bpm)?;
        Ok(Deck { made, song, tension, changed: None, drop: None, stems: [0.0; stem::ALL], split: [[lp; 2]; 2], gains: (1.0, 1.0) })
    }

    fn beat(&self) -> f64 {
        self.song.beat(self.made.bpm)
    }

    /// The next frames of its song, or of its held build, mixed into `mix`, its stems
    /// measured.
    fn play(&mut self, mix: &mut [f32], wide: &mut [f32], holding: bool) {
        let track = if holding { &mut self.tension } else { &mut self.song };
        track.pull(wide);
        for l in &mut self.stems {
            *l *= 0.82;
        }
        for ([l, r], frame) in mix.as_chunks_mut::<2>().0.iter_mut().zip(wide.as_chunks::<CHANNELS>().0) {
            let [x, y, stems @ ..] = frame;
            (*l, *r) = (*x, *y);
            for (level, s) in self.stems.iter_mut().zip(stems) {
                // (Both sides are summed on a stem.)
                *level = level.max(0.5 * s.abs());
            }
        }
    }
}

/// A held build, as it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    Off,
    /// Asked for: it starts on the next bar.
    Asked,
    /// Playing, for this many frames.
    On(u64),
    /// Let go: the drop comes on the next bar.
    Letting(u64),
}

/// Frames into the bar at frame `at` (of a song at `bpm`), and frames to the
/// next bar line.
fn bar_place(at: u64, bpm: f32) -> (f64, usize) {
    let bar = 4.0 * beat_frames(bpm);
    let into = (at as f64).rem_euclid(bar);
    // (A line falls between two frames: the nearer is on it.)
    let into = if bar - into < 0.5 { 0.0 } else { into };
    (into, (bar - into).round().max(1.0) as usize)
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A level as a meter shows it, 0..1 over 40 dB.
fn shown(x: f32) -> f32 {
    ((20.0 * x.max(1e-6).log10() + 40.0) / 40.0).clamp(0.0, 1.0)
}

/// The player on the music thread.
pub struct Player {
    a: Deck,
    /// The song being mixed in.
    b: Option<Deck>,
    /// The next song of the set, standing at its start.
    pub queued: Option<Deck>,
    /// An endless set (else one song and silence).
    set: bool,
    /// A new song, standing where its beat comes in.
    jump: Option<Deck>,
    hold: Hold,
    /// What the music thread let go of, for the window to drop.
    retired: [Option<Deck>; 6],
    riser: Riser,
    impact: Sweep,
    /// The held build's rising high-pass.
    thin: [Svf; 2],
    gain: f32,
    limiter: dsp::Limiter,
    scratch: [[f32; SPAN * 2]; 3],
    wide: [f32; SPAN * CHANNELS],
    filters: [Biquad; BANDS],
    levels: [f32; BANDS],
    ring: [f32; WAVE * 8],
    at: usize,
    pub meters: Meters,
}

impl Player {
    pub fn new(deck: Deck) -> Player {
        let made = &deck.made;
        let filters = std::array::from_fn(|i| {
            let f = 40.0 * (12_000.0f32 / 40.0).powf(i as f32 / (BANDS - 1) as f32);
            Biquad::bandpass(SR, f, 2.5)
        });
        let meters = Meters {
            bands: [0.0; BANDS],
            wave: [0.0; WAVE],
            seed: made.seed,
            beat: 0.0,
            stems: Stems::default(),
            build: 0.0,
            id: made.id,
            seeds: made.seeds,
            holding: false,
            mixing: 0.0,
        };
        let riser = Riser::new(made.root as f32 + 24.0, made.seed as u32 | 1);
        Player {
            a: deck,
            b: None,
            queued: None,
            set: true,
            jump: None,
            hold: Hold::Off,
            retired: Default::default(),
            riser,
            impact: Sweep::new(false, 0x1a7),
            thin: [Svf::new(SR, 30.0, 0.8); 2],
            gain: 1.65,
            limiter: {
                let mut l = dsp::Limiter::new(SR);
                l.set(&[20.0 * 0.75f32.log10(), 0.08]);
                l
            },
            scratch: [[0.0; SPAN * 2]; 3],
            wide: [0.0; SPAN * CHANNELS],
            filters,
            levels: [0.0; BANDS],
            ring: [0.0; WAVE * 8],
            at: 0,
            meters,
        }
    }

    /// One song and then silence: no set.
    pub fn single(mut made: Made) -> Result<Player, String> {
        let mut song = made.song.edit();
        song.unloop();
        made.song = song.build().map_err(|e| format!("{e:?}"))?;
        Ok(Player { set: false, ..Player::new(Deck::new(made, 0.0)?) })
    }

    /// Mixes `next`, which stands at its start, in when this song's outro comes.
    pub fn queue(&mut self, next: Deck) {
        if let Some(old) = self.queued.replace(next) {
            self.retire(old);
        }
    }

    /// Plays `next` from the next bar, cutting what plays.
    pub fn jump(&mut self, next: Deck) {
        if let Some(old) = self.jump.replace(next) {
            self.retire(old);
        }
    }

    /// Plays the song playing on as `made`, the same with a part made again, from a
    /// coming bar on: who is the same in both goes on sounding.
    pub fn reroll(&mut self, made: Made) -> Result<(), String> {
        let song = made.seeds.song;
        let deck = match &mut self.b {
            Some(b) if b.made.seeds.song == song => b,
            _ if self.a.made.seeds.song == song => &mut self.a,
            _ => return Ok(()),
        };
        let from = deck.song.change(&made.song, made.bpm)?;
        deck.changed = Some((from, made));
        Ok(())
    }

    /// What the window makes ready between two pieces of music: while a build is held,
    /// the song stands and is moved to the drop that comes when it is let go.
    pub fn ready(&mut self) -> Result<(), String> {
        let deck = &mut self.a;
        if matches!(self.hold, Hold::On(_) | Hold::Letting(_)) && deck.drop.is_none() {
            let beat = deck.beat() as f32;
            let drops = deck.made.cues.drops();
            let to = f64::from(drops.iter().copied().find(|&d| d > beat).or(drops.first().copied()).unwrap_or(0.0));
            deck.song.go(&deck.made.song, to, deck.made.bpm)?;
            deck.drop = Some(to);
        }
        if self.hold == Hold::Off && deck.drop.take().is_some() {
            // (The build stands at its start again.)
            deck.tension.go(&deck.made.tension, 0.0, deck.made.bpm)?;
        }
        Ok(())
    }

    /// Holds a build (true) or lets it drop (false).
    pub fn hold(&mut self, on: bool) {
        self.hold = match (self.hold, on) {
            (Hold::Off, true) if self.b.is_none() => Hold::Asked,
            (Hold::Asked, false) => Hold::Off,
            (Hold::On(f), false) => Hold::Letting(f),
            (Hold::Letting(f), true) => Hold::On(f),
            (h, _) => h,
        };
    }

    /// The song playing's id, whether the next is waiting or mixing in,
    /// and its tempo and key.
    pub fn playing(&self) -> (u64, bool, f32, i32) {
        (self.a.made.id, self.queued.is_some() || self.b.is_some(), self.a.made.bpm, self.a.made.key)
    }

    /// The song the visuals show: the one that is louder in a mix.
    fn shown(&self) -> &Deck {
        match &self.b {
            Some(b) if self.meters.mixing >= 0.5 => b,
            _ => &self.a,
        }
    }

    /// What the window drops off the music thread.
    pub fn take_retired(&mut self) -> Vec<Deck> {
        self.retired.iter_mut().filter_map(Option::take).collect()
    }

    fn retire(&mut self, deck: Deck) {
        if let Some(slot) = self.retired.iter_mut().find(|s| s.is_none()) {
            *slot = Some(deck);
        }
    }

    /// What happens on a bar line of the song playing.
    fn on_bar(&mut self) {
        if let Some(next) = self.jump.take() {
            let old = std::mem::replace(&mut self.a, next);
            self.retire(old);
            if let Some(b) = self.b.take() {
                self.retire(b);
            }
            if let Some(q) = self.queued.take() {
                self.retire(q);
            }
            self.hold = Hold::Off;
            self.riser.cut();
            self.impact.strike(Sound::Pitch(40.0), 1.0, (8.0 * beat_frames(self.a.made.bpm)) as u64);
            return;
        }
        // (With the build standing at its start: the window has seen to it since the last.)
        if self.hold == Hold::Asked && self.a.drop.is_none() {
            self.hold = Hold::On(0);
        }
        // the outro: the next song comes in
        if self.set
            && self.b.is_none()
            && self.hold == Hold::Off
            && (self.a.beat() - f64::from(self.a.made.mix_out)).abs() < 0.5
            && let Some(mut deck) = self.queued.take()
        {
            deck.gains = (0.0, 0.0);
            self.b = Some(deck);
        }
    }

    /// What happens on a bar line of the held build.
    fn on_build_bar(&mut self) {
        // (The song stands at its drop by then: the window has moved it.)
        if matches!(self.hold, Hold::Letting(_)) && self.a.drop.is_some() {
            self.hold = Hold::Off;
            self.riser.cut();
        }
    }

    /// Frames from now that nothing happens over, at most `most`.
    fn span(&mut self, most: usize) -> usize {
        let bpm = self.a.made.bpm;
        let mut n = most.min(SPAN);
        match self.hold {
            Hold::On(_) | Hold::Letting(_) => {
                let (into, until) = bar_place(self.a.tension.at, bpm);
                if into < 1.0 {
                    self.on_build_bar();
                }
                let (_, until2) = bar_place(self.a.tension.at, bpm);
                n = n.min(until.max(1)).min(until2);
            }
            _ => {
                let (into, _) = bar_place(self.a.song.at, bpm);
                if into < 1.0 {
                    self.on_bar();
                }
                let (_, until) = bar_place(self.a.song.at, self.a.made.bpm);
                n = n.min(until);
            }
        }
        n.max(1)
    }

    /// The set goes on: a mix that has come round ends, and a part made again is in.
    /// (A song with nothing to follow goes round in its outro by itself.)
    fn go_on(&mut self) {
        for deck in [Some(&mut self.a), self.b.as_mut()].into_iter().flatten() {
            if let Some((_, made)) = deck.changed.take_if(|(from, _)| deck.song.out >= *from) {
                // (What it was goes with what is retired, not here.)
                let was = std::mem::replace(&mut deck.made, made);
                deck.changed = Some((u64::MAX, was));
            }
        }
        if let Some(b) = &self.b
            && b.beat() >= MIX_BARS * 4.0
            && let Some(b) = self.b.take()
        {
            let old = std::mem::replace(&mut self.a, b);
            self.a.gains = (1.0, 1.0);
            self.retire(old);
            self.riser = Riser::new(self.a.made.root as f32 + 24.0, self.a.made.seed as u32 | 1);
        }
    }

    /// `frames` frames into `out` (which holds them, interleaved, from
    /// nothing).
    fn piece(&mut self, out: &mut [f32]) {
        let frames = out.len() / 2;
        let [sa, sb, st] = &mut self.scratch;
        let (Some(sa), Some(sb), Some(st)) = (sa.get_mut(..frames * 2), sb.get_mut(..frames * 2), st.get_mut(..frames * 2)) else {
            return;
        };
        let Some(wide) = self.wide.get_mut(..frames * CHANNELS) else { return };
        let holding = matches!(self.hold, Hold::On(_) | Hold::Letting(_));
        // the gains of a mix: the new song's highs in over the first half,
        // the lows swapped over a beat in the middle, the old one's highs out
        let mut aim_a = (1.0, 1.0);
        let mut aim_b = (0.0, 0.0);
        let mut mixing = 0.0;
        if let Some(b) = &self.b {
            let beats = b.beat() as f32;
            let x = beats / (MIX_BARS as f32 * 4.0);
            let swap = smooth(beats - MIX_BARS as f32 * 2.0);
            aim_b = (smooth(x * 2.0), swap);
            aim_a = (1.0 - smooth(x * 2.0 - 1.0), 1.0 - swap);
            mixing = x.clamp(0.0, 1.0);
        }
        self.meters.mixing = mixing;
        if holding {
            st.fill(0.0);
            self.a.play(st, wide, true);
            let f = match self.hold {
                Hold::On(f) | Hold::Letting(f) => f,
                _ => 0,
            };
            let spb = 60.0 / self.a.made.bpm.max(1.0) * SR;
            let rise = (f as f32 / (32.0 * spb)).min(1.0) * 0.95;
            self.meters.build = rise;
            let cutoff = 30.0 + 450.0 * rise * rise;
            let [tl, tr] = &mut self.thin;
            for ([l, r], [x, y]) in out.as_chunks_mut::<2>().0.iter_mut().zip(st.as_chunks::<2>().0) {
                let (u, v) = self.riser.run(rise);
                *l += tl.tick(cutoff, 0.8, *x).high + u;
                *r += tr.tick(cutoff, 0.8, *y).high + v;
            }
            self.hold = match self.hold {
                Hold::On(f) => Hold::On(f + frames as u64),
                Hold::Letting(f) => Hold::Letting(f + frames as u64),
                h => h,
            };
        } else {
            sa.fill(0.0);
            self.a.play(sa, wide, false);
            mix_into(out, sa, &mut self.a, aim_a);
            if let Some(b) = &mut self.b {
                sb.fill(0.0);
                b.play(sb, wide, false);
                mix_into(out, sb, b, aim_b);
            }
            for [l, r] in out.as_chunks_mut::<2>().0 {
                let (u, v) = self.riser.run(0.0);
                *l += u;
                *r += v;
            }
        }
        let Some(st) = self.scratch.get_mut(2).and_then(|s| s.get_mut(..frames * 2)) else { return };
        st.fill(0.0);
        self.impact.render(st);
        for (o, x) in out.iter_mut().zip(st.iter()) {
            *o += x * 0.8;
        }
    }

    /// The meters from the song shown.
    fn measure(&mut self) {
        let holding = matches!(self.hold, Hold::On(_) | Hold::Letting(_));
        let deck = match &self.b {
            Some(b) if self.meters.mixing >= 0.5 => b,
            _ => &self.a,
        };
        let m = &deck.made;
        let [kick, snare, bass, lead, pad] = deck.stems.map(shown);
        self.meters.stems = Stems { kick, snare, bass, lead, pad };
        self.meters.seed = m.seed;
        self.meters.id = m.id;
        self.meters.seeds = m.seeds;
        self.meters.holding = holding;
        self.meters.beat = if holding { deck.tension.beat(m.bpm) } else { deck.beat() } as f32;
        if !holding {
            // through a build of the song's own, and the drop's first beat
            let beat = self.meters.beat;
            let at = m.cues.sections.partition_point(|s| s.0 <= beat).saturating_sub(1);
            let (start, kind) = m.cues.sections.get(at).copied().unwrap_or((0.0, compose::Kind::Intro));
            let end = m.cues.sections.get(at + 1).map_or(start + 32.0, |s| s.0);
            self.meters.build = match kind {
                compose::Kind::Build => ((beat - start) / (end - start).max(1.0)).clamp(0.0, 1.0),
                compose::Kind::Drop if beat - start < 1.0 && !m.cues.switches.contains(&start) => 1.0 - (beat - start),
                _ => 0.0,
            };
        }
    }
}

/// `dry` (a deck's sound) into `out`, its lows and highs at gains gliding
/// from the deck's to `aim`.
fn mix_into(out: &mut [f32], dry: &[f32], deck: &mut Deck, aim: (f32, f32)) {
    let frames = (out.len() / 2).max(1) as f32;
    let (h0, l0) = deck.gains;
    let [sl, sr] = &mut deck.split;
    for (i, ([l, r], [x, y])) in out.as_chunks_mut::<2>().0.iter_mut().zip(dry.as_chunks::<2>().0).enumerate() {
        let k = (i + 1) as f32 / frames;
        let hi = h0 + (aim.0 - h0) * k;
        let lo = l0 + (aim.1 - l0) * k;
        let [a, b] = sl;
        let low_l = b.run(a.run(*x));
        let [c, d] = sr;
        let low_r = d.run(c.run(*y));
        *l += (x - low_l) * hi + low_l * lo;
        *r += (y - low_r) * hi + low_r * lo;
    }
    deck.gains = aim;
}

impl synth::play::Render for Player {
    fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        let frames = out.len() / 2;
        let mut done = 0;
        while done < frames {
            self.go_on();
            let n = self.span(frames - done);
            let Some(piece) = out.get_mut(done * 2..(done + n) * 2) else { break };
            self.piece(piece);
            done += n;
        }
        self.measure();
        let decay = (-1.0 / (0.06 * SR)).exp();
        for [l, r] in out.as_chunks_mut::<2>().0 {
            let (x, y) = (dsp::soft(*l * self.gain), dsp::soft(*r * self.gain));
            let [ll, rr] = self.limiter.run([x, y]);
            (*l, *r) = (ll, rr);
            let m = (*l + *r) * 0.5;
            for (f, lv) in self.filters.iter_mut().zip(self.levels.iter_mut()) {
                let y = f.run(m).abs();
                *lv = if y > *lv { y } else { *lv * decay };
            }
            if let Some(slot) = self.ring.get_mut(self.at) {
                *slot = m;
            }
            self.at = (self.at + 1) % self.ring.len();
        }
        for (b, lv) in self.meters.bands.iter_mut().zip(self.levels) {
            *b = ((20.0 * lv.max(1e-6).log10() + 54.0) / 48.0).clamp(0.0, 1.0);
        }
        for (i, w) in self.meters.wave.iter_mut().enumerate() {
            *w = self.ring.get((self.at + i * 8) % self.ring.len()).copied().unwrap_or(0.0);
        }
    }
}

/// Song `seed` as a WAV file at `path`.
pub fn wav(seed: u64, path: &str) -> Result<(), String> {
    let made = compose::make(seed)?;
    let (name, seconds) = (made.name.clone(), made.seconds);
    let mut player = Player::single(made)?;
    let mut samples = vec![0.0f32; ((seconds + 3.0) * SR) as usize * 2];
    for piece in samples.chunks_mut(2048) {
        synth::play::Render::render(&mut player, piece);
    }
    synth::play::wav::write(std::path::Path::new(path), &samples).map_err(|e| format!("{path}: {e}"))?;
    println!("{path}: {name} ({seconds:.0} s)");
    Ok(())
}

/// `seconds` of the set from song `seed` on, as a WAV file at `path`.
#[cfg(test)]
pub fn wav_set(seed: u64, seconds: f32, path: &str) -> Result<(), String> {
    let mut j = Jukebox::start(seed, true)?;
    let mut samples = Vec::new();
    while (samples.len() as f32) < seconds * SR * 2.0 {
        j.frame(1.0 / 30.0);
        samples.append(&mut j.heard);
    }
    synth::play::wav::write(std::path::Path::new(path), &samples).map_err(|e| format!("{path}: {e}"))
}

/// Where the music is: on the speakers, or (in a script) rendered here a
/// frame's worth at a time and not heard.
enum Output {
    /// The music on the speakers; the output is held so it keeps playing.
    Live { _out: synth::play::Out, music: synth::play::Music<Player> },
    Offline(Box<Player>),
}

impl Output {
    fn with<R>(&mut self, f: impl FnOnce(&mut Player) -> R) -> Option<R> {
        match self {
            Output::Live { music, .. } => music.with(f),
            Output::Offline(p) => Some(f(p)),
        }
    }
}

/// A song asked of the worker, and what it is for.
#[derive(Clone, Copy, Debug)]
enum Job {
    /// The next of the set, after song `id`.
    Next(u64, Plan),
    /// A new song now.
    Jump(Plan),
    /// Song `id` with a part made again.
    Reroll(Plan),
}

impl Job {
    fn plan(self) -> Plan {
        match self {
            Job::Next(_, p) | Job::Jump(p) | Job::Reroll(p) => p,
        }
    }
}

type Done = (Job, Result<Made, String>);

/// Who makes the songs: a thread of its own, or (offline) the caller at once.
enum Worker {
    Thread { jobs: std::sync::mpsc::Sender<Job>, done: std::sync::mpsc::Receiver<Done> },
    Inline(Vec<Done>),
}

impl Worker {
    fn new(offline: bool) -> Worker {
        if offline {
            return Worker::Inline(Vec::new());
        }
        let (jobs, inbox) = std::sync::mpsc::channel::<Job>();
        let (outbox, done) = std::sync::mpsc::channel::<Done>();
        let spawned = std::thread::Builder::new().name("dubstep songs".into()).spawn(move || {
            while let Ok(job) = inbox.recv() {
                if outbox.send((job, compose::make_with(job.plan()))).is_err() {
                    break;
                }
            }
        });
        match spawned {
            Ok(_) => Worker::Thread { jobs, done },
            Err(_) => Worker::Inline(Vec::new()),
        }
    }

    fn ask(&mut self, job: Job) {
        match self {
            Worker::Thread { jobs, .. } => {
                if let Err(e) = jobs.send(job) {
                    eprintln!("dubstep: the song maker is gone: {e}");
                }
            }
            Worker::Inline(done) => done.push((job, compose::make_with(job.plan()))),
        }
    }

    fn done(&mut self) -> Vec<Done> {
        match self {
            Worker::Thread { done, .. } => done.try_iter().collect(),
            Worker::Inline(done) => std::mem::take(done),
        }
    }
}

/// What the jukebox knows of a song it made.
struct Known {
    id: u64,
    name: String,
    bpm: f32,
    cues: Arc<compose::Cues>,
    tension: Arc<compose::Cues>,
}

/// The music, as the window sees it: it makes the songs, plays them as
/// one endless set, takes the window's controls and answers what is
/// playing. The window calls [`Jukebox::frame`] once a frame.
pub struct Jukebox {
    /// The last song seed of the set.
    seed: u64,
    output: Output,
    worker: Worker,
    known: Vec<Known>,
    ids: u64,
    /// The song a next one was asked for.
    asked: Option<u64>,
    /// Offline: frames owed (a frame's fraction), and what was rendered.
    owed: f64,
    heard: Vec<f32>,
}

impl Jukebox {
    /// Starts at song `seed`: on the speakers, or offline in a script.
    pub fn start(seed: u64, offline: bool) -> Result<Jukebox, String> {
        let (mut known, mut ids) = (Vec::new(), 0);
        let first = register(&mut known, &mut ids, compose::make(seed)?);
        let player = Player::new(Deck::new(first, 0.0)?);
        let output = if offline {
            Output::Offline(Box::new(player))
        } else {
            let out = synth::play::Out::start();
            let music = out.music(player);
            Output::Live { _out: out, music }
        };
        Ok(Jukebox { seed, output, worker: Worker::new(offline), known, ids, asked: None, owed: 0.0, heard: Vec::new() })
    }

    /// Takes a control from the window.
    pub fn control(&mut self, c: Control) {
        let meters = self.output.with(|p| (p.meters.id, p.shown().made.plan));
        match c {
            Control::NewSong => {
                self.seed = self.seed.wrapping_add(1);
                self.worker.ask(Job::Jump(Plan::of(self.seed)));
            }
            Control::Build(on) => {
                self.output.with(|p| p.hold(on));
            }
            Control::Reroll(part) => {
                if let Some((_, plan)) = meters {
                    self.worker.ask(Job::Reroll(Plan { seeds: plan.seeds.reroll(part.reroll()), ..plan }));
                }
            }
            Control::Save => {
                if let Some((id, Plan { seeds, .. })) = meters {
                    let name = self.known.iter().find(|k| k.id == id).map_or("", |k| k.name.as_str());
                    if let Err(e) = save(seeds, name) {
                        eprintln!("dubstep: saving song {}: {e}", seeds.song);
                    }
                }
            }
        }
        self.take_done();
    }

    /// Hands what the worker made to the player.
    fn take_done(&mut self) {
        for (job, made) in self.worker.done() {
            let made = match made {
                Ok(m) => register(&mut self.known, &mut self.ids, m),
                Err(e) => {
                    eprintln!("dubstep: song {}: {e}", job.plan().seeds.song);
                    continue;
                }
            };
            // (Made ready here, on the window's side; the music goes on meanwhile.)
            let deck = match job {
                Job::Next(..) => Deck::new(made, 0.0),
                // in where the beat comes in
                Job::Jump(_) => Deck::new(made, 32.0),
                Job::Reroll(_) => {
                    if let Some(Err(e)) = self.output.with(|p| p.reroll(made)) {
                        eprintln!("dubstep: a part made again: {e}");
                    }
                    continue;
                }
            };
            let deck = match deck {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("dubstep: song {}: {e}", job.plan().seeds.song);
                    continue;
                }
            };
            let refused = self.output.with(move |p| match job {
                Job::Next(id, _) if p.a.made.id != id => Some(deck),
                Job::Next(..) => {
                    p.queue(deck);
                    None
                }
                _ => {
                    p.jump(deck);
                    None
                }
            });
            drop(refused);
        }
    }

    /// A frame of `dt` seconds: offline, the music rendered for it; the
    /// next song asked for, what the worker made handed on.
    pub fn frame(&mut self, dt: f32) {
        if let Output::Offline(p) = &mut self.output {
            self.owed += f64::from(dt.max(0.0)) * f64::from(SR);
            let frames = self.owed.floor() as usize;
            self.owed -= frames as f64;
            let start = self.heard.len();
            self.heard.resize(start + frames * 2, 0.0);
            if let Some(slice) = self.heard.get_mut(start..) {
                synth::play::Render::render(p.as_mut(), slice);
            }
            if self.heard.len() > SR as usize * 2 * 10 {
                // (kept only for whoever reads it each frame)
                let cut = self.heard.len() - SR as usize * 2 * 10;
                self.heard.drain(..cut);
            }
        }
        self.take_done();
        if let Some(Err(e)) = self.output.with(Player::ready) {
            eprintln!("dubstep: {e}");
        }
        let state = self.output.with(|p| (p.playing(), p.take_retired()));
        let Some(((id, has_next, bpm, key), retired)) = state else { return };
        drop(retired);
        if !has_next && self.asked != Some(id) {
            self.asked = Some(id);
            self.seed = self.seed.wrapping_add(1);
            // a key that fits: the same, a fourth or a fifth up
            let step = [0, 5, 7].get((self.seed % 3) as usize).copied().unwrap_or(0);
            self.worker.ask(Job::Next(id, Plan { bpm: Some(bpm), key: Some(key + step), ..Plan::of(self.seed) }));
            self.take_done();
        }
    }

    /// What is playing.
    pub fn snapshot(&mut self) -> Option<Snapshot> {
        let meters = self.output.with(|p| p.meters.clone())?;
        let k = self.known.iter().find(|s| s.id == meters.id)?;
        let cues = if meters.holding { k.tension.clone() } else { k.cues.clone() };
        Some(Snapshot { name: k.name.clone(), bpm: k.bpm, cues, meters })
    }
}

/// Gives `made` the next id and keeps its cues in `known`.
fn register(known: &mut Vec<Known>, ids: &mut u64, mut made: Made) -> Made {
    *ids += 1;
    made.id = *ids;
    known.push(Known { id: made.id, name: made.name.clone(), bpm: made.bpm, cues: made.cues.clone(), tension: made.tension_cues.clone() });
    if known.len() > 8 {
        known.remove(0);
    }
    made
}

/// Appends `seeds` (and the song's name) to the saved songs.
fn save(seeds: Seeds, name: &str) -> Result<(), String> {
    use std::io::Write as _;
    let Some(dir) = window::data_dir("dubstep") else { return Ok(()) };
    let path = dir.join("saved.txt");
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    writeln!(f, "song {} bass {} drums {} melody {}  {name}", seeds.song, seeds.bass, seeds.drums, seeds.melody).map_err(|e| format!("{}: {e}", path.display()))
}

/// Scratch: a set with keys pressed at set times.
pub fn wav_keys(seed: u64, path: &str) -> Result<(), String> {
    let keys = [
        (25.0, Control::NewSong),
        (70.0, Control::Build(true)),
        (90.0, Control::Build(false)),
        (110.0, Control::Reroll(Part::Bass)),
    ];
    let mut j = Jukebox::start(seed, true)?;
    let mut samples: Vec<f32> = Vec::new();
    let (mut next, mut was) = (0, (0, false));
    while samples.len() < (SR * 2.0 * 270.0) as usize {
        let t = samples.len() as f32 / SR / 2.0;
        if let Some((at, key)) = keys.get(next)
            && t >= *at
        {
            j.control(*key);
            next += 1;
        }
        j.frame(1.0 / 30.0);
        samples.append(&mut j.heard);
        if let Some(s) = j.snapshot() {
            let now = (s.meters.id, s.meters.holding);
            if now != was {
                println!("SET {t:6.1} s: song {} {} holding {} beat {:.1} mixing {:.2}", now.0, s.name, now.1, s.meters.beat, s.meters.mixing);
                was = now;
            }
        }
    }
    synth::play::wav::write(std::path::Path::new(path), &samples).map_err(|e| format!("{path}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready(made: Made, beat: f64) -> Deck {
        Deck::new(made, beat).unwrap_or_else(|e| panic!("{e}"))
    }

    fn loudest(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0f32, |m, x| m.max(x.abs()))
    }

    #[test]
    fn the_set_never_goes_silent_across_a_song_change() {
        let first = compose::make(3).unwrap_or_else(|e| panic!("{e}"));
        let mut next = compose::make_with(Plan { bpm: Some(first.bpm), key: Some(first.key), ..Plan::of(4) }).unwrap_or_else(|e| panic!("{e}"));
        next.id = 2;
        let from = f64::from(first.mix_out) - 4.0;
        let mut p = Player::new(ready(first, from));
        p.queue(ready(next, 0.0));
        // a bar before the mix to a bar after it ends, a quarter second at a time
        let seconds = (MIX_BARS * 4.0 + 8.0) * 60.0 / f64::from(p.a.made.bpm);
        let mut buf = vec![0.0f32; (SR / 4.0) as usize * 2];
        let mut quiet = 0;
        let mut ids = Vec::new();
        let (mut kick, mut bass) = (0.0f32, 0.0f32);
        for _ in 0..(seconds * 4.0) as usize {
            synth::play::Render::render(&mut p, &mut buf);
            assert!(buf.iter().all(|s| s.is_finite() && s.abs() < 1.0));
            if loudest(&buf) < 0.02 {
                quiet += 1;
            }
            ids.push(p.meters.id);
            kick = kick.max(p.meters.stems.kick);
            bass = bass.max(p.meters.stems.bass);
        }
        assert!(kick > 0.5 && bass > 0.3, "{kick} {bass}");
        assert_eq!(quiet, 0);
        assert_eq!(ids.last().copied(), Some(2));
        assert!(p.b.is_none());
    }

    #[test]
    fn a_jump_cuts_to_the_new_song_on_the_bar_and_a_reroll_swaps_the_part() {
        let mut p = Player::new(ready(compose::make(5).unwrap_or_else(|e| panic!("{e}")), 0.0));
        let mut buf = vec![0.0f32; 4096];
        synth::play::Render::render(&mut p, &mut buf);
        let mut other = compose::make(6).unwrap_or_else(|e| panic!("{e}"));
        other.id = 9;
        p.jump(ready(other, 32.0));
        for _ in 0..60 {
            synth::play::Render::render(&mut p, &mut buf);
        }
        assert_eq!(p.meters.id, 9);
        let seeds = p.meters.seeds;
        let mut bass = compose::make_with(Plan { seeds: seeds.reroll(Reroll::Bass), ..Plan::of(6) }).unwrap_or_else(|e| panic!("{e}"));
        bass.id = 10;
        p.reroll(bass).unwrap_or_else(|e| panic!("{e}"));
        for _ in 0..60 {
            synth::play::Render::render(&mut p, &mut buf);
            assert!(buf.iter().all(|s| s.is_finite() && s.abs() < 1.0));
        }
        assert_eq!(p.meters.id, 10);
        assert_ne!(p.meters.seeds.bass, seeds.bass);
        assert_eq!(p.meters.seeds.drums, seeds.drums);
    }

    /// A new bass for a song that was jumped to: the song is the same but for its bass.
    #[test]
    fn a_part_made_again_leaves_the_song_as_it_is() {
        let mut j = Jukebox::start(12, true).unwrap_or_else(|e| panic!("{e}"));
        let mut song = |keys: &[(u32, Control)], seconds: u32| {
            for f in 0..seconds * 30 {
                for (_, c) in keys.iter().filter(|k| k.0 * 30 == f) {
                    j.control(*c);
                }
                j.frame(1.0 / 30.0);
            }
            j.output.with(|p| (p.a.made.id, p.a.made.mix_out, p.a.made.cues.clone())).unwrap_or_else(|| panic!("no music"))
        };
        let (id, out, cues) = song(&[(1, Control::NewSong)], 6);
        let (again, same_out, same) = song(&[(0, Control::Reroll(Part::Bass))], 5);
        assert!(id > 1 && again > id, "{id} {again}");
        assert_eq!((out, &cues.kicks, &cues.sections), (same_out, &same.kicks, &same.sections));
        assert_ne!(cues.wubs, same.wubs);
    }

    /// A build held past its eight bars goes on sounding.
    #[test]
    fn a_build_held_long_does_not_fall_silent() {
        let mut p = Player::new(ready(compose::make(13).unwrap_or_else(|e| panic!("{e}")), 64.0));
        let mut buf = vec![0.0f32; (SR / 2.0) as usize * 2];
        p.hold(true);
        let mut quietest = f32::MAX;
        for k in 0..60 {
            synth::play::Render::render(&mut p, &mut buf);
            p.ready().unwrap_or_else(|e| panic!("{e}"));
            if k > 10 {
                quietest = quietest.min(loudest(&buf));
            }
        }
        assert!(p.meters.holding && quietest > 0.1, "{quietest}");
    }

    /// A jump, a held build with its drop, and a mix: nothing of it allocates or frees on
    /// the music thread.
    #[test]
    fn the_music_thread_leaves_memory_alone() {
        let song = |n| compose::make(n).unwrap_or_else(|e| panic!("{e}"));
        let mut p = Player::new(ready(song(5), 0.0));
        let mut buf = vec![0.0f32; 2 * 512];
        let mut play = |p: &mut Player, seconds: f32| {
            let before = assert_no_alloc::violation_count();
            for _ in 0..(seconds * SR / 512.0) as usize {
                assert_no_alloc::assert_no_alloc(|| synth::play::Render::render(p, &mut buf));
                p.ready().unwrap_or_else(|e| panic!("{e}"));
            }
            assert_eq!(assert_no_alloc::violation_count(), before);
        };
        let next = song(6);
        let mix = f64::from(next.mix_out) - 8.0;
        p.jump(ready(next, mix));
        play(&mut p, 3.0);
        p.hold(true);
        play(&mut p, 5.0);
        p.hold(false);
        play(&mut p, 4.0);
        let next = song(7);
        let mix = f64::from(next.mix_out) - 8.0;
        p.jump(ready(next, mix));
        play(&mut p, 2.0);
        p.queue(ready(song(8), 0.0));
        play(&mut p, 32.0);
        assert!(p.b.is_none() && p.queued.is_none(), "it has mixed");
    }

    #[test]
    fn a_held_build_rises_and_drops_on_release() {
        let mut p = Player::new(ready(compose::make(8).unwrap_or_else(|e| panic!("{e}")), 0.0));
        let mut buf = vec![0.0f32; 4096];
        p.hold(true);
        for _ in 0..200 {
            synth::play::Render::render(&mut p, &mut buf);
            p.ready().unwrap_or_else(|e| panic!("{e}"));
        }
        assert!(p.meters.holding);
        assert!(p.meters.build > 0.3, "{}", p.meters.build);
        p.hold(false);
        for _ in 0..60 {
            synth::play::Render::render(&mut p, &mut buf);
        }
        assert!(!p.meters.holding);
        let drops = p.a.made.cues.drops();
        assert!(drops.iter().any(|d| p.meters.beat >= *d && p.meters.beat < d + 8.0), "{} {drops:?}", p.meters.beat);
    }

    /// Renders a stretch of the set for listening: `DUB_SET_WAV=path
    /// DUB_SET_SECONDS=480 cargo test -p film -- --ignored a_set_for_listening`.
    #[test]
    #[ignore]
    fn a_set_for_listening() {
        let path = std::env::var("DUB_SET_WAV").unwrap_or_else(|_| panic!("DUB_SET_WAV not set"));
        let seconds = std::env::var("DUB_SET_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(480.0);
        let seed = std::env::var("DUB_SET_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
        wav_set(seed, seconds, &path).unwrap_or_else(|e| panic!("{e}"));
    }
}
