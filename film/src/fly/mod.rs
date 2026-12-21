//! `film --fly`: HIMMEL, a quiet flight over the land set's valley, seen
//! from the cockpit. One fighter in plain paint, the endless land under
//! it, a day going round in ten minutes and the weather drifting; the
//! town in its valley, ships in the fjord, a bomber formation droning
//! round the valley, lorries on its road, searchlights over the roofs at
//! night. The mouse turns the pilot's head; the instruments are dials on
//! the panel. Left alone for 20 s, the plane flies itself round the
//! valley's sights; any touch of the controls takes it back. The score
//! follows the hour and the weather, crossfading, and the lightning and
//! the aurora keep its beat.
//!
//! The world loads on a thread of its own behind a precalc bar, as the
//! stage's does; the window never waits on it.
//!
//! ```text
//! film --fly                      fly
//! film --fly --script 1280x720    offscreen (status: state, hour, weather, head, speed, altitude, attract)
//! ```

mod cockpit;
mod day;
mod grade;
mod music;
mod sim;

use cratesynth::score::BAR_SECONDS;
use crate::sets::land::{Body, Camera, Effect, Kind, Land, Live, Particle, Place as Spot, Prop, Shot, Weather as LandWeather, v, valley_place};
use crate::stage::FORMAT;
use cockpit::{Head, Pit};
use day::{DAY, Part};
use glam::{Vec2, Vec3};
use gpu::{Color, Paint, Painter, Rect, Surface, rgb};
use sim::{Air, Plane};
use std::sync::mpsc::{Receiver, channel};
use window::{Button, Capture, Config, Ctx, Game, Input, KeyCode, MouseButton};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Loading,
    Title,
    Fly,
    Crash,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::Loading => "loading",
            Phase::Title => "title",
            Phase::Fly => "fly",
            Phase::Crash => "crash",
        }
    }
}

const CRASH: f32 = 3.5;
/// Seconds a caption stays.
const CAPTION: f32 = 5.5;
/// Seconds without a touch of the controls before the plane flies itself.
const IDLE: f32 = 20.0;
const BEAT: f32 = BAR_SECONDS / 4.0;

/// A place worth finding: its middle, how near counts as there (a negative
/// reach is a height above the ground instead), its caption.
struct Place {
    at: Vec3,
    reach: f32,
    word: &'static str,
    line: &'static str,
    here: bool,
}

struct Gfx {
    gpu: gpu::Gpu,
    surface: Surface,
    picture: wgpu::TextureView,
    grade_bind: wgpu::BindGroup,
    size: [u32; 2],
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    buffer: wgpu::Buffer,
    painter: Painter,
}

/// What the loader sends: the land, and where its water is.
type Loaded = (Land, Option<Vec3>, Option<Vec3>);

struct Fly {
    gfx: Option<Gfx>,
    land: Option<Land>,
    arrive: Option<Receiver<Result<Loaded, String>>>,
    phase: Phase,
    /// Seconds in the phase.
    pt: f32,
    real: f32,
    /// Seconds of the score's clock (its bars and beats).
    beat_t: f32,
    loading: f32,
    /// The day, 0..1 from dawn.
    day: f32,
    part: Part,
    weather: day::Air,
    air: Air,
    head: Head,
    view: cockpit::View,
    /// The roll asked for (the head leans with it).
    roll: f32,
    /// Seconds since the controls were last touched; over [`IDLE`] the plane flies itself.
    idle: f32,
    route: Vec<Vec3>,
    leg: usize,
    hud: bool,
    paused: bool,
    places: Vec<Place>,
    lake: Option<Vec3>,
    captions: Vec<(&'static str, String)>,
    caption_t: f32,
    out: Option<synth::play::Out>,
    score: Option<music::Score>,
    lights_on: bool,
    bodies: Vec<Body>,
    particles: Vec<Particle>,
}

/// The shot the flight is flown over: the valley, its town, a road with lorries, chimney smoke.
fn shot() -> Shot {
    let mut props = Vec::new();
    for i in 0..7u32 {
        let road = vec![v(260.0, 0.0, -6000.0), v(180.0, 0.0, -2500.0), v(330.0, 0.0, 0.0), v(220.0, 0.0, 2500.0), v(300.0, 0.0, 6000.0)];
        // up the valley's road off the fighter's left as it starts (see
        // `respawn`): abeam a few seconds on, high enough over the sill to be seen
        props.push(Prop::new(if i == 3 { Kind::Halftrack } else { Kind::Truck }, road).speed(8.0).start(4500.0 - i as f32 * 22.0).dust(1.0).id(i));
    }
    Shot {
        // the sea raised to fill the low valleys under the town's: fjords
        place: Spot { sea: Some(110.0), ..valley_place() },
        props,
        effects: vec![
            Effect::Smoke { at: v(-60.0, 10.0, 40.0), size: 1.2 },
            Effect::Smoke { at: v(90.0, 10.0, -50.0), size: 1.0 },
            Effect::Smoke { at: v(20.0, 10.0, 120.0), size: 0.9 },
        ],
        weather: LandWeather { fog: Some(0.00008), haze: [0.0001, 3000.0], ..LandWeather::default() },
        camera: Camera::new(v(-140.0, 150.0, -1500.0), v(-30.0, 150.0, 0.0)).fov(0.6).grounded(),
        exposure: 1.0,
        grade: [1.0, 0.0],
        ..Shot::default()
    }
}

pub fn run(launch: &window::Launch) -> Result<(), String> {
    let config = Config::new("HIMMEL");
    window::launch(config, launch, move || {
        Ok(Fly {
            gfx: None,
            land: None,
            arrive: None,
            phase: Phase::Loading,
            pt: 0.0,
            real: 0.0,
            beat_t: 0.0,
            loading: 0.0,
            day: 0.02,
            part: Part::Dawn,
            weather: day::Air::new(),
            air: Air::new(),
            head: Head::new(),
            view: cockpit::View { eye: v(0.0, 300.0, -1500.0), look: Vec3::Z, up: Vec3::Y, fov: 0.8 },
            roll: 0.0,
            idle: 0.0,
            route: Vec::new(),
            leg: 0,
            hud: true,
            paused: false,
            places: Vec::new(),
            lake: None,
            captions: Vec::new(),
            caption_t: 0.0,
            out: None,
            score: None,
            lights_on: false,
            bodies: Vec::new(),
            particles: Vec::new(),
        })
    })
}

fn picture(gpu: &gpu::Gpu, size: [u32; 2]) -> wgpu::TextureView {
    gpu::texture(&gpu.device, "fly picture", size, 1, FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING)
}

fn grade_bind(
    gpu: &gpu::Gpu,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
    picture: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("fly grade"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(picture) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    })
}

/// Opens the world and streams it in, off the window's thread, and looks
/// for its water: the nearest for the ships, another far from it for the frozen lake.
fn load(gpu: gpu::Gpu, size: [u32; 2]) -> Result<Loaded, String> {
    use crate::stage::Scene;
    let started = std::time::Instant::now();
    let mut land = Land::new(shot());
    land.open(&gpu, FORMAT, size)?;
    let target = picture(&gpu, size);
    while !land.ready(&gpu, &target, size)? {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let sea = land.water_level();
    let wet = |x: f32, z: f32| land.height(x, z) <= sea + 0.01;
    let mut open = Vec::new();
    for i in -40..=40 {
        for j in -40..=40 {
            let (x, z) = (i as f32 * 400.0, j as f32 * 400.0);
            // open water: water all round it
            if wet(x, z) && [(400.0f32, 0.0f32), (-400.0, 0.0), (0.0, 400.0), (0.0, -400.0)].iter().all(|(dx, dz)| wet(x + dx, z + dz)) {
                open.push(v(x, sea, z));
            }
        }
    }
    open.sort_by(|a, b| a.length().total_cmp(&b.length()));
    let harbour = open.first().copied();
    let lake = harbour.and_then(|h| open.iter().find(|p| (**p - h).length() > 6000.0).copied());
    eprintln!("fly: the valley loaded in {:.1} s; water for ships at {harbour:?}, a lake at {lake:?}", started.elapsed().as_secs_f32());
    Ok((land, harbour, lake))
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Fly {
    fn height(&self, x: f32, z: f32) -> f32 {
        self.land.as_ref().map_or(0.0, |l| l.height(x, z))
    }

    fn caption(&mut self, word: &'static str, line: &str) {
        if self.captions.len() < 3 && !self.captions.iter().any(|(w, _)| *w == word) {
            if self.captions.is_empty() {
                self.caption_t = 0.0;
            }
            self.captions.push((word, line.to_string()));
        }
    }

    fn beat(&self) -> u32 {
        (self.beat_t / BEAT) as u32
    }

    /// 1 on the beat, falling to 0 before the next.
    fn pulse(&self) -> f32 {
        (-(self.beat_t / BEAT).fract() * 5.0).exp()
    }

    /// The fighter put back in the air over the town, flying up the valley.
    /// (`FLY_AT=fjord` or `lake` starts there instead, for a script.)
    fn respawn(&mut self) {
        let start = match std::env::var("FLY_AT").as_deref() {
            Ok("fjord") => self.air.harbour.map(|h| h + v(-900.0, 0.0, -1500.0)),
            Ok("lake") => self.lake.map(|l| l + v(0.0, 0.0, -2500.0)),
            _ => None,
        };
        // by default over the low ground east of the valley's road, so its
        // convoy is seen just over the left sill
        let mut pos = start.unwrap_or(v(1200.0, 0.0, -2600.0));
        pos.y = self.height(pos.x, pos.z).max(pos.y) + if start.is_some() { 180.0 } else { 650.0 };
        self.air.plane = Plane::new(pos, Vec3::Z, 130.0);
        self.air.pass();
        self.head.front();
    }

    /// The flight controls: keys and the left stick fly; the mouse and the right stick turn the head.
    fn controls(&mut self, input: &Input, dt: f32) -> (f32, f32) {
        let mut pitch = input.axis(KeyCode::KeyS, KeyCode::KeyW) + input.axis(KeyCode::ArrowDown, KeyCode::ArrowUp);
        let mut roll = input.axis(KeyCode::KeyD, KeyCode::KeyA) + input.axis(KeyCode::ArrowRight, KeyCode::ArrowLeft);
        let mut throttle = input.axis(KeyCode::ShiftLeft, KeyCode::ControlLeft) + input.axis(KeyCode::KeyE, KeyCode::KeyQ);
        let mut head = [input.look[0] * 0.0035, input.look[1] * 0.0035];
        if let Some(pad) = input.pads.first() {
            roll += pad.left[0];
            pitch -= pad.left[1];
            throttle += pad.triggers[1] - pad.triggers[0];
            head[0] += pad.right[0] * 2.5 * dt;
            head[1] -= pad.right[1] * 2.5 * dt;
            if input.pressed(Button::Pad(pad.id, window::gilrs::Button::RightThumb)) {
                self.head.front();
            }
        }
        self.head.turn(head[0], head[1], dt);
        if input.key_pressed(KeyCode::KeyV) || input.pressed(Button::Mouse(MouseButton::Middle)) {
            self.head.front();
        }
        let touched = pitch != 0.0 || roll != 0.0 || throttle != 0.0;
        self.idle = if touched { 0.0 } else { self.idle + dt };
        let p = &mut self.air.plane;
        p.throttle = (p.throttle + throttle.clamp(-1.0, 1.0) * 0.6 * dt).clamp(0.0, 1.0);
        if self.idle > IDLE {
            return self.autopilot();
        }
        (pitch.clamp(-1.0, 1.0), roll.clamp(-1.0, 1.0))
    }

    /// The scenic route, flown when the player lets go: the town, the
    /// fjord, the lake, up over the ridges, round again.
    fn autopilot(&mut self) -> (f32, f32) {
        let p = &self.air.plane;
        let (f, u, s) = (p.fwd(), p.up(), p.side());
        let Some(&goal) = self.route.get(self.leg) else { return (0.0, 0.0) };
        if Vec2::new(goal.x - p.pos.x, goal.z - p.pos.z).length() < 700.0 {
            self.leg = (self.leg + 1) % self.route.len().max(1);
        }
        let mut want = (goal - p.pos).normalize_or(f);
        want.y = want.y.clamp(-0.25, 0.35);
        // the ground ahead: over it with room
        let ahead = (1..6).map(|k| p.pos + p.vel * k as f32 * 1.5).map(|q| self.height(q.x, q.z)).fold(f32::MIN, f32::max);
        if p.pos.y - ahead < 180.0 {
            want = (Vec3::new(want.x, 0.0, want.z).normalize_or(f) + Vec3::Y * (1.4 - (p.pos.y - ahead) / 180.0)).normalize_or(Vec3::Y);
        }
        let want = want.normalize_or(f);
        self.air.plane.throttle = 0.8;
        let err = want.dot(s).atan2(want.dot(u).max(0.3));
        let roll = (err * 1.6).clamp(-0.7, 0.7);
        let pitch = (want.dot(u) * 4.0).clamp(-0.6, 0.8) * if err.abs() < 0.8 { 1.0 } else { 0.3 };
        (pitch, roll)
    }

    /// The day, the weather, the places, the lights: the world going on.
    fn world(&mut self, dt: f32, beat: Option<u32>) {
        self.day = (self.day + dt / DAY).rem_euclid(1.0);
        let part = Part::of(self.day);
        if part != self.part {
            self.part = part;
            // an hour gone by (T) takes its caption with it
            let hours = [Part::Dawn, Part::Day, Part::Dusk, Part::Night].map(|p| p.caption().0);
            if self.captions.first().is_some_and(|(w, _)| hours.contains(w)) {
                self.caption_t = 0.0;
            }
            self.captions.retain(|(w, _)| !hours.contains(w));
            let (w, l) = part.caption();
            self.caption(w, l);
        }
        let dice = &mut self.air.dice;
        if let Some(w) = self.weather.step(dt, beat, || dice.next())
            && let Some((word, line)) = w.caption()
        {
            self.caption(word, line);
        }
        let p = self.air.plane.pos;
        let alt = p.y - self.height(p.x, p.z);
        let mut found = Vec::new();
        for place in &mut self.places {
            let d = Vec2::new(p.x - place.at.x, p.z - place.at.z).length();
            let near = if place.reach > 0.0 { d < place.reach } else { alt > -place.reach };
            if near && !place.here {
                found.push((place.word, place.line));
            }
            place.here = if place.here { d < place.reach.abs() * 1.6 || place.reach < 0.0 && alt > -place.reach * 0.8 } else { near };
        }
        if self.phase == Phase::Fly {
            for (w, l) in found {
                self.caption(w, l);
            }
        }
        // the searchlights come on at night
        let night = self.part == Part::Night;
        let hour = self.part.hour();
        if let Some(land) = self.land.as_mut() {
            let shot = land.shot_mut();
            shot.hour = hour;
            shot.weather.haze = self.weather.haze();
            if night != self.lights_on {
                self.lights_on = night;
                shot.effects.retain(|e| !matches!(e, Effect::Searchlight { .. }));
                shot.props.retain(|p| p.kind != Kind::Searchlight);
                if night {
                    for (x, z, ax) in [(-420.0f32, -300.0f32, 0.3f32), (380.0, -200.0, -0.4), (-250.0, 380.0, 0.5), (450.0, 300.0, -0.2), (-300.0, -1800.0, 0.2), (350.0, 1500.0, -0.3)] {
                        shot.effects.push(Effect::Searchlight { at: v(x, 0.0, z), aim: Vec3::new(ax, 1.6, -0.4), sweep: 0.6 });
                        shot.props.push(Prop::new(Kind::Searchlight, vec![v(x, 0.0, z), v(x, 0.0, z + 1.0)]));
                    }
                }
            }
        }
        if !self.captions.is_empty() {
            self.caption_t += dt;
            if self.caption_t > CAPTION {
                self.captions.remove(0);
                self.caption_t = 0.0;
            }
        }
        if let Some(score) = &mut self.score
            && beat.is_some_and(|b| b % 4 == 0)
        {
            score.to(day::mood(self.part, self.weather.shown()));
        }
    }

    fn status_line(&self) -> String {
        let p = &self.air.plane;
        let alt = p.pos.y - self.height(p.pos.x, p.pos.z);
        let (h, m) = day::clock(self.day);
        let place = self.places.iter().find(|p| p.here).map_or("-", |p| p.word);
        let (mood, fades) = self.score.as_ref().map_or((None, 0), |s| (s.mood, s.fades));
        format!(
            "state={} hour={} clock={h:02}:{m:02} day={:.3} weather={} beat={} head={:.0},{:.0} kmh={:.0} alt={:.0} height={:.0} climb={:.1} thr={:.0} rpm={:.0} attract={} leg={} place={place} mood={mood:?} fades={fades}{}",
            self.phase.name(),
            self.part.name(),
            self.day,
            self.weather.shown().name(),
            self.beat(),
            self.head.yaw.to_degrees(),
            self.head.pitch.to_degrees(),
            p.speed() * 3.6,
            alt,
            p.pos.y,
            p.vel.y,
            p.throttle * 100.0,
            p.rpm,
            u8::from(self.idle > IDLE),
            self.leg,
            if self.paused { " paused=1" } else { "" },
        )
    }
}

impl Game for Fly {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        let (gpu, surface) = Surface::open(ctx, &crate::stage::options()).map_err(|e| e.0)?;
        let size = surface.size();
        let module = gpu::wgsl::module(&gpu.device, "fly grade", &[grade::SHADER]);
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fly grade"),
            entries: &[gpu::post::uniform(0), gpu::post::picture(1, true), gpu::post::sampler(2)],
        });
        let pipeline = gpu::post::pipeline(&gpu.device, "fly grade", &layout, &module, "fs", surface.format().into());
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fly grade"),
            size: std::mem::size_of::<grade::Grade>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let painter = Painter::new(&gpu.device, surface.format());
        let pic = picture(&gpu, size);
        let grade_bind = grade_bind(&gpu, &layout, &buffer, &pic, &sampler);
        let (send, arrive) = channel();
        let g2 = gpu.clone();
        std::thread::Builder::new()
            .name("fly loader".into())
            .spawn(move || {
                let _ = send.send(load(g2, size));
            })
            .map_err(|e| e.to_string())?;
        self.arrive = Some(arrive);
        self.gfx = Some(Gfx { gpu, surface, picture: pic, grade_bind, size, pipeline, layout, sampler, buffer, painter });
        Ok(())
    }

    fn resized(&mut self, _ctx: &mut Ctx, size: [u32; 2]) {
        if let Some(g) = &mut self.gfx {
            if let Err(e) = g.surface.resize(&g.gpu, size) {
                eprintln!("{e}");
            }
            g.size = g.surface.size();
            g.picture = picture(&g.gpu, g.size);
            g.grade_bind = grade_bind(&g.gpu, &g.layout, &g.buffer, &g.picture, &g.sampler);
        }
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        self.real += dt;
        if let Some(arrive) = &self.arrive
            && let Ok(made) = arrive.try_recv()
        {
            self.arrive = None;
            match made {
                Ok((land, harbour, lake)) => {
                    self.land = Some(land);
                    self.air.harbour = harbour;
                    self.lake = lake;
                    self.places.push(Place { at: Vec3::ZERO, reach: 1800.0, word: "Die Stadt", line: "The town in its valley, and its great church.", here: false });
                    self.route.push(v(0.0, 380.0, 0.0));
                    if let Some(h) = harbour {
                        self.places.push(Place { at: h, reach: 2500.0, word: "Der Fjord", line: "Ships at anchor in the fjord.", here: false });
                        self.route.push(h + v(0.0, 140.0, 0.0));
                    }
                    if let Some(l) = lake {
                        self.places.push(Place { at: l, reach: 2500.0, word: "Der See", line: "A frozen lake under the ridges.", here: false });
                        self.route.push(l + v(0.0, 220.0, 0.0));
                    }
                    self.route.push(v(-2500.0, 2500.0, 2500.0));
                    self.places.push(Place { at: Vec3::ZERO, reach: -2000.0, word: "Die Grate", line: "Ridge after ridge to the far horizon.", here: false });
                    self.phase = Phase::Title;
                    self.pt = 0.0;
                    if !window::scripted() {
                        self.out = Some(synth::play::Out::start());
                    }
                    self.score = Some(music::Score::new(self.out.as_ref()));
                }
                Err(e) => {
                    eprintln!("fly: {e}");
                    ctx.exit();
                }
            }
        }
        if self.phase == Phase::Loading {
            self.loading += dt;
            return;
        }
        if self.paused {
            ctx.capture(Capture::Off);
            if input.key_pressed(KeyCode::Escape) {
                ctx.exit();
            }
            if input.key_pressed(KeyCode::Enter) || input.key_pressed(KeyCode::KeyP) {
                self.paused = false;
            }
            return;
        }
        if input.key_pressed(KeyCode::Escape) {
            if self.phase == Phase::Title {
                ctx.exit();
            } else {
                self.paused = true;
                return;
            }
        }
        if input.key_pressed(KeyCode::KeyH) {
            self.hud = !self.hud;
        }
        if input.key_pressed(KeyCode::KeyT) {
            self.day += 0.125;
        }
        ctx.capture(if self.phase == Phase::Fly { Capture::Locked } else { Capture::Off });
        self.pt += dt;
        let before = self.beat();
        self.beat_t += dt;
        let beat = (self.beat() != before).then(|| self.beat());
        self.world(dt, beat);
        match self.phase {
            Phase::Loading => {}
            Phase::Title => {
                self.air.step(dt, (0.0, 0.0), false);
                let a = 0.6 + self.pt * 0.03;
                let eye = v(a.sin() * 1700.0, 520.0, -a.cos() * 1700.0);
                self.view = cockpit::View { eye, look: (v(0.0, 120.0, 0.0) - eye).normalize_or(Vec3::Z), up: Vec3::Y, fov: 0.62 };
                if input.key_pressed(KeyCode::Enter) || input.key_pressed(KeyCode::Space) {
                    // the starting weather (`FLY_WEATHER`) holds from the first moment of play,
                    // however long the title stood
                    self.weather = day::Air::new();
                    if let Some((w, l)) = self.weather.shown().caption() {
                        self.caption(w, l);
                    }
                    if let Some(score) = &mut self.score {
                        score.to(day::mood(self.part, self.weather.shown()));
                    }
                    self.respawn();
                    self.phase = Phase::Fly;
                    self.pt = 0.0;
                    self.idle = 0.0;
                    let (w, l) = self.part.caption();
                    self.caption(w, l);
                }
            }
            Phase::Fly => {
                let ctl = self.controls(input, dt);
                self.roll = ctl.1;
                self.air.step(dt, ctl, true);
                let p = &self.air.plane;
                if p.pos.y < self.height(p.pos.x, p.pos.z) + 2.0 {
                    let at = p.pos;
                    let back = Vec3::new(-p.vel.x, 0.0, -p.vel.z).normalize_or(Vec3::NEG_Z);
                    self.air.burst(at, 16.0);
                    let mut eye = at + back * 110.0 + Vec3::Y * 50.0;
                    eye.y = eye.y.max(self.height(eye.x, eye.z) + 30.0);
                    self.view = cockpit::View { eye, look: (at - eye).normalize_or(Vec3::Z), up: Vec3::Y, fov: 0.7 };
                    self.phase = Phase::Crash;
                    self.pt = 0.0;
                    return;
                }
                let rough = self.weather.storm() * 0.8;
                let mut view = self.head.view(&self.air.plane, self.roll, rough, self.real, dt);
                // a breath of push on the bar's downbeat
                let bar_pulse = (-(self.beat_t / BAR_SECONDS).fract() * 6.0).exp();
                view.fov *= 1.0 - 0.012 * bar_pulse;
                self.view = view;
            }
            Phase::Crash => {
                self.air.step(dt, (0.0, 0.0), false);
                if self.pt >= CRASH {
                    self.respawn();
                    self.phase = Phase::Fly;
                    self.pt = 0.0;
                }
            }
        }
    }

    fn render(&mut self, ctx: &mut Ctx, _blend: f32) -> Result<(), String> {
        if self.land.is_none() {
            let t = self.loading;
            return match self.gfx.as_mut() {
                Some(g) => precalc(g, ctx, t),
                None => Ok(()),
            };
        }
        let flying = self.phase == Phase::Fly;
        self.bodies.clear();
        self.particles.clear();
        self.air.draw(&mut self.bodies, &mut self.particles, flying, flying);
        // the water: open by the ships, ice elsewhere
        let eye = self.view.eye;
        let water = self.air.harbour.map_or(0.0, |h| 1.0 - ease((Vec2::new(eye.x - h.x, eye.z - h.z).length() - 4000.0) / 3000.0));
        let flash = if self.weather.bolt > 0.0 {
            let p = self.air.plane.pos;
            [p.x + 900.0, p.y + 1500.0, p.z + 1400.0, self.weather.bolt]
        } else {
            [0.0; 4]
        };
        let pulse = self.pulse();
        let sky = self.land.as_ref().map(|l| day::sky(self.day, &self.weather, pulse, |d| l.world_dir(d)));
        let glass = sky.map_or(rgb(0x8090a0), |s| {
            let c = (s.horizon * 0.6 + s.zenith * 0.4) * 1.6;
            let b = |x: f32| (x.clamp(0.0, 1.0).sqrt() * 255.0) as u32;
            rgb((b(c.x) << 16) | (b(c.y) << 8) | b(c.z))
        });
        let alt = self.air.plane.pos.y - self.height(self.air.plane.pos.x, self.air.plane.pos.z);
        let sun = day::sun(self.day);
        let glare = if sun.y > -0.03 { 1.0 - self.weather.storm() } else { 0.0 };
        let Some(g) = self.gfx.as_mut() else { return Ok(()) };
        let Some(land) = self.land.as_mut() else { return Ok(()) };
        let c = self.view;
        // The demoscene effects follow the score and the weather: the
        // picture breathes on the beat, lightning lights the clouds from
        // inside, a storm thickens the deck.
        land.fx.pulse = pulse * 0.6;
        land.fx.flash = (self.weather.bolt / 3.0).clamp(0.0, 1.0);
        land.fx.cloud_cover = (0.45 + 0.5 * self.weather.storm()).min(1.0);
        land.live(&g.picture, g.size, &Live { eye: c.eye, look: c.look, up: c.up, fov: c.fov, t: self.real, bodies: &self.bodies, particles: &self.particles, flash, sky, water: Some(water) });
        let pt = self.pt;
        let (film, bars, sepia, fade) = match self.phase {
            Phase::Loading => (1.0, 0.0, 0.3, 1.0),
            Phase::Title => (1.0, 0.11, 0.25, ease(pt / 2.0)),
            Phase::Fly => (0.0, 0.0, 0.0, ease(pt / 1.5)),
            Phase::Crash => (0.0, 0.0, 0.0, 1.0 - ease((pt - CRASH + 1.6) / 1.4)),
        };
        let size = g.surface.size();
        let [w, hh] = size.map(|v| v as f32);
        let tint = crate::stage::SEPIA;
        let gr = grade::Grade { res: [w, hh], time: self.real, fade, sepia, flash: self.weather.bolt * 0.04, bars, film, tint: [tint[0], tint[1], tint[2], 0.0] };
        g.gpu.queue.write_buffer(&g.buffer, 0, bytemuck::bytes_of(&gr));
        let Some(frame) = g.surface.frame(&g.gpu).map_err(|e| e.0)? else {
            ctx.retry_later();
            return Ok(());
        };
        let mut paint = Paint::new(Rect::new(0.0, 0.0, w, hh), (hh / 300.0).max(2.0));
        let words = Words { pt, w, h: hh };
        match self.phase {
            Phase::Title => words.title(&mut paint),
            Phase::Fly | Phase::Crash => {
                if flying {
                    let pit = Pit::new(c, &self.air.plane, w, hh);
                    pit.airscrew(&mut paint, self.real);
                    pit.glare(&mut paint, sun, glare);
                    pit.draw(&mut paint, glass, alt);
                }
                if self.hud
                    && let Some((word, line)) = self.captions.first()
                {
                    words.card(&mut paint, word, line, self.caption_t);
                }
            }
            Phase::Loading => {}
        }
        if self.paused {
            let dot = paint.dot;
            paint.dot = dot * 2.0;
            let t = "PAUSE";
            paint.text((w - paint.text_width(t)) * 0.5, hh * 0.42, t, rgb(0xffe0b0));
            paint.dot = dot;
            let t = "Enter: fly on    Esc: leave";
            paint.text((w - paint.text_width(t)) * 0.5, hh * 0.52, t, rgb(0xc8c0b0));
        }
        let mut encoder = g.gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fly grade"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &frame.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&g.pipeline);
            pass.set_bind_group(0, &g.grade_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        g.painter.draw(&g.gpu, &mut encoder, (&frame.view, size), None, &[&paint]);
        g.gpu.queue.submit([encoder.finish()]);
        frame.present(&g.gpu);
        Ok(())
    }

    fn status(&self) -> String {
        self.status_line()
    }
}

fn precalc(g: &mut Gfx, ctx: &mut Ctx, t: f32) -> Result<(), String> {
    let Some(frame) = g.surface.frame(&g.gpu).map_err(|e| e.0)? else {
        ctx.retry_later();
        return Ok(());
    };
    let size = g.surface.size();
    let [w, h] = size.map(|v| v as f32);
    let mut paint = Paint::new(Rect::new(0.0, 0.0, w, h), (h / 200.0).max(2.0));
    let amber = rgb(0xffc060);
    let bw = w * 0.5;
    let (x, y) = ((w - bw) * 0.5, h * 0.55);
    paint.outline(Rect::new(x - 4.0, y - 4.0, bw + 8.0, 24.0), 2.0, amber);
    paint.rect(Rect::new(x, y, bw * (1.0 - (-t / 6.0).exp()), 16.0), amber);
    let dots = ".".repeat((t * 3.0) as usize % 4);
    paint.text(x, y - 40.0, &format!("PRECALCULATING THE SKY{dots}"), amber);
    let mut encoder = g.gpu.device.create_command_encoder(&Default::default());
    g.painter.draw(&g.gpu, &mut encoder, (&frame.view, size), Some(rgb(0x050403)), &[&paint]);
    g.gpu.queue.submit([encoder.finish()]);
    frame.present(&g.gpu);
    Ok(())
}

/// The words on the screen: the title, the captions.
struct Words {
    pt: f32,
    w: f32,
    h: f32,
}

fn warm(a: f32) -> Color {
    let s = (a.clamp(0.0, 1.0) * 255.0) as u32;
    rgb((s << 16) | ((s * 225 / 255) << 8) | (s * 170 / 255)).with_alpha(a.clamp(0.0, 1.0))
}

fn pale(a: f32) -> Color {
    rgb(0xd2d2d2).with_alpha(a.clamp(0.0, 1.0))
}

impl Words {
    /// A caption in the stage's way, typed in time with the score (four
    /// letters a beat), a line under it, gone in a few seconds.
    fn card(&self, paint: &mut Paint, word: &str, line: &str, local: f32) {
        let fade = ((local - 0.3) * 1.5).clamp(0.0, 1.0) * ((CAPTION - local - 0.2) * 1.2).clamp(0.0, 1.0);
        let beats = local / BEAT;
        let typed: String = word.chars().take(((beats - 0.5) * 4.0).max(0.0) as usize).collect();
        let line: String = line.chars().take(((beats - 1.5) * 12.0).max(0.0) as usize).collect();
        let dot = paint.dot;
        let x = self.w * 0.07;
        let y = self.h * 0.12;
        paint.dot = dot * 2.4;
        paint.text(x, y, &typed, warm(fade));
        paint.dot = dot * 1.3;
        paint.text(x, y + paint.line_height() * 2.0, &line, pale(fade * 0.9));
        paint.dot = dot;
    }

    fn title(&self, paint: &mut Paint) {
        let a = ((self.pt - 1.0) * 0.8).clamp(0.0, 1.0);
        let dot = paint.dot;
        paint.dot = dot * 10.0;
        let t = "HIMMEL";
        paint.text((self.w - paint.text_width(t)) * 0.5, self.h * 0.26, t, warm(a));
        paint.dot = dot * 1.6;
        let t = "The sky over one valley, from dawn to dawn.";
        paint.text((self.w - paint.text_width(t)) * 0.5, self.h * 0.56, t, pale(a));
        let blink = if (self.pt * 1.5).fract() < 0.65 { a } else { a * 0.35 };
        paint.dot = dot * 1.8;
        let t = "PRESS ENTER";
        paint.text((self.w - paint.text_width(t)) * 0.5, self.h * 0.67, t, warm(blink));
        paint.dot = dot * 0.9;
        let t = "WASD/arrows: fly    Shift/Ctrl or E/Q: throttle    mouse: look round    V: look ahead";
        paint.text((self.w - paint.text_width(t)) * 0.5, self.h * 0.77, t, pale(a * 0.8));
        let t = "H: captions    T: later    hands off for 20 s: it flies itself    Esc: pause";
        paint.text((self.w - paint.text_width(t)) * 0.5, self.h * 0.77 + paint.line_height() * 1.3, t, pale(a * 0.8));
        paint.dot = dot;
    }
}
