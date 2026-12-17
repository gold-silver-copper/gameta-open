// A body on a spring pushed in rhythm, along x at y = 0: a motor's wheel at x = D(4)
// turned to the push's angle D(0) (a mark along it), its pin D(5) off the middle driving
// the spring's far end to x = D(1); the spring from there to the body at x = D(2) riding
// a rail; gold rules at x = D(6) ± D(3) where the law puts the swing's ends (none when
// D(3) = 0).

fn res_coil(p: vec3<f32>, a: f32, b: f32, r: f32, w: f32, n: f32) -> f32 {
    let q = p - vec3<f32>(a, 0.0, 0.0);
    let len = max(b - a, 0.004);
    let pitch = len / n;
    let ang = atan2(q.z, q.y) / TAU;
    let s = q.x - ang * pitch;
    let k = s - pitch * round(s / pitch);
    let coil = length(vec2<f32>(length(q.yz) - r, k)) - w;
    return max(coil * 0.5, max(-q.x, q.x - len));
}

fn map_resonance(p: vec3<f32>) -> vec2<f32> {
    let wheel = D(4);
    // The rail under the body, its feet, the floor.
    var o = U2(sd_capsule(p, vec3<f32>(wheel + 0.3, -0.13, 0.0), vec3<f32>(D(6) + 1.3, -0.13, 0.0), 0.015), 13.0);
    o = un(o, U2(sd_box(p - vec3<f32>(D(6), -0.3, 0.0), vec3<f32>(1.5 + (D(6) - wheel) * 0.5, 0.02, 0.7)), 0.0));
    // The motor's housing and its wheel, facing the viewer, turned to the push's angle.
    o = un(o, U2(sd_rbox(p - vec3<f32>(wheel, -0.08, -0.12), vec3<f32>(0.2, 0.22, 0.08), 0.02), 0.0));
    let c = p - vec3<f32>(wheel, 0.0, 0.0);
    let disc = sd_cyl(c.xzy, 0.16, 0.025);
    o = un(o, U2(disc, 13.0));
    let a = D(0);
    let dir = vec2<f32>(sin(a), -cos(a));
    let mark = sd_capsule(c, vec3<f32>(0.0, 0.0, 0.03), vec3<f32>(dir * 0.15, 0.03), 0.012);
    o = un(o, U2(mark, 18.0));
    let pin = vec3<f32>(dir * D(5), 0.04);
    o = un(o, U2(sd_sphere(c - pin, 0.02), 18.0));
    // The rod from the pin to the slider at the spring's far end.
    let hand = vec3<f32>(D(1), 0.0, 0.0);
    o = un(o, U2(sd_capsule(p, vec3<f32>(wheel, 0.0, 0.0) + pin, hand, 0.012), 13.0));
    o = un(o, U2(sd_rbox(p - hand, vec3<f32>(0.03, 0.08, 0.08), 0.01), 13.0));
    // The spring and the body on the rail.
    let body = D(2);
    o = un(o, U2(res_coil(p, D(1) + 0.03, body - 0.11, 0.05, 0.008, 12.0), 22.0));
    o = un(o, U2(sd_rbox(p - vec3<f32>(body, 0.0, 0.0), vec3<f32>(0.11, 0.11, 0.11), 0.015), 19.0));
    // The law's swing: gold rules either side of rest.
    if (D(3) > 0.0) {
        for (var s = -1; s <= 1; s += 2) {
            let x = D(6) + f32(s) * D(3);
            o = un(o, U2(sd_box(p - vec3<f32>(x, 0.02, -0.2), vec3<f32>(0.006, 0.18, 0.006)), 18.0));
        }
    }
    o = un(o, U2(sd_box(p - vec3<f32>(D(6), -0.1, -0.2), vec3<f32>(0.004, 0.04, 0.004)), 13.0));
    return o;
}

fn paint_resonance(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_resonance(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
