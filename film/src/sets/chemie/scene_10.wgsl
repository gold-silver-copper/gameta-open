// Scene 10 (polymer): s10.rs's monomers (dim beads) and six growing
// chains, each its own colour, bonds drawn link to link; a radical chain
// end flares. The chains wriggle by Brownian motion into random coils.

const C10_S: f32 = 2.4;

fn map_10(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.6, 2.0);
    let b = sd_box(p - vec3<f32>(0.0, -0.2, 0.0), vec3<f32>(C10_S + 0.3, 0.45, C10_S + 0.3));
    if (b > res.x) { return res; }
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, -0.15, 0.0), vec3<f32>(C10_S + 0.08, 0.15, C10_S + 0.08), 0.03), 2.0));
    let rim = max(sd_box(p - vec3<f32>(0.0, -0.06, 0.0), vec3<f32>(C10_S + 0.2, 0.12, C10_S + 0.2)), -sd_box(p, vec3<f32>(C10_S + 0.1, 1.0, C10_S + 0.1)));
    res = un(res, U2(rim, 5.0));
    return res;
}

fn look_10() -> Look {
    let a = -0.4 + T * 0.02;
    var l = look_default(vec3<f32>(4.2 * sin(a), 4.6, 4.2 * cos(a)), vec3<f32>(0.0, -0.4, 0.0));
    l.fov = 1.0;
    l.top = vec3<f32>(0.018, 0.02, 0.03);
    l.bottom = vec3<f32>(0.003, 0.003, 0.004);
    return l;
}

fn c10_hue(i: f32) -> vec3<f32> {
    return 0.6 + 0.6 * cos(TAU * (i / 6.0 + vec3<f32>(0.0, 0.33, 0.67)));
}

fn c10_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ba = b - a;
    let h = clamp(dot(p - a, ba) / max(dot(ba, ba), 1e-8), 0.0, 1.0);
    return length(p - a - ba * h);
}

fn c10_dots(q: vec2<f32>) -> vec3<f32> {
    let g = 24.0;
    let cell = floor((q + 1.0) * 0.5 * g);
    var col = vec3<f32>(0.0);
    let u = 2.0 / 34.0;
    for (var oy = -1; oy <= 1; oy++) {
        for (var ox = -1; ox <= 1; ox++) {
            let c = cell + vec2<f32>(f32(ox), f32(oy));
            if (c.x < 0.0 || c.y < 0.0 || c.x >= g || c.y >= g) { continue; }
            let base = (i32(c.y) * 24 + i32(c.x)) * 20;
            for (var k = 0; k < 4; k++) {
                let b = base + k * 5;
                let kind = D(b + 2);
                if (kind < 0.5) { break; }
                let pc = vec2<f32>(D(b), D(b + 1));
                let d = length(q - pc);
                if (kind < 1.5) {
                    col += vec3<f32>(0.25, 0.32, 0.45) * smoothstep(0.38 * u, 0.25 * u, d);
                } else {
                    let ch = floor(kind) - 2.0;
                    let hc = c10_hue(ch) * 1.3;
                    let sd = c10_seg(q, pc, vec2<f32>(D(b + 3), D(b + 4)));
                    col += hc * 0.8 * smoothstep(0.16 * u, 0.06 * u, sd);
                    col += hc * smoothstep(0.42 * u, 0.3 * u, d);
                    if (fract(kind) > 0.25) {
                        col += vec3<f32>(3.0, 2.6, 1.8) * (0.6 + 0.4 * sin(T * 20.0)) * exp(-d * d / (u * u * 0.4));
                    }
                }
            }
        }
    }
    return col;
}

fn vol_10(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (rd.y > -1e-4) { return vec4<f32>(0.0); }
    let tp = (0.002 - ro.y) / rd.y;
    if (tp <= 0.0 || tp > tmax + 0.01) { return vec4<f32>(0.0); }
    let w = (ro + rd * tp).xz;
    let q = w / C10_S;
    if (abs(q.x) > 1.0 || abs(q.y) > 1.0) { return vec4<f32>(0.0); }
    let c = c10_dots(q) + vec3<f32>(0.012, 0.012, 0.02);
    return vec4<f32>(c, 0.7);
}
