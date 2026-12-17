// Scene 02 (hintergrund): the cosmic microwave background round the
// camera (sim/s02.rs: a spherical-harmonic synthesis to l = 700 with an
// acoustic-peak spectrum, three beams, on the GPU; gstate from 16, three
// 1024x512 maps in micro-kelvin). First the camera is inside the plasma,
// its glow fading as the Saha equation's ionised fraction falls (header
// 10); then the sky is seen through ever finer beams (header 11).

fn map_02(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_02() -> Look {
    return o00_look();
}

fn o02_tap(k: i32, x: i32, y: i32) -> f32 {
    let xx = ((x % 1024) + 1024) % 1024;
    let yy = clamp(y, 0, 511);
    return G(16 + k * 524288 + yy * 1024 + xx);
}

fn o02_map(k: i32, rd: vec3<f32>) -> f32 {
    let th = acos(clamp(rd.y, -1.0, 1.0));
    let ph = atan2(rd.z, rd.x);
    let q = vec2<f32>(fract(ph / TAU + 1.0) * 1024.0, th / PI * 512.0) - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    return mix(mix(o02_tap(k, i.x, i.y), o02_tap(k, i.x + 1, i.y), f.x), mix(o02_tap(k, i.x, i.y + 1), o02_tap(k, i.x + 1, i.y + 1), f.x), f.y);
}

// The familiar false colour of the CMB maps: cold blue, through white, to
// hot orange-red.
fn o02_pal(v: f32) -> vec3<f32> {
    let x = clamp(v, -1.0, 1.0);
    let cold = vec3<f32>(0.02, 0.12, 0.55);
    let cool = vec3<f32>(0.3, 0.65, 1.0);
    let mid = vec3<f32>(0.95, 0.92, 0.85);
    let warm = vec3<f32>(1.0, 0.55, 0.12);
    let hot = vec3<f32>(0.7, 0.08, 0.02);
    if (x < 0.0) {
        return mix(mix(mid, cool, smoothstep(0.0, 0.45, -x)), cold, smoothstep(0.45, 1.0, -x));
    }
    return mix(mix(mid, warm, smoothstep(0.0, 0.45, x)), hot, smoothstep(0.45, 1.0, x));
}

fn vol_02(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let b = G(11);
    let lo = i32(clamp(floor(b), 0.0, 1.0));
    let f = clamp(b - f32(lo), 0.0, 1.0);
    // the finer the beam the more of the contrast survives: scale each
    // map to its own spread so the sky does not fade as it sharpens
    let scale = array<f32, 3>(55.0, 110.0, 135.0);
    let v = mix(o02_map(lo, rd) / scale[lo], o02_map(lo + 1, rd) / scale[lo + 1], f);
    var c = o02_pal(v * 0.75) * (0.55 + 0.25 * abs(v));
    // the rows still being summed show as not yet there
    let th = acos(clamp(rd.y, -1.0, 1.0)) / PI;
    c *= smoothstep(G(12) + 0.01, G(12) - 0.01, th);
    // the plasma: opaque while ionised, glowing at its temperature (3000 K
    // and more: orange-white), cooling and clearing at recombination
    let xe = G(10);
    let z = G(9);
    let temp = 2.725 * (1.0 + z);
    let glow = mix(vec3<f32>(1.0, 0.42, 0.12), vec3<f32>(1.0, 0.72, 0.45), smoothstep(2600.0, 4600.0, temp));
    let n = hash(floor(rd * 160.0 + T * 3.0)) * 0.08;
    let fog = clamp(xe * 1.05, 0.0, 1.0);
    c = mix(c, glow * (0.9 + n) * (0.3 + 0.35 * xe), fog);
    return vec4<f32>(c, 1.0);
}
