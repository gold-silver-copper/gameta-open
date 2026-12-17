// Scene 08 (bz): s08.rs's Oregonator in a Petri dish: the medium red with
// reduced ferroin, blue where the catalyst is oxidised (v), the bright
// rims the activator's (u) fronts curling into spirals.

const C08_R: f32 = 2.2;

fn map_08(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.3, 2.0);
    let b = sd_cyl(p - vec3<f32>(0.0, -0.1, 0.0), C08_R + 0.2, 0.3);
    if (b > res.x) { return res; }
    let wall = max(sd_cyl(p - vec3<f32>(0.0, 0.02, 0.0), C08_R + 0.06, 0.12), -sd_cyl(p - vec3<f32>(0.0, 0.1, 0.0), C08_R, 0.2));
    res = un(res, U2(wall, 7.0));
    res = un(res, U2(sd_cyl(p - vec3<f32>(0.0, -0.2, 0.0), C08_R + 0.06, 0.1), 2.0));
    return res;
}

fn look_08() -> Look {
    let a = T * 0.03;
    var l = look_default(vec3<f32>(3.2 * sin(a), 4.2, 3.2 * cos(a)), vec3<f32>(0.0, -0.3, 0.0));
    l.fov = 1.0;
    l.top = vec3<f32>(0.018, 0.02, 0.03);
    l.bottom = vec3<f32>(0.003, 0.003, 0.004);
    return l;
}

fn c08_u(x: f32, y: f32) -> f32 {
    let fx = clamp(x, 0.0, 95.0);
    let fy = clamp(y, 0.0, 95.0);
    let ix = i32(fx);
    let iy = i32(fy);
    let jx = min(ix + 1, 95);
    let jy = min(iy + 1, 95);
    let a = mix(D(iy * 96 + ix), D(iy * 96 + jx), fract(fx));
    let b = mix(D(jy * 96 + ix), D(jy * 96 + jx), fract(fx));
    return mix(a, b, fract(fy));
}
fn c08_v(x: f32, y: f32) -> f32 {
    let fx = clamp(x * 0.5, 0.0, 47.0);
    let fy = clamp(y * 0.5, 0.0, 47.0);
    let ix = i32(fx);
    let iy = i32(fy);
    let jx = min(ix + 1, 47);
    let jy = min(iy + 1, 47);
    let a = mix(D(9216 + iy * 48 + ix), D(9216 + iy * 48 + jx), fract(fx));
    let b = mix(D(9216 + jy * 48 + ix), D(9216 + jy * 48 + jx), fract(fx));
    return mix(a, b, fract(fy));
}

fn vol_08(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (rd.y > -1e-4) { return vec4<f32>(0.0); }
    let tp = (-0.1 - ro.y) / rd.y;
    if (tp <= 0.0 || tp > tmax + 0.01) { return vec4<f32>(0.0); }
    let w = (ro + rd * tp).xz;
    if (length(w) > C08_R) { return vec4<f32>(0.0); }
    // the dish shows the middle of the square grid
    let g = (w / C08_R * 0.5 * 0.98 + 0.5) * 95.0;
    let u = c08_u(g.x, g.y);
    let v = c08_v(g.x, g.y);
    let red = vec3<f32>(0.55, 0.06, 0.04);
    let blue = vec3<f32>(0.08, 0.22, 0.9);
    var c = mix(red, blue, smoothstep(0.02, 0.25, v));
    c += vec3<f32>(0.9, 1.1, 1.6) * smoothstep(0.05, 0.6, u) * 1.4;
    // the glass's sheen near the rim
    c += vec3<f32>(0.08) * smoothstep(C08_R * 0.85, C08_R, length(w));
    return vec4<f32>(c, 0.95);
}
