//! The interludes drawn by one fullscreen shader (the first demo's scenes):
//! the title's searchlights, the Atlantic, Bletchley's rotors, the poppies.

const SHADER: &str = include_str!("shader.wgsl");

pub const TITLE: u32 = 0;
pub const ATLANTIC: u32 = 6;
pub const ENIGMA: u32 = 7;
pub const POPPIES: u32 = 13;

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
