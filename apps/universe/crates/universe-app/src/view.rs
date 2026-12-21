//! What the screen shows, laid out fresh each frame in logical pixels: the map of the
//! universe, or a lens with its zoom ladder, its picture, its plot, its numbers and its
//! controls. Every place that can be pressed is recorded as it is drawn.
use crate::text::Align;
use crate::{Action, App, Screen, World};
use gpu::{Color, Rect, rgb};
use universe::{Level, Model, Plot, Rgb, Sprite, Stage, ink, short};

pub const GROUND: Color = rgb(0x060a14);
pub const INK_LINEAR: [f32; 3] = [0.80, 0.78, 0.71];
/// Half a slider's knob: the track starts and ends this far in.
pub const KNOB: f32 = 9.;

pub(crate) const PANEL: Rgb = [0.067, 0.094, 0.16];
pub(crate) const RAISED: Rgb = [0.10, 0.137, 0.22];
pub(crate) const HOVER: Rgb = [0.15, 0.196, 0.306];
pub(crate) const LINE: Rgb = [0.184, 0.231, 0.341];
pub(crate) const ACCENT: Rgb = [0.486, 0.776, 1.0];
pub(crate) const GOOD: Rgb = [0.37, 0.84, 0.61];
pub(crate) const BAD: Rgb = [1.0, 0.48, 0.48];

/// Linear RGB for the type, from sRGB.
fn lin(c: Rgb) -> [f32; 3] {
    c.map(|v| v.max(0.).powf(2.2))
}

pub struct Composed {
    pub under: Vec<Sprite>,
    pub stages: Vec<(Stage, Rect, Rect)>,
    pub plots: Vec<(Plot, Rect)>,
    pub over: Vec<Sprite>,
    pub tint: Color,
    /// The picture in three dimensions, where it replaces the stage, and its camera.
    pub solid: Option<(
        universe::solid::Solid,
        Rect,
        crate::solid::Camera,
        universe::Rgb,
    )>,
}

pub(crate) struct Ui<'a> {
    pub(crate) app: &'a mut App,
    pub(crate) under: Stage,
    pub(crate) over: Stage,
    pub(crate) stages: Vec<(Stage, Rect, Rect)>,
    pub(crate) plots: Vec<(Plot, Rect)>,
    pub(crate) solid: Option<(
        universe::solid::Solid,
        Rect,
        crate::solid::Camera,
        universe::Rgb,
    )>,
    /// How much larger the statements are set (the projector's view: larger).
    pub(crate) big: f32,
}

impl Ui<'_> {
    pub(crate) fn text(&mut self, t: &str, x: f32, y: f32, size: f32, c: Rgb, align: Align) -> f32 {
        self.app.words.put(t, [x, y], size, lin(c), align, false)
    }
    pub(crate) fn bold(&mut self, t: &str, x: f32, y: f32, size: f32, c: Rgb, align: Align) -> f32 {
        self.app.words.put(t, [x, y], size, lin(c), align, true)
    }
    pub(crate) fn width(&mut self, t: &str, size: f32) -> f32 {
        self.app.words.width(t, size, false)
    }
    /// A label cut to fit `w`, with an ellipsis (each cut kept, for the layout's tests).
    pub(crate) fn fit(&mut self, t: &str, size: f32, w: f32) -> String {
        if self.width(t, size) <= w {
            return t.to_owned();
        }
        self.app.cuts.push(t.to_owned());
        let mut s = String::with_capacity(t.len() + '…'.len_utf8());
        let mut fits = |this: &mut Self, end: usize| {
            s.clear();
            s.push_str(t.get(..end).unwrap_or_default());
            s.push('…');
            this.width(&s, size) <= w
        };
        let byte_at = |n| t.char_indices().nth(n).map_or(t.len(), |(i, _)| i);
        let end = if !t.contains('_') && !t.contains("×10^") {
            let (mut lo, mut hi) = (0, t.chars().count());
            while lo < hi {
                let mid = lo + (hi - lo).div_ceil(2);
                if fits(self, byte_at(mid)) { lo = mid; } else { hi = mid - 1; }
            }
            byte_at(lo)
        } else {
            t.char_indices().rev().map(|(i, _)| i).find(|&i| i == 0 || fits(self, i)).unwrap_or(0)
        };
        s.clear();
        s.push_str(t.get(..end).unwrap_or_default().trim_end());
        s.push('…');
        s
    }
    pub(crate) fn panel(&mut self, r: Rect, c: Rgb, alpha: f32) {
        fill(&mut self.under, r, 10., c, alpha, 0.);
    }
    /// The size a label is set at to fit `w` whole: `size`, or smaller down to seven tenths
    /// of it (a label still too wide is then cut by [`Ui::fit`]).
    pub(crate) fn shrink(&mut self, t: &str, size: f32, w: f32) -> f32 {
        let at = self.width(t, size);
        Self::shrunk(at, size, w)
    }
    /// The same for a bold label.
    pub(crate) fn shrink_bold(&mut self, t: &str, size: f32, w: f32) -> f32 {
        let at = self.app.words.width(t, size, true);
        Self::shrunk(at, size, w)
    }
    fn shrunk(at: f32, size: f32, w: f32) -> f32 {
        if at <= w || at <= 0. {
            return size;
        }
        (size * 0.98 * w / at).max(size * 0.66)
    }
    /// A label at the size that fits `w` whole (see [`Ui::shrink`]), cut only past that.
    pub(crate) fn text_in(
        &mut self,
        t: &str,
        [x, y]: [f32; 2],
        size: f32,
        w: f32,
        c: Rgb,
        align: Align,
    ) -> f32 {
        let s = self.shrink(t, size, w);
        let t = self.fit(t, s, w);
        // Smaller, the label keeps its middle where it was.
        self.text(&t, x, y + (size - s) * 0.5, s, c, align)
    }
    /// A place under the pointer lit, over what is drawn beneath it.
    pub(crate) fn lit(&mut self, r: Rect) {
        fill(&mut self.over, r, 6., HOVER, 0.55, 0.);
    }
    pub(crate) fn hit(&mut self, r: Rect, a: Action) {
        self.app.hits.push((r, a));
    }
    pub(crate) fn hovered(&self, a: Action) -> bool {
        self.app.hover == Some(a)
    }
    /// A button: its box, its label, its place to press.
    pub(crate) fn button(&mut self, r: Rect, label: &str, a: Action, lit: bool) {
        self.button_sized(r, label, a, lit, 15.);
    }
    /// A button with its label at `size`.
    pub(crate) fn button_sized(&mut self, r: Rect, label: &str, a: Action, lit: bool, size: f32) {
        let hot = self.hovered(a);
        let c = if hot { HOVER } else { RAISED };
        fill(&mut self.under, r, 8., c, 0.95, 0.);
        if lit {
            fill(&mut self.under, r, 8., ACCENT, 0.18, 0.4);
        }
        let col = if lit || hot { ink::INK } else { ink::MUTED };
        self.text(
            label,
            r.x + r.w / 2.,
            r.y + (r.h - size * 1.45) / 2. + 1.,
            size,
            col,
            Align::Middle,
        );
        self.hit(r, a);
    }
}

pub fn compose(app: &mut App) -> Composed {
    app.words.clear();
    app.hits.clear();
    app.cuts.clear();
    let mut ui = Ui {
        app,
        under: Stage::default(),
        over: Stage::default(),
        stages: Vec::new(),
        plots: Vec::new(),
        solid: None,
        big: 1.,
    };
    let tint = match ui.app.screen {
        Screen::Way => {
            crate::way::draw(&mut ui);
            rgb(0x6a7cff)
        }
        Screen::Lens => {
            lens(&mut ui);
            let c = ui
                .app
                .world
                .as_ref()
                .map_or(ink::COOL, |w| w.lens.level.color());
            let b = |v: f32| (v.clamp(0., 1.) * 255.) as u32;
            rgb(b(c[0]) << 16 | b(c[1]) << 8 | b(c[2]))
        }
    };
    film_strip(&mut ui);
    // With UNIVERSE_HITS: every place to press, once each time they change (for scripts).
    if ui.app.log_hits {
        // Each set begins with `hits`, so a script's driver knows which places are now.
        let now: String = std::iter::once("hits\n".to_owned())
            .chain(ui.app.hits.iter().map(|(r, a)| {
                format!(
                    "hit {} {:.0} {:.0} {:.0} {:.0}\n",
                    a.name(ui.app),
                    r.x + r.w / 2.,
                    r.y + r.h / 2.,
                    r.w,
                    r.h
                )
            }))
            .collect();
        if now != ui.app.hits_shown {
            ui.app.effects.push(crate::Effect::Log(now.clone()));
            ui.app.hits_shown = now;
        }
    }
    Composed {
        under: ui.under.sprites,
        stages: ui.stages,
        plots: ui.plots,
        over: ui.over.sprites,
        tint,
        solid: ui.solid,
    }
}

/// The film's timeline at the foot of the screen: the lenses around the playing one running
/// in small, the playing one framed, what is being taken away named, and how far the film
/// has come through the levels.
fn film_strip(ui: &mut Ui) {
    let [w, h] = ui.app.size;
    let Some(t) = ui.app.tour.take() else { return };
    let top = h - crate::STRIP;
    ui.under
        .rect([0., top], [w, h], 0., [0.03, 0.045, 0.085], 0.96, 0.);
    ui.under.line([0., top], [w, top], 0.6, LINE, 1., 0.);
    let n = t.order.len().max(1);
    let playing = t
        .order
        .get(t.at)
        .and_then(|(i, _)| ui.app.lenses.get(*i).copied());
    let mut x = 20.;
    x += ui.bold("the film", x, top + 6., 13., ink::INK, Align::Left) + 12.;
    x += ui.text(
        &format!("{} of {n}", (t.at + 1).min(n)),
        x,
        top + 6.,
        13.,
        ink::MUTED,
        Align::Left,
    ) + 16.;
    if let Some(l) = playing {
        x += ui.text(
            l.level.name(),
            x,
            top + 6.,
            13.,
            l.level.color(),
            Align::Left,
        ) + 10.;
        x += ui.bold(
            short_title(l.title),
            x,
            top + 6.,
            13.,
            ink::INK,
            Align::Left,
        ) + 18.;
    }
    if let (crate::Phase::Away, Some(l)) = (t.phase, playing)
        && let Some(name) = l.switches.first()
    {
        ui.over.ring([x + 5., top + 16.], 4.5, 1.4, BAD, 0.9, 0.4);
        ui.text(
            &format!("taken away: {name}"),
            x + 16.,
            top + 6.,
            13.,
            BAD,
            Align::Left,
        );
    } else if let (crate::Phase::Back, Some(l)) = (t.phase, playing)
        && let Some(name) = l.switches.first()
    {
        ui.over.disc([x + 5., top + 16.], 4.5, GOOD, 0.9, 0.6);
        ui.text(
            &format!("put back: {name}"),
            x + 16.,
            top + 6.,
            13.,
            GOOD,
            Align::Left,
        );
    }
    ui.text(
        "any key or click takes the controls",
        w - 20.,
        top + 6.,
        12.,
        ink::DIM,
        Align::Right,
    );
    // The lenses around the playing one.
    let cell = 124.;
    let fit = ((w - 32.) / cell).floor().max(1.) as usize;
    let first = t.at.saturating_sub(2).min(n.saturating_sub(fit));
    for (slot, k) in (first..(first + fit).min(n)).enumerate() {
        let Some((index, linked)) = t.order.get(k).copied() else {
            continue;
        };
        let Some(l) = ui.app.lenses.get(index).copied() else {
            continue;
        };
        let here = k == t.at;
        let r = Rect::new(18. + slot as f32 * cell, top + 28., 96., 56.);
        if here {
            ui.under.rect(
                [r.x - 3., r.y - 3.],
                [r.right() + 3., r.bottom() + 3.],
                6.,
                l.level.color(),
                0.9,
                0.9,
            );
        }
        fill(&mut ui.under, r, 4., [0.02, 0.03, 0.06], 1., 0.);
        if let Some((_, m)) = t.thumbs.iter().find(|(i, _)| *i == index) {
            let mut st = Stage::default();
            m.draw(&mut st);
            st.tags.clear();
            for sp in &mut st.sprites {
                sp.glow *= 0.5;
                if k < t.at {
                    sp.alpha *= 0.55;
                }
            }
            ui.stages.push((st, r, r));
        }
        // Built from the one before it: joined to it.
        if linked && slot > 0 {
            let y = r.y + r.h / 2.;
            ui.under.line(
                [r.x - (cell - 96.) + 2., y],
                [r.x - 2., y],
                1.2,
                l.level.color(),
                0.8,
                0.5,
            );
        }
        let name = ui.fit(short_title(l.title), 11., cell - 8.);
        let col = if here { ink::INK } else { ink::MUTED };
        ui.text(&name, r.x, r.bottom() + 1., 11., col, Align::Left);
        ui.hit(Rect::new(r.x, r.y, r.w, r.h + 16.), Action::Open(index));
    }
    // How far through the levels: one bar a level, as long as its share of the lenses.
    let (x0, x1) = (18., w - 18.);
    let mut from = 0usize;
    for level in Level::ALL {
        let count = t
            .order
            .iter()
            .filter(|(i, _)| ui.app.lenses.get(*i).is_some_and(|l| l.level == level))
            .count();
        if count == 0 {
            continue;
        }
        let a = x0 + (x1 - x0) * from as f32 / n as f32;
        let b = x0 + (x1 - x0) * (from + count) as f32 / n as f32;
        ui.under.line(
            [a + 2., h - 7.],
            [b - 2., h - 7.],
            1.6,
            level.color(),
            0.35,
            0.,
        );
        let done = t.at.saturating_sub(from).min(count);
        if done > 0 {
            let c = a + (b - a) * done as f32 / count as f32;
            ui.under.line(
                [a + 2., h - 7.],
                [c.max(a + 2.), h - 7.],
                1.6,
                level.color(),
                1.,
                0.6,
            );
        }
        from += count;
    }
    let head = x0 + (x1 - x0) * (t.at as f32 + 0.5) / n as f32;
    ui.over.disc([head, h - 7.], 4., ink::INK, 1., 0.8);
    ui.app.tour = Some(t);
}

/// A lens's title before its colon: the short name the map shows.
pub fn short_title(t: &str) -> &str {
    t.split(':').next().unwrap_or(t).trim()
}

fn lens(ui: &mut Ui) {
    let [w, h] = ui.app.room();
    let Some(world) = ui.app.world.take() else {
        return;
    };
    let trail = world.trail();
    let shown_key = trail.last().copied().unwrap_or(world.lens.key);
    let shown_lens = universe::lens(shown_key).unwrap_or(world.lens);
    // The bar: back to the universe, the zoom path, and at its right what is built on this
    // lens (out to it).
    // Back and Forward through the places left, then the way out.
    let mut x = 16.;
    if !ui.app.back.is_empty() {
        ui.button(Rect::new(x, 14., 86., 34.), "◂ Back", Action::Back, false);
        x += 94.;
    }
    if !ui.app.forward.is_empty() {
        ui.button(Rect::new(x, 14., 40., 34.), "▸", Action::Forward, false);
        x += 48.;
    }
    ui.button(Rect::new(x, 14., 80., 34.), "Find", Action::Find, false);
    let mut x = x + 96.;
    for (d, k) in trail.iter().enumerate() {
        let l = universe::lens(k).unwrap_or(world.lens);
        let last = d + 1 == trail.len();
        let t = short_title(l.title);
        let tw = ui.width(t, 15.);
        let r = Rect::new(x - 6., 16., tw + 12., 30.);
        if !last {
            if ui.hovered(Action::Depth(d)) {
                ui.panel(r, HOVER, 0.9);
            }
            ui.hit(r, Action::Depth(d));
        }
        ui.under.disc([x + 2., 31.], 4., l.level.color(), 1., 0.6);
        let col = if last { ink::INK } else { ink::MUTED };
        ui.text(t, x + 12., 20., 15., col, Align::Left);
        x += tw + 22.;
        if !last {
            ui.text("▸", x, 20., 15., ink::DIM, Align::Left);
            x += 18.;
        }
    }
    // The projector's view, one key (F5) or its button: the model and the law large.
    let label = if ui.app.present {
        "Present ✓"
    } else {
        "Present"
    };
    let pw = ui.width(label, 15.) + 30.;
    ui.button(
        Rect::new(w - pw - 16., 14., pw, 34.),
        label,
        Action::Present,
        ui.app.present,
    );
    if ui.app.present && ui.app.page.is_none() && world.build.is_none() {
        present(ui, &world, shown_lens);
        ui.app.world = Some(world);
        return;
    }
    // A lens made of a form shown flat is one board, its object and its formulas' cards (its
    // parts among them). Any lens: its picture (or board) at the top of the left; under it
    // the statements and the plot side by side; the chain from mathematics up along the
    // foot. Being put back together, its ingredients stand in a column at the left.
    let board = world.path.is_empty()
        && world.model.algebra().is_some()
        && !(ui.app.view3d && world.model.solid().is_some());
    let show_left = world.build.is_some();
    let left_w = 220.;
    let right_w = (w * 0.3).clamp(300., 420.);
    let sx = if show_left { left_w + 24. } else { 16. };
    let sw = (w - sx - right_w - 32.).max(300.);
    // The statements and the plot below the picture, at least this tall.
    let below = if h < 760. {
        // A short screen: the picture at its least, the statements the rest.
        h - 68. - 46. - 36. - 160.
    } else {
        (h * 0.45).clamp(340., 560.)
    };
    let (frame, stage_r) = if board {
        let r = Rect::new(sx, 68., sw, (h - 68. - 46. - below - 36.).max(200.));
        (r, r)
    } else {
        let sh = (sw / 1.6).min(h - 68. - 46. - below - 36.).max(160.);
        let fw = (sh * 1.6).min(sw);
        let frame = Rect::new(sx, 68., sw, sh);
        (frame, Rect::new(sx + (sw - fw) / 2., 68., fw, fw / 1.6))
    };
    let anchors = if show_left {
        made_of(ui, &world, Rect::new(16., 68., left_w, h - 84.))
    } else {
        Vec::new()
    };
    // A page open over the picture: in its place, down to the foot; the right column stays.
    if let Some(page) = ui.app.page.clone() {
        let r = Rect::new(sx, 68., sw, h - 68. - 44.);
        ui.app.page_rect = r;
        crate::doors::page(ui, &world, &page, r);
        ui.app.stage_rect = Rect::new(0., 0., 0., 0.);
        ui.app.frame_rect = Rect::new(0., 0., 0., 0.);
        crate::say::chain(ui, world.lens, sx, h - 30., w - 16.);
        right_column(ui, &world, shown_lens, right_w);
        ui.app.world = Some(world);
        return;
    }
    ui.panel(frame, [0.02, 0.03, 0.06], 0.92);
    fill(
        &mut ui.under,
        frame,
        10.,
        shown_lens.level.color(),
        0.025,
        0.,
    );
    // While the film's title is over the picture, the picture's own labels wait, so nothing
    // is written over anything. (Browsing, the title stands in the right column only.)
    let titled = ui.app.tour.is_some();
    picture(ui, &world, stage_r, frame, &anchors, !titled);
    // The pointer turns a picture in three dimensions anywhere in its frame, and grabs a flat
    // one in its own stage.
    ui.app.stage_rect = if ui.solid.is_some() { frame } else { stage_r };
    ui.app.frame_rect = frame;
    title_over(ui, shown_lens, frame);
    let by = frame.bottom() + 12.;
    let used = controls(ui, &world, sx, by, frame.right(), !show_left);
    // Under them: the statements, and beside them what the shown model measured against its
    // law, over time or over a range.
    let low_y = by + used + 14.;
    let low_h = (h - low_y - 40.).max(150.);
    let plot_w = (sw * 0.36).clamp(220., 460.);
    let say_w = sw - plot_w - 12.;
    // On a short screen the statements a little smaller, so they fit whole.
    ui.big = (h / 800.).clamp(0.85, 1.);
    crate::say::panel(ui, &world, Rect::new(sx, low_y, say_w, low_h));
    ui.big = 1.;
    let links_h = (low_h * 0.5).clamp(150., 260.);
    let lx = sx + say_w + 12.;
    if let Some((_, m)) = world.shown() {
        let plot = m.plot();
        plot_panel(
            ui,
            &plot,
            Rect::new(lx, low_y, plot_w, low_h - links_h - 10.),
        );
    }
    let links = Rect::new(lx, low_y + low_h - links_h, plot_w, links_h);
    crate::say::links(ui, &world, links);
    crate::say::chain(ui, world.lens, sx, h - 30., w - 16.);
    right_column(ui, &world, shown_lens, right_w);
    ui.app.world = Some(world);
}

/// The projector's view: the picture large on the left with its controls under it; on the
/// right the title, the law and the statements, all set larger, to be read from the back of a
/// room.
fn present(ui: &mut Ui, world: &World, shown_lens: &'static universe::Lens) {
    let [w, h] = ui.app.room();
    // Larger with the window, never so large that the statements leave a small one.
    let big = ((h / 800.).min(w / 1280.) * 1.3).clamp(1., 2.08);
    // The statements at least about 500 wide, so a small window does not wrap them past its foot.
    let left = (w * 0.56).min(w - 520.).floor();
    let frame = Rect::new(16., 68., left - 24., h - 68. - 64.);
    let stage_r = {
        let fw = frame.w.min(frame.h * 1.6);
        let fh = fw / 1.6;
        Rect::new(
            frame.x + (frame.w - fw) / 2.,
            frame.y + (frame.h - fh) / 2.,
            fw,
            fh,
        )
    };
    ui.panel(frame, [0.02, 0.03, 0.06], 0.92);
    picture(ui, world, stage_r, frame, &[], true);
    ui.app.stage_rect = if ui.solid.is_some() { frame } else { stage_r };
    ui.app.frame_rect = frame;
    let _ = controls(ui, world, 16., frame.bottom() + 14., frame.right(), false);
    // The right: the title, the law, the statements.
    let rx = left + 8.;
    let rw = w - rx - 16.;
    let mut y = 68.;
    let ts = ui.shrink_bold(shown_lens.title, 20. * big, rw);
    let title = ui.fit(shown_lens.title, ts, rw);
    ui.bold(&title, rx, y, ts, ink::INK, Align::Left);
    y += 34. * big;
    ui.big = big;
    y = law_card(ui, world, shown_lens, Rect::new(rx, y, rw, h));
    crate::say::panel(ui, world, Rect::new(rx, y - 8., rw, h - y - 8.));
    ui.big = 1.;
}

/// The right column: what it is, its law, the numbers, the sliders.
fn right_column(ui: &mut Ui, world: &World, shown_lens: &'static universe::Lens, right_w: f32) {
    let [w, h] = ui.app.room();
    // The right column: what it is, its law, the numbers, the sliders (and a board's plot).
    let rx = w - right_w - 16.;
    let mut y = 68.;
    let ts = ui.shrink_bold(shown_lens.title, 20., right_w - 8.);
    let title = ui.fit(shown_lens.title, ts, right_w - 8.);
    ui.bold(&title, rx, y + (20. - ts) * 0.5, ts, ink::INK, Align::Left);
    y += 32.;
    let scale = match shown_lens.scale {
        Some(e) => format!("{} · {}", shown_lens.level.name(), metres(e)),
        None => shown_lens.level.name().to_owned(),
    };
    ui.text(&scale, rx, y, 13., shown_lens.level.color(), Align::Left);
    y += 26.;
    let (set_lens, set_values) = world.sliders();
    y = law_card(ui, world, shown_lens, Rect::new(rx, y, right_w, h));
    // Where the starting values are printed.
    if let Some((_, key, values)) = universe::PRINTED
        .iter()
        .find(|(k, _, _)| *k == shown_lens.key)
        && let Some(s) = ui.app.pack.sources.iter().find(|s| s.key == *key)
    {
        let names: Vec<&str> = values.iter().map(|(n, _)| *n).collect();
        let line = format!("{} as printed in {}", names.join(", "), s.title);
        let line = ui.fit(&line, 11., right_w);
        ui.text(&line, rx, y - 6., 11., ink::DIM, Align::Left);
        if world.lens.params.len() > values.len() {
            ui.text(
                "other sliders: your settings",
                rx,
                y + 8.,
                11.,
                ink::DIM,
                Align::Left,
            );
            y += 14.;
        }
        y += 14.;
    }
    // The numbers: each measured beside what the law predicts; under them the sliders, and
    // on a board the plot in what is left.
    let sliders = 50. * set_lens.params.len() as f32 + if world.path.is_empty() { 0. } else { 20. };
    let bottom = numbers(
        ui,
        world,
        Rect::new(rx, y, right_w, (h - y - 44. - sliders).max(70.)),
    );
    y = bottom + 16.;
    // The sliders: the part's own when it can be set inside the running lens, else the lens's.
    if !world.path.is_empty() && !set_lens.params.is_empty() {
        let s = format!("set on {}", short_title(set_lens.title));
        let s = ui.fit(&s, 12., right_w);
        ui.text(&s, rx, y, 12., ink::DIM, Align::Left);
        y += 20.;
    }
    for (i, p) in set_lens.params.iter().enumerate() {
        let v = set_values.get(i).copied().unwrap_or(p.start());
        // Shared with the lens above: moving it moves the lens's own slider too.
        if let Some(high) = world.bound(i) {
            let s = format!("↔ {} above", high.name());
            ui.text(&s, rx + right_w, y - 12., 10., ink::DIM, Align::Right);
        }
        let focus = ui.app.focus == i;
        let sym = param_symbol(world, set_lens, i);
        let mut sx = rx;
        if !sym.is_empty() {
            // The letter as the law prints it: its subscript smaller and lower.
            let c = set_lens.level.color();
            let (base, sub) = sym.split_once('_').unwrap_or((sym, ""));
            sx += ui.bold(base, rx, y - 1., 14., c, Align::Left);
            if !sub.is_empty() {
                sx += ui.bold(sub, sx + 1., y + 4., 10., c, Align::Left) + 1.;
            }
            sx += 8.;
        }
        let name = slider_name(sym, p);
        let name = ui.fit(&name, 13., rx + right_w - sx - 60.);
        ui.text(
            &name,
            sx,
            y,
            13.,
            if focus { ink::INK } else { ink::MUTED },
            Align::Left,
        );
        ui.text(&short(v), rx + right_w, y, 13., ink::INK, Align::Right);
        let track = Rect::new(rx, y + 18., right_w, 24.);
        let f = p.fraction(v) as f32;
        let (x0, x1) = (track.x + KNOB, track.right() - KNOB);
        let ty = track.y + 12.;
        ui.under.line([x0, ty], [x1, ty], 2., LINE, 1., 0.);
        let kx = x0 + (x1 - x0) * f;
        let c = set_lens.level.color();
        ui.under.line([x0, ty], [kx, ty], 2., c, 0.9, 0.4);
        let hot = ui.hovered(Action::Slider(i)) || focus;
        ui.over.disc(
            [kx, ty],
            if hot { 8. } else { 6.5 },
            c,
            1.,
            if hot { 0.7 } else { 0.35 },
        );
        if focus {
            ui.over.ring([kx, ty], 11., 1.2, ink::INK, 0.8, 0.3);
        }
        ui.hit(track, Action::Slider(i));
        y += 50.;
    }
}

/// The words beside a slider's letter `sym`: its name and unit, each without that letter
/// again (Taylor's x₀ is named x₀: the letter alone).
pub fn slider_name(sym: &str, p: &universe::Param) -> String {
    let same = |w: &str| !sym.is_empty() && universe::letters::same(w, sym);
    let name = p.name();
    let name = match name.split_once(' ') {
        Some((first, rest)) if same(first) => rest,
        _ if same(name) => "",
        _ => name,
    };
    let unit = p.measure().symbol;
    let unit = if same(unit) { "" } else { unit };
    match (name.is_empty(), unit.is_empty()) {
        (true, true) => String::new(),
        (true, false) => format!("({unit})"),
        _ => crate::say::named(name, unit),
    }
}

/// The letter slider `i` of `l` is written with: its own, or, on a lens made of a form, the
/// form's name for that parameter.
pub fn param_symbol(world: &World, l: &universe::Lens, i: usize) -> &'static str {
    // Only the form of this lens (inside a held part, the part's form names its own sliders,
    // not the ones set on the lens that holds it).
    let model: Option<&dyn Model> = if l.key == world.lens.key {
        Some(world.model.as_ref())
    } else {
        world.shown().filter(|(k, _)| *k == l.key).map(|(_, m)| m)
    };
    match model {
        Some(m) => universe::relate::slider_letter(l, m, i),
        None => l.params.get(i).map_or("", |p| p.symbol()),
    }
}

/// The lens's title over the bottom of its picture while the film plays: the chapter and the
/// lens's name.
fn title_over(ui: &mut Ui, shown_lens: &universe::Lens, frame: Rect) {
    let Some(tour) = ui.app.tour.as_ref() else {
        return;
    };
    let fade = if matches!(tour.phase, crate::Phase::Run) {
        1.
    } else {
        0.7
    };
    let ch = Level::ALL
        .iter()
        .position(|v| *v == shown_lens.level)
        .unwrap_or(0);
    let numeral = ["I", "II", "III", "IV", "V", "VI"]
        .get(ch)
        .copied()
        .unwrap_or("");
    let y = frame.bottom() - 86.;
    let bg = [0.01, 0.015, 0.03];
    ui.over.rect(
        [frame.x, y - 10.],
        [frame.right(), frame.bottom()],
        10.,
        bg,
        0.8 * fade,
        0.,
    );
    ui.bold(
        &format!("{numeral} · {}", shown_lens.level.name()),
        frame.x + 24.,
        y,
        14.,
        ink::mix(bg, shown_lens.level.color(), fade),
        Align::Left,
    );
    let title = ui.fit(shown_lens.title, 30., frame.w - 48.);
    ui.bold(
        &title,
        frame.x + 24.,
        y + 24.,
        30.,
        ink::mix(bg, ink::INK, fade),
        Align::Left,
    );
}

/// Under the picture, from `x` at `y` to `right`: run, push, the ingredients that can be
/// taken away, and the way to take the lens apart and put it back together.
fn controls(ui: &mut Ui, world: &World, x: f32, by: f32, right: f32, build_here: bool) -> f32 {
    let top = by;
    let mut bx = x;
    let run = if world.running { "Pause" } else { "Run" };
    ui.button(
        Rect::new(bx, by, 84., 32.),
        run,
        Action::Pause,
        !world.running,
    );
    bx += 92.;
    if let Some(p) = world.lens.poke {
        let pw = ui.width(p, 15.) + 28.;
        ui.button(Rect::new(bx, by, pw, 32.), p, Action::Poke, false);
        bx += pw + 8.;
    }
    // Put it back together, at the right end, when it has ingredients and is not being built.
    let full = right;
    let mut right = right;
    if build_here
        && world.build.is_none()
        && world.path.is_empty()
        && !crate::ingredients(world.lens, world.model.as_ref()).is_empty()
    {
        let label = "B put back together";
        let bw = ui.width(label, 15.) + 28.;
        let r = Rect::new(right - bw, by, bw, 32.);
        ui.button(r, label, Action::Build, false);
        if ui.app.assembled.contains(world.lens.key) {
            ui.over.disc([r.x + 8., r.y + 16.], 3.5, GOOD, 1., 0.8);
        }
        right -= bw + 12.;
    }
    let (names, states) = world.switches();
    // The switches at a smaller size, and the holder's name shorter or gone, when the room
    // beside the picture is short.
    let chips = |ui: &mut Ui, size: f32| -> f32 {
        names
            .iter()
            .enumerate()
            .map(|(i, n)| ui.width(&format!("{} {n}", i + 1), size) + 48.)
            .sum()
    };
    let mut size = 14.;
    if !names.is_empty() {
        bx += 6.;
        let plain = ui.width("take away", 12.) + 8.;
        if bx + plain + chips(ui, 14.) > right {
            size = 12.;
        }
        let room = right - bx - chips(ui, size) - 8.;
        let word = if world.inside() { "inside" } else { "from" };
        let frame = ui.width(&format!("{word} , take away"), 12.);
        let s = if !world.path.is_empty() && room - frame >= 60. {
            let from = ui.fit(short_title(world.lens.title), 12., (room - frame).min(150.));
            format!("{word} {from}, take away")
        } else if room >= plain {
            "take away".to_owned()
        } else {
            String::new()
        };
        if !s.is_empty() {
            let w = ui.text(&s, bx, by + 8., 12., ink::DIM, Align::Left);
            bx += w + 8.;
        }
    }
    // The chips in a row, and on into a row under it where they do not all fit, each whole.
    let mut row = by;
    for (i, name) in names.iter().enumerate() {
        let on = states.get(i).copied().unwrap_or(true);
        let label = format!("{} {name}", i + 1);
        let mut pw = ui.width(&label, size) + 40.;
        if bx + pw > right && bx > x {
            row += 38.;
            bx = x;
            right = full;
        }
        let label = ui.fit(&label, size, right - bx - 40.);
        pw = pw.min(right - bx);
        let r = Rect::new(bx, row, pw, 32.);
        ui.button(r, "", Action::Switch(i), false);
        let c = if on { GOOD } else { BAD };
        ui.over.disc(
            [r.x + 15., r.y + 16.],
            5.,
            c,
            1.,
            if on { 0.8 } else { 0.3 },
        );
        if !on {
            ui.over.line(
                [r.x + 26., r.y + 16.],
                [r.right() - 10., r.y + 16.],
                0.9,
                BAD,
                0.8,
                0.,
            );
        }
        let col = if on { ink::INK } else { ink::MUTED };
        ui.text(&label, r.x + 26., r.y + 20. - size, size, col, Align::Left);
        bx += pw + 8.;
    }
    let by = row;
    // Away from here, what has been taken away deeper inside, named with the part it is in.
    let gone: Vec<String> = world
        .inner
        .iter()
        .filter(|(p, _)| !p.is_empty() && **p != world.path)
        .flat_map(|(p, states)| {
            let lens = world.part_lens(p);
            states
                .iter()
                .enumerate()
                .filter(|(_, on)| !**on)
                .filter_map(move |(i, _)| {
                    lens.and_then(|l| {
                        l.switches
                            .get(i)
                            .map(|s| format!("{s} ({})", short_title(l.title)))
                    })
                })
        })
        .collect();
    if !gone.is_empty() {
        let s = format!("inside, taken away: {}", gone.join(", "));
        ui.text_in(
            &s,
            [bx + 4., by + 8.],
            12.,
            (right - bx).max(80.),
            BAD,
            Align::Left,
        );
    }
    // The height the controls took: one row, or more.
    by - top + 32.
}

/// The law's card at the top of `r`: the pinned equation, under it each of its symbols with
/// its name and unit (a slider's own, a formula's, or the name the source gives it), the
/// source's glossary line and the credit. Returns where the card ends.
fn law_card(ui: &mut Ui, world: &World, shown_lens: &universe::Lens, r: Rect) -> f32 {
    let (rx, right_w, mut y) = (r.x, r.w, r.y);
    let k = ui.big;
    let Some(key) = shown_lens.formula else {
        return y;
    };
    let Some((i, f)) = ui.app.pack.formula_index(key).map(|(i, f)| (i, f.clone())) else {
        return y;
    };
    let e = f.equation.clone();
    let credit = ui
        .app
        .pack
        .passage(f.passage)
        .and_then(|p| ui.app.pack.source(p.source))
        .map(|s| format!("{} · {}", s.title, short_licence(&s.licence.name)))
        .unwrap_or_default();
    let [_, eh] = ui.app.words.equation(
        i,
        &e,
        [rx + 14., y + 8.],
        22. * k,
        right_w - 28.,
        INK_LINEAR,
    );
    let mut below = (eh - 2.).max(52.);
    let symbols: Vec<(String, String, Rgb)> = letters(&ui.app.pack, world, &f)
        .into_iter()
        .filter_map(|(letter, named)| named.map(|(text, c)| (letter, text, c)))
        .collect();
    // One column of letters, or two when there are many: each its letter (its subscript
    // smaller and lower), then its name.
    let cols = if symbols.len() > 5 && right_w >= 380. {
        2
    } else {
        1
    };
    let cw = (right_w - 28.) / cols as f32;
    // A long subscript (the Goldman potential's list of ions) shortened to its first part.
    let parts: Vec<(String, String)> = symbols
        .iter()
        .map(|(sym, _, _)| {
            let sym = sym.split(',').next().unwrap_or(sym);
            match sym.split_once('_') {
                Some((b, t)) => (b.to_owned(), t.to_owned()),
                None => (sym.to_owned(), String::new()),
            }
        })
        .collect();
    let col = parts
        .iter()
        .map(|(b, t)| 1.15 * (ui.width(b, 13. * k) + ui.width(t, 10. * k)))
        .fold(14f32, f32::max)
        .min(cw * 0.4)
        + 10.;
    let rows = symbols.len().div_ceil(cols);
    for (j, ((letter, text, c), (base, sub))) in symbols.iter().zip(&parts).enumerate() {
        let (cx, cy) = (
            rx + 14. + cw * (j / rows.max(1)) as f32,
            y + below + 17. * k * (j % rows.max(1)) as f32,
        );
        // A letter the pack pins to a quantity is a door: where else that quantity appears.
        let door = f
            .symbols
            .iter()
            .find(|s| &s.symbol == letter)
            .map(|s| s.concept.0);
        let mut cw = cw;
        if let Some(concept) = door {
            let n = ui.app.occurrences(concept).len();
            let a = Action::Quantity(concept);
            let row = Rect::new(cx - 6., cy - 1., cw - 4., 17. * k);
            if ui.hovered(a) {
                ui.lit(row);
            }
            ui.hit(row, a);
            let t = format!("in {n} ▸");
            let tw = ui.text(
                &t,
                row.right() - 4.,
                cy + 1.,
                11.5 * k,
                ACCENT,
                Align::Right,
            );
            cw -= tw + 8.;
        }
        let bw = ui.bold(base, cx, cy, 13. * k, *c, Align::Left);
        if !sub.is_empty() {
            let sub = ui.fit(sub, 10. * k, (col - 4. - bw).max(12.));
            ui.bold(&sub, cx + bw + 1., cy + 5. * k, 10. * k, *c, Align::Left);
        }
        ui.text_in(
            text,
            [cx + col, cy + 1.],
            12. * k,
            cw - col - 6.,
            ink::MUTED,
            Align::Left,
        );
    }
    below += 17. * k * rows as f32;
    if !symbols.is_empty() {
        below += 4.;
    }
    // The source's glossary line for what the equation states, word for word (two lines at
    // most, more when the equation has no symbols named), then the sources' names.
    let concept = f.concept;
    let from = ui.app.pack.passage(f.passage).map(|p| p.source);
    let gloss = ui
        .app
        .pack
        .passages
        .iter()
        .filter(|p| p.about.contains(&concept))
        .find_map(|p| {
            p.blocks.iter().find_map(|b| match b {
                atlas_format::Block::Definition { term, meaning } => {
                    let mut line = String::new();
                    atlas_format::plain(term, &mut line);
                    line.push_str(": ");
                    atlas_format::plain(meaning, &mut line);
                    Some((line, p.source))
                }
                _ => None,
            })
        });
    let mut credit = credit;
    if let Some((line, source)) = gloss {
        let most = 8;
        let lines = wrap(
            ui,
            &atlas_format::squeeze(&line),
            12. * k,
            right_w - 28.,
            most,
        );
        for l in &lines {
            ui.text(l, rx + 14., y + below, 12. * k, ink::MUTED, Align::Left);
            below += 16. * k;
        }
        below += 4.;
        if Some(source) != from
            && let Some(s) = ui.app.pack.source(source)
        {
            credit = format!("{credit} · {}", s.title);
        }
    }
    let lines = wrap(ui, &credit, 11. * k, right_w - 28., 3);
    for (n, l) in lines.iter().enumerate() {
        if n > 0 {
            below += 14. * k;
        }
        ui.text(l, rx + 14., y + below, 11. * k, ink::DIM, Align::Left);
    }
    // The law as a whole is a door too: the laws of its form.
    let family = ui.app.family(&f.key).map(<[_]>::len);
    if let Some(n) = family {
        below += 18.;
        let t = format!("its form, y = y₀ · e^(−r·t): {n} laws ▸");
        let tw = ui.width(&t, 12. * k);
        let r = Rect::new(rx + 8., y + below - 2., tw + 14., 18.);
        if ui.hovered(Action::Form) {
            ui.lit(r);
        }
        ui.hit(r, Action::Form);
        ui.text(&t, rx + 14., y + below, 12. * k, ACCENT, Align::Left);
    }
    ui.panel(Rect::new(rx, y, right_w, below + 22.), PANEL, 0.9);
    y += below + 34.;
    y
}

/// A point of a model's picture, in the pixels of the rectangle it is drawn in.
fn on(r: Rect, p: [f32; 2]) -> [f32; 2] {
    [
        r.x + p[0] / universe::WIDTH * r.w,
        r.y + p[1] / universe::HEIGHT * r.h,
    ]
}

/// The point of the picture drawn in `r` under a point `at` of the screen: [`on`] undone.
pub fn from_screen(r: Rect, at: [f32; 2]) -> [f32; 2] {
    [
        (at[0] - r.x) / r.w.max(1.) * universe::WIDTH,
        (at[1] - r.y) / r.h.max(1.) * universe::HEIGHT,
    ]
}

/// A rounded box filling `r` on `stage`: its corners' radius, its colour, how opaque, its glow.
pub(crate) fn fill(stage: &mut Stage, r: Rect, radius: f32, c: Rgb, alpha: f32, glow: f32) {
    stage.rect([r.x, r.y], [r.right(), r.bottom()], radius, c, alpha, glow);
}

/// The picture of what is shown. After a zoom it passes through the place where the part is
/// at work: the coarser picture grows about that place while the part's own picture opens
/// out of it (or, zooming out, closes back into it). At rest, each part's place is ringed
/// and tied by a thread to its running window on the ladder.
fn picture(
    ui: &mut Ui,
    world: &World,
    stage_r: Rect,
    frame: Rect,
    anchors: &[[f32; 2]],
    labels: bool,
) {
    let Some((shown_key, shown)) = world.shown() else {
        return;
    };
    let t = ease(ui.app.zoom);
    let opening = ui.app.zoom < 1.;
    let flat_lens = world.path.is_empty();
    let last_board = ui.app.board.take();
    let cam = ui.app.cam;
    // A label's size follows the zoom, within what stays readable.
    let put = |ui: &mut Ui, m: &dyn Model, r: Rect, alpha: f32, tags: bool| {
        let mut stage = Stage::default();
        m.draw(&mut stage);
        let k = r.w / stage_r.w.max(1.);
        // A lens made of a form: its board takes the whole of `r`, its units `r` high.
        let (texts, r) = match m.algebra().filter(|_| flat_lens) {
            Some(a) => {
                let vr = Rect::new(r.x, r.y, r.h * universe::WIDTH, r.h);
                let bw = r.w / r.h.max(1.);
                (board(ui, a, &mut stage, vr, bw, k, last_board.as_ref()), vr)
            }
            None => (Vec::new(), r),
        };
        for s in &mut stage.sprites {
            s.alpha *= alpha;
        }
        let labels = std::mem::take(&mut stage.tags);
        ui.stages.push((stage, r, frame));
        // The board's marks where they fall; one that would lie over another is left out (a
        // scale's numbers crowd when the board is small).
        let mut put: Vec<Rect> = Vec::new();
        for t in texts {
            let at = on(r, t.at);
            if !frame.contains((at[0], at[1])) {
                continue;
            }
            let size = label_px(t.size, k);
            let tw = ui.width(&t.text, size);
            let x0 = if t.end { at[0] - tw } else { at[0] };
            let b = Rect::new(x0, at[1], tw, size * 1.2);
            let clear = |o: &Rect| {
                b.x + b.w <= o.x + 1.5
                    || o.x + o.w <= b.x + 1.5
                    || b.y + b.h <= o.y + 1.5
                    || o.y + o.h <= b.y + 1.5
            };
            if !put.iter().all(clear) {
                continue;
            }
            put.push(b);
            let align = if t.end { Align::Right } else { Align::Left };
            ui.text(&t.text, at[0], at[1], size, t.color, align);
        }
        if !tags {
            return;
        }
        // Each label where the model put it, or a line down or up when another is there; kept
        // inside the frame, and left out when there is no free place for it.
        let size = label_px(13., k);
        let tries: Vec<[f32; 2]> = TAG_TRIES
            .iter()
            .map(|[x, y]| [*x, y * size / 13.])
            .collect();
        let mut taken: Vec<Rect> = Vec::new();
        for t in labels {
            let at = on(r, t.at);
            let at = [at[0], at[1] - 0.7 * size];
            if !frame.contains((at[0], at[1] + 8.)) {
                continue;
            }
            let w = ui.width(&t.text, size);
            let x0 = match t.anchor {
                universe::Anchor::Start => at[0],
                universe::Anchor::Middle => at[0] - w / 2.,
                universe::Anchor::End => at[0] - w,
            };
            let x0 = x0.clamp(frame.x + 2., (frame.right() - w - 2.).max(frame.x + 2.));
            let want = Rect::new(x0, at[1], w, size * 1.25);
            match free_place(&mut taken, want, &tries, frame) {
                Some(b) => {
                    ui.text(&t.text, b.x, b.y, size, t.color, Align::Left);
                }
                None if ui.app.log_labels => {
                    let line = format!("label left out: {} | {}\n", world.lens.key, t.text);
                    ui.app.effects.push(crate::Effect::Log(line));
                }
                None => {}
            }
        }
    };
    // Each part's place on the screen, when the picture is in three dimensions.
    let mut places: Option<Vec<Option<[f32; 2]>>> = None;
    let solid = if ui.app.view3d { shown.solid() } else { None };
    let n = world.path.len();
    // A part smaller than its place: the holder's picture round its window, the part's
    // place under the window's middle, fading as the part grows.
    let win = cam.rect(stage_r);
    if n > 0
        && cam.k < 1.
        && let Some((_, big)) = world
            .path
            .get(..n - 1)
            .and_then(|p| crate::at(world.model.as_ref(), world.lens.key, p))
        && let Some(i) = world.path.last().copied()
        && !(ui.app.view3d && big.solid().is_some())
    {
        let spot = big.spots().get(i).copied().flatten().unwrap_or([0.8, 0.5]);
        let share = [spot[0] / universe::WIDTH, spot[1] / universe::HEIGHT];
        let grow = cam.k / crate::cam::WINDOW;
        let (w, h) = (stage_r.w * grow, stage_r.h * grow);
        let mid = [win.x + win.w / 2., win.y + win.h / 2.];
        let wide = Rect::new(mid[0] - share[0] * w, mid[1] - share[1] * h, w, h);
        let s = ((cam.k - crate::cam::WINDOW) / (1. - crate::cam::WINDOW)).clamp(0., 1.);
        put(ui, big, wide, (1. - s).powi(3).max(0.08), false);
        let level = universe::lens(shown_key).map_or(Level::Mathematics, |l| l.level);
        let x0 = win.x.max(frame.x);
        let y0 = win.y.max(frame.y);
        let x1 = win.right().min(frame.right());
        let y1 = win.bottom().min(frame.bottom());
        ui.under.rect(
            [x0, y0],
            [x1, y1],
            6.,
            [0.02, 0.03, 0.06],
            0.4 + 0.6 * s,
            0.,
        );
        let outline = [[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]];
        ui.under
            .path(&outline, 0.8, level.color(), 0.7 * (1. - s), 0.4);
    }
    let drawn = match (ui.app.grow_from, solid.is_some()) {
        (Some(from), false) if opening && n == 0 => lerp_rect(from, stage_r, t),
        _ => win,
    };
    match solid {
        Some(solid) => {
            let tint = universe::lens(shown_key).map_or(ink::INK, |l| l.level.color());
            places = Some(solid3d(ui, solid, frame, labels, tint, cam.k));
        }
        None => put(
            ui,
            shown,
            drawn,
            if opening { 0.25 + 0.75 * t } else { 1. },
            labels && (!opening || t > 0.85),
        ),
    }
    // The frame itself grows out of what the lens was opened from, as a line of light.
    if let (Some(from), true) = (ui.app.grow_from, opening) {
        let r = lerp_rect(from, frame, t);
        let c = universe::lens(shown_key).map_or(ink::INK, |l| l.level.color());
        let a = 0.9 * (1. - t);
        for (p, q) in [
            ([r.x, r.y], [r.right(), r.y]),
            ([r.right(), r.y], [r.right(), r.bottom()]),
            ([r.right(), r.bottom()], [r.x, r.bottom()]),
            ([r.x, r.bottom()], [r.x, r.y]),
        ] {
            ui.over.line(p, q, 1.2, c, a, 0.8);
        }
    }
    ui.hit(frame, Action::Stage);
    // Each formula's card, to pick by the pointer; a part's card with its switch.
    if let Some((b, r)) = ui.app.board.clone() {
        let parts = shown.algebra().map_or(Vec::new(), |a| a.run.form.parts());
        let on_now = world.switches().1;
        for c in &b.cards {
            let (p, q) = (on(r, c.min), on(r, c.max));
            let card = Rect::new(p[0], p[1], q[0] - p[0], q[1] - p[1]);
            if !frame.contains((card.x + card.w / 2., card.y + card.h / 2.)) {
                continue;
            }
            ui.hit(card, Action::Card(c.node));
            let Some(k) = parts.iter().position(|&i| i == c.node) else {
                continue;
            };
            let at = [q[0] - 1., p[1] + 1.];
            let present = on_now.get(k).copied().unwrap_or(true);
            let a = Action::Switch(k);
            let hot = ui.hovered(a);
            let col = if present { ink::MUTED } else { ink::HOT };
            let size = label_px(13., cam.k);
            let rad = 8. * size / 13.;
            ui.over.disc(at, rad, [0.03, 0.05, 0.09], 1., 0.);
            ui.over.ring(
                at,
                rad,
                1.2,
                col,
                if hot { 1. } else { 0.75 },
                if hot { 0.6 } else { 0. },
            );
            ui.text(
                if present { "×" } else { "+" },
                at[0],
                at[1] - rad,
                size,
                col,
                Align::Middle,
            );
            ui.hit(
                Rect::new(
                    at[0] - rad - 1.,
                    at[1] - rad - 1.,
                    2. * rad + 2.,
                    2. * rad + 2.,
                ),
                a,
            );
        }
    }
    // Each part's place in the picture: where the zoom passes into it.
    let board = ui.app.board.as_ref().map(|(b, r)| (b.fit, *r));
    let spots: Vec<Option<[f32; 2]>> = places.unwrap_or_else(|| {
        shown
            .spots()
            .into_iter()
            .map(|s| {
                s.map(|s| match board {
                    Some((fit, r)) => on(r, fit.map(s)),
                    None => on(drawn, s),
                })
            })
            .collect()
    });
    ui.app.spots = spots.clone();
    if opening || cam.k < 1. {
        return;
    }
    // Ringed, and threaded to its window under "made of".
    let parts = shown.parts();
    for (i, (key, _)) in parts.iter().enumerate() {
        let level = universe::lens(key).map_or(Level::Mathematics, |l| l.level);
        let at = spots
            .get(i)
            .copied()
            .flatten()
            .filter(|q| frame.contains((q[0], q[1])));
        let a = Action::ZoomIn(i);
        let hot = ui.hovered(a);
        if let Some(at) = at {
            let r = if hot { 17. } else { 14. };
            ui.over.ring(at, r, 1.4, level.color(), 0.9, 0.7);
            ui.over.disc(at, 2.2, level.color(), 0.9, 0.5);
            ui.hit(Rect::new(at[0] - 15., at[1] - 15., 30., 30.), a);
        }
        let Some(anchor) = anchors.get(i).copied() else {
            continue;
        };
        let (alpha, half) = if hot { (0.95, 1.1) } else { (0.45, 0.7) };
        let edge = [frame.x - 6., anchor[1]];
        ui.over.line(anchor, edge, half, level.color(), alpha, 0.3);
        match at {
            Some(at) => ui.over.line(edge, at, half, level.color(), alpha, 0.3),
            None => {
                // At work everywhere in the picture (or out of sight): the thread ends on
                // its frame.
                let at = [frame.x, anchor[1].clamp(frame.y + 8., frame.bottom() - 8.)];
                ui.over.line(edge, at, half, level.color(), alpha, 0.3);
                ui.over.disc(at, 3., level.color(), 0.9, 0.5);
            }
        }
    }
}

/// A label of `base` pixels in a picture scaled `k` times: it grows and shrinks with the
/// picture, never under 10 pixels nor over 30.
pub fn label_px(base: f32, k: f32) -> f32 {
    (base * k).clamp(10., 30.)
}

/// A lens made of a form as one board: its object (already drawn on `stage`) large in the
/// middle and its formulas' cards about it, the picked one grown as far as the zoom has
/// gone. Keeps the board for the pointer; returns its text.
fn board(
    ui: &mut Ui,
    a: &universe::algebra::Algebra,
    stage: &mut Stage,
    r: Rect,
    bw: f32,
    k: f32,
    last: Option<&(universe::algebra::board::Board, Rect)>,
) -> Vec<universe::algebra::board::Text> {
    use universe::algebra::board;
    let key = a.spec as *const _ as usize;
    let fresh = match &ui.app.plan {
        Some((k, p)) => *k != key || p.params != a.run.params,
        None => true,
    };
    if fresh {
        ui.app.plan = Some((key, board::plan(a)));
    }
    let Some((_, plan)) = ui.app.plan.clone() else {
        return Vec::new();
    };
    // Laid out as at the picture's own size, then all of it scaled by the zoom `k`: the
    // cards and their text grow and shrink with the object.
    let px = r.w / universe::WIDTH / k.max(0.05);
    let e = ease(ui.app.unfold.min(1.));
    let picked = ui.app.node;
    let grown = picked.filter(|_| ui.app.unfolded() || e > 0.);
    // The grown card's derivation, its symbols at their values now.
    let derivation = match grown {
        Some(g) if crate::ensure_derivation(&mut ui.app.deriv, a, g) > 0 => {
            ui.app.deriv.as_mut().map(|(_, d)| {
                d.refresh(a.run.values(), a.run.t());
                d.clone()
            })
        }
        _ => None,
    };
    let panel = derivation
        .as_ref()
        .map(|d| board::derived_size(d, &a.run.form, &mut |t, size| ui.width(t, size)));
    // Text measured as it is drawn: at its size at this zoom, never under the least readable
    // (`label_px`), in the board's own pixels.
    let b = board::layout(
        &a.run.form,
        &plan,
        bw,
        px,
        &mut |t, size| ui.width(t, label_px(size, k)) / k.max(0.05),
        e,
        grown.map(|g| (g, panel)),
    );
    // Lit: the card under the pointer, else the formula at work under it, else the pick.
    let under = ui.app.cursor.and_then(|c| {
        let (lb, lr) = last?;
        let p = from_screen(*lr, c);
        lb.card_at(p)
            .or_else(|| a.node_at(lb.fit.unmap(p), 0.09 / lb.fit.k().max(0.1)))
    });
    let lit = under.or(picked);
    let at = ui.app.step;
    let mut width = |t: &str, size: f32| ui.width(t, size);
    let derived = derivation.as_ref().map(|d| board::Derived {
        d,
        at,
        width: &mut width,
    });
    let texts = board::draw_algebra(a, stage, &b, lit, derived);
    ui.app.board = Some((b, r));
    texts
}

/// The picture in three dimensions in place of the stage, its backdrop tinted as its level
/// (`tint`, as the flat picture's frame): its labels (when `labels`) where the camera sees
/// their points, its flat labels where the 2D picture puts them; each part's place on the
/// screen, for its ring.
pub(crate) fn solid3d(
    ui: &mut Ui,
    solid: universe::solid::Solid,
    r: Rect,
    labels: bool,
    tint: universe::Rgb,
    k: f32,
) -> Vec<Option<[f32; 2]>> {
    let camera = ui.app.camera(&solid.view);
    // The labels' size follows the camera's zoom, within what stays readable.
    let size = label_px(13., k);
    let line = size * 22. / 13.;
    let aspect = r.w / r.h.max(1.);
    let screen = |p: [f32; 3]| {
        camera
            .project(p, aspect)
            .map(|[x, y]| [r.x + x * r.w, r.y + y * r.h])
            .filter(|at| r.contains((at[0], at[1])))
    };
    // Every label gets a place of its own: the flat ones where the model put them (moved down
    // or up a line when another is there, else the nearest free line of the picture), each
    // point's label beside its point on the first side that is free; a point's label with no
    // free place near its point is not drawn.
    let mut taken: Vec<Rect> = Vec::new();
    let shade = |ui: &mut Ui, b: Rect| {
        fill(&mut ui.over, b, 6., [0.01, 0.015, 0.03], 0.72, 0.);
    };
    for t in solid.flat.tags.iter().filter(|_| labels) {
        let at = on(r, t.at);
        let w = ui.width(&t.text, size) + 12.;
        let x0 = match t.anchor {
            universe::Anchor::Start => at[0] - 6.,
            universe::Anchor::Middle => at[0] - w / 2.,
            universe::Anchor::End => at[0] - w + 6.,
        };
        let want = Rect::new(x0, at[1] - line / 2., w, line);
        if let Some(b) = free_place(&mut taken, want, &FLAT_TRIES, r)
            .or_else(|| free_place(&mut taken, want, &anywhere(want, r, line), r))
        {
            shade(ui, b);
            ui.text(&t.text, b.x + 6., b.y + 2., size, t.color, Align::Left);
        }
    }
    for l in solid.labels.iter().filter(|_| labels) {
        let Some(at) = screen(l.at) else { continue };
        let w = ui.width(&l.text, size) + 12.;
        let want = Rect::new(at[0] + 12., at[1] - 28., w, line);
        if let Some(b) = free_place(&mut taken, want, &point_tries(w), r) {
            ui.over.disc(at, 2.5, l.color, 1., 0.6);
            let corner = [
                if b.x > at[0] { b.x } else { b.right() },
                if b.y > at[1] { b.y } else { b.bottom() },
            ];
            ui.over.line(at, corner, 0.6, l.color, 0.7, 0.);
            shade(ui, b);
            ui.text(&l.text, b.x + 6., b.y + 2., size, l.color, Align::Left);
        }
    }
    let spots = solid.spots.iter().map(|s| s.and_then(screen)).collect();
    ui.solid = Some((solid, r, camera, tint));
    spots
}

/// A licence's name as it is usually written short: "CC BY-SA 4.0" for "Creative Commons
/// Attribution-Share Alike 4.0"; a name it does not know, whole.
pub fn short_licence(name: &str) -> String {
    let known = [
        (
            "Creative Commons Attribution-NonCommercial-ShareAlike",
            "CC BY-NC-SA",
        ),
        ("Creative Commons Attribution-Share Alike", "CC BY-SA"),
        ("Creative Commons Attribution-ShareAlike", "CC BY-SA"),
        ("Creative Commons Attribution", "CC BY"),
        ("Creative Commons CC0 License", "CC0"),
    ];
    for (long, short) in known {
        if let Some(rest) = name.strip_prefix(long) {
            let version = rest.trim().trim_end_matches("International").trim();
            return if version.is_empty() {
                short.to_owned()
            } else {
                format!("{short} {version}")
            };
        }
    }
    name.to_owned()
}

/// From `a` to `b` as `t` goes 0 to 1.
fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    let l = |p: f32, q: f32| p + (q - p) * t;
    Rect::new(l(a.x, b.x), l(a.y, b.y), l(a.w, b.w), l(a.h, b.h))
}

/// Every place in `bounds` a label `want` may go when none near it is free: a whole line
/// down or up, nearest first, where it is, then against either side.
fn anywhere(want: Rect, bounds: Rect, line: f32) -> Vec<[f32; 2]> {
    let lines = (bounds.h / line.max(1.)).ceil() as i32;
    let sides = [
        0.,
        bounds.x + 2. - want.x,
        bounds.right() - 2. - want.right(),
    ];
    sides
        .iter()
        .flat_map(|dx| {
            (1..=lines).flat_map(move |n| {
                let dy = n as f32 * line;
                [[*dx, dy], [*dx, -dy]]
            })
        })
        .collect()
}

/// Where a flat label may go, from where the model put it: there, or a line down or up.
const FLAT_TRIES: [[f32; 2]; 5] = [[0., 0.], [0., 24.], [0., -24.], [0., 48.], [0., -48.]];
/// Where a flat picture's label may go, from where the model put it: there, or a line down or up.
const TAG_TRIES: [[f32; 2]; 5] = [[0., 0.], [0., 17.], [0., -17.], [0., 34.], [0., -34.]];
/// Where a point's label may go, from up and to the right of it (a negative x: to its left).
const POINT_TRIES: [[f32; 2]; 8] = [
    [0., 0.],
    [-1., 0.],
    [0., 40.],
    [-1., 40.],
    [0., -24.],
    [-1., -24.],
    [0., 64.],
    [-1., 64.],
];

/// The moves of [`POINT_TRIES`] for a label `w` wide.
fn point_tries(w: f32) -> Vec<[f32; 2]> {
    POINT_TRIES
        .iter()
        .map(|[dx, dy]| [if *dx < 0. { -w - 24. } else { *dx }, *dy])
        .collect()
}

/// The first of `want` moved by each of `tries` that lies inside `bounds` and overlaps
/// nothing in `taken`; it is then taken.
fn free_place(taken: &mut Vec<Rect>, want: Rect, tries: &[[f32; 2]], bounds: Rect) -> Option<Rect> {
    let overlaps = |a: &Rect, b: &Rect| {
        a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
    };
    let inside = |a: &Rect| {
        a.x >= bounds.x
            && a.y >= bounds.y
            && a.right() <= bounds.right()
            && a.bottom() <= bounds.bottom()
    };
    let found = tries
        .iter()
        .map(|[dx, dy]| Rect::new(want.x + dx, want.y + dy, want.w, want.h))
        .find(|c| inside(c) && !taken.iter().any(|t| overlaps(t, c)))?;
    taken.push(found);
    Some(found)
}

/// A sentence broken into lines no wider than `w`, at most `most` of them (the last cut
/// with an ellipsis when there is more).
pub(crate) fn wrap(ui: &mut Ui, text: &str, size: f32, w: f32, most: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    let mut words = text.split_whitespace().peekable();
    for word in words.by_ref() {
        if line.is_empty() {
            line.push_str(word);
        } else {
            let prev = line.len();
            line.push(' ');
            line.push_str(word);
            if ui.width(&line, size) <= w {
                continue;
            }
            line.truncate(prev);
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        }
        if lines.len() == most {
            break;
        }
    }
    if lines.len() < most && !line.is_empty() {
        lines.push(line);
    } else if (words.peek().is_some() || !line.is_empty())
        && let Some(last) = lines.last_mut()
    {
        last.push_str(" …");
        let cut = ui.fit(last, size, w);
        *last = cut;
    }
    lines
}

pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    1. - (1. - t).powi(3)
}

/// Every letter of a pinned equation, each with its name and unit and the ink it is shown
/// in, when the lens names it: a slider's (in the slider's ink, its letter on the slider too),
/// a name given with the lens, the name the source gives it, or the formula card that
/// computes it (in the card's ink, with its value now).
pub fn letters(
    pack: &atlas_format::Pack,
    world: &World,
    f: &atlas_format::Formula,
) -> Vec<(String, Option<(String, Rgb)>)> {
    // Each symbol of the equation: its letter, then its name and unit: a slider's (in the
    // slider's ink, its letter on the slider too), the name the source gives it, or the
    // formula card that computes it (in the card's ink, with its value now).
    let (set_lens, set_values) = world.sliders();
    let slider_symbols: Vec<&'static str> = (0..set_lens.params.len())
        .map(|i| param_symbol(world, set_lens, i))
        .collect();
    let algebra = world.shown().and_then(|(_, m)| m.algebra());
    // The sliders are this equation's own only on the lens they set: inside a held part the
    // holder's sliders set the holder, and a letter they share with the part is the part's.
    let own = world.shown().is_none_or(|(k, _)| k == set_lens.key);
    universe::letters::of_law(f)
        .into_iter()
        .map(|letter| {
            let name = || -> Option<(String, Rgb)> {
                let slider =
                    universe::letters::slider(&slider_symbols, &f.key, &letter).filter(|_| own);
                let node = algebra.and_then(|a| {
                    a.run
                        .form
                        .nodes
                        .iter()
                        .position(|n| n.name == letter.as_str())
                        .map(|i| (a, i))
                });
                let concept = f
                    .symbols
                    .iter()
                    .find(|s| s.symbol == letter)
                    .and_then(|s| pack.concepts.get(s.concept.0 as usize))
                    .map(|c| c.label.clone());
                // Mathematics names no unit: on its lenses a letter is a pure number.
                let pure = set_lens.level == universe::Level::Mathematics;
                let named = universe::letters::named(&f.key, &letter)
                    .map(|(name, unit)| crate::say::named(name, if pure { "" } else { unit }));
                if let (None, Some(text)) = (slider, named) {
                    return Some((text, ink::MUTED));
                }
                match (slider, concept, node) {
                    (Some(k), _, _) => {
                        let p = set_lens.params.get(k)?;
                        let v = set_values.get(k).copied().unwrap_or(p.start());
                        Some((
                            format!(
                                "{} = {}",
                                crate::say::named(p.name(), p.measure().symbol),
                                short(v)
                            ),
                            set_lens.level.color(),
                        ))
                    }
                    (None, Some(c), node) => {
                        let unit = node
                            .and_then(|(a, i)| a.run.form.nodes.get(i))
                            .map_or("", |n| n.unit.symbol);
                        Some((crate::say::named(&c, unit), ink::MUTED))
                    }
                    (None, None, Some((a, i))) => {
                        let n = a.run.form.nodes.get(i)?;
                        let v = universe::algebra::board::value_text(&a.run, i);
                        Some((format!("= {v}"), universe::algebra::glyph::ink_of(n.op)))
                    }
                    (None, None, None) => None,
                }
            };
            let name = name();
            (letter, name)
        })
        .collect()
}

/// What the shown model is made of, down the left: each part running in its window, with
/// its size and the number it runs at; a thread leaves each window for the part's place in
/// the picture. Under them, while the lens is being put back together, its ingredients.
fn made_of(ui: &mut Ui, world: &World, r: Rect) -> Vec<[f32; 2]> {
    ui.panel(r, PANEL, 0.82);
    let mut anchors = Vec::new();
    let build_h = put_together(ui, world, r);
    let mut y = r.y + 12.;
    let x = r.x + 14.;
    let wide = r.w - 28.;
    // Finer: what the shown model holds.
    let parts: Vec<(&'static str, &dyn Model)> =
        world.shown().map(|(_, m)| m.parts()).unwrap_or_default();
    if !parts.is_empty() {
        y += 6.;
        ui.bold("made of", x, y, 13., ink::MUTED, Align::Left);
        ui.text("Z · wheel", x + wide, y + 1., 11., ink::DIM, Align::Right);
        y += 18.;
        for (i, (k, m)) in parts.iter().enumerate() {
            if y > r.bottom() - 90. - build_h {
                break;
            }
            let l = universe::lens(k).unwrap_or(world.lens);
            let a = Action::ZoomIn(i);
            let row = Rect::new(r.x + 6., y - 4., r.w - 12., 88.);
            if ui.hovered(a) {
                ui.panel(row, HOVER, 0.9);
            }
            ui.hit(row, a);
            ui.under
                .disc([x + 4., y + 9.], 3.5, l.level.color(), 1., 0.6);
            let t = ui.fit(short_title(l.title), 13., wide - 18.);
            ui.text(&t, x + 16., y, 13., ink::MUTED, Align::Left);
            // The part itself, running, in its window; a thread leaves from its right edge.
            let win = Rect::new(row.right() - 108., y + 20., 102., 62.);
            ui.under.rect(
                [win.x - 1., win.y - 1.],
                [win.right() + 1., win.bottom() + 1.],
                4.,
                l.level.color(),
                0.35,
                0.,
            );
            fill(&mut ui.under, win, 3., [0.02, 0.03, 0.06], 1., 0.);
            let mut st = Stage::default();
            m.draw(&mut st);
            st.tags.clear();
            for sp in &mut st.sprites {
                sp.glow *= 0.5;
            }
            ui.stages.push((st, win, win));
            anchors.push([win.right() + 1., win.y + win.h / 2.]);
            // Beside it: its size, and the number it is running at now.
            let room = win.x - x - 12.;
            let c = ink::mix(l.level.color(), ink::DIM, 0.4);
            let mut ty = y + 20.;
            if let Some(e) = l.scale {
                ui.text(&metres(e), x + 4., ty, 10.5, c, Align::Left);
                ty += 14.;
            }
            ui.text(l.level.name(), x + 4., ty, 10.5, c, Align::Left);
            ty += 16.;
            if let Some(o) = m.observables().first() {
                let name = ui.fit(o.name(), 10.5, room);
                ui.text(&name, x + 4., ty, 10.5, ink::DIM, Align::Left);
                let v =
                    crate::say::with_unit(crate::say::seen_as(o, o.value(), short), &o.measure());
                let v = ui.fit(&v, 11.5, room);
                ui.text(&v, x + 4., ty + 13., 11.5, ink::INK, Align::Left);
            }
            y += 92.;
        }
    }
    anchors
}

/// At the foot of the ladder: the lens's ingredients to put back one by one, with how many
/// rows of its law hold; or the button that takes it apart. The height it took.
fn put_together(ui: &mut Ui, world: &World, r: Rect) -> f32 {
    let x = r.x + 14.;
    let Some(b) = &world.build else {
        if !world.path.is_empty() || crate::ingredients(world.lens, world.model.as_ref()).is_empty()
        {
            return 0.;
        }
        let row = Rect::new(r.x + 10., r.bottom() - 46., r.w - 20., 34.);
        ui.button(row, "B  put it back together", Action::Build, false);
        if ui.app.assembled.contains(world.lens.key) {
            ui.over.disc([row.x + 12., row.y + 17.], 3.5, GOOD, 1., 0.8);
        }
        return 56.;
    };
    let n = b.items.len();
    let high = 74. + 40. * n as f32;
    let mut y = r.bottom() - high;
    ui.under
        .line([r.x + 10., y], [r.right() - 10., y], 0.6, LINE, 1., 0.);
    y += 10.;
    ui.bold("put it back together", x, y, 13., ink::INK, Align::Left);
    y += 20.;
    let back = b
        .items
        .iter()
        .filter(|it| world.has(&it.path, it.index))
        .count();
    let (rows, held, _) = world.rows();
    let of = if rows == 1 { "row" } else { "rows" };
    let (line, c) = if b.done {
        (
            format!("put back together · law holds in {held} of {rows} {of}"),
            GOOD,
        )
    } else {
        (
            format!("{back} of {n} back · law holds in {held} of {rows} {of}"),
            ink::MUTED,
        )
    };
    let line = ui.fit(&line, 11.5, r.w - 28.);
    ui.text(&line, x, y, 11.5, c, Align::Left);
    y += 22.;
    for (j, it) in b.items.iter().enumerate() {
        let on = world.has(&it.path, it.index);
        let row = Rect::new(r.x + 8., y, r.w - 16., 36.);
        let a = Action::PutBack(j);
        let ground = if ui.hovered(a) { HOVER } else { RAISED };
        fill(
            &mut ui.under,
            row,
            7.,
            ground,
            if on { 0.95 } else { 0.5 },
            0.,
        );
        if on {
            ui.over.disc([row.x + 13., row.y + 18.], 5., GOOD, 1., 0.8);
        } else {
            ui.over
                .ring([row.x + 13., row.y + 18.], 5., 1.4, BAD, 0.9, 0.3);
        }
        let label = ui.fit(&format!("{} {}", j + 1, it.name), 13., row.w - 34.);
        let col = if on { ink::INK } else { ink::MUTED };
        ui.text(&label, row.x + 26., row.y + 1., 13., col, Align::Left);
        let part = universe::lens(it.part).map_or("", |l| short_title(l.title));
        let place = if it.path.is_empty() {
            if on { "here" } else { "missing here" }.to_owned()
        } else if on {
            format!("inside: {part}")
        } else {
            format!("missing inside: {part}")
        };
        let place = ui.fit(&place, 10.5, row.w - 34.);
        ui.text(
            &place,
            row.x + 26.,
            row.y + 18.,
            10.5,
            ink::DIM,
            Align::Left,
        );
        ui.hit(row, a);
        y += 40.;
    }
    high + 8.
}

/// The table of what is measured against what the law predicts; where it ends.
fn numbers(ui: &mut Ui, world: &World, r: Rect) -> f32 {
    let Some((_, m)) = world.shown() else {
        return r.y;
    };
    let obs = m.observables();
    let narrow = r.w < 360.;
    let room = ((r.h - 40.) / if narrow { 42. } else { 26. }).max(1.) as usize;
    let rows = obs.len().min(room);
    // At least six rows tall, so the sliders below stay put as rows come and go.
    let least = 6;
    // Narrow, each row two lines: its name, then its numbers.
    let step = if narrow { 42. } else { 26. };
    let r = Rect::new(r.x, r.y, r.w, 44. + step * rows.max(least).min(room) as f32);
    ui.panel(r, PANEL, 0.82);
    // The name; the measured number's right edge; the law's right edge, a dot after it.
    let cols = [r.x + 16., r.x + r.w * 0.74, r.right() - 34.];
    let mut y = r.y + 10.;
    // The headers whole: the short words where the long ones would meet.
    let long = ui.width("the law predicts", 11.) + 12. <= cols[2] - cols[1];
    let (measured, law) = if narrow || !long {
        ("measured", "the law")
    } else {
        ("measured in the world", "the law predicts")
    };
    ui.text(measured, cols[1], y, 11., ink::DIM, Align::Right);
    ui.text(law, cols[2], y, 11., ink::DIM, Align::Right);
    y += 22.;
    for o in obs.iter().take(rows) {
        let name = crate::say::named(o.name(), o.measure().symbol);
        let room = if narrow {
            r.w - 32.
        } else {
            cols[1] - cols[0] - 90.
        };
        ui.text_in(&name, [cols[0], y], 14., room, ink::MUTED, Align::Left);
        if narrow {
            y += 17.;
        }
        // Each number fits its column: a power of ten raised, smaller where it is wide.
        let room = [cols[1] - cols[0] - 8., cols[2] - cols[1] - 10.];
        let number = |ui: &mut Ui, t: String, x: f32, w: f32| {
            let size = (15. * w / ui.width(&t, 15.).max(1.)).clamp(10., 15.);
            ui.text(&t, x, y + (15. - size) * 0.5, size, ink::INK, Align::Right);
        };
        number(
            ui,
            crate::say::seen_as(o, o.value(), short),
            cols[1],
            room[0],
        );
        if let Some(p) = o.predicted() {
            number(ui, short(p), cols[2], room[1]);
        }
        // Its light only where it is judged (not while its run has measured nothing yet).
        if let Some(off) = o.off() {
            ui.over
                .disc([cols[2] + 16., y + 10.], 4., crate::say::dot(off), 1., 0.8);
        }
        y += if narrow { step - 17. } else { step };
    }
    r.bottom()
}

/// A plot in its panel: axes named with their units and ends, the law's line, a legend.
fn plot_panel(ui: &mut Ui, plot: &Plot, r: Rect) {
    ui.panel(r, PANEL, 0.88);
    let inner = Rect::new(r.x + 56., r.y + 34., r.w - 72., r.h - 72.);
    ui.plots.push((plot.clone(), inner));
    // Each level of a law named at its right end, inside the plot.
    let span = (plot.y.max - plot.y.min).max(1e-12);
    for s in plot
        .series
        .iter()
        .filter(|s| s.trace == universe::Trace::Level)
    {
        for p in &s.points {
            let f = ((p[1] - plot.y.min) / span) as f32;
            if (0.03..=0.97).contains(&f) {
                let y = inner.bottom() - inner.h * f;
                let c = if s.theory { ink::MUTED } else { s.color };
                ui.text(s.name, inner.right() - 4., y - 17., 11., c, Align::Right);
            }
        }
    }
    let x_name = crate::say::named(plot.x.name, plot.x.unit.symbol);
    let y_name = crate::say::named(plot.y.name, plot.y.unit.symbol);
    ui.text(
        &x_name,
        inner.x + inner.w / 2.,
        inner.bottom() + 16.,
        12.,
        ink::MUTED,
        Align::Middle,
    );
    ui.text(
        &short(plot.x.min),
        inner.x,
        inner.bottom() + 2.,
        11.,
        ink::DIM,
        Align::Middle,
    );
    ui.text(
        &short(plot.x.max),
        inner.right(),
        inner.bottom() + 2.,
        11.,
        ink::DIM,
        Align::Middle,
    );
    ui.text(
        &short(plot.y.max),
        inner.x - 6.,
        inner.y - 8.,
        11.,
        ink::DIM,
        Align::Right,
    );
    ui.text(
        &short(plot.y.min),
        inner.x - 6.,
        inner.bottom() - 10.,
        11.,
        ink::DIM,
        Align::Right,
    );
    let y_name = ui.fit(&y_name, 12., r.w * 0.45);
    ui.text(&y_name, r.x + 14., r.y + 10., 12., ink::MUTED, Align::Left);
    // The legend, one name a kind of line: what was measured first, then the laws, as fit.
    let mut seen: Vec<&str> = Vec::new();
    let mut items: Vec<(&str, bool, Rgb)> = Vec::new();
    for s in plot
        .series
        .iter()
        .filter(|s| !s.theory)
        .chain(plot.series.iter().filter(|s| s.theory))
    {
        if !seen.contains(&s.name) {
            seen.push(s.name);
            items.push((s.name, s.theory, s.color));
        }
    }
    let mut lx = r.x + (ui.width(&y_name, 12.) + 40.).max(r.w * 0.3);
    for (name, theory, c) in items {
        let tw = ui.width(name, 12.);
        if lx + tw + 22. > r.right() - 8. {
            break;
        }
        if theory {
            ui.over
                .line([lx, r.y + 19.], [lx + 14., r.y + 19.], 1., c, 1., 0.2);
        } else {
            ui.over.disc([lx + 7., r.y + 19.], 3.5, c, 1., 0.6);
        }
        ui.text(name, lx + 20., r.y + 10., 12., c, Align::Left);
        lx += tw + 34.;
    }
}

/// A power of ten of metres, its exponent raised: 10⁻⁹ m.
pub fn metres(e: i32) -> String {
    format!("10{} m", universe::algebra::superscript(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn licences_are_named_short_with_their_version() {
        assert_eq!(
            short_licence("Creative Commons Attribution-Share Alike 4.0"),
            "CC BY-SA 4.0"
        );
        assert_eq!(
            short_licence(
                "Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International"
            ),
            "CC BY-NC-SA 4.0"
        );
        assert_eq!(short_licence("Creative Commons CC0 License"), "CC0");
        assert_eq!(short_licence("Public domain"), "Public domain");
    }

    /// The glyphs drawn inside the picture's frame, by size, at the zoom `k` about `p`.
    fn glyphs_at(app: &mut App, k: f32, p: [f32; 2]) -> Vec<f32> {
        app.cam = crate::cam::Cam::HOME.about(app.stage_rect, p, k);
        app.cam_to = app.cam;
        // Once to lay out (the board's plan, the frame), once to measure.
        let _ = compose(app);
        let _ = compose(app);
        let f = app.frame_rect;
        let mut sizes: Vec<f32> = app
            .words
            .page
            .runs
            .iter()
            .flat_map(|r| r.glyphs.iter())
            .filter(|g| f.contains((g.x, g.baseline)))
            .map(|g| g.size)
            .collect();
        sizes.sort_by(f32::total_cmp);
        sizes
    }

    /// Every label in a picture follows the zoom: at each zoom the picture's glyphs are the
    /// unzoomed ones times the zoom, never under 10 pixels nor over 30; on a flat picture and
    /// on a board of formula cards alike.
    #[test]
    fn labels_follow_the_zoom_within_readable_bounds() -> Result<(), String> {
        for key in ["first-order", "hanging-spring", "coin"] {
            let mut app = App::new()?;
            let i = app.index_of(key).ok_or("no lens")?;
            app.act(Action::Open(i));
            app.zoom = 1.;
            app.opened_at = -100.;
            if let Some(w) = &mut app.world {
                for _ in 0..120 {
                    w.model.step(universe::dt!(1. / 60.));
                }
            }
            let base = glyphs_at(&mut app, 1., [0., 0.]);
            assert!(base.len() >= 20, "{key}: {} glyphs", base.len());
            // Zoomed about the middle of its labels, as a student zooms toward what they read.
            let f = app.frame_rect;
            let inside: Vec<[f32; 2]> = app
                .words
                .page
                .runs
                .iter()
                .flat_map(|r| r.glyphs.iter())
                .filter(|g| f.contains((g.x, g.baseline)))
                .map(|g| [g.x, g.baseline])
                .collect();
            let n = inside.len().max(1) as f32;
            let mid = [
                inside.iter().map(|q| q[0]).sum::<f32>() / n,
                inside.iter().map(|q| q[1]).sum::<f32>() / n,
            ];
            // The glyph nearest the middle of them: a place where there is text.
            let p = inside
                .iter()
                .copied()
                .min_by(|a, b| {
                    let d = |q: &[f32; 2]| (q[0] - mid[0]).hypot(q[1] - mid[1]);
                    d(a).total_cmp(&d(b))
                })
                .unwrap_or(mid);
            let median = |v: &[f32]| v.get(v.len() / 2).copied().unwrap_or(0.);
            let m1 = median(&base);
            for k in [0.8, 1.5, 2., 2.6] {
                let sizes = glyphs_at(&mut app, k, p);
                assert!(sizes.len() >= 10, "{key} at {k}: {} glyphs", sizes.len());
                // Each glyph is one of the unzoomed picture's sizes, zoomed and bounded.
                for z in &sizes {
                    assert!(
                        base.iter().any(|b| (label_px(*b, k) - z).abs() < 0.3),
                        "{key} at {k}: a glyph of {z} px, from none of {base:?}"
                    );
                }
                assert!((9.9..=30.1).contains(&median(&sizes)), "{key} at {k}");
                // Not one size for all zooms: the commonest size moved with the zoom.
                assert!((median(&sizes) - m1).abs() > 1., "{key} at {k}");
            }
        }
        Ok(())
    }

    /// Labels placed in one picture never overlap one another and stay inside it, even when
    /// their points crowd together.
    #[test]
    fn labels_placed_never_overlap() {
        let bounds = Rect::new(10., 60., 820., 630.);
        let mut taken = Vec::new();
        let mut seed = 7u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32
        };
        let mut placed = 0;
        for k in 0..12 {
            // Half of them on nearly the same point.
            let at = if k % 2 == 0 {
                [400. + next() * 4., 300. + next() * 4.]
            } else {
                [bounds.x + next() * bounds.w, bounds.y + next() * bounds.h]
            };
            let w = 60. + next() * 80.;
            let want = Rect::new(at[0] + 12., at[1] - 28., w, 22.);
            placed += usize::from(free_place(&mut taken, want, &point_tries(w), bounds).is_some());
        }
        assert!(placed >= 8, "{placed}");
        for (i, a) in taken.iter().enumerate() {
            assert!(a.x >= bounds.x && a.right() <= bounds.right());
            assert!(a.y >= bounds.y && a.bottom() <= bounds.bottom());
            for b in taken.iter().skip(i + 1) {
                let apart =
                    a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
                assert!(apart, "{a:?} {b:?}");
            }
        }
    }
}
