// Scene 05 (faltung): the HP chain on its lattice (s05.rs): hydrophobic H
// beads amber, polar P beads pale blue, the backbone between them, and a
// thread of light for every H-H contact the Monte Carlo has made.

// Glow along segment a-b, in front of the current hit.
fn q05_line(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32, col: vec3<f32>) {
    let ba = b - a;
    let oa = ro - a;
    let d = dot(rd, ba);
    let bb = dot(ba, ba);
    let e = dot(rd, oa);
    let f = dot(ba, oa);
    let s = clamp((f - d * e) / max(bb - d * d, 1e-5), 0.0, 1.0);
    let t = max(d * s - e, 0.0);
    if (t > q00_t) { return; }
    let dist = length(oa + rd * t - ba * s);
    q00_g += col * r * r / (dist * dist + r * r * 0.2) * 0.12;
}

fn map_05(p: vec3<f32>) -> vec2<f32> {
    return q00_none();
}

fn look_05() -> Look {
    let a = T * 0.18;
    var l = q00_look(vec3<f32>(8.5 * sin(a), 3.0 + 1.5 * sin(T * 0.1), 8.5 * cos(a)), vec3<f32>(0.0), vec3<f32>(0.04, 0.03, 0.09), vec3<f32>(0.0, 0.0, 0.015));
    l.fov = 1.0;
    return l;
}

fn vol_05(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    q00_begin(tmax);
    let n = i32(D(0));
    let hcol = vec3<f32>(1.0, 0.6, 0.15);
    let pcol = vec3<f32>(0.55, 0.75, 1.0);
    for (var i = 0; i < 48; i++) {
        if (i >= n) { break; }
        let o = 4 + i * 4;
        let c = vec3<f32>(D(o), D(o + 1), D(o + 2));
        if (q00_near(ro, rd, c) > 1.2) { continue; }
        let isH = D(o + 3) > 0.5;
        q00_sph(ro, rd, c, select(0.3, 0.38, isH), select(pcol, hcol, isH), select(0.05, 0.25, isH));
        if (i + 1 < n) {
            q00_cap(ro, rd, c, vec3<f32>(D(o + 4), D(o + 5), D(o + 6)), 0.1, vec3<f32>(0.85, 0.85, 0.9), 0.0);
        }
    }
    let m = i32(D(1));
    for (var k = 0; k < 60; k++) {
        if (k >= m) { break; }
        let a = i32(D(400 + k * 2));
        let b = i32(D(401 + k * 2));
        let pa = vec3<f32>(D(4 + a * 4), D(5 + a * 4), D(6 + a * 4));
        let pb = vec3<f32>(D(4 + b * 4), D(5 + b * 4), D(6 + b * 4));
        q05_line(ro, rd, pa, pb, 0.12, vec3<f32>(1.0, 0.7, 0.3) * (1.0 + M().w));
    }
    return q00_end(rd, vec3<f32>(0.01, 0.0, 0.03), 0.03);
}
