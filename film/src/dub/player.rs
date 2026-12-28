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

use super::compose::{self, BANK, BELL, BIG_SNARE, CHORDS, KICK, LEAD, Made, PAD, PLUCK, Plan, Reroll, SNARE, SUB, Seeds};
use crate::voices::{Riser, Sweep};
use dsp::{Biquad, Part as DspPart, SR, Svf};
use synth::score::{Sound, Voice};
use std::sync::Arc;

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

    /// The tracks it is.
    fn tracks(self) -> std::ops::RangeInclusive<u64> {
        match self {
            Part::Bass => BANK..=SUB,
            Part::Drums => KICK..=compose::FX,
            Part::Melody => LEAD..=PLUCK,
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

/// A song on the player, and how much of its lows and highs is heard.
struct Deck {
    made: Made,
    /// Two low-passes a side: the lows, the highs being what is left.
    split: [[Biquad; 2]; 2],
    gains: (f32, f32),
}

impl Deck {
    fn new(made: Made) -> Deck {
        let lp = Biquad::lowpass(SR, 160.0, std::f32::consts::FRAC_1_SQRT_2);
        Deck { made, split: [[lp; 2]; 2], gains: (1.0, 1.0) }
    }

    fn beat(&self) -> f64 {
        self.made.seq.beat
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

/// Frames into the bar at `beat` (of a song at `bpm`), and frames to the
/// next bar line.
fn bar_place(beat: f64, bpm: f32) -> (f64, usize) {
    let spb = 60.0 / f64::from(bpm.max(1.0)) * f64::from(SR);
    let bar = 4.0 * spb;
    let into = (beat * spb).rem_euclid(bar);
    (into, (bar - into).ceil().max(1.0) as usize)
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
    /// The next song of the set, made and waiting.
    pub queued: Option<Made>,
    /// An endless set (else one song and silence).
    set: bool,
    jump: Option<Made>,
    reroll: Option<(Part, Made)>,
    hold: Hold,
    /// What the music thread let go of, for the window to drop.
    retired: [Option<Made>; 6],
    riser: Riser,
    impact: Sweep,
    /// The held build's rising high-pass.
    thin: [Svf; 2],
    gain: f32,
    limiter: dsp::Limiter,
    scratch: [[f32; SPAN * 2]; 3],
    filters: [Biquad; BANDS],
    levels: [f32; BANDS],
    ring: [f32; WAVE * 8],
    at: usize,
    pub meters: Meters,
}

impl Player {
    pub fn new(made: Made) -> Player {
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
            a: Deck::new(made),
            b: None,
            queued: None,
            set: true,
            jump: None,
            reroll: None,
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
            filters,
            levels: [0.0; BANDS],
            ring: [0.0; WAVE * 8],
            at: 0,
            meters,
        }
    }

    /// One song and then silence: no set.
    pub fn single(made: Made) -> Player {
        Player { set: false, ..Player::new(made) }
    }

    /// Mixes `made` in when this song's outro comes.
    pub fn queue(&mut self, made: Made) {
        if let Some(old) = self.queued.replace(made) {
            self.retire(old);
        }
    }

    /// Plays `made` from the next bar, cutting what plays.
    pub fn jump(&mut self, made: Made) {
        if let Some(old) = self.jump.replace(made) {
            self.retire(old);
        }
    }

    /// Swaps `part` of the song playing for `made`'s on the next bar.
    pub fn reroll(&mut self, part: Part, made: Made) {
        if let Some((_, old)) = self.reroll.replace((part, made)) {
            self.retire(old);
        }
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

    /// What the window drops off the music thread.
    pub fn take_retired(&mut self) -> Vec<Made> {
        self.retired.iter_mut().filter_map(Option::take).collect()
    }

    fn retire(&mut self, made: Made) {
        if let Some(slot) = self.retired.iter_mut().find(|s| s.is_none()) {
            *slot = Some(made);
        }
    }

    /// What happens on a bar line of the song playing.
    fn on_bar(&mut self) {
        if let Some(made) = self.jump.take() {
            let mut deck = Deck::new(made);
            // in where the beat comes in
            deck.made.seq.seek(32.0);
            let old = std::mem::replace(&mut self.a, deck);
            self.retire(old.made);
            if let Some(b) = self.b.take() {
                self.retire(b.made);
            }
            if let Some(q) = self.queued.take() {
                self.retire(q);
            }
            self.hold = Hold::Off;
            self.riser.cut();
            let spb = 60.0 / self.a.made.bpm.max(1.0) * SR;
            self.impact.strike(Sound::Pitch(40.0), 1.0, (8.0 * spb) as u64);
            return;
        }
        if let Some((part, mut made)) = self.reroll.take() {
            let song = made.seeds.song;
            let deck = match &mut self.b {
                Some(b) if b.made.seeds.song == song => Some(b),
                _ if self.a.made.seeds.song == song => Some(&mut self.a),
                _ => None,
            };
            if let Some(deck) = deck {
                swap_part(&mut deck.made, &mut made, part);
            }
            self.retire(made);
        }
        if self.hold == Hold::Asked {
            let t = &mut self.a.made.tension;
            t.seek(0.0);
            t.playing = true;
            self.hold = Hold::On(0);
        }
        // the outro: the next song comes in
        if self.set
            && self.b.is_none()
            && self.hold == Hold::Off
            && (self.a.beat() - f64::from(self.a.made.mix_out)).abs() < 0.5
            && let Some(next) = self.queued.take()
        {
            let mut deck = Deck::new(next);
            deck.gains = (0.0, 0.0);
            self.b = Some(deck);
        }
    }

    /// What happens on a bar line of the held build.
    fn on_build_bar(&mut self) {
        if let Hold::Letting(_) = self.hold {
            let beat = self.a.beat() as f32;
            let drops = self.a.made.cues.drops();
            let to = drops.iter().copied().find(|&d| d > beat).or(drops.first().copied()).unwrap_or(0.0);
            self.a.made.seq.seek(f64::from(to));
            self.a.made.tension.playing = false;
            self.a.made.tension.seek(0.0);
            self.hold = Hold::Off;
            self.riser.cut();
        } else if self.a.made.tension.beat >= 31.9 {
            // hold the last two bars for as long as it is held
            self.a.made.tension.seek(24.0);
        }
    }

    /// Frames from now that nothing happens over, at most `most`.
    fn span(&mut self, most: usize) -> usize {
        let bpm = self.a.made.bpm;
        let mut n = most.min(SPAN);
        match self.hold {
            Hold::On(_) | Hold::Letting(_) => {
                let (into, until) = bar_place(self.a.made.tension.beat, bpm);
                if into < 1.0 {
                    self.on_build_bar();
                }
                let (_, until2) = bar_place(self.a.made.tension.beat, bpm);
                n = n.min(until.max(1)).min(until2);
            }
            _ => {
                let (into, _) = bar_place(self.a.beat(), bpm);
                if into < 1.0 {
                    self.on_bar();
                }
                let (_, until) = bar_place(self.a.beat(), self.a.made.bpm);
                n = n.min(until);
            }
        }
        n.max(1)
    }

    /// The set goes on: a mix that has come round ends, a song that has
    /// ended with nothing to follow plays its outro again.
    fn go_on(&mut self) {
        if let Some(b) = &self.b
            && b.beat() >= MIX_BARS * 4.0
            && let Some(b) = self.b.take()
        {
            let old = std::mem::replace(&mut self.a, b);
            self.a.gains = (1.0, 1.0);
            self.retire(old.made);
            self.riser = Riser::new(self.a.made.root as f32 + 24.0, self.a.made.seed as u32 | 1);
        }
        if self.set && self.b.is_none() && !self.a.made.seq.playing && self.hold == Hold::Off {
            if let Some(next) = self.queued.take() {
                let old = std::mem::replace(&mut self.a, Deck::new(next));
                self.retire(old.made);
            } else {
                let from = f64::from(self.a.made.mix_out);
                self.a.made.seq.seek(from);
                self.a.made.seq.playing = true;
            }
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
            synth::play::Render::render(&mut self.a.made.tension, st);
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
            synth::play::Render::render(&mut self.a.made.seq, sa);
            mix_into(out, sa, &mut self.a, aim_a);
            if let Some(b) = &mut self.b {
                sb.fill(0.0);
                synth::play::Render::render(&mut b.made.seq, sb);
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
        let seq = if holding { &m.tension } else { &m.seq };
        let level = |id: u64| seq.meter(id).unwrap_or(0.0);
        self.meters.stems = Stems {
            kick: shown(level(KICK)),
            snare: shown(level(SNARE).max(level(BIG_SNARE))),
            bass: shown(seq.group_meter("bass").unwrap_or(0.0)),
            lead: shown(level(LEAD).max(level(CHORDS)).max(level(BELL)).max(level(compose::PLUCK))),
            pad: shown(level(PAD)),
        };
        self.meters.seed = m.seed;
        self.meters.id = m.id;
        self.meters.seeds = m.seeds;
        self.meters.holding = holding;
        self.meters.beat = seq.beat as f32;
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

/// `new`'s `part` into `old` (and `old`'s out into `new`, to be dropped
/// off the music thread); `old` is the new song from then on. Taking a
/// track out and putting one in allocates nothing.
fn swap_part(old: &mut Made, new: &mut Made, part: Part) {
    for id in part.tracks() {
        let (Some(at_old), Some(at_new)) = (old.seq.tracks.iter().position(|t| t.id == id), new.seq.tracks.iter().position(|t| t.id == id)) else {
            continue;
        };
        if let (Some((was, _)), Some((comes, _))) = (old.seq.remove(id), new.seq.remove(id)) {
            old.seq.add(at_old, comes);
            new.seq.add(at_new, was);
        }
    }
    std::mem::swap(&mut old.cues, &mut new.cues);
    std::mem::swap(&mut old.seeds, &mut new.seeds);
    std::mem::swap(&mut old.id, &mut new.id);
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
    let mut player = Player::single(made);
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
    Reroll(Part, Plan),
}

impl Job {
    fn plan(self) -> Plan {
        match self {
            Job::Next(_, p) | Job::Jump(p) | Job::Reroll(_, p) => p,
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
        let player = Player::new(first);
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
        let meters = self.output.with(|p| (p.meters.id, p.meters.seeds, p.a.made.bpm, p.a.made.key));
        match c {
            Control::NewSong => {
                self.seed = self.seed.wrapping_add(1);
                self.worker.ask(Job::Jump(Plan::of(self.seed)));
            }
            Control::Build(on) => {
                self.output.with(|p| p.hold(on));
            }
            Control::Reroll(part) => {
                if let Some((_, seeds, bpm, key)) = meters {
                    let plan = Plan { seeds: seeds.reroll(part.reroll()), bpm: Some(bpm), key: Some(key) };
                    self.worker.ask(Job::Reroll(part, plan));
                }
            }
            Control::Save => {
                if let Some((id, seeds, ..)) = meters {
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
            let refused = self.output.with(move |p| match job {
                Job::Next(id, _) if p.a.made.id == id => {
                    p.queue(made);
                    None
                }
                Job::Jump(_) => {
                    p.jump(made);
                    None
                }
                Job::Reroll(part, _) => {
                    p.reroll(part, made);
                    None
                }
                Job::Next(..) => Some(made),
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

    fn loudest(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0f32, |m, x| m.max(x.abs()))
    }

    #[test]
    fn the_set_never_goes_silent_across_a_song_change() {
        let first = compose::make(3).unwrap_or_else(|e| panic!("{e}"));
        let mut next = compose::make_with(Plan { bpm: Some(first.bpm), key: Some(first.key), ..Plan::of(4) }).unwrap_or_else(|e| panic!("{e}"));
        next.id = 2;
        let from = f64::from(first.mix_out) - 4.0;
        let mut p = Player::new(first);
        p.a.made.seq.seek(from);
        p.queue(next);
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
        let mut p = Player::new(compose::make(5).unwrap_or_else(|e| panic!("{e}")));
        let mut buf = vec![0.0f32; 4096];
        synth::play::Render::render(&mut p, &mut buf);
        let mut other = compose::make(6).unwrap_or_else(|e| panic!("{e}"));
        other.id = 9;
        p.jump(other);
        for _ in 0..60 {
            synth::play::Render::render(&mut p, &mut buf);
        }
        assert_eq!(p.meters.id, 9);
        let seeds = p.meters.seeds;
        let mut bass = compose::make_with(Plan { seeds: seeds.reroll(Reroll::Bass), ..Plan::of(6) }).unwrap_or_else(|e| panic!("{e}"));
        bass.id = 10;
        p.reroll(Part::Bass, bass);
        for _ in 0..60 {
            synth::play::Render::render(&mut p, &mut buf);
            assert!(buf.iter().all(|s| s.is_finite() && s.abs() < 1.0));
        }
        assert_eq!(p.meters.id, 10);
        assert_ne!(p.meters.seeds.bass, seeds.bass);
        assert_eq!(p.meters.seeds.drums, seeds.drums);
    }

    #[test]
    fn a_held_build_rises_and_drops_on_release() {
        let mut p = Player::new(compose::make(8).unwrap_or_else(|e| panic!("{e}")));
        let mut buf = vec![0.0f32; 4096];
        p.hold(true);
        for _ in 0..200 {
            synth::play::Render::render(&mut p, &mut buf);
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
