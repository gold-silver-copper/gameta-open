//! The wardrobe as a window's game: keys, the mouse and the panel's
//! widgets become the studio's actions, and each frame the studio's shot
//! is drawn small and shown big with the panel written over it.

use crate::panel;
use crate::render::Renderer;
use crate::room::Target;
use crate::studio::{Action, MOODS, Mode, Studio, Walk};
use glam::Vec2;
use gpu::{Gpu, Options, Painter, Surface};
use ui::{Kind, Ui};
use window::{Button, Capture, Ctx, Game, Input, KeyCode, MouseButton};

/// How the wardrobe starts: what its command line asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub seed: u64,
    pub mode: Mode,
    /// A preset by (part of) its name.
    pub preset: Option<String>,
    /// The turntable's eye round from the front, or the way the walker
    /// looks, in degrees.
    pub angle: Option<f32>,
    /// The light, by (part of) its name.
    pub light: Option<String>,
    /// The prop the walker stands before.
    pub at: Option<Target>,
}

impl Default for Start {
    fn default() -> Start {
        Start {
            seed: 1,
            mode: Mode::Turntable,
            preset: None,
            angle: None,
            light: None,
            at: None,
        }
    }
}

/// What draws.
struct Gfx {
    gpu: Gpu,
    surface: Surface,
    renderer: Renderer,
    painter: Painter,
}

pub struct App {
    pub studio: Studio,
    ui: Ui<Action>,
    gfx: Option<Gfx>,
    look: view::Look,
    /// In the yard, the mouse looks about (the pointer is asked for).
    looking: bool,
    /// The window does hold the pointer: what it answered when last asked.
    held: bool,
}

impl App {
    pub fn new(start: &Start) -> Result<App, String> {
        let mut studio = Studio::new(start.seed);
        if let Some(name) = &start.preset {
            studio.choose(name)?;
        }
        if let Some(light) = &start.light {
            let wanted = light.to_lowercase();
            let found = MOODS
                .iter()
                .position(|m| m.name.to_lowercase().contains(&wanted));
            studio.mood = found.ok_or_else(|| {
                let names: Vec<_> = MOODS.iter().map(|m| m.name).collect();
                format!("no light called {light:?}: there are {}", names.join(", "))
            })?;
        }
        if start.mode == Mode::FirstPerson {
            studio.apply(Action::ToggleMode);
        }
        if let Some(target) = start.at {
            studio.face(target);
        }
        if let Some(degrees) = start.angle {
            if !degrees.is_finite() {
                return Err(format!("an angle is a number of degrees, not {degrees}"));
            }
            studio.orbit = degrees.to_radians().rem_euclid(std::f32::consts::TAU);
            studio.look.yaw = studio.orbit;
        }
        Ok(App {
            studio,
            ui: Ui::new(panel::theme()),
            gfx: None,
            look: view::Look::default(),
            looking: start.mode == Mode::FirstPerson,
            held: false,
        })
    }

    /// What the window answered when asked to hold the pointer (`asked`)
    /// or to let it go. Refused while it has the focus, the asking is
    /// dropped, so that the next click on the picture asks afresh (asking
    /// twice running for the same thing tells the window nothing); without
    /// the focus it is only waiting to be held again.
    fn answered(&mut self, asked: bool, got: Capture, focused: bool) {
        self.held = got != Capture::Off;
        if asked && !self.held && focused {
            self.looking = false;
            self.studio.message =
                "The mouse is not held: click to try again, or drag to look.".into();
        }
    }

    /// Texts the panel could not fit when it was last drawn.
    pub fn clipped(&self) -> usize {
        self.ui.clipped()
    }

    /// The keys and mouse of the turntable.
    fn turntable(&mut self, input: &Input, size: [u32; 2], dt: f32) -> Walk {
        let pressed = |key| input.key_pressed(key);
        if pressed(KeyCode::Space) {
            self.studio.apply(Action::Use);
        }
        if pressed(KeyCode::KeyW) {
            self.studio.apply(Action::Walk);
        }
        if pressed(KeyCode::KeyF) {
            self.studio.apply(Action::CloseUp);
        }
        if pressed(KeyCode::KeyH) {
            self.studio.apply(Action::Hood);
        }
        let panel = panel::width(Mode::Turntable, size);
        let over_picture = input.cursor.is_some_and(|[x, _]| x > panel);
        if pressed(KeyCode::KeyC) || (self.studio.sheet && pressed(KeyCode::Escape)) {
            self.studio.apply(Action::Sheet);
        } else if self.studio.sheet && pressed(KeyCode::Enter) {
            self.studio.apply(Action::Inspect(self.studio.dir()));
        }
        if pressed(KeyCode::KeyR) {
            self.studio.elevation = 0.0;
        }
        let step = i32::from(pressed(KeyCode::ArrowRight)) - i32::from(pressed(KeyCode::ArrowLeft));
        if step != 0 {
            self.studio.apply(Action::Turn(step));
        }
        let rise = i32::from(pressed(KeyCode::ArrowUp)) - i32::from(pressed(KeyCode::ArrowDown));
        if rise != 0 {
            self.studio.elevation =
                self.studio.dir().elevation().radians() + rise as f32 * std::f32::consts::FRAC_PI_6;
        }
        let keys = f32::from(u8::from(input.key(KeyCode::KeyD)))
            - f32::from(u8::from(input.key(KeyCode::KeyA)));
        let dragging = input.held(Button::Mouse(MouseButton::Right)) && over_picture;
        let drag = if dragging {
            input.cursor_delta[0] * 0.01
        } else {
            0.0
        };
        Walk {
            orbit: keys * 1.8 * dt + drag,
            elevation: if dragging {
                -input.cursor_delta[1] * 0.01
            } else {
                0.0
            },
            zoom: if over_picture && !self.studio.sheet {
                -input.wheel[1] * 0.25
            } else {
                0.0
            },
            ..Walk::default()
        }
    }

    /// The keys and mouse of the yard. `clicked` is whether this frame's
    /// click was a widget's.
    fn yard(&mut self, input: &Input, clicked: bool) -> Walk {
        let click = input.pressed(Button::Mouse(MouseButton::Left));
        let held = input.captured != Capture::Off;
        if input.key_pressed(KeyCode::Escape) {
            self.looking = false;
        } else if click && !held && !clicked {
            // A click on the picture takes the pointer; the next uses.
            self.looking = true;
        } else if (click && held) || input.key_pressed(KeyCode::Space) {
            self.studio.apply(Action::Use);
        }
        if input.key_pressed(KeyCode::KeyR) {
            self.studio.apply(Action::Mend);
        }
        Walk {
            stride: Vec2::new(
                input.axis(KeyCode::KeyW, KeyCode::KeyS),
                input.axis(KeyCode::KeyD, KeyCode::KeyA),
            ),
            turn: self.look.turn(input),
            ..Walk::default()
        }
    }
}

impl Game for App {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        // A plain headless run (a test) has nothing to draw on.
        if ctx.window().is_none() && ctx.offscreen().is_none() {
            return Ok(());
        }
        let options = Options {
            label: "wardrobe",
            ..Options::default()
        };
        let (gpu, surface) = Surface::open(ctx, &options)?;
        self.gfx = Some(Gfx {
            renderer: Renderer::new(&gpu, surface.format()),
            painter: Painter::new(&gpu.device, surface.format()),
            surface,
            gpu,
        });
        Ok(())
    }

    fn resized(&mut self, _ctx: &mut Ctx, size: [u32; 2]) {
        if let Some(gfx) = &mut self.gfx
            && let Err(e) = gfx.surface.resize(&gfx.gpu, size)
        {
            eprintln!("wardrobe: {e}");
        }
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        // The widgets first: a click on one is its own and nothing else's.
        let mut clicked = false;
        if input.captured == Capture::Off {
            for event in self.ui.input(input) {
                if event.kind == Kind::Click {
                    clicked = true;
                    self.studio.apply(event.action);
                }
            }
        }
        if input.key_pressed(KeyCode::Tab) {
            self.studio.apply(Action::ToggleMode);
            self.looking = self.studio.mode == Mode::FirstPerson;
        }
        if input.key_pressed(KeyCode::KeyM) {
            self.studio.apply(Action::Style);
        }
        if input.key_pressed(KeyCode::KeyL) {
            self.studio.apply(Action::Mood(1));
        }
        let walk = match self.studio.mode {
            Mode::Turntable => self.turntable(input, ctx.size(), dt),
            Mode::FirstPerson => self.yard(input, clicked),
        };
        let hold = self.looking && self.studio.mode == Mode::FirstPerson;
        let got = ctx.capture(if hold { Capture::Locked } else { Capture::Off });
        self.answered(hold, got, input.focused);
        self.studio.tick(dt, walk);
    }

    fn render(&mut self, ctx: &mut Ctx, _blend: f32) -> Result<(), String> {
        let size = self.gfx.as_ref().map_or(ctx.size(), |g| g.surface.size());
        // Laid out whether or not there is anything to draw on, so a run
        // with no pictures still finds a text that does not fit. The yard's
        // words go by whether the pointer is held, not by its being asked
        // for: unheld, the way back is still there to click.
        let paint = panel::draw(&mut self.ui, &self.studio, size, self.held);
        let Some(gfx) = &mut self.gfx else {
            return Ok(());
        };
        let Some(frame) = gfx.surface.frame(&gfx.gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        let shot = self.studio.shot(size, panel::width(self.studio.mode, size));
        let mut encoder = gfx.gpu.device.create_command_encoder(&Default::default());
        let target = (&frame.view, size);
        gfx.renderer
            .draw(&gfx.gpu, &mut encoder, target, &shot.scene())?;
        gfx.painter
            .draw(&gfx.gpu, &mut encoder, target, None, &[&paint]);
        gfx.gpu.queue.submit([encoder.finish()]);
        frame.present(&gfx.gpu);
        Ok(())
    }

    fn status(&self) -> String {
        format!("{} clipped={}", self.studio.status(), self.clipped())
    }
}

#[cfg(test)]
mod tests;
