//! LERNEN's GPU compute layer: a scene may train at scale on the GPU. Its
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
    /// Runs the learning on to `t` seconds of a shot `len` long: records
    /// compute passes into `encoder` (the frame submits it before drawing).
    /// Stepping to an earlier `t` than the last should start over.
    fn step(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32);
    /// The state the fragment shader reads as `gstate` (STORAGE usage).
    fn state(&self) -> &wgpu::Buffer;
    /// Eight or more floats: loss, accuracy, step, event, extra[4]
    /// (STORAGE | COPY_SRC usage).
    fn metrics(&self) -> &wgpu::Buffer;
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

static LIVE: Mutex<Option<HashMap<String, (Instant, Metrics)>>> = Mutex::new(None);

/// Publishes the metrics a shot ("ki.backprop") measured just now.
pub fn publish(shot: &str, m: Metrics) {
    if let Ok(mut live) = LIVE.lock() {
        live.get_or_insert_with(HashMap::new).insert(shot.to_string(), (Instant::now(), m));
    }
}

/// The metrics a shot measured on the GPU in the last half second, if any:
/// what the score hears for a scene that trains on the GPU.
pub fn live(shot: &str) -> Option<Metrics> {
    let live = LIVE.lock().ok()?;
    let (at, m) = live.as_ref()?.get(shot)?;
    (at.elapsed().as_secs_f32() < 0.5).then_some(*m)
}
