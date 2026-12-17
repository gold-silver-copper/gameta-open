// Scene 04 (riemann): log|zeta(s)| as a landscape over the complex plane
// (sim/s04.rs: the GPU sums zeta by Euler-Maclaurin over a 256 x 1024 grid,
// gstate from 16, [log|zeta|, arg zeta] a cell; x = 1/2 - sigma, so that
// sigma grows to the right as the camera looks up the line, z = t/4).
// A front sweeps up the critical line raising the land behind it: the pole
// at s = 1 a spire, the zeros wells on the glowing line, each lit by a
// beam as the front finds it. Then the explicit formula: above the far
// end of the strip the waves of the zeros (data from 256) sum, one zero
// more at a time, into the staircase of the primes (pi(x), x to 100).

const M04_OFF: i32 = 16;
const M04_GW: i32 = 256;
const M04_GH: i32 = 1024;
const M04_ZG: f32 = 14.6;

fn m04_cell(ix: i32, iy: i32) -> vec2<f32> {
    let x = clamp(ix, 0, M04_GW - 1);
    let y = clamp(iy, 0, M04_GH - 1);
    let i = M04_OFF + (y * M04_GW + x) * 2;
    return vec2<f32>(G(i), G(i + 1));
}

// log|zeta| and the unit phase of zeta at world (x, z), bilinear.
struct M04Z { l: f32, ph: vec2<f32> };
fn m04_z(x: f32, z: f32) -> M04Z {
    let g = vec2<f32>((2.0 - x) * 0.25 * f32(M04_GW - 1), z / 13.0 * f32(M04_GH - 1));
    let i = vec2<i32>(floor(g));
    let f = g - floor(g);
    let a = m04_cell(i.x, i.y);
    let b = m04_cell(i.x + 1, i.y);
    let c = m04_cell(i.x, i.y + 1);
    let d = m04_cell(i.x + 1, i.y + 1);
    let l = mix(mix(a.x, b.x, f.x), mix(c.x, d.x, f.x), f.y);
    let pa = vec2<f32>(cos(a.y), sin(a.y));
    let pb = vec2<f32>(cos(b.y), sin(b.y));
    let pc = vec2<f32>(cos(c.y), sin(c.y));
    let pd = vec2<f32>(cos(d.y), sin(d.y));
    let ph = mix(mix(pa, pb, f.x), mix(pc, pd, f.x), f.y);
    return M04Z(l, ph);
}

fn m04_front() -> f32 { return D(2) * 0.25; }

// How far the land has risen at z: up behind the front, flat ahead of it,
// and fading out at the strip's edges.
fn m04_rise(x: f32, z: f32) -> f32 {
    let zf = m04_front();
    return smoothstep(zf + 0.05, zf - 0.9, z) * smoothstep(2.05, 1.75, abs(x)) * smoothstep(-0.05, 0.25, z) * smoothstep(13.05, 12.75, z);
}

fn m04_hgt(l: f32) -> f32 { return 0.7 * l / (1.0 + 0.28 * abs(l)); }

fn map_04(p: vec3<f32>) -> vec2<f32> {
    // above everything the land can reach: the distance to that ceiling
    // only the strip: a slab of land, nothing round it
    let slab = sd_box(p - vec3<f32>(0.0, 0.6, 6.5), vec3<f32>(2.0, 2.0, 6.5));
    if (slab > 0.05) { return U2(slab, 2.0); }
    if (p.y > 2.6) { return U2(p.y - 2.5, 2.0); }
    let r = m04_rise(p.x, p.z);
    var h = 0.0;
    if (r > 0.0) { h = m04_hgt(m04_z(p.x, p.z).l) * r; }
    return U2(max((p.y - h) * 0.4, slab), 2.0);
}

fn look_04() -> Look {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let zc = min(m04_front(), 10.5) - 0.4;
    let a1 = smoothstep(0.0, 0.14, s);
    let b = smoothstep(0.43, 0.56, s);
    let e0 = vec3<f32>(-2.2, 2.2, -1.6);
    let t0 = vec3<f32>(-0.4, 0.3, 1.2);
    let sway = 0.7 * sin(s * 9.0);
    let e1 = vec3<f32>(0.9 + sway, 1.35, zc - 3.0);
    let t1 = vec3<f32>(-0.05, -0.2, zc + 1.0);
    let pull = smoothstep(0.56, 1.0, s);
    let e2 = vec3<f32>(0.25 * sin(s * 4.0), 2.15 + 0.2 * pull, 5.4 - 0.6 * pull);
    let t2 = vec3<f32>(0.0, 2.05, M04_ZG);
    let eye = mix(mix(e0, e1, a1), e2, b);
    let at = mix(mix(t0, t1, a1), t2, b);
    var l = look_default(eye, at);
    l.fov = 1.0;
    l.top = vec3<f32>(0.01, 0.014, 0.03);
    l.bottom = vec3<f32>(0.002, 0.002, 0.006);
    l.key = normalize(vec3<f32>(-0.4, 0.8, 0.5));
    l.key_col = vec3<f32>(0.14, 0.15, 0.19);
    return l;
}

fn m04_hue(ph: vec2<f32>) -> vec3<f32> {
    let h = atan2(ph.y, ph.x) / TAU + 0.5;
    return clamp(abs(fract(h + vec3<f32>(0.0, 0.6667, 0.3333)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
}

// The distance from point q to segment a..b.
fn m04_seg(q: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let h = clamp(dot(q - a, ab) / max(dot(ab, ab), 1e-9), 0.0, 1.0);
    return length(q - a - ab * h);
}

fn m04_graph(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let show = M1().x;
    if (show <= 0.01 || rd.z <= 0.0) { return vec4<f32>(0.0); }
    let tp = (M04_ZG - ro.z) / rd.z;
    if (tp <= 0.0 || tp > tmax) { return vec4<f32>(0.0); }
    let q = ro + rd * tp;
    let gx = (4.0 - q.x) / 8.0 * 100.0;
    let gy = (q.y - 0.3) / 4.0 * 26.0;
    if (gx < -3.0 || gx > 103.0 || gy < -2.0 || gy > 29.0) { return vec4<f32>(0.0); }
    let pw = tp * 1.15 / u.res.y;
    var c = vec3<f32>(0.0);
    // the frame and a faint grid every ten
    let gxr = abs(fract(gx / 10.0 + 0.5) - 0.5) * 0.8;
    let gyr = abs(fract(gy / 5.0 + 0.5) - 0.5) * (4.0 / 26.0) * 5.0;
    let inside = step(0.0, gx) * step(gx, 100.0) * step(0.0, gy) * step(gy, 26.0);
    c += vec3<f32>(0.25, 0.32, 0.5) * smoothstep(1.2 * pw, 0.0, min(gxr, gyr)) * 0.25 * inside;
    c += vec3<f32>(0.5, 0.6, 0.8) * smoothstep(1.5 * pw, 0.0, abs(q.y - 0.3)) * 0.5 * step(0.0, gx) * step(gx, 100.0);
    // the staircase pi(x): flats and risers at each prime
    let np = i32(D(3));
    var cnt = 0.0;
    var dr = 1e9;
    for (var i = 0; i < 25; i++) {
        if (i >= np) { break; }
        let p = D(1024 + i);
        if (p <= gx) { cnt += 1.0; }
        let lo = f32(i);
        if (gy >= lo && gy <= lo + 1.0) { dr = min(dr, abs(gx - p) * 0.08); }
    }
    let dh = abs(gy - cnt) * (4.0 / 26.0);
    let ds = min(dh, dr);
    let stair = smoothstep(1.6 * pw, 0.3 * pw, ds);
    c += vec3<f32>(0.85, 0.9, 1.0) * stair * 0.55 * step(0.0, gx) * step(gx, 100.0);
    // the waves' sum: the explicit formula with the zeros so far
    let fi = gx / 100.0 * 511.0;
    let i0 = i32(floor(fi));
    var dc = 1e9;
    for (var j = -3; j <= 3; j++) {
        let a = clamp(i0 + j, 0, 511);
        let b = clamp(i0 + j + 1, 0, 511);
        let pa = vec2<f32>(4.0 - 8.0 * f32(a) / 511.0, 0.3 + D(256 + a) / 26.0 * 4.0);
        let pb = vec2<f32>(4.0 - 8.0 * f32(b) / 511.0, 0.3 + D(256 + b) / 26.0 * 4.0);
        dc = min(dc, m04_seg(q.xy, pa, pb));
    }
    let gold = vec3<f32>(1.0, 0.7, 0.3);
    let ev = M().w;
    c += gold * (smoothstep(1.8 * pw, 0.4 * pw, dc) * 1.6 + exp(-dc / (7.0 * pw)) * (0.25 + 0.4 * ev));
    let panel = 0.6 * inside * show;
    return vec4<f32>(c * show, panel);
}

fn vol_04(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let zf = m04_front();
    let ev = M().w;
    let hit = tmax < 59.0;
    if (hit) {
        let p = ro + rd * tmax;
        // the slab's sides are not the land: the dark of the backdrop
        if (abs(p.x) > 1.985 || p.z < 0.015 || p.z > 12.985) {
            let bg = mix(vec3<f32>(0.002, 0.002, 0.006), vec3<f32>(0.01, 0.014, 0.03), smoothstep(-0.4, 0.6, rd.y));
            let g0 = m04_graph(ro, rd, tmax);
            return vec4<f32>(bg * (1.0 - g0.a) + g0.rgb, 1.0);
        }
        let r = m04_rise(p.x, p.z);
        let z = m04_z(p.x, p.z);
        let fade = 1.0 / (1.0 + 0.02 * tmax * tmax);
        // the phase as a muted hue, contours of |zeta| and lines of equal phase
        let hue = m04_hue(z.ph);
        let cl = abs(fract(z.l * 2.0) - 0.5);
        let contour = smoothstep(0.47, 0.5, cl);
        let a = atan2(z.ph.y, z.ph.x) / (PI / 4.0);
        let pl = abs(fract(a) - 0.5);
        let phase = smoothstep(0.465, 0.5, pl);
        let soft = mix(vec3<f32>(dot(hue, vec3<f32>(0.33))), hue, 0.55);
        c += r * (soft * 0.035 + soft * phase * 0.22 * fade + vec3<f32>(0.6, 0.75, 1.0) * contour * 0.16 * fade);
        // the critical line, sigma = 1/2
        let line = exp(-p.x * p.x / 0.0006) * step(p.z, zf);
        c += vec3<f32>(1.0, 0.85, 0.55) * line * (0.9 + 0.6 * ev);
        // the front, a line of light across the strip
        c += vec3<f32>(0.5, 0.75, 1.0) * exp(-pow((p.z - zf) / 0.05, 2.0)) * step(abs(p.x), 2.0) * 1.6 * step(zf, 12.9);
        // ahead of the front, the plane's coordinate net, faint
        let g = abs(fract(vec2<f32>(p.x * 2.0, p.z * 1.0)) - 0.5);
        c += vec3<f32>(0.2, 0.3, 0.55) * smoothstep(0.47, 0.5, max(g.x, g.y)) * 0.18 * (1.0 - r) * fade * step(abs(p.x), 2.0);
    }
    // the zeros found: a star in each well and a beam of light above it
    let nz = i32(D(0));
    let used = D(1);
    for (var k = 0; k < 12; k++) {
        if (k >= nz) { break; }
        let gm = D(8 + k);
        let zk = gm * 0.25;
        let since = (zf - zk) * 0.6;
        let join = clamp(1.0 - abs(used - f32(k) - 0.5) * 1.2, 0.0, 1.0);
        let lit = 0.35 + 1.6 * exp(-since * 1.5) + 2.0 * join;
        // the beam: the ray's closest approach to the vertical line (0, zk)
        let o = vec2<f32>(ro.x, ro.z - zk);
        let dxz = vec2<f32>(rd.x, rd.z);
        let tt = max(-dot(o, dxz) / max(dot(dxz, dxz), 1e-6), 0.0);
        let y = ro.y + rd.y * tt;
        if (tt < tmax) {
            let d = length(o + dxz * tt);
            let up = smoothstep(-1.0, -0.4, y) * exp(-max(y, 0.0) * 0.35);
            c += vec3<f32>(1.0, 0.82, 0.5) * (0.00004 / (d * d + 0.00004) + 0.002 / (d * d + 0.002) * 0.15) * up * lit * 0.35;
        }
        // the star at the bottom of the well
        let wp = vec3<f32>(0.0, m04_hgt(m04_z(0.0, zk).l) * m04_rise(0.0, zk) + 0.03, zk) - ro;
        let tw = dot(wp, rd);
        if (tw > 0.0 && tw < tmax + 0.2) {
            let d2 = max(dot(wp, wp) - tw * tw, 0.0);
            c += vec3<f32>(1.0, 0.95, 0.8) * 0.00006 / (d2 + 0.00002) * lit;
        }
    }
    let g = m04_graph(ro, rd, tmax);
    return vec4<f32>(c * (1.0 - g.a) + g.rgb, g.a);
}
