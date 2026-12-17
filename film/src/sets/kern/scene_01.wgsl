// Scene 01 (atomkern): calcium-40 as a liquid drop (s01.rs): twenty red
// protons and twenty grey neutrons, each a sphere at its simulated place,
// jostling and ringing in quadrupole vibrations. A faint halo of the
// strong force round the drop, brighter on each kick.

fn map_01(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 1.6, 2.0);
    let c = vec3<f32>(0.0, 0.1, 0.0);
    let bound = length(p - c) - (M1().x + 0.22);
    if (bound > res.x) { return res; }
    var dp = 1e3;
    var dn = 1e3;
    for (var i = 0; i < 40; i++) {
        let q = vec3<f32>(D(i * 4), D(i * 4 + 1), D(i * 4 + 2)) + c;
        let d = length(p - q) - 0.165;
        if (D(i * 4 + 3) > 0.5) { dp = min(dp, d); } else { dn = min(dn, d); }
    }
    res = un(res, U2(dp, 3.0));
    res = un(res, U2(dn, 0.0));
    return res;
}

fn look_01() -> Look {
    let a = T * 0.15;
    var l = look_default(vec3<f32>(3.1 * sin(a), 1.0 + 0.4 * sin(T * 0.2), 3.1 * cos(a)), vec3<f32>(0.0, 0.1, 0.0));
    l.fov = 0.9;
    l.top = vec3<f32>(0.05, 0.04, 0.05);
    l.bottom = vec3<f32>(0.005);
    l.key = normalize(vec3<f32>(0.5, 0.9, 0.3));
    return l;
}

fn vol_01(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let c = vec3<f32>(0.0, 0.1, 0.0);
    let d = n00_pt(ro, rd, c, 60.0);
    let r = M1().x + 0.1;
    let e = M().w;
    let halo = exp(-max(d - r * 0.8, 0.0) * 4.0) * (0.05 + 0.25 * e);
    let ring = exp(-pow((d - r - e * 0.0 - (1.0 - e) * 1.5) * 6.0, 2.0)) * e * 0.4;
    return vec4<f32>(vec3<f32>(1.0, 0.6, 0.35) * halo + vec3<f32>(0.7, 0.8, 1.0) * ring, 0.0);
}
