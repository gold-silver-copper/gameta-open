use bytemuck::{Pod, Zeroable};
use engine::{
    clock::Clock,
    gfx::{self, Frame, Gpu, PipeDesc, PostU, Scene, Stage, View, Views},
    layers::{SkyU, Stars},
    music::{Levels, Score},
    shader::Shaders,
    world::{Camera, Space},
};
use glam::{DQuat, DVec3, Vec2};

#[derive(Clone, Copy)]
pub enum Study {
    Knotwork,
    Ogham,
    Newgrange,
}

pub struct Visitor {
    chapter: usize,
    turn: Vec2,
    zoom: f64,
}
impl engine::Explore for Visitor {
    fn new(_: f32) -> Self {
        Self {
            chapter: 0,
            turn: Vec2::ZERO,
            zoom: 1.,
        }
    }
    fn key(&mut self, k: &str, t: f32) {
        if let Ok(i @ 1..=4) = k.parse::<usize>() {
            *self = Self {
                chapter: i - 1,
                ..Self::new(t)
            };
        }
    }
    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        self.turn += Vec2::new(dx, dy) / h.max(1.);
        self.turn.y = self.turn.y.clamp(-1., 1.);
    }
    fn wheel(&mut self, n: f32) {
        self.zoom = (self.zoom * 0.9f64.powf(n.into())).clamp(0.35, 1.6);
    }
}

// The four aicmí read bottom to top. Each row gives the two endpoints
// relative to the arris. Long right, long left, oblique across, vowel nick.
const STROKES: [[f32; 4]; 4] = [
    [0., 0., 0.39, 0.],
    [0., 0., -0.39, 0.],
    [-0.31, -0.07, 0.31, 0.07],
    [-0.105, 0., 0.105, 0.],
];
// First row centre, row spacing, stroke spacing and number of rows.
const ROWS: [f32; 4] = [0.52, 0.6, 0.08, 5.];
// Height, half thickness, complete windings and radial displacement.
const BRAID: [f32; 4] = [0.052, 0.024, 8., 0.15];
const LOBES: usize = 3;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    cue: [f32; 4],
    braid: [f32; 4],
    rows: [f32; 4],
    strokes: [[f32; 4]; 4],
    lobes: [[f32; 4]; LOBES],
}
fn lobes() -> [[f32; 4]; LOBES] {
    std::array::from_fn(|i| {
        let v = Vec2::from_angle(std::f32::consts::TAU * i as f32 / LOBES as f32);
        [v.x, v.y, -v.y, v.x]
    })
}

impl Study {
    fn camera(self, i: usize, u: f64, v: Option<&Visitor>) -> Camera {
        let sway = (u * std::f64::consts::TAU).sin();
        let (eye, aim, fov) = match self {
            // Carpet page, goldsmith's loupe, central boss, full illumination.
            Self::Knotwork => match i {
                0 => (DVec3::new(-1.1 + u, 0.55, 3.6 - u), DVec3::ZERO, 46.),
                1 => (
                    DVec3::new(1.36, -0.65, 0.62),
                    DVec3::new(0.84, 0.5 * u - 0.25, 0.),
                    41.,
                ),
                2 => (
                    DVec3::new(0.28 * sway, -0.2, 0.83 + 0.7 * u),
                    DVec3::ZERO,
                    48.,
                ),
                _ => (
                    DVec3::new(0.25 * sway, 0.3 * (1. - u), 2.2 + 0.85 * u),
                    DVec3::ZERO,
                    46.,
                ),
            },
            Self::Ogham => {
                let x = (i as f64 - 1.5) * 2.2;
                let d = match i {
                    0 => 8. - 4. * u,
                    1 => 3.4 - 1.35 * u,
                    2 => 2.3 + 0.45 * sway,
                    _ => 3.3 + 5. * u,
                };
                let y = if i == 1 || i == 2 {
                    0.72 + 2.05 * u
                } else {
                    1.7
                };
                let centre = x * (1. - ((d - 4.) / 4.).clamp(0., 1.));
                (
                    DVec3::new(centre + 0.56 * sway, y - 0.41, d),
                    DVec3::new(centre, y, 0.),
                    53.,
                )
            }
            // Enter, look up through the corbels, turn to the roof-box, follow the light.
            Self::Newgrange => match i {
                0 => (
                    DVec3::new(0.08 * sway, 1.08, 8. - 6.4 * u),
                    DVec3::new(0., 1.15, -2.6),
                    62.,
                ),
                1 => (
                    DVec3::new(1.1 * sway, 0.88, 0.93),
                    DVec3::new(0., 1.6 + 1.8 * sway.abs(), -1.7),
                    68.,
                ),
                2 => (
                    DVec3::new(-0.95 + 0.9 * u, 1.24, -1.7),
                    DVec3::new(0., 1.59, 6.),
                    52.,
                ),
                _ => (
                    DVec3::new(1.3 * (1. - u), 1.65 - 0.57 * u, 1.4 - 2.65 * u),
                    DVec3::new(0., 1., -2.75),
                    56.,
                ),
            },
        };
        let (aim, fov) = v.map_or((aim, fov), |v| {
            let r = DQuat::from_rotation_y(-f64::from(v.turn.x))
                * DQuat::from_rotation_x(f64::from(v.turn.y));
            (eye + r * (aim - eye), fov * v.zoom)
        });
        Camera::look(Space::Globe, eye, aim, DVec3::Y, fov, 0.01, None)
    }
    pub fn picture(self, clock: Clock, levels: &Levels, v: Option<&Visitor>) -> Picture {
        let pos = clock.bar * 4. / self.bars();
        let i = v.map_or((pos as usize).min(3), |v| v.chapter);
        let u = if v.is_some() {
            0.72
        } else {
            (pos - i as f64).clamp(0., 1.)
        };
        let fade = if v.is_some() {
            1.
        } else {
            (u.min(1. - u) * 45.).clamp(0., 1.) as f32
        };
        let energy = levels.iter().copied().fold(0., f32::max);
        Picture {
            stage: Stage {
                clock,
                views: vec![View::full(self.camera(i, u, v))],
                ..Stage::default()
            },
            post: PostU {
                a: [fade, 0., 0.002, 0.],
                b: [clock.t as f32, 0.021, 0.72, 0.],
                ..PostU::default()
            },
            params: Params {
                cue: [i as f32, u as f32, energy, clock.pulse],
                braid: BRAID,
                rows: ROWS,
                strokes: STROKES,
                lobes: lobes(),
            },
        }
    }
}
pub struct Picture {
    stage: Stage,
    post: PostU,
    params: Params,
}
#[cfg(test)]
impl Picture {
    pub fn chapter(&self) -> usize {
        self.params.cue[0] as usize
    }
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
fn shaders() -> Shaders {
    engine::layers::shaders()
        .with("motifs", include_str!("motifs.wgsl"))
        .with("knotwork", include_str!("knotwork.wgsl"))
        .with("ogham", include_str!("ogham.wgsl"))
        .with("newgrange", include_str!("newgrange.wgsl"))
}
pub struct Canvas {
    pipe: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    buf: wgpu::Buffer,
    stars: Option<Stars>,
}
impl Canvas {
    pub fn new(g: &Gpu, name: &str) -> Self {
        let len = size_of::<Params>() as u64;
        let buf = g.empty(name, wgpu::BufferUsages::UNIFORM, len);
        let layout = g
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(name),
                entries: &[gfx::uniform_entry(
                    0,
                    wgpu::ShaderStages::FRAGMENT,
                    false,
                    len,
                )],
            });
        let group = g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout: &layout,
            entries: &gfx::entries(&[buf.as_entire_binding()]),
        });
        let pipe = g.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ..PipeDesc::scene(
                g,
                name,
                &g.layout(name, &[&layout]),
                &shaders().module(g, name),
                "vs",
                "fs",
            )
        });
        Self {
            pipe,
            group,
            buf,
            stars: (name == "ogham").then(|| Stars::new(g)),
        }
    }
}
impl Scene for Canvas {
    type Frame = Picture;
    fn prepare(
        &mut self,
        g: &Gpu,
        _: &mut wgpu::CommandEncoder,
        _: &Views,
        p: &Picture,
        _: [u32; 2],
    ) {
        g.queue
            .write_buffer(&self.buf, 0, bytemuck::bytes_of(&p.params));
        if let Some(stars) = &self.stars {
            stars.set(
                g,
                &SkyU {
                    look: [0.57, 1., 0.85, 0.4],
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
    fn linked_shaders() {
        engine::shader::validate(
            &shaders(),
            &["knotwork", "ogham", "newgrange", "layers::stars"],
        )
        .unwrap();
    }
    #[test]
    fn crossings_alternate_without_contact() {
        let [lift, thickness, windings, excursion] = BRAID;
        assert!(windings > 0. && windings.fract() == 0.);
        let mut last = -1.;
        for n in 0..=2 * windings as usize {
            let angle = n as f32 * std::f32::consts::PI / windings;
            let (radial, height) = (angle * windings).sin_cos();
            let z = lift * height;
            assert!((radial * excursion).abs() < 1e-5);
            assert!(z * last < 0. && z.abs() > thickness);
            last = z;
        }
    }
    #[test]
    fn aicmi_are_distinct_and_fit_the_arris() {
        let [right, left, across, nick] = STROKES;
        assert!(right[0] == 0. && right[2] > 0. && left[0] == 0. && left[2] < 0.);
        assert!(across[0] < 0. && across[2] > 0. && across[3] > across[1]);
        assert!(nick[0] < 0. && nick[2] > 0. && nick[1] == nick[3] && nick[2] < across[2]);
        let [base, pitch, step, count] = ROWS;
        assert_eq!(count, 5.);
        for stroke in STROKES {
            for n in 1..=count as usize {
                let centre = base + (n - 1) as f32 * pitch;
                let span = (n - 1) as f32 * step + (stroke[1] - stroke[3]).abs() + 0.04;
                assert!(span < pitch && centre - span / 2. > 0. && centre + span / 2. < 3.3);
            }
        }
    }
    #[test]
    fn three_spiral_frames_close_under_rotation() {
        let mut sum = Vec2::ZERO;
        for [x, y, u, v] in lobes() {
            let a = Vec2::new(x, y);
            assert!((a.perp_dot(Vec2::new(u, v)) - 1.).abs() < 1e-5);
            sum += a;
        }
        assert!(sum.length() < 1e-5);
    }
}
