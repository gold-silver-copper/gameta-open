//! The screen is the song's page. It scrolls so that what sounds sits a
//! third of the way down; an expression that sounds is lit in its
//! player's ink, the innermost brightest, fading as it ends; what has
//! passed dims and what is to come is quiet. Lines are written a bar
//! before they sound; what a step does is said under it in a short
//! row (or, asked for, the code it wrote) and folds away when it is done; a string's letters light a sixteenth at a
//! time as they are played. Around the page: the song, where it is, the
//! stations and Next.

use crate::band::Selection;
use crate::moving;
use crate::page::{Page, PhraseRole, RewriteSite, Shift, VersionDiff};
use crate::read::{Class, Pos};
use std::sync::Arc;
use tui::crossterm::event::{
    Event, KeyCode, KeyEventKind, MouseButton, MouseEvent, MouseEventKind,
};
use tui::ratatui::Frame;
use tui::ratatui::buffer::Buffer;
use tui::ratatui::layout::Rect;
use tui::ratatui::style::Modifier;

/// The fewest columns and rows the page is laid out for: the font is as
/// large as still gives this many (keeps dot=2 at 1280x720/browser and dot=3 at 1920x1080).
pub const LEAST: [u16; 2] = [100, 30];
/// How long a sounding expression takes to fade when it ends, and a step
/// to fold away (bars).
pub const FADE: f64 = 0.5;
pub const FOLD: f64 = 0.5;
/// The margin's width: a line's first bar.
pub const GUTTER: u16 = 6;

/// The paper and the inks.
pub mod ink {
    pub const PAPER: u32 = 0x0E0D0B;
    /// Text that never sounds itself (a tempo, the players).
    pub const FRAME: u32 = 0x77705F;
    pub const TO_COME: u32 = 0x6A6457;
    pub const SOUNDING: u32 = 0x9C937E;
    pub const PASSED: u32 = 0x46423A;
    pub const REMARK: u32 = 0x56604F;
    pub const TITLE: u32 = 0xE8DFC8;
    pub const QUIET: u32 = 0x6A6457;
    pub const ALERT: u32 = 0xE0A85A;
    /// The band's own ink, for what no one player is given.
    pub const BAND: u32 = 0xE8DFC8;
    /// The players' inks, in the order they are first heard.
    pub const PLAYERS: [u32; 9] = [
        0xE0A85A, 0x5FC4B8, 0xE07A8C, 0xA58BE0, 0x9CC46A, 0x6FA8E0, 0xD98A5F, 0xD8CFA0, 0xC77FC0,
    ];

    pub fn player(k: Option<u8>) -> u32 {
        k.and_then(|k| PLAYERS.get(usize::from(k) % PLAYERS.len()).copied())
            .unwrap_or(BAND)
    }

    /// Quiet editorial ink for a section role on the form strip.
    pub fn role(role: compose::pattern::score::Role) -> u32 {
        use compose::pattern::score::Role;
        match role {
            Role::Open => 0x6FA8E0,
            Role::Quiet => 0x5FC4B8,
            Role::Lift => 0xE0A85A,
            Role::Gap => 0xA58BE0,
            Role::Hard => 0xE07A8C,
            Role::Close => 0x77705F,
        }
    }

    /// `a`, `t` of the way to `b`.
    pub fn mix(a: u32, b: u32, t: f32) -> u32 {
        let t = t.clamp(0.0, 1.0);
        let ch = |c: u32, s: u32| ((c >> s) & 0xFF) as f32;
        let m = |s: u32| (ch(a, s) + (ch(b, s) - ch(a, s)) * t).round() as u32;
        (m(16) << 16) | (m(8) << 8) | m(0)
    }

    pub fn cell(c: u32) -> tui::ratatui::style::Color {
        let [_, r, g, b] = c.to_be_bytes();
        tui::ratatui::style::Color::Rgb(r, g, b)
    }
}

/// What the screen asks of the radio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    Next,
    Toggle,
    Genre(Selection),
    Volume(f32),
}

/// What a place on the screen does when clicked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Next,
    Toggle,
    /// The code the steps wrote, or each in short.
    Unfold,
    Pick(Selection),
}

/// A row of the screen's page: a line of the page, or a row a step wrote
/// under one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row {
    Line(u32),
    Shift(u32, u32),
    /// A row of a living phrase (`phrase_idx`, `row_idx`).
    Phrase(u32, u32),
    /// Quiet horizontal divider between pinned phrases and the scrolling song body.
    Rule,
}

/// How brightly a character is lit now, and in whose ink.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glow {
    pub heat: f32,
    pub depth: u16,
    pub ink: Option<u8>,
    /// True for the innermost active leaf expression (e.g., one sounding note
    /// of a tune or the edit now running inside a rule).
    pub leaf: bool,
}

/// Live state of one living phrase at the current bar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PhraseState {
    /// Active version index (`0..phrase.versions.len()`).
    pub ver: usize,
    /// When actively morphing into `ver`, progress `0.0..1.0`.
    pub morph: Option<f32>,
    /// Post-landing highlight decay `0.0..1.0` for newly rewritten tokens.
    pub fresh: f32,
    /// Number of rows currently occupied in the layout.
    pub rows: u16,
    /// Smooth vertical offset (eighths of a dot) applied to rows below this phrase.
    pub below_dy: f32,
    /// When this phrase is a rule applying edits right now: `(edit_idx, ink, strength)`.
    pub active_rule_edit: Option<(usize, Option<u8>, f32)>,
}

/// Kind of cell placed during an in-place rewrite animation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MorphKind {
    Kept(Class),
    Added(Class),
    Caret,
    Gone(u8),
}

/// One visible cell of a phrase row during an in-place rewrite morph.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MorphCell {
    pub col: u16,
    pub ch: char,
    pub kind: MorphKind,
    pub nudge: [f32; 2],
    /// Where it stood in the version before, which sounds until this one does.
    pub was: Option<Pos>,
}

/// One visual line of a wrapped living phrase row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WrapLine {
    /// Logical row index inside `pv.rows` (or `VersionDiff`).
    pub src_row: u32,
    /// First logical char column included on this visual line.
    pub col_start: u16,
    /// Exclusive end logical char column on this visual line.
    pub col_end: u16,
    /// Visual left indentation (spaces) on wrapped continuation lines.
    pub indent: u16,
}

/// One active `(rewrite ...)` line being highlighted.
#[derive(Clone, Copy, Debug)]
struct ActiveRewrite {
    site: RewriteSite,
    ink: Option<u8>,
    strength: f32,
}

/// A row of the screen, and from which column to which.
type Place = (u16, u16, u16);

pub struct View {
    pub page: Arc<Page>,
    /// Where the sound card is in the song (bars).
    pub bar: f64,
    pub selection: Selection,
    pub playing: bool,
    pub volume: f32,
    /// The mix's level now (0..1).
    pub level: f32,
    /// Real audio peak level per player (indexed by `page.players`).
    pub player_levels: Vec<f32>,
    pub busy: String,
    pub note: String,
    pub asked: Vec<Ask>,
    pub closed: bool,
    /// Whether steps are shown as the code they wrote, not in short.
    pub unfolded: bool,
    /// The first row shown, eased toward where it should be.
    scroll: f64,
    settled: bool,
    /// Where the first row shown should be, and the rows that stand there and
    /// below, the most looked at first (with how many rows below): rows come and go above it, and what
    /// is looked at stays where it is.
    aim: usize,
    held: Vec<(Row, usize)>,
    /// Seconds since the aim last moved, and whether it moved down.
    rested: f32,
    down: bool,
    /// How many rows were pinned above what scrolls when it last held on.
    above: u16,
    /// Seconds since laying out expanded code; absent in the folded view.
    expanded_age: Option<f32>,
    /// Seconds since the last discrete layout change on a living page.
    living_layout_age: f32,
    /// Pinned top rows on a living page (empty on classic pages).
    pinned: Vec<Row>,
    /// Which `page.phrases` indices are currently placed in `pinned`.
    pinned_set: Vec<bool>,
    /// Seconds for which it would have had fewer rows than it has.
    shorter: f32,
    /// Number of rows occupied by the pinned block inside `body`.
    pinned_h: u16,
    rows: Vec<Row>,
    active_lits: Vec<usize>,
    glow: Vec<Vec<Glow>>,
    lit: Vec<(Pos, u32, Option<u8>)>,
    /// Live state per living phrase (`page.phrases`).
    phrase_state: Vec<PhraseState>,
    /// Visual wrapped lines per living phrase (`Row::Phrase(p, vrow)` indexes `phrase_wraps[p][vrow]`).
    phrase_wraps: Vec<Vec<WrapLine>>,
    /// Per-phrase, per-row, per-col glow for the phrase's active version.
    phrase_glow: Vec<Vec<Vec<Glow>>>,
    /// Sorted list of lit step characters inside living phrases `(phrase_idx, pos, ink)`.
    phrase_lit: Vec<(u32, Pos, Option<u8>)>,
    /// Active `(rewrite ...)` lines to highlight.
    active_rewrites: Vec<ActiveRewrite>,
    hits: Vec<(Rect, Act)>,
    /// How far each cell of the screen last drawn is off its place, row by
    /// row, and how many columns it has.
    pushed: (Vec<[i32; 2]>, u16),
    /// Local melodic/riff/slide wave emphasis (0..255) per screen cell.
    wave: (Vec<u8>, u16),
    /// Where on the screen each player is playing from now (by ink): the row,
    /// and the columns of the line lit brightest in it.
    places: Vec<Option<Place>>,
    /// The page's place on the screen when last drawn.
    pub body: Rect,
    /// First row of the footer when last drawn.
    foot_top: u16,
    /// Where the quiet form timeline and per-player level ticks were drawn.
    pub form_rect: Rect,
    pub meters_rect: Rect,
}

thread_local! { pub static TRACE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

impl View {
    pub fn new(selection: Selection, page: Arc<Page>) -> View {
        View {
            page,
            bar: 0.0,
            selection,
            playing: true,
            volume: 0.8,
            level: 0.0,
            player_levels: Vec::new(),
            busy: String::new(),
            note: String::new(),
            asked: Vec::new(),
            closed: false,
            unfolded: false,
            scroll: 0.0,
            settled: false,
            aim: 0,
            held: Vec::new(),
            rested: 0.0,
            down: true,
            above: 0,
            expanded_age: None,
            living_layout_age: 0.2,
            pinned: Vec::new(),
            pinned_set: Vec::new(),
            shorter: 0.0,
            pinned_h: 0,
            rows: Vec::new(),
            active_lits: Vec::new(),
            glow: Vec::new(),
            lit: Vec::new(),
            phrase_state: Vec::new(),
            phrase_wraps: Vec::new(),
            phrase_glow: Vec::new(),
            phrase_lit: Vec::new(),
            active_rewrites: Vec::new(),
            hits: Vec::new(),
            pushed: (Vec::new(), 0),
            wave: (Vec::new(), 0),
            places: Vec::new(),
            body: Rect::default(),
            foot_top: 0,
            form_rect: Rect::default(),
            meters_rect: Rect::default(),
        }
    }

    /// A new song's page: drawn from its top, at once.
    pub fn show(&mut self, page: Arc<Page>) {
        if !Arc::ptr_eq(&self.page, &page) {
            self.page = page;
            self.player_levels.clear();
            self.settled = false;
            self.living_layout_age = 0.2;
            self.pinned.clear();
            self.pinned_set.clear();
            self.pinned_h = 0;
        }
    }

    #[cfg(test)]
    pub fn hits(&self) -> &[(Rect, Act)] {
        &self.hits
    }

    /// The steps as they are shown: a row each, or the code.
    pub fn shifts(&self) -> &[Shift] {
        if self.unfolded {
            &self.page.shifts
        } else {
            &self.page.captions
        }
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn pinned(&self) -> &[Row] {
        &self.pinned
    }

    pub fn pinned_height(&self) -> u16 {
        self.pinned_h
    }

    pub fn phrase_state(&self, p: u32) -> Option<PhraseState> {
        self.phrase_state.get(p as usize).copied()
    }

    pub(crate) fn phrase_wrap(&self, p: u32, vrow: u32) -> Option<WrapLine> {
        self.phrase_wraps
            .get(p as usize)
            .and_then(|w| w.get(vrow as usize))
            .copied()
    }

    pub fn phrase_glow(&self, p: u32, at: Pos) -> Glow {
        self.phrase_glow
            .get(p as usize)
            .and_then(|rows| rows.get(at.line as usize))
            .and_then(|row| row.get(at.col as usize))
            .copied()
            .unwrap_or_default()
    }

    /// The glow of row `vrow` of phrase `p` as it is wrapped; while it is
    /// rewritten, that of the letters that stand there now, on their way from
    /// the version before (as `draw::phrase` draws them).
    fn phrase_row_glow(&self, p: u32, vrow: u32) -> Vec<Glow> {
        let row = || {
            let wl = self.phrase_wrap(p, vrow)?;
            let st = self.phrase_state.get(p as usize)?;
            let phrase = self.page.phrases.get(p as usize)?;
            let version = phrase.versions.get(st.ver)?;
            if let (Some(t), Some(diff)) = (st.morph, version.diff.as_ref()) {
                let mut cells = Vec::new();
                morph_row_cells(diff, wl.src_row, t, 256, &mut cells);
                let here = |mc: &&MorphCell| (wl.col_start..wl.col_end.max(1)).contains(&mc.col);
                let was = cells.iter().filter(here).filter_map(|mc| mc.was);
                return Some(was.map(|was| self.phrase_glow(p, was)).collect());
            }
            let rows = self.phrase_glow.get(p as usize)?;
            let glow = rows.get(wl.src_row as usize)?;
            let end = usize::from(wl.col_end).min(glow.len());
            Some(glow.get(usize::from(wl.col_start)..end)?.to_vec())
        };
        row().unwrap_or_default()
    }

    pub fn phrase_lit_at(&self, p: u32, at: Pos) -> Option<Option<u8>> {
        let i = self
            .phrase_lit
            .binary_search_by_key(&(p, at), |&(pi, pos, _)| (pi, pos))
            .ok()?;
        self.phrase_lit.get(i).map(|&(_, _, ink)| ink)
    }

    #[cfg(test)]
    pub fn phrase_lit_letters(&self) -> &[(u32, Pos, Option<u8>)] {
        &self.phrase_lit
    }

    /// The row the scroll holds on to, and on which row of what scrolls it
    /// stands now.
    #[cfg(test)]
    pub(crate) fn holds(&self) -> Option<(Row, i64)> {
        let (row, _) = *self.held.first()?;
        Some((row, self.stands(row)?))
    }

    /// Where `row` of what scrolls stands on the screen (rows from the top of
    /// the page: the pinned ones above it may be more or fewer).
    #[cfg(test)]
    pub(crate) fn stands(&self, row: Row) -> Option<i64> {
        let at = self.rows.iter().position(|r| *r == row)?;
        Some(at as i64 - self.top() as i64 + i64::from(self.pinned_h))
    }

    #[cfg(test)]
    pub(crate) fn places(&self) -> &[Option<(u16, u16, u16)>] {
        &self.places
    }

    pub fn glow(&self, p: Pos) -> Glow {
        let line = self.glow.get(p.line as usize);
        line.and_then(|l| l.get(p.col as usize))
            .copied()
            .unwrap_or_default()
    }

    /// The letters of strings lit now: where, the step's index there, and
    /// whose. For a step's row the line is the page's line count plus its
    /// shift's place times a thousand, plus its row.
    #[cfg(test)]
    pub fn lit_letters(&self) -> &[(Pos, u32, Option<u8>)] {
        &self.lit
    }

    /// Fast lookup for whether `at` is a lit step letter.
    pub fn lit_letter_at(&self, at: Pos) -> Option<(Pos, u32, Option<u8>)> {
        let i = self.lit.binary_search_by_key(&at, |(p, ..)| *p).ok()?;
        self.lit.get(i).copied()
    }

    /// Local melodic/riff/slide wave highlight (`0..1`) at screen cell `(x, y)`.
    pub fn wave(&self, x: u16, y: u16) -> f32 {
        let (cells, across) = &self.wave;
        if x >= *across {
            return 0.0;
        }
        let at = usize::from(y) * usize::from(*across) + usize::from(x);
        f32::from(cells.get(at).copied().unwrap_or(0)) / 255.0
    }

    /// The first row shown now.
    pub fn top(&self) -> usize {
        self.scroll.round().max(0.0) as usize
    }

    /// Available text columns for wrapping living phrases inside `body`.
    fn phrase_avail_cols(&self, body: Rect) -> usize {
        let body_r = if body.width > 0 && body.height > 0 {
            body
        } else {
            Rect::new(0, 0, LEAST[0], LEAST[1] - 4)
        };
        let text_x = crate::draw::margin_at(&self.page, body_r) + GUTTER;
        usize::from(body_r.right().saturating_sub(text_x)).max(24)
    }

    /// A frame's time goes by: everything that depends on the bar worked
    /// out, the scroll eased toward its place (`dt` seconds).
    pub fn listen(&mut self, dt: f32) {
        let avail_cols = self.phrase_avail_cols(self.body);
        self.update_phrases(avail_cols);
        self.light();
        // Inserting and collapsing many rows can replace the whole screen
        // several times per beat. Allow at most five such changes per second
        // during playback. Notes, cuts and letter highlights still run live,
        // and so does the scroll.
        let has_phrases = !self.page.phrases.is_empty();
        let mut lay = true;
        if self.unfolded && !has_phrases {
            let age = self.expanded_age.map(|a| a + dt.max(0.0));
            lay = !self.settled || dt <= 0.0 || age.is_none_or(|a| a >= 0.2);
            self.expanded_age = Some(if lay { 0.0 } else { age.unwrap_or(0.0) });
        } else {
            self.expanded_age = None;
        }
        let body_h = if self.body.height > 0 {
            self.body.height
        } else {
            LEAST[1] - 4
        };
        if has_phrases {
            if self.settled && dt > 0.0 {
                self.living_layout_age = (self.living_layout_age + dt).min(1.0);
            } else {
                self.living_layout_age = 1.0;
            }
            if !self.settled || dt <= 0.0 || self.living_layout_age >= 0.2 {
                let prev_pinned = self.pinned.clone();
                let prev_rows = self.rows.clone();
                let (prev_set, prev_h) = (self.pinned_set.clone(), self.pinned_h);
                self.lay_pinned(body_h);
                // (It gives rows back only if it would for a while: from one scene
                // to the next it is short for a moment.)
                let shorter = self.settled && dt > 0.0 && self.pinned_h < prev_h;
                self.shorter = if shorter { self.shorter + dt } else { 0.0 };
                if shorter && self.shorter < 0.4 {
                    self.pinned = prev_pinned.clone();
                    (self.pinned_set, self.pinned_h) = (prev_set, prev_h);
                }
                self.lay_rows();
                if self.settled && (self.pinned != prev_pinned || self.rows != prev_rows) {
                    self.living_layout_age = 0.0;
                }
            }
        } else {
            self.pinned.clear();
            self.pinned_set.clear();
            self.pinned_h = 0;
            if lay {
                self.lay_rows();
            }
        }
        let scroll_h = body_h.saturating_sub(self.pinned_h).max(1);
        self.follow(scroll_h, dt);
    }

    /// Updates each living phrase's active version, visual wrapped lines,
    /// rewrite morph progress, smooth height slide offset, active
    /// `(rewrite ...)` callouts, and active rule edit highlights.
    fn update_phrases(&mut self, avail_cols: usize) {
        let page = &self.page;
        self.active_rewrites.clear();
        if page.phrases.is_empty() {
            self.phrase_state.clear();
            self.phrase_wraps.clear();
            return;
        }
        let bar = self.bar;
        self.phrase_state
            .resize(page.phrases.len(), PhraseState::default());
        self.phrase_wraps.resize(page.phrases.len(), Vec::new());
        let smoothstep = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        // First pass: per-phrase version, wrapped lines, morph progress, row count & slide offset.
        let mut rule_hits: Vec<(usize, Option<u8>, f32, f32)> = Vec::new();
        for (pi, phrase) in page.phrases.iter().enumerate() {
            let mut vi = 0usize;
            for (k, pv) in phrase.versions.iter().enumerate().skip(1) {
                if pv.anim_start <= bar {
                    vi = k;
                } else {
                    break;
                }
            }
            let Some(pv) = phrase.versions.get(vi) else {
                continue;
            };
            let mut wraps = wrap_rows(&pv.rows, avail_cols);
            let morphing = vi > 0 && pv.anim_end > pv.anim_start && bar < pv.anim_end;
            let (morph, fresh, rows, below_dy) = if morphing {
                let t =
                    ((bar - pv.anim_start) / (pv.anim_end - pv.anim_start)).clamp(0.0, 1.0) as f32;
                let prev_i = phrase.before(vi);
                let prev_wraps = phrase
                    .versions
                    .get(prev_i)
                    .map(|v| wrap_rows(&v.rows, avail_cols))
                    .unwrap_or_default();
                let old_h = prev_wraps.len() as u16;
                let new_h = wraps.len() as u16;
                if old_h > new_h {
                    // Keep fading tail rows present until removed tokens finish fading.
                    for extra in prev_wraps.into_iter().skip(usize::from(new_h)) {
                        wraps.push(extra);
                    }
                }
                let (rows, below_dy) = if new_h > old_h {
                    // Open vertical room FIRST (0.0..0.42) before new lines type in (0.42..0.96)
                    // so growing text never collides with lines below.
                    let slide_t = smoothstep(t / 0.42);
                    (new_h, -(1.0 - slide_t) * f32::from(new_h - old_h) * 88.0)
                } else if new_h < old_h {
                    // Let removed lines fade out first (0.0..0.38), then glide lines below up.
                    let slide_t = smoothstep((t - 0.40) / 0.52);
                    (old_h, -slide_t * f32::from(old_h - new_h) * 88.0)
                } else {
                    (new_h, 0.0)
                };
                (Some(t), 0.0, rows, below_dy)
            } else {
                let fresh = if vi > 0 {
                    (1.0 - ((bar - pv.from).max(0.0) / 0.6) as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (None, fresh, wraps.len() as u16, 0.0)
            };
            if let Some(w_slot) = self.phrase_wraps.get_mut(pi) {
                *w_slot = wraps;
            }
            if let Some(slot) = self.phrase_state.get_mut(pi) {
                *slot = PhraseState {
                    ver: vi,
                    morph,
                    fresh,
                    rows,
                    below_dy,
                    active_rule_edit: None,
                };
            }
            if vi > 0 && (morphing || (bar >= pv.anim_start && bar < pv.from + 0.35)) {
                let strength = match morph {
                    Some(t) => 0.55 + 0.45 * (std::f32::consts::PI * t).sin(),
                    None => (1.0 - ((bar - pv.from).max(0.0) / 0.35) as f32).clamp(0.0, 1.0),
                };
                if let Some(site) = pv.by_site {
                    self.active_rewrites.push(ActiveRewrite {
                        site,
                        ink: phrase.ink,
                        strength,
                    });
                }
                if let Some(rule_p) = pv.uses_rule {
                    let progress = morph.unwrap_or(1.0);
                    rule_hits.push((rule_p as usize, phrase.ink, progress, strength));
                }
            }
        }
        // Second pass: light the active edit inside any rule phrase currently running.
        for (rule_p, who_ink, progress, strength) in rule_hits {
            let Some(phrase) = page.phrases.get(rule_p) else {
                continue;
            };
            let Some(st) = self.phrase_state.get_mut(rule_p) else {
                continue;
            };
            let n_edits = phrase
                .versions
                .get(st.ver)
                .map_or(0, |v| v.rule_edits.len());
            if n_edits == 0 {
                continue;
            }
            let idx = ((progress * n_edits as f32).floor() as usize).min(n_edits - 1);
            let replace = st
                .active_rule_edit
                .is_none_or(|(_, _, prev_s)| strength > prev_s);
            if replace {
                st.active_rule_edit = Some((idx, who_ink, strength));
            }
        }
    }

    /// Lays out the fixed top phrase block on a living page: pins only phrases
    /// sounding in this scene or being rewritten in it (plus any rule). When
    /// vertical room is tight, prioritizes: tune first, then edited last, then
    /// drums, then low end.
    fn lay_pinned(&mut self, body_h: u16) {
        let page = &self.page;
        let bar = self.bar;
        self.pinned.clear();
        self.pinned_set.clear();
        self.pinned_set.resize(page.phrases.len(), false);
        if page.phrases.is_empty() || body_h < 6 {
            self.pinned_h = 0;
            return;
        }
        let max_pin_h = ((usize::from(body_h) * 60) / 100)
            .max(4)
            .min(usize::from(body_h).saturating_sub(5));
        let budget = max_pin_h.saturating_sub(1); // reserve 1 row for `Row::Rule`
        if budget == 0 {
            self.pinned_h = 0;
            return;
        }
        let (sec_from, sec_to) = page
            .sections
            .iter()
            .find(|s| (s.from..s.to).contains(&bar))
            .or_else(|| {
                page.sections
                    .iter()
                    .rev()
                    .find(|s| s.from <= bar)
                    .or_else(|| page.sections.first())
            })
            .map_or((bar - 4.0, bar + 4.0), |s| (s.from, s.to));
        let all_pinned: Vec<usize> = page
            .phrases
            .iter()
            .enumerate()
            .filter(|(pi, p)| p.pinned && self.phrase_state.get(*pi).is_some_and(|st| st.rows > 0))
            .map(|(pi, _)| pi)
            .collect();
        let active_in_scene = |pi: usize| -> bool {
            let Some(p) = page.phrases.get(pi) else {
                return false;
            };
            let Some(st) = self.phrase_state.get(pi).copied() else {
                return false;
            };
            if p.is_rule || st.morph.is_some() {
                return true;
            }
            p.versions.get(st.ver).is_some_and(|v| {
                (st.ver > 0 && v.from >= sec_from - 0.1 && v.from <= sec_to + 0.1)
                    || v.lits
                        .iter()
                        .any(|l| l.from < sec_to + 0.05 && l.to > sec_from - 0.05)
            }) || p
                .versions
                .get(st.ver + 1)
                .is_some_and(|nv| nv.anim_start <= bar + 1.0 && nv.from <= sec_to + 0.5)
        };
        let mut candidates: Vec<usize> = all_pinned
            .iter()
            .copied()
            .filter(|&pi| active_in_scene(pi))
            .collect();
        if candidates
            .iter()
            .all(|&pi| page.phrases.get(pi).is_some_and(|p| p.is_rule))
        {
            candidates = all_pinned;
        }
        let total_rows: usize = candidates
            .iter()
            .map(|&pi| {
                self.phrase_state
                    .get(pi)
                    .map_or(0, |st| usize::from(st.rows))
            })
            .sum();
        let chosen: Vec<(usize, u16)> = if total_rows <= budget {
            candidates
                .into_iter()
                .map(|pi| {
                    let h = self.phrase_state.get(pi).map_or(0, |st| st.rows);
                    (pi, h)
                })
                .collect()
        } else {
            // 1. Reserve any rule phrase (capped cleanly) when budget allows room for both rule and tune.
            let mut picked: Vec<(usize, u16)> = Vec::new();
            let mut used = 0usize;
            let mut rest: Vec<usize> = Vec::new();
            let rule_cap_max = (budget / 3).max(1);
            for pi in candidates {
                let is_rule = page.phrases.get(pi).is_some_and(|p| p.is_rule);
                if is_rule && budget >= 4 {
                    let h = self
                        .phrase_state
                        .get(pi)
                        .map_or(0, |st| usize::from(st.rows));
                    let cap = h.min(rule_cap_max).min(budget.saturating_sub(used));
                    if cap > 0 {
                        picked.push((pi, cap as u16));
                        used += cap;
                    }
                } else {
                    rest.push(pi);
                }
            }
            // 2. Priority when room is tight: tune first, then edited last, then drums, then low end.
            let rank = |pi: usize| -> (u8, u8, i64, usize) {
                let st = self.phrase_state.get(pi).copied().unwrap_or_default();
                let Some(p) = page.phrases.get(pi) else {
                    return (0, 0, 0, 0);
                };
                let pv = p.versions.get(st.ver);
                let edited_at = if st.morph.is_some() {
                    i64::MAX
                } else if st.ver > 0 {
                    pv.map_or(0, |v| (v.from * 1000.0) as i64)
                } else {
                    -1
                };
                let edited_this_scene = st.morph.is_some()
                    || (st.ver > 0 && pv.is_some_and(|v| v.from >= sec_from - 0.1));
                let tier = if p.role == PhraseRole::Tune {
                    5
                } else if edited_this_scene {
                    4
                } else if p.role == PhraseRole::Drums {
                    3
                } else if p.role == PhraseRole::LowEnd {
                    2
                } else {
                    1
                };
                (
                    tier,
                    u8::from(st.morph.is_some()),
                    edited_at,
                    usize::MAX - pi,
                )
            };
            rest.sort_by_key(|&a| std::cmp::Reverse(rank(a)));
            let mut picked_non_rule = false;
            for &pi in &rest {
                let h = self
                    .phrase_state
                    .get(pi)
                    .map_or(0, |st| usize::from(st.rows));
                if used + h <= budget {
                    picked.push((pi, h as u16));
                    used += h;
                    picked_non_rule = true;
                }
            }
            // If even the top non-rule phrase is taller than remaining budget,
            // show its first rows rather than leaving the pinned block empty.
            if !picked_non_rule
                && used < budget
                && let Some(&pi) = rest.first()
            {
                let h = self
                    .phrase_state
                    .get(pi)
                    .map_or(0, |st| usize::from(st.rows));
                let cap = h.min(budget - used);
                if cap > 0 {
                    picked.push((pi, cap as u16));
                }
            }
            picked.sort_by_key(|&(pi, _)| pi);
            picked
        };
        for (pi, cap) in chosen {
            if let Some(flag) = self.pinned_set.get_mut(pi) {
                *flag = true;
            }
            for r in 0..cap {
                if self.pinned.len() >= budget {
                    break;
                }
                self.pinned.push(Row::Phrase(pi as u32, u32::from(r)));
            }
        }
        if !self.pinned.is_empty() {
            self.pinned.push(Row::Rule);
        }
        self.pinned_h = self.pinned.len().min(usize::from(body_h)) as u16;
    }

    /// The rows in order: each line begun to be written (the page grows
    /// as it is written), then what steps wrote under it, as much of each
    /// as is written or not yet folded away.
    fn lay_rows(&mut self) {
        let (page, bar) = (&self.page, self.bar);
        let (shifts, by_line) = if self.unfolded {
            (&page.shifts, &page.shifts_at)
        } else {
            (&page.captions, &page.captions_at)
        };
        self.rows.clear();
        let has_phrases = !page.phrases.is_empty();
        let mut emitted_phrase = if has_phrases {
            vec![false; page.phrases.len()]
        } else {
            Vec::new()
        };
        for (l, line) in page.lines.iter().enumerate() {
            if has_phrases && let Some(&Some(p_idx)) = page.line_phrase.get(l) {
                // (Whose line it is, and who else stands on it.)
                let here = |p: &crate::page::Phrase| {
                    p.page_span
                        .is_some_and(|(a, b)| (a..=b).contains(&(l as u32)))
                };
                let all = page.phrases.iter().enumerate();
                for (k, _) in all.filter(|(k, p)| *k == p_idx as usize || here(p)) {
                    if self.pinned_set.get(k).copied().unwrap_or(false) {
                        continue;
                    }
                    if let Some(emitted) = emitted_phrase.get_mut(k)
                        && !*emitted
                        && bar >= line.laid
                    {
                        *emitted = true;
                        let h = self.phrase_state.get(k).map_or(0, |st| st.rows);
                        for r in 0..h {
                            self.rows.push(Row::Phrase(k as u32, u32::from(r)));
                        }
                    }
                }
                continue;
            }
            if bar < line.laid {
                continue;
            }
            self.rows.push(Row::Line(l as u32));
            if let Some(indices) = by_line.get(l) {
                for &k in indices {
                    let Some(s) = shifts.get(k as usize) else {
                        continue;
                    };
                    for r in 0..shown_rows(s, bar) {
                        self.rows.push(Row::Shift(k, r as u32));
                    }
                }
            }
        }
    }

    /// The row the eye should be on: the start of the busiest expression
    /// sounding at bar `bar` (below the song's own), the one with the most
    /// sounding inside it; of those, the latest begun. And its last row.
    fn focus(&self, bar: f64) -> Option<(usize, usize)> {
        let page = &self.page;
        let in_scroll = |line: u32| -> bool {
            page.line_phrase
                .get(line as usize)
                .and_then(|x| *x)
                .is_none_or(|p| !self.pinned_set.get(p as usize).copied().unwrap_or(false))
        };
        let now = || {
            let begun = page.lits.partition_point(|l| l.from <= bar);
            (page.lits.get(..begun).unwrap_or_default().iter())
                .filter(move |l| bar < l.to && l.depth > 0 && in_scroll(l.start.line))
        };
        let busy = |o: &crate::page::Lit| now().filter(|l| o.holds(l.start)).count();
        let focus = now().max_by(|a, b| {
            (busy(a), a.from)
                .partial_cmp(&(busy(b), b.from))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let row_of_line = |target_line: u32| -> Option<usize> {
            self.rows.iter().position(|r| match *r {
                Row::Line(l) => l == target_line,
                Row::Phrase(p, 0) => page
                    .phrases
                    .get(p as usize)
                    .and_then(|ph| ph.page_span)
                    .is_some_and(|(a, b)| (a..=b).contains(&target_line)),
                _ => false,
            })
        };
        // (To the last row of what stands on its lines.)
        let last = |from: usize, lines: std::ops::RangeInclusive<u32>| {
            let on = |r: &Row| match *r {
                Row::Line(l) => lines.contains(&l),
                Row::Shift(k, _) => {
                    let s = self.shifts().get(k as usize);
                    s.is_some_and(|s| lines.contains(&s.start.line))
                }
                Row::Phrase(..) | Row::Rule => false,
            };
            from + self
                .rows
                .iter()
                .skip(from + 1)
                .take_while(|r| on(r))
                .count()
        };
        let mut scene = focus.and_then(|f| {
            let head = row_of_line(f.start.line)?;
            Some((head, last(head, f.start.line..=f.end.line)))
        });
        let whole = |head: usize| {
            let Some(Row::Phrase(p, _)) = self.rows.get(head) else {
                return (head, head);
            };
            let rest = self.rows.iter().skip(head + 1);
            let same = rest.take_while(|r| matches!(r, Row::Phrase(q, _) if q == p));
            (head, head + same.count())
        };
        // When a section phrase (e.g. `(phrase drop (section ...))`) is
        // actively sounding, or rewritten to sound at once, in the scroll area,
        // keep it in view rather than scrolling away to a bare call site like
        // `(until ... drop)`. (One rewritten for later is not worth a journey.)
        if !page.phrases.is_empty()
            && let Some(sec_row) = self.rows.iter().position(|r| match *r {
                Row::Phrase(p, 0) => page.phrases.get(p as usize).is_some_and(|ph| {
                    let st = self.phrase_state.get(p as usize).copied();
                    let st = st.unwrap_or_default();
                    !ph.pinned
                        && ph.versions.get(st.ver).is_some_and(|v| {
                            let at = match st.morph {
                                Some(_) => v.from.max(bar) + 0.01,
                                None => bar,
                            };
                            v.lits.iter().any(|l| l.from <= at && at < l.to)
                        })
                }),
                _ => false,
            })
        {
            scene = Some(whole(sec_row));
        }
        // (Else a phrase left where it stands in the song, while it sounds.)
        scene.or_else(|| {
            let sounds = |r: &Row| match *r {
                Row::Phrase(p, 0) => self
                    .phrase_heard(p)
                    .is_some_and(|v| v.lits.iter().any(|l| l.from <= bar && bar < l.to)),
                _ => false,
            };
            self.rows.iter().position(sounds).map(whole)
        })
    }

    /// The version of phrase `p` that sounds now: while it is rewritten, the
    /// one before.
    fn phrase_heard(&self, p: u32) -> Option<&crate::page::PhraseVersion> {
        self.phrase_heard_at(p, self.bar)
    }

    /// The version of phrase `p` that sounds at bar `at`, now or soon: while it
    /// is rewritten the one before, until the new one begins.
    fn phrase_heard_at(&self, p: u32, at: f64) -> Option<&crate::page::PhraseVersion> {
        let (phrase, st) = (
            self.page.phrases.get(p as usize)?,
            self.phrase_state.get(p as usize)?,
        );
        let begun = phrase.versions.get(st.ver).is_some_and(|v| v.from <= at);
        let ver = match st.morph {
            Some(_) if !begun => phrase.before(st.ver),
            _ => st.ver,
        };
        phrase.versions.get(ver)
    }

    /// Who is heard between bars `from` and `to`, a bit each: a phrase is lit
    /// through its rests, and a player resting is nobody to look at.
    fn heard(&self, from: f64, to: f64) -> u64 {
        let begun = self.page.beats.partition_point(|b| b.at < to);
        let beats = self.page.beats.get(..begun).unwrap_or_default().iter();
        let on = beats.filter(|b| from < b.at + f64::from(b.len).max(0.125));
        on.fold(0, |who, b| who | bit(Some(b.ink)))
    }

    /// Who is lit in each of `rows` at bar `at`, a bit each: where a
    /// player's innermost expression stands, and what steps wrote for it.
    fn lit_in(&self, rows: &[Row], at: f64) -> Vec<u64> {
        let page = &self.page;
        let mut who = vec![0u64; rows.len()];
        let mut row_of = vec![None; page.lines.len()];
        for (r, row) in rows.iter().enumerate() {
            if let Row::Line(l) = *row
                && let Some(slot) = row_of.get_mut(l as usize)
            {
                *slot = Some(r);
            }
        }
        let on = |l: &&crate::page::Lit| l.from <= at && at < l.to && l.ink.is_some();
        let row_of = |line: u32| row_of.get(line as usize).copied().flatten();
        let begun = page.lits.partition_point(|l| l.from <= at);
        let lits = || {
            let begun = page.lits.get(..begun).unwrap_or_default().iter();
            begun.filter(on).filter(|l| row_of(l.start.line).is_some())
        };
        let deepest = deepest(lits(), page.players.len());
        for l in lits().filter(|l| is_deepest(&deepest, l)) {
            for r in (l.start.line..=l.end.line).filter_map(row_of) {
                if let Some(w) = who.get_mut(r) {
                    *w |= bit(l.ink);
                }
            }
        }
        for (row, w) in rows.iter().zip(&mut who) {
            match *row {
                Row::Shift(k, _) => {
                    if let Some(s) = self.shifts().get(k as usize)
                        && s.from <= at
                        && at < s.to
                    {
                        *w |= bit(s.ink);
                    }
                }
                Row::Phrase(p, vrow) => {
                    let (Some(v), Some(wrap)) =
                        (self.phrase_heard_at(p, at), self.phrase_wrap(p, vrow))
                    else {
                        continue;
                    };
                    let here =
                        |l: &&crate::page::Lit| (l.start.line..=l.end.line).contains(&wrap.src_row);
                    for l in bright(&v.lits, at).filter(here) {
                        *w |= bit(l.ink);
                    }
                }
                Row::Line(_) | Row::Rule => {}
            }
        }
        who
    }

    /// Follows those who sound: sets [`View::aim`] and eases the scroll
    /// toward it, `dt` seconds on (none: at once), in `height` rows.
    ///
    /// Somebody heard is always in sight. Next it keeps to the scene that
    /// plays, its head shown, and there shows as much as can be of what
    /// carries the moment: a tune before a hat, whoever comes in next, a
    /// phrase being rewritten. It looks a little ahead, so that it moves before
    /// they enter, stays while there is nothing more to see elsewhere, and
    /// rests a second between moves, longer before it turns back or goes far,
    /// unless nobody would be seen.
    fn follow(&mut self, height: u16, dt: f32) {
        const SOMEBODY: u32 = 250;
        const SCENE: u32 = 100;
        let page = &self.page;
        let bar_secs = (page.seconds() / page.bars.max(1e-9)).max(1e-3);
        let height = usize::from(height);
        let most = self.rows.len().saturating_sub(height * 3 / 4);
        let jump = !self.settled || dt <= 0.0;
        // What it holds on to stays where it stands on the screen, whatever
        // comes and goes above it, among the pinned rows too.
        let before = self.aim;
        // (If that is gone, up among the pinned rows, whatever else was in
        // sight and still is.)
        let held = self.held.iter().find_map(|(held, under)| {
            let at = self.rows.iter().position(|r| r == held)?;
            Some((at + usize::from(self.pinned_h)).saturating_sub(under + usize::from(self.above)))
        });
        // (More pinned rows cover some of what was in sight.)
        let covered = self.pinned_h > self.above;
        self.above = self.pinned_h;
        let mut aim = held.unwrap_or(before).min(most);
        self.scroll += aim as f64 - before as f64;

        let ahead = self.bar + 0.2 / bar_secs;
        let focus = self.focus(ahead);
        // Who is heard in the third of a second after that, and where they are.
        let moments: Vec<(u64, u64, Vec<u64>)> = [0.0, 0.12, 0.24, 0.36]
            .into_iter()
            .map(|s| {
                let at = ahead + s / bar_secs;
                let pinned = self.lit_in(&self.pinned, at).iter().fold(0, |a, b| a | b);
                (self.heard(at, at), pinned, self.lit_in(&self.rows, at))
            })
            .collect();
        let soon = self.bar + 0.8 / bar_secs;
        let (later, heard) = (self.lit_in(&self.rows, soon), self.heard(ahead, soon));
        let rewritten: Vec<usize> = (self.active_rewrites.iter())
            .filter(|rw| rw.site.within.is_none())
            .filter_map(|rw| {
                let line = Row::Line(rw.site.start.line);
                self.rows.iter().position(|r| *r == line)
            })
            .collect();
        let worth = |who: u64| -> u32 {
            let one = |k: usize| {
                let sings = page.reach.get(k).is_some_and(|(lo, hi)| lo < hi);
                match page.carrier.map(usize::from) == Some(k) {
                    true => 6,
                    false if sings => 3,
                    false => 1,
                }
            };
            let players = 0..page.players.len().min(64);
            players.filter(|k| who >> k & 1 == 1).map(one).sum()
        };
        let seen = |rows: &[u64], at: std::ops::Range<usize>| {
            let shown = rows.get(at.start..rows.len().min(at.end));
            shown.unwrap_or_default().iter().fold(0, |a, b| a | b)
        };
        // In how many of the moments nobody heard is out of sight; none, if
        // nobody is seen in any when somebody is heard.
        let kept = |top: usize| {
            let mut fine = (0, 0, 0);
            for (heard, pinned, rows) in &moments {
                let sees = (pinned | seen(rows, top..top + height)) & heard != 0;
                match (*heard != 0, sees) {
                    (false, _) => fine.0 += 1,
                    (true, true) => fine.1 += 1,
                    (true, false) => fine.2 += 1,
                }
            }
            if fine.1 == 0 && fine.2 > 0 {
                0
            } else {
                fine.0 + fine.1
            }
        };
        // (Within an expression longer than the window any part will do.)
        let in_scene = |top: usize| {
            focus.is_some_and(|(head, last)| {
                (top..top + height).contains(&head)
                    || (last - head >= height && (head..=last).contains(&top))
            })
        };
        let score = |top: usize| -> u32 {
            let shown = |row: &usize| (top..top + height).contains(row);
            let (_, pinned, next) = moments.first().map_or((0, 0, 0), |(h, p, rows)| {
                (*h, *p, seen(rows, top..top + height) & !p)
            });
            let later = seen(&later, top..top + height);
            // (Rather not at the very edge: a scroll gets there last.)
            let inside = moments.first().map_or(0, |(_, _, rows)| {
                seen(rows, top + 2..(top + height).saturating_sub(2))
            });
            kept(top) * SOMEBODY
                + u32::from(in_scene(top)) * SCENE
                + worth(next)
                + worth(next & heard)
                + worth(later & !next & !pinned)
                + u32::from(inside & heard != 0)
                + u32::from(rewritten.iter().any(shown))
        };
        self.rested += dt.max(0.0);
        let pad = if self.pinned_h > 0 { 1 } else { height / 3 };
        let liked = focus
            .map_or(aim, |(head, _)| head.saturating_sub(pad))
            .min(most);
        let here = score(aim);
        // (Nobody sounds in what scrolls: at most a stroke now and then above.)
        let bare = (moments.iter()).all(|(_, _, rows)| seen(rows, aim..aim + height) == 0);
        // (Whoever is heard and in sight still is, there; and it is no journey.)
        let keeps = |top: usize| {
            (moments.first()).is_some_and(|(heard, _, rows)| {
                let sees = |top: usize| seen(rows, top..top + height) & heard;
                top.abs_diff(aim) <= height && sees(aim) & !sees(top) == 0
            })
        };
        let best = (0..=most)
            .map(|top| (score(top), std::cmp::Reverse(top.abs_diff(liked)), top))
            .max();
        // (Not for the last second of a scene, or before a phrase begins to be
        // rewritten, nor while it is: the lines move then, and the next one
        // would call it straight back; and not far off within the scene, which
        // would lose whoever is in sight on the way, unless that is seldom
        // anybody.)
        let edge = ahead + 1.2 / bar_secs;
        let turns = (page.phrases.iter().flat_map(|p| &p.versions))
            .any(|v| self.bar < v.from && v.anim_start <= edge);
        let scene_stays = !turns && focus.map(|f| f.0) == self.focus(edge).map(|f| f.0);
        let worth_it = |top: usize| {
            let far = top.abs_diff(aim) as f32 / height.max(1) as f32;
            let back = if (top > aim) == self.down { 0.0 } else { 0.8 };
            scene_stays
                && (far <= 1.0 || !in_scene(aim) || here < 3 * SOMEBODY)
                && self.rested >= 1.0 + back + far.min(4.0)
        };
        if TRACE.with(|t| t.get()) {
            let looks: Vec<String> = moments.iter().map(|(h, p, rows)| format!("{h:b}/{p:b}/{:b}", seen(rows, aim..aim + height))).collect();
            let now_r = self.lit_in(&self.rows, self.bar);
            println!("TURN FRAME bar {:.3} heard {:b} | aim {aim} scroll {:.1} height {height} pins {} rows {} | here {here} best {best:?} covered {covered} bare {bare} keeps {} turns {turns} rested {:.2} looks {looks:?} focus {focus:?} where {:?}", self.bar, self.heard(self.bar, self.bar), self.scroll, self.pinned_h, self.rows.len(), best.is_some_and(|b| keeps(b.2)), self.rested, now_r.iter().enumerate().filter(|x| *x.1 != 0).map(|(k, w)| format!("{k}:{w:b}")).collect::<Vec<_>>());
        }
        if let Some((there, _, top)) = best
            && (!self.settled || there > here)
            && (jump
                || worth_it(top)
                || here < SOMEBODY && there >= SOMEBODY
                || covered && here < 4 * SOMEBODY && there >= 4 * SOMEBODY
                || (bare || keeps(top)) && here < 3 * SOMEBODY && there >= 4 * SOMEBODY)
        {
            self.down = top > aim;
            self.rested = 0.0;
            aim = top;
        }
        self.aim = aim;
        // The scene's head, if it is in sight, else the first row that stays;
        // and after it the others.
        let shown = aim..self.rows.len().min(aim + height);
        let head = focus.map(|(head, _)| head);
        let head = head.filter(|h| shown.contains(h));
        self.held.clear();
        for at in head.into_iter().chain(shown) {
            if let Some(row) = self.rows.get(at)
                && (Some(at) == head || !matches!(row, Row::Shift(..)))
            {
                self.held.push((*row, at - aim));
            }
        }
        if jump {
            self.scroll = aim as f64;
            self.settled = true;
        } else {
            // (Eased, faster from far away, and the last rows at a steady pace.)
            let (dt, left) = (f64::from(dt), aim as f64 - self.scroll);
            let pace = 8.0 + 4.0 * left.abs() / height.max(1) as f64;
            let step = left.abs() * (1.0 - (-dt * pace).exp()) + 8.0 * dt;
            self.scroll =
                (self.scroll + left.signum() * step.min(left.abs())).clamp(0.0, most as f64);
        }
    }

    /// How brightly each character is lit now: every expression sounding
    /// (or fading), the deepest of them brightest.
    fn light(&mut self) {
        let (page, bar) = (&self.page, self.bar);
        self.glow.resize(page.lines.len(), Vec::new());
        for (g, line) in self.glow.iter_mut().zip(&page.lines) {
            g.clear();
            g.resize(line.chars.len(), Glow::default());
        }
        self.active_lits.clear();
        let started = page.lits.partition_point(|l| l.from <= bar);
        let mut lo = u16::MAX;
        let mut hi = 0u16;
        // (A living phrase is lit by itself: `light_phrases`.)
        let in_line = |l: &crate::page::Lit| {
            let phrase = page.line_phrase.get(l.start.line as usize);
            phrase.copied().flatten().is_none()
        };
        for (i, lit) in page
            .lits
            .get(..started)
            .unwrap_or_default()
            .iter()
            .enumerate()
        {
            if bar < lit.to + FADE {
                self.active_lits.push(i);
                if bar < lit.to && in_line(lit) {
                    lo = lo.min(lit.depth);
                    hi = hi.max(lit.depth);
                }
            }
        }
        // Whoever sounds is lit, however shallow its part beside the others'.
        let active = self.active_lits.iter().filter_map(|&i| page.lits.get(i));
        let deepest = deepest(
            active.filter(|l| bar < l.to && in_line(l)),
            page.players.len(),
        );
        for &i in &self.active_lits {
            let Some(lit) = page.lits.get(i) else {
                continue;
            };
            let floor = if in_line(lit) && is_deepest(&deepest, lit) {
                0.45
            } else {
                0.0
            };
            let fade = if bar < lit.to {
                1.0
            } else {
                1.0 - (bar - lit.to) / FADE
            };
            let rel = match hi > lo {
                true => f64::from(lit.depth.saturating_sub(lo)) / f64::from(hi - lo),
                false => 1.0,
            };
            if rel <= 0.0 && hi > lo && floor <= 0.0 {
                continue;
            }
            let heat = (rel.min(1.0).powf(0.8).max(floor) * fade) as f32;
            for l in lit.start.line..=lit.end.line {
                let Some(g) = self.glow.get_mut(l as usize) else {
                    continue;
                };
                let a = if l == lit.start.line {
                    lit.start.col as usize
                } else {
                    0
                };
                let b = if l == lit.end.line {
                    lit.end.col as usize + 1
                } else {
                    g.len()
                };
                for cell in g.iter_mut().take(b).skip(a) {
                    let deeper = lit.depth > cell.depth;
                    if deeper || (lit.depth == cell.depth && heat > cell.heat) {
                        *cell = Glow {
                            heat,
                            depth: lit.depth,
                            ink: lit.ink,
                            leaf: false,
                        };
                    }
                }
            }
        }
        // Highlight active `(rewrite ...)` lines standing on the page.
        for rw in &self.active_rewrites {
            if rw.site.within.is_some() {
                continue;
            }
            let (start, end, ink, strength) = (rw.site.start, rw.site.end, rw.ink, rw.strength);
            for l in start.line..=end.line {
                let Some(g) = self.glow.get_mut(l as usize) else {
                    continue;
                };
                let a = if l == start.line {
                    start.col as usize
                } else {
                    0
                };
                let b = if l == end.line {
                    end.col as usize + 1
                } else {
                    g.len()
                };
                for cell in g.iter_mut().take(b).skip(a) {
                    if strength >= cell.heat {
                        *cell = Glow {
                            heat: strength,
                            depth: u16::MAX,
                            ink,
                            leaf: true,
                        };
                    }
                }
            }
        }
        self.light_phrases();
        self.light_letters();
    }

    /// Lights every living phrase's active version in its own depth space so
    /// every sounding note of a tune, active rule edit, and nested `(rewrite ...)`
    /// reaches full brightness.
    fn light_phrases(&mut self) {
        let (page, bar) = (&self.page, self.bar);
        self.phrase_lit.clear();
        if page.phrases.is_empty() {
            self.phrase_glow.clear();
            return;
        }
        self.phrase_glow.resize(page.phrases.len(), Vec::new());
        for (pi, phrase) in page.phrases.iter().enumerate() {
            let st = self.phrase_state.get(pi).copied().unwrap_or_default();
            let Some(pv) = phrase.versions.get(st.ver) else {
                continue;
            };
            // While it is rewritten the version before still sounds: that one
            // stays lit, in its own places, until the new one does.
            let before = st.morph.and_then(|_| {
                let before = phrase.versions.get(phrase.before(st.ver));
                before.filter(|v| !v.lits.is_empty())
            });
            let rewritten = before.is_some();
            let heard = before.unwrap_or(pv);
            let Some(pg) = self.phrase_glow.get_mut(pi) else {
                continue;
            };
            pg.resize(heard.rows.len(), Vec::new());
            for (g_row, chars) in pg.iter_mut().zip(&heard.rows) {
                g_row.clear();
                g_row.resize(chars.len(), Glow::default());
            }
            // Active lits for this version (sorted by `from`).
            let started = heard.lits.partition_point(|l| l.from <= bar);
            let mut active = Vec::new();
            let mut lo = u16::MAX;
            let mut hi = 0u16;
            for lit in heard.lits.get(..started).unwrap_or_default() {
                if bar < lit.to + FADE {
                    active.push(lit);
                    if bar < lit.to {
                        lo = lo.min(lit.depth);
                        hi = hi.max(lit.depth);
                    }
                }
            }
            for lit in &active {
                let fade = if bar < lit.to {
                    1.0
                } else {
                    1.0 - (bar - lit.to) / FADE
                };
                // True leaf: no nested expression inside `lit` in this version.
                // Prevents container `(tune ...)` / `(seq ...)` from flashing
                // with a leaf highlight during rests.
                let is_leaf = !heard
                    .lits
                    .iter()
                    .any(|o| o.depth > lit.depth && lit.holds(o.start));
                let rel = if is_leaf {
                    1.0
                } else if hi > lo {
                    let r = f64::from(lit.depth.saturating_sub(lo)) / f64::from(hi - lo);
                    0.12 + 0.20 * r
                } else {
                    0.22
                };
                let heat = (rel * fade) as f32;
                for l in lit.start.line..=lit.end.line {
                    let Some(g_row) = pg.get_mut(l as usize) else {
                        continue;
                    };
                    let a = if l == lit.start.line {
                        lit.start.col as usize
                    } else {
                        0
                    };
                    let b = if l == lit.end.line {
                        lit.end.col as usize + 1
                    } else {
                        g_row.len()
                    };
                    for cell in g_row.iter_mut().take(b).skip(a) {
                        let deeper = lit.depth > cell.depth;
                        let better_ink = lit.depth == cell.depth
                            && lit.ink.is_some()
                            && cell.ink.is_none()
                            && heat >= cell.heat * 0.9;
                        if deeper || better_ink || (lit.depth == cell.depth && heat > cell.heat) {
                            *cell = Glow {
                                heat,
                                depth: lit.depth,
                                ink: lit.ink.or(cell.ink),
                                leaf: is_leaf,
                            };
                        }
                    }
                }
                // Light exact 16th-note step cells in grids and pulses.
                if bar < lit.to && !rewritten {
                    let first = pv.steps.partition_point(|s| s.open < lit.start);
                    for steps in pv.steps.get(first..).unwrap_or_default() {
                        if steps.open > lit.end {
                            break;
                        }
                        if Some(lit.depth) != steps.depth {
                            continue;
                        }
                        let sixteenths = page.step_at(steps.cells.len(), bar - lit.from);
                        if let Some(at) = steps.at(sixteenths) {
                            self.phrase_lit
                                .push((pi as u32, at, lit.ink.or(phrase.ink)));
                        }
                    }
                }
            }
            if rewritten {
                continue;
            }
            // Light the active edit inside a rule phrase when it is rewriting something.
            if let Some((edit_idx, who_ink, strength)) = st.active_rule_edit
                && let Some(&(start, end)) = pv.rule_edits.get(edit_idx)
            {
                for l in start.line..=end.line {
                    let Some(g_row) = pg.get_mut(l as usize) else {
                        continue;
                    };
                    let a = if l == start.line {
                        start.col as usize
                    } else {
                        0
                    };
                    let b = if l == end.line {
                        end.col as usize + 1
                    } else {
                        g_row.len()
                    };
                    for cell in g_row.iter_mut().take(b).skip(a) {
                        *cell = Glow {
                            heat: strength,
                            depth: u16::MAX,
                            ink: who_ink,
                            leaf: true,
                        };
                    }
                }
            }
            // Light any nested `(rewrite ...)` line inside this version (`within == Some((pi, st.ver))`).
            for rw in &self.active_rewrites {
                if rw.site.within != Some((pi as u32, st.ver as u32)) {
                    continue;
                }
                let (start, end, who_ink, strength) =
                    (rw.site.start, rw.site.end, rw.ink, rw.strength);
                for l in start.line..=end.line {
                    let Some(g_row) = pg.get_mut(l as usize) else {
                        continue;
                    };
                    let a = if l == start.line {
                        start.col as usize
                    } else {
                        0
                    };
                    let b = if l == end.line {
                        end.col as usize + 1
                    } else {
                        g_row.len()
                    };
                    for cell in g_row.iter_mut().take(b).skip(a) {
                        if strength >= cell.heat {
                            *cell = Glow {
                                heat: strength,
                                depth: u16::MAX,
                                ink: who_ink,
                                leaf: true,
                            };
                        }
                    }
                }
            }
        }
        self.phrase_lit.sort_by_key(|&(pi, pos, _)| (pi, pos));
        self.phrase_lit.dedup_by_key(|&mut (pi, pos, _)| (pi, pos));
    }

    /// Each string's letter played now: the sixteenth since the
    /// expression that plays it began (the deepest around it).
    fn light_letters(&mut self) {
        let (page, bar) = (&self.page, self.bar);
        self.lit.clear();
        // `page.steps` is in document order (`open: Pos`), so each active lit
        // only checks the narrow slice of steps inside `lit.start..=lit.end`.
        for &i in &self.active_lits {
            let Some(lit) = page.lits.get(i) else {
                continue;
            };
            if bar >= lit.to {
                continue;
            }
            let first = page.steps.partition_point(|s| s.open < lit.start);
            for steps in page.steps.get(first..).unwrap_or_default() {
                if steps.open > lit.end {
                    break;
                }
                if Some(lit.depth) != steps.depth {
                    continue;
                }
                let sixteenths = page.step_at(steps.cells.len(), bar - lit.from);
                if let Some(at) = steps.at(sixteenths) {
                    self.lit.push((at, 0, lit.ink));
                }
            }
        }
        // Only unfolded shifts hold step strings; captions never do.
        if self.unfolded {
            for &k in &page.step_shifts {
                let Some(s) = page.shifts.get(k as usize) else {
                    continue;
                };
                if !(s.from <= bar && bar < s.to) {
                    continue;
                }
                for steps in &s.steps {
                    let sixteenths = page.step_at(steps.cells.len(), bar - s.from);
                    if let Some(at) = steps.at(sixteenths) {
                        let line = page.lines.len() as u32 + 1000 * k + at.line;
                        self.lit.push((Pos { line, col: at.col }, 0, s.ink));
                    }
                }
            }
        }
        self.lit.sort_by_key(|(p, ..)| *p);
        self.lit.dedup_by_key(|(p, ..)| *p);
    }

    pub fn event(&mut self, event: &Event) {
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                self.key(key.code, key.kind == KeyEventKind::Repeat);
            }
            Event::Mouse(m) => self.mouse(*m),
            _ => {}
        }
    }

    pub fn key(&mut self, code: KeyCode, repeat: bool) {
        let step = |v: &View, by: f32| Ask::Volume((v.volume + by).clamp(0.0, 1.0));
        match code {
            KeyCode::Char('-' | '_') | KeyCode::Down => {
                let a = step(self, -0.05);
                self.asked.push(a);
            }
            KeyCode::Char('=' | '+') | KeyCode::Up => {
                let a = step(self, 0.05);
                self.asked.push(a);
            }
            _ if repeat => {}
            KeyCode::Char('n' | 'N') => self.asked.push(Ask::Next),
            KeyCode::Char(' ') => self.asked.push(Ask::Toggle),
            KeyCode::Char('c' | 'C') => self.unfolded = !self.unfolded,
            KeyCode::Char('g' | 'G') => self.pick(self.selection.next()),
            KeyCode::Char(c @ '0'..='9') => {
                let k = c as usize - '0' as usize;
                if let Some(s) = Selection::all().nth(k) {
                    self.pick(s);
                }
            }
            KeyCode::Esc => self.closed = true,
            _ => {}
        }
    }

    fn pick(&mut self, s: Selection) {
        self.selection = s;
        self.asked.push(Ask::Genre(s));
    }

    fn mouse(&mut self, m: MouseEvent) {
        if m.kind != MouseEventKind::Down(MouseButton::Left) {
            return;
        }
        let at = (m.column, m.row).into();
        let hit = self.hits.iter().find(|(r, _)| r.contains(at)).map(|h| h.1);
        match hit {
            Some(Act::Next) => self.asked.push(Ask::Next),
            Some(Act::Toggle) => self.asked.push(Ask::Toggle),
            Some(Act::Unfold) => self.unfolded = !self.unfolded,
            Some(Act::Pick(s)) => self.pick(s),
            None => {}
        }
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        let stations: Vec<Selection> = Selection::all().collect();
        self.draw_with_stations(frame, &stations);
    }

    /// Draw the screen with an explicit station list (used by tests to verify
    /// narrow layouts with 7+ genres without altering the global genre list).
    pub(crate) fn draw_with_stations(&mut self, frame: &mut Frame, stations: &[Selection]) {
        let area = frame.area();
        self.hits.clear();
        self.form_rect = Rect::default();
        self.meters_rect = Rect::default();
        let buf = frame.buffer_mut();
        for cell in buf.content.iter_mut() {
            // (No ground of its own: the paper is under it all, and a
            // letter off its place is not covered by its neighbour's.)
            cell.reset();
        }
        if area.width < 20 || area.height < 6 {
            return;
        }
        let foot_h = foot_rows(stations, self.playing, self.volume, area.width)
            .min(area.height.saturating_sub(3).max(1));
        let top_h: u16 = if area.height >= 30 { 3 } else { 2 };
        let bottom_gap: u16 = if area.height > top_h + foot_h + 2 {
            1
        } else {
            0
        };
        let prev_body = self.body;
        self.body = Rect::new(
            area.x,
            area.y + top_h,
            area.width,
            area.height.saturating_sub(top_h + foot_h + bottom_gap),
        );
        if !self.page.phrases.is_empty() && (self.body != prev_body || self.phrase_wraps.is_empty())
        {
            let avail_cols = self.phrase_avail_cols(self.body);
            self.update_phrases(avail_cols);
            self.lay_pinned(self.body.height);
            self.lay_rows();
            if prev_body.width == 0 {
                let scroll_h = self.body.height.saturating_sub(self.pinned_h).max(1);
                self.follow(scroll_h, 0.0);
            }
        }
        self.foot_top = area.bottom().saturating_sub(foot_h);
        self.head(buf, Rect::new(area.x, area.y, area.width, 1));
        self.strip(buf, Rect::new(area.x, area.y + 1, area.width, 1));
        self.push(area);
        crate::draw::page(self, buf, self.body);
        self.foot(
            buf,
            Rect::new(area.x, self.foot_top, area.width, foot_h),
            stations,
        );
    }

    /// How far the cell in column `x` of row `y` is off its place now, in
    /// eighths of a dot.
    pub fn nudge(&self, x: u16, y: u16) -> [i32; 2] {
        let (cells, across) = &self.pushed;
        if x >= *across {
            return [0, 0];
        }
        let at = usize::from(y) * usize::from(*across) + usize::from(x);
        cells.get(at).copied().unwrap_or([0, 0])
    }

    /// The cuts sounding now.
    fn cuts(&self) -> impl Iterator<Item = (usize, &Shift)> {
        let bar = self.bar;
        let on = move |s: &Shift| s.from <= bar && bar < s.to;
        (self.page.captions.iter().enumerate()).filter(move |(_, s)| on(s))
    }

    /// Whether line `l` is that of a tape that is taken away just now.
    pub fn is_dark(&self, l: u32) -> bool {
        self.cuts()
            .any(|(_, s)| s.start.line == l && moving::dark(&said(s)))
    }

    /// Works out how far each letter of the page is off its place now
    /// ([`moving`]): the page alone moves, not what is round it.
    fn push(&mut self, area: Rect) {
        self.places = self.playing_from(area);
        let (cells, _) = std::mem::take(&mut self.pushed);
        let (wave, _) = std::mem::take(&mut self.wave);
        let (cells, wave) = self.pushes(area, cells, wave);
        self.pushed = (cells, area.width);
        self.wave = (wave, area.width);
    }

    /// [`View::places`]: of the lines lit for a player the one with the
    /// deepest expression sounding, the first of those; when expanded step
    /// rows push that line off screen, the first visible sounding expanded
    /// row of that player stands in.
    fn playing_from(&self, area: Rect) -> Vec<Option<Place>> {
        let mut best: Vec<(u16, Option<Place>)> = vec![(0, None); self.page.players.len()];
        let mut shift_place: Vec<Option<Place>> = vec![None; self.page.players.len()];
        let r = self.body;
        let text = crate::draw::margin_at(&self.page, r) + GUTTER;
        let pinned_h = self.pinned_h.min(r.height);
        let pinned_rows = (r.y..r.y + pinned_h).zip(self.pinned.iter());
        let scroll_rows = (r.y + pinned_h..r.bottom()).zip(self.rows.iter().skip(self.top()));
        for (y, row) in pinned_rows.chain(scroll_rows) {
            match *row {
                Row::Line(l) => {
                    let (Some(line), Some(glow)) =
                        (self.page.lines.get(l as usize), self.glow.get(l as usize))
                    else {
                        continue;
                    };
                    let (from, to) = (line.indent as u16, line.shown(self.bar) as u16);
                    for g in glow.iter().filter(|g| g.heat > 0.3) {
                        let slot = g.ink.and_then(|k| best.get_mut(usize::from(k)));
                        if let Some((deep, place)) = slot
                            && (place.is_none() || g.depth > *deep)
                        {
                            let right = (text + to).min(area.right());
                            (*deep, *place) = (g.depth, Some((y, text + from, right)));
                        }
                    }
                }
                Row::Phrase(p, vrow) => {
                    let Some(wl) = self.phrase_wrap(p, vrow) else {
                        continue;
                    };
                    let from = wl.indent;
                    let to = wl.indent + wl.col_end.saturating_sub(wl.col_start);
                    for g in self
                        .phrase_row_glow(p, vrow)
                        .into_iter()
                        .filter(|g| g.heat > 0.3)
                    {
                        let slot = g.ink.and_then(|k| best.get_mut(usize::from(k)));
                        // Prefer the phrase source row where the notes actually stand.
                        if let Some((deep, place)) = slot
                            && (place.is_none() || g.depth >= *deep)
                        {
                            let right = (text + to).min(area.right());
                            (*deep, *place) = (g.depth.max(1), Some((y, text + from, right)));
                        }
                    }
                }
                Row::Shift(k, row_idx) => {
                    let Some(s) = self.shifts().get(k as usize) else {
                        continue;
                    };
                    if !(s.from <= self.bar && self.bar < s.to) {
                        continue;
                    }
                    let Some(ink) = s.ink else { continue };
                    let Some(slot) = shift_place.get_mut(usize::from(ink)) else {
                        continue;
                    };
                    if slot.is_some() {
                        continue;
                    }
                    let long = s.rows.get(row_idx as usize).map_or(0, Vec::len) as u16;
                    let from = (text + s.indent as u16 + 2).min(area.right());
                    let right = (from + long).min(area.right());
                    if right > from {
                        *slot = Some((y, from, right));
                    }
                }
                Row::Rule => {}
            }
        }
        let mut places: Vec<Option<Place>> = best
            .into_iter()
            .zip(shift_place)
            .map(|((_, line_p), shift_p)| line_p.or(shift_p))
            .collect();
        // Those who play the very same line stand on it together: it is lit in
        // the ink of one of them.
        if places.iter().any(Option::is_none) {
            let scrolled: Vec<Row> = (self.rows.iter().skip(self.top()))
                .take(usize::from(r.height - pinned_h))
                .copied()
                .collect();
            for (rows, y) in [(&self.pinned, r.y), (&scrolled, r.y + pinned_h)] {
                for ((who, row), y) in self.lit_in(rows, self.bar).iter().zip(rows).zip(y..) {
                    for (k, place) in places.iter_mut().enumerate().filter(|p| p.1.is_none()) {
                        if u8::try_from(k).is_ok_and(|k| who & bit(Some(k)) != 0) {
                            *place = self
                                .text_of(*row)
                                .map(|(from, to)| (y, text + from, (text + to).min(area.right())));
                        }
                    }
                }
            }
        }
        places
    }

    /// From which column to which the text of `row` stands.
    fn text_of(&self, row: Row) -> Option<(u16, u16)> {
        match row {
            Row::Line(l) => {
                let line = self.page.lines.get(l as usize)?;
                let shown = line.shown(self.bar);
                (shown > 0).then_some((line.indent as u16, shown as u16))
            }
            Row::Phrase(p, vrow) => {
                let wl = self.phrase_wrap(p, vrow)?;
                Some((
                    wl.indent,
                    wl.indent + wl.col_end.saturating_sub(wl.col_start),
                ))
            }
            Row::Shift(..) | Row::Rule => None,
        }
    }

    /// The rows on the screen in `r`, and how far each is off its place (eighths
    /// of a dot): below a phrase that grows or shrinks everything glides along
    /// with it, letters and light alike, a row at the most: the letters are
    /// drawn no further off (`tui::Tui::nudge`).
    fn glides(&self, r: Rect) -> Vec<(u16, Row, f32)> {
        const ROW: f32 = 88.0;
        let pinned_h = self.pinned_h.min(r.height);
        let pinned = (r.y..r.y + pinned_h).zip(self.pinned.iter());
        let rows = self.rows.iter().skip(self.top());
        let mut below = 0.0f32;
        let mut slide: Option<(u32, f32)> = None;
        let mut out = Vec::with_capacity(usize::from(r.height));
        for (y, row) in pinned.chain((r.y + pinned_h..r.bottom()).zip(rows)) {
            // (Once all rows of that phrase are passed.)
            if let Some((p, dy)) = slide
                && !matches!(*row, Row::Phrase(q, _) if q == p)
            {
                below += dy;
                slide = None;
            }
            if let Row::Phrase(p, _) = *row
                && slide.is_none()
                && let Some(st) = self.phrase_state.get(p as usize)
                && st.below_dy.abs() > 0.1
            {
                slide = Some((p, st.below_dy));
            }
            out.push((y, *row, below.clamp(-ROW, ROW)));
        }
        out
    }

    /// Behind the text: a slow-breathing merged percussion glow (never
    /// flashing), small crisp sparks for hits and notes, real-note accents
    /// for non-cut genres (sliding 808 curves, chasing fugue contours,
    /// marching riff markers, held chord breath), and the current cut or
    /// drop written calm and large behind the code.
    pub fn under(&self, px: &dyn Fn(Rect) -> gpu::Rect, paint: &mut gpu::Paint) {
        use compose::vau::Sound;
        let page = &self.page;
        if page.bars <= 0.0 || self.body.height < 4 {
            return;
        }
        let body = px(self.body);
        let scene = if self.pinned_h > 0 && self.body.height > self.pinned_h + 2 {
            px(Rect::new(
                self.body.x,
                self.body.y + self.pinned_h,
                self.body.width,
                self.body.height.saturating_sub(self.pinned_h),
            ))
        } else {
            body
        };
        let cell = px(Rect::new(self.body.x, self.body.y, 1, 1));
        let now = moving::Now::new(page, self.bar);
        let bar_secs = now.bar_secs();
        let ink_of = |k: u8| gpu::rgb(ink::player(Some(k)));
        let place = |k: u8| self.places.get(usize::from(k)).copied().flatten();
        let glides = self.glides(self.body);
        // (Within the page, as the letters are kept.)
        let slid = |y: u16| {
            let dy = glides.iter().find(|g| g.0 == y).map_or(0.0, |g| g.2);
            let up = f32::from(y.saturating_sub(self.body.y));
            let down = f32::from(self.body.bottom().saturating_sub(1 + y));
            cell.h * (dy / 88.0).clamp(-up, down)
        };
        let row_y = |y: u16| px(Rect::new(self.body.x, y, 1, 1)).y + slid(y);
        let line = |(y, from, to): Place| {
            let r = px(Rect::new(from, y, to.saturating_sub(from).max(1), 1));
            gpu::Rect::new(r.x, r.y + slid(y), r.w, r.h)
        };
        paint.push_clip(body);

        // 1. Quiet per-player line glow driven by real audio peak levels.
        for (k, p) in self.places.iter().enumerate() {
            let (Some(place), Some(level)) = (p, self.player_levels.get(k)) else {
                continue;
            };
            let r = line(*place);
            let c = gpu::rgb(ink::player(u8::try_from(k).ok()));
            let lit = c.with_alpha(0.14 * level.clamp(0.0, 1.0).sqrt());
            let none = c.with_alpha(0.0);
            paint.rect_grad(gpu::Rect::new(r.x, r.y, r.w, r.h), [lit, none, none, lit]);
        }

        // 1b. Subtle left accent bar and faint text-column wash behind any
        //     living phrase actively rewriting itself, gliding with its rows.
        if !page.phrases.is_empty() {
            let text_col = crate::draw::margin_at(page, self.body) + GUTTER;
            let text_w = self.body.right().saturating_sub(text_col).max(1);
            let mut active_p: Option<(u32, u16, u16, f32)> = None;
            let flush = |span: Option<(u32, u16, u16, f32)>, paint: &mut gpu::Paint| {
                let Some((p, y0, y1, dy_eighths)) = span else {
                    return;
                };
                let Some(st) = self.phrase_state.get(p as usize) else {
                    return;
                };
                let Some(t) = st.morph else { return };
                let s = (std::f32::consts::PI * t).sin();
                if s <= 0.02 {
                    return;
                }
                let ink = page
                    .phrases
                    .get(p as usize)
                    .and_then(|ph| ph.ink)
                    .map_or(ink::ALERT, |k| ink::player(Some(k)));
                let raw = px(Rect::new(text_col, y0, text_w, y1 - y0 + 1));
                let dy_px = cell.h * (dy_eighths / 88.0);
                let r = gpu::Rect::new(raw.x, raw.y + dy_px, raw.w, raw.h);
                let c = gpu::rgb(ink);
                // Crisp 3px accent bar in the gutter beside the morphing phrase.
                let bar_w = (cell.w * 0.25).clamp(2.0, 4.0);
                paint.rect(
                    gpu::Rect::new((r.x - bar_w * 2.0).max(body.x), r.y, bar_w, r.h),
                    c.with_alpha(0.55 * s),
                );
                // Very gentle rightward-fading wash across the text column only.
                let a = 0.036 * s;
                paint.rect_grad(
                    r,
                    [
                        c.with_alpha(a),
                        c.with_alpha(0.0),
                        c.with_alpha(0.0),
                        c.with_alpha(a),
                    ],
                );
            };
            for &(y, row, below) in &glides {
                match row {
                    Row::Phrase(p, _)
                        if self
                            .phrase_state
                            .get(p as usize)
                            .is_some_and(|s| s.morph.is_some()) =>
                    {
                        match active_p {
                            Some((ap, y0, _, dy)) if ap == p => {
                                active_p = Some((ap, y0, y, dy));
                            }
                            prev => {
                                flush(prev, paint);
                                active_p = Some((p, y, y, below));
                            }
                        }
                    }
                    _ => {
                        flush(active_p.take(), paint);
                    }
                }
            }
            flush(active_p, paint);
        }

        // 2. Slow, merged percussion swell: smooth C^1 attack and slow decay
        //    over a 2.4s lookback so rapid 200+ bpm hits merge into a warm
        //    steady glow instead of strobing the screen. On living pages, keep
        //    it clipped to the scene below the pinned source block.
        paint.push_clip(scene);
        const SWELL_WIN: f64 = 2.4;
        let sw_first = page
            .beats
            .partition_point(|b| b.at < self.bar - SWELL_WIN / bar_secs);
        let sw_last = page.beats.partition_point(|b| b.at <= self.bar);
        let mut inv = 1.0f32;
        let mut w_sum = 0.0f32;
        let mut y_acc = 0.0f32;
        let mut rgb_acc = [0.0f32; 3];
        for b in page.beats.get(sw_first..sw_last).unwrap_or_default() {
            let weight = match b.what {
                Sound::Kick => 0.65,
                Sound::Snare => 0.24,
                _ => continue,
            };
            let age = ((self.bar - b.at) * bar_secs).max(0.0) as f32;
            // C^1 smooth kernel: zero value & slope at age=0, peaks ~1.0 at 0.36s, slow decay.
            let rise = 1.0 - (-age / 0.18).exp();
            let k = (2.65 * rise * rise * (-age / 0.65).exp()).clamp(0.0, 1.0);
            let contrib = (weight * k).clamp(0.0, 0.95);
            if contrib < 0.002 {
                continue;
            }
            inv *= 1.0 - contrib;
            let by = place(b.ink).map_or(body.y + body.h * 0.5, |p| row_y(p.0));
            let enc = ink_of(b.ink).encoded();
            y_acc += by * contrib;
            rgb_acc[0] += enc[0] * contrib;
            rgb_acc[1] += enc[1] * contrib;
            rgb_acc[2] += enc[2] * contrib;
            w_sum += contrib;
        }
        let swell = (1.0 - inv).clamp(0.0, 1.0);
        if swell > 0.01 && w_sum > 0.0 {
            let mid = (y_acc / w_sum) + cell.h * 0.5;
            let r = ((rgb_acc[0] / w_sum).clamp(0.0, 1.0) * 255.0).round() as u32;
            let g = ((rgb_acc[1] / w_sum).clamp(0.0, 1.0) * 255.0).round() as u32;
            let b = ((rgb_acc[2] / w_sum).clamp(0.0, 1.0) * 255.0).round() as u32;
            let c = gpu::rgb((r << 16) | (g << 8) | b);
            let h = cell.h * (2.0 + 2.2 * swell);
            let lit = c.with_alpha(0.095 * swell);
            let none = c.with_alpha(0.0);
            paint.rect_grad(
                gpu::Rect::new(scene.x, mid - h, scene.w, h),
                [none, none, lit, lit],
            );
            paint.rect_grad(
                gpu::Rect::new(scene.x, mid, scene.w, h),
                [lit, lit, none, none],
            );
        }

        // 3. Crisp small sparks for hits and notes (tiny area: punchy, zero flashing;
        //    clipped to `scene` so sparks and underlines never bleed across pinned rows).
        let mut spark_budget = 64usize;
        for (b, age) in now.felt() {
            if spark_budget == 0 {
                break;
            }
            let own = place(b.ink);
            let c = ink_of(b.ink);
            let y = own.map_or(body.y + body.h * 0.5, |p| row_y(p.0));
            match b.what {
                Sound::Kick => {
                    if age > 0.30 {
                        continue;
                    }
                    let Some((own_y, from, to)) = own else {
                        continue;
                    };
                    // Never draw kick underline sparks across tightly stacked pinned source rows.
                    if self.pinned_h > 0 && own_y < self.body.y + self.pinned_h {
                        continue;
                    }
                    let r = px(Rect::new(
                        from,
                        self.body.y,
                        to.saturating_sub(from).max(1),
                        1,
                    ));
                    let x = r.x + r.w * b.at.rem_euclid(1.0) as f32;
                    let w = (cell.w * (3.5 - 5.0 * age)).max(cell.w * 0.8);
                    let a = 0.60 * (-8.0 * age).exp();
                    paint.rect(
                        gpu::Rect::new((x - w * 0.5).max(r.x), y + cell.h * 0.85, w, 2.5),
                        c.with_alpha(a),
                    );
                    spark_budget = spark_budget.saturating_sub(1);
                }
                Sound::Snare => {
                    if age > 0.45 {
                        continue;
                    }
                    let away = moving::RUNS * age * cell.h;
                    let a = 0.55 * (-6.0 * age).exp();
                    let span = own.map_or((body.x + body.w * 0.15, body.w * 0.7), |(_, f, t)| {
                        let r = px(Rect::new(f, self.body.y, t.saturating_sub(f).max(1), 1));
                        (r.x, r.w.max(cell.w * 8.0))
                    });
                    let dash_w = (cell.w * 2.4).min(span.1 * 0.18).max(4.0);
                    for i in 0..4u32 {
                        let frac = (i as f32 + 0.5) / 4.0;
                        let sx = span.0 + span.1 * frac - dash_w * 0.5;
                        for sy in [y - away, y + cell.h + away] {
                            paint.rect(gpu::Rect::new(sx, sy, dash_w, 2.0), c.with_alpha(a));
                        }
                    }
                    spark_budget = spark_budget.saturating_sub(1);
                }
                Sound::Drum => {}
                Sound::Note(pitch) => {
                    let Some((_, from, to)) = own else { continue };
                    let r = px(Rect::new(
                        from,
                        self.body.y,
                        to.saturating_sub(from).max(1),
                        1,
                    ));
                    let (low, high) =
                        (page.reach.get(usize::from(b.ink)).copied()).unwrap_or((0.0, 0.0));
                    let up = if high > low {
                        (pitch - low) / (high - low)
                    } else {
                        0.5
                    };
                    let cycle = if !page.has_drums { 2.0 } else { 1.0 };
                    let x = r.x + r.w * (b.at.rem_euclid(cycle) / cycle) as f32;
                    let rise = (0.35 + 4.2 * age * (0.5 + up)) * cell.h;
                    let long = cell.w * (2.2 - 1.8 * age).max(0.5);
                    paint.rect(
                        gpu::Rect::new(x, y - rise, long, (cell.h * 0.15).max(2.0)),
                        c.with_alpha(0.75 * (-3.2 * age).exp()),
                    );
                    spark_budget = spark_budget.saturating_sub(1);
                }
            }
        }

        // 4. Real-note accents for genres without tape cuts (small area, smooth, zero flashing).
        // 4a. Real 808 / guitar slides: smooth segmented pitch-bend curve along the line.
        for s in now.active_slides() {
            let Some(stands) = place(s.ink) else {
                continue;
            };
            let r = line(stands);
            let span = (s.to - s.from).max(1e-6);
            let p = ((self.bar - s.from) / span).clamp(0.0, 1.0) as f32;
            let fade = if self.bar <= s.to {
                (p / 0.15).min(1.0)
            } else {
                let past = ((self.bar - s.to) * bar_secs) as f32;
                (1.0 - past / moving::SLIDE_RELEASE as f32).clamp(0.0, 1.0)
            };
            if fade <= 0.02 {
                continue;
            }
            let c = ink_of(s.ink).with_alpha(0.48 * fade);
            let norm = (s.semis / 12.0).clamp(-1.0, 1.0);
            let segs = 10usize;
            let seg_w = (r.w / segs as f32).max(2.0);
            for i in 0..segs {
                let x = (i as f32 + 0.5) / segs as f32;
                let edge = ((x - p + 0.25) / 0.5).clamp(0.0, 1.0);
                let s_curve = edge * edge * (3.0 - 2.0 * edge);
                let dy = -norm * cell.h * 0.85 * (0.25 + 0.75 * p) * s_curve;
                paint.rect(
                    gpu::Rect::new(
                        r.x + i as f32 * seg_w,
                        r.y + cell.h * 0.5 + dy,
                        seg_w - 1.0,
                        2.0,
                    ),
                    c,
                );
            }
        }

        // 4b. Polyphonic voice-chasing contour & counterpoint ties (e.g. baroque fugue)
        //     and sustained held-chord breath (e.g. dungeon synth).
        if !page.has_cuts {
            let mut voice_heads: Vec<(f64, u8, f32, f32)> = Vec::new();
            let mut held_drawn = [false; 16];
            for (b, age) in now.melody() {
                let Sound::Note(pitch) = b.what else { continue };
                let Some(stands) = place(b.ink) else {
                    continue;
                };
                let r = line(stands);
                let c = ink_of(b.ink);
                let dur_s = (f64::from(b.len) * bar_secs) as f32;
                // Sustained held chord / drone glow tightly hugging its line.
                if b.len >= 0.45 && age <= dur_s + 0.35 {
                    let slot = usize::from(b.ink);
                    if let Some(done) = held_drawn.get_mut(slot)
                        && !*done
                    {
                        *done = true;
                        let attack = (age / 0.22).min(1.0);
                        let release = if age <= dur_s {
                            1.0
                        } else {
                            (1.0 - (age - dur_s) / 0.35).clamp(0.0, 1.0)
                        };
                        let breath = 0.7 + 0.3 * (age * 1.3).sin();
                        let a = 0.075 * attack * release * breath;
                        let lit = c.with_alpha(a);
                        let none = c.with_alpha(0.0);
                        let h = cell.h * 0.9;
                        paint.rect_grad(
                            gpu::Rect::new(r.x, r.y + cell.h * 0.5 - h, r.w, h),
                            [none, none, lit, lit],
                        );
                        paint.rect_grad(
                            gpu::Rect::new(r.x, r.y + cell.h * 0.5, r.w, h),
                            [lit, lit, none, none],
                        );
                    }
                }
                if !page.has_drums && age <= 1.8 {
                    let (low, high) =
                        (page.reach.get(usize::from(b.ink)).copied()).unwrap_or((0.0, 0.0));
                    let up = if high > low {
                        ((pitch - low) / (high - low)).clamp(0.0, 1.0)
                    } else {
                        0.5
                    };
                    let nx = (b.at.rem_euclid(2.0) / 2.0) as f32;
                    let x = r.x + r.w * nx;
                    let py_off = (0.5 - up) * cell.h * 0.7;
                    let fade = (age / 0.10).min(1.0) * (-1.4 * age).exp();
                    let w = (cell.w * 2.6).min(r.w * 0.25).max(4.0);
                    paint.rect(
                        gpu::Rect::new(x, r.y + cell.h * 0.5 + py_off, w, 2.0),
                        c.with_alpha(0.36 * fade),
                    );
                    if age < 0.85 {
                        voice_heads.push((b.at, b.ink, x, r.y + cell.h * 0.5));
                    }
                } else if page.has_drums && age < 0.32 {
                    // Marching riff step marker under its player's line.
                    let nx = b.at.rem_euclid(1.0) as f32;
                    let x = r.x + r.w * nx;
                    let w = (cell.w * 2.8).min(r.w * 0.22).max(4.0);
                    let fade = (-6.5 * age).exp();
                    paint.rect(
                        gpu::Rect::new(x, r.y + cell.h - 2.0, w, 2.0),
                        c.with_alpha(0.45 * fade),
                    );
                }
            }
            // Counterpoint ties connecting voices that answer each other across lines.
            if voice_heads.len() >= 2 {
                // Keep at most one latest head per voice.
                let mut per_voice: Vec<(f64, u8, f32, f32)> = Vec::new();
                for &(at, ink, x, y) in voice_heads.iter().rev() {
                    if !per_voice.iter().any(|v| v.1 == ink) {
                        per_voice.push((at, ink, x, y));
                    }
                }
                per_voice.sort_by(|a, b| a.0.total_cmp(&b.0));
                for pair in per_voice.windows(2) {
                    if let [(t0, _, x0, y0), (t1, ink1, x1, y1)] = *pair {
                        let gap_s = ((t1 - t0) * bar_secs) as f32;
                        if gap_s > 0.05 && gap_s < 1.2 && (y1 - y0).abs() > cell.h * 0.5 {
                            let top = y0.min(y1);
                            let h = (y1 - y0).abs();
                            let mx = (x0 + x1) * 0.5;
                            let a = 0.18 * (1.0 - gap_s / 1.2);
                            paint.rect(gpu::Rect::new(mx, top, 1.5, h), ink_of(ink1).with_alpha(a));
                        }
                    }
                }
            }
        }

        self.large(scene, &now, swell, paint);
        paint.pop_clip();
        paint.pop_clip();
    }

    /// The word written large behind the page: a drop's as it lands, else
    /// the latest cut's, each letter where the cut puts it. Smoothly
    /// crossfaded across cut switches and drops with calm opacity so it
    /// never flashes even on rapid 240+ bpm cuts.
    fn large(&self, backdrop: gpu::Rect, now: &moving::Now, swell: f32, paint: &mut gpu::Paint) {
        let bar_secs = now.bar_secs();
        let tail_s = 0.45f32;
        let tail_bars = f64::from(tail_s) / bar_secs;
        // 5. Cut / drop backdrop and huge chord: on living pages with a pinned
        //    source block, `backdrop` is strictly the scrolling scene so the
        //    pinned source code stays crisp and easy to read.
        paint.push_clip(backdrop);
        let smoothstep = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let mut draw_word = |said: &str, word: &str, color: gpu::Color, p: f32, fade: f32| {
            if word.is_empty() || fade <= 0.01 {
                return;
            }
            let (w, h) = paint.measure_styled(word, 1.0, 0.0);
            if w <= 0.0 || h <= 0.0 {
                return;
            }
            let scale = (backdrop.w * 0.84 / w).min(backdrop.h * 0.36 / h);
            let scale = scale * (1.0 + 0.02 * swell);
            let mut x = backdrop.x + (backdrop.w - w * scale) * 0.5;
            let y = backdrop.y + (backdrop.h - h * scale) * 0.5;
            let color = color.with_alpha(0.072 * fade);
            let n = word.chars().count();
            let row = moving::Row {
                ink: None,
                from: 0,
                to: n,
                y: 0.0,
            };
            let mut one = [0u8; 4];
            for (c, ch) in word.chars().enumerate() {
                let [dx, dy] = moving::cut(said, p, row, c);
                let off =
                    |v: f32| (v / 8.0 * scale * 0.32).clamp(-backdrop.h * 0.20, backdrop.h * 0.20);
                x = paint.text_styled(
                    (x + off(dx), y + off(dy)),
                    ch.encode_utf8(&mut one),
                    scale,
                    color,
                    0.0,
                ) - off(dx);
            }
        };

        // Drop landing name: smoothly fades in and out, crossfading over any cut.
        let drop_fade = match now.landed() {
            Some(age) if age < 1.1 => {
                0.75 * smoothstep(age / 0.25) * smoothstep((1.1 - age) / 0.65)
            }
            _ => 0.0,
        };
        if drop_fade > 0.01 {
            let name = self.page.section(self.bar).unwrap_or("");
            let name = name.split(' ').next().unwrap_or("");
            draw_word("", name, gpu::rgb(ink::TITLE), 0.0, drop_fade);
        }

        // Latest two cuts still active or within their 0.45s fade-out tail:
        // crossfade between them so rapid cuts never dip to 0 for a frame.
        let mut active: Vec<(String, &Shift)> = self
            .page
            .captions
            .iter()
            .filter(|s| s.from <= self.bar && self.bar < s.to + tail_bars)
            .map(|s| (said(s), s))
            .filter(|(s, _)| !moving::word(s).is_empty())
            .collect();
        active.sort_by(|a, b| b.1.from.total_cmp(&a.1.from));
        let cut_scale = (1.0 - drop_fade).clamp(0.0, 1.0);
        let mut cut_presence = 0.0f32;
        if let Some((new_said, new_s)) = active.first() {
            let into_s = ((self.bar - new_s.from) * bar_secs).max(0.0) as f32;
            let past_s = ((self.bar - new_s.to) * bar_secs).max(0.0) as f32;
            let fade_in = smoothstep(into_s / 0.25);
            let fade_out = smoothstep(1.0 - past_s / tail_s);
            let new_p = ((self.bar - new_s.from) / (new_s.to - new_s.from).max(1e-6))
                .clamp(0.0, 1.0) as f32;
            let new_fade = fade_in * fade_out * cut_scale;
            cut_presence = cut_presence.max(new_fade);
            if fade_in < 0.99
                && let Some((prev_said, prev_s)) = active.get(1)
            {
                let prev_past = ((self.bar - prev_s.to) * bar_secs).max(0.0) as f32;
                let prev_out = smoothstep(1.0 - prev_past / tail_s);
                let prev_p = ((self.bar - prev_s.from) / (prev_s.to - prev_s.from).max(1e-6))
                    .clamp(0.0, 1.0) as f32;
                let prev_fade = (1.0 - fade_in) * prev_out * cut_scale;
                cut_presence = cut_presence.max(prev_fade);
                draw_word(
                    prev_said,
                    moving::word(prev_said),
                    gpu::rgb(ink::player(prev_s.ink)),
                    prev_p,
                    prev_fade,
                );
            }
            draw_word(
                new_said,
                moving::word(new_said),
                gpu::rgb(ink::player(new_s.ink)),
                new_p,
                new_fade,
            );
        }

        // When no cut or drop name owns the space, write the sounding chord
        // huge behind the code, swelling gently over >= 0.5 s and moving with
        // the music (riff knocks, 808/bend letter slides, held-note lean,
        // fugue chasing voices, larger in drops, smaller and higher in calm).
        let chord_mask = ((1.0 - drop_fade) * (1.0 - cut_presence)).clamp(0.0, 1.0);
        let chord_scale = if !self.page.phrases.is_empty() {
            0.50
        } else {
            1.0
        };
        if chord_mask > 0.01 {
            self.large_chord(backdrop, now, chord_mask * chord_scale, paint);
        }
        paint.pop_clip();
    }

    /// Huge sounding chord behind the code when no cut sounds.
    fn large_chord(&self, body: gpu::Rect, now: &moving::Now, mask: f32, paint: &mut gpu::Paint) {
        use compose::pattern::score::Role;
        use compose::vau::Sound;

        let page = &self.page;
        let past = page
            .chords
            .partition_point(|(at, _)| *at <= self.bar + 1e-9);
        let Some(cur_idx) = past.checked_sub(1) else {
            return;
        };
        let Some((cur_at, cur_sym)) = page.chords.get(cur_idx) else {
            return;
        };
        if cur_sym.is_empty() {
            return;
        }
        let bar_secs = now.bar_secs();
        let smoothstep = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };

        // 1. Slow swell at every chord change (>= 0.65 s in, 0.55 s out) and smooth
        //    fade-out during the song's tail after `page.bars`: never flashes or lingers forever.
        let into_s = ((self.bar - cur_at) * bar_secs).max(0.0) as f32;
        let tail_fade = if self.bar <= page.bars {
            1.0
        } else {
            let past_end = ((self.bar - page.bars) * bar_secs).max(0.0) as f32;
            smoothstep(1.0 - past_end / 1.2)
        };
        if tail_fade <= 0.005 {
            return;
        }
        let cur_fade = smoothstep(into_s / 0.65) * tail_fade;

        // 2. Section-role scale, height & opacity (smoothly interpolated over 0.65 s):
        //    larger and fuller in a drop (`Hard`), smaller and higher in a calm place.
        let role_layout = |role: Role| -> (f32, f32, f32, f32) {
            match role {
                Role::Hard => (0.90, 0.72, 0.52, 0.125),
                Role::Lift => (0.76, 0.54, 0.45, 0.105),
                Role::Open | Role::Quiet | Role::Gap | Role::Close => (0.52, 0.36, 0.31, 0.088),
            }
        };
        let (w_frac, h_frac, y_frac, base_alpha) = if let Some((si, sec)) = page
            .sections
            .iter()
            .enumerate()
            .find(|(_, s)| (s.from..s.to).contains(&self.bar))
            .or_else(|| {
                page.sections
                    .len()
                    .checked_sub(1)
                    .and_then(|i| Some((i, page.sections.get(i)?)))
            }) {
            let cur = role_layout(sec.role);
            if let Some(prev_sec) = si.checked_sub(1).and_then(|i| page.sections.get(i)) {
                let into_sec = ((self.bar - sec.from) * bar_secs).max(0.0) as f32;
                let k = smoothstep(into_sec / 0.65);
                let prev = role_layout(prev_sec.role);
                (
                    prev.0 + (cur.0 - prev.0) * k,
                    prev.1 + (cur.1 - prev.1) * k,
                    prev.2 + (cur.2 - prev.2) * k,
                    prev.3 + (cur.3 - prev.3) * k,
                )
            } else {
                cur
            }
        } else {
            (0.76, 0.56, 0.48, 0.105)
        };

        // 3. Riff knock & spring-back from song-wide precomputed `page.knocks`
        //    (strict >= MIN_KNOCK_GAP_S spacing, independent of the current moment).
        let mut knocks: [(f32, f32); 2] = [(0.0, 0.0); 2];
        let mut knock_count = 0usize;
        let hi = page.knocks.partition_point(|&(at, _)| at <= self.bar);
        for &(at, weight) in page
            .knocks
            .get(hi.saturating_sub(2)..hi)
            .unwrap_or_default()
            .iter()
            .rev()
        {
            let age = ((self.bar - at) * bar_secs).max(0.0) as f32;
            if age <= 0.44
                && let Some(slot) = knocks.get_mut(knock_count)
            {
                *slot = (age, weight);
                knock_count += 1;
            }
        }

        // 4. 808 or guitar slide: bends letters one after another as the note slides,
        //    releasing to exact 0 over the same `moving::SLIDE_RELEASE` window `active_slides` uses.
        let active_slide = now
            .active_slides()
            .max_by(|a, b| a.semis.abs().total_cmp(&b.semis.abs()))
            .and_then(|s| {
                let span = (s.to - s.from).max(1e-6);
                let p = ((self.bar - s.from) / span).clamp(0.0, 1.0) as f32;
                let fade = if self.bar <= s.to {
                    smoothstep(p / 0.12)
                } else {
                    let past = ((self.bar - s.to) * bar_secs).max(0.0) as f32;
                    smoothstep(1.0 - past / moving::SLIDE_RELEASE as f32)
                };
                (fade > 0.01).then_some((p, s.semis, fade))
            });

        // 5. Held note lean + fast tremolo micro-shiver + fugue chasing voices.
        let mut hold_env = 0.0f32;
        let mut tremolo_moments = 0u32;
        let mut last_moment = f64::NEG_INFINITY;
        let mut voices: Vec<(f64, u8, f32)> = Vec::new();
        let is_fugue = !page.has_drums && !page.has_cuts;
        for (b, age) in now.melody() {
            let Sound::Note(_) = b.what else { continue };
            let dur_s = (f64::from(b.len) * bar_secs) as f32;
            if b.len >= 0.45 && age <= dur_s + 0.35 {
                let attack = smoothstep(age / 0.35);
                let release = if age <= dur_s {
                    1.0
                } else {
                    smoothstep(1.0 - (age - dur_s) / 0.35)
                };
                let breath = 0.82 + 0.18 * (age * 1.1).sin();
                hold_env = hold_env.max(attack * release * breath);
            }
            if page.has_drums && !page.has_cuts && age <= 0.40 {
                let t = b.at * bar_secs;
                if t - last_moment >= 0.02 {
                    tremolo_moments += 1;
                    last_moment = t;
                }
            }
            if is_fugue && age <= 2.4 {
                if let Some(slot) = voices.iter_mut().find(|v| v.1 == b.ink) {
                    if b.at > slot.0 {
                        *slot = (b.at, b.ink, age);
                    }
                } else {
                    voices.push((b.at, b.ink, age));
                }
            }
        }
        let tremolo = page.has_drums && !page.has_cuts && tremolo_moments >= 5;
        let song_t = (self.bar * bar_secs) as f32;

        // Helper to draw one huge chord copy with all musical motions applied per letter.
        let mut draw_chord = |sym: &str,
                              color: gpu::Color,
                              alpha: f32,
                              scale_mul: f32,
                              shift_xy: (f32, f32),
                              chase_age: Option<f32>| {
            if sym.is_empty() || alpha <= 0.005 {
                return;
            }
            let (raw_w, raw_h) = paint.measure_styled(sym, 1.0, 0.0);
            if raw_w <= 0.0 || raw_h <= 0.0 {
                return;
            }
            let scale =
                ((body.w * w_frac / raw_w).min(body.h * h_frac / raw_h) * scale_mul).max(1.0);
            let tracking = hold_env * scale * 0.24;
            let (tw, th) = paint.measure_styled(sym, scale, tracking);
            let lo_x = body.x - tw * 0.15;
            let hi_x = (body.x + body.w - tw * 0.85).max(lo_x);
            let base_x = (body.x + (body.w - tw) * 0.5 + shift_xy.0).clamp(lo_x, hi_x);
            let lo_y = body.y + 4.0;
            let hi_y = (body.y + body.h - th - 4.0).max(lo_y);
            let base_y = (body.y + body.h * y_frac - th * 0.5 + shift_xy.1).clamp(lo_y, hi_y);
            let ink_c = color.with_alpha(alpha.clamp(0.0, 0.14));
            let n = sym.chars().count();
            let mut pen = base_x;
            let mut one = [0u8; 4];
            for (c, ch) in sym.chars().enumerate() {
                let u = if n <= 1 {
                    0.5
                } else {
                    c as f32 / (n - 1) as f32
                };
                let mut dx = 0.0f32;
                let mut dy = 0.0f32;

                // Riff knock & spring-back (ripples slightly left-to-right across letters).
                let mut knock = 0.0f32;
                for &(k_age, weight) in knocks.iter().take(knock_count) {
                    let a = (k_age - c as f32 * 0.015).max(0.0);
                    let spring =
                        smoothstep(a / 0.03) * (-7.0 * a).exp() * (1.0 - 0.16 * (a * 14.0).sin());
                    knock += spring * weight;
                }
                let knock = knock.clamp(0.0, 1.45);
                dx += knock * scale * 0.55;
                dy += knock * scale * 0.18;

                // 808 or guitar slide: bends letters one after another as the note slides.
                if let Some((p, semis, fade)) = active_slide {
                    let dir = if semis < 0.0 { 1.0 } else { -1.0 };
                    let amp = (semis.abs() / 12.0).clamp(0.45, 1.4) * body.h * 0.18 * fade;
                    let lag = smoothstep((p - u * 0.50) / 0.50);
                    dy += dir * amp * lag;
                    dx += dir * scale * 0.24 * fade * lag;
                }

                // Held note lean: tilts and opens across the chord's letters.
                if hold_env > 0.01 {
                    dx += hold_env * scale * (0.42 + 0.30 * u);
                    dy += -hold_env * scale * 0.28 * (u - 0.5);
                }

                // Black metal / rapid tremolo subtle vibration.
                if tremolo {
                    let alt = if c % 2 == 0 { 1.0 } else { -1.0 };
                    dy += alt * scale * 0.055 * (song_t * 22.0 + c as f32 * 1.1).sin();
                }

                // Fugue voice entry chase wave.
                if let Some(v_age) = chase_age {
                    dy += (v_age * 2.6 - c as f32 * 0.9).sin() * scale * 0.22;
                }

                let dx = dx.clamp(-body.w * 0.10, body.w * 0.10);
                let dy = dy.clamp(-body.h * 0.22, body.h * 0.22);
                pen = paint.text_styled(
                    (pen + dx, base_y + dy),
                    ch.encode_utf8(&mut one),
                    scale,
                    ink_c,
                    tracking,
                ) - dx;
            }
        };

        let carrier_color = gpu::rgb(ink::player(page.carrier));
        // Fade out the previous chord smoothly over 0.55 s on a chord change.
        if into_s < 0.55
            && let Some((_, prev_sym)) = cur_idx.checked_sub(1).and_then(|i| page.chords.get(i))
        {
            let prev_fade = smoothstep(1.0 - into_s / 0.55) * 0.65 * tail_fade;
            draw_chord(
                prev_sym,
                carrier_color,
                base_alpha * prev_fade * mask,
                0.96,
                (0.0, -body.h * 0.02 * (1.0 - prev_fade)),
                None,
            );
        }

        // Fugue / drumless polyphony: two or three trailing copies, one a voice, chasing the last.
        if is_fugue && voices.len() >= 2 {
            voices.sort_by(|a, b| b.0.total_cmp(&a.0));
            voices.truncate(3);
            let newest_at = voices.first().map_or(0.0, |v| v.0);
            for (vi, &(at, v_ink, v_age)) in voices.iter().enumerate().rev() {
                let gap = ((newest_at - at) * bar_secs).clamp(0.0, 2.0) as f32;
                let mul = 1.0 - 0.08 * vi as f32;
                let weight = match vi {
                    0 => 1.0,
                    1 => 0.62,
                    _ => 0.38,
                };
                let sx = -(vi as f32) * body.w * (0.055 + 0.025 * gap);
                let sy = match vi {
                    1 => -body.h * 0.055,
                    2 => body.h * 0.06,
                    _ => 0.0,
                };
                draw_chord(
                    cur_sym,
                    gpu::rgb(ink::player(Some(v_ink))),
                    base_alpha * cur_fade * mask * weight,
                    mul,
                    (sx, sy),
                    Some(v_age),
                );
            }
        } else {
            draw_chord(
                cur_sym,
                carrier_color,
                base_alpha * cur_fade * mask,
                1.0,
                (0.0, 0.0),
                None,
            );
        }
    }

    /// [`View::push`]'s cells and local wave emphasis, in the room of the last ones.
    fn pushes(
        &self,
        area: Rect,
        mut cells: Vec<[i32; 2]>,
        mut wave: Vec<u8>,
    ) -> (Vec<[i32; 2]>, Vec<u8>) {
        let total = usize::from(area.width) * usize::from(area.height);
        cells.clear();
        cells.resize(total, [0, 0]);
        wave.clear();
        wave.resize(total, 0);
        let page = &self.page;
        let now = moving::Now::new(page, self.bar);
        let cuts: Vec<(usize, String, &Shift)> =
            self.cuts().map(|(k, s)| (k, said(s), s)).collect();
        let any_morphing = self
            .phrase_state
            .iter()
            .any(|st| st.morph.is_some() || st.below_dy.abs() > 0.5);
        if page.lines.is_empty() || (now.still() && cuts.is_empty() && !any_morphing) {
            return (cells, wave);
        }
        let r = self.body;
        if r.height == 0 || r.width == 0 {
            return (cells, wave);
        }
        let text = usize::from(crate::draw::margin_at(page, r) + GUTTER - area.x);
        // Whose line each is: whoever is lit brightest on it.
        let whose = |l: u32| {
            let glow = self.glow.get(l as usize)?;
            let best = glow.iter().max_by(|a, b| a.heat.total_cmp(&b.heat))?;
            if best.heat > 0.0 { best.ink } else { None }
        };
        let whose_phrase = |p: u32, row_idx: u32| {
            let glow = self.phrase_glow.get(p as usize)?.get(row_idx as usize)?;
            let best = glow.iter().max_by(|a, b| a.heat.total_cmp(&b.heat))?;
            if best.heat > 0.0 { best.ink } else { None }
        };
        let snare = now.snare().and_then(|ink| {
            self.places
                .get(usize::from(ink))
                .copied()
                .flatten()
                .map(|p| f32::from(p.0))
        });
        let middle = f32::from(r.y) + f32::from(r.height) * 0.5;
        // Pre-filter active notes/slides once per player.
        let row_notes: Vec<moving::RowNotes> = (0..page.players.len())
            .map(|k| {
                u8::try_from(k)
                    .map_or_else(|_| moving::RowNotes::default(), |ink| now.row_notes(ink))
            })
            .collect();
        let mut morph_buf: Vec<MorphCell> = Vec::new();
        for (y, row, cum_below_dy) in self.glides(r) {
            let row = &row;
            let first = usize::from(y - area.y) * usize::from(area.width);
            let min_dy = -(f32::from(y.saturating_sub(r.y)) * 88.0);
            let max_dy = f32::from(r.bottom().saturating_sub(1 + y)) * 88.0;

            if matches!(*row, Row::Rule) {
                if cum_below_dy.abs() > 0.5 {
                    let dy = cum_below_dy.clamp(min_dy, max_dy).round() as i32;
                    for x in text..usize::from(area.width) {
                        if let Some(cell) = cells.get_mut(first + x) {
                            *cell = [0, dy];
                        }
                    }
                }
                continue;
            }

            if let Row::Phrase(p, vrow) = *row
                && let Some(wl) = self.phrase_wrap(p, vrow)
                && let Some(st) = self.phrase_state.get(p as usize)
                && let Some(t) = st.morph
                && let Some(diff) = page
                    .phrases
                    .get(p as usize)
                    .and_then(|ph| ph.versions.get(st.ver))
                    .and_then(|pv| pv.diff.as_ref())
            {
                let max_logical = usize::from(wl.col_end)
                    .max(usize::from(area.width).saturating_sub(text))
                    .min(256);
                morph_buf.clear();
                morph_row_cells(diff, wl.src_row, t, max_logical, &mut morph_buf);
                for mc in &morph_buf {
                    if mc.col < wl.col_start || mc.col >= wl.col_end {
                        continue;
                    }
                    let vis_col = usize::from(wl.indent) + usize::from(mc.col - wl.col_start);
                    let x = text + vis_col;
                    if x >= usize::from(area.width) {
                        continue;
                    }
                    let mut dx = mc.nudge[0].clamp(-48.0, 48.0);
                    let dy = (mc.nudge[1] + cum_below_dy).clamp(min_dy, max_dy);
                    if x == 0 {
                        dx = dx.max(0.0);
                    }
                    if x + 1 == usize::from(area.width) {
                        dx = dx.min(0.0);
                    }
                    if let Some(cell) = cells.get_mut(first + x) {
                        *cell = [dx.round() as i32, dy.round() as i32];
                    }
                }
                continue;
            }

            let (ink, from, to) = match *row {
                Row::Line(l) => {
                    let Some(line) = page.lines.get(l as usize) else {
                        continue;
                    };
                    (whose(l), line.indent, line.shown(self.bar))
                }
                Row::Phrase(p, vrow) => {
                    let Some(wl) = self.phrase_wrap(p, vrow) else {
                        continue;
                    };
                    let from = usize::from(wl.indent);
                    let to = from + usize::from(wl.col_end.saturating_sub(wl.col_start));
                    (whose_phrase(p, wl.src_row), from, to)
                }
                Row::Shift(k, row) => {
                    let Some(s) = self.shifts().get(k as usize) else {
                        continue;
                    };
                    let long = s.rows.get(row as usize).map_or(0, Vec::len);
                    let from = s.indent as usize + 2;
                    let ink = if s.from <= self.bar && self.bar < s.to {
                        s.ink
                    } else {
                        None
                    };
                    (ink, from, from + long)
                }
                Row::Rule => continue,
            };
            let here = moving::Row {
                ink,
                from,
                to,
                y: f32::from(y),
            };
            let own = |cut: &(usize, String, &Shift)| match *row {
                Row::Line(l) => cut.2.start.line == l,
                Row::Shift(k, _) => {
                    if self.unfolded {
                        self.shifts().get(k as usize).is_some_and(|s| {
                            s.start == cut.2.start
                                && s.ink == cut.2.ink
                                && s.from < cut.2.to
                                && cut.2.from < s.to
                        })
                    } else {
                        cut.0 == k as usize
                    }
                }
                Row::Phrase(_, _) | Row::Rule => false,
            };
            // (Only the line it is played from lifts/marches/bends with a player's notes.)
            let sings = ink
                .and_then(|k| self.places.get(usize::from(k)).copied().flatten())
                .is_some_and(|p| p.0 == y);
            // A single expansion can fill the screen. Moving all its bright
            // letters on every kick flashes the whole block against the paper.
            // Move each expansion's first visible row and the players' own
            // sounding rows, leaving the rest of the code still at full ink.
            if self.unfolded
                && !sings
                && !matches!(row, Row::Shift(_, 0))
                && y != r.y
                && cum_below_dy.abs() < 0.5
            {
                continue;
            }
            let all = now.row(here, middle, snare);
            let notes = if sings {
                ink.and_then(|k| row_notes.get(usize::from(k)))
            } else {
                None
            };
            let is_top = y == r.y;
            let is_bottom = y + 1 == r.bottom();
            for c in from..to {
                let x = text + c;
                if x >= usize::from(area.width) {
                    break;
                }
                let ([lx, ly], glow) = notes.map_or(([0.0, 0.0], 0.0), |n| n.letter(here, c));
                let mut by = [all[0] + lx, all[1] + ly];
                for cut in cuts.iter().filter(|c| own(c)) {
                    let (_, said, s) = cut;
                    let p = ((self.bar - s.from) / (s.to - s.from).max(1e-6)) as f32;
                    let [dx, dy] = moving::cut(said, p.clamp(0.0, 1.0), here, c);
                    by = [by[0] + dx, by[1] + dy];
                }
                // Keep musical motion readable (never crossing over adjacent lines),
                // then apply any lockstep vertical slide from a phrase growing above.
                // Settled living phrase rows stay tightly bounded so stacked source
                // lines never overlap one another at rest.
                if matches!(*row, Row::Phrase(_, _)) {
                    by[0] = by[0].clamp(-14.0, 14.0);
                    by[1] = by[1].clamp(-10.0, 10.0);
                } else {
                    by[0] = by[0].clamp(-40.0, 40.0);
                    by[1] = by[1].clamp(-38.0, 42.0);
                }
                if cum_below_dy.abs() > 0.1 {
                    by[1] = (by[1] + cum_below_dy).clamp(min_dy, max_dy);
                }
                if is_top {
                    by[1] = by[1].max(0.0);
                }
                if is_bottom {
                    by[1] = by[1].min(0.0);
                }
                if x == 0 {
                    by[0] = by[0].max(0.0);
                }
                if x + 1 == usize::from(area.width) {
                    by[0] = by[0].min(0.0);
                }
                if let Some(cell) = cells.get_mut(first + x) {
                    *cell = by.map(|v| v.round() as i32);
                }
                if glow > 0.0
                    && let Some(slot) = wave.get_mut(first + x)
                {
                    *slot = (glow * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        (cells, wave)
    }

    /// The song's name and where it is.
    fn head(&self, buf: &mut Buffer, r: Rect) {
        let page = &self.page;
        let title = if page.name.is_empty() {
            "vau"
        } else {
            page.name.as_str()
        };
        let right_full = match page.section(self.bar.max(0.0)) {
            Some(s) if page.bars > 0.0 => {
                format!(
                    "{s}   bar {} of {}",
                    self.bar.max(0.0).floor() as u64 + 1,
                    page.bars.ceil() as u64
                )
            }
            _ => String::new(),
        };
        let right_short = if page.bars > 0.0 {
            format!(
                "bar {}/{}",
                self.bar.max(0.0).floor() as u64 + 1,
                page.bars.ceil() as u64
            )
        } else {
            String::new()
        };
        let title_w = title.chars().count() as u16;
        let tune_said = page
            .tune
            .map(|t| format!("   {} · {}", t.genre, t.number))
            .unwrap_or_default();
        let tune_w = tune_said.chars().count() as u16;
        let avail = r.width.saturating_sub(4);
        let full_w = right_full.chars().count() as u16;
        let short_w = right_short.chars().count() as u16;
        let (show_tune, right) = if title_w + tune_w + 3 + full_w <= avail {
            (true, right_full)
        } else if title_w + 3 + full_w <= avail {
            (false, right_full)
        } else if title_w + 3 + short_w <= avail {
            (false, right_short)
        } else {
            (false, String::new())
        };
        let right_w = right.chars().count() as u16;
        let right_x = if right.is_empty() {
            r.right()
        } else {
            r.right().saturating_sub(right_w + 2)
        };
        let left_lim = right_x.saturating_sub(2).min(r.right());
        let mut x = r.x + 2;
        x = put(buf, x, r.y, title, ink::TITLE, true, left_lim);
        if show_tune && !tune_said.is_empty() {
            x = put(buf, x, r.y, &tune_said, ink::QUIET, false, left_lim);
        }
        let status = if !self.busy.is_empty() {
            self.busy.as_str()
        } else {
            self.note.as_str()
        };
        let status_w = status.chars().count() as u16;
        if !status.is_empty() {
            let mid_start = x + 3;
            let mid_end = right_x.saturating_sub(2);
            if right.is_empty() || mid_start + status_w > mid_end {
                let sx = r.right().saturating_sub(status_w + 2).max(mid_start);
                put(buf, sx, r.y, status, ink::ALERT, true, r.right());
                return;
            }
            put(buf, mid_start, r.y, status, ink::ALERT, true, mid_end);
        }
        if !right.is_empty() && right_x > x {
            put(buf, right_x, r.y, &right, ink::QUIET, false, r.right());
        }
    }

    /// One quiet row under the head: elapsed/total clock, sounding chord,
    /// form timeline with playhead, and small per-player audio level ticks.
    fn strip(&mut self, buf: &mut Buffer, r: Rect) {
        let page = &self.page;
        if page.bars <= 0.0 || r.width < 24 {
            return;
        }
        let mut x = r.x + 2;
        let time = format!(
            "{} / {}",
            clock(page.at_seconds(self.bar)),
            clock(page.seconds())
        );
        x = put(buf, x, r.y, &time, ink::QUIET, false, r.right());
        x += 2;
        let chord_start = x;
        if let Some(chord) = page.chord(self.bar) {
            put(
                buf,
                chord_start,
                r.y,
                chord,
                ink::SOUNDING,
                false,
                r.right(),
            );
        }
        if !page.chords.is_empty() {
            x = chord_start + 6;
        }
        let n_players = page.players.len().min(crate::meter::SLOTS) as u16;
        let avail_right = r.right().saturating_sub(2);
        let max_meters = avail_right.saturating_sub(x + 14) / 2;
        let shown_players = n_players.min(max_meters);
        let meters_w = shown_players * 2;
        let meters_x = avail_right.saturating_sub(meters_w);
        if meters_w > 0 {
            self.meters_rect = Rect::new(meters_x, r.y, meters_w, 1);
        }
        let form_end = if meters_w > 0 {
            meters_x.saturating_sub(2)
        } else {
            avail_right
        };
        if form_end > x + 6 {
            self.form_rect = Rect::new(x, r.y, form_end - x, 1);
        }
    }

    /// The stations; pause (clickable while playing), volume, and Next.
    /// Wraps cleanly on narrow windows or with 7+ genres so nothing clips.
    fn foot(&mut self, buf: &mut Buffer, r: Rect, stations: &[Selection]) {
        if r.height == 0 || r.width < 10 {
            return;
        }
        let right_lim = r.right().saturating_sub(2).max(r.x + 1);
        let mut x = r.x + 2;
        let mut row = 0u16;
        for &s in stations {
            let w = s.name().chars().count() as u16;
            if x > r.x + 2 && x + w > right_lim && row + 1 < r.height {
                row += 1;
                x = r.x + 2;
            }
            let start = x;
            let on = s == self.selection;
            let c = if on { ink::TITLE } else { ink::QUIET };
            x = put(buf, x, r.y + row, s.name(), c, on, right_lim);
            if x > start {
                self.hits
                    .push((Rect::new(start, r.y + row, x - start, 1), Act::Pick(s)));
            }
            x += 2;
        }
        let pause = if self.playing { "pause" } else { "paused" };
        let pause_color = if self.playing { ink::QUIET } else { ink::TITLE };
        let vol = format!("vol {:.0}", self.volume * 100.0);
        let code = if self.unfolded {
            ink::TITLE
        } else {
            ink::QUIET
        };
        let parts: [(&str, u32, bool, Option<Act>); 4] = [
            ("C code", code, self.unfolded, Some(Act::Unfold)),
            (pause, pause_color, !self.playing, Some(Act::Toggle)),
            (&vol, ink::QUIET, false, None),
            ("N next", ink::TITLE, true, Some(Act::Next)),
        ];
        let ctrl_w = controls_width(self.playing, self.volume);
        let ctrl_row = if x + ctrl_w <= right_lim {
            row
        } else {
            (row + 1).min(r.height - 1)
        };
        let mut cx = right_lim.saturating_sub(ctrl_w).max(r.x + 2);
        for (i, (text, color, bold, act)) in parts.into_iter().enumerate() {
            let start = cx;
            cx = put(buf, cx, r.y + ctrl_row, text, color, bold, r.right());
            if let Some(act) = act
                && cx > start
            {
                self.hits
                    .push((Rect::new(start, r.y + ctrl_row, cx - start, 1), act));
            }
            if i + 1 < parts.len() {
                cx += 2;
            }
        }
    }

    /// Quiet GPU layer: form timeline with playhead, per-player level ticks,
    /// and the mix's level line under the page.
    pub fn over(&self, px: &dyn Fn(Rect) -> gpu::Rect, paint: &mut gpu::Paint) {
        if self.form_rect.width >= 4 && self.page.bars > 0.0 {
            let r = px(self.form_rect);
            let now = (self.bar / self.page.bars).clamp(0.0, 1.0) as f32;
            let bar_h = (r.h * 0.22).clamp(2.0, 4.0);
            let y = r.y + (r.h - bar_h) * 0.5;
            for s in &self.page.sections {
                let a = (s.from / self.page.bars).clamp(0.0, 1.0) as f32;
                let b = (s.to / self.page.bars).clamp(0.0, 1.0) as f32;
                let col = gpu::rgb(ink::role(s.role));
                let sx = r.x + r.w * a;
                let sw = (r.w * (b - a) - 1.5).max(1.0);
                paint.rect(gpu::Rect::new(sx, y, sw, bar_h), col.with_alpha(0.32));
                if now > a {
                    let pw = (r.w * (b.min(now) - a) - 1.5).max(1.0).min(sw);
                    paint.rect(gpu::Rect::new(sx, y, pw, bar_h), col.with_alpha(0.85));
                }
            }
            let hx = r.x + r.w * now;
            let hh = (r.h * 0.68).max(5.0);
            paint.rect(
                gpu::Rect::new(hx - 1.0, r.y + (r.h - hh) * 0.5, 2.0, hh),
                gpu::rgb(ink::TITLE),
            );
        }
        if self.meters_rect.width >= 2 {
            let slots = usize::from(self.meters_rect.width / 2);
            for k in 0..slots {
                let cell = Rect::new(
                    self.meters_rect.x + (k as u16) * 2,
                    self.meters_rect.y,
                    1,
                    1,
                );
                let r = px(cell);
                let col = gpu::rgb(ink::player(u8::try_from(k).ok()));
                let base_h = 1.5f32;
                let pad_x = (r.w * 0.22).max(1.0);
                let w = (r.w - 2.0 * pad_x).max(2.0);
                let bottom = r.y + r.h * 0.82;
                paint.rect(
                    gpu::Rect::new(r.x + pad_x, bottom - base_h, w, base_h),
                    col.with_alpha(0.28),
                );
                let level = self
                    .player_levels
                    .get(k)
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0)
                    .sqrt();
                if level > 0.01 {
                    let h = (r.h * 0.72 * level).max(base_h);
                    paint.rect(
                        gpu::Rect::new(r.x + pad_x, bottom - h, w, h),
                        col.with_alpha(0.92),
                    );
                }
            }
        }
        if self.body.bottom() < self.foot_top {
            let under = Rect::new(self.body.x, self.body.bottom(), self.body.width, 1);
            let r = px(under);
            let w = r.w * self.level.clamp(0.0, 1.0);
            let y = r.y + r.h * 0.5;
            let quiet = gpu::rgb(ink::PASSED).with_alpha(0.6);
            paint.rect(
                gpu::Rect::new(r.x + (r.w - w) * 0.5, y, w, (r.h / 11.0).max(1.0)),
                quiet,
            );
        }
    }

    pub fn status(&self) -> String {
        format!(
            "song={} bar={:.2} of={} selection={} playing={} volume={:.2} rows={} top={} busy=[{}] note=[{}]",
            self.page.name,
            self.bar,
            self.page.bars,
            self.selection.name(),
            self.playing,
            self.volume,
            self.rows.len(),
            self.top(),
            self.busy,
            self.note
        )
    }
}

/// What a step's short row says.
fn said(s: &Shift) -> String {
    s.rows
        .first()
        .map(|r| r.iter().collect())
        .unwrap_or_default()
}

/// How many rows of what a step wrote show at `bar`: as many as are
/// written, then fewer as it folds away.
pub fn shown_rows(s: &Shift, bar: f64) -> usize {
    let n = s.rows.len();
    if bar < s.written() || bar >= s.to + FOLD {
        return 0;
    }
    if bar >= s.to {
        let left = 1.0 - (bar - s.to) / FOLD;
        return ((n as f64 * left).ceil() as usize).min(n);
    }
    let typed = written_letters(s, bar);
    let mut seen = 0;
    let mut rows = 0;
    for row in &s.rows {
        if typed <= seen && rows > 0 {
            break;
        }
        seen += row.len();
        rows += 1;
    }
    rows
}

/// Letters of a step's rows written at `bar`, a few each sixteenth.
pub fn written_letters(s: &Shift, bar: f64) -> usize {
    let sixteenths = ((bar - s.written()) * 16.0).floor() + 1.0;
    (sixteenths.max(0.0) * s.pace() / 16.0).ceil() as usize
}

/// Text put at (`x`, `y`) up to `right`: where it ends.
pub fn put(
    buf: &mut Buffer,
    x: u16,
    y: u16,
    text: &str,
    color: u32,
    bold: bool,
    right: u16,
) -> u16 {
    let mut x = x;
    for c in text.chars() {
        if x >= right {
            break;
        }
        if let Some(cell) = buf.cell_mut((x, y)) {
            cell.set_char(c).set_fg(ink::cell(color));
            if bold {
                cell.set_style(Modifier::BOLD);
            }
        }
        x += 1;
    }
    x
}

fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0).floor() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

fn controls_width(playing: bool, volume: f32) -> u16 {
    let pause = if playing { "pause" } else { "paused" };
    let vol = format!("vol {:.0}", volume * 100.0);
    ("C code".len() + 2 + pause.len() + 2 + vol.len() + 2 + "N next".len()) as u16
}

fn foot_rows(stations: &[Selection], playing: bool, volume: f32, width: u16) -> u16 {
    let right_lim = width.saturating_sub(2).max(1);
    let mut x = 2u16;
    let mut rows = 1u16;
    for &s in stations {
        let w = s.name().chars().count() as u16;
        if x > 2 && x + w > right_lim {
            rows += 1;
            x = 2;
        }
        x += w + 2;
    }
    if x + controls_width(playing, volume) > right_lim {
        rows += 1;
    }
    rows
}

/// Visually wraps logical phrase rows to `avail` columns, indenting
/// continuation lines cleanly and preferring form boundaries (` (`) so notes
/// are never cut off at the right edge of any window.
fn wrap_rows(rows: &[Vec<char>], avail: usize) -> Vec<WrapLine> {
    let avail = avail.max(20);
    let mut out = Vec::with_capacity(rows.len());
    for (r_idx, row) in rows.iter().enumerate() {
        let len = row.len();
        if len <= avail {
            out.push(WrapLine {
                src_row: r_idx as u32,
                col_start: 0,
                col_end: len as u16,
                indent: 0,
            });
            continue;
        }
        let base_indent = row.iter().take_while(|c| c.is_whitespace()).count();
        let cont_indent = (base_indent + 2).min(avail / 3);
        let mut pos = 0usize;
        let mut first = true;
        while pos < len {
            if !first {
                while pos < len && row.get(pos).is_some_and(|c| c.is_whitespace()) {
                    pos += 1;
                }
                if pos >= len {
                    break;
                }
            }
            let indent = if first { 0 } else { cont_indent };
            let max_w = avail.saturating_sub(indent).max(12);
            let remain = len - pos;
            let end = if remain <= max_w {
                len
            } else {
                let limit = pos + max_w;
                let pref_min = pos + max_w / 3;
                // Prefer breaking on whitespace right before `(` so note tuples stay intact.
                let form_break = (pref_min..limit)
                    .rev()
                    .find(|&k| {
                        row.get(k).is_some_and(|c| c.is_whitespace())
                            && row.get(k + 1) == Some(&'(')
                    })
                    .map(|k| k + 1);
                let space_break = form_break.or_else(|| {
                    (pos + 4..=limit)
                        .rev()
                        .find(|&k| row.get(k).is_some_and(|c| c.is_whitespace()))
                        .map(|k| k + 1)
                });
                space_break.unwrap_or(limit)
            };
            let mut trim_end = end;
            while trim_end > pos && row.get(trim_end - 1).is_some_and(|c| c.is_whitespace()) {
                trim_end -= 1;
            }
            out.push(WrapLine {
                src_row: r_idx as u32,
                col_start: pos as u16,
                col_end: trim_end as u16,
                indent: indent as u16,
            });
            pos = end;
            first = false;
        }
    }
    out
}

/// A player's bit.
fn bit(ink: Option<u8>) -> u64 {
    ink.and_then(|k| 1u64.checked_shl(u32::from(k)))
        .unwrap_or(0)
}

/// How deep each player's innermost expression among `lits` is.
fn deepest<'a>(lits: impl Iterator<Item = &'a crate::page::Lit>, players: usize) -> Vec<u16> {
    let mut deep = vec![0; players];
    for l in lits {
        if let Some(d) = l.ink.and_then(|k| deep.get_mut(usize::from(k))) {
            *d = l.depth.max(*d);
        }
    }
    deep
}

/// Those of a phrase's `lits` that are bright at bar `at` (as
/// `View::light_phrases` lights them): the innermost, a note or a stroke.
fn bright(lits: &[crate::page::Lit], at: f64) -> impl Iterator<Item = &crate::page::Lit> {
    let begun = lits.partition_point(|l| l.from <= at);
    let on = lits.get(..begun).unwrap_or_default().iter();
    on.filter(move |l| {
        let inside = |o: &crate::page::Lit| o.depth > l.depth && l.holds(o.start);
        at < l.to && !lits.iter().any(inside)
    })
}

fn is_deepest(deepest: &[u16], lit: &crate::page::Lit) -> bool {
    let own = lit.ink.and_then(|k| deepest.get(usize::from(k)));
    own == Some(&lit.depth)
}

/// Computes the exact visible cells and sub-cell nudges for row `row` of a
/// phrase actively morphing via `diff` at progress `t` in `0.0..=1.0`.
/// Shared between `draw.rs` and `View::pushes()` so glyphs and nudges always match.
pub(crate) fn morph_row_cells(
    diff: &VersionDiff,
    row: u32,
    t: f32,
    max_cols: usize,
    out: &mut Vec<MorphCell>,
) {
    out.clear();
    if max_cols == 0 {
        return;
    }
    let t = t.clamp(0.0, 1.0);
    let smoothstep = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let cap = max_cols.min(256);
    let mut used = [false; 256];

    // 1. Kept tokens: stay put or glide smoothly from old (row, col) to new (row, col).
    let move_t = smoothstep((t - 0.15) / 0.60);
    for k in &diff.kept {
        let rf = f32::from(k.old_row) + (f32::from(k.new_row) - f32::from(k.old_row)) * move_t;
        let cf = f32::from(k.old_col) + (f32::from(k.new_col) - f32::from(k.old_col)) * move_t;
        let r_cell = rf.round().max(0.0) as u32;
        if r_cell != row {
            continue;
        }
        let c_cell = cf.round().max(0.0) as usize;
        let Some(slot) = used.get_mut(c_cell) else {
            continue;
        };
        if c_cell >= cap || *slot {
            continue;
        }
        *slot = true;
        let dx = (cf - c_cell as f32) * 48.0;
        let dy = (rf - r_cell as f32) * 88.0;
        out.push(MorphCell {
            col: c_cell as u16,
            ch: k.ch,
            kind: MorphKind::Kept(k.class),
            nudge: [dx, dy],
            was: Some(Pos {
                line: u32::from(k.old_row),
                col: u32::from(k.old_col),
            }),
        });
    }

    // 2. Inserted tokens: type themselves in sequentially across `0.42..0.96`
    //    (after any growing vertical space has finished opening at `t = 0.42`).
    let n_added = diff.added.len();
    let typed = if t < 0.42 || n_added == 0 {
        0
    } else {
        (((t - 0.42) / 0.54).clamp(0.0, 1.0) * n_added as f32).ceil() as usize
    };
    for a in diff.added.iter().take(typed) {
        if u32::from(a.row) != row {
            continue;
        }
        let c = usize::from(a.col);
        let Some(slot) = used.get_mut(c) else {
            continue;
        };
        if c >= cap || *slot {
            continue;
        }
        *slot = true;
        out.push(MorphCell {
            col: a.col,
            ch: a.ch,
            kind: MorphKind::Added(a.class),
            nudge: [0.0, 0.0],
            was: None,
        });
    }
    if typed > 0
        && typed < n_added
        && let Some(last) = diff.added.get(typed - 1)
        && u32::from(last.row) == row
    {
        let caret_col = usize::from(last.col) + 1;
        if caret_col < cap
            && let Some(slot) = used.get_mut(caret_col)
            && !*slot
        {
            *slot = true;
            out.push(MorphCell {
                col: caret_col as u16,
                ch: '▏',
                kind: MorphKind::Caret,
                nudge: [0.0, 0.0],
                was: None,
            });
        }
    }

    // 3. Removed tokens: fade out and gently fall downward across `0.0..0.42`.
    if t < 0.42 {
        let u = smoothstep(t / 0.42);
        let alpha = ((1.0 - u) * 255.0).round().clamp(0.0, 255.0) as u8;
        if alpha > 6 {
            let dy = u * 34.0;
            for g in &diff.gone {
                if u32::from(g.row) != row {
                    continue;
                }
                let c = usize::from(g.col);
                let Some(slot) = used.get_mut(c) else {
                    continue;
                };
                if c >= cap || *slot {
                    continue;
                }
                *slot = true;
                out.push(MorphCell {
                    col: g.col,
                    ch: g.ch,
                    kind: MorphKind::Gone(alpha),
                    nudge: [0.0, dy],
                    was: Some(Pos {
                        line: u32::from(g.row),
                        col: u32::from(g.col),
                    }),
                });
            }
        }
    }
}
