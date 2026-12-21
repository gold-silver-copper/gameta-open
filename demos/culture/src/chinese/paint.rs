use super::Music;
use crate::plate::{PlateExtra, PlateFrame, PlateScene, PlateSpec};
use engine::{gfx::Gpu, shader::Shaders};

pub type Picture = PlateFrame<[[f32; 4]; 3]>;
pub type Scroll = PlateScene<[[f32; 4]; 3]>;

fn sheets(work: &Music) -> Result<engine::data::Image, String> {
    let bytes: &[u8] = match work {
        Music::Ink => include_bytes!("../../assets/chinese/ink.png"),
        Music::Bronze => include_bytes!("../../assets/chinese/bronze.png"),
        Music::Timber => include_bytes!("../../assets/chinese/timber.png"),
    };
    let (image, channels) = engine::data::png(bytes)?;
    if channels != 4 || image.size != [1600, 6000] {
        return Err("expected six 1600x1000 RGBA planes".into());
    }
    Ok(image)
}

fn shaders(work: &Music) -> Shaders {
    let body = match work {
        Music::Ink => include_str!("ink.wgsl"),
        Music::Bronze => include_str!("bronze.wgsl"),
        Music::Timber => include_str!("timber.wgsl"),
    };
    Shaders::new().with("scroll", format!("{}\n{body}", include_str!("scroll.wgsl")))
}

pub fn scroll(gpu: &Gpu, work: &Music) -> Result<Scroll, String> {
    let image = sheets(work)?;
    let shaders = shaders(work);
    PlateScene::new(
        gpu,
        PlateSpec {
            extra: PlateExtra::Texture2dArray {
                size: [1600, 1000],
                layers: 6,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                pixels: &image.pixels,
            },
            ..PlateSpec::simple("scroll", &shaders, "scroll")
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sheets_and_shaders_match() {
        for work in [Music::Ink, Music::Bronze, Music::Timber] {
            let image = sheets(&work).unwrap();
            assert_eq!(image.pixels.len(), 1600 * 6000 * 4);
            engine::shader::validate(&shaders(&work), &["scroll"]).unwrap();
        }
    }
}
