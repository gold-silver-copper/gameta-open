//! The one window of the program: its event loop, surface and GPU device,
//! the music output, and the screens that take turns in it (the menu, a
//! loading card, a demo, JOURNEY). A screen can open another over itself
//! and is told when that one ends; a screen that ends is dropped, and its
//! GPU memory and data with it.

use crate::gfx::{self, Gpu};
use crate::music::Player;
use std::time::Instant;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::Key;
use winit::window::{Fullscreen, Window};

/// What the shell lends a screen for a call.
pub struct Ctx<'a> {
    pub gpu: &'a Gpu,
    /// The window surface's format (what a screen's last pass writes).
    pub format: wgpu::TextureFormat,
    pub player: &'a mut Player,
    pub window: &'a Window,
}

/// Input for the top screen.
pub enum Input<'a> {
    /// A key pressed (F toggles fullscreen and never arrives).
    Key(&'a Key),
    /// The mouse moved to (x, y) window pixels.
    Cursor(f32, f32),
    /// The left button went down at the cursor.
    Click(f32, f32),
    /// Dragged by (dx, dy) pixels with the left button, in a window `h`
    /// pixels high.
    Drag(f32, f32, f32),
    /// The wheel turned by this many notches (a touchpad's two-finger
    /// scroll in notches of 40 logical pixels).
    Wheel(f32),
    /// A touchpad pinch, in wheel notches (+ spreads the fingers: zoom in):
    /// one notch for each 19% of magnification. macOS only (winit has no
    /// pinch elsewhere).
    Pinch(f32),
}

/// How a screen above ended, for the one under it.
#[derive(Clone, Debug, PartialEq)]
pub enum Ended {
    /// It played to its end.
    Finished,
    /// The viewer left it (Esc).
    Left,
    /// It could not go on.
    Failed(String),
}

/// What the shell does after a screen's call.
pub enum Step {
    Stay,
    /// Open this screen over the current one.
    Open(Box<dyn Screen>),
    /// Become this screen (the current one is dropped).
    Become(Box<dyn Screen>),
    /// End this screen; the one under it hears how.
    End(Ended),
    /// Close the program.
    Quit,
}

/// One thing that takes the window: the menu, a loading card, a demo.
pub trait Screen {
    /// The window's title while it shows.
    fn title(&self) -> String;
    /// Draws a frame into `out` (`size` pixels, [`Ctx::format`]).
    fn draw(&mut self, cx: &mut Ctx, out: &wgpu::TextureView, size: [u32; 2]) -> Step;
    fn input(&mut self, cx: &mut Ctx, input: Input) -> Step;
    /// When the next frame is wanted: `None` at every refresh of the
    /// display (the default), else not before this moment (the window
    /// sleeps until then, or until input). A still screen saves the
    /// battery.
    fn next_frame(&self) -> Option<Instant> {
        None
    }
    /// The screen opened over this one ended.
    fn resume(&mut self, _cx: &mut Ctx, _how: Ended) -> Step {
        Step::Stay
    }
}

/// The window's first look.
pub struct Window0 {
    pub title: String,
    /// Logical pixels.
    pub size: [f64; 2],
    pub fullscreen: bool,
    pub mute: bool,
}

/// Makes the first screen once the GPU is open.
pub type First = Box<dyn FnOnce(&mut Ctx) -> Result<Box<dyn Screen>, String>>;

struct Open {
    raw: gpu::Gpu,
    surface: gpu::Surface,
    gpu: Gpu,
}

struct Shell {
    fullscreen: bool,
    first: Option<First>,
    player: Player,
    // Screens (and their GPU resources) drop before the surface and device.
    stack: Vec<Box<dyn Screen>>,
    open: Option<Open>,
    error: Option<String>,
    cursor: Option<(f64, f64)>,
    dragging: bool,
}

/// Opens the window and runs screens in it until the last one ends.
/// The error is the one a failed last screen ended with.
pub fn run(look: Window0, first: First) -> Result<(), String> {
    let config = window::Config {
        title: look.title.clone(),
        app_id: "demos".into(),
        size: look.size,
        pace: window::Pace::OnDemand,
        ..window::Config::new(&look.title)
    };
    let shell = Shell {
        fullscreen: look.fullscreen,
        first: Some(first),
        player: Player::new(look.mute),
        stack: Vec::new(),
        open: None,
        error: None,
        cursor: None,
        dragging: false,
    };
    let mut shell = window::run(config, shell)?;
    // Screens (and their GPU resources) go before the device.
    shell.stack.clear();
    match shell.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

impl Shell {
    /// Runs `f` with a context, if the window is open.
    fn with_ctx<R>(&mut self, wctx: &window::Ctx, f: impl FnOnce(&mut Ctx) -> R) -> Option<R> {
        let o = self.open.as_ref()?;
        let window = wctx.window()?;
        let mut cx = Ctx {
            gpu: &o.gpu,
            format: o.surface.format(),
            player: &mut self.player,
            window,
        };
        Some(f(&mut cx))
    }

    /// Runs `f` on the top screen and carries out its step.
    fn on_top(
        &mut self,
        wctx: &mut window::Ctx,
        f: impl FnOnce(&mut dyn Screen, &mut Ctx) -> Step,
    ) {
        let Some(mut top) = self.stack.pop() else {
            wctx.exit();
            return;
        };
        let step = self
            .with_ctx(wctx, |cx| f(top.as_mut(), cx))
            .unwrap_or(Step::Stay);
        self.stack.push(top);
        self.apply(wctx, step);
    }

    fn apply(&mut self, wctx: &mut window::Ctx, mut step: Step) {
        loop {
            match step {
                Step::Stay => break,
                Step::Quit => {
                    wctx.exit();
                    break;
                }
                Step::Open(s) => {
                    self.stack.push(s);
                    break;
                }
                Step::Become(s) => {
                    self.stack.pop();
                    self.stack.push(s);
                    break;
                }
                Step::End(how) => {
                    // Drop the screen (and its GPU memory) before the next
                    // one starts anything.
                    self.stack.pop();
                    let Some(mut under) = self.stack.pop() else {
                        if let Ended::Failed(e) = how {
                            self.error = Some(e);
                        }
                        wctx.exit();
                        break;
                    };
                    self.player.stop();
                    step = self
                        .with_ctx(wctx, |cx| under.resume(cx, how))
                        .unwrap_or(Step::Stay);
                    self.stack.push(under);
                }
            }
        }
        self.retitle(wctx);
    }

    fn retitle(&self, wctx: &mut window::Ctx) {
        if let Some(title) = self.stack.last().map(|s| s.title()) {
            wctx.set_title(&title);
        }
    }

    /// Schedules the next frame according to the top screen's `next_frame`.
    fn schedule(&self, wctx: &mut window::Ctx) {
        wctx.cancel_wake();
        let Some(top) = self.stack.last() else {
            return;
        };
        match top.next_frame() {
            Some(at) if at > Instant::now() => wctx.wake_at(at),
            _ => wctx.redraw(),
        }
    }
}

/// A touchpad's scroll of `dy` screen pixels at `scale` screen pixels a
/// logical pixel, in wheel notches: 40 logical pixels a notch, at most 4 a
/// report (a fast flick is not a dozen notches at once).
fn wheel_notches(dy: f64, scale: f64) -> f32 {
    (dy / (40.0 * scale.max(0.5))).clamp(-4.0, 4.0) as f32
}

/// A pinch's magnification `m` (0.1 = 10% larger) in wheel notches: a notch
/// zooms by 2^0.25 (19%).
fn pinch_notches(m: f64) -> f32 {
    ((1.0 + m).max(0.01).log2() / 0.25) as f32
}

impl window::Game for Shell {
    fn open(&mut self, wctx: &mut window::Ctx) -> Result<(), String> {
        if self.fullscreen
            && let Some(w) = wctx.window()
        {
            w.set_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let (raw, surface) =
            gpu::Surface::open(wctx, &gfx::gpu_options("demos")).map_err(|e| e.0)?;
        eprintln!("{} ({:?})", raw.adapter.name, raw.adapter.backend);
        let gpu = Gpu::from_gpu(&raw);
        self.open = Some(Open { raw, surface, gpu });
        let first = self.first.take().ok_or("opened twice")?;
        let screen = self.with_ctx(wctx, first).ok_or("no window")??;
        self.stack.push(screen);
        self.retitle(wctx);
        Ok(())
    }

    fn resized(&mut self, wctx: &mut window::Ctx, size: [u32; 2]) {
        if let Some(o) = &mut self.open
            && let Err(e) = o.surface.resize(&o.raw, size)
        {
            eprintln!("demos: {e}");
        }
        wctx.redraw();
    }

    fn event(&mut self, wctx: &mut window::Ctx, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => {
                if let Key::Character(c) = logical_key
                    && c.eq_ignore_ascii_case("f")
                {
                    if let Some(w) = wctx.window() {
                        let full = w.fullscreen().is_some();
                        w.set_fullscreen(if full {
                            None
                        } else {
                            Some(Fullscreen::Borderless(None))
                        });
                    }
                    wctx.redraw();
                    return false;
                }
                self.on_top(wctx, |s, cx| s.input(cx, Input::Key(logical_key)));
                self.schedule(wctx);
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                self.dragging = *state == ElementState::Pressed;
                if let (true, Some((x, y))) = (self.dragging, self.cursor) {
                    self.on_top(wctx, |s, cx| s.input(cx, Input::Click(x as f32, y as f32)));
                    self.schedule(wctx);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let h = self.open.as_ref().map_or(1000.0, |o| {
                    let [_, h] = o.surface.size();
                    h as f32
                });
                let last = self.cursor.replace((position.x, position.y));
                self.on_top(wctx, |s, cx| {
                    s.input(cx, Input::Cursor(position.x as f32, position.y as f32))
                });
                if let (Some((x, y)), true) = (last, self.dragging) {
                    let (dx, dy) = ((position.x - x) as f32, (position.y - y) as f32);
                    self.on_top(wctx, |s, cx| s.input(cx, Input::Drag(dx, dy, h)));
                }
                self.schedule(wctx);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(p) => wheel_notches(p.y, wctx.scale()),
                };
                self.on_top(wctx, |s, cx| s.input(cx, Input::Wheel(steps)));
                self.schedule(wctx);
            }
            WindowEvent::PinchGesture { delta, .. } if delta.is_finite() => {
                let steps = pinch_notches(*delta);
                self.on_top(wctx, |s, cx| s.input(cx, Input::Pinch(steps)));
                self.schedule(wctx);
            }
            _ => {}
        }
        false
    }

    fn render(&mut self, wctx: &mut window::Ctx, _blend: f32) -> Result<(), String> {
        let (frame, size, raw) = {
            let Some(o) = &mut self.open else {
                return Ok(());
            };
            match o.surface.frame(&o.raw) {
                Ok(Some(frame)) => (frame, o.surface.size(), o.raw.clone()),
                Ok(None) => {
                    wctx.retry_later();
                    return Ok(());
                }
                Err(e) => return Err(e.0),
            }
        };
        self.on_top(wctx, |s, cx| s.draw(cx, &frame.view, size));
        frame.present(&raw);
        self.schedule(wctx);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pixel scrolls read the same on a dense screen; a flick is capped; a
    /// pinch to double the size is four notches, its reverse minus four.
    #[test]
    fn touchpad_amounts_in_notches() {
        assert_eq!(wheel_notches(40.0, 1.0), 1.0);
        assert_eq!(wheel_notches(80.0, 2.0), 1.0);
        assert_eq!(wheel_notches(-4000.0, 1.0), -4.0);
        assert!((pinch_notches(1.0) - 4.0).abs() < 1e-6);
        assert!((pinch_notches(-0.5) + 4.0).abs() < 1e-6);
        assert_eq!(pinch_notches(0.0), 0.0);
    }
}
