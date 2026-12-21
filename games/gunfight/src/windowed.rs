//! Played in a window (engine/window): the pages read once a frame, the
//! world stepped at `gunfight_sim::STEPS_PER_S` (at most two catch-up
//! steps a frame), each step's sounds heard, and one draw a frame between
//! the last step and the next; the wheel zooms, or scrolls the
//! inventory's panel under the cursor when it is taller than the screen.
//! While the window has the keyboard the system's cursor is hidden (the
//! game draws its own crosshair and pointer) and kept inside the window;
//! losing it lets go of every key, frees the cursor and pauses nothing
//! (Esc does). Quit from a page, or close the window.

use std::sync::Arc;

use gunfight_draw::{Frame, Renderer};
use gunfight_sim::Content;
use gunfight_sound::Sound;
use window::{Capture, Clock, Config, Ctx, Input, winit::event::WindowEvent};

use crate::{
    kept::Kept,
    play::{Play, Start},
};

/// Plays a run from `start` in a window until it is closed or quit.
/// Plays in a window, or with `--script WxH` from commands on stdin with no
/// window and no sound (see window::script), the game made inside the run:
/// a script never accesses the player's profile. An explicit private
/// SCRIPT_DATA_HOME lets scripts exercise New World and Continue.
pub fn run(
    content: Arc<Content>,
    start: Start,
    launch: &window::Launch,
    chosen: &crate::Chosen,
    (day, column): (Option<usize>, bool),
) -> Result<(), String> {
    let (days, blind, fps) = (chosen.days, chosen.blind, chosen.fps);
    let clock = Clock::new(gunfight_sim::STEPS_PER_S, 2);
    let config = Config {
        fixed: Some(clock),
        ..Config::new("gunfight")
    };
    let title = !days && start.room.is_none() && start.theme.is_none();
    let seed = start.seed;
    let make = || {
        let profile = !window::scripted() || window::data_dir("gunfight").is_some();
        let sound = if window::scripted() {
            Sound::silent()
        } else {
            Sound::start()
        };
        // One world made, the one asked for.
        let kept = profile.then(Kept::load);
        let mut play = if days {
            let route = if column {
                gunfight_sim::campaign::Route::Column
            } else {
                gunfight_sim::campaign::Route::Garrison
            };
            Play::for_days(content, seed, (day, route), kept)?
        } else if title {
            Play::for_title(content, start, kept)?
        } else {
            Play::new(content, start, false, kept)?
        };
        if fps {
            play.eyes = Some(crate::first::Eyes::new(&play.world));
        }
        Ok(Game {
            play,
            fly: view::Flyer::level(),
            gfx: None,
            sound,
            wheel: 0.0,
            failed: None,
        })
    };
    // `--script WxH --blind`: the same commands and the same steps with no
    // picture drawn and no GPU asked for (a `shot` is answered with an
    // error): for a program playing many runs by the status line.
    if chosen.preview && let Some(pixels) = launch.script {
        let commands = include_bytes!("../scripts/first-person.txt");
        window::script(&config, make, pixels, commands.as_slice(), std::io::stdout())
    } else if let (true, Some(pixels)) = (blind, launch.script) {
        window::Script::stdio(&config, make, pixels, false)
    } else {
        window::launch(config, launch, make)
    }
}

fn timings_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("GUNFIGHT_TIMINGS").is_some())
}

/// How high (m) the level fly camera sets off over the map: it draws at the
/// game's own zoom there, closer as it sinks and wider as it rises.
const FLY_HEIGHT: f32 = 40.0;

struct Game {
    play: Play,
    /// The free-fly camera (F10, as in every game), level over the map seen
    /// from straight above: W A S D pan it, Space and Q raise and lower it
    /// (the zoom). The fight waits while it flies.
    fly: view::Flyer,
    /// The GPU, the window's surface and the renderer, once the window is open.
    gfx: Option<(gpu::Gpu, gpu::Surface, Renderer)>,
    sound: Sound,
    /// Wheel notches turned and not yet given to the camera: a touchpad's
    /// part of one waits for the rest.
    wheel: f32,
    /// Why the run stopped, said when the frame is drawn.
    failed: Option<String>,
}

impl Game {
    /// The picture's size: the surface's, or the window's before it has one.
    fn size(&self, ctx: &Ctx) -> [u32; 2] {
        self.gfx
            .as_ref()
            .map_or_else(|| ctx.size(), |(_, surface, _)| surface.size())
    }
}

impl window::Game for Game {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        self.play.sized(ctx.size());
        if window::scripted() && ctx.offscreen().is_none() {
            self.play.fit(ctx.scale());
            ctx.capture(Capture::Confined);
            return Ok(());
        }
        let (gpu, surface) = gpu::Surface::open(ctx, &Renderer::options())?;
        let renderer =
            Renderer::new(&gpu, surface.format(), surface.size()).map_err(|e| e.to_string())?;
        self.gfx = Some((gpu, surface, renderer));
        self.play.fit(ctx.scale());
        ctx.capture(Capture::Confined);
        Ok(())
    }

    fn resized(&mut self, _: &mut Ctx, size: [u32; 2]) {
        if let Some((gpu, surface, renderer)) = &mut self.gfx {
            if let Err(why) = surface.resize(gpu, size) {
                eprintln!("gunfight: {why}");
            }
            renderer.resize(surface.size());
        }
    }

    fn event(&mut self, _: &mut Ctx, event: &WindowEvent) -> bool {
        if let WindowEvent::ScaleFactorChanged { scale_factor, .. } = event {
            self.play.fit(*scale_factor);
        }
        true
    }

    fn close(&mut self, ctx: &mut Ctx) {
        if self.play.save() {
            ctx.exit();
        }
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        ctx.capture(if self.play.looking() { Capture::Locked } else { Capture::Confined });
        // The profile's level, as the settings screen last left it.
        self.sound.volume(self.play.prefs().volume);
        if self.play.at_title() {
            self.sound.silence();
            let size = self.size(ctx);
            if let Err(reason) = self.play.frame(input, size) {
                self.failed = Some(reason);
            }
            if self.play.quit {
                ctx.exit();
            }
            return;
        }
        // The map's x and y as the shared camera's x and -z, its height the zoom.
        let centre = self.play.view().centre;
        let from = view::Eye {
            pos: glam::Vec3::new(centre.x, FLY_HEIGHT, -centre.y),
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
        };
        let flying = self
            .fly
            .frame(input, &view::Look::default(), from, dt, |_, _| 0.0)
            .is_some();
        if flying {
            return;
        }
        let size = self.size(ctx);
        if self.play.looking() && let Some(eyes) = &mut self.play.eyes {
            eyes.turn(input, dt);
        }
        if !self.play.wheel(input.wheel[1], size) && self.play.eyes.is_none() {
            self.wheel += input.wheel[1];
            let notches = self.wheel.trunc();
            self.wheel -= notches;
            self.play.camera.zoom(notches);
        }
        if let Err(why) = self.play.frame(input, size) {
            self.failed = Some(why);
        }
        if self.play.quit {
            ctx.exit();
        }
    }

    fn step(&mut self, ctx: &mut Ctx, input: &mut Input, _: f32) {
        if self.fly.eye().is_some() {
            self.sound.pause_ambience();
            return;
        }
        if self.play.at_title() {
            return;
        }
        let size = self.size(ctx);
        let began = std::time::Instant::now();
        // Only spend spare frame time on sleep. Every extra tick passes through
        // the same interruptions, inputs, needs and completed-step hooks.
        for iter in 0..120 {
            if !self.play.step(input, size) {
                if iter == 0 {
                    self.sound.pause_ambience();
                }
                break;
            }
            let sleeping = gunfight_sim::needs::sleeping(&self.play.world);
            if !sleeping || iter == 0 {
                self.sound.hear(&self.play.world);
                self.play.hearing_loss_s = self.sound.hearing_loss_s();
            }
            if let Some((_, _, renderer)) = &mut self.gfx {
                renderer.saw(&self.play.world);
            }
            if !sleeping || began.elapsed().as_millis() >= 6 {
                break;
            }
        }
    }

    fn status(&self) -> String {
        if let Some(line) = self.play.days_status().or_else(|| self.play.sandbox_status()) {
            return line;
        }
        let world = &self.play.world;
        let mut line = gunfight_sim::calendar::describe(world);
        if !world.settlement.places.is_empty() {
            let held = world
                .player
                .and_then(|p| gunfight_sim::items::in_hands(&world.items, p))
                .and_then(|id| world.def(id))
                .map_or("empty", |d| d.id.as_str());
            let road = gunfight_sim::map::travel::road(world);
            line.push_str(&format!(
                " streets={} zombies={} held={} exit={} detour_hours={}",
                world.settlement.places.len() / 7,
                gunfight_sim::residents::remaining(world),
                held,
                road.as_ref().map_or("closed", |r| r.destination),
                road.map_or(0, |r| r.detour_hours)
            ));
        }
        line
    }

    fn render(&mut self, ctx: &mut Ctx, blend: f32) -> Result<(), String> {
        if let Some(why) = self.failed.take() {
            return Err(why);
        }
        if self.gfx.is_none() {
            // No picture is drawn, but the frame is still laid out: a page's
            // choices are where a click finds them, and a new world lets go
            // of the wheel's part-notch, as when drawn.
            if self.play.changed() {
                self.wheel = 0.0;
                self.sound.silence();
            }
            let size = ctx.size();
            self.play.quads(size);
            return Ok(());
        }
        let Some((gpu, surface, renderer)) = &mut self.gfx else {
            return Ok(());
        };
        let swapped = self.play.changed();
        let swap_start = swapped.then(std::time::Instant::now);
        if swapped {
            self.wheel = 0.0;
            self.sound.silence();
            renderer.reset_world();
        }
        let reset_done = swap_start.map(|_| std::time::Instant::now());
        let Some(image) = surface.frame(gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        let size = surface.size();
        // The view where the steps left the player, or the fly camera's.
        let mut view = self.play.view();
        if let Some(e) = self.fly.eye() {
            view.centre = glam::Vec2::new(e.pos.x, -e.pos.z);
            view.pixels_per_m *= FLY_HEIGHT / e.pos.y.max(view::CLEARANCE);
        }
        let camera = self.play.eyes
            .filter(|_| !self.play.at_title() && self.fly.eye().is_none())
            .and_then(|eyes| eyes.camera(&self.play.world));
        if let Some(eye) = camera {
            view.centre = eye.eye.truncate();
            // Keep the ray budget bounded on high-DPI screens.
            view.pixels_per_m = 32.0 * size[0].div_ceil(960) as f32;
        }
        renderer.first_person(camera);
        let quads = self.play.quads(size);
        let frame = Frame {
            world: &self.play.world,
            blend,
            view,
            quads: &quads,
            sky: self.play.sky(),
            outline: self.play.outline(),
        };
        renderer
            .draw(&frame, &image.view)
            .map_err(|e| e.to_string())?;
        image.present(gpu);
        if let (Some(start), Some(reset_at)) = (swap_start, reset_done)
            && timings_enabled()
        {
            let now = std::time::Instant::now();
            eprintln!(
                "gunfight timing: renderer_reset={:.2}ms first_frame={:.2}ms",
                reset_at.saturating_duration_since(start).as_secs_f64() * 1e3,
                now.saturating_duration_since(start).as_secs_f64() * 1e3,
            );
        }
        Ok(())
    }
}
