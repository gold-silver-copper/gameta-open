// Scene 02 (wellenpaket): one narrow packet, computed whole on the GPU
// (512 x 512 cells, split-step Fourier, sim/s02.rs), a glowing liquid
// whose height is |psi|^2 and whose hue the phase. It fans out as it runs
// (a particle is a spreading wave), then crosses a weak random landscape
// (its hills drawn as faint contours) and breaks into branches: branched
// flow. Where it has been glows on: the time integral of |psi|^2, the
// branches etched into the floor. World as in scene 01: a cell is 1/64,
// grid (256, 256) at the origin.

const Z02_CS: f32 = 0.015625;
const Z02_EX: i32 = 524352;

fn map_02(p: vec3<f32>) -> vec2<f32> {
    var r = z00_floor(p, -0.004);
    // the source: a slim chrome nozzle at the start
    let s = p - vec3<f32>(0.0, 0.05, -3.55);
    r = un(r, U2(sd_cyl(vec3<f32>(s.x, s.z, s.y), 0.035, 0.12), 7.0));
    return r;
}

fn look_02() -> Look {
    let s = T / max(LEN, 1.0);
    // the packet's centre (row), from the GPU's measure, as a world z
    let zc = clamp((G(10) - 256.0) * Z02_CS, -3.4, 3.6);
    let k1 = smoothstep(0.0, 0.2, s);
    let k3 = smoothstep(0.7, 0.97, s);
    // low beside the packet, riding with it; then up high to see the branches
    var eye = mix(vec3<f32>(0.9, 0.35, -4.4), vec3<f32>(1.3, 0.75, zc - 1.6), k1);
    var at = mix(vec3<f32>(0.0, 0.03, -3.0), vec3<f32>(0.0, 0.05, zc + 0.4), k1);
    eye = mix(eye, vec3<f32>(-2.6, 4.6, -3.4), k3);
    at = mix(at, vec3<f32>(0.0, 0.0, 0.9), k3);
    var l = z00_look(eye, at);
    l.fov = mix(1.0, 1.1, k3);
    l.key_col = vec3<f32>(0.0);
    l.top = vec3<f32>(0.004, 0.005, 0.01);
    l.bottom = vec3<f32>(0.0005);
    return l;
}

fn z02_ex(g: vec2<f32>, off: i32) -> f32 {
    let q = clamp(g - 0.5, vec2<f32>(0.0), vec2<f32>(510.0));
    let i = vec2<i32>(floor(q));
    let f = q - vec2<f32>(i);
    let b = Z02_EX + off + i.y * 512 + i.x;
    return mix(mix(G(b), G(b + 1), f.x), mix(G(b + 512), G(b + 513), f.x), f.y);
}

fn vol_02(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let lq = z00_liquid(ro, rd, tmax, vec2<f32>(-4.0, -4.0), Z02_CS, 512, 512, vec2<f32>(26.0, 14.0), vec2<f32>(486.0, 476.0), 0.5);
    var c = lq.c;
    var a = lq.a;
    if (a > 0.5) {
        // the trail: where the wave has been, a cool glow etched in the floor
        let tr = z02_ex(lq.g, 0);
        let k = 1.0 - exp(-tr * 1.6);
        c += mix(vec3<f32>(0.08, 0.35, 0.9), vec3<f32>(0.75, 0.95, 1.0), k * k) * k * 0.9 * (1.0 - lq.lit);
        // the landscape's contour lines, faint
        let v = z02_ex(lq.g, 262144) * 4.0;
        let cl = fract(v);
        let line = smoothstep(0.07, 0.0, min(cl, 1.0 - cl)) * step(0.02, abs(v));
        c += vec3<f32>(0.4, 0.27, 0.12) * line * 0.22 * (1.0 - lq.lit);
    } else {
        let fl = z00_dark(ro, rd, tmax, -0.004);
        c = fl.rgb;
        a = fl.a;
    }
    return vec4<f32>(c, a);
}
