// Scene 01 (zelle): a eukaryotic cell cut open (s01.rs). Membrane, the
// nucleus with its pores, the rough ER's sheets round it, mitochondria
// riding the tracks. Microtubules are blue lines from the centrosome; the
// vesicles the motors carry glow: orange secretory ones running out, green
// endosomes running in, dimmer when they have let go and diffuse.

fn b01_cut(d: f32, p: vec3<f32>) -> f32 {
    // the cutaway: everything in front of the plane z = 0.25 is removed
    return max(d, p.z - 0.25 + 0.3 * p.y * 0.0);
}

fn map_01(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 2.3, 6.0);
    let outer = length(p) - 2.05;
    if (outer > res.x) { return res; }
    // the membrane, cut open
    let mem = b01_cut(abs(length(p) - 2.0) - 0.03, p);
    res = un(res, U2(mem, 4.0));
    // the nucleus with pores
    let nr = length(p);
    var nuc = nr - 0.72;
    let pore = sd_sphere(vec3<f32>(fract(atan2(p.z, p.x) * 3.0) - 0.5, fract(p.y * 3.0) - 0.5, 0.0) * 0.33, 0.03);
    nuc = max(nuc, -max(pore, abs(nr - 0.72) - 0.02));
    res = un(res, U2(nuc, 5.0));
    // the endoplasmic reticulum: folded sheets round the nucleus
    if (nr < 1.45) {
        let wav = 0.04 * sin(atan2(p.z, p.x) * 9.0 + p.y * 6.0);
        var er = 1e5;
        for (var k = 0; k < 3; k++) {
            er = min(er, abs(nr - 0.92 - f32(k) * 0.16 + wav) - 0.018);
        }
        er = max(er, abs(p.y + 0.15 * sin(atan2(p.z, p.x) * 2.0)) - 0.45);
        res = un(res, U2(b01_cut(er, p), 12.0));
    }
    // mitochondria
    var mi = 1e5;
    for (var j = 0; j < 10; j++) {
        let a = vec3<f32>(D(900 + j * 8), D(901 + j * 8), D(902 + j * 8));
        let b = vec3<f32>(D(903 + j * 8), D(904 + j * 8), D(905 + j * 8));
        mi = min(mi, sd_capsule(p, a, b, 0.11));
    }
    res = un(res, U2(mi, 3.0));
    // the centrosome
    res = un(res, U2(sd_sphere(p - vec3<f32>(D(0), D(1), D(2)), 0.07), 1.0));
    return res;
}

fn look_01() -> Look {
    let a = 0.35 * sin(T * 0.12);
    let dist = 5.6 - smoothstep(0.0, 18.0, T) * 1.2;
    var l = look_default(vec3<f32>(dist * sin(a) + 0.6, 1.6, dist * cos(a)), vec3<f32>(0.2, 0.0, 0.0));
    l.top = vec3<f32>(0.05, 0.07, 0.1);
    l.bottom = vec3<f32>(0.0, 0.0, 0.01);
    l.key = normalize(vec3<f32>(0.4, 0.8, 0.7));
    l.fov = 0.95;
    return l;
}

fn vol_01(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let cen = vec3<f32>(D(0), D(1), D(2));
    // the cytoskeleton: microtubules from the centrosome
    for (var k = 0; k < 28; k++) {
        let tip = vec3<f32>(D(4 + k * 3), D(5 + k * 3), D(6 + k * 3));
        let h = b00_seg(ro, rd, cen, tip);
        if (h.y < tmax && h.x < 0.08) {
            c += vec3<f32>(0.25, 0.5, 1.2) * (exp(-h.x * h.x / 0.0001) * 0.5 + 0.0004 / (h.x * h.x + 0.0008));
        }
    }
    // vesicles: orange out, green in; bright while a motor carries them
    for (var i = 0; i < 180; i++) {
        let b = 100 + i * 4;
        let p = vec3<f32>(D(b), D(b + 1), D(b + 2));
        let k = D(b + 3);
        let q = b00_pt(ro, rd, p);
        if (q.y < tmax && q.x < 0.12) {
            let col = select(vec3<f32>(0.3, 1.3, 0.5), vec3<f32>(1.6, 0.6, 0.15), k > 0.0);
            let on = select(0.45, 1.0, abs(k) > 1.5);
            let disc = 1.0 - smoothstep(0.035, 0.045, q.x);
            c += col * on * (disc * 0.8 + 0.0006 / (q.x * q.x + 0.0012));
        }
    }
    return vec4<f32>(c, 0.0);
}
