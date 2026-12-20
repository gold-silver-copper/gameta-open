//! The GPU side: one raymarched full-screen pass for the world (the
//! ridges, the church, the belfry, the nave inside), writing depth; the
//! engine's stars under it at night; the motes (snow, embers, golden
//! dust) depth-tested over it; the title in gold leaf. The camera, clock
//! and Sun are the engine's view at group 0; TSERKVA's own parameters are
//! group 1.

use bytemuck::{Pod, Zeroable};
pub use engine::gfx::LogoU;
use engine::gfx::{
    Frame, Glyph, Gpu, LogoPass, PipeDesc, PostU, Scene, Stage, Views, additive, entries,
    uniform_entry,
};
use engine::layers::{SkyU, Stars};
use engine::shader::Shaders;

const COMMON: &str = include_str!("shaders/common.wgsl");
const WORLD: &str = include_str!("shaders/world.wgsl");
const MOTES: &str = include_str!("shaders/motes.wgsl");
const LOGO: &str = include_str!("shaders/logo.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");
pub const TITLE: &str = "TSERKVA";

/// Motes the pass can draw (kept in step with motes.wgsl).
pub const N_MOTES: u32 = 16_000 + 4_000 + 4_000;

/// The demo's shader modules.
pub fn shaders() -> Shaders {
    Shaders::new()
        .with_logo(TITLE)
        .with("common", COMMON)
        .with("world", WORLD)
        .with("motes", MOTES)
        .with("logo_z", LOGO_Z)
        .with("logo", LOGO)
}

/// A shot's parameters beside the engine's view (`Params` in
/// common.wgsl; see there for each).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct Params {
    pub scene: [f32; 4],
    pub look: [f32; 4],
    pub pulse: [f32; 4],
    pub swing: [f32; 4],
    pub rings: [f32; 4],
    pub church: [f32; 4],
    pub frames: [[f32; 4]; 10],
    pub motes: [f32; 4],
    pub extra: [f32; 4],
}

pub struct FrameDesc {
    pub stage: Stage,
    pub params: Params,
    pub stars: Option<SkyU>,
    pub logo: Option<LogoU>,
    pub glyphs: Vec<Glyph>,
    pub post: PostU,
}

impl Frame for FrameDesc {
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
    fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
    fn stage(&self) -> &Stage {
        &self.stage
    }
}

pub struct Gfx {
    world_pipe: wgpu::RenderPipeline,
    motes_pipe: wgpu::RenderPipeline,
    params_buf: wgpu::Buffer,
    group: wgpu::BindGroup,
    logo: LogoPass,
    stars: Stars,
}

impl Gfx {
    pub fn new(gpu: &Gpu) -> Gfx {
        let shaders = shaders();
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let size = std::mem::size_of::<Params>() as u64;
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("tserkva"),
                entries: &[uniform_entry(0, vf, false, size)],
            });
        let params_buf = gpu.empty("tserkva", wgpu::BufferUsages::UNIFORM, size);
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tserkva"),
            layout: &layout,
            entries: &entries(&[params_buf.as_entire_binding()]),
        });
        let pl = gpu.layout("tserkva", &[&layout]);
        let world = shaders.module(gpu, "world");
        // Premultiplied: the clear night sky lets the stars under it through.
        let world_pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: Some((true, wgpu::CompareFunction::Always)),
            ..PipeDesc::scene(gpu, "world", &pl, &world, "vs_full", "fs_world")
        });
        let motes = shaders.module(gpu, "motes");
        let motes_pipe = gpu.pipeline(PipeDesc {
            blend: additive(),
            depth: Some((false, wgpu::CompareFunction::LessEqual)),
            ..PipeDesc::scene(gpu, "motes", &pl, &motes, "vs_mote", "fs_mote")
        });
        let logo = shaders.module(gpu, "logo");
        Gfx {
            world_pipe,
            motes_pipe,
            params_buf,
            group,
            logo: LogoPass::new(gpu, &logo),
            stars: Stars::new(gpu),
        }
    }
}

impl Scene for Gfx {
    type Frame = FrameDesc;

    fn prepare(
        &mut self,
        gpu: &Gpu,
        _enc: &mut wgpu::CommandEncoder,
        _views: &Views,
        frame: &FrameDesc,
        _size: [u32; 2],
    ) {
        gpu.queue
            .write_buffer(&self.params_buf, 0, bytemuck::bytes_of(&frame.params));
        if let Some(s) = &frame.stars {
            self.stars.set(gpu, s);
        }
        self.logo.prepare(gpu, frame.logo.as_ref());
    }

    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        views: &Views,
        frame: &FrameDesc,
        _size: [u32; 2],
    ) {
        if views.is_empty() {
            return;
        }
        if frame.stars.is_some() {
            self.stars.draw(pass, views, 0);
        }
        views.bind(pass, 0, [0.0, 1.0]);
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_pipeline(&self.world_pipe);
        pass.draw(0..3, 0..1);
        let m = frame.params.motes;
        if m[0] > 0.0 || m[1] > 0.0 || m[2] > 0.0 {
            pass.set_pipeline(&self.motes_pipe);
            pass.draw(0..6, 0..N_MOTES);
        }
        if frame.logo.is_some_and(|l| l.a[0] > 0.0) {
            views.bind_frame(pass);
            self.logo.draw(pass, true);
        }
    }
}

#[cfg(test)]
mod tests {
    /// Every pipeline's module links with what it imports and is valid WGSL.
    #[test]
    fn shaders_are_valid() {
        engine::shader::validate(&super::shaders(), &["world", "motes", "logo"]).unwrap();
    }

    /// The uniform is whole vec4s, as WGSL lays it out.
    #[test]
    fn params_are_vec4s() {
        assert_eq!(std::mem::size_of::<super::Params>() % 16, 0);
        assert_eq!(std::mem::size_of::<super::Params>(), 18 * 16);
    }
}
