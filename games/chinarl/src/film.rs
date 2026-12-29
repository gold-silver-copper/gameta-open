//! The same walk filmed in any look, with no window: a video through the
//! system's `ffmpeg`, or single frames as PNG.

use crate::glyphs::Type;
use crate::look::Look;
use crate::render::Render;
use crate::scene::{SIZE, Scene};
use crate::story::{LONG, Sky, Story};
use gpu::{Gpu, Options, Picture};
use seed::num::smoothstep;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

const RATE: u32 = 30;
/// The world every look is filmed in.
const SEED: u64 = 8;

/// Films `look` into `dir`: `KEY.mp4`, or with `shots` (seconds) only
/// those frames, as `KEY-SECONDS.png`.
pub fn film(look: &'static Look, dir: &Path, shots: &[f32]) -> Result<(), String> {
    let gpu = Gpu::headless(&Options::default())?;
    let size = SIZE.map(|v| v as u32);
    let picture = Picture::new(&gpu, size);
    let mut render = Render::new(&gpu, picture.format());
    let mut glyphs = Type::default();
    let mut scene = Scene::default();
    let mut story = Story::new(SEED);
    let mut video = shots
        .is_empty()
        .then(|| encoder(look, dir, size))
        .transpose()?;
    let frames = (LONG * RATE as f32) as u32;
    let began = std::time::Instant::now();
    for i in 0..frames {
        let now = i as f32 / RATE as f32;
        story.play(now);
        let title = 1.0 - smoothstep(2.2, 2.9, now);
        scene.build(
            &story.world,
            Sky::filmed(now),
            look,
            &mut glyphs,
            now,
            title,
        );
        let shot = shots
            .iter()
            .find(|t| (*t * RATE as f32).round() as u32 == i);
        if video.is_none() && shot.is_none() {
            continue;
        }
        let whole = [0.0, 0.0, SIZE[0], SIZE[1]];
        render.draw(&gpu, look, &scene, &mut glyphs, &picture.view, whole)?;
        if let Some(video) = &mut video {
            let to = video.stdin.as_mut().ok_or("ffmpeg takes no input")?;
            to.write_all(&picture.pixels(&gpu)?)
                .map_err(|e| format!("ffmpeg: {e}"))?;
        } else if let Some(t) = shot {
            let path = dir.join(format!("{}-{t:04.1}.png", look.key));
            std::fs::write(&path, picture.png(&gpu)?)
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    if let Some(mut video) = video {
        drop(video.stdin.take());
        let ended = video.wait().map_err(|e| format!("ffmpeg: {e}"))?;
        if !ended.success() {
            return Err(format!("ffmpeg: {ended}"));
        }
    }
    println!(
        "{}: {frames} frames in {:.1} s",
        look.key,
        began.elapsed().as_secs_f32()
    );
    Ok(())
}

fn encoder(look: &Look, dir: &Path, [w, h]: [u32; 2]) -> Result<std::process::Child, String> {
    Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
        ])
        .args([
            "-s",
            &format!("{w}x{h}"),
            "-r",
            &RATE.to_string(),
            "-i",
            "-",
        ])
        .args(["-c:v", "libx264", "-preset", "medium", "-crf", "16"])
        .args([
            "-vf",
            "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
        ])
        .args([
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
        ])
        .args(["-movflags", "+faststart"])
        .arg(dir.join(format!("{}.mp4", look.key)))
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start ffmpeg: {e}"))
}
