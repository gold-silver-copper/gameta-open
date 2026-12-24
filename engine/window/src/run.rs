//! The winit side: opens the window, turns its events into [`Input`] and
//! runs frames when the [`Pacer`](crate::pace) says. A quit signal (SIGTERM,
//! SIGINT, SIGHUP) ends the loop the way a close does: the game is asked once
//! ([`Game::close`], to save), the loop stops presenting and returns, and the
//! game drops its surface and device normally. Killing a game that is still
//! presenting made the laptop's GPU driver time out, and once crash. A second
//! signal while the first is being handled ends the process at once (exit 1).

use crate::game::{Config, Core, Game, Out, Shown};
use crate::input::{Button, Capture, Mods};
use crate::pace::Pace;
#[cfg(not(target_family = "wasm"))]
use crate::quit::QuitSignals;
use std::sync::Arc;
#[cfg(not(target_family = "wasm"))]
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

/// A touchpad's pixels per wheel line.
const NOTCH_PX: f64 = 40.0;

/// What [`Game::open`] answers in a browser while the page is still opening
/// the GPU (`gpu::Surface::open` says it): the loop asks the game again
/// until it opens or fails. So a game opens its surface before it changes
/// anything of its own.
pub const NOT_YET: &str = "the page is still opening the GPU";
/// How long the loop waits before it asks again.
const ASK_AGAIN: Duration = Duration::from_millis(15);

struct Runner<G> {
    core: Core<G>,
    config: Config,
    out: Option<Out>,
    failed: Option<String>,
    /// The game answered [`NOT_YET`]: it is not open.
    opening: bool,
    /// The page held the pointer locked at the last look.
    #[cfg(target_family = "wasm")]
    locked: bool,
    #[cfg(feature = "pads")]
    pads: Option<gilrs::Gilrs>,
}

impl<G: Game> Runner<G> {
    fn fail(&mut self, el: &ActiveEventLoop, e: String) {
        #[cfg(target_family = "wasm")]
        crate::web::failed(&e);
        self.failed.get_or_insert(e);
        el.exit();
    }

    /// The game's side of a frame: frame and steps, no drawing.
    fn update(&mut self) {
        #[cfg(feature = "pads")]
        self.poll_pads();
        let Some(out) = self.out.as_mut() else { return };
        self.core.update(out, Instant::now());
    }

    fn render(&mut self, el: &ActiveEventLoop) {
        let Some(out) = self.out.as_mut() else { return };
        if let Err(e) = self.core.render(out, Instant::now()) {
            self.fail(el, e);
        }
    }

    #[cfg(feature = "pads")]
    fn poll_pads(&mut self) {
        use crate::input::{DEAD_ZONE, Pad, PadId, deadzone};
        use gilrs::{Axis, Button as B, EventType};
        let Some(g) = self.pads.as_mut() else { return };
        while let Some(e) = g.next_event() {
            let pad = PadId(usize::from(e.id));
            match e.event {
                EventType::ButtonPressed(b, _) => self.core.input(|i| i.press(Button::Pad(pad, b))),
                EventType::ButtonReleased(b, _) => {
                    self.core.input(|i| i.release(Button::Pad(pad, b)))
                }
                EventType::Disconnected => self.core.input(|i| i.disconnect(pad)),
                _ => {}
            }
        }
        let dz = |v: f32| deadzone(v, DEAD_ZONE);
        let pads: Vec<Pad> = g
            .gamepads()
            .map(|(id, p)| Pad {
                id: PadId(usize::from(id)),
                left: [dz(p.value(Axis::LeftStickX)), dz(p.value(Axis::LeftStickY))],
                right: [
                    dz(p.value(Axis::RightStickX)),
                    dz(p.value(Axis::RightStickY)),
                ],
                triggers: [B::LeftTrigger2, B::RightTrigger2]
                    .map(|b| p.button_data(b).map_or(0.0, |d| d.value())),
            })
            .collect();
        self.core.input(|i| i.set_pads(pads.clone()));
    }

    fn open(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let attrs = Window::default_attributes().with_title(self.config.title.clone());
        // (The page sizes its canvas.)
        #[cfg(target_family = "wasm")]
        let mut attrs = crate::web::on_canvas(attrs);
        #[cfg(not(target_family = "wasm"))]
        let mut attrs = attrs.with_inner_size(winit::dpi::LogicalSize::new(
            self.config.size[0],
            self.config.size[1],
        ));
        if let Some([w, h]) = self.config.min_size {
            attrs = attrs.with_min_inner_size(winit::dpi::LogicalSize::new(w, h));
        }
        #[cfg(all(
            unix,
            not(target_vendor = "apple"),
            not(target_os = "android"),
            not(target_os = "emscripten"),
            not(target_os = "redox")
        ))]
        let attrs = winit::platform::wayland::WindowAttributesExtWayland::with_name(
            attrs,
            self.config.app_id.clone(),
            self.config.app_id.clone(),
        );
        let window = Arc::new(
            el.create_window(attrs)
                .map_err(|e| format!("no window: {e}"))?,
        );
        let size = window.inner_size();
        let scale = window.scale_factor();
        self.core.input(|i| {
            i.size = [size.width, size.height];
            i.scale = scale;
        });
        let mut out = Out::Window(Shown {
            window,
            display: el.owned_display_handle(),
            title: self.config.title.clone(),
        });
        let opened = self.core.open(&mut out, Instant::now());
        self.out = Some(out);
        self.opened(opened)
    }

    /// What the game answered when asked to open: a browser's "not yet" is
    /// no failure.
    fn opened(&mut self, opened: Result<(), String>) -> Result<(), String> {
        self.opening = opened.as_ref().is_err_and(|e| e == NOT_YET);
        if self.opening {
            return Ok(());
        }
        #[cfg(target_family = "wasm")]
        if opened.is_ok() {
            crate::web::playing();
        }
        opened
    }

    /// Asks a game that is not open yet again, and tells it the window's
    /// size once it is (the page may have changed it meanwhile).
    fn open_again(&mut self) -> Result<(), String> {
        let Some(out) = self.out.as_mut() else {
            return Ok(());
        };
        let opened = self.core.open(out, Instant::now());
        self.opened(opened)?;
        let Some(out) = self.out.as_mut().filter(|_| !self.opening) else {
            return Ok(());
        };
        let size = out.size();
        self.core.input(|i| i.size = size);
        if size.iter().all(|v| *v > 0) {
            self.core
                .call(out, Instant::now(), |g, ctx| g.resized(ctx, size));
        }
        Ok(())
    }

    /// The browser lets a locked pointer go on Escape and keeps the key to
    /// itself: the game is given the Escape. A click takes the pointer again
    /// (a page may lock it only then).
    #[cfg(target_family = "wasm")]
    fn watch_pointer(&mut self) {
        let locked = crate::web::pointer_locked();
        if self.locked && !locked && self.core.state.wanted == Capture::Locked {
            let escape = Button::Key(winit::keyboard::KeyCode::Escape);
            self.core.input(|i| {
                i.press(escape);
                i.release(escape);
            });
        }
        self.locked = locked;
    }
}

/// Wakes the loop: a quit signal arrived (never in a browser).
#[cfg_attr(target_family = "wasm", allow(dead_code))]
pub(crate) struct Quit;

impl<G: Game> ApplicationHandler<Quit> for Runner<G> {
    fn user_event(&mut self, el: &ActiveEventLoop, _: Quit) {
        if let Some(out) = self.out.as_mut() {
            self.core.quit(out, Instant::now());
        }
        el.exit();
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.out.is_none()
            && let Err(e) = self.open(el)
        {
            self.fail(el, e);
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(out) = self.out.as_mut() else { return };
        let core = &mut self.core;
        if self.opening {
            // (The game is told the size when it opens.)
            if let WindowEvent::Focused(on) = event {
                core.focus(out, on);
            }
            return;
        }
        let dirty = core.call(out, Instant::now(), |g, ctx| g.event(ctx, &event));
        let mut input_event = true;
        match event {
            WindowEvent::CloseRequested => core.call(out, Instant::now(), |g, ctx| g.close(ctx)),
            WindowEvent::Resized(s) => {
                core.input(|i| i.size = [s.width, s.height]);
                if s.width > 0 && s.height > 0 {
                    core.call(out, Instant::now(), |g, ctx| {
                        g.resized(ctx, [s.width, s.height])
                    });
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                core.input(|i| i.scale = scale_factor)
            }
            WindowEvent::Focused(on) => core.focus(out, on),
            WindowEvent::Occluded(hidden) => {
                core.state.pacer.hidden(hidden);
                input_event = false;
            }
            WindowEvent::ModifiersChanged(m) => {
                let s = m.state();
                let mods = Mods {
                    shift: s.shift_key(),
                    ctrl: s.control_key(),
                    alt: s.alt_key(),
                    logo: s.super_key(),
                };
                core.input(|i| i.mods = mods);
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                let down = event.state == ElementState::Pressed;
                let (code, key, text) = (
                    event.physical_key,
                    &event.logical_key,
                    event.text.as_deref(),
                );
                core.input(|i| i.key_event(code, key, text, down, event.repeat, is_synthetic));
            }
            WindowEvent::MouseInput { state, button, .. } => match state {
                ElementState::Pressed => {
                    #[cfg(target_family = "wasm")]
                    if !self.locked {
                        core.hold_again(out);
                    }
                    core.input(|i| i.press(Button::Mouse(button)));
                }
                ElementState::Released => core.input(|i| i.release(Button::Mouse(button))),
            },
            WindowEvent::CursorMoved { position, .. } => {
                let at = [position.x as f32, position.y as f32];
                // Held pointers report raw motion instead (device_event).
                let free = core.state.captured == Capture::Off;
                core.input(|i| i.moved_to(at, free));
            }
            WindowEvent::CursorLeft { .. } => core.input(|i| i.cursor = None),
            WindowEvent::MouseWheel { delta, .. } => {
                let [x, y] = match delta {
                    MouseScrollDelta::LineDelta(x, y) => [x, y],
                    MouseScrollDelta::PixelDelta(p) => {
                        [(p.x / NOTCH_PX) as f32, (p.y / NOTCH_PX) as f32]
                    }
                };
                core.input(|i| {
                    i.wheel[0] += x;
                    i.wheel[1] += y;
                });
            }
            // Drawing happens only here: the window allows a frame when the
            // compositor wants one (on Wayland never while out of sight), so
            // a present never waits on a hidden window.
            WindowEvent::RedrawRequested => {
                input_event = false;
                self.core.state.pacer.allowed();
                if !matches!(self.config.pace, Pace::Timer(_)) {
                    self.update();
                }
                self.render(el);
            }
            _ => input_event = false,
        }
        if input_event && dirty {
            self.core.state.pacer.redraw();
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        let held = self.core.state.focused && self.core.state.captured != Capture::Off;
        if let (DeviceEvent::MouseMotion { delta: (dx, dy) }, true) = (event, held) {
            self.core.input(|i| i.raw_motion([dx as f32, dy as f32]));
        }
    }

    #[cfg(target_family = "wasm")]
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if self.failed.is_none() {
            crate::web::ended();
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.core.state.exit || self.failed.is_some() {
            el.exit();
            return;
        }
        let Some(Out::Window(shown)) = &self.out else {
            return;
        };
        let window = shown.window.clone();
        if self.opening {
            if let Err(e) = self.open_again() {
                self.fail(el, e);
                return;
            }
            if self.opening {
                el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + ASK_AGAIN));
                return;
            }
        }
        #[cfg(target_family = "wasm")]
        self.watch_pointer();
        let now = Instant::now();
        if self.core.state.pacer.due(now) {
            if matches!(self.config.pace, Pace::Timer(_)) {
                self.update();
            }
            window.request_redraw();
            self.core.state.pacer.asked(now);
        } else if self.core.state.pacer.stalled(now) {
            self.update();
        }
        if self.core.state.exit {
            el.exit();
            return;
        }
        el.set_control_flow(
            self.core
                .state
                .pacer
                .until()
                .map_or(ControlFlow::Wait, ControlFlow::WaitUntil),
        );
    }
}

/// Opens the window and runs `game` until it exits; gives the game back. In
/// a browser it never returns: the page's own loop runs the game from here
/// on, and what the caller does after it is not done.
pub fn run<G: Game>(config: Config, game: G) -> Result<G, String> {
    let el = EventLoop::<Quit>::with_user_event()
        .build()
        .map_err(|e| format!("no window system: {e}"))?;
    el.set_control_flow(ControlFlow::Wait);
    #[cfg(target_family = "wasm")]
    crate::web::watch_panics();
    #[cfg(not(target_family = "wasm"))]
    let quit = QuitSignals::watch()?;
    #[cfg(not(target_family = "wasm"))]
    let done = Arc::new(AtomicBool::new(false));
    #[cfg(not(target_family = "wasm"))]
    let waker = wake_on_quit(&el, quit.flag(), done.clone())?;
    let mut r = Runner {
        core: Core::new(&config, game),
        config,
        out: None,
        failed: None,
        opening: false,
        #[cfg(target_family = "wasm")]
        locked: false,
        #[cfg(feature = "pads")]
        pads: gilrs::Gilrs::new()
            .map_err(|e| eprintln!("gamepads unavailable: {e}"))
            .ok(),
    };
    let ran = el.run_app(&mut r).map_err(|e| e.to_string());
    #[cfg(not(target_family = "wasm"))]
    {
        done.store(true, Ordering::SeqCst);
        let _ = waker.join();
        drop(quit);
    }
    ran?;
    match r.failed {
        Some(e) => Err(e),
        None => Ok(r.core.game),
    }
}

#[cfg(not(target_family = "wasm"))]
/// Wakes the loop with [`Quit`] when a quit signal has set `flag`; checks
/// every 50 ms until `done`. A flag, not a signal handler, does the work, so
/// a signal that arrives at any moment of the run is never lost.
fn wake_on_quit(
    el: &EventLoop<Quit>,
    flag: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
) -> Result<std::thread::JoinHandle<()>, String> {
    let proxy = el.create_proxy();
    std::thread::Builder::new()
        .name("quit signals".into())
        .spawn(move || {
            while !done.load(Ordering::SeqCst) {
                if flag.load(Ordering::SeqCst) {
                    let _ = proxy.send_event(Quit);
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        })
        .map_err(|e| format!("cannot watch for quit signals: {e}"))
}
