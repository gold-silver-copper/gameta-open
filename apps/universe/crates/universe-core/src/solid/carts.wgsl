// Two gliders on an air track, to one scale along the track: the track's top at y = 0,
// from x = -D(0) to D(0) (a rule mark every D(1) scene units); the first glider's body
// centred at x = D(2), the second's at D(3), each body D(4) half long; on the first's
// nose a bumper from its body's face to the bumper's tip at x = D(5) (a spring when
// D(6) = 1, a stiff coupler when D(6) = 0); D(7), D(8) brass blocks on each; over each
// its momentum as an arrow D(9), D(10) long (signed, along x); over the centre of mass at
// x = D(11) the momentum of both, D(12) long.

const CARTS_BODY_Y: f32 = 0.048;

fn carts_arrow(p: vec3<f32>, a: vec3<f32>, d: vec3<f32>) -> f32 {
    let l = length(d);
    if (l < 0.02) { return 1e3; }
    let u = d / l;
    let head = min(0.08, l * 0.45);
    let neck = a + d - u * head;
    let shaft = sd_capsule(p, a, neck, 0.011);
    let q = p - neck;
    let h = dot(q, u);
    let across = length(q - u * h);
    let cone = max(across - 0.035 * (1.0 - clamp(h / head, 0.0, 1.0)), max(-h, h - head));
    return min(shaft, cone * 0.7);
}

// A coil along x from a to b (a.x < b.x), radius r, wire w, n turns.
fn carts_coil(p: vec3<f32>, a: vec3<f32>, b: f32, r: f32, w: f32, n: f32) -> f32 {
    let q = p - a;
    let len = max(b - a.x, 0.004);
    let pitch = len / n;
    let ang = atan2(q.z, q.y) / TAU;
    let s = q.x - ang * pitch;
    let k = s - pitch * round(s / pitch);
    let coil = length(vec2<f32>(length(q.yz) - r, k)) - w;
    let ends = max(-q.x, q.x - len);
    return max(coil * 0.5, ends);
}

fn carts_glider(p: vec3<f32>, cx: f32, half: f32, blocks: f32, mat: f32) -> vec2<f32> {
    let q = p - vec3<f32>(cx, CARTS_BODY_Y, 0.0);
    // The body riding on its air: a saddle over the track's top.
    let body = sd_rbox(q, vec3<f32>(half, 0.03, 0.07), 0.01);
    let saddle = sd_box(q - vec3<f32>(0.0, -0.045, 0.0), vec3<f32>(half + 0.01, 0.03, 0.05));
    var o = U2(max(body, -saddle), mat);
    // Brass blocks, one for each half kilogram, in two columns.
    let n = i32(blocks + 0.5);
    for (var j = 0; j < 8; j++) {
        if (j >= n) { break; }
        let col = f32(j % 2) - 0.5;
        let row = f32(j / 2);
        let c = vec3<f32>(col * half * 0.95, 0.042 + row * 0.033, 0.0);
        o = un(o, U2(sd_rbox(q - c, vec3<f32>(half * 0.44, 0.0145, 0.05), 0.004), 2.0));
    }
    return o;
}

fn map_carts(p: vec3<f32>) -> vec2<f32> {
    let reach = D(0);
    // The track: a hollow beam with a row of air holes along its top, end stops, two stands.
    var beam = sd_rbox(p - vec3<f32>(0.0, -0.035, 0.0), vec3<f32>(reach + 0.06, 0.035, 0.05), 0.006);
    let hx = p.x - 0.03 * round(p.x / 0.03);
    let hole = length(vec2<f32>(hx, abs(p.z) - 0.022)) - 0.0045;
    beam = max(beam, -max(hole, -p.y - 0.01));
    var o = U2(beam, 13.0);
    for (var s = -1; s <= 1; s += 2) {
        let e = vec3<f32>(f32(s) * (reach + 0.05), 0.04, 0.0);
        o = un(o, U2(sd_rbox(p - e, vec3<f32>(0.012, 0.045, 0.06), 0.004), 11.0));
        let leg = vec3<f32>(f32(s) * reach * 0.8, -0.24, 0.0);
        o = un(o, U2(sd_rbox(p - leg, vec3<f32>(0.02, 0.17, 0.02), 0.004), 0.0));
        o = un(o, U2(sd_rbox(p - leg - vec3<f32>(0.0, -0.17, 0.0), vec3<f32>(0.1, 0.012, 0.12), 0.004), 0.0));
    }
    // The rule: a mark on the track's front face every metre.
    let step = D(1);
    let mx = clamp(round(p.x / step) * step, -reach, reach);
    let mark = sd_box(p - vec3<f32>(mx, -0.02, 0.051), vec3<f32>(0.003, 0.018, 0.003));
    o = un(o, U2(mark, 18.0));
    // The floor.
    o = un(o, U2(sd_box(p - vec3<f32>(0.0, -0.44, 0.0), vec3<f32>(reach + 1.0, 0.02, 1.2)), 0.0));
    // The gliders.
    let half = D(4);
    o = un(o, carts_glider(p, D(2), half, D(7), 19.0));
    o = un(o, carts_glider(p, D(3), half, D(8), 20.0));
    // The bumper on the first's nose: a coil to a plate, or a stiff coupler.
    let base = vec3<f32>(D(2) + half, CARTS_BODY_Y, 0.0);
    let tip = D(5);
    if (D(6) > 0.5) {
        o = un(o, U2(carts_coil(p, base, tip - 0.006, 0.016, 0.0035, 6.0), 22.0));
        o = un(o, U2(sd_cyl((p - vec3<f32>(tip - 0.003, CARTS_BODY_Y, 0.0)).yxz, 0.024, 0.003), 13.0));
    } else {
        o = un(o, U2(sd_capsule(p, base, vec3<f32>(tip, CARTS_BODY_Y, 0.0), 0.008), 13.0));
    }
    // Each glider's momentum over it, and the momentum of both over the centre of mass.
    let up = 0.34;
    o = un(o, U2(carts_arrow(p, vec3<f32>(D(2), up, 0.0), vec3<f32>(D(9), 0.0, 0.0)), 19.0));
    o = un(o, U2(carts_arrow(p, vec3<f32>(D(3), up, 0.0), vec3<f32>(D(10), 0.0, 0.0)), 20.0));
    let cm = vec3<f32>(D(11), up + 0.17, 0.0);
    o = un(o, U2(carts_arrow(p, cm, vec3<f32>(D(12), 0.0, 0.0)), 18.0));
    o = un(o, U2(sd_sphere(p - cm, 0.016), 18.0));
    return o;
}

fn paint_carts(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_carts(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
