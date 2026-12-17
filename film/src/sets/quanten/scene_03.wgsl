// Scene 03 (kasten): a particle in a chrome stadium, computed whole on the
// GPU (512 x 256 cells, split-step Fourier, sim/s03.rs): a glowing liquid,
// height |psi|^2, hue the phase, sloshing chaotically off the curved walls.
// Behind it, a panel shows the energy spectrum the motion holds (the
// running Fourier transform of <psi(0)|psi(t)>): a smear at first, then
// sharp lines, only some energies allowed. The strongest line is picked
// (it flares), and the liquid turns into the state filtered at that
// energy: a stationary wave, often scarred along an orbit.
// World: a cell is 1/40, the stadium's centre (256, 128) at the origin.

const Z03_CS: f32 = 0.025;
const Z03_EX: i32 = 262208;

fn z03_stad(p: vec2<f32>) -> f32 {
    let q = vec2<f32>(max(abs(p.x) - 70.0 * Z03_CS, 0.0), p.y);
    return length(q) - 60.0 * Z03_CS;
}

fn map_03(p: vec3<f32>) -> vec2<f32> {
    var r = z00_floor(p, -0.004);
    // the stadium's wall: a thin chrome band round it
    let d = z03_stad(p.xz) - 0.03;
    let wall = max(abs(d) - 0.025, abs(p.y - 0.14) - 0.14);
    r = un(r, U2(wall, 7.0));
    // the spectrum's panel behind, black glass in a chrome frame
    r = un(r, U2(sd_box(p - vec3<f32>(0.0, 1.35, -2.25), vec3<f32>(3.3, 0.9, 0.03)), 2.0));
    let fo = sd_box(p - vec3<f32>(0.0, 1.35, -2.24), vec3<f32>(3.35, 0.95, 0.04));
    let fi = sd_box(p - vec3<f32>(0.0, 1.35, -2.24), vec3<f32>(3.3, 0.9, 0.2));
    r = un(r, U2(max(fo, -fi), 7.0));
    return r;
}

fn look_03() -> Look {
    let s = T / max(LEN, 1.0);
    let a = 0.55 - 0.9 * s;
    let k = smoothstep(0.5, 0.75, s);
    let r = mix(5.4, 4.6, k);
    let eye = vec3<f32>(r * sin(a), mix(2.0, 4.2, k), r * cos(a) + 0.6);
    let at = mix(vec3<f32>(0.0, 0.5, -0.5), vec3<f32>(0.0, 0.0, -0.3), k);
    var l = z00_look(eye, at);
    l.fov = 1.0;
    l.key_col = vec3<f32>(0.03);
    l.top = vec3<f32>(0.004, 0.005, 0.01);
    l.bottom = vec3<f32>(0.0005);
    return l;
}

fn vol_03(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let lq = z00_liquid(ro, rd, tmax, vec2<f32>(-6.4, -3.2), Z03_CS, 512, 256, vec2<f32>(122.0, 64.0), vec2<f32>(390.0, 192.0), 0.4);
    var c = lq.c;
    var a = lq.a;
    if (a < 0.5) {
        let fl = z00_dark(ro, rd, tmax, -0.004);
        c = fl.rgb;
        a = fl.a;
    }
    // the spectrum on the panel's face
    let tp = z00_plane(ro, rd, vec3<f32>(0.0, 0.0, 1.0), -2.215);
    if (tp > 0.0 && tp < min(tmax + 0.02, lq.t)) {
        let p = ro + rd * tp;
        if (abs(p.x) < 3.2 && p.y > 0.5 && p.y < 2.2) {
            let u = (p.x + 3.2) / 6.4 * 512.0;
            let i0 = clamp(i32(floor(u)), 0, 511);
            let v = mix(G(Z03_EX + 1024 + i0), G(Z03_EX + 1024 + min(i0 + 1, 511)), fract(u));
            let y = (p.y - 0.55) / 1.55;
            let fill = step(y, v) * step(0.0, y);
            c += vec3<f32>(0.3, 0.7, 1.4) * fill * (0.12 + 0.5 * y);
            c += vec3<f32>(0.6, 0.9, 1.6) * z00_glow(y - v, 0.008) * 1.2;
            // the axis and the energy ticks
            c += vec3<f32>(0.3, 0.35, 0.45) * z00_glow(y, 0.004) * 0.6;
            // the picked line, flaring
            if (G(20) > 0.5) {
                let up = (G(24) + 0.5) / 512.0 * 6.4 - 3.2;
                c += vec3<f32>(1.6, 0.8, 0.25) * z00_glow(p.x - up, 0.01) * (0.6 + 3.0 * M().w) * step(0.0, y);
            }
        }
    }
    return vec4<f32>(c, a);
}
