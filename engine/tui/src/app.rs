//! An app that is one screen of cells ([`App`]) as a `window::Game`
//! ([`Shell`]): what every such app would else write out again, its
//! cells on a [`Canvas`].

use crate::crossterm::event::Event;
use crate::{Canvas, Theme};
use gpu::Paint;
use ratatui::Frame;
use ratatui::layout::Rect;
use window::{Ctx, Game, Input};

/// An app whose window is one screen of cells.
pub trait App {
    /// Its name: what its graphics are labelled and its faults said
    /// under.
    const NAME: &'static str;
    /// The columns and rows its screen is laid out for, at the least: the
    /// font is as large as still gives it that many.
    const GRID: [u16; 2];

    /// The colours of its window.
    fn theme() -> Theme {
        crate::roles::theme()
    }

    /// A frame's time goes by, before the frame's events.
    fn frame(&mut self, dt: f32);

    /// A key or the mouse, in cells.
    fn event(&mut self, event: &Event);

    /// The screen, drawn in cells.
    fn draw(&mut self, frame: &mut Frame);

    /// How far the cell in this column and row is drawn off its place this
    /// frame, in eighths of a dot, across and down.
    fn nudge(&self, _x: u16, _y: u16) -> [i32; 2] {
        [0, 0]
    }

    /// What it draws in pixels under the text and over it; `px` is the
    /// pixel rect of cells.
    fn under(&self, _px: &dyn Fn(Rect) -> gpu::Rect, _paint: &mut Paint) {}
    fn over(&self, _px: &dyn Fn(Rect) -> gpu::Rect, _paint: &mut Paint) {}

    /// It is done: the window closes after this frame.
    fn closed(&self) -> bool;

    /// The window's close button was pressed: whether it closes now.
    fn close(&mut self) -> bool {
        true
    }

    /// What a script's `status` and `wait` read.
    fn status(&self) -> String {
        String::new()
    }
}

/// An [`App`] in a window.
pub struct Shell<A> {
    pub app: A,
    canvas: Canvas,
}

impl<A: App> Shell<A> {
    pub fn new(app: A) -> Shell<A> {
        let [cols, rows] = A::GRID;
        Shell {
            app,
            canvas: Canvas::new(A::NAME, A::theme(), (cols, rows)),
        }
    }
}

impl<A: App> Game for Shell<A> {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        self.canvas.open(ctx)
    }

    fn resized(&mut self, _ctx: &mut Ctx, size: [u32; 2]) {
        self.canvas.resized(size);
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        self.app.frame(dt);
        for event in self.canvas.events(input) {
            self.app.event(event);
        }
        if self.app.closed() {
            ctx.exit();
        }
    }

    fn render(&mut self, ctx: &mut Ctx, _blend: f32) -> Result<(), String> {
        let app = &mut self.app;
        self.canvas.cells(|f| app.draw(f));
        let app = &self.app;
        self.canvas.nudge(|x, y| app.nudge(x, y));
        self.canvas.present(ctx, |px, under, over| {
            app.under(px, under);
            app.over(px, over);
        })
    }

    fn close(&mut self, ctx: &mut Ctx) {
        if self.app.close() {
            ctx.exit();
        }
    }

    fn status(&self) -> String {
        self.app.status()
    }
}
