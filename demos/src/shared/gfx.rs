//! Shared GPU bind-group and `engine::gfx::Frame` helpers across demos.

use engine::gfx::{self, Gpu};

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
    let layout = gpu
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: layout_entries,
        });
    let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout: &layout,
        entries: &gfx::entries(resources),
    });
    (layout, group)
}
