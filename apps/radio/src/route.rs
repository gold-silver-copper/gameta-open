//! Radio intent, independent of writer completion and audio timing.

use crate::Band;
use std::time::Duration;
use web_time::Instant;

const RETRY_MS: u64 = 120;
const MAX_BACKOFF: u8 = 4;
const LOOK: u64 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask<B> {
    Next,
    Genre(B),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Station<B: Band> {
    pub selection: B,
    pub tune: B::Tune,
}

impl<B: Band> Station<B> {
    pub fn at(selection: B, seed: u64) -> Self {
        Self {
            selection,
            tune: selection.tune(seed),
        }
    }

    /// Try the next numbers in order. Prefer a different variation from
    /// both the request cursor and what is or will be heard. If the small
    /// window can't satisfy all three, at least try to vary the audible song.
    pub fn next(self, heard: Option<B::Tune>, committed: Option<B::Tune>) -> Self {
        let kind = |t: B::Tune| self.selection.kind(t);
        let banned = [Some(self.tune), heard, committed].map(|t| t.map(kind));
        let audible = kind(committed.or(heard).unwrap_or(self.tune));
        let mut different = None;
        for n in 1..=LOOK {
            let next = Self::at(self.selection, B::seed(self.tune).wrapping_add(n));
            let k = kind(next.tune);
            if !banned.iter().any(|b| b.as_ref() == Some(&k)) {
                return next;
            }
            if k != audible && different.is_none() {
                different = Some(next);
            }
        }
        different.unwrap_or_else(|| Self::at(self.selection, B::seed(self.tune).wrapping_add(1)))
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
pub struct Target<B: Band> {
    pub station: Station<B>,
    pub reason: Reason,
    misses: u8,
    retry_at: Option<Instant>,
}

impl<B: Band> Target<B> {
    fn new(station: Station<B>, reason: Reason) -> Self {
        Self {
            station,
            reason,
            misses: 0,
            retry_at: None,
        }
    }

    /// When it may be written again, after a failure.
    pub fn retry_at(self) -> Option<Instant> {
        self.retry_at
    }

    fn due(self, now: Instant) -> bool {
        self.retry_at.is_none_or(|at| now >= at)
    }

    fn failed(self, now: Instant) -> Self {
        let delay = Duration::from_millis(RETRY_MS << self.misses.min(MAX_BACKOFF));
        Self {
            station: Station::at(
                self.station.selection,
                B::seed(self.station.tune).wrapping_add(1),
            ),
            misses: self.misses.saturating_add(1),
            retry_at: Some(now + delay),
            ..self
        }
    }
}

pub struct Route<B: Band> {
    initial: Station<B>,
    heard: Option<Station<B>>,
    committed: Option<Target<B>>,
    requested: Option<Target<B>>,
    successor: Option<Target<B>>,
}

impl<B: Band> Route<B> {
    pub fn new(initial: Station<B>) -> Self {
        Self {
            initial,
            heard: None,
            committed: None,
            requested: Some(Target::new(initial, Reason::Opening)),
            successor: None,
        }
    }

    fn latest(&self) -> Station<B> {
        self.committed
            .map(|target| target.station)
            .or(self.heard)
            .unwrap_or(self.initial)
    }

    pub fn ask(&mut self, ask: Ask<B>) {
        let cursor = self
            .requested
            .map(|target| target.station)
            .or(self.heard)
            .unwrap_or(self.latest());
        let (station, reason) = match ask {
            Ask::Genre(selection) => (Station::at(selection, B::seed(cursor.tune)), Reason::Genre),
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

    /// What is heard now, and what was asked for and not yet heard.
    pub fn heard(&self) -> Option<Station<B>> {
        self.heard
    }

    pub fn requested(&self) -> Option<Target<B>> {
        self.requested
    }

    pub fn selection(&self) -> B {
        self.requested
            .map_or_else(|| self.latest().selection, |r| r.station.selection)
    }

    pub fn wanted(&self) -> Option<Target<B>> {
        self.requested.filter(|r| {
            self.committed
                .is_none_or(|c| c.station.tune != r.station.tune)
        })
    }

    pub fn successor(&self) -> Option<Target<B>> {
        self.successor
    }

    /// Only jobs whose retry delay has elapsed may reach the writer.
    pub fn jobs(&self, now: Instant) -> [Option<B::Tune>; 2] {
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
        ready: impl Fn(B::Tune) -> bool,
    ) -> Option<(Target<B>, u64)> {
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
    pub fn commit(&mut self, target: Target<B>) {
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
    pub fn fail(&mut self, tune: B::Tune, now: Instant) -> Option<B> {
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
