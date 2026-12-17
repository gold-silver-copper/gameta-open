//! The screen in cells: every word, laid out by columns and rows, and
//! where each shape goes for `paint.rs` to draw under or over the text.
//!
//! Under the head and the form: a row of tabs, a layout each, and the
//! strip that says what the section is and what the bar does. The cockpit,
//! in a window of 120 columns or more, shows the decks and the script at
//! the left and the controls and the voices at the right; a narrower one
//! shows them a pane at a time.

use super::decks::TapeAt;
use super::pick::Row;
use super::tracker::Grid;
use super::{Act, Fader, Layout as Shown, Mode, Tab, View, listen};
use crate::genre::{self, MoveView, PartKind};
use instruments::node::kit::Drum;
use pattern::score::Mark;
use pattern::settings::{Kind, Value};
use tui::flat;
use tui::ratatui::Frame;
use tui::ratatui::buffer::Buffer;
use tui::ratatui::layout::{Constraint, Layout, Position, Rect};
use tui::ratatui::style::{Color, Modifier, Style};
use tui::ratatui::text::{Line, Span};

pub const PANEL: u32 = 0x16131c;
pub const LINE: u32 = 0x3b3350;
pub const TEXT: u32 = 0xe9e4f2;
pub const DIM: u32 = 0x9d95b3;
pub const ACCENT: u32 = 0xff3d7f;
/// What is changed from the genre's own, or on its way.
pub const AMBER: u32 = 0xffb020;
pub const WHITE: u32 = 0xffffff;
pub const DARK: u32 = 0x0d0b12;
pub const BUTTON: u32 = 0x2a2438;
const DIALOG: u32 = 0x1d1826;
const CUED: u32 = 0x3a2c12;
pub const KICK: u32 = 0xff5a36;

/// The fewest columns that show the side panel beside the decks.
pub const WIDE: u16 = 120;

/// A deck's colour, by its place among the tapes.
pub fn deck_rgb(d: usize) -> u32 {
    const ALL: [u32; 4] = [0xffd23f, 0xff9a3d, 0xc9e04a, 0xff7ad1];
    ALL.get(d % ALL.len()).copied().unwrap_or(WHITE)
}

/// A player's colour, by its place in the band.
pub fn band_rgb(k: usize) -> u32 {
    const ALL: [u32; 7] = [
        0x4f8cff, 0xf06cff, 0xd9a066, 0x3fd0e0, 0x6fe07a, 0xb57bff, 0xf4f4f4,
    ];
    ALL.get(k % ALL.len()).copied().unwrap_or(WHITE)
}

/// What a slice starts with, as a colour, a letter and a word.
pub fn mark_look(m: Option<Mark>) -> (u32, char, &'static str) {
    match m {
        Some(Mark::Kick) => (KICK, 'K', "kick"),
        Some(Mark::Snare) => (0xffd23f, 'S', "snare"),
        Some(Mark::Ghost) => (0xb89a4a, 'g', "ghost"),
        Some(Mark::Hat) => (0x3fd0e0, 'h', "hat"),
        Some(Mark::Tom) => (0xb57bff, 'T', "tom"),
        Some(Mark::Tone) => (0xff7ad1, '~', "tone"),
        None => (0x6f6788, '.', "tail"),
    }
}

/// The marks a slice may have, for the key to their colours.
pub const MARKS: [Option<Mark>; 7] = [
    Some(Mark::Kick),
    Some(Mark::Snare),
    Some(Mark::Ghost),
    Some(Mark::Hat),
    Some(Mark::Tom),
    Some(Mark::Tone),
    None,
];

/// A drum as a tracker says it: its letter and its colour.
pub fn drum_look(d: Drum) -> (char, u32) {
    match d {
        Drum::Kick => ('K', KICK),
        Drum::Snare => ('S', 0xffd23f),
        Drum::Ghost => ('g', 0xb89a4a),
        Drum::Clap => ('P', 0xffd23f),
        Drum::Hat => ('h', 0x3fd0e0),
        Drum::OpenHat => ('o', 0x3fd0e0),
        Drum::Ride => ('r', 0x7fe3ee),
        Drum::Crash => ('C', 0xf4f4f4),
        Drum::China => ('X', 0xf4f4f4),
        Drum::Cowbell => ('b', 0xd9a066),
        Drum::Agogo => ('a', 0xd9a066),
        Drum::HighTom | Drum::MidTom | Drum::FloorTom => ('T', 0xb57bff),
        Drum::Timpani => ('t', 0xb57bff),
    }
}

/// A move's colour, by its kind's place (`genre::move_code`).
pub fn move_rgb(kind: usize) -> u32 {
    const ALL: [u32; genre::MOVE_KINDS] = [
        0xffb020, 0xff7a3d, 0x4fd0ff, 0xff4f6a, 0x9be04a, 0x9d95b3, 0xf06cff, 0x3fe0b0, 0xd9a066,
        0xb57bff, 0x7fa8ff, 0xff5ad1, 0xe0e04a, 0xff5a36,
    ];
    ALL.get(kind % ALL.len()).copied().unwrap_or(WHITE)
}

/// A section's colour: the same for the same name in every song.
pub fn section_rgb(name: &str) -> u32 {
    const ALL: [u32; 8] = [
        0x5a6ee0, 0xe0566e, 0x3fb8a0, 0xd9a03a, 0x9a5ee0, 0x4fa0e0, 0xe07a3a, 0x6fc05a,
    ];
    let sum = name.bytes().fold(0usize, |h, b| {
        h.wrapping_mul(31).wrapping_add(usize::from(b))
    });
    ALL.get(sum % ALL.len()).copied().unwrap_or(WHITE)
}

/// A colour as a cell's.
pub const fn c(rgb: u32) -> Color {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color::Rgb(r, g, b)
}

pub(super) fn ink(rgb: u32) -> Style {
    Style::new().fg(c(rgb))
}

pub(super) fn bold(rgb: u32) -> Style {
    ink(rgb).add_modifier(Modifier::BOLD)
}

/// `text` in `w` columns at most: cut with an ellipsis when it is longer.
pub(super) fn fit(text: &str, w: u16) -> String {
    let w = usize::from(w);
    match text.chars().count() <= w {
        true => text.to_string(),
        false => {
            let kept = text.chars().take(w.saturating_sub(1));
            kept.chain((w > 0).then_some('…')).collect()
        }
    }
}

/// Text at `(x, y)`, cut with an ellipsis where it would pass `right`;
/// where it ends.
pub(super) fn put(
    buf: &mut Buffer,
    (x, y): (u16, u16),
    right: u16,
    text: &str,
    style: Style,
) -> u16 {
    match right.checked_sub(x) {
        None | Some(0) => x,
        Some(w) => buf.set_stringn(x, y, fit(text, w), usize::from(w), style).0,
    }
}

/// Items (each a run of spans kept together) set in lines of `width`
/// columns, two spaces between items, a new line where the next does
/// not fit whole.
pub(super) fn flow(items: Vec<Vec<Span<'static>>>, width: u16) -> Vec<Line<'static>> {
    let mut lines: Vec<Vec<Span<'static>>> = Vec::new();
    let mut used = 0usize;
    for item in items {
        let w: usize = item.iter().map(Span::width).sum();
        let room = used + 2 + w <= usize::from(width);
        match lines.last_mut().filter(|_| room) {
            Some(line) => {
                line.push(Span::raw("  "));
                line.extend(item);
                used += 2 + w;
            }
            None => {
                lines.push(item);
                used = w;
            }
        }
    }
    lines.into_iter().map(Line::from).collect()
}

pub(super) fn item(text: impl Into<String>, style: Style) -> Vec<Span<'static>> {
    vec![Span::styled(text.into(), style)]
}

/// A caption and its value, one item.
pub(super) fn tile(caption: &str, value: impl Into<String>) -> Vec<Span<'static>> {
    vec![
        Span::styled(format!("{caption} "), ink(DIM)),
        Span::styled(value.into(), ink(TEXT)),
    ]
}

/// One bar of the edit script, laid out: its rows of cells, the steps'
/// columns, how many lines its moves take, the tapes that play in it, and
/// whether a line under them shows the rest of the band.
pub struct BarAt {
    pub bar: u32,
    pub area: Rect,
    pub grid: Rect,
    pub lanes: u16,
    pub decks: Vec<usize>,
    pub band: bool,
}

/// One part's row: its scope, its meter and the lane of its two bars
/// (no lane: of no width).
pub struct VoiceAt {
    pub part: usize,
    pub colour: u32,
    pub scope: Rect,
    pub meter: Rect,
    pub lane: Rect,
}

/// Where the last frame put everything: what a click lands on (the last
/// laid out first) and what is drawn in pixels.
#[derive(Default)]
pub struct Laid {
    pub hits: Vec<(Rect, Act)>,
    /// Grounds a step lighter than the window's.
    pub panels: Vec<Rect>,
    /// The form's two rows.
    pub form: Option<Rect>,
    pub tapes: Vec<TapeAt>,
    pub tracker: Option<Grid>,
    pub script: Vec<BarAt>,
    /// The row over the voices where the two bars' moves are.
    pub strip: Option<Rect>,
    pub voices: Vec<VoiceAt>,
    pub master: Option<MasterAt>,
    /// The cockpit's panes, where it showed them one at a time.
    pub panes: Vec<Tab>,
    /// A fader's track, its value (0..1) and whether it is being dragged.
    pub faders: Vec<(Rect, f32, bool)>,
    /// The open list.
    pub dialog: Option<Rect>,
    /// The whole grid.
    pub screen: Rect,
}

impl Laid {
    pub fn hit(&self, at: Position) -> Option<Act> {
        let mut hits = self.hits.iter().rev();
        hits.find(|(r, _)| r.contains(at)).map(|(_, a)| *a)
    }
}

/// The master's scope, and its meter along a row.
pub struct MasterAt {
    pub scope: Rect,
    pub meter: Rect,
}

/// Moves that begin in one bar, each in the first line where it overlaps
/// none before it: the line of each, and how many lines there are.
pub fn lanes<'a>(moves: impl Iterator<Item = &'a MoveView>) -> (Vec<(usize, &'a MoveView)>, usize) {
    let mut ends: Vec<f64> = Vec::new();
    let mut out = Vec::new();
    for m in moves {
        let free = ends.iter().position(|end| *end <= m.from + 1e-9);
        let lane = free.unwrap_or(ends.len());
        match ends.get_mut(lane) {
            Some(end) => *end = m.to,
            None => ends.push(m.to),
        }
        out.push((lane, m));
    }
    (out, ends.len())
}

impl View {
    /// The moves that begin in bar `bar`.
    pub(super) fn moves_from(&self, bar: u32) -> impl Iterator<Item = &MoveView> {
        let (a, b) = (f64::from(bar), f64::from(bar) + 1.0);
        let moves = self.sheet.moves_in(a, b);
        moves.filter(move |m| m.from >= a - 1e-9)
    }

    /// The tapes (by their place among them) with a step in bar `bar`.
    pub(super) fn decks_in(&self, bar: u32) -> Vec<usize> {
        let (a, b) = (f64::from(bar), f64::from(bar) + 1.0);
        let tapes = self.sheet.tapes.iter().enumerate();
        tapes
            .filter(|(_, t)| !t.within(a, b).is_empty())
            .map(|(d, _)| d)
            .collect()
    }

    /// Whether a part that is no tape plays in bar `bar`.
    pub(super) fn band_in(&self, bar: u32) -> bool {
        let (a, b) = (f64::from(bar), f64::from(bar) + 1.0);
        let parts = self.sheet.parts.iter();
        parts
            .filter(|p| p.kind != PartKind::Tape)
            .any(|p| p.sounds(a, b))
    }

    /// The frame: every word in its cell, and where the shapes go.
    pub(super) fn lay(&mut self, f: &mut Frame) -> Laid {
        let area = f.area();
        let mut laid = Laid {
            screen: area,
            ..Laid::default()
        };
        if area.width < 24 || area.height < 10 {
            return laid;
        }
        let head = self.head(area.width);
        let help = self.help_lines(area.width);
        let strip = match area.height {
            0..20 => 0,
            20..24 => 1,
            24..30 => 2,
            30..44 => 3,
            _ => 4,
        };
        let [head_at, form, tabs, why, body, foot] = Layout::vertical([
            Constraint::Length(head.len().min(2) as u16),
            Constraint::Length(2),
            Constraint::Length(1),
            Constraint::Length(strip),
            Constraint::Min(0),
            Constraint::Length(help.len().min(2) as u16),
        ])
        .areas(area);
        let buf = f.buffer_mut();
        for (y, line) in (head_at.y..head_at.bottom()).zip(&head) {
            buf.set_line(area.x, y, line, area.width);
        }
        for (y, line) in (foot.y..foot.bottom()).zip(&help) {
            buf.set_line(area.x, y, line, area.width);
        }
        self.form(buf, form, &mut laid);
        self.why_strip(buf, why);
        laid.panes = self.panes(body);
        match self.layout {
            Shown::Cockpit => self.cockpit(buf, body, &mut laid),
            Shown::Tracker => self.tracker(buf, body, &mut laid),
            Shown::Decks => self.decks_view(buf, body, &mut laid),
        }
        self.tabs(buf, tabs, &mut laid);
        if self.picker().is_some() {
            self.dialog(buf, area, &mut laid);
        }
        laid
    }

    /// The rows the controls take: the transport, the seed, the volume,
    /// the genre, the locks and each setting, and what is said under them.
    fn controls_rows(&self) -> u16 {
        10 + self.tune.fields().len() as u16
    }

    /// The panes the cockpit shows one at a time in `body`: all three in
    /// a narrow window; in a wide one the two of its side, where that is
    /// too low for both; else none.
    fn panes(&self, body: Rect) -> Vec<Tab> {
        let voices = self.sheet.parts.len() as u16;
        let both = body.height >= self.controls_rows() + voices + 2;
        match (body.width >= WIDE, both) {
            (false, _) => Tab::ALL.to_vec(),
            (true, false) => vec![Tab::Steer, Tab::Voices],
            (true, true) => Vec::new(),
        }
    }

    /// The cockpit: the decks and the script beside the controls and the
    /// voices, or (in a narrow window) one of its panes.
    fn cockpit(&mut self, buf: &mut Buffer, body: Rect, laid: &mut Laid) {
        if body.width >= WIDE {
            let side = (body.width * 2 / 5).clamp(50, 72);
            let [main, _, side] = Layout::horizontal([
                Constraint::Min(0),
                Constraint::Length(1),
                Constraint::Length(side),
            ])
            .areas(body);
            self.decks_pane(buf, main, laid);
            self.side(buf, side, laid);
            return;
        }
        match self.tab {
            Tab::Script => self.decks_pane(buf, body, laid),
            Tab::Steer => {
                let rest = self.controls(buf, body, laid);
                self.legend(buf, rest.inner_top(1));
            }
            Tab::Voices => self.voices(buf, body, false, laid),
        }
    }

    /// The head: the section playing and the song.
    fn head(&self, width: u16) -> Vec<Line<'static>> {
        let sheet = &self.sheet;
        let section = sheet.section(self.at()).map_or("", |(_, s)| s.name);
        let seconds = self.at() * 240.0 / sheet.bpm.max(1.0);
        let clock = |s: f64| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
        let mut song = vec![item(
            section.to_uppercase(),
            bold(section_rgb(section)).add_modifier(Modifier::REVERSED),
        )];
        if width >= WIDE {
            song.push(item("BREAKCORE-A", bold(ACCENT)));
        }
        song.extend([
            item(sheet.genre, bold(TEXT)),
            tile("seed", sheet.seed.to_string()),
            item(format!("{:.0} bpm", sheet.bpm), ink(TEXT)),
            tile("key", genre::pc_name(sheet.key)),
            tile("bar", format!("{}/{}", self.bar_now() + 1, self.length())),
            item(
                format!("{} / {}", clock(seconds), clock(sheet.seconds())),
                ink(TEXT),
            ),
            tile("moves", sheet.moves.len().to_string()),
        ]);
        // (What the writer drew that is a word or two: the long ones are
        // in the score.)
        let drawn = sheet
            .drawn
            .iter()
            .filter(|(_, v)| !v.is_empty() && v.len() <= 20);
        song.extend(drawn.take(5).map(|(k, v)| tile(k, v.to_lowercase())));
        if !self.playing {
            song.push(item("PAUSED", bold(AMBER)));
        }
        if !self.busy.is_empty() {
            song.push(item(self.busy.clone(), bold(AMBER)));
        }
        flow(song, width)
    }

    fn help_lines(&self, width: u16) -> Vec<Line<'static>> {
        let items = self.help().iter().map(|(keys, does)| {
            vec![
                Span::styled(*keys, bold(TEXT)),
                Span::styled(format!(" {does}"), ink(DIM)),
            ]
        });
        flow(items.collect(), width)
    }

    /// The column of the form's row `r` that bar `bar` begins at.
    pub(super) fn form_col(&self, r: Rect, bar: f64) -> u16 {
        let bars = self.sheet.bars.max(1.0);
        r.x + (f64::from(r.width) * (bar / bars).clamp(0.0, 1.0)) as u16
    }

    /// The form: a block a section (a click goes there) with its name as
    /// far as it fits, and under them the bars numbered every sixteen.
    fn form(&self, buf: &mut Buffer, r: Rect, laid: &mut Laid) {
        for s in &self.sheet.sections {
            let (x0, x1) = (self.form_col(r, s.from), self.form_col(r, s.to));
            let room = x1.saturating_sub(x0 + 1);
            let short: String = s.name.chars().take(3).collect();
            let label = [s.name, short.as_str()]
                .into_iter()
                .find(|l| l.chars().count() as u16 <= room);
            if let Some(label) = label {
                put(buf, (x0 + 1, r.y), x1, label, bold(WHITE));
            }
            let block = Rect::new(x0, r.y, x1.saturating_sub(x0).max(1), r.height);
            laid.hits.push((block, Act::Jump(s.from.round() as u32)));
        }
        let y = r.y + 1;
        let mut free = r.x;
        for bar in (16..self.length()).step_by(16) {
            let x = self.form_col(r, f64::from(bar)) + 1;
            if x >= free {
                free = put(buf, (x, y), r.right(), &format!("{}", bar + 1), bold(TEXT)) + 1;
            }
        }
        laid.form = Some(r);
    }

    /// The row of tabs: a layout each, then (where the cockpit shows its
    /// panes one at a time, in a narrow window) a pane each.
    fn tabs(&self, buf: &mut Buffer, r: Rect, laid: &mut Laid) {
        if r.height == 0 {
            return;
        }
        let short = r.width < 76;
        let mut x = r.x;
        for layout in Shown::ALL {
            let name = match (short, layout) {
                (true, Shown::Decks) => "DECKS",
                _ => layout.name(),
            };
            let label = format!(" {name} ");
            let w = (label.chars().count() as u16).min(r.right().saturating_sub(x));
            let at = Rect::new(x, r.y, w, 1);
            button(
                buf,
                at,
                &label,
                layout == self.layout,
                Act::Show(layout),
                laid,
            );
            x += w + 1;
        }
        if self.layout == Shown::Cockpit && r.width < WIDE {
            x = put(buf, (x, r.y), r.right(), "│ ", ink(LINE));
            x = self.pane_tabs(buf, Rect::new(x, r.y, r.right().saturating_sub(x), 1), laid);
        }
        let said = "[tab] [v] next view";
        put(buf, (x + 1, r.y), r.right(), said, ink(DIM));
    }

    /// A tab for each of the cockpit's panes shown one at a time; where
    /// they end.
    fn pane_tabs(&self, buf: &mut Buffer, r: Rect, laid: &mut Laid) -> u16 {
        let panes = laid.panes.clone();
        let mut x = r.x;
        for tab in &panes {
            let label = format!(" {} ", tab.name());
            let w = (label.chars().count() as u16).min(r.right().saturating_sub(x));
            let on = *tab == self.tab || (panes.first() == Some(tab) && !panes.contains(&self.tab));
            button(
                buf,
                Rect::new(x, r.y, w, 1),
                &label,
                on,
                Act::Tab(*tab),
                laid,
            );
            x += w + 1;
        }
        x
    }

    /// The decks and the script: the tapes above, the keys to their
    /// colours, and the script below.
    fn decks_pane(&self, buf: &mut Buffer, r: Rect, laid: &mut Laid) {
        let n = self.sheet.tapes.len() as u16;
        // (The keys to the colours where there are rows for them: the
        // tapes and the script come first.)
        let keys = match r.height >= 34 {
            true => self.legend_lines(r.width),
            false => Vec::new(),
        };
        let left = r.height.saturating_sub(keys.len() as u16);
        let each = (left * 2 / 5).checked_div(n).unwrap_or(0).clamp(1, 10);
        let rest = self.tapes(buf, r, each, laid);
        let mut y = rest.y;
        for line in keys.iter().take(usize::from(rest.height)) {
            buf.set_line(r.x, y, line, r.width);
            y += 1;
        }
        let rest = Rect::new(r.x, y, r.width, r.bottom().saturating_sub(y));
        self.script(buf, rest, laid);
    }

    /// The keys to the colours, in `r` as far as it has rows.
    fn legend(&self, buf: &mut Buffer, r: Rect) {
        for (y, line) in (r.y..r.bottom()).zip(self.legend_lines(r.width)) {
            buf.set_line(r.x, y, &line, r.width);
        }
    }

    /// What a slice starts with, and the moves this song makes (the ones
    /// in this bar lit).
    fn legend_lines(&self, width: u16) -> Vec<Line<'static>> {
        let mut lines = Vec::new();
        if !self.sheet.tapes.is_empty() {
            let mut slices = vec![item("SLICES", ink(DIM))];
            slices.extend(MARKS.map(|m| {
                let (colour, letter, word) = mark_look(m);
                item(format!("{letter} {word}"), ink(colour))
            }));
            lines.extend(flow(slices, width));
        }
        let mut kinds: Vec<(usize, &str)> = Vec::new();
        for m in &self.sheet.moves {
            let word = m.said.split(" (").next().unwrap_or("");
            let word = word.split(" x").next().unwrap_or(word);
            if !kinds.iter().any(|(k, _)| *k == m.kind) {
                kinds.push((m.kind, word));
            }
        }
        if !kinds.is_empty() {
            let bar = f64::from(self.bar_now());
            let now: Vec<usize> = (self.sheet.moves_in(bar, bar + 1.0))
                .map(|m| m.kind)
                .collect();
            let mut moves = vec![item("MOVES", ink(DIM))];
            moves.extend(kinds.iter().map(|(kind, word)| {
                let mut style = ink(move_rgb(*kind));
                if now.contains(kind) {
                    style = style.add_modifier(Modifier::REVERSED);
                }
                item(*word, style)
            }));
            moves.push(item("(lit: in this bar)", ink(DIM)));
            lines.extend(flow(moves, width));
        }
        lines
    }

    /// How many rows bar `bar` of the script takes.
    fn bar_rows(&self, bar: u32) -> u16 {
        let (_, lanes) = lanes(self.moves_from(bar));
        let decks = self.decks_in(bar).len();
        (lanes + decks + usize::from(self.band_in(bar))).max(2) as u16
    }

    /// The edit script: the bars the song is in and the bars after them,
    /// a few rows a bar: its number, section and chord; a line for each
    /// of its moves' lanes with the move named; a line for each tape that
    /// plays, its slices named over their blocks; a line for the rest of
    /// the band.
    fn script(&self, buf: &mut Buffer, r: Rect, laid: &mut Laid) {
        if r.height < 3 || r.width < 40 {
            return;
        }
        let sheet = &self.sheet;
        let bar_now = self.bar_now();
        let label_w = if r.width >= 90 { 21 } else { 15 };
        let grid_x = r.x + label_w + 2;
        let grid_w = r.right().saturating_sub(grid_x);
        let step_x = |along: f64| grid_x + (f64::from(grid_w) * along.clamp(0.0, 1.0)) as u16;
        put(buf, (r.x, r.y), grid_x, "EDIT SCRIPT", bold(ACCENT));
        for beat in 0..4 {
            let at = (step_x(f64::from(beat) / 4.0) + 1, r.y);
            put(buf, at, r.right(), &format!("{}", beat + 1), ink(TEXT));
        }
        // The page: from the four-bar line the song is in (later, where
        // rows are tall, so that the bar playing is always on it).
        let room = r.height - 1;
        let mut first = bar_now - bar_now % 4;
        while first < bar_now && (first..=bar_now).map(|b| self.bar_rows(b)).sum::<u16>() > room {
            first += 1;
        }
        let mut y = r.y + 1;
        for bar in first..self.length() {
            let h = self.bar_rows(bar);
            if y + h > r.bottom() {
                break;
            }
            let from = f64::from(bar);
            let (now, past) = (bar == bar_now, bar < bar_now);
            let text = match (now, past) {
                (true, _) => TEXT,
                (_, true) => LINE,
                _ => DIM,
            };
            let section = sheet.section(from);
            let name = section.map_or("", |(_, s)| s.name);
            let said = format!("{:>3} {name}", bar + 1);
            put(buf, (r.x + 1, y), grid_x - 2, &said, bold(text));
            let within = section.map_or(String::new(), |(_, s)| {
                format!("{:.0}/{:.0}", from - s.from + 1.0, s.to - s.from)
            });
            let chord = sheet.chords.get(bar as usize).map_or("", |c| c.as_str());
            let said = format!("    {within}  {chord}");
            put(buf, (r.x + 1, y + 1), grid_x - 2, &said, ink(text));
            let (moves, lanes) = lanes(self.moves_from(bar));
            for (lane, m) in &moves {
                let (a, b) = (step_x(m.from - from), step_x(m.to - from));
                let said = fit(&m.said, b.saturating_sub(a + 2));
                put(
                    buf,
                    (a + 1, y + *lane as u16),
                    b,
                    &said,
                    bold(move_rgb(m.kind)),
                );
            }
            let decks = self.decks_in(bar);
            let mut line_y = y + lanes as u16;
            for d in &decks {
                let Some(tape) = sheet.tapes.get(*d) else {
                    continue;
                };
                let letter = super::decks::letter(*d);
                put(
                    buf,
                    (grid_x - 2, line_y),
                    grid_x,
                    &letter.to_string(),
                    bold(text),
                );
                for s in tape.within(from, from + 1.0).iter().filter(|s| !s.held) {
                    let (a, b) = (step_x(s.at - from), step_x(s.at + s.len - from));
                    let name = format!("{letter}{:02}", s.slice);
                    let lit = now && s.at <= self.at() && self.at() < s.at + s.len;
                    if b.saturating_sub(a) > name.len() as u16 {
                        let style = if lit { bold(DARK) } else { ink(text) };
                        put(buf, (a + 1, line_y), b, &name, style);
                    }
                }
                line_y += 1;
            }
            let band = self.band_in(bar);
            if band {
                put(buf, (grid_x - 2, line_y), grid_x, "*", bold(text));
            } else if decks.is_empty() && lanes == 0 {
                put(buf, (grid_x + 1, y), r.right(), "silence", ink(text));
            }
            laid.script.push(BarAt {
                bar,
                area: Rect::new(r.x, y, r.width, h),
                grid: Rect::new(grid_x, y, grid_w, h),
                lanes: lanes as u16,
                decks,
                band,
            });
            y += h;
        }
    }

    /// The right of a wide window: the controls over the voices, or (when
    /// they do not both fit) one at a time under two tabs.
    fn side(&mut self, buf: &mut Buffer, r: Rect, laid: &mut Laid) {
        laid.panels.push(r);
        let r = r.inner_x(1);
        if laid.panes.is_empty() {
            let rest = self.controls(buf, r, laid);
            self.voices(buf, rest.inner_top(1), false, laid);
            return;
        }
        let [tabs, body] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(r);
        self.pane_tabs(buf, tabs, laid);
        match self.tab {
            Tab::Voices => self.voices(buf, body, false, laid),
            Tab::Script | Tab::Steer => {
                self.controls(buf, body, laid);
            }
        }
    }

    /// The controls, a row each; what is left of `r` under them. All of
    /// them but the transport, the seed and the volume are read from the
    /// genre: a button for each lock group it declares, a fader for each
    /// number setting and a line that opens the list for each choice.
    fn controls(&self, buf: &mut Buffer, r: Rect, laid: &mut Laid) -> Rect {
        let w = r.width;
        let mut rows = (r.y..r.bottom()).map(|y| Rect::new(r.x, y, w, 1));
        let mut next = || rows.next().unwrap_or(Rect::new(r.x, r.bottom(), w, 0));
        // Play, next, export.
        let row = next();
        let thirds = Layout::horizontal([Constraint::Ratio(1, 3); 3]).spacing(1);
        let [play, skip, export] = thirds.areas(row);
        let said = match self.playing {
            true => "pause [space]",
            false => "PLAY [space]",
        };
        button(buf, play, said, !self.playing, Act::Play, laid);
        let [back, on] = Layout::horizontal([Constraint::Ratio(1, 2); 2])
            .spacing(1)
            .areas(skip);
        button(buf, back, "prev [p]", false, Act::Prev, laid);
        button(buf, on, "next [n]", false, Act::Next, laid);
        button(buf, export, "export [e]", false, Act::Export, laid);
        // The seed: stepped, or typed (a click on it, or [s]).
        let row = next();
        let x = put(buf, (row.x, row.y), row.right(), "seed [s]   ", ink(TEXT));
        let field_w = row.right().saturating_sub(x + 8);
        button(
            buf,
            Rect::new(x, row.y, 3, 1),
            "-",
            false,
            Act::SeedBy(-1),
            laid,
        );
        let field = Rect::new(x + 4, row.y, field_w, 1);
        let (said, on) = match &self.mode {
            Mode::Entry(typed) => (format!("{typed}_  enter plays it, esc leaves"), true),
            Mode::Idle | Mode::Pick(_) | Mode::Drag(..) => {
                (format!("{}   (click to type one)", self.tune.seed()), false)
            }
        };
        let (ground, style) = match on {
            true => (AMBER, bold(DARK).bg(c(AMBER))),
            false => (DARK, ink(TEXT).bg(c(DARK))),
        };
        flat::fill(buf, field, c(ground));
        put(buf, (field.x + 1, field.y), field.right(), &said, style);
        laid.hits.push((field, Act::SeedType));
        let plus = Rect::new(field.right() + 1, row.y, 3, 1);
        button(buf, plus, "+", false, Act::SeedBy(1), laid);
        // The volume.
        let volume = match self.mode {
            Mode::Drag(Fader::Volume, v) => v as f32,
            _ => self.volume,
        };
        let said = format!("{:.0}%", volume * 100.0);
        let dragged = matches!(self.mode, Mode::Drag(Fader::Volume, _));
        let act = Act::Fader(Fader::Volume);
        fader(
            buf,
            next(),
            ("volume - =", &said),
            (volume, dragged),
            act,
            laid,
        );
        // The genre: a line that opens the list.
        let row = next();
        put(buf, (row.x, row.y), row.right(), "genre [g] [c]", ink(TEXT));
        let at = Rect::new(row.x + 14, row.y, w.saturating_sub(14), 1);
        let said = format!(" {} ▼", self.tune.genre().name());
        choice_line(buf, at, &said, false, Act::Open(None), laid);
        // Locks and takes: a button a group the genre declares.
        let row = next();
        let said = "HOLD what you like, then draw the rest again";
        put(buf, (row.x, row.y), row.right(), said, bold(ACCENT));
        let row = next();
        let groups = self.tune.groups();
        let labels: Vec<String> = (groups.iter().enumerate())
            .map(|(k, (name, take))| format!("[{}] {name} #{}", k + 1, take + 1))
            .collect();
        let widths = (labels.iter()).map(|l| Constraint::Min(l.chars().count() as u16));
        let at = Layout::horizontal(widths).spacing(1).split(row);
        for (k, (label, at)) in labels.iter().zip(at.iter()).enumerate() {
            let on = self.locks.get(k).copied().unwrap_or(false);
            button(buf, *at, label, on, Act::Lock(k), laid);
        }
        let row = next();
        let [again, anew] = Layout::horizontal([Constraint::Ratio(2, 3), Constraint::Ratio(1, 3)])
            .spacing(1)
            .areas(row);
        let said = "[r] draw again what is not held";
        button(buf, again, said, false, Act::Regen, laid);
        button(buf, anew, "[0] from the seed", false, Act::Anew, laid);
        // The genre's settings, each as its kind is shown.
        let row = next();
        let x = put(buf, (row.x, row.y), row.right(), "SETTINGS ", bold(ACCENT));
        let said = "[;] ['] choose, [[] []] move, enter: its list";
        put(buf, (x, row.y), row.right(), said, ink(DIM));
        for (k, (spec, v)) in self.tune.fields().iter().enumerate() {
            let row = next();
            if row.height == 0 {
                break;
            }
            let name = genre::last(spec.path);
            let on = k == self.field;
            let mark = if on { "▶" } else { " " };
            put(buf, (row.x, row.y), row.right(), mark, bold(TEXT));
            let row = Rect::new(row.x + 1, row.y, w.saturating_sub(1), 1);
            laid.hits
                .push((Rect::new(row.x, row.y, 12.min(row.width), 1), Act::Field(k)));
            match (spec.kind, *v) {
                (Kind::Number { lo, hi, .. }, Value::Number(x)) => {
                    let (x, dragged) = match self.mode {
                        Mode::Drag(Fader::Field(d), to) if d == k => (to, true),
                        _ => (x, false),
                    };
                    let along = ((x - lo) / (hi - lo).max(1e-9)) as f32;
                    let said = format!("{x:.2}");
                    let act = Act::Fader(Fader::Field(k));
                    fader(buf, row, (name, &said), (along, dragged), act, laid);
                }
                _ => {
                    put(buf, (row.x, row.y), row.right(), name, ink(TEXT));
                    let at = Rect::new(row.x + 13, row.y, row.width.saturating_sub(13), 1);
                    let said = format!(
                        " {} ▼",
                        fit(&genre::shown(spec, *v), at.width.saturating_sub(4))
                    );
                    choice_line(buf, at, &said, on, Act::Open(Some(k)), laid);
                }
            }
        }
        let row = next();
        put(buf, (row.x, row.y), row.right(), &self.note, ink(TEXT));
        let row = next();
        let deal = match self.dealing {
            true => "[d] next: the least like the last six",
            false => "[d] next: the next seed",
        };
        let said = match self.audio.is_empty() {
            true => deal.to_string(),
            false => format!("{deal}  {}", self.audio),
        };
        put(buf, (row.x, row.y), row.right(), &said, ink(DIM));
        let used = self.controls_rows().min(r.height);
        Rect::new(r.x, r.y + used, w, r.height - used)
    }

    /// The voices: the master over them (its scope, and its meter with
    /// the peak it holds), then one row (more, where there is room) for
    /// each part: its name (a click, or [m] on the row the arrows chose,
    /// mutes it), what it is (a deck, the drums, the band: lit while it
    /// sounds), a live scope of its own audio and a meter, and this bar
    /// and the next of what it plays. `big`: the scopes take the lanes'
    /// room. Every part has its row: the title, the moves' row and the
    /// master go first.
    pub(super) fn voices(&self, buf: &mut Buffer, r: Rect, big: bool, laid: &mut Laid) {
        let rows = self.voice_rows();
        let n = rows.len() as u16;
        let mut r = r;
        // (The master before the title, where there is a row for one.)
        if r.height >= n + 2 {
            let x = put(buf, (r.x, r.y), r.right(), "VOICES ", bold(ACCENT));
            let said = "click or [m] mutes, [b] kills the band; lit: it sounds now";
            put(buf, (x, r.y), r.right(), said, ink(DIM));
            r = r.inner_top(1);
        }
        // (As wide as the longest name, so every name is whole.)
        let longest = rows.iter().map(|v| v.name.chars().count()).max();
        let name_w = (longest.unwrap_or(10) as u16 + 1).clamp(10, 24);
        let name_w = if big { name_w.min(r.width / 3) } else { name_w };
        let tag_w = if r.width >= 36 { 6 } else { 0 };
        // The master, as tall as there are rows to spare.
        let spare = r.height.saturating_sub(n);
        let master_h = match (big, spare) {
            (_, 0) => 0,
            (true, _) => (spare / 4).clamp(1, 6),
            (false, 1..4) => 1,
            _ => 2,
        };
        let strip = !big && spare > master_h;
        let left = r.height.saturating_sub(master_h + u16::from(strip));
        let rh = match big {
            true => (left.saturating_sub(2) / n.max(1)).clamp(1, 4),
            false if left > 2 * n => 2,
            false => 1,
        };
        // (Large, the rows the parts leave are the master's.)
        let master_h = match big {
            true => (master_h + left.saturating_sub(n * rh)).min(10),
            false => master_h,
        };
        let patch_w = if rh == 1 && r.width >= 90 { 18 } else { 0 };
        let scope_x = r.x + 1 + name_w + tag_w + patch_w;
        let meter_w = if big { 2 } else { 1 };
        let scope_w = match big {
            true => r.right().saturating_sub(scope_x + meter_w),
            false => (r.width / 7).clamp(8, 20),
        };
        let lane_x = (scope_x + scope_w + meter_w + 1).min(r.right());
        let lane_w = if big { 0 } else { r.right() - lane_x };
        if master_h > 0 {
            let master = &self.ears.master;
            let x = put(buf, (r.x + 1, r.y), scope_x, "MASTER ", bold(ACCENT));
            let level = match scope_x.saturating_sub(r.x) >= 22 {
                true => format!(
                    "pk {} rms {} dB",
                    listen::db(master.peak),
                    listen::db(master.rms)
                ),
                false => format!("pk {} dB", listen::db(master.peak)),
            };
            let held = format!("hold {} dB", listen::db(master.held.peak));
            match master_h {
                1 => {
                    let said = format!("{} dB", listen::db(master.peak));
                    put(buf, (x, r.y), scope_x, &said, ink(TEXT))
                }
                2 => put(buf, (r.x + 1, r.y + 1), scope_x, &level, ink(TEXT)),
                _ => {
                    put(buf, (r.x + 1, r.y + 1), scope_x, &level, ink(TEXT));
                    put(buf, (r.x + 1, r.y + 2), scope_x, &held, ink(DIM))
                }
            };
            let across = r.right().saturating_sub(scope_x);
            // (Its meter under its scope; on one row, beside it.)
            let (scope, meter) = match master_h {
                1 => {
                    let w = across * 3 / 5;
                    let meter = Rect::new(scope_x + w, r.y, across - w, 1);
                    (Rect::new(scope_x, r.y, w, 1), meter)
                }
                h => {
                    let meter = Rect::new(scope_x, r.y + h - 1, across, 1);
                    (Rect::new(scope_x, r.y, across, h - 1), meter)
                }
            };
            laid.master = Some(MasterAt { scope, meter });
            r = r.inner_top(master_h);
        }
        if strip {
            put(buf, (r.x + 1, r.y), lane_x, "this bar | next", ink(DIM));
            let from = f64::from(self.bar_now());
            let col = |bar: f64| {
                let along = ((bar - from) / 2.0).clamp(0.0, 1.0);
                lane_x + (f64::from(lane_w) * along) as u16
            };
            for m in self.sheet.moves_in(from, from + 2.0) {
                let (a, b) = (col(m.from), col(m.to));
                let said = fit(&m.code, b.saturating_sub(a + 1));
                put(buf, (a + 1, r.y), b, &said, bold(move_rgb(m.kind)));
            }
            laid.strip = Some(Rect::new(lane_x, r.y, lane_w, 1));
            r = r.inner_top(1);
        }
        for (k, voice) in rows.iter().enumerate() {
            let y = r.y + k as u16 * rh;
            if y >= r.bottom() {
                break;
            }
            let rh = rh.min(r.bottom() - y);
            let muted = self.muted.contains(&voice.name);
            if k == self.cursor {
                put(buf, (r.x, y), r.right(), "▶", bold(TEXT));
            }
            let name_ink = if muted { AMBER } else { TEXT };
            let role = match muted && rh == 1 && patch_w == 0 {
                true => format!("{} M", fit(voice.name, name_w.saturating_sub(3))),
                false => fit(voice.name, name_w - 1),
            };
            put(buf, (r.x + 1, y), r.right(), &role, bold(name_ink));
            if tag_w > 0 {
                let (wired, colour) = (voice.wired.name(), voice.wired.colour());
                let style = match voice.sounds && !muted {
                    true => bold(DARK).bg(c(colour)),
                    false => ink(colour),
                };
                let x = r.x + 1 + name_w;
                put(buf, (x, y), x + tag_w - 1, wired, style);
            }
            let (patch, patch_ink) = match muted {
                true => ("MUTED", AMBER),
                false => (voice.patch.as_str(), DIM),
            };
            if patch_w > 0 {
                let x = r.x + 1 + name_w + tag_w;
                put(buf, (x, y), x + patch_w - 1, patch, ink(patch_ink));
            } else if rh >= 2 {
                let right = scope_x.saturating_sub(1);
                put(buf, (r.x + 1, y + 1), right, patch, ink(patch_ink));
            }
            let mute_at = Rect::new(r.x, y, (scope_x + scope_w).saturating_sub(r.x), rh);
            laid.hits.push((mute_at, Act::Mute(voice.part)));
            laid.voices.push(VoiceAt {
                part: voice.part,
                colour: voice.colour,
                scope: Rect::new(scope_x, y, scope_w, rh),
                meter: Rect::new(scope_x + scope_w, y, meter_w, rh),
                lane: Rect::new(lane_x, y, lane_w, rh),
            });
        }
    }

    /// The open list, over a dimmed screen.
    fn dialog(&mut self, buf: &mut Buffer, area: Rect, laid: &mut Laid) {
        let Some(mut p) = self.picker().cloned() else {
            return;
        };
        let choices = self.choices();
        let rows = self.rows();
        let w = area.width.saturating_sub(4).clamp(30, 72);
        let h = (rows.len() as u16 + 3).min(area.height.saturating_sub(2));
        let r = Rect::new(
            area.x + (area.width.saturating_sub(w)) / 2,
            area.y + (area.height.saturating_sub(h)) / 2,
            w.min(area.width),
            h,
        );
        flat::raise(buf, r, ink(TEXT).bg(c(DIALOG)));
        let inner = r.inner_x(1);
        let x = put(buf, (inner.x, r.y), inner.right(), "CHOOSE", bold(ACCENT));
        let about = "a genre, or what its song is made in: type to filter";
        put(buf, (x + 2, r.y), inner.right(), about, ink(DIM));
        let shown = rows.iter().filter(|l| matches!(l, Row::Item(_))).count();
        let count = format!("{shown} of {}", choices.len());
        let cx = inner.right().saturating_sub(count.len() as u16);
        put(buf, (cx, r.y + 1), inner.right(), &count, ink(DIM));
        let typed = format!("filter: {}_", p.filter);
        let style = match p.filter.is_empty() {
            true => ink(DIM),
            false => bold(TEXT),
        };
        put(buf, (inner.x, r.y + 1), cx.saturating_sub(1), &typed, style);
        let list = Rect::new(inner.x, r.y + 2, inner.width, h.saturating_sub(3));
        let tall = usize::from(list.height);
        let offset = p.page(&rows, tall);
        for (y, row) in (list.y..).zip(rows.iter().skip(offset).take(tall)) {
            let k = match row {
                Row::Header(group) => {
                    let said = group.to_uppercase();
                    let x = put(buf, (list.x + 1, y), list.right(), &said, bold(DIM));
                    let says = (choices.iter())
                        .find(|c| c.group == *group)
                        .map_or("", |c| c.says);
                    put(buf, (x + 2, y), list.right(), says, ink(LINE));
                    continue;
                }
                Row::Item(k) => *k,
            };
            let Some(choice) = choices.get(k) else {
                continue;
            };
            let at = Rect::new(list.x, y, list.width.saturating_sub(1), 1);
            let cue = k == p.cue;
            if cue {
                flat::fill(buf, at, c(CUED));
                put(buf, (at.x, y), at.right(), "▶", bold(AMBER));
            }
            let now = self.chosen(choice.pick);
            let style = match (cue, now) {
                (true, _) => bold(AMBER),
                (_, true) => bold(TEXT),
                _ => ink(TEXT),
            };
            let x = put(buf, (at.x + 3, y), at.right(), choice.name, style);
            if now {
                put(buf, (x + 2, y), at.right(), "(now)", ink(DIM));
            }
            laid.hits.push((at, Act::Pick(k)));
        }
        if rows.len() > tall {
            let bar = Rect::new(list.right().saturating_sub(1), list.y, 1, list.height);
            flat::scrollbar(buf, bar, (rows.len(), tall, offset), (c(DIM), c(DARK)));
        }
        let said = "up/down cue  enter or click: take it  esc: cancel  type to filter";
        let y = r.bottom().saturating_sub(1);
        put(buf, (inner.x, y), inner.right(), said, ink(DIM));
        if let Mode::Pick(open) = &mut self.mode {
            open.offset = p.offset;
        }
        laid.dialog = Some(r);
    }
}

/// A button: a filled run of cells, the one that is on in the accent.
pub(super) fn button(buf: &mut Buffer, r: Rect, label: &str, on: bool, act: Act, laid: &mut Laid) {
    if r.width == 0 || r.height == 0 {
        return;
    }
    let (ground, style) = match on {
        true => (ACCENT, bold(DARK).bg(c(ACCENT))),
        false => (BUTTON, ink(TEXT).bg(c(BUTTON))),
    };
    flat::fill(buf, r, c(ground));
    let label = fit(label, r.width);
    let x = r.x + (r.width - label.chars().count() as u16) / 2;
    put(buf, (x, r.y), r.right(), &label, style);
    laid.hits.push((r, act));
}

/// The line a choice among many is shown on: what is chosen, and the
/// mark that a click opens its list.
fn choice_line(buf: &mut Buffer, r: Rect, said: &str, on: bool, act: Act, laid: &mut Laid) {
    let style = match on {
        true => bold(AMBER).bg(c(BUTTON)),
        false => ink(TEXT).bg(c(BUTTON)),
    };
    flat::fill(buf, r, c(BUTTON));
    put(buf, (r.x, r.y), r.right(), said, style);
    laid.hits.push((r, act));
}

/// A fader: its name, its track (drawn in pixels, amber while it is
/// dragged), and its value.
fn fader(
    buf: &mut Buffer,
    r: Rect,
    (name, said): (&str, &str),
    (value, dragged): (f32, bool),
    act: Act,
    laid: &mut Laid,
) {
    let name_w = 13u16.min(r.width);
    put(buf, (r.x, r.y), r.x + name_w, name, ink(TEXT));
    let said_w = 7u16;
    let track_w = r.width.saturating_sub(name_w + said_w + 1);
    let track = Rect::new(r.x + name_w, r.y, track_w, 1);
    laid.faders.push((track, value.clamp(0.0, 1.0), dragged));
    let style = if dragged { bold(AMBER) } else { ink(TEXT) };
    put(buf, (track.right() + 1, r.y), r.right(), said, style);
    laid.hits.push((track, act));
}

/// Where a row of `Rect`s starts its inside, for the layouts above.
pub(super) trait Inside {
    fn inner_top(self, rows: u16) -> Rect;
    fn inner_x(self, cols: u16) -> Rect;
}

impl Inside for Rect {
    /// What is under the first `rows` rows.
    fn inner_top(self, rows: u16) -> Rect {
        let rows = rows.min(self.height);
        Rect::new(self.x, self.y + rows, self.width, self.height - rows)
    }

    /// Inside a margin of `cols` at each side.
    fn inner_x(self, cols: u16) -> Rect {
        let cols = cols.min(self.width / 2);
        Rect::new(self.x + cols, self.y, self.width - 2 * cols, self.height)
    }
}
