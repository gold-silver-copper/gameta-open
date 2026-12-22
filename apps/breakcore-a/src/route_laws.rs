//! The radio's walk and its asks, over breakcore-a's genres.

use crate::genre::{Genre, Selection, Tune};
use radio::route::{Ask, Reason};
use std::time::{Duration, Instant};

type Route = radio::route::Route<Selection>;
type Station = radio::route::Station<Selection>;
type Target = radio::route::Target<Selection>;

fn pick(
    route: &Route,
    paused: bool,
    ending: bool,
    ready: impl Fn(Tune) -> bool,
) -> Option<Target> {
    route
        .choose(paused, 10, ending.then_some(20), 100, ready)
        .map(|(t, _)| t)
}

fn trap() -> Station {
    Station::at(Selection::Genre(Genre::Trap), 3)
}

fn playing() -> Route {
    let mut route = Route::new(trap());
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
            trap().next(None, None).next(None, None)
        );
        assert_eq!(route.heard(), Some(trap()));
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
    assert_eq!(next.station, trap().next(None, None).next(None, None));
    assert_eq!(route.heard(), Some(trap()));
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
    route.ask(Ask::Genre(Selection::Genre(Genre::Baroque)));
    let stale = route.wanted().unwrap();
    route.ask(Ask::Genre(Selection::Genre(Genre::Thall)));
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
        Some(trap().selection)
    );
    assert_eq!(route.successor(), Some(fallback));
}

#[test]
fn failures_walk_forward_at_opening_and_through_an_ending() {
    let mut now = Instant::now();
    let initial = Station::at(trap().selection, 0);
    let mut manual = Route::new(initial);
    for seed in 0..3 {
        let wanted = manual.wanted().unwrap();
        assert_eq!(wanted.station.tune.seed, seed);
        manual.fail(wanted.station.tune, now);
    }
    manual.ask(Ask::Next);
    assert_eq!(manual.wanted().unwrap().station.tune.seed, 4);

    let mut opening = Route::new(Station::at(trap().selection, 0));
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
    let initial = Station::at(Selection::Genre(Genre::Dubstep), 0);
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
            next.genre.variation(next.seed),
            initial.tune.genre.variation(initial.tune.seed)
        );
        assert_ne!(
            next.genre.variation(next.seed),
            first.station.tune.genre.variation(first.station.tune.seed)
        );
    }
}

#[test]
fn the_radio_walk_distinguishes_fixed_styles_and_any_genres() {
    for selection in Selection::all() {
        for seed in 0..20 {
            let here = Station::at(selection, seed);
            let next = here.next(None, None).tune;
            let prior = here.tune;
            if selection == Selection::Any {
                assert_ne!(prior.genre, next.genre);
            } else {
                assert_eq!(prior.genre, next.genre);
                assert_ne!(
                    prior.genre.variation(prior.seed),
                    next.genre.variation(next.seed)
                );
            }
        }
    }
}
