//! The headless smoke test every screen shares: build a demo's pipelines
//! on a GPU of its own, render one frame per scene, and check the GPU
//! reported no error and the frame is not black. No picture is compared
//! with another: what a frame looks like may change when it improves. It
//! also says how much GPU memory the demo held at most, and checks the demo
//! gives it all back when it ends (the menu runs every demo on one device).

use crate::app::{Demo, warmup_times};
use crate::gfx::{self, Renderer, Scene};
use crate::music;

/// What went wrong rendering demo `D` headless, one line a problem (empty
/// when every scene rendered something without a GPU error).
pub fn smoke<D: Demo>(size: [u32; 2]) -> Result<Vec<String>, String> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .map_err(|e| format!("no GPU adapter: {e}"))?;
    let gpu = gfx::Gpu::open(&adapter, D::NAME)?;
    let held = || {
        gpu.device
            .generate_allocator_report()
            .map_or(0, |r| r.total_allocated_bytes)
    };
    let base = held();
    let mut peak = base;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut problems = Vec::new();
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut demo = D::load()?;
    let mut scene = demo.scene(&gpu)?;
    let mut r = Renderer::new(&gpu, format, D::LOOK);
    if let Some(e) = pollster::block_on(scope.pop()) {
        problems.push(format!("{}: building: {e}", D::NAME));
    }
    let tex = gpu.texture(
        "smoke",
        size,
        format,
        1,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let view = tex.create_view(&Default::default());
    let row = (size[0] * 4).div_ceil(256) * 256;
    let buf = gpu.empty(
        "smoke",
        wgpu::BufferUsages::MAP_READ,
        u64::from(row * size[1]),
    );
    let tempo = D::SCORE.tempo();
    let length = music::length(D::SCORE);
    for start in D::scene_starts() {
        let t = (start + 1.5).min(length);
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        for wt in warmup_times(scene.warmup(), t) {
            let mut warm = demo.frame(tempo.clock(wt), size, &[0.0; music::BANDS]);
            D::render(&mut r, &mut scene, &mut warm, size, &view);
        }
        let mut frame = demo.frame(tempo.clock(t), size, &music::offline_levels(D::SCORE, t));
        D::render(&mut r, &mut scene, &mut frame, size, &view);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(size[1]),
                },
            },
            wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
        );
        gpu.queue.submit([enc.finish()]);
        let bytes = gfx::read_buffer(&gpu.device, &buf)?;
        if let Some(e) = pollster::block_on(scope.pop()) {
            problems.push(format!("{} at {t:.1}s: {e}", D::NAME));
        }
        peak = peak.max(held());
        let lit = bytes
            .chunks(4)
            .filter(|p| p.iter().take(3).any(|c| *c > 12))
            .count();
        if lit * 1000 < (size[0] * size[1]) as usize {
            problems.push(format!("{} at {t:.1}s: black ({lit} lit pixels)", D::NAME));
        }
    }
    drop((scene, r, demo, view, tex, buf));
    // Resources are freed once the GPU is done with them.
    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    let left = held().saturating_sub(base);
    let mb = |b: u64| b as f64 / 1_048_576.0;
    eprintln!(
        "{}: GPU memory held at most {:.0} MB, {:.1} MB kept after it ended",
        D::NAME,
        mb(peak.saturating_sub(base)),
        mb(left)
    );
    if left > 1_048_576 {
        problems.push(format!(
            "{}: kept {:.1} MB of GPU memory after it ended",
            D::NAME,
            mb(left)
        ));
    }
    Ok(problems)
}
