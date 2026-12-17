// Scene 01 (linse): gravitational lensing. A spiral galaxy 300 M behind
// the hole drifts across the line of sight. Every pixel's photon is traced
// back through the Schwarzschild metric (h00_trace) and followed along its
// outgoing asymptote to the galaxy's plane, so what is seen is the real
// lens map: the galaxy smeared into arcs, then, as it lines up, a full
// Einstein ring (theta_E = sqrt(4 M D_ls / (D_l D_s)), about 0.3 rad
// here), with the faint secondary image inside, on the far side of the
// hole, and the higher-order images hugging the shadow.

const H01_ZS: f32 = -300.0;

fn h01_cam() -> vec3<f32> {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(-0.22, 0.22, s);
    return vec3<f32>(sin(a) * 40.0, 4.0 - 3.0 * s, cos(a) * 40.0);
}

// The galaxy's centre in its plane: across from left to right, slowest
// when it is right behind the hole.
fn h01_gal() -> vec2<f32> {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let x = s - 0.5;
    let sweep = x * (0.55 + 4.0 * x * x) * 520.0;
    // where the eye's line through the hole meets the source plane
    let e = h01_cam();
    let behind = e.xy * (H01_ZS / e.z);
    return behind + vec2<f32>(sweep, sweep * 0.18);
}

fn h01_galaxy(q0: vec2<f32>) -> vec3<f32> {
    // a spiral seen at 50 degrees, turning slowly
    let q = rot2(0.6) * q0 * vec2<f32>(1.0, 1.0 / 0.64);
    let r = length(q) + 1e-3;
    let th = atan2(q.y, q.x) + T * 0.03;
    let arms = pow(0.5 + 0.5 * cos(2.0 * (th - log(r) * 2.4)), 3.0);
    let disc = exp(-r / 9.0);
    let bulge = exp(-r / 2.2) * 2.5 + exp(-r * r / 0.6) * 6.0;
    let knots = smoothstep(0.62, 0.85, h00_noise(vec3<f32>(q * 0.9, 3.0))) * arms * disc;
    let dust = smoothstep(0.45, 0.75, h00_noise(vec3<f32>(q * 0.5, 7.0))) * (1.0 - arms) * disc;
    var c = vec3<f32>(1.0, 0.82, 0.58) * bulge;
    c += vec3<f32>(0.55, 0.7, 1.0) * disc * (0.25 + 1.6 * arms) * (1.0 - 0.6 * dust);
    c += vec3<f32>(1.0, 0.45, 0.65) * knots * 3.0;
    return c * smoothstep(34.0, 18.0, r) * 0.9;
}

fn map_01(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_01() -> Look {
    var l = look_default(h01_cam(), vec3<f32>(0.0));
    l.fov = 1.05;
    l.top = vec3<f32>(0.0);
    l.bottom = vec3<f32>(0.0);
    return l;
}

fn vol_01(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_01();
    let ry = h00_trace(ro, rd, 0.03, 480);
    var c = vec3<f32>(0.0);
    if (ry.esc > 0.0) {
        let mag = clamp(1.0 + 30.0 / max(ry.rmin * ry.rmin - 9.0, 0.3), 1.0, 40.0);
        c = h00_sky(ry.dir, h00_px(l) * mag) * 0.8;
        // follow the outgoing asymptote to the galaxy's plane
        if (ry.dir.z < -1e-3) {
            let s = (H01_ZS - ry.p0.z) / ry.dir.z;
            if (s > 0.0) {
                let hit = ry.p0 + ry.dir * s;
                c += h01_galaxy(hit.xy - h01_gal()) * 1.4;
            }
        }
    }
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    c *= smoothstep(0.0, 0.06, s) * (1.0 - smoothstep(0.95, 1.0, s) * 0.5);
    return vec4<f32>(c, 1.0);
}
