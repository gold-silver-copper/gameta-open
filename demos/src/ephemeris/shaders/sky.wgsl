// The sky's backdrop: a grid over the view sphere, projected like the
// stars, showing NASA's Milky Way panorama through the atmosphere (or,
// for a perspective camera, a triangle over the view, traced per pixel).

import package::engine::math::{PI, TAU, sat};
import package::common::{V, lin, cmb_tex, GAL_X, GAL_Y, GAL_Z, project, rim_dir, to_ndc, to_world, edge_fade,
    ray_view, milky_way, air, FOut, full_tri};

const SKY_NX: u32 = 192u;
const SKY_NY: u32 = 96u;

struct SkyOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) fade: f32,
};

@vertex
fn vs_sky(@builtin(vertex_index) vi: u32) -> SkyOut {
    let cell = vi / 6u;
    let k = vi % 6u;
    let cx = cell % SKY_NX;
    let cy = cell / SKY_NX;
    var corner = array<vec2<u32>, 6>(vec2<u32>(0u, 0u), vec2<u32>(1u, 0u), vec2<u32>(0u, 1u),
                                     vec2<u32>(1u, 0u), vec2<u32>(1u, 1u), vec2<u32>(0u, 1u));
    let c = corner[k];
    // Just inside the seam: at exactly +-pi, f32 rounding can give sin()
    // the wrong sign and throw a vertex to the far edge of an all-sky map.
    let lon = clamp((f32(cx + c.x) / f32(SKY_NX) * 2.0 - 1.0) * PI, -PI + 1e-4, PI - 1e-4);
    let lat = (f32(cy + c.y) / f32(SKY_NY) - 0.5) * PI;
    let d = vec3<f32>(cos(lat) * sin(lon), sin(lat), cos(lat) * cos(lon));
    var o: SkyOut;
    let p = to_ndc(project(rim_dir(d)));
    o.pos = vec4<f32>(p, 0.5, 1.0);
    o.world = to_world(d);
    o.fade = edge_fade(d);
    return o;
}

// The microwave background's temperature (mK from 2.725 K, WMAP) at a
// world direction, in the usual diverging colours: cold blue, hot red.
fn cmb(w: vec3<f32>) -> vec3<f32> {
    let l = atan2(dot(w, GAL_Y), dot(w, GAL_X));
    let b = asin(clamp(dot(w, GAL_Z), -1.0, 1.0));
    let uv = vec2<f32>(fract(l / TAU), 0.5 - b / PI);
    let t = clamp(textureSampleLevel(cmb_tex, lin, uv, 0.0).r / 0.2, -1.0, 1.0);
    let cold = mix(vec3<f32>(0.05, 0.35, 0.95), vec3<f32>(0.0, 0.02, 0.3), sat(-t * 2.0 - 1.0));
    let hot = mix(vec3<f32>(1.0, 0.5, 0.08), vec3<f32>(0.65, 0.04, 0.01), sat(t * 2.0 - 1.0));
    let mid = vec3<f32>(0.85, 0.78, 0.62);
    return select(mix(mid, cold, sat(-t * 2.0)), mix(mid, hot, sat(t * 2.0)), t > 0.0);
}

// The sky's light in a world direction.
fn sky_light(w: vec3<f32>) -> vec3<f32> {
    let a = air(w);
    // The Milky Way shows only once the sky is dark (or the Sun eclipsed).
    let night = 1.0 - smoothstep(-0.31, -0.2, V.atmo.y);
    let eclipsed = 1.0 - smoothstep(0.0, 0.01, V.sun.w);
    let vis = mix(1.0, max(night, eclipsed), V.atmo.x);
    var c = milky_way(w) * V.stars.w * V.scam.w * 0.6 * a.trans * vis;
    c = c + a.glow;
    // The oldest light, behind everything (V.fx.z).
    if (V.fx.z > 0.0) {
        c = c + cmb(w) * V.fx.z * 0.42 * V.scam.w;
    }
    return c;
}

@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    return vec4<f32>(sky_light(normalize(in.world)) * in.fade, 1.0);
}

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full_tri(vi);
}

@fragment
fn fs_sky_ray(in: FOut) -> @location(0) vec4<f32> {
    return vec4<f32>(sky_light(to_world(ray_view(in.ndc))), 1.0);
}
