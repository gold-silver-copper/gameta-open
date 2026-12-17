// Scene 08 (photosynthese): the thylakoid membrane (s08.rs) seen from the
// side, stroma above, lumen below. Photons fall on the green antennae of
// PSII (left) and PSI (right). Electrons (blue) go PSII -> plastoquinone
// -> cytochrome b6f (blue steel) -> plastocyanin (copper, in the lumen) ->
// PSI -> ferredoxin (iron) -> FNR, where pairs make NADPH. The Mn cluster
// under PSII glows with its S-state; protons (red) fill the lumen; O2
// leaves as a pair of atoms.

fn map_08(p: vec3<f32>) -> vec2<f32> {
    let b = sd_box(p - vec3<f32>(0.5, 0.0, 0.0), vec3<f32>(6.0, 2.2, 1.6));
    if (b > 0.5) { return U2(b, 0.0); }
    var res = U2(smin(sd_sphere(p - vec3<f32>(-4.6, 0.0, 0.0), 0.95), sd_sphere(p - vec3<f32>(-3.4, 0.1, 0.0), 0.9), 0.4), 13.0);
    res = un(res, U2(sd_sphere(p - vec3<f32>(-4.0, -1.05, 0.0), 0.38), select(1.0, 8.0, D(0) > 2.5)));
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, 0.0, 0.0), vec3<f32>(0.75, 1.15, 0.6), 0.25), 11.0));
    res = un(res, U2(smin(sd_sphere(p - vec3<f32>(4.0, 0.0, 0.0), 1.1), sd_sphere(p - vec3<f32>(4.0, 0.9, 0.0), 0.6), 0.3), 13.0));
    res = un(res, U2(sd_sphere(p - vec3<f32>(4.5, 1.55, 0.0), 0.33), 6.0));
    res = un(res, U2(sd_sphere(p - vec3<f32>(5.7, 1.6, 0.0), 0.5), 4.0));
    return res;
}

fn look_08() -> Look {
    let a = -0.25 + 0.2 * sin(T * 0.12);
    var l = q00_look(vec3<f32>(0.8 + 10.0 * sin(a), 1.2, 10.0 * cos(a)), vec3<f32>(0.8, -0.3, 0.0), vec3<f32>(0.03, 0.08, 0.06), vec3<f32>(0.0, 0.01, 0.0));
    l.fov = 1.0;
    return l;
}

fn vol_08(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    q00_begin(tmax);
    let red = vec3<f32>(1.0, 0.25, 0.12);
    let blue = vec3<f32>(0.4, 0.7, 1.0);
    // lumen protons
    let nh = i32(D(6));
    for (var i = 0; i < 300; i++) {
        if (i >= nh) { break; }
        let c = vec3<f32>(D(200 + i * 3), D(201 + i * 3), D(202 + i * 3));
        if (q00_near(ro, rd, c) > 0.1) { continue; }
        q00_sph(ro, rd, c, 0.1, red, 0.5);
    }
    // O2
    let no = i32(D(7));
    for (var i = 0; i < 20; i++) {
        if (i >= no) { break; }
        let c = vec3<f32>(D(120 + i * 3), D(121 + i * 3), D(122 + i * 3));
        q00_sph(ro, rd, c - vec3<f32>(0.11, 0.0, 0.0), 0.15, vec3<f32>(0.95, 0.3, 0.3), 0.2);
        q00_sph(ro, rd, c + vec3<f32>(0.11, 0.0, 0.0), 0.15, vec3<f32>(0.95, 0.3, 0.3), 0.2);
    }
    // carriers
    let nt = i32(D(5));
    for (var k = 0; k < 24; k++) {
        if (k >= nt) { break; }
        let leg = i32(D(64 + k * 2));
        let f = clamp(D(65 + k * 2), 0.0, 1.0);
        var c = vec3<f32>(0.0);
        if (leg == 0) {
            c = mix(vec3<f32>(-4.0, 0.2, 0.0), vec3<f32>(-3.0, 0.4, 0.7), f);
        } else if (leg == 1) {
            c = mix(vec3<f32>(-3.0, 0.3, 0.7), vec3<f32>(-0.8, 0.3, 0.6), f);
            q00_cap(ro, rd, c - vec3<f32>(0.25, 0.0, 0.0), c + vec3<f32>(0.25, 0.0, 0.0), 0.13, vec3<f32>(0.9, 0.8, 0.4), 0.2);
        } else if (leg == 2) {
            c = mix(vec3<f32>(0.4, -1.35, 0.3), vec3<f32>(3.6, -1.35, 0.3), f) + vec3<f32>(0.0, -0.25 * sin(f * PI), 0.0);
            q00_sph(ro, rd, c, 0.3, vec3<f32>(0.85, 0.45, 0.3), 0.15);
        } else {
            c = mix(vec3<f32>(4.0, 0.6, 0.0), vec3<f32>(5.7, 1.6, 0.0), f);
        }
        q00_glow(ro, rd, c, 0.18, blue * 3.0);
    }
    // photons falling
    let np = i32(D(4));
    for (var k = 0; k < 16; k++) {
        if (k >= np) { break; }
        let x = D(16 + k * 2);
        let f = D(17 + k * 2);
        let y = mix(7.0, 1.2, f);
        q05_line(ro, rd, vec3<f32>(x - 0.3, y + 1.4, 0.8), vec3<f32>(x, y, 0.8), 0.1, vec3<f32>(1.0, 0.9, 0.4) * 3.0);
        q00_glow(ro, rd, vec3<f32>(x, y, 0.8), 0.25, vec3<f32>(1.0, 0.9, 0.5) * 2.0);
    }
    // the antennae (green), flashing on each absorbed photon
    let f2 = exp(-max(T - D(8), 0.0) * 6.0) * step(0.0, D(8));
    let f1 = exp(-max(T - D(9), 0.0) * 6.0) * step(0.0, D(9));
    q00_ghost(ro, rd, vec3<f32>(-4.0, 0.0, 0.0), 2.1, vec3<f32>(0.1, 0.45, 0.12) * (1.0 + 3.0 * f2));
    q00_ghost(ro, rd, vec3<f32>(4.0, 0.0, 0.0), 2.0, vec3<f32>(0.1, 0.45, 0.12) * (1.0 + 3.0 * f1));
    q07_membrane(ro, rd, 0.0);
    return q00_end(rd, vec3<f32>(0.0, 0.02, 0.01), 0.035);
}
