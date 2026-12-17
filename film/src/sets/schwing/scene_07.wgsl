// Scene 07 (schwingkreis): an LC circuit as sculpture on a black plinth: a
// big copper coil (left) and a brass parallel-plate capacitor (right),
// joined by two thick copper wires. With theta = 2 pi V0.phase (slowed)
// the top plate's charge is q = Q cos(theta) and the current
// I = Q w sin(theta); the electric energy ~ cos^2 lights the field lines
// between the plates blue, the magnetic energy ~ sin^2 lights the coil's
// field loops orange, both scaled by V0.amp. The bright dashes on the
// copper are the moved charge: displaced along the wire by Q - q, so they
// run at the current and turn round when it does, and they shrink to
// nothing when it is zero.

const S07_C: vec3<f32> = vec3<f32>(-1.55, 0.0, 0.0);   // the coil's centre
const S07_RC: f32 = 0.72;                               // its radius
const S07_H: f32 = 1.05;                                // its half height
const S07_P: f32 = 0.35;                                // its pitch (6 turns)
const S07_WR: f32 = 0.07;                               // its wire
const S07_K: vec3<f32> = vec3<f32>(1.65, 0.0, 0.0);    // the capacitor
const S07_PR: f32 = 0.85;                               // plate radius
const S07_GAP: f32 = 0.32;                              // half the gap
const S07_BASE: f32 = -1.45;

fn s07_theta() -> f32 { return TAU * fract(V0().z / 300.0); }
// The charge moved so far, in dash spacings, and the current's size.
fn s07_shift() -> f32 { return -1.2 * cos(s07_theta()); }
fn s07_cur() -> f32 { return abs(sin(s07_theta())); }

// The wire's two corners (top, the bottom mirrors it).
fn s07_lead(i: i32) -> vec3<f32> {
    if (i == 0) { return vec3<f32>(S07_K.x - S07_PR + 0.05, S07_GAP + 0.06, 0.0); }
    if (i == 1) { return vec3<f32>(0.25, 1.05, 0.0); }
    return vec3<f32>(S07_C.x + S07_RC, S07_H, 0.0);
}

// Distance to a mark on the wire at arc length s (one circuit coordinate).
fn s07_dash(s: f32) -> bool {
    let k = fract(s / 0.55 - s07_shift());
    return k < 0.3 * s07_cur() * clamp(V0().y * 1.6, 0.0, 1.0);
}

fn s07_coil(p: vec3<f32>, lead: f32) -> vec2<f32> {
    let q = p - S07_C;
    let ang = atan2(q.z, q.x);
    let k = q.y / S07_P - ang / TAU;
    let m = round(k);
    let dy = (k - m) * S07_P;
    var d = length(vec2<f32>(length(q.xz) - S07_RC, dy)) - S07_WR;
    d = max(d * 0.8, abs(q.y) - S07_H);
    // arc length down the coil from its top end
    let turn = m + ang / TAU;    // q.y / pitch on the wire
    let s = lead + (S07_H / S07_P - turn) * TAU * S07_RC;
    return U2(d, select(5.0, 14.0, s07_dash(s)));
}

fn map_07(p: vec3<f32>) -> vec2<f32> {
    // the plinth and the floor
    var res = U2(sd_rbox(p - vec3<f32>(0.0, S07_BASE - 0.2, 0.0), vec3<f32>(3.4, 0.2, 1.5), 0.05), 2.0);
    res = un(res, U2(p.y - S07_BASE + 0.4, 2.0));
    res = un(res, U2(p.z + 6.0, 2.0));
    // the coil, on three ceramic posts
    let l01 = length(s07_lead(1) - s07_lead(0));
    let l12 = length(s07_lead(2) - s07_lead(1));
    let lead = l01 + l12;
    let q = p - S07_C;
    let bc = sd_cyl(q, S07_RC + S07_WR + 0.02, S07_H + 0.1);
    if (bc < res.x) {
        res = un(res, s07_coil(p, lead));
    } else { res = un(res, U2(bc + 0.01, 5.0)); }
    for (var i = 0; i < 3; i++) {
        let a = f32(i) * TAU / 3.0 + 0.5;
        let c = S07_C + vec3<f32>(cos(a) * S07_RC, 0.0, sin(a) * S07_RC);
        res = un(res, U2(sd_cyl(p - vec3<f32>(c.x, (S07_BASE - S07_H) * 0.5 - 0.05, c.z), 0.045, (S07_H + S07_BASE) * -0.5 - 0.05), 4.0));
    }
    // the capacitor: two brass plates, the lower on ceramic posts, the
    // upper hung from a gantry behind
    let k = p - S07_K;
    let bk = sd_box(k - vec3<f32>(0.0, 0.0, -0.2), vec3<f32>(S07_PR + 0.1, 1.5, S07_PR + 0.6));
    if (bk < res.x) {
        let ky = vec3<f32>(k.x, abs(k.y) - S07_GAP - 0.025, k.z);
        res = un(res, U2(sd_cyl(ky, S07_PR, 0.025) - 0.01, 1.0));
        res = un(res, U2(sd_torus(ky, S07_PR, 0.035), 1.0));
        for (var i = 0; i < 3; i++) {
            let a = f32(i) * TAU / 3.0 + 1.0;
            let c = vec3<f32>(cos(a), 0.0, sin(a)) * S07_PR * 0.7;
            let y0 = S07_BASE;
            let y1 = -S07_GAP - 0.05;
            var post = sd_cyl(k - vec3<f32>(c.x, 0.5 * (y0 + y1), c.z), 0.05, 0.5 * (y1 - y0));
            // insulator sheds
            let sy = fract((k.y - y0) / 0.12) - 0.5;
            post = min(post, max(length(vec2<f32>(length(k.xz - c.xz) - 0.05, sy * 0.12)) - 0.025, abs(k.y - 0.5 * (y0 + y1)) - 0.5 * (y1 - y0) + 0.08));
            res = un(res, U2(post, 4.0));
        }
        // the gantry: a ceramic column at the back and a brass arm
        res = un(res, U2(sd_cyl(k - vec3<f32>(0.0, (S07_BASE + 1.35) * 0.5, -S07_PR - 0.35), 0.07, (1.35 - S07_BASE) * 0.5), 4.0));
        res = un(res, U2(sd_capsule(k, vec3<f32>(0.0, 1.35, -S07_PR - 0.35), vec3<f32>(0.0, 1.35, 0.0), 0.045), 1.0));
        res = un(res, U2(sd_cyl(k - vec3<f32>(0.0, 0.85, 0.0), 0.05, 0.5), 4.0));
        res = un(res, U2(sd_cyl(k - vec3<f32>(0.0, 0.39, 0.0), 0.09, 0.03), 1.0));
    }
    // the two wires: plate to coil, the bottom one mirrored
    let bw = sd_box(vec3<f32>(p.x + 0.0, abs(p.y) - 0.7, p.z), vec3<f32>(1.3, 0.45, 0.12));
    if (bw < res.x) {
        let pm = vec3<f32>(p.x, abs(p.y), p.z);
        let a = s07_lead(0);
        let b = s07_lead(1);
        let c = s07_lead(2);
        let d0 = sd_capsule(pm, a, b, 0.055);
        let d1 = sd_capsule(pm, b, c, 0.055);
        // arc length from the top plate round the circuit to the bottom plate
        let h0 = clamp(dot(pm - a, b - a) / dot(b - a, b - a), 0.0, 1.0) * l01;
        let h1 = l01 + clamp(dot(pm - b, c - b) / dot(c - b, c - b), 0.0, 1.0) * l12;
        let coil_len = 2.0 * S07_H / S07_P * TAU * S07_RC;
        var s = select(h1, h0, d0 < d1);
        if (p.y < 0.0) { s = 2.0 * lead + coil_len - s; }
        let d = min(d0, d1);
        res = un(res, U2(d, select(5.0, 14.0, s07_dash(s))));
        // the terminals on the plates
        res = un(res, U2(sd_sphere(pm - a, 0.09), 1.0));
    }
    return res;
}

fn look_07() -> Look {
    let k = smoothstep(0.0, 1.0, clamp(T / max(LEN, 1.0), 0.0, 1.0));
    let a = mix(-0.35, 0.4, k);
    let d = mix(6.6, 5.4, k);
    let at = vec3<f32>(0.05, -0.1, 0.0);
    var l = look_default(at + vec3<f32>(d * sin(a), mix(1.7, 0.9, k), d * cos(a)), at);
    l.top = vec3<f32>(0.03, 0.035, 0.05);
    l.bottom = vec3<f32>(0.005, 0.005, 0.008);
    l.key = normalize(vec3<f32>(0.3, 0.9, 0.45));
    l.key_col = vec3<f32>(0.75, 0.75, 0.8);
    return l;
}

// The magnetic flux function of a finite solenoid, roughly: constant on
// a field line, 0 on the axis outside, largest near the winding.
fn s07_psi(rho: f32, y: f32) -> f32 {
    let r2 = rho * rho;
    let a = (y + S07_H) / sqrt(r2 + (y + S07_H) * (y + S07_H) + 0.01);
    let b = (y - S07_H) / sqrt(r2 + (y - S07_H) * (y - S07_H) + 0.01);
    return (a - b) * r2 / (r2 + S07_RC * S07_RC);
}

fn vol_07(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let th = s07_theta();
    let amp = clamp(V0().y * 1.5, 0.0, 1.0);
    let ue = amp * cos(th) * cos(th);
    let ub = amp * sin(th) * sin(th);
    var rgb = vec3<f32>(0.0);
    var alpha = 0.0;
    let blue = vec3<f32>(0.3, 0.6, 1.6);
    let orange = vec3<f32>(1.7, 0.6, 0.12);
    // Field lines, drawn crisply where the ray crosses three planes
    // through each axis.
    for (var i = 0; i < 3; i++) {
        let a = f32(i) * PI / 3.0 + 0.3;
        let dir = vec3<f32>(cos(a), 0.0, sin(a));
        let nrm = vec3<f32>(-sin(a), 0.0, cos(a));
        let dn = dot(rd, nrm);
        if (abs(dn) < 1e-4) { continue; }
        // the coil's loops
        let t = dot(S07_C - ro, nrm) / dn;
        if (t > 0.0 && t < tmax && ub > 0.002) {
            let q = ro + rd * t - S07_C;
            let rho = abs(dot(q, dir));
            let r3 = length(q);
            if (r3 < 2.6) {
                let psi = s07_psi(rho, q.y);
                let e = 0.01;
                let g = vec2<f32>(s07_psi(rho + e, q.y) - psi, s07_psi(rho, q.y + e) - psi) / e;
                let lv = psi * 7.0;
                let dl = abs(fract(lv + 0.5) - 0.5) / 7.0 / max(length(g), 0.05);
                let w = 0.006 + 0.0011 * t;
                let line = exp(-dl * dl / (w * w)) * step(1.5, lv) * smoothstep(2.5, 1.5, r3);
                rgb += orange * line * ub * 0.9;
            }
        }
        // the capacitor's straight lines, bowing out at the rim
        let t2 = dot(S07_K - ro, nrm) / dn;
        if (t2 > 0.0 && t2 < tmax && ue > 0.002) {
            let q = ro + rd * t2 - S07_K;
            let x = dot(q, dir);
            if (abs(q.y) < S07_GAP && abs(x) < S07_PR + 0.25) {
                let yy = q.y / S07_GAP;
                let bow = smoothstep(0.55, 1.0, abs(x) / S07_PR) * 0.18 * (1.0 - yy * yy) * sign(x);
                let xl = x - bow;
                let dl = abs(fract(xl / 0.14 + 0.5) - 0.5) * 0.14;
                let w = 0.006 + 0.0011 * t2;
                let line = exp(-dl * dl / (w * w)) * step(abs(xl), S07_PR - 0.03);
                rgb += blue * line * ue * 1.3;
            }
        }
    }
    // The energy as glow: blue between the plates, orange in the coil.
    let jit = hash(vec3<f32>(rd.xy * 733.0, T));
    for (var j = 0; j < 2; j++) {
        let c = select(S07_C, S07_K, j == 1);
        let r = select(S07_RC * 1.6, S07_PR, j == 1);
        let hh = select(S07_H * 1.5, S07_GAP, j == 1);
        let oc = ro - c;
        let a = dot(rd.xz, rd.xz);
        let b = dot(oc.xz, rd.xz);
        let cc = dot(oc.xz, oc.xz) - r * r;
        let disc = b * b - a * cc;
        if (disc <= 0.0) { continue; }
        let sq = sqrt(disc);
        var t0 = (-b - sq) / a;
        var t1 = (-b + sq) / a;
        let ta = (-hh - oc.y) / rd.y;
        let tb = (hh - oc.y) / rd.y;
        t0 = max(max(t0, min(ta, tb)), 0.0);
        t1 = min(min(t1, max(ta, tb)), tmax);
        if (t1 <= t0) { continue; }
        let n = 14;
        let dt = (t1 - t0) / f32(n);
        for (var i = 0; i < n; i++) {
            let q = oc + rd * (t0 + (f32(i) + jit) * dt);
            if (j == 1) {
                rgb += blue * ue * 0.3 * dt;
                alpha += ue * 0.12 * dt;
            } else {
                let rho = length(q.xz);
                // |B| of a solenoid: strong and even inside, weak outside
                let inside = smoothstep(S07_RC + 0.05, S07_RC - 0.15, rho) * smoothstep(S07_H * 1.4, S07_H * 0.7, abs(q.y));
                let b2 = inside + 0.12 * exp(-dot(q, q) * 0.5);
                rgb += orange * ub * b2 * 0.16 * dt;
                alpha += ub * b2 * 0.06 * dt;
            }
        }
    }
    return vec4<f32>(rgb, clamp(alpha, 0.0, 0.6));
}
