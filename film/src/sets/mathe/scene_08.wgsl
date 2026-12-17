// Scene 08 (hilbert): Hilbert's space-filling curve (sim/s08.rs). The
// square's curve iterates from order 1 to 9, each new order drawn along its
// length over the old one, coloured by how far along the curve a point is;
// at order 9 its 262144 cells are finer than the pixels and the line is the
// square. Then the 3D curve fills a cube, orders 1 to 4, as lit tubes
// marched cell by cell (the cube's cells from the CPU's tables, D from 16).
// Everything is drawn in vol_08; the set itself is empty.

fn map_08(p: vec3<f32>) -> vec2<f32> {
    return U2(100.0, -1.0);
}

fn look_08() -> Look {
    let s = clamp((T - LEN * 0.6) / (LEN * 0.4), 0.0, 1.0);
    let a = 0.55 + s * 1.6 + 0.08 * sin(T * 0.3);
    let r = 4.3 - 0.5 * s;
    var l = look_default(vec3<f32>(r * sin(a), 1.7 - 0.6 * s, r * cos(a)), vec3<f32>(0.0, -0.05, 0.0));
    l.fov = 0.78;
    l.top = vec3<f32>(0.012, 0.014, 0.022);
    l.bottom = vec3<f32>(0.002);
    return l;
}

// The curve's colour, by how far along it (0..1): deep blue, cyan, gold, rose.
fn h08_hue(h: f32) -> vec3<f32> {
    // indigo, teal, ivory gold, ember rose: a measured spectrum
    let k = clamp(h, 0.0, 1.0) * 4.0;
    let a = vec3<f32>(0.16, 0.2, 0.85);
    let b = vec3<f32>(0.1, 0.75, 0.85);
    let c = vec3<f32>(1.0, 0.82, 0.42);
    let d = vec3<f32>(1.0, 0.42, 0.32);
    let e = vec3<f32>(0.85, 0.25, 0.6);
    if (k < 1.0) { return mix(a, b, smoothstep(0.0, 1.0, k)); }
    if (k < 2.0) { return mix(b, c, smoothstep(0.0, 1.0, k - 1.0)); }
    if (k < 3.0) { return mix(c, d, smoothstep(0.0, 1.0, k - 2.0)); }
    return mix(d, e, smoothstep(0.0, 1.0, k - 3.0));
}

fn h08_xy2d(n: u32, xi: u32, yi: u32) -> u32 {
    let N = 1u << n;
    var x = xi;
    var y = yi;
    var d = 0u;
    var s = N >> 1u;
    loop {
        if (s == 0u) { break; }
        let rx = select(0u, 1u, (x & s) > 0u);
        let ry = select(0u, 1u, (y & s) > 0u);
        d += s * s * ((3u * rx) ^ ry);
        if (ry == 0u) {
            if (rx == 1u) { x = N - 1u - x; y = N - 1u - y; }
            let t = x; x = y; y = t;
        }
        s >>= 1u;
    }
    return d;
}

fn h08_d2xy(n: u32, di: u32) -> vec2<u32> {
    var x = 0u;
    var y = 0u;
    var t = di;
    var s = 1u;
    loop {
        if (s >= (1u << n)) { break; }
        let rx = 1u & (t / 2u);
        let ry = 1u & (t ^ rx);
        if (ry == 0u) {
            if (rx == 1u) { x = s - 1u - x; y = s - 1u - y; }
            let tt = x; x = y; y = tt;
        }
        x += s * rx;
        y += s * ry;
        t /= 4u;
        s *= 2u;
    }
    return vec2<u32>(x, y);
}

fn h08_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-12), 0.0, 1.0);
    return length(pa - ba * h);
}

// The order-n curve near q (0..1 in the square): x the distance to its
// line through q's cell, y how far along the curve the cell is (0..1),
// z the cell's index.
fn h08_curve(q: vec2<f32>, n: u32, upto: f32) -> vec3<f32> {
    let N = 1u << n;
    let nf = f32(N);
    let c = vec2<u32>(clamp(floor(q * nf), vec2<f32>(0.0), vec2<f32>(nf - 1.0)));
    let d = h08_xy2d(n, c.x, c.y);
    let cc = (vec2<f32>(c) + 0.5) / nf;
    var dist = 1e3;
    let last = N * N - 1u;
    if (d > 0u) {
        let pc = (vec2<f32>(h08_d2xy(n, d - 1u)) + 0.5) / nf;
        dist = min(dist, h08_seg(q, cc, mix(cc, pc, 0.5)));
    }
    if (d < last && f32(d + 1u) < upto) {
        let nc = (vec2<f32>(h08_d2xy(n, d + 1u)) + 0.5) / nf;
        dist = min(dist, h08_seg(q, cc, mix(cc, nc, 0.5)));
    }
    if (d == 0u || d == last) {
        // the curve's ends run out to the square's edge
        dist = min(dist, h08_seg(q, cc, vec2<f32>(cc.x, 0.0)));
    }
    return vec3<f32>(dist, (f32(d) + 0.5) / f32(N * N), f32(d));
}

// The square: the curve of order D(0), drawn to D(1) of its length over the
// order before it.
fn h08_square(uv: vec2<f32>) -> vec3<f32> {
    let S = 0.86;
    let q = uv / S + 0.5;
    let px = 1.0 / (u.res.y * S);
    let n = u32(D(0));
    let prog = D(1);
    let nf = f32(1u << n);
    var c = vec3<f32>(0.0);
    // the frame and a faint lattice of the current order's cells
    let e = max(abs(q.x - 0.5), abs(q.y - 0.5)) - 0.5;
    c += vec3<f32>(0.5, 0.55, 0.65) * 0.25 * clamp(1.0 - abs(e + px * 6.0) / (px * 1.2), 0.0, 1.0);
    if (e > 0.0) {
        return c;
    }
    let g = abs(fract(q * nf) - 0.5) * 2.0;
    let grid = clamp(1.0 - (1.0 - max(g.x, g.y)) * 0.5 / (px * nf), 0.0, 1.0);
    c += vec3<f32>(0.25, 0.3, 0.4) * grid * 0.12 * clamp(0.02 / (px * nf), 0.0, 1.0);
    let cells = nf * nf;
    let upto = prog * cells;
    var k = h08_curve(q, n, upto);
    var w = max(0.11 / nf, px * 0.55);
    var on = k.z < upto;
    var bright = 1.0;
    if (!on && n > 1u) {
        // the old order, where the new one has not reached yet
        k = h08_curve(q, n - 1u, 1e9);
        w = max(0.11 / (nf * 0.5), px * 0.55);
        on = true;
        bright = 0.45;
    }
    if (on) {
        let cov = clamp((w - k.x) / px + 0.5, 0.0, 1.0);
        let col = h08_hue(k.y) * 0.62;
        c += col * (cov * 0.95 + 0.25 * exp(-k.x / (w * 2.5 + px * 2.0))) * bright;
    }
    // the pen: where the drawing has reached
    if (prog < 1.0) {
        let pd = u32(clamp(upto, 0.0, cells - 1.0));
        let pc = (vec2<f32>(h08_d2xy(n, pd)) + 0.5) / nf;
        let r = length(q - pc);
        c += vec3<f32>(1.0, 0.95, 0.85) * (0.00002 / (r * r + 0.00002) + 0.25 * exp(-r * 30.0));
    }
    return c;
}

// ---------- the cube ----------

const H08_SIDE: f32 = 1.6;

// The curve of 3D order D(base-offset) in q's cell (q 0..1 in the cube):
// x the distance to its tube (cube units), y how far along (0..1). Cells
// whose index is `upto` or more are empty.
fn h08_seg3(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-12), 0.0, 1.0);
    return length(pa - ba * h);
}

fn h08_cellpos(base: i32, d: i32, m: i32) -> vec3<f32> {
    let c = i32(D(base + d));
    return vec3<f32>(f32(c % m), f32((c / m) % m), f32(c / (m * m)));
}

fn h08_tube(q: vec3<f32>, base: i32, inv: i32, n: i32, upto: f32, rad: f32) -> vec3<f32> {
    let m = 1 << u32(n);
    let mf = f32(m);
    let cl = clamp(floor(q * mf), vec3<f32>(0.0), vec3<f32>(mf - 1.0));
    let ci = vec3<i32>(cl);
    let total = m * m * m;
    let d = i32(D(base + inv + ci.x + ci.y * m + ci.z * m * m));
    if (f32(d) >= upto) { return vec3<f32>(1e3, 0.0, 0.0); }
    let cc = (cl + 0.5) / mf;
    var dist = 1e3;
    if (d > 0) {
        dist = min(dist, h08_seg3(q, cc, mix(cc, (h08_cellpos(base, d - 1, m) + 0.5) / mf, 0.5)));
    }
    if (d < total - 1 && f32(d + 1) < upto) {
        dist = min(dist, h08_seg3(q, cc, mix(cc, (h08_cellpos(base, d + 1, m) + 0.5) / mf, 0.5)));
    }
    dist = min(dist, length(q - cc) * 1.0);
    if (d == 0 || d == total - 1) {
        dist = min(dist, h08_seg3(q, cc, vec3<f32>(cc.x, cc.y, -0.2)));
    }
    return vec3<f32>(dist - rad / mf, (f32(d) + 0.5) / f32(total), 0.0);
}

// The cube's distance (world units) and the hue there.
fn h08_map3(p: vec3<f32>) -> vec2<f32> {
    let q = p / H08_SIDE + 0.5;
    let n = i32(D(3));
    let mf = f32(1 << u32(n));
    let upto = D(5) * mf * mf * mf;
    var k = h08_tube(q, 16, 4096, n, upto, 0.18);
    let np = i32(D(4));
    if (k.x > 1e2 && np > 0) {
        // where the new order has not reached, the old one, cut to the cell
        let o = h08_tube(q, 8208, 512, np, 1e9, 0.18);
        let cl = (floor(q * mf) + 0.5) / mf;
        let bx = abs(q - cl) - 0.5 / mf;
        let cut = max(o.x, max(bx.x, max(bx.y, bx.z)));
        k = vec3<f32>(cut, o.y, 1.0);
    }
    return vec2<f32>(k.x * H08_SIDE, k.y);
}

// How far along the ray to leave the finest cell around p.
fn h08_exit(p: vec3<f32>, rd: vec3<f32>) -> f32 {
    let mf = f32(1 << u32(D(3)));
    let q = (p / H08_SIDE + 0.5) * mf;
    let c = floor(q);
    let tgt = c + step(vec3<f32>(0.0), rd);
    let tt = (tgt - q) / select(rd, vec3<f32>(1e-6), abs(rd) < vec3<f32>(1e-6));
    let te = min(tt.x, min(tt.y, tt.z));
    return max(te, 0.0) * H08_SIDE / mf;
}

fn h08_cube(ro: vec3<f32>, rd: vec3<f32>) -> vec4<f32> {
    let h = H08_SIDE * 0.5 + 0.05;
    let inv = 1.0 / select(rd, vec3<f32>(1e-6), abs(rd) < vec3<f32>(1e-6));
    let t1 = (-h - ro) * inv;
    let t2 = (h - ro) * inv;
    let tn = max(max(min(t1.x, t2.x), min(t1.y, t2.y)), min(t1.z, t2.z));
    let tf = min(min(max(t1.x, t2.x), max(t1.y, t2.y)), max(t1.z, t2.z));
    var c = vec3<f32>(0.0);
    var a = 0.0;
    // the cube's edges, faintly
    if (tf < tn || tf < 0.0) { return vec4<f32>(0.0); }
    var t = max(tn, 0.0) + 1e-4;
    var hit = false;
    var hue = 0.0;
    for (var i = 0; i < 140; i++) {
        let p = ro + rd * t;
        let r = h08_map3(p);
        if (r.x < 0.0006 * t) { hit = true; hue = r.y; break; }
        t += max(min(r.x, h08_exit(p, rd) + 0.002), 0.0008);
        if (t > tf) { break; }
    }
    if (hit) {
        let p = ro + rd * t;
        let e = vec2<f32>(0.0015, -0.0015);
        let n = normalize(e.xyy * h08_map3(p + e.xyy).x + e.yyx * h08_map3(p + e.yyx).x + e.yxy * h08_map3(p + e.yxy).x + e.xxx * h08_map3(p + e.xxx).x);
        let key = normalize(vec3<f32>(0.6, 0.9, 0.4));
        let occ = clamp(0.35 + 0.65 * h08_map3(p + n * 0.05).x / 0.05, 0.0, 1.0);
        let dif = max(dot(n, key), 0.0);
        let col = h08_hue(hue) * 0.7;
        let rr = reflect(rd, n);
        let spec = pow(max(dot(rr, key), 0.0), 40.0);
        let fres = pow(1.0 - max(dot(n, -rd), 0.0), 4.0);
        c = col * (0.12 + 0.9 * dif) * occ + vec3<f32>(1.0, 0.97, 0.9) * spec * 0.6 + col * fres * 0.5 * occ;
        c += col * 0.15;
        a = 1.0;
    }
    return vec4<f32>(c, a);
}

fn vol_08(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_08();
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let cs = max(dot(rd, fw), 1e-3);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / cs;
    let mx = D(2);
    var c = vec3<f32>(0.004, 0.005, 0.009) + vec3<f32>(0.02, 0.025, 0.04) * (1.0 - length(uv));
    if (mx < 1.0) {
        c += h08_square(uv) * (1.0 - mx);
    }
    if (mx > 0.0) {
        let k = h08_cube(ro, rd);
        c = mix(c, k.rgb, k.a * mx);
        // the pen in the cube
        let n = i32(D(3));
        let m = 1 << u32(n);
        let cells = f32(m * m * m);
        if (D(5) < 1.0) {
            let pd = i32(clamp(D(5) * cells, 0.0, cells - 1.0));
            let pc = ((h08_cellpos(16, pd, m) + 0.5) / f32(m) - 0.5) * H08_SIDE;
            let tp = max(dot(pc - ro, rd), 0.0);
            let dd = length(ro + rd * tp - pc);
            c += vec3<f32>(1.0, 0.95, 0.85) * 0.0012 / (dd * dd + 0.0012) * mx;
        }
    }
    return vec4<f32>(c, 1.0);
}
