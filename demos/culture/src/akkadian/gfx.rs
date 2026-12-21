use crate::{
    akkadian::Panel,
    plate::{PlateExtra, PlateFrame, PlateScene, PlateSpec, StarsMode, decode_png_rgba},
};
use engine::{
    gfx::{self, Gpu},
    layers::SkyU,
    shader::Shaders,
};

fn shaders() -> Shaders {
    Shaders::new().with("relief", include_str!("relief.wgsl"))
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Lighting {
    pub lens: [f32; 4],
    pub cue: [f32; 4],
    pub paths: [[f32; 4]; 36],
}

pub type Picture = PlateFrame<Lighting>;
pub type Gallery = PlateScene<Lighting>;

pub(super) fn gallery(gpu: &Gpu, panel: Panel) -> Result<Gallery, String> {
    let bytes: &[u8] = match panel {
        Panel::Law => include_bytes!("../../assets/akkadian/stele.png"),
        Panel::Way => include_bytes!("../../assets/akkadian/ishtar.png"),
        Panel::Sky => include_bytes!("../../assets/akkadian/mulapin.png"),
    };
    let pixels = decode_png_rgba(bytes, [2400, 1500])?;
    let shaders = shaders();
    PlateScene::new(
        gpu,
        PlateSpec {
            vs: "vs_panel",
            fs: "fs_panel",
            uniform_vis: wgpu::ShaderStages::VERTEX_FRAGMENT,
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            extra: PlateExtra::Texture2d {
                size: [2400, 1500],
                format: wgpu::TextureFormat::Rgba8Unorm,
                pixels: &pixels,
                repeat: false,
            },
            stars: if matches!(panel, Panel::Sky) {
                StarsMode::Always(SkyU {
                    look: [0.85, 1., 0.74, 1.],
                    ..SkyU::default()
                })
            } else {
                StarsMode::None
            },
            bind_view_zero: true,
            extra_pass: matches!(panel, Panel::Sky)
                .then_some(("vs_star", "fs_star", gfx::additive(), 6, 36)),
            ..PlateSpec::simple("relief", &shaders, "relief")
        },
    )
}

#[test]
fn shader_links_and_validates() {
    engine::shader::validate(&shaders(), &["relief"]).unwrap();
}
