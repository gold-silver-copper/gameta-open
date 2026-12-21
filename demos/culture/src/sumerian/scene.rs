use crate::plate::{PlateExtra, PlateFrame, PlateScene, PlateSpec, StarsMode};
use std::sync::OnceLock;
use crate::sumerian::{Lens, Work, music, relief};
use engine::{
    clock::Clock,
    gfx::{Gpu, PostU, Stage, View},
    hud::Hud,
    layers::SkyU,
    music::Levels,
    shader::Shaders,
    world::{Camera, Space},
};
use glam::{DVec3, Vec2};

pub type Picture = PlateFrame<[[f32; 4]; 3]>;
pub type Renderer = PlateScene<[[f32; 4]; 3]>;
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
    let written = if matches!(work, Work::Tablet) {
        static WEDGES: OnceLock<usize> = OnceLock::new();
        relief::written(bar, *WEDGES.get_or_init(|| relief::tablet().len()))
    } else {
        local
    };
    Picture {
        stage,
        glyphs: letters,
        uniform: [
            [pan.x, pan.y, zoom, bar],
            relief::roll(bar),
            [energy, clock.pulse, t, written],
        ],
        post: PostU {
            a: [fade, 0., 0.012, 0.],
            b: [t, 0.2, 0.52, 0.],
            c: [1. / w as f32, 1. / h as f32, 0., 0.],
            d: [0.; 4],
        },
        sky: None,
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
pub(super) fn renderer(gpu: &Gpu, work: Work) -> Result<Renderer, String> {
    let (name, geometry) = match work {
        Work::Tablet => ("tablet", relief::tablet()),
        Work::Temple => ("temple", relief::TIERS.to_vec()),
        Work::Seal => ("seal", vec![[0.; 4]]),
    };
    let shaders = shaders();
    PlateScene::new(
        gpu,
        PlateSpec {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            extra: PlateExtra::Storage(bytemuck::cast_slice(&geometry)),
            stars: if matches!(work, Work::Temple) {
                StarsMode::Always(SkyU {
                    look: [1.65, 1.3, 0.48, 0.84],
                    ..SkyU::default()
                })
            } else {
                StarsMode::None
            },
            ..PlateSpec::simple(name, &shaders, name)
        },
    )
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
        let [x, y, zoom, bar] = pic.uniform[0];
        assert!(x < 0. && y < 0. && zoom > 1.);
        assert!((bar - 12. * i as f32).abs() < 1e-4);
    }
}
