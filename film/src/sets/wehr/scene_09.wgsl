// Scene 09: motor. A V12 tank engine cut away: two banks of six at 60
// degrees on one six-throw crankshaft, forked rods on the left bank
// straddling plain rods on the right, an overhead camshaft per bank, the
// valves and sparks in firing order (one cylinder every 60 degrees, two a
// beat), the flywheel and the two cooling fans behind. The castings are
// cut through each bank's axis, their faces signal red.

const W09_RC: f32 = 0.32;  // crank radius
const W09_L: f32 = 1.15;   // rod length
const W09_SP: f32 = 1.0;   // throw spacing along z
const W09_HEAD: f32 = 2.05; // the head's face, along the bank
const W09_CAM: f32 = 2.72;  // the camshaft, along the bank
const W09_BANK: f32 = 0.5235988; // 30 degrees

var<private> w09_th: f32;

fn w09_mod(x: f32, m: f32) -> f32 { return x - m * floor(x / m); }

// Bank A fires its cylinders 1-5-3-6-2-4 at these crank angles; bank B
// each 60 degrees later.
fn w09_fire(i: i32) -> f32 {
    var f = array<f32, 6>(0.0, 8.37758, 4.18879, 10.47198, 2.0944, 6.28319);
    return f[clamp(i, 0, 5)];
}

fn w09_bump(psi: f32, c: f32) -> f32 {
    let d = w09_mod(psi - c + 2.0 * PI, 4.0 * PI) - 2.0 * PI;
    return select(0.0, 0.5 + 0.5 * cos(PI * d / 2.1), abs(d) < 2.1);
}

// One cylinder's moving parts: bank b (0 left, 1 right), throw i, dz its offset.
fn w09_cyl(p: vec3f, b: i32, i: i32, dz: f32) -> vec2f {
    let beta = select(-W09_BANK, W09_BANK, b == 1);
    let fire = w09_fire(i);
    let alpha = w09_th - fire - W09_BANK;
    let psi = w09_mod(w09_th - fire - select(0.0, 2.0 * W09_BANK, b == 1), 4.0 * PI);
    let q = vec3f(rot2(beta) * p.xy, dz);
    let pl = rot2(beta) * (W09_RC * vec2f(sin(alpha), cos(alpha)));
    let s = pl.y + sqrt(W09_L * W09_L - pl.x * pl.x);
    var r = U2(1e5, 0.0);
    // the piston with its ring grooves
    let pq = q - vec3f(0.0, s + 0.15, 0.0);
    var pis = sd_cyl(pq, 0.36, 0.24);
    let ring = abs(fract((pq.y - 0.05) / 0.06) - 0.5) * 0.06;
    pis = max(pis, -max(max(0.018 - ring, length(pq.xz) - 0.345), abs(pq.y - 0.14) - 0.09));
    pis = max(pis, -max(length(pq.xz) - 0.3, pq.y + 0.08));
    r = un(r, U2(pis, 7.0));
    // the rod: forked on the left bank, plain on the right
    let big = vec3f(pl.x, pl.y, 0.0);
    let small = vec3f(0.0, s, 0.0);
    var rod: f32;
    if (b == 0) {
        let fz = vec3f(q.x, q.y, abs(q.z) - 0.11);
        let mid = mix(big, small, 0.45);
        let prong = sd_capsule(fz, big, vec3f(mid.x, mid.y, 0.0), 0.05);
        let beam = sd_capsule(q, vec3f(mid.x, mid.y, 0.0), small, 0.06);
        let yoke = sd_capsule(q, vec3f(mid.x, mid.y, -0.11), vec3f(mid.x, mid.y, 0.11), 0.07);
        let eye = max(length(q.xy - pl) - 0.15, abs(abs(q.z) - 0.11) - 0.04);
        rod = min(min(prong, beam), min(yoke, eye));
    } else {
        let beam = sd_capsule(q, big, small, 0.055);
        let eye = max(length(q.xy - pl) - 0.15, abs(q.z) - 0.05);
        rod = smin(beam, eye, 0.04);
    }
    rod = min(rod, max(length(q.xy - vec2f(0.0, s)) - 0.09, abs(q.z) - 0.07));
    r = un(r, U2(rod, select(11.0, 0.0, b == 0)));
    // valves and cams: intake inboard, exhaust outboard
    let open = vec2f(w09_bump(psi, 2.5 * PI), w09_bump(psi, 1.5 * PI)) * 0.1;
    for (var v = 0; v < 2; v++) {
        let vx = select(0.15, -0.15, v == 0);
        let lift = open[v];
        let vq = q - vec3f(vx, W09_HEAD - lift, 0.0);
        let head = sd_cyl(vq - vec3f(0.0, 0.02, 0.0), 0.12, 0.02);
        let stem = smin(sd_cyl(vq - vec3f(0.0, 0.3, 0.0), 0.022, 0.3), head, 0.04);
        let tappet = sd_cyl(vq - vec3f(0.0, W09_CAM - W09_HEAD - 0.17, 0.0), 0.08, 0.06);
        r = un(r, U2(min(stem, tappet), 0.0));
        let cq = q - vec3f(vx, W09_CAM, 0.0);
        let c = select(1.5 * PI, 2.5 * PI, v == 0);
        let d = w09_mod(psi - c + 2.0 * PI, 4.0 * PI) - 2.0 * PI;
        let ang = atan2(cq.x, -cq.y) + d * 0.5;
        let bump = select(0.0, 0.5 + 0.5 * cos(PI * ang / 1.05), abs(ang) < 1.05);
        let lobe = max((length(cq.xy) - 0.1 - 0.1 * bump) * 0.7, abs(cq.z) - 0.06);
        r = un(r, U2(lobe, 7.0));
    }
    // the plug, from outboard; the spark at firing, the charge burning after
    let ob = select(-1.0, 1.0, b == 1);
    let a = vec3f(0.12 * ob, W09_HEAD + 0.12, 0.2);
    let ins = sd_capsule(q, a + vec3f(0.12 * ob, 0.05, 0.0), a + vec3f(0.5 * ob, 0.25, 0.0), 0.05);
    r = un(r, U2(ins, 4.0));
    let flash = exp(-psi * 5.0);
    if (flash > 0.02) {
        r = un(r, U2(length(q - vec3f(0.0, W09_HEAD - 0.08, 0.1)) - 0.03 - 0.12 * flash, 9.0));
    }
    let burn = exp(-psi * 1.4) * step(psi, PI);
    if (burn > 0.25) {
        let top = s + 0.39;
        r = un(r, U2(sd_cyl(q - vec3f(0.0, (top + W09_HEAD) * 0.5, 0.0), 0.37, max((W09_HEAD - top) * 0.5, 0.001)), 8.0));
    }
    return r;
}

// One bank's casting: block and head, bores and camway, cut at local x > 0.
fn w09_bank(p: vec3f, b: i32) -> vec2f {
    let beta = select(-W09_BANK, W09_BANK, b == 1);
    let q = vec3f(rot2(beta) * p.xy, p.z);
    var bz = q.z + 2.5 * W09_SP;
    bz = bz - W09_SP * clamp(round(bz / W09_SP), 0.0, 5.0);
    let outer = sd_rbox(q - vec3f(0.0, 1.6, 0.0), vec3f(0.55, 0.95, 3.0), 0.05);
    let bore = max(length(vec2f(q.x, bz)) - 0.375, abs(q.y - 1.3) - 0.76);
    let valves = sd_box(vec3f(q.x, q.y - 2.3, bz), vec3f(0.3, 0.27, 0.16));
    let camway = max(length(q.xy - vec2f(0.0, W09_CAM)) - 0.28, abs(q.z) - 2.95);
    let blk = max(outer, -min(min(bore, valves), camway));
    var r = U2(max(blk, q.x), select(6.0, 3.0, q.x > blk - 0.004));
    let cover = sd_rbox(q - vec3f(0.0, 2.95, 0.0), vec3f(0.42, 0.16, 2.95), 0.12);
    r = un(r, U2(max(cover, q.x), select(2.0, 3.0, q.x > cover - 0.004)));
    let cs = max(length(q.xy - vec2f(0.0, W09_CAM)) - 0.05, abs(q.z) - 3.3);
    r = un(r, U2(cs, 7.0));
    // the cam drive at the back
    r = un(r, U2(sd_gear(vec3f(q.x, q.z - 3.25, q.y - W09_CAM), 24.0, 0.3, 0.03, w09_th * 0.5), 1.0));
    return r;
}

fn map_09(p: vec3f) -> vec2f {
    var r = U2(p.y + 1.7, 2.0);
    let bound = sd_box(p - vec3f(0.0, 1.0, 0.6), vec3f(2.6, 2.4, 4.3));
    if (bound > 0.3) { return un(r, U2(bound, 6.0)); }
    // the crankcase, cut open on the right
    let cc = sd_rbox(p - vec3f(0.0, -0.45, 0.0), vec3f(0.95, 0.85, 3.05), 0.1);
    var mx = p.z + 2.5 * W09_SP - 0.5;
    mx = mx - W09_SP * clamp(round(mx / W09_SP), 0.0, 6.0) ;
    let hollow = max(sd_box(p - vec3f(0.0, -0.3, 0.0), vec3f(0.82, 0.8, 2.95)), 0.07 - abs(mx));
    var cs = max(cc, -hollow);
    cs = max(cs, -(length(p.xy) - 0.13));
    r = un(r, U2(max(cs, p.x), select(6.0, 3.0, p.x > cs - 0.004)));
    let sump = sd_rbox(p - vec3f(0.0, -1.4, 0.0), vec3f(0.8, 0.2, 2.9), 0.1);
    r = un(r, U2(max(sump, p.x), select(2.0, 3.0, p.x > sump - 0.004)));
    r = un(r, w09_bank(p, 0));
    r = un(r, w09_bank(p, 1));
    // the crankshaft: journals, and the nearest throw
    r = un(r, U2(max(length(p.xy) - 0.13, abs(p.z) - 3.5), 7.0));
    let i = i32(clamp(round((p.z + 2.5 * W09_SP) / W09_SP), 0.0, 5.0));
    let dz = p.z - (f32(i) - 2.5) * W09_SP;
    let pa = w09_th - w09_mod(w09_fire(i), TAU);
    let pin = W09_RC * vec2f(sin(pa), cos(pa));
    let pd = pin / W09_RC;
    let cpin = max(length(p.xy - pin) - 0.11, abs(dz) - 0.32);
    let wz = abs(abs(dz) - 0.38) - 0.05;
    let arm = sd_capsule(vec3f(p.xy, 0.0), vec3f(0.0), vec3f(pin, 0.0), 0.17);
    let cw = max(length(p.xy) - 0.46, dot(p.xy, pd) + 0.03);
    r = un(r, U2(min(cpin, max(min(arm, cw), wz)), 6.0));
    r = un(r, w09_cyl(p, 0, i, dz));
    r = un(r, w09_cyl(p, 1, i, dz));
    // the flywheel and, behind it, the two cooling fans on their shafts
    let fq = p - vec3f(0.0, 0.0, 3.55);
    let fxy = rot2(-w09_th) * fq.xy;
    var fw = sd_cyl(fq.xzy, 0.95, 0.09);
    fw = max(fw, -(length(sector(fxy, 6.0) - vec2f(0.55, 0.0)) - 0.15));
    r = un(r, U2(fw, 6.0));
    r = un(r, U2(sd_box(vec3f(fxy.x - 0.75, fxy.y, fq.z + 0.1), vec3f(0.15, 0.03, 0.01)), 3.0));
    let nq = vec3f(abs(p.x) - 1.15, p.y - 2.2, p.z - 4.2);
    let fan_b = length(nq.xy) - 0.85;
    if (fan_b < 0.3) {
        let ang = -w09_th * 2.5 * sign(p.x);
        let bxy = sector(rot2(ang) * nq.xy, 9.0);
        let tw = nq.z + bxy.y * 0.35;
        let blade = sd_box(vec3f(bxy.x - 0.42, bxy.y, tw * 0.9), vec3f(0.3, 0.09, 0.012));
        let hub = sd_cyl(nq.xzy, 0.15, 0.12);
        r = un(r, U2(min(blade * 0.8, hub), 1.0));
        let shroud = max(abs(length(nq.xy) - 0.8) - 0.03, abs(nq.z) - 0.2);
        r = un(r, U2(max(shroud, -nq.y), 2.0));
        let shaft = max(length(nq.xy) - 0.04, abs(nq.z + 0.4) - 0.4);
        r = un(r, U2(shaft, 7.0));
    } else {
        r = un(r, U2(fan_b, 1.0));
    }
    return r;
}

fn look_09() -> Look {
    w09_th = B * TAU / 3.0;
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let ko = smoothstep(0.0, 0.55, k);
    let a = mix(-0.9, 0.95, ko);
    let at0 = vec3f(0.0, 0.9, 0.0);
    let eye0 = at0 + vec3f(8.8 * sin(a), 3.4, -8.8 * cos(a));
    let kt = smoothstep(0.5, 1.0, k);
    let ez = mix(-4.2, 2.6, kt);
    let eye1 = vec3f(5.6, 3.0, ez);
    let at1 = vec3f(0.0, 0.8, ez + 2.2);
    let m = smoothstep(0.42, 0.62, k);
    var l = look_default(mix(eye0, eye1, m), mix(at0, at1, m));
    l.fov = 0.9;
    l.key = normalize(vec3f(0.55, 0.85, -0.5));
    l.key_col = vec3f(1.0, 0.96, 0.9) * 1.3;
    return l;
}
