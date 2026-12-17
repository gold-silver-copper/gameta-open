// Scene 11 (finale): the crowd of the cell (s11.rs) spreading from its
// jam into the whole cell and settling: ribosomes (two subunits, amber),
// ATP synthases (red), motors (blue), enzymes (green), metabolites (pink),
// inside the membrane's glassy shell. The camera draws back out of it.

fn map_11(p: vec3<f32>) -> vec2<f32> {
    return q00_none();
}

fn look_11() -> Look {
    let a = T * 0.1 + 0.3;
    let r = mix(12.5, 27.0, smoothstep(0.0, 1.0, T / max(LEN, 1.0)));
    var l = q00_look(vec3<f32>(r * sin(a), 0.3 * r, r * cos(a)), vec3<f32>(0.0), vec3<f32>(0.05, 0.05, 0.1), vec3<f32>(0.0, 0.0, 0.02));
    l.fov = 1.05;
    return l;
}

fn vol_11(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    q00_begin(tmax);
    for (var i = 0; i < 180; i++) {
        let c = vec3<f32>(D(i * 4), D(i * 4 + 1), D(i * 4 + 2));
        let rk = D(i * 4 + 3);
        let k = i32(floor(rk / 10.0));
        let r = rk - f32(k) * 10.0;
        if (q00_near(ro, rd, c) > r + 0.1) { continue; }
        let h = hash(vec3<f32>(f32(i), 1.0, 2.0));
        let d = normalize(vec3<f32>(h - 0.5, 0.7, fract(h * 13.0) - 0.5));
        if (k == 0) {
            q00_sph(ro, rd, c + d * 0.3, r * 0.75, vec3<f32>(0.85, 0.55, 0.25), 0.1);
            q00_sph(ro, rd, c - d * 0.55, r * 0.5, vec3<f32>(0.7, 0.5, 0.35), 0.05);
        } else if (k == 1) {
            q00_sph(ro, rd, c + d * 0.3, r * 0.6, vec3<f32>(0.9, 0.25, 0.2), 0.1);
            q00_cap(ro, rd, c - d * 0.6, c + d * 0.3, r * 0.25, vec3<f32>(0.9, 0.6, 0.3), 0.05);
        } else if (k == 2) {
            q00_cap(ro, rd, c - d * r * 0.7, c + d * r * 0.7, r * 0.3, vec3<f32>(0.35, 0.6, 1.0), 0.15);
        } else if (k == 3) {
            q00_sph(ro, rd, c, r, vec3<f32>(0.35, 0.85, 0.4), 0.1);
        } else {
            q00_sph(ro, rd, c, r, vec3<f32>(1.0, 0.45, 0.75), 0.4);
        }
    }
    q00_ghost(ro, rd, vec3<f32>(0.0), 10.4, vec3<f32>(0.55, 0.5, 0.35));
    q00_glow(ro, rd, vec3<f32>(0.0), 4.0, vec3<f32>(0.6, 0.7, 1.0) * M().w * 0.6);
    return q00_end(rd, vec3<f32>(0.01, 0.01, 0.03), 0.02);
}
