use super::{Orbit, SPAN, Study, Study::*, chapter};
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

// Closed pitch line on a cylinder. The last vertex is the next cell's first.
const KEY: [(u32, u32); 9] = [
    (0, 6),
    (6, 6),
    (6, 2),
    (4, 2),
    (4, 4),
    (2, 4),
    (2, 0),
    (8, 0),
    (8, 6),
];
fn key_rows() -> [u32; 7] {
    let mut rows = [0; 7];
    for (&(x, y), &(u, v)) in KEY.iter().zip(KEY.iter().skip(1)) {
        for j in y.min(v)..=y.max(v) {
            for i in x.min(u)..=x.max(u) {
                if let Some(row) = rows.get_mut(j as usize) {
                    *row |= 1 << (i % 8);
                }
            }
        }
    }
    rows
}
const WIDTH: f64 = 8.;
fn roof() -> f64 {
    WIDTH / ((1. + 5_f64.sqrt()) / 2.)
}
// Signed tooth counts encode opposite rotation at each external mesh.
const TRAIN: [f64; 3] = [38., -24., 32.];
fn turns(years: f64) -> [f64; 4] {
    let months = years * 235. / 19.;
    [months, months / 235., months / 223., years]
}
fn shaders(study: Study) -> Shaders {
    let artifact = match study {
        Clay => include_str!("clay.wgsl"),
        Bronze => include_str!("bronze.wgsl"),
        Marble => include_str!("marble.wgsl"),
    };
    let [a, b, c] = TRAIN;
    let geometry = format!(
        "const rows=array<u32,7>({}); const teeth=vec3f({a:?},{b:?},{c:?});const apex={:?};const width={WIDTH:?};",
        key_rows().map(|n| format!("{n}u")).join(","),
        roof()
    );
    Shaders::new()
        .with("geometry", geometry)
        .with("tools", include_str!("tools.wgsl"))
        .with("artifact", artifact)
        .with("gallery", include_str!("gallery.wgsl"))
}

pub struct Picture {
    stage: Stage,
    post: PostU,
    glyphs: Vec<Glyph>,
    settings: [[f32; 4]; 2],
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
pub(super) fn picture(
    study: Study,
    clock: Clock,
    size: [u32; 2],
    levels: &Levels,
    e: Option<&Orbit>,
) -> Picture {
    let i = e.map_or_else(|| chapter(clock.t), |v| v.act);
    let u = if e.is_some() {
        0.5
    } else {
        (clock.t / SPAN - i as f64).clamp(0., 1.)
    };
    let (title, aim, d, yaw, pitch) = study.shot(i, u);
    let (yaw, pitch, fov) = e.map_or((yaw, pitch, 42.), |v| {
        (
            yaw + v.yaw,
            (pitch + v.pitch).clamp(-1.45, 1.45),
            42. * v.zoom,
        )
    });
    let eye = aim
        + DVec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            yaw.cos() * pitch.cos(),
        ) * d;
    let camera = Camera::look(Space::Globe, eye, aim, DVec3::Y, fov, 0.01, None);
    let t = (u * SPAN) as f32;
    let fade = if e.is_some() {
        1.
    } else {
        (t.min(SPAN as f32 - t) * 1.8).clamp(0., 1.)
    };
    let mut glyphs = Vec::new();
    let mut hud = Hud::new(&mut glyphs, t, size);
    let baseline = hud.h - hud.unit * 66.;
    if e.is_some() || t < 6. {
        hud.centred(
            title,
            baseline,
            2.6,
            [
                1.,
                0.78,
                0.44,
                if e.is_some() { 0.95 } else { (6. - t).min(1.) },
            ],
            0.,
            0.4,
        );
    }
    let energy = levels.iter().copied().fold(0., f32::max);
    Picture {
        stage: Stage {
            clock,
            views: vec![View::full(camera)],
            ..Stage::default()
        },
        post: PostU {
            a: [fade, 0., 0.012, 0.],
            b: [t, 0.014, 0.75, 0.],
            c: [0.; 4],
            d: [0.; 4],
        },
        glyphs,
        settings: [
            [i as f32, u as f32, energy, clock.t as f32],
            turns(clock.t / 14.).map(|x| x as f32),
        ],
    }
}
pub struct Gallery {
    pipe: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    buf: wgpu::Buffer,
    stars: Option<Stars>,
}
impl Gallery {
    pub(super) fn new(gpu: &Gpu, study: Study) -> Result<Self, String> {
        let buf = gpu.empty("study", wgpu::BufferUsages::UNIFORM, 32);
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("study"),
                entries: &[gfx::uniform_entry(
                    0,
                    wgpu::ShaderStages::FRAGMENT,
                    false,
                    32,
                )],
            });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("study"),
            layout: &layout,
            entries: &gfx::entries(&[buf.as_entire_binding()]),
        });
        let module = gpu.module("gallery", &shaders(study).wgsl("gallery")?);
        let lo = gpu.layout("gallery", &[&layout]);
        let mut desc = PipeDesc::scene(gpu, "gallery", &lo, &module, "vs", "fs");
        desc.blend = Some(wgpu::BlendState::ALPHA_BLENDING);
        Ok(Self {
            pipe: gpu.pipeline(desc),
            group,
            buf,
            stars: (study == Marble).then(|| Stars::new(gpu)),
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
            .write_buffer(&self.buf, 0, bytemuck::cast_slice(&f.settings));
        if let Some(s) = &self.stars {
            s.set(
                gpu,
                &SkyU {
                    look: [0.82, 1., 2., 0.45],
                    ..SkyU::default()
                },
            );
        }
    }
    fn draw(&self, p: &mut wgpu::RenderPass<'_>, views: &Views, _: &Picture, _: [u32; 2]) {
        views.bind(p, 0, [0., 1.]);
        if let Some(s) = &self.stars {
            s.draw_bound(p);
        }
        p.set_pipeline(&self.pipe);
        p.set_bind_group(1, &self.group, &[]);
        p.draw(0..3, 0..1);
    }
}
#[test]
fn link_and_validate() {
    for study in [Clay, Bronze, Marble] {
        engine::shader::validate(&shaders(study), &["gallery"]).unwrap();
    }
}
#[test]
fn frieze_is_a_half_turn_symmetric_single_ribbon() {
    let rows = key_rows();
    let ink = |x: usize, y: usize| rows.get(y).is_some_and(|r| r & (1 << (x % 8)) != 0);
    for x in 0..8 {
        for y in 0..7 {
            assert_eq!(ink(x, y), ink(8 - x, 6 - y));
            if ink(x, y) {
                assert_eq!(
                    [
                        ink(x + 1, y),
                        ink(x + 7, y),
                        ink(x, y + 1),
                        ink(x, y.wrapping_sub(1))
                    ]
                    .into_iter()
                    .filter(|b| *b)
                    .count(),
                    2
                );
            }
        }
    }
}
#[test]
fn synodic_closure_and_contact() {
    let [m, meton, saros, years] = turns(19.);
    assert_eq!(meton, 1.);
    assert_eq!(m, 235.);
    assert_eq!(years, 19.);
    assert!((saros * 223. - m).abs() < 1e-10);
    for pair in TRAIN.windows(2) {
        let [a, b] = pair else { continue };
        assert!(a * b < 0.);
        assert!((a.abs() * (m / a) + b.abs() * (m / b)).abs() < 1e-10);
    }
}
#[test]
fn facade_is_a_golden_rectangle() {
    assert!((WIDTH / roof() - roof() / (WIDTH - roof())).abs() < 1e-10);
    assert!((4.2..5.1).contains(&roof()));
}

#[test]
fn explore_stays_finite_at_both_zoom_limits() {
    use engine::Explore;
    for study in [Clay, Bronze, Marble] {
        let mut orbit = Orbit::new(0.);
        for i in 1..=5 {
            orbit.key(&i.to_string(), 0.);
            assert_eq!(orbit.act + 1, i);
            for direction in [-1., 1.] {
                orbit.drag(750., direction * 900., 0.);
                orbit.wheel(direction * 500.);
                let frame = picture(
                    study,
                    Clock::default(),
                    [640, 400],
                    &Levels::default(),
                    Some(&orbit),
                );
                let view = frame.stage.views.first().unwrap();
                assert!(view.camera.view_proj(1.6).inverse().is_finite());
            }
        }
    }
}
