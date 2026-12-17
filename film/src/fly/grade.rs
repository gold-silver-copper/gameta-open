//! The flight's last pass: the picture as it is in play, or as newsreel
//! film (grain, weave, dust, flicker, toning, letterbox) on caption cards;
//! fades to black and white flashes either way.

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
    /// How much of the newsreel's grain, weave and flicker: 0 in play.
    pub film: f32,
    pub tint: [f32; 4],
}

pub const SHADER: &str = r#"
struct G { res: vec2<f32>, time: f32, fade: f32, sepia: f32, flash: f32, bars: f32, film: f32, tint: vec4<f32> };
@group(0) @binding(0) var<uniform> g: G;
@group(0) @binding(1) var pic: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return fullscreen(i); }

fn h1(x: f32) -> f32 { return fract(sin(x * 127.1) * 43758.5453); }
fn h2(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453); }

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv0 = frag.xy / g.res;
    let fr = floor(g.time * 24.0);
    let weave = vec2<f32>(h1(fr) - 0.5, h1(fr + 1.0) - 0.5) * vec2<f32>(0.0015, 0.0025) * g.film;
    let uv = uv0 + weave;
    var c = textureSampleLevel(pic, smp, uv, 0.0).rgb;
    let grey = dot(c, vec3<f32>(0.3, 0.59, 0.11));
    c = mix(c, grey * g.tint.rgb, g.sepia);
    // grain, dust and flicker: the newsreel's, only as much as `film`
    let old = (0.35 + 0.65 * g.sepia) * g.film;
    c += (h2(frag.xy + fr * 17.0) - 0.5) * 0.07 * old;
    c -= vec3<f32>(0.7) * step(0.99975, h2(floor(frag.xy / 3.0) + fr)) * old;
    c *= 1.0 - 0.06 * old * h1(fr * 7.0);
    let v = uv0 * (1.0 - uv0);
    c *= mix(1.0, pow(clamp(v.x * v.y * 16.0, 0.0, 1.0), 0.3), max(g.film, 0.5));
    c = c * g.fade + vec3<f32>(1.0, 0.96, 0.88) * g.flash;
    let bar = step(uv0.y, g.bars) + step(1.0 - g.bars, uv0.y);
    c = mix(c, vec3<f32>(0.0), bar);
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#;
