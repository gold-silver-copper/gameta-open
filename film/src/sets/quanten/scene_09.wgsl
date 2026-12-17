// Scene 09 (qubit): 262,144 qubits on one glass Bloch sphere (sim/s09.rs):
// each a point, coloured by its own detuning (red slow, violet fast). They
// start as one blaze at |0> (the north pole), tip onto the equator, fan out
// into a rainbow ring until their mean (the gold arrow, the signal) is gone;
// the pi pulse flips the fan and the colours run back together into one
// point: the echo, a flash; then home to the pole, and measured. Behind, an
// oscilloscope draws the signal |M_xy| as it was: the free decay, then the
// echo. gstate: camera at 0, M at 8, the trace at 16, the picture at 512
// (960 x 540, 3 u32 a pixel). Bloch (x, y, z) -> world (x, z, -y).

const Z09_C: vec3<f32> = vec3<f32>(0.0, 2.7, 0.0);
const Z09_R: f32 = 2.4;

fn map_09(p: vec3<f32>) -> vec2<f32> {
    // a dark mirror far below; the sphere is light and glass, drawn in vol
    // the sphere's stand: a slim chrome ring under its south pole, in the dark
    return U2(sd_torus(p - vec3<f32>(0.0, 0.0, 0.0), 0.45, 0.025), 7.0);
}

fn look_09() -> Look {
    var l = z00_look(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = G(3);
    l.top = vec3<f32>(0.006, 0.008, 0.02);
    l.bottom = vec3<f32>(0.001, 0.001, 0.003);
    l.key_col = vec3<f32>(0.06, 0.065, 0.08);
    return l;
}

fn z09_px(x: i32, y: i32) -> vec3<f32> {
    let xx = clamp(x, 0, 959);
    let yy = clamp(y, 0, 539);
    let at = 512 + (yy * 960 + xx) * 3;
    return vec3<f32>(f32(bitcast<u32>(G(at))), f32(bitcast<u32>(G(at + 1))), f32(bitcast<u32>(G(at + 2)))) / 65536.0;
}
fn z09_pic(px: vec2<f32>) -> vec3<f32> {
    let q = px - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - vec2<f32>(i);
    return mix(mix(z09_px(i.x, i.y), z09_px(i.x + 1, i.y), f.x), mix(z09_px(i.x, i.y + 1), z09_px(i.x + 1, i.y + 1), f.x), f.y);
}

fn z09_w(b: vec3<f32>) -> vec3<f32> { return Z09_C + vec3<f32>(b.x, b.z, -b.y) * Z09_R; }

fn vol_09(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let ev = M().w;
    let l = look_09();
    // the qubits, as the GPU splatted them from this camera
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / max(dot(rd, fw), 1e-3);
    let px = vec2<f32>(uv.x * 540.0 + 480.0, -uv.y * 540.0 + 270.0);
    var q = z09_pic(px);
    let ip = vec2<i32>(floor(px));
    var halo = vec3<f32>(0.0);
    for (var j = 0; j < 4; j++) {
        let a = f32(j) * 1.5708 + 0.785;
        halo += z09_pic(px + vec2<f32>(cos(a), sin(a)) * 1.8);
    }
    q += halo * 0.12;
    _ = ip;
    c += q * 1.4 / (1.0 + 0.12 * q);
    // the glass sphere: a fresnel rim, the equator, a meridian, the poles
    let oc = ro - Z09_C;
    let b = dot(oc, rd);
    let h = b * b - dot(oc, oc) + Z09_R * Z09_R;
    if (h > 0.0) {
        let sh = sqrt(h);
        let t0 = -b - sh;
        let t1 = -b + sh;
        for (var k = 0; k < 2; k++) {
            let t = select(t0, t1, k == 1);
            if (t < 0.0 || t > tmax) { continue; }
            let p = ro + rd * t;
            let n = normalize(p - Z09_C);
            let fr = pow(1.0 - abs(dot(n, rd)), 3.0);
            let back = select(1.0, 0.45, k == 1);
            c += vec3<f32>(0.3, 0.45, 0.8) * fr * 0.35 * back;
            c += studio(reflect(rd, n), l) * fr * 0.6 * back;
            // the equator and the x-z meridian
            let lat = asin(clamp(n.y, -1.0, 1.0));
            c += vec3<f32>(0.4, 0.55, 0.9) * z00_glow(lat, 0.006) * 0.5 * back;
            c += vec3<f32>(0.3, 0.4, 0.7) * z00_glow(n.z, 0.005) * 0.25 * back;
            c += vec3<f32>(0.3, 0.4, 0.7) * z00_glow(n.x, 0.005) * 0.12 * back;
        }
    }
    // the axes: z through the poles, x and y faint
    let az = z00_seg(ro, rd, Z09_C - vec3<f32>(0.0, Z09_R * 1.15, 0.0), Z09_C + vec3<f32>(0.0, Z09_R * 1.15, 0.0));
    if (az.y < tmax) { c += vec3<f32>(0.5, 0.6, 0.9) * z00_glow(az.x, 0.006) * 0.4; }
    let ax = z00_seg(ro, rd, Z09_C - vec3<f32>(Z09_R, 0.0, 0.0), Z09_C + vec3<f32>(Z09_R, 0.0, 0.0));
    if (ax.y < tmax) { c += vec3<f32>(0.5, 0.6, 0.9) * z00_glow(ax.x, 0.004) * 0.2; }
    let ay = z00_seg(ro, rd, Z09_C - vec3<f32>(0.0, 0.0, Z09_R), Z09_C + vec3<f32>(0.0, 0.0, Z09_R));
    if (ay.y < tmax) { c += vec3<f32>(0.5, 0.6, 0.9) * z00_glow(ay.x, 0.004) * 0.2; }
    // |0> and |1>
    let d0 = z00_rp(ro, rd, Z09_C + vec3<f32>(0.0, Z09_R * 1.15, 0.0), tmax);
    let d1 = z00_rp(ro, rd, Z09_C - vec3<f32>(0.0, Z09_R * 1.15, 0.0), tmax);
    c += vec3<f32>(0.6, 0.8, 1.4) * 0.0004 / (d0 * d0 + 0.0008);
    c += vec3<f32>(1.4, 0.6, 0.3) * 0.0004 / (d1 * d1 + 0.0008);
    // measured: the qubits found at each pole, a blaze as large as their share
    if (M1().z > 2.5) {
        let up = 0.5 * (1.0 + G(10));
        let e0 = z00_rp(ro, rd, Z09_C + vec3<f32>(0.0, Z09_R, 0.0), tmax);
        let e1 = z00_rp(ro, rd, Z09_C - vec3<f32>(0.0, Z09_R, 0.0), tmax);
        c += vec3<f32>(0.8, 0.95, 1.5) * 0.02 * up / (e0 * e0 + 0.006);
        c += vec3<f32>(1.5, 0.7, 0.4) * 0.02 * (1.0 - up) / (e1 * e1 + 0.006);
    }
    // the mean Bloch vector: a gold arrow, as long as the qubits agree
    let m = vec3<f32>(G(8), G(9), G(10));
    let tip = z09_w(m);
    let sa = z00_seg(ro, rd, Z09_C, tip);
    if (sa.y < tmax) {
        c += vec3<f32>(1.5, 1.05, 0.5) * (z00_glow(sa.x, 0.018) * 1.4 + 0.0002 / (sa.x * sa.x + 0.0004)) * (0.4 + 0.6 * G(11));
    }
    let dt = z00_rp(ro, rd, tip, tmax);
    c += vec3<f32>(1.6, 1.2, 0.6) * 0.002 / (dt * dt + 0.002) * G(11);
    // the echo's flash: a shell of light leaving the sphere
    let since = T - (0.86 * LEN - 0.2);
    if (since > 0.0 && since < 3.0) {
        let tc = max(dot(Z09_C - ro, rd), 0.0);
        let dc = length(ro + rd * tc - Z09_C);
        let rr = Z09_R + since * 4.0;
        c += vec3<f32>(1.0, 0.95, 1.2) * z00_glow(dc - rr, 0.04 + since * 0.1) * exp(-since * 1.6) * 0.3;
        // and the point itself blazes
        let dp = z00_rp(ro, rd, tip, tmax);
        c += vec3<f32>(1.0, 0.95, 0.9) * 0.01 / (dp * dp + 0.01) * exp(-since * 2.0) * 2.0;
    }
    // the oscilloscope: |M_xy| over the shot, on a dark glass pane behind
    let n = normalize(vec3<f32>(l.eye.x, 0.0, l.eye.z));
    let pc = -n * 8.5 + vec3<f32>(0.0, 2.7, 0.0);
    let tp = z00_plane(ro, rd, n, dot(pc, n));
    if (tp > 0.0 && tp < tmax) {
        let p = ro + rd * tp;
        let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), n));
        let x = dot(p - pc, side);
        let y = p.y - pc.y;
        if (abs(x) < 7.0 && abs(y) < 1.4) {
            let u = (x + 7.0) / 14.0;
            let s = clamp(u * 256.0, 0.0, 255.0);
            let now = T / LEN * 256.0;
            if (s <= now) {
                let i = i32(s);
                let a0 = G(16 + i);
                let a1 = G(16 + min(i + 1, i32(now)));
                let v = mix(a0, a1, fract(s));
                let yy = -1.2 + v * 2.4;
                c += vec3<f32>(0.4, 1.4, 0.7) * (z00_glow(y - yy, 0.02) * 1.2 + z00_glow(y - yy, 0.12) * 0.15);
            }
            // the grid
            let g = abs(fract(vec2<f32>(x, y) / 0.5) - 0.5);
            c += vec3<f32>(0.05, 0.12, 0.08) * smoothstep(0.47, 0.5, max(g.x, g.y)) * 0.6;
            c += vec3<f32>(0.004, 0.01, 0.008);
            // the playhead
            c += vec3<f32>(0.3, 0.9, 0.5) * z00_glow(u - T / LEN, 0.002) * 0.4;
        }
    }
    return vec4<f32>(c, 0.0);
}
