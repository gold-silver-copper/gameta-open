//! What a song needs of its reels and when: so that one whose reels are still
//! being recorded is never played past what is on them.

use crate::song::Song;
use crate::tape::deck::Deck;
use crate::tape::reel::Reel;
use crate::tape::take::{Cut, Motion, Take};
use std::sync::Arc;

/// Seconds of its reel a play in grains may read past its stretch: a grain's whole
/// length at its fastest, its spray and its search. (More than any does.)
const GRAINS: f64 = 0.5;

/// A play begins, and by then its reel is to be there up to a frame.
#[derive(Clone, Debug)]
pub struct Need {
    /// The song frame.
    pub at: u64,
    pub reel: Arc<Reel>,
    pub to: u64,
    pub from: u64,
}

/// All a song needs, in the order it does. (Not what a head is moved to by
/// [`Deck::SCRUB`] while it plays: that is counted if it was too soon,
/// [`Reel::missed`].)
#[derive(Debug, Default)]
pub struct Needs {
    all: Vec<Need>,
    met: usize,
}

impl Needs {
    /// What `song` needs that is not there yet.
    pub fn of(song: &Song) -> Needs {
        let mut all = Vec::new();
        for (node, lane) in song.graph().nodes.iter().zip(song.lanes().iter()) {
            let Some(deck) = node.ident.recipe.downcast_ref::<Deck>() else {
                continue;
            };
            let reel = deck.reel();
            let there = reel.recorded();
            for (note, hit) in lane.notes.iter().zip(&lane.hits) {
                let Some(Take(play)) = hit.downcast_ref::<Take>() else {
                    continue;
                };
                let to = reaches(&play.cut, reel);
                if to > there {
                    let (at, reel) = (note.start, reel.clone());
                    let from = play.cut.span.from().0;
                    all.push(Need { at, reel, to, from });
                }
            }
        }
        all.sort_by_key(|n| n.at);
        Needs { all, met: 0 }
    }

    /// Each, the soonest first.
    pub fn each(&self) -> &[Need] {
        &self.all
    }

    /// The song frame it may be played up to now; none: to its end.
    pub fn until(&mut self) -> Option<u64> {
        while let Some(next) = self.all.get(self.met) {
            if next.reel.recorded() < next.to {
                return Some(next.at);
            }
            self.met += 1;
        }
        None
    }
}

/// How far into its reel a play reads: its stretch, and what it falls silent over.
fn reaches(cut: &Cut, reel: &Reel) -> u64 {
    let past = match cut.motion {
        Motion::Tape => f64::from(cut.edges.release()),
        Motion::Grains(_) => GRAINS,
    };
    let past = (past * f64::from(reel.rate())).ceil() as u64 + 2;
    (cut.span.to().0 + past).min(reel.frames())
}
