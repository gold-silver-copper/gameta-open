//! SKYWATCH: live aircraft over San Diego and the world, with live weather
//! and the sky, on a globe that morphs into any map projection. An
//! interactive app (not a timed demo), driven from the keyboard first and
//! the touchpad second.
//!
//! - [`skyfeeds`] brings the live data (no graphics);
//! - [`app`] keeps the state and turns input into views and the data
//!   into the engine's layer inputs;
//! - [`scene`] holds the GPU layers ([`engine::geo`]) and the UI pass;
//! - [`paint`] draws the readable panels, cards and labels ([`ui`]).
//!
//! `skywatch [--home LAT,LON] [--fullscreen] [--mute]` opens it;
//! `--shots DIR T1,T2,... [--size WxH]` renders a scripted tour headless
//! (globe, a plane's card, overhead, radar, a map with winds, chase and
//! cockpit views, the layer panel, help, an airport board, replay).

pub mod alerts;
pub mod app;
pub mod cache;
pub mod card;
pub mod convert;
pub mod extra;
pub mod fleet;
pub mod ground;
pub mod layers;
pub mod paint;
pub mod pick;
pub mod profile;
pub mod scene;
pub mod settings;
pub mod setup;
pub mod sky;
pub mod story;
pub mod tv;
pub mod ui;
pub mod units;

use app::{Act, App, Overlay, Panel};
use engine::clock::Clock;
use engine::gfx::{self, PostU, Renderer, Stage, View};
use engine::music::Levels;
use engine::shell::{self, Ctx, Ended, Input, Screen, Step};
use scene::{SkyFrame, SkyScene};
use settings::Settings;
use skyfeeds::{Config, Feeds};
use std::sync::OnceLock;
use std::time::Instant;
use ui::{Paint, Ui, Weight, hex};
use winit::keyboard::{Key, NamedKey};

/// The settings `run` read from the command line, for the headless tour.
static SETTINGS: OnceLock<Settings> = OnceLock::new();

fn settings() -> Settings {
    SETTINGS.get().cloned().unwrap_or_else(Settings::load)
}

/// The scene's pixels for a `w` x `h` window at `scale`: at most 1080
/// rows (the renderer composites it up to the window).
fn scene_size([w, h]: [u32; 2], scale: f32) -> [u32; 2] {
    let cap = (1080.0 / h.max(1) as f32).min(1.0);
    let s = cap * scale;
    [
        ((w as f32 * s) as u32).max(1),
        ((h as f32 * s) as u32).max(1),
    ]
}

/// The frame of `app` for a scene of `size` in a `window`.
fn frame(
    app: &mut App,
    size: [u32; 2],
    window: [u32; 2],
    mut paint: Paint,
    prof: &mut profile::Profile,
) -> SkyFrame {
    let geo = prof.stage("layers", || app.geo_frame(size));
    let camera = geo.view.camera();
    paint.clear();
    prof.stage("paint", || paint::paint(app, &mut paint, window));
    let t = app.t as f32;
    SkyFrame {
        stage: Stage {
            clock: Clock {
                t: app.t,
                bar: 0.0,
                beat: 0.0,
                pulse: 0.0,
            },
            sun: (geo.sun, 1.0),
            views: vec![View::full(camera)],
        },
        post: PostU {
            a: [1.0, 0.0, 0.0, 0.0],
            b: [
                t,
                0.0,
                if app.quality.bloom() {
                    let c = app.centre();
                    let g = engine::geo::proj::geo_dir(c.lat, c.lon);
                    let lit = (g[0] * geo.sun[0] + g[1] * geo.sun[1] + g[2] * geo.sun[2])
                        .clamp(-1.0, 1.0) as f32;
                    let dark = ((-lit + 0.15) / 0.65).clamp(0.0, 1.0);
                    0.12 + 0.14 * dark
                } else {
                    0.0
                },
                0.0,
            ],
            c: [
                1.0 / size[0].max(1) as f32,
                1.0 / size[1].max(1) as f32,
                0.0,
                0.0,
            ],
            d: [0.0; 4],
        },
        glyphs: Vec::new(),
        plane: app.chased(),
        plane_kind: app.chased_kind(),
        airport: app.airport3d,
        geo,
        paint,
        window,
    }
}

/// The feeds' configuration: the environment's keys, and the contact for
/// the photo API from the environment or the settings file.
fn config(s: &Settings) -> Config {
    let mut c = Config::from_env();
    if c.contact.is_none() {
        c.contact = s.contact.clone();
    }
    // The engine's own downloads (imagery, terrain) carry it too.
    if let Some(contact) = &c.contact {
        engine::data::set_contact(contact);
    }
    c
}

// ---------------------------------------------------------------- the chime

/// A soft two-note chime (sounded once for each new emergency).
fn chime() -> synth::play::Clip {
    synth::play::Clip::render(1.6, |t| {
        let note = |f: f32, at: f32| {
            let s = t - at;
            if s < 0.0 {
                0.0
            } else {
                let env = (-s * 3.2).exp() * (s * 400.0).min(1.0);
                env * ((std::f32::consts::TAU * f * s).sin()
                    + 0.3 * (std::f32::consts::TAU * f * 2.0 * s).sin())
            }
        };
        0.18 * (note(880.0, 0.0) + note(1318.5, 0.32))
    })
}

// ---------------------------------------------------------------- the screen

type Ready = (App, SkyScene, Renderer);

/// A scene and its renderer, or why they could not be built.
type Built = Result<(SkyScene, Renderer), String>;

/// The scene and its renderer on `gpu` (its MSAA samples are theirs).
fn build_scene(gpu: &engine::gfx::Gpu, format: wgpu::TextureFormat, epoch: f64) -> Built {
    let scene = scene::build(gpu, format, epoch)?;
    let mut r = Renderer::new(gpu, format, gfx::Look::default());
    r.watch_gpu = true;
    r.keep_last = false;
    Ok((scene, r))
}

/// SKYWATCH in the shell's window: loading, then running.
pub struct Sky {
    job: Option<std::thread::JoinHandle<Result<Ready, String>>>,
    ready: Option<Ready>,
    failed: Option<String>,
    /// For the loading card.
    card: Renderer,
    card_ui: Ui,
    paint: Option<Paint>,
    started: Instant,
    last: Instant,
    out: synth::play::Out,
    clip: synth::play::Clip,
    fullscreen: Option<bool>,
    /// The pointer, window pixels (the wheel zooms towards it).
    cursor: Option<[f32; 2]>,
    /// When the memory was last written to the log.
    mem_at: Instant,
    /// The pointer is a hand (something clickable under it).
    hand: bool,
    /// A press not yet taken as a click: where, when, and how far it has
    /// dragged since (a drag moves the map and is no click).
    press: Option<([f32; 2], Instant, f32)>,
    /// `SKYWATCH_PROFILE=1`'s timings.
    prof: profile::Profile,
    /// The window's device (its most MSAA samples) and format, for a scene
    /// built again with other samples.
    gpu: engine::gfx::Gpu,
    format: wgpu::TextureFormat,
    /// A scene being built with the samples the quality now wants.
    rebuild: Option<(u32, std::thread::JoinHandle<Built>)>,
    /// The layers whose data has arrived since the start (the filler
    /// thread downloads what the scene is missing, again and again).
    filled: Option<std::sync::mpsc::Receiver<&'static str>>,
}

/// Downloads the data of each of `missing` on a thread (building the layer
/// once to fetch it), trying again with a wait that doubles to a minute,
/// and names each as it comes in. It ends when all are in, or when the
/// receiver is dropped.
fn fill_missing(
    gpu: engine::gfx::Gpu,
    mut missing: Vec<&'static str>,
    epoch: f64,
) -> Option<std::sync::mpsc::Receiver<&'static str>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("skywatch downloads".into())
        .spawn(move || {
            let mut wait = 5.0f64;
            while !missing.is_empty() {
                std::thread::sleep(std::time::Duration::from_secs_f64(wait));
                let g = engine::geo::GeoGpu::new(&gpu);
                let mut got = Vec::new();
                for id in &missing {
                    if scene::fetched_layer(&gpu, &g, id, epoch).is_ok() {
                        if tx.send(*id).is_err() {
                            return;
                        }
                        got.push(*id);
                    }
                }
                missing.retain(|m| !got.contains(m));
                wait = if got.is_empty() {
                    (wait * 2.0).min(60.0)
                } else {
                    5.0
                };
            }
        });
    match spawned {
        Ok(_) => Some(rx),
        Err(e) => {
            eprintln!("skywatch: cannot start the downloads: {e}");
            None
        }
    }
}

impl Sky {
    pub fn new(cx: &mut Ctx, settings: Settings, mute: bool) -> Sky {
        // The edges' smoothing (MSAA) is fixed when the scene is built: a
        // low picture starts without it.
        let gpu = if app::quality_of(&settings).msaa() < cx.gpu.samples {
            cx.gpu.with_samples(1)
        } else {
            cx.gpu.clone()
        };
        let format = cx.format;
        let job = std::thread::Builder::new()
            .name("load skywatch".into())
            .spawn(move || {
                let t0 = Instant::now();
                let feeds = Feeds::start(config(&settings));
                let app = App::new(feeds, settings);
                cache::keep_under(app.cache_limit.clone(), app.cache_used.clone());
                let (scene, r) = build_scene(&gpu, format, app.epoch)?;
                eprintln!("skywatch ready in {:.2}s", t0.elapsed().as_secs_f32());
                Ok((app, scene, r))
            });
        let (job, failed) = match job {
            Ok(j) => (Some(j), None),
            Err(e) => (None, Some(format!("cannot start loading: {e}"))),
        };
        // The menu's music stops: SKYWATCH is quiet but for its chimes.
        cx.player.stop();
        Sky {
            job,
            ready: None,
            failed,
            card: Renderer::new(cx.gpu, cx.format, gfx::Look::default()),
            card_ui: Ui::new(&cx.gpu.device, &cx.gpu.queue, cx.format),
            paint: Some(Paint::default()),
            started: Instant::now(),
            last: Instant::now(),
            out: if mute {
                synth::play::Out::silent()
            } else {
                synth::play::Out::start()
            },
            clip: chime(),
            fullscreen: None,
            cursor: None,
            mem_at: Instant::now(),
            hand: false,
            press: None,
            prof: profile::Profile::from_env(),
            gpu: cx.gpu.clone(),
            format: cx.format,
            rebuild: None,
            filled: None,
        }
    }

    fn loading_card(&mut self, out: &wgpu::TextureView, size: [u32; 2]) {
        let t = self.started.elapsed().as_secs_f32();
        let ss = scene_size(size, 1.0);
        let mut c = gfx::Card {
            stage: Stage::default(),
            post: PostU {
                a: [1.0, 0.0, 0.0, 0.0],
                b: [t, 0.0, 0.0, 0.0],
                c: [1.0 / ss[0] as f32, 1.0 / ss[1] as f32, 0.0, 0.0],
                d: [0.0; 4],
            },
            glyphs: Vec::new(),
        };
        self.card.render(&mut gfx::Empty, &mut c, ss, out);
        let mut p = self.paint.take().unwrap_or_default();
        p.clear();
        // Readable in a small window too (as the app's own text).
        let u = (size[1] as f32 / 1080.0).max(0.9);
        let (w, h) = (size[0] as f32, size[1] as f32);
        p.text_centred(
            "SKYWATCH",
            w * 0.5,
            h * 0.4,
            90.0 * u,
            Weight::Bold,
            hex(0xffc857, 1.0),
        );
        let line = match &self.failed {
            None => format!(
                "Loading the globe and the live feeds{}",
                ".".repeat((t * 2.0) as usize % 4)
            ),
            Some(e) => format!("Could not start: {e}. Esc goes back."),
        };
        // A first start downloads the globe, the stars and the terrain.
        let (files, bytes) = (engine::data::files(), engine::data::received());
        let progress = (files > 0).then(|| {
            format!(
                "Downloading the maps for the first time: {files} files, {:.0} MB so far (about 130 MB in all; later starts take seconds)",
                bytes as f64 / 1e6
            )
        });
        p.text_centred(
            &line,
            w * 0.5,
            h * 0.4 + 120.0 * u,
            30.0 * u,
            Weight::Regular,
            hex(0xd8e2f0, 1.0),
        );
        p.text_centred(
            progress
                .as_deref()
                .unwrap_or("Live aircraft, weather and the sky, from San Diego to the world"),
            w * 0.5,
            h * 0.4 + 170.0 * u,
            22.0 * u,
            Weight::Regular,
            hex(0x8da0b8, 1.0),
        );
        let (device, queue) = (self.card.gpu.device.clone(), self.card.gpu.queue.clone());
        self.card_ui.draw(&device, &queue, &p, out, size);
        self.paint = Some(p);
    }
}

/// SKYWATCH as a screen of the launcher's window.
pub fn screen(cx: &mut Ctx, _play: engine::Play) -> Box<dyn Screen> {
    Box::new(Sky::new(cx, settings(), false))
}

impl Screen for Sky {
    fn title(&self) -> String {
        "SKYWATCH".into()
    }

    fn draw(&mut self, cx: &mut Ctx, out: &wgpu::TextureView, size: [u32; 2]) -> Step {
        if self
            .job
            .as_ref()
            .is_some_and(std::thread::JoinHandle::is_finished)
            && let Some(job) = self.job.take()
        {
            match job.join() {
                Ok(Ok(r)) => self.ready = Some(r),
                Ok(Err(e)) => self.failed = Some(e),
                Err(_) => self.failed = Some("loading failed".into()),
            }
            if let Some(e) = &self.failed {
                eprintln!("skywatch: {e}");
            }
            self.last = Instant::now();
        }
        let full = cx.window.fullscreen().is_some();
        let Some((app, scene, r)) = &mut self.ready else {
            self.loading_card(out, size);
            return Step::Stay;
        };
        // What was missing at the start, added as its data comes in.
        if self.filled.is_none() && !scene.missing.is_empty() {
            self.filled = fill_missing(r.gpu.clone(), scene.missing.clone(), app.epoch);
        }
        while let Some(id) = self.filled.as_ref().and_then(|rx| rx.try_recv().ok()) {
            match scene::fill(scene, &r.gpu, id, app.epoch) {
                Ok(()) => eprintln!("skywatch: {id} is in"),
                Err(e) => eprintln!("skywatch: {id}: {e}"),
            }
        }
        app.missing = scene::missing_words(&scene.missing);
        app.screen_scale = cx.window.scale_factor() as f32;
        // The edges' smoothing (MSAA) follows the quality: when the level
        // wants other samples than the scene was built with, a scene with
        // them is built on a thread and swapped in when ready.
        let want = self.gpu.with_samples(app.quality.msaa()).samples;
        if want != r.gpu.samples && self.rebuild.is_none() {
            let (gpu, format, epoch) = (self.gpu.with_samples(want), self.format, app.epoch);
            match std::thread::Builder::new()
                .name("skywatch msaa".into())
                .spawn(move || build_scene(&gpu, format, epoch))
            {
                Ok(j) => self.rebuild = Some((want, j)),
                Err(e) => eprintln!("skywatch: cannot rebuild the scene: {e}"),
            }
        }
        if self.rebuild.as_ref().is_some_and(|(_, j)| j.is_finished())
            && let Some((samples, job)) = self.rebuild.take()
        {
            match job.join() {
                Ok(Ok((s, renderer))) if samples == want => {
                    *scene = s;
                    *r = renderer;
                    eprintln!("skywatch: MSAA {samples}x from now on");
                }
                Ok(Ok(_)) => {}
                Ok(Err(e)) => eprintln!("skywatch: rebuilding the scene: {e}"),
                Err(_) => eprintln!("skywatch: rebuilding the scene failed"),
            }
        }
        // The shell takes F for full screen before the screen hears it:
        // while typing a search, each change of the window's state was an
        // F, given back as a letter and the window put back as it was
        // (two F's within one frame cancel out and are lost).
        match self.fullscreen {
            Some(want) if app.panel == Panel::Search || app.editing.is_some() => {
                if want != full {
                    cx.window.set_fullscreen(
                        want.then_some(winit::window::Fullscreen::Borderless(None)),
                    );
                    app.act(Act::Char('F'));
                }
            }
            _ => self.fullscreen = Some(full),
        }
        let now = Instant::now();
        // Every five minutes, the memory held (a long run must stay flat).
        if now.duration_since(self.mem_at).as_secs() >= 300 {
            self.mem_at = now;
            let gpu = cx
                .gpu
                .device
                .generate_allocator_report()
                .map_or(0.0, |r| r.total_allocated_bytes as f64 / 1e6);
            eprintln!(
                "skywatch: memory: GPU {gpu:.0} MB, process {:.0} MB, {} aircraft, {:.0} fps",
                profile::rss_mb().unwrap_or(0.0),
                app.traffic.tracks.len(),
                app.fps
            );
        }
        if let Some((at, when, moved)) = self.press
            && now.duration_since(when).as_secs_f32() > 0.2
        {
            self.press = None;
            if moved < 6.0 {
                app.act(Act::Click(at));
            }
        }
        let dt = now.duration_since(self.last).as_secs_f64().min(0.25);
        self.last = now;
        let paint = &mut self.paint;
        self.prof.measure(|prof| {
            prof.begin();
            let gpu_ms = r.gpu_ms();
            prof.stage("step", || app.step(skyfeeds::net::now(), dt, gpu_ms));
            r.bloom = app.quality.bloom();
            let ss = scene_size(size, app.res_scale());
            let mut f = frame(app, ss, size, paint.take().unwrap_or_default(), prof);
            scene::render(r, scene, &mut f, ss, out, prof);
            *paint = Some(f.paint);
        });
        self.prof.end(
            r.gpu_split_ms(),
            app.traffic.tracks.len(),
            app.quality_name(),
        );
        // A hand over anything that can be clicked.
        let hand = app.hover.is_some() || app.pointer.is_some_and(|px| app.on_hit(px));
        if hand != self.hand {
            self.hand = hand;
            cx.window.set_cursor(if hand {
                winit::window::CursorIcon::Pointer
            } else {
                winit::window::CursorIcon::Default
            });
        }
        if std::mem::take(&mut app.watch.chime) && app.settings.alerts.chime {
            self.out.play(&self.clip, synth::play::Hear::default());
        }
        Step::Stay
    }

    fn next_frame(&self) -> Option<Instant> {
        let (app, _, _) = self.ready.as_ref()?;
        let gap = app.frame_gap();
        // A refresh's worth or less: at every refresh (the display paces
        // it); else a little early, so the refresh after it is not missed.
        (gap > 1.0 / 55.0).then(|| self.last + std::time::Duration::from_secs_f64(gap - 0.004))
    }

    fn input(&mut self, _cx: &mut Ctx, input: Input) -> Step {
        let Some((app, _, _)) = &mut self.ready else {
            return match input {
                Input::Key(Key::Named(NamedKey::Escape)) => match &self.failed {
                    Some(e) => Step::End(Ended::Failed(e.clone())),
                    None => Step::End(Ended::Left),
                },
                _ => Step::Stay,
            };
        };
        let act = match input {
            Input::Key(k) => match key(app, k) {
                Some(a) => a,
                None => return Step::Stay,
            },
            Input::Drag(dx, dy, _) => {
                if let Some(p) = &mut self.press {
                    p.2 += dx.hypot(dy);
                }
                Act::Pan(dx, dy)
            }
            // Two fingers over a list move it; anywhere else they zoom.
            Input::Wheel(s) => match self.cursor {
                Some(at) if app.over_list(at) => Act::Scroll(s),
                _ => Act::Zoom(s, self.cursor),
            },
            Input::Pinch(s) => Act::Zoom(s, self.cursor),
            Input::Click(x, y) => {
                self.press = Some(([x, y], Instant::now(), 0.0));
                return Step::Stay;
            }
            Input::Cursor(x, y) => {
                self.cursor = Some([x, y]);
                Act::Pointer([x, y])
            }
        };
        if act == Act::Back && app.esc_at > app.t - 2.5 && top_level(app) {
            return Step::End(Ended::Left);
        }
        app.act(act);
        Step::Stay
    }
}

/// Nothing open to back out of.
fn top_level(app: &App) -> bool {
    app.overlay == Overlay::None
        && app.tv.is_none()
        && app.watch.shown.is_none()
        && app.panel == Panel::None
        && app.cam == app::Cam::Map
        && !app.follow
        && app.sel.is_none()
        && app.picked.is_none()
        && app.replay.is_none()
}

/// The key's action, given what is open.
fn key(app: &App, k: &Key) -> Option<Act> {
    let typing = app.panel == Panel::Search || app.editing.is_some();
    // TV mode: any key ends it.
    if app.tv.is_some() && app.overlay == Overlay::None {
        return Some(Act::Tv);
    }
    if app.overlay != Overlay::None && !typing {
        return Some(match k {
            Key::Named(NamedKey::Escape) => Act::Back,
            Key::Named(NamedKey::Enter | NamedKey::Space) => Act::Enter,
            Key::Named(NamedKey::ArrowUp | NamedKey::PageUp) => Act::Up,
            Key::Named(NamedKey::ArrowDown | NamedKey::PageDown) => Act::Down,
            Key::Named(NamedKey::F1) => Act::Help,
            Key::Character(s) => match s.chars().next()? {
                '?' => Act::Help,
                'c' | 'C' => Act::Credits,
                't' | 'T' => Act::Tv,
                _ => return None,
            },
            _ => return None,
        });
    }
    Some(match k {
        Key::Named(n) => match n {
            NamedKey::Escape => Act::Back,
            NamedKey::Enter => Act::Enter,
            NamedKey::Tab => Act::NextPlane,
            NamedKey::ArrowUp => Act::Up,
            NamedKey::ArrowDown => Act::Down,
            NamedKey::ArrowLeft => Act::Left,
            NamedKey::ArrowRight => Act::Right,
            NamedKey::Space if typing => Act::Char(' '),
            NamedKey::Space => Act::Space,
            NamedKey::Backspace => Act::Backspace,
            NamedKey::PageUp => Act::Zoom(2.0, None),
            NamedKey::PageDown => Act::Zoom(-2.0, None),
            NamedKey::F1 => Act::Help,
            NamedKey::Home => Act::Home,
            _ => return None,
        },
        Key::Character(s) => {
            let ch = s.chars().next()?;
            if typing {
                return Some(if ch == '/' && app.editing.is_none() {
                    Act::Back
                } else {
                    Act::Char(ch)
                });
            }
            if app.panel == Panel::Layers && layers::by_key(app.group(), ch).is_some() {
                return Some(Act::Char(ch));
            }
            match ch {
                '+' | '=' => Act::Zoom(2.0, None),
                '-' | '_' => Act::Zoom(-2.0, None),
                '/' => Act::Toggle(Panel::Search),
                '?' => Act::Help,
                '.' | '>' => Act::NextPlane,
                ',' | '<' => Act::PrevPlane,
                '[' => Act::UiScale(1.0 / 1.12),
                ']' => Act::UiScale(1.12),
                'p' => Act::NextProjection,
                'P' => Act::PrevProjection,
                'g' | 'G' => Act::Globe,
                'h' | 'H' => Act::Home,
                'l' | 'L' => Act::Toggle(Panel::Layers),
                'c' | 'C' => Act::Chase,
                'k' | 'K' => Act::Cockpit,
                'o' | 'O' => Act::Toggle(Panel::Sky),
                's' | 'S' => Act::Toggle(Panel::Settings),
                't' | 'T' => Act::Tv,
                'a' | 'A' => Act::Toggle(Panel::Board),
                'r' | 'R' => Act::Replay,
                'i' | 'I' => Act::OpenPhoto,
                'w' | 'W' => Act::What,
                'n' => Act::NextThing,
                'N' => Act::PrevThing,
                'm' | 'M' => Act::Legend,
                'v' | 'V' => Act::Card,
                _ => return None,
            }
        }
        _ => return None,
    })
}

// ---------------------------------------------------------------- the tour

/// The scripted tour the headless shots and the smoke test run: each
/// scene's start and what happens then.
const TOUR: [(f64, &[Act]); 42] = [
    (0.0, &[]),
    (8.0, &[Act::SelectNearHome]),
    (13.0, &[Act::Toggle(Panel::Sky)]),
    (
        16.0,
        &[
            Act::Toggle(Panel::Sky),
            Act::Back,
            Act::Layer("radar", true),
            Act::Layer("airspace", true),
            Act::Layer("tfrs", true),
            Act::Zoom(-5.0, None),
        ],
    ),
    (
        21.0,
        &[
            Act::Layer("radar", false),
            Act::Layer("airspace", false),
            Act::Layer("tfrs", false),
            Act::Layer("wind_jet", true),
            Act::Layer("storms", true),
            Act::Layer("aurora", true),
            Act::Projection(engine::geo::Projection::Mollweide),
        ],
    ),
    (
        27.0,
        &[
            Act::Layer("wind_jet", false),
            Act::Layer("storms", false),
            Act::Layer("aurora", false),
            Act::Globe,
            Act::Home,
            Act::SelectNearHome,
            Act::Chase,
        ],
    ),
    (34.0, &[Act::Cockpit]),
    (
        40.0,
        &[Act::Cockpit, Act::Toggle(Panel::Layers), Act::Right],
    ),
    (43.0, &[Act::Toggle(Panel::Layers), Act::Help]),
    (46.0, &[Act::Back, Act::Toggle(Panel::Board)]),
    (50.0, &[Act::Toggle(Panel::Board), Act::Replay]),
    (
        53.0,
        &[Act::Replay, Act::Back, Act::Toggle(Panel::Sky), Act::Left],
    ),
    (56.0, &[Act::Left, Act::Left]),
    (
        59.0,
        &[Act::Toggle(Panel::Sky), Act::Toggle(Panel::Settings)],
    ),
    (
        62.0,
        &[Act::Toggle(Panel::Settings), Act::Show(Overlay::Credits)],
    ),
    (65.0, &[Act::Show(Overlay::Welcome)]),
    (68.0, &[Act::Show(Overlay::None), Act::Tv]),
    (95.0, &[Act::Tv]),
    // Pointing at things: a chooser (the planes off, so the click finds
    // what is under them), cards, a layer's list, what's here and the
    // pointer's label.
    (
        97.0,
        &[
            Act::Home,
            Act::Layer("aircraft", false),
            Act::Layer("airspace", true),
            Act::Layer("metars", true),
            Act::Layer("quakes", true),
            Act::Layer("buoys", true),
            Act::Layer("nws_alerts", true),
        ],
    ),
    (99.5, &[Act::Zoom(2.0, None)]),
    (101.0, &[Act::ClickAt(32.7336, -117.1897)]),
    (
        103.0,
        &[
            Act::Back,
            Act::Layer("aircraft", true),
            Act::ClickAt(32.66, -117.02),
        ],
    ),
    (106.0, &[Act::Back, Act::LayerList("quakes")]),
    (108.0, &[Act::Enter]),
    (112.0, &[Act::Back, Act::LayerList("buoys"), Act::Enter]),
    (116.0, &[Act::Back, Act::LayerList("launches"), Act::Enter]),
    (
        120.0,
        &[Act::Back, Act::LayerList("nws_alerts"), Act::Enter],
    ),
    (124.0, &[Act::Back, Act::LayerList("metars"), Act::Enter]),
    (128.0, &[Act::Back, Act::Home]),
    (131.0, &[Act::What]),
    (133.0, &[Act::Back, Act::PointAt(32.7336, -117.1897)]),
    // Planes at KSAN in the chase view: on the ground, taxiing, taking
    // off (each on its wheels, never under the runway); then the card
    // hidden (V).
    (
        136.0,
        &[
            Act::Layer("airspace", false),
            Act::Layer("metars", false),
            Act::Layer("quakes", false),
            Act::Layer("buoys", false),
            Act::Layer("nws_alerts", false),
            Act::SelectNear(32.7336, -117.1897, 0.0, 0.0),
            Act::Chase,
        ],
    ),
    (
        142.0,
        &[
            Act::Chase,
            Act::SelectNear(32.7336, -117.1897, 4.0, 0.0),
            Act::Chase,
        ],
    ),
    (
        148.0,
        &[
            Act::Chase,
            Act::SelectNear(32.7336, -117.1897, 50.0, 600.0),
            Act::Chase,
        ],
    ),
    (154.0, &[Act::Card]),
    (157.0, &[Act::Card, Act::Chase]),
    // What a frame costs: every layer on over home, then the night side
    // with the start's layers.
    (160.0, &[Act::Back, Act::Home, Act::EveryLayer(true)]),
    (166.0, &[Act::EveryLayer(false), Act::NightSide]),
    // The polish: a plane not heard for a while, faint, its card saying
    // so; a plane at mid height and the wind there; one legend; settings.
    (172.0, &[Act::Home, Act::SelectBand(1000.0, 12_000.0, true)]),
    (178.0, &[Act::Back, Act::SelectBand(2500.0, 5000.0, false)]),
    (
        184.0,
        &[
            Act::Back,
            Act::Back,
            Act::Home,
            Act::Layer("airspace", true),
            Act::Layer("metars", true),
            Act::Layer("nws_alerts", true),
        ],
    ),
    (
        190.0,
        &[
            Act::Layer("airspace", false),
            Act::Layer("metars", false),
            Act::Layer("nws_alerts", false),
            Act::Toggle(Panel::Settings),
        ],
    ),
];

pub struct Tour {
    app: App,
    /// Tour time of the last frame, and the scenes run so far.
    last: Option<f64>,
    done: usize,
    paint: Option<Paint>,
}

pub struct NoExplore;

impl engine::Explore for NoExplore {
    fn new(_: f32) -> NoExplore {
        NoExplore
    }
    fn key(&mut self, _: &str, _: f32) {}
    fn drag(&mut self, _: f32, _: f32, _: f32) {}
    fn wheel(&mut self, _: f32) {}
}

impl engine::Demo for Tour {
    const TITLE: &'static str = "SKYWATCH";
    const NAME: &'static str = "skywatch";
    const EXPLORE_KEYS: &'static str =
        "the interactive app is `demos skywatch`; this is its scripted tour";
    const SCORE: &'static dyn engine::music::Score = &engine::music::Silent { bpm: 120.0, bars: 98.0 };
    type Scene = SkyScene;
    type Explore = NoExplore;

    fn load() -> Result<Tour, String> {
        let feeds = Feeds::start(config(&settings()));
        // Headless: give the live feeds their first answers (or the saved
        // copies) before the first frame.
        feeds.wait_first(25.0);
        let mut app = App::new(feeds, settings());
        // The tour shows the welcome at its own time.
        app.overlay = Overlay::None;
        // Shots time each frame: a fixed level (the settings', else high),
        // not the governor's.
        app.quality = engine::geo::quality::Quality::fixed(
            app.settings
                .picture
                .unwrap_or(engine::geo::quality::Level::High),
        );

        Ok(Tour {
            app,
            last: Some(0.0),
            done: 0,
            paint: Some(Paint::default()),
        })
    }

    fn scene(&mut self, gpu: &gfx::Gpu) -> Result<SkyScene, String> {
        scene::build(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, self.app.epoch)
    }

    fn scene_starts() -> Vec<f64> {
        TOUR.iter().map(|s| s.0).collect()
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], _: &Levels) -> SkyFrame {
        let t = clock.t;
        // Time runs on to each scene's start before its acts (a jump
        // between shots runs the view on in steps), then on to `t`.
        let mut at_t = self.last.unwrap_or(t);
        let run = |app: &mut App, from: f64, to: f64| {
            let mut left = (to - from).clamp(0.0, 30.0);
            if left == 0.0 {
                app.step(skyfeeds::net::now(), 0.0, None);
            }
            while left > 0.0 {
                let d = left.min(0.1);
                left -= d;
                app.step(skyfeeds::net::now(), d, None);
            }
        };
        while let Some((at, acts)) = TOUR.get(self.done) {
            if *at > t {
                break;
            }
            if *at > at_t {
                run(&mut self.app, at_t, *at);
                at_t = *at;
            }
            for a in acts.iter() {
                self.app.act(a.clone());
            }
            self.done += 1;
        }
        run(&mut self.app, at_t, t);
        self.last = Some(t);
        // Headless, the radar tiles are fetched while the frame waits.
        let t0 = Instant::now();
        while self.app.layers.is_on("radar")
            && !self.app.radar_ready()
            && t0.elapsed().as_secs() < 15
        {
            std::thread::sleep(std::time::Duration::from_millis(300));
            self.app.step(skyfeeds::net::now(), 0.0, None);
        }
        let paint = self.paint.take().unwrap_or_default();
        frame(
            &mut self.app,
            size,
            size,
            paint,
            &mut profile::Profile::default(),
        )
    }

    fn explore(
        &mut self,
        _: &mut NoExplore,
        clock: Clock,
        _: Clock,
        size: [u32; 2],
        levels: &Levels,
    ) -> SkyFrame {
        self.frame(clock, size, levels)
    }

    fn render(
        r: &mut Renderer,
        scene: &mut SkyScene,
        frame: &mut SkyFrame,
        size: [u32; 2],
        out: &wgpu::TextureView,
    ) {
        r.keep_last = false;
        scene::render(r, scene, frame, size, out, &mut profile::Profile::default());
    }
}

// ---------------------------------------------------------------- run

fn usage() {
    println!(
        "skywatch [--home LAT,LON] [--fullscreen] [--mute]\n\
         skywatch --shots DIR T1,T2,... [--size WxH]   (the scripted tour, headless)\n\n\
         Home is San Diego unless --home or the settings file says otherwise:\n  {}\n\
         (lines such as `home = 32.72, -117.16`, `home_name = San Diego`, `ui_scale = 1.2`).\n\
         Optional keys from the environment: OPENSKY_CLIENT_ID / OPENSKY_CLIENT_SECRET,\n\
         ADSB_LOL_API_KEY and ADSB_LOL_DAILY (faster aircraft updates).\n\
         Press ? in the app for every key.",
        settings::path().map_or("(no config directory)".into(), |p| p.display().to_string())
    );
}

/// Runs SKYWATCH with `args` as its command line.
pub fn run(args: impl Iterator<Item = String>) {
    let mut s = Settings::load();
    let mut fullscreen = false;
    let mut mute = false;
    let mut shots: Vec<String> = Vec::new();
    let mut args = args;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--home" => match args.next().as_deref().map(settings::parse_latlon) {
                Some(Ok(h)) => {
                    s.home = h;
                    if h != skyfeeds::geo::SAN_DIEGO {
                        s.home_name = "Home".into();
                    }
                }
                Some(Err(e)) => {
                    eprintln!("skywatch: --home {e}");
                    std::process::exit(2);
                }
                None => {
                    eprintln!("skywatch: --home needs LAT,LON");
                    std::process::exit(2);
                }
            },
            "--fullscreen" => fullscreen = true,
            "--mute" => mute = true,
            "--shots" | "--size" => {
                shots.push(a.clone());
                shots.extend(args.next());
                if a == "--shots" {
                    shots.extend(args.next());
                }
            }
            "-h" | "--help" => {
                usage();
                return;
            }
            other => {
                eprintln!("skywatch: unknown argument {other} (try --help)");
                std::process::exit(2);
            }
        }
    }
    let _ = SETTINGS.set(s.clone());
    if !shots.is_empty() {
        engine::run_args::<Tour>(shots.into_iter());
        return;
    }
    let look = shell::Window0 {
        title: "SKYWATCH".into(),
        size: [1440.0, 900.0],
        fullscreen,
        mute,
    };
    let first: shell::First =
        Box::new(move |cx| Ok(Box::new(Sky::new(cx, s, mute)) as Box<dyn Screen>));
    if let Err(e) = shell::run(look, first) {
        eprintln!("skywatch: {e}");
        std::process::exit(1);
    }
}
