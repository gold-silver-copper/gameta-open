// A Venturi meter: a glass pipe along x from -1.5 to 1.5, its radius at D(0) places
// evenly along it D(16 + i), the liquid in it coloured by its speed there D(80 + i)
// (0 slowest, 1 fastest); D(2) tracers riding the liquid, tracer j at (D(144 + 3 j),
// D(145 + 3 j), D(146 + 3 j)); three upright glass gauge tubes standing on the pipe at
// x = D(10), D(11), D(12), the liquid in each up to y = D(3 + k) when D(6 + k) = 1; a
// gold ring round the pipe where the stepping has got to, x = D(9).

fn vent_r(x: f32) -> f32 {
    let n = i32(D(0));
    let u = clamp((x + 1.5) / 3.0, 0.0, 1.0) * f32(n - 1);
    let i = min(i32(floor(u)), n - 2);
    return mix(D(16 + i), D(17 + i), u - f32(i));
}

fn vent_v(x: f32) -> f32 {
    let n = i32(D(0));
    let u = clamp((x + 1.5) / 3.0, 0.0, 1.0) * f32(n - 1);
    let i = min(i32(floor(u)), n - 2);
    return mix(D(80 + i), D(81 + i), u - f32(i));
}

fn map_venturi(p: vec3<f32>) -> vec2<f32> {
    // Flanges at the pipe's ends, the stand under it, the floor.
    var o = U2(sd_box(p - vec3<f32>(0.0, -0.95, 0.0), vec3<f32>(2.4, 0.03, 1.4)), 0.0);
    for (var s = -1; s <= 1; s += 2) {
        let e = vec3<f32>(f32(s) * 1.5, 0.0, 0.0);
        let q = p - e;
        o = un(o, U2(sd_cyl(q.yxz, vent_r(f32(s) * 1.5) + 0.05, 0.03), 13.0));
        o = un(o, U2(sd_box(q - vec3<f32>(0.0, -0.6, 0.0), vec3<f32>(0.03, 0.33, 0.12)), 0.0));
    }
    // The gold ring where the stepping has got to.
    let at = p - vec3<f32>(D(9), 0.0, 0.0);
    o = un(o, U2(sd_torus(at.yxz, vent_r(D(9)) + 0.012, 0.009), 18.0));
    // The tracers in the liquid.
    let m = i32(D(2));
    let pipe = max(length(p.yz) - 0.3, abs(p.x) - 1.55);
    if (pipe < o.x) {
        for (var j = 0; j < 48; j++) {
            if (j >= m) { break; }
            let c = vec3<f32>(D(144 + 3 * j), D(145 + 3 * j), D(146 + 3 * j));
            o = un(o, U2(sd_sphere(p - c, 0.022), 2.0));
        }
    }
    // The gauge tubes: a ring at the top, two rods behind, the liquid inside up to its level.
    for (var k = 0; k < 3; k++) {
        let x = D(10 + k);
        let foot = vent_r(x);
        let top = 1.45;
        let q = p - vec3<f32>(x, 0.0, 0.0);
        o = un(o, U2(sd_torus(q - vec3<f32>(0.0, top, 0.0), 0.06, 0.008), 13.0));
        let rods = vec3<f32>(abs(q.x) - 0.06, q.y - (foot + top) * 0.5, q.z + 0.03);
        o = un(o, U2(sd_cyl(rods, 0.006, (top - foot) * 0.5), 13.0));
        if (D(6 + k) > 0.5) {
            let h = max(D(3 + k), foot + 0.01);
            let col = sd_cyl(q - vec3<f32>(0.0, (foot + h) * 0.5, 0.0), 0.05, (h - foot) * 0.5);
            o = un(o, U2(col, 19.0));
        }
    }
    return o;
}

fn paint_venturi(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_venturi(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    // The span of the ray inside the pipe's widest cylinder, cut at its ends.
    let rmax = 0.32;
    let a = dot(rd.yz, rd.yz);
    let b = dot(ro.yz, rd.yz);
    let c = dot(ro.yz, ro.yz) - rmax * rmax;
    let h = b * b - a * c;
    if (h < 0.0 || a < 1e-8) { return vec4<f32>(0.0); }
    let s = sqrt(h);
    var t0 = (-b - s) / a;
    var t1 = (-b + s) / a;
    if (abs(rd.x) > 1e-6) {
        let ta = (-1.5 - ro.x) / rd.x;
        let tb = (1.5 - ro.x) / rd.x;
        t0 = max(t0, min(ta, tb));
        t1 = min(t1, max(ta, tb));
    }
    t0 = max(t0, 0.0);
    t1 = min(t1, tmax);
    if (t1 <= t0) { return vec4<f32>(0.0); }
    var g = vec3<f32>(0.0);
    var alpha = 0.0;
    let steps = 32;
    let dt = (t1 - t0) / f32(steps);
    var was_in = false;
    for (var i = 0; i < steps; i++) {
        let q = ro + rd * (t0 + (f32(i) + 0.5) * dt);
        let rr = length(q.yz);
        let r = vent_r(q.x);
        let inside = rr < r;
        // The glass wall where the ray crosses it.
        if (inside != was_in && i > 0) {
            g += vec3<f32>(0.5, 0.6, 0.75) * 0.08 * (1.0 - alpha);
        }
        was_in = inside;
        if (inside) {
            let v = vent_v(q.x);
            let col = mix(lin(INK_COOL), lin(INK_HOT), v * v);
            let k = 1.0 - exp(-2.2 * dt);
            g += col * 0.9 * k * (1.0 - alpha);
            alpha += k * 0.55 * (1.0 - alpha);
        }
    }
    return vec4<f32>(g, alpha);
}
