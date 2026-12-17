// Scene 09 (supernova): core collapse on a 256 x 256 hydro grid on the
// GPU (sim/s09_sim.wgsl). The slice is turned about the vertical axis to
// make the star whole, and a quarter is cut away so its onion layers, the
// falling core, the shock and the Rayleigh-Taylor fingers show inside.
// gstate: camera 0..8, time since the bounce 8, the shock's radius 9, the
// hydro time 10, collapsing 11, the slice's glow (256 x 256 cells of
// [r, g, b, opacity]) from 2073664.

const O09_EX: i32 = 2073664;

fn map_09(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_09() -> Look {
    return o06_look();
}

fn o09_cell(s: vec2<f32>) -> vec4<f32> {
    let g = (s + 1.0) * 128.0;
    let i = vec2<i32>(clamp(floor(g), vec2<f32>(0.0), vec2<f32>(255.0)));
    let b = O09_EX + (i.y * 256 + i.x) * 4;
    return vec4<f32>(G(b), G(b + 1), G(b + 2), G(b + 3));
}

fn vol_09(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let since = G(8);
    let front = G(9);
    var c = o06_stars(rd, 1.0);
    // through the ball of radius 1 the grid covers
    let b = dot(ro, rd);
    let h = b * b - dot(ro, ro) + 0.98;
    if (h > 0.0) {
        let t0 = max(-b - sqrt(h), 0.0);
        let t1 = -b + sqrt(h);
        let n = 72;
        let dt = (t1 - t0) / f32(n);
        var acc = vec3<f32>(0.0);
        var tr = 1.0;
        var t = t0 + dt * hash(vec3<f32>(rd * 300.0 + T));
        for (var i = 0; i < 72; i++) {
            let p = ro + rd * t;
            t += dt;
            // the cut: a quarter wedge facing the camera's side is gone
            if (p.x > 0.0 && p.z > 0.0 && since > -1.0) {
                continue;
            }
            let s = vec2<f32>(length(p.xz), p.y);
            let e = o09_cell(s);
            let k = 1.0 - exp(-e.w * dt * 60.0);
            acc += tr * e.rgb * dt * 10.0;
            tr *= 1.0 - k;
            if (tr < 0.01) { break; }
        }
        c = c * tr + acc;
    }
    // the neutron star, and the flash of the bounce (the neutrinos'
    // burst, 99% of the energy, seen here as light)
    let ns = step(0.0, since) * step(since, 60.0);
    c += vec3<f32>(0.7, 0.85, 1.0) * o06_glow(ro, rd, vec3<f32>(0.0), 2.0, 0.05) * ns * 2.0;
    let flash = exp(-max(since, 0.0) * 2.5) * ns;
    c += vec3<f32>(0.8, 0.9, 1.0) * flash * (0.6 + 4.0 * o06_glow(ro, rd, vec3<f32>(0.0), 0.0, 3.0));
    // the breakout: the shock reaches the surface, a flash of UV light
    let bo = exp(-abs(front - 0.3) * 40.0) * step(0.2, front);
    c += vec3<f32>(0.75, 0.85, 1.0) * bo * 0.5 * o06_glow(ro, rd, vec3<f32>(0.0), 0.0, 20.0);
    return vec4<f32>(o06_tone(c), 0.0);
}
