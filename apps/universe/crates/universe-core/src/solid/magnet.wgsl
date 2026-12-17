// Charges moving between the poles of a magnet. The field is upright (along y), down
// from the north pole above to the south pole below (the model's plane x, y laid as the
// scene's x, z, its field out of that plane pointing down here); the top pole's near half
// cut away. The charges move in the plane y = 0 between the poles, each where the model
// has it, with its path, its velocity (gold) and the force on it (pink), both as the
// model computes them.
// D(0) 1 one charge circling, 2 a mass spectrometer (a source and a landing plate along
// x at z = 0, its slit at x = D(5)). D(1) 1 while the field is on. D(2) the poles'
// radius, D(3) half the gap.
// D(4) charges; charge j from D(8 + 10 j): x, z, velocity x, z, force x, z (scene
// lengths), ink (1 warm, 2 blue, 3 orange), its sphere's radius, 1 once it has landed.
// D(30) points a path, D(31) paths; path j's points from D(40 + 240 j), x then z.

fn mag_charge(j: i32) -> vec3<f32> { return vec3<f32>(D(8 + 10 * j), 0.0, D(9 + 10 * j)); }

fn mag_ink(code: f32) -> vec3<f32> {
    if (code < 1.5) { return lin(INK_WARM); }
    if (code < 2.5) { return lin(INK_COOL); }
    return lin(vec3<f32>(1.0, 0.62, 0.42));
}

// An arrow from a along d: a shaft and a cone.
fn mag_arrow(p: vec3<f32>, a: vec3<f32>, d: vec3<f32>, r: f32) -> f32 {
    let l = length(d);
    if (l < 0.02) { return 1e3; }
    let u = d / l;
    let head = min(0.14, l * 0.5);
    let tip = a + d;
    let neck = tip - u * head;
    let o = sd_capsule(p, a, neck, r);
    // The cone: distance along and across the axis from the tip.
    let q = p - neck;
    let h = dot(q, u);
    let across = length(q - u * h);
    let w = r * 3.2 * (1.0 - clamp(h / head, 0.0, 1.0));
    let cone = max(across - w, max(-h, h - head));
    return min(o, cone * 0.7);
}

fn map_magnet(p: vec3<f32>) -> vec2<f32> {
    let pr = D(2);
    let gap = D(3);
    // The poles: iron cylinders.
    let top = p - vec3<f32>(0.0, gap + 0.22, 0.0);
    let bot = p - vec3<f32>(0.0, -gap - 0.22, 0.0);
    var o = U2(max(sd_cyl(top, pr, 0.2), p.z), 0.0);
    o = un(o, U2(sd_cyl(bot, pr, 0.2), 0.0));
    // A coloured rim round each face: north red above, south blue below.
    o = un(o, U2(max(sd_torus(p - vec3<f32>(0.0, gap + 0.03, 0.0), pr - 0.03, 0.025), p.z), 20.0));
    o = un(o, U2(sd_torus(p - vec3<f32>(0.0, -gap - 0.03, 0.0), pr - 0.03, 0.025), 19.0));
    // The yoke behind, joining them.
    let back = -pr - 0.25;
    o = un(o, U2(sd_rbox(p - vec3<f32>(0.0, 0.0, back), vec3<f32>(0.4, gap + 0.42, 0.2), 0.03), 0.0));
    o = un(o, U2(sd_rbox(top - vec3<f32>(0.0, 0.1, back * 0.5), vec3<f32>(0.4, 0.1, -back * 0.5), 0.03), 0.0));
    o = un(o, U2(sd_rbox(bot - vec3<f32>(0.0, -0.1, back * 0.5), vec3<f32>(0.4, 0.1, -back * 0.5), 0.03), 0.0));
    // The spectrometer's plate along x at z = 0, its slit at the origin.
    if (D(0) > 1.5) {
        let s = p - vec3<f32>(D(5), 0.0, 0.0);
        let plate = sd_box(s - vec3<f32>(1.25, 0.0, -0.06), vec3<f32>(1.55, 0.16, 0.04));
        let slit = sd_box(s - vec3<f32>(0.0, 0.0, -0.06), vec3<f32>(0.035, 0.2, 0.08));
        o = un(o, U2(max(plate, -slit), 13.0));
        // The ion source behind the slit.
        o = un(o, U2(sd_rbox(s - vec3<f32>(0.0, 0.0, -0.3), vec3<f32>(0.1, 0.1, 0.18), 0.02), 0.0));
    }
    // The charges and their arrows.
    let n = i32(D(4));
    for (var j = 0; j < 2; j++) {
        if (j >= n) { break; }
        let c = mag_charge(j);
        let b = 10 * j;
        o = un(o, U2(sd_sphere(p - c, D(15 + b)), 16.0));
        if (D(16 + b) < 0.5) {
            let v = vec3<f32>(D(10 + b), 0.0, D(11 + b));
            let f = vec3<f32>(D(12 + b), 0.0, D(13 + b));
            o = un(o, U2(mag_arrow(p, c, v, 0.018), 18.0));
            o = un(o, U2(mag_arrow(p, c, f, 0.018), 3.0));
        }
    }
    return o;
}

fn paint_magnet(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_magnet(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let pr = D(2);
    let gap = D(3);
    // The field: faint upright lines between the poles, while it is on.
    if (D(1) > 0.5) {
        let violet = lin(INK_VIOLET);
        for (var i = -3; i <= 3; i++) {
            for (var k = -3; k <= 3; k++) {
                let at = vec2<f32>(f32(i), f32(k)) * pr * 0.27;
                if (length(at) > pr * 0.92) { continue; }
                // The ray's nearest approach to the upright line through at.
                let w = ro.xz - at;
                let a = dot(rd.xz, rd.xz);
                if (a < 1e-6) { continue; }
                let t = clamp(-dot(w, rd.xz) / a, 0.0, tmax);
                let q = ro + rd * t;
                if (abs(q.y) > gap) { continue; }
                let d = length(q.xz - at);
                c += violet * exp(-d * d / 0.00006) * 0.25;
            }
        }
    }
    // Each charge's path, glowing in the plane y = 0.
    if (abs(rd.y) > 1e-5) {
        let t = -ro.y / rd.y;
        if (t > 0.0 && t < tmax) {
            let q = (ro + rd * t).xz;
            let m = i32(D(30));
            let paths = i32(D(31));
            for (var j = 0; j < 2; j++) {
                if (j >= paths) { break; }
                var best = 1e3;
                let base = 40 + 240 * j;
                for (var i = 0; i + 1 < m; i++) {
                    let a = vec2<f32>(D(base + 2 * i), D(base + 2 * i + 1));
                    let b = vec2<f32>(D(base + 2 * i + 2), D(base + 2 * i + 3));
                    let ab = b - a;
                    let h = clamp(dot(q - a, ab) / max(dot(ab, ab), 1e-9), 0.0, 1.0);
                    best = min(best, length(q - a - ab * h));
                }
                c += mag_ink(D(14 + 10 * j)) * (exp(-best * best / 0.00012) * 1.2 + exp(-best * best / 0.004) * 0.12);
            }
        }
    }
    return vec4<f32>(c, 0.0);
}
