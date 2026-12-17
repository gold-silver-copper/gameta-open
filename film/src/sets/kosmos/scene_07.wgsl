// Scene 07 (planeten): a protoplanetary disc on the GPU: 131,072 grains
// settle, drift, grow and are swept up by 48 embryos that merge into
// planets and carve gaps (sim/s07_sim.wgsl). gstate: camera 0..8, time
// since the first giant 8, the picture from 64, the embryos [x, y, z,
// mass, accretion] x 48 from 2073664. The young sun burns in the middle.

const O07_EX: i32 = 2073664;

fn map_07(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_07() -> Look {
    return o06_look();
}

fn vol_07(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let im = o06_img(rd, 0.3, 2.5);
    let since = G(8);
    var c = o06_stars(rd, 1.0) * exp(-im.w * 0.5) + im.rgb * 1.3;
    // the young sun, T Tauri: hot, flickering, half hidden by the inner disc
    let fl = 1.0 + 0.15 * sin(T * 13.0) * sin(T * 7.3);
    c += vec3<f32>(1.0, 0.86, 0.66) * o06_glow(ro, rd, vec3<f32>(0.0), 1.5, 0.35) * 3.0 * fl * exp(-im.w * 0.08);
    // the embryos and planets: rocky sparks, giants hot from accretion
    for (var e = 0; e < 48; e++) {
        let b = O07_EX + e * 8;
        let m = G(b + 3);
        if (m <= 0.0) { continue; }
        let p = vec3<f32>(G(b), G(b + 1), G(b + 2));
        let me = m / 3.0e-6;
        let hot = smoothstep(30.0, 150.0, me);
        let size = 0.003 * pow(me, 0.33);
        let o = p - ro;
        let tp = max(dot(o, rd), 0.0);
        let d = sqrt(max(dot(o, o) - tp * tp, 0.0));
        let disc = smoothstep(size, size * 0.6, d);
        let halo = size * size * 3.0 / (d * d + size * size * 0.5);
        let col = mix(vec3<f32>(0.7, 0.75, 0.85), vec3<f32>(1.3, 0.62, 0.25), hot);
        let acc = clamp(G(b + 4) * 3.0e4, 0.0, 3.0);
        let flash = select(0.0, exp(-since * 1.0) * 6.0, since < 30.0) * hot;
        c += col * (disc * 1.2 + halo * (0.03 + 0.1 * acc + flash * 0.3)) / (1.0 + 0.2 * tp);
    }
    return vec4<f32>(o06_tone(c), 0.0);
}
