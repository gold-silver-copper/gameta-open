//! The page in cells: each row the view laid out, its letters in the ink
//! of what they are and when.

use crate::page::{Line, Page, Shift};
use crate::read::{Class, Pos};
use crate::view::{GUTTER, Row, View, ink, put, written_letters};
use tui::ratatui::buffer::Buffer;
use tui::ratatui::layout::Rect;
use tui::ratatui::style::Modifier;

/// The page into `r`: the rows from the view's scroll, centred as a
/// block if there is room beside it.
pub fn page(view: &View, buf: &mut Buffer, r: Rect) {
    let page = &view.page;
    if page.lines.is_empty() {
        let said = if view.busy.is_empty() {
            "writing"
        } else {
            view.busy.as_str()
        };
        let w = said.chars().count() as u16;
        let x = r.x + r.width.saturating_sub(w) / 2;
        put(
            buf,
            x,
            r.y + r.height / 3,
            said,
            ink::QUIET,
            false,
            r.right(),
        );
        return;
    }
    let left = margin_at(page, r);
    let text = left + GUTTER;
    for (y, row) in (r.y..r.bottom()).zip(view.rows().iter().skip(view.top())) {
        match *row {
            Row::Line(l) => line(view, buf, l, (text, y), r.right()),
            Row::Shift(k, row) => {
                if let Some(s) = view.shifts().get(k as usize) {
                    shift(view, buf, (k, s, row), (text, y), r.right());
                }
            }
        }
        if let Row::Line(l) = *row {
            margin(page, buf, l, view.bar, (left, y));
        }
    }
}

/// The column of the page's margin in `r`.
pub fn margin_at(page: &Page, r: Rect) -> u16 {
    let room = r.width.saturating_sub(GUTTER + page.widest);
    r.x + (room / 2).min(r.width / 6)
}

/// The bar a line first sounds, in the margin, where it differs from
/// the line before's.
fn margin(page: &Page, buf: &mut Buffer, l: u32, bar: f64, (x, y): (u16, u16)) {
    let Some(line) = page.lines.get(l as usize) else {
        return;
    };
    let (Some(first), true) = (line.first, line.shown(bar) > 0) else {
        return;
    };
    let before = l
        .checked_sub(1)
        .and_then(|k| page.lines.get(k as usize))
        .and_then(|p| p.first);
    if before.is_some_and(|b| b.floor() == first.floor()) {
        return;
    }
    let said = format!("{:>4}", first.floor() as u64 + 1);
    let c = if bar >= first {
        ink::PASSED
    } else {
        ink::mix(ink::PAPER, ink::QUIET, 0.7)
    };
    put(buf, x, y, &said, c, false, x + GUTTER - 1);
}

/// A line of the page, as much as is written, lit as it sounds.
fn line(view: &View, buf: &mut Buffer, l: u32, (x, y): (u16, u16), right: u16) {
    let Some(line) = view.page.lines.get(l as usize) else {
        return;
    };
    let shown = line.shown(view.bar);
    let dark = view.is_dark(l);
    for (c, ch) in line.chars.iter().enumerate().take(shown) {
        let cx = x + c as u16;
        if cx >= right {
            break;
        }
        let at = Pos {
            line: l,
            col: c as u32,
        };
        let (fg, bg, bold) = letter(view, line, at, (cx, y));
        // (The tape is out: the line is there, unlit.)
        let (fg, bg, bold) = if dark {
            (ink::mix(ink::PAPER, fg, 0.3), None, false)
        } else {
            (fg, bg, bold)
        };
        set(buf, (cx, y), *ch, fg, bg, bold);
    }
    if shown < line.chars.len() && shown > 0 && x + (shown as u16) < right {
        let caret = ink::mix(ink::PAPER, ink::SOUNDING, 0.5);
        set(buf, (x + shown as u16, y), '▏', caret, None, false);
    }
}

/// A character's ink, its ground if it is a letter played now, and
/// whether it is bold.
fn letter(view: &View, line: &Line, at: Pos, cell_at: (u16, u16)) -> (u32, Option<u32>, bool) {
    let c = at.col as usize;
    let class = line.class.get(c).copied().unwrap_or(Class::Space);
    let bar = view.bar as f32;
    let base = match line.heard.get(c).copied().flatten() {
        None => ink::FRAME,
        Some((from, _)) if bar < from => ink::TO_COME,
        Some((_, to)) if bar >= to => ink::PASSED,
        Some(_) => ink::SOUNDING,
    };
    let base = match (class, line.named(at.col)) {
        (Class::Remark, _) => ink::REMARK,
        (Class::Open | Class::Close, _) => ink::mix(base, ink::PAPER, 0.4),
        (_, Some(who)) => ink::mix(base, ink::player(Some(who)), 0.45),
        _ => base,
    };
    if let Some((_, _, who)) = view.lit_letter_at(at) {
        let ch = line.chars.get(c).copied().unwrap_or(' ');
        return played(ch, ink::player(who));
    }
    let g = view.glow(at);
    if g.heat <= 0.0 || class == Class::Remark {
        return (base, None, false);
    }
    let wave = view.wave(cell_at.0, cell_at.1);
    let mut lit = ink::mix(base, ink::player(g.ink), 0.25 + 0.75 * g.heat);
    if wave > 0.15 && class != Class::Open && class != Class::Close {
        lit = ink::mix(lit, ink::TITLE, 0.55 * wave);
    }
    (
        lit,
        None,
        (g.heat > 0.85 || wave > 0.45) && class != Class::Open && class != Class::Close,
    )
}

/// A row of what a step wrote: a rule in its player's ink at the
/// expression's column, and the row, written letter by letter, lit while
/// it sounds, dimming as it folds.
fn shift(
    view: &View,
    buf: &mut Buffer,
    (k, s, row): (u32, &Shift, u32),
    (x, y): (u16, u16),
    right: u16,
) {
    let bar = view.bar;
    let who = ink::player(s.ink);
    let x = x + s.indent as u16;
    if x >= right {
        return;
    }
    let state = if bar < s.from {
        0.35
    } else if bar < s.to {
        1.0
    } else {
        0.35 * (1.0 - (bar - s.to) / crate::view::FOLD) as f32
    };
    set(
        buf,
        (x, y),
        '│',
        ink::mix(ink::PAPER, who, 0.3 + 0.4 * state),
        None,
        false,
    );
    let before: usize = s.rows.iter().take(row as usize).map(Vec::len).sum();
    let typed = written_letters(s, bar).saturating_sub(before);
    let Some(text) = s.rows.get(row as usize) else {
        return;
    };
    let line = view.page.lines.len() as u32 + 1000 * k + row;
    for (c, ch) in text.iter().enumerate().take(typed) {
        let cx = x + 2 + c as u16;
        if cx >= right {
            break;
        }
        let at = Pos {
            line,
            col: c as u32,
        };
        let played = view.lit_letter_at(at).is_some();
        let (fg, bg, bold) = match played {
            true => self::played(*ch, who),
            false => {
                let wave = view.wave(cx, y);
                let mut fg = ink::mix(ink::TO_COME, who, 0.2 + 0.8 * state);
                if wave > 0.15 {
                    fg = ink::mix(fg, ink::TITLE, 0.55 * wave);
                }
                (fg, None, wave > 0.45)
            }
        };
        set(buf, (cx, y), *ch, fg, bg, bold);
    }
}

/// A letter of steps as it is played, in `who`'s ink: a hit stands out
/// whole, a rest or a held step is only tinted.
fn played(ch: char, who: u32) -> (u32, Option<u32>, bool) {
    match ch {
        '-' | '.' | ',' | '_' => (who, Some(ink::mix(ink::PAPER, who, 0.3)), false),
        _ => (ink::PAPER, Some(who), true),
    }
}

fn set(buf: &mut Buffer, at: (u16, u16), ch: char, fg: u32, bg: Option<u32>, bold: bool) {
    let Some(cell) = buf.cell_mut(at) else { return };
    cell.set_char(ch).set_fg(ink::cell(fg));
    if let Some(bg) = bg {
        cell.set_bg(ink::cell(bg));
    }
    if bold {
        cell.set_style(Modifier::BOLD);
    }
}
