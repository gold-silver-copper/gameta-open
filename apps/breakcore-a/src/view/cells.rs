//! The screen in cells: every word, laid out by columns and rows, and
//! where each shape goes for `paint.rs` to draw under or over the text.
//!
//! Under the head and the form: a row of tabs, a layout each, and the
//! strip that says what the section is and what the bar does. The cockpit,
//! in a window of 120 columns or more, shows the decks and the script at
//! the left and the controls and the voices at the right; a narrower one
//! shows them a pane at a time.

use super::decks::{LaneAt, TapeAt};
use super::pick::Row;
use super::tracker::Grid;
use super::{Act, Fader, Layout as Shown, Mode, Tab, View, listen};
use crate::genre::{self, MoveView, PartKind};
use synth::instruments::node::kit::Drum;
use compose::pattern::score::{Mark, Role};
use compose::pattern::settings::{Kind, Value};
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
/// Fixed rows reserved for the steer controls in wide cockpit so voices stay
/// at the exact same rectangle regardless of how many settings a genre has.
const STEER_ROWS: u16 = 17;
/// Minimum body height for showing Steer and Voices stacked in wide cockpit.
const WIDE_SPLIT_H: u16 = 26;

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

/// A section's colour from its semantic [`Role`], consistent across all genres.
pub fn role_rgb(role: Role) -> u32 {
    match role {
        Role::Open => 0x4fa0e0,
        Role::Quiet => 0x3fb8a0,
        Role::Lift => 0xffb020,
        Role::Gap => 0x9a5ee0,
        Role::Hard => 0xe0566e,
        Role::Close => 0x5a6ee0,
    }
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
/// The screen's main panel rectangles as the last frame laid them out.
/// Computed purely from `(area, layout, tab, foot_h)` with no access to
/// genre, tapes, settings, or parts — so every genre gets the exact same
/// panels at the exact same rectangles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Panels {
    pub head: Rect,
    pub form: Rect,
    pub tabs: Rect,
    pub why: Rect,
    pub foot: Rect,
    pub decks: Option<Rect>,
    pub legend: Option<Rect>,
    pub script: Option<Rect>,
    pub steer: Option<Rect>,
    pub voices: Option<Rect>,
    pub tracker: Option<Rect>,
}

impl Panels {
    /// Compute all panel rectangles and cockpit pane tabs purely from screen
    /// geometry and active layout/tab.
    pub(super) fn compute(
        area: Rect,
        layout: Shown,
        tab: Tab,
        foot_h: u16,
    ) -> (Panels, Vec<Tab>, Option<Rect>, Option<Rect>) {
        let head_h = if area.height >= 24 { 2 } else { 1 };
        let strip = match area.height {
            0..20 => 0,
            20..24 => 1,
            24..30 => 2,
            30..44 => 3,
            _ => 4,
        };
        let [head, form, tabs, why, body, foot] = Layout::vertical([
            Constraint::Length(head_h),
            Constraint::Length(2),
            Constraint::Length(1),
            Constraint::Length(strip),
            Constraint::Min(0),
            Constraint::Length(foot_h),
        ])
        .areas(area);
        let panes = match (body.width >= WIDE, body.height >= WIDE_SPLIT_H) {
            (false, _) => Tab::ALL.to_vec(),
            (true, false) => vec![Tab::Steer, Tab::Voices],
            (true, true) => Vec::new(),
        };
        let mut p = Panels {
            head,
            form,
            tabs,
            why,
            foot,
            decks: None,
            legend: None,
            script: None,
            steer: None,
            voices: None,
            tracker: None,
        };
        let mut side_panel = None;
        let mut side_tabs = None;
        let split_decks_pane = |r: Rect, p: &mut Panels| {
            let legend_h = if r.height >= 34 { 2 } else { 0 };
            let body_h = r.height.saturating_sub(legend_h);
            let max_decks = body_h.saturating_sub(4).max(1);
            let decks_h = (body_h * 2 / 5).max(4.min(max_decks)).min(max_decks);
            let [decks_r, legend_r, script_r] = Layout::vertical([
                Constraint::Length(decks_h),
                Constraint::Length(legend_h),
                Constraint::Min(0),
            ])
            .areas(r);
            p.decks = Some(decks_r);
            p.legend = (legend_h > 0).then_some(legend_r);
            p.script = Some(script_r);
        };
        match layout {
            Shown::Cockpit => {
                if body.width >= WIDE {
                    let side_w = (body.width * 2 / 5).clamp(50, 72);
                    let [main, _, side] = Layout::horizontal([
                        Constraint::Min(0),
                        Constraint::Length(1),
                        Constraint::Length(side_w),
                    ])
                    .areas(body);
                    split_decks_pane(main, &mut p);
                    side_panel = Some(side);
                    let inner = side.inner_x(1);
                    if panes.is_empty() {
                        let max_steer = inner.height.saturating_sub(10).max(1);
                        let steer_h = STEER_ROWS.min(max_steer);
                        let [steer, _, voices] = Layout::vertical([
                            Constraint::Length(steer_h),
                            Constraint::Length(1),
                            Constraint::Min(0),
                        ])
                        .areas(inner);
                        p.steer = Some(steer);
                        p.voices = Some(voices);
                    } else {
                        let [st, sb] = Layout::vertical([
                            Constraint::Length(1),
                            Constraint::Min(0),
                        ])
                        .areas(inner);
                        side_tabs = Some(st);
                        match tab {
                            Tab::Voices => p.voices = Some(sb),
                            Tab::Script | Tab::Steer => p.steer = Some(sb),
                        }
                    }
                } else {
                    match tab {
                        Tab::Script => split_decks_pane(body, &mut p),
                        Tab::Steer => {
                            let steer_h = STEER_ROWS.min(body.height);
                            let [steer, rest] = Layout::vertical([
                                Constraint::Length(steer_h),
                                Constraint::Min(0),
                            ])
                            .areas(body);
                            p.steer = Some(steer);
                            let leg = rest.inner_top(1);
                            p.legend = (leg.height > 0).then_some(leg);
                        }
                        Tab::Voices => p.voices = Some(body),
                    }
                }
            }
            Shown::Tracker => {
                p.tracker = Some(body);
            }
            Shown::Decks => {
                let (decks, scopes) = match body.width >= WIDE {
                    true => {
                        let [decks, _, scopes] = Layout::horizontal([
                            Constraint::Ratio(3, 5),
                            Constraint::Length(1),
                            Constraint::Min(0),
                        ])
                        .areas(body);
                        (decks, scopes)
                    }
                    false => {
                        let half = body.height / 2;
                        let below = (body.height * 2 / 5).max(8.min(half)).min(half);
                        let [decks, scopes] = Layout::vertical([
                            Constraint::Min(0),
                            Constraint::Length(below),
                        ])
                        .areas(body);
                        (decks, scopes)
                    }
                };
                p.decks = Some(decks);
                p.voices = Some(scopes);
            }
        }
        (p, panes, side_panel, side_tabs)
    }
}

#[derive(Default)]
pub struct Laid {
    pub hits: Vec<(Rect, Act)>,
    /// Grounds a step lighter than the window's.
    pub panels: Vec<Rect>,
    /// Named panel rectangles for layout-parity invariants.
    pub panels_at: Panels,
    /// The form's two rows.
    pub form: Option<Rect>,
    pub tapes: Vec<TapeAt>,
    /// Non-tape principal part lanes in the decks area.
    pub lanes: Vec<LaneAt>,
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
        let (panels, panes, side_panel, side_tabs) =
            Panels::compute(area, self.layout, self.tab, help.len().min(2) as u16);
        laid.panels_at = panels.clone();
        laid.panes = panes;
        let buf = f.buffer_mut();
        for (y, line) in (panels.head.y..panels.head.bottom()).zip(&head) {
            buf.set_line(area.x, y, line, area.width);
        }
        for (y, line) in (panels.foot.y..panels.foot.bottom()).zip(&help) {
            buf.set_line(area.x, y, line, area.width);
        }
        self.form(buf, panels.form, &mut laid);
        self.why_strip(buf, panels.why);
        match self.layout {
            Shown::Cockpit => self.cockpit(buf, &panels, side_panel, side_tabs, &mut laid),
            Shown::Tracker => {
                if let Some(tr) = panels.tracker {
                    self.tracker(buf, tr, &mut laid);
                }
            }
            Shown::Decks => {
                if let (Some(decks), Some(scopes)) = (panels.decks, panels.voices) {
                    self.decks_view(buf, decks, scopes, &mut laid);
                }
            }
        }
        self.tabs(buf, panels.tabs, &mut laid);
        if self.picker().is_some() {
            self.dialog(buf, area, &mut laid);
        }
        laid
    }

    /// The cockpit: renders each panel into the precomputed rectangles from
    /// [`Panels::compute`].
    fn cockpit(
        &self,
        buf: &mut Buffer,
        panels: &Panels,
        side_panel: Option<Rect>,
        side_tabs: Option<Rect>,
        laid: &mut Laid,
    ) {
        if let Some(decks) = panels.decks {
            self.decks_strip(buf, decks, laid);
        }
        if let Some(legend) = panels.legend {
            self.legend(buf, legend);
        }
        if let Some(script) = panels.script {
            self.script(buf, script, laid);
        }
        if let Some(side) = side_panel {
            laid.panels.push(side);
        }
        if let Some(tabs) = side_tabs {
            self.pane_tabs(buf, tabs, laid);
        }
        if let Some(steer) = panels.steer {
            self.controls(buf, steer, laid);
        }
        if let Some(voices) = panels.voices {
            self.voices(buf, voices, false, laid);
        }
    }

    /// The head: the section playing and the song.
    fn head(&self, width: u16) -> Vec<Line<'static>> {
        let sheet = &self.sheet;
        let (section, role) = sheet
            .section(self.at())
            .map_or(("", Role::Open), |(_, s)| (s.name, s.role));
        let seconds = self.at() * 240.0 / sheet.bpm.max(1.0);
        let clock = |s: f64| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
        let band_label = if self.tune.band() != genre::BandChoice::Default {
            self.tune.band().name().to_owned()
        } else {
            sheet
                .drawn
                .iter()
                .find(|(k, _)| *k == "band")
                .map_or_else(|| "default".to_owned(), |(_, v)| v.to_lowercase())
        };
        let mut song = vec![item(
            section.to_uppercase(),
            bold(role_rgb(role)).add_modifier(Modifier::REVERSED),
        )];
        if width >= WIDE {
            song.push(item("BREAKCORE-A", bold(ACCENT)));
        }
        song.extend([
            item(sheet.genre, bold(TEXT)),
            tile("band", band_label),
            tile("key", genre::pc_name(sheet.key)),
            item(format!("{:.0} bpm", sheet.bpm), ink(TEXT)),
            tile("bar", format!("{}/{}", self.bar_now() + 1, self.length())),
            item(
                format!("{} / {}", clock(seconds), clock(sheet.seconds())),
                ink(TEXT),
            ),
            tile("seed", sheet.seed.to_string()),
            tile("parts", sheet.parts.len().to_string()),
            tile("sections", sheet.sections.len().to_string()),
        ]);
        if !sheet.moves.is_empty() {
            song.push(tile("moves", sheet.moves.len().to_string()));
        }
        // Compact style/world/drawn descriptors (excluding band, already shown).
        let drawn: Vec<_> = sheet
            .drawn
            .iter()
            .filter(|(k, v)| *k != "band" && !v.is_empty() && v.len() <= 20)
            .take(3)
            .collect();
        if !drawn.is_empty() {
            song.extend(drawn.into_iter().map(|(k, v)| tile(k, v.to_lowercase())));
        } else {
            for (spec, v) in self.tune.fields() {
                if matches!(spec.kind, Kind::Choice { .. })
                    && spec.path != genre::BandChoice::SPEC.path
                {
                    let name = genre::last(spec.path);
                    song.push(tile(name, genre::shown(&spec, v).to_lowercase()));
                }
            }
        }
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

    /// The keys to the colours, in `r` as far as it has rows.
    fn legend(&self, buf: &mut Buffer, r: Rect) {
        for (y, line) in (r.y..r.bottom()).zip(self.legend_lines(r.width)) {
            buf.set_line(r.x, y, &line, r.width);
        }
    }

    /// Colour keys: slices and moves for tape songs; parts, drums and sections
    /// for tapeless songs (current sounding items lit).
    fn legend_lines(&self, width: u16) -> Vec<Line<'static>> {
        let mut lines = Vec::new();
        if !self.sheet.tapes.is_empty() {
            let mut slices = vec![item("SLICES", ink(DIM))];
            slices.extend(MARKS.map(|m| {
                let (colour, letter, word) = mark_look(m);
                item(format!("{letter} {word}"), ink(colour))
            }));
            lines.extend(flow(slices, width));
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
            } else {
                let mut sec_roles: Vec<(&str, Role)> = Vec::new();
                for s in &self.sheet.sections {
                    if !sec_roles.iter().any(|(n, _)| *n == s.name) {
                        sec_roles.push((s.name, s.role));
                    }
                }
                if !sec_roles.is_empty() {
                    let current = self.sheet.section(self.at()).map(|(_, s)| s.name);
                    let mut secs = vec![item("FORM ", ink(DIM))];
                    for (name, role) in sec_roles {
                        let mut style = ink(role_rgb(role));
                        if current == Some(name) {
                            style = style.add_modifier(Modifier::REVERSED);
                        }
                        secs.push(item(name, style));
                    }
                    secs.push(item("(lit: now)", ink(DIM)));
                    lines.extend(flow(secs, width).into_iter().take(1));
                }
            }
            return lines;
        }
        let rows = self.voice_rows();
        if !rows.is_empty() {
            let mut parts = vec![item("PARTS", ink(DIM))];
            for v in &rows {
                let muted = self.muted.contains(&v.name);
                let mut style = ink(if muted { LINE } else { v.colour });
                if v.sounds && !muted {
                    style = style.add_modifier(Modifier::REVERSED);
                }
                parts.push(item(v.name, style));
            }
            if self.sheet.parts.iter().any(|p| p.kind == PartKind::Kit) {
                parts.push(item("│", ink(LINE)));
                for (d, word) in [
                    (Drum::Kick, "kick"),
                    (Drum::Snare, "snare"),
                    (Drum::Hat, "hat"),
                    (Drum::Crash, "crash"),
                    (Drum::MidTom, "tom"),
                ] {
                    let (ch, col) = drum_look(d);
                    parts.push(item(format!("{ch} {word}"), ink(col)));
                }
            }
            lines.extend(flow(parts, width).into_iter().take(1));
        }
        let mut sec_roles: Vec<(&str, Role)> = Vec::new();
        for s in &self.sheet.sections {
            if !sec_roles.iter().any(|(n, _)| *n == s.name) {
                sec_roles.push((s.name, s.role));
            }
        }
        if !sec_roles.is_empty() {
            let current = self.sheet.section(self.at()).map(|(_, s)| s.name);
            let mut secs = vec![item("FORM ", ink(DIM))];
            for (name, role) in sec_roles {
                let mut style = ink(role_rgb(role));
                if current == Some(name) {
                    style = style.add_modifier(Modifier::REVERSED);
                }
                secs.push(item(name, style));
            }
            secs.push(item("(lit: now)", ink(DIM)));
            lines.extend(flow(secs, width).into_iter().take(1));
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
        if self.sheet.tapes.is_empty() && self.sheet.moves.is_empty() {
            self.arrangement(buf, r, laid);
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
            let area = Rect::new(r.x, y, r.width, h);
            laid.hits.push((area, Act::Jump(bar)));
            laid.script.push(BarAt {
                bar,
                area,
                grid: Rect::new(grid_x, y, grid_w, h),
                lanes: lanes as u16,
                decks,
                band,
            });
            y += h;
        }
    }

    /// Running account for songs without tape edit scripts: clickable section
    /// list (current lit) over a bar-by-bar ledger of what enters and leaves,
    /// chords, and each bar's multi-part note strip.
    fn arrangement(&self, buf: &mut Buffer, r: Rect, laid: &mut Laid) {
        let sheet = &self.sheet;
        let bar_now = self.bar_now();
        let label_w = if r.width >= 90 { 21 } else { 15 };
        let grid_x = r.x + label_w + 2;
        let grid_w = r.right().saturating_sub(grid_x);
        let step_x = |along: f64| grid_x + (f64::from(grid_w) * along.clamp(0.0, 1.0)) as u16;
        put(buf, (r.x, r.y), grid_x, "ARRANGEMENT", bold(ACCENT));
        for beat in 0..4 {
            let at = (step_x(f64::from(beat) / 4.0) + 1, r.y);
            put(buf, at, r.right(), &format!("{}", beat + 1), ink(TEXT));
        }
        let mut y = r.y + 1;
        // Section index strip (1-2 rows where room), keeping the current section visible.
        if r.height >= 8 && !sheet.sections.is_empty() {
            let cur_idx = sheet.section(self.at()).map_or(0, |(k, _)| k);
            let max_rows = if r.height >= 14 { 2u16 } else { 1u16 };
            let start = cur_idx.saturating_sub(4);
            let mut sx = r.x;
            let mut sy = y;
            let end_y = y + max_rows;
            for (k, sec) in sheet.sections.iter().enumerate().skip(start) {
                let len = (sec.to - sec.from).round().max(1.0) as u32;
                let tag = format!(" {} {} {}b ", k + 1, sec.name, len);
                let w = tag.chars().count() as u16;
                if sx > r.x && sx + w > r.right() {
                    sy += 1;
                    sx = r.x;
                }
                if sy >= end_y {
                    break;
                }
                let col = role_rgb(sec.role);
                let style = if k == cur_idx {
                    bold(DARK).bg(c(col))
                } else {
                    ink(col)
                };
                let drawn_to = put(buf, (sx, sy), r.right(), &tag, style);
                let hit_w = drawn_to.saturating_sub(sx).max(1);
                laid.hits
                    .push((Rect::new(sx, sy, hit_w, 1), Act::Jump(sec.from.round() as u32)));
                sx = drawn_to + 1;
            }
            y = sy + 1;
        }
        let room = r.bottom().saturating_sub(y);
        if room < 2 {
            return;
        }
        let mut first = bar_now - bar_now % 4;
        while first < bar_now && (bar_now - first + 1) * 2 > u32::from(room) {
            first += 1;
        }
        let voice_colours: Vec<(&'static str, u32)> = self
            .voice_rows()
            .into_iter()
            .map(|v| (v.name, v.colour))
            .collect();
        let colour_of = |name: &str| {
            voice_colours
                .iter()
                .find(|(n, _)| *n == name)
                .map_or(TEXT, |(_, col)| *col)
        };
        let total = self.length();
        for bar in first..total {
            let h = 2u16;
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
            let chord = sheet.chords.get(bar as usize).map_or("", String::as_str);
            let said = format!("    {within}  {chord}");
            put(buf, (r.x + 1, y + 1), grid_x - 2, &said, ink(text));
            let changes = sheet.bar_changes(bar);
            let mut cx = grid_x + 1;
            let starts_sec = section.is_some_and(|(_, s)| (from - s.from).abs() < 1e-9);
            if starts_sec {
                cx = put(
                    buf,
                    (cx, y),
                    r.right(),
                    &name.to_uppercase(),
                    bold(role_rgb(section.map_or(Role::Open, |(_, s)| s.role))),
                ) + 1;
            }
            if !changes.entered.is_empty() || !changes.left.is_empty() {
                for p in &changes.entered {
                    let tag = format!("+{p}");
                    cx = put(buf, (cx, y), r.right(), &tag, bold(colour_of(p))) + 1;
                }
                for p in &changes.left {
                    let tag = format!("-{p}");
                    cx = put(buf, (cx, y), r.right(), &tag, bold(AMBER)) + 1;
                }
            } else if changes.active.is_empty() {
                put(buf, (cx, y), r.right(), "silence", ink(text));
            } else {
                for (i, p) in changes.active.iter().enumerate() {
                    if i > 0 {
                        cx = put(buf, (cx, y), r.right(), "·", ink(LINE)) + 1;
                    }
                    let style = if now {
                        ink(colour_of(p))
                    } else {
                        ink(text)
                    };
                    cx = put(buf, (cx, y), r.right(), p, style) + 1;
                }
            }
            let band = !changes.active.is_empty();
            if band {
                put(buf, (grid_x - 2, y + 1), grid_x, "*", ink(text));
            }
            let area = Rect::new(r.x, y, r.width, h);
            laid.hits.push((area, Act::Jump(bar)));
            laid.script.push(BarAt {
                bar,
                area,
                grid: Rect::new(grid_x, y, grid_w, h),
                lanes: 1,
                decks: Vec::new(),
                band,
            });
            y += h;
        }
    }

    /// The controls in `r`: shared controls first in the same order for every
    /// genre (transport, genre, seed, volume, locks), then canonically ordered
    /// settings, then the status/deal footer.
    fn controls(&self, buf: &mut Buffer, r: Rect, laid: &mut Laid) {
        if r.height == 0 || r.width < 12 {
            return;
        }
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
        // The genre first among shared settings.
        let row = next();
        put(buf, (row.x, row.y), row.right(), "genre [g] [c]", ink(TEXT));
        let at = Rect::new(row.x + 14, row.y, w.saturating_sub(14), 1);
        let said = format!(" {} ▼", self.tune.genre().name());
        choice_line(buf, at, &said, false, Act::Open(None), laid);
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
        // The genre's settings in canonical order, keeping the selected one in view.
        let row = next();
        let x = put(buf, (row.x, row.y), row.right(), "SETTINGS ", bold(ACCENT));
        let said = "[;] ['] choose, [[] []] move, enter: its list";
        put(buf, (x, row.y), row.right(), said, ink(DIM));
        let fields = self.tune.fields();
        let footer_rows = if r.height >= 10 { 2usize } else { 0 };
        let slots = usize::from(r.height).saturating_sub(8 + footer_rows);
        let start = if fields.len() > slots && slots > 0 {
            self.field
                .saturating_sub(slots / 2)
                .min(fields.len().saturating_sub(slots))
        } else {
            0
        };
        for (k, (spec, v)) in fields.iter().enumerate().skip(start).take(slots) {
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
                    let said = genre::shown(spec, Value::Number(x));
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
        if footer_rows == 2 {
            let note_y = r.bottom().saturating_sub(2);
            put(buf, (r.x, note_y), r.right(), &self.note, ink(TEXT));
            let deal_y = r.bottom().saturating_sub(1);
            let deal = match self.dealing {
                true => "[d] next: the least like the last six",
                false => "[d] next: the next seed",
            };
            let said = match self.audio.is_empty() {
                true => deal.to_string(),
                false => format!("{deal}  {}", self.audio),
            };
            put(buf, (r.x, deal_y), r.right(), &said, ink(DIM));
        }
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
            let bar = self.bar_now();
            let from = f64::from(bar);
            let col = |b: f64| {
                let along = ((b - from) / 2.0).clamp(0.0, 1.0);
                lane_x + (f64::from(lane_w) * along) as u16
            };
            if !self.sheet.moves.is_empty() {
                for m in self.sheet.moves_in(from, from + 2.0) {
                    let (a, b) = (col(m.from), col(m.to));
                    let said = fit(&m.code, b.saturating_sub(a + 1));
                    put(buf, (a + 1, r.y), b, &said, bold(move_rgb(m.kind)));
                }
            } else {
                let mid = lane_x + lane_w / 2;
                let tag = |b: u32| {
                    let chord = self.sheet.chords.get(b as usize).map_or("", String::as_str);
                    match chord.is_empty() {
                        true => format!("b{}", b + 1),
                        false => format!("b{} {chord}", b + 1),
                    }
                };
                put(buf, (lane_x + 1, r.y), mid, &tag(bar), bold(TEXT));
                if bar + 1 < self.length() {
                    let next_sec = self
                        .sheet
                        .sections
                        .iter()
                        .find(|s| (f64::from(bar + 1) - s.from).abs() < 1e-9);
                    let next = match next_sec {
                        Some(s) => format!("b{} {}", bar + 2, s.name),
                        None => tag(bar + 1),
                    };
                    let colour = next_sec.map_or(DIM, |s| role_rgb(s.role));
                    put(buf, (mid + 1, r.y), r.right(), &next, ink(colour));
                }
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
