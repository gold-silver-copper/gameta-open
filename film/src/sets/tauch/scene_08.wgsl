// Scene 08: torpedo. A torpedo cut open behind its closed warhead: the
// battery, the depth gear (the hydrostat's diaphragm and the pendulum,
// linked to the horizontal rudders), the gyro steering the vertical
// rudders, the electric motor and, at the tail, two propellers on
// coaxial shafts turning in opposite directions.

var<private> t08_pend: f32;
var<private> t08_vr: f32;
var<private> t08_hr: f32;
var<private> t08_sp: f32;

const T08_R: f32 = 0.45;

// The body's radius along z (nose +4.6, tail -4.4).
fn t08_rad(z: f32) -> f32 {
    let nose = clamp((z - 3.2) / 1.4, 0.0, 1.0);
    let tail = clamp((-z - 2.8) / 1.6, 0.0, 1.0);
    return T08_R * sqrt(1.0 - nose * nose) * (1.0 - 0.75 * tail * tail);
}

fn t08_cut(d: vec2f, p: vec3f) -> vec2f {
    let c = max(-p.x, p.z - 2.6);
    return U2(max(d.x, -c), select(d.y, 3.0, -c > d.x - 0.004));
}

fn map_08(p: vec3f) -> vec2f {
    let bound = sd_box(p - vec3f(0.0, 0.0, 0.0), vec3f(0.85, 0.85, 4.9));
    if (bound > 0.3) { return U2(bound, 0.0); }
    var r = U2(1e5, 0.0);
    let rr = length(p.xy);
    // the shell; the warhead stays whole
    let sh = max(abs(rr - t08_rad(p.z)) * 0.8 - 0.02, max(p.z - 4.6, -p.z - 4.4));
    let war = max(rr - t08_rad(p.z), max(p.z - 4.6, 2.6 - p.z)) * 0.8;
    r = un(r, t08_cut(U2(sh, 6.0), p));
    r = un(r, U2(war, 6.0));
    r = un(r, U2(max(length(vec2f(rr - T08_R, p.z - 2.6)) - 0.02, 0.0), 1.0));
    // bulkheads between the sections
    let bz = array<f32, 4>(2.6, 0.5, -0.7, -2.6);
    for (var i = 0; i < 4; i++) {
        let d = max(abs(p.z - bz[i]) - 0.02, rr - t08_rad(p.z) + 0.01);
        r = un(r, t08_cut(U2(d, 6.0), p));
    }
    if (rr - T08_R < r.x) {
        // the battery: cells in rows
        let cz = p.z - 1.55;
        let bq = vec3f(p.x - 0.2 * clamp(round(p.x / 0.2), -1.0, 1.0), p.y - 0.2 * clamp(round(p.y / 0.2), -1.0, 1.0), cz - 0.25 * clamp(round(cz / 0.25), -3.0, 3.0));
        let cell = max(sd_rbox(bq, vec3f(0.08, 0.08, 0.1), 0.01), rr - 0.4);
        r = un(r, U2(max(cell, abs(cz) - 0.95), 2.0));
        r = un(r, U2(max(length(bq - vec3f(0.0, 0.0, 0.11)) - 0.025, abs(cz) - 0.95), 1.0));
        // the hydrostat: a diaphragm on the bulkhead, its spring
        let hq = p - vec3f(0.0, -0.2, 0.4);
        let dia = sd_cyl(hq.xzy, 0.16, 0.012 + 0.006 * sin(B * PI / 2.0));
        r = un(r, U2(dia, 1.0));
        let sz = hq.z + 0.12;
        let coil = max(length(vec2f(length(hq.xy) - 0.06, sz - 0.03 * round(sz / 0.03) )) - 0.01, abs(sz) - 0.1);
        r = un(r, U2(coil, 7.0));
        // the pendulum, swinging fore and aft from its pivot
        let pq = p - vec3f(0.0, 0.32, 0.2);
        let pyz = rot2(t08_pend) * pq.yz;
        let pend = min(sd_capsule(vec3f(pq.x, pyz), vec3f(0.0), vec3f(0.0, -0.36, 0.0), 0.015), length(vec3f(pq.x, pyz.x + 0.36, pyz.y)) - 0.06);
        r = un(r, U2(pend, 1.0));
        r = un(r, U2(max(length(pq.yz) - 0.025, abs(pq.x) - 0.12), 7.0));
        // the gyro in its gimbal, spinning about z
        let gq = p - vec3f(0.0, 0.05, -0.3);
        let gr = rot2(t08_sp * 3.0) * gq.xy;
        let ws = sector(gr, 6.0);
        var gy = max(abs(length(gr) - 0.17) - 0.03, abs(gq.z) - 0.05);
        gy = min(gy, max(sd_box(vec3f(ws.x - 0.09, ws.y, gq.z), vec3f(0.08, 0.015, 0.02)), length(gr) - 0.17));
        r = un(r, U2(gy, 7.0));
        let gim = max(abs(length(gq.yz) - 0.26) - 0.015, abs(gq.x) - 0.03);
        r = un(r, U2(min(gim, max(length(gq.xy) - 0.015, abs(gq.z) - 0.27)), 1.0));
        // the motor: stator, windings, rotor
        let mz = p.z + 1.65;
        let st = max(abs(rr - 0.36) - 0.04, abs(mz) - 0.85);
        r = un(r, t08_cut(U2(st, 6.0), p));
        let wn = sector(p.xy, 14.0);
        r = un(r, U2(max(sd_box(vec3f(wn.x - 0.28, wn.y, mz), vec3f(0.035, 0.025, 0.88)), p.x), 5.0));
        let ra = rot2(t08_sp) * p.xy;
        let rs = sector(ra, 8.0);
        let rot = max(max(length(ra) - 0.2, abs(mz) - 0.8), -max(abs(rs.y) - 0.02, 0.15 - rs.x));
        r = un(r, U2(rot, 0.0));
        // rods: pendulum to horizontal rudders, gyro to vertical
        let rq = vec3f(p.x, p.y, p.z);
        let r1 = sd_capsule(rq, vec3f(0.12, 0.2, 0.1 + t08_hr * 0.2), vec3f(0.12, 0.2, -4.0 + t08_hr * 0.2), 0.012);
        let r2 = sd_capsule(rq, vec3f(0.15, -0.05, -0.4 + t08_vr * 0.2), vec3f(0.15, -0.05, -4.0 + t08_vr * 0.2), 0.012);
        r = un(r, U2(min(r1, r2), 7.0));
    }
    // the shafts: outer and inner
    r = un(r, U2(max(rr - 0.05, abs(p.z + 3.45) - 1.2), 7.0));
    // the fins and rudders at the tail
    let fz = p.z + 3.95;
    let fq = vec3f(abs(p.x), abs(p.y), fz);
    let fin = min(sd_box(vec3f(p.x, fq.y - 0.35, fz), vec3f(0.012, 0.25, 0.22)), sd_box(vec3f(fq.x - 0.35, p.y, fz), vec3f(0.25, 0.012, 0.22)));
    r = un(r, U2(fin, 6.0));
    let vq = vec3f(p.x, fq.y - 0.35, fz + 0.3);
    let vxz = rot2(t08_vr) * vec2f(vq.x, vq.z);
    let vrud = sd_box(vec3f(vxz.x, vq.y, vxz.y + 0.08), vec3f(0.01, 0.23, 0.08));
    let hq2 = vec3f(fq.x - 0.35, p.y, fz + 0.3);
    let hyz = rot2(t08_hr) * vec2f(hq2.y, hq2.z);
    let hrud = sd_box(vec3f(hq2.x, hyz.x, hyz.y + 0.08), vec3f(0.23, 0.01, 0.08));
    r = un(r, U2(min(vrud, hrud), 12.0));
    // the two screws: four blades each, turning opposite ways
    for (var i = 0; i < 2; i++) {
        let z0 = select(-4.45, -4.75, i == 1);
        let dir = select(1.0, -1.0, i == 1);
        let q = vec3f(rot2(t08_sp * dir) * p.xy, p.z - z0);
        let s = sector(q.xy, 4.0);
        let blade = max(sd_box(vec3f(s.x - 0.2, s.y - q.z * dir * 1.2, q.z), vec3f(0.16, 0.012, 0.07)), length(q) - 0.38);
        r = un(r, U2(min(blade * 0.8, max(length(q.xy) - 0.07, abs(q.z) - 0.1)), 1.0));
    }
    return r;
}

fn look_08() -> Look {
    let nb = LEN * 125.0 / 60.0;
    let b = B * 24.0 / nb;
    t08_pend = 0.35 * sin(B * PI / 4.0);
    t08_hr = -t08_pend * 0.7;
    t08_vr = 0.3 * sin(B * PI / 8.0 + 1.0);
    t08_sp = T * 7.0;
    let z = mix(1.6, -2.6, smoothstep(0.0, 22.0, b));
    let at = vec3f(0.0, -0.1, z);
    let a = 0.4 + 0.3 * sin(T * 0.25);
    var l = t00_look(at + vec3f(3.4 * cos(a), 1.4, 3.4 * sin(a) + 0.4), at);
    l.fov = 1.0;
    return l;
}
