//! GALDR GPU scene backed by the shared [`crate::pathtrace::PathtraceGfx`] engine.

use crate::galdr::staves;
pub use crate::pathtrace::{FrameDesc, GLYPH_RES, LogoU, PathtraceGfx as Gfx, TraceU};
use engine::gfx::Gpu;
use engine::shader::Shaders;

const COMMON: &str = include_str!("shaders/common.wgsl");
const SCENES: &str = include_str!("shaders/scenes.wgsl");
const TRACE: &str = include_str!("shaders/trace.wgsl");
const BAKE: &str = include_str!("shaders/bake.wgsl");
const SHOW: &str = include_str!("shaders/show.wgsl");
const LOGO: &str = include_str!("shaders/logo.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");
pub const TITLE: &str = "GALDR";

pub fn shaders() -> Shaders {
    Shaders::new()
        .with_logo(TITLE)
        .with("trace", format!("{COMMON}\n{SCENES}\n{TRACE}"))
        .with("bake", BAKE)
        .with("show", SHOW)
        .with("logo_z", LOGO_Z)
        .with("logo", LOGO)
}

pub fn new(gpu: &Gpu) -> Result<Gfx, String> {
    let (segs, ranges) = staves::segments();
    Gfx::new(
        gpu,
        "galdr trace",
        &shaders(),
        staves::LAYERS,
        bytemuck::cast_slice(&segs),
        bytemuck::cast_slice(&ranges),
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaders_are_valid() {
        engine::shader::validate(&shaders(), &["trace", "bake", "show", "logo"]).unwrap();
    }

    #[test]
    fn uniform_layout() {
        assert_eq!(size_of::<TraceU>(), 256);
        assert!(COMMON.contains("frame: vec4<f32>,\n};"));
        assert!(COMMON.contains(&format!("const GRES: i32 = {GLYPH_RES};")));
        assert!(BAKE.contains(&format!("const RES: u32 = {GLYPH_RES}u;")));
        assert!(BAKE.contains(&format!("array<vec4<u32>, {}>", staves::LAYERS)));
    }
}
