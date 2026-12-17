// Scene 08 (oekosystem): foxes and rabbits (s08.rs). Every animal the
// Gillespie run holds is on the meadow where it is: rabbits white, foxes
// orange, looked up through the sim's 16x16 grid of cells (only the 3x3
// cells round the pixel). Behind, the populations' graph as it is written:
// rabbits white, foxes orange, the lag of the hunters behind the hunted.

fn map_08(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.01 + 0.04 * sin(p.x * 0.8) * sin(p.z * 0.7) * step(3.7, max(abs(p.x), abs(p.z))), 13.0);
    // the graph's frame
    let fr = sd_box(p - vec3<f32>(0.0, 1.55, -4.35), vec3<f32>(3.9, 1.4, 0.04));
    res = un(res, U2(fr, 2.0));
    return res;
}

fn look_08() -> Look {
    let a = 0.25 * sin(T * 0.1);
    var l = look_default(vec3<f32>(6.5 * sin(a), 4.4, 6.5 * cos(a) + 1.5), vec3<f32>(0.0, 0.6, -1.2));
    l.top = vec3<f32>(0.25, 0.32, 0.45);
    l.bottom = vec3<f32>(0.04, 0.05, 0.05);
    l.key = normalize(vec3<f32>(0.5, 0.8, 0.4));
    l.key_col = vec3<f32>(1.0, 0.95, 0.85);
    l.fov = 1.0;
    return l;
}

fn vol_08(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    // the meadow where the ray met it
    let tg = b00_ty(ro, rd, 0.0);
    if (tg > 0.0 && tg < tmax + 0.05) {
        let q = (ro + rd * tg).xz;
        if (max(abs(q.x), abs(q.y)) < 3.7) {
            let g = hash(vec3<f32>(floor(q * 40.0), 1.0));
            c = vec3<f32>(0.12, 0.22, 0.07) * (0.7 + 0.5 * g);
            a = 1.0;
            let ci = vec2<i32>(clamp(floor((q + 4.0) * 2.0), vec2<f32>(0.0), vec2<f32>(15.0)));
            for (var dz = -1; dz <= 1; dz++) {
                for (var dx = -1; dx <= 1; dx++) {
                    let cc = ci + vec2<i32>(dx, dz);
                    if (any(cc < vec2<i32>(0)) || any(cc > vec2<i32>(15))) { continue; }
                    let id = cc.y * 16 + cc.x;
                    let s0 = i32(D(id));
                    let s1 = min(i32(D(id + 1)), s0 + 40);
                    for (var k = s0; k < s1; k++) {
                        let b = 300 + k * 3;
                        let fox = D(b + 2) > 0.5;
                        let r = select(0.05, 0.075, fox);
                        let d = length(q - vec2<f32>(D(b), D(b + 1)));
                        if (d < r * 1.6) {
                            // a shaded dome: the animal, and its shadow
                            let sh = 1.0 - smoothstep(r * 0.9, r * 1.6, d);
                            c *= 1.0 - 0.5 * sh;
                            let body = 1.0 - smoothstep(r * 0.8, r, d);
                            let col = select(vec3<f32>(0.85, 0.82, 0.78), vec3<f32>(1.0, 0.38, 0.08), fox);
                            let lit = 0.6 + 0.6 * sqrt(max(1.0 - d * d / (r * r), 0.0));
                            c = mix(c, col * lit, body);
                        }
                    }
                }
            }
        }
    }
    // the graph, on the plane z = -4.3
    let tz = b00_tz(ro, rd, -4.3);
    if (tz > 0.0 && tz < tmax + 0.01) {
        let q = (ro + rd * tz).xy;
        if (abs(q.x) < 3.7 && q.y > 0.3 && q.y < 2.85) {
            var g = vec3<f32>(0.01, 0.015, 0.02);
            let n = D(4999);
            let s = (q.x + 3.7) / 7.4 * 255.0;
            if (s < n - 1.0) {
                let i = i32(floor(s));
                let w = fract(s);
                let rab = mix(D(5000 + 2 * i), D(5002 + 2 * i), w);
                let fox = mix(D(5001 + 2 * i), D(5003 + 2 * i), w);
                let yr = 0.35 + rab / 400.0 * 2.4;
                let yf = 0.35 + fox / 400.0 * 2.4;
                g += vec3<f32>(1.4, 1.4, 1.3) * exp(-pow((q.y - yr) / 0.018, 2.0));
                g += vec3<f32>(1.8, 0.55, 0.12) * exp(-pow((q.y - yf) / 0.018, 2.0));
                g += vec3<f32>(0.25, 0.25, 0.22) * select(0.0, 0.3, q.y < yr);
            }
            if (fract((q.y - 0.35) / 0.6) < 0.01) { g += vec3<f32>(0.06); }
            c = c * (1.0 - a) + g;
            a = 1.0;
        }
    }
    return vec4<f32>(c, a);
}
