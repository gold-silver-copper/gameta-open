// Scene 10 (motor): kinesin (s10.rs) to scale, 1 unit 4 nm. The
// microtubule: 13 protofilaments of alpha (white) and beta (grey) tubulin,
// 4 nm each, 25 nm across. The two heads stand on the top protofilament
// 8 nm apart; the trailing one swings 16 nm over the other on each step,
// the head holding ATP glows. Up the stalk hangs the vesicle, jostling on
// its tether.

const Q10_S: f32 = 0.25;

fn map_10(p: vec3<f32>) -> vec2<f32> {
    let r = length(p.yz);
    if (r > 4.2) { return U2(r - 3.9, 0.0); }
    let s = sector(vec2<f32>(p.y, p.z), 13.0);
    let k = round(p.x);
    let q = vec3<f32>(p.x - k, s.x - 3.1, s.y);
    let d = length(q * vec3<f32>(1.0, 1.0, 0.9)) - 0.54;
    let beta = (i32(k) & 1) == 1;
    return U2(d, select(4.0, 13.0, beta));
}

fn q10_c() -> f32 { return (D(0) + D(1)) * 0.5 * Q10_S; }

fn look_10() -> Look {
    let x = q10_c();
    let a = 0.55 + 0.15 * sin(T * 0.2);
    var l = q00_look(vec3<f32>(x - 9.0 + 30.0 * sin(a) * 0.4, 11.0, 30.0 * cos(a)), vec3<f32>(x - 1.0, 10.0, 0.0), vec3<f32>(0.05, 0.06, 0.1), vec3<f32>(0.0, 0.005, 0.02));
    l.fov = 1.1;
    return l;
}

fn vol_10(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    q00_begin(tmax);
    let arc = D(2);
    let st = D(3);
    let lead = i32(D(4));
    let moved = i32(D(5));
    let j = vec3<f32>(q10_c(), 6.0, 0.0);
    let cargo = vec3<f32>(D(6) * Q10_S, 18.0 + 6.25 + D(7) * Q10_S * 0.3, D(8) * Q10_S);
    let body = vec3<f32>(0.35, 0.75, 1.0);
    for (var h = 0; h < 2; h++) {
        let up = select(0.0, arc * 2.2, h == moved);
        let c = vec3<f32>(D(h) * Q10_S, 4.15 + up, select(0.25, -0.25, h == 1));
        let atp = st > 0.5 && h == lead;
        q00_sph(ro, rd, c, 0.95, select(body, vec3<f32>(1.0, 0.85, 0.35), atp), select(0.15, 0.5, atp));
        q00_cap(ro, rd, c, j, 0.25, body * 0.8, 0.05);
    }
    q00_cap(ro, rd, j, cargo - vec3<f32>(0.0, 6.0, 0.0), 0.3, vec3<f32>(0.5, 0.8, 1.0), 0.05);
    q00_ghost(ro, rd, cargo, 6.25, vec3<f32>(0.6, 0.45, 0.3));
    q00_glow(ro, rd, j - vec3<f32>(0.0, 1.5, 0.0), 1.0, vec3<f32>(0.6, 0.9, 1.0) * M().w * 1.5);
    return q00_end(rd, vec3<f32>(0.01, 0.015, 0.04), 0.02);
}
