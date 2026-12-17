// Sagittarius A*: light bent by a Schwarzschild black hole, integrated
// ray by ray (units of the Schwarzschild radius r_s = 1, so M = 1/2).
// The photon's path obeys x'' = -3/2 h^2 x / r^5 (h = |x cross x'|, exact
// for null geodesics in Schwarzschild), stepped with RK4 and a step that
// shrinks towards the photon sphere. A thin Keplerian disc from the ISCO
// (3 r_s) outward glows with the Novikov-Thorne temperature profile; its
// light is shifted by the exact Schwarzschild factor for an orbiting
// emitter, g = sqrt(1 - 3M/r) / (1 - Omega L_z), so the approaching side
// is blue-white and bright (I ~ g^4) and the receding side red and dim.
// Rays that circle the hole before leaving draw the photon ring. The sky
// behind is NASA's Milky Way and a star field, lensed.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::common::{V, to_world, ray_view, FOut, full_tri, hash33, fbm, milky_way};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full_tri(vi);
}


fn blackbody(t: f32) -> vec3<f32> {
    // t in units of 1000 K: an approximation to the Planckian locus.
    let x = clamp(t, 1.0, 40.0) * 10.0;
    var r = 1.0;
    var g = 0.0;
    var b = 0.0;
    if (x <= 66.0) {
        g = 0.39 * log(x) - 0.634;
        if (x > 19.0) { b = 0.543 * log(x - 10.0) - 1.196; }
    } else {
        r = 1.293 * pow(x - 60.0, -0.1332);
        g = 1.13 * pow(x - 60.0, -0.0755);
        b = 1.0;
    }
    return clamp(vec3<f32>(r, g, b), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn far_stars(d: vec3<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    for (var l = 0; l < 3; l = l + 1) {
        let s = 90.0 + f32(l) * 110.0;
        let q = d * s;
        let cell = floor(q);
        let h = hash33(cell + f32(l) * 31.0);
        let p = cell + 0.25 + h * 0.5;
        let dist = length(q - p);
        let b = pow(h.z, 18.0) * 30.0;
        let tint = mix(vec3<f32>(1.0, 0.75, 0.55), vec3<f32>(0.7, 0.85, 1.0), h.x);
        c = c + tint * b * exp(-dist * dist * 900.0 / (1.0 + f32(l)));
    }
    return c;
}

fn geo_acc(p: vec3<f32>, h2: f32) -> vec3<f32> {
    let r2 = dot(p, p);
    return -1.5 * h2 * p / (r2 * r2 * sqrt(r2));
}

// The disc's emission where a ray crosses it at q (in the disc plane),
// travelling along v (towards the hole, i.e. against the photon), for a
// photon whose angular momentum about the axis is lz.
struct DiscHit {
    col: vec3<f32>,
    a: f32,
};

fn disc(q: vec3<f32>, axis: vec3<f32>, lz: f32, t: f32) -> DiscHit {
    var o: DiscHit;
    o.col = vec3<f32>(0.0);
    o.a = 0.0;
    let r = length(q);
    if (r < 3.0 || r > 16.0) { return o; }
    // Exact redshift of a circular geodesic orbit (M = 1/2).
    let omega = sqrt(0.5 / (r * r * r));
    let g = sqrt(max(1.0 - 1.5 / r, 1e-4)) / max(1.0 - omega * lz, 0.05);
    // Novikov-Thorne-like flux, zero torque at the ISCO: T ~ F^(1/4).
    let f = pow(r / 3.0, -3.0) * max(1.0 - sqrt(3.0 / r), 0.0);
    let temp = pow(f / 0.0567, 0.25); // 1 at the hottest radius (r = 4.08)
    // Turbulence carried round at the Kepler rate: log-polar so the
    // clumps shear into spirals as the inner disc laps the outer.
    let e1 = normalize(cross(axis, vec3<f32>(0.0, 1.0, 0.0) + axis.zxy * 0.01));
    let e2 = cross(axis, e1);
    let phi = atan2(dot(q, e2), dot(q, e1)) - t * omega * 4.0;
    let lr = log(r);
    let n = fbm(vec3<f32>(cos(phi) * 3.0, sin(phi) * 3.0, lr * 7.0 + phi * 0.35), 4);
    let clump = 0.45 + 0.9 * n;
    let edge = smoothstep(3.0, 3.25, r) * (1.0 - smoothstep(11.0, 16.0, r));
    // Observed: colour at the shifted temperature, bolometric I ~ g^4.
    let t_obs = 4.6 * temp * g;
    let bright = temp * temp * temp * temp * g * g * g * g * clump * edge * 0.8;
    o.col = pow(blackbody(t_obs), vec3<f32>(1.5)) * bright;
    o.a = sat(edge * (0.75 + 0.3 * clump));
    return o;
}

@fragment
fn fs_hole(in: FOut) -> @location(0) vec4<f32> {
    let amt = V.hole.x;
    let d0 = to_world(ray_view(in.ndc));
    var pos = V.lcam.xyz;
    var vel = d0;
    let axis = normalize(V.trail_axis.xyz);
    let hv = cross(pos, vel);
    let h2 = dot(hv, hv);
    // The photon flows back along the ray: its angular momentum is -hv.
    let lz = dot(-hv, axis);
    var col = vec3<f32>(0.0);
    var trans = 1.0;
    var captured = false;
    let t = V.hole.w;
    // Dither the first step so no two neighbouring pixels sample the path
    // in step: no rings from the stepping.
    let jitter = hash21(in.pos.xy + vec2<f32>(fract(t * 7.0) * 61.0, 0.0));
    var first = true;
    for (var i = 0; i < 360; i = i + 1) {
        let r = length(pos);
        if (r < 1.0) { captured = true; break; }
        if (r > 60.0 && dot(pos, vel) > 0.0) { break; }
        var dl = clamp(0.045 * r * sqrt(r), 0.02, 3.0);
        if (first) { dl = dl * (0.25 + 0.75 * jitter); first = false; }
        // RK4 on (x, v).
        let k1v = geo_acc(pos, h2);
        let k1x = vel;
        let k2v = geo_acc(pos + k1x * dl * 0.5, h2);
        let k2x = vel + k1v * dl * 0.5;
        let k3v = geo_acc(pos + k2x * dl * 0.5, h2);
        let k3x = vel + k2v * dl * 0.5;
        let k4v = geo_acc(pos + k3x * dl, h2);
        let k4x = vel + k3v * dl;
        let np = pos + (k1x + 2.0 * k2x + 2.0 * k3x + k4x) * (dl / 6.0);
        let nv = vel + (k1v + 2.0 * k2v + 2.0 * k3v + k4v) * (dl / 6.0);
        // Crossing the disc plane: interpolate to the crossing point.
        let s0 = dot(pos, axis);
        let s1 = dot(np, axis);
        if (s0 * s1 < 0.0) {
            let f = s0 / (s0 - s1);
            let q = mix(pos, np, f);
            let hit = disc(q, axis, lz, t);
            if (hit.a > 0.0) {
                col = col + hit.col * V.hole.y * trans * hit.a;
                trans = trans * (1.0 - hit.a);
                if (trans < 0.02) { break; }
            }
        }
        pos = np;
        vel = nv;
    }
    if (!captured) {
        let dir = normalize(vel);
        let sky = milky_way(dir) * V.stars.w * 0.75 + far_stars(dir) * V.stars.x;
        col = col + sky * trans;
    }
    return vec4<f32>(col * amt, amt);
}
