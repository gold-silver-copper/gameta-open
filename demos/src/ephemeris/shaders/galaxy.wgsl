// The Milky Way from outside: a model, ray marched. An exponential disc
// of old stars, four trailing logarithmic arms (pitch 12 degrees) of young
// blue stars and pink H II regions, a bar 27 degrees from the Sun-centre
// line inside a bulge, and dust lanes along the arms' inner edges that
// absorb the light behind them. Units: kiloparsecs, galactocentric
// (x from the centre towards the Sun, z towards the north galactic pole);
// the Sun sits 8.178 kpc out. Clockwise as seen from the north, so the
// arms trail.

import package::engine::math::{PI, TAU};
import package::engine::hash::hash21;
import package::common::{V, to_world, ray_view, FOut, full_tri, vnoise, GAL_X, GAL_Y, GAL_Z};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full_tri(vi);
}


const R_SUN_KPC: f32 = 8.178;

fn sech2(x: f32) -> f32 {
    let c = cosh(clamp(x, -20.0, 20.0));
    return 1.0 / (c * c);
}

struct GalaxyAt {
    light: vec3<f32>,
    dust: f32,
};

fn galaxy_at(p: vec3<f32>) -> GalaxyAt {
    var o: GalaxyAt;
    let r = length(p.xy);
    let z = p.z;
    let phi = atan2(p.y, p.x);
    // Arm phase: four arms, the Sun between two of them; two major arms
    // (Scutum-Centaurus, Perseus) and two minor.
    let wind = log(max(r, 0.3) / R_SUN_KPC) / tan(0.2094);
    let a = 4.0 * (phi - wind) + PI;
    let k = round(a / TAU);
    let major = select(0.5, 1.0, fract(k * 0.5) < 0.25);
    // Clumps carried along the arms.
    let clump = vnoise(vec3<f32>(p.xy * 1.6, 3.0)) * 0.6 + vnoise(vec3<f32>(p.xy * 4.5, 9.0)) * 0.4;
    let reach = smoothstep(3.0, 4.2, r) * (1.0 - smoothstep(12.0, 15.5, r));
    let arm = pow(0.5 + 0.5 * cos(a + (clump - 0.5) * 1.1), 4.0) * reach * major;
    let dust_arm = pow(0.5 + 0.5 * cos(a - 0.45 + (clump - 0.5) * 1.1), 10.0) * reach * major;
    // The old disc, thin and thick.
    let disc = exp(-r / 2.6) * (sech2(z / 0.3) + 0.12 * sech2(z / 0.9));
    // The bar: its near end towards the Sun at positive longitude.
    let cb = cos(-0.471);
    let sb = sin(-0.471);
    let bx = p.x * cb + p.y * sb;
    let by = -p.x * sb + p.y * cb;
    let bulge = exp(-2.6 * sqrt((bx / 1.9) * (bx / 1.9) + (by / 0.6) * (by / 0.6) + (z / 0.45) * (z / 0.45)))
        + 0.5 * exp(-length(vec3<f32>(bx, by, z * 1.4)) / 0.3);
    let young = arm * exp(-r / 4.5) * sech2(z / 0.14) * (0.15 + 1.8 * clump * clump);
    let knots = smoothstep(0.8, 0.95, vnoise(vec3<f32>(p.xy * 30.0, z * 30.0))) * arm * sech2(z / 0.07);
    o.light = vec3<f32>(1.0, 0.83, 0.62) * disc * 2.0
        + vec3<f32>(1.0, 0.78, 0.5) * bulge * 5.0
        + vec3<f32>(0.5, 0.68, 1.0) * young * 11.0
        + vec3<f32>(1.0, 0.3, 0.45) * knots * 10.0;
    o.dust = (dust_arm * 1.0 + 0.05) * exp(-r / 5.0) * sech2(z / 0.06) * (0.3 + 1.4 * clump) * 140.0;
    return o;
}

@fragment
fn fs_galaxy(in: FOut) -> @location(0) vec4<f32> {
    let amt = V.fx.w;
    if (amt <= 0.0) { return vec4<f32>(0.0); }
    let dw = to_world(ray_view(in.ndc));
    // Into the galactocentric frame, in kpc.
    let ex = -GAL_X;
    let ey = -GAL_Y;
    let ez = GAL_Z;
    let cam = V.scam.xyz / 1000.0 - GAL_X * R_SUN_KPC;
    let o = vec3<f32>(dot(cam, ex), dot(cam, ey), dot(cam, ez));
    let d = vec3<f32>(dot(dw, ex), dot(dw, ey), dot(dw, ez));
    // Through the slab |z| < 2.2 kpc and the cylinder r < 17 kpc.
    var ta = 0.0;
    var tb = 1e6;
    if (abs(d.z) > 1e-5) {
        let t0 = (-2.2 - o.z) / d.z;
        let t1 = (2.2 - o.z) / d.z;
        ta = max(ta, min(t0, t1));
        tb = min(tb, max(t0, t1));
    } else if (abs(o.z) > 2.2) {
        return vec4<f32>(0.0);
    }
    let qa = dot(d.xy, d.xy);
    let qb = dot(o.xy, d.xy);
    let qc = dot(o.xy, o.xy) - 17.0 * 17.0;
    let disc = qb * qb - qa * qc;
    if (disc <= 0.0 || qa < 1e-9) { return vec4<f32>(0.0); }
    let sq = sqrt(disc);
    ta = max(ta, (-qb - sq) / qa);
    tb = min(tb, (-qb + sq) / qa);
    if (tb <= ta) { return vec4<f32>(0.0); }
    // Samples crowd towards the plane, where the dust and arms are thin.
    let tm = clamp(-o.z / select(d.z, 1e-5, abs(d.z) < 1e-5), ta, tb);
    let l1 = tm - ta;
    let l2 = tb - tm;
    let n = 80;
    let jit = hash21(in.pos.xy);
    var col = vec3<f32>(0.0);
    var trans = 1.0;
    for (var i = 0; i < n; i = i + 1) {
        let s = (f32(i) + jit) / f32(n) * 2.0 - 1.0;
        let side = select(l2, l1, s < 0.0);
        let t = tm + side * s * s * s;
        let dt = 3.0 * s * s * side * 2.0 / f32(n);
        let g = galaxy_at(o + d * t);
        col = col + trans * g.light * dt;
        trans = trans * exp(-g.dust * dt);
        if (trans < 0.01) { break; }
    }
    let k = amt * V.scam.w;
    return vec4<f32>(col * k * 0.15, (1.0 - trans) * amt);
}
