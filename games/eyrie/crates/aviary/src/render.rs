use crate::{plumage::Mesh, range::Range};
use glam::{Mat4, Vec2, Vec3, Vec3Swizzles};
use gpu::{Dynamic, Gpu, Paint, Painter, Surface, depth, post, shadow, wgpu::*};

const SUN_SIZE: u32 = 2048;
const MIRROR: [u32; 2] = [640, 360];

struct Pass {
    pipe: RenderPipeline,
    group: BindGroup,
}
impl Pass {
    fn draw<'a>(&self, mut pass: RenderPass<'_>, streams: impl Iterator<Item = &'a Dynamic>) {
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(0, &self.group, &[]);
        for stream in streams {
            if let Some(buffer) = stream.buffer() {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..(stream.len() / 28) as u32, 0..1);
            }
        }
    }
}

pub struct Canvas {
    gpu: Gpu,
    surface: Surface,
    depth: TextureView,
    color: TextureView,
    globals: Buffer,
    main: Pass,
    sunlight: Pass,
    reflection: Pass,
    sun_depth: TextureView,
    mirror_depth: TextureView,
    mirror: TextureView,
    land: Dynamic,
    moving: Dynamic,
    patches: std::collections::BTreeMap<[i32; 2], Dynamic>,
    fixed_land: bool,
    origin: Option<Vec2>,
    pending: Option<work::Later<Dynamic>>,
    painter: Painter,
}
impl Canvas {
    pub fn new(ctx: &window::Ctx) -> Result<Self, String> {
        let (gpu, surface) = Surface::open(ctx, &gpu::Options::default())?;
        let d = &gpu.device;
        let module = d.create_shader_module(include_wgsl!("light.wgsl"));
        gpu.check()?;
        let globals = post::uniform_buffer(d, "weather", 192);
        let sun_depth = depth::texture(d, [SUN_SIZE; 2], 1, TextureUsages::TEXTURE_BINDING);
        let mirror = gpu::texture(
            d,
            "lake",
            MIRROR,
            1,
            TextureFormat::Rgba8Unorm,
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        );
        let mirror_depth = depth::texture(d, MIRROR, 1, TextureUsages::empty());
        let pipeline = |vs: &'static str,
                        fs: Option<(&str, TextureFormat)>,
                        samples,
                        resources: &[BindingResource<'_>]|
         -> Result<Pass, String> {
            let targets = [fs.map(|(_, format)| format.into())];
            let pipe = d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(vs),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[Some(VertexBufferLayout {
                        array_stride: 28,
                        step_mode: VertexStepMode::Vertex,
                        attributes: &vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32],
                    })],
                },
                primitive: Default::default(),
                depth_stencil: Some(depth::state(
                    true,
                    if fs.is_none() {
                        CompareFunction::Less
                    } else {
                        depth::NEARER
                    },
                )),
                multisample: MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                fragment: fs.map(|(entry, _)| FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            });
            gpu.check()?;
            let group = post::bind(d, vs, &pipe.get_bind_group_layout(0), resources);
            Ok(Pass { pipe, group })
        };
        let light_filter = shadow::sampler(d, "light", CompareFunction::LessEqual);
        let water_filter = post::sampler_linear(d, "wave");
        let bindings = [
            globals.as_entire_binding(),
            BindingResource::TextureView(&sun_depth),
            BindingResource::Sampler(&light_filter),
            BindingResource::TextureView(&mirror),
            BindingResource::Sampler(&water_filter),
        ];
        let sunlight = pipeline("shadow_vertex", None, 1, &[globals.as_entire_binding()])?;
        let reflection = pipeline(
            "mirror_vertex",
            Some(("mirror_fragment", TextureFormat::Rgba8Unorm)),
            1,
            &[globals.as_entire_binding()],
        )?;
        let main = pipeline("vertex", Some(("fragment", surface.format())), 4, &bindings)?;
        let color = gpu::texture(
            d,
            "sky",
            surface.size(),
            4,
            surface.format(),
            TextureUsages::RENDER_ATTACHMENT,
        );
        let depth = depth::texture(d, surface.size(), 4, TextureUsages::empty());
        let painter = Painter::new(d, surface.format());
        Ok(Self {
            gpu,
            surface,
            globals,
            main,
            sunlight,
            reflection,
            sun_depth,
            mirror_depth,
            mirror,
            depth,
            color,
            painter,
            fixed_land: false,
            patches: Default::default(),
            origin: None,
            pending: None,
            land: Dynamic::new("range", BufferUsages::VERTEX),
            moving: Dynamic::new("birds", BufferUsages::VERTEX),
        })
    }
    /// Use a caller-built landscape instead of the moving watershed rings.
    pub fn set_land(&mut self, terrain: &Mesh) {
        self.pending = None;
        self.patches.clear();
        self.land.write(&self.gpu, bytemuck::cast_slice(&terrain.0));
        self.fixed_land = true;
    }
    /// Replace one independently rebuilt section in all three passes.
    pub fn set_patch(&mut self, key: [i32; 2], mesh: &Mesh) {
        if mesh.0.is_empty() {
            self.patches.remove(&key);
            return;
        }
        self.patches
            .entry(key)
            .or_insert_with(|| Dynamic::new("land patch", BufferUsages::VERTEX))
            .write(&self.gpu, bytemuck::cast_slice(&mesh.0));
    }
    pub fn draw(
        &mut self,
        ctx: &mut window::Ctx,
        r: Range,
        view: View,
        mesh: Mesh,
        paint: Paint,
    ) -> Result<(), String> {
        let g = &self.gpu;
        let size = ctx.size();
        if size != self.surface.size() {
            self.surface.resize(g, size)?;
            self.color = gpu::texture(
                &g.device,
                "sky",
                size,
                4,
                self.surface.format(),
                TextureUsages::RENDER_ATTACHMENT,
            );
            self.depth = depth::texture(&g.device, size, 4, TextureUsages::empty());
        }
        let Some(frame) = self.surface.frame(g)? else {
            ctx.retry_later();
            return Ok(());
        };
        let center = (view.bird.xz() / 32.).round() * 32.;
        // Keep drawing the previous rings while a single worker builds and
        // uploads their replacement. Wait only on spawn or a long reset.
        let reset = self.origin.is_none_or(|p| p.distance(center) > 64.);
        if !self.fixed_land && self.origin != Some(center) && (reset || self.pending.is_none()) {
            let gpu = g.clone();
            self.pending = Some(work::Later::new("watershed", move || {
                let mut terrain = Mesh::default();
                terrain.landscape(r, center);
                let mut buffer = Dynamic::new("watershed", BufferUsages::VERTEX);
                buffer.write(&gpu, bytemuck::cast_slice(&terrain.0));
                buffer
            }));
            self.origin = Some(center);
        }
        if let Some(pending) = &mut self.pending {
            let ready = if reset { pending.wait() } else { pending.get() };
            if let Some(buffer) = ready {
                std::mem::swap(&mut self.land, buffer);
                self.pending = None;
            } else if pending.failed() {
                return Err("terrain worker failed".into());
            }
        }
        self.moving.write(g, bytemuck::cast_slice(&mesh.0));
        let [a, b, c, d] = view.clip.to_cols_array_2d();
        let sun = shadow::sun_view(view.bird, view.sun, 490., SUN_SIZE, 1800.);
        let [sx, sy, sz, sw] = sun.view_proj.to_cols_array_2d();
        let data = [
            a,
            b,
            c,
            d,
            view.eye.extend(view.time).to_array(),
            view.bird.extend(view.span).to_array(),
            view.sun.extend(view.phase).to_array(),
            match r.0 % 3 {
                0 => [0.09, 0.49, 0.37, 0.],
                1 => [0.60, 0.31, 0.36, 1.],
                _ => [0.22, 0.40, 0.22, 2.],
            },
            sx,
            sy,
            sz,
            sw,
        ];
        g.queue
            .write_buffer(&self.globals, 0, bytemuck::cast_slice(&data));
        let mut encoder = g.device.create_command_encoder(&Default::default());
        let terrain = || std::iter::once(&self.land).chain(self.patches.values());
        self.sunlight.draw(
            encoder.begin_render_pass(&RenderPassDescriptor {
                depth_stencil_attachment: Some(depth::cleared_to(&self.sun_depth, 1.)),
                ..Default::default()
            }),
            terrain(),
        );
        self.reflection.draw(
            encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(post::color(&self.mirror, Some(Color::TRANSPARENT)))],
                depth_stencil_attachment: Some(depth::cleared(&self.mirror_depth)),
                ..Default::default()
            }),
            terrain(),
        );
        self.main.draw(
            encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    resolve_target: Some(&frame.view),
                    ..post::color(&self.color, Some(Color::BLACK))
                })],
                depth_stencil_attachment: Some(depth::cleared(&self.depth)),
                ..Default::default()
            }),
            terrain().chain([&self.moving]),
        );
        self.painter
            .draw(g, &mut encoder, (&frame.view, size), None, &[&paint]);
        g.queue.submit([encoder.finish()]);
        frame.present(g);
        g.check()?;
        Ok(())
    }
}
pub struct View {
    pub clip: Mat4,
    pub eye: Vec3,
    pub time: f32,
    pub bird: Vec3,
    pub span: f32,
    pub sun: Vec3,
    pub phase: f32,
}
