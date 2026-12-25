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
    let raw = gpu::Gpu::headless(&gfx::gpu_options(D::NAME)).map_err(|e| e.0)?;
    let gpu = gfx::Gpu::from_gpu(&raw);
    let held = || {
        gpu.device
            .generate_allocator_report()
            .map_or(0, |r| r.total_allocated_bytes)
    };
    let base = held();
    let mut peak = base;
    let mut problems = Vec::new();
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut demo = D::load()?;
    let mut scene = demo.scene(&gpu)?;
    let pic = gpu::Picture::new(&raw, size);
    let size = pic.size();
    let mut r = Renderer::new(&gpu, pic.format(), D::LOOK);
    if let Some(e) = gpu::block_on(scope.pop())? {
        problems.push(format!("{}: building: {e}", D::NAME));
    }
    let tempo = D::SCORE.tempo();
    let length = music::length(D::SCORE);
    for start in D::scene_starts() {
        let t = (start + 1.5).min(length);
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        for wt in warmup_times(scene.warmup(), t) {
            let mut warm = demo.frame(tempo.clock(wt), size, &[0.0; music::BANDS]);
            D::render(&mut r, &mut scene, &mut warm, size, &pic.view);
        }
        let mut frame = demo.frame(tempo.clock(t), size, &music::offline_levels(D::SCORE, t));
        D::render(&mut r, &mut scene, &mut frame, size, &pic.view);
        let bytes = pic.pixels(&raw).map_err(|e| e.0)?;
        if let Some(e) = gpu::block_on(scope.pop())? {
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
    drop((scene, r, demo, pic));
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
