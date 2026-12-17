// Scene 08 (bestaerkung): 256 Le Mans prototypes learn a circuit at dusk
// by neuroevolution (sim/s08.rs), and the circuit gets harder as they
// master it: a flowing loop, then four hairpins, then a chicane on the back
// straight, the track morphing under the cars. Each car's five sensor rays
// feed a small network that steers and throttles; the field crashes into
// the barriers at first, then flows round; once the last level is learnt
// the sixteen champions, copied into the whole fleet, race it in slow
// motion, their tail lights braiding on the wet tarmac through the chicane.
// Shots: an aerial over the circuit into the sunset; tracking beside the
// grid, the field coming at the lens; straight down on the morphing track;
// low at the chicane as the swarm flows through it (the signature); a crane
// up over the whole circuit.
// D: 0 camera x, z, heading, 3 generation, 4 its start, 5 final, 6 level,
// 7 chicane angle, 8 learnt; 16 cars × 6 (x, z, heading, speed, state,
// elite); 1552 track table 512 × (r, dr/dθ); 2576 cars by angle 256 × 13;
// 5904 lights by angle 128 × 9; 7168 trails 256 along × 32 across.

const K08_W: f32 = 0.45;
const K08_TAB: i32 = 1552;
const K08_BINS: i32 = 2576;
const K08_LIGHT: i32 = 5904;
const K08_TRAIL: i32 = 7168;
const K08_POLE: f32 = 0.98;
const K08_POLES: f32 = 32.0;

fn k08_f() -> f32 { return clamp(T / max(LEN, 1.0), 0.0, 1.0); }

// The centreline's radius and slope at θ, from the race's own table.
fn k08_rad(th: f32) -> vec2<f32> {
    let g = (th + PI) / TAU * 512.0;
    let gi = floor(g);
    let i = ((i32(gi) % 512) + 512) % 512;
    let j = (i + 1) % 512;
    let a = vec2<f32>(D(K08_TAB + 2 * i), D(K08_TAB + 2 * i + 1));
    let b = vec2<f32>(D(K08_TAB + 2 * j), D(K08_TAB + 2 * j + 1));
    return mix(a, b, g - gi);
}

// A point's signed offset from the centreline (outwards +) and its angle.
fn k08_track(xz: vec2<f32>) -> vec2<f32> {
    let th = atan2(xz.y, xz.x);
    let rd = k08_rad(th);
    let q = rd.y / max(rd.x, 0.1);
    return vec2<f32>((length(xz) - rd.x) / sqrt(1.0 + q * q), th);
}

// Where the centreline is at θ plus `off` outwards (xz), and its heading.
fn k08_place(th: f32, off: f32) -> vec3<f32> {
    let rd = k08_rad(th);
    let c = cos(th);
    let s = sin(th);
    let t = normalize(vec2<f32>(rd.y * c - rd.x * s, rd.y * s + rd.x * c));
    let n = vec2<f32>(t.y, -t.x);
    return vec3<f32>(vec2<f32>(c, s) * rd.x + n * off, atan2(t.y, t.x));
}

fn k08_car(i: i32) -> vec4<f32> {
    let b = 16 + i * 6;
    return vec4<f32>(D(b), D(b + 1), D(b + 2), D(b + 3));
}

// ---------- the dusk ----------

fn k08_sun() -> vec3<f32> { return normalize(vec3<f32>(-0.92, 0.07, -0.38)); }

fn k08_sky(rd: vec3<f32>) -> vec3<f32> {
    let sd = k08_sun();
    let y = rd.y;
    let toward = max(dot(normalize(vec3<f32>(rd.x, 0.0, rd.z) + vec3<f32>(0.0, 1e-4, 0.0)), normalize(vec3<f32>(sd.x, 0.0, sd.z))), 0.0);
    // zenith deep blue, horizon violet, the sunset's band of orange
    var c = mix(vec3<f32>(0.06, 0.03, 0.065), vec3<f32>(0.003, 0.007, 0.028), smoothstep(0.0, 0.4, y));
    c += vec3<f32>(1.0, 0.3, 0.07) * pow(toward, 4.0) * exp(-max(y, 0.0) * 11.0) * 0.42;
    c += vec3<f32>(1.0, 0.5, 0.2) * pow(max(dot(rd, sd), 0.0), 90.0) * 1.2;
    // a thin band of cloud lit from below
    let band = smoothstep(0.02, 0.06, y) * smoothstep(0.14, 0.07, y);
    let wisp = 0.5 + 0.5 * sin(atan2(rd.z, rd.x) * 23.0 + sin(atan2(rd.z, rd.x) * 7.0) * 2.0);
    c = mix(c, vec3<f32>(0.32, 0.09, 0.07) * (0.2 + pow(toward, 2.0)), band * wisp * 0.5);
    // the first stars
    let g = rd.xz / max(rd.y, 0.05) * 60.0;
    let st = hash(vec3<f32>(floor(g), 8.0));
    c += vec3<f32>(0.8, 0.85, 1.0) * step(0.985, st) * smoothstep(0.25, 0.6, y) * smoothstep(0.42, 0.0, length(fract(g) - 0.5)) * 0.5;
    // the hills on the horizon, a ridge by azimuth, nearer ones darker
    let az = atan2(rd.z, rd.x);
    let ridge = 0.025 + 0.018 * sin(az * 5.0 + 1.0) + 0.01 * sin(az * 13.0 + 2.0) + 0.005 * sin(az * 31.0);
    if (y < ridge) { c = mix(vec3<f32>(0.006, 0.005, 0.012), c, 0.15 + 0.35 * smoothstep(ridge - 0.03, ridge, y)); }
    return c;
}

// ---------- the camera ----------

fn k08_shot() -> i32 {
    let f = k08_f();
    if (f < 0.2) { return 0; }
    if (f < 0.4) { return 1; }
    if (f < 0.58) { return 2; }
    if (f < 0.86) { return 3; }
    return 4;
}

// The signature: low beside the chicane's exit, looking back into it.
fn k08_chicane_cam(s: f32) -> array<vec3<f32>, 2> {
    let ch = D(7);
    let e = k08_place(ch + 0.36, K08_W + 0.16);
    let a = k08_place(ch - 0.06, -0.1);
    let eye = vec3<f32>(e.x, mix(0.16, 0.42, s), e.y) + vec3<f32>(a.x - e.x, 0.0, a.y - e.y) * 0.12 * s;
    let at = vec3<f32>(a.x, 0.02, a.y);
    return array<vec3<f32>, 2>(eye, at);
}

fn look_08() -> Look {
    let f = k08_f();
    var eye = vec3<f32>(0.0);
    var at = vec3<f32>(0.0);
    var fov = 0.9;
    var fd = 0.0;
    var blur = 0.0;
    switch k08_shot() {
        case 0: {
            // over the circuit, into the sunset, sinking
            let s = f / 0.2;
            let a = 0.25 + s * 0.22;
            eye = vec3<f32>(13.5 * cos(a), mix(7.5, 4.6, s), 13.5 * sin(a));
            at = vec3<f32>(-2.0, mix(0.0, 0.6, s), -1.0);
            fov = 0.95;
        }
        case 1: {
            // beside the leader, ahead of it, looking back at the field
            let s = (f - 0.2) / 0.2;
            // low on the track ahead of the grid: each generation's field
            // comes at the lens, headlights on, and under it
            let e = k08_place(-2.6 + 0.42 - 0.04 * s, 0.1);
            let g = k08_place(-2.6 + 0.1, -0.05);
            eye = vec3<f32>(e.x, 0.17 + 0.05 * s, e.y);
            at = vec3<f32>(g.x, 0.02, g.y);
            fov = 0.8;
            fd = length(at - eye) * 0.6;
            blur = 0.22;
        }
        case 2: {
            // straight down on the track as it morphs, turning slowly
            let s = (f - 0.4) / 0.18;
            let a = s * 0.35;
            eye = vec3<f32>(0.4 * cos(a), mix(19.0, 17.0, s), 0.4 * sin(a));
            at = vec3<f32>(0.0, 0.0, 0.0);
            fov = 1.0;
            fd = eye.y - 0.1;
            blur = 0.12;
        }
        case 3: {
            let s = smoothstep(0.58, 0.86, f);
            let c = k08_chicane_cam(s);
            eye = c[0];
            at = c[1];
            fov = mix(0.62, 0.72, s);
            fd = length(at - eye) * 0.75;
            blur = 0.22;
        }
        default: {
            // up from the chicane over the whole circuit
            let s = smoothstep(0.86, 1.0, f);
            let c = k08_chicane_cam(1.0);
            let hi = vec3<f32>(4.0, 9.5, 7.0);
            eye = mix(c[0], hi, s * s * (3.0 - 2.0 * s));
            at = mix(c[1], vec3<f32>(-0.8, 0.0, -1.2), s);
            fov = mix(0.72, 1.0, s);
        }
    }
    var l = look_default(eye, at);
    l.fov = fov;
    // the studio is the dusk; the key the floodlights overhead (high, so
    // the shadow rays leave the set in a few steps)
    l.top = vec3<f32>(0.012, 0.016, 0.04);
    l.bottom = vec3<f32>(0.05, 0.022, 0.03);
    l.key = normalize(vec3<f32>(-0.35, 0.9, -0.25));
    l.key_col = vec3<f32>(0.62, 0.52, 0.45);
    if (blur > 0.0) { return focus(l, fd, blur); }
    return l;
}

// ---------- the set ----------

// A Le Mans prototype: the tub with its four wheel arches, the canopy, the
// fin and the rear wing on two pylons, the wheels, the headlights and the
// tail light bar. x forward, y up.
fn k08_carsdf(p: vec3<f32>, i: i32) -> vec2<f32> {
    // the bound first, before the heading is read
    let cxz = vec2<f32>(D(16 + i * 6), D(16 + i * 6 + 1));
    let bnd = length(vec3<f32>(p.x - cxz.x, p.y - 0.03, p.z - cxz.y));
    if (bnd > 0.15) { return U2(bnd - 0.125, 0.0); }
    let q2 = rot2(-D(16 + i * 6 + 2)) * (p.xz - cxz);
    let q = vec3<f32>(q2.x, p.y, q2.y);
    let state = D(16 + i * 6 + 4);
    let elite = D(16 + i * 6 + 5);
    var body = 4.0;
    switch i % 4 {
        case 0: { body = 3.0; }
        case 1: { body = 4.0; }
        case 2: { body = 11.0; }
        default: { body = 12.0; }
    }
    if (elite > 0.5 && D(5) < 0.5) { body = 1.0; }
    if (state < 0.25) { body = 6.0; }
    let aq = vec3<f32>(abs(q.x) - 0.064, q.y - 0.02, abs(q.z) - 0.036);
    var tub = sd_rbox(q - vec3<f32>(-0.005, 0.022, 0.0), vec3<f32>(0.106, 0.012, 0.047), 0.01);
    // a nose that falls away to the front splitter
    tub = max(tub, dot(q - vec3<f32>(0.1, 0.03, 0.0), normalize(vec3<f32>(0.5, 1.0, 0.0))));
    tub = smin(tub, length(aq.xy) - 0.021 + max(abs(q.z) - 0.05, 0.0) * 0.0, 0.012);
    tub = max(tub, abs(q.z) - 0.05);
    var r = U2(tub, body);
    // the canopy, dark glass
    let cq = (q - vec3<f32>(0.012, 0.03, 0.0)) / vec3<f32>(0.042, 0.02, 0.021);
    r = un(r, U2((length(cq) - 1.0) * 0.02, 2.0));
    // the fin and the wing on its pylons
    r = un(r, U2(sd_box(q - vec3<f32>(-0.07, 0.045, 0.0), vec3<f32>(0.035, 0.012, 0.0015)), body));
    r = un(r, U2(sd_box(q - vec3<f32>(-0.1, 0.058, 0.0), vec3<f32>(0.009, 0.002, 0.046)), body));
    r = un(r, U2(sd_box(vec3<f32>(q.x + 0.1, q.y - 0.046, abs(q.z) - 0.046), vec3<f32>(0.012, 0.014, 0.0015)), 2.0));
    // the wheels
    r = un(r, U2(sd_cyl(aq.xzy - vec3<f32>(0.0, 0.009, 0.0), 0.018, 0.007), 2.0));
    // the lights: white heads, a red tail bar; out when it has crashed
    if (state > 0.25) {
        r = un(r, U2(sd_box(vec3<f32>(q.x - 0.098, q.y - 0.03, abs(q.z) - 0.031), vec3<f32>(0.006, 0.004, 0.009)), 10.0));
        r = un(r, U2(sd_box(q - vec3<f32>(-0.112, 0.036, 0.0), vec3<f32>(0.003, 0.0025, 0.042)), 8.0));
    }
    return r;
}

fn map_08(p: vec3<f32>) -> vec2<f32> {
    // nothing stands higher than the lamps
    if (p.y > 1.35) { return U2(p.y - 1.3, 2.0); }
    // the ground stops the march but is not shaded here: vol_08 paints
    // it (tarmac, kerbs, grass, the trails), material −1 is "nothing"
    var r = U2(p.y, -1.0);
    let tr = k08_track(p.xz);
    let off = tr.x;
    let ao = abs(off);
    // the barriers: armco either side, past a strip of grass
    let bar = max(abs(ao - (K08_W + 0.24)) - 0.012, p.y - 0.07);
    r = un(r, U2(bar * 0.8, 6.0));
    // the floodlight masts round the outside, a lamp head over the track
    let pb = (abs(off - K08_POLE) - 0.25) * 0.7;
    if (pb < r.x) {
        let s = TAU / K08_POLES;
        let thk = round(tr.y / s) * s;
        let pr = k08_rad(thk).x + K08_POLE;
        let pp = vec3<f32>(cos(thk) * pr, sin(thk) * pr, thk + PI * 0.5);
        let lp = p - vec3<f32>(pp.x, 0.0, pp.y);
        let mast = sd_cyl(lp - vec3<f32>(0.0, 0.62, 0.0), 0.014, 0.62);
        let hq = vec3<f32>(rot2(-pp.z) * lp.xz, 0.0);
        let head = sd_box(vec3<f32>(hq.x, lp.y - 1.25, hq.y + 0.08), vec3<f32>(0.07, 0.025, 0.1));
        let lamp = sd_box(vec3<f32>(hq.x, lp.y - 1.222, hq.y + 0.1), vec3<f32>(0.06, 0.004, 0.07));
        r = un(r, U2(min(mast, head), 6.0));
        r = un(r, U2(lamp, 10.0));
    }
    // the cars in this angle's bin
    if (p.y < 0.12 && ao < K08_W + 0.25) {
        let b = clamp(i32(floor((tr.y + PI) / TAU * 256.0)), 0, 255);
        let base = K08_BINS + b * 13;
        let n = i32(D(base) + 0.5);
        for (var k = 0; k < 12; k++) {
            if (k >= n) { break; }
            r = un(r, k08_carsdf(p, i32(D(base + 1 + k) + 0.5)));
        }
    } else {
        // no car is nearer than this (they stay on the tarmac, under 0.11)
        r.x = min(r.x, max(max(p.y - 0.11, (ao - K08_W - 0.2) * 0.8), 0.004));
    }
    return r;
}

// The light the cars left on the tarmac (angle along, offset across).
fn k08_trail(off: f32, th: f32) -> f32 {
    let ga = (th + PI) / TAU * 256.0 - 0.5;
    let gx = (off / K08_W * 0.5 + 0.5) * 32.0 - 0.5;
    if (gx < -0.5 || gx > 31.5) { return 0.0; }
    let a0 = i32(floor(ga));
    let x0 = i32(floor(gx));
    let fa = ga - floor(ga);
    let fx = gx - floor(gx);
    let a1 = (a0 + 257) % 256;
    let a00 = (a0 + 256) % 256;
    let xa = clamp(x0, 0, 31);
    let xb = clamp(x0 + 1, 0, 31);
    let v00 = D(K08_TRAIL + a00 * 32 + xa);
    let v01 = D(K08_TRAIL + a00 * 32 + xb);
    let v10 = D(K08_TRAIL + a1 * 32 + xa);
    let v11 = D(K08_TRAIL + a1 * 32 + xb);
    return mix(mix(v00, v01, fx), mix(v10, v11, fx), fa);
}

// The headlights' pools on the ground at hp: the cars a little behind it.
fn k08_beams(hp: vec2<f32>, th: f32) -> f32 {
    let b0 = i32(floor((th + PI) / TAU * 128.0));
    var l = 0.0;
    for (var db = -4; db <= 0; db++) {
        let b = (b0 + db + 128) % 128;
        let base = K08_LIGHT + b * 9;
        let n = i32(D(base) + 0.5);
        for (var k = 0; k < 8; k++) {
            if (k >= n) { break; }
            let c = k08_car(i32(D(base + 1 + k) + 0.5));
            let fw = vec2<f32>(cos(c.z), sin(c.z));
            let rel = hp - c.xy - fw * 0.1;
            let ahead = dot(rel, fw);
            if (ahead < 0.0 || ahead > 1.6) { continue; }
            let lat = abs(dot(rel, vec2<f32>(-fw.y, fw.x)));
            let cone = smoothstep(0.08 + ahead * 0.34, ahead * 0.12, lat);
            l += cone * smoothstep(0.0, 0.08, ahead) / (1.0 + ahead * ahead * 3.0);
        }
    }
    return l;
}

// The floodlights' pools: the nearest mast's lamp.
fn k08_flood(hp: vec2<f32>, th: f32) -> f32 {
    let s = TAU / K08_POLES;
    let thk = round(th / s) * s;
    let pr = k08_rad(thk).x + K08_POLE - 0.1;
    let d = length(hp - vec2<f32>(cos(thk), sin(thk)) * pr);
    return 1.0 / (1.0 + d * d * 2.2);
}

fn vol_08(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let final_ = D(5);
    var col = vec3<f32>(0.0);
    var a = 0.0;
    // the ground plane where the ray meets it: painted when the march met
    // it there (or met nothing, or gave up short of it)
    let tg = select(1e5, -ro.y / rd.y, rd.y < -1e-4);
    let hp = ro + rd * tg;
    let hy = ro.y + rd.y * tmax;
    let reached = tg < tmax + 0.03 || hy < 0.003 + 0.0009 * tmax || (tmax < 59.0 && map(ro + rd * tmax).x > 0.004 + 0.002 * tmax);
    if (tg < 120.0 && reached) {
        let tr = k08_track(hp.xz);
        let ao = abs(tr.x);
        {
            a = 1.0;
            let flood = k08_flood(hp.xz, tr.y);
            let warmlamp = vec3<f32>(1.0, 0.74, 0.45);
            let fres = 0.03 + 0.97 * pow(1.0 - abs(rd.y), 5.0);
            let sky_r = k08_sky(reflect(rd, vec3<f32>(0.0, 1.0, 0.0)));
            if (ao < K08_W) {
                let beams = k08_beams(hp.xz, tr.y);
                let grain = hash(vec3<f32>(floor(hp.xz * 300.0), 1.0)) * 0.004;
                col = vec3<f32>(0.01 + grain);
                // wet in patches: the dusk in it
                let wet = 0.35 + 0.65 * smoothstep(0.3, 0.7, hash(vec3<f32>(floor(hp.xz * 5.0), 2.0)));
                col += sky_r * fres * 0.5 * wet;
                col += warmlamp * flood * flood * 0.09;
                col += vec3<f32>(0.85, 0.9, 1.0) * (1.0 - exp(-beams * 0.6)) * 0.14;
                // the light trails: cool while it learns, gold in the final race
                let v = min(k08_trail(tr.x, tr.y), 1.3);
                let tc = mix(vec3<f32>(0.2, 0.55, 1.4), vec3<f32>(1.5, 0.55, 0.16), final_);
                col += tc * (v * 0.03 + v * v * 0.36);
                // the white line where the grid starts
                let gl = k08_place(-2.6, 0.0);
                let sl = abs(dot(hp.xz - gl.xy, vec2<f32>(cos(gl.z), sin(gl.z))));
                col += vec3<f32>(0.35) * smoothstep(0.03, 0.02, sl);
            } else if (ao < K08_W + 0.05) {
                // the kerbs, red and white
                let along = tr.y * k08_rad(tr.y).x * 6.0;
                let red = fract(along) < 0.5;
                col = select(vec3<f32>(0.32, 0.3, 0.28), vec3<f32>(0.3, 0.02, 0.015), red) * (0.08 + flood * 0.35);
                col += sky_r * fres * 0.15;
            } else {
                // grass, in mown stripes, into the night
                let stripe = step(0.5, fract(tr.y * 30.0));
                col = vec3<f32>(0.004, 0.009, 0.006) * (0.8 + 0.4 * stripe);
                col += vec3<f32>(0.5, 0.62, 0.35) * flood * flood * 0.07;
                col += sky_r * fres * 0.05;
            }
            // the haze: violet, warmer toward the sunset
            let sd = k08_sun();
            let toward = max(dot(normalize(rd.xz + vec2<f32>(1e-4, 0.0)), normalize(sd.xz)), 0.0);
            let haze = mix(vec3<f32>(0.025, 0.014, 0.035), vec3<f32>(0.14, 0.05, 0.025), pow(toward, 3.0));
            col = mix(col, haze, smoothstep(10.0, 55.0, tg));
        }
    } else if (tmax > 59.0) {
        col = k08_sky(rd);
        a = 1.0;
    }
    // the cars' lights: white heads ahead, red tails behind (not crashed)
    let far = min(tmax, tg) + 0.03;
    for (var i = 0; i < 256; i++) {
        let b = 16 + i * 6;
        let state = D(b + 4);
        if (state < 0.25) { continue; }
        let cp = vec3<f32>(D(b), 0.032, D(b + 1));
        let oc0 = cp - ro;
        let t0 = dot(oc0, rd);
        if (t0 < 0.1 || t0 > far + 0.2) { continue; }
        let a0 = max(dot(oc0, oc0) - t0 * t0, 0.0) / (t0 * t0);
        if (a0 > 0.0008) { continue; }
        let h = D(b + 2);
        let fw = vec3<f32>(cos(h), 0.0, sin(h));
        let facing = dot(fw, -rd);
        for (var e = 0; e < 2; e++) {
            let head = e == 0;
            let lp = cp + fw * select(-0.114, 0.104, head);
            let oc = lp - ro;
            let tt = dot(oc, rd);
            if (tt > far) { continue; }
            let a2 = max(dot(oc, oc) - tt * tt, 0.0) / (tt * tt);
            var lc = vec3<f32>(1.0, 0.07, 0.03) * (0.15 + 1.2 * pow(max(-facing, 0.0), 2.0));
            if (head) { lc = vec3<f32>(0.85, 0.92, 1.0) * (0.12 + 2.6 * pow(max(facing, 0.0), 6.0)); }
            let core = 1.8e-6 / (a2 + 1.8e-6);
            let halo = 1.0e-4 / (a2 + 1.0e-4) * 0.05;
            col += lc * (core + halo) * state;
        }
    }
    // the brain, risen over the hills in the sunset
    let br = brain(ro, rd, tmax, vec3<f32>(-10.5, 2.6, -5.0), 2.1, 8.0 / 11.0, M().w);
    col += br.rgb * 0.9;
    return vec4<f32>(col, a);
}
