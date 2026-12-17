// Scene 00 (titel): Leibniz's binary. A field of 64 x 40 lamps on black
// enamel is a 64-bit register's history (sim/s00.rs): the bottom row the
// count now, each row above it a moment earlier. The count runs faster and
// faster, its carries cascading up the field, until every lamp settles,
// column by column, onto seven numbers whose binary spells the title.
// data: lamps 0..2560 (row-major, row 0 the top), title mask from 2560.

const M00_S: f32 = 0.1;
const M00_COLS: i32 = 64;
const M00_ROWS: i32 = 40;
const M00_TITLE: i32 = 2560;
const M00_FAST: i32 = 5120;

fn map_00(p: vec3<f32>) -> vec2<f32> {
    // the enamel board just behind the lamps
    return U2(p.z + 0.03, 2.0);
}

fn m00_ease(a: f32, b: f32, x: f32) -> f32 { return smoothstep(a, b, x); }

fn look_00() -> Look {
    let k = T / max(LEN, 1.0);
    // close and grazing on the low bits, along the frontier to the left,
    // then back to face the title
    let e0 = vec3<f32>(2.9, -2.75, 1.05);
    let a0 = vec3<f32>(2.55, -1.75, 0.0);
    let e1 = vec3<f32>(-0.4, -2.9, 2.4);
    let a1 = vec3<f32>(-0.9, -0.9, 0.0);
    let e2 = vec3<f32>(0.0, -0.25, 4.6);
    let a2 = vec3<f32>(0.0, 0.03, 0.0);
    let s1 = m00_ease(0.06, 0.55, k);
    let s2 = m00_ease(0.5, 0.86, k);
    var eye = mix(mix(e0, e1, s1), e2, s2);
    let at = mix(mix(a0, a1, s1), a2, s2);
    // a slow drift so it breathes
    eye += vec3<f32>(0.12 * sin(T * 0.31), 0.06 * sin(T * 0.23), 0.0) * (1.0 - s2 * 0.7);
    var l = look_default(eye, at);
    l.fov = 1.0;
    l.top = vec3<f32>(0.012, 0.012, 0.018);
    l.bottom = vec3<f32>(0.002, 0.002, 0.004);
    l.key = normalize(vec3<f32>(-0.3, 0.5, 0.8));
    l.key_col = vec3<f32>(0.07, 0.065, 0.06);
    return focus(l, 0.0, mix(0.7, 0.12, s2));
}

// brightness, title, fast (how fast it flips, log scale 0..1)
fn m00_lamp(row: i32, col: i32) -> vec3<f32> {
    let i = row * M00_COLS + col;
    return vec3<f32>(D(i), D(M00_TITLE + i), D(M00_FAST + i));
}

fn vol_00(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (rd.z > -1e-4) { return vec4<f32>(0.0); }
    let t = -ro.z / rd.z;
    if (t < 0.0 || t > tmax + 0.1) { return vec4<f32>(0.0); }
    let p = (ro + rd * t).xy;
    // continuous column and row (row 0 the top, y = 2)
    let g = vec2<f32>(p.x / M00_S + 32.0, (2.0 - p.y) / M00_S);
    let c0 = vec2<i32>(floor(g));
    let k = T / max(LEN, 1.0);
    let fin = smoothstep(0.78, 0.9, k);
    let beat = pow(1.0 - fract(B), 3.0);
    var c = vec3<f32>(0.0);
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let cell = c0 + vec2<i32>(dx, dy);
            if (cell.x < 0 || cell.y < 0 || cell.x >= M00_COLS || cell.y >= M00_ROWS) { continue; }
            let lv = m00_lamp(cell.y, cell.x);
            let d = length(g - vec2<f32>(cell) - 0.5) * M00_S;
            // the bulb's glass, always faintly there
            let glass = (1.0 - smoothstep(0.0, 0.004, abs(d - 0.027))) * 0.05 + (1.0 - smoothstep(0.0, 0.027, d)) * 0.012;
            c += vec3<f32>(0.5, 0.6, 0.8) * glass;
            // the light: amber while counting, white gold in the title
            // crisp bits burn amber; bits flipping too fast to follow
            // shimmer a cooler white; the title white gold
            // (by how fast they flip: amber, rose, violet, ice)
            let fz = lv.z * 3.0;
            var warm = mix(vec3<f32>(1.0, 0.52, 0.16), vec3<f32>(1.0, 0.32, 0.38), clamp(fz, 0.0, 1.0));
            warm = mix(warm, vec3<f32>(0.62, 0.36, 1.0), clamp(fz - 1.0, 0.0, 1.0));
            warm = mix(warm, vec3<f32>(0.5, 0.8, 1.0), clamp(fz - 2.0, 0.0, 1.0));
            warm = mix(warm, vec3<f32>(1.0, 0.82, 0.55), lv.y * smoothstep(0.6, 0.8, k));
            let core = 1.0 - smoothstep(0.019, 0.026, d);
            let halo = exp(-d * d / 0.0011);
            let hot = lv.x * (1.0 + lv.y * fin * (0.6 + 0.5 * beat));
            // brightness squared in the core: a half-lit blur of flips glows
            // softly, a crisp bit burns
            c += warm * (hot * hot * core * 2.6 + hot * halo * 0.5);
            // the hot filament
            c += vec3<f32>(1.0, 0.95, 0.85) * hot * hot * (1.0 - smoothstep(0.0, 0.009, d)) * 1.5;
        }
    }
    // the title row's neighbourhood breathes a faint wash once it is formed
    let wash = exp(-pow((p.y - 0.05) / 0.45, 2.0)) * exp(-pow(p.x / 3.4, 4.0)) * fin;
    c += vec3<f32>(0.25, 0.18, 0.1) * wash * 0.06;
    return vec4<f32>(c, 0.0);
}
