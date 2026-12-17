// Scene 07 (evolution): soft-bodied walkers evolve to walk, on the GPU
// (sim/s07.rs, sim/s07_walk.wgsl: 256 walkers tried at once, 64
// generations). Each walker is sixteen masses and 39 muscles in a plane,
// drawn as a puffed body with legs, a tail and a head with eyes, coloured
// by its lineage (an inherited hue), its muscles glowing as they contract.
// Act 0: the 64 founders flop in their lanes at real speed while behind
// them, on the board, the family tree of the best grows generation by
// generation over the curve of the best and mean distance walked. Act 1:
// the champion of every generation walks in its own lane (the front of
// the field a wedge, generation 1 at the near side), and on the track in
// front the best of generation 1 beside the best of generation 30. Act 2:
// the last champion close, walking in front of its own family tree, its
// line of descent burning gold back to the founder it came from.

const K07_HDR: i32 = 0;
const K07_BODY: i32 = 64;
const K07_BS: i32 = 72;
const K07_GEN: i32 = 36352;
const K07_P: i32 = 256;
const K07_BEST: i32 = 147840;
const K07_MEAN: i32 = 147904;
const K07_TREE: i32 = 147968;
const K07_TCOUNT: i32 = 152064;

const K07_LANE: f32 = 0.65;
const K07_Z0: f32 = 2.0;
// the track in front: the best of generation 1, of generation 30
const K07_ZH1: f32 = -1.35;
const K07_ZH30: f32 = -0.25;
// the board: a plane at z, its tree and its curve
const K07_BZ: f32 = 47.5;
const K07_XB0: f32 = -2.0;
const K07_XB1: f32 = 38.0;
const K07_TY0: f32 = 8.0;
const K07_TY1: f32 = 20.5;
const K07_CY0: f32 = 2.0;
const K07_CY1: f32 = 6.8;

fn k07_act() -> f32 { return G(K07_HDR + 17); }
fn k07_b(b: i32) -> i32 { return K07_BODY + (K07_P + b) * K07_BS; }
fn k07_m(o: i32, i: i32) -> vec2<f32> { return vec2<f32>(G(o + i * 2), G(o + i * 2 + 1)); }
fn k07_gene(b: i32, i: i32) -> f32 { return G(K07_GEN + (K07_P + b) * 96 + i); }

fn k07_hue(h: f32) -> vec3<f32> {
    let c = 0.5 + 0.5 * cos(TAU * (fract(h) + vec3<f32>(0.0, 0.33, 0.67)));
    return mix(vec3<f32>(0.9, 0.85, 0.8), c * c, 0.82);
}

// Signed distance to a body polygon: top 0..4, then the belly 9..5.
fn k07_poly(q: vec2<f32>, o: i32) -> f32 {
    let ix = array<i32, 10>(0, 1, 2, 3, 4, 9, 8, 7, 6, 5);
    var vj = k07_m(o, 5);
    var d = dot(q - vj, q - vj);
    var s = 1.0;
    for (var i = 0; i < 10; i++) {
        let vi = k07_m(o, ix[i]);
        let e = vj - vi;
        let w = q - vi;
        let b = w - e * clamp(dot(w, e) / max(dot(e, e), 1e-8), 0.0, 1.0);
        d = min(d, dot(b, b));
        let c = vec3<bool>((q.y >= vi.y), (q.y < vj.y), (e.x * w.y > e.y * w.x));
        if (all(c) || all(!c)) { s = -s; }
        vj = vi;
    }
    return s * sqrt(d);
}

fn k07_cap(p: vec3<f32>, a: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    return sd_capsule(p, vec3<f32>(a, 0.0), vec3<f32>(b, 0.0), r);
}

// Walker b (a shown body) at lane depth zc: distance and part (0 skin, 1
// eye, 2 pupil). p is the point in world space.
fn k07_walker(p: vec3<f32>, b: i32, zc: f32) -> vec2<f32> {
    let o = k07_b(b);
    let lp = vec3<f32>(p.xy, p.z - zc);
    let fat = k07_gene(b, 15);
    let wz = 0.11 + 0.07 * fat;
    // body: the polygon, puffed to a pillow
    let sp = k07_poly(lp.xy, o);
    let rr = wz * 0.85;
    let e = vec2<f32>(sp + rr - 0.03, abs(lp.z) - wz + rr);
    var d = min(max(e.x, e.y), 0.0) + length(max(e, vec2<f32>(0.0))) - rr;
    // legs
    let lr = 0.03 + 0.025 * fat;
    let hips = array<i32, 4>(5, 6, 8, 9);
    for (var f = 0; f < 4; f++) {
        d = smin(d, k07_cap(lp, k07_m(o, hips[f]), k07_m(o, 10 + f), lr), 0.05);
    }
    // tail, neck and head
    let rear = (k07_m(o, 0) + k07_m(o, 5)) * 0.5;
    d = smin(d, k07_cap(lp, rear, k07_m(o, 15), 0.03), 0.06);
    let front = (k07_m(o, 4) + k07_m(o, 9)) * 0.5;
    let hc = k07_m(o, 14);
    let hr = 0.075 + 0.06 * k07_gene(b, 13);
    d = smin(d, k07_cap(lp, front, hc, 0.05), 0.05);
    d = smin(d, sd_sphere(lp - vec3<f32>(hc, 0.0), hr), 0.04);
    return vec2<f32>(d, 0.0);
}

// Which part of walker b the surface point p is (0 skin, 1 eye, 2 pupil):
// eyes painted on the head, looking the way it goes.
fn k07_part(p: vec3<f32>, b: i32, zc: f32) -> f32 {
    let o = k07_b(b);
    let lp = vec3<f32>(p.xy, p.z - zc);
    let front = (k07_m(o, 4) + k07_m(o, 9)) * 0.5;
    let hc = k07_m(o, 14);
    let hr = 0.075 + 0.06 * k07_gene(b, 13);
    let fw = normalize(hc - front + vec2<f32>(1e-4, 0.0));
    let up = vec2<f32>(-fw.y, fw.x);
    var part = 0.0;
    for (var k = -1.0; k < 2.0; k += 2.0) {
        let ec = vec3<f32>(hc + fw * hr * 0.75 + up * hr * 0.4, k * hr * 0.5);
        if (length(lp - ec) < hr * 0.42) { part = 1.0; }
        let pc = ec + vec3<f32>(fw * hr * 0.3, k * hr * 0.1);
        if (length(lp - pc) < hr * 0.24) { part = 2.0; }
    }
    return part;
}

// Walker b's bounding box distance (its masses' box, grown by its flesh).
fn k07_box(p: vec3<f32>, b: i32, zc: f32) -> f32 {
    let o = k07_b(b) + 68;
    let lo = vec2<f32>(G(o), G(o + 1)) - vec2<f32>(0.22);
    let hi = vec2<f32>(G(o + 2), G(o + 3)) + vec2<f32>(0.22);
    return sd_box(p - vec3<f32>((lo + hi) * 0.5, zc), vec3<f32>((hi - lo) * 0.5, 0.26));
}

// Every walker near p: distance, part, body (-1 none).
fn k07_walkers(p: vec3<f32>) -> vec3<f32> {
    var r = vec3<f32>(1e9, 0.0, -1.0);
    let act = k07_act();
    // far from the box round every lane's walker (and the two in front): that far
    let gl = vec2<f32>(G(K07_HDR + 20), G(K07_HDR + 21)) - vec2<f32>(0.22);
    let gh = vec2<f32>(G(K07_HDR + 22), G(K07_HDR + 23)) + vec2<f32>(0.22);
    let gz = select(K07_Z0 - 0.3, K07_ZH1 - 0.3, act > 0.5);
    let gb = sd_box(p - vec3<f32>((gl + gh) * 0.5, (gz + K07_Z0 + 63.0 * K07_LANE + 0.3) * 0.5), vec3<f32>((gh - gl) * 0.5, (K07_Z0 + 63.0 * K07_LANE + 0.3 - gz) * 0.5));
    if (gb > 0.3) { return vec3<f32>(gb, 0.0, -1.0); }
    let li = clamp(round((p.z - K07_Z0) / K07_LANE), 0.0, 63.0);
    let zc = K07_Z0 + li * K07_LANE;
    let bx = k07_box(p, i32(li), zc);
    var d = bx;
    if (bx < 0.02) {
        let w = k07_walker(p, i32(li), zc);
        r = vec3<f32>(w.x, w.y, li);
        d = w.x;
    }
    // the next lanes' walkers: their own boxes; the lanes beyond are at
    // least two half lanes off, and inside the box round them all
    for (var k = -1.0; k < 2.0; k += 2.0) {
        let ln = li + k;
        if (ln >= 0.0 && ln <= 63.0) { d = min(d, k07_box(p, i32(ln), K07_Z0 + ln * K07_LANE)); }
    }
    let edge = K07_LANE * 0.5 - abs(p.z - zc);
    let gq = abs(p.xy - (gl + gh) * 0.5) - (gh - gl) * 0.5;
    let far = max(length(max(gq, vec2<f32>(0.0))), max(edge, 0.0) + K07_LANE * 1.5 - 0.27);
    d = min(d, far);
    r.x = d;
    if (act > 0.5) {
        for (var h = 0; h < 2; h++) {
            let zh = select(K07_ZH1, K07_ZH30, h == 1);
            let hb = k07_box(p, 64 + h, zh);
            if (hb < r.x) {
                if (hb < 0.02) {
                    let w = k07_walker(p, 64 + h, zh);
                    if (w.x < r.x) { r = vec3<f32>(w.x, w.y, f32(64 + h)); }
                } else {
                    r = vec3<f32>(hb, 0.0, -1.0);
                }
            }
        }
    }
    return r;
}

fn map_07(p: vec3<f32>) -> vec2<f32> {
    // the field: lanes of black enamel and iron, metre marks, a brass start
    let li = round((p.z - K07_Z0) / K07_LANE);
    var mat = select(2.0, 6.0, (i32(li) & 1) == 1);
    if (p.z < K07_Z0 - K07_LANE * 0.5) {
        mat = select(6.0, 3.0, abs(p.z - 0.6) < 0.04 || abs(p.z + 1.95) < 0.04);
    }
    if (p.z > -2.0 && p.z < 43.3) {
        if (abs(fract(p.x + 0.5) - 0.5) < 0.012 && p.x > 0.5) { mat = 4.0; }
        if (abs(p.x) < 0.035) { mat = 1.0; }
    }
    if (k07_act() > 0.5 && abs(p.z - (K07_Z0 + 63.0 * K07_LANE)) < K07_LANE * 0.5 && abs(p.z - (K07_Z0 + 63.0 * K07_LANE)) > K07_LANE * 0.42) { mat = 1.0; }
    var r = U2(p.y, mat);
    // the board's frame
    let fb = sd_box(p - vec3<f32>(18.0, 11.4, K07_BZ + 0.15), vec3<f32>(21.6, 9.9, 0.12));
    if (fb < r.x) {
        let inner = sd_box(p - vec3<f32>(18.0, 11.4, K07_BZ + 0.15), vec3<f32>(21.2, 9.5, 0.5));
        r = un(r, U2(max(fb, -inner), 2.0));
    }
    let w = k07_walkers(p);
    return un(r, U2(w.x, 4.0));
}

// The camera of each act: [eye, at] with the fov in at.w... kept simple:
// eye, at, fov, focus blur.
struct K07Cam { eye: vec3<f32>, at: vec3<f32>, fov: f32, blur: f32 };

fn k07_cam_a(s: f32) -> K07Cam {
    let u = clamp(s / 0.345, 0.0, 1.0);
    let a = smoothstep(0.0, 0.55, u);
    let b = smoothstep(0.45, 1.0, u);
    var eye = mix(vec3<f32>(-1.3, 0.42, 0.2), vec3<f32>(-3.6, 1.5, -2.2), a);
    eye = mix(eye, vec3<f32>(-8.0, 9.5, -9.5), b);
    var at = mix(vec3<f32>(0.3, 0.3, 3.3), vec3<f32>(1.2, 0.4, 7.5), a);
    at = mix(at, vec3<f32>(13.0, 5.0, 32.0), b);
    return K07Cam(eye, at, mix(0.85, 1.05, b), mix(0.45, 0.1, b));
}

fn k07_cam_b(s: f32) -> K07Cam {
    let v = clamp((s - 0.345) / (0.74 - 0.345), 0.0, 1.0);
    let x30 = G(k07_b(65) + 66);
    let x1 = G(k07_b(64) + 66);
    // the two-shot: tracking beside them, between the two, then after the striding one
    let xm = mix((x1 + x30) * 0.5, x30, smoothstep(0.1, 0.5, v));
    let e0 = vec3<f32>(xm - 0.6, 0.85, -6.6);
    let a0 = vec3<f32>(xm, 0.4, -0.8);
    // rising to the parade of the generations
    let r = smoothstep(0.5, 1.0, v);
    let e1 = vec3<f32>(x30 * 0.6 - 6.5, 6.5, -10.0);
    let a1 = vec3<f32>(x30 * 0.5 + 4.0, 0.0, 20.0);
    return K07Cam(mix(e0, e1, r), mix(a0, a1, r), mix(0.75, 1.0, r), mix(0.35, 0.12, r));
}

fn k07_cam_c(s: f32) -> K07Cam {
    let w = clamp((s - 0.74) / 0.26, 0.0, 1.0);
    let xc = G(k07_b(63) + 66);
    let ch = vec3<f32>(xc, 0.35, K07_Z0 + 63.0 * K07_LANE);
    let a = mix(-2.5, -1.2, w);
    let e0 = ch + vec3<f32>(sin(a) * 2.6, 0.55 + 0.4 * w, cos(a) * 2.6);
    // at the last, back and up: the champion before its family tree
    let up = smoothstep(0.55, 1.0, w);
    let e1 = vec3<f32>(xc - 1.0, 4.0, ch.z - 13.0);
    let a1 = mix(ch, vec3<f32>(18.0, 11.0, K07_BZ), 0.55);
    return K07Cam(mix(e0, e1, up), mix(ch, a1, up), mix(0.8, 1.0, up), mix(0.5, 0.15, up));
}

fn look_07() -> Look {
    let s = T / LEN;
    var c: K07Cam;
    if (s < 0.345) {
        c = k07_cam_a(s);
    } else {
        c = k07_cam_b(s);
        let k = smoothstep(0.7, 0.8, s);
        if (k > 0.0) {
            let cc = k07_cam_c(s);
            c = K07Cam(mix(c.eye, cc.eye, k), mix(c.at, cc.at, k), mix(c.fov, cc.fov, k), mix(c.blur, cc.blur, k));
        }
    }
    var l = look_default(c.eye, c.at);
    l.fov = c.fov;
    l.top = vec3<f32>(0.035, 0.045, 0.07);
    l.bottom = vec3<f32>(0.006, 0.007, 0.012);
    l.key = normalize(vec3<f32>(-0.45, 0.72, -0.52));
    l.key_col = vec3<f32>(1.0, 0.9, 0.78);
    return focus(l, 0.0, c.blur);
}

// Distance from q to segment a..b in 2D.
fn k07_sd(q: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ba = b - a;
    let h = clamp(dot(q - a, ba) / max(dot(ba, ba), 1e-8), 0.0, 1.0);
    return length(q - a - ba * h);
}

// A seven-segment digit in a cell 0.5 wide, 1 high.
fn k07_digit(q: vec2<f32>, n: i32) -> f32 {
    let masks = array<i32, 10>(63, 6, 91, 79, 102, 109, 125, 7, 127, 111);
    let m = masks[clamp(n, 0, 9)];
    let pa = array<vec2<f32>, 7>(vec2<f32>(0.0, 1.0), vec2<f32>(0.5, 0.5), vec2<f32>(0.5, 0.0), vec2<f32>(0.0, 0.0), vec2<f32>(0.0, 0.0), vec2<f32>(0.0, 0.5), vec2<f32>(0.0, 0.5));
    let pb = array<vec2<f32>, 7>(vec2<f32>(0.5, 1.0), vec2<f32>(0.5, 1.0), vec2<f32>(0.5, 0.5), vec2<f32>(0.5, 0.0), vec2<f32>(0.0, 0.5), vec2<f32>(0.0, 1.0), vec2<f32>(0.5, 0.5));
    var d = 1e9;
    for (var i = 0; i < 7; i++) {
        if (((m >> u32(i)) & 1) == 1) { d = min(d, k07_sd(q, pa[i], pb[i])); }
    }
    return d;
}

// A number of one or two digits at q (cell units, left at 0).
fn k07_num(q: vec2<f32>, n: i32) -> f32 {
    if (n < 10) { return k07_digit(q, n); }
    return min(k07_digit(q, n / 10), k07_digit(q - vec2<f32>(0.8, 0.0), n % 10));
}

// The skin of walker b at p: its lineage's colour, its muscles drawn in,
// glowing as they contract.
fn k07_skin(p: vec3<f32>, b: i32, n: vec3<f32>) -> Mat {
    let o = k07_b(b);
    let base = k07_hue(k07_gene(b, 95));
    let t = G(o + 64) / 60.0;
    let f = 0.6 + k07_gene(b, 16) * 1.8;
    let sa = array<i32, 39>(0, 1, 2, 3, 5, 6, 7, 8, 0, 1, 2, 3, 4, 0, 1, 1, 2, 2, 3, 3, 4, 5, 6, 0, 6, 7, 1, 8, 7, 3, 9, 8, 4, 4, 9, 3, 0, 5, 1);
    let sb = array<i32, 39>(1, 2, 3, 4, 6, 7, 8, 9, 5, 6, 7, 8, 9, 6, 5, 7, 6, 8, 7, 9, 8, 10, 10, 10, 11, 11, 11, 12, 12, 12, 13, 13, 13, 14, 14, 14, 15, 15, 15);
    var best = 1e9;
    var glow = 0.0;
    for (var s = 0; s < 39; s++) {
        let amp = max(k07_gene(b, 17 + s) - 0.35, 0.0) * 0.55;
        if (amp <= 0.0) { continue; }
        let d = k07_sd(p.xy, k07_m(o, sa[s]), k07_m(o, sb[s]));
        if (d < best) {
            best = d;
            glow = max(-sin(TAU * (f * t + k07_gene(b, 56 + s))), 0.0) * amp / 0.33;
        }
    }
    let side = smoothstep(0.4, 0.8, abs(n.z));
    let line = (1.0 - smoothstep(0.008, 0.02, best)) * side;
    let col = mix(base, base * 0.35 + vec3<f32>(0.25, 0.05, 0.03), line * 0.7);
    return Mat(col, 0.0, 0.42, vec3<f32>(1.8, 0.55, 0.12) * line * glow * 1.4);
}

// Walker b alone (64, 65 the two in front), for its normal.
fn k07_one(p: vec3<f32>, b: i32) -> f32 {
    var zc = K07_Z0 + f32(b) * K07_LANE;
    if (b == 64) { zc = K07_ZH1; }
    if (b == 65) { zc = K07_ZH30; }
    return k07_walker(p, b, zc).x;
}

// The walkers' light: the studio's terms without its marches (the main
// pass already marched shadow and occlusion for this pixel; a body is
// small and convex enough that its height above the ground stands in).
fn k07_lit(p: vec3<f32>, rd: vec3<f32>, n: vec3<f32>, mt: Mat, l: Look) -> vec3<f32> {
    let occ = clamp(0.35 + p.y * 2.2 + n.y * 0.25, 0.0, 1.0);
    let wrap = max(dot(n, l.key) * 0.7 + 0.3, 0.0);
    let r = reflect(rd, n);
    let fres = 0.04 + 0.96 * pow(1.0 - max(dot(n, -rd), 0.0), 5.0);
    let spec = pow(max(dot(r, l.key), 0.0), mix(200.0, 8.0, mt.rough));
    let diffuse = mt.albedo * (wrap * 1.15 * l.key_col + (0.6 + 0.4 * n.y) * 0.3 * occ);
    let env = studio(r, l) * (0.4 + 0.6 * occ) * fres * 0.6;
    let kick = pow(max(dot(n, -vec3<f32>(l.key.x, -0.2, l.key.z)), 0.0), 3.0) * vec3<f32>(0.35, 0.45, 0.6) * occ;
    // a soft light through the flesh where the key is behind it
    let sss = mt.albedo * pow(max(dot(rd, l.key), 0.0), 2.0) * 0.3;
    return diffuse * occ + env + l.key_col * spec * fres * 2.5 + kick * 0.5 + sss + mt.glow;
}

fn vol_07(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    let act = k07_act();
    let hit = ro + rd * tmax;
    if (tmax >= 59.9 && rd.y >= 0.0) {
        let l = look_07();
        c = mix(l.bottom, l.top, smoothstep(-0.1, 0.5, rd.y));
        a = 1.0;
    }
    // the walkers: shaded again in their own colours where the march met one
    {
        let w = k07_walkers(hit);
        if (tmax < 59.0 && w.z >= 0.0 && w.x < 0.004 + tmax * 0.0015) {
            let e = vec2<f32>(0.0012, 0.0);
            let wb = i32(w.z);
            let n = normalize(vec3<f32>(
                k07_one(hit + e.xyy, wb) - k07_one(hit - e.xyy, wb),
                k07_one(hit + e.yxy, wb) - k07_one(hit - e.yxy, wb),
                k07_one(hit + e.yyx, wb) - k07_one(hit - e.yyx, wb)));
            let l = look_07();
            var mt = k07_skin(hit, i32(w.z), n);
            var zb = K07_Z0 + w.z * K07_LANE;
            if (wb == 64) { zb = K07_ZH1; }
            if (wb == 65) { zb = K07_ZH30; }
            let part = k07_part(hit, wb, zb);
            if (part > 1.5) {
                mt = Mat(vec3<f32>(0.01), 0.0, 0.1, vec3<f32>(0.0));
            } else if (part > 0.5) {
                mt = Mat(vec3<f32>(0.92), 0.0, 0.15, vec3<f32>(0.0));
            }
            var sc = k07_lit(hit, rd, n, mt, l);
            c = mix(sc, l.bottom, smoothstep(12.0, 50.0, tmax));
            a = 1.0;
        } else if (rd.y < 0.0 && (-ro.y / rd.y <= tmax * 1.003 + 0.05 || hit.y < 0.3)) {
            let hit = ro + rd * (-ro.y / rd.y);
            // the floor, mostly our own: dark lanes, each lit by its
            // walker's colour where it stands (the studio's light kept
            // faintly, its shadows with it)
            let lf = (hit.z - K07_Z0) / K07_LANE;
            let li = clamp(round(lf), 0.0, 63.0);
            let zc = K07_Z0 + li * K07_LANE;
            var fl = vec3<f32>(0.010, 0.012, 0.018);
            let pw = 0.0015 * tmax + 0.004;
            let o = k07_b(i32(li));
            if (hit.z > K07_Z0 - K07_LANE * 0.5 && hit.z < K07_Z0 + 63.5 * K07_LANE) {
                let edge = abs(fract(lf + 0.5) - 0.5) * K07_LANE;
                fl += vec3<f32>(0.10, 0.13, 0.2) * 0.35 * (1.0 - smoothstep(0.0, pw * 2.0, edge - 0.005));
                let mark = abs(fract(hit.x + 0.5) - 0.5);
                fl += vec3<f32>(0.10, 0.13, 0.2) * 0.25 * (1.0 - smoothstep(0.0, pw * 2.0, mark - 0.004)) * step(0.5, hit.x) * step(abs(hit.z - zc), 0.12);
                let cx = G(o + 66);
                let dd = vec2<f32>((hit.x - cx) * 0.6, hit.z - zc);
                fl += k07_hue(k07_gene(i32(li), 95)) * 0.22 * exp(-dot(dd, dd) / 0.05);
            }
            if (abs(hit.x) < 0.02 + pw) { fl += vec3<f32>(0.85, 0.65, 0.3) * 0.5; }
            // the walker's shadow: the key is high, so under its box
            let ob = o + 68;
            let sx = max(max(G(ob) - hit.x, hit.x - G(ob + 2)), 0.0);
            let sd = length(vec2<f32>(sx, max(abs(hit.z - zc) - 0.12, 0.0)));
            fl *= 1.0 - 0.8 * exp(-sd * 10.0) * step(abs(hit.z - zc), K07_LANE * 0.5);
            let l = look_07();
            c = mix(fl, l.bottom, smoothstep(14.0, 50.0, tmax));
            a = 1.0;
            // the lanes' numbers, painted at the start: the generation each champion is
            if (act > 0.5 && hit.x > -1.9 && hit.x < -0.5) {
                if (abs(hit.z - zc) < 0.3) {
                    let q = (vec2<f32>(hit.x + 1.75, zc + 0.2 - hit.z)) / 0.3;
                    let d = k07_num(vec2<f32>(q.x, 1.0 - q.y * 0.75), i32(li) + 1);
                    c += vec3<f32>(1.0, 0.62, 0.22) * (1.0 - smoothstep(0.06, 0.1, d)) * 0.9;
                }
            }
        }
    }
    // the two on the track carry their generation's number
    if (act > 0.5) {
        for (var h = 0; h < 2; h++) {
            let zh = select(K07_ZH1, K07_ZH30, h == 1) - 0.05;
            let t = (zh - ro.z) / rd.z;
            if (t > 0.0 && t < tmax) {
                let q = (ro + rd * t).xy;
                let g = select(1, 30, h == 1);
                let ob = k07_b(64 + h) + 68;
                // seen from the near side (-z), so x runs right to left
                let lab = vec2<f32>((G(ob) + G(ob + 2)) * 0.5 + select(0.06, 0.16, g > 9), G(ob + 3) + 0.25);
                let d = k07_num(vec2<f32>(lab.x - q.x, q.y - lab.y) / 0.25, g);
                c += vec3<f32>(1.0, 0.7, 0.3) * (exp(-d * d / 0.003) * 1.6 + exp(-d * 9.0) * 0.12);
            }
        }
    }
    // the board: the family tree of the best over the curve of the distance walked
    if (rd.z > 0.0) {
        let t = (K07_BZ - ro.z) / rd.z;
        var q = (ro + rd * t).xy;
        // seen from the field (-z): generation 1 on the left
        q.x = K07_XB0 + K07_XB1 - q.x;
        if (t > 0.0 && t < tmax && q.x > -3.5 && q.x < 39.5 && q.y > 1.6 && q.y < 21.0) {
            let gens = i32(G(K07_HDR));
            let dx = (K07_XB1 - K07_XB0) / 63.0;
            let pw = max(0.0012 * t, 0.012);
            var col = vec3<f32>(0.008, 0.012, 0.022);
            // faint rules: a column each generation, rows of distance
            let gx = (q.x - K07_XB0) / dx;
            let rule = abs(fract(gx + 0.5) - 0.5) * dx;
            col += vec3<f32>(0.1, 0.18, 0.35) * 0.08 * (1.0 - smoothstep(0.0, pw * 1.5, rule)) * step(gx, f32(gens) - 0.5) * step(-0.5, gx);
            // the tree
            let i = i32(floor(gx));
            let flow = fract(T * 0.25);
            for (var cc = i; cc <= i + 1; cc++) {
                if (cc < 0 || cc >= gens) { continue; }
                let n = i32(G(K07_TCOUNT + cc));
                let x = K07_XB0 + f32(cc) * dx;
                for (var k = 0; k < 16; k++) {
                    if (k >= n) { break; }
                    let b = K07_TREE + cc * 64 + k * 4;
                    let y = mix(K07_TY0, K07_TY1, G(b));
                    let py = mix(K07_TY0, K07_TY1, G(b + 1));
                    let hv = G(b + 2);
                    let gold = hv >= 2.0;
                    let hc = select(k07_hue(hv) * 0.9, vec3<f32>(1.0, 0.72, 0.28) * 1.8, gold);
                    // the node, its size the distance it walked
                    let fit = clamp(G(b + 3) / 3.0, 0.0, 1.0);
                    let dn = length(q - vec2<f32>(x, y));
                    let nr = 0.07 + 0.12 * fit;
                    col += hc * (1.0 - smoothstep(nr - pw, nr + pw, dn)) * 1.2 + hc * 0.03 * exp(-dn * 4.0);
                    if (cc >= 1 && q.x <= x && q.x >= x - dx) {
                        let f = (q.x - (x - dx)) / dx;
                        let sm = f * f * (3.0 - 2.0 * f);
                        let yc = mix(py, y, sm);
                        let slope = (y - py) * 6.0 * f * (1.0 - f) / dx;
                        let de = abs(q.y - yc) / sqrt(1.0 + slope * slope);
                        let lw = select(0.03, 0.06, gold);
                        var ec = hc * (1.0 - smoothstep(lw - pw, lw + pw, de)) + hc * 0.06 * exp(-de * 6.0);
                        if (gold) {
                            // a pulse running down the line of descent, founder to champion
                            let along = f32(cc) / 63.0;
                            let run = exp(-pow((fract(along - flow) - 0.5) * 9.0, 2.0)) * smoothstep(0.7, 0.8, T / LEN);
                            ec *= 1.0 + 2.5 * run;
                        }
                        col += ec;
                    }
                }
            }
            // the generation being tried: a bright rule
            if (gens < 64) {
                let xn = K07_XB0 + (f32(gens) - 0.5) * dx;
                col += vec3<f32>(0.5, 0.8, 1.0) * exp(-abs(q.x - xn) / (pw * 3.0)) * 0.5 * step(K07_TY0 - 0.6, q.y) * step(q.y, K07_TY1 + 0.6);
            }
            // the curve: best (gold) and mean (blue) distance walked, 0..4 m
            if (q.y < K07_CY1 + 0.5) {
                var db = 1e9;
                var dm = 1e9;
                for (var j = i - 1; j <= i + 1; j++) {
                    if (j < 0 || j + 1 >= gens) { continue; }
                    let x0 = K07_XB0 + f32(j) * dx;
                    let ys = (K07_CY1 - K07_CY0) / 4.0;
                    db = min(db, k07_sd(q, vec2<f32>(x0, K07_CY0 + max(G(K07_BEST + j), 0.0) * ys), vec2<f32>(x0 + dx, K07_CY0 + max(G(K07_BEST + j + 1), 0.0) * ys)));
                    dm = min(dm, k07_sd(q, vec2<f32>(x0, K07_CY0 + max(G(K07_MEAN + j), 0.0) * ys), vec2<f32>(x0 + dx, K07_CY0 + max(G(K07_MEAN + j + 1), 0.0) * ys)));
                }
                col += vec3<f32>(1.0, 0.7, 0.25) * ((1.0 - smoothstep(0.04 - pw, 0.04 + pw, db)) * 1.6 + exp(-db * 5.0) * 0.08);
                col += vec3<f32>(0.3, 0.6, 1.0) * ((1.0 - smoothstep(0.03 - pw, 0.03 + pw, dm)) * 1.2 + exp(-dm * 5.0) * 0.06);
                col += vec3<f32>(0.2, 0.3, 0.5) * 0.25 * (1.0 - smoothstep(0.0, pw * 1.5, abs(q.y - K07_CY0)));
            }
            // the board is a dark panel before the backdrop
            c = c * 0.3 + col;
        }
    }
    // the film's thread: the constellation of neurons over the tree
    let sc = 3.0;
    let br = brain(ro / sc, rd, tmax / sc, vec3<f32>(18.0, 26.5, K07_BZ - 2.0) / sc, 4.2 / sc, 7.0 / 11.0, M().w);
    c += br.rgb * 0.8;
    return vec4<f32>(c, a);
}
