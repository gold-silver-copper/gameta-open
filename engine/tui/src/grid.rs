//! The grid of cells as the GPU reads it, kept on the CPU: where it lies in
//! the window, what each cell shows, and which cells changed since they
//! were last sent. Nothing here needs a device.

use crate::glyphs::{Atlas, CELL, MAX_DOT};
use ratatui::buffer::Cell;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use unicode_width::UnicodeWidthStr as _;

/// The colours of ratatui's `Color::Reset`, its sixteen named colours and
/// its indexed ones. Each has its own opacity, so a colour can be a tinted
/// pane over what is drawn under the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Text with no colour of its own.
    pub foreground: gpu::Color,
    /// What [`crate::Tui::render`] clears the picture to when asked, what
    /// dim text fades toward where a cell has no background, and the
    /// letters of reversed text there. A cell with no background of its
    /// own (`Color::Reset`) is never filled: it shows what is under the text.
    pub background: gpu::Color,
    /// `Color::Indexed(n)` is `colors[n]`. The first sixteen are also the
    /// named colours: black, red, green, yellow, blue, magenta, cyan,
    /// gray, dark gray, light red, green, yellow, blue, magenta, cyan,
    /// white. The rest are an app's to set (a tint for a panel over a 3D
    /// view is an indexed colour given an opacity); by default xterm's.
    /// `Color::Rgb` is always opaque.
    pub colors: [gpu::Color; 256],
}

impl Default for Theme {
    /// The layers app's colours: its text on its near-black, gold for
    /// yellow, its panel for black; xterm's colours from 16 on.
    fn default() -> Theme {
        let named = [
            0x11141B, 0xD9655B, 0x7FB77E, 0xD6A84C, 0x6C95D6, 0xB48EAD, 0x6FB6C0, 0x8A93A6,
            0x4A5468, 0xE8857C, 0x9DCC9B, 0xE6C272, 0x8FB0E6, 0xC9A9C4, 0x8FCDD6, 0xE6EAF2,
        ];
        let mut colors = [gpu::rgb(0); 256];
        for (i, color) in (0u8..=255).zip(&mut colors) {
            *color = gpu::rgb(named.get(usize::from(i)).copied().unwrap_or(xterm(i)));
        }
        Theme {
            foreground: gpu::rgb(0xC8CEDA),
            background: gpu::rgb(0x0B0D12),
            colors,
        }
    }
}

/// xterm's colour `i` past the first sixteen, as `0xRRGGBB`: a 6x6x6 cube,
/// then 24 greys.
fn xterm(i: u8) -> u32 {
    let [r, g, b] = match i {
        0..=231 => {
            let level = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
            let i = i.saturating_sub(16);
            [level(i / 36), level(i / 6 % 6), level(i % 6)]
        }
        _ => [8 + 10 * (i - 232); 3],
    };
    u32::from_be_bytes([0, r, g, b])
}

/// A colour as a cell holds it: sRGB bytes, red lowest, opacity highest.
fn pack(c: gpu::Color) -> u32 {
    let [_, r, g, b] = c.rgb.to_be_bytes();
    let a = (c.alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    u32::from_le_bytes([r, g, b, a])
}

/// `fg` halfway to `bg`'s colour, at its own opacity.
fn dim(fg: u32, bg: u32) -> u32 {
    let ([r, g, b, a], [br, bg, bb, _]) = (fg.to_le_bytes(), bg.to_le_bytes());
    let mid = |x: u8, y: u8| ((u16::from(x) + u16::from(y)) / 2) as u8;
    u32::from_le_bytes([mid(r, br), mid(g, bg), mid(b, bb), a])
}

/// A cell on the GPU: its glyph's slot (low 16 bits) and marks, its text
/// colour, its background, and how far it is pushed off its place (see
/// [`Grid::nudge`]: the low byte across, the next down).
pub type Word = [u32; 4];
pub const UNDERLINED: u32 = 1 << 16;
pub const CROSSED_OUT: u32 = 1 << 17;

/// Cells `x..x + w` of rows `y..y + h`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

struct Inks {
    text: u32,
    /// The background, opaque (reversed letters) and see-through (a cell
    /// with none).
    back: u32,
    clear: u32,
    indexed: [u32; 256],
}

impl Inks {
    fn of(theme: &Theme) -> Inks {
        Inks {
            text: pack(theme.foreground),
            back: pack(theme.background),
            clear: pack(theme.background.with_alpha(0.0)),
            indexed: theme.colors.map(pack),
        }
    }
}

pub struct Grid {
    theme: Theme,
    /// The theme's colours as cells hold them.
    inks: Inks,
    cols: u16,
    rows: u16,
    /// The grid's top-left pixel in the picture it is drawn into.
    origin: [u32; 2],
    dot: u32,
    words: Vec<Word>,
    /// For each row, the columns changed since they were sent: first and
    /// one past the last (equal: none).
    dirty: Vec<[u16; 2]>,
    /// The rows that may have changed cells: first and one past the last.
    touched: [u16; 2],
    /// How many cells are pushed off their places.
    pushed: usize,
}

/// The furthest a cell is pushed, across and down, in eighths of a dot: its
/// own size, so what reaches a pixel is in a cell beside it at the most.
pub const FURTHEST: [i32; 2] = [CELL[0] as i32 * 8, CELL[1] as i32 * 8];

/// A push as a cell holds it.
fn push_word(by: [i32; 2]) -> u32 {
    let [x, y] = [
        by[0].clamp(-FURTHEST[0], FURTHEST[0]) as i8,
        by[1].clamp(-FURTHEST[1], FURTHEST[1]) as i8,
    ];
    u32::from_le_bytes([x.to_le_bytes()[0], y.to_le_bytes()[0], 0, 0])
}

impl Grid {
    /// No cells yet: [`Grid::fit`] gives it a place and a size.
    pub fn new(theme: Theme) -> Grid {
        Grid {
            theme,
            inks: Inks::of(&theme),
            cols: 0,
            rows: 0,
            origin: [0; 2],
            dot: 1,
            words: Vec::new(),
            dirty: Vec::new(),
            touched: [0; 2],
            pushed: 0,
        }
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Cells drawn from now on take `theme`'s colours (the caller has
    /// every cell drawn again).
    pub fn set_theme(&mut self, theme: Theme) {
        self.inks = Inks::of(&theme);
        self.theme = theme;
    }

    /// Columns and rows.
    pub fn size(&self) -> [u16; 2] {
        [self.cols, self.rows]
    }

    pub fn origin(&self) -> [u32; 2] {
        self.origin
    }

    pub fn dot(&self) -> u32 {
        self.dot
    }

    /// A cell's size in pixels.
    pub fn cell(&self) -> [u32; 2] {
        CELL.map(|c| c * self.dot)
    }

    /// Lays the grid over `area` (pixels) with dots of `dot` pixels
    /// (1..=[`MAX_DOT`]): as many whole cells as fit, centred in what is
    /// left over. True when the number of columns or rows changed; every
    /// cell is then blank.
    pub fn fit(&mut self, area: gpu::Rect, dot: u32) -> bool {
        self.dot = dot.clamp(1, MAX_DOT);
        let [cw, ch] = self.cell();
        let most = f32::from(u16::MAX);
        let (w, h) = (
            area.w.clamp(0.0, most * cw as f32) as u32,
            area.h.clamp(0.0, most * ch as f32) as u32,
        );
        let (cols, rows) = ((w / cw) as u16, (h / ch) as u16);
        self.origin = [
            area.x.max(0.0) as u32 + (w - u32::from(cols) * cw) / 2,
            area.y.max(0.0) as u32 + (h - u32::from(rows) * ch) / 2,
        ];
        let changed = [cols, rows] != self.size();
        if changed {
            (self.cols, self.rows) = (cols, rows);
            self.words.clear();
            self.words
                .resize(usize::from(cols) * usize::from(rows), self.blank());
            self.pushed = 0;
            self.dirty.resize(usize::from(rows), [0; 2]);
            self.touch_all();
        }
        changed
    }

    /// The pixels `rect` of cells covers, in the picture the grid is drawn
    /// into: what raw drawing under or over the text lines up with.
    pub fn pixels(&self, rect: Rect) -> gpu::Rect {
        let [cw, ch] = self.cell().map(|v| v as f32);
        let [x, y] = self.origin.map(|v| v as f32);
        gpu::Rect::new(
            x + f32::from(rect.x) * cw,
            y + f32::from(rect.y) * ch,
            f32::from(rect.width) * cw,
            f32::from(rect.height) * ch,
        )
    }

    /// The pixel `px` in cells: column and row with the part of a cell
    /// (2.5 is the middle of the third). Outside the grid it is under 0 or
    /// past the size.
    pub fn at(&self, px: [f32; 2]) -> [f32; 2] {
        let [cw, ch] = self.cell().map(|v| v as f32);
        [
            (px[0] - self.origin[0] as f32) / cw,
            (px[1] - self.origin[1] as f32) / ch,
        ]
    }

    /// Every cell is to be sent.
    fn touch_all(&mut self) {
        self.dirty.fill([0, self.cols]);
        self.touched = [0, self.rows];
    }

    fn blank(&self) -> Word {
        [0, self.inks.text, self.inks.clear, 0]
    }

    fn color(&self, color: Color, foreground: bool) -> u32 {
        let ansi = |i: u8| self.inks.indexed.get(usize::from(i)).copied().unwrap_or(0);
        match color {
            Color::Reset if foreground => self.inks.text,
            Color::Reset => self.inks.clear,
            Color::Black => ansi(0),
            Color::Red => ansi(1),
            Color::Green => ansi(2),
            Color::Yellow => ansi(3),
            Color::Blue => ansi(4),
            Color::Magenta => ansi(5),
            Color::Cyan => ansi(6),
            Color::Gray => ansi(7),
            Color::DarkGray => ansi(8),
            Color::LightRed => ansi(9),
            Color::LightGreen => ansi(10),
            Color::LightYellow => ansi(11),
            Color::LightBlue => ansi(12),
            Color::LightMagenta => ansi(13),
            Color::LightCyan => ansi(14),
            Color::White => ansi(15),
            Color::Rgb(r, g, b) => u32::from_le_bytes([r, g, b, 255]),
            Color::Indexed(i) => ansi(i),
        }
    }

    /// Draws cell (`x`, `y`), its letter and its background, `by` eighths
    /// of a dot off its place, across and down (no further than
    /// [`FURTHEST`]), until it is pushed elsewhere: what is written in it
    /// next is drawn there too. A cell already there is not sent again.
    pub fn nudge(&mut self, x: u16, y: u16, by: [i32; 2]) {
        if x >= self.cols || y >= self.rows {
            return;
        }
        let at = usize::from(y) * usize::from(self.cols) + usize::from(x);
        let (Some(&[glyph, fg, bg, was]), to) = (self.words.get(at), push_word(by)) else {
            return;
        };
        if was == to {
            return;
        }
        self.pushed = self.pushed.saturating_sub(usize::from(was != 0)) + usize::from(to != 0);
        self.put_word(x, y, [glyph, fg, bg, to]);
    }

    /// Whether any cell is off its place.
    pub fn moving(&self) -> bool {
        self.pushed > 0
    }

    /// `word` in its cell, wherever the cell is pushed to.
    fn set(&mut self, x: u16, y: u16, [glyph, fg, bg, _]: Word) {
        let at = usize::from(y) * usize::from(self.cols) + usize::from(x);
        let to = self.words.get(at).map_or(0, |w| w[3]);
        self.put_word(x, y, [glyph, fg, bg, to]);
    }

    fn put_word(&mut self, x: u16, y: u16, word: Word) {
        if x >= self.cols || y >= self.rows {
            return;
        }
        let at = usize::from(y) * usize::from(self.cols) + usize::from(x);
        if let Some(w) = self.words.get_mut(at) {
            *w = word;
        }
        if let Some(row) = self.dirty.get_mut(usize::from(y)) {
            *row = match *row {
                [l, r] if l < r => [l.min(x), r.max(x + 1)],
                _ => [x, x + 1],
            };
        }
        self.touched = match self.touched {
            [t, b] if t < b => [t.min(y), b.max(y + 1)],
            _ => [y, y + 1],
        };
    }

    /// Cell (`x`, `y`) now shows `cell`. A character two cells wide blanks
    /// the cell after it, as a terminal's does (ratatui does not send it).
    /// Bold is the glyph struck twice; italic and blinking are not drawn
    /// (the font has no italic, and nothing here moves by itself).
    pub fn put(&mut self, x: u16, y: u16, cell: &Cell, atlas: &mut Atlas) {
        let modifier = cell.modifier;
        let mut fg = self.color(cell.fg, true);
        let mut bg = self.color(cell.bg, false);
        if modifier.contains(Modifier::REVERSED) {
            // The letters take the background's colour: where the cell has
            // none, the theme's, as a terminal's do (never a hole).
            let letters = if cell.bg == Color::Reset {
                self.inks.back
            } else {
                bg
            };
            (fg, bg) = (letters, fg);
        }
        if modifier.contains(Modifier::DIM) {
            fg = dim(fg, bg);
        }
        let symbol = cell.symbol();
        // One byte is one ASCII letter: most cells. A symbol of several
        // characters (a letter and a combining mark, a joined emoji) is
        // shown whole or not at all: the font has no such glyph, so it is
        // the font's `?`, never the first character alone. A variation
        // selector changes no glyph here and is passed over.
        let c = match symbol.as_bytes() {
            [one] => char::from(*one),
            _ => {
                let mut chars = symbol
                    .chars()
                    .filter(|c| !('\u{FE00}'..='\u{FE0F}').contains(c));
                match (chars.next(), chars.next()) {
                    (Some(only), None) => only,
                    (None, _) => ' ',
                    (Some(_), Some(_)) => char::REPLACEMENT_CHARACTER,
                }
            }
        };
        let mut glyph = u32::from(atlas.slot(c, modifier.contains(Modifier::BOLD)));
        if modifier.contains(Modifier::UNDERLINED) {
            glyph |= UNDERLINED;
        }
        if modifier.contains(Modifier::CROSSED_OUT) {
            glyph |= CROSSED_OUT;
        }
        // Hidden text has no ink at all: the cell is its background alone.
        if modifier.contains(Modifier::HIDDEN) {
            glyph = 0;
        }
        self.set(x, y, [glyph, fg, bg, 0]);
        if symbol.len() > 1 {
            for after in 1..symbol.width() as u16 {
                self.set(x.saturating_add(after), y, [0, fg, bg, 0]);
            }
        }
    }

    /// Blanks cell (`x`, `y`).
    pub fn erase(&mut self, x: u16, y: u16) {
        self.set(x, y, self.blank());
    }

    /// Blanks every cell.
    pub fn clear(&mut self) {
        let blank = self.blank();
        self.words.fill(blank);
        self.pushed = 0;
        self.touch_all();
    }

    /// The next run of changed cells to send, which then counts as sent:
    /// rows next to each other that have changes, and the columns from the
    /// first changed in any of them to the last. Changes rows apart are
    /// runs of their own, so a counter at the top and a playhead at the
    /// bottom send two small runs, not the screen between them. `None`
    /// when nothing is left.
    pub fn sent(&mut self) -> Option<Span> {
        let [from, to] = self.touched;
        let rows = self.dirty.get_mut(usize::from(from)..usize::from(to))?;
        let changed = |row: &[u16; 2]| row[0] < row[1];
        let skip = rows.iter().take_while(|row| !changed(row)).count();
        let run = rows.get_mut(skip..)?;
        let h = run.iter().take_while(|row| changed(row)).count();
        let run = run.get_mut(..h)?;
        let Some(span) = (run.iter().copied()).reduce(|[l, r], [l2, r2]| [l.min(l2), r.max(r2)])
        else {
            self.touched = [0; 2];
            return None;
        };
        run.fill([0; 2]);
        let y = from + skip as u16;
        self.touched = [y + h as u16, to];
        Some(Span {
            x: span[0],
            y,
            w: span[1] - span[0],
            h: h as u16,
        })
    }

    /// The cells of `span` as the GPU takes them: from its first cell to
    /// its last, rows a whole grid row apart.
    pub fn words(&self, span: Span) -> &[Word] {
        let cols = usize::from(self.cols);
        let first = usize::from(span.y) * cols + usize::from(span.x);
        let last = (usize::from(span.y) + usize::from(span.h)).saturating_sub(1) * cols
            + usize::from(span.x)
            + usize::from(span.w);
        self.words.get(first..last).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Grid {
        let mut g = Grid::new(Theme::default());
        g.fit(gpu::Rect::new(0.0, 0.0, 60.0, 44.0), 1);
        while g.sent().is_some() {}
        g
    }

    /// A push stays with its cell whatever is written there, is sent once,
    /// and goes no further than a cell; put back, nothing is moving.
    #[test]
    fn a_pushed_cell_stays_pushed_until_it_is_put_back() {
        let (mut g, mut atlas) = (grid(), Atlas::new(1));
        assert!(!g.moving());
        g.nudge(3, 2, [-9, 1_000]);
        assert!(g.moving());
        let span = g.sent().unwrap();
        assert_eq!((span.x, span.y, span.w, span.h), (3, 2, 1, 1));
        let [x, y, ..] = g.words(span)[0][3].to_le_bytes();
        assert_eq!(i8::from_le_bytes([x]), -9);
        assert_eq!(i32::from(i8::from_le_bytes([y])), FURTHEST[1]);
        g.nudge(3, 2, [-9, 1_000]);
        assert!(g.sent().is_none(), "nothing changed");
        let mut cell = Cell::default();
        cell.set_char('a');
        g.put(3, 2, &cell, &mut atlas);
        let span = g.sent().unwrap();
        assert_ne!(g.words(span)[0][3], 0);
        g.nudge(3, 2, [0, 0]);
        assert!(!g.moving());
        g.nudge(1, 1, [4, 0]);
        g.clear();
        assert!(!g.moving());
        g.nudge(200, 200, [4, 4]);
        assert!(!g.moving(), "off the grid is no cell");
    }
}
