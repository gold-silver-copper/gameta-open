//! A window that shows one [`Screen`]: an app drawn as one [`Paint`] a
//! frame. The GPU surface, its size and its frames live here once, for
//! every app that is a screen of widgets, in a window, offscreen under
//! `window::script`, or as one picture with no window at all ([`shot`]).

use gpu::{Color, Gpu, Options, Paint, Painter, Picture, Surface};
use window::{Config, Ctx, Game, Input, Pixels};

/// An app made of widgets.
pub trait Screen {
    /// One frame of input and time for a window `size` pixels at `scale`;
    /// false closes the window.
    fn frame(&mut self, input: &mut Input, size: [u32; 2], scale: f32, dt: f32) -> bool;
    /// Everything the window shows, laid out over `size` pixels at `scale`.
    fn draw(&mut self, size: [u32; 2], scale: f32) -> Paint;
    /// What the window is cleared to under the paint.
    fn background(&self) -> Color;
    /// The window's own close button was pressed: true closes the window
    /// now. An app with something to ask first (work not saved) answers
    /// false, asks on its screen, and closes by its frame when it may.
    fn close(&mut self) -> bool {
        true
    }
    /// One line on the app's state for a script's `status`.
    fn status(&self) -> String {
        String::new()
    }
}

/// The one place a screen's paint becomes a picture: `paint` over `clear`
/// into `target`. A window's frame and [`shot`] both come through here, so
/// they show the same thing.
fn show(
    gpu: &Gpu,
    painter: &mut Painter,
    target: (&gpu::wgpu::TextureView, [u32; 2]),
    clear: Color,
    paint: &Paint,
) {
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    painter.draw(gpu, &mut encoder, target, Some(clear), &[paint]);
    gpu.queue.submit([encoder.finish()]);
}

/// One picture of `screen` as a PNG file's bytes, with no window: what its
/// window would show on `pixels` (a size and a display scale, so
/// `"3456x2234@2".parse()?` is a HiDPI laptop's whole screen). The screen
/// is asked to [`draw`](Screen::draw) once; its [`frame`](Screen::frame) is
/// not run, so a screen that lays itself out there is given a frame by the
/// caller first (`screen.frame(&mut Input::default(), size, scale, 0.0)` is
/// one with nothing pressed), and a picture of the whole loop is a script's
/// `shot` (`--script WxH@S`). Nothing else changes: the process is not a scripted
/// run, and no file is written. `label` names the GPU device in its errors;
/// a size the device cannot hold is an error.
///
/// ```no_run
/// # fn f(mut screen: impl ui::Screen) -> Result<(), String> {
/// let png = ui::shot("layers", &mut screen, "3456x2234@2".parse()?)?;
/// std::fs::write("out.png", png).map_err(|e| e.to_string())
/// # }
/// ```
pub fn shot(
    label: &'static str,
    screen: &mut impl Screen,
    pixels: Pixels,
) -> Result<Vec<u8>, String> {
    let gpu = Gpu::headless(&Options::flat(label))?;
    let (size, most) = (pixels.size(), gpu.device.limits().max_texture_dimension_2d);
    if size.iter().any(|side| *side > most) {
        let [w, h] = size;
        return Err(format!(
            "{label}: this device draws {most} pixels a side, not {w}x{h}"
        ));
    }
    let paint = screen.draw(size, pixels.scale() as f32);
    let picture = Picture::new(&gpu, size);
    let mut painter = Painter::new(&gpu.device, picture.format());
    let target = (&picture.view, size);
    show(&gpu, &mut painter, target, screen.background(), &paint);
    Ok(picture.png(&gpu)?)
}

/// A [`Screen`] as a window's game.
pub struct Window<S> {
    screen: S,
    label: &'static str,
    gfx: Option<(Gpu, Surface, Painter)>,
}

impl<S> Window<S> {
    /// `label` names the GPU device in its errors.
    pub fn new(label: &'static str, screen: S) -> Window<S> {
        Window {
            screen,
            label,
            gfx: None,
        }
    }

    pub fn screen(&self) -> &S {
        &self.screen
    }

    pub fn screen_mut(&mut self) -> &mut S {
        &mut self.screen
    }
}

/// Opens a window for `screen` and runs it until it closes.
pub fn run(config: Config, label: &'static str, screen: impl Screen) -> Result<(), String> {
    window::run(config, Window::new(label, screen)).map(drop)
}

impl<S: Screen> Game for Window<S> {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        // A headless runner (tests) has neither a window nor offscreen frames.
        if ctx.window().is_none() && ctx.offscreen().is_none() {
            return Ok(());
        }
        self.gfx = Some(Painter::open(ctx, &Options::flat(self.label))?);
        Ok(())
    }

    fn resized(&mut self, _ctx: &mut Ctx, size: [u32; 2]) {
        if let Some((gpu, surface, _)) = &mut self.gfx
            && let Err(e) = surface.resize(gpu, size)
        {
            eprintln!("{}: {e}", self.label);
        }
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        if !self.screen.frame(input, ctx.size(), ctx.scale() as f32, dt) {
            ctx.exit();
        }
    }

    fn render(&mut self, ctx: &mut Ctx, _blend: f32) -> Result<(), String> {
        let Some((gpu, surface, painter)) = &mut self.gfx else {
            // Nothing to show it on (a script with pictures off, a plain
            // headless run): the screen still lays itself out, at the size
            // and scale its window would have, so a layout that fails
            // there fails here too. The paint is built and dropped.
            drop(self.screen.draw(ctx.size(), ctx.scale() as f32));
            return Ok(());
        };
        let size = surface.size();
        let paint = self.screen.draw(size, ctx.scale() as f32);
        let Some(frame) = surface.frame(gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        let target = (&frame.view, size);
        show(gpu, painter, target, self.screen.background(), &paint);
        frame.present(gpu);
        Ok(())
    }

    fn close(&mut self, ctx: &mut Ctx) {
        if self.screen.close() {
            ctx.exit();
        }
    }

    fn status(&self) -> String {
        self.screen.status()
    }
}
