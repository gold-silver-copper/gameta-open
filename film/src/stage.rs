//! The stage every scene of the demo plays on. A scene is a renderer ripped
//! out of a game, driven by a scripted camera: it opens its GPU side once,
//! finishes loading its world, then draws the shot at any time `t` into a
//! picture the stage gives it. The stage runs the show: a precalc screen
//! while every scene loads, then each scene in turn, graded as newsreel
//! film (grain, weave, flicker, letterbox), faded in and out, captioned.
//!
//! `run` plays a list of entries in a window, or with
//! `--script WxH` offscreen (window::script: `frames N`, `shot PATH`).
//! `--from N` starts at entry N (time starts at that entry's start).

use gpu::{Gpu, Options, Paint, Painter, Rect, Surface, rgb};
use window::{Config, Ctx, Game, Input, KeyCode};

/// The picture every scene draws into: sRGB RGBA, read by the grade.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// One shot of the show.
pub trait Scene: Send {
    /// Make the GPU side and start building the world. Called once, before
    /// anything else, with the picture's format ([`FORMAT`]) and size.
    fn open(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, size: [u32; 2]) -> Result<(), String>;
    /// Called every frame of the precalc until it answers true: finish
    /// loading or streaming the world around the shot's camera (drawing
    /// into `target` here is allowed and never shown).
    fn ready(&mut self, _gpu: &Gpu, _target: &wgpu::TextureView, _size: [u32; 2]) -> Result<bool, String> {
        Ok(true)
    }
    /// Draws the shot `t` seconds in (0 ..= `length`) into `target`, `size`
    /// pixels of [`FORMAT`]. The size can change between calls (a resized
    /// window): a scene that keeps sized textures remakes them. Submits its
    /// own work to `gpu.queue`.
    fn draw(
        &mut self,
        gpu: &Gpu,
        target: &wgpu::TextureView,
        size: [u32; 2],
        t: f32,
        length: f32,
    ) -> Result<(), String>;
}

/// A scene in the running order, with its caption and its grade.
pub struct Entry {
    pub scene: Box<dyn Scene>,
    pub seconds: f32,
    /// "1940": large, over the title. Empty: none.
    pub year: String,
    pub title: String,
    pub line: String,
    /// How much of the colour is taken out, 0 (full colour) ..= 1 (toned).
    pub sepia: f32,
    /// The colour the taken-out picture is toned (`SEPIA`, `STEEL`, `ASH`, ...).
    pub tint: [f32; 3],
    /// Dissolve in from the last frame of the shot before (a cut within an
    /// act), instead of fading up from black.
    pub dissolve: bool,
    /// Flows straight on from the shot before, with no fade or dissolve:
    /// the shot makes its own transition (a morph).
    pub seamless: bool,
    /// Shown as it was drawn: no newsreel weave, grain, flicker,
    /// vignette or letterbox (a shot that grades itself).
    pub clean: bool,
}

/// The newsreel's warm brown.
pub const SEPIA: [f32; 3] = [1.08, 0.95, 0.76];
/// A cold blue-grey.
pub const STEEL: [f32; 3] = [0.86, 0.95, 1.1];
/// Grey with a little warmth: ash.
pub const ASH: [f32; 3] = [1.0, 0.97, 0.93];
/// Firelight.
pub const EMBER: [f32; 3] = [1.2, 0.86, 0.6];

/// The device every scene shares: the union of what the ripped renderers ask.
pub fn options() -> Options {
    Options {
        label: "ww2demo",
        optional_features: wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::RG11B10UFLOAT_RENDERABLE,
        limits: gpu::Limits::Exact(Box::new(wgpu::Limits {
            max_buffer_size: 512 << 20,
            ..wgpu::Limits::default()
        })),
        ..Options::default()
    }
}

/// Started once the show begins (after the precalc): the score. What it
/// returns is kept alive for the run.
pub type Music = Box<dyn FnOnce(&synth::play::Out) -> Box<dyn std::any::Any>>;

/// Plays `entries` as the show named `name`, started with `launch`.
pub fn run(launch: &window::Launch, name: &str, entries: Vec<Entry>, music: Option<Music>) -> Result<(), String> {
    let mut from = 0usize;
    let mut args = launch.args.iter();
    while let Some(a) = args.next() {
        if a == "--from" {
            from = args.next().and_then(|n| n.parse().ok()).ok_or("--from N")?;
        }
    }
    let mut config = Config::new(name);
    config.title = name.to_string();
    let mut scenes = Vec::new();
    let entries = entries
        .into_iter()
        .map(|e| {
            scenes.push(e.scene);
            Meta { seconds: e.seconds, year: e.year, title: e.title, line: e.line, sepia: e.sepia, tint: e.tint, dissolve: e.dissolve, seamless: e.seamless, clean: e.clean }
        })
        .collect();
    window::launch(config, launch, move || {
        Ok(Show {
            entries,
            pending: Some(scenes),
            loaded: Vec::new(),
            arrivals: None,
            music,
            out: None,
            _playing: None,
            gfx: None,
            t: 0.0,
            from,
            started: false,
            loading: 0.0,
            captions: true,
        })
    })
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Grade {
    res: [f32; 2],
    time: f32,
    fade: f32,
    sepia: f32,
    flash: f32,
    bars: f32,
    /// How much of the held frame (the shot before) still shows, 0..1.
    held: f32,
    tint: [f32; 4],
}

/// An entry without its scene: what the window thread keeps while the
/// scenes load on their own thread.
struct Meta {
    seconds: f32,
    year: String,
    title: String,
    line: String,
    sepia: f32,
    tint: [f32; 3],
    dissolve: bool,
    seamless: bool,
    clean: bool,
}

/// A scene the loader finished (opened and ready), or why it could not.
type Arrival = (usize, Result<Box<dyn Scene>, String>);

/// Opens and readies every scene in order (from `from` on, then the ones
/// before it) on a thread of its own, so the window never waits on a
/// world being built; each is sent back the moment it is ready.
fn load(gpu: Gpu, size: [u32; 2], from: usize, scenes: Vec<Box<dyn Scene>>, send: std::sync::mpsc::Sender<Arrival>) {
    let target = picture(&gpu, size);
    let n = scenes.len();
    let mut scenes: Vec<Option<Box<dyn Scene>>> = scenes.into_iter().map(Some).collect();
    for i in (from..n).chain(0..from.min(n)) {
        let Some(mut scene) = scenes.get_mut(i).and_then(Option::take) else { continue };
        let started = std::time::Instant::now();
        let made = (|| {
            scene.open(&gpu, FORMAT, size)?;
            while !scene.ready(&gpu, &target, size)? {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Ok(scene)
        })();
        eprintln!("ww2demo: scene {i} loaded in {:.1} s", started.elapsed().as_secs_f32());
        if send.send((i, made)).is_err() {
            return;
        }
    }
}

struct Gfx {
    gpu: Gpu,
    surface: Surface,
    picture: wgpu::TextureView,
    /// The last frame of the shot before, for a dissolve.
    held: wgpu::TextureView,
    /// Cached grade bind groups: `.0` binds `(picture, held)`, `.1` binds `(held, picture)`.
    grade_bind: (wgpu::BindGroup, wgpu::BindGroup),
    /// The entry drawn last.
    shown: Option<usize>,
    size: [u32; 2],
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    buffer: wgpu::Buffer,
    painter: Painter,
}

struct Show {
    entries: Vec<Meta>,
    /// The scenes until the loader takes them.
    pending: Option<Vec<Box<dyn Scene>>>,
    /// Each entry's scene once it has arrived.
    loaded: Vec<Option<Box<dyn Scene>>>,
    arrivals: Option<std::sync::mpsc::Receiver<Arrival>>,
    music: Option<Music>,
    out: Option<synth::play::Out>,
    _playing: Option<Box<dyn std::any::Any>>,
    gfx: Option<Gfx>,
    t: f32,
    from: usize,
    started: bool,
    loading: f32,
    captions: bool,
}

const GRADE: &str = r#"
struct G { res: vec2<f32>, time: f32, fade: f32, sepia: f32, flash: f32, bars: f32, held: f32, tint: vec4<f32> };
@group(0) @binding(0) var<uniform> g: G;
@group(0) @binding(1) var pic: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
@group(0) @binding(3) var before: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return fullscreen(i); }

fn h1(x: f32) -> f32 { return fract(sin(x * 127.1) * 43758.5453); }
fn h2(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453); }

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv0 = frag.xy / g.res;
    let fr = floor(g.time * 24.0);
    // The gate weave: the whole frame shifts a little, each film frame.
    // tint.w: 1 for a clean grade, none of the newsreel's wear
    let film = 1.0 - g.tint.w;
    let weave = vec2<f32>(h1(fr) - 0.5, h1(fr + 1.0) - 0.5) * vec2<f32>(0.0015, 0.0025) * film;
    let uv = uv0 + weave;
    var c = mix(textureSampleLevel(pic, smp, uv, 0.0).rgb, textureSampleLevel(before, smp, uv, 0.0).rgb, g.held);
    let grey = dot(c, vec3<f32>(0.3, 0.59, 0.11));
    let tone = grey * g.tint.rgb;
    c = mix(c, tone, g.sepia);
    // Grain, scratches, dust and flicker, stronger the older the grade.
    let old = (0.35 + 0.65 * g.sepia) * film;
    c += (h2(frag.xy + fr * 17.0) - 0.5) * 0.07 * old;
    c -= vec3<f32>(0.7) * step(0.99975, h2(floor(frag.xy / 3.0) + fr)) * old;
    c *= 1.0 - 0.06 * old * h1(fr * 7.0);
    let v = uv0 * (1.0 - uv0);
    c *= mix(1.0, pow(clamp(v.x * v.y * 16.0, 0.0, 1.0), 0.3), film);
    c = c * g.fade + vec3<f32>(1.0, 0.96, 0.88) * g.flash;
    // Letterbox to a wide screen.
    let bar = step(uv0.y, g.bars) + step(1.0 - g.bars, uv0.y);
    c = mix(c, vec3<f32>(0.0), bar);
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#;

impl Show {
    fn start(&self, i: usize) -> Option<f32> {
        (i < self.entries.len()).then(|| self.entries.iter().take(i).map(|e| e.seconds).sum())
    }

    fn total(&self) -> f32 {
        self.entries.iter().map(|e| e.seconds).sum()
    }

    /// The entry playing at `t` and the seconds into it.
    fn at(&self, t: f32) -> (usize, f32) {
        let mut at = 0.0;
        for (i, e) in self.entries.iter().enumerate() {
            if t < at + e.seconds {
                return (i, t - at);
            }
            at += e.seconds;
        }
        let last = self.entries.len().saturating_sub(1);
        (last, t - self.start(last).unwrap_or(0.0))
    }
}

fn picture(gpu: &Gpu, size: [u32; 2]) -> wgpu::TextureView {
    gpu::texture(
        &gpu.device,
        "scene picture",
        size,
        1,
        FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
    )
}

fn grade_binds(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    picture: &wgpu::TextureView,
    held: &wgpu::TextureView,
) -> (wgpu::BindGroup, wgpu::BindGroup) {
    let make = |a: &wgpu::TextureView, b: &wgpu::TextureView| {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("grade"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(a) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(b) },
            ],
        })
    };
    (make(picture, held), make(held, picture))
}

impl Game for Show {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        let (gpu, surface) = Surface::open(ctx, &options()).map_err(|e| e.0)?;
        let size = surface.size();
        let module = gpu::wgsl::module(&gpu.device, "grade", &[GRADE]);
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grade"),
            entries: &[gpu::post::uniform(0), gpu::post::picture(1, true), gpu::post::sampler(2), gpu::post::picture(3, true)],
        });
        let pipeline = gpu::post::pipeline(&gpu.device, "grade", &layout, &module, "fs", surface.format().into());
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grade"),
            size: std::mem::size_of::<Grade>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let painter = Painter::new(&gpu.device, surface.format());
        let picture = picture(&gpu, size);
        let held = self::picture(&gpu, size);
        let grade_bind = grade_binds(&gpu, &layout, &buffer, &sampler, &picture, &held);
        if let Some(scenes) = self.pending.take() {
            let (send, arrive) = std::sync::mpsc::channel();
            let (gpu, from) = (gpu.clone(), self.from);
            self.loaded = scenes.iter().map(|_| None).collect();
            std::thread::Builder::new()
                .name("scene loader".into())
                .spawn(move || load(gpu, size, from, scenes, send))
                .map_err(|e| e.to_string())?;
            self.arrivals = Some(arrive);
        }
        self.gfx = Some(Gfx {
            gpu,
            surface,
            picture,
            held,
            grade_bind,
            shown: None,
            size,
            pipeline,
            layout,
            sampler,
            buffer,
            painter,
        });
        Ok(())
    }

    fn resized(&mut self, _ctx: &mut Ctx, size: [u32; 2]) {
        if let Some(g) = &mut self.gfx {
            if let Err(e) = g.surface.resize(&g.gpu, size) {
                eprintln!("{e}");
            }
            g.size = g.surface.size();
            g.picture = picture(&g.gpu, g.size);
            g.held = picture(&g.gpu, g.size);
            g.grade_bind = grade_binds(&g.gpu, &g.layout, &g.buffer, &g.sampler, &g.picture, &g.held);
        }
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        if input.key_pressed(KeyCode::Escape) || input.key_pressed(KeyCode::KeyQ) {
            ctx.exit();
        }
        if input.key_pressed(KeyCode::KeyF) {
            self.captions = !self.captions;
        }
        if !self.started {
            self.loading += dt;
            return;
        }
        // Skipping is for looking at scenes: it leaves the score behind.
        let (i, _) = self.at(self.t);
        if input.key_pressed(KeyCode::ArrowRight) {
            self.t = self.start(i + 1).unwrap_or(self.t);
        }
        if input.key_pressed(KeyCode::ArrowLeft) {
            self.t = self.start(i.saturating_sub(1)).unwrap_or(0.0);
        }
        // A scene still loading holds the show at its start.
        let (i, _) = self.at(self.t);
        if self.loaded.get(i).is_some_and(Option::is_some) {
            self.t += dt;
        } else {
            self.t = self.start(i).unwrap_or(self.t);
        }
        if self.t > self.total() + 0.5 {
            ctx.exit();
        }
    }

    fn render(&mut self, ctx: &mut Ctx, _blend: f32) -> Result<(), String> {
        let first = self.start(self.from).unwrap_or(0.0);
        let (i, local) = self.at(self.t);
        let Some(g) = &mut self.gfx else { return Ok(()) };
        if let Some(arrive) = &self.arrivals {
            while let Ok((k, made)) = arrive.try_recv() {
                if let Some(slot) = self.loaded.get_mut(k) {
                    *slot = Some(made?);
                }
            }
        }
        let have = |k: usize| self.loaded.get(k).is_none_or(Option::is_some);
        // The precalc: until the first two scenes are in, the bar.
        if !self.started {
            if have(self.from) && have(self.from + 1) {
                self.started = true;
                self.t = first;
                if !window::scripted() {
                    let out = synth::play::Out::start();
                    if let Some(m) = self.music.take() {
                        self._playing = Some(m(&out));
                    }
                    self.out = Some(out);
                }
            }
            let done = self.loaded.iter().filter(|s| s.is_some()).count() as f32 / self.loaded.len().max(1) as f32;
            return precalc(g, ctx, done, self.loading);
        }
        let Some(scene) = self.loaded.get_mut(i).and_then(Option::as_mut) else {
            let done = self.loaded.iter().filter(|s| s.is_some()).count() as f32 / self.loaded.len().max(1) as f32;
            return precalc(g, ctx, done, self.t);
        };
        let Some(e) = self.entries.get(i) else { return Ok(()) };
        // A new shot: what the picture holds now is the last frame of the
        // one before, kept for the dissolve.
        if g.shown != Some(i) {
            std::mem::swap(&mut g.picture, &mut g.held);
            std::mem::swap(&mut g.grade_bind.0, &mut g.grade_bind.1);
            g.shown = Some(i);
        }
        scene.draw(&g.gpu, &g.picture, g.size, local, e.seconds)?;
        let next_dissolves = self.entries.get(i + 1).is_some_and(|n| n.dissolve || n.seamless);
        let fade_in = if e.dissolve || e.seamless { 1.0 } else { (local / 0.8).clamp(0.0, 1.0) };
        let fade_out = if next_dissolves { 1.0 } else { ((e.seconds - local) / 0.8).clamp(0.0, 1.0) };
        let fade = fade_in * fade_out;
        let held = if e.dissolve { 1.0 - ease(0.0, 1.6, local) } else { 0.0 };
        let grade = Grade {
            res: g.size.map(|v| v as f32),
            time: self.t,
            fade: fade * fade * (3.0 - 2.0 * fade),
            sepia: e.sepia,
            flash: if i > 0 && !e.dissolve && !e.seamless && !e.clean { (-local * 10.0).exp() * 0.5 } else { 0.0 },
            bars: if e.clean { 0.0 } else { 0.09 },
            held,
            tint: [e.tint[0], e.tint[1], e.tint[2], if e.clean { 1.0 } else { 0.0 }],
        };
        g.gpu.queue.write_buffer(&g.buffer, 0, bytemuck::bytes_of(&grade));
        let Some(frame) = g.surface.frame(&g.gpu).map_err(|e| e.0)? else {
            ctx.retry_later();
            return Ok(());
        };
        let size = g.surface.size();
        let [w, h] = size.map(|v| v as f32);
        let mut paint = Paint::new(Rect::new(0.0, 0.0, w, h), (h / 200.0).max(2.0));
        if self.captions {
            caption(&mut paint, e, local, w, h);
        }
        let mut encoder = g.gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("grade"),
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
            pass.set_bind_group(0, &g.grade_bind.0, &[]);
            pass.draw(0..3, 0..1);
        }
        g.painter.draw(&g.gpu, &mut encoder, (&frame.view, size), None, &[&paint]);
        g.gpu.queue.submit([encoder.finish()]);
        frame.present(&g.gpu);
        Ok(())
    }

    fn status(&self) -> String {
        let (i, local) = self.at(self.t);
        if self.started { format!("playing scene {i} at {local:.2}") } else { "loading".into() }
    }
}

/// The precalc screen: a bar filling, as demos have always had.
fn precalc(g: &mut Gfx, ctx: &mut Ctx, done: f32, t: f32) -> Result<(), String> {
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
    paint.rect(Rect::new(x, y, bw * done.clamp(0.0, 1.0), 16.0), amber);
    let dots = ".".repeat((t * 3.0) as usize % 4);
    paint.text(x, y - 40.0, &format!("PRECALCULATING THE WAR{dots}"), amber);
    let mut encoder = g.gpu.device.create_command_encoder(&Default::default());
    g.painter.draw(&g.gpu, &mut encoder, (&frame.view, size), Some(rgb(0x050403)), &[&paint]);
    g.gpu.queue.submit([encoder.finish()]);
    frame.present(&g.gpu);
    Ok(())
}

/// The year, the title typed out letter by letter, and a line under it.
fn caption(paint: &mut Paint, e: &Meta, local: f32, w: f32, h: f32) {
    let fade = ((local - 0.6) * 1.5).clamp(0.0, 1.0) * ((e.seconds - local - 0.3) * 1.5).clamp(0.0, 1.0);
    if fade <= 0.0 || local > 7.5 && e.seconds > 9.0 {
        // Captions leave after the first seven seconds of a long shot.
        if local <= 7.5 || e.seconds <= 9.0 {
            return;
        }
        let out = (8.5 - local).clamp(0.0, 1.0);
        if out <= 0.0 {
            return;
        }
        return draw_caption(paint, e, local, w, h, out * fade.max(0.0).max(1.0));
    }
    draw_caption(paint, e, local, w, h, fade);
}

fn draw_caption(paint: &mut Paint, e: &Meta, local: f32, w: f32, h: f32, fade: f32) {
    let shade = (fade.clamp(0.0, 1.0) * 255.0) as u32;
    let warm = rgb((shade << 16) | ((shade * 225 / 255) << 8) | (shade * 170 / 255));
    let pale = rgb((shade * 210 / 255) * 0x010101);
    let typed = ((local - 0.7) * 16.0).max(0.0) as usize;
    let title: String = e.title.chars().take(typed).collect();
    let line: String = e.line.chars().take(((local - 1.5) * 26.0).max(0.0) as usize).collect();
    let dot = paint.dot;
    // a clean shot's caption is small, in the bottom left corner; the
    // newsreel's is large, over the lower third
    let (x, y, big, mid) = if e.clean { (w * 0.035, h * 0.875, 1.1, 0.7) } else { (w * 0.07, h * 0.74, 3.0, 1.6) };
    if !e.year.is_empty() {
        paint.dot = dot * big;
        paint.text(x, y - paint.line_height() * 1.15, &e.year, warm);
    }
    paint.dot = dot * mid;
    paint.text(x, y, &title, warm);
    paint.dot = dot;
    paint.text(x, y + paint.line_height() * 2.0, &line, pale);
}

/// A camera: where it is and where it looks, metres, +y up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cam {
    pub eye: [f32; 3],
    pub at: [f32; 3],
}

/// Smooth 0..1 over `t` in a..b.
pub fn ease(a: f32, b: f32, t: f32) -> f32 {
    let x = ((t - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A camera moving from `a` to `b` over the shot (0..=1 of it, eased).
pub fn dolly(a: Cam, b: Cam, k: f32) -> Cam {
    let k = k.clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    let l = |p: [f32; 3], q: [f32; 3]| [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k, p[2] + (q[2] - p[2]) * k];
    Cam { eye: l(a.eye, b.eye), at: l(a.at, b.at) }
}

impl Cam {
    /// Yaw (0 along -z, turning right) and pitch (up), radians: the
    /// convention of engine/view.
    pub fn yaw_pitch(&self) -> (f32, f32) {
        let d = [self.at[0] - self.eye[0], self.at[1] - self.eye[1], self.at[2] - self.eye[2]];
        let flat = (d[0] * d[0] + d[2] * d[2]).sqrt();
        (d[0].atan2(-d[2]), d[1].atan2(flat))
    }
}
