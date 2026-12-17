// A region close up, in a local space (metres, y up): a grid displaced by
// real elevation, coloured by Sentinel-2 imagery (or a ramp), with the sea
// at any level. The ground never sinks below the water: where it lies
// under the level the grid stops at the surface, so the water is exactly
// flat, and is shaded as water by its depth. In flood mode the grid is
// water alone over a city whose ground is flat at y = 0: its surface
// stands at the level less the real ground height, wherever that is above
// the ground.

import package::engine::math::sat;
import package::engine::view::eng;

struct Land {
    // The field's west-north corner (x, z) and size (w, d), metres.
    rect: vec4<f32>,
    // Height scale, sea level (m), grid cells a side, drape (1) or ramp (0).
    shape: vec4<f32>,
    // Mode (0 land, 1 flood over a city), exposure, haze distance (m), new-water glow.
    mode: vec4<f32>,
    // The haze colour, unused.
    haze: vec4<f32>,
    // Where the water may stand (x0, z0, x1, z1; flood mode): the city's
    // mapped square.
    clip: vec4<f32>,
};

@group(1) @binding(0) var<uniform> L: Land;
@group(1) @binding(1) var height: texture_2d<f32>;
@group(1) @binding(2) var drape: texture_2d<f32>;
@group(1) @binding(3) var smp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

fn ground(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(height, smp, uv, 0.0).r;
}

@vertex
fn vs_land(@builtin(vertex_index) vi: u32) -> VOut {
    let n = u32(L.shape.z);
    let quad = vi / 6u;
    let corner = vi % 6u;
    var cx = array<u32, 6>(0u, 1u, 0u, 0u, 1u, 1u);
    var cz = array<u32, 6>(0u, 0u, 1u, 1u, 0u, 1u);
    let gx = quad % n + cx[corner];
    let gz = quad / n + cz[corner];
    let uv = vec2<f32>(f32(gx), f32(gz)) / f32(n);
    let g = ground(uv);
    var y: f32;
    if (L.mode.x > 0.5) {
        // The city's ground is flat at the shore's height: water stands
        // over it by the level less the ground (rivers count as at 0 m).
        y = L.shape.y - max(g, 0.0);
    } else {
        y = max(g, L.shape.y) * L.shape.x;
    }
    let p = vec3<f32>(L.rect.x + uv.x * L.rect.z, y, L.rect.y + uv.y * L.rect.w);
    var o: VOut;
    o.pos = eng.view_proj * vec4<f32>(p, 1.0);
    o.world = p;
    o.uv = uv;
    return o;
}

fn water(depth: f32, n: vec3<f32>, view: vec3<f32>) -> vec3<f32> {
    let shallow = vec3<f32>(0.05, 0.26, 0.32);
    let deep = vec3<f32>(0.015, 0.07, 0.15);
    var c = mix(shallow, deep, sat(depth / 40.0));
    let sun = normalize(eng.sun.xyz);
    let h = normalize(sun + view);
    c = c * (0.55 + 0.45 * sat(sun.y)) + vec3<f32>(1.0, 0.95, 0.85) * pow(sat(dot(n, h)), 400.0) * 0.8;
    let fres = pow(1.0 - sat(dot(n, view)), 4.0);
    c = mix(c, vec3<f32>(0.45, 0.58, 0.75), fres * 0.35);
    // The newly drowned edge glows, so each metre of rise reads.
    c = c + vec3<f32>(0.1, 0.3, 0.45) * L.mode.w * exp(-depth / 0.8);
    return c;
}

fn haze(c: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    let dist = length(p - eng.eye.xyz);
    return mix(c, L.haze.rgb, 1.0 - exp(-dist / max(L.mode.z, 1.0)));
}

@fragment
fn fs_land(in: VOut) -> @location(0) vec4<f32> {
    let view = normalize(eng.eye.xyz - in.world);
    let t = eng.clock.x;
    // Small waves on the water.
    let wn = normalize(vec3<f32>(sin(in.world.x * 0.05 + t * 1.3) * 0.03, 1.0, cos(in.world.z * 0.06 - t * 1.1) * 0.03));
    let g = ground(in.uv);
    if (L.mode.x > 0.5) {
        let depth = L.shape.y - max(g, 0.0);
        let w = in.world;
        if (depth <= 0.0 || w.x < L.clip.x || w.z < L.clip.y || w.x > L.clip.z || w.z > L.clip.w) { discard; }
        return vec4<f32>(haze(water(depth, wn, view), in.world) * L.mode.y, 1.0);
    }
    let level = L.shape.y;
    if (g < level) {
        return vec4<f32>(haze(water(level - g, wn, view), in.world) * L.mode.y, 1.0);
    }
    let e = 1.0 / f32(textureDimensions(height).x);
    let s = L.shape.x;
    let dx = (max(ground(in.uv + vec2<f32>(e, 0.0)), level) - max(ground(in.uv - vec2<f32>(e, 0.0)), level)) * s;
    let dz = (max(ground(in.uv + vec2<f32>(0.0, e)), level) - max(ground(in.uv - vec2<f32>(0.0, e)), level)) * s;
    let n = normalize(vec3<f32>(-dx / (2.0 * e * L.rect.z), 1.0, -dz / (2.0 * e * L.rect.w)));
    var albedo: vec3<f32>;
    if (L.shape.w > 0.5) {
        albedo = textureSampleLevel(drape, smp, in.uv, 0.0).rgb;
        // Where the imagery shows today's sea but the ground stands dry
        // (the sea has fallen): bare ground.
        let was_sea = sat((albedo.b - albedo.r) * 8.0) * sat(1.0 - length(albedo) * 2.0);
        albedo = mix(albedo, vec3<f32>(0.42, 0.4, 0.3), was_sea * sat((level - 0.0) / -5.0 + 1.0) * step(level, -2.0));
        if (g < 0.0) {
            albedo = mix(vec3<f32>(0.45, 0.42, 0.3), vec3<f32>(0.3, 0.36, 0.18), sat(-g / 60.0));
        }
    } else {
        let hh = g;
        albedo = mix(vec3<f32>(0.16, 0.24, 0.08), vec3<f32>(0.46, 0.33, 0.2), sat((hh - 500.0) / 2500.0));
        albedo = mix(albedo, vec3<f32>(0.4, 0.31, 0.24), sat((hh - 3500.0) / 1500.0));
        // Snow on the heights and on the flats up there.
        let snow = sat((hh * s - 5600.0) / 700.0) * sat(n.y * 2.0 - 0.4);
        albedo = mix(albedo, vec3<f32>(0.95, 0.96, 1.0), snow);
    }
    let sun = normalize(eng.sun.xyz);
    let lit = sat(dot(n, sun)) * eng.sun.w + 0.1;
    return vec4<f32>(haze(albedo * lit, in.world) * L.mode.y, 1.0);
}
