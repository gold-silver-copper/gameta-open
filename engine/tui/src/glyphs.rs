//! Glyphs as coverage at the cell's own pixel size, and the atlas that
//! keeps one of each.
//!
//! Letters come from the engine's 5x9 font, each dot a square of `dot`
//! pixels, in a cell 6 dots wide and 11 high. Block elements, box-drawing
//! lines and braille are drawn here in pixels, so they fill their part of
//! the cell exactly and meet the next cell with no seam at any dot size.
//! The shades (`░▒▓`) are an even quarter, half and three quarters of the
//! ink, so a shaded area has no pattern to break at a cell's edge.

use std::collections::HashMap;
use window::font;

/// A cell in dots: the font's advance and line.
pub const CELL: [u32; 2] = [font::ADVANCE as u32, font::LINE as u32];
/// Glyphs across the atlas and down it.
pub const ACROSS: u32 = 32;
pub const SLOTS: u16 = (ACROSS * ACROSS) as u16;
/// The largest dot: the atlas stays within every device's texture size.
pub const MAX_DOT: u32 = 16;

const ASCII: std::ops::RangeInclusive<char> = ' '..='~';
const PRINTABLE: usize = 95;

/// One cell of coverage to draw into: `w` x `h` pixels, a byte each.
struct Ink<'a> {
    px: &'a mut [u8],
    w: u32,
    h: u32,
    dot: u32,
}

impl Ink<'_> {
    /// Fills columns `x0..x1` of rows `y0..y1` (cut to the cell) with `ink`.
    fn fill(&mut self, [x0, x1]: [u32; 2], [y0, y1]: [u32; 2], ink: u8) {
        let (x0, x1) = (x0.min(self.w) as usize, x1.min(self.w) as usize);
        for y in y0.min(self.h)..y1.min(self.h) {
            let row = (y * self.w) as usize;
            if let Some(run) = self.px.get_mut(row + x0..row + x1) {
                run.fill(ink);
            }
        }
    }

    /// The font's glyph of `c`, a dot of space above it; `bold` strikes it
    /// again half a dot to the right.
    fn letter(&mut self, c: char, bold: bool) {
        let d = self.dot;
        let rows = extra(c).unwrap_or_else(|| font::glyph(c));
        let smear = if bold { (d / 2).max(1) } else { 0 };
        for (row, line) in (1u32..).zip(rows) {
            for (col, b) in (0u32..).zip(line.bytes()) {
                if b == b'#' {
                    self.fill(
                        [col * d, (col + 1) * d + smear],
                        [row * d, (row + 1) * d],
                        255,
                    );
                }
            }
        }
    }

    /// Block elements, U+2580..=U+259F.
    fn block(&mut self, c: char) {
        let (w, h) = (self.w, self.h);
        let eighths = |n: u32, of: u32| (n * of + 4) / 8;
        let (mx, my) = (w / 2, h / 2);
        let code = u32::from(c);
        let quadrants: u8 = match c {
            '▀' => 0b0011,
            '▄' => 0b1100,
            '▌' => 0b0101,
            '▐' => 0b1010,
            '▖' => 0b0100,
            '▗' => 0b1000,
            '▘' => 0b0001,
            '▙' => 0b1101,
            '▚' => 0b1001,
            '▛' => 0b0111,
            '▜' => 0b1011,
            '▝' => 0b0010,
            '▞' => 0b0110,
            '▟' => 0b1110,
            _ => 0,
        };
        // Top left, top right, bottom left, bottom right.
        let quarters = [
            ([0, mx], [0, my]),
            ([mx, w], [0, my]),
            ([0, mx], [my, h]),
            ([mx, w], [my, h]),
        ];
        for (bit, (xs, ys)) in quarters.into_iter().enumerate() {
            if quadrants & (1 << bit) != 0 {
                self.fill(xs, ys, 255);
            }
        }
        match c {
            '▁'..='█' => self.fill([0, w], [h - eighths(code - 0x2580, h), h], 255),
            '▉'..='▏' if c != '▌' => self.fill([0, eighths(0x2590 - code, w)], [0, h], 255),
            '░' => self.fill([0, w], [0, h], 64),
            '▒' => self.fill([0, w], [0, h], 128),
            '▓' => self.fill([0, w], [0, h], 191),
            '▔' => self.fill([0, w], [0, eighths(1, h).max(1)], 255),
            '▕' => self.fill([w - eighths(1, w).max(1), w], [0, h], 255),
            _ => {}
        }
    }

    /// Braille, U+2800..=U+28FF: two columns of four dots, evenly spaced
    /// from cell to cell.
    fn braille(&mut self, bits: u32) {
        let d = self.dot;
        // Unicode's dot numbering: bit, column, row.
        const DOTS: [(u32, u32, u32); 8] = [
            (0, 0, 0),
            (1, 0, 1),
            (2, 0, 2),
            (3, 1, 0),
            (4, 1, 1),
            (5, 1, 2),
            (6, 0, 3),
            (7, 1, 3),
        ];
        for (bit, col, row) in DOTS {
            if bits & (1 << bit) != 0 {
                let x = d + col * 3 * d;
                let y = (self.h * (2 * row + 1) / 8).saturating_sub(d / 2);
                self.fill([x, x + d], [y, y + d], 255);
            }
        }
    }

    /// Box drawing, U+2500..=U+257F: up to four arms from the cell's
    /// middle to its edges, each light (a dot thick), heavy (two) or
    /// double (two light lines a dot apart). Dashed lines are drawn solid.
    fn lines(&mut self, c: char) {
        let (w, h, d) = (self.w, self.h, self.dot);
        if matches!(c, '╱' | '╲' | '╳') {
            for y in 0..h {
                let x = y * w / h;
                if c != '╲' {
                    self.fill([w - x - d.min(w - x), w - x], [y, y + 1], 255);
                }
                if c != '╱' {
                    self.fill([x, x + d], [y, y + 1], 255);
                }
            }
            return;
        }
        let Some(&arms) = ARMS.get((u32::from(c) - 0x2500) as usize) else {
            return;
        };
        let [up, right, down, left] = arms.map(|a| u32::from(a - b'0') * d);
        // The band a line `t` thick runs in: centred on the letters' middle column.
        let (xc, yc) = (
            |t: u32| (w - d - t.min(w - d)) / 2,
            |t: u32| (h - t.min(h)) / 2,
        );
        // Where the arms meet: as wide as the upright arms, as high as the level ones.
        let or = |a: u32, b: u32| if a == 0 { b } else { a };
        let tv = or(up.max(down), left.max(right));
        let th = or(left.max(right), up.max(down));
        let rounded = u32::from(('╭'..='╰').contains(&c)) * d;
        let arms = [
            (up, [xc(up), xc(up) + up], [0, yc(th) + th - rounded]),
            (down, [xc(down), xc(down) + down], [yc(th) + rounded, h]),
            (
                left,
                [0, xc(tv) + tv - rounded],
                [yc(left), yc(left) + left],
            ),
            (right, [xc(tv) + rounded, w], [yc(right), yc(right) + right]),
        ];
        for (t, xs, ys) in arms {
            if t > 0 {
                self.fill(xs, ys, 255);
            }
        }
        // A double arm is its band with the middle dot cut out, from the
        // edge to a dot inside where the arms meet.
        let double = 3 * d;
        let gaps = [
            (up, [xc(up) + d, xc(up) + 2 * d], [0, yc(th) + th - d]),
            (down, [xc(down) + d, xc(down) + 2 * d], [yc(th) + d, h]),
            (left, [0, xc(tv) + tv - d], [yc(left) + d, yc(left) + 2 * d]),
            (right, [xc(tv) + d, w], [yc(right) + d, yc(right) + 2 * d]),
        ];
        for (t, xs, ys) in gaps {
            if t == double {
                self.fill(xs, ys, 0);
            }
        }
    }
}

/// The arms of each box-drawing character from U+2500: up, right, down,
/// left, each `0` none, `1` light, `2` heavy, `3` double.
#[rustfmt::skip]
const ARMS: [[u8; 4]; 128] = [
    *b"0101", *b"0202", *b"1010", *b"2020", *b"0101", *b"0202", *b"1010", *b"2020",
    *b"0101", *b"0202", *b"1010", *b"2020", *b"0110", *b"0210", *b"0120", *b"0220",
    *b"0011", *b"0012", *b"0021", *b"0022", *b"1100", *b"1200", *b"2100", *b"2200",
    *b"1001", *b"1002", *b"2001", *b"2002", *b"1110", *b"1210", *b"2110", *b"1120",
    *b"2120", *b"2210", *b"1220", *b"2220", *b"1011", *b"1012", *b"2011", *b"1021",
    *b"2021", *b"2012", *b"1022", *b"2022", *b"0111", *b"0112", *b"0211", *b"0212",
    *b"0121", *b"0122", *b"0221", *b"0222", *b"1101", *b"1102", *b"1201", *b"1202",
    *b"2101", *b"2102", *b"2201", *b"2202", *b"1111", *b"1112", *b"1211", *b"1212",
    *b"2111", *b"1121", *b"2121", *b"2112", *b"2211", *b"1122", *b"1221", *b"2212",
    *b"1222", *b"2122", *b"2221", *b"2222", *b"0101", *b"0202", *b"1010", *b"2020",
    *b"0303", *b"3030", *b"0310", *b"0130", *b"0330", *b"0013", *b"0031", *b"0033",
    *b"1300", *b"3100", *b"3300", *b"1003", *b"3001", *b"3003", *b"1310", *b"3130",
    *b"3330", *b"1013", *b"3031", *b"3033", *b"0313", *b"0131", *b"0333", *b"1303",
    *b"3101", *b"3303", *b"1313", *b"3131", *b"3333", *b"0110", *b"0011", *b"1001",
    *b"1100", *b"0000", *b"0000", *b"0000", *b"0001", *b"1000", *b"0100", *b"0010",
    *b"0002", *b"2000", *b"0200", *b"0020", *b"0201", *b"1020", *b"0102", *b"2010",
];

/// Marks ratatui's widgets draw that the engine's font does not have
/// (a scrollbar's arrows, a list's bullet), in the font's own form.
#[rustfmt::skip]
fn extra(c: char) -> Option<[&'static str; font::H]> {
    const X: &str = ".....";
    Some(match c {
        '▲' => [X, X, "..#..", ".###.", "#####", X, X, X, X],
        '◀' | '◄' => ["...#.", "..##.", ".###.", "####.", ".###.", "..##.", "...#.", X, X],
        '►' => font::glyph('▶'),
        '↑' => ["..#..", ".###.", "#.#.#", "..#..", "..#..", "..#..", "..#..", X, X],
        '↓' => ["..#..", "..#..", "..#..", "..#..", "#.#.#", ".###.", "..#..", X, X],
        '←' => [X, "..#..", ".#...", "#####", ".#...", "..#..", X, X, X],
        '→' => [X, "..#..", "...#.", "#####", "...#.", "..#..", X, X, X],
        '•' | '●' => [X, X, ".###.", ".###.", ".###.", X, X, X, X],
        '·' => [X, X, X, "..#..", X, X, X, X, X],
        '…' => [X, X, X, X, X, X, "#.#.#", X, X],
        _ => return None,
    })
}

/// Whether `c` is drawn here in pixels, the same bold or not.
fn drawn(c: char) -> bool {
    matches!(c, '\u{2500}'..='\u{259F}' | '\u{2800}'..='\u{28FF}')
}

/// Whether `c` has a glyph of its own (the font shows `?` for one it lacks).
fn known(c: char) -> bool {
    drawn(c) || extra(c).is_some() || font::glyph(c) != font::glyph('?')
}

/// The coverage of `c` in a cell of `dot`-pixel dots, into `px` (a cell's
/// bytes, rows top first).
pub fn draw(c: char, bold: bool, dot: u32, px: &mut [u8]) {
    px.fill(0);
    let mut ink = Ink {
        px,
        w: CELL[0] * dot,
        h: CELL[1] * dot,
        dot,
    };
    match c {
        '\u{2500}'..='\u{257F}' => ink.lines(c),
        '\u{2580}'..='\u{259F}' => ink.block(c),
        '\u{2800}'..='\u{28FF}' => ink.braille(u32::from(c) - 0x2800),
        _ => ink.letter(c, bold),
    }
}

/// Every glyph seen so far, each in its own slot of one picture `ACROSS`
/// cells wide and high. A glyph keeps its slot for good, so a cell that
/// names a slot stays right when the dot changes.
pub struct Atlas {
    dot: u32,
    /// The picture's coverage bytes, rows top first.
    px: Vec<u8>,
    /// The glyph in each slot taken; slot 0 is the blank.
    taken: Vec<(char, bool)>,
    /// The printable ASCII, plain then bold.
    ascii: [u16; 2 * PRINTABLE],
    others: HashMap<(char, bool), u16>,
    /// Slots drawn since the last [`Atlas::sent`]; `None`: all of them.
    fresh: Vec<Option<u16>>,
    scratch: Vec<u8>,
}

impl Atlas {
    pub fn new(dot: u32) -> Atlas {
        let mut atlas = Atlas {
            dot: 0,
            px: Vec::new(),
            taken: Vec::with_capacity(usize::from(SLOTS)),
            ascii: [0; 2 * PRINTABLE],
            others: HashMap::new(),
            fresh: Vec::new(),
            scratch: Vec::new(),
        };
        atlas.taken.push((' ', false));
        for bold in [false, true] {
            for c in ASCII {
                let slot = atlas.take(c, bold);
                if let Some(s) = atlas.ascii.get_mut(ascii_index(c, bold)) {
                    *s = slot;
                }
            }
        }
        atlas.set_dot(dot);
        atlas
    }

    /// The picture's size in pixels.
    pub fn size(&self) -> [u32; 2] {
        CELL.map(|c| c * self.dot * ACROSS)
    }

    pub fn pixels(&self) -> &[u8] {
        &self.px
    }

    /// Draws every glyph again at `dot` (1..=[`MAX_DOT`]), each in its slot.
    pub fn set_dot(&mut self, dot: u32) {
        let dot = dot.clamp(1, MAX_DOT);
        if dot == self.dot {
            return;
        }
        self.dot = dot;
        let [w, h] = self.size();
        self.px.clear();
        self.px.resize((w * h) as usize, 0);
        self.scratch
            .resize((CELL[0] * CELL[1] * dot * dot) as usize, 0);
        for slot in 0..self.taken.len() {
            self.paint(slot as u16);
        }
        self.fresh.clear();
        self.fresh.push(None);
    }

    /// The slot of `c`, drawn now if this is the first time it is asked for.
    pub fn slot(&mut self, c: char, bold: bool) -> u16 {
        if ASCII.contains(&c) {
            return self.ascii.get(ascii_index(c, bold)).copied().unwrap_or(0);
        }
        let key = (c, bold && !drawn(c));
        if let Some(&slot) = self.others.get(&key) {
            return slot;
        }
        // A character with no glyph is the font's `?`, which has its slot.
        // (Every glyph there is fits the atlas, which a test counts; the
        // second check keeps a font that outgrows it from drawing outside.)
        if !known(c) || self.taken.len() >= usize::from(SLOTS) {
            return self.slot('?', key.1);
        }
        let slot = self.take(key.0, key.1);
        self.others.insert(key, slot);
        self.paint(slot);
        self.fresh.push(Some(slot));
        slot
    }

    fn take(&mut self, c: char, bold: bool) -> u16 {
        if (c, bold) == (' ', false) {
            return 0;
        }
        self.taken.push((c, bold));
        (self.taken.len() - 1) as u16
    }

    /// The top-left pixel of `slot` in the picture.
    pub fn origin(&self, slot: u16) -> [u32; 2] {
        let slot = u32::from(slot);
        [
            slot % ACROSS * CELL[0] * self.dot,
            slot / ACROSS * CELL[1] * self.dot,
        ]
    }

    fn paint(&mut self, slot: u16) {
        let Some(&(c, bold)) = self.taken.get(usize::from(slot)) else {
            return;
        };
        draw(c, bold, self.dot, &mut self.scratch);
        let [x, y] = self.origin(slot);
        let (w, across) = ((CELL[0] * self.dot) as usize, self.size()[0] as usize);
        for (row, line) in self.scratch.chunks(w).enumerate() {
            let at = (y as usize + row) * across + x as usize;
            if let Some(to) = self.px.get_mut(at..at + w) {
                to.copy_from_slice(line);
            }
        }
    }

    /// What was drawn since the last [`Atlas::sent`]: `None` for the whole
    /// picture, else a slot.
    pub fn fresh(&self) -> &[Option<u16>] {
        &self.fresh
    }

    /// What [`Atlas::fresh`] lists has been sent.
    pub fn sent(&mut self) {
        self.fresh.clear();
    }
}

fn ascii_index(c: char, bold: bool) -> usize {
    (c as usize).saturating_sub(' ' as usize) + usize::from(bold) * PRINTABLE
}

#[cfg(test)]
mod tests;
