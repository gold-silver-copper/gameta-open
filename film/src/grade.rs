//! The last pass of a film and of the flight: the picture as it is, or as newsreel
//! film (grain, weave, dust, flicker, toning, letterbox); fades to black, white
//! flashes and a dissolve from the shot before. And the screen before it all starts.

use gpu::{Gpu, Paint, Painter, Rect, Surface, rgb};
use window::Ctx;

/// The pass's uniforms.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Grade {
    pub res: [f32; 2],
    pub time: f32,
    pub fade: f32,
    pub sepia: f32,
    pub flash: f32,
    /// Letterbox bars, as a share of the height each.
    pub bars: f32,
    /// How much of the held picture (the shot before) still shows, 0..1.
    pub held: f32,
    pub tint: [f32; 3],
    /// How much of the newsreel's grain, weave and flicker, 0..1; and how much of
    /// its dark corners.
    pub film: f32,
    pub corners: f32,
    pub pad: [f32; 3],
}

pub const SHADER: &str = r#"
struct G { res: vec2<f32>, time: f32, fade: f32, sepia: f32, flash: f32, bars: f32, held: f32, tint: vec3<f32>, film: f32, corners: f32 };
@group(0) @binding(0) var<uniform> g: G;
@group(0) @binding(1) var pic: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
@group(0) @binding(3) var before: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return fullscreen(i); }

fn h1(x: f32) -> f32 { return fract(sin(x * 127.1) * 43758.5453); }
fn h2(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453); }

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv0 = frag.xy / g.res;
    let fr = floor(g.time * 24.0);
    // The gate weave: the whole frame shifts a little, each film frame.
    let weave = vec2<f32>(h1(fr) - 0.5, h1(fr + 1.0) - 0.5) * vec2<f32>(0.0015, 0.0025) * g.film;
    let uv = uv0 + weave;
    var c = mix(textureSampleLevel(pic, smp, uv, 0.0).rgb, textureSampleLevel(before, smp, uv, 0.0).rgb, g.held);
    let grey = dot(c, vec3<f32>(0.3, 0.59, 0.11));
    c = mix(c, grey * g.tint, g.sepia);
    // Grain, scratches, dust and flicker, stronger the older the grade.
    let old = (0.35 + 0.65 * g.sepia) * g.film;
    c += (h2(frag.xy + fr * 17.0) - 0.5) * 0.07 * old;
    c -= vec3<f32>(0.7) * step(0.99975, h2(floor(frag.xy / 3.0) + fr)) * old;
    c *= 1.0 - 0.06 * old * h1(fr * 7.0);
    let v = uv0 * (1.0 - uv0);
    c *= mix(1.0, pow(clamp(v.x * v.y * 16.0, 0.0, 1.0), 0.3), g.corners);
    c = c * g.fade + vec3<f32>(1.0, 0.96, 0.88) * g.flash;
    // Letterbox to a wide screen.
    let bar = step(uv0.y, g.bars) + step(1.0 - g.bars, uv0.y);
    c = mix(c, vec3<f32>(0.0), bar);
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#;

/// The precalc screen: a bar filling, as demos have always had, and `what` it is
/// that is worked out.
pub fn precalc(gpu: &Gpu, surface: &mut Surface, painter: &mut Painter, ctx: &mut Ctx, (done, t): (f32, f32), what: &str) -> Result<(), String> {
    let Some(frame) = surface.frame(gpu).map_err(|e| e.0)? else {
        ctx.retry_later();
        return Ok(());
    };
    let size = surface.size();
    let [w, h] = size.map(|v| v as f32);
    let mut paint = Paint::new(Rect::new(0.0, 0.0, w, h), (h / 200.0).max(2.0));
    let amber = rgb(0xffc060);
    let bw = w * 0.5;
    let (x, y) = ((w - bw) * 0.5, h * 0.55);
    paint.outline(Rect::new(x - 4.0, y - 4.0, bw + 8.0, 24.0), 2.0, amber);
    paint.rect(Rect::new(x, y, bw * done.clamp(0.0, 1.0), 16.0), amber);
    let dots = ".".repeat((t * 3.0) as usize % 4);
    paint.text(x, y - 40.0, &format!("PRECALCULATING THE {what}{dots}"), amber);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    painter.draw(gpu, &mut encoder, (&frame.view, size), Some(rgb(0x050403)), &[&paint]);
    gpu.queue.submit([encoder.finish()]);
    frame.present(gpu);
    Ok(())
}
