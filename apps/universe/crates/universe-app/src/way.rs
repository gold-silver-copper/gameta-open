//! The way in: no home. The app opens on the last lens as it was left; the first time, on
//! this screen with the search focused. Typing finds lenses by their titles and keys, their
//! pinned laws' names (eponyms), an AAMC category's code (its lenses from mathematics up) or
//! a pinned book section, each result saying which; beside it, the order of every lens, from
//! mathematics up, as a short list of levels and branches, each opening its lenses.

use crate::text::Align;
use crate::view::{ACCENT, HOVER, PANEL, RAISED, Ui, short_title};
use crate::{Action, App, Screen};
use gpu::Rect;
use universe::relate::Why;
use universe::{Lens, ink};

/// What the way in holds: the words typed, the result picked, the first result shown, the
/// shelf open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Way {
    pub query: String,
    /// The whole query taken (Ctrl+A): what is typed next replaces it, Backspace clears it.
    pub all: bool,
    pub sel: usize,
    pub top: usize,
    pub shelf: usize,
}

/// A result's row, its height with the gap after it.
const RESULT: f32 = 50.;

impl App {
    /// Open the way in (the lens shown, if any, waits behind it).
    pub fn open_way(&mut self) {
        let shelf = self.world.as_ref().map_or(0, |w| universe::shelf(w.lens));
        self.way = Way {
            shelf,
            ..Way::default()
        };
        self.screen = Screen::Way;
        self.dirty = true;
    }

    /// Leave the way in for the lens shown behind it, if there is one.
    pub fn close_way(&mut self) {
        if self.world.is_some() {
            self.screen = Screen::Lens;
            self.dirty = true;
        }
    }

    /// The lenses listed now: what the query finds, or (with nothing typed) the shelf's.
    pub fn listed(&self) -> Vec<usize> {
        if self.way.query.trim().is_empty() {
            return self.shelf_lenses(self.way.shelf);
        }
        universe::relate::find(&self.pack, &self.way.query)
            .iter()
            .filter_map(|f| self.index_of(f.lens.key))
            .collect()
    }

    /// The lenses of shelf `s`, in the registry's order (each after what it is built from).
    pub fn shelf_lenses(&self, s: usize) -> Vec<usize> {
        (0..self.lenses.len())
            .filter(|i| self.lenses.get(*i).is_some_and(|l| universe::shelf(l) == s))
            .collect()
    }

    /// A key held with Ctrl on the way in: Ctrl+A takes the whole query; no other chord types.
    pub fn way_chord(&mut self, key: &window::winit::keyboard::Key) {
        use window::winit::keyboard::Key as K2;
        if let K2::Character(c) = key
            && c.eq_ignore_ascii_case("a")
        {
            self.way.all = !self.way.query.is_empty();
            self.dirty = true;
        }
    }

    /// A key on the way in.
    pub fn way_key(&mut self, key: &window::winit::keyboard::Key) {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        let n = self.listed().len();
        let shelves = universe::shelves().len();
        // A query taken whole is replaced by what is typed, cleared by Backspace, and let go by
        // any other key.
        if std::mem::take(&mut self.way.all)
            && matches!(key, K2::Character(_) | K2::Named(K::Backspace | K::Space))
        {
            self.way.query.clear();
        }
        match key {
            K2::Named(K::Escape) => self.close_way(),
            K2::Named(K::Backspace) => {
                self.way.query.pop();
                self.way.sel = 0;
            }
            K2::Named(K::Space) => self.way.query.push(' '),
            K2::Named(K::ArrowDown | K::Tab) => {
                self.way.sel = (self.way.sel + 1).min(n.saturating_sub(1));
            }
            K2::Named(K::ArrowUp) => self.way.sel = self.way.sel.saturating_sub(1),
            K2::Named(K::PageDown) if !self.way.query.trim().is_empty() => {
                self.way.sel = (self.way.sel + 8).min(n.saturating_sub(1));
            }
            K2::Named(K::PageUp) if !self.way.query.trim().is_empty() => {
                self.way.sel = self.way.sel.saturating_sub(8);
            }
            K2::Named(K::PageDown) => {
                self.act(Action::Topic(
                    (self.way.shelf + 1).min(shelves.saturating_sub(1)),
                ));
            }
            K2::Named(K::PageUp) => self.act(Action::Topic(self.way.shelf.saturating_sub(1))),
            K2::Named(K::Enter) => {
                if let Some(i) = self.listed().get(self.way.sel).copied() {
                    self.go(Action::Open(i));
                }
            }
            K2::Character(c) => {
                self.way.query.push_str(c.as_str());
                self.way.sel = 0;
            }
            _ => {}
        }
        self.dirty = true;
    }

    /// The wheel on the way in: `n` notches up (more than 0) or down through the results.
    pub fn way_wheel(&mut self, n: f32) {
        let steps = n.abs().round().max(1.) as usize;
        let last = self.listed().len().saturating_sub(1);
        self.way.sel = if n > 0. {
            self.way.sel.saturating_sub(steps)
        } else {
            (self.way.sel + steps).min(last)
        };
        self.dirty = true;
    }
}

/// Why a result was found, in a few words.
pub(crate) fn why_text(why: &Why) -> String {
    match why {
        Why::Title => String::new(),
        Why::Law(n) => format!("its pinned law: {n}"),
        Why::Code(c) => format!("serves {c}"),
        Why::Section(t) => format!("in the pinned section {t}"),
    }
}

/// One lens as a row: its level's dot, its title, and a line under it. A press opens it.
fn lens_row(ui: &mut Ui, i: usize, l: &Lens, under: &str, r: Rect, lit: bool) {
    let a = Action::Open(i);
    if ui.hovered(a) || lit {
        ui.panel(r, if lit { RAISED } else { HOVER }, 0.95);
    }
    if lit {
        crate::view::fill(&mut ui.under, r, 8., ACCENT, 0.12, 0.4);
    }
    ui.hit(r, a);
    ui.under
        .disc([r.x + 14., r.y + 16.], 4., l.level.color(), 1., 0.6);
    let t = ui.fit(short_title(l.title), 15., r.w - 40.);
    ui.text(&t, r.x + 28., r.y + 6., 15., ink::INK, Align::Left);
    if !under.is_empty() {
        let u = ui.fit(under, 11.5, r.w - 40.);
        ui.text(&u, r.x + 28., r.y + 27., 11.5, ink::DIM, Align::Left);
    }
}

/// The way in, over the whole screen.
pub fn draw(ui: &mut Ui) {
    let [w, h] = ui.app.room();
    // Back to the lens behind, when there is one.
    if let Some(l) = ui.app.world.as_ref().map(|w| w.lens) {
        let t = format!("◂ {}", short_title(l.title));
        let t = ui.fit(&t, 15., 300.);
        let bw = ui.width(&t, 15.) + 30.;
        ui.button(Rect::new(16., 14., bw, 34.), &t, Action::Close, false);
    }
    // Find, on the left.
    let half = (w * 0.4).floor();
    let left = Rect::new(16., 64., half - 24., h - 80.);
    ui.panel(left, PANEL, 0.92);
    let lx = left.x + 18.;
    ui.bold("Find", lx, left.y + 14., 20., ink::INK, Align::Left);
    let field = Rect::new(lx, left.y + 50., left.w - 36., 44.);
    crate::view::fill(&mut ui.under, field, 8., RAISED, 1., 0.);
    crate::view::fill(&mut ui.under, field, 8., ACCENT, 0.15, 0.4);
    let q = ui.app.way.query.clone();
    let shown = if q.is_empty() {
        ui.text(
            "a name, a law, an AAMC code, a book section",
            field.x + 14.,
            field.y + 11.,
            16.,
            ink::DIM,
            Align::Left,
        );
        0.
    } else {
        let q = ui.fit(&q, 18., field.w - 40.);
        let wide = ui.text(&q, field.x + 14., field.y + 10., 18., ink::INK, Align::Left);
        if ui.app.way.all {
            // The query taken whole, marked as a text box marks what it has selected.
            let marked = Rect::new(field.x + 10., field.y + 8., wide + 8., 28.);
            crate::view::fill(&mut ui.under, marked, 4., ACCENT, 0.45, 0.);
        }
        wide
    };
    // The caret, blinking only while something else moves (the app is still when idle).
    ui.over.line(
        [field.x + 16. + shown, field.y + 10.],
        [field.x + 16. + shown, field.y + 34.],
        1.5,
        ink::INK,
        0.9,
        0.,
    );
    let mut y = field.bottom() + 16.;
    if q.trim().is_empty() {
        ui.text(
            "or pick from the order of everything, at the right",
            lx,
            y,
            13.,
            ink::DIM,
            Align::Left,
        );
    } else {
        let found = universe::relate::find(&ui.app.pack, &q);
        if found.is_empty() {
            ui.text("nothing found", lx, y, 14., ink::MUTED, Align::Left);
        }
        // As many as fit, from the first shown, which follows the one picked; where not all
        // fit, the foot says which are shown.
        let total = found.len();
        let mut room = ((left.bottom() - y - 10.) / RESULT).max(1.) as usize;
        if room < total {
            room = ((left.bottom() - y - 36.) / RESULT).max(1.) as usize;
        }
        let sel = ui.app.way.sel.min(total.saturating_sub(1));
        let mut top = ui.app.way.top.min(total.saturating_sub(room));
        if sel < top {
            top = sel;
        } else if sel >= top + room {
            top = sel + 1 - room;
        }
        ui.app.way.top = top;
        if room < total {
            let t = format!(
                "{}–{} of {total} · the arrows, Page Up, Page Down or the wheel for the rest",
                top + 1,
                (top + room).min(total)
            );
            ui.text_in(
                &t,
                [lx, left.bottom() - 30.],
                12.,
                left.w - 36.,
                ink::DIM,
                Align::Left,
            );
        }
        for (k, f) in found.iter().enumerate().skip(top).take(room) {
            let Some(i) = ui.app.index_of(f.lens.key) else {
                continue;
            };
            let under = match why_text(&f.why) {
                t if t.is_empty() => f.lens.level.name().to_owned(),
                t => format!("{} · {t}", f.lens.level.name()),
            };
            let lit = k == ui.app.way.sel;
            lens_row(
                ui,
                i,
                f.lens,
                &under,
                Rect::new(lx - 8., y, left.w - 20., 46.),
                lit,
            );
            y += RESULT;
        }
    }
    // The order, on the right: the levels and their branches, then the shelf's lenses.
    let right = Rect::new(half + 8., 64., w - half - 24., h - 80.);
    ui.panel(right, PANEL, 0.92);
    let rx = right.x + 18.;
    ui.bold(
        "Order, from mathematics up",
        rx,
        right.y + 14.,
        20.,
        ink::INK,
        Align::Left,
    );
    let shelves = universe::shelves();
    let sw = (right.w * 0.3).clamp(190., 250.);
    let row_h = ((right.h - 60.) / shelves.len().max(1) as f32).clamp(14., 24.);
    let size = (row_h * 0.6).clamp(10., 13.5);
    let mut sy = right.y + 52.;
    let mut level = "";
    for (s, (numeral, name)) in shelves.iter().enumerate() {
        let a = Action::Topic(s);
        let r = Rect::new(rx - 8., sy - 2., sw, row_h);
        let open = s == ui.app.way.shelf;
        if open {
            ui.panel(r, RAISED, 0.95);
        } else if ui.hovered(a) {
            ui.panel(r, HOVER, 0.9);
        }
        ui.hit(r, a);
        let n = ui.app.shelf_lenses(s).len();
        let label = if *numeral != level {
            level = numeral;
            format!("{numeral}  {name}")
        } else {
            format!("    {name}")
        };
        let label = ui.fit(&label, size, sw - 40.);
        let c = if open { ink::INK } else { ink::MUTED };
        ui.text(&label, rx, sy, size, c, Align::Left);
        ui.text(
            &n.to_string(),
            rx + sw - 16.,
            sy,
            size,
            ink::DIM,
            Align::Right,
        );
        sy += row_h;
    }
    // The open shelf's lenses, in order, in as many columns as they need.
    let list = ui.app.shelf_lenses(ui.app.way.shelf);
    let lx2 = rx + sw + 8.;
    let lw = right.right() - lx2 - 12.;
    let step = 26.;
    let rows = ((right.h - 60.) / step).max(1.) as usize;
    let cols = list.len().div_ceil(rows).max(1);
    let cw = lw / cols as f32;
    let keyed = q.trim().is_empty();
    for (k, i) in list.iter().enumerate() {
        let Some(l) = ui.app.lenses.get(*i).copied() else {
            continue;
        };
        let (c, r) = (k / rows, k % rows);
        let r = Rect::new(
            lx2 + cw * c as f32,
            right.y + 50. + step * r as f32,
            cw - 6.,
            step - 2.,
        );
        let a = Action::Open(*i);
        let lit = keyed && k == ui.app.way.sel;
        if lit {
            ui.panel(r, RAISED, 0.95);
        } else if ui.hovered(a) {
            ui.panel(r, HOVER, 0.9);
        }
        ui.hit(r, a);
        ui.under
            .disc([r.x + 10., r.y + step / 2.], 3.5, l.level.color(), 1., 0.6);
        // Each title whole: smaller where the column is narrow for it.
        let t = short_title(l.title);
        let size = (13. * (r.w - 26.) / ui.width(t, 13.).max(1.)).clamp(10.5, 13.);
        let t = ui.fit(t, size, r.w - 26.);
        ui.text(&t, r.x + 20., r.y + 4., size, ink::MUTED, Align::Left);
    }
}
