// From light to picture (LOOK.md): the scene's bright parts spread into a
// bloom through a chain of ever smaller pictures; then scene and bloom
// become the frame, lights pulled into streaks by speed, the whole pressed
// into what a screen can show.

struct Post {
    // one texel of the picture being read (uv), exposure, 1 when the target wants encoded colours
    params: vec4<f32>,
}
@group(0) @binding(0) var<uniform> post: Post;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var first: texture_2d<f32>;
@group(0) @binding(3) var second: texture_2d<f32>;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    var out: Out;
    out.clip = fullscreen(i);
    out.uv = fullscreen_uv(i);
    return out;
}

// Four taps a texel and a half out: with the sampler's own blending, a
// smooth average of the sixteen texels round the point.
fn box(uv: vec2<f32>, reach: f32) -> vec3<f32> {
    let d = post.params.xy * reach;
    return (textureSampleLevel(first, samp, uv + vec2<f32>(-d.x, -d.y), 0.0).rgb
        + textureSampleLevel(first, samp, uv + vec2<f32>(d.x, -d.y), 0.0).rgb
        + textureSampleLevel(first, samp, uv + vec2<f32>(-d.x, d.y), 0.0).rgb
        + textureSampleLevel(first, samp, uv + vec2<f32>(d.x, d.y), 0.0).rgb) * 0.25;
}

// The scene's lights only: what is brighter than a lit wall, and by how much.
@fragment
fn bright(in: Out) -> @location(0) vec4<f32> {
    let c = box(in.uv, 1.0);
    let level = max(c.r, max(c.g, c.b));
    let over = max(level - 0.9, 0.0);
    // One very bright texel must not become a square of bloom.
    return vec4<f32>(c * over / (level + 1e-4) / (1.0 + level * 0.08), 1.0);
}

@fragment
fn down(in: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(box(in.uv, 1.0), 1.0);
}

// A smaller picture spread back over a larger one (added to it by the blend).
@fragment
fn up(in: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(box(in.uv, 0.75), 1.0);
}

@fragment
fn compose(in: Out) -> @location(0) vec4<f32> {
    let scene = textureSampleLevel(first, samp, in.uv, 0.0).rgb;
    let bloom = textureSampleLevel(second, samp, in.uv, 0.0).rgb;
    var c = (scene + bloom * 0.32) * post.params.z;
    // Pressed into range: highlights roll off, colours stay their own.
    c = aces(c);
    // Dark is indigo, never grey or pure black.
    let luma = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    c += vec3<f32>(0.006, 0.004, 0.014) * (1.0 - smoothstep(0.0, 0.25, luma));
    let corner = in.uv - vec2<f32>(0.5);
    c *= 1.0 - 0.35 * dot(corner, corner);
    c = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    if post.params.w > 0.5 {
        c = srgb_encode(c);
    }
    // A grain too fine to see, so the sky's slow fade does not step.
    let grain = fract(sin(dot(in.clip.xy, vec2<f32>(12.9898, 78.233))) * 43758.5453) - 0.5;
    return vec4<f32>(c + grain / 255.0, 1.0);
}
