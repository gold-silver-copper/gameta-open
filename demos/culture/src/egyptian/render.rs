use crate::plate::{PlateFrame, PlateScene, PlateSpec, StarsMode};
use crate::egyptian::{Explore, Rite};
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

pub type Picture = PlateFrame<[[f32; 4]; 3]>;
pub type Temple = PlateScene<[[f32; 4]; 3]>;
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
        uniform: [
            [act as f32, u, clock.t as f32, energy],
            view,
            rite.geometry(),
        ],
        sky: None,
    }
}
fn shaders() -> Shaders {
    Shaders::new()
        .with("relief", include_str!("relief.wgsl"))
        .with("cartouche", include_str!("cartouche.wgsl"))
        .with("karnak", include_str!("karnak.wgsl"))
        .with("duat", include_str!("duat.wgsl"))
}
pub fn temple(gpu: &Gpu, name: &'static str) -> Result<Temple, String> {
    let shaders = shaders();
    PlateScene::new(
        gpu,
        PlateSpec {
            blend: (name == "duat").then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            stars: if name == "duat" {
                StarsMode::Always(SkyU {
                    look: [1.6, 1.5, 0.65, 0.6],
                    ..SkyU::default()
                })
            } else {
                StarsMode::None
            },
            bind_view_zero: true,
            ..PlateSpec::simple(name, &shaders, name)
        },
    )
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
