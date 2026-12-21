use crate::plate::{PlateExtra, PlateFrame, PlateScene, PlateSpec, StarsMode};
use crate::sanskrit::{Art, Explore, geometry};
use bytemuck::{Pod, Zeroable};
use engine::{
    clock::Clock,
    gfx::{Gpu, PostU, Stage, View},
    layers::SkyU,
    music::Levels,
    shader::Shaders,
    world::{Camera, Space},
};
use glam::{DVec3, Mat4};

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Design {
    triangles: [[f32; 4]; 9],
    houses: [[f32; 4]; 27],
    pens: geometry::Pens,
}
pub type Picture = PlateFrame<[[f32; 4]; 2]>;
pub type Renderer = PlateScene<[[f32; 4]; 2]>;
pub(super) fn frame(art: Art, clock: Clock, l: &Levels, e: Option<&Explore>) -> Picture {
    let m = (clock.t / art.span()).clamp(0., 5.);
    let (scene, u, pan, zoom) = e.map_or(
        (
            m.floor().min(4.) as f32,
            m.fract() as f32,
            glam::Vec2::ZERO,
            1.,
        ),
        |v| (f32::from(v.scene), 0.82, v.pan, v.zoom),
    );
    let t = clock.t as f32;
    let energy = l.iter().copied().fold(0., f32::max).min(1.);
    let fade = if e.is_some() {
        1.
    } else {
        (u.min(1. - u) * 25.).min(1.)
    };
    let camera = Camera::look(
        Space::Globe,
        DVec3::Z,
        DVec3::ZERO,
        DVec3::Y,
        55.,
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
            a: [fade, 0., 0.003, 0.],
            b: [t, 0.012, 0.67, 0.],
            c: [0.; 4],
            d: [0.; 4],
        },
        glyphs: Vec::new(),
        uniform: [
            [art as u8 as f32, scene, u, energy],
            [pan.x, pan.y, zoom, t],
        ],
        sky: (art == Art::Sky).then(|| SkyU {
            to_sky: (Mat4::from_rotation_x(0.3) * Mat4::from_rotation_y(t * 0.012))
                .to_cols_array_2d(),
            look: [1.6, 1.3, 0.85, 0.6],
        }),
    }
}
fn shaders() -> Shaders {
    Shaders::new().with("study", include_str!("study.wgsl"))
}
pub(super) fn renderer(gpu: &Gpu, art: Art) -> Result<Renderer, String> {
    let design = Design {
        triangles: geometry::TRIANGLES,
        houses: geometry::houses(),
        pens: geometry::pens(),
    };
    let shaders = shaders();
    PlateScene::new(
        gpu,
        PlateSpec {
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            extra: PlateExtra::StaticUniform(bytemuck::bytes_of(&design)),
            stars: if art == Art::Sky {
                StarsMode::PerFrame
            } else {
                StarsMode::None
            },
            bind_view_zero: true,
            ..PlateSpec::simple("study", &shaders, "study")
        },
    )
}
#[test]
fn shaders_validate() {
    engine::shader::validate(&shaders(), &["study"]).unwrap();
    engine::shader::validate(&engine::layers::shaders(), &["layers::stars"]).unwrap();
}

#[test]
fn explore_reframes_each_movement_after_the_score_ends() {
    use engine::{
        Explore as _,
        music::{BANDS, Score},
    };
    for art in [Art::Bronze, Art::Leaf, Art::Sky] {
        let clock = art.tempo().clock(art.span() * 6.);
        let mut e = Explore::new(clock.t as f32);
        for movement in 1..=5 {
            e.key(&movement.to_string(), clock.t as f32);
            let picture = frame(art, clock, &[0.; BANDS], Some(&e));
            let [[_, scene, _, _], [x, y, z, _]] = picture.settings;
            assert_eq!(scene, (movement - 1) as f32);
            assert_eq!((x, y, z), (0., 0., 1.));
            assert!(picture.post.a[0] > 0.);
            e.drag(20., -15., 400.);
            e.wheel(1.);
            let [_, [x, y, z, _]] = frame(art, clock, &[0.; BANDS], Some(&e)).settings;
            assert!(x < 0. && y < 0. && z > 1.);
        }
    }
}
