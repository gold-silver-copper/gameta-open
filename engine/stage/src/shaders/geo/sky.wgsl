// The sky from a local camera (drawn first, under everything): the
// atmosphere's colour along each pixel's ray, faded in with the local
// camera. And the stars of the HYG catalogue, at infinity, turned with
// the Earth, dimmed by daylight where the camera is.

import package::engine::view::{eng, ray};
import package::engine::geo::{GEO, geo_px};
import package::engine::atmos::{ATMOS_EARTH_M, ATMOS_TOP_M, atmos_march, atmos_sky, atmos_sphere};

struct Atmos {
    // World to geographic.
    to_geo: mat4x4<f32>,
    // The eye's zenith (geographic), its height (m).
    up: vec4<f32>,
    // The direction to the Sun (geographic), unused.
    sun: vec4<f32>,
    // Opacity (fade times the local camera's weight), exposure, unused, unused.
    look: vec4<f32>,
};

@group(2) @binding(0) var<uniform> A: Atmos;

struct AOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_atmos(@builtin(vertex_index) vi: u32) -> AOut {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
    var o: AOut;
    o.pos = vec4<f32>(p, 0.0, 1.0);
    o.ndc = p;
    return o;
}

@fragment
fn fs_atmos(in: AOut) -> @location(0) vec4<f32> {
    let d = normalize((A.to_geo * vec4<f32>(ray(in.ndc), 0.0)).xyz);
    let c = atmos_sky(d, A.up.xyz, A.sun.xyz, A.up.w) * A.look.y;
    let a = A.look.x;
    return vec4<f32>(c * a, a);
}

struct Stars {
    // Equatorial (J2000) to the view's world.
    to_world: mat4x4<f32>,
    // Brightness (fade and daylight), size scale, unused, unused.
    look: vec4<f32>,
};

@group(2) @binding(0) var<uniform> S: Stars;

struct SIn {
    // Direction (equatorial, unit), visual magnitude.
    @location(0) a: vec4<f32>,
    // Colour (unit luminance), unused.
    @location(1) colour: vec4<f32>,
};

struct SOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) colour: vec3<f32>,
};

@vertex
fn vs_stars(@builtin(vertex_index) vi: u32, v: SIn) -> SOut {
    var cu = array<f32, 6>(-1.0, 1.0, -1.0, -1.0, 1.0, 1.0);
    var cs = array<f32, 6>(-1.0, -1.0, 1.0, 1.0, -1.0, 1.0);
    var o: SOut;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.q = vec2<f32>(0.0);
    o.colour = vec3<f32>(0.0);
    // Light from the star relative to a magnitude 1 one.
    let flux = pow(10.0, -0.4 * (v.a.w - 1.0)) * S.look.x;
    if (flux < 0.002) { return o; }
    let dir = (S.to_world * vec4<f32>(v.a.xyz, 0.0)).xyz;
    // At infinity: the eye-relative view-projection, w = 0.
    let c = GEO.rel_vp * vec4<f32>(dir, 0.0);
    if (c.w <= 0.0) { return o; }
    let q = vec2<f32>(cu[vi % 6u], cs[vi % 6u]);
    // Bright stars are drawn bigger; faint ones a pixel or so, dimmer.
    let r = geo_px(clamp(1.3 + 0.8 * log2(max(flux, 1e-3) + 1.0), 1.3, 4.0) * S.look.y);
    let px = q * r / (0.5 * eng.viewport.xy);
    o.pos = vec4<f32>(c.xy + px * c.w, 0.0, c.w);
    o.q = q;
    // Stretched, as the eye sees them: the faintest still show.
    o.colour = v.colour.rgb * min(2.5 * pow(flux, 0.55), 8.0);
    return o;
}

@fragment
fn fs_stars(in: SOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.q, in.q);
    if (r2 > 1.0) { discard; }
    let k = exp(-r2 * 4.0);
    return vec4<f32>(in.colour * k, 0.0);
}

// The air seen from outside it (the orbit camera): the blue limb round
// the globe, and the haze over its day side, drawn over the surface
// layers. The globe is the unit sphere of the view's world.
struct Air {
    // World to geographic.
    to_geo: mat4x4<f32>,
    // The eye (geographic, Earth radii), opacity.
    eye: vec4<f32>,
    // The direction to the Sun (geographic), exposure.
    sun: vec4<f32>,
};

@group(2) @binding(0) var<uniform> R: Air;

@fragment
fn fs_air(in: AOut) -> @location(0) vec4<f32> {
    let d = normalize((R.to_geo * vec4<f32>(ray(in.ndc), 0.0)).xyz);
    let o = R.eye.xyz * ATMOS_EARTH_M;
    let shell = atmos_sphere(o, d, ATMOS_EARTH_M + ATMOS_TOP_M);
    if (shell.y <= 0.0) { discard; }
    let a = atmos_march(o, d, 1e10, R.sun.xyz, 20u);
    let ground = atmos_sphere(o, d, ATMOS_EARTH_M);
    // Over the globe the surface shows through what the air leaves of it;
    // past the limb the stars do.
    let hit = select(0.0, 1.0, ground.x > 0.0);
    let k = 1.0 - dot(a.through, vec3<f32>(0.3, 0.5, 0.2));
    let op = R.eye.w;
    return vec4<f32>(a.light * R.sun.w * op, k * hit * op);
}
