//! The scenes drawn by one fullscreen shader: the station clock that
//! opens and closes the show, the rails in the snow, the rubble at dawn.

pub const CLOCK: u32 = 0;
pub const RAILS: u32 = 1;
pub const DAWN: u32 = 2;
pub const ZERO: u32 = 3;

const SHADER: &str = include_str!("shader.wgsl");

pub fn scene(which: u32) -> Box<dyn crate::stage::Scene> {
    super::interlude(SHADER, which)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shader_compiles() {
        if let Err(e) = gpu::wgsl::check(&gpu::wgsl::join(&[super::SHADER])) {
            panic!("{e}");
        }
    }
}
