// Scene 00 (titel): the wave function of the word QUANTEN, computed whole
// on the GPU (512 x 256 cells, sim/s00.rs and s00_title.wgsl): a glowing
// liquid whose height is |psi|^2 and whose hue the phase. It begins as a
// low swell of every colour over the whole floor, the title run backwards
// in time; the exact free Schrodinger evolution focuses it, interference
// gathering the scattered waves, into seven letters of one phase standing
// gold and white hot; at the end they begin to spread again.
// World: a cell is 1/64; grid x -> X (256 at 0), grid y -> Z (128 at 0).
// Also the set's shared helpers (z00_*), used by every scene.

// A colour for a complex phase: gold at 0, round the wheel.
fn z00_hue(a: f32) -> vec3<f32> {
    return 0.5 + 0.5 * cos(a + vec3<f32>(0.0, -0.9, -2.0));
}
// The distance from the ray (up to tmax) to point p; 1e3 when behind.
fn z00_rp(ro: vec3<f32>, rd: vec3<f32>, p: vec3<f32>, tmax: f32) -> f32 {
    let t = dot(p - ro, rd);
    if (t < 0.0 || t > tmax) { return 1e3; }
    return length(ro + rd * t - p);
}
// Where the ray meets the plane n.p = h (or -1).
fn z00_plane(ro: vec3<f32>, rd: vec3<f32>, n: vec3<f32>, h: f32) -> f32 {
    let dn = dot(rd, n);
    if (abs(dn) < 1e-5) { return -1.0; }
    return (h - dot(ro, n)) / dn;
}
// The ray's closest approach to the segment a-b: (distance, ray t).
fn z00_seg(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    let ba = b - a;
    let r = ro - a;
    let e = max(dot(ba, ba), 1e-8);
    let bb = dot(rd, ba);
    let den = max(e - bb * bb, 1e-8);
    let tr0 = (bb * dot(ba, r) - dot(rd, r) * e) / den;
    let s = clamp((bb * tr0 + dot(ba, r)) / e, 0.0, 1.0);
    let q = a + ba * s;
    let tr = max(dot(q - ro, rd), 0.0);
    return vec2<f32>(length(ro + rd * tr - q), tr);
}
fn z00_glow(d: f32, w: f32) -> f32 { return exp(-d * d / (w * w)); }
// A dark polished floor at height h, and a faint grid in the volume.
fn z00_floor(p: vec3<f32>, h: f32) -> vec2<f32> {
    return U2(p.y - h, 2.0);
}
// The black floor under the liquid scenes: what the studio's rim light
// would grey, darkened (a in the volume's alpha), with a faint lattice.
fn z00_dark(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, h: f32) -> vec4<f32> {
    let t = z00_plane(ro, rd, vec3<f32>(0.0, 1.0, 0.0), h);
    if (t <= 0.0 || abs(t - tmax) > 0.02 * t + 0.01) { return vec4<f32>(0.0); }
    let p = ro + rd * t;
    let g = abs(fract(p.xz * 2.0) - 0.5);
    let line = smoothstep(0.48, 0.5, max(g.x, g.y)) * exp(-0.06 * t * t);
    return vec4<f32>(vec3<f32>(0.03, 0.04, 0.06) * line, 0.96);
}
fn z00_look(eye: vec3<f32>, at: vec3<f32>) -> Look {
    var l = look_default(eye, at);
    l.top = vec3<f32>(0.018, 0.022, 0.04);
    l.bottom = vec3<f32>(0.002, 0.002, 0.005);
    l.key_col = vec3<f32>(0.3, 0.31, 0.34);
    // overhead: the studio's fixed kicker (opposite the key) then points
    // straight up, out of the floor's reflection
    l.key = normalize(vec3<f32>(0.03, 1.0, 0.05));
    return l;
}

// ---------- the liquid: a GPU psi (gstate from 64, (density, phase) a
// cell, nx wide) drawn as a glowing surface: height the density (soft
// above 1), hue the phase. Cell (i, j) sits at world (o.x + i cs, o.y + j cs);
// cells lo..hi are shown. ----------

struct Z00Liq { c: vec3<f32>, a: f32, t: f32, g: vec2<f32>, lit: f32 };

fn z00_rho(g: vec2<f32>, nx: i32, ny: i32) -> f32 {
    let q = clamp(g - 0.5, vec2<f32>(0.0), vec2<f32>(f32(nx - 2), f32(ny - 2)));
    let i = vec2<i32>(floor(q));
    let f = q - vec2<f32>(i);
    let b = 64 + 2 * (i.y * nx + i.x);
    let a00 = G(b);
    let a10 = G(b + 2);
    let a01 = G(b + 2 * nx);
    let a11 = G(b + 2 * nx + 2);
    return mix(mix(a00, a10, f.x), mix(a01, a11, f.x), f.y);
}
fn z00_lh(g: vec2<f32>, nx: i32, ny: i32, hs: f32) -> f32 {
    let r = z00_rho(g, nx, ny);
    return hs * (1.0 - exp(-r));
}
fn z00_liquid(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, o: vec2<f32>, cs: f32, nx: i32, ny: i32, lo: vec2<f32>, hi: vec2<f32>, hs: f32) -> Z00Liq {
    var out = Z00Liq(vec3<f32>(0.0), 0.0, 1e9, vec2<f32>(-1.0), 0.0);
    let bmin = vec3<f32>(o.x + lo.x * cs, -0.001, o.y + lo.y * cs);
    let bmax = vec3<f32>(o.x + hi.x * cs, hs * 1.01, o.y + hi.y * cs);
    let inv = 1.0 / select(rd, vec3<f32>(1e-6), abs(rd) < vec3<f32>(1e-6));
    let ta = (bmin - ro) * inv;
    let tb = (bmax - ro) * inv;
    let t0 = max(max(max(min(ta.x, tb.x), min(ta.y, tb.y)), min(ta.z, tb.z)), 0.0);
    let t1 = min(min(min(max(ta.x, tb.x), max(ta.y, tb.y)), max(ta.z, tb.z)), tmax);
    if (t1 <= t0) { return out; }
    let n = 110;
    let dt = (t1 - t0) / f32(n);
    var t = t0 + dt * 0.5 * hash(vec3<f32>(rd * 731.0));
    var hit = false;
    var tp = t;
    for (var i = 0; i <= n; i++) {
        let p = ro + rd * t;
        let g = (p.xz - o) / cs;
        if (p.y <= z00_lh(g, nx, ny, hs)) { hit = true; break; }
        tp = t;
        t += dt;
        if (t > t1) { break; }
    }
    if (!hit) {
        // a ray leaving through the bottom meets the flat sheet there
        let pe = ro + rd * t1;
        if (pe.y > 0.002) { return out; }
        t = t1;
    }
    var a = tp;
    var b = t;
    for (var k = 0; k < 6; k++) {
        let m = 0.5 * (a + b);
        let p = ro + rd * m;
        if (p.y <= z00_lh((p.xz - o) / cs, nx, ny, hs)) { b = m; } else { a = m; }
    }
    let p = ro + rd * b;
    let g = (p.xz - o) / cs;
    let e = 1.0;
    let hx = z00_lh(g + vec2<f32>(e, 0.0), nx, ny, hs) - z00_lh(g - vec2<f32>(e, 0.0), nx, ny, hs);
    let hz = z00_lh(g + vec2<f32>(0.0, e), nx, ny, hs) - z00_lh(g - vec2<f32>(0.0, e), nx, ny, hs);
    let nrm = normalize(vec3<f32>(-hx, 2.0 * e * cs, -hz));
    let gi = clamp(vec2<i32>(floor(g)), vec2<i32>(0), vec2<i32>(nx - 1, ny - 1));
    let ph = G(65 + 2 * (gi.y * nx + gi.x));
    let r = z00_rho(g, nx, ny);
    let hue = z00_hue(ph);
    let lit = 1.0 - exp(-r * 1.3);
    // it glows by its density, white hot where it heaps up
    var c = mix(hue, vec3<f32>(1.0, 0.95, 0.85), smoothstep(0.75, 1.0, lit) * 0.45) * (0.004 + 2.1 * lit * lit + 0.25 * lit);
    // a dark glassy liquid: the studio in it, the key's highlight
    let rf = reflect(rd, nrm);
    let fr = 0.03 + 0.97 * pow(1.0 - max(dot(nrm, -rd), 0.0), 5.0);
    let env = mix(vec3<f32>(0.004, 0.005, 0.01), vec3<f32>(0.09, 0.11, 0.17), smoothstep(-0.1, 0.8, rf.y));
    let key = normalize(vec3<f32>(0.4, 0.8, -0.45));
    let sp = pow(max(dot(rf, key), 0.0), 90.0) * 1.6 + pow(max(dot(rf, key), 0.0), 12.0) * 0.08;
    c = c * (1.0 - fr) + (env + vec3<f32>(0.9, 0.93, 1.0) * sp) * fr * 3.0 + vec3<f32>(0.5, 0.6, 0.8) * sp * 0.15;
    // the lattice the wave lives on, faint where nothing is
    let gg = abs(fract(g / 32.0) - 0.5);
    c += vec3<f32>(0.1, 0.14, 0.22) * smoothstep(0.485, 0.5, max(gg.x, gg.y)) * 0.1 * (1.0 - lit);
    out.c = c;
    out.a = 1.0;
    out.t = b;
    out.g = g;
    out.lit = lit;
    return out;
}

const Z00_CS: f32 = 0.015625;

fn map_00(p: vec3<f32>) -> vec2<f32> {
    return z00_floor(p, -0.004);
}

fn look_00() -> Look {
    let s = T / max(LEN, 1.0);
    // low over the swell, gliding across it as it gathers; rising and
    // drawing back to face the word as it stands; then in, slowly, while it
    // holds, and a little over as it begins to spread
    let k1 = smoothstep(0.0, 0.62, s);
    let k2 = smoothstep(0.66, 1.0, s);
    let g = k1 * k1 * (3.0 - 2.0 * k1);
    var eye = mix(vec3<f32>(3.4, 0.42, -2.9), vec3<f32>(-0.35, 3.3, -5.1), g);
    var at = mix(vec3<f32>(-0.6, 0.0, 0.1), vec3<f32>(0.0, 0.05, 0.25), g);
    eye = mix(eye, vec3<f32>(0.5, 2.5, -4.2), k2);
    at = mix(at, vec3<f32>(0.15, 0.08, 0.35), k2);
    var l = z00_look(eye, at);
    l.fov = mix(0.95, 0.85, g);
    l.key_col = vec3<f32>(0.0);
    l.top = vec3<f32>(0.004, 0.005, 0.01);
    l.bottom = vec3<f32>(0.0005);
    return l;
}

fn vol_00(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let lq = z00_liquid(ro, rd, tmax, vec2<f32>(-4.0, -2.0), Z00_CS, 512, 256, vec2<f32>(2.0, 2.0), vec2<f32>(510.0, 254.0), 0.36);
    var c = lq.c;
    var a = lq.a;
    if (a > 0.5) {
        // as the word stands whole it flares once, white gold
        let fid = M().y;
        c += vec3<f32>(1.0, 0.82, 0.45) * lq.lit * lq.lit * (0.6 * M().w + 0.25 * fid * fid);
    } else {
        let fl = z00_dark(ro, rd, tmax, -0.004);
        c = fl.rgb;
        a = fl.a;
    }
    return vec4<f32>(c, a);
}
