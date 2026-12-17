// Scene 01 (perzeptron): the Mark I Perceptron (1958), built out to the
// whole alphabet (s01.rs), as a hall. At the near end a projector throws
// each letter down the hall in a beam of light onto the retina at the far
// end, 20 x 20 photocells. Down both walls stand the twenty-six response
// racks, A to M on the left going away, N to Z on the right coming back,
// each 400 motor-driven potentiometers (10,400 weights) under a backlit
// letter: amber when the machine answers with it, red when that answer is
// wrong. On a mistake the knobs of the units that fired turn in a wave,
// up on the right letter's rack, down on the wrong one's; each knob's ring
// glows with its weight's sign, so every rack slowly shows its letter.
// Then the test: the twenty-six clean letters one by one, each lamp green
// when the machine names it, and at last all of them.

const K01_XW: f32 = 3.4;
const K01_P: f32 = 2.5;
const K01_YAW: f32 = 0.3;
const K01_KP: f32 = 0.1;
const K01_KY: f32 = 1.9;
const K01_LY: f32 = 3.42;
const K01_ZR: f32 = -34.0;
const K01_RY: f32 = 2.7;
const K01_RH: f32 = 2.0;
const K01_LENS: vec3<f32> = vec3<f32>(0.0, 1.75, 0.62);
const K01_ETA: f32 = 0.05;
// The data's layout (s01.rs; its test checks these).
const K01_RETINA: i32 = 16;
const K01_WEIGHTS: i32 = 816;
const K01_TURNED: i32 = 11216;
const K01_SIGN: i32 = 11242;
const K01_MASK: i32 = 11268;
const K01_LAMPS: i32 = 11788;
const K01_GLYPHS: i32 = 11866;

// A rack's frame: p in its cabinet (x depth behind the face, y up, z
// along it), its letter, and its knob columns' direction.
struct K01Rack { l: vec3<f32>, c: i32, dir: f32, zc: f32 };

fn k01_rack(p: vec3<f32>) -> K01Rack {
    let side = select(-1.0, 1.0, p.x > 0.0);
    let i = clamp(round((-p.z - 0.5 * K01_P) / K01_P), 0.0, 12.0);
    let zc = -0.5 * K01_P - i * K01_P;
    let q = vec2<f32>(abs(p.x) - K01_XW, p.z - zc);
    let r = rot2(K01_YAW) * q;
    let c = select(i32(i), 25 - i32(i), side > 0.0);
    return K01Rack(vec3<f32>(r.x, p.y, r.y), c, side, zc);
}

fn k01_lamp(c: i32) -> vec3<f32> {
    let b = K01_LAMPS + c * 3;
    return vec3<f32>(D(b), D(b + 1), D(b + 2));
}

// A knob's turn now: its weight, less the step its motor is still making
// (the wave runs across the rack from its top left).
fn k01_weight(c: i32, row: i32, col: i32) -> vec2<f32> {
    let idx = row * 20 + col;
    let w = D(K01_WEIGHTS + c * 400 + idx);
    let since = T - D(K01_TURNED + c) - f32(row + col) * 0.008;
    let a = f32((u32(D(K01_MASK + c * 20 + row)) >> u32(col)) & 1u);
    let k = smoothstep(0.0, 0.14, since);
    return vec2<f32>(w - K01_ETA * D(K01_SIGN + c) * a * (1.0 - k), a * step(0.0, since) * exp(-max(since, 0.0) * 5.0));
}

fn k01_angle(w: f32) -> f32 { return 2.6 * tanh(w * 6.0); }

fn k01_cabinet(l: vec3<f32>, c: i32, dir: f32, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    // grey body, a black plinth, a brass cornice
    res = un(res, U2(sd_rbox(l - vec3<f32>(0.3, 1.98, 0.0), vec3<f32>(0.3, 1.98, 1.1), 0.04), 13.0));
    res = un(res, U2(sd_box(l - vec3<f32>(0.3, 0.11, 0.0), vec3<f32>(0.33, 0.11, 1.12)), 6.0));
    res = un(res, U2(sd_rbox(l - vec3<f32>(0.3, 3.98, 0.0), vec3<f32>(0.36, 0.05, 1.12), 0.02), 1.0));
    // the knob field: a black plate in a brass frame
    let f = vec2<f32>(l.z * dir, l.y - K01_KY);
    let fr = max(abs(f.x), abs(f.y));
    res = un(res, U2(max(abs(l.x + 0.012) - 0.012, abs(fr - 1.05) - 0.03) - 0.004, 1.0));
    res = un(res, U2(max(abs(l.x + 0.003) - 0.003, fr - 1.02), 2.0));
    // the lamp: a bezel round a backlit glass
    let lq = vec3<f32>(l.x, l.y - K01_LY, l.z);
    res = un(res, U2(max(sd_rbox(lq + vec3<f32>(0.02, 0.0, 0.0), vec3<f32>(0.05, 0.33, 0.33), 0.03), -sd_box(lq + vec3<f32>(0.08, 0.0, 0.0), vec3<f32>(0.06, 0.28, 0.28))), 1.0));
    res = un(res, U2(sd_box(lq + vec3<f32>(0.01, 0.0, 0.0), vec3<f32>(0.01, 0.29, 0.29)), 2.0));
    // the knobs
    if (fr < 1.02 && l.x > -0.08) {
        let cell = clamp(round(f / K01_KP - 0.5) + 0.5, vec2<f32>(-9.5), vec2<f32>(9.5));
        let col = i32(cell.x + 9.5);
        let row = i32(9.5 - cell.y);
        let ang = k01_angle(k01_weight(c, row, col).x);
        let kq = rot2(ang) * (f - cell * K01_KP);
        let h = -l.x;
        let skirt = sd_cyl(vec3<f32>(kq.x, h - 0.008, kq.y), 0.041, 0.008);
        let cap = sd_cyl(vec3<f32>(kq.x, h - 0.03, kq.y), 0.024, 0.018) - 0.003;
        let ptr = sd_box(vec3<f32>(kq.x, h - 0.05, kq.y - 0.014), vec3<f32>(0.0035, 0.003, 0.014));
        res = un(res, U2(skirt, 2.0));
        res = un(res, U2(cap, 7.0));
        res = un(res, U2(ptr, 4.0));
    }
    return res;
}

fn map_01(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y, 2.0);
    // the racks down both walls, each turned toward the entrance
    let bz = max(p.z - 0.3, -32.8 - p.z);
    let bound = max(K01_XW - 0.9 - abs(p.x), bz);
    if (bound < res.x) {
        let r = k01_rack(p);
        var d = k01_cabinet(r.l, r.c, r.dir, vec2<f32>(1e3, 0.0));
        // the next cabinet may be nearer than this one's cell lets us see
        let edge = 0.5 * K01_P - abs(p.z - r.zc) + 0.06;
        if (p.z < -0.5 * K01_P && p.z > -12.5 * K01_P && abs(p.x) > K01_XW - 0.6 && p.y < 4.1) { d.x = min(d.x, edge); }
        res = un(res, d);
    }
    // cast-iron columns behind the racks, up into the dark
    let cz = clamp(round(p.z / (2.0 * K01_P)), -7.0, 0.0) * 2.0 * K01_P;
    let cq = vec2<f32>(abs(p.x) - K01_XW - 1.1, p.z - cz);
    res = un(res, U2(max(min(length(cq) - 0.28, max(length(cq) - 0.4, min(p.y - 0.5, abs(p.y - 9.0) - 0.25))), p.y - 9.6), 6.0));
    // the cable trays above the racks
    let tq = vec2<f32>(abs(p.x) - K01_XW - 0.3, p.y - 4.35);
    if (p.z < 0.6 && p.z > K01_ZR) {
        res = un(res, U2(max(sd_box(vec3<f32>(tq, 0.0), vec3<f32>(0.22, 0.04, 1.0)), -tq.y - 0.1), 6.0));
        let kq = vec2<f32>(abs(tq.x + 0.1 - round((tq.x + 0.1) / 0.07) * 0.07), tq.y - 0.07);
        res = un(res, U2(select(1e3, length(kq) - 0.026, abs(tq.x) < 0.19), select(2.0, select(11.0, 1.0, tq.x > 0.06), tq.x > -0.08)));
    }
    // the retina at the far end: photocells in a grey frame
    let rq = vec3<f32>(p.x, p.y - K01_RY, p.z - K01_ZR);
    if (rq.z - 0.12 < res.x) {
        res = un(res, U2(sd_rbox(rq - vec3<f32>(0.0, 0.0, -0.4), vec3<f32>(2.5, 2.5, 0.38), 0.05), 13.0));
        res = un(res, U2(max(sd_rbox(rq - vec3<f32>(0.0, 0.0, 0.0), vec3<f32>(2.3, 2.3, 0.05), 0.03), -sd_box(rq, vec3<f32>(2.12, 2.12, 0.2))), 1.0));
        res = un(res, U2(sd_box(rq - vec3<f32>(0.0, -2.6, -0.4), vec3<f32>(2.7, 0.18, 0.6)), 6.0));
        if (max(abs(rq.x), abs(rq.y)) < 2.1 && rq.z < 0.1) {
            let cell = clamp(round(rq.xy / 0.2 - 0.5) + 0.5, vec2<f32>(-9.5), vec2<f32>(9.5));
            let l = vec3<f32>(rq.xy - cell * 0.2, rq.z + 0.02);
            res = un(res, U2(max(sd_cyl(vec3<f32>(l.x, l.z, l.y), 0.085, 0.04), -sd_cyl(vec3<f32>(l.x, l.z - 0.05, l.y), 0.065, 0.04)), 6.0));
            res = un(res, U2(sd_cyl(vec3<f32>(l.x, l.z, l.y), 0.066, 0.012), 2.0));
        }
    }
    // the projector on its column
    let pj = p - vec3<f32>(0.0, K01_LENS.y, K01_LENS.z + 0.85);
    if (length(pj) - 1.8 < res.x) {
        res = un(res, U2(sd_rbox(pj, vec3<f32>(0.34, 0.3, 0.55), 0.06), 2.0));
        res = un(res, U2(sd_cyl(vec3<f32>(pj.x, pj.y - 0.42, pj.z - 0.1), 0.12, 0.14), 2.0));
        res = un(res, U2(sd_rbox(pj - vec3<f32>(0.0, 0.0, 0.0), vec3<f32>(0.36, 0.08, 0.57), 0.02), 1.0));
        res = un(res, U2(sd_cyl(vec3<f32>(pj.x, pj.z + 0.66, pj.y), 0.15, 0.14), 1.0));
        res = un(res, U2(sd_cyl(vec3<f32>(pj.x, pj.z + 0.8, pj.y), 0.11, 0.02), 7.0));
        res = un(res, U2(sd_cyl(vec3<f32>(pj.x, pj.y + 0.95, pj.z), 0.07, 0.7), 6.0));
        res = un(res, U2(sd_cyl(vec3<f32>(pj.x, pj.y + 1.7, pj.z), 0.4, 0.05), 6.0));
    }
    return res;
}

fn look_01() -> Look {
    let u = T / LEN;
    let done = D(8);
    // At the retina as the first letters come; back along the left racks
    // as their knobs turn; up high over the entrance as the letters blur,
    // held there for the test; then down the hall under the green lamps
    // to the retina.
    var eye = mix(vec3<f32>(2.3, 2.9, -26.0), vec3<f32>(1.6, 2.3, -27.5), smoothstep(0.0, 0.22, u));
    var at = mix(vec3<f32>(-0.4, 2.4, -34.0), vec3<f32>(-0.9, 2.5, -34.0), smoothstep(0.0, 0.22, u));
    let s1 = smoothstep(0.17, 0.27, u);
    let z1 = mix(-24.0, -11.0, smoothstep(0.17, 0.46, u));
    eye = mix(eye, vec3<f32>(-1.15, 2.05, z1), s1);
    at = mix(at, vec3<f32>(-K01_XW, 1.9, z1 - 3.2), s1);
    let s2 = smoothstep(0.42, 0.56, u);
    eye = mix(eye, vec3<f32>(1.3, mix(6.2, 5.0, smoothstep(0.5, 0.86, u)), mix(4.5, 1.5, smoothstep(0.5, 0.86, u))), s2);
    at = mix(at, vec3<f32>(-0.4, 1.7, -19.0), s2);
    let s3 = smoothstep(0.84, 0.97, u);
    let z3 = mix(-6.0, -15.0, smoothstep(0.84, 1.0, u));
    eye = mix(eye, vec3<f32>(0.0, 3.0, z3), s3);
    at = mix(at, vec3<f32>(0.0, 3.4, K01_ZR), s3);
    var l = look_default(eye, at);
    l.fov = mix(0.9, 1.05, s2);
    l.top = vec3<f32>(0.012, 0.014, 0.018);
    l.bottom = vec3<f32>(0.004, 0.0045, 0.005);
    l.key = normalize(vec3<f32>(0.18, 0.95, 0.3));
    let glow = smoothstep(0.0, 1.5, done);
    l.key_col = mix(vec3<f32>(0.46, 0.46, 0.5), vec3<f32>(0.5, 0.66, 0.54), glow);
    let blur = mix(0.12, 0.45, s1 * (1.0 - s2));
    return focus(l, 0.0, blur);
}

// The retina's light at a point of its plane, from its 20 x 20 cells.
fn k01_retina(q: vec2<f32>) -> f32 {
    let g = vec2<f32>(q.x + K01_RH, K01_RY + K01_RH - q.y) / (2.0 * K01_RH) * 20.0 - 0.5;
    let i = floor(g);
    let f = smoothstep(vec2<f32>(0.25), vec2<f32>(0.75), g - i);
    var v = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let c = i + vec2<f32>(f32(k & 1), f32(k >> 1));
        let inside = all(c >= vec2<f32>(0.0)) && all(c <= vec2<f32>(19.0));
        v[k] = select(0.0, D(K01_RETINA + i32(c.y) * 20 + i32(c.x)), inside);
    }
    return mix(mix(v.x, v.y, f.x), mix(v.z, v.w, f.x), f.y);
}

// A letter's strokes, in the unit box: the distance to the nearest.
fn k01_glyph(c: i32, q: vec2<f32>) -> f32 {
    var d = 1e3;
    for (var k = 0; k < 10; k++) {
        let b = K01_GLYPHS + (c * 10 + k) * 4;
        let a = vec2<f32>(D(b), D(b + 1));
        let ba = vec2<f32>(D(b + 2), D(b + 3)) - a;
        let pa = q - a;
        let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
        d = min(d, length(pa - ba * h));
    }
    return d;
}

// The lamps' glow seen along a ray, all twenty-six of them.
fn k01_halos(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, spread: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    for (var s = 0; s < 2; s++) {
        let sx = select(-1.0, 1.0, s == 1) * (K01_XW - 0.06);
        for (var j = 0; j <= 12; j++) {
            let i = f32(j);
            let lp = vec3<f32>(sx, K01_LY, -0.5 * K01_P - i * K01_P);
            // the haze it lights in front of whatever the ray met
            let h = dot(lp - ro, rd);
            let e = ro + rd * h - lp;
            let dd = dot(e, e);
            if (dd < 16.0) {
                let d = sqrt(dd + 0.003 * spread);
                let cc = select(j, 25 - j, s == 1);
                c += k01_lamp(cc) * 0.0026 * spread * (atan((tmax - h) / d) + atan(h / d)) / d * smoothstep(16.0, 8.0, dd);
            }
        }
    }
    return c;
}

fn vol_01(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let light = D(9);
    let since = D(3);
    let done = D(8);
    let warm = vec3<f32>(1.0, 0.86, 0.66);
    let hit = tmax < 59.0;
    let p = ro + rd * tmax;
    if (hit) {
        // on a rack: the knobs' rings and the lamp's letter
        if (abs(p.x) > K01_XW - 0.7 && p.z < 0.3 && p.z > -32.8) {
            let r = k01_rack(p);
            let f = vec2<f32>(r.l.z * r.dir, r.l.y - K01_KY);
            if (max(abs(f.x), abs(f.y)) < 1.0 && r.l.x > -0.06) {
                let cell = clamp(round(f / K01_KP - 0.5) + 0.5, vec2<f32>(-9.5), vec2<f32>(9.5));
                let col = i32(cell.x + 9.5);
                let row = i32(9.5 - cell.y);
                let wf = k01_weight(r.c, row, col);
                let w = tanh(wf.x * 7.0);
                let d = length(f - cell * K01_KP);
                let face = step(-0.004, r.l.x);
                let cap = step(r.l.x, -0.02) * smoothstep(0.03, 0.022, d);
                let ring = smoothstep(0.01, 0.0, abs(d - 0.047)) * face;
                let skirt = smoothstep(0.042, 0.036, d) * smoothstep(0.026, 0.03, d) * (1.0 - face) * step(-0.02, r.l.x);
                let sign_col = select(vec3<f32>(0.12, 0.35, 1.6), vec3<f32>(1.7, 0.75, 0.16), w > 0.0);
                c += sign_col * (ring * (0.04 + abs(w) * 1.6) + skirt * abs(w) * 0.9 + cap * abs(w) * 0.3);
                c += vec3<f32>(1.4, 1.3, 1.1) * ring * wf.y * 2.0;
                // when all are right a green wave runs back up every rack
                let wave = done - (32.0 + r.zc) * 0.03 - f32(row) * 0.01;
                c += vec3<f32>(0.3, 1.8, 0.5) * (ring + skirt + cap) * step(0.0, wave) * (exp(-max(wave, 0.0) * 1.5) * 4.0 + 0.3);
            }
            let g = vec2<f32>(r.l.z * r.dir, r.l.y - K01_LY) / 0.5 + 0.5;
            if (abs(r.l.z) < 0.3 && abs(r.l.y - K01_LY) < 0.3 && r.l.x < -0.012) {
                let lamp = k01_lamp(r.c);
                let gd = k01_glyph(r.c, g);
                let stroke = smoothstep(0.075, 0.045, gd);
                c += (lamp * 1.6 + vec3<f32>(0.05, 0.05, 0.045)) * stroke + lamp * 0.06;
            }
        }
        // on the retina: each cell lit by the letter on it
        let rq = vec2<f32>(p.x, p.y - K01_RY);
        if (abs(p.z - K01_ZR - 0.01) < 0.06 && max(abs(rq.x), abs(rq.y)) < 2.0) {
            let cc = floor(rq / 0.2) + 10.0;
            let idx = i32(19.0 - cc.y) * 20 + i32(cc.x);
            let d = length(rq - (cc - 9.5) * 0.2);
            let on = D(K01_RETINA + idx) * light;
            let lens = smoothstep(0.07, 0.045, d);
            c += warm * on * lens * 3.5 + vec3<f32>(0.1, 0.16, 0.25) * 0.08 * lens;
        }
        // the projector's lens
        let lq = p - K01_LENS;
        if (length(lq.xy) < 0.12 && abs(lq.z) < 0.05) {
            c += warm * 3.0 * light * smoothstep(0.12, 0.05, length(lq.xy));
        }
    }
    // the beam: haze lit by the letter on its way to the retina
    if (light > 0.0 && abs(rd.z) > 1e-4) {
        let L = K01_LENS;
        let den = L.z - K01_ZR;
        let s0 = (L.z - ro.z) / den;
        let s1 = -rd.z / den;
        var lo = 0.0;
        var hi = min(tmax, 60.0);
        // s within (0.01, 1], and |p - L - s(R - L)| <= H s on each axis
        var lin = array<vec2<f32>, 6>(
            vec2<f32>(0.01 - s0, -s1),
            vec2<f32>(s0 - 1.0, s1),
            vec2<f32>(ro.x - L.x - s0 * K01_RH, rd.x - s1 * K01_RH),
            vec2<f32>(-(ro.x - L.x) - s0 * K01_RH, -rd.x - s1 * K01_RH),
            vec2<f32>(ro.y - L.y - s0 * (K01_RY - L.y) - s0 * K01_RH, rd.y - s1 * (K01_RY - L.y) - s1 * K01_RH),
            vec2<f32>(-(ro.y - L.y) + s0 * (K01_RY - L.y) - s0 * K01_RH, -rd.y + s1 * (K01_RY - L.y) - s1 * K01_RH));
        for (var k = 0; k < 6; k++) {
            let a = lin[k].x;
            let b = lin[k].y;
            if (abs(b) < 1e-6) {
                if (a > 0.0) { hi = -1.0; }
            } else if (b > 0.0) {
                hi = min(hi, -a / b);
            } else {
                lo = max(lo, -a / b);
            }
        }
        if (hi > lo) {
            let n = 22;
            let dt = (hi - lo) / f32(n);
            let j = hash(vec3<f32>(rd * 311.0 + fract(T * 7.13)));
            var acc = 0.0;
            for (var k = 0; k < n; k++) {
                let t = lo + (f32(k) + j) * dt;
                let q = ro + rd * t;
                let s = s0 + s1 * t;
                let x = (q.xy - L.xy) / s + L.xy;
                let v = k01_retina(x);
                let mote = 0.75 + 0.5 * hash(floor(q * 18.0 + vec3<f32>(0.0, T * 0.6, 0.0)));
                acc += (v * 0.032 + 0.0006) * mote / (s + 0.3);
            }
            c += warm * acc * dt * light;
        }
    }
    // the lamps' glow, and on the polished floor their reflections
    c += k01_halos(ro, rd, tmax, 1.0);
    // the floor: black terrazzo polished to a dim mirror of the lamps
    var flr = 0.0;
    var fc = vec3<f32>(0.0);
    if (hit && p.y < 0.004 + tmax * 0.0012 && rd.y < 0.0) {
        flr = 0.88;
        let seam = smoothstep(0.012, 0.0, min(abs(fract(p.x / 1.7 + 0.5) - 0.5), abs(fract(p.z / 1.7) - 0.5)) * 1.7);
        let fres = 0.05 + 0.25 * pow(1.0 - abs(rd.y), 5.0);
        fc = vec3<f32>(0.007, 0.0075, 0.008) * (1.0 - seam * 0.6) * (0.8 + 0.4 * hash(floor(p * 60.0)));
        fc += k01_halos(p, reflect(rd, vec3<f32>(0.0, 1.0, 0.0)), 60.0, 2.0) * (0.25 + fres) * (1.0 - seam);
    }
    // the film's thread, above the retina in the dark
    let br = brain(ro, rd, tmax, vec3<f32>(0.0, 7.4, K01_ZR - 0.3), 2.3, 1.0 / 11.0, M().w);
    c += br.rgb;
    // the hall's haze
    let a = 1.0 - exp(-min(tmax, 60.0) * 0.016);
    c += vec3<f32>(0.010, 0.012, 0.016) * a + fc * flr * (1.0 - a);
    return vec4<f32>(c, 1.0 - (1.0 - a) * (1.0 - flr));
}
