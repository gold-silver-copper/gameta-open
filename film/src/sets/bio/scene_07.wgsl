// Scene 07 (wachstum): Gray-Scott on a living surface (s07.rs). The grid
// is wrapped round the creature's body: 128 cells around (the angle about
// its long axis x), 64 from head (x = +2.2) to tail (x = -2.2). Where the
// activator B is high the skin is dark and raised a little, elsewhere
// ochre: spots on the head, labyrinth stripes down the flank, as the feed
// and kill rates change along it.

fn b07_b(x: f32, ang: f32) -> f32 {
    let fi = fract(ang / TAU + 1.0) * 128.0 - 0.5;
    let fj = clamp((2.2 - x) / 4.4, 0.0, 1.0) * 63.0;
    let i0 = i32(floor(fi));
    let j0 = i32(floor(fj));
    let w = vec2<f32>(fract(fi), fract(fj));
    let i1 = (i0 + 1 + 128) % 128;
    let ia = (i0 + 128) % 128;
    let j1 = min(j0 + 1, 63);
    let a = D(j0 * 128 + ia);
    let b = D(j0 * 128 + i1);
    let c = D(j1 * 128 + ia);
    let d = D(j1 * 128 + i1);
    return mix(mix(a, b, w.x), mix(c, d, w.x), w.y);
}

fn b07_r(x: f32) -> f32 {
    // the body's radius: a head, a fat trunk, a long tapering tail
    let s = clamp((x + 2.4) / 4.8, 0.0, 1.0);
    return 0.55 * pow(s, 0.6) * pow(1.0 - s, 0.35) * 1.6 + 0.02;
}

fn map_07(p0: vec3<f32>) -> vec2<f32> {
    var res = U2(p0.y + 0.75, 6.0);
    // the body sways as it swims
    var p = p0;
    p.z -= 0.18 * sin(p.x * 1.4 - T * 1.6) * smoothstep(1.5, -2.0, p.x);
    let bound = sd_box(p, vec3<f32>(2.5, 0.7, 0.75));
    if (bound > res.x) { return res; }
    let rr = b07_r(p.x);
    let ang = atan2(p.z, p.y);
    var d = (length(p.yz * vec2<f32>(1.0, 0.85)) - rr) * 0.75;
    d = max(d, abs(p.x) - 2.4);
    if (d < 0.1) {
        let b = b07_b(p.x, ang);
        d -= 0.035 * smoothstep(0.1, 0.35, b);
        let m = select(12.0, 2.0, b > 0.22);
        res = un(res, U2(d, m));
    } else {
        res = un(res, U2(d - 0.04, 12.0));
    }
    // the eyes
    let e = vec3<f32>(1.75, 0.16, 0.0);
    let eye = min(length(p - e - vec3<f32>(0.0, 0.0, 0.2)), length(p - e + vec3<f32>(0.0, 0.0, 0.2))) - 0.07;
    res = un(res, U2(eye, 7.0));
    return res;
}

fn look_07() -> Look {
    let a = T * 0.12 + 0.3;
    var l = look_default(vec3<f32>(4.6 * sin(a), 2.0, 4.6 * cos(a)), vec3<f32>(0.0, 0.0, 0.0));
    l.top = vec3<f32>(0.05, 0.08, 0.06);
    l.bottom = vec3<f32>(0.0, 0.01, 0.0);
    l.key = normalize(vec3<f32>(0.5, 0.9, 0.3));
    l.fov = 0.9;
    return l;
}

fn vol_07(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    return vec4<f32>(0.0);
}
