// Scene 09 (stern): a cutaway star (s09.rs). A wedge is cut out; on its
// faces the radiative zone glows orange round the white core, and the
// outer third turns in convection rolls whose speed is the sim's
// mixing-length velocity, driven by the fusion power diffusing out. In the
// hollow core the sim's nuclei fly: protons red, deuterons orange, ³He
// cyan, ⁴He white. Each reaction flashes; each pp step's neutrino leaves
// straight through the star.

const N09_R: f32 = 3.0;

fn map_09(p: vec3<f32>) -> vec2<f32> {
    let s = length(p) - N09_R;
    var d = max(s, min(p.x, p.z));
    d = max(d, -(length(p) - 0.95));
    return U2(d, 8.0);
}

fn look_09() -> Look {
    let a = 0.78 + 0.25 * sin(T * 0.07);
    let r = mix(9.5, 6.5, smoothstep(0.0, 16.0, T));
    var l = look_default(vec3<f32>(r * sin(a), 2.6, r * cos(a)), vec3<f32>(0.0, -0.2, 0.0));
    l.fov = 0.9;
    l.top = vec3<f32>(0.0);
    l.bottom = vec3<f32>(0.0);
    return l;
}

fn n09_face(q: vec3<f32>) -> vec3<f32> {
    let r = length(q);
    let ph = D(641);
    if (r > N09_R - 0.03) {
        // the photosphere: granules rising and sinking with the convection
        let g = q * 3.0;
        let n = sin(g.x * 3.1 + ph * 2.0) * sin(g.y * 2.7 - ph * 1.7) * sin(g.z * 3.3 + ph * 1.3);
        let limb = 0.7 + 0.3 * n;
        return vec3<f32>(2.2, 1.1, 0.35) * limb;
    }
    if (r < 0.97) { return vec3<f32>(3.0, 2.7, 2.0); }
    // on a cut face: which face, and the coordinate along it
    let u = select(q.x, q.z, abs(q.x) < abs(q.z));
    let along = atan2(q.y, max(abs(u), 1e-3));
    var c = mix(vec3<f32>(3.0, 2.2, 1.0), vec3<f32>(1.6, 0.55, 0.12), smoothstep(0.95, 2.1, r));
    if (r > 2.1) {
        // convection rolls: a stream function, cells of alternating sense
        let x = (r - 2.1) / (N09_R - 2.1);
        let rolls = 9.0;
        let psi = sin(PI * x) * sin(along * rolls + ph * select(1.0, -1.0, fract(along * rolls / TAU) > 0.5));
        let up = cos(PI * x) * cos(along * rolls + ph);
        c = mix(vec3<f32>(1.3, 0.4, 0.08), vec3<f32>(2.2, 1.0, 0.3), 0.5 + 0.5 * up);
        c *= 0.8 + 0.2 * sin(psi * 12.0 + ph * 3.0);
    } else {
        // the radiative zone: photons random-walking out, a fine shimmer
        let h = hash(floor(q * 40.0) + floor(T * 8.0));
        c *= 0.9 + 0.2 * h;
    }
    return c;
}

fn vol_09(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    if (tmax < 59.0) {
        c = n09_face(ro + rd * tmax);
        a = 1.0;
    }
    // the corona round the disc
    let d0 = n00_pt(ro, rd, vec3<f32>(0.0), 60.0);
    if (tmax >= 59.0) { c += vec3<f32>(1.0, 0.5, 0.2) * exp(-max(d0 - N09_R, 0.0) * 2.0) * 0.5; }
    let n = i32(D(640));
    let core = n00_pt(ro, rd, vec3<f32>(0.0), tmax);
    if (core < 1.0) {
        for (var i = 0; i < 160; i++) {
            if (i >= n) { break; }
            let p = vec3<f32>(D(i * 4), D(i * 4 + 1), D(i * 4 + 2));
            let k = D(i * 4 + 3);
            let d = n00_pt(ro, rd, p, tmax);
            if (d > 0.3) { continue; }
            var col = vec3<f32>(1.6, 0.25, 0.15);
            var r = 0.018;
            if (k > 0.5) { col = vec3<f32>(1.6, 0.8, 0.2); r = 0.024; }
            if (k > 1.5) { col = vec3<f32>(0.3, 1.4, 1.6); r = 0.03; }
            if (k > 2.5) { col = vec3<f32>(2.0, 2.0, 2.0); r = 0.038; }
            c += col * n00_glow(d, r) * 1.2;
        }
    }
    let nr = i32(D(644));
    for (var i = 0; i < 24; i++) {
        if (i >= nr) { break; }
        let b = 1024 + i * 8;
        let p = vec3<f32>(D(b), D(b + 1), D(b + 2));
        let age = D(b + 4);
        if (age > 4.0) { continue; }
        let d = n00_pt(ro, rd, p, tmax);
        c += vec3<f32>(2.0, 1.9, 1.5) * exp(-age * 5.0) * n00_glow(d, 0.06) * 2.0;
        if (D(b + 3) < 0.5) {
            let dir = vec3<f32>(D(b + 5), D(b + 6), D(b + 7));
            let end = p + dir * min(age * 8.0, 20.0);
            let tail = p + dir * max(age * 8.0 - 3.0, 0.0);
            let h = n00_seg(ro, rd, tail, end);
            c += vec3<f32>(0.6, 1.0, 1.4) * n00_glow(h.x, 0.01) * exp(-age * 0.6) * 1.2;
        }
    }
    return vec4<f32>(c, a);
}
