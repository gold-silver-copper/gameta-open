//! Wind particles on a fed u/v field ([`super::surface::Grid`] of two
//! channels, m/s east and north): stepped on the GPU along the wind and
//! drawn as streamlines through the shared projection. The count follows
//! the frame's quality.

use super::surface::Grid;
use super::{Feed, GeoGpu, GeoLayer, Prepare};
use crate::gfx::{
    Gpu, PipeDesc, additive, entries, halves, linear_sampler, sampler_entry, storage_entry,
    texture_entry, uniform_entry,
};
use bytemuck::{Pod, Zeroable};
use std::any::Any;
use std::sync::Arc;

/// The most particles a layer holds.
pub const MAX: u32 = 65_536;
const SEGS: u32 = 7;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WindU {
    look: [f32; 4],
    bounds: [f32; 4],
    p: [f32; 4],
}

pub struct Wind {
    step: wgpu::ComputePipeline,
    pipe: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    parts: wgpu::Buffer,
    cs_layout: wgpu::BindGroupLayout,
    draw_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    groups: Option<(wgpu::BindGroup, wgpu::BindGroup)>,
    fed: Option<Arc<Grid>>,
    bounds: [f32; 4],
    count: u32,
    /// Sim seconds a real second, the speed colours top out at (m/s),
    /// brightness, the altitude drawn at (m).
    pub speedup: f32,
    pub top_speed: f32,
    pub brightness: f32,
    pub alt_m: f32,
}

impl Wind {
    pub fn new(gpu: &Gpu, geo: &GeoGpu) -> Wind {
        let c = wgpu::ShaderStages::COMPUTE;
        let v = wgpu::ShaderStages::VERTEX;
        let d2 = wgpu::TextureViewDimension::D2;
        let size = std::mem::size_of::<WindU>() as u64;
        let layout = |label, vis: wgpu::ShaderStages, rw: bool| {
            gpu.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(label),
                    entries: &[
                        uniform_entry(0, vis | wgpu::ShaderStages::FRAGMENT, false, size),
                        texture_entry(1, vis, d2),
                        sampler_entry(2, vis, wgpu::SamplerBindingType::Filtering),
                        storage_entry(3, vis, !rw),
                    ],
                })
        };
        let cs_layout = layout("wind step", c, true);
        let draw_layout = layout("wind", v, false);
        let lib = super::shaders();
        let cs_module = lib.module(gpu, "geo::wind_cs");
        let step = gpu
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("wind step"),
                layout: Some(&geo.pipeline_layout(gpu, "wind step", &[&cs_layout])),
                module: &cs_module,
                entry_point: Some("cs_wind"),
                compilation_options: Default::default(),
                cache: None,
            });
        let module = lib.module(gpu, "geo::wind_draw");
        let pl = geo.pipeline_layout(gpu, "wind", &[&draw_layout]);
        let pipe = gpu.pipeline(PipeDesc {
            blend: additive(),
            depth: super::depth(false),
            topology: wgpu::PrimitiveTopology::LineList,
            ..PipeDesc::scene(gpu, "wind", &pl, &module, "vs_wind", "fs_wind")
        });
        let parts = gpu.empty(
            "wind particles",
            wgpu::BufferUsages::STORAGE,
            u64::from(MAX) * 16,
        );
        let sampler = linear_sampler(gpu, true);
        Wind {
            step,
            pipe,
            ubuf: gpu.empty("wind", wgpu::BufferUsages::UNIFORM, size),
            parts,
            cs_layout,
            draw_layout,
            sampler,
            groups: None,
            fed: None,
            bounds: [90.0, -90.0, -180.0, 180.0],
            count: 0,
            speedup: 3000.0,
            top_speed: 60.0,
            brightness: 1.0,
            alt_m: 0.0,
        }
    }

    /// Feeds it a field (u, v m/s in the first two channels).
    pub fn set_field(&mut self, gpu: &Gpu, grid: &Grid) -> Result<(), String> {
        if grid.channels < 2 {
            return Err(format!(
                "wind: a field of {} channel(s), not u and v",
                grid.channels
            ));
        }
        let n = grid.size[0] as usize * grid.size[1] as usize;
        let ch = grid.channels as usize;
        let packed: Vec<f32>;
        let uv: &[f32] = if ch == 2 && grid.values.len() == n * 2 {
            &grid.values
        } else {
            packed = (0..n)
                .flat_map(|i| {
                    [
                        grid.values.get(i * ch).copied().unwrap_or(0.0),
                        grid.values.get(i * ch + 1).copied().unwrap_or(0.0),
                    ]
                })
                .collect();
            &packed
        };
        let tex = gpu.upload(
            "wind field",
            grid.size,
            wgpu::TextureFormat::Rg16Float,
            &halves(uv),
        );
        let view = tex.create_view(&Default::default());
        let group = |layout: &wgpu::BindGroupLayout| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("wind"),
                layout,
                entries: &entries(&[
                    self.ubuf.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&view),
                    wgpu::BindingResource::Sampler(&self.sampler),
                    self.parts.as_entire_binding(),
                ]),
            })
        };
        self.groups = Some((group(&self.cs_layout), group(&self.draw_layout)));
        self.bounds = grid.bounds;
        Ok(())
    }
}

impl GeoLayer for Wind {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        if let Some(Feed::Grid(g)) = cx.feed
            && self.fed.as_ref().is_none_or(|f| !Arc::ptr_eq(f, g))
        {
            if let Err(e) = self.set_field(cx.gpu, g) {
                eprintln!("{e}");
            }
            self.fed = Some(g.clone());
        }
        self.count = cx.frame.quality.particles().min(MAX);
        let u = WindU {
            look: [cx.fade, 2e-4, self.speedup, cx.dt.min(0.1)],
            bounds: self.bounds,
            p: [
                self.count as f32,
                self.top_speed,
                self.brightness,
                self.alt_m,
            ],
        };
        cx.gpu
            .queue
            .write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&u));
        let Some((cs, _)) = &self.groups else {
            return;
        };
        if self.count == 0 {
            return;
        }
        let mut pass = cx.enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("wind step"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.step);
        cx.views.bind_compute(&mut pass, None);
        cx.geo.bind_compute(&mut pass);
        pass.set_bind_group(2, cs, &[]);
        pass.dispatch_workgroups(self.count.div_ceil(64), 1, 1);
        crate::gfx::count_draws(1);
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some((_, group)) = &self.groups else {
            return;
        };
        if self.count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(2, group, &[]);
        pass.draw(0..SEGS * 2, 0..self.count);
        crate::gfx::count_draws(1);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
