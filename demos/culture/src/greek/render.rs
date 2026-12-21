use crate::plate::{PlateFrame, PlateScene, PlateSpec, StarsMode};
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

pub type Picture = PlateFrame<[[f32; 4]; 2]>;
pub type Gallery = PlateScene<[[f32; 4]; 2]>;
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
        uniform: [
            [i as f32, u as f32, energy, clock.t as f32],
            turns(clock.t / 14.).map(|x| x as f32),
        ],
        sky: None,
    }
}
pub(super) fn gallery(gpu: &Gpu, study: Study) -> Result<Gallery, String> {
    let shaders = shaders(study);
    PlateScene::new(
        gpu,
        PlateSpec {
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            stars: if study == Marble {
                StarsMode::Always(SkyU {
                    look: [0.82, 1., 2., 0.45],
                    ..SkyU::default()
                })
            } else {
                StarsMode::None
            },
            bind_view_zero: true,
            ..PlateSpec::simple("gallery", &shaders, "gallery")
        },
    )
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
