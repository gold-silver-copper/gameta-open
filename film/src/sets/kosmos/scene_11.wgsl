// Scene 11 (finale): the pull-back across every scale (sim/s11_sim.wgsl):
// the pulsar (scene 10's), its galaxy and the cosmic web splatted by the
// GPU into the picture, and round them all the last scattering surface:
// the same random field the web grew from, on a sphere, as temperature
// (Sachs-Wolfe), in the Planck map's colours. Each layer is drawn at its
// own scale 10^(Z - zoom). On the last downbeat it all stops.
// gstate: camera 0..8, t 8, dt 9, the stop 10, zoom 11, growth 12, the
// picture from 64, the waves from 2073664.

const O11_EX: i32 = 2073664;

fn map_11(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_11() -> Look {
    return o06_look();
}

// The temperature of the last scattering surface in direction n.
fn o11_cmb(n: vec3<f32>) -> f32 {
    var phi = 0.0;
    let x = n * 3.0;
    for (var w = 0; w < 96; w++) {
        let b = O11_EX + w * 4;
        let k = vec3<f32>(G(b), G(b + 1), G(b + 2));
        phi += G(O11_EX + 384 + w) * cos(dot(k, x) + G(b + 3));
    }
    return -phi / 3.0 * 60.0;
}

fn o11_planck(v: f32) -> vec3<f32> {
    let x = clamp(v * 0.5 + 0.5, 0.0, 1.0);
    let a = vec3<f32>(0.05, 0.15, 0.6);
    let b = vec3<f32>(0.55, 0.85, 1.0);
    let c = vec3<f32>(1.0, 0.95, 0.85);
    let d = vec3<f32>(1.0, 0.6, 0.2);
    let e = vec3<f32>(0.75, 0.12, 0.06);
    if (x < 0.25) { return mix(a, b, x * 4.0); }
    if (x < 0.5) { return mix(b, c, (x - 0.25) * 4.0); }
    if (x < 0.75) { return mix(c, d, (x - 0.5) * 4.0); }
    return mix(d, e, (x - 0.75) * 4.0);
}

fn vol_11(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let z = G(11);
    let stopped = step(G(10), G(8));
    let im = o06_img(rd, 0.35, 3.0);
    // the stars nearby fade as we leave the galaxy
    var c = o06_stars(rd, 1.0) * (1.0 - smoothstep(15.0, 17.5, z)) * 0.8;
    // the pulsar, at its own scale (it turns until the stop)
    let kp = pow(10.0, -z) * 1.6;
    if (kp > 1e-4) {
        let ph = min(G(8), G(10)) * TAU * 2.0;
        let ps = o10_pulsar(ro / kp, rd, ph, 1.0);
        c = c * (1.0 - ps.a) + ps.rgb * (1.0 - smoothstep(0.5, 3.0, z));
    }
    // the last scattering surface: a sphere of radius kc round us; from
    // inside it is the sky, from outside a ball
    let kc = pow(10.0, 23.0 - z);
    let b = dot(ro, rd);
    let h = b * b - dot(ro, ro) + kc * kc;
    if (h > 0.0) {
        let sq = sqrt(h);
        let tn = -b - sq;
        let tf = -b + sq;
        let t = select(tf, tn, tn > 0.0);
        if (t > 0.0) {
            let n = normalize(ro + rd * t);
            let v = o11_cmb(n);
            let outside = step(0.0, tn);
            let fres = select(1.0, pow(max(dot(-rd, n), 0.0), 0.6), outside > 0.5);
            let vis = smoothstep(19.5, 21.5, z);
            var cm = o11_planck(v) * fres * vis * mix(0.12, 0.9, outside * smoothstep(21.5, 23.0, z));
            c += cm;
        }
    }
    c += im.rgb * 1.5;
    // the stop: a breath of white on the last downbeat
    c += vec3<f32>(1.0, 0.97, 0.9) * exp(-max(G(8) - G(10), 0.0) * 3.0) * stopped * 0.25;
    return vec4<f32>(o06_tone(c), 0.0);
}
