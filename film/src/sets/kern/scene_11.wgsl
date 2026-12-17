// Scene 11 (finale): the curve of binding energy (the same Weizsäcker
// formula as s11.rs, evaluated per pixel) stands as a line of light, and
// the sim's sixty nuclei sit on it as beads by mass number: light ones
// blue, heavy ones red, iron gold. Fusions and splits flash as they
// happen; everything slides to the peak at iron and settles there.

fn n11_ba(a: f32) -> f32 {
    if (a < 2.0) { return 0.0; }
    let z = round(a / (2.0 + 0.0153 * pow(a, 2.0 / 3.0)));
    let n = a - z;
    let b = 15.75 * a - 17.8 * pow(a, 2.0 / 3.0) - 0.711 * z * (z - 1.0) / pow(a, 1.0 / 3.0) - 23.7 * (n - z) * (n - z) / a;
    return max(b, 0.0) / a;
}
fn n11_x(a: f32) -> f32 { return -4.2 + a / 250.0 * 8.4; }
fn n11_y(ba: f32) -> f32 { return -0.9 + ba / 9.0 * 2.6; }
fn n11_col(a: f32) -> vec3<f32> {
    let k = clamp(abs(a - 58.0) / 60.0, 0.0, 1.0);
    let side = select(vec3<f32>(0.3, 0.55, 1.6), vec3<f32>(1.6, 0.3, 0.2), a > 58.0);
    return mix(vec3<f32>(1.8, 1.3, 0.4), side, k);
}

fn map_11(p: vec3<f32>) -> vec2<f32> {
    var r = U2(p.y + 1.0, 2.0);
    r = un(r, U2(sd_rbox(p - vec3<f32>(0.0, -1.05, 0.0), vec3<f32>(4.6, 0.08, 1.0), 0.03), 6.0));
    return r;
}

fn look_11() -> Look {
    let a = -0.25 + T * 0.02;
    let k = smoothstep(0.0, 22.0, T);
    var l = look_default(vec3<f32>(7.4 * sin(a), mix(1.2, 2.2, k), 7.4 * cos(a)), vec3<f32>(mix(0.0, n11_x(58.0) * 0.6, k), 0.4, 0.0));
    l.fov = 1.0;
    l.top = vec3<f32>(0.02, 0.02, 0.03);
    l.bottom = vec3<f32>(0.002);
    l.key_col = vec3<f32>(0.5);
    return l;
}

fn vol_11(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let w = n00_wall(ro, rd, 0.0, tmax);
    if (w.z > 0.0 && abs(w.x) < 4.3 && w.y > -1.0 && w.y < 2.2) {
        let a = (w.x + 4.2) / 8.4 * 250.0;
        if (a > 1.0) {
            let y = n11_y(n11_ba(a));
            let y2 = n11_y(n11_ba(a + 1.0));
            let s = (y2 - y) / (8.4 / 250.0);
            let d = abs(w.y - y) / sqrt(1.0 + s * s);
            c += n11_col(a) * (exp(-d * d * 8000.0) * 1.2 + exp(-d * d * 200.0) * 0.08);
        }
        // the iron line
        let fe = abs(w.x - n11_x(56.0));
        c += vec3<f32>(1.0, 0.75, 0.3) * exp(-fe * fe * 4000.0) * 0.25 * smoothstep(-1.0, 1.8, w.y) * step(w.y, 1.8);
    }
    let n = i32(D(0));
    for (var i = 0; i < 120; i++) {
        if (i >= n) { break; }
        let b = 16 + i * 4;
        let sa = D(b);
        let age = D(b + 2);
        let slot = D(b + 3);
        let jz = (hash(vec3<f32>(slot, 1.0, 7.0)) - 0.5) * 1.4;
        let jy = hash(vec3<f32>(slot, 3.0, 2.0)) * 0.12;
        let p = vec3<f32>(n11_x(sa), n11_y(n11_ba(sa)) + 0.06 + jy, jz);
        let d = n00_pt(ro, rd, p, tmax);
        if (d > 0.6) { continue; }
        let r = 0.012 * pow(max(sa, 1.0), 1.0 / 3.0);
        c += n11_col(sa) * (n00_glow(d, r) * 1.5 + n00_glow(d, r * 3.0) * 0.1);
        if (age < 1.5) {
            c += vec3<f32>(2.0, 1.8, 1.4) * exp(-age * 4.0) * n00_glow(d, 0.1) * 1.5;
            let ring = abs(d - age * 0.8);
            c += vec3<f32>(1.0, 0.9, 0.7) * exp(-ring * ring * 1500.0) * exp(-age * 3.0) * 0.5;
        }
    }
    return vec4<f32>(c, 0.0);
}
