use super::Music;
use engine::{
    gfx::{self, Frame, Gpu, PipeDesc, PostU, Scene, Stage, Views},
    shader::Shaders,
};
use wgpu::{BindingResource, ShaderStages, TextureFormat};

pub struct Picture {
    pub stage: Stage,
    pub post: PostU,
    pub params: [[f32; 4]; 3],
}
impl Frame for Picture {
    fn stage(&self) -> &Stage {
        &self.stage
    }
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
    fn glyphs(&self) -> &[gfx::Glyph] {
        &[]
    }
}

fn sheets(work: &Music) -> Result<engine::data::Image, String> {
    let bytes: &[u8] = match work {
        Music::Ink => include_bytes!("ink.png"),
        Music::Bronze => include_bytes!("bronze.png"),
        Music::Timber => include_bytes!("timber.png"),
    };
    let (image, channels) = engine::data::png(bytes)?;
    if channels != 4 || image.size != [1600, 6000] {
        return Err("expected six 1600x1000 RGBA planes".into());
    }
    Ok(image)
}
fn shaders(work: &Music) -> Shaders {
    let body = match work {
        Music::Ink => include_str!("ink.wgsl"),
        Music::Bronze => include_str!("bronze.wgsl"),
        Music::Timber => include_str!("timber.wgsl"),
    };
    Shaders::new().with("scroll", format!("{}\n{body}", include_str!("scroll.wgsl")))
}

pub struct Scroll {
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    params: wgpu::Buffer,
}
impl Scroll {
    pub fn new(gpu: &Gpu, work: &Music) -> Result<Self, String> {
        let image = sheets(work)?;
        let tex = gpu.upload_layers(
            "plates",
            [1600, 1000],
            6,
            TextureFormat::Rgba8UnormSrgb,
            &image.pixels,
        );
        let view = tex.create_view(&Default::default());
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let params = gpu.empty("scroll", wgpu::BufferUsages::UNIFORM, 48);
        let f = ShaderStages::FRAGMENT;
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("plates"),
                entries: &[
                    gfx::uniform_entry(0, f, false, 48),
                    gfx::texture_entry(1, f, wgpu::TextureViewDimension::D2Array),
                    gfx::sampler_entry(2, f, wgpu::SamplerBindingType::Filtering),
                ],
            });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scroll"),
            layout: &layout,
            entries: &gfx::entries(&[
                params.as_entire_binding(),
                BindingResource::TextureView(&view),
                BindingResource::Sampler(&sampler),
            ]),
        });
        let module = gpu.module("scroll", &shaders(work).wgsl("scroll")?);
        let pipeline = gpu.pipeline(PipeDesc::scene(
            gpu,
            "scroll",
            &gpu.layout("plates", &[&layout]),
            &module,
            "vs",
            "fs",
        ));
        Ok(Self {
            pipeline,
            group,
            params,
        })
    }
}
impl Scene for Scroll {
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
            .write_buffer(&self.params, 0, bytemuck::cast_slice(&f.params));
    }
    fn draw(&self, p: &mut wgpu::RenderPass<'_>, views: &Views, _: &Picture, _: [u32; 2]) {
        views.bind_frame(p);
        p.set_pipeline(&self.pipeline);
        p.set_bind_group(1, &self.group, &[]);
        p.draw(0..3, 0..1);
    }
}

#[test]
fn validate_every_composition() {
    for work in [Music::Ink, Music::Bronze, Music::Timber] {
        engine::shader::validate(&shaders(&work), &["scroll"]).unwrap();
    }
}
#[test]
fn registration() {
    // Measure the alpha support of each physical plate. The stamp has an
    // untouched margin; the bracket courses must overlap their neighbours.
    for work in [Music::Ink, Music::Bronze, Music::Timber] {
        let img = sheets(&work).unwrap();
        let mut base = 1000;
        let (plates, rest) = img.pixels.as_chunks::<{ 1600 * 1000 * 4 }>();
        assert!(rest.is_empty());
        for (i, plate) in plates.iter().enumerate() {
            let mut low = 1000;
            let mut high = 0;
            for (n, a) in plate.iter().skip(3).step_by(4).enumerate() {
                if *a < 128 {
                    continue;
                }
                let (x, y) = (n % 1600, n / 1600);
                low = low.min(y);
                high = high.max(y);
                if matches!(work, Music::Ink) && i == 5 {
                    assert!((1..1599).contains(&x) && (1..999).contains(&y));
                }
            }
            assert!(low < high);
            if matches!(work, Music::Timber) && (1..=4).contains(&i) {
                if i > 1 {
                    assert!(low < base && high >= base);
                }
                base = low;
            }
        }
    }
}
