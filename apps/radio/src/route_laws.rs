//! Radio routing laws: Next, pause, genre fallback, failure backoff, and
//! anti-repeat walks for both `Any` (distinct genres) and fixed stations
//! (distinct `Option<String>` styles).

use crate::Band;
use crate::route::{Ask, Reason, Route, Station, Target};
use std::cell::RefCell;
use std::time::Duration;
use web_time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Genre {
    A,
    B,
    C,
    Plain,
}

impl Genre {
    const ALL: [Genre; 4] = [Genre::A, Genre::B, Genre::C, Genre::Plain];

    fn style(self, seed: u64) -> Option<String> {
        const STYLES: [&str; 3] = ["dark", "bright", "heavy"];
        match self {
            Genre::Plain => None,
            _ => {
                // Intentionally clusters consecutive seeds so anti-repeat must skip ahead.
                let idx = ((seed / 2) % STYLES.len() as u64) as usize;
                Some(STYLES[idx].to_owned())
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Selection {
    Any,
    Fixed(Genre),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tune {
    genre: Genre,
    seed: u64,
}

thread_local! {
    /// The songs whose kind was asked for, each once.
    static LEARNT: RefCell<Vec<Tune>> = const { RefCell::new(Vec::new()) };
}

impl Band for Selection {
    type Tune = Tune;
    type Kind = (Genre, Option<String>);

    fn tune(self, seed: u64) -> Tune {
        let genre = match self {
            Selection::Fixed(g) => g,
            Selection::Any => {
                // Clusters pairs of seeds onto the same genre to prove Station::next skips repeats.
                let idx = ((seed / 2) % Genre::ALL.len() as u64) as usize;
                Genre::ALL[idx]
            }
        };
        Tune { genre, seed }
    }

    fn seed(tune: Tune) -> u64 {
        tune.seed
    }

    fn known(self, tune: Tune) -> bool {
        LEARNT.with_borrow(|all| all.contains(&tune))
    }

    fn kind(self, tune: Tune) -> Self::Kind {
        if !self.known(tune) {
            LEARNT.with_borrow_mut(|all| all.push(tune));
        }
        let style = if self == Selection::Any {
            None
        } else {
            tune.genre.style(tune.seed)
        };
        (tune.genre, style)
    }

    fn said(tune: Tune) -> String {
        format!("{:?} {}", tune.genre, tune.seed)
    }
}

type R = Route<Selection>;
type S = Station<Selection>;
type T = Target<Selection>;

fn pick(route: &R, paused: bool, ending: bool, ready: impl Fn(Tune) -> bool) -> Option<T> {
    route
        .choose(paused, 10, ending.then_some(20), 100, ready)
        .map(|(t, _)| t)
}

fn home() -> S {
    Station::at(Selection::Fixed(Genre::A), 3)
}

fn playing() -> R {
    let mut route = Route::new(home());
    route.commit(route.wanted().unwrap());
    route.hear();
    route
}

#[test]
fn double_next_advances_twice_whether_the_first_was_committed_or_not() {
    for accepted in [false, true] {
        let mut route = playing();
        route.ask(Ask::Next);
        let first = route.wanted().unwrap();
        if accepted {
            route.commit(first);
        }
        route.ask(Ask::Next);
        assert_eq!(
            route.wanted().unwrap().station,
            home().next(None, None).next(None, None)
        );
        assert_eq!(route.heard(), Some(home()));
        if accepted {
            assert!(pick(&route, false, true, |_| true).is_none());
            route.hear();
            assert_eq!(route.heard(), Some(first.station));
        }
    }
}

#[test]
fn next_waits_while_paused_and_does_not_skip_an_unheard_ending_commitment() {
    let mut route = playing();
    assert!(pick(&route, true, true, |_| true).is_none());
    let next = pick(&route, false, true, |_| true).unwrap();
    route.commit(next);
    route.ask(Ask::Next);
    assert_eq!(route.requested().unwrap().station, next.station);
    assert!(pick(&route, false, true, |_| true).is_none());
    route.hear();
    assert!(route.wanted().is_none());
    assert_eq!(route.heard(), Some(next.station));
}

#[test]
fn paused_requests_keep_advancing_without_committing_any_song() {
    let mut route = playing();
    route.ask(Ask::Next);
    route.ask(Ask::Next);
    assert!(pick(&route, true, false, |_| true).is_none());
    let next = pick(&route, false, false, |_| true).unwrap();
    assert_eq!(next.station, home().next(None, None).next(None, None));
    assert_eq!(route.heard(), Some(home()));
}

#[test]
fn late_next_keeps_the_earlier_natural_boundary() {
    let mut route = playing();
    let fallback = route.successor().unwrap().station;
    route.ask(Ask::Next);
    let (next, at) = route.choose(false, 25, Some(20), 20, |_| true).unwrap();
    assert_eq!(next.reason, Reason::Next);
    assert_eq!(next.station, fallback);
    assert_eq!(at, 20);
    assert!(route.choose(false, 25, Some(20), 19, |_| true).is_none());
}

#[test]
fn a_genre_request_never_discards_a_good_fallback_and_stale_results_do_not_win() {
    let mut route = playing();
    let fallback = route.successor().unwrap();
    route.ask(Ask::Genre(Selection::Fixed(Genre::B)));
    let stale = route.wanted().unwrap();
    route.ask(Ask::Genre(Selection::Fixed(Genre::C)));
    let current = route.wanted().unwrap();
    assert!(pick(&route, false, false, |t| t == stale.station.tune).is_none());
    assert_eq!(
        pick(&route, false, true, |t| t == fallback.station.tune),
        Some(fallback)
    );
    assert_eq!(pick(&route, false, true, |_| true), Some(current));
    assert_eq!(
        route.choose(false, 25, Some(20), 20, |_| true),
        Some((fallback, 20))
    );
    assert_eq!(
        route.fail(current.station.tune, Instant::now()),
        Some(home().selection)
    );
    assert_eq!(route.successor(), Some(fallback));
}

#[test]
fn failures_walk_forward_at_opening_and_through_an_ending() {
    let mut now = Instant::now();
    let initial = Station::at(home().selection, 0);
    let mut manual = Route::new(initial);
    for seed in 0..3 {
        let wanted = manual.wanted().unwrap();
        assert_eq!(wanted.station.tune.seed, seed);
        manual.fail(wanted.station.tune, now);
    }
    manual.ask(Ask::Next);
    assert!(manual.wanted().unwrap().station.tune.seed > 3);

    // No styles on Plain: retries walk consecutive numbers. On styled
    // stations they also have to avoid what is playing (separate law).
    let mut opening = Route::new(Station::at(Selection::Fixed(Genre::Plain), 0));
    for seed in 0..4 {
        let wanted = opening.wanted().unwrap();
        assert_eq!(wanted.station.tune.seed, seed);
        assert_eq!(opening.jobs(now), [Some(wanted.station.tune), None]);
        opening.fail(wanted.station.tune, now);
        let retry = opening.wanted().unwrap();
        let delay = Duration::from_millis(120 << seed);
        assert_eq!(retry.retry_at(), Some(now + delay));
        assert_eq!(
            opening.jobs(now + delay - Duration::from_millis(1)),
            [None, None]
        );
        now += delay;
        assert_eq!(opening.jobs(now), [Some(retry.station.tune), None]);
    }
    let first = pick(&opening, false, false, |_| true).unwrap();
    assert_eq!(first.station.tune.seed, 4);
    opening.commit(first);
    opening.hear();
    assert_eq!(opening.heard(), Some(first.station));

    let first_retry = opening.successor().unwrap().station.tune.seed;
    for offset in 0..10 {
        let wanted = opening.successor().unwrap();
        assert_eq!(wanted.station.tune.seed, first_retry + offset);
        assert_eq!(opening.jobs(now), [None, Some(wanted.station.tune)]);
        opening.fail(wanted.station.tune, now);
        let retry = opening.successor().unwrap();
        let delay = Duration::from_millis(120 << offset.min(4));
        assert_eq!(retry.retry_at(), Some(now + delay));
        assert_eq!(
            opening.jobs(now + delay - Duration::from_millis(1)),
            [None, None]
        );
        now += delay;
        assert_eq!(opening.jobs(now), [None, Some(retry.station.tune)]);
    }
    let recovered = pick(&opening, false, true, |_| true).unwrap();
    assert_eq!(recovered.station.tune.seed, first_retry + 10);
    opening.commit(recovered);
    opening.hear();
    assert_eq!(opening.heard(), Some(recovered.station));
}

#[test]
fn repeated_next_keeps_its_cursor_but_avoids_the_audible_style() {
    let initial = Station::at(Selection::Fixed(Genre::A), 0);
    for accepted in [false, true] {
        let mut route = Route::new(initial);
        route.commit(route.wanted().unwrap());
        route.hear();
        route.ask(Ask::Next);
        let first = route.wanted().unwrap();
        if accepted {
            route.commit(first);
        }
        route.ask(Ask::Next);
        let next = route.wanted().unwrap().station.tune;
        assert!(next.seed > first.station.tune.seed);
        assert_ne!(
            next.genre.style(next.seed),
            initial.tune.genre.style(initial.tune.seed)
        );
        assert_ne!(
            next.genre.style(next.seed),
            first.station.tune.genre.style(first.station.tune.seed)
        );
    }
}

#[test]
fn the_radio_walk_distinguishes_fixed_styles_and_any_genres() {
    for selection in [
        Selection::Any,
        Selection::Fixed(Genre::A),
        Selection::Fixed(Genre::B),
        Selection::Fixed(Genre::C),
    ] {
        for seed in 0..20 {
            let here = Station::at(selection, seed);
            let next = here.next(None, None).tune;
            let prior = here.tune;
            if selection == Selection::Any {
                assert_ne!(prior.genre, next.genre);
            } else {
                assert_eq!(prior.genre, next.genre);
                assert_ne!(prior.genre.style(prior.seed), next.genre.style(next.seed));
            }
        }
    }
}

#[test]
fn a_genre_without_styles_still_advances_on_next() {
    for seed in 0..10 {
        let here = Station::at(Selection::Fixed(Genre::Plain), seed);
        let next = here.next(None, None).tune;
        assert_eq!(next.genre, Genre::Plain);
        assert_eq!(next.seed, seed + 1);
    }
}

#[test]
fn a_failed_successor_never_retries_the_audible_style_or_genre() {
    for selection in [Selection::Any, Selection::Fixed(Genre::A)] {
        let mut route = Route::new(Station::at(selection, 3));
        route.commit(route.wanted().unwrap());
        route.hear();
        let heard = route.heard().unwrap().tune;
        route.ask(Ask::Next);
        for _ in 0..16 {
            let tune = route.wanted().unwrap().station.tune;
            assert_eq!(Some(tune), route.successor().map(|s| s.station.tune));
            assert_ne!(selection.kind(tune), selection.kind(heard));
            route.fail(tune, Instant::now());
        }
    }
}

#[test]
fn a_burst_ending_with_a_station_change_does_not_repeat_the_heard_genre() {
    let mut route = Route::new(Station::at(Selection::Fixed(Genre::B), 1));
    route.commit(route.wanted().unwrap());
    route.hear();
    route.ask(Ask::Next);
    route.ask(Ask::Genre(Selection::Any));
    let next = route.wanted().unwrap().station;
    assert_eq!(next.selection, Selection::Any);
    assert_ne!(next.tune.genre, Genre::B);
}

#[test]
fn a_burst_that_misses_the_song_end_varies_against_the_fallback() {
    let mut route = playing();
    let fallback = route.successor().unwrap();
    for _ in 0..3 {
        route.ask(Ask::Next);
    }
    let prior = fallback.station.tune;
    let selection = route.selection();
    let asked = route.wanted().unwrap().station.tune;
    assert_ne!(prior, asked);
    assert_eq!(selection.kind(asked), selection.kind(prior));
    route.commit(fallback);
    route.hear();
    let actual = route.wanted().unwrap().station.tune;
    assert_ne!(selection.kind(actual), selection.kind(prior));
}

/// To learn a song's kind may take its book longer than there is sound in hand: a
/// look learns one, and once it has nothing left to learn a commitment learns none.
/// (The fault: a commitment nobody looked ahead for learns several.)
#[test]
fn a_look_learns_one_kind_and_a_commitment_none() {
    let learnt = || LEARNT.with_borrow(Vec::len);
    let mut unprepared = 0;
    for selection in std::iter::once(Selection::Any).chain(Genre::ALL.map(Selection::Fixed)) {
        for seed in 0..12 {
            for looks in [true, false] {
                LEARNT.with_borrow_mut(Vec::clear);
                let mut route = Route::new(Station::at(selection, seed));
                for _ in 0..4 {
                    loop {
                        let before = learnt();
                        if !looks || !route.look() {
                            break;
                        }
                        assert_eq!(learnt(), before + 1, "{selection:?} {seed}");
                    }
                    let before = learnt();
                    route.commit(route.wanted().unwrap());
                    if looks {
                        assert_eq!(learnt(), before, "{selection:?} {seed}");
                    } else {
                        unprepared = unprepared.max(learnt() - before);
                    }
                    route.hear();
                    route.ask(Ask::Next);
                }
            }
        }
    }
    assert!(unprepared > 1, "unprepared: {unprepared} at most");
}
