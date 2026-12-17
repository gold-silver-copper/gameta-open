// Scene 04 (ribosom): the ribosome (s04.rs) as two glassy subunits on the
// insulin mRNA. Free aminoacyl-tRNAs diffuse round it, each tipped with
// its amino acid (orange hydrophobic, green polar, blue basic, red acidic,
// white G/P); the tRNA in the P site holds the growing chain, which leaves
// the exit tunnel at the top as its Langevin bead chain.

fn q04_aa(c: f32) -> vec3<f32> {
    let i = i32(c + 0.5);
    if (i == 0) { return vec3<f32>(1.0, 0.55, 0.15); }
    if (i == 1) { return vec3<f32>(0.3, 0.85, 0.55); }
    if (i == 2) { return vec3<f32>(0.3, 0.5, 1.0); }
    if (i == 3) { return vec3<f32>(1.0, 0.22, 0.22); }
    return vec3<f32>(0.88, 0.88, 0.85);
}
// A tRNA standing on the codon at x: stem, elbow, its amino acid on top.
fn q04_trna(ro: vec3<f32>, rd: vec3<f32>, x: f32, aa: f32, carry: bool) {
    let body = vec3<f32>(0.85, 0.7, 1.0);
    let a = vec3<f32>(x, 0.45, 0.0);
    let b = vec3<f32>(x, 1.5, 0.15);
    let c = vec3<f32>(x - 0.1, 2.15, -0.25);
    q00_cap(ro, rd, a, b, 0.2, body, 0.1);
    q00_cap(ro, rd, b, c, 0.18, body, 0.1);
    if (carry) { q00_sph(ro, rd, c + vec3<f32>(0.0, 0.3, 0.0), 0.24, q04_aa(aa), 0.3); }
}

fn map_04(p: vec3<f32>) -> vec2<f32> {
    return q00_none();
}

fn look_04() -> Look {
    let a = 0.5 + T * 0.04;
    var l = q00_look(vec3<f32>(7.5 * sin(a), 3.0, 7.5 * cos(a)), vec3<f32>(0.0, 1.5, 0.0), vec3<f32>(0.05, 0.04, 0.1), vec3<f32>(0.0, 0.0, 0.02));
    l.fov = 1.1;
    return l;
}

fn vol_04(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    q00_begin(tmax);
    let at = D(0);
    let ph = D(1);
    let pr = D(2);
    let shown = at + pr;
    // the mRNA: nucleotides within 10 codons of the P site
    let n0 = i32(at) * 3 - 30;
    for (var k = 0; k < 66; k++) {
        let n = n0 + k;
        if (n < 0 || n >= 333) { continue; }
        let x = (f32(n) - 3.0 * shown - 1.0) / 3.0;
        let c = vec3<f32>(x, 0.0, 0.0);
        if (q00_near(ro, rd, c) > 0.7) { continue; }
        let b = D(300 + n);
        q00_sph(ro, rd, c, 0.15, vec3<f32>(0.95, 0.45, 0.8), 0.1);
        q00_cap(ro, rd, c, c + vec3<f32>(0.0, 0.3, 0.0), 0.1, q00_base(select(b, 4.0, b > 2.5)), 0.25);
        if (n + 1 < 333) { q00_cap(ro, rd, c, c + vec3<f32>(1.0 / 3.0, 0.0, 0.0), 0.07, vec3<f32>(0.95, 0.45, 0.8), 0.1); }
    }
    // the site tRNAs: P holds the chain; A while its bond forms, moving to P as the ribosome steps
    q04_trna(ro, rd, -pr, D(3), false);
    if (ph > 0.5) { q04_trna(ro, rd, 1.0 - pr, D(4), ph < 1.5); }
    // free tRNAs
    for (var i = 0; i < 60; i++) {
        let c = vec3<f32>(D(8 + i * 4), D(9 + i * 4), D(10 + i * 4));
        if (q00_near(ro, rd, c) > 1.1) { continue; }
        let h = f32(i) * 2.3 + T * 0.7;
        let d = normalize(vec3<f32>(sin(h), cos(h * 0.8), sin(h * 1.3 + 2.0)));
        q00_cap(ro, rd, c - d * 0.45, c + d * 0.3, 0.12, vec3<f32>(0.45, 0.4, 0.6), 0.05);
        q00_sph(ro, rd, c + d * 0.5, 0.2, q04_aa(D(11 + i * 4)), 0.3);
    }
    // the chain
    let m = i32(D(5));
    for (var j = 0; j < 80; j++) {
        if (j >= m) { break; }
        let o = 700 + j * 4;
        let c = vec3<f32>(D(o), D(o + 1), D(o + 2));
        if (q00_near(ro, rd, c) > 0.8) { continue; }
        q00_sph(ro, rd, c, 0.26, q04_aa(D(o + 3)), 0.3);
        if (j + 1 < m) { q00_cap(ro, rd, c, vec3<f32>(D(o + 4), D(o + 5), D(o + 6)), 0.1, vec3<f32>(0.9), 0.1); }
    }
    // the two subunits
    q00_ghost(ro, rd, vec3<f32>(-0.6, 2.6, 0.0), 2.3, vec3<f32>(0.55, 0.38, 0.22));
    q00_ghost(ro, rd, vec3<f32>(0.0, -1.0, 0.0), 1.7, vec3<f32>(0.3, 0.38, 0.6));
    q00_glow(ro, rd, vec3<f32>(0.0, 2.6, 0.0), 0.5, vec3<f32>(1.0, 0.85, 0.5) * M().w * 2.5);
    return q00_end(rd, vec3<f32>(0.02, 0.015, 0.04), 0.05);
}
