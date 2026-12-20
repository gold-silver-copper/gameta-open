use crate::{Lens, Work, music, relief};
use engine::{
    clock::Clock,
    gfx::{self, Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, View, Views},
    hud::Hud,
    layers::{SkyU, Stars},
    music::Levels,
    shader::Shaders,
    world::{Camera, Space},
};
use glam::{DVec3, Vec2};

pub struct Picture {
    stage: Stage,
    post: PostU,
    letters: Vec<Glyph>,
    params: [[f32; 4]; 3],
}
impl Frame for Picture {
    fn stage(&self) -> &Stage {
        &self.stage
    }
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
    fn glyphs(&self) -> &[Glyph] {
        &self.letters
    }
}
impl Work {
    fn titles(self) -> [&'static str; 4] {
        match self {
            Self::Tablet => [
                "CUNEIFORM    /    DINGIR  -  AN",
                "KI    /    LUGAL",
                "23    59    1:01",
                "THE KILN",
            ],
            Self::Temple => [
                "ZIGGURAT    /    UR",
                "THE THREE ASCENTS",
                "THE LAPIS GATE",
                "NANNA    /    THE MOON",
            ],
            Self::Seal => [
                "URUK SEAL    /    LAPIS",
                "INANNA    /    EIGHT RAYS",
                "SHAMASH    /    THE DISC",
                "THE CEDAR GROVE",
            ],
        }
    }
}
pub(super) fn picture(
    work: Work,
    clock: Clock,
    [w, h]: [u32; 2],
    levels: &Levels,
    lens: Option<&Lens>,
) -> Picture {
    let t = clock.t as f32;
    let bar = lens.map_or(clock.bar as f32, |e| {
        ((t + e.offset) * music::BPM / 240.).rem_euclid(music::BARS as f32)
    });
    let act = (bar / 12.).min(3.) as usize;
    let local = bar % 12.;
    let mut letters = Vec::new();
    let mut hud = Hud::new(&mut letters, t, [w, h]);
    if let Some(title) = work.titles().get(act) {
        hud.centred(
            title,
            hud.unit * 982.,
            4.6,
            [1., 0.68, 0.32, (3. - local).clamp(0., 1.)],
            t - local * 240. / music::BPM,
            0.19,
        );
    }
    let (pan, zoom) = lens.map_or((Vec2::ZERO, 1.), |e| (e.pan, e.zoom));
    let fade = if lens.is_some() {
        1.
    } else {
        bar.min(48. - bar).clamp(0., 1.)
    };
    let mut stage = Stage {
        clock,
        ..Stage::default()
    };
    if matches!(work, Work::Temple) {
        stage.views.push(View::full(Camera::look(
            Space::Globe,
            DVec3::ZERO,
            DVec3::new(f64::from(t) * 0.001, 0.26, -1.),
            DVec3::Y,
            64.,
            0.01,
            None,
        )));
    }
    let energy = levels.iter().copied().sum::<f32>().min(1.);
    Picture {
        stage,
        letters,
        params: [
            [pan.x, pan.y, zoom, bar],
            relief::roll(bar),
            [energy, clock.pulse, t, local],
        ],
        post: PostU {
            a: [fade, 0., 0.012, 0.],
            b: [t, 0.2, 0.52, 0.],
            c: [1. / w as f32, 1. / h as f32, 0., 0.],
            d: [0.; 4],
        },
    }
}
fn shaders() -> Shaders {
    Shaders::new()
        .with(
            "tablet",
            concat!(include_str!("common.wgsl"), include_str!("tablet.wgsl")),
        )
        .with(
            "temple",
            concat!(include_str!("common.wgsl"), include_str!("temple.wgsl")),
        )
        .with(
            "seal",
            concat!(include_str!("common.wgsl"), include_str!("seal.wgsl")),
        )
}
pub struct Renderer {
    pipe: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    buf: wgpu::Buffer,
    stars: Option<Stars>,
    wedges: usize,
}
impl Renderer {
    pub(super) fn new(gpu: &Gpu, work: Work) -> Result<Self, String> {
        let (name, geometry) = match work {
            Work::Tablet => ("tablet", relief::tablet()),
            Work::Temple => ("temple", relief::TIERS.to_vec()),
            Work::Seal => ("seal", vec![[0.; 4]]),
        };
        let src = shaders().wgsl(name)?;
        let module = gpu.module(name, &src);
        let buf = gpu.empty(name, wgpu::BufferUsages::UNIFORM, 48);
        let data = gpu.buffer(
            name,
            wgpu::BufferUsages::STORAGE,
            bytemuck::cast_slice(&geometry),
            0,
        );
        let frag = wgpu::ShaderStages::FRAGMENT;
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(name),
                entries: &[
                    gfx::uniform_entry(0, frag, false, 48),
                    gfx::storage_entry(1, frag, true),
                ],
            });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout: &layout,
            entries: &gfx::entries(&[buf.as_entire_binding(), data.as_entire_binding()]),
        });
        let pl = gpu.layout(name, &[&layout]);
        let mut desc = PipeDesc::scene(gpu, name, &pl, &module, "vs", "fs");
        desc.blend = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        Ok(Self {
            pipe: gpu.pipeline(desc),
            group,
            buf,
            wedges: if matches!(work, Work::Tablet) {
                geometry.len()
            } else {
                0
            },
            stars: matches!(work, Work::Temple).then(|| Stars::new(gpu)),
        })
    }
}
impl Scene for Renderer {
    type Frame = Picture;
    fn prepare(
        &mut self,
        gpu: &Gpu,
        _: &mut wgpu::CommandEncoder,
        _: &Views,
        f: &Picture,
        _: [u32; 2],
    ) {
        let [lens, roll, mut light] = f.params;
        if self.wedges > 0 {
            light[3] = relief::written(lens[3], self.wedges);
        }
        gpu.queue
            .write_buffer(&self.buf, 0, bytemuck::bytes_of(&[lens, roll, light]));
        if let Some(s) = &self.stars {
            s.set(
                gpu,
                &SkyU {
                    look: [1.65, 1.3, 0.48, 0.84],
                    ..SkyU::default()
                },
            );
        }
    }
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, _: &Picture, _: [u32; 2]) {
        if let Some(s) = &self.stars {
            s.draw(pass, views, 0);
        }
        views.bind_frame(pass);
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
#[test]
fn validate_all_shaders() {
    engine::shader::validate(&shaders(), &["tablet", "temple", "seal"]).unwrap();
}

#[test]
fn explore_moves_the_camera_and_selects_each_act() {
    use engine::Explore;
    let mut lens = Lens::new(70.);
    lens.wheel(2.);
    lens.drag(40., -10., 400.);
    let clock = Clock {
        t: 70.,
        ..Clock::default()
    };
    for (i, key) in ["1", "2", "3", "4"].iter().enumerate() {
        lens.key(key, 70.);
        let pic = picture(
            Work::Seal,
            clock,
            [640, 400],
            &Levels::default(),
            Some(&lens),
        );
        let [x, y, zoom, bar] = pic.params[0];
        assert!(x < 0. && y < 0. && zoom > 1.);
        assert!((bar - 12. * i as f32).abs() < 1e-4);
    }
}
