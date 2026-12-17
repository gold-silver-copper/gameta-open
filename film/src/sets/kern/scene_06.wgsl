// Scene 06 (reaktor): a pool reactor (s06.rs). A 7 x 7 core of zircaloy
// fuel rods stands in water on a steel grid plate; four black boron
// control rods ride in and out at the simulated insertion. The water
// glows Cherenkov blue round the fuel, as bright as the power. On the
// pool wall, the power (orange, demand white) and k (blue, centred on 1,
// ±0.5 %) as they were simulated.

fn n06_ctrl(i: i32) -> vec2<f32> {
    let s = vec2<f32>(select(-1.0, 1.0, (i & 1) == 1), select(-1.0, 1.0, (i & 2) == 2));
    return s * 0.7;
}

fn map_06(p: vec3<f32>) -> vec2<f32> {
    // the pool: floor and walls of white tile
    var r = U2(p.y + 1.5, 4.0);
    r = un(r, U2(p.z + 3.5, 4.0));
    r = un(r, U2(sd_box(p - vec3<f32>(0.0, -1.35, 0.0), vec3<f32>(1.4, 0.06, 1.4)), 0.0));
    let bound = sd_box(p - vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.35, 3.6, 1.35));
    if (bound > r.x) { return r; }
    // the fuel: domain repetition, 7 x 7 at 0.35, the control positions empty
    let g = clamp(round(p.xz / 0.35), vec2<f32>(-3.0), vec2<f32>(3.0));
    let q = vec3<f32>(p.x - g.x * 0.35, p.y + 0.1, p.z - g.y * 0.35);
    var fuel = sd_cyl(q, 0.07, 1.2);
    fuel = min(fuel, sd_cyl(q - vec3<f32>(0.0, 1.25, 0.0), 0.04, 0.06));
    if (abs(abs(g.x) - 2.0) < 0.1 && abs(abs(g.y) - 2.0) < 0.1) { fuel = 1e3; }
    r = un(r, U2(fuel, 0.0));
    // the control rods, inserted D(1) of the core's height
    let bot = 1.1 - 2.4 * D(1) - 0.1;
    var cr = 1e3;
    var drive = 1e3;
    for (var i = 0; i < 4; i++) {
        let c = n06_ctrl(i);
        let o = vec3<f32>(p.x - c.x, p.y, p.z - c.y);
        cr = min(cr, sd_cyl(o - vec3<f32>(0.0, bot + 1.3, 0.0), 0.09, 1.3));
        drive = min(drive, sd_cyl(o - vec3<f32>(0.0, bot + 3.0, 0.0), 0.035, 0.6));
    }
    r = un(r, U2(cr, 2.0));
    r = un(r, U2(drive, 7.0));
    return r;
}

fn look_06() -> Look {
    let a = 0.3 + T * 0.05;
    var l = look_default(vec3<f32>(4.6 * sin(a), 1.8 + 0.5 * sin(T * 0.15), 4.6 * cos(a)), vec3<f32>(0.0, 0.3, 0.0));
    l.fov = 1.0;
    l.top = vec3<f32>(0.0, 0.05, 0.1);
    l.bottom = vec3<f32>(0.0, 0.01, 0.03);
    l.key = normalize(vec3<f32>(0.2, 1.0, 0.3));
    l.key_col = vec3<f32>(0.35, 0.55, 0.7);
    return l;
}

fn vol_06(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let pw = D(0);
    // Cherenkov light: march the core's box, glow by distance to the fuel
    let bmin = vec3<f32>(-1.25, -1.3, -1.25);
    let bmax = vec3<f32>(1.25, 1.3, 1.25);
    let inv = 1.0 / rd;
    let t0 = (bmin - ro) * inv;
    let t1 = (bmax - ro) * inv;
    let tn = max(max(min(t0.x, t1.x), min(t0.y, t1.y)), min(t0.z, t1.z));
    let tf = min(min(max(t0.x, t1.x), max(t0.y, t1.y)), max(t0.z, t1.z));
    let a0 = max(tn, 0.0);
    let a1 = min(tf, tmax);
    if (a1 > a0) {
        let n = 28;
        let dt = (a1 - a0) / f32(n);
        var acc = 0.0;
        for (var i = 0; i < n; i++) {
            let p = ro + rd * (a0 + (f32(i) + hash(vec3<f32>(rd * 91.0 + f32(i)))) * dt);
            let g = clamp(round(p.xz / 0.35), vec2<f32>(-3.0), vec2<f32>(3.0));
            let d = length(p.xz - g * 0.35) - 0.07;
            let along = smoothstep(1.3, 0.8, abs(p.y + 0.1));
            acc += exp(-max(d, 0.0) * 14.0) * along * dt;
            acc += 0.15 * along * dt;
        }
        c += vec3<f32>(0.25, 0.55, 1.6) * acc * pw * 1.4;
    }
    // the water's own scatter
    c += vec3<f32>(0.0, 0.02, 0.05) * min(tmax, 12.0) * 0.12;
    // the wall's display
    let w = n00_wall(ro, rd, -3.49, tmax);
    if (w.z > 0.0 && abs(w.x) < 2.6 && abs(w.y - 1.2) < 1.0) {
        let uv = vec2<f32>((w.x + 2.5) / 5.0, (w.y - 0.3) / 1.8);
        var pc = vec3<f32>(0.01, 0.02, 0.03);
        if (uv.x > -0.01 && uv.x < 1.01 && uv.y > -0.02 && uv.y < 1.02) {
            pc += vec3<f32>(0.08, 0.12, 0.2) * n00_grid(uv, 0.125, 0.25);
            let n = i32(D(5));
            if (uv.x * 159.0 <= f32(n - 1) && n > 1) {
                pc += vec3<f32>(1.6, 0.6, 0.15) * n00_plot(uv, 16, 160, 0.0, 1.25, 0.012);
                pc += vec3<f32>(0.4, 0.7, 1.8) * n00_plot(uv, 200, 160, 0.995, 1.005, 0.012);
            }
            pc += vec3<f32>(0.25) * (1.0 - smoothstep(0.0, 0.004, abs(uv.y - 0.5)));
        }
        c = pc;
        return vec4<f32>(c, 1.0);
    }
    return vec4<f32>(c, 0.1);
}
