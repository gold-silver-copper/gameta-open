//! Panels and widgets over the map. A widget records what a click on it
//! means in the call that draws it, so what is seen and what is hit are
//! one; whatever lies on a panel never reaches the map.
//!
//! Lay out in units: the window is always [`Ui::height`] = 900 or a little
//! more units high, however many pixels it has.

use crate::text::{Face, Paint};
use engine::geo::ProjView;
use gpu::{Color, Rect, rgb};
use std::collections::HashMap;
use window::{Button, Input, MouseButton};

/// How panels and widgets look.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub face: Face,
    /// Buttons, headings.
    pub strong: Face,
    /// The size of text where none is given.
    pub size: f32,
    pub radius: f32,
    /// A panel from its top to its foot, and its edge.
    pub panel: [Color; 2],
    pub edge: Color,
    pub text: Color,
    pub dim: Color,
    pub accent: Color,
    /// Text on the accent.
    pub on_accent: Color,
    pub shadow: Color,
}

impl Theme {
    /// Lamplight on dark blue steel.
    pub const NIGHT: Theme = Theme {
        face: Face::Sans,
        strong: Face::Bold,
        size: 16.0,
        radius: 5.0,
        panel: [rgba(0x18222f, 0.95), rgba(0x101823, 0.95)],
        edge: rgba(0x4a5a70, 0.7),
        text: rgb(0xe9edf2),
        dim: rgb(0x9babbd),
        accent: rgb(0xf0b352),
        on_accent: rgb(0x1a1408),
        shadow: rgba(0x000000, 0.45),
    };
    /// Ink on paper.
    pub const PAPER: Theme = Theme {
        face: Face::Serif,
        strong: Face::SerifBold,
        size: 17.0,
        radius: 2.0,
        panel: [rgba(0xf3e8cf, 0.97), rgba(0xe6d7b7, 0.97)],
        edge: rgba(0x6b5335, 0.75),
        text: rgb(0x2a2016),
        dim: rgb(0x6d5b44),
        accent: rgb(0x8c2f1f),
        on_accent: rgb(0xfbf3e0),
        shadow: rgba(0x1c1208, 0.40),
    };
    /// Wet clay and bronze.
    pub const CLAY: Theme = Theme {
        face: Face::Serif,
        strong: Face::SerifBold,
        size: 17.0,
        radius: 9.0,
        panel: [rgba(0xb98a62, 0.98), rgba(0x9c6f4b, 0.98)],
        edge: rgba(0x4f2f1a, 0.8),
        text: rgb(0x24140a),
        dim: rgb(0x55381f),
        accent: rgb(0x1f4e8c),
        on_accent: rgb(0xf4e6cf),
        shadow: rgba(0x1a0c04, 0.45),
    };
}

/// `0xRRGGBB` and its opacity.
pub const fn rgba(rgb: u32, alpha: f32) -> Color {
    Color { rgb, alpha }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Centre,
    Right,
}

/// How a button stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Plain,
    /// Chosen.
    On,
    /// Cannot be pressed now (a press on it does nothing).
    Off,
}

/// What a place on the screen does.
#[derive(Clone, Debug)]
enum What<A> {
    Block,
    Press(A),
    /// A press on the map's own things: a drag from it still moves the map.
    Spot(A),
    Slide(A),
    List(&'static str),
    Bar(&'static str),
}

#[derive(Clone, Debug)]
struct Hit<A> {
    rect: Rect,
    what: What<A>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Scroll {
    /// Units scrolled down, of at most `most`; the list's height.
    at: f32,
    most: f32,
    shown: f32,
}

/// What the player did to a widget.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Did<A> {
    Press(A),
    Slide(A, f32),
}

/// A name to write on the map.
#[derive(Clone, Debug)]
pub struct Name {
    pub at: (f64, f64),
    pub text: String,
    pub size: f32,
    pub face: Face,
    pub colour: Color,
    /// Written round it so that it reads on any ground; alpha 0 for none.
    pub halo: Color,
    /// Of two names that would touch, the higher is written.
    pub rank: f32,
    /// From its place to its middle, units right and down.
    pub offset: [f32; 2],
}

impl Name {
    /// `text` in ink over a pale halo, centred on (lat, lon).
    pub fn new(at: (f64, f64), text: impl Into<String>, size: f32, colour: Color) -> Name {
        Name {
            at,
            text: text.into(),
            size,
            face: Face::Serif,
            colour,
            halo: rgba(0, 0.0),
            rank: size,
            offset: [0.0; 2],
        }
    }

    /// The same under a mark `r` units round the place.
    pub fn under(mut self, r: f32) -> Name {
        self.offset = [0.0, r + self.size * 0.62];
        self
    }
}

/// The screen over the map, drawn afresh each frame.
pub struct Ui<A> {
    /// For drawing of a game's own, in the same units.
    pub paint: Paint,
    pub theme: Theme,
    size: [f32; 2],
    /// The map's picture, pixels, and its view this frame.
    map: Option<([u32; 2], ProjView)>,
    cursor: Option<[f32; 2]>,
    hits: Vec<Hit<A>>,
    /// What the mouse went down on, and still holds.
    held: Option<Hit<A>>,
    scrolls: HashMap<&'static str, Scroll>,
    tip: Option<([f32; 2], String)>,
    /// Where names are this frame.
    names: Vec<Rect>,
    /// This frame's buttons by what is written on them, for scripts.
    buttons: Vec<(String, Rect)>,
}

impl<A: Clone> Ui<A> {
    pub fn new(theme: Theme) -> Ui<A> {
        Ui {
            paint: Paint::default(),
            theme,
            size: [1600.0, 900.0],
            map: None,
            cursor: None,
            hits: Vec::new(),
            held: None,
            scrolls: HashMap::new(),
            tip: None,
            names: Vec::new(),
            buttons: Vec::new(),
        }
    }

    /// Pixels in a unit for a window of `size` pixels.
    pub(crate) fn scale_of(size: [u32; 2]) -> f32 {
        // (900 units high; more where the window is narrower than 4:3.)
        let [w, h] = size.map(|v| v as f32);
        (h / 900.0).min(w / 1200.0).max(0.5)
    }

    pub(crate) fn begin(&mut self, px: [u32; 2], view: ProjView) {
        let scale = Self::scale_of(px);
        self.paint.begin(scale);
        self.size = px.map(|v| v as f32 / scale);
        self.map = Some((px, view));
        self.hits.clear();
        self.names.clear();
        self.buttons.clear();
        self.tip = None;
    }

    /// Draws what goes over everything: the tooltip.
    pub(crate) fn end(&mut self) {
        let Some(([x, y], text)) = self.tip.take() else {
            return;
        };
        let t = self.theme;
        let size = t.size * 0.94;
        let lines = self.paint.wrap(&text, size, t.face, 340.0);
        let wide = lines
            .iter()
            .map(|l| self.paint.width(l, size, t.face))
            .fold(0.0, f32::max);
        let step = self.paint.line_height(size);
        let (w, h) = (wide + 20.0, step * lines.len() as f32 + 14.0);
        let left = (x + 16.0).min(self.size[0] - w - 6.0).max(6.0);
        let below = y + 20.0;
        let top = if below + h > self.size[1] - 6.0 {
            (y - h - 10.0).max(6.0)
        } else {
            below
        };
        let r = Rect::new(left, top, w, h);
        self.back(r);
        for (i, l) in lines.iter().enumerate() {
            let y = top + 7.0 + step * i as f32;
            self.paint.text(left + 10.0, y, l, size, t.face, t.text);
        }
    }

    /// Units across.
    pub fn width(&self) -> f32 {
        self.size[0]
    }

    /// Units down.
    pub fn height(&self) -> f32 {
        self.size[1]
    }

    /// The whole window.
    pub fn whole(&self) -> Rect {
        Rect::new(0.0, 0.0, self.size[0], self.size[1])
    }

    /// The mouse, in units.
    pub fn cursor(&self) -> Option<[f32; 2]> {
        self.cursor
    }

    /// Where (lat, lon) is on the screen, in units; `None` behind the globe
    /// or well outside the window.
    pub fn at(&self, lat: f64, lon: f64) -> Option<[f32; 2]> {
        let (px, view) = self.map.as_ref()?;
        let s = self.paint.scale();
        Some(view.screen(*px, lat, lon, 0.0)?.map(|v| v / s))
    }

    /// How many units `km` on the ground span at (lat, lon).
    pub fn km(&self, lat: f64, lon: f64, km: f64) -> f32 {
        let d = km / 111.2;
        let other = if lat > 0.0 { lat - d } else { lat + d };
        match (self.at(lat, lon), self.at(other, lon)) {
            (Some(a), Some(b)) => (a[0] - b[0]).hypot(a[1] - b[1]),
            _ => 0.0,
        }
    }

    fn hit(&mut self, rect: Rect, what: What<A>) {
        let rect = self.paint.visible(rect);
        if rect.w > 0.0 && rect.h > 0.0 {
            self.hits.push(Hit { rect, what });
        }
    }

    fn over(&self, r: Rect) -> bool {
        let r = self.paint.visible(r);
        self.cursor.is_some_and(|[x, y]| r.contains((x, y)))
    }

    fn back(&mut self, r: Rect) {
        let t = self.theme;
        let low = Rect::new(r.x, r.y + 3.0, r.w, r.h);
        let p = &mut self.paint;
        p.shape(low, t.radius, [t.shadow, t.shadow], 14.0, 0.0);
        p.shape(r, t.radius, t.panel, 0.0, 0.0);
        p.frame(r, t.radius, 1.0, t.edge);
    }

    /// A panel: its ground, and a wall to clicks. What is left inside its
    /// margin.
    pub fn panel(&mut self, r: Rect) -> Rect {
        self.block(r);
        self.back(r);
        r.shrink(12.0)
    }

    /// Keeps clicks on `r` from the map, drawing nothing.
    pub fn block(&mut self, r: Rect) {
        self.hit(r, What::Block);
    }

    /// Dims everything drawn so far, closes it to clicks, and opens a panel
    /// `w` x `h` in the middle; what is left inside its margin.
    pub fn modal(&mut self, w: f32, h: f32) -> Rect {
        self.hits.clear();
        self.buttons.clear();
        self.tip = None;
        let all = self.whole();
        self.block(all);
        self.paint.rect(all, 0.0, rgba(0x000000, 0.55));
        let (w, h) = (w.min(all.w - 20.0), h.min(all.h - 20.0));
        self.panel(Rect::new((all.w - w) * 0.5, (all.h - h) * 0.5, w, h))
    }

    /// One line of the theme's text in `r`, in its middle by height, cut
    /// with an ellipsis if it is too long.
    pub fn label(&mut self, r: Rect, s: &str, align: Align) {
        let t = self.theme;
        self.write(r, s, t.size, t.face, t.text, align);
    }

    /// The same in a size, face and colour of its own.
    pub fn write(&mut self, r: Rect, s: &str, size: f32, face: Face, c: Color, align: Align) {
        let s = self.paint.fit(s, size, face, r.w);
        let w = self.paint.width(&s, size, face);
        let x = match align {
            Align::Left => r.x,
            Align::Centre => r.x + (r.w - w) * 0.5,
            Align::Right => r.right() - w,
        };
        let y = self.paint.centred(r.y, r.h, size, face);
        self.paint.text(x, y, &s, size, face, c);
    }

    /// A heading in the theme's strong face, with a line under it.
    pub fn heading(&mut self, r: Rect, s: &str) {
        let t = self.theme;
        self.write(r, s, t.size * 1.2, t.strong, t.text, Align::Left);
        let y = r.bottom() - 1.0;
        self.paint.line([r.x, y], [r.right(), y], 1.0, t.edge);
    }

    /// Wrapped text in the theme's face from the top of `r`; its height.
    pub fn text(&mut self, r: Rect, s: &str) -> f32 {
        let t = self.theme;
        self.paint
            .paragraph(r.x, r.y, r.w, s, t.size, t.face, t.text)
    }

    /// A button; whether the mouse is over it.
    pub fn button(&mut self, r: Rect, s: &str, state: State, act: A) -> bool {
        let t = self.theme;
        let over = self.over(r);
        let down = over
            && self
                .held
                .as_ref()
                .is_some_and(|h| h.rect == self.paint.visible(r));
        let (ground, ink, edge) = match state {
            State::On => (t.accent, t.on_accent, t.accent),
            State::Off => (t.edge.with_alpha(0.12), t.dim.with_alpha(0.55), t.edge),
            State::Plain if down => (t.accent.with_alpha(0.45), t.text, t.accent),
            State::Plain if over => (t.accent.with_alpha(0.24), t.text, t.accent),
            State::Plain => (t.edge.with_alpha(0.22), t.text, t.edge),
        };
        self.paint.rect(r, t.radius, ground);
        self.paint.frame(r, t.radius, 1.0, edge);
        self.write(r.shrink(3.0), s, t.size, t.strong, ink, Align::Centre);
        let what = if state == State::Off {
            What::Block
        } else {
            What::Press(act)
        };
        self.hit(r, what);
        self.buttons.push((s.to_owned(), r));
        over
    }

    /// Makes `r` a button drawn by the caller; whether the mouse is over it.
    pub fn press(&mut self, r: Rect, act: A) -> bool {
        self.hit(r, What::Press(act));
        self.over(r)
    }

    /// A thing on the map (a town, a ship) `r` units round `at`: a click on
    /// it is `act`, a drag from it still moves the map or draws. Draw the
    /// thing first; whether the mouse is over it.
    pub fn spot(&mut self, at: [f32; 2], r: f32, act: A) -> bool {
        let rect = Rect::new(at[0] - r, at[1] - r, 2.0 * r, 2.0 * r);
        self.hit(rect, What::Spot(act));
        self.over(rect)
            && self
                .top()
                .is_some_and(|h| h.rect == self.paint.visible(rect))
    }

    /// A slider at `value` (0..1), named on the left with `shown` on the
    /// right; as it moves the game gets [`crate::Event::Slide`].
    pub fn slider(&mut self, r: Rect, name: &str, value: f32, shown: &str, act: A) {
        let t = self.theme;
        let mut r = r;
        let words = r.take_top(r.h * 0.6);
        self.write(words, name, t.size, t.face, t.text, Align::Left);
        self.write(words, shown, t.size, t.strong, t.accent, Align::Right);
        let track = Rect::new(r.x + 7.0, r.y + r.h * 0.5 - 2.0, r.w - 14.0, 4.0);
        let v = value.clamp(0.0, 1.0);
        self.paint.rect(track, 2.0, t.edge.with_alpha(0.45));
        self.paint.rect(
            Rect::new(track.x, track.y, track.w * v, track.h),
            2.0,
            t.accent,
        );
        let knob = [track.x + track.w * v, track.y + 2.0];
        let over = self.over(r);
        self.paint.disc(knob, 7.0, t.accent);
        self.paint.disc(
            knob,
            if over { 3.0 } else { 4.5 },
            t.panel[1].with_alpha(1.0),
        );
        self.hit(Rect::new(track.x, r.y, track.w, r.h), What::Slide(act));
    }

    /// `count` rows `row` high in `r`, scrolled by the wheel or the bar;
    /// `each` draws the rows that show. Its place is kept under `id`.
    pub fn list(
        &mut self,
        id: &'static str,
        r: Rect,
        row: f32,
        count: usize,
        mut each: impl FnMut(&mut Ui<A>, usize, Rect),
    ) {
        let tall = row * count as f32;
        let most = (tall - r.h).max(0.0);
        let s = self.scrolls.entry(id).or_default();
        s.at = s.at.clamp(0.0, most);
        s.most = most;
        s.shown = r.h;
        let at = s.at;
        self.hit(r, What::List(id));
        let inner = if most > 0.0 { r.w - 12.0 } else { r.w };
        self.paint.clip(r);
        let first = (at / row).floor().max(0.0) as usize;
        for i in first..count {
            let y = r.y + row * i as f32 - at;
            if y >= r.bottom() {
                break;
            }
            each(self, i, Rect::new(r.x, y, inner, row));
        }
        self.paint.unclip();
        if most > 0.0 {
            let t = self.theme;
            let bar = Rect::new(r.right() - 7.0, r.y, 7.0, r.h);
            let long = (r.h * r.h / tall).max(24.0);
            let y = r.y + (r.h - long) * at / most;
            self.paint.rect(bar, 3.5, t.edge.with_alpha(0.2));
            let grip = Rect::new(bar.x, y, bar.w, long);
            self.paint.rect(grip, 3.5, t.dim.with_alpha(0.8));
            self.hit(bar, What::Bar(id));
        }
    }

    /// Scrolls the list `id` to its top or its foot.
    pub fn scroll_to(&mut self, id: &'static str, foot: bool) {
        let s = self.scrolls.entry(id).or_default();
        s.at = if foot { f32::MAX } else { 0.0 };
    }

    /// Shows `s` by the mouse while it is over `r`.
    pub fn tip(&mut self, r: Rect, s: &str) {
        if self.held.is_none()
            && self.over(r)
            && let Some(at) = self.cursor
        {
            self.tip = Some((at, s.to_owned()));
        }
    }

    /// Writes names on the map, the highest ranks first, leaving out what
    /// would touch another or run off the window. Call it before the panels.
    pub fn names(&mut self, names: &[Name]) {
        let mut order: Vec<&Name> = names.iter().collect();
        order.sort_by(|a, b| b.rank.total_cmp(&a.rank));
        let all = self.whole();
        for n in order {
            let Some([x, y]) = self.at(n.at.0, n.at.1) else {
                continue;
            };
            let (x, y) = (x + n.offset[0], y + n.offset[1]);
            let w = self.paint.width(&n.text, n.size, n.face);
            let h = self.paint.line_height(n.size);
            let r = Rect::new(x - w * 0.5, y - h * 0.5, w, h);
            let inside = r.x >= 0.0 && r.y >= 0.0 && r.right() <= all.w && r.bottom() <= all.h;
            let free = |o: &Rect| {
                let i = o.intersect(&r);
                i.w <= 0.0 || i.h <= 0.0
            };
            if !inside || !self.names.iter().all(free) {
                continue;
            }
            self.names.push(r);
            if n.halo.alpha > 0.0 {
                for [dx, dy] in [[-1.2, 0.0], [1.2, 0.0], [0.0, -1.2], [0.0, 1.2]] {
                    self.paint
                        .text(r.x + dx, r.y + dy, &n.text, n.size, n.face, n.halo);
                }
            }
            self.paint.text(r.x, r.y, &n.text, n.size, n.face, n.colour);
        }
    }

    // ------------------------------------------------------------ the mouse

    /// The last drawn thing under the mouse.
    fn top(&self) -> Option<&Hit<A>> {
        let [x, y] = self.cursor?;
        self.hits.iter().rev().find(|h| h.rect.contains((x, y)))
    }

    /// The mouse is over a panel or a widget, not over the map.
    pub fn covered(&self) -> bool {
        self.top().is_some_and(|h| !matches!(h.what, What::Spot(_)))
    }

    /// Whether the map is what is at pixel `at` (`None`: a panel is), and if
    /// so whether one of its own things is there ([`Ui::spot`]).
    pub(crate) fn map_at(&self, at: [f32; 2]) -> Option<bool> {
        let s = self.paint.scale();
        let [x, y] = at.map(|v| v / s);
        match self.hits.iter().rev().find(|h| h.rect.contains((x, y))) {
            None => Some(false),
            Some(h) => matches!(h.what, What::Spot(_)).then_some(true),
        }
    }

    /// The middle, in pixels, of the button that says `label`.
    pub(crate) fn button_at(&self, label: &str) -> Option<[f32; 2]> {
        let (_, r) = self.buttons.iter().rev().find(|b| b.0 == label)?;
        let s = self.paint.scale();
        Some([(r.x + r.w * 0.5) * s, (r.y + r.h * 0.5) * s])
    }

    /// The drag began on the map's thing and moved off: it is no click.
    pub(crate) fn let_go(&mut self) {
        self.held = None;
    }

    /// Reads the mouse against what the last frame drew. The wheel is used
    /// up where a panel is under it.
    pub(crate) fn input(&mut self, input: &mut Input) -> Vec<Did<A>> {
        let s = Self::scale_of(input.size);
        self.cursor = input.cursor.map(|c| c.map(|v| v / s));
        let mut did = Vec::new();
        for c in input
            .clicks
            .iter()
            .filter(|c| c.button == MouseButton::Left)
        {
            self.cursor = c.at.map(|p| p.map(|v| v / s));
            if c.down {
                self.held = self.top().cloned();
                self.drag(&mut did);
            } else if let Some(h) = self.held.take()
                && let What::Press(a) | What::Spot(a) = h.what
                && self.cursor.is_some_and(|[x, y]| h.rect.contains((x, y)))
            {
                did.push(Did::Press(a));
            }
        }
        self.cursor = input.cursor.map(|c| c.map(|v| v / s));
        if !input.held(Button::Mouse(MouseButton::Left)) {
            self.held = None;
        } else if input.cursor_delta != [0.0; 2] {
            self.drag(&mut did);
        }
        if self.covered() {
            let turned = std::mem::take(&mut input.wheel)[1];
            let at = self.cursor.unwrap_or_default();
            let under = self.hits.iter().rev().find_map(|h| match h.what {
                What::List(id) if h.rect.contains((at[0], at[1])) => Some(id),
                _ => None,
            });
            if let Some(l) = under.and_then(|id| self.scrolls.get_mut(id)) {
                l.at = (l.at - turned * 48.0).clamp(0.0, l.most);
            }
        }
        did
    }

    /// Moves what the mouse holds to where it is.
    fn drag(&mut self, did: &mut Vec<Did<A>>) {
        let (Some(h), Some([x, y])) = (&self.held, self.cursor) else {
            return;
        };
        let along = |at: f32, from: f32, long: f32| ((at - from) / long.max(1.0)).clamp(0.0, 1.0);
        match &h.what {
            What::Slide(a) => did.push(Did::Slide(a.clone(), along(x, h.rect.x, h.rect.w))),
            What::Bar(id) => {
                if let Some(s) = self.scrolls.get_mut(id) {
                    s.at = along(y, h.rect.y, h.rect.h) * s.most;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::geo::{Projection, Side};

    #[derive(Clone, Debug, PartialEq)]
    enum Act {
        Go,
        Level,
        Row(usize),
        Town,
    }

    fn drawn(ui: &mut Ui<Act>, f: impl FnOnce(&mut Ui<Act>)) {
        let view = ProjView::new(Side::new(Projection::EqualEarth, 0.0, 0.0));
        ui.begin([1600, 900], view);
        f(ui);
        ui.end();
    }

    fn screen(ui: &mut Ui<Act>) {
        ui.spot([800.0, 450.0], 10.0, Act::Town);
        ui.panel(Rect::new(0.0, 0.0, 300.0, 600.0));
        ui.button(
            Rect::new(20.0, 20.0, 100.0, 30.0),
            "Go",
            State::Plain,
            Act::Go,
        );
        ui.button(
            Rect::new(20.0, 60.0, 100.0, 30.0),
            "No",
            State::Off,
            Act::Go,
        );
        ui.slider(
            Rect::new(20.0, 100.0, 200.0, 40.0),
            "Tax",
            0.5,
            "50 %",
            Act::Level,
        );
        ui.list(
            "rows",
            Rect::new(20.0, 200.0, 200.0, 100.0),
            20.0,
            50,
            |ui, i, r| {
                ui.press(r, Act::Row(i));
            },
        );
    }

    fn click(ui: &mut Ui<Act>, at: [f32; 2]) -> Vec<Did<Act>> {
        let mut i = Input::default();
        i.size = [1600, 900];
        i.moved_to(at, true);
        i.press(Button::Mouse(MouseButton::Left));
        let mut did = ui.input(&mut i);
        i.seen();
        i.release(Button::Mouse(MouseButton::Left));
        did.extend(ui.input(&mut i));
        did
    }

    #[test]
    fn a_click_does_what_is_drawn_there() {
        let mut ui = Ui::new(Theme::NIGHT);
        drawn(&mut ui, screen);
        assert_eq!(click(&mut ui, [30.0, 30.0]), [Did::Press(Act::Go)]);
        assert_eq!(click(&mut ui, [30.0, 70.0]), [], "a button that is off");
        assert!(ui.covered());
        assert_eq!(click(&mut ui, [800.0, 450.0]), [Did::Press(Act::Town)]);
        assert!(!ui.covered(), "a town is the map's");
        let did = click(&mut ui, [120.0, 130.0]);
        assert!(matches!(&did[..], [Did::Slide(Act::Level, v)] if (v - 0.5).abs() < 0.02));
    }

    #[test]
    fn a_list_scrolls_and_shows_only_its_rows() {
        let mut ui = Ui::new(Theme::PAPER);
        drawn(&mut ui, screen);
        assert_eq!(click(&mut ui, [30.0, 205.0]), [Did::Press(Act::Row(0))]);
        assert_eq!(click(&mut ui, [30.0, 305.0]), [], "under the list");
        let mut i = Input::default();
        i.size = [1600, 900];
        i.wheel = [0.0, -5.0];
        i.moved_to([30.0, 250.0], true);
        ui.input(&mut i);
        assert_eq!(i.wheel, [0.0; 2], "the map does not zoom too");
        drawn(&mut ui, screen);
        assert_eq!(click(&mut ui, [30.0, 205.0]), [Did::Press(Act::Row(12))]);
        ui.scroll_to("rows", true);
        drawn(&mut ui, screen);
        assert_eq!(click(&mut ui, [30.0, 295.0]), [Did::Press(Act::Row(49))]);
    }

    #[test]
    fn a_modal_closes_what_is_under_it() {
        let mut ui = Ui::new(Theme::CLAY);
        drawn(&mut ui, |ui| {
            screen(ui);
            let r = ui.modal(400.0, 200.0);
            ui.button(r, "Go", State::On, Act::Row(7));
        });
        assert_eq!(click(&mut ui, [30.0, 30.0]), []);
        assert_eq!(click(&mut ui, [800.0, 450.0]), [Did::Press(Act::Row(7))]);
    }

    #[test]
    fn names_never_touch() {
        let mut ui = Ui::new(Theme::PAPER);
        let ink = rgb(0x221100);
        let names: Vec<Name> = (0..40)
            .map(|i| {
                Name::new(
                    (
                        f64::from(i % 5) * 12.0 - 24.0,
                        f64::from(i / 5) * 12.0 - 40.0,
                    ),
                    "Trebizond",
                    18.0,
                    ink,
                )
            })
            .collect();
        drawn(&mut ui, |ui| ui.names(&names));
        assert!(ui.names.len() > 15, "{}", ui.names.len());
        for (i, a) in ui.names.iter().enumerate() {
            for b in ui.names.iter().skip(i + 1) {
                let c = a.intersect(b);
                assert!(c.w <= 0.0 || c.h <= 0.0);
            }
        }
    }
}
