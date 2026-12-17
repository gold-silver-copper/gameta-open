//! The field journal: the player's own notes (`gunfight_sim::journal`),
//! read with the world held. I opens it from the fight or the pause page
//! and leaves it the way it came (so does Esc); A and D, the wheel, or the
//! choices at its foot turn its pages.
use glam::Vec2;

use gunfight_draw::Quad;

use super::{Play, Shown};
use crate::{
    bindings::Action,
    pages::{self, Choices},
};

#[derive(Default)]
pub(super) struct Journal {
    pub page: usize,
    /// How many pages the last picture drawn needed.
    pub pages: usize,
    /// Opened from the pause page: leaving it goes back there.
    pub from_pause: bool,
    /// Wheel turned and not yet a whole page.
    wheel: f32,
}

impl Play {
    pub(super) fn open_journal(&mut self) {
        self.journal = Journal {
            from_pause: self.shown == Some(Shown::Paused),
            ..Journal::default()
        };
        self.shown = Some(Shown::Journal);
        // The page left has no choice under the next click.
        self.choices.clear();
    }

    /// The journal's own keys and choices; no other page's act under it.
    pub(super) fn journal_keys(&mut self, mut chose: impl FnMut(Action) -> bool) {
        if chose(Action::Pause) || chose(Action::Journal) {
            self.shown = self.journal.from_pause.then_some(Shown::Paused);
            self.choices.clear();
        } else if chose(Action::Earlier) {
            self.turn(-1.0);
        } else if chose(Action::Later) {
            self.turn(1.0);
        }
    }

    /// `by` pages on (back if negative), no further than the first or last.
    pub(super) fn turn(&mut self, by: f32) {
        self.journal.wheel += by;
        let whole = self.journal.wheel.trunc();
        self.journal.wheel -= whole;
        let last = self.journal.pages.saturating_sub(1);
        let page = self.journal.page.saturating_add_signed(whole as isize);
        self.journal.page = page.min(last);
        if (self.journal.page == 0 && self.journal.wheel < 0.0)
            || (self.journal.page == last && self.journal.wheel > 0.0)
        {
            self.journal.wheel = 0.0;
        }
    }

    pub(super) fn journal_page(
        &mut self,
        quads: &mut Vec<Quad>,
        cursor: Option<Vec2>,
        size: [u32; 2],
    ) -> Choices {
        let mut sections = gunfight_sim::journal::sections(&self.world);
        if sections.is_empty() {
            sections.push(gunfight_sim::journal::Section {
                title: "Field notes",
                lines: vec!["Unable to read right now.".into()],
            });
        }
        let back = if self.journal.from_pause {
            "back"
        } else {
            "resume"
        };
        let turned = (self.journal.page, back);
        let (choices, pages) = pages::journal(quads, &sections, turned, cursor, size);
        self.journal.pages = pages;
        self.journal.page = self.journal.page.min(pages.saturating_sub(1));
        choices
    }
}
