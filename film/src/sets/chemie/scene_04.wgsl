// Scene 04 (kristall): s04.rs's 400 Lennard-Jones atoms on a dark slab,
// seen from above at an angle. Each atom glows by its own order |psi6|:
// liquid atoms orange, crystalline ones blue-white, the pinned seed gold.
// The slab's rim glows with the bath's temperature.

const C04_S: f32 = 2.3;

fn map_04(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.6, 2.0);
    let b = sd_box(p - vec3<f32>(0.0, -0.2, 0.0), vec3<f32>(C04_S + 0.3, 0.45, C04_S + 0.3));
    if (b > res.x) { return res; }
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, -0.15, 0.0), vec3<f32>(C04_S + 0.08, 0.15, C04_S + 0.08), 0.03), 2.0));
    let rim = max(sd_box(p - vec3<f32>(0.0, -0.08, 0.0), vec3<f32>(C04_S + 0.2, 0.1, C04_S + 0.2)), -sd_box(p, vec3<f32>(C04_S + 0.1, 1.0, C04_S + 0.1)));
    res = un(res, U2(rim, 1.0));
    return res;
}

fn look_04() -> Look {
    let a = 0.5 + T * 0.025;
    var l = look_default(vec3<f32>(4.6 * sin(a), 4.2, 4.6 * cos(a)), vec3<f32>(0.0, -0.3, 0.0));
    l.fov = 1.0;
    l.top = vec3<f32>(0.018, 0.02, 0.03);
    l.bottom = vec3<f32>(0.003, 0.003, 0.004);
    return l;
}

fn c04_dots(q: vec2<f32>) -> vec3<f32> {
    let g = 24.0;
    let cell = floor((q + 1.0) * 0.5 * g);
    var col = vec3<f32>(0.0);
    let rad = 0.42 * 2.0 / 21.7;
    for (var oy = -1; oy <= 1; oy++) {
        for (var ox = -1; ox <= 1; ox++) {
            let c = cell + vec2<f32>(f32(ox), f32(oy));
            if (c.x < 0.0 || c.y < 0.0 || c.x >= g || c.y >= g) { continue; }
            let base = (i32(c.y) * 24 + i32(c.x)) * 12;
            for (var k = 0; k < 4; k++) {
                let b = base + k * 3;
                let kind = D(b + 2);
                if (kind < 0.5) { break; }
                let d = length(q - vec2<f32>(D(b), D(b + 1)));
                var cc = mix(vec3<f32>(2.0, 0.45, 0.08), vec3<f32>(0.5, 1.0, 2.4), smoothstep(0.45, 0.9, fract(kind)));
                if (kind > 2.5) { cc = vec3<f32>(2.2, 1.5, 0.4); }
                let disc = smoothstep(rad, rad * 0.55, d);
                col += cc * (disc * (0.6 + 0.6 * (1.0 - d / rad)) + 0.15 * exp(-d * d / (rad * rad * 3.0)));
            }
        }
    }
    return col;
}

fn vol_04(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (rd.y > -1e-4) { return vec4<f32>(0.0); }
    let tp = (0.002 - ro.y) / rd.y;
    if (tp <= 0.0 || tp > tmax + 0.01) { return vec4<f32>(0.0); }
    let w = (ro + rd * tp).xz;
    let q = w / C04_S;
    if (abs(q.x) > 1.0 || abs(q.y) > 1.0) { return vec4<f32>(0.0); }
    var c = c04_dots(q);
    // the bath: the slab between the atoms warm while hot
    let kt = D(2400);
    c += vec3<f32>(0.25, 0.06, 0.01) * smoothstep(0.3, 1.4, kt) + vec3<f32>(0.01, 0.015, 0.03);
    return vec4<f32>(c, 0.6);
}
