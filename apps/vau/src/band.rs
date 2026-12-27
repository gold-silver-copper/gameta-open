//! The stations: a genre with a book of songs, or any of them; a song is a
//! genre and a number, written as [`Page`] and the engine's song.

use crate::page::Page;
use compose::pattern::lower::{Recordings, Tapes};
use compose::vau::GENRES;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;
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

impl Plan {
    fn layout(&self) -> (Page, u64) {
        let began = Instant::now();
        let page = Page::of(self.tune, &self.piece);
        (page, began.elapsed().as_millis() as u64)
    }

    /// Its next step; `alone` while no song has been heard yet.
    pub fn advance(
        &mut self,
        tapes: &mut Tapes,
        active: &AtomicBool,
        alone: bool,
    ) -> Result<Poll<radio::Written<Page>>, String> {
        // Layout is another whole-page pass. On a browser give input and
        // audio a turn after it, before committing to any recording.
        if cfg!(target_family = "wasm") && self.layout.is_none() {
            self.layout = Some(self.layout());
            return Ok(Poll::Pending);
        }
        let began = Instant::now();
        let slice = if alone { ALONE } else { SLICE };
        let takes = self
            .takes
            .get_or_insert_with(|| tapes.prepare(&self.piece.score));
        let ready = takes
            .record_while(|| {
                active.load(Ordering::Acquire)
                    && (!cfg!(target_family = "wasm") || began.elapsed() < slice)
            })
            .map_err(|e| e.to_string())?;
        self.recording += began.elapsed();
        if !ready {
            return Ok(Poll::Pending);
        }
        self.finish(true, tapes).map(Poll::Ready)
    }

    fn finish(&mut self, scopes: bool, tapes: &mut Tapes) -> Result<radio::Written<Page>, String> {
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
        let tap_ref: Option<compose::pattern::lower::PartTap<'_>> =
            scopes.then_some(&tap as compose::pattern::lower::PartTap<'_>);
        let song = match self.takes.take() {
            Some(ready) => ready.lower(&piece.score, tap_ref, tapes),
            None => compose::pattern::lower::lower_with(&piece.score, tap_ref, tapes),
        }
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
