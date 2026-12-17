// Scene 11 (finale): the Mueller-Brown energy landscape as terrain, its
// contour lines glowing, and s11.rs's 400 walkers on it: hot, they swarm
// over the passes; cooled, they settle into the basins, most into the
// deepest. Gold in the deepest basin, copper and blue in the others.

const C11_S: f32 = 2.4;
const C11_CX: f32 = -0.2;
const C11_CY: f32 = 0.8;
const C11_H: f32 = 1.3;

fn c11_mb(x: f32, y: f32) -> f32 {
    var v = 0.0;
    v += -200.0 * exp(-(x - 1.0) * (x - 1.0) - 10.0 * y * y);
    v += -100.0 * exp(-x * x - 10.0 * (y - 0.5) * (y - 0.5));
    v += -170.0 * exp(-6.5 * (x + 0.5) * (x + 0.5) + 11.0 * (x + 0.5) * (y - 1.5) - 6.5 * (y - 1.5) * (y - 1.5));
    v += 15.0 * exp(0.7 * (x + 1.0) * (x + 1.0) + 0.6 * (x + 1.0) * (y - 1.0) + 0.7 * (y - 1.0) * (y - 1.0));
    return v;
}

fn c11_h(q: vec2<f32>) -> f32 {
    let v = c11_mb(C11_CX + q.x * C11_H, C11_CY + q.y * C11_H);
    return (clamp(v, -150.0, 60.0) + 150.0) / 210.0 * 1.3;
}

fn map_11(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.4, 2.0);
    let b = sd_box(p - vec3<f32>(0.0, 0.5, 0.0), vec3<f32>(C11_S, 0.9, C11_S));
    if (b > res.x) { return res; }
    let q = p.xz / C11_S;
    let d = (p.y - c11_h(q)) * 0.35;
    let slab = max(d, sd_box(p - vec3<f32>(0.0, 0.5, 0.0), vec3<f32>(C11_S, 0.9, C11_S)));
    return un(res, U2(slab, 11.0));
}

fn look_11() -> Look {
    let a = 2.3 + T * 0.05;
    var l = look_default(vec3<f32>(5.0 * sin(a), 3.6, 5.0 * cos(a)), vec3<f32>(0.0, 0.1, 0.0));
    l.fov = 1.0;
    l.top = vec3<f32>(0.018, 0.02, 0.03);
    l.bottom = vec3<f32>(0.003, 0.003, 0.004);
    return l;
}

fn vol_11(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let p = ro + rd * tmax;
    let q = p.xz / C11_S;
    if (abs(q.x) > 1.0 || abs(q.y) > 1.0 || abs(p.y - c11_h(q)) > 0.03) { return vec4<f32>(0.0); }
    var c = vec3<f32>(0.0);
    // contours every 20 energy units
    let v = c11_mb(C11_CX + q.x * C11_H, C11_CY + q.y * C11_H);
    let f = abs(fract(v / 20.0) - 0.5);
    let wv = fwidth(v / 20.0);
    c += vec3<f32>(0.25, 0.45, 0.9) * smoothstep(wv * 1.5, 0.0, 0.5 - f) * step(v, 60.0) * 0.8;
    // the walkers
    let g = 24.0;
    let cell = floor((q + 1.0) * 0.5 * g);
    let rad = 0.018;
    for (var oy = -1; oy <= 1; oy++) {
        for (var ox = -1; ox <= 1; ox++) {
            let cc = cell + vec2<f32>(f32(ox), f32(oy));
            if (cc.x < 0.0 || cc.y < 0.0 || cc.x >= g || cc.y >= g) { continue; }
            let base = (i32(cc.y) * 24 + i32(cc.x)) * 12;
            for (var k = 0; k < 4; k++) {
                let b = base + k * 3;
                let kind = D(b + 2);
                if (kind < 0.5) { break; }
                let d = length(q - vec2<f32>(D(b), D(b + 1)));
                let basin = fract(kind) * 4.0;
                let col = select(select(vec3<f32>(0.4, 0.8, 2.2), vec3<f32>(2.2, 0.8, 0.3), basin < 1.5), vec3<f32>(2.6, 1.8, 0.5), basin < 0.5);
                c += col * (smoothstep(rad, rad * 0.5, d) + 0.2 * exp(-d * d / (rad * rad * 5.0)));
            }
        }
    }
    return vec4<f32>(c, 0.0);
}
