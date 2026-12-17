// Scene 05 (kettenreaktion): s05.rs's lattice on a black slab. Intact
// uranium glows amber; a fission flashes white, throws a ring and leaves
// two cooling fragments; a capture turns violet. The neutrons are
// blue-white sparks (each one the sim's, found through its cell). Behind,
// the neutron count on a log scale: a straight line while it doubles.

fn map_05(p: vec3<f32>) -> vec2<f32> {
    var r = U2(sd_rbox(p - vec3<f32>(0.0, -0.1, 0.0), vec3<f32>(2.6, 0.1, 2.6), 0.03), 2.0);
    r = un(r, U2(p.y + 0.6, 6.0));
    let f = p - vec3<f32>(0.0, 1.6, -3.2);
    let outer = sd_box(f, vec3<f32>(3.0, 1.35, 0.04));
    let inner = sd_box(f, vec3<f32>(2.85, 1.2, 0.2));
    r = un(r, U2(max(outer, -inner), 1.0));
    r = un(r, U2(sd_box(f + vec3<f32>(0.0, 0.0, 0.06), vec3<f32>(2.85, 1.2, 0.02)), 2.0));
    return r;
}

fn look_05() -> Look {
    let k = smoothstep(0.0, 14.0, T);
    let a = mix(0.5, -0.3, k);
    let r = mix(4.4, 6.6, k);
    var l = look_default(vec3<f32>(r * sin(a), mix(2.6, 4.2, k), r * cos(a) + 0.6), vec3<f32>(0.0, mix(0.0, 0.6, k), -0.5 * k));
    l.fov = 1.0;
    l.top = vec3<f32>(0.02, 0.02, 0.03);
    l.bottom = vec3<f32>(0.003);
    l.key_col = vec3<f32>(0.5);
    return l;
}

fn vol_05(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    let h = n00_floor(ro, rd, 0.0, tmax);
    if (h.z > 0.0 && abs(h.x) < 2.4 && abs(h.y) < 2.4) {
        let q = vec2<f32>(h.x, h.y);
        let g = (q + 2.4) / 0.2;
        let cell = vec2<i32>(floor(g));
        let f = fract(g) - 0.5;
        let r = length(f);
        let st = D(cell.y * 24 + cell.x);
        if (st > 1e5) {
            c += vec3<f32>(1.0, 0.6, 0.15) * (exp(-r * r * 60.0) * 1.1 + exp(-r * r * 10.0) * 0.12);
        } else if (st > 0.0) {
            let s = T - st;
            let fa = length(f - vec2<f32>(0.18, 0.08) * min(s * 3.0, 1.0));
            let fb = length(f + vec2<f32>(0.18, 0.08) * min(s * 3.0, 1.0));
            let cool = 0.25 + exp(-s * 1.5);
            c += vec3<f32>(1.0, 0.35, 0.08) * (exp(-fa * fa * 120.0) + exp(-fb * fb * 140.0)) * cool;
            c += vec3<f32>(2.0, 1.8, 1.5) * exp(-r * r * 6.0) * exp(-s * 5.0) * 2.0;
            let ring = abs(r - s * 3.0);
            c += vec3<f32>(1.0, 0.8, 0.6) * exp(-ring * ring * 200.0) * exp(-s * 3.0) * 0.6;
        } else {
            c += vec3<f32>(0.5, 0.2, 0.9) * exp(-r * r * 60.0) * 0.6;
        }
        // the neutrons in this cell and its neighbours
        for (var dy = -1; dy <= 1; dy++) {
            for (var dx = -1; dx <= 1; dx++) {
                let cc = cell + vec2<i32>(dx, dy);
                if (cc.x < 0 || cc.y < 0 || cc.x >= 24 || cc.y >= 24) { continue; }
                for (var k = 0; k < 4; k++) {
                    let b = 1024 + ((cc.y * 24 + cc.x) * 4 + k) * 2;
                    let nx = D(b);
                    if (nx > 100.0) { break; }
                    let d = length(q - vec2<f32>(nx, D(b + 1)));
                    c += vec3<f32>(0.55, 0.8, 1.6) * (exp(-d * d * 9000.0) * 2.5 + exp(-d * d * 600.0) * 0.25);
                }
            }
        }
    }
    let w = n00_wall(ro, rd, -3.13, tmax);
    if (w.z > 0.0 && abs(w.x) < 2.85 && abs(w.y - 1.6) < 1.2) {
        let uv = vec2<f32>((w.x + 2.7) / 5.4, (w.y - 0.5) / 2.2);
        var pc = vec3<f32>(0.01, 0.015, 0.03);
        if (uv.x > -0.01 && uv.x < 1.01 && uv.y > -0.02 && uv.y < 1.02) {
            // doublings: a line at every power of two
            let lv = uv.y * 12.0;
            let gl = abs(fract(lv + 0.5) - 0.5) / 12.0;
            pc += vec3<f32>(0.1, 0.15, 0.25) * (1.0 - smoothstep(0.0, 0.003, gl));
            pc += vec3<f32>(0.2) * (1.0 - smoothstep(0.0, 0.004, abs(uv.y)));
            let n = i32(M1().y);
            let x = uv.x * 159.0;
            if (x <= f32(n - 1) && n > 1) {
                pc += vec3<f32>(0.5, 0.8, 1.6) * n00_plot(uv, 6000, 160, 0.0, 12.0, 0.012);
            }
        }
        c = pc;
        a = 1.0;
    }
    return vec4<f32>(c, a);
}
