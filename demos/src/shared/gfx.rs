//! Shared GPU bind-group and `engine::gfx::Frame` helpers across demos.

use engine::gfx::Gpu;

/// Implement [`engine::gfx::Frame`] for a frame struct with `stage`, `post`, and `glyphs` fields.
#[macro_export]
macro_rules! impl_frame {
    ($ty:ty) => {
        impl engine::gfx::Frame for $ty {
            fn stage(&self) -> &engine::gfx::Stage {
                &self.stage
            }
            fn post(&mut self) -> &mut engine::gfx::PostU {
                &mut self.post
            }
            fn glyphs(&self) -> &[engine::gfx::Glyph] {
                &self.glyphs
            }
        }
    };
}

/// Create a matching `BindGroupLayout` and `BindGroup` in one call.
pub fn bind_group(
    gpu: &Gpu,
    label: &str,
    layout_entries: &[wgpu::BindGroupLayoutEntry],
    resources: &[wgpu::BindingResource<'_>],
) -> (wgpu::BindGroupLayout, wgpu::BindGroup) {
    let layout = engine::gpu::post::layout(&gpu.device, label, layout_entries);
    let group = engine::gpu::post::bind(&gpu.device, label, &layout, resources);
    (layout, group)
}
