use crate::futhark::runes;
use engine::{
    gfx::{self, Frame, Glyph, Gpu, LogoPass, LogoU, PipeDesc, PostU, Scene, Stage, Views},
    shader::Shaders,
    world::Camera,
};
use wgpu::{BindingResource::TextureView as Binding, ShaderStages, TextureViewDimension::D2};

pub struct Picture {
    pub stage: Stage,
    pub post: PostU,
    pub glyphs: Vec<Glyph>,
    pub logo: Option<LogoU>,
    pub world: [f32; 4],
    pub style: [f32; 2],
}
impl Frame for Picture {
    fn stage(&self) -> &Stage {
        &self.stage
    }
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
    fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
}
fn shaders() -> Shaders {
    Shaders::new()
        .with_logo("FUTHARK")
        .with(
            "logo_z",
            "fn dot_z(col:i32,row:i32)->f32{return 0.21*sin(f32(col+row));}",
        )
        .with("title", include_str!("shaders/title.wgsl"))
        .with("trace", include_str!("shaders/trace.wgsl"))
        .with("resolve", include_str!("shaders/resolve.wgsl"))
}
#[test]
fn check_shaders() {
    engine::shader::validate(&shaders(), &["title", "trace", "resolve"]).unwrap();
}

struct Surface {
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}
struct Pair {
    size: [u32; 2],
    last: Surface,
    next: Surface,
}
#[derive(PartialEq)]
struct Exposure {
    camera: Camera,
    world: [f32; 4],
    style: [f32; 2],
}
pub struct Tracer {
    trace: wgpu::RenderPipeline,
    resolve: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    row: wgpu::Buffer,
    history: Option<Pair>,
    previous: Option<Exposure>,
    samples: u32,
    logo: LogoPass,
}
impl Tracer {
    pub fn new(gpu: &Gpu) -> Result<Self, String> {
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("stones"),
                entries: &[
                    gfx::uniform_entry(0, ShaderStages::FRAGMENT, false, 32),
                    gfx::storage_entry(1, ShaderStages::FRAGMENT, true),
                    gfx::texture_entry(2, ShaderStages::FRAGMENT, D2),
                ],
            });
        let lo = gpu.layout("stones", &[&layout]);
        let s = shaders();
        let module = |name: &str| s.wgsl(name).map(|src| gpu.module(name, &src));
        let tracer = module("trace")?;
        let mut pipe = PipeDesc::scene(gpu, "paths", &lo, &tracer, "vs", "fs");
        pipe.depth = None;
        pipe.samples = 1;
        Ok(Self {
            trace: gpu.pipeline(pipe),
            resolve: gpu.pipeline(PipeDesc::scene(
                gpu,
                "resolve",
                &lo,
                &module("resolve")?,
                "vs",
                "fs",
            )),
            layout,
            params: gpu.empty("settings", wgpu::BufferUsages::UNIFORM, 32),
            row: gpu.buffer(
                "elder row",
                wgpu::BufferUsages::STORAGE,
                bytemuck::cast_slice(&runes::strokes()),
                0,
            ),
            history: None,
            previous: None,
            samples: 0,
            logo: LogoPass::new(gpu, &module("title")?),
        })
    }
    fn surface(&self, gpu: &Gpu, size: [u32; 2]) -> Surface {
        let tex = gpu.texture(
            "radiance",
            size,
            gfx::HDR,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let view = tex.create_view(&Default::default());
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("history"),
            layout: &self.layout,
            entries: &gfx::entries(&[
                self.params.as_entire_binding(),
                self.row.as_entire_binding(),
                Binding(&view),
            ]),
        });
        Surface { view, group }
    }
}
impl Scene for Tracer {
    type Frame = Picture;
    fn seek(&mut self, _: f64) {
        self.previous = None;
    }
    fn prepare(
        &mut self,
        gpu: &Gpu,
        enc: &mut wgpu::CommandEncoder,
        views: &Views,
        f: &Picture,
        size: [u32; 2],
    ) {
        if self.history.as_ref().is_none_or(|p| p.size != size) {
            self.history = Some(Pair {
                size,
                last: self.surface(gpu, size),
                next: self.surface(gpu, size),
            });
            self.previous = None;
        }
        let Some(h) = &mut self.history else { return };
        let Some(v) = f.stage.views.first() else {
            return;
        };
        let key = Exposure {
            camera: v.camera,
            world: f.world,
            style: f.style,
        };
        // Shots render the same instant twelve times. Count paths, not frames:
        // a seek starts with 16 paths, the next eleven passes add four each.
        let spp = if self.previous.is_none() { 16 } else { 4 };
        if self.previous.as_ref() != Some(&key) {
            self.samples = 0;
        }
        self.previous = Some(key);
        let [mat, bounces] = f.style;
        gpu.queue.write_buffer(
            &self.params,
            0,
            bytemuck::cast_slice(&[f.world, [mat, bounces, self.samples as f32, spp as f32]]),
        );
        self.samples = self.samples.wrapping_add(spp);
        self.logo.prepare(gpu, f.logo.as_ref());
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("paths"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &h.next.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        views.bind(&mut pass, 0, [0., 1.]);
        pass.set_pipeline(&self.trace);
        pass.set_bind_group(1, &h.last.group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        std::mem::swap(&mut h.last, &mut h.next);
    }
    fn draw(&self, p: &mut wgpu::RenderPass<'_>, views: &Views, f: &Picture, _: [u32; 2]) {
        if let Some(h) = &self.history {
            views.bind_frame(p);
            p.set_pipeline(&self.resolve);
            p.set_bind_group(1, &h.last.group, &[]);
            p.draw(0..3, 0..1);
            self.logo.draw(p, f.logo.is_some());
        }
    }
}

#[test]
#[ignore = "requires Vulkan"]
fn explore_accumulates_only_while_still() {
    use crate::futhark::{Futhark, timeline::Explore};
    use engine::{Demo, Explore as _, clock::Clock};
    let gpu = Gpu::open_headless("futhark").unwrap();
    let mut demo = Futhark::load().unwrap();
    let mut tracer = demo.scene(&gpu).unwrap();
    let size = [256, 160];
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let out = gpu.texture(
        "explore",
        size,
        format,
        1,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let view = out.create_view(&Default::default());
    let mut renderer = gfx::Renderer::new(&gpu, format, Futhark::LOOK);
    let mut explore = Explore::new(0.);
    let mut draw = |e: &mut Explore| {
        let clock = Clock::default();
        let mut frame = demo.explore(e, clock, clock, size, &engine::music::Levels::default());
        renderer.render(&mut tracer, &mut frame, size, &view);
        tracer.samples
    };
    let first = draw(&mut explore);
    let still = draw(&mut explore);
    assert!(still > first);
    explore.drag(42., 10., 160.);
    let reset = draw(&mut explore);
    assert!(reset < still);
    explore.wheel(1.);
    assert_eq!(draw(&mut explore), reset);
    for key in ["g", "m", "m", "m", "m", "b", "b", "2", "3", "4", "5", "1"] {
        explore.key(key, 0.);
        assert_eq!(draw(&mut explore), reset, "{key}");
        assert!(draw(&mut explore) > reset);
    }
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
}
