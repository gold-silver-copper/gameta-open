// Scene 10 (pulsar): a millisecond pulsar shown 500x slower (one turn a
// beat), its magnetosphere of 131,072 charges on the GPU (sim/s10_sim.wgsl)
// splatted into the picture. Here: the neutron star with its hot polar
// caps, the two radio beams along the tilted magnetic axis, sweeping like
// a lighthouse's, and the light cylinder (RL = c / Omega) as a faint
// glassy wall. gstate: camera 0..8, spin phase 8, the pulse at the
// observer 9, the picture from 64.

const O10_A: f32 = 0.6;
const O10_RNS: f32 = 0.12;
const O10_RL: f32 = 0.57;

fn map_10(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_10() -> Look {
    return o06_look();
}

fn o10_axis(ph: f32) -> vec3<f32> { return vec3<f32>(sin(O10_A) * cos(ph), cos(O10_A), sin(O10_A) * sin(ph)); }

// The pulsar at the origin seen along a ray: star, caps, beams, cylinder.
// `k` scales its glow (the finale reuses it, small and far).
fn o10_pulsar(ro: vec3<f32>, rd: vec3<f32>, ph: f32, k: f32) -> vec4<f32> {
    let m = o10_axis(ph);
    var c = vec3<f32>(0.0);
    var cover = 0.0;
    // the beams: a narrow cone round each pole, out to a few RL
    let b = dot(ro, rd);
    let h = b * b - dot(ro, ro) + 9.0;
    if (h > 0.0) {
        let t0 = max(-b - sqrt(h), 0.0);
        let t1 = -b + sqrt(h);
        let dt = (t1 - t0) / 48.0;
        var t = t0 + dt * hash(vec3<f32>(rd * 500.0 + T));
        for (var i = 0; i < 48; i++) {
            let p = ro + rd * t;
            t += dt;
            let r = length(p);
            if (r < O10_RNS) { continue; }
            let ca = abs(dot(p / r, m));
            let ang = acos(clamp(ca, 0.0, 1.0));
            let w = 0.07 + 0.03 * smoothstep(0.2, 2.0, r);
            let beam = exp(-ang * ang / (w * w)) / (1.0 + r * r * 2.0);
            c += vec3<f32>(0.55, 0.7, 1.0) * beam * dt * 2.0;
            // the glow round the star, inside the cylinder
            c += vec3<f32>(0.3, 0.45, 1.0) * 0.004 / (r * r + 0.002) * dt;
        }
    }
    // the star: a ball 20 km across, its caps where the open lines meet it
    let hs = b * b - dot(ro, ro) + O10_RNS * O10_RNS;
    if (hs > 0.0) {
        let p = ro + rd * (-b - sqrt(hs));
        let n = p / O10_RNS;
        let cap = max(exp(-(1.0 - dot(n, m)) * 40.0), exp(-(1.0 + dot(n, m)) * 40.0));
        let limb = pow(max(dot(n, -rd), 0.0), 0.5);
        c = vec3<f32>(0.35, 0.45, 0.65) * limb * 0.8 + vec3<f32>(1.0, 0.95, 1.0) * cap * 6.0;
        cover = 1.0;
    }
    // the light cylinder: a glassy wall, seen where the ray grazes it
    let a = dot(rd.xz, rd.xz);
    let bb = dot(ro.xz, rd.xz);
    let cc = dot(ro.xz, ro.xz) - O10_RL * O10_RL;
    let hc = bb * bb - a * cc;
    if (hc > 0.0 && a > 1e-5) {
        for (var s = -1; s <= 1; s += 2) {
            let t = (-bb + f32(s) * sqrt(hc)) / a;
            if (t > 0.0) {
                let p = ro + rd * t;
                let n = vec3<f32>(p.x, 0.0, p.z) / O10_RL;
                let graze = pow(1.0 - abs(dot(n, rd)), 4.0);
                let fade = exp(-p.y * p.y * 2.0);
                let rings = smoothstep(0.92, 1.0, cos(p.y * 40.0)) * 0.3;
                c += vec3<f32>(0.25, 0.5, 1.0) * (graze * 0.12 + rings * 0.03) * fade;
            }
        }
    }
    return vec4<f32>(c * k, cover);
}

fn vol_10(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let ph = G(8);
    let pulse = G(9);
    let im = o06_img(rd, 0.4, 3.0);
    var c = o06_stars(rd, 1.0) * 0.8;
    let ps = o10_pulsar(ro, rd, ph, 1.0);
    c = c * (1.0 - ps.a) + ps.rgb;
    c += im.rgb * 4.0 * (1.0 - ps.a);
    // the beam in the lens: when the eye is on the observer's line, each
    // sweep floods the frame
    let m = o10_axis(ph);
    let e = normalize(ro);
    let ang = acos(clamp(max(dot(e, m), -dot(e, m)), -1.0, 1.0));
    let hit = exp(-ang * ang / (0.1 * 0.1));
    c += vec3<f32>(0.7, 0.8, 1.0) * hit * (0.25 + 2.0 * pow(max(dot(rd, -e), 0.0), 60.0));
    return vec4<f32>(o06_tone(c), 0.0);
}
