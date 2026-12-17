//! A demo as a screen of the shell: loading it off the event thread behind
//! a card, playing it on the audio clock with dynamic resolution, the keys,
//! the explore mode after the end and the fps log; plus a demo's own
//! command line and its headless modes (PNG shots and the WAV).

use crate::clock::{Clock, TempoMap};
use crate::gfx::{self, Renderer, Scene};
use crate::hud::Hud;
use crate::music::{self, Levels, Pump, Score};
use crate::shell::{self, Ctx, Ended, Input, Screen, Step};
use crate::world::Camera;
use std::time::Instant;
use winit::keyboard::{Key, NamedKey};

/// A demo, as the shell runs it.
pub trait Demo: Sized + Send + 'static {
    /// The window's title ("MERIDIAN").
    const TITLE: &'static str;
    /// The program's name in messages and `--help` ("mapdemo").
    const NAME: &'static str;
    /// The explore mode's keys, for `--help`.
    const EXPLORE_KEYS: &'static str;
    /// The window's size before the viewer changes it (logical pixels).
    const WINDOW: [f64; 2] = [1600.0, 1000.0];
    /// The composite's fixed choices.
    const LOOK: gfx::Look = gfx::Look {
        flare_rays: [40.0, 7.0, 0.6],
        water: false,
        flash_lifts: false,
    };
    /// The soundtrack; it also sets the demo's length.
    const SCORE: &'static dyn Score;
    type Scene: Scene + Send;
    type Explore: Explore;

    /// Loads (downloading once) the demo's data (off the event thread).
    fn load() -> Result<Self, String>;
    /// Builds the demo's GPU side on `gpu` (off the event thread).
    fn scene(&mut self, gpu: &gfx::Gpu) -> Result<Self::Scene, String>;
    /// When each scene starts, seconds.
    fn scene_starts() -> Vec<f64>;
    /// The frame at `clock` (demo time on the score's tempo map), `size`
    /// pixels, with the music's band `levels` at that moment.
    fn frame(
        &mut self,
        clock: Clock,
        size: [u32; 2],
        levels: &Levels,
    ) -> <Self::Scene as Scene>::Frame;
    /// The explore mode's frame: `clock` runs on from the end, `song` is
    /// the looping groove's own.
    fn explore(
        &mut self,
        e: &mut Self::Explore,
        clock: Clock,
        song: Clock,
        size: [u32; 2],
        levels: &Levels,
    ) -> <Self::Scene as Scene>::Frame;
    /// Draws `frame` into `out` (`size` the scene's pixels): one scene
    /// through the renderer, or, for a mixed timeline, its layers through
    /// the compositor ([`Renderer::render_mix`]).
    fn render(
        r: &mut Renderer,
        scene: &mut Self::Scene,
        frame: &mut <Self::Scene as Scene>::Frame,
        size: [u32; 2],
        out: &wgpu::TextureView,
    ) {
        r.render(scene, frame, size, out);
    }
}

/// A demo's world as a layer of a mixed timeline (JOURNEY): the world
/// alone, without its titles, seen from any camera.
pub trait Layer: Demo {
    /// The world at `clock` from `camera` (in any space: the demo turns it
    /// into its own).
    fn layer(
        &mut self,
        camera: &Camera,
        clock: Clock,
        size: [u32; 2],
        levels: &Levels,
    ) -> <Self::Scene as Scene>::Frame;
}

/// The free mode after the demo, driven by the mouse and keys.
pub trait Explore {
    /// Starts at demo time `t`.
    fn new(t: f32) -> Self;
    /// A key other than Esc, Q, F and R (and E, Space, arrows outside the
    /// explore mode); space comes as " ".
    fn key(&mut self, key: &str, t: f32);
    /// The mouse dragged by (dx, dy) pixels of a window `h` pixels high.
    fn drag(&mut self, dx: f32, dy: f32, h: f32);
    /// The wheel turned by `steps` notches.
    fn wheel(&mut self, steps: f32);
}

struct Options {
    start: f64,
    scale: Option<f32>,
    fullscreen: bool,
    mute: bool,
    shots: Option<(String, Vec<f64>)>,
    wav: Option<String>,
    size: [u32; 2],
}

fn parse_args<D: Demo>(args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut o = Options {
        start: 0.0,
        scale: None,
        fullscreen: false,
        mute: false,
        shots: None,
        wav: None,
        size: [1600, 1000],
    };
    let mut args = args;
    let num = |v: Option<String>, name: &str| -> Result<f64, String> {
        v.ok_or(format!("{name} needs a value"))?
            .parse::<f64>()
            .map_err(|e| format!("{name}: {e}"))
    };
    while let Some(a) = args.next() {
        match a.as_str() {
            "--start" => o.start = num(args.next(), "--start")?,
            "--scale" => o.scale = Some(num(args.next(), "--scale")? as f32),
            "--fullscreen" => o.fullscreen = true,
            "--mute" => o.mute = true,
            "--wav" => o.wav = Some(args.next().ok_or("--wav needs a file name")?),
            "--size" => {
                let v = args.next().ok_or("--size needs WxH")?;
                let (w, h) = v.split_once('x').ok_or("--size needs WxH")?;
                o.size = [
                    w.parse().map_err(|e| format!("--size: {e}"))?,
                    h.parse().map_err(|e| format!("--size: {e}"))?,
                ];
            }
            "--shots" => {
                let dir = args.next().ok_or("--shots needs a directory and times")?;
                let times = args
                    .next()
                    .ok_or("--shots needs comma-separated times")?
                    .split(',')
                    .map(|s| s.trim().parse::<f64>().map_err(|e| format!("--shots: {e}")))
                    .collect::<Result<Vec<_>, _>>()?;
                o.shots = Some((dir, times));
            }
            "-h" | "--help" => {
                let n = D::NAME;
                println!(
                    "{n} [--start SECONDS] [--scale 0.25..1] [--fullscreen] [--mute]\n\
                     {n} --shots DIR T1,T2,... [--size WxH]   (headless PNG frames)\n\
                     {n} --wav FILE                          (render the soundtrack)\n\n\
                     keys: space pause, left/right scene, e explore, f fullscreen, esc/q quit\n\
                     explore: {}",
                    D::EXPLORE_KEYS
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument {other} (try --help)")),
        }
    }
    Ok(o)
}

/// Runs demo `D` with this process's command line.
pub fn run<D: Demo>() {
    run_args::<D>(std::env::args().skip(1));
}

/// Runs demo `D` with `args` as its command line: in a window of its own,
/// or headless.
pub fn run_args<D: Demo>(args: impl Iterator<Item = String>) {
    let opts = match parse_args::<D>(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}: {e}", D::NAME);
            std::process::exit(2);
        }
    };
    let result = if let Some(path) = &opts.wav {
        music::write_wav(D::SCORE, path)
    } else if opts.shots.is_some() {
        shots::<D>(&opts)
    } else {
        let play = Play {
            start: opts.start,
            scale: opts.scale,
            at_end: AtEnd::Explore,
        };
        shell::run(
            shell::Window0 {
                title: D::TITLE.into(),
                size: D::WINDOW,
                fullscreen: opts.fullscreen,
                mute: opts.mute,
            },
            Box::new(move |cx| Ok(screen::<D>(cx, play))),
        )
    };
    if let Err(e) = result {
        eprintln!("{}: {e}", D::NAME);
        std::process::exit(1);
    }
}

// ---------------------------------------------------------------- headless

fn shots<D: Demo>(opts: &Options) -> Result<(), String> {
    let Some((dir, times)) = &opts.shots else {
        return Ok(());
    };
    std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
    // Each shot shows the tiles its view wants.
    crate::assets::set_blocking(true);
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .map_err(|e| format!("no GPU adapter: {e}"))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut demo = D::load()?;
    let gpu = gfx::Gpu::open(&adapter, D::NAME)?;
    let mut r = Renderer::new(&gpu, format, D::LOOK);
    let mut scene = demo.scene(&gpu)?;
    let size = opts.size;
    let tex = r.gpu.texture(
        "offscreen",
        size,
        format,
        1,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let view = tex.create_view(&Default::default());
    let row = (size[0] * 4).div_ceil(256) * 256;
    let buf = r.gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shot"),
        size: u64::from(row * size[1]),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let tempo = D::SCORE.tempo();
    for t in times {
        // Warm a stateful scene up to the moment.
        for wt in warmup_times(scene.warmup(), *t) {
            let mut warm = demo.frame(tempo.clock(wt), size, &[0.0; music::BANDS]);
            D::render(&mut r, &mut scene, &mut warm, size, &view);
        }
        r.gpu
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| format!("gpu poll: {e}"))?;
        let levels = music::offline_levels(D::SCORE, *t);
        let tf = Instant::now();
        let mut frame = demo.frame(tempo.clock(*t), size, &levels);
        let frame_ms = tf.elapsed().as_secs_f32() * 1000.0;
        // Time the frame: the fastest of twelve renders of it, each waited
        // for, on the GPU's own clock where it has one (the minimum shrugs
        // off other programs sharing the GPU).
        let (mut gpu_ms, mut split) = (f32::MAX, None);
        for _ in 0..12 {
            let t0 = Instant::now();
            D::render(&mut r, &mut scene, &mut frame, size, &view);
            r.gpu
                .device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|e| format!("gpu poll: {e}"))?;
            let wall = t0.elapsed().as_secs_f32() * 1000.0;
            let s = r.last_gpu_split_ms();
            let ms = s.map_or(wall, |[a, b]| a + b);
            if ms < gpu_ms {
                (gpu_ms, split) = (ms, s);
            }
        }
        let mut enc = r.gpu.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(size[1]),
                },
            },
            wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
        );
        r.gpu.queue.submit([enc.finish()]);
        let bytes = gfx::read_buffer(&r.gpu.device, &buf)?;
        let mut pixels = Vec::with_capacity((size[0] * size[1] * 4) as usize);
        for y in 0..size[1] as usize {
            let a = y * row as usize;
            let line = bytes
                .get(a..a + size[0] as usize * 4)
                .ok_or("short readback")?;
            pixels.extend_from_slice(line);
        }
        let path = format!("{dir}/t{t:07.2}.png");
        let file = std::fs::File::create(&path).map_err(|e| format!("{path}: {e}"))?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size[0], size[1]);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| format!("{path}: {e}"))?;
        w.write_image_data(&pixels)
            .map_err(|e| format!("{path}: {e}"))?;
        let split = split.map_or(String::new(), |[a, b]| {
            format!(": scene {a:.1}, post {b:.1}")
        });
        eprintln!("{path} (frame {frame_ms:.1} ms, gpu {gpu_ms:.1} ms{split})");
    }
    Ok(())
}

// ---------------------------------------------------------------- screens

/// What a demo does when it reaches its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AtEnd {
    /// The explore mode, on a looping groove.
    Explore,
    /// End the screen (the next of a "play all", or back to the menu).
    Finish,
}

/// How a demo is played.
#[derive(Clone, Copy, Debug)]
pub struct Play {
    pub start: f64,
    /// A fixed share of the window (else dynamic resolution).
    pub scale: Option<f32>,
    pub at_end: AtEnd,
}

impl Default for Play {
    fn default() -> Play {
        Play {
            start: 0.0,
            scale: None,
            at_end: AtEnd::Explore,
        }
    }
}

/// Demo `D` as a screen: a loading card while its data loads and its GPU
/// side builds off the event thread, then the demo.
pub fn screen<D: Demo>(cx: &mut Ctx, play: Play) -> Box<dyn Screen> {
    Box::new(Loading::<D>::new(cx, play))
}

/// The pixel size of a scene drawn at `scale` of a `w` x `h` window, at
/// most 1080 rows.
fn scene_size([w, h]: [u32; 2], scale: f32) -> [u32; 2] {
    let cap = (1080.0 / h.max(1) as f32).min(1.0);
    let s = cap * scale;
    [
        ((w as f32 * s) as u32).max(1),
        ((h as f32 * s) as u32).max(1),
    ]
}

/// Draws a card of `lines` (text, dot size at 1080p, colour) centred down
/// the frame, with `renderer`.
fn card(
    renderer: &mut Renderer,
    out: &wgpu::TextureView,
    size: [u32; 2],
    t: f32,
    lines: &[(&str, f32, [f32; 4])],
) {
    let size = scene_size(size, 1.0);
    let mut c = gfx::Card {
        stage: gfx::Stage::default(),
        post: gfx::PostU {
            a: [1.0, 0.0, 0.04, 0.0],
            b: [t, 0.25, 0.8, 0.0],
            c: [1.0 / size[0] as f32, 1.0 / size[1] as f32, 0.0, 0.0],
            d: [0.0; 4],
        },
        glyphs: Vec::new(),
    };
    let mut hud = Hud::new(&mut c.glyphs, t, size);
    let total: f32 = lines.iter().map(|l| l.1 * 7.0 + 30.0).sum();
    let mut y = (hud.h - total * hud.unit) * 0.5;
    for (text, px, colour) in lines {
        hud.centred(text, y, *px, *colour, 0.0, 1.2);
        y += (px * 7.0 + 30.0) * hud.unit;
    }
    renderer.render(&mut gfx::Empty, &mut c, size, out);
}

type Loaded<D> = (D, <D as Demo>::Scene, Renderer, Pump);

/// A demo loading: its data, scene, renderer and music are made on a
/// thread of their own while a card shows.
struct Loading<D: Demo> {
    play: Play,
    job: Option<std::thread::JoinHandle<Result<Loaded<D>, String>>>,
    renderer: Renderer,
    started: Instant,
    failed: Option<String>,
}

impl<D: Demo> Loading<D> {
    fn new(cx: &mut Ctx, play: Play) -> Loading<D> {
        let gpu = cx.gpu.clone();
        let format = cx.format;
        let spectrum = cx.player.spectrum();
        let job = std::thread::Builder::new()
            .name(format!("load {}", D::NAME))
            .spawn(move || {
                let t0 = Instant::now();
                let mut demo = D::load()?;
                let scene = demo.scene(&gpu)?;
                let renderer = Renderer::new(&gpu, format, D::LOOK);
                let mut pump = Pump::new(D::SCORE, spectrum);
                pump.seek_seconds(play.start);
                eprintln!("{} ready in {:.2}s", D::NAME, t0.elapsed().as_secs_f32());
                Ok((demo, scene, renderer, pump))
            });
        let (job, failed) = match job {
            Ok(j) => (Some(j), None),
            Err(e) => (None, Some(format!("cannot start loading: {e}"))),
        };
        Loading {
            play,
            job,
            renderer: Renderer::new(cx.gpu, cx.format, gfx::Look::default()),
            started: Instant::now(),
            failed,
        }
    }
}

impl<D: Demo> Screen for Loading<D> {
    fn title(&self) -> String {
        D::TITLE.into()
    }

    fn draw(&mut self, cx: &mut Ctx, out: &wgpu::TextureView, size: [u32; 2]) -> Step {
        if self
            .job
            .as_ref()
            .is_some_and(std::thread::JoinHandle::is_finished)
            && let Some(job) = self.job.take()
        {
            match job.join() {
                Ok(Ok((demo, scene, renderer, pump))) => {
                    cx.player.play(pump);
                    return Step::Become(Box::new(Playing::new(demo, scene, renderer, self.play)));
                }
                Ok(Err(e)) => self.failed = Some(e),
                Err(_) => self.failed = Some("loading failed".into()),
            }
            if let Some(e) = &self.failed {
                eprintln!("{}: {e}", D::NAME);
            }
        }
        let t = self.started.elapsed().as_secs_f32();
        let white = [0.92, 0.96, 1.0, 1.0];
        match &self.failed {
            None => {
                let dots = ".".repeat((t * 3.0) as usize % 4);
                card(
                    &mut self.renderer,
                    out,
                    size,
                    t,
                    &[
                        (D::TITLE, 9.0, white),
                        (&format!("LOADING{dots:<3}"), 2.4, [0.45, 0.8, 1.0, 1.0]),
                    ],
                );
            }
            Some(e) => {
                let msg = e.to_uppercase();
                card(
                    &mut self.renderer,
                    out,
                    size,
                    t,
                    &[
                        (D::TITLE, 9.0, white),
                        (&msg, 1.6, [1.0, 0.6, 0.3, 1.0]),
                        ("ESC BACK", 1.8, [0.5, 0.55, 0.6, 1.0]),
                    ],
                );
            }
        }
        Step::Stay
    }

    fn input(&mut self, _cx: &mut Ctx, input: Input) -> Step {
        match input {
            Input::Key(Key::Named(NamedKey::Escape)) => match &self.failed {
                Some(e) => Step::End(Ended::Failed(e.clone())),
                // The loading thread finishes on its own and is dropped.
                None => Step::End(Ended::Left),
            },
            Input::Key(Key::Character(c)) if c.eq_ignore_ascii_case("q") => Step::Quit,
            _ => Step::Stay,
        }
    }
}

/// The moments a scene needing `warmup` seconds is run through before `t`
/// shows: thirty a second, ending just before it.
pub(crate) fn warmup_times(warmup: f64, t: f64) -> impl Iterator<Item = f64> {
    let n = (warmup.max(0.0) * 30.0).ceil() as u32;
    (0..n).map(move |i| t - warmup + f64::from(i) / 30.0)
}

/// Steers the scene's share of the window to hold the frame rate.
struct DynRes {
    scale: f32,
    /// A smoothed frame interval, seconds.
    dt_avg: f64,
    since_change: u32,
}

impl DynRes {
    /// The next frame's scale. It steps down when frames come slower than
    /// 50 a second; vsync caps the rate, so room to spare can't be seen
    /// directly: after five seconds holding the rate it tries a step back
    /// up (and steps down again if that was too much).
    fn step(&mut self) -> f32 {
        self.since_change += 1;
        if self.since_change > 20 && self.dt_avg > 1.0 / 50.0 && self.scale > 0.5 {
            self.scale = (self.scale - 0.1).max(0.5);
            self.since_change = 0;
        } else if self.since_change > 300 && self.dt_avg < 1.0 / 57.0 && self.scale < 1.0 {
            self.scale = (self.scale + 0.1).min(1.0);
            self.since_change = 0;
        }
        self.scale
    }
}

/// A demo playing (or being explored after its end).
struct Playing<D: Demo> {
    demo: D,
    scene: D::Scene,
    renderer: Renderer,
    play: Play,
    /// The demo's length, seconds (the score's).
    length: f64,
    vis_t: f64,
    last: Instant,
    paused: bool,
    frames: u32,
    fps_at: Instant,
    dynres: DynRes,
    /// The free mode after the demo (or on E).
    explore: Option<D::Explore>,
    tempo: TempoMap,
    /// The scene must be warmed up to the moment before the next frame
    /// shows (at the start and after a seek).
    cold: bool,
}

impl<D: Demo> Playing<D> {
    fn new(demo: D, scene: D::Scene, renderer: Renderer, play: Play) -> Playing<D> {
        Playing {
            demo,
            scene,
            renderer,
            play,
            length: music::length(D::SCORE),
            vis_t: play.start,
            last: Instant::now(),
            paused: false,
            frames: 0,
            fps_at: Instant::now(),
            dynres: DynRes {
                scale: 1.0,
                dt_avg: 1.0 / 60.0,
                since_change: 0,
            },
            explore: None,
            tempo: D::SCORE.tempo(),
            cold: true,
        }
    }

    /// The demo is over (or E was pressed): the viewer drives, over a
    /// looping groove.
    fn enter_explore(&mut self, cx: &mut Ctx) {
        self.explore = Some(D::Explore::new(self.vis_t as f32));
        let (from, to) = D::SCORE.groove();
        cx.player.loop_bars(from, to);
    }

    fn replay(&mut self, cx: &mut Ctx) {
        self.explore = None;
        cx.player.unloop();
        self.seek(cx, 0.0);
    }

    fn seek(&mut self, cx: &mut Ctx, t: f64) {
        let t = t.clamp(0.0, self.length);
        self.vis_t = t;
        self.cold = true;
        cx.player.seek(t);
    }

    fn skip(&mut self, cx: &mut Ctx, dir: i32) {
        let starts = D::scene_starts();
        let now = self.vis_t;
        let target = if dir > 0 {
            starts.iter().copied().find(|s| *s > now + 0.01)
        } else {
            starts.iter().rev().copied().find(|s| *s < now - 1.0)
        };
        self.seek(
            cx,
            target.unwrap_or(if dir > 0 { self.length } else { 0.0 }),
        );
    }

    fn advance(&mut self, cx: &Ctx) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f64().min(0.25);
        self.last = now;
        self.dynres.dt_avg += (dt - self.dynres.dt_avg) * 0.1;
        if self.paused {
            return;
        }
        self.vis_t += dt;
        // Follow the music while it plays; once it has ended, its clock
        // stands still and the pictures run on by themselves.
        if self.explore.is_none()
            && let Some(audio_t) = cx.player.seconds()
            && audio_t < self.length - 0.25
        {
            let err = audio_t - self.vis_t;
            if err.abs() > 0.15 {
                self.vis_t = audio_t;
            } else {
                self.vis_t += err * 0.05;
            }
        }
    }
}

impl<D: Demo> Screen for Playing<D> {
    fn title(&self) -> String {
        D::TITLE.into()
    }

    fn draw(&mut self, cx: &mut Ctx, out: &wgpu::TextureView, window: [u32; 2]) -> Step {
        self.advance(cx);
        if self.explore.is_none() && self.vis_t > self.length + 0.5 {
            match self.play.at_end {
                AtEnd::Finish => return Step::End(Ended::Finished),
                AtEnd::Explore => self.enter_explore(cx),
            }
        }
        let scale = match self.play.scale {
            Some(s) => s.clamp(0.2, 1.0),
            None => self.dynres.step(),
        };
        let size = scene_size(window, scale);
        let song_t = cx.player.seconds().unwrap_or(self.vis_t);
        let spectrum = cx.player.spectrum();
        let levels = spectrum.at(song_t);
        if std::mem::take(&mut self.cold) && self.explore.is_none() {
            for wt in warmup_times(self.scene.warmup(), self.vis_t) {
                let mut warm = self.demo.frame(self.tempo.clock(wt), size, &levels);
                D::render(&mut self.renderer, &mut self.scene, &mut warm, size, out);
            }
        }
        let clock = self.tempo.clock(self.vis_t);
        let mut frame = match &mut self.explore {
            Some(e) => self
                .demo
                .explore(e, clock, self.tempo.clock(song_t), size, &levels),
            None => self.demo.frame(clock, size, &levels),
        };
        D::render(&mut self.renderer, &mut self.scene, &mut frame, size, out);
        self.frames += 1;
        let since = self.fps_at.elapsed().as_secs_f32();
        if since > 5.0 {
            eprintln!(
                "{} t={:6.1}s  {:5.1} fps  ({}x{} scene for {}x{} window)",
                D::NAME,
                self.vis_t,
                self.frames as f32 / since,
                size[0],
                size[1],
                window[0],
                window[1]
            );
            self.frames = 0;
            self.fps_at = Instant::now();
        }
        Step::Stay
    }

    fn input(&mut self, cx: &mut Ctx, input: Input) -> Step {
        let t = self.vis_t as f32;
        let is = |c: &str, k: &str| c.eq_ignore_ascii_case(k);
        let key = match input {
            Input::Key(k) => k,
            Input::Drag(dx, dy, h) => {
                if let Some(e) = &mut self.explore {
                    e.drag(dx, dy, h);
                }
                return Step::Stay;
            }
            Input::Wheel(steps) | Input::Pinch(steps) => {
                if let Some(e) = &mut self.explore {
                    e.wheel(steps);
                }
                return Step::Stay;
            }
            Input::Cursor(..) | Input::Click(..) => return Step::Stay,
        };
        match key {
            Key::Named(NamedKey::Escape) => return Step::End(Ended::Left),
            Key::Character(c) if is(c.as_str(), "q") => return Step::Quit,
            Key::Character(c) if self.explore.is_some() && is(c.as_str(), "r") => self.replay(cx),
            Key::Character(c) if self.explore.is_some() => {
                if let Some(e) = &mut self.explore {
                    e.key(c.as_str(), t);
                }
            }
            Key::Named(NamedKey::Space) if self.explore.is_some() => {
                if let Some(e) = &mut self.explore {
                    e.key(" ", t);
                }
            }
            Key::Character(c) if is(c.as_str(), "e") => self.enter_explore(cx),
            Key::Named(NamedKey::Space) => {
                self.paused = !self.paused;
                cx.player.pause(self.paused);
            }
            Key::Named(NamedKey::ArrowRight) => self.skip(cx, 1),
            Key::Named(NamedKey::ArrowLeft) => self.skip(cx, -1),
            _ => {}
        }
        Step::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Holding the frame rate under vsync, the scale climbs back up after
    /// a slow patch; slow frames step it down.
    #[test]
    fn dynamic_resolution_steps_back_up() {
        let mut d = DynRes {
            scale: 1.0,
            dt_avg: 1.0 / 30.0,
            since_change: 0,
        };
        for _ in 0..200 {
            d.step();
        }
        assert!(d.scale < 0.75, "slow frames step down: {}", d.scale);
        d.dt_avg = 1.0 / 60.0;
        for _ in 0..3000 {
            d.step();
        }
        assert!(
            (d.scale - 1.0).abs() < 1e-6,
            "steady 60 fps returns to full: {}",
            d.scale
        );
    }
}
