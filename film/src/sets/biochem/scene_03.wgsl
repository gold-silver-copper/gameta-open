// Scene 03 (transkription): RNA polymerase (s03.rs) as a glassy shell on
// the DNA. Inside it the bubble: the coding strand lifted away, the
// template strand paired with the newest 8 nt of RNA (U magenta, the rest
// by base); behind, the mRNA leaves the exit channel as its Langevin chain.

fn q03_x(i: f32) -> f32 { return (i - 55.0) * Q01_RISE; }
// How far pair i is opened by the bubble round the active site at p.
fn q03_bub(i: f32, p: f32) -> f32 {
    return smoothstep(p - 13.0, p - 10.0, i) * (1.0 - smoothstep(p + 1.0, p + 3.0, i));
}

fn map_03(p: vec3<f32>) -> vec2<f32> {
    return q00_none();
}

fn look_03() -> Look {
    let xp = q03_x(D(0));
    let a = 0.35 + 0.2 * sin(T * 0.15);
    var l = q00_look(vec3<f32>(xp - 1.0 + 9.0 * sin(a), 3.2, 9.0 * cos(a)), vec3<f32>(xp - 1.5, 0.9, 0.0), vec3<f32>(0.04, 0.05, 0.11), vec3<f32>(0.0, 0.0, 0.02));
    l.fov = 1.05;
    return l;
}

fn vol_03(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    q00_begin(tmax);
    let p = D(0);
    let st = D(1);
    let old = Q01_BB;
    let rnab = vec3<f32>(0.95, 0.45, 0.8);
    let i0 = max(i32(p) - 26, 0);
    for (var k = 0; k < 46; k++) {
        let i = i0 + k;
        if (i >= 109) { break; }
        let fi = f32(i);
        let c = vec3<f32>(q03_x(fi), 0.0, 0.0);
        if (q00_near(ro, rd, c) > 2.4) { continue; }
        let b = D(4 + i);
        let e = q02_ends(fi, 0.0);
        let n = q02_ends(fi + 1.0, 0.0);
        let u = q03_bub(fi, p);
        let un = q03_bub(fi + 1.0, p);
        if (u < 0.01 && un < 0.01) {
            q01_pair(ro, rd, e, n, b, 3.0 - b, 0.0, true, true, 0.0, old, old);
        } else {
            // the coding strand lifted out of the way
            let up = vec3<f32>(0.0, 1.7, 0.4);
            let e1 = array<vec3<f32>, 2>(e[0] + up * u, e[1]);
            let n1 = array<vec3<f32>, 2>(n[0] + up * un, n[1]);
            q01_pair(ro, rd, e1, n1, b, 3.0 - b, 1.2 * u, true, true, 0.0, old, old);
            // the hybrid: RNA where the coding strand was
            if (fi < p && fi >= p - 8.0 && fi >= st) {
                let s1 = e[0];
                let dir = normalize(e[1] - s1);
                let rb = select(b, 4.0, b > 2.5);
                q00_cap(ro, rd, s1, s1 + dir * 0.8, 0.17, q00_base(rb), 0.25);
                q00_sph(ro, rd, s1, 0.2, rnab, 0.2);
                if (fi + 1.0 < p) { q00_cap(ro, rd, s1, n[0], 0.11, rnab, 0.2); }
            }
        }
    }
    // the mRNA leaving: bead i, base, bonded to the next and the hybrid's start
    let m = i32(D(3));
    for (var j = 0; j < 90; j++) {
        if (j >= m) { break; }
        let o = 200 + j * 4;
        let c = vec3<f32>(D(o), D(o + 1), D(o + 2));
        if (q00_near(ro, rd, c) > 0.9) { continue; }
        let bb = D(o + 3);
        q00_sph(ro, rd, c, 0.2, rnab, 0.15);
        q00_sph(ro, rd, c + vec3<f32>(0.0, 0.0, 0.32), 0.17, q00_base(select(bb, 4.0, bb > 2.5)), 0.2);
        if (j + 1 < m) {
            q00_cap(ro, rd, c, vec3<f32>(D(o + 4), D(o + 5), D(o + 6)), 0.09, rnab, 0.1);
        }
    }
    // the polymerase: a shell round the bubble, pulsing on each NTP joined
    let cp = vec3<f32>(q03_x(p - 5.0), 0.6, 0.0);
    let busy = select(1.0, 0.5, D(2) > 0.5);
    q00_ghost(ro, rd, cp, 3.0, vec3<f32>(0.25, 0.5, 0.65) * busy);
    q00_glow(ro, rd, vec3<f32>(q03_x(p), 0.0, 0.0), 0.5, vec3<f32>(1.0, 0.6, 0.9) * M().w * 2.0);
    return q00_end(rd, vec3<f32>(0.01, 0.015, 0.045), 0.05);
}
