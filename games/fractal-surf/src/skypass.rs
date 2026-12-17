//! The still sky is painted into a map of all directions once per change,
//! then sampled where the world leaves the view open (`skyfill.wgsl`).

use gpu::{Gpu, wgpu};

/// The map: longitude across, latitude down.
pub const SIZE: [u32; 2] = [2048, 1024];
/// What `sky.wgsl` reads.
pub type SkyU = [[f32; 4]; 8];

pub struct SkyPass {
    paint: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    bind: wgpu::BindGroup,
    map: wgpu::TextureView,
    fill: wgpu::RenderPipeline,
    fill_bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    clamp: wgpu::Sampler,
    painted: Option<SkyU>,
}

impl SkyPass {
    /// `camera`: the layout of the world's camera (group 0 of the fill);
    /// `fill_source`: `air.wgsl` and `skyfill.wgsl`.
    pub fn new(
        device: &wgpu::Device,
        camera: &wgpu::BindGroupLayout,
        fill_source: &str,
        format: wgpu::TextureFormat,
    ) -> SkyPass {
        let module = |label: &str, src: &str| gpu::wgsl::module(device, label, &[src]);
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky"),
            entries: &[gpu::post::uniform(0)],
        });
        let ubuf = gpu::post::uniform_buffer(device, "sky", std::mem::size_of::<SkyU>() as u64);
        let bind = gpu::post::bind(device, "sky", &bgl, &[ubuf.as_entire_binding()]);
        let map = gpu::texture(
            device,
            "sky map",
            SIZE,
            1,
            format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let fill_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky fill"),
            entries: &[
                gpu::post::picture(0, true),
                gpu::post::picture(1, true),
                gpu::post::sampler(2),
                gpu::post::sampler(3),
            ],
        });
        let clamp = gpu::post::sampler_linear(device, "far");
        let source = format!(
            "const SKY_SIZE: vec2<f32> = vec2<f32>({}.0, {}.0);\n{}",
            SIZE[0],
            SIZE[1],
            include_str!("sky.wgsl")
        );
        let paint = crate::render::fullscreen(
            device,
            "fractal surf sky",
            &module("sky", &source),
            &[&bgl],
            format,
            None,
        );
        let fill = crate::render::fullscreen(
            device,
            "fractal surf sky fill",
            &module("sky fill", fill_source),
            &[camera, &fill_bgl],
            format,
            // Only where the chunks left the view open (it is drawn
            // at the far plane, after them).
            Some(gpu::depth::state(false, gpu::depth::NEARER_OR_SAME)),
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sky"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        SkyPass {
            paint,
            ubuf,
            bind,
            map,
            fill,
            fill_bgl,
            sampler,
            clamp,
            painted: None,
        }
    }

    /// The bind group showing the sky over `far` (the resolved far world).
    pub fn over(&self, device: &wgpu::Device, far: &wgpu::TextureView) -> wgpu::BindGroup {
        gpu::post::bind(
            device,
            "sky fill",
            &self.fill_bgl,
            &[
                wgpu::BindingResource::TextureView(far),
                wgpu::BindingResource::TextureView(&self.map),
                wgpu::BindingResource::Sampler(&self.sampler),
                wgpu::BindingResource::Sampler(&self.clamp),
            ],
        )
    }

    /// Publish all directions together: even the first frame after a
    /// landscape change must not contain bands from the previous sky.
    pub fn paint(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        u: &SkyU,
        clock: &mut gpu::FrameClock,
    ) {
        if self.painted.as_ref() == Some(u) {
            return;
        }
        self.painted = Some(*u);
        gpu.queue
            .write_buffer(&self.ubuf, 0, bytemuck::cast_slice(u));
        let mut p = crate::render::pass(
            encoder,
            clock,
            "sky paint",
            &self.map,
            Some(wgpu::Color::BLACK),
            None,
        );
        p.set_pipeline(&self.paint);
        p.set_bind_group(0, &self.bind, &[]);
        p.draw(0..3, 0..1);
    }

    /// Shows the sky in a pass over the scene (the camera's bind group
    /// already set as group 0).
    pub fn show(&self, pass: &mut wgpu::RenderPass<'_>, over: &wgpu::BindGroup) {
        pass.set_pipeline(&self.fill);
        pass.set_bind_group(1, over, &[]);
        pass.draw(0..3, 0..1);
    }
}
