// The heart, the elastic aorta and the small vessels it fills, and a pressure
// gauge. D(0) how far the ventricles have squeezed (the share of this beat's
// stroke pushed out so far; refilling over the rest of the beat); D(1) the
// aorta's radius over its empty radius (it swells as its give times the
// pressure fills it); D(2) the arterial pressure over 160 mmHg (the gauge's
// needle) and D(3) the law's mean, output times resistance, over 160 mmHg (a
// gold mark on the dial); D(4) the small vessels' radius, mm (model); D(5)
// what the heart pushes out now over its peak (the aorta's root glows).

const HT_AT: vec3<f32> = vec3<f32>(-1.35, 0.0, 0.0);
const GAUGE: vec3<f32> = vec3<f32>(1.75, 1.15, 0.3);

fn ht_shape(p: vec3<f32>) -> f32 {
    // Ventricles: a rounded cone to the apex; atria: two lobes on top.
    let v = length(p * vec3<f32>(1.0 / 0.95, 1.0 / 0.95, 1.0 / 0.7) - vec3<f32>(0.0, -0.15, 0.0)) * 0.7 - 0.7;
    let apex = sd_capsule(p, vec3<f32>(0.0, -0.3, 0.0), vec3<f32>(0.05, -1.1, 0.0), 0.28);
    var d = smin(v, apex, 0.45);
    let atr = min(length(p - vec3<f32>(0.5, 0.62, -0.05)) - 0.4, length(p - vec3<f32>(-0.48, 0.6, -0.05)) - 0.4);
    return smin(d, atr, 0.18);
}

// The aorta's path: up out of the heart, over the arch, down to the small vessels.
fn ht_aorta(p: vec3<f32>, r: f32) -> f32 {
    let a = HT_AT + vec3<f32>(-0.1, 0.55, 0.0);
    let b = vec3<f32>(-1.35, 1.35, 0.0);
    let c = vec3<f32>(-0.6, 1.75, -0.1);
    let d = vec3<f32>(0.3, 1.55, -0.1);
    let e = vec3<f32>(0.75, 0.6, 0.0);
    let f = vec3<f32>(0.95, 0.0, 0.0);
    var o = sd_capsule(p, a, b, r);
    o = smin(o, sd_capsule(p, b, c, r), 0.15);
    o = smin(o, sd_capsule(p, c, d, r), 0.15);
    o = smin(o, sd_capsule(p, d, e, r), 0.15);
    o = smin(o, sd_capsule(p, e, f, r), 0.15);
    return o;
}

fn map_heart(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 1.45, 0.0);
    // The heart, its ventricles drawn in as they push the stroke out.
    let hb = length(p - HT_AT) - 1.5;
    if (hb < 0.2) {
        let squeeze = clamp(D(0), 0.0, 1.0);
        let q = (p - HT_AT) * (1.0 + 0.16 * squeeze);
        o = un(o, U2(ht_shape(q) / (1.0 + 0.16 * squeeze) * 0.8, 20.0));
    } else {
        o = un(o, U2(hb, 0.0));
    }
    // The aorta, swollen by the pressure it holds.
    let r = 0.12 * D(1);
    let ab = sd_box(p - vec3<f32>(-0.3, 0.95, -0.05), vec3<f32>(1.35, 1.05, 0.35));
    o = un(o, U2(select(ab, ht_aorta(p, r), ab < 0.2), 5.0));
    // The small vessels: a fan of tubes out of the aorta's end, as wide as the model's.
    let rv = 0.018 * D(4);
    let base = vec3<f32>(0.95, 0.0, 0.0);
    if (p.x > 0.8) {
        var dv = 1e3;
        let reach = (p.y - base.y) * 1.4 / max(p.x - base.x, 0.05) + base.y;
        let k = clamp(round((reach + 0.9) / 0.2), 0.0, 8.0);
        for (var j = -1; j <= 1; j++) {
            let kk = clamp(k + f32(j), 0.0, 8.0);
            let end = vec3<f32>(2.35, -0.9 + kk * 0.2, (hash(vec3<f32>(kk, 1.0, 2.0)) - 0.5) * 0.6);
            dv = min(dv, sd_capsule(p, base, end, rv));
        }
        o = un(o, U2(dv, 16.0));
    }
    // The gauge: a dial facing the eye, 0 to 160 mmHg round three quarters of a turn.
    let g = p - GAUGE;
    // The gauge's stem down into the aorta's arch.
    o = un(o, U2(sd_capsule(p, GAUGE - vec3<f32>(0.0, 0.42, 0.0), vec3<f32>(0.55, 1.1, -0.05), 0.025), 11.0));
    let gb = length(g) - 0.5;
    if (gb > 0.1) { return un(o, U2(gb, 0.0)); }
    let gq = vec3<f32>(g.x, g.z, g.y);
    o = un(o, U2(sd_cyl(gq, 0.42, 0.03), 13.0));
    o = un(o, U2(sd_torus(gq - vec3<f32>(0.0, 0.0, 0.0), 0.43, 0.03), 11.0));
    let ang = atan2(g.x, g.y);
    let step = 0.75 * TAU / 8.0;
    let ti = clamp(round((ang + 0.375 * TAU) / step), 0.0, 8.0);
    let ta = -0.375 * TAU + ti * step;
    let tdir = vec3<f32>(sin(ta), cos(ta), 0.0);
    let face = vec3<f32>(0.0, 0.0, 0.035);
    o = un(o, U2(sd_capsule(g, tdir * 0.32 + face, tdir * 0.39 + face, 0.012), 0.0));
    let na = -0.375 * TAU + clamp(D(2), 0.0, 1.0) * 0.75 * TAU;
    let ndir = vec3<f32>(sin(na), cos(na), 0.0);
    o = un(o, U2(sd_capsule(g, vec3<f32>(0.0, 0.0, 0.04), ndir * 0.36 + vec3<f32>(0.0, 0.0, 0.04), 0.014), 5.0));
    let la = -0.375 * TAU + clamp(D(3), 0.0, 1.0) * 0.75 * TAU;
    let ldir = vec3<f32>(sin(la), cos(la), 0.0);
    o = un(o, U2(sd_sphere(g - ldir * 0.395 - vec3<f32>(0.0, 0.0, 0.03), 0.028), 18.0));
    return o;
}

fn vol_heart(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    // The blood leaving the heart: a glow at the aorta's root as strong as the outflow now.
    let c = HT_AT + vec3<f32>(-0.1, 0.75, 0.0);
    let b = dot(c - ro, rd);
    if (b < 0.0 || b > tmax + 0.3) { return vec4<f32>(0.0); }
    let d2 = dot(c - ro, c - ro) - b * b;
    let g = exp(-d2 * 30.0) * clamp(D(5), 0.0, 1.0);
    return vec4<f32>(lin(vec3<f32>(1.0, 0.40, 0.36)) * g * 0.8, 0.0);
}
fn paint_heart(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
