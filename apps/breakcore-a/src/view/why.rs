//! The strip under the form: where the song is in its form (FORM) and
//! what the bar playing does (WHY), in the writer's own words. One row
//! in a low window, up to four in a tall one.

use super::View;
use super::cells::{ACCENT, AMBER, DIM, TEXT, bold, flow, ink, item, move_rgb, section_rgb, tile};
use crate::genre;
use tui::ratatui::buffer::Buffer;
use tui::ratatui::layout::Rect;
use tui::ratatui::text::{Line, Span};

impl View {
    /// What the bar playing does, as the song's script says it (the last
    /// line at or before it, with how many bars ago where it is not its
    /// own).
    pub(super) fn why_now(&self) -> Option<(u32, &str)> {
        let bar = f64::from(self.bar_now());
        let upto = self.sheet.script.partition_point(|(at, _)| *at <= bar);
        let (at, said) = self.sheet.script.get(upto.checked_sub(1)?)?;
        Some(((bar - at).max(0.0) as u32, said.as_str()))
    }

    /// FORM: the section, the bar of it, how busy it is, how it is
    /// treated, and what comes after it.
    fn form_line(&self, width: u16) -> Vec<Line<'static>> {
        let sheet = &self.sheet;
        let mut items = vec![item("FORM", bold(ACCENT))];
        if let Some((k, s)) = sheet.section(self.at()) {
            let within = self.at() - s.from;
            items.push(item(s.name, bold(section_rgb(s.name))));
            items.push(tile(
                "bar",
                format!("{:.0} of {:.0}", within.floor() + 1.0, s.to - s.from),
            ));
            items.push(tile(
                "section",
                format!("{} of {}", k + 1, sheet.sections.len()),
            ));
            let filled = (s.energy.clamp(0.0, 1.0) * 8.0).round() as usize;
            let heat: String = (0..8).map(|i| if i < filled { '■' } else { '·' }).collect();
            items.push(tile("heat", heat));
            if !s.treated.is_empty() {
                items.push(tile("treated", genre::treated_said(&s.treated)));
            }
            match sheet.sections.get(k + 1) {
                Some(next) => {
                    let left = (s.to - self.at()).ceil().max(1.0);
                    items.push(vec![
                        Span::styled("then ", ink(DIM)),
                        Span::styled(next.name, bold(section_rgb(next.name))),
                        Span::styled(format!(" in {left:.0}"), ink(TEXT)),
                    ]);
                }
                None => items.push(item("then the end", ink(DIM))),
            }
        }
        flow(items, width)
    }

    /// WHY: the script's line for the bar, its chord, and its moves.
    fn why_line(&self, width: u16) -> Vec<Line<'static>> {
        let sheet = &self.sheet;
        let bar = self.bar_now();
        let mut items = vec![item("WHY ", bold(AMBER))];
        match self.why_now() {
            Some((0, said)) => items.push(item(said.to_owned(), bold(TEXT))),
            Some((ago, said)) => {
                items.push(item(said.to_owned(), ink(TEXT)));
                items.push(item(format!("({ago} bars on)"), ink(DIM)));
            }
            None => items.push(item("nothing is said of this bar", ink(DIM))),
        }
        if let Some(chord) = sheet.chords.get(bar as usize).filter(|c| !c.is_empty()) {
            items.push(tile("chord", chord.clone()));
        }
        let from = f64::from(bar);
        for m in sheet.moves_in(from, from + 1.0) {
            items.push(item(m.said.clone(), bold(move_rgb(m.kind))));
        }
        flow(items, width)
    }

    /// The strip, in `r` as far as it has rows: WHY first where there is
    /// one row only for both.
    pub(super) fn why_strip(&self, buf: &mut Buffer, r: Rect) {
        if r.height == 0 {
            return;
        }
        let (form, why) = (self.form_line(r.width), self.why_line(r.width));
        let form_rows = match r.height {
            1 => 0,
            h => (h / 2).min(form.len() as u16),
        };
        let lines = form.iter().take(usize::from(form_rows)).chain(&why);
        for (y, line) in (r.y..r.bottom()).zip(lines) {
            buf.set_line(r.x, y, line, r.width);
        }
    }
}
