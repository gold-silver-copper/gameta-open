// The stress axis: the hypothalamus at the floor of the brain, the pituitary
// hanging below it on its stalk, an adrenal gland capping its kidney (cut open
// at the front: the cortex round the medulla). Each gland glows as strongly as
// its hormone stands now: D(0) CRH, D(1) ACTH, D(2) cortisol (shares of the
// most, x / (10 + x) of each level in ng/L). Three open vessels carry the
// hormones as molecules, as many as each level gives: D(3) CRH from the
// hypothalamus to the pituitary (pink), D(4) ACTH from the pituitary to the
// adrenal (violet), D(5) cortisol from the adrenal back to the hypothalamus
// (gold), spaced evenly along each vessel.
// Nothing here moves with time: only the model's numbers move it, through D.

const HP_H: vec3<f32> = vec3<f32>(-1.55, 1.3, 0.0);
const HP_P: vec3<f32> = vec3<f32>(-1.05, 0.3, 0.0);
const HP_K: vec3<f32> = vec3<f32>(1.35, -1.15, 0.0);
const HP_A: vec3<f32> = vec3<f32>(1.38, -0.42, 0.0);
const HP_TUBE: f32 = 0.075;
const HP_MOL: f32 = 0.032;

fn hp_ellipsoid(p: vec3<f32>, r: vec3<f32>) -> f32 {
    return (length(p / r) - 1.0) * min(min(r.x, r.y), r.z);
}

// Point j (0 to 3) of vessel v's path.
fn hp_point(v: i32, j: i32) -> vec3<f32> {
    if (v == 0) {
        let a = HP_H + vec3<f32>(0.3, -0.22, 0.08);
        let b = HP_P + vec3<f32>(0.18, 0.2, 0.08);
        return mix(a, b, f32(j) / 3.0);
    }
    if (v == 1) {
        if (j == 0) { return HP_P + vec3<f32>(0.32, -0.12, 0.0); }
        if (j == 1) { return vec3<f32>(-0.35, -0.35, 0.15); }
        if (j == 2) { return vec3<f32>(0.45, -0.25, 0.2); }
        return HP_A + vec3<f32>(-0.42, 0.06, 0.05);
    }
    if (j == 0) { return HP_A + vec3<f32>(0.38, 0.12, -0.05); }
    if (j == 1) { return vec3<f32>(2.0, 0.55, -0.55); }
    if (j == 2) { return vec3<f32>(0.3, 1.85, -0.6); }
    return HP_H + vec3<f32>(0.32, 0.2, -0.12);
}

fn hp_len(v: i32) -> f32 {
    var l = 0.0;
    for (var j = 0; j < 3; j++) { l += length(hp_point(v, j + 1) - hp_point(v, j)); }
    return l;
}

// The point a share u of the way along vessel v.
fn hp_along(v: i32, u: f32) -> vec3<f32> {
    var left = u * hp_len(v);
    for (var j = 0; j < 3; j++) {
        let a = hp_point(v, j);
        let b = hp_point(v, j + 1);
        let l = length(b - a);
        if (left <= l || j == 2) { return mix(a, b, clamp(left / max(l, 1e-4), 0.0, 1.0)); }
        left -= l;
    }
    return hp_point(v, 3);
}

// Vessel v: a tube cut open toward the viewer, and its n molecules.
fn hp_vessel(p: vec3<f32>, v: i32, n: f32) -> vec2<f32> {
    var axis = 1e3;
    var at = 0.0;
    var walked = 0.0;
    for (var j = 0; j < 3; j++) {
        let a = hp_point(v, j);
        let b = hp_point(v, j + 1);
        let ab = b - a;
        let l = length(ab);
        let t = clamp(dot(p - a, ab) / (l * l), 0.0, 1.0);
        let d = length(p - a - ab * t);
        if (d < axis) { axis = d; at = walked + t * l; }
        walked += l;
    }
    let s = at / max(walked, 1e-4);
    if (axis > HP_TUBE + 0.1) { return U2(axis - HP_TUBE - 0.02, 0.0); }
    let shell = abs(axis - HP_TUBE) - 0.012;
    // Open toward the viewer: the front of the wall cut away.
    var o = U2(max(shell, p.z - 0.02 - hp_along(v, s).z), 20.0);
    if (n >= 0.5) {
        let k0 = clamp(floor(s * n - 0.5), 0.0, n - 1.0);
        for (var i = 0; i < 2; i++) {
            let k = min(k0 + f32(i), n - 1.0);
            let jit = (hash3(vec3<f32>(k, f32(v), 3.0)) - 0.5) * HP_TUBE * 0.9;
            let c = hp_along(v, (k + 0.5) / n) + jit;
            o = un(o, U2(sd_sphere(p - c, HP_MOL), 14.0));
        }
    }
    return o;
}

fn hp_glands(p: vec3<f32>) -> vec2<f32> {
    // The hypothalamus: a lobed mass of brain tissue.
    var h = sd_sphere(p - HP_H, 0.3);
    h = smin(h, sd_sphere(p - HP_H - vec3<f32>(0.28, 0.06, 0.05), 0.24), 0.15);
    h = smin(h, sd_sphere(p - HP_H - vec3<f32>(-0.24, 0.1, -0.08), 0.22), 0.15);
    // The pituitary stalk and the gland: anterior lobe and the smaller posterior one.
    let stalk = sd_capsule(p, HP_H + vec3<f32>(0.1, -0.25, 0.0), HP_P + vec3<f32>(-0.04, 0.18, 0.0), 0.05);
    h = smin(h, stalk, 0.06);
    var pit = hp_ellipsoid(p - HP_P - vec3<f32>(0.08, 0.0, 0.0), vec3<f32>(0.25, 0.19, 0.21));
    pit = smin(pit, sd_sphere(p - HP_P - vec3<f32>(-0.15, 0.03, 0.0), 0.14), 0.05);
    h = smin(h, pit, 0.04);
    var o = U2(h, 17.0);
    // The kidney: a bean, its hilum turned in.
    var k = hp_ellipsoid(p - HP_K, vec3<f32>(0.4, 0.62, 0.3));
    k = smax(k, -sd_sphere(p - HP_K - vec3<f32>(-0.48, 0.0, 0.0), 0.24), 0.08);
    o = un(o, U2(k, 21.0));
    // The adrenal gland on its top: cortex round medulla, its front quarter cut away.
    let q = p - HP_A;
    var gland = hp_ellipsoid(q, vec3<f32>(0.36, 0.22, 0.24));
    gland = max(gland, -(q.y + 0.08));
    let medulla = hp_ellipsoid(q, vec3<f32>(0.19, 0.1, 0.12));
    // The front-right quarter (z > 0 and x > 0), negative inside.
    let quarter = max(-q.z, -q.x);
    let cortex = max(max(gland, -medulla), -quarter);
    o = un(o, U2(cortex, 17.0));
    o = un(o, U2(medulla, 1.0));
    return o;
}

fn map_hpa(p: vec3<f32>) -> vec2<f32> {
    var o = hp_glands(p);
    o = un(o, hp_vessel(p, 0, round(D(3))));
    o = un(o, hp_vessel(p, 1, round(D(4))));
    o = un(o, hp_vessel(p, 2, round(D(5))));
    return o;
}

fn vol_hpa(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }

// The glow of a gland (as its hormone stands) or of a molecule (its hormone's colour).
fn paint_hpa(p: vec3<f32>) -> vec3<f32> {
    let dh = length(p - HP_H);
    let dp = length(p - HP_P);
    let da = length(p - HP_A);
    if (dh < 0.65) { return lin(INK_PINK) * (0.03 + 0.55 * D(0)); }
    if (dp < 0.45) { return lin(INK_VIOLET) * (0.03 + 0.55 * D(1)); }
    if (da < 0.45) { return lin(INK_GOLD) * (0.03 + 0.55 * D(2)); }
    // A molecule: the colour of the vessel it lies in.
    var best = 1e3;
    var v = 0;
    for (var i = 0; i < 3; i++) {
        for (var j = 0; j < 3; j++) {
            let a = hp_point(i, j);
            let b = hp_point(i, j + 1);
            let ab = b - a;
            let t = clamp(dot(p - a, ab) / dot(ab, ab), 0.0, 1.0);
            let d = length(p - a - ab * t);
            if (d < best) { best = d; v = i; }
        }
    }
    if (v == 0) { return lin(INK_PINK) * 0.9; }
    if (v == 1) { return lin(INK_VIOLET) * 1.1; }
    return lin(INK_GOLD) * 0.9;
}
