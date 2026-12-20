use crate::{Explore, music::Piece};
use bytemuck::{Pod, Zeroable};
use engine::{
    clock::Clock,
    gfx::{Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, View, Views, entries, uniform_entry},
    layers::{SkyU, Stars},
    music::Levels,
    shader::Shaders,
    world::{Camera, Space},
};
use glam::{DVec3, Vec2};

const WORDS: [&str; 5] = ["ROMA", "VITA", "PAX", "AMOR", "AETERNA"];
const CHISEL: f32 = 1.35;
const CELLS: f32 = 180.;
const TWISTS: f32 = 12.;
const RINGS: f32 = 5.;
const BAYS: f32 = 28.;
const SPRING: f32 = 1.32;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Settings {
    time: [f32; 4],
    lens: [f32; 4],
    design: [f32; 4],
    letters: [[u32; 4]; 2],
}

pub struct Picture {
    stage: Stage,
    post: PostU,
    settings: Settings,
}
impl Frame for Picture {
    fn stage(&self) -> &Stage {
        &self.stage
    }
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
    fn glyphs(&self) -> &[Glyph] {
        &[]
    }
}

pub fn picture(
    piece: Piece,
    clock: Clock,
    [w, h]: [u32; 2],
    levels: &Levels,
    e: Option<&Explore>,
) -> Picture {
    let phase = (clock.t / piece.span()).clamp(0., 5.) as f32;
    let (scene, u, drag, zoom) = e.map_or_else(
        || {
            let scene = (phase as u8).min(4);
            (scene, phase - f32::from(scene), Vec2::ZERO, 1.)
        },
        |v| (v.scene, 0.86, v.drag, v.zoom),
    );
    let fade = if e.is_some() {
        1.
    } else {
        (u.min(1. - u) * 45.).clamp(0., 1.)
    };
    let power = levels.iter().copied().fold(0., f32::max);
    let mut letters = [[0; 4]; 2];
    let design = match piece {
        Piece::Lapidaria => {
            let word = WORDS.get(usize::from(scene)).copied().unwrap_or_default();
            for (out, c) in letters.iter_mut().flatten().zip(word.bytes()) {
                *out = u32::from(c);
            }
            [word.len() as f32, CHISEL, 0., 0.]
        }
        Piece::Tessera => [CELLS, TWISTS, 0., 0.],
        Piece::Oculus => [RINGS, BAYS, SPRING, 0.],
    };
    // Eye height in radii, altitude, azimuth, field of view. The sky and
    // the architecture use the very same inverse view projection.
    let (height, alt, az, fov) = match scene {
        0 => (-0.84, 1.52 - 0.27 * u, 0.4 * u, 98.),
        1 => (-0.35 + 0.42 * u, 0.54 + 0.27 * u, 1.5 * u, 48.),
        2 => (-0.7, 0.11 + 0.23 * u, 1.7 + 2.3 * u, 67.),
        3 => (-0.78, 0.61 + 0.5 * u, 3.6 + 1.6 * u, 96.),
        _ => (
            -0.25 + 0.6 * u,
            1.29 + 0.28 * u,
            5.2 + 0.8 * u,
            76. - 36. * u,
        ),
    };
    let yaw = f64::from(az + drag.x);
    let tilt = f64::from((alt + drag.y).clamp(-0.92, std::f32::consts::FRAC_PI_2 - 0.0001));
    let eye = DVec3::Y * f64::from(height);
    let aim = DVec3::new(yaw.sin() * tilt.cos(), tilt.sin(), yaw.cos() * tilt.cos());
    let camera = Camera::look(
        Space::Globe,
        eye,
        eye + aim,
        DVec3::Y,
        f64::from((fov * zoom).clamp(14., 120.)),
        0.01,
        None,
    );
    Picture {
        stage: Stage {
            clock,
            views: vec![View::full(camera)],
            ..Stage::default()
        },
        post: PostU {
            a: [fade, 0., 0.01, 0.],
            b: [clock.t as f32, 0.011, 0.68, 0.],
            c: [0.; 4],
            d: [0.; 4],
        },
        settings: Settings {
            time: [f32::from(scene), u, clock.t as f32, power],
            lens: [drag.x, drag.y, zoom, w as f32 / h.max(1) as f32],
            design,
            letters,
        },
    }
}
fn shaders() -> Shaders {
    Shaders::new()
        .with("stone", include_str!("stone.wgsl"))
        .with("lapidaria", include_str!("lapidaria.wgsl"))
        .with("tessera", include_str!("tessera.wgsl"))
        .with("oculus", include_str!("oculus.wgsl"))
}
pub struct Workshop {
    pipe: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    buf: wgpu::Buffer,
    stars: Option<Stars>,
}
impl Workshop {
    pub fn new(gpu: &Gpu, name: &'static str) -> Self {
        let len = size_of::<Settings>() as u64;
        let buf = gpu.empty(name, wgpu::BufferUsages::UNIFORM, len);
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(name),
                entries: &[uniform_entry(0, wgpu::ShaderStages::FRAGMENT, false, len)],
            });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout: &layout,
            entries: &entries(&[buf.as_entire_binding()]),
        });
        let stars = (name == "oculus").then(|| Stars::new(gpu));
        let pipe = gpu.pipeline(PipeDesc {
            // Keep the star layer visible through the aperture at dusk.
            blend: stars
                .as_ref()
                .map(|_| wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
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
            stars,
        }
    }
}
impl Scene for Workshop {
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
            .write_buffer(&self.buf, 0, bytemuck::bytes_of(&f.settings));
        if let Some(stars) = &self.stars {
            stars.set(
                gpu,
                &SkyU {
                    look: [2., 1., 1., 0.6],
                    ..SkyU::default()
                },
            );
        }
    }
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, _: &Picture, _: [u32; 2]) {
        views.bind(pass, 0, [0., 1.]);
        if let Some(stars) = &self.stars {
            stars.draw_bound(pass);
        }
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn link_lapidaria() {
        engine::shader::validate(&shaders(), &["lapidaria"]).unwrap();
    }
    #[test]
    fn link_tessera() {
        engine::shader::validate(&shaders(), &["tessera"]).unwrap();
    }
    #[test]
    fn link_oculus() {
        engine::shader::validate(&shaders(), &["oculus"]).unwrap();
    }
    #[test]
    fn explore_selects_each_work_and_preserves_mouse_controls() {
        use engine::Explore as _;
        let mut controls = Explore::new(0.);
        for i in 1..=5 {
            controls.key(&i.to_string(), 0.);
            controls.drag(160., -40., 400.);
            controls.wheel(1.);
            for work in [Piece::Lapidaria, Piece::Tessera, Piece::Oculus] {
                let frame = picture(
                    work,
                    Clock::default(),
                    [640, 400],
                    &Levels::default(),
                    Some(&controls),
                );
                let [x, y, zoom, _] = frame.settings.lens;
                assert!(x < 0. && y < 0. && zoom < 1.);
                assert_eq!(frame.settings.time[0], (i - 1) as f32);
                assert!(frame.stage.views[0].camera.view_proj(1.6).is_finite());
            }
        }
    }
    #[test]
    fn inscription_and_v_section() {
        for (i, word) in WORDS.into_iter().enumerate() {
            let t = (i as f64 + 0.5) * Piece::Lapidaria.span();
            let frame = picture(
                Piece::Lapidaria,
                Clock {
                    t,
                    ..Clock::default()
                },
                [640, 400],
                &Levels::default(),
                None,
            );
            let codes = frame
                .settings
                .letters
                .into_iter()
                .flatten()
                .take(frame.settings.design[0] as usize);
            assert!(codes.eq(word.bytes().map(u32::from)));
            assert!(!word.is_empty() && word.len() <= 8);
            assert!(word.chars().all(|c| "AEIMNOPRTVX".contains(c)));
        }
        for width in [0.018f32, 0.042, 0.065] {
            let depth = |x: f32| CHISEL * (width - x.abs()).max(0.);
            assert!(depth(0.) > 0.);
            assert_eq!(depth(width), 0.);
            assert_eq!(depth(-width / 2.), depth(0.) / 2.);
        }
    }
    #[test]
    fn braid_closes_on_tile_boundaries() {
        let period = CELLS / TWISTS;
        assert!(period >= 12. && period.fract() == 0.);
        for side in 0..4 {
            let phase = std::f32::consts::TAU * side as f32 * CELLS / period;
            assert!(phase.sin().abs() < 0.0001 && phase.cos() > 0.999);
        }
    }
    #[test]
    fn diminishing_coffers() {
        let mut last = f32::INFINITY;
        let mut count = 0;
        for r in 0..RINGS as usize {
            let latitude = SPRING * (r as f32 + 0.5) / RINGS;
            let width = std::f32::consts::TAU * latitude.cos() / BAYS;
            assert!(width > 0. && width < last);
            last = width;
            count += BAYS as usize;
        }
        assert_eq!(count, 140);
        assert_eq!(BAYS, 28.);
    }
}
