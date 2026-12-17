// Scene 10 (chaos): the Lorenz attractor drawn by 131072 trajectories
// integrated on the GPU (sim/s10.rs), splatted with fading trails into a
// 960x540 picture (gstate from 256) from the camera at gstate 0; then two
// twins that start 1e-9 apart (their trails from D(16)), together for a long
// while, then flung to different wings; then Rossler's band. All of it in
// vol_10; the set itself is empty.

fn map_10(p: vec3<f32>) -> vec2<f32> {
    return U2(100.0, -1.0);
}

fn look_10() -> Look {
    var l = look_default(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = max(G(3), 0.3);
    return l;
}

fn c10_px(x: i32, y: i32) -> vec3<f32> {
    let at = 256 + (clamp(y, 0, 539) * 960 + clamp(x, 0, 959)) * 3;
    return vec3<f32>(f32(bitcast<u32>(G(at))), f32(bitcast<u32>(G(at + 1))), f32(bitcast<u32>(G(at + 2)))) / 65536.0;
}

// The picture's point under the screen point uv, bilinear.
fn c10_cloud(uv: vec2<f32>) -> vec3<f32> {
    let pp = vec2<f32>(uv.x * 540.0 + 480.0, -uv.y * 540.0 + 270.0) - 0.5;
    let i = vec2<i32>(floor(pp));
    let f = pp - floor(pp);
    let a = mix(c10_px(i.x, i.y), c10_px(i.x + 1, i.y), f.x);
    let b = mix(c10_px(i.x, i.y + 1), c10_px(i.x + 1, i.y + 1), f.x);
    return mix(a, b, f.y);
}

fn c10_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-12), 0.0, 1.0);
    return length(pa - ba * h);
}

// A trail of D's points [x, y, z] from `base`, newest first, glowing in `col`.
fn c10_trail(uv: vec2<f32>, base: i32, col: vec3<f32>, l: Look, px: f32) -> vec3<f32> {
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    var prev = vec2<f32>(0.0);
    var dmin = 1e3;
    var age = 1.0;
    let count = i32(D(5));
    for (var i = 0; i < 120; i++) {
        if (i >= count) { break; }
        let w = vec3<f32>(D(base + i * 3), D(base + i * 3 + 1), D(base + i * 3 + 2)) - l.eye;
        let z = max(dot(w, fw), 0.1);
        let s = vec2<f32>(dot(w, rt), dot(w, up)) * f / z;
        if (i > 0) {
            let d = c10_seg(uv, prev, s) + f32(i) * px * 0.012;
            if (d < dmin) { dmin = d; age = f32(i) / 120.0; }
        }
        prev = s;
    }
    let fade = 1.0 - age;
    let core = clamp(1.0 - dmin / (px * 1.4), 0.0, 1.0);
    return col * (core * 1.6 + 0.0000025 / (dmin * dmin + 0.0000025) * 0.8) * fade * fade;
}

fn vol_10(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_10();
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let cs = max(dot(rd, fw), 1e-3);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / cs;
    let px = 1.0 / u.res.y;
    // night, a breath of blue at the centre
    var c = vec3<f32>(0.003, 0.004, 0.009) + vec3<f32>(0.012, 0.018, 0.035) * max(1.0 - length(uv) * 1.3, 0.0);
    let cl = c10_cloud(uv);
    c += vec3<f32>(1.0) - exp(-cl * 1.6);
    let twins = D(1);
    if (twins > 0.0) {
        let a = c10_trail(uv, 16, vec3<f32>(1.0, 0.72, 0.32), l, px);
        let b = c10_trail(uv, 16 + 360, vec3<f32>(0.4, 0.75, 1.0), l, px);
        c = c * (1.0 - 0.5 * twins) + (a + b) * twins;
        // the heads, and a hairline between them while they part
        let ha = vec3<f32>(D(16), D(17), D(18)) - l.eye;
        let hb = vec3<f32>(D(376), D(377), D(378)) - l.eye;
        let sa = vec2<f32>(dot(ha, rt), dot(ha, up)) * f / max(dot(ha, fw), 0.1);
        let sb = vec2<f32>(dot(hb, rt), dot(hb, up)) * f / max(dot(hb, fw), 0.1);
        let ra = length(uv - sa);
        let rb = length(uv - sb);
        c += (vec3<f32>(1.0, 0.85, 0.6) * 0.00004 / (ra * ra + 0.00004) + vec3<f32>(0.6, 0.85, 1.0) * 0.00004 / (rb * rb + 0.00004)) * twins;
        let line = c10_seg(uv, sa, sb);
        let sep = D(4);
        c += vec3<f32>(0.8, 0.85, 0.9) * clamp(1.0 - line / px, 0.0, 1.0) * 0.35 * twins * smoothstep(0.002, 0.05, sep);
    }
    return vec4<f32>(c, 1.0);
}
