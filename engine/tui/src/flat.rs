//! The flat look, for an app drawn in cells: areas are surfaces told apart
//! by their tone, not by lines round them. Nothing here draws a border or a
//! box-drawing character, and nothing here knows an app's colours: each
//! takes the colours it is to use.
//!
//! - [`fill`], [`raise`], [`scrim`]: a surface's tone under what is drawn
//!   there, a surface raised over what was there (a dialog, a menu), and the
//!   rest of the screen dimmed under it.
//! - [`button`]: a filled run of cells with a key and a label.
//! - [`scrollbar`]: a list's place among its rows, as two tones.
//! - [`Code`], [`label`]: the letters and digits that name the places on
//!   screen for a keyboard (a hint mode: type them, the place is clicked),
//!   made from what each place is, never from its order on the screen.
//!
//! A surface with raw drawing under its text (a meter, notes) is painted in
//! pixels instead, under cells that have no background: see the crate's
//! rules on what is cells and what is not.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use unicode_width::UnicodeWidthStr as _;

/// `area`'s cells have the background `tone`; what is written there stays.
pub fn fill(buf: &mut Buffer, area: Rect, tone: Color) {
    buf.set_style(area, Style::new().bg(tone));
}

/// `area` as a surface raised over what was drawn there: every cell blank,
/// in `style` (its background the surface's tone, its text colour what is
/// written on it next).
pub fn raise(buf: &mut Buffer, area: Rect, style: Style) {
    let area = area.intersection(buf.area);
    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.reset();
                cell.set_style(style);
            }
        }
    }
}

/// `area` dimmed, as what lies under a raised surface: each cell's text
/// dim and its background `veil` (a see-through colour of the theme dims
/// what is drawn in pixels under the text too).
pub fn scrim(buf: &mut Buffer, area: Rect, veil: Color) {
    let area = area.intersection(buf.area);
    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.bg = veil;
                cell.modifier = (cell.modifier | Modifier::DIM) - Modifier::REVERSED;
            }
        }
    }
}

/// How many cells [`button`] takes for `key` and `label`.
pub fn button_width(key: &str, label: &str) -> u16 {
    let key = if key.is_empty() { 0 } else { key.width() + 1 };
    (1 + key + label.width() + 1) as u16
}

/// A button at (`x`, `y`), no further than `right`: a cell of padding, the
/// key that does the same (`keys`' style; none when `key` is empty), the
/// label (`words`' style, which is the button's fill), a cell of padding.
/// The cells it took; what does not fit before `right` is cut.
pub fn button(
    buf: &mut Buffer,
    (x, y): (u16, u16),
    right: u16,
    (key, label): (&str, &str),
    (keys, words): (Style, Style),
) -> Rect {
    let mut at = x;
    let mut put = |text: &str, style: Style| {
        let room = usize::from(right.saturating_sub(at));
        let wide = text.width().min(room) as u16;
        buf.set_stringn(at, y, text, room, style);
        at = at.saturating_add(wide);
    };
    put(" ", words);
    if !key.is_empty() {
        put(key, keys);
        put(" ", words);
    }
    put(label, words);
    put(" ", words);
    Rect::new(x, y, at.saturating_sub(x), 1)
}

/// A list's place among its rows, down the one column `column`: of
/// `count` rows `fit` are shown, from row `first`. The part shown is
/// `thumb`, the rest `track`. Nothing is drawn for a list that fits.
pub fn scrollbar(
    buf: &mut Buffer,
    column: Rect,
    (count, fit, first): (usize, usize, usize),
    (thumb, track): (Color, Color),
) {
    let tall = usize::from(column.height);
    if count <= fit || tall == 0 {
        return;
    }
    let long = (fit * tall).div_ceil(count).clamp(1, tall);
    let hidden = count - fit;
    let from = (first.min(hidden) * (tall - long) + hidden / 2) / hidden;
    for (n, y) in (column.y..column.bottom()).enumerate() {
        let tone = if (from..from + long).contains(&n) {
            thumb
        } else {
            track
        };
        if let Some(cell) = buf.cell_mut((column.x, y)) {
            cell.reset();
            cell.set_bg(tone);
        }
    }
}

/// A code: a few letters and digits to type, made from what the thing it
/// names is (a track's letter and a bar's number, a list's letter and a
/// row's number), so the thing has the same code whatever else is on the
/// screen. (Held in place: making one allocates nothing, so a screen may
/// make them every frame.)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Code {
    letters: [u8; Code::MOST],
    long: u8,
}

impl Code {
    /// The most characters a code has. What is past them is left out.
    pub const MOST: usize = 8;

    /// The code that is `text` (its ASCII letters and digits, lower case).
    pub fn of(text: &str) -> Code {
        Code::default().then(text)
    }

    /// This code with `text` after it.
    #[must_use]
    pub fn then(mut self, text: &str) -> Code {
        for c in text.bytes().filter(u8::is_ascii_alphanumeric) {
            self.push(c.to_ascii_lowercase());
        }
        self
    }

    /// This code with the number `n` after it, in decimal.
    #[must_use]
    pub fn number(mut self, n: u32) -> Code {
        let mut digits = [0u8; 10];
        let mut count = 0;
        let mut left = n;
        loop {
            if let Some(slot) = digits.get_mut(count) {
                *slot = b'0' + (left % 10) as u8;
            }
            count += 1;
            left /= 10;
            if left == 0 {
                break;
            }
        }
        for digit in digits.iter().take(count).rev() {
            self.push(*digit);
        }
        self
    }

    /// This code with the letters of the number `n` after it: a, b, to z,
    /// then aa, ab and on (as a spreadsheet names its columns).
    #[must_use]
    pub fn lettered(mut self, n: u32) -> Code {
        let mut letters = [0u8; 7];
        let mut count = 0;
        let mut left = n;
        loop {
            if let Some(slot) = letters.get_mut(count) {
                *slot = b'a' + (left % 26) as u8;
            }
            count += 1;
            if left < 26 {
                break;
            }
            left = left / 26 - 1;
        }
        for letter in letters.iter().take(count).rev() {
            self.push(*letter);
        }
        self
    }

    fn push(&mut self, c: u8) {
        if let Some(slot) = self.letters.get_mut(usize::from(self.long)) {
            *slot = c;
            self.long += 1;
        }
    }

    pub fn as_str(&self) -> &str {
        let letters = self.letters.get(..usize::from(self.long));
        letters
            .and_then(|l| std::str::from_utf8(l).ok())
            .unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.long == 0
    }
}

/// A code written at `at`, over what is there: the first `typed` letters
/// in `done`'s style, the rest in `open`'s.
pub fn label(
    buf: &mut Buffer,
    at: Position,
    code: &str,
    typed: usize,
    (open, done): (Style, Style),
) {
    for (n, c) in code.chars().enumerate() {
        let x = at.x.saturating_add(n as u16);
        if let Some(cell) = buf.cell_mut((x, at.y)) {
            cell.reset();
            cell.set_char(c);
            cell.set_style(if n < typed { done } else { open });
        }
    }
}
