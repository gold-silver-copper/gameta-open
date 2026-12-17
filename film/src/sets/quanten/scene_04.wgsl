// Scene 04 (oszillator): eight squeezed packets in a harmonic bowl, solved
// on the GPU (sim/s04.rs, 512 x 512 cells). The bowl is the potential
// itself, a dark glass surface; on it the probability rises as a glowing
// liquid, height |psi|^2, hue the phase. The packets slide down, widen,
// meet at the centre in an eight-fold interference mandala, part, narrow
// on the far rim and meet again.
// Also the set's GPU heightfield (z04_*), shared with scenes 05 and 07:
// gstate header 0..8 camera, 8 hmin, 9 hmax, 10 world size, 11 cells; the
// height grid at 64, colour (rgb, glow) at 64 + n^2, coarse max at 64 + 2n^2.

fn z04_n() -> i32 { return i32(G(11)); }
fn z04_cell(p: vec2<f32>) -> vec2<f32> { return (p / G(10) + 0.5) * G(11) - 0.5; }
fn z04_h(g: vec2<f32>) -> f32 {
    let n = z04_n();
    let q = clamp(g, vec2<f32>(0.0), vec2<f32>(f32(n - 1)));
    let i = vec2<i32>(floor(q));
    let f = q - vec2<f32>(i);
    let j = min(i + 1, vec2<i32>(n - 1));
    let b = 64;
    return mix(mix(G(b + i.y * n + i.x), G(b + i.y * n + j.x), f.x), mix(G(b + j.y * n + i.x), G(b + j.y * n + j.x), f.x), f.y);
}
fn z04_c1(n: i32, x: i32, y: i32) -> vec4<f32> { return unpack4x8unorm(bitcast<u32>(G(64 + n * n + y * n + x))); }
fn z04_c(g: vec2<f32>) -> vec4<f32> {
    let n = z04_n();
    let q = clamp(g, vec2<f32>(0.0), vec2<f32>(f32(n - 1)));
    let i = vec2<i32>(floor(q));
    let f = q - vec2<f32>(i);
    let j = min(i + 1, vec2<i32>(n - 1));
    return mix(mix(z04_c1(n, i.x, i.y), z04_c1(n, j.x, i.y), f.x), mix(z04_c1(n, i.x, j.y), z04_c1(n, j.x, j.y), f.x), f.y);
}

// Where the ray meets the heightfield (or -1): tiles of 8 x 8 cells whose
// highest point is below the ray are skipped whole.
fn z04_march(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> f32 {
    let s = G(10) * 0.5;
    let n = G(11);
    let lo = vec3<f32>(-s, G(8), -s);
    let hi = vec3<f32>(s, G(9), s);
    let inv = 1.0 / select(rd, vec3<f32>(1e-6), abs(rd) < vec3<f32>(1e-6));
    let ta = (lo - ro) * inv;
    let tb = (hi - ro) * inv;
    let t0 = max(max(min(ta.x, tb.x), min(ta.y, tb.y)), max(min(ta.z, tb.z), 0.0));
    let t1 = min(min(max(ta.x, tb.x), max(ta.y, tb.y)), min(max(ta.z, tb.z), tmax));
    if (t0 >= t1) { return -1.0; }
    let cs = G(10) / n;
    let m = i32(n) / 8;
    var t = t0;
    var prev = t0;
    for (var i = 0; i < 280; i++) {
        if (t > t1) { break; }
        let p = ro + rd * t;
        let g = z04_cell(p.xz);
        let k = clamp(vec2<i32>(floor((g + 0.5) / 8.0)), vec2<i32>(0), vec2<i32>(m - 1));
        let top = G(64 + 2 * i32(n * n) + k.y * m + k.x);
        if (p.y > top + 0.002) {
            // out of this tile along xz, or under its top
            let w0 = (vec2<f32>(k) * 8.0 / n - 0.5) * G(10);
            let w1 = w0 + 8.0 / n * G(10);
            let tx = (select(w0.x, w1.x, rd.x > 0.0) - ro.x) * inv.x;
            let tz = (select(w0.y, w1.y, rd.z > 0.0) - ro.z) * inv.z;
            var te = min(tx, tz);
            if (rd.y < 0.0) { te = min(te, (top - ro.y) * inv.y); }
            prev = t;
            t = max(te, t + cs * 0.3) + cs * 0.05;
            continue;
        }
        let h = z04_h(g);
        if (p.y < h) {
            // between prev and t: a few halvings
            var a = prev;
            var b = t;
            for (var j = 0; j < 6; j++) {
                let c = 0.5 * (a + b);
                let q = ro + rd * c;
                if (q.y < z04_h(z04_cell(q.xz))) { b = c; } else { a = c; }
            }
            return b;
        }
        prev = t;
        t += cs * 0.6;
    }
    return -1.0;
}

// The surface lit: dark glass where nothing is, glowing liquid where the
// probability is, its hue the phase; a faint lattice every 16 cells, a key
// highlight and a sky in its reflection. Returns colour and the hit (or -1).
fn z04_surface(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, gain: f32, tint: vec3<f32>) -> vec4<f32> {
    let t = z04_march(ro, rd, tmax);
    if (t < 0.0) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let p = ro + rd * t;
    let g = z04_cell(p.xz);
    let cs = G(10) / G(11);
    let hx = z04_h(g + vec2<f32>(1.0, 0.0)) - z04_h(g - vec2<f32>(1.0, 0.0));
    let hz = z04_h(g + vec2<f32>(0.0, 1.0)) - z04_h(g - vec2<f32>(0.0, 1.0));
    let nr = normalize(vec3<f32>(-hx, 2.0 * cs, -hz));
    let c = z04_c(g);
    let glow = c.w * c.w;
    // the lattice: every 16 cells, fading with distance
    let gl = abs(fract(g / 16.0 + 0.5) - 0.5) * 16.0;
    let line = exp(-min(gl.x, gl.y) * min(gl.x, gl.y) * 2.0) * smoothstep(14.0, 4.0, t);
    var col = tint * (0.05 + 0.08 * line) * (0.5 + 0.5 * nr.y);
    col += c.rgb * (glow + c.w * 0.3) * gain;
    // the white-hot core of the densest liquid
    col += vec3<f32>(1.0) * smoothstep(0.9, 1.0, c.w) * 0.2 * gain;
    let r = reflect(rd, nr);
    let fr = 0.04 + 0.96 * pow(1.0 - max(dot(nr, -rd), 0.0), 5.0);
    let key = normalize(vec3<f32>(0.4, 0.8, -0.45));
    let sky = mix(vec3<f32>(0.004, 0.005, 0.01), vec3<f32>(0.06, 0.08, 0.14), smoothstep(-0.1, 0.8, r.y));
    col += (sky + vec3<f32>(1.0, 0.95, 0.9) * pow(max(dot(r, key), 0.0), 120.0) * 3.0) * fr;
    col += vec3<f32>(0.6, 0.7, 1.0) * pow(max(dot(r, key), 0.0), 18.0) * 0.12 * (0.3 + glow);
    return vec4<f32>(col, t);
}

fn map_04(p: vec3<f32>) -> vec2<f32> {
    // the dark plinth the bowl stands on
    return un(z00_floor(p, -0.14), U2(sd_rbox(p - vec3<f32>(0.0, -0.09, 0.0), vec3<f32>(4.15, 0.05, 4.15), 0.02), 6.0));
}

fn look_04() -> Look {
    var l = z00_look(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = G(3);
    return l;
}

fn vol_04(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let s = z04_surface(ro, rd, tmax, 1.1 + 0.6 * G(15), vec3<f32>(0.35, 0.45, 0.8));
    var c = vec3<f32>(0.0);
    var a = 0.0;
    var tend = tmax;
    if (s.w > 0.0) {
        c = s.rgb;
        a = 1.0;
        tend = s.w;
    }
    // over each meeting, a column of light rises from the centre
    let ev = G(15);
    let d = z00_rp(ro, rd, vec3<f32>(0.0, 0.0, 0.0), tend);
    let q = ro + rd * max(dot(-ro, rd), 0.0);
    let rr = length(q.xz);
    if (q.y > 0.0 && q.y < 4.0) {
        c += vec3<f32>(0.8, 0.85, 1.0) * exp(-rr * rr / 0.02) * exp(-q.y * 0.8) * ev * 0.5 * step(dot(-ro, rd), tend);
    }
    _ = d;
    return vec4<f32>(c, a);
}
