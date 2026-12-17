// Scene 05 (loesung): s05.rs's salt crystal in water. Na+ violet-silver,
// Cl- green (larger), each water an O (red) with its two H (white) on the
// side its dipole points; an ion that has left the crystal is ringed.

const C05_S: f32 = 2.3;

fn map_05(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.6, 2.0);
    let b = sd_box(p - vec3<f32>(0.0, -0.2, 0.0), vec3<f32>(C05_S + 0.3, 0.45, C05_S + 0.3));
    if (b > res.x) { return res; }
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, -0.15, 0.0), vec3<f32>(C05_S + 0.08, 0.15, C05_S + 0.08), 0.03), 2.0));
    let rim = max(sd_box(p - vec3<f32>(0.0, -0.06, 0.0), vec3<f32>(C05_S + 0.2, 0.12, C05_S + 0.2)), -sd_box(p, vec3<f32>(C05_S + 0.1, 1.0, C05_S + 0.1)));
    res = un(res, U2(rim, 7.0));
    return res;
}

fn look_05() -> Look {
    let z = 3.4 - 0.6 * smoothstep(0.0, 1.0, T / max(LEN, 1.0));
    var l = look_default(vec3<f32>(0.6, z * 1.1, z), vec3<f32>(0.0, -0.2, 0.0));
    l.fov = 1.0;
    l.top = vec3<f32>(0.018, 0.02, 0.03);
    l.bottom = vec3<f32>(0.003, 0.003, 0.004);
    return l;
}

fn c05_disc(d: f32, r: f32) -> f32 { return smoothstep(r, r * 0.7, d); }

fn c05_dots(q: vec2<f32>) -> vec3<f32> {
    let g = 24.0;
    let cell = floor((q + 1.0) * 0.5 * g);
    var col = vec3<f32>(0.0);
    let u = 2.0 / 22.0;
    for (var oy = -1; oy <= 1; oy++) {
        for (var ox = -1; ox <= 1; ox++) {
            let c = cell + vec2<f32>(f32(ox), f32(oy));
            if (c.x < 0.0 || c.y < 0.0 || c.x >= g || c.y >= g) { continue; }
            let base = (i32(c.y) * 24 + i32(c.x)) * 16;
            for (var k = 0; k < 4; k++) {
                let b = base + k * 4;
                let kind = D(b + 2);
                if (kind < 0.5) { break; }
                let pc = vec2<f32>(D(b), D(b + 1));
                let d = length(q - pc);
                if (kind < 1.5) {
                    // water: O on the negative end, the Hs at +-52 degrees on the positive
                    let a = D(b + 3);
                    let o = pc - vec2<f32>(cos(a), sin(a)) * 0.08 * u;
                    let h1 = pc + vec2<f32>(cos(a + 0.9), sin(a + 0.9)) * 0.3 * u;
                    let h2 = pc + vec2<f32>(cos(a - 0.9), sin(a - 0.9)) * 0.3 * u;
                    col += vec3<f32>(1.3, 0.12, 0.08) * c05_disc(length(q - o), 0.3 * u);
                    col += vec3<f32>(1.1, 1.1, 1.15) * (c05_disc(length(q - h1), 0.15 * u) + c05_disc(length(q - h2), 0.15 * u));
                } else if (kind < 2.9) {
                    col += vec3<f32>(1.1, 0.7, 2.0) * (c05_disc(d, 0.36 * u) + 0.25 * exp(-d * d / (u * u * 0.2)));
                    if (fract(kind) > 0.25) { col += vec3<f32>(1.0, 0.8, 2.0) * exp(-pow((d - 0.5 * u) / (0.04 * u), 2.0)); }
                } else {
                    col += vec3<f32>(0.3, 1.7, 0.4) * (c05_disc(d, 0.46 * u) + 0.25 * exp(-d * d / (u * u * 0.3)));
                    if (fract(kind) > 0.25) { col += vec3<f32>(0.5, 2.0, 0.6) * exp(-pow((d - 0.6 * u) / (0.04 * u), 2.0)); }
                }
            }
        }
    }
    return col;
}

fn vol_05(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (rd.y > -1e-4) { return vec4<f32>(0.0); }
    let tp = (0.002 - ro.y) / rd.y;
    if (tp <= 0.0 || tp > tmax + 0.01) { return vec4<f32>(0.0); }
    let w = (ro + rd * tp).xz;
    let q = w / C05_S;
    if (abs(q.x) > 1.0 || abs(q.y) > 1.0) { return vec4<f32>(0.0); }
    var c = c05_dots(q) + vec3<f32>(0.01, 0.03, 0.06);
    return vec4<f32>(c, 0.7);
}
