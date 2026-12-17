//! The one window of the program: its event loop, surface and GPU device,
//! the music output, and the screens that take turns in it (the menu, a
//! loading card, a demo, JOURNEY). A screen can open another over itself
//! and is told when that one ends; a screen that ends is dropped, and its
//! GPU memory and data with it.

use crate::gfx::Gpu;
use crate::music::Player;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle};
use winit::keyboard::Key;
use winit::window::{Fullscreen, Window, WindowId};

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
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
}

struct Shell {
    look: Window0,
    display: OwnedDisplayHandle,
    first: Option<First>,
    open: Option<Open>,
    player: Player,
    stack: Vec<Box<dyn Screen>>,
    error: Option<String>,
    cursor: Option<(f64, f64)>,
    dragging: bool,
    title: String,
}

/// Opens the window and runs screens in it until the last one ends.
/// The error is the one a failed last screen ended with.
pub fn run(look: Window0, first: First) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|e| format!("no event loop: {e}"))?;
    // Frames are asked for (about_to_wait) and paced by the display's
    // refresh; the loop sleeps in between rather than spinning.
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut shell = Shell {
        player: Player::new(look.mute),
        title: look.title.clone(),
        look,
        display: event_loop.owned_display_handle(),
        first: Some(first),
        open: None,
        stack: Vec::new(),
        error: None,
        cursor: None,
        dragging: false,
    };
    event_loop
        .run_app(&mut shell)
        .map_err(|e| format!("event loop: {e}"))?;
    // Screens (and their GPU resources) go before the device.
    shell.stack.clear();
    match shell.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

impl Shell {
    fn open(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let [ww, wh] = self.look.size;
        let mut attrs = Window::default_attributes()
            .with_title(self.look.title.clone())
            .with_inner_size(winit::dpi::LogicalSize::new(ww, wh));
        if self.look.fullscreen {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let window = Arc::new(
            el.create_window(attrs)
                .map_err(|e| format!("no window: {e}"))?,
        );
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                Box::new(self.display.clone()),
            ));
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| format!("no surface: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| format!("no GPU adapter: {e}"))?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("the surface suits no adapter")?;
        let caps = surface.get_capabilities(&adapter);
        if let Some(f) = caps
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
        {
            config.format = f;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        config.desired_maximum_frame_latency = 2;
        let gpu = Gpu::open(&adapter, "demos")?;
        eprintln!(
            "{} ({:?})",
            adapter.get_info().name,
            adapter.get_info().backend
        );
        surface.configure(&gpu.device, &config);
        self.open = Some(Open {
            window,
            surface,
            config,
            gpu,
        });
        let first = self.first.take().ok_or("opened twice")?;
        let screen = self.with_ctx(|cx| first(cx)).ok_or("no window")??;
        self.stack.push(screen);
        self.retitle();
        Ok(())
    }

    /// Runs `f` with a context, if the window is open.
    fn with_ctx<R>(&mut self, f: impl FnOnce(&mut Ctx) -> R) -> Option<R> {
        let o = self.open.as_ref()?;
        let mut cx = Ctx {
            gpu: &o.gpu,
            format: o.config.format,
            player: &mut self.player,
            window: &o.window,
        };
        Some(f(&mut cx))
    }

    /// Runs `f` on the top screen and carries out its step.
    fn on_top(&mut self, el: &ActiveEventLoop, f: impl FnOnce(&mut dyn Screen, &mut Ctx) -> Step) {
        let Some(mut top) = self.stack.pop() else {
            el.exit();
            return;
        };
        let step = self
            .with_ctx(|cx| f(top.as_mut(), cx))
            .unwrap_or(Step::Stay);
        self.stack.push(top);
        self.apply(el, step);
    }

    fn apply(&mut self, el: &ActiveEventLoop, step: Step) {
        let mut step = step;
        loop {
            match step {
                Step::Stay => break,
                Step::Quit => {
                    el.exit();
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
                        el.exit();
                        break;
                    };
                    self.player.stop();
                    step = self
                        .with_ctx(|cx| under.resume(cx, how))
                        .unwrap_or(Step::Stay);
                    self.stack.push(under);
                }
            }
        }
        self.retitle();
    }

    fn retitle(&mut self) {
        let Some(title) = self.stack.last().map(|s| s.title()) else {
            return;
        };
        if title != self.title
            && let Some(o) = &self.open
        {
            o.window.set_title(&title);
            self.title = title;
        }
    }

    fn draw(&mut self, el: &ActiveEventLoop) {
        let Some(o) = &mut self.open else {
            return;
        };
        let texture = match o.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                o.surface.configure(&o.gpu.device, &o.config);
                return;
            }
            _ => return,
        };
        let view = texture.texture.create_view(&Default::default());
        let size = [o.config.width, o.config.height];
        let window = o.window.clone();
        let queue = o.gpu.queue.clone();
        self.on_top(el, |s, cx| s.draw(cx, &view, size));
        window.pre_present_notify();
        queue.present(texture);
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

impl ApplicationHandler for Shell {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        if let Err(e) = self.open(el) {
            self.error = Some(e);
            el.exit();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => {
                if let Some(o) = &mut self.open
                    && size.width > 0
                    && size.height > 0
                {
                    o.config.width = size.width;
                    o.config.height = size.height;
                    o.surface.configure(&o.gpu.device, &o.config);
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => {
                if let Key::Character(c) = &logical_key
                    && c.eq_ignore_ascii_case("f")
                {
                    if let Some(o) = &self.open {
                        let full = o.window.fullscreen().is_some();
                        o.window.set_fullscreen(if full {
                            None
                        } else {
                            Some(Fullscreen::Borderless(None))
                        });
                    }
                    return;
                }
                self.on_top(el, |s, cx| s.input(cx, Input::Key(&logical_key)));
            }
            WindowEvent::RedrawRequested => self.draw(el),
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                self.dragging = state == ElementState::Pressed;
                if let (true, Some((x, y))) = (self.dragging, self.cursor) {
                    self.on_top(el, |s, cx| s.input(cx, Input::Click(x as f32, y as f32)));
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let h = self
                    .open
                    .as_ref()
                    .map(|o| o.config.height as f32)
                    .unwrap_or(1000.0);
                let last = self.cursor.replace((position.x, position.y));
                self.on_top(el, |s, cx| {
                    s.input(cx, Input::Cursor(position.x as f32, position.y as f32))
                });
                if let (Some((x, y)), true) = (last, self.dragging) {
                    let (dx, dy) = ((position.x - x) as f32, (position.y - y) as f32);
                    self.on_top(el, |s, cx| s.input(cx, Input::Drag(dx, dy, h)));
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => {
                        let scale = self.open.as_ref().map_or(1.0, |o| o.window.scale_factor());
                        wheel_notches(p.y, scale)
                    }
                };
                self.on_top(el, |s, cx| s.input(cx, Input::Wheel(steps)));
            }
            WindowEvent::PinchGesture { delta, .. } if delta.is_finite() => {
                let steps = pinch_notches(delta);
                self.on_top(el, |s, cx| s.input(cx, Input::Pinch(steps)));
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(o) = &self.open else {
            return;
        };
        match self.stack.last().and_then(|s| s.next_frame()) {
            Some(at) if at > Instant::now() => el.set_control_flow(ControlFlow::WaitUntil(at)),
            _ => {
                el.set_control_flow(ControlFlow::Wait);
                o.window.request_redraw();
            }
        }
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
