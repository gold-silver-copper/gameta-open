// A pendulum on a stand, swinging in the plane z = 0: the pivot at (0, D(4), 0), the
// string D(0) long (drawn the same length whatever the model's; a rule on the post marks
// the model's metre, D(5) scene units), the brass bob at the model's angle D(1) (rad from
// hanging straight down, +x positive), the angle it was let go at D(2) dashed, with the
// arc it swings over between; the small-swing oscillator's bob as a violet ring at D(3).

fn pend_at(a: f32) -> vec3<f32> {
    return vec3<f32>(D(0) * sin(a), D(4) - D(0) * cos(a), 0.0);
}

fn map_pendulum(p: vec3<f32>) -> vec2<f32> {
    let top = D(4);
    let pivot = vec3<f32>(0.0, top, 0.0);
    // The stand: a base, a post at the back, an arm out over the pivot.
    var o = U2(sd_rbox(p - vec3<f32>(0.0, -0.06, -0.5), vec3<f32>(1.0, 0.06, 0.35), 0.02), 0.0);
    o = un(o, U2(sd_rbox(p - vec3<f32>(0.0, top * 0.5, -0.55), vec3<f32>(0.05, top * 0.5 + 0.06, 0.05), 0.01), 0.0));
    o = un(o, U2(sd_capsule(p, vec3<f32>(0.0, top + 0.03, -0.55), vec3<f32>(0.0, top + 0.03, 0.08), 0.035), 0.0));
    // The rule on the post: a tick every tenth of the model's metre, longer each half.
    let m = D(5);
    let q = p - vec3<f32>(0.08, 0.0, -0.5);
    let k = round((top - q.y) / (m * 0.1));
    if (k >= 0.0 && k <= 10.0 && (top - k * m * 0.1) > 0.02) {
        let w = select(0.03, 0.06, k == 5.0 || k == 10.0 || k == 0.0);
        o = un(o, U2(sd_box(q - vec3<f32>(w, top - k * m * 0.1, 0.0), vec3<f32>(w, 0.006, 0.01)), 18.0));
    }
    // The string and the bob.
    let bob = pend_at(D(1));
    o = un(o, U2(sd_capsule(p, pivot, bob, 0.006), 13.0));
    o = un(o, U2(sd_sphere(p - bob, 0.11), 2.0));
    o = un(o, U2(sd_sphere(p - pivot, 0.025), 13.0));
    // Where it was let go: the string's line dashed.
    let go = pend_at(D(2));
    let u = go - pivot;
    let h = clamp(dot(p - pivot, u) / dot(u, u), 0.0, 1.0);
    let dash = abs(fract(h * 12.0) - 0.5) - 0.22;
    let line = max(length(p - pivot - u * h) - 0.006, dash * D(0) / 12.0);
    o = un(o, U2(line, 13.0));
    // The small-swing oscillator's bob: a ring round where it would be.
    let small = pend_at(D(3));
    o = un(o, U2(sd_torus((p - small).xzy, 0.15, 0.012), 3.0));
    return o;
}

fn paint_pendulum(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

// The arc it swings over, faint gold in the plane of the swing.
fn vol_pendulum(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (abs(rd.z) < 1e-5) { return vec4<f32>(0.0); }
    let t = -ro.z / rd.z;
    if (t <= 0.0 || t > tmax) { return vec4<f32>(0.0); }
    let q = (ro + rd * t).xy - vec2<f32>(0.0, D(4));
    let a = atan2(q.x, -q.y);
    if (abs(a) > abs(D(2))) { return vec4<f32>(0.0); }
    let d = abs(length(q) - D(0));
    return vec4<f32>(lin(INK_GOLD) * exp(-d * d / 0.00004) * 0.5, 0.0);
}
