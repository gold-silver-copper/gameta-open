use crate::Panel;
use engine::{
    gfx::{self, Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, Views},
    layers::{SkyU, Stars},
    shader::Shaders,
};
use std::io::Cursor;

fn shaders() -> Shaders {
    Shaders::new().with("relief", include_str!("relief.wgsl"))
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Lighting {
    pub lens: [f32; 4],
    pub cue: [f32; 4],
    pub paths: [[f32; 4]; 36],
}

pub struct Picture {
    pub stage: Stage,
    pub post: PostU,
    pub glyphs: Vec<Glyph>,
    pub lighting: Lighting,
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

fn decode(panel: Panel) -> Result<Vec<u8>, String> {
    let bytes: &[u8] = match panel {
        Panel::Law => include_bytes!("../relief/stele.png"),
        Panel::Way => include_bytes!("../relief/ishtar.png"),
        Panel::Sky => include_bytes!("../relief/mulapin.png"),
    };
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(|e| e.to_string())?;
    let info = reader.info();
    if (info.width, info.height, info.color_type, info.bit_depth)
        != (2400, 1500, png::ColorType::Rgba, png::BitDepth::Eight)
    {
        return Err("invalid relief dimensions or format".into());
    }
    let mut pixels = vec![0; 2400 * 1500 * 4];
    reader.next_frame(&mut pixels).map_err(|e| e.to_string())?;
    Ok(pixels)
}

pub struct Gallery {
    pipe: wgpu::RenderPipeline,
    sky: Option<(Stars, wgpu::RenderPipeline)>,
    group: wgpu::BindGroup,
    buf: wgpu::Buffer,
}
impl Gallery {
    pub(super) fn new(gpu: &Gpu, panel: Panel) -> Result<Self, String> {
        let tex = gpu.upload(
            "relief",
            [2400, 1500],
            wgpu::TextureFormat::Rgba8Unorm,
            &decode(panel)?,
        );
        let view = tex.create_view(&Default::default());
        let sampler = gfx::linear_sampler(gpu, false);
        let size = size_of::<Lighting>() as u64;
        let buf = gpu.empty("light", wgpu::BufferUsages::UNIFORM, size);
        let fs = wgpu::ShaderStages::FRAGMENT;
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("relief"),
                entries: &[
                    gfx::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, false, size),
                    gfx::texture_entry(1, fs, wgpu::TextureViewDimension::D2),
                    gfx::sampler_entry(2, fs, wgpu::SamplerBindingType::Filtering),
                ],
            });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("relief"),
            layout: &layout,
            entries: &gfx::entries(&[
                buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&view),
                wgpu::BindingResource::Sampler(&sampler),
            ]),
        });
        let pl = gpu.layout("relief", &[&layout]);
        let shader = shaders().module(gpu, "relief");
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ..PipeDesc::scene(gpu, "relief", &pl, &shader, "vs_panel", "fs_panel")
        });
        let sky = matches!(panel, Panel::Sky).then(|| {
            (
                Stars::new(gpu),
                gpu.pipeline(PipeDesc {
                    blend: gfx::additive(),
                    ..PipeDesc::scene(gpu, "rising", &pl, &shader, "vs_star", "fs_star")
                }),
            )
        });
        Ok(Self {
            pipe,
            sky,
            group,
            buf,
        })
    }
}
impl Scene for Gallery {
    type Frame = Picture;
    fn prepare(
        &mut self,
        gpu: &Gpu,
        _: &mut wgpu::CommandEncoder,
        _: &Views,
        f: &Picture,
        _: [u32; 2],
    ) {
        gpu.queue
            .write_buffer(&self.buf, 0, bytemuck::bytes_of(&f.lighting));
        if let Some((stars, _)) = &self.sky {
            stars.set(
                gpu,
                &SkyU {
                    look: [0.85, 1., 0.74, 1.],
                    ..SkyU::default()
                },
            );
        }
    }
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, _: &Picture, _: [u32; 2]) {
        if let Some((stars, _)) = &self.sky {
            stars.draw(pass, views, 0);
        }
        views.bind(pass, 0, [0., 1.]);
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..3, 0..1);
        if let Some((_, rising)) = &self.sky {
            pass.set_pipeline(rising);
            pass.draw(0..6, 0..36);
        }
    }
}
#[test]
fn validate_all_entry_points() {
    engine::shader::validate(&shaders(), &["relief"]).unwrap();
}
#[test]
fn relief_has_void_incisions_and_ridges() {
    for panel in [Panel::Law, Panel::Way, Panel::Sky] {
        let pixels = decode(panel).unwrap();
        for range in [0..1, 20..90, 95..150, 155..240] {
            assert!(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| range.contains(&p[3]))
                    .count()
                    > 1000
            );
        }
    }
}
