//! An app's cells in a window: what a `window::Game` drawn in cells holds
//! to open, size, read and draw them. With a GPU the cells are drawn by
//! [`Tui`](crate::Tui), between what the app draws in pixels under and
//! over them; with none (a test, a script that takes no pictures) the
//! same frame is laid out on ratatui's own test backend, so clicks land
//! where they would.

use crate::crossterm::event::Event;
use crate::{Cells, Terminal, Theme};
use gpu::{Gpu, Options, Paint, Painter, Surface};
use ratatui::Frame;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use window::{Ctx, Input};

/// What the frame is drawn on.
enum Gfx {
    /// Not opened yet.
    None,
    Gpu(Box<(Gpu, Surface, Painter, Terminal)>),
    /// No picture: the cells alone.
    Cells(Box<(Cells, ratatui::Terminal<TestBackend>)>),
}

/// An app's cells in a window: see the module.
pub struct Canvas {
    label: &'static str,
    theme: Theme,
    /// The fewest columns and rows the app is laid out for.
    least: (u16, u16),
    gfx: Gfx,
    /// This frame's events: one list, filled each frame.
    events: Vec<Event>,
    /// What is drawn in pixels under and over the text: the lists are
    /// kept from frame to frame, so a steady frame allocates no new ones.
    under: Paint,
    over: Paint,
}

/// `paint` emptied for a new frame over `whole`, its lists' room kept.
fn fresh(paint: &mut Paint, whole: gpu::Rect) {
    let (mut marks, mut batches) = (
        std::mem::take(&mut paint.marks),
        std::mem::take(&mut paint.batches),
    );
    marks.clear();
    batches.clear();
    *paint = Paint::new(whole, 1.0);
    (paint.marks, paint.batches) = (marks, batches);
}

impl Canvas {
    /// The cells of the app called `label`, in `theme`'s colours, laid
    /// out for `least` columns and rows at the fewest: the dot (a font's
    /// pixel) is the largest at which a window still has them (2 at
    /// 1280 x 720 and 3 at 1920 x 1080, for 106 x 32).
    pub fn new(label: &'static str, theme: Theme, least: (u16, u16)) -> Canvas {
        Canvas {
            label,
            theme,
            least,
            gfx: Gfx::None,
            events: Vec::new(),
            under: Paint::default(),
            over: Paint::default(),
        }
    }

    fn dot(&self, [w, h]: [f32; 2]) -> u32 {
        let [cw, ch] = crate::CELL.map(|c| c as f32);
        let (cols, rows) = self.least;
        let fits = |dot: &u32| {
            let dot = *dot as f32;
            w / (cw * dot) >= f32::from(cols) && h / (ch * dot) >= f32::from(rows)
        };
        (1..=crate::MAX_DOT).rev().find(fits).unwrap_or(1)
    }

    /// The grid laid over the whole picture, of `size` pixels.
    fn fit(&mut self, size: [u32; 2]) {
        let [w, h] = size.map(|v| v as f32);
        let (area, dot) = (gpu::Rect::new(0.0, 0.0, w, h), self.dot([w, h]));
        match &mut self.gfx {
            Gfx::None => {}
            Gfx::Gpu(gfx) => crate::fit(&mut gfx.3, area, dot),
            Gfx::Cells(gfx) => {
                let (cells, terminal) = &mut **gfx;
                if cells.fit(area, dot) {
                    let size = cells.size();
                    terminal.backend_mut().resize(size.width, size.height);
                }
            }
        }
    }

    /// Opened in `ctx`'s window or offscreen picture; with neither (a
    /// headless runner) the cells alone.
    pub fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        if ctx.window().is_none() && ctx.offscreen().is_none() {
            let Ok(terminal) = ratatui::Terminal::new(TestBackend::new(0, 0));
            self.gfx = Gfx::Cells(Box::new((Cells::default(), terminal)));
            self.fit(ctx.size());
            return Ok(());
        }
        let (gpu, surface, painter) = Painter::open(ctx, &Options::flat(self.label))?;
        let terminal = crate::terminal(&gpu, surface.format(), self.theme);
        let size = surface.size();
        self.gfx = Gfx::Gpu(Box::new((gpu, surface, painter, terminal)));
        self.fit(size);
        Ok(())
    }

    /// The window is `size` pixels now.
    pub fn resized(&mut self, size: [u32; 2]) {
        if let Gfx::Gpu(gfx) = &mut self.gfx {
            let (gpu, surface, ..) = &mut **gfx;
            if let Err(e) = surface.resize(gpu, size) {
                eprintln!("{}: {e}", self.label);
            }
        }
        self.fit(size);
    }

    /// This frame's keys and clicks, in cells.
    pub fn events(&mut self, input: &mut Input) -> &[Event] {
        match &mut self.gfx {
            Gfx::None => self.events.clear(),
            Gfx::Gpu(gfx) => gfx.3.backend_mut().events(input, &mut self.events),
            Gfx::Cells(gfx) => gfx.0.events(input, &mut self.events),
        }
        &self.events
    }

    /// A frame's text: `draw` lays the cells out.
    pub fn cells(&mut self, draw: impl FnOnce(&mut Frame)) {
        let Ok(()) = match &mut self.gfx {
            Gfx::None => return,
            Gfx::Cells(gfx) => gfx.1.draw(draw).map(|_| ()),
            Gfx::Gpu(gfx) => gfx.3.draw(draw).map(|_| ()),
        };
    }

    /// Each cell pushed off its place by what `push` says of its column and
    /// row ([`Tui::nudge`](crate::Tui::nudge)).
    pub fn nudge(&mut self, push: impl Fn(u16, u16) -> [i32; 2]) {
        let Gfx::Gpu(gfx) = &mut self.gfx else { return };
        let tui = gfx.3.backend_mut();
        let [cols, rows] = tui.grid.size();
        for y in 0..rows {
            for x in 0..cols {
                tui.nudge(x, y, push(x, y));
            }
        }
    }

    /// The frame laid out ([`Canvas::cells`]) is shown. With a GPU,
    /// `paint` first draws in pixels under and over the text (given the
    /// pixels of any area of cells, and the two paints, the one under
    /// first); with none, nothing is shown and `paint` is not called.
    pub fn present(
        &mut self,
        ctx: &mut Ctx,
        paint: impl FnOnce(&dyn Fn(Rect) -> gpu::Rect, &mut Paint, &mut Paint),
    ) -> Result<(), String> {
        let (under, over) = (&mut self.under, &mut self.over);
        let Gfx::Gpu(gfx) = &mut self.gfx else {
            return Ok(());
        };
        let (gpu, surface, painter, terminal) = &mut **gfx;
        let size = surface.size();
        let whole = gpu::Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32);
        fresh(under, whole);
        fresh(over, whole);
        let tui = terminal.backend();
        paint(&|cells: Rect| tui.pixels(cells), under, over);
        match surface.frame(gpu) {
            Err(e) => Err(e.to_string()),
            Ok(None) => {
                ctx.retry_later();
                Ok(())
            }
            Ok(Some(frame)) => {
                let target = (&frame.view, size);
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                let back = terminal.backend().theme().background;
                painter.draw(gpu, &mut encoder, target, Some(back), &[&*under]);
                terminal.backend_mut().render(&mut encoder, target, false);
                painter.draw(gpu, &mut encoder, target, None, &[&*over]);
                gpu.queue.submit([encoder.finish()]);
                frame.present(gpu);
                Ok(())
            }
        }
    }
}
