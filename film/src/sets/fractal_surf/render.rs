//! WW2 film world renderer built directly on `fractal_surf::render::Renderer`
//! (reusing the game's world march, chunks, sky, and temporal resolve passes),
//! adding `Shape` (`clip_sdf`) cuts for dams/walls/breaches and `post.wgsl`'s
//! `FX` finish (water, reflections, moon, aircraft, splashes, breach torrent).

use bytemuck::{Pod, Zeroable};
use fractal_surf::look::Look;
use fractal_surf::render::{
    self as base, DEPTH, View as BaseView, WorldLight, fullscreen,
};
use gpu::{Gpu, wgpu};
use std::sync::Arc;
use world_gen::explore::view::View as WorldView;

/// The finish's effects (`post.wgsl`): water, moon, aircraft, spotlights,
/// splashes and breach torrent.
pub const FX: usize = 14;

fn post_shader() -> String {
    format!(
        "const DEPTH: f32 = {DEPTH:?};\n{}",
        include_str!("post.wgsl")
    )
}

/// Where a scene cuts the world away: solid only where
/// `dot(p, cut.xyz) < cut.w` and under `top` (metres from the view's
/// origin), so one wall of a world stands over open water.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub cut: [f32; 4],
    pub top: f32,
    /// A breach torn down through the wall's crest: its middle (x, from
    /// the view's origin), half its width, how deep under `top`, and the
    /// crest's thickness. A zero width: none.
    pub breach: [f32; 4],
}

impl Default for Shape {
    fn default() -> Shape {
        Shape {
            cut: [0.0, 0.0, 0.0, 1e9],
            top: 1e9,
            breach: [0.0; 4],
        }
    }
}

impl Shape {
    fn wgsl(&self) -> String {
        let [x, y, z, w] = self.cut;
        let [bx, bw, bd, bt] = self.breach;
        if bw > 0.0 {
            let floor = self.top - bd;
            return format!(
                "fn clip_sdf(p: vec3<f32>) -> f32 {{ let cell = abs(fract(p.x / 170.0) - 0.5) * 170.0; let tower = select(0.0, 24.0, cell < 9.0 && p.z * {z:?} > {w:?} - 26.0); \
                 let face = dot(p, vec3<f32>({x:?}, {y:?}, {z:?})) - {w:?}; \
                 var crest = max(max(face, p.y - {:?} - tower), {w:?} - {bt:?} - p.z * {z:?}); \
                 let ragged = {bw:?} + (p.y - {floor:?}) * 0.55 + 5.0 * sin(p.y * 0.21 + p.z * 0.05) + 3.0 * sin(p.y * 0.67 + 1.3); \
                 let notch = max(abs(p.x - {bx:?}) - ragged, {floor:?} + 2.0 * sin(p.x * 0.13) - p.y); \
                 crest = max(crest, -notch); \
                 let behind = max(p.z * {z:?} - ({w:?} - {bt:?}), p.y - {floor:?} + 1.5); \
                 return min(crest, behind); }}\n",
                self.top
            );
        }
        format!(
            "fn clip_sdf(p: vec3<f32>) -> f32 {{ let cell = abs(fract(p.x / 170.0) - 0.5) * 170.0; let tower = select(0.0, 24.0, cell < 9.0 && p.z * {z:?} > {w:?} - 26.0); return max(dot(p, vec3<f32>({x:?}, {y:?}, {z:?})) - {w:?}, p.y - {:?} - tower); }}\n",
            self.top
        )
    }
}

pub struct View {
    /// Where it is seen from (metres from the view's origin).
    pub eye: view::Eye,
    /// Horizontal field of view, degrees.
    pub fov: f32,
    pub time: f32,
    pub look: Look,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostU {
    head: [[f32; 4]; 9],
    fx: [[f32; 4]; FX],
}

pub struct Renderer {
    inner: base::Renderer,
    blit: wgpu::RenderPipeline,
    blit_bgl: wgpu::BindGroupLayout,
    blit_ubuf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    size: [u32; 2],
    post_bind: Option<([u32; 2], wgpu::BindGroup)>,
    pub fx: [[f32; 4]; FX],
}

impl Renderer {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, size: [u32; 2], shape: Shape) -> Renderer {
        let device = &gpu.device;
        let mut inner = base::Renderer::new(gpu, format, size);
        inner.set_clip(shape.wgsl());
        let blit_bgl = gpu::post::layout(
            device,
            "film fractal finish",
            &[
                gpu::post::uniform_in(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                gpu::post::picture(1, true),
                gpu::post::sampler(2),
            ],
        );
        let module = gpu::wgsl::module(device, "film fractal finish", &[&post_shader()]);
        let blit = fullscreen(
            device,
            "film fractal finish",
            &module,
            &[&blit_bgl],
            format,
            None,
        );
        let blit_ubuf =
            gpu::post::uniform_buffer(device, "film fractal finish", std::mem::size_of::<PostU>() as u64);
        let sampler = gpu::post::sampler_linear(device, "film fractal linear");
        Renderer {
            inner,
            blit,
            blit_bgl,
            blit_ubuf,
            sampler,
            size,
            post_bind: None,
            fx: [[0.0; 4]; FX],
        }
    }

    pub fn set_seen(&mut self, seen: Arc<WorldView>) {
        self.inner.seen = Some(seen);
    }

    pub fn set_light(&mut self, light: WorldLight) {
        self.inner.light = Some(light);
    }

    pub fn light(&self) -> Option<WorldLight> {
        self.inner.light
    }

    pub fn chunk_put(
        &mut self,
        gpu: &Gpu,
        key: world_gen::explore::ChunkKey,
        corner: glam::DVec3,
        mesh: &world_gen::art::ColoredMesh,
        family: world_gen::art::MaterialFamily,
    ) {
        self.inner.chunk_put(gpu, key, corner, mesh, family);
    }

    pub fn world_ready(&mut self, gpu: &Gpu) -> bool {
        self.inner.world_ready(gpu)
    }

    pub fn resize(&mut self, gpu: &Gpu, size: [u32; 2]) {
        self.size = size;
        self.post_bind = None;
        self.inner.resize(gpu, size);
    }

    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        v: &View,
    ) {
        let bv = BaseView {
            eye: v.eye,
            fov: v.fov,
            pulse: 0.0,
            time: v.time,
            look: v.look,
        };
        let Some(scene_view) = self.inner.draw_scene(gpu, encoder, &bv) else {
            return;
        };
        let window = self.size.map(|x| x.max(1));
        if self.post_bind.as_ref().is_none_or(|(sz, _)| *sz != window) {
            let bind = gpu::post::bind(
                &gpu.device,
                "film fractal finish",
                &self.blit_bgl,
                &[
                    self.blit_ubuf.as_entire_binding(),
                    wgpu::BindingResource::TextureView(scene_view),
                    wgpu::BindingResource::Sampler(&self.sampler),
                ],
            );
            self.post_bind = Some((window, bind));
        }
        let l = self.inner.light.unwrap_or(WorldLight {
            sun: v.look.sun,
            sun_col: v.look.sun_col * 3.0,
            fill_col: v.look.zenith * 2.0,
            ambient: (v.look.horizon + v.look.zenith) * 0.5,
            zenith: v.look.zenith,
            horizon: v.look.horizon,
            ground: v.look.horizon * 0.5,
            env: 0.0,
            haze: v.look.horizon,
            fog_end: 6_000.0,
            saturation: 1.0,
            contrast: 1.0,
            balance: glam::Mat3::IDENTITY,
            sky: [[0.0; 4]; 8],
        });
        let full = window.map(|x| x as f32);
        let sight = bv.sight(full[0] / full[1]);
        let b = l.balance.to_cols_array_2d();
        let post = PostU {
            head: [
                [full[0], full[1], 0.0, v.time],
                [1.0, l.saturation, l.contrast, 0.0],
                [b[0][0], b[0][1], b[0][2], 1.0],
                [b[1][0], b[1][1], b[1][2], 0.0],
                [b[2][0], b[2][1], b[2][2], 0.0],
                sight.eye.extend(sight.tan).to_array(),
                sight.fwd.extend(0.0).to_array(),
                sight.right.extend(0.0).to_array(),
                sight.up.extend(0.0).to_array(),
            ],
            fx: self.fx,
        };
        gpu.queue
            .write_buffer(&self.blit_ubuf, 0, bytemuck::bytes_of(&post));
        if let Some((_, bind)) = &self.post_bind {
            let mut p = gpu::post::pass(encoder, "finish", target, Some(wgpu::Color::BLACK));
            p.set_pipeline(&self.blit);
            p.set_bind_group(0, bind, &[]);
            p.draw(0..3, 0..1);
        }
    }

    pub fn submit(&mut self, gpu: &Gpu, encoder: wgpu::CommandEncoder) {
        self.inner.submit(gpu, encoder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaders_validate() -> Result<(), String> {
        let intact = Shape {
            cut: [0.0, 0.0, 1.0, -1700.0],
            top: 80.0,
            breach: [0.0; 4],
        }
        .wgsl();
        let breached = Shape {
            cut: [0.0, 0.0, 1.0, -1700.0],
            top: 80.0,
            breach: [0.0, 42.0, 52.0, 45.0],
        }
        .wgsl();
        for (name, src) in [
            ("world intact", base::world_shader_clipped(&intact)),
            ("world breached", base::world_shader_clipped(&breached)),
            ("chunks intact", base::chunk_shader_clipped(Some(&intact))),
            ("chunks breached", base::chunk_shader_clipped(Some(&breached))),
            ("post", post_shader()),
        ] {
            gpu::wgsl::check(&gpu::wgsl::join(&[&src]))
                .map_err(|e| format!("{name} WGSL failed:\n{e}"))?;
        }
        Ok(())
    }
}
