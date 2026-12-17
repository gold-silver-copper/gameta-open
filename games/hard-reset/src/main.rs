//! HARD RESET. Escape opens the hub. `--map NAME` selects an environment. `--script WxH` uses the
//! workspace's virtual window, clock and isolated save directory.
mod api;
mod arcade;
mod audio;
mod content;
mod hud;
mod items;
mod maps;
mod mechanisms;
mod menu;
mod pack;
mod props;
mod render;
mod room;
mod save;
mod settings;
mod sim;
mod space;
#[cfg(test)]
mod tests;

use api::{Body, View};
use audio::Audio;
use content::Library;
use glam::{Vec2, Vec3};
use maps::Map;
use menu::{Menu, Op, Page};
use settings::{Action, Cmd};
use sim::Sim;
use surf::body::basis;
use window::{Capture, Ctx, Game, Input, KeyCode::*};

fn main() -> Result<(), String> {
    let launch = window::Launch::from_env(window::Seeded::No)?;
    let requested = Map::parse(&launch.args)?;
    let config = window::Config {
        app_id: "hard-reset".into(),
        min_size: Some([720.0, 450.0]),
        ..window::Config::new("HARD RESET")
    };
    window::launch(config, &launch, || App::new(requested))
}

struct Display {
    gpu: gpu::Gpu,
    surface: gpu::Surface,
    renderer: render::Renderer,
}

#[derive(Default)]
struct Steering {
    mouse: Vec2,
    arrows: Vec2,
    free: bool,
}

impl Steering {
    fn sample(&mut self, cfg: &settings::Settings, i: &Input) {
        let [x, y] = if i.captured == Capture::Off {
            i.cursor_delta
        } else {
            i.look
        };
        let movement = Vec2::new(x, if cfg.invert { y } else { -y });
        if movement.is_finite() {
            self.mouse += movement * (0.001 * cfg.sensitivity);
        }
        self.arrows = Vec2::new(
            i.axis(ArrowRight, ArrowLeft) * 2.45,
            i.axis(ArrowUp, ArrowDown) * 1.78,
        );
        self.free = i.key(cfg.key(Action::Head));
    }
    fn turn(&mut self, sim: &mut Sim, remaining: u32) {
        let part = self.mouse / remaining.max(1) as f32;
        self.mouse -= part;
        let delta = part * (1.0 - 0.46 * sim.w.body.focus) + self.arrows * sim::DT;
        if self.free {
            sim.head = (sim.head + delta.x).clamp(-1.52, 1.52);
        } else {
            sim.w.body.yaw = (sim.w.body.yaw + delta.x) % std::f32::consts::TAU;
            sim.head *= (-19.0 * sim::DT).exp();
        }
        sim.w.pitch = (sim.w.pitch + delta.y).clamp(-1.54, 1.54);
    }
}

struct App {
    sim: Sim,
    archive: save::Archive,
    menu: Menu,
    screen: Option<Display>,
    audio: Audio,
    steering: Steering,
    cmd: Cmd,
    last: Cmd,
    clock: window::Clock,
    frame_at: Option<std::time::Instant>,
    block_click: bool,
    confirm_close: bool,
    focused: bool,
}

impl App {
    fn new(requested: Option<Map>) -> Result<Self, String> {
        let mut menu = Menu::default();
        let (lib, warning) = match menu.modules.start() {
            Ok(lib) => {
                let faults = menu.modules.faults();
                let warning =
                    (faults > 0).then(|| format!("{faults} blocked packs / ESC > Modules"));
                (lib, warning)
            }
            Err(e) => (Library::stock()?, Some(e)),
        };
        let restored = save::Archive::open().and_then(|archive| {
            let (sim, profile) = archive.start(requested, lib.clone())?;
            Ok((archive, sim, profile))
        });
        let (archive, mut sim, profile) = match restored {
            Ok(data) => data,
            Err(e) => {
                eprintln!("Session error: {e}");
                menu.locked_save = true;
                let map = requested.unwrap_or_default();
                let mut sim = Sim::new(map, map.build(), lib)?;
                sim.say(format!("Autosave off: {e}"));
                sim.notice_time = 10.0;
                (save::Archive::default(), sim, save::Profile::default())
            }
        };
        menu.profile = profile;
        if let Some(msg) = warning {
            eprintln!("Module error: {msg}");
            if !menu.locked_save {
                sim.say(msg);
            }
        }
        Ok(Self {
            sim,
            archive,
            menu,
            screen: None,
            audio: Audio::new(),
            steering: Steering::default(),
            cmd: Cmd::default(),
            last: Cmd::default(),
            clock: window::Clock::new(100, 20),
            frame_at: None,
            block_click: false,
            confirm_close: false,
            focused: false,
        })
    }
    fn switch_map(&mut self, ctx: &mut Ctx, map: Map) {
        if map == self.sim.map {
            return;
        }
        if let Err(e) = self.archive.switch(&mut self.sim, &self.menu.profile, map) {
            eprintln!("{}: {e}", map.label());
            self.sim.say(e);
            return;
        }
        if let Some(d) = &mut self.screen {
            d.renderer = render::Renderer::new(&d.gpu, d.surface.format(), &self.sim.room);
        }
        ctx.set_title(&map.title());
        let variant = self.menu.page == Page::Mods;
        self.menu.enter_map(&mut self.sim);
        if variant {
            // Travel commits independently. Never overwrite the destination
            // before the player has a chance to save it or reconsider.
            self.menu.go(Page::Mods, &mut self.sim);
            self.menu.selected = self
                .menu
                .rows
                .iter()
                .position(|r| matches!(r.op, Op::Variant))
                .unwrap_or(0);
            self.sim.say("Base loaded / F5 to back up before replacing");
        } else {
            self.sim.say(map.label());
        }
    }
    fn play_input(&mut self, i: &Input) {
        let cfg = &mut self.menu.profile.settings;
        let next = if i.key_pressed(Escape) {
            Page::Hub
        } else if i.key_pressed(F1) {
            Page::Keys
        } else if i.key_pressed(F2) {
            Page::Face
        } else if i.key_pressed(F3) {
            Page::Gear
        } else if i.key_pressed(cfg.key(Action::Bag)) {
            Page::Bag
        } else if i.key_pressed(cfg.key(Action::Build)) {
            Page::Tools
        } else {
            Page::Play
        };
        if next != Page::Play {
            self.menu.go(next, &mut self.sim);
            return;
        }
        if i.key_pressed(F10) {
            cfg.hud = !cfg.hud;
        }
        if i.key_pressed(F6) {
            self.sim.retry();
        }
    }
    fn flush_audio(&mut self) {
        let (eye, yaw) = if let Some(review) = self.menu.review {
            let (eye, yaw, ..) = review.camera(&self.sim, self.body());
            (eye, yaw)
        } else {
            (self.sim.eye(), self.sim.w.body.yaw + self.sim.head)
        };
        let right = basis(yaw).1;
        let sim = &mut self.sim;
        let cfg = &self.menu.profile.settings;
        let moving = self.menu.page == Page::Play;
        self.audio.configure(
            self.menu.modules.palette(&sim.lib),
            self.menu.modules.score(&sim.lib),
            self.menu.modules.music_volume(),
            self.menu.modules.music_rate(),
        );
        self.audio.mix(
            sim,
            moving,
            if self.focused { cfg.volume } else { 0.0 },
            cfg.music,
            eye,
            right,
        );
        for note in sim.notes.drain(..) {
            self.audio.play(note, eye, right, &sim.space);
        }
    }
    fn lost_focus(&mut self, ctx: &mut Ctx) {
        self.focused = false;
        self.menu.key = None;
        if self.menu.page == Page::Play {
            self.menu.go(Page::Hub, &mut self.sim);
        }
        if self.menu.page == Page::Bag {
            self.menu.bag = pack::PackUi::new(&self.sim.w.bag);
        }
        self.cmd = Cmd::default();
        self.last = Cmd::default();
        self.frame_at = None;
        self.steering = Steering::default();
        self.clock.reset();
        ctx.capture(Capture::Off);
        self.flush_audio();
    }
    fn body(&self) -> Body {
        if let Some(review) = self.menu.review
            && let Some(b) = self.sim.route.pose(review.ticks)
        {
            return b;
        }
        let old = self.sim.previous;
        let mut b = self.sim.w.body;
        if self.menu.page == Page::Play && b.feet.distance_squared(old.feet) < 9.0 {
            let t = self.clock.blend();
            b.feet = old.feet.lerp(b.feet, t);
            b.height = old.height + t * (b.height - old.height);
        }
        b
    }
}

impl Game for App {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        ctx.set_title(&self.sim.map.title());
        let (gpu, surface) = gpu::Surface::open(ctx, &gpu::Options::default())?;
        let renderer = render::Renderer::new(&gpu, surface.format(), &self.sim.room);
        self.screen = Some(Display {
            gpu,
            surface,
            renderer,
        });
        ctx.capture(Capture::Locked);
        if window::scripted() {
            self.frame_at = Some(ctx.now());
        }
        Ok(())
    }
    fn resized(&mut self, _: &mut Ctx, size: [u32; 2]) {
        if let Some(d) = &mut self.screen
            && let Err(e) = d.surface.resize(&d.gpu, size)
        {
            eprintln!("Resize: {e}");
        }
    }
    fn event(&mut self, ctx: &mut Ctx, event: &window::winit::event::WindowEvent) -> bool {
        // Focus can leave and return entirely between redraws.
        if self.focused && matches!(event, window::winit::event::WindowEvent::Focused(false)) {
            self.lost_focus(ctx);
        }
        true
    }
    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        self.sim.notice_time = (self.sim.notice_time - dt).max(0.0);
        let was_playing = self.menu.page == Page::Play;
        if !input.focused && self.focused {
            self.lost_focus(ctx);
        }
        self.focused = input.focused;
        if input.focused {
            if self.menu.page != Page::Inspect
                && self.menu.key.is_none()
                && (input.key_pressed(F5) || input.key_pressed(F9))
            {
                let op = if input.key_pressed(F5) {
                    Op::Write
                } else {
                    Op::Read
                };
                self.menu.activate(&mut self.sim, op, 1);
            } else if self.menu.page == Page::Play {
                self.play_input(input);
            } else {
                self.menu.input(&mut self.sim, input, dt);
            }
        }
        if let Some(map) = self.menu.destination.take() {
            self.switch_map(ctx, map);
        }
        let playing = self.menu.page == Page::Play;
        let now = ctx.now();
        let elapsed = self
            .frame_at
            .replace(now)
            .map_or(std::time::Duration::ZERO, |t| {
                now.saturating_duration_since(t)
            });
        let left = window::Button::Mouse(window::MouseButton::Left);
        let loaded = std::mem::take(&mut self.menu.loaded);
        if playing != was_playing || loaded {
            self.confirm_close = false;
            if loaded {
                self.frame_at = None;
            }
            self.cmd = Cmd::default();
            self.last = Cmd::default();
            self.block_click = input.held(left);
            self.steering = Steering::default();
            self.clock.reset();
            self.sim.previous = self.sim.w.body;
            ctx.capture(if playing {
                Capture::Locked
            } else {
                Capture::Off
            });
        } else if playing && input.focused {
            // Scale elapsed time BEFORE the sole fixed clock. Even at 2x,
            // interpolation and the integration steps use the same remainder.
            let scaled = elapsed.min(window::MAX_DT).mul_f32(self.sim.w.rules.speed);
            let ticks = self.clock.advance(scaled);
            self.steering.sample(&self.menu.profile.settings, input);
            self.cmd.poll(&self.menu.profile.settings, input);
            if self.block_click {
                self.block_click = input.held(left);
                self.cmd.pulse = false;
            }
            for n in 0..ticks {
                let cmd = std::mem::take(&mut self.cmd);
                self.steering.turn(&mut self.sim, ticks - n);
                self.last = cmd;
                let throwing = self.sim.held.is_some() && cmd.pulse;
                self.sim.tick(cmd);
                if throwing && self.sim.held.is_none() {
                    self.block_click = true;
                }
                if n + 1 < ticks {
                    let cfg = &self.menu.profile.settings;
                    let held_axis = |a, b| input.axis(cfg.key(a), cfg.key(b));
                    self.cmd = Cmd {
                        jump: input.key(cfg.key(Action::Jump)),
                        crouch: cmd.crouch,
                        fwd: held_axis(Action::Forward, Action::Back),
                        side: held_axis(Action::Right, Action::Left),
                        sprint: cmd.sprint,
                        walk: cmd.walk,
                        prone: cmd.prone,
                        focus: cmd.focus,
                        pulse: input.held(left) && !self.block_click,
                        lean: held_axis(Action::LeanR, Action::LeanL),
                        rewind: input.key(cfg.key(Action::Reverse)),
                        ..Cmd::default()
                    };
                }
            }
        }
        if self.menu.exit {
            self.close(ctx);
        }
        self.flush_audio();
    }
    fn render(&mut self, ctx: &mut Ctx, _: f32) -> Result<(), String> {
        let body = self.body();
        let sim = &mut self.sim;
        let live = self.menu.review.is_none();
        if live {
            sim.gather();
        }
        let Some(d) = &mut self.screen else {
            return Ok(());
        };
        let Some(frame) = d.surface.frame(&d.gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        let size = d.surface.size();
        let cfg = &self.menu.profile.settings;
        let mut eye = sim.eye_at(body);
        if cfg.bob && body.ground {
            eye += Vec3::Y * (body.stride * 2.0).sin() * sim.w.speed().min(7.0) * 0.0016;
        }
        let hud = hud::paint(size, sim, &self.menu, self.last);
        // At high refresh rates, show pending mouse travel immediately;
        // the next fixed update consumes it once, not once per redraw.
        let pending = self.steering.mouse * (1.0 - 0.46 * body.focus);
        let head = if self.steering.free {
            (sim.head + pending.x).clamp(-1.52, 1.52)
        } else {
            sim.head + pending.x
        };
        let ticks = self.menu.review.map_or(sim.elapsed as f32, |v| v.ticks);
        let route_index = sim.route.frame(ticks) as usize;
        let (eye, yaw, pitch, spectator) = if let Some(review) = self.menu.review {
            review.camera(sim, body)
        } else {
            (
                eye,
                body.yaw + head,
                (sim.w.pitch + pending.y).clamp(-1.54, 1.54),
                false,
            )
        };
        let (rain, snow) = if sim.map == Map::Resort {
            (0.0, sim.w.rules.rain)
        } else {
            (sim.w.rules.rain, 0.0)
        };
        let view = View {
            review: !live,
            route_samples: sim.route.ghost.get(..=route_index).unwrap_or_default(),
            route_ticks: ticks,
            terrain: &sim.space,
            prone: sim.w.prone,
            ducking: sim.mover.old_duck || sim.mover.ducked,
            skis: sim.map == Map::Resort && sim.w.rules.skis,
            traversing: sim.traversing(),
            props: &sim.w.props,
            lights: &sim.w.lights,
            eye,
            yaw,
            pitch,
            fov: (cfg.fov
                * if spectator {
                    1.0
                } else {
                    1.0 - 0.31 * body.focus
                })
            .to_radians(),
            body,
            avatar: sim.w.avatar,
            gear: sim.w.bag.worn(),
            bots: &sim.w.bots,
            // Live markers sit directly over the gates and obscure the runner.
            effects: if live { &sim.effects } else { &[] },
            ghost: if live {
                sim.ghost()
            } else {
                spectator.then_some(body)
            },
            time: (if live { sim.w.time as f32 } else { ticks }) * sim::DT,
            daylight: sim.w.rules.sun,
            rain,
            snow,
            preview: self.menu.preview(sim),
        };
        d.renderer.draw(&d.gpu, &frame.view, size, &view, &hud);
        frame.present(&d.gpu);
        Ok(())
    }
    fn close(&mut self, ctx: &mut Ctx) {
        self.menu.exit = false;
        let result = if self.menu.locked_save {
            Err("Session protected".to_string())
        } else if window::scripted() && content::directory().is_none() {
            Ok(())
        } else {
            self.archive.commit(&self.sim, &self.menu.profile)
        };
        if let Err(e) = result {
            eprintln!("Autosave failed: {e}");
            if !self.confirm_close && !window::scripted() {
                self.confirm_close = true;
                self.menu.go(Page::Hub, &mut self.sim);
                self.sim
                    .say("Autosave failed. F5 for manual save or quit again to discard");
                self.sim.notice_time = 12.0;
                ctx.capture(Capture::Off);
                return;
            }
        }
        ctx.exit();
    }
    fn status(&self) -> String {
        let w = &self.sim.w;
        format!(
            "page={:?} map={} mode={:?} skis={} tick={} feet={:?} speed={:.2} yaw={:.3} pitch={:.3} ground={} sync={:.2} bots={} resets={} points={} slot={} held={:?} selected={:?} props={} items={} notice={}",
            self.menu.page,
            self.sim.map.id(),
            w.rules.mode,
            w.rules.skis,
            w.time,
            w.body.feet,
            w.speed(),
            w.body.yaw,
            w.pitch,
            w.body.ground,
            w.sync,
            w.bots.len(),
            w.resets,
            w.points,
            w.bag.slot + 1,
            self.sim.held,
            self.sim.selected,
            w.props.len(),
            w.bag.items.len(),
            self.sim.notice
        )
    }
}
