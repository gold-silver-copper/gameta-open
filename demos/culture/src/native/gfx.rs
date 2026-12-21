use crate::{
    native::{Study, design},
    plate::{PlateExtra, PlateFrame, PlateScene, PlateSpec, StarsMode},
};
use engine::{gfx::Gpu, shader::Shaders};

fn shaders() -> Shaders {
    Shaders::new()
        .with("panel", include_str!("panel.wgsl"))
        .with("petroglyph", include_str!("petroglyph.wgsl"))
        .with("wampum", include_str!("wampum.wgsl"))
        .with("formline", include_str!("formline.wgsl"))
}

pub type Frame = PlateFrame<[[f32; 4]; 2]>;
pub type Panel = PlateScene<[[f32; 4]; 2]>;

pub(super) fn panel(gpu: &Gpu, study: Study, name: &'static str) -> Result<Panel, String> {
    let (size, rgba) = design::atlas(study);
    let shaders = shaders();
    PlateScene::new(
        gpu,
        PlateSpec {
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            extra: PlateExtra::Texture2d {
                size,
                format: wgpu::TextureFormat::Rgba8Unorm,
                pixels: &rgba,
                repeat: false,
            },
            stars: if study == Study::Stone {
                StarsMode::PerFrame
            } else {
                StarsMode::None
            },
            ..PlateSpec::simple(name, &shaders, name)
        },
    )
}

#[test]
fn validate_all_panels() {
    engine::shader::validate(&shaders(), &["petroglyph", "wampum", "formline"]).unwrap();
}
