//! Radio intent, independent of writer completion and audio timing.

use crate::genre::{Selection, Tune};

const RETRIES: u8 = 3;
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

    /// One bounded walk; nothing is composed to decide what comes next.
    fn after(self, cursor: u64) -> Self {
        let previous = self.tune;
        let variation = (self.selection != Selection::Any)
            .then(|| previous.genre.variation(previous.seed))
            .flatten();
        let mut candidates = (1..=LOOK).map(|n| Self::at(self.selection, cursor.wrapping_add(n)));
        candidates
            .find(|next| {
                let tune = next.tune;
                if tune.genre != previous.genre {
                    true
                } else if self.selection == Selection::Any {
                    false
                } else {
                    tune.genre.variation(tune.seed) != variation
                }
            })
            .unwrap_or_else(|| Self::at(self.selection, cursor.wrapping_add(1)))
    }

    fn next(self) -> Self {
        self.after(self.tune.seed)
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
    attempts: u8,
}

impl Target {
    fn new(station: Station, reason: Reason) -> Self {
        Self {
            station,
            reason,
            attempts: RETRIES,
        }
    }

    fn failed(self, anchor: Station) -> Self {
        Self {
            station: anchor.after(self.station.tune.seed),
            attempts: self.attempts.saturating_sub(1),
            ..self
        }
    }
}

pub struct Route {
    initial: Station,
    pub heard: Option<Station>,
    pub committed: Option<Target>,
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
                    cursor.next()
                } else if let Some(committed) = self.committed {
                    // An ending already committed but not yet heard is still the next song.
                    committed.station
                } else {
                    self.successor
                        .map_or_else(|| cursor.next(), |target| target.station)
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
                self.successor = Some(Target::new(request.station.next(), Reason::Ending));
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
        self.successor.filter(|n| n.attempts > 0)
    }

    pub fn choose(
        &self,
        paused: bool,
        ending: bool,
        ready: impl Fn(Tune) -> bool,
    ) -> Option<Target> {
        if self.committed.is_some() || (paused && self.heard.is_some()) {
            return None;
        }
        self.wanted()
            .filter(|r| ready(r.station.tune))
            .or_else(|| self.successor().filter(|n| ending && ready(n.station.tune)))
    }

    /// The engine has accepted a plan. It can no longer be replaced.
    pub fn commit(&mut self, target: Target) {
        self.committed = Some(target);
        self.successor = Some(Target::new(target.station.next(), Reason::Ending));
    }

    pub fn hear(&mut self) {
        if let Some(committed) = self.committed.take() {
            self.heard = Some(committed.station);
            self.settle_request();
        }
    }

    /// Abort a refused genre change. For a bad song number, try one of the
    /// next numbers instead, without dropping the current station's fallback.
    /// Once automatic retries run out, the next explicit press starts at the
    /// untried number saved in `successor`.
    pub fn fail(&mut self, tune: Tune) -> Option<Selection> {
        let latest = self.latest();
        if let Some(n) = self.successor.filter(|n| n.station.tune == tune) {
            self.successor = Some(n.failed(latest));
        }
        if let Some(r) = self.wanted().filter(|r| r.station.tune == tune) {
            let anchor = Station::at(r.station.selection, latest.tune.seed);
            if r.reason != Reason::Genre && r.attempts > 1 {
                self.requested = Some(r.failed(anchor));
            } else {
                self.requested = None;
                return Some(latest.selection);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genre::Genre;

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
            assert_eq!(route.wanted().unwrap().station, trap().next().next());
            assert_eq!(route.heard, Some(trap()));
            if accepted {
                assert!(route.choose(false, true, |_| true).is_none());
                route.hear();
                assert_eq!(route.heard, Some(first.station));
            }
        }
    }

    #[test]
    fn next_waits_while_paused_and_does_not_skip_an_unheard_ending_commitment() {
        let mut route = playing();
        assert!(route.choose(true, true, |_| true).is_none());
        let next = route.choose(false, true, |_| true).unwrap();
        route.commit(next);
        route.ask(Ask::Next);
        assert_eq!(route.requested.unwrap().station, next.station);
        assert!(route.choose(false, true, |_| true).is_none());
        route.hear();
        assert!(route.wanted().is_none());
        assert_eq!(route.heard, Some(next.station));
    }

    #[test]
    fn paused_requests_keep_advancing_without_committing_any_song() {
        let mut route = playing();
        route.ask(Ask::Next);
        route.ask(Ask::Next);
        assert!(route.choose(true, false, |_| true).is_none());
        let next = route.choose(false, false, |_| true).unwrap();
        assert_eq!(next.station, trap().next().next());
        assert_eq!(route.heard, Some(trap()));
    }

    #[test]
    fn next_just_before_an_ending_uses_the_prepared_song_at_the_manual_boundary() {
        let mut route = playing();
        let fallback = route.successor().unwrap().station;
        route.ask(Ask::Next);
        let next = route.choose(false, true, |_| true).unwrap();
        assert_eq!(next.reason, Reason::Next);
        assert_eq!(next.station, fallback);
    }

    #[test]
    fn a_genre_request_never_discards_a_good_fallback_and_stale_results_do_not_win() {
        let mut route = playing();
        let fallback = route.successor().unwrap();
        route.ask(Ask::Genre(Selection::Genre(Genre::Baroque)));
        let stale = route.wanted().unwrap();
        route.ask(Ask::Genre(Selection::Genre(Genre::Thall)));
        let current = route.wanted().unwrap();
        assert!(
            route
                .choose(false, false, |t| t == stale.station.tune)
                .is_none()
        );
        assert_eq!(
            route.choose(false, true, |t| t == fallback.station.tune),
            Some(fallback)
        );
        assert_eq!(route.choose(false, true, |_| true), Some(current));
        assert_eq!(route.fail(current.station.tune), Some(trap().selection));
        assert_eq!(route.successor(), Some(fallback));
    }

    #[test]
    fn refusals_move_on_and_automatic_retries_are_bounded() {
        let mut route = playing();
        let first = route.successor().unwrap();
        for _ in 0..RETRIES {
            route.fail(route.successor().unwrap().station.tune);
        }
        assert!(route.successor().is_none());
        route.ask(Ask::Next);
        let next = route.wanted().unwrap();
        assert_ne!(first.station, next.station);
        route.fail(next.station.tune);
        let recovered = route.choose(false, false, |_| true).unwrap();
        assert_ne!(next.station, recovered.station);
        route.commit(recovered);
        route.hear();
        assert_eq!(route.successor().unwrap().station, recovered.station.next());
    }

    #[test]
    fn the_radio_walk_distinguishes_fixed_styles_and_any_genres() {
        for selection in Selection::all() {
            for seed in 0..20 {
                let here = Station::at(selection, seed);
                let next = here.next().tune;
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
