use crate::{Study, design};
use engine::{
    gfx::{self, Glyph, Gpu, PipeDesc, PostU, Stage, Views},
    layers::{SkyU, Stars},
    shader::Shaders,
};

fn shaders() -> Shaders {
    Shaders::new()
        .with("panel", include_str!("panel.wgsl"))
        .with("petroglyph", include_str!("petroglyph.wgsl"))
        .with("wampum", include_str!("wampum.wgsl"))
        .with("formline", include_str!("formline.wgsl"))
}
pub struct Frame {
    pub stage: Stage,
    pub glyphs: Vec<Glyph>,
    pub post: PostU,
    pub settings: [[f32; 4]; 2],
}
impl gfx::Frame for Frame {
    fn stage(&self) -> &Stage {
        &self.stage
    }
    fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
}
pub struct Panel {
    pipe: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    buf: wgpu::Buffer,
    stars: Option<Stars>,
}
impl Panel {
    pub(super) fn new(gpu: &Gpu, study: Study, name: &str) -> Self {
        let (size, rgba) = design::atlas(study);
        let atlas = gpu.upload(name, size, wgpu::TextureFormat::Rgba8Unorm, &rgba);
        let len = size_of::<[[f32; 4]; 2]>() as u64;
        let buf = gpu.empty(name, wgpu::BufferUsages::UNIFORM, len);
        let vis = wgpu::ShaderStages::FRAGMENT;
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(name),
                entries: &[
                    gfx::uniform_entry(0, vis, false, len),
                    gfx::texture_entry(1, vis, wgpu::TextureViewDimension::D2),
                    gfx::sampler_entry(2, vis, wgpu::SamplerBindingType::Filtering),
                ],
            });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout: &layout,
            entries: &gfx::entries(&[
                buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&atlas.create_view(&Default::default())),
                wgpu::BindingResource::Sampler(&gfx::linear_sampler(gpu, false)),
            ]),
        });
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            ..PipeDesc::scene(
                gpu,
                name,
                &gpu.layout(name, &[&layout]),
                &shaders().module(gpu, name),
                "vs",
                "fs",
            )
        });
        Self {
            pipe,
            group,
            buf,
            stars: (study == Study::Stone).then(|| Stars::new(gpu)),
        }
    }
}
impl gfx::Scene for Panel {
    type Frame = Frame;
    fn prepare(
        &mut self,
        gpu: &Gpu,
        _: &mut wgpu::CommandEncoder,
        _: &Views,
        f: &Frame,
        _: [u32; 2],
    ) {
        gpu.queue
            .write_buffer(&self.buf, 0, bytemuck::bytes_of(&f.settings));
        if let Some(stars) = &self.stars {
            let rot = glam::Mat4::from_rotation_z(0.52)
                * glam::Mat4::from_rotation_y(f.stage.clock.t as f32 * 0.009);
            stars.set(
                gpu,
                &SkyU {
                    to_sky: rot.to_cols_array_2d(),
                    look: [1.2, 0.94, 1.6, 0.7],
                },
            );
        }
    }
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, f: &Frame, _: [u32; 2]) {
        let [[_, _, _, scene], _] = f.settings;
        if scene == 4.
            && let Some(stars) = &self.stars
        {
            stars.draw(pass, views, 0);
        }
        views.bind_frame(pass);
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
#[test]
fn validate_all_panels() {
    engine::shader::validate(&shaders(), &["petroglyph", "wampum", "formline"]).unwrap();
}
