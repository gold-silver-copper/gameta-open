// The terrain layer: a grid displaced by a heightfield, in a local space
// (metres, y up), lit by the Sun at group 0, coloured by a ramp of height
// (or a drape), fading into haze with distance. Under the sea it is the
// seafloor: the same mesh, its own ramp.

import package::engine::math::sat;
import package::engine::view::eng;

struct Terrain {
    // The field's west-north corner (x, z) and its size (w, d), metres.
    rect: vec4<f32>,
    // Height scale, height offset, grid cells a side, drape (1) or ramp (0).
    shape: vec4<f32>,
    // The ramp: low, mid, high colours; the haze colour and its distance.
    low: vec4<f32>,
    mid: vec4<f32>,
    high: vec4<f32>,
    haze: vec4<f32>,
    // The ramp's heights (low, mid, high, metres), exposure.
    stops: vec4<f32>,
};

@group(1) @binding(0) var<uniform> T: Terrain;
@group(1) @binding(1) var height: texture_2d<f32>;
@group(1) @binding(2) var drape: texture_2d<f32>;
@group(1) @binding(3) var smp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

fn h_at(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(height, smp, uv, 0.0).r * T.shape.x + T.shape.y;
}

@vertex
fn vs_terrain(@builtin(vertex_index) vi: u32) -> VOut {
    let n = u32(T.shape.z);
    let quad = vi / 6u;
    let corner = vi % 6u;
    let cx = array<u32, 6>(0u, 1u, 0u, 0u, 1u, 1u);
    let cz = array<u32, 6>(0u, 0u, 1u, 1u, 0u, 1u);
    var ix = cx;
    var iz = cz;
    let gx = quad % n + ix[corner];
    let gz = quad / n + iz[corner];
    let uv = vec2<f32>(f32(gx), f32(gz)) / f32(n);
    let p = vec3<f32>(T.rect.x + uv.x * T.rect.z, h_at(uv), T.rect.y + uv.y * T.rect.w);
    var o: VOut;
    o.pos = eng.view_proj * vec4<f32>(p, 1.0);
    o.world = p;
    o.uv = uv;
    return o;
}

@fragment
fn fs_terrain(in: VOut) -> @location(0) vec4<f32> {
    let e = 1.0 / f32(textureDimensions(height).x);
    let dx = h_at(in.uv + vec2<f32>(e, 0.0)) - h_at(in.uv - vec2<f32>(e, 0.0));
    let dz = h_at(in.uv + vec2<f32>(0.0, e)) - h_at(in.uv - vec2<f32>(0.0, e));
    let n = normalize(vec3<f32>(-dx / (2.0 * e * T.rect.z), 1.0, -dz / (2.0 * e * T.rect.w)));
    let h = in.world.y;
    var albedo: vec3<f32>;
    if (T.shape.w > 0.5) {
        albedo = textureSampleLevel(drape, smp, in.uv, 0.0).rgb;
    } else {
        let a = sat((h - T.stops.x) / max(T.stops.y - T.stops.x, 1e-3));
        let b = sat((h - T.stops.y) / max(T.stops.z - T.stops.y, 1e-3));
        albedo = mix(mix(T.low.rgb, T.mid.rgb, a), T.high.rgb, b);
    }
    let sun = normalize(eng.sun.xyz);
    let lit = sat(dot(n, sun)) * eng.sun.w + 0.12;
    let dist = length(in.world - eng.eye.xyz);
    let fog = 1.0 - exp(-dist / max(T.haze.w, 1.0));
    let col = mix(albedo * lit, T.haze.rgb, fog);
    return vec4<f32>(col * T.stops.w, 1.0);
}
