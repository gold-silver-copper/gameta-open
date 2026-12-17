// Scene 08: diesel. A diesel-hydraulic drive cut in half. The engine's
// flywheel spins the torque converter's pump; the oil it throws out
// circulates round the torus (the glowing streaks) through the turbine and
// back through the fixed stator. The turbine starts slow and catches up as
// the train gets going; its shaft goes through the gearbox to two cardan
// shafts with universal joints, down to the axle drives and the wheels.

fn z08_pump() -> f32 { return T * 14.0; }
fn z08_turb() -> f32 { return T * 14.0 * mix(0.2, 0.85, smoothstep(0.0, 1.0, T / max(LEN, 1.0))) - 0.0; }

// angle integrated: the turbine's turn so far
fn z08_turb_a() -> f32 {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    return 14.0 * (0.2 * T + 0.65 * LEN * (k * k * k - 0.5 * k * k * k * k));
}

// A row of vanes in the converter's torus (axis x, section circle of
// radius 0.5 round r = 0.9), between x0 and x1 and out from the core ring:
// each vane a meridional sheet bent by `bend` radians from the inner wall
// to the outer, so the row reads as curved blades.
fn z08_vanes(q: vec3<f32>, ang: f32, n: f32, x0: f32, x1: f32, bend: f32) -> f32 {
    let r = length(q.yz);
    let u = clamp(r - 0.4, 0.0, 1.0);
    let yz = rot2(ang + bend * u * u) * q.yz;
    let s = sector(yz, n);
    let vane = (abs(s.y) - 0.016) * 0.7; // the bend stretches the field
    let ls = length(vec2<f32>(q.x, r - 0.9));
    return max(max(vane, max(ls - 0.48, 0.24 - ls)), max(q.x - x1, x0 - q.x));
}

// The stator: straight vanes set steeply across the flow, at the torus's
// inner wall between turbine outlet and pump inlet, on a fixed hub.
fn z08_stator(q: vec3<f32>) -> f32 {
    let r = length(q.yz);
    let yz = rot2(q.x * 1.8) * q.yz;
    let s = sector(yz, 13.0);
    let vane = (abs(s.y) - 0.018) * 0.6;
    let ring = max(abs(q.x) - 0.075, max(r - 0.69, 0.42 - r));
    let hub = max(abs(q.x) - 0.09, abs(r - 0.38) - 0.04);
    return min(max(vane, ring), hub);
}

fn map_08(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 1.6, 6.0);
    let bound = sd_box(p - vec3<f32>(2.0, -0.3, 0.0), vec3<f32>(6.0, 1.6, 2.2));
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }
    let q = p;
    let r = length(q.yz);
    let sec = vec2<f32>(q.x, r - 0.9);
    let ls = length(sec);
    let pa = z08_pump();
    let ta = z08_turb_a();
    // the converter, cut open (its front half gone, red cut faces). Beyond
    // its bound it is no nearer than the bound, so it is only worked out
    // where it could be the nearest thing.
    let cb = max(abs(q.x) - 0.6, r - 1.5);
    if (cb < res.x) {
        let back = q.z;
        // the housing keeps only its lower back quarter: the upper back
        // quarter is cut away too, baring the vane rows from above
        let wall = abs(ls - 0.5) - 0.03;
        res = un(res, U2(max(wall, max(q.z, q.y)), 6.0));
        res = un(res, U2(max(wall, max(abs(q.z) - 0.005, q.y)), 3.0));
        res = un(res, U2(max(wall, max(abs(q.y) - 0.005, q.z)), 3.0));
        // the core guide ring the vanes carry, pump half and turbine half
        let core = max(abs(ls - 0.22) - 0.022, back);
        res = un(res, U2(max(core, q.x), 1.0));
        res = un(res, U2(max(core, -q.x), 5.0));
        // pump (engine side, x < 0) and turbine (x > 0): curved vane rows
        // bent opposite ways, clear of the stator's slot at the inner wall
        let slot = -max(abs(q.x) - 0.11, sec.y + 0.2);
        res = un(res, U2(max(max(z08_vanes(q, pa, 23.0, -0.48, -0.03, 0.5), slot), back), 1.0));
        res = un(res, U2(max(max(z08_vanes(q, ta, 19.0, 0.03, 0.48, -0.5), slot), back), 5.0));
        // the stator between them, fixed
        res = un(res, U2(max(z08_stator(q), back), 7.0));
        // the oil: streaks running round the section (out through the pump,
        // back through the turbine) while the torus turns
        let flow = T * 3.0;
        let yzf = rot2(pa * 0.5) * q.yz;
        let tor = sector(yzf, 16.0);
        let sc = vec2<f32>(q.x, tor.x - 0.9);
        let ps = rot2(flow) * sc;
        let pol = sector(ps, 7.0);
        let streak = length(vec3<f32>(pol.x - 0.35, pol.y * 0.6, tor.y)) - 0.03;
        res = un(res, U2(max(streak, q.z - 0.1), 9.0));
    }
    // input: the flywheel and the engine's crankshaft end, the input shaft
    let fq = vec3<f32>(q.y, q.x + 1.3, q.z);
    let fw = sd_cyl(fq, 1.25, 0.1);
    let fwr = vec2<f32>(rot2(pa) * q.yz);
    let teeth = max(sd_cyl(fq, 1.3, 0.06), abs(sector(fwr, 90.0).y) - 0.02);
    res = un(res, U2(min(max(fw, -(length(sector(fwr, 6.0) - vec2<f32>(0.7, 0.0)) - 0.2)), teeth), 0.0));
    res = un(res, U2(sd_box(q - vec3<f32>(-2.6, 0.0, 0.0), vec3<f32>(1.0, 1.2, 1.0)), 2.0));
    // output shaft into the gearbox
    res = un(res, U2(sd_cyl(vec3<f32>(q.y, q.x - 1.2, q.z), 0.12, 0.7), 7.0));
    let gb = p - vec3<f32>(2.2, -0.4, 0.0);
    res = un(res, U2(max(sd_rbox(gb, vec3<f32>(0.35, 0.7, 0.55), 0.06), gb.z), 6.0));
    let g1 = sd_gear(vec3<f32>(gb.y - 0.25, gb.x, gb.z), 20.0, 0.32, 0.06, ta);
    let g2 = sd_gear(vec3<f32>(gb.y + 0.36, gb.x, gb.z), 18.0, 0.29, 0.06, mesh_angle(ta, 20.0, 18.0, PI * 0.5));
    res = un(res, U2(min(g1, g2), 1.0));
    // cardan shafts with universal joints, to the axle drives
    let oa = -ta * 20.0 / 18.0;
    for (var i = 0; i < 2; i++) {
        let sgn = f32(i) * 2.0 - 1.0;
        let a = vec3<f32>(2.2 + 0.4 * sgn, -0.76, 0.0);
        let b = vec3<f32>(2.2 + 3.0 * sgn, -1.05, 0.0);
        let d = normalize(b - a);
        var sh = sd_capsule(p, a + d * 0.15, b - d * 0.15, 0.07);
        // the joints: a cross in a yoke at each end, turning
        for (var e = 0; e < 2; e++) {
            let c = select(a, b, e == 1);
            let jq = p - c;
            let ax = dot(jq, d);
            let pp = jq - d * ax;
            let up = vec3<f32>(0.0, 1.0, 0.0) - d * d.y;
            let u = normalize(up);
            let w = cross(d, u);
            let lyz = rot2(oa) * vec2<f32>(dot(pp, u), dot(pp, w));
            let yoke = max(max(length(lyz) - 0.17, abs(ax) - 0.12), -(abs(lyz.y) - 0.07));
            let cross_ = min(sd_box(vec3<f32>(ax, lyz), vec3<f32>(0.035, 0.16, 0.035)), sd_box(vec3<f32>(ax, lyz), vec3<f32>(0.035, 0.035, 0.16)));
            sh = min(sh, min(yoke, cross_));
        }
        res = un(res, U2(sh, 7.0));
        // axle drive box and the wheelset
        let wq = p - vec3<f32>(2.2 + 3.4 * sgn, -1.05, 0.0);
        res = un(res, U2(sd_rbox(wq, vec3<f32>(0.3, 0.3, 0.35), 0.05), 6.0));
        res = un(res, U2(sd_cyl(wq.xzy, 0.08, 1.6), 0.0));
        let wa = oa * 0.3;
        let wxy = rot2(wa) * wq.xy;
        let wr = length(wq.xy);
        let wh = max(wr - 0.55, abs(abs(wq.z) - 1.2) - 0.07);
        let fl = max(wr - 0.6, abs(abs(wq.z) - 1.15) - 0.015);
        let hole = length(sector(wxy, 6.0) - vec2<f32>(0.33, 0.0)) - 0.09;
        res = un(res, U2(max(min(wh, fl), -hole), 3.0));
    }
    return res;
}

fn look_08() -> Look {
    let k = T / max(LEN, 1.0);
    let a = mix(-0.25, 0.45, smoothstep(0.0, 1.0, k));
    let at = vec3<f32>(mix(0.0, 1.8, k), mix(0.0, -0.4, k), 0.0);
    var l = look_default(at + vec3<f32>(5.6 * sin(a), mix(1.8, 2.4, k), 5.6 * cos(a)), at);
    l.fov = 1.0;
    l.key = normalize(vec3<f32>(0.4, 0.9, 0.7));
    return l;
}
