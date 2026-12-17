// Scene 02 (fourier): a machine's outline as a sum of circles (sim/s02.rs).
// The GPU splats the chain of circles (each turning k times a loop, largest
// first), the pen's trace of the partial sum and the drawing's ghost into a
// picture from the camera; here they are coloured, over the complex plane,
// with the spectrum below: one bar a frequency, lit once its term is in.
// gstate: camera 0..8, picture from 1024 (three u32 a pixel, 1/4096).
// data: |c_k| / max at k + 150, each k's rank at 301 + k + 150.

const M02_BX: f32 = 1.05;
const M02_BW: f32 = 3.3;
const M02_BY: f32 = -2.1;
const M02_BH: f32 = 0.5;

fn map_02(p: vec3<f32>) -> vec2<f32> {
    return U2(p.z + 0.04, 2.0);
}

fn look_02() -> Look {
    var l = look_default(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = max(G(3), 0.5);
    l.top = vec3<f32>(0.012, 0.014, 0.022);
    l.bottom = vec3<f32>(0.002, 0.002, 0.004);
    l.key = normalize(vec3<f32>(-0.4, 0.7, 0.6));
    l.key_col = vec3<f32>(0.04);
    return l;
}

fn m02_px(x: i32, y: i32) -> vec3<f32> {
    let xx = clamp(x, 0, 1279);
    let yy = clamp(y, 0, 719);
    let at = 1024 + (yy * 1280 + xx) * 3;
    return vec3<f32>(f32(bitcast<u32>(G(at))), f32(bitcast<u32>(G(at + 1))), f32(bitcast<u32>(G(at + 2)))) / 4096.0;
}

fn m02_ink(d: f32, px: f32, w: f32) -> f32 {
    return 1.0 - smoothstep(w * 0.5 * px, (w * 0.5 + 1.0) * px, d);
}

fn vol_02(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (rd.z > -1e-4) { return vec4<f32>(0.0); }
    let t = -ro.z / rd.z;
    if (t < 0.0 || t > tmax + 0.1) { return vec4<f32>(0.0); }
    let l = look_02();
    let p = (ro + rd * t).xy;
    let px = t * tan(l.fov * 0.5) * 2.0 / u.res.y;
    let steel = vec3<f32>(0.45, 0.6, 0.95);
    let gold = vec3<f32>(1.0, 0.72, 0.36);
    var c = vec3<f32>(0.0);

    // the complex plane: its axes and a faint grid
    let g = abs(fract(p / 0.5 + 0.5) - 0.5) * 0.5;
    c += vec3<f32>(0.3, 0.4, 0.6) * m02_ink(min(g.x, g.y), px, 1.0) * 0.06;
    c += vec3<f32>(0.4, 0.5, 0.7) * m02_ink(min(abs(p.x), abs(p.y)), px, 1.0) * 0.14;

    // the GPU's picture, bilinear
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / max(dot(rd, fw), 1e-3);
    let ip = vec2<f32>(uv.x * 720.0 + 640.0, -uv.y * 720.0 + 360.0) - 0.5;
    let i0 = vec2<i32>(floor(ip));
    let fr = ip - floor(ip);
    let s = mix(mix(m02_px(i0.x, i0.y), m02_px(i0.x + 1, i0.y), fr.x), mix(m02_px(i0.x, i0.y + 1), m02_px(i0.x + 1, i0.y + 1), fr.x), fr.y);
    let pres = 1.0;
    c += steel * min(s.x * pres, 3.0) * 0.8;
    c += gold * min(s.y * pres, 4.0) * 1.1 + vec3<f32>(1.0, 0.9, 0.75) * max(s.y * pres - 1.2, 0.0) * 0.3;
    c += vec3<f32>(0.5, 0.55, 0.7) * min(s.z * pres, 2.0) * 0.24;
    // a soft halo round the trace
    var halo = 0.0;
    for (var j = 0; j < 6; j++) {
        let a = f32(j) * 1.0472 + 0.4;
        let o = vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * 3.0));
        halo += m02_px(i0.x + o.x, i0.y + o.y).y;
    }
    c += gold * min(halo, 8.0) * 0.05;

    // the pen
    let pen = vec2<f32>(G(11), G(12));
    let dp = length(p - pen) / px;
    c += vec3<f32>(1.0, 0.92, 0.75) * (exp(-dp * dp / 6.0) * 2.0 + exp(-dp * dp / 80.0) * 0.25 * (1.0 + 2.0 * M().w));

    // the spectrum: k = -100..100, log height (three decades), lit once in
    let bq = (p - vec2<f32>(M02_BX - 0.5 * M02_BW, M02_BY)) / vec2<f32>(M02_BW, M02_BH);
    if (bq.x >= 0.0 && bq.x < 1.0 && bq.y > -0.08 && bq.y < 1.05) {
        let fk = bq.x * 201.0;
        let k = i32(floor(fk));
        let i = k - 100 + 150;
        let mag = D(i);
        let rank = D(301 + i);
        let n = M().z;
        let h = clamp(1.0 + log(max(mag, 1e-6)) / (3.0 * 2.302585), 0.0, 1.0);
        let inbar = step(abs(fract(fk) - 0.5), 0.32) * step(0.0, bq.y) * step(bq.y, h);
        let on = select(0.0, 1.0, rank >= 0.0 && rank < n);
        let newest = select(0.0, 1.0, rank >= 0.0 && rank > n - 1.5 && rank < n);
        var col = mix(vec3<f32>(0.16, 0.2, 0.3) * 0.6, gold * 0.9, on);
        col += vec3<f32>(1.0, 0.95, 0.85) * newest * (0.6 + 2.0 * M().w);
        c += col * inbar;
        // the base line, and k = 0 marked
        c += vec3<f32>(0.4, 0.5, 0.7) * m02_ink(abs(p.y - M02_BY + 0.012), px, 1.0) * 0.35;
        if (k == 100 && bq.y < 0.0) { c += vec3<f32>(0.6, 0.7, 0.9) * 0.4; }
    }
    return vec4<f32>(c, 0.0);
}
