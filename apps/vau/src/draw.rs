//! The page in cells: each row the view laid out, its letters in the ink
//! of what they are and when.

use crate::page::{Line, Page, Phrase, PhraseVersion, Shift};
use crate::read::{Class, Pos};
use crate::view::{
    GUTTER, MorphCell, MorphKind, Row, View, ink, morph_row_cells, put, written_letters,
};
use tui::ratatui::buffer::Buffer;
use tui::ratatui::layout::Rect;
use tui::ratatui::style::Modifier;

/// The page into `r`: pinned living phrases (when present) above the
/// scrolling rows, centred as a block if there is room beside it.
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
    let pinned_h = view.pinned_height().min(r.height);
    let mut morph_buf: Vec<MorphCell> = Vec::new();
    let mut draw_row = |y: u16, row: Row| match row {
        Row::Line(l) => {
            line(view, buf, l, (text, y), r.right());
            margin(page, buf, l, view.bar, (left, y));
        }
        Row::Shift(k, row) => {
            if let Some(s) = view.shifts().get(k as usize) {
                shift(view, buf, (k, s, row), (text, y), r.right());
            }
        }
        Row::Phrase(p, row) => {
            phrase(view, buf, (p, row), (text, y), r.right(), &mut morph_buf);
            if row == 0 {
                phrase_margin(view, buf, p, (left, y));
            }
        }
        Row::Rule => divider(buf, (text, y), r.right(), page.widest),
    };
    for (y, &row) in (r.y..r.y + pinned_h).zip(view.pinned().iter()) {
        draw_row(y, row);
    }
    for (y, &row) in (r.y + pinned_h..r.bottom()).zip(view.rows().iter().skip(view.top())) {
        draw_row(y, row);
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
    let who = ink::player(g.ink);
    let mut lit = ink::mix(base, who, 0.25 + 0.75 * g.heat);
    if wave > 0.15 && class != Class::Open && class != Class::Close {
        lit = ink::mix(lit, ink::TITLE, 0.55 * wave);
    }
    let bg = if g.leaf && g.heat > 0.35 {
        Some(ink::mix(ink::PAPER, who, 0.24 * g.heat))
    } else {
        None
    };
    (
        lit,
        bg,
        (g.heat > 0.85 || g.leaf || wave > 0.45) && class != Class::Open && class != Class::Close,
    )
}

/// Quiet divider separating the pinned living phrases from the scrolling section.
fn divider(buf: &mut Buffer, (x, y): (u16, u16), right: u16, widest: u16) {
    let end = (x + widest.max(48)).min(right.saturating_sub(1));
    let color = ink::mix(ink::PAPER, ink::FRAME, 0.56);
    for cx in x..end {
        set(buf, (cx, y), '─', color, None, false);
    }
}

/// Small version badge in the margin of a living phrase (`v2`, `v3`, ...),
/// or a quiet marker when rewriting.
fn phrase_margin(view: &View, buf: &mut Buffer, p: u32, (x, y): (u16, u16)) {
    let Some(st) = view.phrase_state(p) else {
        return;
    };
    let Some(ph) = view.page.phrases.get(p as usize) else {
        return;
    };
    if st.ver == 0 && st.morph.is_none() {
        return;
    }
    let badge = format!("{:>4}", format!("v{}", st.ver + 1));
    let who = ph.ink.map_or(ink::ALERT, |k| ink::player(Some(k)));
    let color = if st.morph.is_some() {
        who
    } else if st.fresh > 0.05 {
        ink::mix(ink::QUIET, who, st.fresh)
    } else {
        ink::PASSED
    };
    put(buf, x, y, &badge, color, st.morph.is_some(), x + GUTTER - 1);
}

/// One visual row of a living phrase (possibly wrapped onto continuation lines):
/// either smoothly morphing in place from the previous version into the new one,
/// or settled and lit note-by-note / stroke-by-stroke as it sounds.
fn phrase(
    view: &View,
    buf: &mut Buffer,
    (p, vrow): (u32, u32),
    (x, y): (u16, u16),
    right: u16,
    morph_buf: &mut Vec<MorphCell>,
) {
    let Some(ph) = view.page.phrases.get(p as usize) else {
        return;
    };
    let Some(st) = view.phrase_state(p) else {
        return;
    };
    let Some(pv) = ph.versions.get(st.ver) else {
        return;
    };
    let Some(wl) = view.phrase_wrap(p, vrow) else {
        return;
    };
    if let Some(t) = st.morph
        && let Some(diff) = pv.diff.as_ref()
    {
        let max_logical = usize::from(wl.col_end)
            .max(usize::from(right.saturating_sub(x)))
            .min(256);
        morph_row_cells(diff, wl.src_row, t, max_logical, morph_buf);
        let who = ph.ink.map_or(ink::ALERT, |k| ink::player(Some(k)));
        for mc in morph_buf.iter() {
            let is_caret_at_end = matches!(mc.kind, MorphKind::Caret) && mc.col == wl.col_end;
            if mc.col < wl.col_start || (mc.col >= wl.col_end && !is_caret_at_end) {
                continue;
            }
            let cx = x + wl.indent + (mc.col - wl.col_start);
            if cx >= right {
                continue;
            }
            // (What stood in the version before is lit as it sounds, until the
            // new one does. What is no note, an edit being made, is lit beside.)
            let glow = mc.was.map(|was| view.phrase_glow(p, was));
            let glow = glow.filter(|g| g.depth != u16::MAX).unwrap_or_default();
            let lit = |base: u32| {
                ink::mix(
                    base,
                    ink::player(glow.ink.or(ph.ink)),
                    0.75 * glow.heat.min(1.0),
                )
            };
            let (fg, bg, bold) = match mc.kind {
                MorphKind::Kept(class) => {
                    let base = match class {
                        Class::Remark => ink::REMARK,
                        Class::Open | Class::Close => ink::mix(ink::SOUNDING, ink::PAPER, 0.4),
                        _ => ink::mix(ink::SOUNDING, who, 0.25),
                    };
                    (lit(base), None, glow.leaf && glow.heat > 0.35)
                }
                MorphKind::Added(class) => {
                    let bright = ink::mix(who, ink::TITLE, 0.42);
                    let fg = if matches!(class, Class::Open | Class::Close) {
                        ink::mix(bright, ink::PAPER, 0.25)
                    } else {
                        bright
                    };
                    (
                        fg,
                        Some(ink::mix(ink::PAPER, who, 0.18)),
                        !matches!(class, Class::Open | Class::Close),
                    )
                }
                MorphKind::Caret => (ink::mix(who, ink::TITLE, 0.55), None, true),
                MorphKind::Gone(alpha) => {
                    let a = f32::from(alpha) / 255.0;
                    (
                        ink::mix(ink::PAPER, lit(ink::SOUNDING), 0.72 * a),
                        None,
                        false,
                    )
                }
            };
            set(buf, (cx, y), mc.ch, fg, bg, bold);
        }
        return;
    }

    let Some(chars) = pv.rows.get(wl.src_row as usize) else {
        return;
    };
    let classes = pv.class.get(wl.src_row as usize);
    let row_names = pv.names.get(wl.src_row as usize);
    let fresh = st.fresh;
    let c_start = usize::from(wl.col_start);
    let c_end = usize::from(wl.col_end).min(chars.len());
    for c in c_start..c_end {
        let Some(&ch) = chars.get(c) else {
            continue;
        };
        let cx = x + wl.indent + (c - c_start) as u16;
        if cx >= right {
            break;
        }
        let at = Pos {
            line: wl.src_row,
            col: c as u32,
        };
        let (fg, bg, bold) = phrase_letter(
            view,
            ph,
            pv,
            p,
            at,
            ch,
            classes
                .and_then(|v| v.get(c).copied())
                .unwrap_or(Class::Space),
            row_names.and_then(|n| {
                n.iter()
                    .find(|(a, b, _)| (*a..*b).contains(&(c as u32)))
                    .map(|n| n.2)
            }),
            fresh,
            (cx, y),
        );
        set(buf, (cx, y), ch, fg, bg, bold);
    }
}

/// Ink, background, and weight for one character of a settled living phrase.
#[allow(clippy::too_many_arguments)]
fn phrase_letter(
    view: &View,
    ph: &Phrase,
    pv: &PhraseVersion,
    p: u32,
    at: Pos,
    ch: char,
    class: Class,
    named: Option<u8>,
    fresh: f32,
    cell_at: (u16, u16),
) -> (u32, Option<u32>, bool) {
    // 1. Exact 16th-note step in a grid or pulse string.
    if let Some(who_ink) = view.phrase_lit_at(p, at) {
        return played(ch, ink::player(who_ink.or(ph.ink)));
    }
    let base = if ph.is_rule || pv.lits.is_empty() {
        ink::FRAME
    } else {
        ink::TO_COME
    };
    let mut base = match (class, named) {
        (Class::Remark, _) => ink::REMARK,
        (Class::Open | Class::Close, _) => ink::mix(base, ink::PAPER, 0.4),
        (_, Some(who)) => ink::mix(base, ink::player(Some(who)), 0.45),
        _ => base,
    };
    // Subtle fading highlight on tokens that were just added in the latest rewrite.
    if fresh > 0.05
        && let Some(diff) = pv.diff.as_ref()
        && diff
            .added
            .iter()
            .any(|a| u32::from(a.row) == at.line && u32::from(a.col) == at.col)
    {
        let who = ph.ink.map_or(ink::ALERT, |k| ink::player(Some(k)));
        base = ink::mix(base, ink::mix(who, ink::TITLE, 0.35), 0.65 * fresh);
    }
    let g = view.phrase_glow(p, at);
    if g.heat <= 0.0 || class == Class::Remark {
        return (base, None, false);
    }
    let who = ink::player(g.ink.or(ph.ink));
    let wave = view.wave(cell_at.0, cell_at.1);
    let mut lit = if g.leaf {
        let base_lit = ink::mix(base, who, 0.35 + 0.65 * g.heat);
        if g.heat > 0.4 && class != Class::Open && class != Class::Close {
            ink::mix(base_lit, ink::TITLE, 0.42 * g.heat)
        } else {
            base_lit
        }
    } else {
        ink::mix(base, who, 0.20 + 0.55 * g.heat)
    };
    if wave > 0.15 && class != Class::Open && class != Class::Close {
        lit = ink::mix(lit, ink::TITLE, 0.50 * wave);
    }
    let bg = if g.leaf && g.heat > 0.35 {
        Some(ink::mix(ink::PAPER, who, 0.30 * g.heat))
    } else {
        None
    };
    (
        lit,
        bg,
        (g.leaf && g.heat > 0.35 || g.heat > 0.85 || wave > 0.45)
            && class != Class::Open
            && class != Class::Close,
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
