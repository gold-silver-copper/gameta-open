// Scene 00 (titel): cleavage (s00.rs). The cells are soft spheres the sim
// packs inside the zona pellucida; each has its nucleus glowing inside,
// and a division flashes. Dark-field light, the zona a thin bright shell.
// Also LEBEN's shared helpers (b00_*).

// The ray's nearest approach to the segment a..b: (distance, ray t, s along).
fn b00_seg(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    let ba = b - a;
    let oa = ro - a;
    let d = dot(rd, ba);
    let bb = max(dot(ba, ba), 1e-6);
    let e = dot(rd, oa);
    let f = dot(ba, oa);
    let s = clamp((f - d * e) / max(bb - d * d, 1e-5), 0.0, 1.0);
    let t = max(d * s - e, 0.0);
    return vec3<f32>(length(oa + rd * t - ba * s), t, s);
}
// The ray's nearest approach to point c: (distance, ray t).
fn b00_pt(ro: vec3<f32>, rd: vec3<f32>, c: vec3<f32>) -> vec2<f32> {
    let t = max(dot(c - ro, rd), 0.0);
    return vec2<f32>(length(ro + rd * t - c), t);
}
// Where the ray meets the plane y = h (or -1).
fn b00_ty(ro: vec3<f32>, rd: vec3<f32>, h: f32) -> f32 {
    if (abs(rd.y) < 1e-5) { return -1.0; }
    return (h - ro.y) / rd.y;
}
fn b00_tz(ro: vec3<f32>, rd: vec3<f32>, h: f32) -> f32 {
    if (abs(rd.z) < 1e-5) { return -1.0; }
    return (h - ro.z) / rd.z;
}
// A soft glowing line in 2D: distance from q to the segment a..b.
fn b00_line2(q: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = q - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-8), 0.0, 1.0);
    return length(pa - ba * h);
}

fn map_00(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 1.4, 2.0);
    let b = length(p) - 1.12;
    if (b > res.x) { return res; }
    var d = b + 0.05;
    if (b < 0.1) {
        d = 1e5;
        let n = min(i32(D(0)), 32);
        for (var i = 0; i < n; i++) {
            let c = vec3<f32>(D(4 + i * 4), D(5 + i * 4), D(6 + i * 4));
            let r = D(7 + i * 4);
            d = smin(d, length(p - c) - r * 0.96, 0.035);
        }
    }
    return un(res, U2(d, 4.0));
}

fn look_00() -> Look {
    let a = T * 0.16 + 0.4;
    let dist = 3.4 + smoothstep(9.0, 15.0, T) * 1.6;
    var l = look_default(vec3<f32>(dist * sin(a), 0.9 + 0.3 * sin(T * 0.2), dist * cos(a)), vec3<f32>(0.0, -0.05, 0.0));
    l.top = vec3<f32>(0.02, 0.035, 0.07);
    l.bottom = vec3<f32>(0.0, 0.0, 0.005);
    l.key = normalize(vec3<f32>(-0.5, 0.8, 0.5));
    l.key_col = vec3<f32>(0.9, 0.95, 1.0);
    l.fov = 0.9;
    return l;
}

fn vol_00(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    // The zona pellucida: a thin glowing shell (its rim, where the ray
    // grazes it).
    let h = b00_pt(ro, rd, vec3<f32>(0.0));
    let rim = exp(-pow((h.x - 1.12) * 22.0, 2.0));
    c += vec3<f32>(0.35, 0.55, 0.9) * rim * 0.5;
    c += vec3<f32>(0.08, 0.12, 0.25) * exp(-h.x * h.x * 0.8) * 0.4;
    // Each cell's nucleus, and the flash of a division.
    let n = min(i32(D(0)), 32);
    let flash = M().w;
    for (var i = 0; i < n; i++) {
        let p = vec3<f32>(D(4 + i * 4), D(5 + i * 4), D(6 + i * 4));
        let r = D(7 + i * 4);
        let q = b00_pt(ro, rd, p);
        let w = r * 0.35;
        c += vec3<f32>(1.0, 0.55, 0.25) * (0.03 + 0.25 * flash) * w * w / (q.x * q.x + w * w * 0.3);
    }
    return vec4<f32>(c, 0.0);
}
