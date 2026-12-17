// Scene 09: signal. A semaphore signal. At the foot of the mast the
// double wire from the signal box comes in over its pulleys and turns the
// drive wheel; the weighted lever swings, the up-rod climbs the mast and
// turns the arm from horizontal (stop) to 45 degrees up (proceed), the
// spectacle plate swinging its coloured glass in front of the lamp: red
// turns to green. Later the wire lets go and the counterweight brings it
// all back to stop on its own.

fn z09_set() -> f32 {
    return smoothstep(8.0, 10.0, B) * (1.0 - smoothstep(24.0, 25.5, B));
}

fn map_09(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.02, 6.0);
    let s = z09_set();
    // the wire run from the box: two wires on rollers along the ground
    let wmove = s * 0.9;
    let wq = vec3<f32>(abs(p.x - 0.0 + 0.0) , p.y - 0.3, p.z - 1.0);
    let wire = max(length(vec2<f32>(p.y - 0.3, abs(p.x + 0.0) - 0.08 + 0.0 * wq.x)) - 0.012, -p.z + 0.3);
    res = un(res, U2(wire, 7.0));
    let tz = (fract((p.z - wmove * sign(p.x)) / 1.5) - 0.5) * 1.5;
    res = un(res, U2(max(sd_box(vec3<f32>(abs(p.x) - 0.08, p.y - 0.3, tz), vec3<f32>(0.025, 0.025, 0.06)), -p.z + 0.3), 1.0));
    let st = (fract(p.z / 3.0) - 0.5) * 3.0;
    res = un(res, U2(max(sd_box(vec3<f32>(p.x, p.y - 0.15, st), vec3<f32>(0.2, 0.15, 0.04)), -p.z + 0.5), 6.0));
    let bound = sd_box(p - vec3<f32>(0.0, 3.6, 0.0), vec3<f32>(1.8, 3.7, 1.2));
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }
    // the mast: a lattice of two angles with cross struts, tapering up
    let mw = mix(0.22, 0.12, clamp(p.y / 7.0, 0.0, 1.0));
    var mast = sd_box(vec3<f32>(abs(p.x) - mw, p.y - 3.5, p.z), vec3<f32>(0.03, 3.5, 0.08));
    let ly = (fract(p.y / 0.5) - 0.5) * 0.5;
    let diag = abs(ly + p.x * (0.5 / max(mw, 0.05)) * 0.5 * select(1.0, -1.0, fract(p.y) > 0.5)) - 0.02;
    mast = min(mast, max(max(diag, abs(p.x) - mw), max(abs(p.z) - 0.02, abs(p.y - 3.5) - 3.5)));
    res = un(res, U2(mast, 6.0));
    res = un(res, U2(sd_cyl(p - vec3<f32>(0.0, 7.05, 0.0), 0.15, 0.05), 2.0));
    // the drive at the foot: wire wheel turned by the wire, weighted lever
    let da = s * 1.6;
    let dq = vec3<f32>(p.x, p.y - 0.6, p.z - 0.4);
    let dxy = rot2(da) * dq.zy;
    var wheel = max(abs(length(dq.zy) - 0.3) - 0.03, abs(dq.x) - 0.04);
    wheel = min(wheel, max(max(abs(sector(dxy, 4.0).y) - 0.025, length(dq.zy) - 0.3), abs(dq.x) - 0.02));
    res = un(res, U2(wheel, 0.0));
    res = un(res, U2(sd_cyl(dq.yxz, 0.05, 0.1), 7.0));
    // the weighted lever on the same shaft, its weight a cast disc
    let wa = -0.5 + da * 0.6;
    let lend = vec2<f32>(cos(wa), sin(wa)) * 1.0;
    let lev = sd_capsule(vec3<f32>(dq.z, dq.y, dq.x - 0.12), vec3<f32>(0.0), vec3<f32>(lend, 0.0), 0.03);
    let wt = sd_cyl(vec3<f32>(dq.z - lend.x, dq.x - 0.12, dq.y - lend.y), 0.18, 0.06);
    res = un(res, U2(lev, 2.0));
    res = un(res, U2(wt, 6.0));
    // the up-rod from a crank on the wheel to the arm's crank at the top
    let ca = da + 0.2;
    let cp = vec2<f32>(0.4 + 0.25 * sin(ca), 0.6 + 0.25 * cos(ca) - 0.25);
    let top = vec2<f32>(0.35, 6.55 + (cp.y - 0.6));
    res = un(res, U2(sd_capsule(p, vec3<f32>(0.25, cp.y, cp.x), vec3<f32>(0.25, top.y, 0.32), 0.018), 7.0));
    // the arm: a tapered board, red with a white edge and a white disc
    // end, pivoted at the top; the spectacle plate on the same spindle
    let ang = s * PI * 0.25;
    let aq = p - vec3<f32>(0.0, 6.6, 0.2);
    let ar = rot2(-ang) * aq.xy;
    let bx = ar.x - 1.0;
    let taper = mix(0.12, 0.2, clamp(ar.x / 1.8, 0.0, 1.0));
    var arm = max(sd_box(vec3<f32>(bx, ar.y, aq.z), vec3<f32>(0.95, taper, 0.02)), -ar.x + 0.12);
    let disc = max(length(vec2<f32>(ar.x - 2.05, ar.y)) - 0.3, abs(aq.z) - 0.02);
    let rim = max(arm, -sd_box(vec3<f32>(bx, ar.y, aq.z), vec3<f32>(0.9, taper - 0.04, 0.05)));
    res = un(res, U2(min(arm, disc) + 0.002, 3.0));
    res = un(res, U2(min(rim, max(disc, -(length(vec2<f32>(ar.x - 2.05, ar.y)) - 0.24))), 4.0));
    res = un(res, U2(max(sd_box(vec3<f32>(bx, ar.y, aq.z), vec3<f32>(0.95, 0.03, 0.03)), -ar.x + 0.1), 4.0));
    res = un(res, U2(sd_cyl(vec3<f32>(aq.x, aq.z, aq.y), 0.07, 0.12), 7.0));
    // the spectacle plate below, its two glasses: red (stop) and green
    let sp = rot2(-ang) * (aq.xy);
    let spec_c = vec2<f32>(-0.45, -0.5);
    var plate = sd_box(vec3<f32>(sp.x + 0.2, sp.y + 0.45, aq.z + 0.12), vec3<f32>(0.35, 0.3, 0.015));
    let gr = length(sp - vec2<f32>(-0.35, -0.55)) - 0.12;
    let gg = length(sp - vec2<f32>(-0.35 + 0.0, -0.55) - vec2<f32>(0.3, -0.03)) - 0.12;
    plate = max(plate, -min(gr, gg));
    res = un(res, U2(plate, 2.0));
    // the lamp case behind, glowing through whichever glass sits in front
    let lq = p - vec3<f32>(-0.42, 6.07, 0.05);
    res = un(res, U2(sd_rbox(lq - vec3<f32>(0.0, 0.0, -0.08), vec3<f32>(0.16, 0.2, 0.1), 0.03), 2.0));
    let lit = length(lq.xy) - 0.08 + 0.0 * spec_c.x;
    res = un(res, U2(max(lit, abs(lq.z + 0.04) - 0.03), select(9.0, 8.0, s < 0.5)));
    // the glass itself as a thin coloured disc in the plate
    let glass = max(min(gr, gg), abs(aq.z + 0.12) - 0.008);
    res = un(res, U2(glass, select(9.0, 8.0, s < 0.5)));
    return res;
}

fn look_09() -> Look {
    let k = T / max(LEN, 1.0);
    let up = 1.0 - 0.25 * smoothstep(0.8, 1.0, k);
    let at = vec3<f32>(0.6, mix(1.0, 6.2, up), 0.0);
    let a = mix(0.7, 0.35, k);
    var l = look_default(at + vec3<f32>(4.5 * sin(a), mix(0.8, -0.6, up), 4.5 * cos(a)), at);
    l.fov = 1.0;
    l.key = normalize(vec3<f32>(0.5, 0.8, 0.7));
    l.top = vec3<f32>(0.1, 0.12, 0.16);
    return l;
}
