//! The sky: hyper-surf's fractal skies (`sky.wgsl`) painted into a map of
//! every direction a band a frame, and shown in the scene wherever the far
//! world met nothing (`skyfill.wgsl`).

use gpu::{Gpu, wgpu};

/// The map: longitude across, latitude down.
pub const SIZE: [u32; 2] = [2048, 1024];
/// Bands the map is painted in, one a frame (the sky moves slowly: all of
/// it is painted again about once a second).
const BANDS: u32 = 64;

/// What `sky.wgsl` reads.
pub type SkyU = [[f32; 4]; 11];

pub struct SkyPass {
    paint: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    bind: wgpu::BindGroup,
    map: wgpu::TextureView,
    fill: wgpu::RenderPipeline,
    fill_bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    clamp: wgpu::Sampler,
    band: u32,
    /// Bands still to paint of a sky that changed.
    owed: u32,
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
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky"),
            size: std::mem::size_of::<SkyU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sky"),
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ubuf.as_entire_binding(),
            }],
        });
        let map = gpu::texture(
            device,
            "sky map",
            SIZE,
            1,
            format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let fill_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky fill"),
            entries: &[
                texture(0),
                texture(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let clamp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("far"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let source = format!(
            "const SKY_SIZE: vec2<f32> = vec2<f32>({}.0, {}.0);\n{}",
            SIZE[0],
            SIZE[1],
            include_str!("sky.wgsl")
        );
        let paint = crate::sets::fractal_surf::render::fullscreen(
            device,
            "fractal surf sky",
            &module("sky", &source),
            &[&bgl],
            format,
            None,
        );
        let fill = crate::sets::fractal_surf::render::fullscreen(
            device,
            "fractal surf sky fill",
            &module("sky fill", fill_source),
            &[camera, &fill_bgl],
            format,
            // Only where the chunks left the view open (it is drawn
            // at the far plane, after them).
            Some(wgpu::DepthStencilState {
                format: crate::sets::fractal_surf::chunkpass::DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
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
            band: 0,
            owed: 0,
        }
    }

    /// The bind group showing the sky over `far` (the resolved far world).
    pub fn over(&self, device: &wgpu::Device, far: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sky fill"),
            layout: &self.fill_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(far),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.map),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.clamp),
                },
            ],
        })
    }

    /// Paints this frame's band of the map (all of it when `whole`).
    pub fn paint(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        u: &SkyU,
        whole: bool,
        clock: &mut gpu::FrameClock,
    ) {
        gpu.queue
            .write_buffer(&self.ubuf, 0, bytemuck::cast_slice(u));
        let mut p = clock.render_pass(
            encoder,
            "sky paint",
            &wgpu::RenderPassDescriptor {
                label: Some("sky"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.map,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            },
        );
        // A band a frame; a sky that has changed (`whole`), the first one
        // too, is painted through in eight frames, an eighth of the map
        // each, never the whole map in one submission.
        let rows = SIZE[1] / BANDS;
        if whole {
            self.owed = BANDS;
        }
        let bands = (BANDS / 8).min(self.owed).max(1).min(BANDS - self.band);
        p.set_scissor_rect(0, self.band * rows, SIZE[0], rows * bands);
        self.band = (self.band + bands) % BANDS;
        self.owed = self.owed.saturating_sub(bands);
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
