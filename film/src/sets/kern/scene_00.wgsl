// Scene 00 (titel): hadronisation (s00.rs). Quarks glow in their colour
// charge (red, green, blue; up quarks a little larger); once bound, each
// is tied to its hadron's centre by a gluon flux tube (a Y of light), and
// the hadron glows red (proton) or grey-blue (neutron), gathering into a
// nucleus. Also KERN's shared helpers (n00_*), used by every scene.

// The distance of ray to point p, and the ray's t there (huge if behind or
// past tmax).
fn n00_pt(ro: vec3<f32>, rd: vec3<f32>, p: vec3<f32>, tmax: f32) -> f32 {
    let t = dot(p - ro, rd);
    if (t < 0.0 || t > tmax) { return 1e3; }
    return length(ro + rd * t - p);
}
fn n00_glow(d: f32, r: f32) -> f32 { return r * r / (d * d + r * r); }
// Ray to segment ab: distance, ray t, s along ab.
fn n00_seg(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    let ba = b - a;
    let oa = ro - a;
    let d = dot(rd, ba);
    let bb = max(dot(ba, ba), 1e-6);
    let e = dot(rd, oa);
    let f = dot(ba, oa);
    let s = clamp((f - d * e) / max(bb - d * d, 1e-6), 0.0, 1.0);
    let t = max(d * s - e, 0.0);
    return vec3<f32>(length(oa + rd * t - ba * s), t, s);
}
// Where the ray meets the plane y = h before tmax: (x, z, t), t < 0 if not.
fn n00_floor(ro: vec3<f32>, rd: vec3<f32>, h: f32, tmax: f32) -> vec3<f32> {
    if (abs(rd.y) < 1e-5) { return vec3<f32>(0.0, 0.0, -1.0); }
    let t = (h - ro.y) / rd.y;
    if (t < 0.0 || t > tmax + 0.02) { return vec3<f32>(0.0, 0.0, -1.0); }
    let q = ro + rd * t;
    return vec3<f32>(q.x, q.z, t);
}
// Where the ray meets the plane z = h: (x, y, t).
fn n00_wall(ro: vec3<f32>, rd: vec3<f32>, h: f32, tmax: f32) -> vec3<f32> {
    if (abs(rd.z) < 1e-5) { return vec3<f32>(0.0, 0.0, -1.0); }
    let t = (h - ro.z) / rd.z;
    if (t < 0.0 || t > tmax + 0.02) { return vec3<f32>(0.0, 0.0, -1.0); }
    let q = ro + rd * t;
    return vec3<f32>(q.x, q.y, t);
}
// A curve of n samples at D(base..) drawn on uv (0..1): 1 on the line.
// lo, hi: the values at the bottom and top; w the half width in uv.
fn n00_plot(uv: vec2<f32>, base: i32, n: i32, lo: f32, hi: f32, w: f32) -> f32 {
    let x = clamp(uv.x, 0.0, 1.0) * f32(n - 1);
    let i = min(i32(floor(x)), n - 2);
    let a = (D(base + i) - lo) / (hi - lo);
    let b = (D(base + i + 1) - lo) / (hi - lo);
    let v = mix(a, b, x - f32(i));
    let slope = (b - a) * f32(n - 1);
    let d = abs(uv.y - v) / sqrt(1.0 + slope * slope);
    return 1.0 - smoothstep(w * 0.5, w, d);
}
// A panel's grid lines at steps of (gx, gy) in uv.
fn n00_grid(uv: vec2<f32>, gx: f32, gy: f32) -> f32 {
    let a = abs(fract(uv / vec2<f32>(gx, gy) + 0.5) - 0.5) * vec2<f32>(gx, gy);
    return 1.0 - smoothstep(0.0, 0.004, min(a.x, a.y));
}

fn n00_qcol(c: f32) -> vec3<f32> {
    if (c < 0.5) { return vec3<f32>(1.0, 0.12, 0.08); }
    if (c < 1.5) { return vec3<f32>(0.15, 1.0, 0.25); }
    return vec3<f32>(0.15, 0.35, 1.0);
}

fn map_00(p: vec3<f32>) -> vec2<f32> {
    // a black mirror floor, far below
    return U2(p.y + 2.2, 2.0);
}

fn look_00() -> Look {
    let a = T * 0.08 + 0.4;
    let r = mix(6.5, 4.2, smoothstep(0.0, 14.0, T));
    var l = look_default(vec3<f32>(r * sin(a), 1.2 + 0.6 * sin(T * 0.1), r * cos(a)), vec3<f32>(0.0, 0.0, 0.0));
    l.top = vec3<f32>(0.01, 0.01, 0.02);
    l.bottom = vec3<f32>(0.0);
    l.key_col = vec3<f32>(0.3);
    return l;
}

fn vol_00(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let temp = M1().x;
    // the plasma's own glow while it is hot
    let hot = clamp(temp / 1.6, 0.0, 1.0);
    let s = n00_seg(ro, rd, vec3<f32>(0.0), vec3<f32>(0.0));
    c += vec3<f32>(1.0, 0.55, 0.3) * hot * 0.15 * exp(-s.x * s.x * 0.25);
    for (var i = 0; i < 36; i++) {
        let b = i * 8;
        let p = vec3<f32>(D(b), D(b + 1), D(b + 2));
        let col = n00_qcol(D(b + 3));
        let r = select(0.028, 0.04, D(b + 4) > 0.5);
        let d = n00_pt(ro, rd, p, tmax);
        c += col * (n00_glow(d, r) * 1.6 + n00_glow(d, r * 4.0) * 0.05);
        let k = i32(D(b + 5));
        if (k >= 0) {
            let hb = 512 + k * 8;
            let hc = vec3<f32>(D(hb), D(hb + 1), D(hb + 2));
            let age = D(hb + 4);
            let h = n00_seg(ro, rd, p, hc);
            if (h.y < tmax) {
                let g = n00_glow(h.x, 0.012) * (0.6 + 0.4 * sin(h.z * 20.0 - T * 12.0));
                c += mix(col, vec3<f32>(1.0, 0.9, 0.7), h.z) * g * 0.9 * smoothstep(0.0, 0.3, age);
            }
        }
    }
    let nh = i32(M1().y);
    for (var k = 0; k < 12; k++) {
        if (k >= nh) { break; }
        let hb = 512 + k * 8;
        let hc = vec3<f32>(D(hb), D(hb + 1), D(hb + 2));
        let pr = D(hb + 3) > 0.5;
        let age = D(hb + 4);
        let d = n00_pt(ro, rd, hc, tmax);
        let col = select(vec3<f32>(0.45, 0.55, 0.75), vec3<f32>(1.0, 0.25, 0.12), pr);
        c += col * n00_glow(d, 0.12) * 0.12 * smoothstep(0.0, 0.6, age);
        // the moment of binding: a white ring of released energy
        let ring = abs(d - age * 1.2);
        c += vec3<f32>(1.0, 0.9, 0.8) * exp(-ring * ring * 400.0) * exp(-age * 3.0) * 0.8;
    }
    return vec4<f32>(c, 0.0);
}
