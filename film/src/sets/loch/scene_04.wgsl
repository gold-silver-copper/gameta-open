// Scene 04 (scheibe): the accretion disc in its full glory. A thin
// Novikov-Thorne disc (6 M to 24 M, T falling as F(r)^1/4) round a
// Schwarzschild hole, every pixel's photon traced back through the metric
// (h00_trace) to up to three crossings of the disc plane: the direct
// image, the far side lifted over the top and under the bottom of the
// shadow, and the thin photon-ring image. Each crossing's light is
// redshifted by the disc's Keplerian orbit and gravity (g), colour a
// blackbody at g T, brightness g^4 F, its turbulence sheared round at the
// Keplerian rate. The camera falls from nearly face-on to edge-on (the
// signature: the far side lifts into the great arch), passes under the
// plane and back.

fn h04_el() -> f32 {
    // elevation over the disc plane, degrees
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(68.0, 3.0, smoothstep(0.0, 0.32, s));
    let b = mix(a, -24.0, smoothstep(0.55, 0.78, s));
    return mix(b, 9.0, smoothstep(0.82, 1.0, s));
}

fn h04_cam() -> vec3<f32> {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let el = radians(h04_el());
    let az = 0.4 + s * 1.4;
    let r = mix(34.0, 26.0, smoothstep(0.0, 0.4, s)) + 4.0 * smoothstep(0.8, 1.0, s);
    return vec3<f32>(cos(el) * sin(az), sin(el), cos(el) * cos(az)) * r;
}

fn map_04(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_04() -> Look {
    let e = h04_cam();
    let roll = vec3<f32>(0.0);
    var l = look_default(e, roll);
    l.fov = 0.95;
    l.top = vec3<f32>(0.0);
    l.bottom = vec3<f32>(0.0);
    return l;
}

fn vol_04(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_04();
    let ry = h00_trace(ro, rd, 0.03, 520);
    var sky = vec3<f32>(0.0);
    if (ry.esc > 0.0) {
        let mag = clamp(1.0 + 30.0 / max(ry.rmin * ry.rmin - 9.0, 0.3), 1.0, 40.0);
        sky = h00_sky(ry.dir, h00_px(l) * mag) * 0.5;
    }
    let c = h00_shade_disc(ry, T * 12.0, 24.0, 5600.0, 0.4, sky);
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    return vec4<f32>(c * smoothstep(0.0, 0.05, s), 1.0);
}
