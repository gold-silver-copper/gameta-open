// Scene 03 (neuron): the Hodgkin-Huxley axon (s03.rs). The axon lies along
// x (compartment i at x = -6.4 + 0.05 i + 0.025), its membrane dark,
// studded with channels: sodium ones glow orange while their gates are
// open (m^3 h), potassium ones blue (n^4). A halo round the axon is the
// voltage. Above it the same voltage drawn as a curve: the spike as it
// travels, its overshoot to +40 mV and the undershoot after.

fn b03_v(x: f32) -> f32 {
    let i = clamp(i32((x + 6.4) / 0.05), 0, 255);
    return D(i);
}

fn map_03(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 1.1, 6.0);
    // the soma at the left end, the axon hillock and the axon
    let soma = sd_sphere(p - vec3<f32>(-7.2, 0.0, 0.0), 0.9);
    let ax = sd_capsule(p, vec3<f32>(-7.0, 0.0, 0.0), vec3<f32>(6.6, 0.0, 0.0), 0.3);
    let body = smin(soma, ax, 0.4);
    if (body - 0.1 > res.x) { return res; }
    if (body > 0.12 || abs(p.x) > 6.5) { return un(res, U2(body - 0.06, 2.0)); }
    res = un(res, U2(body, 2.0));
    // the channels: rings of eight every 0.2, alternately Na and K
    {
        let k = floor(p.x / 0.2);
        let qx = p.x - (k + 0.5) * 0.2;
        let s = sector(p.yz, 8.0);
        let d = sd_sphere(vec3<f32>(qx, s.x - 0.31, s.y), 0.04);
        let comp = clamp(i32(((k + 0.5) * 0.2 + 6.4) / 0.05), 0, 255);
        let na = (i32(k) & 1) == 0;
        var m = 0.0;
        if (na) {
            let g = D(256 + comp);
            m = select(0.0, 8.0, g * g * g * D(512 + comp) > 0.05);
        } else {
            let n = D(768 + comp);
            m = select(0.0, 9.0, n * n * n * n > 0.12);
        }
        res = un(res, U2(d, m));
    }
    return res;
}

fn look_03() -> Look {
    let x = mix(-3.0, 3.0, smoothstep(0.0, 20.0, T));
    var l = look_default(vec3<f32>(x - 1.5, 2.2, 7.2), vec3<f32>(x * 0.6, 0.7, 0.0));
    l.top = vec3<f32>(0.03, 0.04, 0.06);
    l.bottom = vec3<f32>(0.0, 0.0, 0.0);
    l.key = normalize(vec3<f32>(0.3, 0.9, 0.5));
    l.fov = 1.1;
    return l;
}

fn vol_03(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    // the voltage halo round the axon
    let h = b00_seg(ro, rd, vec3<f32>(-6.4, 0.0, 0.0), vec3<f32>(6.4, 0.0, 0.0));
    if (h.y < tmax + 0.4) {
        let x = mix(-6.4, 6.4, h.z);
        let v = clamp((b03_v(x) + 65.0) / 105.0, -0.2, 1.0);
        let hot = vec3<f32>(1.6, 0.7, 0.2) * max(v, 0.0) + vec3<f32>(0.2, 0.35, 1.0) * max(-v, 0.0) * 3.0;
        c += hot * 0.05 / (pow(max(h.x - 0.2, 0.0), 2.0) + 0.05);
    }
    // the voltage profile, drawn on the plane z = 0 above the axon
    let tz = b00_tz(ro, rd, 0.0);
    if (tz > 0.0 && tz < tmax) {
        let q = ro + rd * tz;
        if (abs(q.x) < 6.4 && q.y > 0.6 && q.y < 3.2) {
            let v = b03_v(q.x);
            let y = 1.2 + (v + 65.0) / 115.0 * 1.8;
            let w = 0.018;
            let line = exp(-pow((q.y - y) / w, 2.0));
            let fill = select(0.0, 0.08, q.y < y && q.y > 1.2);
            let base = exp(-pow((q.y - 1.2) / 0.006, 2.0)) * 0.25 + exp(-pow((q.y - (1.2 + 115.0 / 115.0 * 1.8 * 0.0 + 65.0 / 115.0 * 1.8)) / 0.005, 2.0)) * 0.12;
            let col = mix(vec3<f32>(0.3, 0.7, 1.3), vec3<f32>(1.8, 0.9, 0.3), clamp((v + 65.0) / 100.0, 0.0, 1.0));
            c += col * (line + fill) + vec3<f32>(0.5) * base;
        }
    }
    return vec4<f32>(c, 0.0);
}
