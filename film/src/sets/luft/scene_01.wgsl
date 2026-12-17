// Scene 01: sternmotor. A nine-cylinder radial cut away from the front:
// one master rod on the single crankpin, eight link rods pinned round its
// big end, the cam ring turning backwards at an eighth of crank speed,
// pushrods and rocker arms on every head. Odd cylinders, then even:
// 1-3-5-7-9-2-4-6-8, one firing on every beat (80 degrees of crank).
// Crank axis z, cylinder 1 straight up, the front (z > 0) cut open.

const L01_RC: f32 = 0.26;  // crank radius
const L01_LM: f32 = 1.25;  // master rod
const L01_RL: f32 = 0.4;   // link pin radius on the big end
const L01_LL: f32 = 0.86;  // link rods
const L01_S: f32 = 0.6981317; // 40 degrees

var<private> l01_th: f32;
var<private> l01_c: vec2f;
var<private> l01_pm: f32;
var<private> l01_phi: f32;

fn l01_v(a: f32) -> vec2f { return vec2f(sin(a), cos(a)); }
fn l01_mod(x: f32, m: f32) -> f32 { return x - m * floor(x / m); }

// Cylinder k's link pin (on the master's big end) and its piston's travel.
fn l01_k(k: i32) -> vec2f { return l01_c + L01_RL * l01_v(f32(k) * L01_S + l01_phi); }
fn l01_s(k: i32) -> f32 {
    if (k == 0) { return l01_pm; }
    let u = l01_v(f32(k) * L01_S);
    let kk = l01_k(k);
    let d = dot(kk, u);
    return d + sqrt(max(L01_LL * L01_LL - (dot(kk, kk) - d * d), 0.0));
}
// The crank angle at which cylinder k fires: odd numbers first.
fn l01_fire(k: i32) -> f32 {
    let pos = select(5 + (k - 1) / 2, k / 2, k % 2 == 0);
    return f32(pos) * 4.0 * PI / 9.0;
}
fn l01_bump(psi: f32, c: f32) -> f32 {
    let d = l01_mod(psi - c + 2.0 * PI, 4.0 * PI) - 2.0 * PI;
    return select(0.0, 0.5 + 0.5 * cos(PI * d / 1.9), abs(d) < 1.9);
}

fn l01_rod(p: vec2f, k: i32) -> f32 {
    let a = select(l01_k(k), l01_c, k == 0);
    let b = f32(l01_s(k)) * l01_v(f32(k) * L01_S);
    return sd_capsule(vec3f(p, 0.0), vec3f(a, 0.0), vec3f(b, 0.0), select(0.045, 0.07, k == 0));
}

fn map_01(p: vec3f) -> vec2f {
    var r = U2(p.y + 3.0, 2.0);
    let rr = length(p.xy);
    let bound = max(rr - 2.55, abs(p.z) - 0.7);
    if (bound > 0.2) { return un(r, U2(bound, 6.0)); }
    // the crankcase: a drum, its front half cut off, a nose behind
    var cc = max(rr - 0.98, abs(p.z) - 0.4);
    cc = max(cc, -(rr - 0.86));
    cc = max(cc, -max(length(sector(p.xy, 9.0) - vec2f(0.92, 0.0)) - 0.3, 0.0));
    r = un(r, U2(max(cc, p.z + 0.02), select(6.0, 3.0, p.z + 0.02 > cc - 0.004)));
    let back = max(rr - 0.86, abs(p.z + 0.36) - 0.04);
    r = un(r, U2(back, 6.0));
    // the crankshaft: shaft, cheek with counterweight, the pin
    r = un(r, U2(max(rr - 0.12, abs(p.z + 0.2) - 0.6), 7.0));
    let cd = normalize(l01_c);
    let cheek = max(min(sd_capsule(vec3f(p.xy, 0.0), vec3f(0.0), vec3f(l01_c, 0.0), 0.16), max(rr - 0.5, dot(p.xy, cd) + 0.05)), abs(p.z + 0.16) - 0.05);
    r = un(r, U2(cheek, 6.0));
    r = un(r, U2(max(length(p.xy - l01_c) - 0.1, abs(p.z + 0.06) - 0.12), 7.0));
    // the master rod's big end, its eight link pins
    var be = max(length(p.xy - l01_c) - 0.5, abs(p.z) - 0.05);
    be = max(be, -(length(p.xy - l01_c) - 0.13));
    r = un(r, U2(be, 1.0));
    // rods: all nine near the middle, only the nearest further out
    let ang = atan2(p.x, p.y);
    let k = i32(l01_mod(round(ang / L01_S), 9.0));
    var rods = 1e5;
    var pins = 1e5;
    if (rr < 0.95) {
        for (var i = 0; i < 9; i++) {
            rods = min(rods, l01_rod(p.xy, i));
            if (i > 0) { pins = min(pins, length(p.xy - l01_k(i)) - 0.05); }
        }
    } else {
        rods = l01_rod(p.xy, k);
    }
    r = un(r, U2(max(rods, abs(p.z) - select(0.03, 0.045, rr > 0.6)), 0.0));
    r = un(r, U2(max(pins, abs(p.z) - 0.07), 7.0));
    // the cam ring in front: four lobes a track, an eighth of crank speed, backwards
    let ca = rot2(l01_th / 8.0) * p.xy;
    let lobes = pow(max(cos(atan2(ca.x, ca.y) * 4.0), 0.0), 8.0);
    let cam = max(max(abs(length(ca) - 0.74) - 0.025 - 0.04 * lobes, abs(p.z - 0.3) - 0.05), 0.0);
    r = un(r, U2(cam, 1.0));
    // the nearest cylinder in its own frame: y out along the bore
    let q = vec3f(rot2(f32(k) * L01_S) * p.xy, p.z);
    let s = l01_s(k);
    let psi = l01_mod(l01_th - l01_fire(k), 4.0 * PI);
    // the barrel, finned, and the head, cut through the bore's axis
    let fin = abs(fract(q.y * 12.0) - 0.5) / 12.0;
    var bar = max(length(q.xz) - 0.36 - select(0.0, 0.1, fin < 0.022 && q.y > 1.15), abs(q.y - 1.5) - 0.45);
    bar = max(bar, -(length(q.xz) - 0.29));
    var head = sd_rbox(q - vec3f(0.0, 2.15, 0.0), vec3f(0.36, 0.22, 0.34), 0.12);
    head = max(head, -max(length(q.xz) - 0.29, abs(q.y - 2.0) - 0.06));
    let cyl = min(bar * 0.8, head);
    r = un(r, U2(max(cyl, q.z), select(select(6.0, 0.0, q.y > 1.92), 3.0, q.z > cyl - 0.004 && length(q.xy - vec2f(0.0, clamp(q.y, 1.0, 2.2))) < 0.42)));
    // the piston with rings and its gudgeon pin
    let pq = q - vec3f(0.0, s + 0.12, 0.0);
    var pis = sd_cyl(pq, 0.285, 0.2);
    let ring = abs(fract(pq.y / 0.05) - 0.5) * 0.05;
    pis = max(pis, -max(max(0.012 - ring, length(pq.xz) - 0.275), abs(pq.y - 0.12) - 0.07));
    pis = max(pis, -max(length(pq.xz) - 0.23, pq.y + 0.05));
    r = un(r, U2(pis, 7.0));
    r = un(r, U2(max(length(q.xy - vec2f(0.0, s)) - 0.05, abs(q.z) - 0.2), 0.0));
    // the charge burning just after firing
    let burn = exp(-psi * 1.6) * step(psi, PI);
    if (burn > 0.2) {
        let top = s + 0.33;
        r = un(r, U2(sd_cyl(q - vec3f(0.0, (top + 1.94) * 0.5, 0.0), 0.28, max((1.94 - top) * 0.5, 0.002)), 8.0));
    }
    // pushrods from the cam ring, rockers, valves: intake left, exhaust right
    for (var v = 0; v < 2; v++) {
        let sx = select(0.13, -0.13, v == 0);
        let lift = l01_bump(psi, select(1.5 * PI, 2.5 * PI, v == 0)) * 0.08;
        let base = vec3f(sx * 0.6, 0.72 + lift, 0.3);
        let top = vec3f(sx * 1.6, 2.25 + lift, 0.3);
        r = un(r, U2(sd_capsule(q, base, top, 0.022), 0.0));
        r = un(r, U2(length(q - base + vec3f(0.0, 0.02, 0.0)) - 0.045, 7.0));
        // the rocker: pivoted above the head, pushed up at one end, the valve down at the other
        let piv = vec3f(sx * 1.6, 2.48, 0.05);
        let tilt = lift * 2.2;
        let rq = q - piv;
        let rq2 = vec3f(rq.x, rot2(tilt * select(1.0, -1.0, v == 0)) * rq.yz);
        r = un(r, U2(sd_rbox(rq2, vec3f(0.04, 0.035, 0.27), 0.02), 7.0));
        r = un(r, U2(max(length(rq.yz) - 0.05, abs(rq.x) - 0.07), 0.0));
        let vq = q - vec3f(sx * 0.7, 2.0 - lift, -0.12);
        r = un(r, U2(min(sd_cyl(vq - vec3f(0.0, 0.26, 0.0), 0.018, 0.26), sd_cyl(vq, 0.09, 0.015)), 0.0));
    }
    // the plug, and its spark at firing
    r = un(r, U2(sd_capsule(q, vec3f(0.3, 2.1, 0.1), vec3f(0.55, 2.25, 0.25), 0.04), 4.0));
    let flash = exp(-psi * 6.0);
    if (flash > 0.03) { r = un(r, U2(length(q - vec3f(0.18, 1.93, 0.0)) - 0.02 - 0.1 * flash, 9.0)); }
    return r;
}

fn look_01() -> Look {
    l01_th = B * 4.0 * PI / 9.0;
    l01_c = L01_RC * l01_v(l01_th);
    l01_pm = l01_c.y + sqrt(L01_LM * L01_LM - l01_c.x * l01_c.x);
    let dm = normalize(vec2f(0.0, l01_pm) - l01_c);
    l01_phi = atan2(dm.x, dm.y);
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(-0.55, 0.5, smoothstep(0.0, 1.0, k));
    let d = mix(5.8, 4.2, smoothstep(0.3, 1.0, k));
    let at = mix(vec3f(0.0, 0.2, 0.0), vec3f(0.0, 1.3, 0.0), smoothstep(0.5, 1.0, k));
    var l = look_default(at + vec3f(d * sin(a), 1.2, d * cos(a)), at);
    l.fov = 0.95;
    l.key = normalize(vec3f(0.5, 0.8, 0.6));
    return l;
}
