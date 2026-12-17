// Why cells are small: a flat cell on a dish, FC_UM world units a µm, its
// radius D(1) µm, its top cut away to see in; the middle, where each particle
// starts, marked gold; the D(0) particles at their places, D(16 + 2i) and
// D(17 + 2i) (µm from the middle), each as large as the particle, D(2) µm;
// a bar of 1 µm in front.

const FC_UM: f32 = 0.25;
const FC_TOP: f32 = 0.14;
const FC_AT: i32 = 16;

fn map_flatcell(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.06, 0.0);
    let r = D(1) * FC_UM;
    // A flattened dome, its top cut off at FC_TOP: the membrane round a thin floor.
    let e = length(p / vec3<f32>(r + 0.06, 0.32, r + 0.06)) - 1.0;
    let dome = max(abs(e) * min(r, 0.32) - 0.025, p.y - FC_TOP);
    o = un(o, U2(max(dome, -p.y - 0.05), 6.0));
    o = un(o, U2(max(length(p.xz) - r, abs(p.y + 0.03) - 0.02), 6.0));
    // The middle.
    o = un(o, U2(sd_torus(p - vec3<f32>(0.0, 0.0, 0.0), 0.05, 0.012), 2.0));
    // A bar 1 µm long in front.
    let bar = vec3<f32>(-0.5 * FC_UM, -0.02, D(1) * FC_UM + 0.3);
    o = un(o, U2(sd_capsule(p, bar, bar + vec3<f32>(FC_UM, 0.0, 0.0), 0.015), 30.0));
    return o;
}

fn vol_flatcell(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let n = i32(D(0));
    let rp = max(D(2) * FC_UM, 0.012);
    var tb = tmax;
    var hit = vec3<f32>(0.0);
    let reach = ball(ro, rd, vec3<f32>(0.0), D(1) * FC_UM + 0.3);
    if (reach.y < max(reach.x, 0.0)) { return vec4<f32>(0.0); }
    for (var i = 0; i < n; i++) {
        let c = vec3<f32>(D(FC_AT + 2 * i) * FC_UM, 0.04, D(FC_AT + 2 * i + 1) * FC_UM);
        let s = ball(ro, rd, c, rp);
        if (s.y >= s.x && s.x > 0.0 && s.x < tb) {
            tb = s.x;
            hit = normalize(ro + rd * s.x - c);
        }
    }
    if (tb >= tmax) { return vec4<f32>(0.0); }
    let lit = 0.35 + 0.65 * max(dot(hit, normalize(KEY)), 0.0);
    return vec4<f32>(lin(INK_COOL) * lit * 1.3, 1.0);
}

fn paint_flatcell(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
