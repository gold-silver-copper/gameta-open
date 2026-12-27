//! The stations: a genre with a book of songs, or any of them; a song is a
//! genre and a number, written as [`Page`] and the engine's song.

use crate::page::Page;
use compose::pattern::lower::{PartTap, Recordings, Tapes};
use compose::pattern::score::Score;
use compose::pattern::time::Refused;
use compose::vau::GENRES;
use radio::Step;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;
use web_time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Any,
    Genre(&'static str),
}

/// Song `number` of `genre`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tune {
    pub genre: &'static str,
    pub number: u64,
}

impl Selection {
    pub fn all() -> impl Iterator<Item = Self> {
        std::iter::once(Self::Any).chain(GENRES.iter().map(|g| Self::Genre(g)))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Genre(g) => g,
        }
    }

    /// The station called `name` (a dash for a space will do).
    pub fn named(name: &str) -> Option<Self> {
        let name = name.replace('-', " ");
        Self::all().find(|s| s.name().eq_ignore_ascii_case(&name))
    }

    /// The station after this one, round again to any.
    pub fn next(self) -> Self {
        Self::all()
            .skip_while(|s| *s != self)
            .nth(1)
            .unwrap_or(Self::Any)
    }

    pub fn tune(self, number: u64) -> Tune {
        let genre = match self {
            Self::Genre(g) => g,
            Self::Any => {
                // (A mixed choice for each number, whatever was played before.)
                let mut k = number.wrapping_add(0x9e37_79b9_7f4a_7c15);
                k = (k ^ (k >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                k = (k ^ (k >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                let at = ((k ^ (k >> 31)) % GENRES.len() as u64) as usize;
                GENRES.get(at).copied().unwrap_or("breakcore")
            }
        };
        Tune { genre, number }
    }
}

/// Bounded cache for `(genre, number) -> style`, keeping `Station::next` from
/// re-writing the same page repeatedly when scanning lookahead candidates.
const STYLE_CACHE: usize = 64;

struct StyleEntry {
    genre: &'static str,
    number: u64,
    style: Option<String>,
}

impl StyleEntry {
    fn is(&self, genre: &str, number: u64) -> bool {
        self.genre == genre && self.number == number
    }
}

static STYLES: std::sync::Mutex<Vec<StyleEntry>> = std::sync::Mutex::new(Vec::new());
static STYLE_MISSES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static STYLE_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Cache-miss lookups of `compose::vau::style` and their total microseconds.
pub fn style_stats() -> (u64, u64) {
    use std::sync::atomic::Ordering::Relaxed;
    (STYLE_MISSES.load(Relaxed), STYLE_US.load(Relaxed))
}

/// Style name of `genre` song `number`, when the book exposes one.
/// Called by the conductor, not by the audio callback or drawing code.
pub(crate) fn style(genre: &'static str, number: u64) -> Option<String> {
    if let Ok(cache) = STYLES.lock()
        && let Some(hit) = cache.iter().find(|e| e.is(genre, number))
    {
        return hit.style.clone();
    }
    let began = Instant::now();
    let found = compose::vau::style(genre, number);
    let us = began.elapsed().as_micros().min(u128::from(u64::MAX)) as u64;
    STYLE_MISSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    STYLE_US.fetch_add(us, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut cache) = STYLES.lock()
        && !cache.iter().any(|e| e.is(genre, number))
    {
        if cache.len() >= STYLE_CACHE {
            cache.remove(0);
        }
        cache.push(StyleEntry {
            genre,
            number,
            style: found.clone(),
        });
    }
    found
}

/// What `Station::next` tries not to repeat back-to-back:
/// - on `Any`: the genre name (never evaluates styles),
/// - on a fixed genre with styles: `(genre, style)`,
/// - on a fixed genre without styles: the song number itself, so `Station::next`
///   accepts `seed + 1` on the first probe instead of scanning all `LOOK` numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Genre(&'static str),
    Style(&'static str, String),
    Unique(u64),
}

impl radio::Band for Selection {
    type Tune = Tune;
    type Kind = Kind;

    fn tune(self, number: u64) -> Tune {
        Selection::tune(self, number)
    }

    fn seed(tune: Tune) -> u64 {
        tune.number
    }

    fn neighbor(self) -> Option<Self> {
        Some(self.next())
    }

    fn kind(self, tune: Tune) -> Self::Kind {
        // A song from another station cannot share a style with this one.
        if self != Selection::Genre(tune.genre) {
            Kind::Genre(tune.genre)
        } else if let Some(s) = style(tune.genre, tune.number) {
            Kind::Style(tune.genre, s)
        } else {
            Kind::Unique(tune.number)
        }
    }

    fn known(self, tune: Tune) -> bool {
        let asks = self == Selection::Genre(tune.genre);
        // (With no cache there is nothing to learn it into: it is asked when needed.)
        !asks
            || STYLES.lock().map_or(true, |all| {
                all.iter().any(|e| e.is(tune.genre, tune.number))
            })
    }

    fn said(tune: Tune) -> String {
        format!("{} {}", tune.genre, tune.number)
    }
}

/// A scored song on the writer. On a browser this survives across timer
/// turns, so the window and audio need not wait for a whole capture.
pub struct Plan {
    tune: Tune,
    piece: compose::vau::Piece,
    layout: Option<(Page, u64)>,
    wrote: u64,
    takes: Option<Recordings>,
    recording: Duration,
    ahead: Option<Ahead>,
}

/// A song built before its takes are recorded, which go on being after it is handed
/// over.
struct Ahead {
    takes: Recordings,
    /// (Until it is.)
    song: Option<radio::Written<Page>>,
    since: Instant,
    /// When it was, for nobody hears it sooner; and the pace it was recorded at before.
    handed: Option<(Instant, Pace)>,
    /// How many times a little of it was recorded.
    times: u32,
}

/// What a page records in a second with nothing to be heard: how much work, in how
/// many times a little.
#[derive(Clone, Copy)]
struct Pace {
    work: f64,
    times: f64,
}

impl Pace {
    /// How long to rest after so many `times`, for a song that needs so much work done
    /// a second: it is recorded evenly, hardly sooner than it must be. (As fast as it
    /// went, metal's many takes came in bursts, and a slow page drew next to nothing.)
    fn rest(self, times: u32, needed: f64) -> Duration {
        let share = (AMPLE * needed / self.work).clamp(LEAST, 1.0);
        let took = f64::from(times) / self.times;
        Duration::try_from_secs_f64(took * (1.0 / share - 1.0)).unwrap_or_default()
    }
}

impl Tune {
    pub fn prepare(self) -> Result<Plan, String> {
        let began = Instant::now();
        let piece = compose::vau::piece(self.genre, self.number)?;
        Ok(Plan {
            tune: self,
            piece,
            wrote: began.elapsed().as_millis() as u64,
            layout: None,
            takes: None,
            recording: Duration::ZERO,
            ahead: None,
        })
    }

    /// The song: its piece, its page laid out, and lowered for the engine
    /// (with lock-free per-player peak meters when `scopes` is true); and how
    /// long each phase took (ms).
    pub fn write(self, scopes: bool, tapes: &mut Tapes) -> Result<radio::Written<Page>, String> {
        self.prepare()?.finish(scopes, tapes)
    }
}

/// How long a page's one thread records at a stretch: between two songs' frames and
/// blocks, and with nothing to be heard yet. (It is given back by a timer, which a
/// browser never lets go off sooner than in 4 ms: of a first song's 17 s, 6 went by
/// waiting for it.)
const SLICE: Duration = Duration::from_millis(5);
const ALONE: Duration = Duration::from_millis(40);
/// How much of the pace it records at a page keeps while the song plays that it
/// records for: with nothing else to be heard before, and with a song. (A page that
/// makes sound in half its time has the other for all else, its pictures first.)
const KEEPS: f64 = 0.3;
const KEEPS_ON: f64 = 0.7;
/// While it is heard: how much more than it needs is recorded, the least of that pace
/// it is recorded at, and how many seconds before it comes to it (see [`Pace::rest`]).
const AMPLE: f64 = 1.25;
const LEAST: f64 = 0.2;
const SPARE: f64 = 1.0;
/// Before this it has not recorded for long enough to say how fast it does.
const PACED: Duration = Duration::from_millis(100);

impl Plan {
    fn layout(&self) -> (Page, u64) {
        let began = Instant::now();
        let page = Page::of(self.tune, &self.piece);
        (page, began.elapsed().as_millis() as u64)
    }

    /// Its next step; `alone` while no song has been heard yet. On a page a song
    /// begins before its takes are all recorded.
    pub fn advance(
        &mut self,
        tapes: &mut Tapes,
        active: &AtomicBool,
        alone: bool,
    ) -> Result<Step<Page>, String> {
        self.step(tapes, active, alone, cfg!(target_family = "wasm"))
    }

    fn step(
        &mut self,
        tapes: &mut Tapes,
        active: &AtomicBool,
        alone: bool,
        page: bool,
    ) -> Result<Step<Page>, String> {
        let said = |e: Refused| e.to_string();
        // Layout is another whole-page pass. On a browser give input and
        // audio a turn after it, before committing to any recording.
        if page && self.layout.is_none() && self.ahead.is_none() {
            self.layout = Some(self.layout());
            return Ok(Step::More);
        }
        let began = Instant::now();
        let slice = if alone { ALONE } else { SLICE };
        let turn = AtomicU32::new(0);
        let going = || {
            let on = active.load(Ordering::Acquire) && (!page || began.elapsed() < slice);
            turn.fetch_add(u32::from(on), Ordering::Relaxed);
            on
        };
        if let Some(ahead) = &mut self.ahead {
            let Ahead {
                takes,
                song,
                since,
                handed,
                times,
            } = ahead;
            let through = takes.record_while(going).map_err(said)?;
            let turn = turn.load(Ordering::Relaxed);
            *times += turn;
            if song.is_some() {
                let paced = since.elapsed();
                let secs = paced.as_secs_f64().max(1e-3);
                let pace = Pace {
                    work: takes.work() / secs,
                    times: f64::from(*times) / secs,
                };
                let keeps = if alone { KEEPS } else { KEEPS_ON };
                let ready = through || paced > PACED && takes.enough(keeps * pace.work, 0.0);
                if let Some(written) = song.take_if(|_| ready) {
                    *handed = Some((Instant::now(), pace));
                    return Ok(Step::Ahead(written));
                }
            }
            let step = handed.map_or(Step::More, |(at, pace)| {
                let needed = takes.needed(at.elapsed().as_secs_f64(), SPARE);
                Step::Rest(pace.rest(turn, needed))
            });
            if through && let Some(Ahead { takes, .. }) = self.ahead.take() {
                takes.keep(tapes);
                return Ok(Step::Through);
            }
            return Ok(step);
        }
        let mut takes = (self.takes.take()).unwrap_or_else(|| tapes.prepare(&self.piece.score));
        if page && !takes.through() {
            let song = self.built(true, |score, tap| {
                takes.lower_ahead(score, tap).map(|(song, _)| song)
            })?;
            self.ahead = Some(Ahead {
                takes,
                song: Some(song),
                since: Instant::now(),
                handed: None,
                times: 0,
            });
            return Ok(Step::More);
        }
        let ready = takes.record_while(going).map_err(said)?;
        self.takes = Some(takes);
        self.recording += began.elapsed();
        if !ready {
            return Ok(Step::More);
        }
        self.finish(true, tapes).map(Step::Written)
    }

    fn finish(&mut self, scopes: bool, tapes: &mut Tapes) -> Result<radio::Written<Page>, String> {
        let takes = self.takes.take();
        self.built(scopes, |score, tap| match takes {
            Some(ready) => ready.lower(score, tap, tapes),
            None => compose::pattern::lower::lower_with(score, tap, tapes),
        })
    }

    /// The song as `lower` makes it of its score, and its page.
    fn built(
        &mut self,
        scopes: bool,
        lower: impl FnOnce(&Score, Option<PartTap<'_>>) -> Result<synth::song::Song, Refused>,
    ) -> Result<radio::Written<Page>, String> {
        let tune = self.tune;
        let piece = &self.piece;
        let (page, sheet_ms) = self.layout.take().unwrap_or_else(|| self.layout());
        let clock = Instant::now();
        let slots = scopes.then(|| crate::meter::slots_for(&piece.score, &page.players));
        let tap = |s: &mut synth::song::SongBuilder, sound: synth::song::Pair, k: usize| {
            slots
                .as_deref()
                .map_or(sound, |sl| crate::meter::tap(sl, s, sound, k))
        };
        let tap_ref: Option<PartTap<'_>> = scopes.then_some(&tap as PartTap<'_>);
        let song = lower(&piece.score, tap_ref)
            .map_err(|e| format!("{} {}: {e}", tune.genre, tune.number))?;
        let lowered = (clock.elapsed() + self.recording).as_millis() as u64;
        Ok(radio::Written {
            song,
            sheet: page,
            took: [self.wrote, lowered, sheet_ms],
        })
    }
}

#[cfg(test)]
#[test]
fn next_visits_the_whole_shelf_without_adjacent_repeats() {
    use radio::Band;
    use radio::route::Station;
    for selection in Selection::all() {
        let mut station = Station::at(selection, 58000);
        let mut seen = Vec::new();
        for _ in 0..64 {
            let here = selection.kind(station.tune);
            assert!(!matches!(here, Kind::Unique(_)), "{station:?}");
            station = station.next(None, None);
            assert_ne!(selection.kind(station.tune), here, "{station:?}");
            if !seen.contains(&here) {
                seen.push(here);
            }
        }
        // (As many as its songs say they are, whoever writes them.)
        let count = match selection {
            Selection::Any => GENRES.len(),
            Selection::Genre(g) => crate::tests::styles(g).len(),
        };
        assert!(count >= 2, "{selection:?}");
        assert_eq!(seen.len(), count, "{selection:?}: {seen:?}");
    }
}

#[cfg(test)]
#[test]
fn an_interrupted_capture_cannot_publish_a_partial_reel() {
    let piece = compose::vau::piece("breakcore", 58001).unwrap();
    let mut tapes = Tapes::default();
    let mut batch = tapes.prepare(&piece.score);
    // A page turn can end partway through the first take. Cancellation on
    // the next turn must not finish it, or poison the next request.
    assert!(!batch.advance().unwrap());
    assert!(!batch.record_while(|| false).unwrap());
    assert!(batch.lower(&piece.score, None, &mut tapes).is_err());
    assert!(!tapes.prepare(&piece.score).advance().unwrap());
}

/// On a page a song on tape is handed over before its takes are all recorded, and
/// only then; the rest is recorded when it is asked for again, and kept for the next
/// song that is on it. (Off a page it is handed over with all of it.)
#[cfg(test)]
#[test]
fn a_page_hands_a_taped_song_over_before_its_takes_are_through() {
    // (Of no more takes than are kept.)
    let tune = Tune {
        genre: "breakcore",
        number: 1,
    };
    let active = AtomicBool::new(true);
    for page in [true, false] {
        let mut tapes = Tapes::default();
        let mut plan = tune.prepare().unwrap();
        let (mut steps, mut left) = (0, None);
        loop {
            match plan.step(&mut tapes, &active, true, page).unwrap() {
                Step::More | Step::Rest(_) => steps += 1,
                Step::Ahead(_) => {
                    assert!(page && left.is_none());
                    left = plan.ahead.as_ref().map(|a| !a.takes.through());
                    steps = 0;
                }
                Step::Written(_) => {
                    assert!(!page);
                    break;
                }
                Step::Through => {
                    assert_eq!(left, Some(true), "nothing was left to be recorded");
                    break;
                }
            }
        }
        println!("page {page}: {steps} turns, {left:?}");
        let again = tapes.prepare(&plan.piece.score);
        assert!(again.through() || !page, "its takes were not kept");
    }
}

/// A song with many takes, on a page so slow that recording them is a tenth of the
/// song: they are recorded evenly while it plays. No head comes to a take before it is
/// there, and in no second is it half of what the page does. (The faults: it never
/// rests, and it rests long whatever the song needs.)
#[cfg(test)]
#[test]
fn takes_are_recorded_evenly_while_their_song_plays() {
    // (Seconds a little takes there, and how many of them are a turn.)
    const EACH: f64 = 0.0027;
    const TURN: u32 = 4;
    let score = compose::vau::piece("breakcore", 5).unwrap().score;
    let heard = |rests: f64, heeds: bool| {
        let mut takes = Tapes::default().prepare(&score);
        takes.lower_ahead(&score, None).unwrap();
        let (mut times, mut now) = (0u32, 0.0);
        let pace = loop {
            assert!(!takes.advance().unwrap(), "it was through before it began");
            times += 1;
            now += EACH;
            let pace = Pace {
                work: takes.work() / now,
                times: f64::from(times) / now,
            };
            if now > PACED.as_secs_f64() && takes.enough(KEEPS * pace.work, 0.0) {
                break pace;
            }
        };
        let (first, mut late, mut busy) = (now, false, Vec::new());
        now = 0.0;
        let mut through = false;
        while !through {
            let mut turn = 0;
            while turn < TURN && !through {
                through = takes.advance().unwrap();
                turn += 1;
            }
            busy.resize(now as usize + 1, 0.0);
            if let Some(second) = busy.last_mut() {
                *second += f64::from(turn) * EACH;
            }
            now += f64::from(turn) * EACH;
            late |= !takes.enough(f64::MAX, now);
            let needed = if heeds { takes.needed(now, SPARE) } else { 0.0 };
            now += rests * pace.rest(turn, needed).as_secs_f64();
        }
        let most = busy.iter().copied().fold(0.0, f64::max);
        println!(
            "rests {rests}: begins after {first:.2} s, late {late}, through at {now:.0} s, busiest second {most:.2}"
        );
        (late, most)
    };
    let (late, most) = heard(1.0, true);
    assert!(!late && most < 0.5, "late {late}, busiest second {most}");
    assert!(heard(0.0, true).1 > 0.9, "nobody would have noticed");
    assert!(heard(3.0, false).0, "nobody would have noticed");
}

/// (Scratch.) What it takes to write songs, layer by layer, and what they are.
pub fn bench(rounds: u32) -> Result<(), String> {
    use compose::clock;
    use std::fmt::Write;
    struct Hash(u64);
    impl Write for Hash {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            for b in s.bytes() {
                self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
            }
            Ok(())
        }
    }
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    let look = Instant::now();
    for _ in 0..100_000 {
        std::hint::black_box(Instant::now());
    }
    clock::tell(&format!("BENCH-CLOCK|{:.1} ns a look", ms(look) * 10.0));
    let mut songs: Vec<Tune> = Vec::new();
    for number in 1..=4 {
        songs.extend(GENRES.iter().map(|genre| Tune { genre, number }));
    }
    songs.extend([("thall", 84), ("dubstep", 93_044), ("breakcore", 5)].map(|(genre, number)| Tune { genre, number }));
    // (Brief: the first pass only, and no tape: for builds that take turns.)
    let brief = std::env::var_os("BENCH_BRIEF").is_some();
    for round in 0..rounds {
        for tune in &songs {
            for level in [1, 2, 3] {
                if level == 3 && round > 0 || brief && level > 1 {
                    continue;
                }
                clock::start(level);
                let t = Instant::now();
                let mut plan = tune.prepare()?;
                let wrote = ms(t);
                let said = clock::said();
                clock::start(0);
                if level > 1 {
                    clock::tell(&format!("BENCH|{}|{}|{round}|{level}|{wrote:.3}|{said}", tune.genre, tune.number));
                    continue;
                }
                let t = Instant::now();
                plan.layout = Some(plan.layout());
                let layout = ms(t);
                let mut tapes = Tapes::default();
                let t = Instant::now();
                let mut takes = tapes.prepare(&plan.piece.score);
                let taped = !takes.through();
                let song = if taped {
                    plan.built(true, |s, tap| takes.lower_ahead(s, tap).map(|x| x.0))?
                } else {
                    let ready = std::mem::take(&mut takes);
                    plan.built(true, |s, tap| ready.lower(s, tap, &mut tapes))?
                };
                let build = ms(t);
                std::hint::black_box(&song);
                let t = Instant::now();
                while taped && !brief && !takes.advance().map_err(|e| e.to_string())? {
                    let went = t.elapsed();
                    if went > PACED && takes.enough(KEEPS * takes.work() / went.as_secs_f64(), 0.0) {
                        break;
                    }
                }
                let record = if taped { ms(t) } else { 0.0 };
                let mut hash = Hash(0xcbf2_9ce4_8422_2325);
                if round == 0 {
                    write!(hash, "{:?}", plan.piece).map_err(|e| e.to_string())?;
                }
                let style = compose::vau::style(tune.genre, tune.number).unwrap_or_default();
                clock::tell(&format!(
                    "BENCH|{}|{}|{round}|1|{wrote:.3}|layout={layout:.3}|build={build:.3}|record={record:.1}|style={style}|hash={:016x}|{said}",
                    tune.genre, tune.number, hash.0
                ));
            }
        }
    }
    clock::tell("BENCH-OVER");
    Ok(())
}

/// (Scratch.) Songs in full, to be compared: into files, or to the console of a page.
pub fn say(each: u64) -> Result<(), String> {
    for number in 1..=each {
        for genre in GENRES {
            let p = compose::vau::piece(genre, number)?;
            let all = format!(
                "page\t{:?}\nbeats\t{:?}\nchords\t{:?}\nlit\t{:?}\nsteps\t{:?}\nversions\t{:?}\nscore\t{:?}\n",
                p.page, p.beats, p.chords, p.lit, p.steps, p.versions, p.score
            );
            #[cfg(not(target_family = "wasm"))]
            std::fs::write(format!("{}-{number}.txt", genre.replace(' ', "-")), all).map_err(|e| e.to_string())?;
            #[cfg(target_family = "wasm")]
            compose::clock::tell(&format!("SAY|{}-{number}|{all}", genre.replace(' ', "-")));
        }
    }
    compose::clock::tell("SAY-OVER");
    Ok(())
}
