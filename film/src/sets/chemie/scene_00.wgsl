// Scene 00 (titel): s00.rs's thirteen atoms, chrome spheres a sigma wide,
// condensing as they cool; the bonds (pairs nearer than 1.35 sigma) light
// up between them as the cluster finds its icosahedron.

const C00_K: f32 = 0.55;

fn map_00(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 2.4, 2.0);
    let c = p - vec3<f32>(0.0, 0.3, 0.0);
    let b = length(c) - 3.0;
    if (b > res.x) { return res; }
    var d = 1e5;
    for (var i = 0; i < 13; i++) {
        let a = vec3<f32>(D(i * 3), D(i * 3 + 1), D(i * 3 + 2)) * C00_K;
        d = min(d, length(c - a) - 0.5 * C00_K * 0.85);
    }
    return un(res, U2(d, 7.0));
}

fn look_00() -> Look {
    let a = T * 0.15;
    var l = look_default(vec3<f32>(5.2 * sin(a), 1.4, 5.2 * cos(a)), vec3<f32>(0.0, 0.3, 0.0));
    l.fov = 0.9;
    l.top = vec3<f32>(0.018, 0.02, 0.03);
    l.bottom = vec3<f32>(0.003, 0.003, 0.004);
    return l;
}

fn c00_seg(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    let ba = b - a;
    let oa = ro - a;
    let d = dot(rd, ba);
    let bb = dot(ba, ba);
    let e = dot(rd, oa);
    let f = dot(ba, oa);
    let s = clamp((f - d * e) / max(bb - d * d, 1e-5), 0.0, 1.0);
    let t = max(d * s - e, 0.0);
    return vec2<f32>(length(oa + rd * t - ba * s), t);
}

fn vol_00(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let n = i32(D(40));
    let off = vec3<f32>(0.0, 0.3, 0.0);
    for (var k = 0; k < 48; k++) {
        if (k >= n) { break; }
        let a = vec3<f32>(D(48 + k * 6), D(49 + k * 6), D(50 + k * 6)) * C00_K + off;
        let b = vec3<f32>(D(51 + k * 6), D(52 + k * 6), D(53 + k * 6)) * C00_K + off;
        let s = c00_seg(ro, rd, a, b);
        if (s.y < tmax + 0.3) {
            c += vec3<f32>(0.5, 0.9, 2.2) * (exp(-s.x * s.x / 0.0004) * 0.7 + exp(-s.x * s.x / 0.006) * 0.12);
        }
    }
    // the warm haze of the gas while it is hot
    let hot = clamp(M1().y * 3.0, 0.0, 1.0);
    for (var i = 0; i < 13; i++) {
        let p = vec3<f32>(D(i * 3), D(i * 3 + 1), D(i * 3 + 2)) * C00_K + off;
        let s = c00_seg(ro, rd, p, p + vec3<f32>(0.0, 0.0001, 0.0));
        c += vec3<f32>(1.5, 0.5, 0.15) * hot * exp(-s.x * s.x / 0.05) * 0.25;
    }
    return vec4<f32>(c, 0.0);
}
