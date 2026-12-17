// Scene 11 (finale): from a cell to an organism (s11.rs). Every cell the
// sim holds is a lit sphere, found by walking the ray through its grid
// (b06_cloud); its colour is its fate read off the head's morphogen:
// blue head, white trunk, red tail, the French flag. The body's skin is a
// faint glow round them as it grows.

fn map_11(p: vec3<f32>) -> vec2<f32> {
    return U2(p.y + 1.6, 2.0);
}

fn look_11() -> Look {
    let a = T * 0.08 + 0.5;
    let g = D(6500);
    let dist = mix(2.4, 5.4, g);
    var l = look_default(vec3<f32>(dist * sin(a), 0.6 + 0.9 * g, dist * cos(a)), vec3<f32>(0.0, 0.0, 0.0));
    l.top = vec3<f32>(0.04, 0.05, 0.08);
    l.bottom = vec3<f32>(0.0, 0.0, 0.01);
    l.fov = 0.85;
    return l;
}

fn b11_body(p: vec3<f32>, s: f32) -> f32 {
    // s11.rs's body(): the trunk ellipsoid and the tail fin
    let k = 0.3 + 0.7 * s;
    let q = p / k;
    let e = length(q / vec3<f32>(1.5, 0.55, 0.34));
    let trunk = (e - 1.0) * 0.34;
    let tx = -q.x - 1.25;
    let fin = max(max(max(abs(q.y) - (0.12 + tx * 0.8), -tx), tx - 0.7), abs(q.z) - 0.07);
    return min(trunk, fin) * k;
}

fn vol_11(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let cells = b06_cloud(ro, rd, tmax, -2.4, 0.3, 4100, 4, 0.085, 1);
    // the skin: glow where the ray passes close to the body's surface
    let g = D(6500);
    var skin = 0.0;
    var t = max(length(ro) - 3.0, 0.0);
    for (var i = 0; i < 24; i++) {
        let d = b11_body(ro + rd * t, g);
        skin += exp(-abs(d) * 40.0) * 0.06;
        t += max(abs(d) * 0.8, 0.05);
        if (t > min(tmax, length(ro) + 3.0)) { break; }
    }
    let glow = vec3<f32>(0.3, 0.6, 1.0) * skin * 0.6 * (1.0 - cells.a);
    return vec4<f32>(cells.rgb + glow, cells.a);
}
