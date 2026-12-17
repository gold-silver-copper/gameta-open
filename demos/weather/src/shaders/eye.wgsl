// Inside Ian's eye: a volume marched per pixel in metres round the
// storm's centre (x east, y up, z south). The eyewall leans outward with
// height (the stadium effect), turning cyclonically fastest at its foot;
// low cloud patches the eye's floor, the sea below is torn into streaks,
// and the sky shows blue overhead through the opening. Lit by the Sun
// with shadows marched toward it, and by lightning in the wall.

import package::engine::math::{PI, TAU, sat};
import package::engine::hash::hash21;
import package::engine::view::{eng, ray};

struct Eye {
    // Eye radius at the sea (m), the wall's lean (m out per m up), its
    // top (m), the spin's clock (s).
    a: vec4<f32>,
    // Maximum wind (m/s), its radius (m), cloud gain, exposure.
    b: vec4<f32>,
    // Lightning in the wall (0..1), its angle round the eye, the floor's
    // cloud, rain in the wall.
    c: vec4<f32>,
};

@group(1) @binding(0) var<uniform> E: Eye;
@group(1) @binding(1) var noise_tex: texture_2d<f32>;
@group(1) @binding(2) var smp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_eye(@builtin(vertex_index) vi: u32) -> VOut {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    var o: VOut;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.ndc = vec2<f32>(x, y);
    return o;
}

// The metres a pixel spans where the march is.
var<private> PX_M: f32 = 1.0;
// How far the last density sample's wall stood out (0..1): lumps catch
// the light, hollows are in shade.
var<private> LUMP: f32 = 0.5;

// Tiling noise at `p`, a tile spanning `unit` metres: the mip level that
// keeps it from sparkling at the march's distance.
fn tn(p: vec2<f32>, unit: f32) -> vec4<f32> {
    let lod = log2(max(PX_M * 256.0 / unit, 1.0));
    return mix(textureSampleLevel(noise_tex, smp, p, lod), vec4<f32>(0.5), smoothstep(1.5, 3.5, lod));
}

// The wind's angular speed (rad/s) at radius r: a Rankine-like profile.
fn omega(r: f32) -> f32 {
    let rm = E.b.y;
    let v = select(E.b.x * pow(rm / max(r, 1.0), 0.55), E.b.x * r / rm, r < rm);
    return v / max(r, 500.0);
}

// The inner edge of the wall at height y.
fn wall_r(y: f32) -> f32 {
    return E.a.x + max(y, 0.0) * E.a.y;
}

// Cloud density at p (per metre, roughly), one phase of the swirl:
// turned back by `turn` seconds of the wind.
fn density_at(p: vec3<f32>, turn: f32) -> f32 {
    let r = length(p.xz);
    let y = p.y;
    if (y > E.a.z + 2500.0 || y < 0.0) { return 0.0; }
    let rw = wall_r(y);
    // Above the eye's floor deck, inside the opening, the air is clear.
    if (r < rw - 4000.0 && y > 2700.0) { return 0.0; }
    let th = atan2(p.z, p.x) + omega(E.b.y * 0.5) * turn + E.a.w * 0.012;
    // Distance round the wall at a fixed radius (the wall leans, and a
    // radius growing with height would shear the noise into diagonal
    // fur); 12254 m makes 11 and 35 tiles of the two scales close the
    // circle without a seam.
    let arc = th * 12254.0;
    // Lumps up the wall, a little drawn out by the updraughts.
    // The depth into the wall turns each sample, so nothing is extruded
    // along the radius (it would print as streaks toward the eye).
    let into = (r - rw) / 4000.0;
    let n1 = tn(vec2<f32>(arc / 7000.0 + into * 0.8, y / 11000.0 - into * 0.6), 7000.0);
    let n2 = tn(vec2<f32>(arc / 2200.0 - into * 2.1, y / 2800.0 + into * 1.7) + 0.37, 2200.0);
    // And bumps that change going into the wall, so it is lumpy in depth
    // too (cauliflower), not a sheet.
    let n3 = tn(vec2<f32>(arc / 2961.0 + 0.71, (r - rw) / 2400.0 + y / 9000.0), 2961.0);
    let lumps = n1.x * 0.45 + n2.y * 0.3 + n3.z * 0.25;
    LUMP = lumps;
    let edge = rw + (lumps - 0.5) * 3000.0;
    var d = smoothstep(edge - 500.0, edge + 1800.0, r);
    // The tops: an anvil sloping away from the wall, ragged.
    let top = E.a.z + (n1.z - 0.5) * 2500.0 + min(r - rw, 30000.0) * 0.03;
    d = d * (1.0 - smoothstep(top - 1500.0, top, y));
    // The wall's foot: scud and rain down to the sea.
    d = d * mix(0.55 + 0.45 * E.c.w, 1.0, smoothstep(300.0, 2500.0, y));
    // The eye's floor: patchy low cloud at 1-2.5 km.
    let q = vec2<f32>(cos(th), sin(th)) * r;
    let f = tn(q / 9000.0 + 0.11, 9000.0);
    let g = tn(q / 2600.0 + 0.53, 2600.0);
    let floor_cover = sat((f.x * 0.7 + g.y * 0.3) * 2.2 - 1.55 + E.c.z * 0.4);
    let deck = floor_cover * smoothstep(900.0, 1200.0, y) * (1.0 - smoothstep(1400.0 + f.w * 500.0, 2000.0 + f.w * 700.0, y));
    d = max(d, deck * 0.3 * (1.0 - smoothstep(rw * 0.8, rw, r)));
    return d * E.b.z * 0.0011;
}

// The density, the wall turning as a solid body (inside the radius of
// maximum wind a vortex's core does), sped up for the eye to see.
fn density(p: vec3<f32>) -> f32 {
    return density_at(p, 0.0);
}

// How much of the Sun reaches p, through five steps toward it.
fn sun_seen(p: vec3<f32>, sun: vec3<f32>) -> f32 {
    var tau = 0.0;
    var s = 500.0;
    var x = p;
    for (var i = 0; i < 5; i = i + 1) {
        x = x + sun * s;
        tau = tau + density(x) * s;
        s = s * 1.9;
    }
    return exp(-tau * 2.4);
}

fn sky(rd: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let up = sat(rd.y);
    var c = mix(vec3<f32>(0.55, 0.68, 0.85), vec3<f32>(0.12, 0.3, 0.72), pow(up, 0.6));
    let mu = sat(dot(rd, sun));
    c = c + vec3<f32>(1.0, 0.9, 0.7) * (pow(mu, 800.0) * 40.0 + pow(mu, 12.0) * 0.4);
    return c;
}

// The sea: dark, wind-torn into streaks of foam along the flow.
fn sea(p: vec3<f32>, rd: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let r = length(p.xz);
    // Streaks along the wind: the noise stretched round the centre (in
    // the tangent's direction), no seam.
    let tang = normalize(vec2<f32>(-p.z, p.x) + 1e-3);
    let along = dot(p.xz, tang);
    let across = dot(p.xz, normalize(p.xz + 1e-3));
    let s = tn(vec2<f32>(along / 9000.0, across / 1500.0), 1500.0);
    let foam = sat(s.x * 1.8 - 1.05) * sat(E.b.x / 60.0) * smoothstep(E.a.x * 0.5, E.a.x * 1.3, r) * 0.5;
    let fres = pow(1.0 - sat(-rd.y), 5.0);
    let refl = sky(reflect(rd, vec3<f32>(0.0, 1.0, 0.0)), sun) * (0.04 + 0.5 * fres);
    let shade = sun_seen(p + vec3<f32>(0.0, 50.0, 0.0), sun);
    return vec3<f32>(0.02, 0.05, 0.07) * (0.3 + shade) + refl * (0.25 + 0.75 * shade) + vec3<f32>(0.75) * foam * (0.25 + 0.6 * shade);
}

@fragment
fn fs_eye(in: VOut) -> @location(0) vec4<f32> {
    let rd = ray(in.ndc);
    let ro = eng.eye.xyz;
    let sun = normalize(eng.sun.xyz);
    var t = 0.0;
    var trans = 1.0;
    var col = vec3<f32>(0.0);
    let t_sea = select(1e9, -ro.y / rd.y, rd.y < -1e-4);
    let t_max = min(t_sea, 140000.0);
    // Each pixel's samples offset by its own fraction of a step, so the
    // steps don't print as rings or streaks.
    let jit = hash21(in.pos.xy + fract(eng.clock.x * 7.31) * 113.0);
    // The lightning's place in the wall.
    let la = E.c.y;
    let lp = vec3<f32>(cos(la), 0.0, sin(la)) * (wall_r(6000.0) + 5000.0) + vec3<f32>(0.0, 6000.0, 0.0);
    for (var i = 0; i < 200; i = i + 1) {
        if (t > t_max || trans < 0.01) { break; }
        let dt = 150.0 + t * 0.012;
        let p = ro + rd * (t + dt * jit);
        PX_M = t * 2.0 * tan(eng.lens.z * 0.5) / eng.viewport.y;
        let d = density(p);
        if (d > 1e-6) {
            let a = 1.0 - exp(-d * dt);
            let lit = sun_seen(p, sun);
            // Ambient: the sky's light, dimmer deep in the cloud and low down.
            let amb = mix(vec3<f32>(0.14, 0.16, 0.2), vec3<f32>(0.42, 0.5, 0.62), sat(p.y / 12000.0));
            let wall_shade = sat(1.0 - (length(p.xz) - wall_r(p.y)) / 25000.0);
            let relief = 0.45 + 0.75 * LUMP;
            var c = (vec3<f32>(1.0, 0.97, 0.92) * lit * 1.1 + amb * (0.1 + 0.3 * wall_shade)) * relief;
            let fl = E.c.x * exp(-length(p - lp) / 5000.0) * 14.0;
            c = c + vec3<f32>(0.6, 0.7, 1.0) * fl;
            col = col + trans * a * c;
            trans = trans * (1.0 - a);
        }
        t = t + dt;
    }
    var back = sky(rd, sun);
    PX_M = min(t_sea, 140000.0) * 2.0 * tan(eng.lens.z * 0.5) / eng.viewport.y;
    if (t_sea < 140000.0) {
        back = sea(ro + rd * t_sea, rd, sun);
    }
    // Haze with distance, blue-grey in the rain.
    PX_M = min(t_sea, 140000.0) * 2.0 * tan(eng.lens.z * 0.5) / eng.viewport.y;
    let haze = 1.0 - exp(-min(t_sea, 140000.0) / 90000.0);
    back = mix(back, vec3<f32>(0.3, 0.35, 0.42), haze * 0.45);
    col = col + back * trans;
    return vec4<f32>(col * E.b.w * eng.sun.w, 1.0);
}
