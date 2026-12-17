// Scene 04 (spaltung): s04.rs. A slow neutron (a pale blue spark) drifts
// in and is captured; the uranium drop wobbles along its elongation, the
// simulated d, into a peanut; past scission the neck snaps and barium and
// krypton fly apart on their Coulomb repulsion, glowing with their
// excitation, the prompt neutrons streaking off with trails, and a shell
// of released energy expanding from the split.

fn map_04(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 1.8, 2.0);
    let ph = D(0);
    let s = clamp(D(1) / 9.3, 0.0, 1.0);
    let since = D(5);
    let x1 = D(2);
    let x2 = D(3);
    let bound = sd_box(p - vec3<f32>((x1 + x2) * 0.5, 0.0, 0.0), vec3<f32>((x2 - x1) * 0.5 + 1.2, 1.2, 1.2));
    if (bound > res.x) { return res; }
    let r1 = mix(1.0, 0.86, smoothstep(0.0, 1.0, s));
    let r2 = mix(1.0, 0.76, smoothstep(0.0, 1.0, s));
    var k = mix(0.9, 0.7, s);
    if (ph > 1.5) { k = 0.7 * max(1.0 - since / 0.12, 0.0); }
    // the drop stretches along x before it necks
    let a = length((p - vec3<f32>(x1, 0.0, 0.0)) * vec3<f32>(1.0 - 0.15 * s * step(ph, 1.5), 1.0, 1.0)) - r1;
    let b = length((p - vec3<f32>(x2, 0.0, 0.0)) * vec3<f32>(1.0 - 0.15 * s * step(ph, 1.5), 1.0, 1.0)) - r2;
    var d = select(min(a, b), smin(a, b, k), k > 0.001);
    d += 0.025 * sin(p.x * 17.0) * sin(p.y * 17.0 + 1.0) * sin(p.z * 17.0 + 2.0);
    return un(res, U2(d * 0.8, 3.0));
}

fn look_04() -> Look {
    let since = D(5);
    let out = select(0.0, smoothstep(0.0, 2.5, since), since >= 0.0);
    let a = 0.5 + T * 0.04;
    let r = mix(4.6, 10.0, out);
    var l = look_default(vec3<f32>(r * sin(a), 1.4 + out * 2.0, r * cos(a)), vec3<f32>(0.0, 0.0, 0.0));
    l.fov = 1.0;
    l.top = vec3<f32>(0.03, 0.03, 0.04);
    l.bottom = vec3<f32>(0.003);
    return l;
}

fn vol_04(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let ph = D(0);
    if (ph < 0.5) {
        let p = vec3<f32>(D(4) - 1.0, 0.0, 0.0);
        let d = n00_pt(ro, rd, p, tmax);
        c += vec3<f32>(0.6, 0.8, 1.0) * (n00_glow(d, 0.05) * 1.5 + n00_glow(d, 0.2) * 0.15);
    }
    // the capture: a soft flash of the neutron's binding energy
    let cap = D(6);
    if (cap >= 0.0 && ph < 1.5) {
        let d = n00_pt(ro, rd, vec3<f32>(0.0), 60.0);
        c += vec3<f32>(1.0, 0.6, 0.3) * exp(-cap * 1.5) * n00_glow(d, 1.4) * 0.5;
    }
    if (ph > 1.5) {
        let since = D(5);
        let x1 = D(2);
        let x2 = D(3);
        // the fragments' heat
        let d1 = n00_pt(ro, rd, vec3<f32>(x1, 0.0, 0.0), 60.0);
        let d2 = n00_pt(ro, rd, vec3<f32>(x2, 0.0, 0.0), 60.0);
        let heat = exp(-since * 0.6);
        c += vec3<f32>(1.6, 0.6, 0.15) * heat * (n00_glow(d1, 1.0) + n00_glow(d2, 0.9)) * 0.35;
        // the energy released: a shell and a white core
        let d0 = n00_pt(ro, rd, vec3<f32>(0.0), 60.0);
        let shell = abs(d0 - since * 6.0);
        c += vec3<f32>(1.0, 0.85, 0.6) * exp(-shell * shell * 3.0) * exp(-since * 0.9) * 0.7;
        c += vec3<f32>(2.0, 1.8, 1.5) * exp(-since * 5.0) * n00_glow(d0, 0.8) * 2.0;
        // the fragments' wake along the axis
        let h = n00_seg(ro, rd, vec3<f32>(x1, 0.0, 0.0), vec3<f32>(x2, 0.0, 0.0));
        if (h.y < tmax) { c += vec3<f32>(1.0, 0.4, 0.1) * n00_glow(h.x, 0.05) * 0.4 * heat; }
        let n = i32(D(7));
        for (var i = 0; i < 3; i++) {
            if (i >= n) { break; }
            let b = 16 + i * 4;
            let p = vec3<f32>(D(b), D(b + 1), D(b + 2));
            let start = vec3<f32>(select(0.9, -0.9, i % 2 == 1), 0.0, 0.0);
            let d = n00_pt(ro, rd, p, tmax);
            c += vec3<f32>(0.6, 0.85, 1.0) * (n00_glow(d, 0.05) * 2.0 + n00_glow(d, 0.25) * 0.2);
            let tr = n00_seg(ro, rd, start, p);
            if (tr.y < tmax) { c += vec3<f32>(0.3, 0.5, 1.0) * n00_glow(tr.x, 0.015) * tr.z * 0.8; }
        }
    }
    return vec4<f32>(c, 0.0);
}
