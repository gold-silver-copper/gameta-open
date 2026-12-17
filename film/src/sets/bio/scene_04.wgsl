// Scene 04 (herz): the heart (s04.rs). Its front wall is the FitzHugh-Nagumo
// sheet seen face on (grid cell (i, j) at x = (i + 0.5) / 24 - 1, y = 1 -
// (j + 0.5) / 24, times 1.3 in the world): the excitation u glows white-hot
// where the wave front is, and the recovery v (the calcium, the force)
// pulls the wall in. The fibrous ring and AV node show as a dark seam.
// Beside it, the ECG the medium's dipole writes.

fn b04_at(o: i32, p: vec2<f32>) -> f32 {
    let g = p / 1.3;
    let f = vec2<f32>((g.x + 1.0) * 24.0 - 0.5, (1.0 - g.y) * 24.0 - 0.5);
    let i = vec2<i32>(floor(f));
    let w = fract(f);
    let a = D(o + clamp(i.y, 0, 47) * 48 + clamp(i.x, 0, 47));
    let b = D(o + clamp(i.y, 0, 47) * 48 + clamp(i.x + 1, 0, 47));
    let c = D(o + clamp(i.y + 1, 0, 47) * 48 + clamp(i.x, 0, 47));
    let d = D(o + clamp(i.y + 1, 0, 47) * 48 + clamp(i.x + 1, 0, 47));
    return mix(mix(a, b, w.x), mix(c, d, w.x), w.y);
}

fn b04_shape(p: vec3<f32>) -> f32 {
    // ventricles: a rounded cone to the apex; atria: two lobes on top
    let v = length(p * vec3<f32>(1.0 / 0.95, 1.0 / 0.95, 1.0 / 0.7) - vec3<f32>(0.0, -0.15, 0.0)) * 0.7 - 0.7;
    let apex = sd_capsule(p, vec3<f32>(0.0, -0.3, 0.0), vec3<f32>(0.05, -1.1, 0.0), 0.28);
    var d = smin(v, apex, 0.45);
    let atr = min(length(p - vec3<f32>(0.5, 0.62, -0.05)) - 0.46, length(p - vec3<f32>(-0.48, 0.6, -0.05)) - 0.46);
    d = smin(d, atr, 0.18);
    // the great vessels
    let ao = sd_capsule(p, vec3<f32>(-0.1, 0.6, 0.0), vec3<f32>(-0.2, 1.45, -0.1), 0.17);
    let pu = sd_capsule(p, vec3<f32>(0.15, 0.55, 0.15), vec3<f32>(0.4, 1.3, 0.2), 0.14);
    return smin(d, min(ao, pu), 0.1);
}

fn map_04(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 1.7, 6.0);
    let b = length(p - vec3<f32>(0.0, 0.1, 0.0)) - 1.9;
    if (b > res.x) { return res; }
    // contraction: the wall pulls in by the local force, the whole
    // ventricle squeezes towards its centre
    let force = b04_at(2304, p.xy);
    let squeeze = M1().y;
    let q = p * (1.0 + 0.35 * clamp(squeeze * 3.0, 0.0, 0.25));
    var d = b04_shape(q) / (1.0 + 0.09) + 0.12 * clamp(force * 1.5, 0.0, 1.0);
    d = max(d, b - 0.1);
    return un(res, U2(d * 0.8, 3.0));
}

fn look_04() -> Look {
    let a = 0.25 * sin(T * 0.15);
    var l = look_default(vec3<f32>(4.3 * sin(a) + 0.9, 0.5, 4.3 * cos(a)), vec3<f32>(0.75, 0.0, 0.0));
    l.top = vec3<f32>(0.06, 0.03, 0.035);
    l.bottom = vec3<f32>(0.0, 0.0, 0.0);
    l.key = normalize(vec3<f32>(-0.4, 0.8, 0.6));
    l.key_col = vec3<f32>(1.0, 0.9, 0.85);
    return l;
}

fn vol_04(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    // the excitation on the heart's surface where the ray met it
    let p = ro + rd * tmax;
    if (tmax < 50.0 && length(p - vec3<f32>(0.0, 0.1, 0.0)) < 1.95 && p.y > -1.6) {
        let u = b04_at(0, p.xy);
        let kind = D(4608 + clamp(i32((1.0 - p.y / 1.3) * 24.0), 0, 47) * 48 + clamp(i32((p.x / 1.3 + 1.0) * 24.0), 0, 47));
        let front = smoothstep(0.15, 0.9, u);
        c += vec3<f32>(2.2, 1.1, 0.4) * front * front * select(0.6, 1.0, p.z > 0.0);
        if (abs(kind - 2.0) < 0.5) { c += vec3<f32>(0.25, 0.25, 0.3) * 0.4; }
        if (abs(kind - 3.0) < 0.5) { c += vec3<f32>(0.2, 0.6, 1.0) * 0.5; }
    }
    // the ECG trace on a panel to the right (plane z = 0)
    let tz = b00_tz(ro, rd, 0.0);
    if (tz > 0.0 && tz < tmax) {
        let q = (ro + rd * tz).xy;
        let x0 = 1.7;
        let x1 = 3.6;
        if (q.x > x0 && q.x < x1 && abs(q.y) < 0.9) {
            let s = (q.x - x0) / (x1 - x0) * 255.0;
            let i = i32(floor(s));
            let y = mix(D(6912 + i), D(6912 + min(i + 1, 255)), fract(s)) * 0.6;
            let line = exp(-pow((q.y - y) / 0.02, 2.0));
            let grid = select(0.0, 0.05, fract(q.x * 5.0) < 0.04 || fract(q.y * 5.0) < 0.04);
            let head = smoothstep(x1 - 0.15, x1, q.x);
            c += vec3<f32>(0.3, 1.6, 0.6) * line * (0.6 + 1.2 * head) + vec3<f32>(0.1, 0.4, 0.2) * grid;
        }
    }
    return vec4<f32>(c, 0.0);
}
