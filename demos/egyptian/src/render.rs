use crate::{Explore, Rite};
use engine::{
    clock::Clock,
    gfx::{self, Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, View, Views},
    hud::Hud,
    layers::{SkyU, Stars},
    music::Levels,
    shader::Shaders,
    world::{Camera, Space},
};
use glam::DVec3;

pub struct Picture {
    stage: Stage,
    post: PostU,
    glyphs: Vec<Glyph>,
    settings: [[f32; 4]; 3],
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
impl Rite {
    fn chapters(self) -> [&'static str; 4] {
        match self {
            Self::Cartouche => [
                "CARTOUCHE   /   THE ROYAL SEAL",
                "ANKH   /   LIFE",
                "DJED   /   STABILITY",
                "KHEPRI   /   THE RISING SUN",
            ],
            Self::Karnak => [
                "KARNAK   /   THE GREAT HYPOSTYLE HALL",
                "THE BUNDLED REEDS",
                "CLERESTORY   /   LIGHT OF AMUN",
                "THE INNER PROCESSION",
            ],
            Self::Duat => [
                "DUAT   /   THE WESTERN HORIZON",
                "THE CAVERNS OF SOKAR",
                "THE SECRET PATH",
                "THE EASTERN HORIZON",
            ],
        }
    }
    fn geometry(self) -> [f32; 4] {
        match self {
            Self::Cartouche => [1.17, 0.45, 0.54, 0.265], // pitch, radius, half-straight, sign scale
            Self::Karnak => [5., 1.32, 15., 21.], // bay, shaft radius, side and nave roof heights
            Self::Duat => [1.21, 1.47, 0.63, 0.36], // portal half-width, lintel, hull half-length, travel
        }
    }
}
pub fn frame(
    rite: Rite,
    clock: Clock,
    size: [u32; 2],
    levels: &Levels,
    e: Option<&Explore>,
) -> Picture {
    let span = rite.span();
    let act = e.map_or(((clock.t / span + 1e-9) as usize).min(3), |x| x.act);
    let local = if e.is_some() {
        clock.t.rem_euclid(span)
    } else {
        (clock.t - span * act as f64).clamp(0., span)
    };
    let u = (local / span) as f32;
    let t = local as f32;
    let energy = levels.iter().copied().fold(0., f32::max).min(1.);
    let mut glyphs = Vec::new();
    let mut hud = Hud::new(&mut glyphs, t, size);
    if t < 5. || e.is_some() {
        let caption = rite.chapters().get(act).copied().unwrap_or_default();
        hud.centred(
            caption,
            hud.h - 72. * hud.unit,
            2.55,
            [
                1.,
                0.7,
                0.32,
                if e.is_some() { 1. } else { (5. - t).min(1.) },
            ],
            0.,
            0.4,
        );
    }
    let fade = if e.is_some() {
        1.
    } else {
        (t.min(span as f32 - t) * 1.7).clamp(0., 1.)
    };
    let view = e.map_or([0., 0., 1., 0.], |x| {
        [x.pan.x, x.pan.y, (-x.stops).exp2(), 1.]
    });
    let camera = Camera::look(
        Space::Globe,
        DVec3::ZERO,
        DVec3::new(f64::from(view[0]), 0.12 + f64::from(view[1]), -1.),
        DVec3::Y,
        55. * f64::from(view[2]),
        0.01,
        None,
    );
    Picture {
        stage: Stage {
            clock,
            views: vec![View::full(camera)],
            ..Stage::default()
        },
        glyphs,
        post: PostU {
            a: [fade, 0., 0.003, 0.],
            b: [clock.t as f32, 0.012, 0.63, 0.],
            ..PostU::default()
        },
        settings: [
            [act as f32, u, clock.t as f32, energy],
            view,
            rite.geometry(),
        ],
    }
}
fn shaders() -> Shaders {
    Shaders::new()
        .with("relief", include_str!("relief.wgsl"))
        .with("cartouche", include_str!("cartouche.wgsl"))
        .with("karnak", include_str!("karnak.wgsl"))
        .with("duat", include_str!("duat.wgsl"))
}
pub struct Temple {
    pipe: wgpu::RenderPipeline,
    settings: wgpu::Buffer,
    group: wgpu::BindGroup,
    stars: Option<Stars>,
}
impl Temple {
    pub fn new(gpu: &Gpu, name: &'static str) -> Result<Self, String> {
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(name),
                entries: &[gfx::uniform_entry(
                    0,
                    wgpu::ShaderStages::FRAGMENT,
                    false,
                    48,
                )],
            });
        let settings = gpu.empty(name, wgpu::BufferUsages::UNIFORM, 48);
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout: &layout,
            entries: &gfx::entries(&[settings.as_entire_binding()]),
        });
        let module = gpu.module(name, &shaders().wgsl(name)?);
        let pl = gpu.layout(name, &[&layout]);
        let mut desc = PipeDesc::scene(gpu, name, &pl, &module, "vs", "fs");
        let stars = (name == "duat").then(|| {
            desc.blend = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
            let s = Stars::new(gpu);
            s.set(
                gpu,
                &SkyU {
                    look: [1.6, 1.5, 0.65, 0.6],
                    ..SkyU::default()
                },
            );
            s
        });
        Ok(Self {
            pipe: gpu.pipeline(desc),
            settings,
            group,
            stars,
        })
    }
}
impl Scene for Temple {
    type Frame = Picture;
    fn prepare(
        &mut self,
        gpu: &Gpu,
        _: &mut wgpu::CommandEncoder,
        _: &Views,
        p: &Picture,
        _: [u32; 2],
    ) {
        gpu.queue
            .write_buffer(&self.settings, 0, bytemuck::cast_slice(&p.settings));
    }
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, _: &Picture, _: [u32; 2]) {
        if let Some(s) = &self.stars {
            s.draw(pass, views, 0);
        }
        views.bind(pass, 0, [0., 1.]);
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..3, 0..1);
        gfx::count_draws(1);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shaders_link_and_validate() {
        engine::shader::validate(&shaders(), &["cartouche", "karnak", "duat"]).unwrap();
    }
    #[test]
    fn signs_fit_inside_the_royal_ring() {
        let [pitch, r, h, s] = Rite::Cartouche.geometry();
        assert!(pitch > 2. * (r + 0.08));
        assert!(h >= 2. * s);
        for center in [-h, 0., h] {
            for corner in [-s, s] {
                let y = (center + corner).abs();
                assert!(s.hypot((y - h).max(0.)) < r - 0.04);
            }
        }
    }
    #[test]
    fn capitals_clear_each_other_and_the_clerestory() {
        let [bay, r, side, nave] = Rite::Karnak.geometry();
        assert!(2. * 1.65 * r < bay);
        assert!(side > 8. * r);
        assert!(nave - side > 3. * r);
    }
    #[test]
    fn barque_passes_all_twelve_gates() {
        let [width, height, hull, travel] = Rite::Duat.geometry();
        let mut hours = std::collections::BTreeSet::new();
        for act in 0..4 {
            for tick in 0..120 {
                let u = tick as f32 / 120.;
                let x = travel * (2. * u - 1.);
                assert!(x.abs() + hull < width - 0.09);
                assert!(height > 0.7);
                hours.insert(act * 3 + (3. * u) as usize);
            }
        }
        assert_eq!(hours.len(), 12);
    }
}
