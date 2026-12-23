//! The door: what a game drives music with.
//!
//! A game picks its players ([`Band`]: a composer and a player for each
//! chair, from any genre's band) and [`Music::start`] plays their songs,
//! one after another: when a song has played through, the next takes over
//! by itself. Each song is written and lowered to a song of the new engine
//! on a worker thread ([`Band::write`] says what one is), the next always
//! ahead of time. A song made for a band the game has left is kept for
//! when it comes back, and the game may say which bands it expects
//! ([`Music::expect`]): a song of each is made ahead too, so a change of
//! band has its song at once.
//!
//! The game states targets and the door plans the way there:
//! - [`Music::set`] pushes a parameter's target (0 to 1). Parameters glide
//!   to their targets over [`Music::pace`] bars (four unless said):
//!   - [`Param::Intensity`]: how full the line-up is and how hard it
//!     plays. Each chair comes in at the intensity its band gives it
//!     ([`Band::joins`]), fading, so the band fills one chair after
//!     another as the intensity glides up and thins as it falls. No
//!     section is emptied by it: of the chairs that sound in a section,
//!     the one that joins first plays it whatever the intensity.
//!   - [`Param::Place`]: how much room is heard around the band.
//!   - [`Param::Speed`]: the tempo around the song's own ([`SWING`] either
//!     way). A song's tempo is written into it: the speed is heard from
//!     the next song written.
//! - A song takes over from the one playing on a bar line of it, to the
//!   frame: on the next line ([`Music::next_song`]), on the line the
//!   section playing ends on ([`Music::end_song`]), or where the song
//!   ends. One engine plays the songs, so two are never heard at once:
//!   the old one is let go over the last beat before the line (less, at a
//!   pace under a quarter of a bar) and the new one begins on the line
//!   whole, its chairs where the intensity has them.
//! - [`Music::band`] changes who writes and plays the songs to come.
//! - Only a hit is sudden, when the game asks for it now.
//!
//! A game's events are hits on a chair ([`Music::hit`]): the instrument
//! the chair's player names for its strokes ([`Player::strikes`]), on an
//! engine of its own on the sound card's thread, at once or on the next
//! sixteenth, beat or bar. A hit sounds from the door's first frame: it
//! does not wait for a song, or for a song that has the chair.
//! [`Music::beat`] reads the bar, beat and level back as they are heard,
//! and [`Music::struck`] the notes the band started.
//!
//! A game whose events keep a time of their own (a step, a landing it
//! sees coming) says so:
//! - a hit on an exact frame ahead ([`When::At`]), under a [`Mark`] it
//!   may move or take back until it sounds ([`Music::hit_marked`],
//!   [`Music::take_back`]), and when it sounded read back
//!   ([`Music::sounded`]);
//! - the music's beat kept on the game's own ([`Music::follow`]): songs
//!   are written at the game's tempo (as nearly as their writer can), and
//!   the deck plays them as a tape at the speed that makes up the rest and
//!   brings the beat onto the game's, never by a jump;
//! - a chair held open or shut over and above the intensity
//!   ([`Music::hold`]): a lead that plays only while something lasts.
//!
//! Three threads: the game's (everything a game calls: it owns the
//! engines' hosts, hands songs over through their rings and never waits on
//! the other two), the music thread (`deck`: the songs' engine, rendered
//! ahead) and the sound card's (`hits`: the hits' engine). Neither of the
//! last two waits, allocates or frees: what they are told and tell is
//! numbers, and what the engines let go of comes back to the game's
//! thread to be freed.

mod deck;
mod hits;
mod write;

#[cfg(test)]
mod tests;

pub use write::{
    BAROQUE, BLACK_METAL, Band, Composer, DUNGEON_SYNTH, Genre, Player, SWING, Scale, Section,
    Setting, Sheet, Strike, Voice,
};

/// The chairs of a band, by their numbers: the place each of a genre's
/// five players has ([`Genre::players`]).
pub mod chair {
    pub const DRUMS: usize = 0;
    pub const BASS: usize = 1;
    pub const RIFF: usize = 2;
    pub const PAD: usize = 3;
    pub const LEAD: usize = 4;
}

/// The chairs a band has.
pub const CHAIRS: usize = 5;

use crate::pattern::lower::LEVELS;
use deck::{Deck, NEVER, Place, Shared};
use hits::Hits;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use synth::mixer::{Config, Host};
use synth::play::Out;
use synth::play::time::Clock;
use synth::song::{EngineFrame, SongFrame};
use write::{Asked, Written, fold};

/// Tests count allocations inside `assert_no_alloc` scopes (the sound
/// card's and the music thread's paths); everywhere else this passes
/// straight on.
pub use hits::{MARKS, QUEUE};

/// Songs kept ready for bands the game is not playing ([`Music::expect`],
/// a band left).
pub const KEPT_SONGS: usize = 4;
/// The most the deck's speed is bent, as a share of it, to bring the beat
/// round to the game's ([`Music::follow`]), and the beats it takes to come
/// most of the way.
pub const BEND: f32 = 0.12;
pub const CATCH: f32 = 4.0;
/// Engine frames a song is handed over ahead of the line it lands on.
const MARGIN: u64 = 4096;
/// The notes [`Music::struck`] gives of one frame at most.
const STRUCK: usize = 256;

/// What a game pushes ([`Music::set`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Param {
    Intensity,
    Place,
    Speed,
}

/// When a hit lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Now,
    Sixteenth,
    Beat,
    Bar,
    /// On this music frame, as the output counts them ([`Out::heard`],
    /// [`synth::play::time::Clock::now`]): to the frame, or at once when it has
    /// gone by; not at all when it went by more than a quarter of a second
    /// ago.
    At(u64),
}

/// How a game event happened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// 0 to 1.
    pub loud: f32,
    /// -1 left to 1 right. (A chair has one place at a time: its newest
    /// hit's.)
    pub pan: f32,
    /// 0 at the ear to 1 at the edge of hearing: quieter.
    pub far: f32,
    /// 0 to 1: where in the chair's range (a pitched chair's chord tone
    /// over two octaves, a drum's tuning).
    pub high: f32,
    /// For a chair of drums, which of them, as [`Voice::drum`] numbers
    /// them.
    pub drum: u8,
}

impl Default for Hit {
    fn default() -> Hit {
        Hit {
            loud: 1.0,
            pan: 0.0,
            far: 0.0,
            high: 0.5,
            drum: 0,
        }
    }
}

/// A hit that may yet be moved or taken back ([`Music::hit_marked`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark(u32);

/// The game's own time, for the music to keep ([`Music::follow`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Time {
    /// A music frame ([`Out::heard`]'s count) that is on a beat...
    pub at: u64,
    /// ... and the game's tempo from there.
    pub bpm: f32,
    /// The beats the music's own must come round in to meet the game's:
    /// 1 any beat, 2 every other one, 4 the bar line.
    pub every: f32,
}

/// Where the music is, as it is heard.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beat {
    /// The bar (0 the first) and the beat in it (0 up to 4).
    pub bar: u32,
    pub beat: f32,
    /// How far through the beat, 0 up to 1.
    pub phase: f32,
    /// The tempo as it is heard.
    pub bpm: f32,
    /// The section of the form the bar is in.
    pub section: usize,
    /// The bar's chord, as its pitch classes (bit `k`: pitch class `k`).
    pub chord: u16,
    /// The loudest sample lately, 0 to 1.
    pub level: f32,
    pub playing: bool,
}

/// A value on its way to a target.
#[derive(Clone, Copy)]
struct Glide {
    now: f32,
    to: f32,
    /// What it moves by in a bar (0: at once).
    bars: f32,
}

impl Glide {
    fn step(&mut self, bars: f32) {
        let by = if self.bars > 0.0 {
            bars / self.bars
        } else {
            f32::INFINITY
        };
        self.now += (self.to - self.now).clamp(-by, by);
    }
}

/// A song the engine has been handed.
struct Playing {
    song: Arc<Written>,
    /// The engine frame its first frame is (or would be) on, and the one
    /// it takes over on.
    origin: i64,
    line: u64,
    /// The bank of level words it has.
    bank: usize,
}

impl Playing {
    /// The beat of the song engine frame `engine` is.
    fn beats(&self, engine: f64) -> f64 {
        let frame = engine - self.origin as f64 - self.song.song.latency() as f64;
        frame * 4.0 / self.song.bar_frames()
    }

    /// The engine frame beat `beats` of the song is heard on.
    fn engine(&self, beats: f64) -> f64 {
        let frame = beats * self.song.bar_frames() / 4.0;
        frame + self.origin as f64 + self.song.song.latency() as f64
    }

    /// The bar being rendered when `pulled` engine frames are.
    fn bar(&self, pulled: u64) -> u32 {
        let frame = (pulled as i64 - self.origin).max(0) as f64;
        (frame / self.song.bar_frames()) as u32
    }

    /// The engine frame bar `bar` starts on.
    fn bar_line(&self, bar: u32) -> u64 {
        (self.origin + self.song.bar_frame(bar) as i64).max(0) as u64
    }
}

/// A song for the worker to make, and one made.
struct Job {
    band: Band,
    seed: u64,
    asked: Asked,
}

struct Made {
    band: Band,
    song: Result<Written, String>,
}

/// A game's music.
pub struct Music {
    out: Out,
    clock: Clock,
    host: Option<Host>,
    shared: Arc<Shared>,
    _deck: Option<synth::play::Music<Deck>>,
    hits: Hits,
    jobs: Option<Sender<Job>>,
    made: Receiver<Made>,
    busy: bool,
    /// Songs in a row that could not be made: past a few, no more is
    /// asked for.
    failed: u32,
    band: Band,
    seed: u64,
    /// Songs asked of the worker so far.
    asked: u64,
    /// The newest song handed to the engine, and the one before it while
    /// that still plays (the line not yet reached).
    cur: Option<Playing>,
    before: Option<Playing>,
    /// The band's next song, made and not yet handed over.
    ready: Option<Arc<Written>>,
    kept: Vec<(Band, Arc<Written>)>,
    expected: Vec<Band>,
    /// The bar line of the song playing the next takes over on (none:
    /// where it ends).
    cross: Option<u32>,
    params: [Glide; 3],
    pace: f32,
    holds: [Glide; CHAIRS],
    levels: [f32; CHAIRS],
    follow: Option<Time>,
    struck: Vec<Strike>,
    struck_at: usize,
    songs: u64,
    nothing: Sheet,
}

fn finite(v: f32, or: f32) -> f32 {
    if v.is_finite() { v } else { or }
}

/// The level word of a part heard at `level` (0 to 1), its word spanning
/// `range` decibels.
fn word(level: f32, range: f32) -> f32 {
    if level <= 0.0 {
        return 0.0;
    }
    (1.0 + 20.0 * level.log10() / range).clamp(0.0, 1.0)
}

impl Music {
    /// Songs of `band` from `seed`, one after another, on `out`. The
    /// first comes in when it is written and lowered (asked for at the
    /// game's first [`Music::frame`], so that what the game has said by
    /// then is known), on its first bar with a note. A hit sounds from
    /// the first frame.
    pub fn start(out: &Out, band: &Band, seed: u64) -> Music {
        let shared = Arc::new(Shared::new());
        let cfg = Config {
            rate: synth::play::SR as u32,
            channels: 2,
            plans: 16,
            garbage: 4096,
            live: LEVELS,
            ..Config::default()
        };
        let clock = out.clock();
        // (Refused never: the sizes above are the engine's own. Without a
        // host no song is played, and the hits still sound.)
        let (host, deck) = match Host::new(&cfg) {
            Ok((host, engine)) => {
                let render = synth::mixer::Render::new(engine);
                let deck = Deck::new(render, host.words(), Arc::clone(&shared), clock.clone());
                (Some(host), Some(out.music(deck)))
            }
            Err(_) => (None, None),
        };
        let (jobs, todo) = channel::<Job>();
        let (done, made) = channel::<Made>();
        let worker = std::thread::Builder::new()
            .name("door".into())
            .spawn(move || {
                let mut tapes = crate::pattern::lower::Tapes::default();
                while let Ok(job) = todo.recv() {
                    let song = job.band.song(job.seed, &job.asked, &mut tapes);
                    let made = Made {
                        band: job.band,
                        song,
                    };
                    if done.send(made).is_err() {
                        break;
                    }
                }
            });
        let glide = |now: f32| Glide {
            now,
            to: now,
            bars: 0.0,
        };
        Music {
            out: out.clone(),
            clock,
            host,
            shared,
            _deck: deck,
            hits: Hits::new(out, band.players.map(|p| p.strikes)),
            jobs: worker.is_ok().then_some(jobs),
            made,
            busy: false,
            failed: 0,
            band: *band,
            seed,
            asked: 0,
            cur: None,
            before: None,
            ready: None,
            kept: Vec::new(),
            expected: Vec::new(),
            cross: None,
            params: [glide(0.5), glide(0.5), glide(0.5)],
            pace: 4.0,
            holds: [glide(1.0); CHAIRS],
            levels: [0.0; CHAIRS],
            follow: None,
            struck: Vec::with_capacity(STRUCK),
            struck_at: 0,
            songs: 0,
            nothing: Sheet::default(),
        }
    }

    /// The next song, from the next bar line of the song playing.
    pub fn next_song(&mut self) {
        self.cross = Some(0);
    }

    /// This song ends: it plays to the end of the section it is in, and
    /// the next song takes over on that bar line.
    pub fn end_song(&mut self) {
        let pulled = self.shared.place().pulled;
        if let Some(cur) = &self.cur {
            let (_, end) = cur.song.sheet.section_at(cur.bar(pulled));
            self.cross = Some(end);
        }
    }

    /// The songs to come are `band`'s (said again of the band they are
    /// already, only its joins are taken). The song made ready of the band
    /// left is kept for when it is asked for again, and a song kept of
    /// `band` is the next; with none kept, one is made. The song playing
    /// plays on to its end, unless the game says otherwise
    /// ([`Music::next_song`], [`Music::end_song`]); the hits sound on the
    /// new band's instruments at once.
    pub fn band(&mut self, band: &Band) {
        if band.writes_as(&self.band) {
            self.band = *band;
            return;
        }
        if let Some(song) = self.ready.take() {
            self.keep(self.band, song);
        }
        self.band = *band;
        self.failed = 0;
        self.ready = self.take_kept(band);
        self.hits.voices(band.players.map(|p| p.strikes));
    }

    fn keep(&mut self, band: Band, song: Arc<Written>) {
        if self.kept.len() > KEPT_SONGS {
            self.kept.remove(0);
        }
        self.kept.push((band, song));
    }

    fn take_kept(&mut self, band: &Band) -> Option<Arc<Written>> {
        let at = self.kept.iter().position(|(b, _)| b.writes_as(band))?;
        Some(self.kept.remove(at).1)
    }

    /// The bands the game may ask for soon (the church the walker may
    /// enter, the next district): when the worker has nothing else to do,
    /// a song of each is made ahead and kept, so that asking for the band
    /// ([`Music::band`]) has a song at once. The first [`KEPT_SONGS`] of
    /// them; said again, these take the others' place.
    pub fn expect(&mut self, bands: &[Band]) {
        self.expected.clear();
        self.expected.extend(bands.iter().take(KEPT_SONGS));
    }

    /// Parameter `p`'s target is `v` (0 to 1): it glides there over the
    /// pace's bars.
    pub fn set(&mut self, p: Param, v: f32) {
        if let Some(g) = self.params.get_mut(p as usize)
            && v.is_finite()
        {
            g.to = v.clamp(0.0, 1.0);
        }
    }

    /// How fast the music changes: the bars a parameter takes across its
    /// whole range. Four unless said; 0 is at once.
    pub fn pace(&mut self, bars: f32) {
        self.pace = finite(bars, 4.0).max(0.0);
    }

    fn param(&self, p: Param) -> f32 {
        self.params.get(p as usize).map_or(0.5, |g| g.now)
    }

    /// The clock frame heard now.
    fn heard_now(&self) -> f64 {
        let rendering = self.clock.rendering() as f64;
        self.out.heard().unwrap_or(rendering)
    }

    /// The song engine frame `engine` is of.
    fn song_at(&self, engine: f64) -> Option<&Playing> {
        let cur = self.cur.as_ref()?;
        match &self.before {
            Some(before) if engine < cur.line as f64 => Some(before),
            _ => Some(cur),
        }
    }

    /// Each chair's level in `song`'s section `section`, as the intensity,
    /// the band's joins and the game's holds give it.
    fn chairs(&self, song: &Written, section: usize) -> [f32; CHAIRS] {
        let intensity = self.param(Param::Intensity);
        let mut levels = [0.0; CHAIRS];
        for (c, level) in levels.iter_mut().enumerate() {
            let join = self.band.joins.get(c).copied().unwrap_or(0.0);
            *level = if join <= 0.0 {
                1.0
            } else {
                ((intensity - (join - 0.1)) / 0.1).clamp(0.0, 1.0)
            };
        }
        // No section is emptied: of the chairs that sound in it, the one
        // that joins first plays it whatever the intensity.
        let plays = song.sheet.sections.get(section).map(|s| s.plays);
        let sounds = |c: usize| {
            plays.is_none_or(|p| p.get(c).copied().unwrap_or(false))
                && song.parts.iter().any(|(chair, _)| *chair == c)
        };
        let empty = (0..CHAIRS).all(|c| !sounds(c) || levels.get(c).is_none_or(|l| *l <= 0.0));
        if empty {
            let first = (0..CHAIRS).filter(|c| sounds(*c)).min_by(|a, b| {
                let join = |c: &usize| self.band.joins.get(*c).copied().unwrap_or(0.0);
                join(a).total_cmp(&join(b))
            });
            if let Some(l) = first.and_then(|c| levels.get_mut(c)) {
                *l = 1.0;
            }
        }
        for (level, hold) in levels.iter_mut().zip(&self.holds) {
            *level *= hold.now.clamp(0.0, 1.0);
        }
        levels
    }

    /// `song`'s level words, in its bank, for the deck.
    fn mix(&self, playing: &Playing, levels: &[f32; CHAIRS]) {
        for (k, (chair, range)) in playing.song.parts.iter().enumerate() {
            let level = levels.get(*chair).copied().unwrap_or(1.0);
            self.shared.set(playing.bank, k, word(level, *range));
        }
    }

    /// What the worker has made is taken, and it is given what to make
    /// next: the band's next song first, then one of each band expected.
    fn work(&mut self) {
        while let Ok(made) = self.made.try_recv() {
            self.busy = false;
            match made.song {
                Ok(song) => {
                    self.failed = 0;
                    let song = Arc::new(song);
                    if made.band.writes_as(&self.band) && self.ready.is_none() {
                        self.ready = Some(song);
                    } else {
                        self.keep(made.band, song);
                    }
                }
                Err(_) => self.failed += 1,
            }
        }
        if self.ready.is_none() {
            let band = self.band;
            self.ready = self.take_kept(&band);
        }
        if self.busy || self.failed > 8 {
            return;
        }
        let kept = |b: &Band| self.kept.iter().any(|(k, _)| k.writes_as(b));
        let band = if self.ready.is_none() {
            Some(self.band)
        } else {
            (self.expected.iter())
                .find(|b| !b.writes_as(&self.band) && !kept(b))
                .copied()
        };
        let (Some(band), Some(jobs)) = (band, &self.jobs) else {
            return;
        };
        let asked = Asked {
            speed: self.params.get(Param::Speed as usize).map_or(0.5, |g| g.to),
            tempo: self.follow.map(|t| t.bpm),
        };
        self.asked += 1;
        let job = Job {
            band,
            seed: seed::mix(self.seed, self.asked),
            asked,
        };
        self.busy = jobs.send(job).is_ok();
    }

    /// The next song is handed to the engine once its line is near.
    fn land(&mut self, place: &Place) {
        if self.before.is_some() || self.ready.is_none() {
            return;
        }
        let margin = if self.out.is_manual() { 0 } else { MARGIN };
        let (line, origin, fade) = match &self.cur {
            None => {
                let song = self.ready.as_deref();
                // The first song comes in on its first bar with a note of a
                // chair that is in.
                let levels = song.map(|s| self.chairs(s, 0));
                let heard = |s: &&Strike| {
                    levels.is_none_or(|l| l.get(s.chair).copied().unwrap_or(0.0) > 0.0)
                };
                let first = song.and_then(|s| s.strikes.iter().find(heard));
                let bar = first.map_or(0, |s| (s.beat / 4.0).floor().max(0.0) as u32);
                let from = song.map_or(0, |s| s.bar_frame(bar));
                let line = place.pulled + margin;
                (line, line as i64 - from as i64, 1)
            }
            Some(cur) => {
                let bar = cur.song.bar_frames();
                let fade = (f64::from(self.pace.min(0.25)) * bar).max(256.0) as u64;
                let need = place.pulled + margin + fade;
                let bars = cur.song.sheet.bars();
                let mut at = self.cross.unwrap_or(bars).min(bars);
                // (A line too near to let go before is not taken: the
                // next is. Past its end, the song is silence, and the next
                // comes in at once.)
                while at < bars && cur.bar_line(at) < need {
                    at += 1;
                }
                let line = cur.bar_line(at).max(need);
                if line > need + MARGIN {
                    return;
                }
                (line, line as i64, fade)
            }
        };
        let (Some(host), Some(song)) = (&mut self.host, self.ready.take()) else {
            return;
        };
        let from = SongFrame((line as i64 - origin).max(0) as u64);
        // (Refused for want of room: it is handed over at the next frame.)
        if host.seek_at(&song.song, EngineFrame(line), from).is_err() {
            self.ready = Some(song);
            return;
        }
        let bank = self.cur.as_ref().map_or(1, |c| 1 - c.bank);
        let playing = Playing {
            song,
            origin,
            line,
            bank,
        };
        let start = playing.song.sheet.section_at(playing.bar(line)).0;
        let levels = self.chairs(&playing.song, start);
        self.mix(&playing, &levels);
        let from = playing.beats(line as f64);
        self.struck_at = playing.song.strikes.partition_point(|s| s.beat < from);
        self.shared.fade.store(fade, Ordering::Relaxed);
        self.shared.line.store(line, Ordering::Release);
        self.before = self.cur.replace(playing);
        self.cross = None;
        self.songs += 1;
    }

    /// Once a frame, with the seconds since the last: the parameters
    /// glide, the mix follows them, and the next song is made ready and
    /// handed to the engine. It never waits: not for the worker, and not
    /// for the music thread.
    pub fn frame(&mut self, dt: f32) {
        if let Some(host) = &mut self.host {
            host.drain();
        }
        self.hits.frame();
        self.work();
        // The line reached, the song before is let go of.
        if self.before.is_some() && self.shared.line.load(Ordering::Acquire) == NEVER {
            self.before = None;
        }
        let place = self.shared.place();
        self.land(&place);

        let bpm = self.cur.as_ref().map_or(120.0, |c| c.song.sheet.bpm);
        let bars = finite(dt, 0.0).max(0.0) * bpm.max(1.0) / 240.0;
        let pace = self.pace;
        for g in &mut self.params {
            g.bars = pace;
            g.step(bars);
        }
        for h in &mut self.holds {
            h.step(bars);
        }
        if let Some(cur) = &self.cur {
            // The song the deck is rendering has its section's levels; the
            // one not yet on its line the levels it begins at.
            let section = |p: &Playing| p.song.sheet.section_at(p.bar(place.pulled)).0;
            let levels = self.chairs(&cur.song, section(cur));
            self.mix(cur, &levels);
            let playing = match &self.before {
                Some(before) => {
                    let levels = self.chairs(&before.song, section(before));
                    self.mix(before, &levels);
                    levels
                }
                None => levels,
            };
            let rendering = self.before.as_ref().unwrap_or(cur);
            let has = |c: usize| rendering.song.parts.iter().any(|(chair, _)| *chair == c);
            for (c, (shown, level)) in self.levels.iter_mut().zip(playing).enumerate() {
                *shown = if has(c) { level } else { 0.0 };
            }
        }
        let intensity = self.param(Param::Intensity);
        let place_now = self.param(Param::Place);
        let hard = (0.6 + 0.4 * intensity).to_bits();
        self.shared.hard.store(hard, Ordering::Relaxed);
        let wet = (0.25 * place_now * place_now).to_bits();
        self.shared.wet.store(wet, Ordering::Relaxed);
        let rate = self.rate(&place);
        self.shared
            .want_rate
            .store(rate.to_bits(), Ordering::Relaxed);

        // The notes the band started since the frame before.
        self.struck.clear();
        if let Some(cur) = &self.cur
            && place.pulled >= cur.line
        {
            let upto = cur.beats(place.pulled as f64);
            while let Some(s) = cur.song.strikes.get(self.struck_at)
                && s.beat <= upto
            {
                self.struck_at += 1;
                let level = self.levels.get(s.chair).copied().unwrap_or(0.0);
                if self.struck.len() < STRUCK && level > 0.0 {
                    self.struck.push(*s);
                }
            }
        }
    }

    /// The speed the deck plays at: 1, or what keeps the game's time.
    fn rate(&self, place: &Place) -> f32 {
        let heard = self.heard_now();
        let engine = place.at(heard);
        let (Some(t), Some(song)) = (self.follow, self.song_at(engine)) else {
            return 1.0;
        };
        let own = song.song.sheet.bpm;
        if !(t.bpm.is_finite() && t.bpm > 1.0 && own > 1.0) {
            return 1.0;
        }
        // The song is heard at the game's tempo, or the half or double of
        // it that is nearest the song's own.
        let kept = fold(t.bpm, own);
        let ratio = kept / own;
        // The game's beats as beats of the song, and how far the song's
        // beat is ahead of them, of the beats it comes round in.
        let per = f64::from(kept / t.bpm);
        let game = (heard - t.at as f64) * f64::from(t.bpm) / (60.0 * f64::from(synth::play::SR));
        let round = f64::from(finite(t.every, 1.0).max(0.25)) * per;
        let ahead = (song.beats(engine) - game * per).rem_euclid(round);
        let ahead = if ahead > 0.5 * round {
            ahead - round
        } else {
            ahead
        };
        let bend = (ahead as f32 / CATCH).clamp(-BEND, BEND);
        ratio * (1.0 - bend)
    }

    /// Waits until the first song has been handed to the engine, with the
    /// parameters at their targets (tests, offline renders; a game never
    /// needs it).
    pub fn settle(&mut self) {
        for g in self.params.iter_mut().chain(&mut self.holds) {
            g.now = g.to;
        }
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            self.frame(0.0);
            if self.cur.is_some() || self.failed > 8 || Instant::now() > until {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Waits until the band's next song is made ready, and until a song of
    /// every band the game expects is kept (tests, offline renders: a game
    /// lets the worker take its time).
    pub fn await_next(&mut self) {
        let until = Instant::now() + Duration::from_secs(120);
        loop {
            self.work();
            let kept =
                |b: &Band| b.writes_as(&self.band) || self.kept.iter().any(|(k, _)| k.writes_as(b));
            let all = self.ready.is_some() && self.expected.iter().all(kept);
            if all || self.failed > 8 || self.jobs.is_none() || Instant::now() > until {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The music keeps the game's time: songs are written at `time.bpm`
    /// (or the half or double of it nearest their own tempo; a writer that
    /// draws its own tempo, as nearly as its songs come), the deck plays
    /// at the speed that makes up the rest, and the beat is brought round
    /// onto the game's beats (`time.at` and every beat from it) by bending
    /// that speed by up to [`BEND`] for [`CATCH`] beats or so: the bar
    /// plays on, nothing jumps. Said again, the game's beat moves (a new
    /// downbeat); none: the music keeps its own time again.
    pub fn follow(&mut self, time: Option<Time>) {
        self.follow = time.filter(|t| t.bpm.is_finite() && t.bpm > 0.0);
    }

    /// Chair `chair`'s own level under what the intensity gives it, 0 to
    /// 1 (1 unless said): it glides there by 1 in `bars` bars (0: at
    /// once). A game holds a chair open while something lasts and shuts it
    /// after.
    pub fn hold(&mut self, chair: usize, level: f32, bars: f32) {
        if let Some(h) = self.holds.get_mut(chair) {
            h.to = finite(level, 1.0).clamp(0.0, 1.0);
            h.bars = finite(bars, 0.0).max(0.0);
            if h.bars <= 0.0 {
                h.now = h.to;
            }
        }
    }

    /// The notes the band started since the frame before ([`Music::frame`]
    /// gathers them), of the chairs that are in: which chair, which pitch,
    /// how hard, on which beat. They are a little ahead of what is heard:
    /// compare their beat with [`Music::beat`]'s.
    pub fn struck(&self) -> &[Strike] {
        &self.struck
    }

    /// The instrument a hit on `chair` sounds on: the one the chair's
    /// player in the band names for its strokes ([`Player::strikes`]),
    /// whatever the song. A drum is asked for by its number on this
    /// ([`Voice::drum`]).
    pub fn voice(&self, chair: usize) -> Option<Voice> {
        self.hits.voice(chair)
    }

    /// It happened: `chair`'s instrument plays it ([`Music::voice`]; a
    /// pitched one a tone of the chord sounding, a kit the drum asked
    /// for). Never waits. With no sound coming out (no device, or one that
    /// went away and is not back yet) a hit for now or for the next line
    /// is let go, as a clip is ([`Out::play`]): it does not wait to sound
    /// late. One for a frame of the music ([`When::At`]) is kept, and
    /// sounds if sound is back by that frame (or within a quarter of a
    /// second of it). With [`QUEUE`] hits waiting or ringing, one more is
    /// let go.
    pub fn hit(&mut self, chair: usize, hit: Hit, when: When) {
        self.strike(chair, hit, when, None);
    }

    /// A new mark, for a hit that may yet move.
    pub fn mark(&mut self) -> Mark {
        Mark(self.hits.mark())
    }

    /// As [`Music::hit`], under `mark`: while a hit of this mark waits, it
    /// is this one now (moved, or on another chair); once one has begun to
    /// sound, the mark is spent and no other sounds (of the last
    /// [`MARKS`] spent).
    pub fn hit_marked(&mut self, chair: usize, hit: Hit, when: When, mark: Mark) {
        self.strike(chair, hit, when, Some(mark.0));
    }

    /// The hit of `mark` will not sound, if it has not begun to.
    pub fn take_back(&mut self, mark: Mark) {
        self.hits.take_back(mark.0);
    }

    fn strike(&mut self, chair: usize, hit: Hit, when: When, mark: Option<u32>) {
        let place = self.shared.place();
        let now = self.hits.now();
        let playing = self.shared.playing.load(Ordering::Relaxed);
        let song = self.song_at(place.at(now as f64)).filter(|_| playing);
        let grid = match when {
            When::Now | When::At(_) => None,
            When::Sixteenth => Some(0.25),
            When::Beat => Some(1.0),
            When::Bar => Some(4.0),
        };
        let at = match (when, grid, song) {
            (When::At(at), _, _) => Some(at),
            (_, Some(grid), Some(song)) => {
                let beats = song.beats(place.at(now as f64));
                let next = (beats / grid).ceil() * grid;
                let clock = place.clock_of(song.engine(next));
                Some((clock.round().max(now as f64)) as u64)
            }
            _ => None,
        };
        // A pitched chair plays a tone of the chord sounding then.
        let sounding = at.map_or(now as f64, |a| a as f64);
        let (key, chord) = self.song_at(place.at(sounding)).map_or((0, 0), |p| {
            let bar = (p.beats(place.at(sounding)) / 4.0).floor().max(0.0) as usize;
            let chord = p.song.sheet.chords.get(bar).copied().unwrap_or(0);
            (p.song.sheet.key, chord)
        });
        let chord = if chord == 0 {
            [0, 3, 7]
                .iter()
                .fold(0u16, |m, k| m | 1 << (key + k).rem_euclid(12))
        } else {
            chord
        };
        let low = [36, 33, 57, 48, 69].get(chair).copied().unwrap_or(57);
        let tones = (low..=low + 24).filter(|p| chord & (1 << (p % 12)) != 0);
        let high = finite(hit.high, 0.5).clamp(0.0, 1.0);
        let count = tones.clone().count();
        let pick = (high * count.saturating_sub(1) as f32).round() as usize;
        let pitch = tones.clone().nth(pick).unwrap_or(low);
        self.hits.strike(chair, hit, pitch as f32, at, mark);
    }

    /// How often a hit on `chair` has sounded.
    pub fn heard(&self, chair: usize) -> u64 {
        self.hits.heard(chair)
    }

    /// How far in `chair` is now, 0 (out) to 1 (all in): what the
    /// intensity, the band's joins and what the game holds give it. 0 for
    /// a chair nobody plays in the song playing. For a game to show, or to
    /// test, who plays.
    pub fn level(&self, chair: usize) -> f32 {
        self.levels.get(chair).copied().unwrap_or(0.0)
    }

    /// When a hit on `chair` last sounded and when it was asked for, as
    /// music frames ([`Out::heard`]'s count): a hit asked for [`When::At`]
    /// a frame that came too soon for it sounded later. None before the
    /// first.
    pub fn sounded(&self, chair: usize) -> Option<(u64, u64)> {
        self.hits.sounded(chair)
    }

    /// Where the music is, as it is heard now.
    pub fn beat(&self) -> Beat {
        let place = self.shared.place();
        let engine = place.at(self.heard_now());
        let level = f32::from_bits(self.shared.peak.load(Ordering::Relaxed)).min(1.0);
        let Some(p) = self.song_at(engine) else {
            return Beat {
                level,
                ..Beat::default()
            };
        };
        let beats = p.beats(engine).max(0.0);
        let bar = (beats / 4.0) as u32;
        let sheet = &p.song.sheet;
        Beat {
            bar,
            beat: (beats % 4.0) as f32,
            phase: beats.fract() as f32,
            bpm: sheet.bpm * if place.rate > 0.0 { place.rate } else { 1.0 },
            section: sheet.section_at(bar).0,
            chord: sheet.chords.get(bar as usize).copied().unwrap_or(0),
            level,
            playing: self.shared.playing.load(Ordering::Relaxed) && bar < sheet.bars(),
        }
    }

    /// Stops the music (hits still sound) or lets it play on.
    pub fn play(&mut self, on: bool) {
        self.shared.playing.store(on, Ordering::Relaxed);
    }

    /// The newest song handed to the engine: what it is (its tempo, key,
    /// scale and form) and who plays it. Before the first, a song of
    /// nothing.
    pub fn song(&self) -> &Sheet {
        self.cur.as_ref().map_or(&self.nothing, |c| &c.song.sheet)
    }

    /// The name of the section currently playing, or empty before the first.
    pub fn section_name(&self) -> &str {
        let at = self.beat().section;
        self.song().sections.get(at).map_or("", |s| s.name)
    }

    /// Strike the first drum from `names` present on `chair`'s kit.
    pub fn hit_drum(&mut self, chair: usize, names: &[&str], loud: f32, when: When) -> bool {
        let drum = self
            .voice(chair)
            .and_then(|kit| names.iter().find_map(|name| kit.drum(name)));
        let Some(drum) = drum else { return false };
        self.hit(
            chair,
            Hit {
                loud,
                drum,
                ..Hit::default()
            },
            when,
        );
        true
    }

    /// Whether the worker is making a song now (the next, or one for a
    /// band the game expects).
    pub fn making(&self) -> bool {
        self.busy
    }

    /// How many songs have been handed to the engine so far: 1 from the
    /// first on.
    pub fn songs(&self) -> u64 {
        self.songs
    }

    /// On an output with no sound card ([`Out::manual`]): the output's next
    /// `dt` seconds ([`Out::advance`]), music and hits and whatever else
    /// plays on it, as the device would be given them (interleaved stereo).
    /// On a real output the threads keep time and this gives nothing.
    pub fn advance(&mut self, dt: f32) -> Vec<f32> {
        let frames = (finite(dt, 0.0).max(0.0) * synth::play::SR).round() as usize;
        self.out.advance(frames)
    }
}

pub mod sfx;
