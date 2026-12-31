//! The first quarter of an hour: one thing at a time, on the real campaign.

use super::{Act, App, Pick};
use crate::sim::atlas::Fleet;
use crate::sim::desk::{Desk, Source};
use crate::words;
use board::{Align, Face, State, Ui};
use gpu::Rect;

/// What the player has already done.
#[derive(Clone, Debug, Default)]
pub struct Lesson {
    looked: bool,
    wrote: bool,
    aimed: bool,
    sent: bool,
    read: bool,
    weighed: bool,
}

/// The squadron with the best chance to matter in the first quarrel.
fn best(d: &Desk) -> Option<(Fleet, &'static str)> {
    let c = d.open_cases().next()?;
    let place = Desk::case_place(c);
    d.fleets
        .iter()
        .filter(|f| f.strength > 0)
        .filter_map(|f| {
            let v = d.plan(f.fleet, place, false, false)?;
            let day = v.last()?.arrives;
            Some((
                day > c.deadline,
                std::cmp::Reverse(f.strength),
                day,
                f.fleet,
            ))
        })
        .min()
        .map(|(_, _, _, f)| (f, words::port(place)))
}

impl Lesson {
    pub fn saw(&mut self, a: &Act) {
        match a {
            Act::Pick(Pick::Quarrel(_)) | Act::Look(Pick::Quarrel(_)) if !self.wrote => {
                self.looked = true;
            }
            Act::Pick(Pick::Own(_)) => self.wrote = true,
            Act::Pick(Pick::Quarrel(_) | Pick::Port(_)) => self.aimed |= self.wrote,
            Act::Send => self.sent |= self.aimed,
            Act::Read(_) => self.read = true,
            Act::Ask(_) | Act::Mark(..) | Act::MarkCopies(..) => self.weighed = true,
            _ => {}
        }
    }

    /// Nothing more to teach.
    pub fn over(&self, d: &Desk) -> bool {
        d.season > 0 || (self.sent && self.read && self.weighed)
    }

    fn words(&self, app: &App, d: &Desk) -> Option<(&'static str, String)> {
        let papers = d
            .reports
            .iter()
            .any(|r| matches!(r.source, Source::Press(_)));
        if d.open_cases().next().is_none() && !self.sent {
            return Some((
                "Your desk",
                "The world is quiet, as far as anyone has written. The marks on the chart are where the naval annual puts every squadron today. From now on you only know what comes in by wire. Press Go on.".into(),
            ));
        }
        if !self.looked && !self.wrote {
            return Some((
                "A quarrel",
                "Its card is on the left: the day it is settled, what it is worth to us, and who may be there. Click the card to read what it is about.".into(),
            ));
        }
        let (f, place) = best(d)?;
        if !self.wrote {
            return Some((
                "Send somebody",
                format!(
                    "The {} could be there in time. Click it, on the left or on the chart.",
                    words::fleet(f)
                ),
            ));
        }
        if !self.aimed && app.draft.is_some() {
            return Some((
                "Write the order",
                format!(
                    "Choose {place} as the port to sail to. The gold line is the way your letter goes; it may take longer than you like. The dashes are his voyage."
                ),
            ));
        }
        if !self.sent && app.draft.is_some() {
            return Some((
                "His page",
                "When the day comes you may be too far away to ask. \u{201c}Unless told of more\u{201d} is a good page to begin with: he gives way to what he sees, and to what you last wrote. Then press Send order.".into(),
            ));
        }
        if self.sent && !papers {
            return Some((
                "Now wait, and read",
                "Press Go on. The envelope is your order. What comes in on the right tells you what others are doing, or what somebody says they are.".into(),
            ));
        }
        if self.sent && !self.read {
            return Some((
                "A newspaper",
                "Papers have begun to write about rivals. Pick one of their telegrams on the right. Look at how old it is, and whether others use the same words.".into(),
            ));
        }
        if self.read && !self.weighed && app.read.is_some() {
            return Some((
                "Is it true?",
                "Ask, and for \u{a3}1 someone goes to find out who saw it. Or doubt it: it stops counting, here and in what your captains are told. Four copies of one story are still one story.".into(),
            ));
        }
        None
    }

    pub fn draw(&self, app: &App, d: &Desk, ui: &mut Ui<Act>) {
        let Some((head, text)) = self.words(app, d) else {
            return;
        };
        let t = ui.theme;
        let w = 430.0;
        let lines = ui.paint.wrap(&text, 16.5, Face::Serif, w - 28.0).len() as f32;
        let h = 72.0 + lines * 21.5;
        let area = Rect::new(312.0, 62.0, w, h);
        let mut r = ui.panel(area);
        ui.paint.frame(area, 3.0, 2.0, t.accent);
        let mut top = r.take_top(26.0);
        let skip = top.take_right(96.0);
        ui.write(top, head, 19.0, Face::SerifBold, t.accent, Align::Left);
        ui.button(skip, "Skip lesson", State::Plain, Act::SkipLesson);
        r.take_top(6.0);
        ui.paint
            .paragraph(r.x, r.y, r.w, &text, 16.5, Face::Serif, t.text);
    }
}
