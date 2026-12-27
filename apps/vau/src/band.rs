//! The stations: a genre with a book of songs, or any of them; a song is a
//! genre and a number, written as [`Page`] and the engine's song.

use crate::page::Page;
use compose::pattern::lower::{PartTap, Recordings, Tapes};
use compose::pattern::score::Score;
use compose::pattern::time::Refused;
use compose::vau::GENRES;
use radio::Step;
use std::sync::atomic::{AtomicBool, Ordering};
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
    /// When it was: nobody hears it sooner.
    handed: Option<Instant>,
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
        let going = || active.load(Ordering::Acquire) && (!page || began.elapsed() < slice);
        if let Some(ahead) = &mut self.ahead {
            let Ahead {
                takes,
                song,
                since,
                handed,
            } = ahead;
            let through = takes.record_while(going).map_err(said)?;
            let paced = since.elapsed();
            let keeps = if alone { KEEPS } else { KEEPS_ON };
            let pace = keeps * takes.work() / paced.as_secs_f64().max(1e-3);
            if let Some(written) =
                song.take_if(|_| through || paced > PACED && takes.enough(pace, 0.0))
            {
                *handed = Some(Instant::now());
                return Ok(Step::Ahead(written));
            }
            // (Far enough before the song, the pictures come first: at half this pace
            // it still would be. The pace is that of all the time since it began, and
            // so falls as it waits, until it does not any more.)
            let played = handed.map_or(0.0, |at| at.elapsed().as_secs_f64());
            let easy = takes.enough(0.5 * pace, played);
            if through && let Some(Ahead { takes, .. }) = self.ahead.take() {
                takes.keep(tapes);
                return Ok(Step::Through);
            }
            return Ok(if easy { Step::Easy } else { Step::More });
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
                Step::More | Step::Easy => steps += 1,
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
