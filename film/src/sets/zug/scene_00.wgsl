// Scene 00: titel. A steam locomotive in side elevation, drawn on a
// blueprint by a pen sweeping front to back, then turned to metal: black
// boiler with brass bands, red frame and wheels, the wheels starting to
// roll as the drawing comes alive.

fn z00_wheel(q: vec3<f32>, r: f32, th: f32) -> f32 {
    // centre at the origin, axis z
    let xy = rot2(th) * q.xy;
    let rr = length(xy);
    let tyre = max(abs(rr - r * 0.93) - r * 0.07, abs(q.z) - 0.09);
    let flange = max(abs(rr - r) - 0.03, abs(q.z + 0.07) - 0.02);
    let s = sector(xy, 14.0);
    let spoke = max(max(abs(s.y) - 0.035, abs(q.z) - 0.05), s.x - r * 0.88);
    let hub = max(rr - 0.16, abs(q.z) - 0.11);
    return min(min(tyre, flange), min(spoke, hub));
}


// value noise in 0..1, for the billow of steam and smoke
fn z00_vn(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2<f32>(1.0, 0.0);
    let a = mix(mix(hash(i), hash(i + e.xyy), u.x), mix(hash(i + e.yxy), hash(i + e.xxy), u.x), u.y);
    let b = mix(mix(hash(i + e.yyx), hash(i + e.xyx), u.x), mix(hash(i + e.yxx), hash(i + e.xxx), u.x), u.y);
    return mix(a, b, u.z);
}

// A plume of soft puffs leaving o: six overlapping spheres at staggered
// ages, each born small at o, rising by `up` and drifting by `drift` (with
// age squared, so it leans over), growing as it ages and shrinking away at
// the end; smin-blended and noise-displaced. `rate` is puffs' lives a beat.
fn z00_plume(p: vec3<f32>, o: vec3<f32>, up: vec3<f32>, drift: vec3<f32>, r0: f32, rate: f32) -> f32 {
    // a sphere round the whole plume: step no further than it
    let span = up + drift;
    let bs = length(p - o - span * 0.5) - (length(span) * 0.5 + r0 * 1.9 + 0.3);
    if (bs > 0.2) { return bs; }
    var d = 1e5;
    for (var i = 0; i < 6; i++) {
        let fi = f32(i);
        let a = fract(B * rate + fi / 6.0);
        let sway = vec3<f32>(sin(B * 1.3 + fi * 2.1), 0.0, cos(B * 1.1 + fi * 1.7)) * 0.1 * a;
        let c = o + up * a + drift * a * a + sway;
        let rad = r0 * (0.3 + 1.3 * a) * (1.0 - smoothstep(0.7, 1.0, a));
        d = smin(d, length(p - c) - rad, r0 * (0.25 + 0.35 * a));
    }
    let q = (p - o) / max(r0, 0.05) * 1.6 - vec3<f32>(0.0, B * 0.9, 0.0);
    d += (z00_vn(q) - 0.5) * 0.35 * r0 + (z00_vn(q * 2.3 + 7.0) - 0.5) * 0.15 * r0;
    return d * 0.7;
}

fn z00_k() -> f32 { return clamp(T / max(LEN, 1.0), 0.0, 1.0); }
fn z00_th() -> f32 { return -B * TAU / 6.0 * smoothstep(0.5, 0.8, z00_k()); }

fn map_00(p: vec3<f32>) -> vec2<f32> {
    let k = z00_k();
    // the pen: front of the engine (x +5) to the cab (x -5)
    let pen = mix(5.6, -5.6, smoothstep(0.03, 0.5, k));
    var res = U2(1e5, 0.0);
    // rail and sleepers come with the drawing too
    let rail = sd_box(vec3<f32>(p.x, p.y + 0.05, abs(p.z) - 0.72), vec3<f32>(7.0, 0.05, 0.04));
    res = un(res, U2(max(rail, pen - p.x), 7.0));
    // steam once it is metal: the drain cocks blow on every beat (white),
    // smoke leaves the chimney top and leans back over the boiler (iron).
    // Before the bound: the plume rises past it.
    if (k > 0.6) {
        var st = z00_plume(p, vec3<f32>(4.3, 0.95, 0.95), vec3<f32>(0.9, -0.35, 0.8), vec3<f32>(0.3, 0.1, 0.4), 0.22, 1.0);
        st = min(st, z00_plume(p, vec3<f32>(3.1, 0.95, 0.95), vec3<f32>(-0.6, -0.35, 0.9), vec3<f32>(-0.3, 0.1, 0.4), 0.2, 1.0));
        res = un(res, U2(st, 4.0));
        res = un(res, U2(z00_plume(p, vec3<f32>(3.95, 4.0, 0.0), vec3<f32>(-0.2, 1.4, 0.0), vec3<f32>(-2.4, 0.3, 0.0), 0.3, 0.5), 6.0));
    }
    let bound = sd_box(p - vec3<f32>(0.0, 2.9, 0.4), vec3<f32>(6.4, 3.0, 2.0));
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }

    let th = z00_th();
    // boiler, smokebox, chimney, domes
    let boiler = sd_cyl(vec3<f32>(p.y - 2.45, p.x - 0.7, p.z), 0.82, 3.1);
    let smokebox = sd_cyl(vec3<f32>(p.y - 2.45, p.x - 3.95, p.z), 0.88, 0.45);
    let chimney = sd_cyl(p - vec3<f32>(3.95, 3.55, 0.0), 0.22, 0.4);
    let lip = sd_cyl(p - vec3<f32>(3.95, 3.95, 0.0), 0.28, 0.06);
    var black = min(min(boiler, smokebox), min(chimney, lip));
    let dome = sd_capsule(p, vec3<f32>(1.2, 3.2, 0.0), vec3<f32>(1.2, 3.35, 0.0), 0.35);
    let sand = sd_capsule(p, vec3<f32>(-0.6, 3.2, 0.0), vec3<f32>(-0.6, 3.3, 0.0), 0.3);
    // the cab: walls, a window, the roof
    var cab = sd_box(p - vec3<f32>(-3.4, 2.6, 0.0), vec3<f32>(0.9, 1.15, 0.95));
    cab = max(cab, -sd_box(p - vec3<f32>(-3.3, 3.05, 0.0), vec3<f32>(0.45, 0.35, 1.2)));
    cab = max(cab, -sd_box(p - vec3<f32>(-3.4, 2.6, 0.0), vec3<f32>(0.82, 1.4, 0.87)));
    let roof = sd_rbox(p - vec3<f32>(-3.4, 3.8, 0.0), vec3<f32>(1.05, 0.08, 1.05), 0.04);
    black = min(black, min(cab, roof));
    res = un(res, U2(max(black, pen - p.x), 2.0));
    let band = max(sd_cyl(vec3<f32>(p.y - 2.45, p.x - 0.7, p.z), 0.84, 3.1), abs((fract((p.x - 0.7) / 1.5) - 0.5) * 1.5) - 0.04);
    res = un(res, U2(max(min(min(dome, sand), band), pen - p.x), 1.0));
    // frame, buffer beam, buffers, cylinders
    var red = sd_box(vec3<f32>(p.x - 0.3, p.y - 1.25, abs(p.z) - 0.55), vec3<f32>(4.9, 0.28, 0.07));
    red = min(red, sd_box(p - vec3<f32>(5.0, 1.25, 0.0), vec3<f32>(0.1, 0.3, 0.95)));
    red = min(red, sd_box(p - vec3<f32>(0.4, 1.6, 0.0), vec3<f32>(4.7, 0.05, 1.0)));
    let cyl = sd_cyl(vec3<f32>(p.y - 1.15, p.x - 3.7, abs(p.z) - 0.8), 0.38, 0.6);
    res = un(res, U2(max(min(red, cyl), pen - p.x), 3.0));
    let buf = sd_cyl(vec3<f32>(p.y - 1.25, p.x - 5.3, abs(p.z) - 0.65), 0.16, 0.2);
    res = un(res, U2(max(buf, pen - p.x), 7.0));
    // wheels: three coupled drivers, a leading and a trailing axle
    let zq = abs(p.z) - 0.65;
    var wh = 1e5;
    for (var i = 0; i < 3; i++) {
        let x = -1.9 + 1.7 * f32(i);
        wh = min(wh, z00_wheel(vec3<f32>(p.x - x, p.y - 0.8, zq), 0.8, th));
    }
    wh = min(wh, z00_wheel(vec3<f32>(p.x - 3.7, p.y - 0.45, zq), 0.45, th * 0.8 / 0.45));
    wh = min(wh, z00_wheel(vec3<f32>(p.x + 3.4, p.y - 0.5, zq), 0.5, th * 0.8 / 0.5));
    res = un(res, U2(max(wh, pen - p.x), 3.0));
    // the side rod on the crank pins
    let pin = vec2<f32>(cos(th), sin(th)) * 0.38;
    let rod = sd_box(vec3<f32>(p.x + 0.2 - pin.x, p.y - 0.8 - pin.y, abs(p.z) - 0.82), vec3<f32>(1.85, 0.06, 0.03));
    res = un(res, U2(max(rod, pen - p.x), 7.0));
    // the pen's bright line while it draws
    if (k < 0.52) {
        res = un(res, U2(sd_box(vec3<f32>(p.x - pen, p.y - 2.0, p.z - 1.0), vec3<f32>(0.012, 2.2, 0.012)), 10.0));
    }
    return res;
}

fn look_00() -> Look {
    let k = z00_k();
    let m = smoothstep(0.55, 1.0, k);
    let eye = vec3<f32>(mix(0.6, 6.5, m), mix(2.4, 2.0, m), mix(12.0, 9.0, m));
    var l = look_default(eye, vec3<f32>(mix(0.4, 0.3, m), 2.0, 0.0));
    l.fov = 0.85;
    l.blueprint = 1.0 - smoothstep(0.52, 0.72, k);
    l.key = normalize(vec3<f32>(0.5, 0.8, 0.7));
    return l;
}
