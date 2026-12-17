// Scene 01 (dna): B-DNA to scale in nm: 0.34 nm rise and 34.3 degrees of
// twist a pair (10.5 a turn), backbones 1 nm from the axis, the two
// strands' pair ends 144 degrees apart round it, so a minor and a major
// groove. The bases are the insulin gene's own (s01.rs), each pair opened
// by its breathing y from the Peyrard-Bishop-Dauxois dynamics (scaled x4).

const Q01_RISE: f32 = 0.34;
const Q01_TWIST: f32 = 0.5984;
const Q01_GROOVE: f32 = 2.513;
const Q01_BB: vec3<f32> = vec3<f32>(0.55, 0.6, 0.72);

// The two backbone points of pair i (helix along +z from z0, phase a0).
fn q01_ends(i: f32, z0: f32, a0: f32) -> array<vec3<f32>, 2> {
    let a = a0 + i * Q01_TWIST;
    let z = z0 + i * Q01_RISE;
    return array<vec3<f32>, 2>(vec3<f32>(cos(a), sin(a), z), vec3<f32>(cos(a + Q01_GROOVE), sin(a + Q01_GROOVE), z));
}

// One base pair with its backbone step to the next: bases b1 (strand 1) and
// b2 (its partner), the gap opening the pair (nm), and which halves exist.
fn q01_pair(ro: vec3<f32>, rd: vec3<f32>, e: array<vec3<f32>, 2>, n: array<vec3<f32>, 2>, b1: f32, b2: f32, gap: f32, has1: bool, has2: bool, glow: f32, bb1: vec3<f32>, bb2: vec3<f32>) {
    let s1 = e[0];
    let s2 = e[1];
    let mid = (s1 + s2) * 0.5;
    let dir = normalize(s2 - s1);
    let half = length(s2 - s1) * 0.5;
    let reach = max(half - 0.1 - gap * 0.5, 0.05);
    let ph = vec3<f32>(0.95, 0.95, 1.0);
    if (has1) {
        q00_cap(ro, rd, s1, s1 + dir * reach, 0.17, q00_base(b1), 0.12 + glow);
        q00_sph(ro, rd, s1, 0.21, ph, 0.05);
        q00_cap(ro, rd, s1, n[0], 0.11, bb1, 0.0);
    }
    if (has2) {
        q00_cap(ro, rd, s2, s2 - dir * reach, 0.17, q00_base(b2), 0.12 + glow);
        q00_sph(ro, rd, s2, 0.21, ph, 0.05);
        q00_cap(ro, rd, s2, n[1], 0.11, bb2, 0.0);
    }
    if (gap > 0.15 && has1 && has2) {
        q00_glow(ro, rd, mid, 0.25, vec3<f32>(0.5, 0.8, 1.0) * gap);
    }
}

fn map_01(p: vec3<f32>) -> vec2<f32> {
    return q00_none();
}

fn q01_cam() -> f32 { return -18.0 + T * 1.5; }

fn look_01() -> Look {
    let z = q01_cam();
    let a = T * 0.25 + 0.6;
    var l = q00_look(vec3<f32>(2.9 * cos(a), 2.9 * sin(a), z), vec3<f32>(0.0, 0.0, z + 5.0), vec3<f32>(0.02, 0.07, 0.14), vec3<f32>(0.0, 0.01, 0.03));
    l.fov = 1.15;
    return l;
}

fn vol_01(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    q00_begin(tmax);
    let z0 = -60.0 * Q01_RISE;
    let zc = q01_cam();
    // pairs from just behind the camera to 16 nm ahead
    let i0 = max(i32(floor((zc - 1.5 - z0) / Q01_RISE)), 0);
    for (var k = 0; k < 56; k++) {
        let i = i0 + k;
        if (i >= 119) { break; }
        let fi = f32(i);
        let c = vec3<f32>(0.0, 0.0, z0 + fi * Q01_RISE);
        if (q00_near(ro, rd, c) > 1.45) { continue; }
        let b = D(i * 2);
        let y = D(i * 2 + 1);
        let gap = clamp(y, 0.0, 3.0) * 0.1 * 4.0;
        q01_pair(ro, rd, q01_ends(fi, z0, 0.0), q01_ends(fi + 1.0, z0, 0.0), b, 3.0 - b, gap, true, true, smoothstep(0.8, 2.0, y) * 0.8, Q01_BB, Q01_BB);
    }
    return q00_end(rd, vec3<f32>(0.0, 0.015, 0.04), 0.07);
}
