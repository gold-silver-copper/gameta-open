//! GPU pipelines, procedural embroidery textures, and scene passes for RUSHNYK.
//!
//! Group 0 is the shared engine view uniform (`package::engine::view::eng`);
//! group 1 holds the demo's uniforms and discrete procedural stitch textures
//! (`kryvulka`, 3-layer crystallographic wallpaper array `p2mm/cmm/p4m`,
//! ceremonial `Derevo Zhyttia` Tree of Life, and stepped Carpathian `kylym`).

use crate::rushnyk::weave::Pattern;
use bytemuck::{Pod, Zeroable};
pub use engine::gfx::LogoU;
use engine::gfx::{
    Frame, Glyph, Gpu, LogoPass, PipeDesc, PostU, Scene, Stage, Views, additive, entries,
    texture_entry, uniform_entry, view_of,
};
use engine::shader::Shaders;

const CLOTH: &str = include_str!("shaders/cloth.wgsl");
const MOTES: &str = include_str!("shaders/motes.wgsl");
const LOGO: &str = include_str!("shaders/logo.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");

pub const TITLE: &str = "RUSHNYK";
pub const MOTE_COUNT: u32 = 140;

/// All shader modules for RUSHNYK.
pub fn shaders() -> Shaders {
    Shaders::new()
        .with_logo(TITLE)
        .with("cloth", CLOTH)
        .with("motes", MOTES)
        .with("logo_z", LOGO_Z)
        .with("logo", LOGO)
}

/// Main cloth/loom shader uniform block (`RushnykU` in `cloth.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct RushnykU {
    /// `mode` (0..4), `scene_t`, `morph_ab` (p2mm->cmm), `morph_bc` (cmm->p4m).
    pub scene: [f32; 4],
    /// `stitch_reveal`, `cells_per_unit`, `billow_amp`, `billow_speed`.
    pub stitch: [f32; 4],
    /// Primary dye RGB + metallic glint strength.
    pub pal_a: [f32; 4],
    /// Secondary charcoal/indigo RGB + thread contrast.
    pub pal_b: [f32; 4],
    /// Ochre/saffron dye RGB + gold emissive boost.
    pub pal_c: [f32; 4],
    /// Carpathian pine green RGB + linen warmth.
    pub pal_d: [f32; 4],
    /// Ivory/pearl highlight RGB + reserved.
    pub pal_e: [f32; 4],
    /// Unbleached homespun linen RGB + exposure.
    pub linen: [f32; 4],
    /// `bass`, `mid`, `high`, `beat_pulse`.
    pub audio: [f32; 4],
    /// `pan_x`, `pan_y`, `scroll_speed`, `twilight_amt`.
    pub env: [f32; 4],
}

impl Default for RushnykU {
    fn default() -> RushnykU {
        RushnykU {
            scene: [0.0, 0.0, 0.0, 0.0],
            stitch: [1.2, 26.0, 0.05, 1.0],
            pal_a: [0.48, 0.015, 0.022, 1.0],
            pal_b: [0.014, 0.011, 0.014, 1.0],
            pal_c: [0.68, 0.30, 0.025, 0.5],
            pal_d: [0.028, 0.12, 0.045, 1.0],
            pal_e: [0.85, 0.78, 0.64, 0.0],
            linen: [0.64, 0.54, 0.39, 1.1],
            audio: [0.0; 4],
            env: [0.0; 4],
        }
    }
}

/// Floating sunlit linen dust & Carpathian twilight motes (`MotesU` in `motes.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, Default)]
pub struct MotesU {
    /// `alpha`, `size` (1080p px), `drift_speed`, `pulse`.
    pub style: [f32; 4],
    /// `tint` RGB, `spread` radius.
    pub colour: [f32; 4],
}

/// Per-frame scene description handed to the shared engine renderer.
pub struct FrameDesc {
    pub stage: Stage,
    pub cloth: RushnykU,
    pub motes: Option<MotesU>,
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

/// CPU-generated procedural stitch textures uploaded once at scene creation.
pub struct Inputs<'a> {
    pub kryvulka: &'a Pattern,
    pub wall_p2mm: &'a Pattern,
    pub wall_cmm: &'a Pattern,
    pub wall_p4m: &'a Pattern,
    pub tree: &'a Pattern,
    pub kylym: &'a Pattern,
}

pub struct Gfx {
    cloth_pipe: wgpu::RenderPipeline,
    cloth_buf: wgpu::Buffer,
    cloth_group: wgpu::BindGroup,
    motes_pipe: wgpu::RenderPipeline,
    motes_buf: wgpu::Buffer,
    motes_group: wgpu::BindGroup,
    logo: LogoPass,
}

fn upload_pattern_2d(gpu: &Gpu, label: &str, pat: &Pattern) -> wgpu::Texture {
    let extent = wgpu::Extent3d {
        width: pat.width.max(1),
        height: pat.height.max(1),
        depth_or_array_layers: 1,
    };
    let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    gpu.queue.write_texture(
        tex.as_image_copy(),
        pat.bytes(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(pat.width * 4),
            rows_per_image: Some(pat.height),
        },
        extent,
    );
    tex
}

fn upload_wall_array(gpu: &Gpu, layers: [&Pattern; 3]) -> wgpu::Texture {
    let w = layers[0].width.max(1);
    let h = layers[0].height.max(1);
    let extent = wgpu::Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 3,
    };
    let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("wallpaper_array"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (idx, pat) in layers.iter().enumerate() {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: idx as u32,
                },
                aspect: wgpu::TextureAspect::All,
            },
            pat.bytes(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
    }
    tex
}

impl Gfx {
    pub fn new(gpu: &Gpu, data: &Inputs<'_>) -> Result<Gfx, String> {
        let shaders = shaders();
        let fs = wgpu::ShaderStages::FRAGMENT;
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let d2a = wgpu::TextureViewDimension::D2Array;

        let tex_kryvulka = upload_pattern_2d(gpu, "kryvulka", data.kryvulka);
        let tex_wall = upload_wall_array(gpu, [data.wall_p2mm, data.wall_cmm, data.wall_p4m]);
        let tex_tree = upload_pattern_2d(gpu, "derevo_zhyttia", data.tree);
        let tex_kylym = upload_pattern_2d(gpu, "kylym", data.kylym);

        let v_kryvulka = view_of(&tex_kryvulka, d2);
        let v_wall = view_of(&tex_wall, d2a);
        let v_tree = view_of(&tex_tree, d2);
        let v_kylym = view_of(&tex_kylym, d2);

        let cloth_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("cloth"),
                entries: &[
                    uniform_entry(0, fs, false, std::mem::size_of::<RushnykU>() as u64),
                    texture_entry(1, fs, d2),
                    texture_entry(2, fs, d2a),
                    texture_entry(3, fs, d2),
                    texture_entry(4, fs, d2),
                ],
            });
        let cloth_buf = gpu.empty(
            "cloth_u",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<RushnykU>() as u64,
        );
        let cloth_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cloth"),
            layout: &cloth_layout,
            entries: &entries(&[
                cloth_buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&v_kryvulka),
                wgpu::BindingResource::TextureView(&v_wall),
                wgpu::BindingResource::TextureView(&v_tree),
                wgpu::BindingResource::TextureView(&v_kylym),
            ]),
        });
        let cloth_pl = gpu.layout("cloth", &[&cloth_layout]);
        let cloth_mod = shaders.module(gpu, "cloth");
        let cloth_pipe = gpu.pipeline(PipeDesc::scene(
            gpu,
            "cloth",
            &cloth_pl,
            &cloth_mod,
            "vs_cloth",
            "fs_cloth",
        ));

        let motes_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("motes"),
                entries: &[uniform_entry(
                    0,
                    vf,
                    false,
                    std::mem::size_of::<MotesU>() as u64,
                )],
            });
        let motes_buf = gpu.empty(
            "motes_u",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<MotesU>() as u64,
        );
        let motes_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("motes"),
            layout: &motes_layout,
            entries: &entries(&[motes_buf.as_entire_binding()]),
        });
        let motes_pl = gpu.layout("motes", &[&motes_layout]);
        let motes_mod = shaders.module(gpu, "motes");
        let motes_pipe = gpu.pipeline(PipeDesc {
            blend: additive(),
            ..PipeDesc::scene(gpu, "motes", &motes_pl, &motes_mod, "vs_mote", "fs_mote")
        });

        let logo_mod = shaders.module(gpu, "logo");
        let logo = LogoPass::new(gpu, &logo_mod);

        Ok(Gfx {
            cloth_pipe,
            cloth_buf,
            cloth_group,
            motes_pipe,
            motes_buf,
            motes_group,
            logo,
        })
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
            .write_buffer(&self.cloth_buf, 0, bytemuck::bytes_of(&frame.cloth));
        if let Some(m) = &frame.motes {
            gpu.queue
                .write_buffer(&self.motes_buf, 0, bytemuck::bytes_of(m));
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
        views.bind(pass, 0, [0.0, 1.0]);
        pass.set_pipeline(&self.cloth_pipe);
        pass.set_bind_group(1, &self.cloth_group, &[]);
        pass.draw(0..3, 0..1);

        if frame.motes.is_some_and(|m| m.style[0] > 0.001) {
            pass.set_pipeline(&self.motes_pipe);
            pass.set_bind_group(1, &self.motes_group, &[]);
            pass.draw(0..6, 0..MOTE_COUNT);
        }

        if frame.logo.is_some_and(|l| l.a[0] > 0.001) {
            views.bind_frame(pass);
            self.logo.draw(pass, true);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shaders_are_valid() {
        engine::shader::validate(&super::shaders(), &["cloth", "motes", "logo"]).unwrap();
    }
}
