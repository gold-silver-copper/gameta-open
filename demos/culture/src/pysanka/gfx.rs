use bytemuck::{Pod, Zeroable};
use engine::Demo;
use engine::gfx::{
    Frame, Glyph, Gpu, LogoPass, LogoU, PipeDesc, PostU, Scene, Stage, Views, entries,
    uniform_entry,
};
use engine::shader::Shaders;

pub fn shaders() -> Shaders {
    Shaders::new()
        .with_logo(crate::pysanka::Pysanka::TITLE)
        .with("logo_z", "fn dot_z(col:i32,row:i32)->f32{return 0.0;}")
        .with("logo", include_str!("shaders/logo.wgsl"))
        .with("ornament", include_str!("shaders/ornament.wgsl"))
        .with("shell", include_str!("shaders/shell.wgsl"))
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Settings {
    pub orbit: [f32; 4],
    pub work: [f32; 4],
    pub light: [f32; 4],
    pub dyes: [[f32; 4]; 5],
}

pub struct FrameDesc {
    pub stage: Stage,
    pub settings: Settings,
    pub post: PostU,
    pub glyphs: Vec<Glyph>,
    pub logo: Option<LogoU>,
}
impl Frame for FrameDesc {
    fn stage(&self) -> &Stage {
        &self.stage
    }
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
    fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
}

pub struct Gfx {
    pipe: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    buf: wgpu::Buffer,
    logo: LogoPass,
}
impl Gfx {
    pub fn new(gpu: &Gpu) -> Self {
        let shaders = shaders();
        let len = size_of::<Settings>() as u64;
        let buf = gpu.empty("wax", wgpu::BufferUsages::UNIFORM, len);
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("wax"),
                entries: &[uniform_entry(0, wgpu::ShaderStages::FRAGMENT, false, len)],
            });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("wax"),
            layout: &layout,
            entries: &entries(&[buf.as_entire_binding()]),
        });
        let pipe = gpu.pipeline(PipeDesc::scene(
            gpu,
            "shell",
            &gpu.layout("shell", &[&layout]),
            &shaders.module(gpu, "shell"),
            "vs_shell",
            "fs_shell",
        ));
        Self {
            pipe,
            group,
            buf,
            logo: LogoPass::with_blend(
                gpu,
                &shaders.module(gpu, "logo"),
                Some(wgpu::BlendState::ALPHA_BLENDING),
            ),
        }
    }
}
impl Scene for Gfx {
    type Frame = FrameDesc;
    fn prepare(
        &mut self,
        gpu: &Gpu,
        _: &mut wgpu::CommandEncoder,
        _: &Views,
        f: &FrameDesc,
        _: [u32; 2],
    ) {
        gpu.queue
            .write_buffer(&self.buf, 0, bytemuck::bytes_of(&f.settings));
        self.logo.prepare(gpu, f.logo.as_ref());
    }
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, f: &FrameDesc, _: [u32; 2]) {
        views.bind_frame(pass);
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..3, 0..1);
        self.logo.draw(pass, f.logo.is_some());
    }
}
#[test]
fn shaders_link() {
    engine::shader::validate(&shaders(), &["shell", "logo"]).unwrap();
}
