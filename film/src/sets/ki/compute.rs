//! LERNEN's GPU compute layer: a scene may run at scale on the GPU. Its
//! Compute records compute passes each frame, keeps the state the scene's
//! fragment shader draws in one storage buffer (`gstate`, binding 2, read
//! with G(i) in WGSL), and writes its metrics into the first eight floats of
//! a small buffer (loss, accuracy, step, event, extra[4]), which is read
//! back each frame (a frame late) for the uniform and published for the
//! score (`live`).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use gpu::Gpu;

use super::sim::Metrics;

pub trait Compute: Send {
    /// Makes pipelines and buffers on `gpu`.
    fn open(&mut self, gpu: &Gpu) -> Result<(), String>;
    /// Runs the simulation on to `t` seconds of a shot `len` long: records
    /// compute passes into `encoder` (the frame submits it before drawing).
    /// Stepping to an earlier `t` than the last should start over.
    fn step(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32);
    /// The state the fragment shader reads as `gstate` (STORAGE usage), if opened.
    fn state(&self) -> Option<&wgpu::Buffer>;
    /// Eight or more floats: loss, accuracy, step, event, extra[4]
    /// (STORAGE | COPY_SRC usage), if opened.
    fn metrics(&self) -> Option<&wgpu::Buffer>;
}

/// A compiled compute pipeline paired with its group-0 bind group.
pub struct Pass {
    pub pipe: wgpu::ComputePipeline,
    pub bind: wgpu::BindGroup,
}

/// Makes a compute pipeline from WGSL `src` and its entry point, with an
/// automatic layout (read it back with `get_bind_group_layout(0)`).
pub fn pipeline(gpu: &Gpu, label: &str, src: &str, entry: &str) -> wgpu::ComputePipeline {
    let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(src.into()),
    });
    gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(label),
        layout: None,
        module: &module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    })
}

/// A storage buffer of `floats` floats, zeroed, for compute and drawing.
pub fn storage(gpu: &Gpu, label: &str, floats: usize) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (floats.max(4) * 4) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

/// A storage buffer of `floats` floats initialized with `init` (if non-empty).
pub fn buffer(gpu: &Gpu, label: &str, floats: usize, init: &[f32]) -> wgpu::Buffer {
    let b = storage(gpu, label, floats);
    if !init.is_empty() {
        gpu.queue.write_buffer(&b, 0, bytemuck::cast_slice(init));
    }
    b
}

/// Binds explicit entries on a pipeline's auto layout (group 0).
pub fn bind_entries(gpu: &Gpu, label: &str, pipe: &wgpu::ComputePipeline, entries: &[wgpu::BindGroupEntry]) -> wgpu::BindGroup {
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout: &pipe.get_bind_group_layout(0),
        entries,
    })
}

/// Binds `bufs` to bindings `0..bufs.len()` on a pipeline's auto layout.
pub fn bind_group(gpu: &Gpu, label: &str, pipe: &wgpu::ComputePipeline, bufs: &[&wgpu::Buffer]) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> = bufs
        .iter()
        .enumerate()
        .map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() })
        .collect();
    bind_entries(gpu, label, pipe, &entries)
}

/// Binds `(binding, buffer)` pairs on a pipeline's auto layout.
pub fn bind_slots(gpu: &Gpu, label: &str, pipe: &wgpu::ComputePipeline, bufs: &[(u32, &wgpu::Buffer)]) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> = bufs
        .iter()
        .map(|&(binding, b)| wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() })
        .collect();
    bind_entries(gpu, label, pipe, &entries)
}

/// Makes one `Pass` per entry of `src` using auto layout, binding `bufs` to `0..bufs.len()`.
pub fn passes_auto(gpu: &Gpu, label: &str, src: &str, entries: &[&str], bufs: &[&wgpu::Buffer]) -> Vec<Pass> {
    let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(src.into()),
    });
    entries
        .iter()
        .map(|e| {
            let pipe = gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: None,
                module: &module,
                entry_point: Some(e),
                compilation_options: Default::default(),
                cache: None,
            });
            let bind = bind_group(gpu, label, &pipe, bufs);
            Pass { pipe, bind }
        })
        .collect()
}

/// Makes one `Pass` per entry of `src`, all sharing one explicit read-write
/// storage bind group layout over `bufs` (bindings `0..bufs.len()`).
pub fn passes_rw(gpu: &Gpu, label: &str, src: &str, entries: &[&str], bufs: &[&wgpu::Buffer]) -> Vec<Pass> {
    let le: Vec<wgpu::BindGroupLayoutEntry> = (0..bufs.len() as u32)
        .map(|i| wgpu::BindGroupLayoutEntry {
            binding: i,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        })
        .collect();
    let bgl = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &le,
    });
    let pl = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(&bgl)],
        immediate_size: 0,
    });
    let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(src.into()),
    });
    let ge: Vec<wgpu::BindGroupEntry> = bufs
        .iter()
        .enumerate()
        .map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() })
        .collect();
    entries
        .iter()
        .map(|e| {
            let pipe = gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                module: &module,
                entry_point: Some(e),
                compilation_options: Default::default(),
                cache: None,
            });
            let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &bgl,
                entries: &ge,
            });
            Pass { pipe, bind }
        })
        .collect()
}

/// Dispatches `pass` with workgroups `(x.max(1), y.max(1), z.max(1))`.
pub fn run(enc: &mut wgpu::CommandEncoder, pass: &Pass, x: u32, y: u32, z: u32) {
    let mut cp = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: None });
    cp.set_pipeline(&pass.pipe);
    cp.set_bind_group(0, &pass.bind, &[]);
    cp.dispatch_workgroups(x.max(1), y.max(1), z.max(1));
}

/// Dispatches an optional `Pass` in 2D `(x, y, 1)`.
pub fn run_opt(enc: &mut wgpu::CommandEncoder, pass: Option<&Pass>, x: u32, y: u32) {
    if let Some(p) = pass {
        run(enc, p, x, y, 1);
    }
}

/// Writes `Metrics` into the first 8 floats of a metrics storage buffer.
pub fn write_metrics(gpu: &Gpu, buf: &wgpu::Buffer, m: Metrics) {
    let raw = [m.loss, m.accuracy, m.step, m.event, m.extra[0], m.extra[1], m.extra[2], m.extra[3]];
    gpu.queue.write_buffer(buf, 0, bytemuck::cast_slice(&raw));
}

static LIVE: Mutex<Option<HashMap<String, (Instant, Metrics)>>> = Mutex::new(None);

/// Publishes the metrics a shot ("ki.backprop") measured just now.
pub fn publish(shot: &str, m: Metrics) {
    if let Ok(mut live) = LIVE.lock() {
        let map = live.get_or_insert_with(HashMap::new);
        let now = Instant::now();
        if let Some(entry) = map.get_mut(shot) {
            *entry = (now, m);
        } else {
            map.insert(shot.to_string(), (now, m));
        }
    }
}

/// The metrics a shot measured on the GPU in the last half second, if any:
/// what the score hears for a scene that trains on the GPU.
pub fn live(shot: &str) -> Option<Metrics> {
    let live = LIVE.lock().ok()?;
    let (at, m) = live.as_ref()?.get(shot)?;
    (at.elapsed().as_secs_f32() < 0.5).then_some(*m)
}
