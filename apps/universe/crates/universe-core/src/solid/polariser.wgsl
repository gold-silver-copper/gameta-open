// Light through turned filters, along z: a lamp, the first filter at z = -2
// (its axis D(1) radians), the middle one at z = 0 (D(2); below -10: taken out),
// the last at z = 2 (D(3)), a screen at z = 3.4. The light's swing drawn as a
// wave in the plane of its swing: before the first filter every way at once
// (unpolarised), after each filter along that filter's axis, as tall as the
// square root of the share the model counted getting that far: D(4) after the
// first (1), D(5) after the middle, D(6) after the last.

const POL_Z: vec4<f32> = vec4<f32>(-2.0, 0.0, 2.0, 3.4);
const POL_R: f32 = 0.62;

fn pol_axis(i: i32) -> f32 { return D(1 + i); }
fn pol_here(i: i32) -> bool { return D(1 + i) > -10.0; }

fn map_polariser(p: vec3<f32>) -> vec2<f32> {
    // The lamp.
    var o = U2(sd_sphere(p - vec3<f32>(0.0, 0.0, -3.3), 0.16), 8.0);
    for (var i = 0; i < 3; i++) {
        if (!pol_here(i)) { continue; }
        let q = p - vec3<f32>(0.0, 0.0, POL_Z[i]);
        let disc = sd_cyl(q.xzy, POL_R, 0.015);
        o = un(o, U2(disc, 14.0));
        o = un(o, U2(sd_torus(q.xzy, POL_R + 0.02, 0.035), 13.0));
        // A knob on the rim where the filter's axis points.
        let a = pol_axis(i);
        let tip = vec3<f32>(cos(a), sin(a), 0.0) * (POL_R + 0.09);
        o = un(o, U2(sd_sphere(q - tip, 0.05), 2.0));
        // Its stand.
        o = un(o, U2(sd_capsule(q, vec3<f32>(0.0, -POL_R - 0.04, 0.0), vec3<f32>(0.0, -1.3, 0.0), 0.03), 13.0));
    }
    // The screen.
    let s = p - vec3<f32>(0.0, 0.0, POL_Z[3]);
    o = un(o, U2(sd_rbox(s, vec3<f32>(0.75, 0.75, 0.02), 0.01), 14.0));
    o = un(o, U2(sd_capsule(s, vec3<f32>(0.0, -0.75, 0.0), vec3<f32>(0.0, -1.3, 0.0), 0.03), 13.0));
    // The bench.
    o = un(o, U2(sd_rbox(p - vec3<f32>(0.0, -1.35, 0.0), vec3<f32>(0.25, 0.05, 3.8), 0.02), 0.0));
    return o;
}

// The filters' faces: fine lines along each one's axis; the screen lit as the share arriving.
fn paint_polariser(p: vec3<f32>) -> vec3<f32> {
    if (p.z > POL_Z[3] - 0.1) {
        let r = length(p.xy);
        return lin(vec3<f32>(1.0, 0.85, 0.5)) * D(6) * 1.4 * exp(-r * r / 0.08) + vec3<f32>(0.01);
    }
    var best = 0;
    var dz = 1e3;
    for (var i = 0; i < 3; i++) {
        let d = abs(p.z - POL_Z[i]);
        if (d < dz) { dz = d; best = i; }
    }
    let a = pol_axis(best);
    let across = dot(p.xy, vec2<f32>(-sin(a), cos(a)));
    let line = 1.0 - smoothstep(0.0, 0.25, abs(fract(across * 14.0) - 0.5));
    return lin(vec3<f32>(0.44, 0.73, 1.0)) * (0.03 + 0.1 * line);
}

// The share of the light at z: 1 up to the middle filter, then what the model counted.
fn pol_share(z: f32) -> f32 {
    if (z < POL_Z[1]) { return D(4); }
    if (z < POL_Z[2]) { return select(D(4), D(5), pol_here(1)); }
    return D(6);
}

fn pol_angle(z: f32) -> f32 {
    if (z >= POL_Z[2]) { return pol_axis(2); }
    if (z >= POL_Z[1] && pol_here(1)) { return pol_axis(1); }
    return pol_axis(0);
}

// The wave in the plane through the beam at angle a, from z0 to z1, as tall as amp: its
// curve bright, the sheet under it faint.
fn pol_wave(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, a: f32, amp: f32, z0: f32, z1: f32, c: vec3<f32>) -> vec3<f32> {
    if (amp < 0.02) { return vec3<f32>(0.0); }
    let nrm = vec3<f32>(-sin(a), cos(a), 0.0);
    let den = dot(rd, nrm);
    if (abs(den) < 1e-4) { return vec3<f32>(0.0); }
    let t = -dot(ro, nrm) / den;
    if (t <= 0.0 || t > tmax) { return vec3<f32>(0.0); }
    let q = ro + rd * t;
    if (q.z < z0 || q.z > z1) { return vec3<f32>(0.0); }
    let s = dot(q.xy, vec2<f32>(cos(a), sin(a)));
    let h = amp * 0.45 * sin(q.z * 9.0);
    let d = abs(s - h);
    var g = exp(-d * d / 0.0003) * 1.4;
    if (s * h > 0.0 && abs(s) < abs(h)) { g += 0.12; }
    return c * g;
}

fn vol_polariser(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let gold = lin(vec3<f32>(1.0, 0.78, 0.35));
    // Unpolarised before the first filter: every way at once, faint.
    for (var k = 0; k < 6; k++) {
        c += pol_wave(ro, rd, tmax, f32(k) * 0.5236, 1.0, -3.1, POL_Z[0], gold * 0.35);
    }
    // After each filter, along its axis, as tall as the light's amplitude there.
    let ends = vec4<f32>(POL_Z[0], POL_Z[1], POL_Z[2], POL_Z[3]);
    for (var i = 0; i < 3; i++) {
        let z0 = ends[i];
        let z1 = ends[i + 1];
        let zm = (z0 + z1) * 0.5;
        let amp = sqrt(max(pol_share(zm), 0.0));
        c += pol_wave(ro, rd, tmax, pol_angle(zm), amp, z0, z1, gold);
    }
    // The beam itself, as bright as the share.
    let w = ro.xy;
    let v = rd.xy;
    let b = dot(w, v);
    let aa = dot(v, v);
    if (aa > 1e-6) {
        let t = max(-b / aa, 0.0);
        let q = ro + rd * t;
        if (t < tmax && q.z > -3.1 && q.z < POL_Z[3]) {
            let d = length(q.xy);
            c += gold * pol_share(q.z) * exp(-d * d / 0.002) * 0.35;
        }
    }
    // Where the light meets the screen, a spot as bright as the share that arrives.
    let ts = dot(vec3<f32>(0.0, 0.0, POL_Z[3]) - ro, rd);
    if (ts > 0.0 && ts < tmax + 0.05) {
        let q = ro + rd * ts - vec3<f32>(0.0, 0.0, POL_Z[3]);
        c += gold * D(6) * exp(-dot(q, q) / 0.004) * 1.6;
    }
    return vec4<f32>(c, 0.0);
}
