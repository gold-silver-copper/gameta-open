//! Radio intent, independent of writer completion and audio timing.

use crate::genre::{Selection, Tune};
use std::time::{Duration, Instant};

const RETRY_MS: u64 = 120;
const MAX_BACKOFF: u8 = 4;
const LOOK: u64 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Next,
    Genre(Selection),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Station {
    pub selection: Selection,
    pub tune: Tune,
}

impl Station {
    pub fn at(selection: Selection, seed: u64) -> Self {
        Self {
            selection,
            tune: selection.tune(seed),
        }
    }

    /// Try the next numbers in order. Prefer a different variation from
    /// both the request cursor and what is or will be heard. If the small
    /// window can't satisfy all three, at least try to vary the audible song.
    fn next(self, heard: Option<Tune>, committed: Option<Tune>) -> Self {
        let kind = |t: Tune| {
            let variation = if self.selection == Selection::Any {
                None
            } else {
                t.genre.variation(t.seed)
            };
            (t.genre, variation)
        };
        let banned = [Some(self.tune), heard, committed].map(|t| t.map(kind));
        let audible = kind(committed.or(heard).unwrap_or(self.tune));
        let mut different = None;
        for n in 1..=LOOK {
            let next = Self::at(self.selection, self.tune.seed.wrapping_add(n));
            let k = kind(next.tune);
            if !banned.contains(&Some(k)) {
                return next;
            }
            if k != audible && different.is_none() {
                different = Some(next);
            }
        }
        different.unwrap_or_else(|| Self::at(self.selection, self.tune.seed.wrapping_add(1)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Opening,
    Next,
    Genre,
    Ending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub station: Station,
    pub reason: Reason,
    misses: u8,
    retry_at: Option<Instant>,
}

impl Target {
    fn new(station: Station, reason: Reason) -> Self {
        Self {
            station,
            reason,
            misses: 0,
            retry_at: None,
        }
    }

    fn due(self, now: Instant) -> bool {
        self.retry_at.is_none_or(|at| now >= at)
    }

    fn failed(self, now: Instant) -> Self {
        let delay = Duration::from_millis(RETRY_MS << self.misses.min(MAX_BACKOFF));
        Self {
            station: Station::at(
                self.station.selection,
                self.station.tune.seed.wrapping_add(1),
            ),
            misses: self.misses.saturating_add(1),
            retry_at: Some(now + delay),
            ..self
        }
    }
}

pub struct Route {
    initial: Station,
    heard: Option<Station>,
    committed: Option<Target>,
    requested: Option<Target>,
    successor: Option<Target>,
}

impl Route {
    pub fn new(initial: Station) -> Self {
        Self {
            initial,
            heard: None,
            committed: None,
            requested: Some(Target::new(initial, Reason::Opening)),
            successor: None,
        }
    }

    fn latest(&self) -> Station {
        self.committed
            .map(|target| target.station)
            .or(self.heard)
            .unwrap_or(self.initial)
    }

    pub fn ask(&mut self, ask: Ask) {
        let cursor = self
            .requested
            .map(|target| target.station)
            .or(self.heard)
            .unwrap_or(self.latest());
        let (station, reason) = match ask {
            Ask::Genre(selection) => (Station::at(selection, cursor.tune.seed), Reason::Genre),
            Ask::Next => {
                let station = if self.requested.is_some() {
                    cursor.next(
                        self.heard.map(|s| s.tune),
                        self.committed.map(|r| r.station.tune),
                    )
                } else if let Some(committed) = self.committed {
                    // An ending already committed but not yet heard is still the next song.
                    committed.station
                } else {
                    self.successor
                        .map_or_else(|| cursor.next(None, None), |target| target.station)
                };
                (station, Reason::Next)
            }
        };
        self.requested = Some(Target::new(station, reason));
        self.settle_request();
    }

    fn settle_request(&mut self) {
        if self.committed.is_none()
            && let (Some(heard), Some(request)) = (self.heard, self.requested)
            && heard.tune == request.station.tune
        {
            self.requested = None;
            if heard.selection != request.station.selection {
                self.heard = Some(request.station);
                self.successor = Some(Target::new(
                    request.station.next(None, None),
                    Reason::Ending,
                ));
            }
        }
    }

    pub fn selection(&self) -> Selection {
        self.requested
            .map_or_else(|| self.latest().selection, |r| r.station.selection)
    }

    pub fn wanted(&self) -> Option<Target> {
        self.requested.filter(|r| {
            self.committed
                .is_none_or(|c| c.station.tune != r.station.tune)
        })
    }

    pub fn successor(&self) -> Option<Target> {
        self.successor
    }

    /// Only jobs whose retry delay has elapsed may reach the writer.
    pub fn jobs(&self, now: Instant) -> [Option<Tune>; 2] {
        [self.wanted(), self.successor()]
            .map(|target| target.filter(|t| t.due(now)).map(|t| t.station.tune))
    }

    /// Compare the real frame dates. An automatic change is not final
    /// until close to its boundary, even if its audio is ready early.
    pub fn choose(
        &self,
        paused: bool,
        manual_at: u64,
        ending_at: Option<u64>,
        commit_by: u64,
        ready: impl Fn(Tune) -> bool,
    ) -> Option<(Target, u64)> {
        if self.committed.is_some() || (paused && self.heard.is_some()) {
            return None;
        }
        let manual = self.wanted().filter(|r| ready(r.station.tune));
        let ending = self
            .successor()
            .filter(|n| ready(n.station.tune))
            .zip(ending_at);
        if let Some((fallback, at)) = ending
            && (manual.is_none() || at < manual_at)
        {
            let next = manual
                .filter(|r| r.station.tune == fallback.station.tune)
                .unwrap_or(fallback);
            return (at <= commit_by).then_some((next, at));
        }
        manual.map(|next| (next, manual_at))
    }

    /// The engine has accepted a plan. It can no longer be replaced.
    pub fn commit(&mut self, target: Target) {
        self.committed = Some(target);
        self.successor = Some(Target::new(target.station.next(None, None), Reason::Ending));
    }

    pub fn hear(&mut self) {
        if let Some(committed) = self.committed.take() {
            self.heard = Some(committed.station);
            self.settle_request();
        }
    }

    /// Keep trying subsequent numbers with a capped backoff. A refused
    /// station change leaves the current station and its fallback in place.
    pub fn fail(&mut self, tune: Tune, now: Instant) -> Option<Selection> {
        if let Some(n) = self.successor.filter(|n| n.station.tune == tune) {
            self.successor = Some(n.failed(now));
        }
        if let Some(r) = self.wanted().filter(|r| r.station.tune == tune) {
            if r.reason == Reason::Genre && (self.heard.is_some() || self.committed.is_some()) {
                self.requested = None;
                return Some(self.latest().selection);
            }
            self.requested = Some(r.failed(now));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genre::Genre;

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
            assert_eq!(route.heard, Some(trap()));
            if accepted {
                assert!(pick(&route, false, true, |_| true).is_none());
                route.hear();
                assert_eq!(route.heard, Some(first.station));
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
        assert_eq!(route.requested.unwrap().station, next.station);
        assert!(pick(&route, false, true, |_| true).is_none());
        route.hear();
        assert!(route.wanted().is_none());
        assert_eq!(route.heard, Some(next.station));
    }

    #[test]
    fn paused_requests_keep_advancing_without_committing_any_song() {
        let mut route = playing();
        route.ask(Ask::Next);
        route.ask(Ask::Next);
        assert!(pick(&route, true, false, |_| true).is_none());
        let next = pick(&route, false, false, |_| true).unwrap();
        assert_eq!(next.station, trap().next(None, None).next(None, None));
        assert_eq!(route.heard, Some(trap()));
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
            assert_eq!(retry.retry_at, Some(now + delay));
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
        assert_eq!(opening.heard, Some(first.station));

        let first_retry = opening.successor().unwrap().station.tune.seed;
        for offset in 0..10 {
            let wanted = opening.successor().unwrap();
            assert_eq!(wanted.station.tune.seed, first_retry + offset);
            assert_eq!(opening.jobs(now), [None, Some(wanted.station.tune)]);
            opening.fail(wanted.station.tune, now);
            let retry = opening.successor().unwrap();
            let delay = Duration::from_millis(120 << offset.min(4));
            assert_eq!(retry.retry_at, Some(now + delay));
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
        assert_eq!(opening.heard, Some(recovered.station));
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
}
