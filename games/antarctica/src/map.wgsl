// The map: the continent as a picture on a rectangle of the screen.
struct MapIn {
    // xy: the rectangle's top left in clip space; zw: its size.
    rect: vec4<f32>,
}

@group(0) @binding(0) var<uniform> map_rect: MapIn;
@group(0) @binding(1) var map_tex: texture_2d<f32>;
@group(0) @binding(2) var map_samp: sampler;

struct MapOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_map(@builtin(vertex_index) i: u32) -> MapOut {
    let c = vec2<f32>(f32(i & 1u), f32((i >> 1u) & 1u));
    var o: MapOut;
    o.clip = vec4<f32>(map_rect.rect.x + c.x * map_rect.rect.z, map_rect.rect.y - c.y * map_rect.rect.w, 0.0, 1.0);
    o.uv = c;
    return o;
}

@fragment
fn fs_map(i: MapOut) -> @location(0) vec4<f32> {
    return textureSample(map_tex, map_samp, i.uv);
}
