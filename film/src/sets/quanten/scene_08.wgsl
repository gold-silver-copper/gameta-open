// Scene 08 (verschraenkung): the Bell test of sim/s08.rs. A violet crystal
// floats inside a glass detector sphere; entangled pairs leave it back to
// back, sparks running apart, and flash where they meet the sphere, blue
// for +1, rose for -1. Behind, a graph of the correlation E against a - b,
// every bin a point with its error bar: it starts as noise and becomes
// quantum mechanics' -cos, bending past the red zigzag of the best local
// hidden-variable theory at 45, 135, 225 and 315 degrees.
// A column at the side is S with its error, rising through the red ring at
// 2 to the blue at 2 sqrt2; when S stands five sigma past 2, the red line
// shatters. gstate: camera at 0, [S, sigma, z, passed, pairs] at 8, bins
// (u32) at 16, sums of AB (i32) at 144, the picture at 512 (960 x 540).

const Z08_SRC: vec3<f32> = vec3<f32>(0.0, 3.0, 0.0);
const Z08_R: f32 = 3.0;
const Z08_GAUGE: vec3<f32> = vec3<f32>(0.0, 0.0, -6.8);

fn map_08(p: vec3<f32>) -> vec2<f32> {
    // the gauge's base, in the dark
    return U2(sd_cyl(p - Z08_GAUGE, 0.3, 0.05), 7.0);
}

fn look_08() -> Look {
    var l = z00_look(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = G(3);
    l.top = vec3<f32>(0.006, 0.006, 0.016);
    l.bottom = vec3<f32>(0.001, 0.001, 0.003);
    l.key_col = vec3<f32>(0.06, 0.06, 0.075);
    return l;
}

fn z08_px(x: i32, y: i32) -> vec3<f32> {
    let xx = clamp(x, 0, 959);
    let yy = clamp(y, 0, 539);
    let at = 512 + (yy * 960 + xx) * 3;
    return vec3<f32>(f32(bitcast<u32>(G(at))), f32(bitcast<u32>(G(at + 1))), f32(bitcast<u32>(G(at + 2)))) / 65536.0;
}
fn z08_pic(px: vec2<f32>) -> vec3<f32> {
    let q = px - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - vec2<f32>(i);
    return mix(mix(z08_px(i.x, i.y), z08_px(i.x + 1, i.y), f.x), mix(z08_px(i.x, i.y + 1), z08_px(i.x + 1, i.y + 1), f.x), f.y);
}

// The measured E at angle a (radians), over three bins, and its count.
fn z08_e(a: f32) -> vec2<f32> {
    let k = i32(round(fract(a / TAU) * 128.0));
    var s = 0.0;
    var n = 0.0;
    for (var j = -1; j <= 1; j++) {
        let b = (k + j + 128) % 128;
        n += f32(bitcast<u32>(G(16 + b)));
        s += f32(bitcast<i32>(bitcast<u32>(G(144 + b))));
    }
    return vec2<f32>(s / max(n, 1.0), n);
}

fn vol_08(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let l = look_08();
    // the pairs, as the GPU splatted them from this camera
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / max(dot(rd, fw), 1e-3);
    let px = vec2<f32>(uv.x * 540.0 + 480.0, -uv.y * 540.0 + 270.0);
    var q = z08_pic(px);
    let ip = vec2<i32>(floor(px));
    var halo = vec3<f32>(0.0);
    for (var j = 0; j < 6; j++) {
        let a = f32(j) * 1.047 + 0.3;
        let o = vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * 3.0));
        halo += z08_px(ip.x + o.x, ip.y + o.y);
    }
    q += halo * 0.07;
    c += q * 1.5 / (1.0 + 0.1 * q);
    let passed = G(11);
    let since = select(-1.0, T - passed, passed >= 0.0);
    // the crystal
    let dcr = z00_rp(ro, rd, Z08_SRC, tmax);
    c += vec3<f32>(0.9, 0.55, 1.6) * (0.003 / (dcr * dcr + 0.003) + z00_glow(dcr, 0.12) * 0.5);
    // the detector sphere: glass, a fine grid
    let oc = ro - Z08_SRC;
    let b = dot(oc, rd);
    let h = b * b - dot(oc, oc) + Z08_R * Z08_R;
    if (h > 0.0) {
        let sh = sqrt(h);
        for (var k = 0; k < 2; k++) {
            let t = select(-b - sh, -b + sh, k == 1);
            if (t < 0.0 || t > tmax) { continue; }
            let n = normalize(ro + rd * t - Z08_SRC);
            let fr = pow(1.0 - abs(dot(n, rd)), 3.0);
            let back = select(1.0, 0.5, k == 1);
            c += vec3<f32>(0.35, 0.3, 0.7) * fr * 0.25 * back;
            let lat = asin(clamp(n.y, -1.0, 1.0)) / 0.2618;
            let lon = atan2(n.z, n.x) / 0.2618;
            let g = abs(fract(vec2<f32>(lat, lon)) - 0.5);
            c += vec3<f32>(0.3, 0.3, 0.6) * smoothstep(0.46, 0.5, max(g.x, g.y)) * 0.06 * back;
        }
    }
    // the graph: E against a - b (0..2 pi left to right), a dark glass
    // pane far behind the sphere, facing the camera. Every bin a point with
    // its error bar; quantum mechanics' -cos dashed white; the best local
    // hidden-variable theory, the red zigzag -1 + 2|a - b|/pi, which
    // shatters when S passes five sigma
    let nb = normalize(vec3<f32>(l.eye.x, 0.0, l.eye.z));
    let pc = -nb * 7.5 + vec3<f32>(0.0, 3.0, 0.0);
    let tg = z00_plane(ro, rd, nb, dot(pc, nb));
    if (tg > 0.0 && tg < tmax) {
        let p = ro + rd * tg;
        let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), nb));
        let x = dot(p - pc, side);
        let y = p.y - pc.y;
        let hw = 9.0;
        let hy = 2.3;
        if (abs(x) < hw + 0.3 && abs(y) < hy + 0.5) {
            let u = clamp((x + hw) / (2.0 * hw), 0.0, 1.0);
            let a = u * TAU;
            // axes: E = 0, +-1, and the CHSH settings' columns at 45, 135, 225, 315
            c += vec3<f32>(0.2, 0.22, 0.32) * z00_glow(y, 0.008) * 0.5;
            c += vec3<f32>(0.15, 0.16, 0.25) * (z00_glow(abs(y) - hy, 0.006)) * 0.4;
            c += vec3<f32>(0.6, 0.5, 0.2) * z00_glow(abs(fract(u * 4.0) - 0.5), 0.0015) * 0.35;
            c += vec3<f32>(0.006, 0.006, 0.012);
            // -cos
            let yq = -hy * cos(a);
            c += vec3<f32>(0.85, 0.85, 0.95) * z00_glow(y - yq, 0.012) * 0.45 * step(0.45, fract(u * 60.0));
            // the zigzag
            let aa = abs(a - PI);
            var yl = hy * (1.0 - 2.0 * aa / PI);
            var lit = 1.0;
            if (since >= 0.0) {
                let seg = floor(u * 36.0);
                let hr = hash(vec3<f32>(seg, 3.0, 7.0));
                yl += since * (hr - 0.5) * 2.5 - since * since * 0.6;
                lit = exp(-since * 0.8) * step(fract(u * 36.0), 0.8) * (1.0 + 4.0 * exp(-since * 6.0));
            }
            c += vec3<f32>(1.6, 0.18, 0.1) * z00_glow(y - yl, 0.018) * 0.9 * lit;
            // the data: the nearest bin's point and error bar
            let kf = u * 128.0;
            let k = i32(round(kf)) % 128;
            let n = f32(bitcast<u32>(G(16 + k)));
            if (n > 0.0) {
                let e = f32(bitcast<i32>(G(144 + k))) / n;
                let xk = (f32(k) / 128.0) * 2.0 * hw - hw;
                let yk = hy * e;
                let err = hy * sqrt(max(1.0 - e * e, 0.0) / n);
                let dx = x - xk;
                let dp = length(vec2<f32>(dx, y - yk));
                let conf = smoothstep(0.0, 8.0, n);
                c += vec3<f32>(0.5, 0.8, 1.7) * (z00_glow(dp, 0.045) * 1.6 + z00_glow(dp, 0.14) * 0.15) * (0.35 + 0.65 * conf);
                let bar = z00_glow(dx, 0.008) * step(abs(y - yk), err);
                c += vec3<f32>(0.4, 0.6, 1.2) * bar * 0.5;
            }
        }
    }
    // the gauge: S, with its error, against 2 (red) and 2 sqrt2 (blue)
    let s = G(8);
    let sig = G(9);
    let k = 1.6;
    let gs = z00_seg(ro, rd, Z08_GAUGE, Z08_GAUGE + vec3<f32>(0.0, s * k + 0.001, 0.0));
    if (gs.y < tmax) {
        c += vec3<f32>(0.6, 0.85, 1.6) * (z00_glow(gs.x, 0.05) * 1.2 + 0.0008 / (gs.x * gs.x + 0.001));
    }
    let ge = z00_seg(ro, rd, Z08_GAUGE + vec3<f32>(0.0, max(s - sig, 0.0) * k, 0.0), Z08_GAUGE + vec3<f32>(0.0, (s + sig) * k, 0.0));
    if (ge.y < tmax && s > 0.0) {
        c += vec3<f32>(0.5, 0.7, 1.2) * z00_glow(ge.x, 0.16) * 0.4;
    }
    for (var m = 0; m < 2; m++) {
        let hh = select(2.0, 2.828427, m == 1) * k;
        let tr = z00_plane(ro, rd, vec3<f32>(0.0, 1.0, 0.0), hh);
        if (tr > 0.0 && tr < tmax + 0.05) {
            let p = ro + rd * tr;
            var col = select(vec3<f32>(1.8, 0.2, 0.1), vec3<f32>(0.3, 0.7, 1.8), m == 1);
            if (m == 0 && since >= 0.0) { col *= 1.0 + 4.0 * exp(-since * 4.0); }
            c += col * z00_glow(length(p.xz - Z08_GAUGE.xz) - 0.35, 0.02) * 1.2;
        }
    }
    // the moment: a shell of red light leaving the sphere
    if (since >= 0.0 && since < 4.0) {
        let tc = max(dot(Z08_SRC - ro, rd), 0.0);
        let dc = length(ro + rd * tc - Z08_SRC);
        c += vec3<f32>(1.5, 0.3, 0.2) * z00_glow(dc - Z08_R - since * 4.0, 0.06 + since * 0.12) * exp(-since * 1.2) * 0.5;
    }
    return vec4<f32>(c, 0.0);
}
