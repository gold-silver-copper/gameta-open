// A meadow of MD_COLS × MD_ROWS places, each empty, holding one of the hunted
// (a rabbit, pale) or one of the hunters (a fox, orange): D(MD_SLOTS + place)
// 0, 1 or 2, as many of each as the model counts. Each faces its own way.

const MD_COLS: f32 = 50.0;
const MD_ROWS: f32 = 40.0;
const MD_GAP: f32 = 0.12;
const MD_SLOTS: i32 = 16;

fn md_rabbit(q: vec3<f32>) -> f32 {
    var d = sd_sphere((q - vec3<f32>(-0.005, 0.028, 0.0)) * vec3<f32>(0.8, 1.0, 1.0), 0.026) * 0.8;
    d = smin(d, sd_sphere(q - vec3<f32>(0.028, 0.048, 0.0), 0.016), 0.01);
    d = min(d, sd_capsule(q, vec3<f32>(0.026, 0.06, 0.006), vec3<f32>(0.018, 0.092, 0.01), 0.005));
    d = min(d, sd_capsule(q, vec3<f32>(0.026, 0.06, -0.006), vec3<f32>(0.02, 0.09, -0.012), 0.005));
    return min(d, sd_sphere(q - vec3<f32>(-0.034, 0.03, 0.0), 0.009));
}

fn md_fox(q: vec3<f32>) -> f32 {
    var d = sd_capsule(q, vec3<f32>(-0.03, 0.04, 0.0), vec3<f32>(0.025, 0.042, 0.0), 0.016);
    d = smin(d, sd_sphere(q - vec3<f32>(0.045, 0.052, 0.0), 0.014), 0.01);
    d = min(d, sd_capsule(q, vec3<f32>(0.05, 0.05, 0.0), vec3<f32>(0.07, 0.046, 0.0), 0.006));
    d = min(d, sd_capsule(q, vec3<f32>(0.045, 0.062, 0.006), vec3<f32>(0.042, 0.078, 0.008), 0.004));
    d = min(d, sd_capsule(q, vec3<f32>(0.045, 0.062, -0.006), vec3<f32>(0.042, 0.078, -0.008), 0.004));
    d = min(d, sd_capsule(q, vec3<f32>(-0.035, 0.04, 0.0), vec3<f32>(-0.075, 0.025, 0.0), 0.01));
    for (var i = 0; i < 2; i++) {
        let x = select(-0.022, 0.018, i == 1);
        d = min(d, sd_capsule(vec3<f32>(q.x, q.y, abs(q.z)), vec3<f32>(x, 0.035, 0.008), vec3<f32>(x, 0.0, 0.008), 0.004));
    }
    return d;
}

fn map_meadow(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y, 14.0);
    if (p.y > 0.12) { return un(o, U2(p.y - 0.1, 0.0)); }
    let half = vec2<f32>((MD_COLS - 1.0) * 0.5, (MD_ROWS - 1.0) * 0.5);
    let c = clamp(round(p.xz / MD_GAP + half), vec2<f32>(0.0), vec2<f32>(MD_COLS - 1.0, MD_ROWS - 1.0));
    let slot = c.y * MD_COLS + c.x;
    let kind = D(MD_SLOTS + i32(slot));
    let centre = vec3<f32>((c.x - half.x) * MD_GAP, 0.0, (c.y - half.y) * MD_GAP);
    let jit = (hash3(vec3<f32>(c, 9.0)).xz - 0.5) * 0.03;
    let r = rot2(hash(vec3<f32>(c, 3.0)) * TAU);
    let q0 = p - centre - vec3<f32>(jit.x, 0.0, jit.y);
    let q = vec3<f32>((r * q0.xz).x, q0.y, (r * q0.xz).y);
    var m = U2(1e3, 0.0);
    if (kind > 1.5) {
        m = U2(md_fox(q), 1.0);
    } else if (kind > 0.5) {
        m = U2(md_rabbit(q), 6.0);
    }
    let inner = abs(p.xz / MD_GAP + half - c);
    let edge = (0.5 - max(inner.x, inner.y)) * MD_GAP;
    let field = sd_box(p, vec3<f32>(half.x * MD_GAP + 0.06, 0.2, half.y * MD_GAP + 0.06));
    if (field < 0.0) { m.x = min(m.x, max(edge, 0.0) + 0.015); }
    return un(o, m);
}

fn vol_meadow(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
// The meadow's grass, a dim green with a grain.
fn paint_meadow(p: vec3<f32>) -> vec3<f32> {
    let grain = hash(floor(p * 60.0));
    let inside = step(abs(p.x), 3.0) * step(abs(p.z), 2.4);
    return lin(vec3<f32>(0.25, 0.42, 0.18)) * (0.05 + 0.04 * grain) * (0.3 + 0.7 * inside);
}
