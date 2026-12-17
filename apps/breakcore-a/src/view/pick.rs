//! One list over the screen for every choice there is: the genres, then
//! each setting of the song's genre that is a choice among names (a world,
//! a style, a form...), grouped under the setting's name. What it offers
//! is read from the genres' own types each time it opens, so a genre or a
//! world the generator gains is in it with no word written here. Typing
//! filters it, the arrows cue a row; nothing changes until Enter or a
//! click takes it (Escape leaves the song as it was).

use crate::genre::GenreId;

/// What taking a row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Another genre, at the same seed, from its start.
    Genre(GenreId),
    /// The setting at this place among the genre's settings, at this one
    /// of its names.
    Set(usize, usize),
}

/// One thing the list offers: the group it is under (`genre`, or its
/// setting's name), its own name, what its setting does, and what taking
/// it does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub group: &'static str,
    pub name: &'static str,
    pub says: &'static str,
    pub pick: Pick,
}

/// One row of the open list: a group's header, or a choice (by its place
/// among the choices).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row {
    Header(&'static str),
    Item(usize),
}

/// The open list.
#[derive(Clone, Debug, PartialEq)]
pub struct Picker {
    /// What has been typed: the rows shown are the ones it is in.
    pub filter: String,
    /// The choice cued (as in [`Row::Item`]).
    pub cue: usize,
    /// The first row shown, when there are more than fit.
    pub offset: usize,
}

impl Picker {
    /// A list cued on choice `cue`.
    pub fn new(cue: usize) -> Picker {
        Picker {
            filter: String::new(),
            cue,
            offset: 0,
        }
    }

    /// The rows shown: each group, in the order its first choice comes,
    /// under its header, with the choices the filter is in (by name or by
    /// group, any case). A group none of whose choices is shown has no
    /// header.
    pub fn rows(&self, choices: &[Choice]) -> Vec<Row> {
        let typed = self.filter.to_lowercase();
        let shown = |c: &Choice| {
            c.name.to_lowercase().contains(&typed) || c.group.to_lowercase().contains(&typed)
        };
        let mut rows = Vec::new();
        let mut last = None;
        for (k, c) in choices.iter().enumerate().filter(|(_, c)| shown(c)) {
            if last != Some(c.group) {
                rows.push(Row::Header(c.group));
                last = Some(c.group);
            }
            rows.push(Row::Item(k));
        }
        rows
    }

    /// The cue moved `by` rows among the choices shown (headers skipped),
    /// held at the first and the last.
    pub fn step(&mut self, rows: &[Row], by: isize) {
        let items: Vec<usize> = (rows.iter())
            .filter_map(|r| match r {
                Row::Item(k) => Some(*k),
                Row::Header(_) => None,
            })
            .collect();
        let Some(last) = items.len().checked_sub(1) else {
            return;
        };
        let to = match items.iter().position(|k| *k == self.cue) {
            Some(at) => at.saturating_add_signed(by).min(last),
            None => 0,
        };
        self.cue = items.get(to).copied().unwrap_or(self.cue);
    }

    /// After the filter changed: the cue on a row still shown, the list
    /// from its top.
    pub fn keep_cue(&mut self, rows: &[Row]) {
        if !rows.contains(&Row::Item(self.cue)) {
            self.step(rows, 0);
        }
        self.offset = 0;
    }

    /// The first of `rows` to show in a list `tall` rows high, so that the
    /// cue is on the page (and its group's header, where that fits).
    pub fn page(&mut self, rows: &[Row], tall: usize) -> usize {
        let tall = tall.max(1);
        if let Some(at) = rows.iter().position(|r| *r == Row::Item(self.cue)) {
            let above = at.checked_sub(1).and_then(|k| rows.get(k));
            let head = at - usize::from(matches!(above, Some(Row::Header(_))));
            if head < self.offset {
                self.offset = head;
            } else if at >= self.offset + tall {
                self.offset = at + 1 - tall;
            }
        }
        self.offset = self.offset.min(rows.len().saturating_sub(tall));
        self.offset
    }
}
