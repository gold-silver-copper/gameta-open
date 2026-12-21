use crate::{Game, scene::Mesh};
use glam::{Vec3, vec3};
use gpu::{
    Gpu, Surface, depth,
    wgpu::{self as w, util::DeviceExt},
};
const SOURCE: &str = include_str!("rain.wgsl");
const SIZE: u32 = 2048;
pub struct Draw {
    gpu: Gpu,
    surface: Surface,
    depth: w::TextureView,
    shadow: w::TextureView,
    frame: w::Buffer,
    passes: [(w::RenderPipeline, w::BindGroup); 2],
    land: w::Buffer,
    count: u32,
    hud: gpu::Painter,
}
fn upload(gpu: &Gpu, mesh: &Mesh) -> w::Buffer {
    gpu.device
        .create_buffer_init(&w::util::BufferInitDescriptor {
            label: Some("estate"),
            contents: bytemuck::cast_slice(&mesh.0),
            usage: w::BufferUsages::VERTEX,
        })
}
impl Draw {
    pub fn new(ctx: &window::Ctx) -> Result<Self, String> {
        let (gpu, surface) = Surface::open(ctx, &Default::default())?;
        let dev = &gpu.device;
        let depth = depth::texture(dev, surface.size(), 1, w::TextureUsages::empty());
        let shadow = depth::texture(dev, [SIZE; 2], 1, w::TextureUsages::TEXTURE_BINDING);
        let sampler = gpu::shadow::sampler(dev, "sun", w::CompareFunction::LessEqual);
        let module = gpu::wgsl::module(dev, "rain", &[SOURCE]);
        let frame = dev.create_buffer(&w::BufferDescriptor {
            label: None,
            size: 208,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let targets = [Some(w::ColorTargetState {
            format: surface.format(),
            blend: Some(w::BlendState::ALPHA_BLENDING),
            write_mask: w::ColorWrites::ALL,
        })];
        let passes = [true, false].map(|sun| {
            let pipe = dev.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: None,
                layout: None,
                vertex: w::VertexState {
                    module: &module,
                    entry_point: Some(if sun { "shadow" } else { "main" }),
                    compilation_options: Default::default(),
                    buffers: &[Some(w::VertexBufferLayout {
                        array_stride: 16,
                        step_mode: w::VertexStepMode::Vertex,
                        attributes: &w::vertex_attr_array![0=>Float32x4],
                    })],
                },
                primitive: Default::default(),
                depth_stencil: Some(depth::state(
                    true,
                    if sun {
                        w::CompareFunction::Less
                    } else {
                        depth::NEARER
                    },
                )),
                multisample: Default::default(),
                fragment: if sun {
                    None
                } else {
                    Some(w::FragmentState {
                        module: &module,
                        entry_point: Some("paint"),
                        compilation_options: Default::default(),
                        targets: &targets,
                    })
                },
                multiview_mask: None,
                cache: None,
            });
            let mut entries = vec![w::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            }];
            if !sun {
                entries.extend([
                    w::BindGroupEntry {
                        binding: 1,
                        resource: w::BindingResource::TextureView(&shadow),
                    },
                    w::BindGroupEntry {
                        binding: 2,
                        resource: w::BindingResource::Sampler(&sampler),
                    },
                ]);
            }
            let group = dev.create_bind_group(&w::BindGroupDescriptor {
                label: None,
                layout: &pipe.get_bind_group_layout(0),
                entries: &entries,
            });
            (pipe, group)
        });
        let terrain = Mesh::land();
        let land = upload(&gpu, &terrain);
        let count = terrain.0.len() as u32;
        let hud = gpu::Painter::new(dev, surface.format());
        gpu.check()?;
        Ok(Self {
            gpu,
            surface,
            depth,
            shadow,
            frame,
            passes,
            land,
            count,
            hud,
        })
    }
    pub fn draw(&mut self, ctx: &mut window::Ctx, g: &Game) -> Result<(), String> {
        let gpu = &self.gpu;
        if self.surface.size() != ctx.size() {
            self.surface.resize(gpu, ctx.size())?;
            self.depth = depth::texture(&gpu.device, ctx.size(), 1, w::TextureUsages::empty());
        }
        let Some(image) = self.surface.frame(gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        let [width, height] = self.surface.size().map(|x| x as f32);
        let mut mesh = g.mesh();
        let opaque = mesh.0.len() as u32;
        mesh.glass(&g.house);
        let objects = upload(gpu, &mesh);
        let eye = g.eye;
        let sun = vec3(-0.62, 0.69, 0.36).normalize();
        let light = gpu::shadow::sun_view(Vec3::ZERO, sun, 24., SIZE, 60.);
        let proj = depth::projection(1.24, width / height, 0.045) * eye.view();
        let mut data = Vec::from(proj.to_cols_array_2d());
        data.extend(light.view_proj.to_cols_array_2d());
        data.extend([
            eye.pos.extend(g.time).to_array(),
            sun.extend(g.day()).to_array(),
            [
                g.rain(),
                g.lamps as u8 as f32,
                g.sheltered() as u8 as f32,
                if self.surface.format().is_srgb() {
                    2.2
                } else {
                    1.
                },
            ],
            eye.forward().extend(g.torch as u8 as f32).to_array(),
            match g.signal {
                crate::Signal::Workshop => crate::BENCH,
                crate::Signal::Carried => eye.pos,
                crate::Signal::Lit => crate::BEACON,
            }
            .extend(1.)
            .to_array(),
        ]);
        gpu.queue
            .write_buffer(&self.frame, 0, bytemuck::cast_slice(&data));
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        for (i, (pipeline, group)) in self.passes.iter().enumerate() {
            let sun = i == 0;
            let colors = [Some(gpu::post::color(&image.view, Some(w::Color::BLACK)))];
            let mut pass = enc.begin_render_pass(&w::RenderPassDescriptor {
                color_attachments: if sun { &[] } else { &colors },
                depth_stencil_attachment: Some(if sun {
                    depth::cleared_to(&self.shadow, 1.)
                } else {
                    depth::cleared(&self.depth)
                }),
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            for (b, n) in [
                (&self.land, self.count),
                (&objects, if sun { opaque } else { mesh.0.len() as u32 }),
            ] {
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..n, 0..1);
            }
        }
        let mut paint = gpu::Paint::new(gpu::Rect::new(0., 0., width, height), 1.5);
        let white = gpu::rgb(0xffe5ae);
        paint.rect(
            gpu::Rect::new(width * 0.5 - 1., height * 0.5 - 1., 2., 2.),
            white,
        );
        let hint = g.hint();
        if !hint.is_empty() {
            paint.rect(
                gpu::Rect::new(12., height - 40., paint.text_width(&hint) + 16., 26.),
                gpu::rgb(0x131a22).with_alpha(0.76),
            );
            paint.text(20., height - 34., &hint, white);
        }
        self.hud.draw(
            gpu,
            &mut enc,
            (&image.view, self.surface.size()),
            None,
            &[&paint],
        );
        gpu.queue.submit([enc.finish()]);
        image.present(gpu);
        gpu.check()?;
        Ok(())
    }
}
#[test]
fn shader() {
    gpu::wgsl::check(&gpu::wgsl::join(&[SOURCE])).unwrap();
}
