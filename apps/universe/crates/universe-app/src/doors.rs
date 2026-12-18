//! The doors out of a lens and the way back: a letter of the law opens its quantity's page
//! (every pinned law a lens states in which the pack pins a letter to that quantity, from
//! mathematics up); the law opens its form's page (every pinned law of the same form, read by
//! the symbolic core, with each role's letter and the rewrite it needs); a row of a page
//! opens its lens. Back and Forward step through the places left, each kept whole: the
//! lens, its sliders and switches, the parts zoomed into and the camera, the page open.

use crate::text::Align;
use crate::view::{ACCENT, HOVER, INK_LINEAR, PANEL, Ui, short_title};
use crate::{Action, App, World};
use gpu::Rect;
use std::fmt::Write as _;
use universe::{Lens, Level, ink, short};

/// A page open over the picture.
#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    /// A quantity, by its concept in the pack.
    Quantity(u32),
    /// The form of a pinned law, by the law's key.
    Form(String),
}

/// A place the student was: everything that makes the screen what it was.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub lens: usize,
    pub values: Vec<f64>,
    pub inner: crate::ByPath<bool>,
    pub inner_values: crate::ByPath<f64>,
    pub path: Vec<usize>,
    pub running: bool,
    pub cam: crate::cam::Cam,
    pub view3d: bool,
    pub orbit: [f32; 3],
    pub focus: usize,
    pub page: Option<Page>,
    /// The page's first row shown (its scroll).
    pub page_at: usize,
    pub unfold: f32,
    pub node: Option<usize>,
    /// The guesses made on its lens, each by its question.
    pub guesses: Vec<(crate::say::Question, u8)>,
}

impl Place {
    /// The place as lines of text, to be kept between runs: each field's name, then its
    /// values (the lens by its key, a quantity's page by its concept's key in `pack`).
    pub fn to_text(&self, lenses: &[&'static Lens], pack: &atlas_format::Pack) -> String {
        let nums = |v: &[f64]| {
            v.iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let bits = |v: &[bool]| {
            v.iter()
                .map(|b| if *b { '1' } else { '0' })
                .collect::<String>()
        };
        let write_path = |s: &mut String, p: &[usize]| {
            if p.is_empty() {
                s.push('-');
            } else {
                for (i, n) in p.iter().enumerate() {
                    if i > 0 {
                        s.push('.');
                    }
                    let _ = write!(s, "{n}");
                }
            }
        };
        let mut s = String::with_capacity(256);
        let key = lenses.get(self.lens).map_or("", |l| l.key);
        let _ = writeln!(s, "lens {key}\nvalues {}", nums(&self.values));
        for (p, on) in &self.inner {
            s.push_str("inner ");
            write_path(&mut s, p);
            let _ = writeln!(s, " {}", bits(on));
        }
        for (p, v) in &self.inner_values {
            s.push_str("set ");
            write_path(&mut s, p);
            let _ = writeln!(s, " {}", nums(v));
        }
        s.push_str("path ");
        write_path(&mut s, &self.path);
        let _ = writeln!(
            s,
            "\ncam {} {} {}\nview3d {}\norbit {} {} {}\nfocus {}\nrunning {}\nunfold {}",
            self.cam.k,
            self.cam.off[0],
            self.cam.off[1],
            u8::from(self.view3d),
            self.orbit[0],
            self.orbit[1],
            self.orbit[2],
            self.focus,
            u8::from(self.running),
            self.unfold
        );
        if let Some(n) = self.node {
            let _ = writeln!(s, "node {n}");
        }
        match &self.page {
            Some(Page::Quantity(c)) => _ = writeln!(s, "page quantity {}", crate::quantity_key(pack, *c)),
            Some(Page::Form(f)) => _ = writeln!(s, "page form {f}"),
            None => {}
        }
        let _ = writeln!(s, "page_at {}", self.page_at);
        for (q, choice) in &self.guesses {
            s.push_str(&crate::say::guess_line(q, *choice));
        }
        s
    }

    /// A place read back from [`Place::to_text`]; none if no `lens` line names one of
    /// `lenses` (a line naming none is refused, and a later one naming one replaces it, as any
    /// line does). One pass: each line is read into a [`Line`] checked against the lens, and
    /// only such a line replaces what was read before it.
    pub fn from_text(
        text: &str,
        lenses: &[&'static Lens],
        pack: &atlas_format::Pack,
    ) -> Option<Place> {
        let lens = text
            .lines()
            .rev()
            .filter_map(|line| line.strip_prefix("lens "))
            .find_map(|k| lenses.iter().position(|l| l.key == k.trim()))?;
        let l = lenses.get(lens)?;
        let mut p = Place {
            lens,
            values: l.defaults(),
            inner: crate::ByPath::new(),
            inner_values: crate::ByPath::new(),
            path: Vec::new(),
            running: true,
            cam: crate::cam::Cam::HOME,
            view3d: true,
            orbit: [0., 0., 1.],
            focus: 0,
            page: None,
            page_at: 0,
            unfold: 0.,
            node: None,
            guesses: text
                .lines()
                .filter_map(|line| crate::say::read_guess(line, lenses))
                .filter(|(q, _)| q.0 == l.key)
                .collect(),
        };
        let reader = Reader {
            lens: l,
            model: std::cell::OnceCell::new(),
            pack,
        };
        // A save before the lens's own switches were kept by path: its last line is its own
        // entry, unless one is read.
        let mut old = None;
        for line in text.lines().filter_map(|t| reader.line(t)) {
            match line {
                Line::Values(v) => p.values = v,
                Line::Old(on) => old = Some(on),
                Line::Inner(at, on) => {
                    p.inner.insert(at, on);
                }
                Line::Set(at, v) => {
                    p.inner_values.insert(at, v);
                }
                Line::Path(at) => p.path = at,
                Line::Cam(c) => p.cam = c,
                Line::View3d(b) => p.view3d = b,
                Line::Orbit(o) => p.orbit = o,
                Line::Focus(n) => p.focus = n,
                Line::Running(b) => p.running = b,
                Line::Unfold(f) => p.unfold = f,
                Line::Node(n) => p.node = Some(n),
                Line::Page(page) => p.page = Some(page),
                Line::PageAt(n) => p.page_at = n,
            }
        }
        if let Some(on) = old.filter(|on| on.contains(&false)) {
            p.inner.entry(Vec::new()).or_insert(on);
        }
        Some(p)
    }
}

/// One line of a save, read whole into its field's type and checked against the lens: the
/// only thing that may replace what was read before it.
enum Line {
    Values(Vec<f64>),
    /// The lens's own switches as a save before they were kept by path wrote them.
    Old(Vec<bool>),
    Inner(Vec<usize>, Vec<bool>),
    Set(Vec<usize>, Vec<f64>),
    Path(Vec<usize>),
    Cam(crate::cam::Cam),
    View3d(bool),
    Orbit([f32; 3]),
    Focus(usize),
    Running(bool),
    Unfold(f32),
    Node(usize),
    Page(Page),
    PageAt(usize),
}

/// What a save's lines are checked against: the lens, its model at its start (made only if a
/// line needs it), the pack.
struct Reader<'a> {
    lens: &'static Lens,
    model: std::cell::OnceCell<Box<dyn universe::Model>>,
    pack: &'a atlas_format::Pack,
}

impl Reader<'_> {
    /// The lens's model at its start.
    fn model(&self) -> &dyn universe::Model {
        self.model.get_or_init(|| self.lens.start(0)).as_ref()
    }

    /// The lens of the part at `path` (the lens's own at the empty path), if it is there.
    fn part(&self, path: &[usize]) -> Option<&'static Lens> {
        if path.is_empty() {
            return Some(self.lens);
        }
        crate::at(self.model(), self.lens.key, path).and_then(|(k, _)| universe::lens(k))
    }

    /// The line `text`, read and checked; none if any word is outside its alphabet or its
    /// value outside what the app reaches, or the line is not this lens's.
    fn line(&self, text: &str) -> Option<Line> {
        let l = self.lens;
        let num = |x: &str| x.parse().ok().filter(|v: &f64| v.is_finite());
        let nums = |w: &[&str]| -> Option<Vec<f64>> { w.iter().map(|x| num(x)).collect() };
        let num32 = |x: &str| x.parse().ok().filter(|v: &f32| v.is_finite());
        let nums32 = |w: &[&str]| -> Option<Vec<f32>> { w.iter().map(|x| num32(x)).collect() };
        // (A line's words are never empty: an empty bit string leaves `inner` a word short.)
        let bits = |w: &str| -> Option<Vec<bool>> {
            w.chars()
                .map(|c| match c {
                    '0' => Some(false),
                    '1' => Some(true),
                    _ => None,
                })
                .collect()
        };
        let flag = |w: &str| bits(w).and_then(|b| (b.len() == 1).then(|| b.contains(&true)));
        // A path is `-` (the lens's own) or its indices joined by dots; anything else is none.
        let path = |w: &str| -> Option<Vec<usize>> {
            if w == "-" {
                Some(Vec::new())
            } else {
                w.split('.').map(|x| x.parse().ok()).collect()
            }
        };
        let w: Vec<&str> = text.split_whitespace().collect();
        let pack = self.pack;
        match w.as_slice() {
            // Settings of another shape than the lens's now are not this lens's.
            ["values", rest @ ..] => nums(rest)
                .filter(|v| crate::within(l.params, v))
                .map(Line::Values),
            ["on", rest @ ..] => bits(&rest.concat())
                .filter(|b| b.len() == l.switches.len())
                .map(Line::Old),
            // A part's switches and settings: only where the part is there, of its shape, each
            // setting inside its slider; the lens's own settings are its `values`.
            ["inner", at, b] => {
                let (at, on) = (path(at)?, bits(b)?);
                let part = self.part(&at)?;
                (on.len() == part.switches.len()).then_some(Line::Inner(at, on))
            }
            ["set", at, rest @ ..] => {
                let (at, v) = (path(at)?, nums(rest)?);
                let part = self.part(&at).filter(|_| !at.is_empty())?;
                crate::within(part.params, &v).then_some(Line::Set(at, v))
            }
            // A path to a part that is there (the lens's own, `-`, always is).
            ["path", at] => path(at)
                .filter(|at| self.part(at).is_some())
                .map(Line::Path),
            ["cam", rest @ ..] => match nums32(rest).as_deref() {
                Some(&[k, x, y]) => {
                    let c = crate::cam::Cam { k, off: [x, y] };
                    c.reachable().then_some(Line::Cam(c))
                }
                _ => None,
            },
            ["view3d", b] => flag(b).map(Line::View3d),
            ["orbit", rest @ ..] => match nums32(rest).as_deref() {
                Some(&[yaw, pitch, near])
                    if (-1.3..=1.).contains(&pitch) && near > 0. && near <= 2.5 =>
                {
                    Some(Line::Orbit([yaw, pitch, near]))
                }
                _ => None,
            },
            ["focus", n] => n.parse().ok().map(Line::Focus),
            ["running", b] => flag(b).map(Line::Running),
            ["unfold", f] => num32(f)
                .filter(|f| (0. ..=1.).contains(f))
                .map(Line::Unfold),
            // A card of the lens's own form.
            ["node", n] => {
                let cards = self.model().algebra().map_or(0, |a| a.run.form.nodes.len());
                n.parse().ok().filter(|n| *n < cards).map(Line::Node)
            }
            ["page", "quantity", key] => (0..pack.concepts.len())
                .filter_map(|c| u32::try_from(c).ok())
                .find(|c| crate::quantity_key(pack, *c) == *key)
                .map(|c| Line::Page(Page::Quantity(c))),
            ["page", "form", f] if l.formula == Some(*f) => {
                Some(Line::Page(Page::Form((*f).to_owned())))
            }
            ["page_at", n] => n.parse().ok().map(Line::PageAt),
            _ => None,
        }
    }
}

/// A place in the history: where the student was: the lens (none on the way in with no lens
/// behind it), and, within the session, the run left there (kept as it was; none where the run
/// went on under a page); the way in, as typed and picked, where it was open.
pub struct Stop {
    pub place: Option<Place>,
    pub world: Option<World>,
    pub way: Option<crate::way::Way>,
}

/// The most places kept each way.
const KEPT: usize = 64;

impl App {
    /// Where the student is now, if on a lens.
    pub fn place(&self) -> Option<Place> {
        let w = self.world.as_ref()?;
        Some(Place {
            lens: w.index,
            values: w.values.clone(),
            inner: w.inner.clone(),
            inner_values: w.inner_values.clone(),
            path: w.path.clone(),
            running: w.running,
            cam: self.cam_to,
            view3d: self.view3d,
            orbit: self.orbit,
            focus: self.focus,
            page: self.page.clone(),
            page_at: self.page_at,
            unfold: self.unfold_to,
            node: self.node,
            guesses: self
                .guesses
                .iter()
                .filter(|(q, _)| q.0 == w.lens.key)
                .map(|(q, c)| (q.clone(), *c))
                .collect(),
        })
    }

    /// Be at `p` again: with the run kept for it, else (from a place kept between sessions)
    /// a run made at its settings.
    pub fn restore(&mut self, p: Place, kept: Option<World>) {
        let Some(lens) = self.lenses.get(p.lens).copied() else {
            return;
        };
        let run = self.new_run();
        let mut w = kept.map_or_else(
            || Self::rebuilt(&p, lens, run),
            |mut w| {
                w.path = p.path.clone();
                w
            },
        );
        // Kept by another build: as far into the parts as they are there, on a slider there.
        while w.shown().is_none() && w.path.pop().is_some() {}
        self.focus = p.focus.min(w.sliders().0.params.len().saturating_sub(1));
        // The guesses on its lens as they were there.
        self.guesses.retain(|q, _| q.0 != lens.key);
        self.guesses.extend(p.guesses.iter().cloned());
        self.world = Some(w);
        self.screen = crate::Screen::Lens;
        self.cam = p.cam;
        self.cam_to = p.cam;
        self.view3d = p.view3d;
        self.orbit = p.orbit;
        self.page = p.page;
        self.page_at = p.page_at;
        self.unfold_to = p.unfold;
        self.unfold = p.unfold;
        self.node = p.node;
        self.zoom = 1.;
        self.grow_from = None;
        self.dirty = true;
    }

    /// A new run `run` of `lens` at the settings of place `p`.
    fn rebuilt(p: &Place, lens: &'static Lens, run: u64) -> World {
        let mut w = World::new(p.lens, lens, run);
        for (i, v) in p.values.iter().enumerate() {
            w.set(i, *v);
        }
        // The lens's and its parts' switches and settings, each checked against the lens
        // when the place was read: the lens's own switches first (one may start a part
        // again), then the parts' settings, then their switches (a part started again when it
        // is set is then switched as it was).
        let (own, parts): (Vec<_>, Vec<_>) = p.inner.iter().partition(|(path, _)| path.is_empty());
        let switch = |w: &mut World, switches: Vec<(&Vec<usize>, &Vec<bool>)>| {
            for (path, states) in switches {
                for (i, _) in states.iter().enumerate().filter(|(_, on)| !**on) {
                    w.toggle(path, i);
                }
            }
        };
        switch(&mut w, own);
        for (path, values) in &p.inner_values {
            if universe::change_inside(w.model.as_mut(), path, universe::Change::Set(values)) {
                w.inner_values.insert(path.clone(), values.clone());
            }
        }
        switch(&mut w, parts);
        w.path = p.path.clone();
        w.running = p.running;
        w
    }

    /// Go somewhere from a press or a key: where it leaves a place, the place is kept for
    /// Back (and what was ahead is dropped).
    pub fn go(&mut self, a: Action) {
        let leaves = matches!(
            a,
            Action::Open(_)
                | Action::Higher(_)
                | Action::Quantity(_)
                | Action::Form
                | Action::Close
                | Action::Find
        );
        let (place, way) = (self.place(), self.way_open());
        self.act(a);
        // The place left, with its run where the action put it aside for another.
        if leaves && (place.is_some() || way.is_some()) {
            let world = self.left.take();
            self.back.push(Stop { place, world, way });
            if self.back.len() > KEPT {
                self.back.remove(0);
            }
            self.forward.clear();
        }
    }

    /// The way in as it stands, where it is open.
    fn way_open(&self) -> Option<crate::way::Way> {
        (self.screen == crate::Screen::Way).then(|| self.way.clone())
    }

    /// Back to the place before, or on to the place after.
    pub fn step_history(&mut self, back: bool) {
        let Some(to) = (if back {
            self.back.pop()
        } else {
            self.forward.pop()
        }) else {
            return;
        };
        // The place here, with its run unless the run goes on at the place gone to: a stop
        // that kept no run of its own (a page's, or the place Back or Forward left) shares the
        // run shown on its lens, as that run now is (paused or moved under a page).
        let (place, way) = (self.place(), self.way_open());
        let stays = to.world.is_none()
            && to
                .place
                .as_ref()
                .is_some_and(|p| self.world.as_ref().is_some_and(|w| w.index == p.lens));
        let world = self.world.take();
        let (world, kept) = if stays {
            (None, world)
        } else {
            (world, to.world)
        };
        let other = if back {
            &mut self.forward
        } else {
            &mut self.back
        };
        if place.is_some() || way.is_some() {
            other.push(Stop { place, world, way });
        }
        match to.place {
            Some(p) => self.restore(p, kept),
            None => self.world = None,
        }
        if let Some(way) = to.way {
            self.way = way;
            self.screen = crate::Screen::Way;
        }
    }

    /// The pinned laws a lens states in which the quantity appears (worked out once).
    pub fn occurrences(&mut self, concept: u32) -> &[universe::relate::Occurrence] {
        let pack = &self.pack;
        self.quantities.entry(concept).or_insert_with(|| {
            universe::relate::quantity_occurrences(pack, atlas_format::ConceptId(concept))
        })
    }

    /// The family of a pinned law's form, if it has one (worked out once).
    pub fn family(&mut self, formula: &str) -> Option<&[universe::relate::Member]> {
        let pack = &self.pack;
        self.forms
            .entry(formula.to_owned())
            .or_insert_with(|| universe::relate::form_family(pack, formula))
            .as_deref()
    }
}

/// The page over the picture, in `r`.
pub fn page(ui: &mut Ui, world: &World, page: &Page, r: Rect) {
    ui.panel(r, PANEL, 0.95);
    ui.button(
        Rect::new(r.right() - 118., r.y + 12., 104., 32.),
        "Close",
        Action::Close,
        false,
    );
    match page {
        Page::Quantity(c) => quantity(ui, world, *c, r),
        Page::Form(f) => form(ui, world, f, r),
    }
}

/// A row of a page: the lens, its pinned law, the line under its title, and at the right
/// what the row says and from what.
struct Row<'a> {
    lens: &'a Lens,
    formula: &'a str,
    under: &'a str,
    right: (&'a str, &'a str),
}

/// A row of a page in `r` at `y`: its level's dot, the lens's title, the law as pinned, what
/// the row says at the right; a press opens the lens. Its height.
fn row(ui: &mut Ui, world: &World, row: &Row, r: Rect, y: f32) -> f32 {
    let Row {
        lens: l,
        formula,
        under,
        right,
    } = row;
    let h = ROW - 6.;
    let box_ = Rect::new(r.x + 8., y, r.w - 16., h);
    let here = l.key == world.lens.key;
    if let Some(i) = ui.app.index_of(l.key) {
        let a = Action::Open(i);
        if ui.hovered(a) || here {
            ui.panel(box_, HOVER, if here { 0.5 } else { 0.9 });
        }
        if !here {
            ui.hit(box_, a);
        }
    }
    let x = r.x + 20.;
    ui.under
        .disc([x + 4., y + 16.], 4., l.level.color(), 1., 0.6);
    let col = r.w * 0.34;
    let title = short_title(l.title);
    let ts = ui.shrink_bold(title, 15., col - 52.);
    let t = ui.fit(title, ts, col - 52.);
    ui.bold(
        &t,
        x + 16.,
        y + 6. + (15. - ts) * 0.5,
        ts,
        ink::INK,
        Align::Left,
    );
    ui.text_in(
        under,
        [x + 16., y + 30.],
        11.5,
        col - 52.,
        ink::MUTED,
        Align::Left,
    );
    // The law, as pinned, smaller where it is tall.
    let eq = (ui.app.pack.formula_index(formula)).map(|(i, f)| (i, f.equation.clone()));
    let rw = r.w * 0.2;
    if let Some((i, e)) = eq {
        let w = r.w - col - rw - 40.;
        ui.app
            .words
            .equation(i, &e, [r.x + col, y + 6.], 16., w, INK_LINEAR);
    }
    let rx = r.right() - 24.;
    let rs = ui.shrink_bold(right.0, 14., rw);
    let t = ui.fit(right.0, rs, rw);
    ui.bold(&t, rx, y + 8., rs, ink::INK, Align::Right);
    ui.text_in(right.1, [rx, y + 30.], 11., rw, ink::DIM, Align::Right);
    ui.under.line(
        [r.x + 16., y + h + 2.],
        [r.right() - 16., y + h + 2.],
        0.5,
        crate::view::LINE,
        1.,
        0.,
    );
    ROW
}

/// A row's height on a page, and a level's name over its rows.
const ROW: f32 = 64.;
const HEADER: f32 = 20.;
/// The line at a page's foot saying which rows are shown.
const FOOT: f32 = 26.;

/// How many of the rows of `levels` (each row's level) fit from `from` between `top` and the
/// foot of `r`, a level's name before the first and each new level.
fn fitting(levels: &[Level], from: usize, top: f32, bottom: f32) -> usize {
    let mut y = top;
    let mut last = None;
    let mut n = 0;
    for l in levels.iter().skip(from) {
        let need = ROW + if last != Some(*l) { HEADER } else { 0. };
        if y + need > bottom {
            break;
        }
        y += need;
        last = Some(*l);
        n += 1;
    }
    n
}

/// The rows of a page shown from its scroll (kept within what can be shown, every row
/// reachable), and, where not all fit, the line at its foot that says which: the first row
/// shown and how many.
fn shown(ui: &mut Ui, levels: &[Level], top: f32, r: Rect) -> (usize, usize) {
    let total = levels.len();
    let all = fitting(levels, 0, top, r.bottom() - 8.) == total;
    let bottom = if all {
        r.bottom() - 8.
    } else {
        r.bottom() - FOOT - 8.
    };
    // The last start that still fills the page.
    let last = (0..total)
        .rev()
        .take_while(|s| fitting(levels, *s, top, bottom) == total - s)
        .last()
        .unwrap_or(0);
    let from = ui.app.page_at.min(last);
    ui.app.page_at = from;
    let n = fitting(levels, from, top, bottom).max(1).min(total - from);
    if !all {
        let t = format!(
            "rows {}–{} of {total} · the wheel or Page Up, Page Down for the rest",
            from + 1,
            from + n
        );
        ui.text_in(
            &t,
            [r.x + 20., r.bottom() - FOOT],
            12.,
            r.w - 40.,
            ink::DIM,
            Align::Left,
        );
    }
    (from, n)
}

/// A quantity's page: every pinned law a lens states where the pack pins it, from
/// mathematics up, each with its letter there and its value on that lens.
fn quantity(ui: &mut Ui, world: &World, concept: u32, r: Rect) {
    let label = ui
        .app
        .pack
        .concept(atlas_format::ConceptId(concept))
        .map_or_else(String::new, |c| c.label.clone());
    let x = r.x + 20.;
    let w = ui.bold(&label, x, r.y + 16., 24., ink::INK, Align::Left);
    let kind = ui
        .app
        .pack
        .concept(atlas_format::ConceptId(concept))
        .map(|c| c.kind);
    let what = if kind == Some(atlas_format::ConceptKind::Constant) {
        "a constant"
    } else {
        "a quantity"
    };
    ui.text(what, x + w + 12., r.y + 24., 13., ink::MUTED, Align::Left);
    let occ = ui.app.occurrences(concept).to_vec();
    let constant = ui
        .app
        .pack
        .constants
        .iter()
        .find(|c| c.concept.0 == concept)
        .map(|c| (c.printed.clone(), c.unit.clone()));
    let laws = occ.len();
    let lenses: usize = occ.iter().map(|o| o.lenses.len()).sum();
    let sub = format!(
        "in {laws} pinned {} that {lenses} {} state, joined by the pack's symbol for it, from mathematics up",
        if laws == 1 { "law" } else { "laws" },
        if lenses == 1 { "lens" } else { "lenses" },
    );
    ui.text_in(&sub, [x, r.y + 52.], 12., r.w - 40., ink::DIM, Align::Left);
    // One row a lens (a law stated at several levels has a row at each).
    let rows = occ
        .iter()
        .flat_map(|o| o.lenses.iter().map(move |(l, s)| (*l, (o, *s))))
        .collect();
    level_rows(ui, rows, r, |ui, l, (o, slider), y| {
        let (value, how) = match slider.and_then(|i| l.params.get(i).map(|p| (i, p))) {
            Some((i, p)) => {
                let (v, how) = if l.key == world.lens.key {
                    (
                        world.values.get(i).copied().unwrap_or(p.start()),
                        "its slider, now",
                    )
                } else {
                    (p.start(), "its slider's start")
                };
                let v = crate::say::with_unit(short(v), &p.measure());
                (format!("{} = {v}", o.letter), how)
            }
            // A constant: its value as the pinned table prints it.
            None => match &constant {
                Some((printed, unit)) => (
                    format!("{} = {printed} {unit}", o.letter),
                    "the pinned constants' table",
                ),
                None => (o.letter.clone(), "no slider sets it there"),
            },
        };
        let under = format!("its letter there: {}", o.letter);
        let it = Row {
            lens: l,
            formula: &o.formula,
            under: &under,
            right: (&value, how),
        };
        row(ui, world, &it, r, y)
    });
}

/// The rows of a page under its head, a row a lens, from mathematics up as far as they fit
/// (from the page's scroll), a level's name over its first: each drawn by `draw` at its y,
/// which gives its height.
fn level_rows<T>(
    ui: &mut Ui,
    mut rows: Vec<(&'static Lens, T)>,
    r: Rect,
    mut draw: impl FnMut(&mut Ui, &'static Lens, T, f32) -> f32,
) {
    let mut y = r.y + 78.;
    let place = |l: &Lens| ui.app.index_of(l.key).unwrap_or(usize::MAX);
    rows.sort_by_key(|(l, _)| (l.level, place(l)));
    let levels: Vec<Level> = rows.iter().map(|(l, _)| l.level).collect();
    let (from, n) = shown(ui, &levels, y, r);
    let mut level = None;
    for (l, t) in rows.into_iter().skip(from).take(n) {
        if level != Some(l.level) {
            level = Some(l.level);
            let c = l.level.color();
            ui.bold(l.level.name(), r.x + 20., y, 12., c, Align::Left);
            y += HEADER;
        }
        y += draw(ui, l, t, y);
    }
}

/// A form's page: every pinned law of the form, from mathematics up, each with its roles and
/// the rewrite it needs.
fn form(ui: &mut Ui, world: &World, formula: &str, r: Rect) {
    let x = r.x + 20.;
    let w = ui.bold(
        "y = y₀ · e^(−r·t)",
        x,
        r.y + 16.,
        24.,
        ink::INK,
        Align::Left,
    );
    ui.text(
        "a form",
        x + w + 12.,
        r.y + 24.,
        13.,
        ink::MUTED,
        Align::Left,
    );
    let fam = ui
        .app
        .family(formula)
        .map(<[_]>::to_vec)
        .unwrap_or_default();
    let lenses: usize = fam.iter().map(|m| m.lenses.len()).sum();
    let sub = format!(
        "{} pinned laws of this form that {lenses} lenses state, each read by the symbolic core and checked at its points, from mathematics up",
        fam.len()
    );
    ui.text_in(&sub, [x, r.y + 52.], 12., r.w - 40., ink::DIM, Align::Left);
    let rows = fam
        .iter()
        .flat_map(|m| m.lenses.iter().map(move |l| (*l, m)))
        .collect();
    level_rows(ui, rows, r, |ui, l, m, y| {
        let s = &m.shape;
        let roles = format!(
            "y ↔ {}   y₀ ↔ {}   r ↔ {}   t ↔ {}",
            lowered(&s.y),
            lowered(&s.y0),
            lowered(&s.rate),
            lowered(&s.var)
        );
        let (rewrite, note) = match s.rewrites.first() {
            Some(rw) => (format!("rewrite: {}", lowered(rw)), "as rewritten"),
            None => ("as printed".to_owned(), "as printed"),
        };
        let checked = format!("checked at {} points", s.checked.0);
        let it = Row {
            lens: l,
            formula: &m.formula,
            under: &roles,
            right: (note, &checked),
        };
        let h = row(ui, world, &it, r, y);
        if !s.rewrites.is_empty() {
            // The rewrite named, under its row, in the accent.
            ui.text_in(
                &rewrite,
                [x + 16., y + h - 18.],
                11.5,
                r.w * 0.34 - 52.,
                ACCENT,
                Align::Left,
            );
        }
        h
    });
}

/// A letter's subscript lowered where it is a digit (N_0 as N₀); left as written otherwise
/// ([A]_t).
pub fn lowered(s: &str) -> String {
    // The digits: the type's lowered letters are too few to count on.
    const FROM: &str = "0123456789";
    const TO: &str = "₀₁₂₃₄₅₆₇₈₉";
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        let low = chars
            .peek()
            .and_then(|n| FROM.chars().position(|f| f == *n))
            .and_then(|k| TO.chars().nth(k));
        match (c, low) {
            ('_', Some(l)) => {
                out.push(l);
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}
