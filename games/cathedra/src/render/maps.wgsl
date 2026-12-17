// What a light sees, drawn from where it stands: how far its light gets
// (stone), and for the sun and the moon the colours of the glass it
// passes on the way. The same vertex stage draws each flame's six small
// maps.

struct Map {
    proj: mat4x4<f32>,
}
@group(0) @binding(0) var<uniform> map: Map;

struct Vertex {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) mat: vec4<u32>,
    @location(4) tint: vec4<u32>,
}

struct Seen {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) mat: vec4<u32>,
    @location(2) @interpolate(flat) tint: vec4<u32>,
}

// What glows (a flame, the glass round one) is light, not a body: it
// casts no shadow, from a flame or from the sun or the moon. Its corners
// are sent outside every map, where nothing is drawn.
const KIND_GLOW: u32 = 5u;

@vertex
fn vs(v: Vertex) -> Seen {
    var out: Seen;
    out.clip = map.proj * vec4<f32>(v.pos, 1.0);
    if v.mat.x == KIND_GLOW {
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
    out.uv = v.uv;
    out.mat = v.mat;
    out.tint = v.tint;
    return out;
}

// A map's square wiped back to "nothing seen": the far plane all over.
@vertex
fn wipe_vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 1.0, 1.0);
}

// The light a pane lets through: its colour, brighter than it looks from
// inside so the patch it throws is as strong as the window.
@fragment
fn glass_fs(in: Seen) -> @location(0) vec4<f32> {
    let c = glass(in.uv, in.mat, in.tint, 0.0);
    return vec4<f32>(min(c * 1.5 + c * c, vec3<f32>(1.0)), 1.0);
}
