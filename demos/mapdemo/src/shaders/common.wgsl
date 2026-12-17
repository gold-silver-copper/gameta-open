// Shared by every shader: constants, noise, colour maps and the map
// projections.

import package::engine::math::{PI, sat};
import package::engine::noise::gnoise;

const HALF_PI: f32 = 1.57079633;
const DEG: f32 = 0.01745329;
const SQRT2: f32 = 1.41421356;

const N_CITIES: u32 = 48u;
const N_COUNTRIES: u32 = 256u;
const N_PART: u32 = 16384u;   // wind particles
const PART_H: u32 = 16u;      // trail points per particle
const PART_SPEED: f32 = 0.09;

// Projection ids (kept in step with `timeline.rs`).
const P_GLOBE: i32 = 0;
const P_EQUIRECT: i32 = 1;
const P_MERCATOR: i32 = 2;
const P_MOLLWEIDE: i32 = 3;
const P_ROBINSON: i32 = 4;
const P_WINKEL: i32 = 5;
const P_HAMMER: i32 = 6;
const P_SINUSOIDAL: i32 = 7;
const P_ORTHO: i32 = 8;
const P_STEREO: i32 = 9;
const P_AEQD: i32 = 10;
const P_LAEA: i32 = 11;
const P_ALBERS: i32 = 12;
const P_LCC: i32 = 13;
const P_GOODE: i32 = 14;
const P_EQUAL_EARTH: i32 = 15;
const P_GALL_PETERS: i32 = 16;
const P_BONNE: i32 = 17;
const P_GNOMONIC: i32 = 18;
const P_CYLINDER: i32 = 19;

fn sphere_dir(lat: f32, lon: f32) -> vec3<f32> {
    let c = cos(lat);
    return vec3<f32>(c * sin(lon), sin(lat), c * cos(lon));
}

fn dir_lat(g: vec3<f32>) -> f32 { return asin(clamp(g.y, -1.0, 1.0)); }
fn dir_lon(g: vec3<f32>) -> f32 { return atan2(g.x, g.z); }

// ---------------------------------------------------------------- noise

fn ridged(p0: vec3<f32>, octaves: i32) -> f32 {
    var p = p0;
    var a = 0.5;
    var s = 0.0;
    var w = 1.0;
    for (var i = 0; i < octaves; i = i + 1) {
        var n = 1.0 - abs(gnoise(p));
        n = n * n * w;
        w = sat(n * 1.5);
        s = s + a * n;
        p = p * 2.07 + vec3<f32>(1.7, 9.2, 4.4);
        a = a * 0.5;
    }
    return s;
}

// ---------------------------------------------------------------- colours

fn turbo(x: f32) -> vec3<f32> {
    let t = sat(x);
    let v4 = vec4<f32>(1.0, t, t * t, t * t * t);
    let v2 = v4.zw * v4.z;
    return vec3<f32>(
        dot(v4, vec4<f32>(0.13572138, 4.61539260, -42.66032258, 132.13108234)) + dot(v2, vec2<f32>(-152.94239396, 59.28637943)),
        dot(v4, vec4<f32>(0.09140261, 2.19418839, 4.84296658, -14.18503333)) + dot(v2, vec2<f32>(4.27729857, 2.82956604)),
        dot(v4, vec4<f32>(0.10667330, 12.64194608, -60.58204836, 110.36276771)) + dot(v2, vec2<f32>(-89.90310912, 27.34824973)));
}

fn viridis(x: f32) -> vec3<f32> {
    let t = sat(x);
    let c0 = vec3<f32>(0.2777273272234177, 0.005407344544966578, 0.3340998053353061);
    let c1 = vec3<f32>(0.1050930431085774, 1.404613529898575, 1.384590162594685);
    let c2 = vec3<f32>(-0.3308618287255563, 0.214847559468213, 0.09509516302823659);
    let c3 = vec3<f32>(-4.634230498983486, -5.799100973351585, -19.33244095627987);
    let c4 = vec3<f32>(6.228269936347081, 14.17993336680509, 56.69055260068105);
    let c5 = vec3<f32>(4.776384997670288, -13.74514537774601, -65.35303263337234);
    let c6 = vec3<f32>(-5.435455855934631, 4.645852612178535, 26.3124352495832);
    return c0 + t * (c1 + t * (c2 + t * (c3 + t * (c4 + t * (c5 + t * c6)))));
}

fn magma(x: f32) -> vec3<f32> {
    let t = sat(x);
    let c0 = vec3<f32>(-0.002136485053939582, -0.000749655052795221, -0.005386127855323933);
    let c1 = vec3<f32>(0.2516605407371642, 0.6775232436837668, 2.494026599312351);
    let c2 = vec3<f32>(8.353717279216625, -3.577719514958484, 0.3144679030132573);
    let c3 = vec3<f32>(-27.66873308576866, 14.26473078096533, -13.64921318813922);
    let c4 = vec3<f32>(52.17613981234068, -27.94360607168351, 12.94416944238394);
    let c5 = vec3<f32>(-50.76852536473588, 29.04658282127291, 4.23415299384598);
    let c6 = vec3<f32>(18.65570506591883, -11.48977351997711, -5.601961508734096);
    return c0 + t * (c1 + t * (c2 + t * (c3 + t * (c4 + t * (c5 + t * c6)))));
}

fn hue(h: f32) -> vec3<f32> {
    return sat3(abs(fract(h + vec3<f32>(0.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0) - 1.0);
}

fn sat3(v: vec3<f32>) -> vec3<f32> { return clamp(v, vec3<f32>(0.0), vec3<f32>(1.0)); }

fn lin3(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

// ---------------------------------------------------------------- projections
// Every projection maps aspect-frame latitude/longitude (radians) to a
// position: flat maps in the z = 0 plane, the globe as a unit sphere.
// `cphi`/`clam` is the centre of the mesh cell, which picks the lobe of an
// interrupted projection so no triangle straddles a cut.

fn mollweide_theta(phi: f32) -> f32 {
    var th = phi;
    let tgt = PI * sin(phi);
    for (var i = 0; i < 12; i = i + 1) {
        let d = 2.0 + 2.0 * cos(2.0 * th);
        th = th - (2.0 * th + sin(2.0 * th) - tgt) / max(d, 1e-3);
        th = clamp(th, -HALF_PI, HALF_PI);
    }
    return th;
}

fn p_mollweide(phi: f32, lam: f32) -> vec2<f32> {
    let th = mollweide_theta(phi);
    return vec2<f32>(2.0 * SQRT2 / PI * lam * cos(th), SQRT2 * sin(th));
}

fn p_robinson(phi: f32, lam: f32) -> vec2<f32> {
    var xs = array<f32, 20>(1.0000, 0.9986, 0.9954, 0.9900, 0.9822, 0.9730, 0.9600, 0.9427, 0.9216, 0.8962,
        0.8679, 0.8350, 0.7986, 0.7597, 0.7186, 0.6732, 0.6213, 0.5722, 0.5322, 0.5322);
    var ys = array<f32, 20>(0.0000, 0.0620, 0.1240, 0.1860, 0.2480, 0.3100, 0.3720, 0.4340, 0.4958, 0.5571,
        0.6176, 0.6769, 0.7346, 0.7903, 0.8435, 0.8936, 0.9394, 0.9761, 1.0000, 1.0000);
    let a = clamp(abs(phi) / DEG / 5.0, 0.0, 18.0);
    let i = min(u32(floor(a)), 18u);
    let f = a - f32(i);
    let x = mix(xs[i], xs[i + 1u], f);
    let y = mix(ys[i], ys[i + 1u], f);
    return vec2<f32>(0.8487 * x * lam, 1.3523 * y * sign(phi));
}

fn p_winkel(phi: f32, lam: f32) -> vec2<f32> {
    let a = acos(clamp(cos(phi) * cos(lam * 0.5), -1.0, 1.0));
    var sinc = 1.0;
    if (a > 1e-4) { sinc = sin(a) / a; }
    let x = 0.5 * (lam * (2.0 / PI) + 2.0 * cos(phi) * sin(lam * 0.5) / sinc);
    let y = 0.5 * (phi + sin(phi) / sinc);
    return vec2<f32>(x, y);
}

fn p_hammer(phi: f32, lam: f32) -> vec2<f32> {
    let d = sqrt(1.0 + cos(phi) * cos(lam * 0.5));
    return vec2<f32>(2.0 * SQRT2 * cos(phi) * sin(lam * 0.5) / d, SQRT2 * sin(phi) / d);
}

fn p_equal_earth(phi: f32, lam: f32) -> vec2<f32> {
    let a1 = 1.340264;
    let a2 = -0.081106;
    let a3 = 0.000893;
    let a4 = 0.003796;
    let th = asin(0.8660254 * sin(phi));
    let t2 = th * th;
    let t6 = t2 * t2 * t2;
    let x = 2.0 * 1.7320508 * lam * cos(th) / (3.0 * (9.0 * a4 * t6 * t2 + 7.0 * a3 * t6 + 3.0 * a2 * t2 + a1));
    let y = th * (a1 + a2 * t2 + t6 * (a3 + a4 * t2));
    return vec2<f32>(x, y);
}

// Azimuthal family around the aspect origin: radius r(c) along the
// azimuth. Near the antipode the azimuth is undefined, so it comes from
// the mesh cell's centre instead.
fn p_azimuthal(phi: f32, lam: f32, cphi: f32, clam: f32, kind: i32) -> vec2<f32> {
    let cosc = clamp(cos(phi) * cos(lam), -1.0, 1.0);
    let c = acos(cosc);
    var d = vec2<f32>(cos(phi) * sin(lam), sin(phi));
    if (length(d) < 0.03) {
        d = vec2<f32>(cos(cphi) * sin(clam), sin(cphi));
    }
    d = d / max(length(d), 1e-6);
    var r = sin(c);
    if (kind == P_STEREO) {
        r = 2.0 * tan(min(c, 2.6) * 0.5);
    } else if (kind == P_AEQD) {
        r = c;
    } else if (kind == P_LAEA) {
        r = 2.0 * sin(c * 0.5);
    } else if (kind == P_GNOMONIC) {
        r = tan(min(c, 1.27));
    }
    return d * r;
}

fn p_albers(phi: f32, lam: f32) -> vec2<f32> {
    let p1 = 29.5 * DEG;
    let p2 = 45.5 * DEG;
    let p0 = 23.0 * DEG;
    let n = 0.5 * (sin(p1) + sin(p2));
    let c = cos(p1) * cos(p1) + 2.0 * n * sin(p1);
    let r0 = sqrt(c - 2.0 * n * sin(p0)) / n;
    let r = sqrt(max(c - 2.0 * n * sin(phi), 0.0)) / n;
    let th = n * lam;
    return vec2<f32>(r * sin(th), r0 - r * cos(th));
}

fn p_lcc(phi0: f32, lam: f32) -> vec2<f32> {
    let p1 = 35.0 * DEG;
    let p2 = 65.0 * DEG;
    let pc = 52.0 * DEG;
    let phi = max(phi0, -55.0 * DEG);
    let n = log(cos(p1) / cos(p2)) / log(tan(PI / 4.0 + p2 / 2.0) / tan(PI / 4.0 + p1 / 2.0));
    let f = cos(p1) * pow(tan(PI / 4.0 + p1 / 2.0), n) / n;
    let r = f / pow(tan(PI / 4.0 + phi / 2.0), n);
    let r0 = f / pow(tan(PI / 4.0 + pc / 2.0), n);
    let th = n * lam;
    return vec2<f32>(r * sin(th), r0 - r * cos(th));
}

fn p_bonne(phi: f32, lam: f32) -> vec2<f32> {
    let p1 = 50.0 * DEG;
    let cot1 = 1.0 / tan(p1);
    let r = cot1 + p1 - phi;
    let e = lam * cos(phi) / max(r, 1e-4);
    return vec2<f32>(r * sin(e), cot1 - r * cos(e));
}

fn p_goode(phi: f32, lam: f32, cphi: f32, clam: f32) -> vec2<f32> {
    var l0 = 0.0;
    if (cphi >= 0.0) {
        if (clam < -40.0 * DEG) { l0 = -100.0 * DEG; } else { l0 = 30.0 * DEG; }
    } else {
        if (clam < -100.0 * DEG) { l0 = -160.0 * DEG; }
        else if (clam < -20.0 * DEG) { l0 = -60.0 * DEG; }
        else if (clam < 80.0 * DEG) { l0 = 20.0 * DEG; }
        else { l0 = 140.0 * DEG; }
    }
    let dl = lam - l0;
    let lim = 40.7417 * DEG;
    var xy: vec2<f32>;
    if (abs(phi) < lim) {
        xy = vec2<f32>(dl * cos(phi), phi);
    } else {
        let m = p_mollweide(phi, dl);
        xy = vec2<f32>(m.x, m.y - 0.0528 * sign(phi));
    }
    return vec2<f32>(xy.x + l0, xy.y);
}

// Raw projection; returns xy and a fit (scale, y offset) so every map
// fills about the same frame.
fn project_flat(i: i32, phi: f32, lam: f32, cphi: f32, clam: f32) -> vec2<f32> {
    switch (i) {
        case 1: { return vec2<f32>(lam, phi) * 0.76; }
        case 2: {
            let p = clamp(phi, -1.42, 1.42);
            return vec2<f32>(lam, log(tan(PI / 4.0 + p / 2.0))) * 0.62;
        }
        case 3: { return p_mollweide(phi, lam) * 0.86; }
        case 4: { return p_robinson(phi, lam) * 0.9; }
        case 5: { return p_winkel(phi, lam) * 0.93; }
        case 6: { return p_hammer(phi, lam) * 0.86; }
        case 7: { return vec2<f32>(lam * cos(phi), phi) * 0.76; }
        case 8: { return vec2<f32>(cos(phi) * sin(lam), sin(phi)) * 1.3; }
        case 9: { return p_azimuthal(phi, lam, cphi, clam, P_STEREO) * 0.5; }
        case 10: { return p_azimuthal(phi, lam, cphi, clam, P_AEQD) * 0.43; }
        case 11: { return p_azimuthal(phi, lam, cphi, clam, P_LAEA) * 0.66; }
        case 12: { return (p_albers(phi, lam) - vec2<f32>(0.0, -0.35)) * 0.62; }
        case 13: { return (p_lcc(phi, lam) - vec2<f32>(0.0, -0.6)) * 0.5; }
        case 14: { return p_goode(phi, lam, cphi, clam) * 0.76; }
        case 15: { return p_equal_earth(phi, lam) * 0.9; }
        case 16: { return vec2<f32>(lam * 0.70710678, sin(phi) / 0.70710678) * 1.0; }
        case 17: { return (p_bonne(phi, lam) - vec2<f32>(0.0, -0.75)) * 0.62; }
        case 18: { return p_azimuthal(phi, lam, cphi, clam, P_GNOMONIC) * 0.62; }
        default: { return vec2<f32>(lam, phi) * 0.76; }
    }
}

fn project(i: i32, phi: f32, lam: f32, cphi: f32, clam: f32) -> vec3<f32> {
    if (i == P_GLOBE) {
        return sphere_dir(phi, lam);
    }
    if (i == P_CYLINDER) {
        // The map wrapped round a cylinder: halfway between globe and plate carree.
        return vec3<f32>(sin(lam), phi * 0.76, cos(lam));
    }
    return vec3<f32>(project_flat(i, phi, lam, cphi, clam), 0.0);
}

// Which aspect points a projection shows: > 0 inside.
fn proj_valid(i: i32, phi: f32, lam: f32) -> f32 {
    let cosc = cos(phi) * cos(lam);
    switch (i) {
        case 8: { return cosc; }
        case 9: { return cosc + 0.3; }
        case 18: { return cosc - 0.42; }
        case 13: { return phi + 52.0 * DEG; }
        default: { return 1.0; }
    }
}

fn proj_up(i: i32, pos: vec3<f32>) -> vec3<f32> {
    if (i == P_GLOBE) { return normalize(pos); }
    if (i == P_CYLINDER) { return normalize(vec3<f32>(pos.x, 0.0, pos.z)); }
    return vec3<f32>(0.0, 0.0, 1.0);
}

// ---------------------------------------------------------------- wind
// A stream function: zonal bands (trade winds, westerlies, polar
// easterlies) plus drifting eddies. Its contours are the streamlines.
fn wind_psi(g: vec3<f32>, t: f32) -> f32 {
    let lat = dir_lat(g);
    return sin(4.0 * lat) * 0.25
        + 0.07 * gnoise(g * 2.5 + vec3<f32>(t * 0.05, 0.0, t * 0.035))
        + 0.03 * gnoise(g * 6.0 + vec3<f32>(0.0, t * 0.08, 0.0));
}

// Tangent wind velocity: the stream function's gradient turned 90 degrees,
// so the flow has no divergence and follows the contours.
fn wind_vel(g: vec3<f32>, t: f32) -> vec3<f32> {
    let e = 0.01;
    let grad = vec3<f32>(
        wind_psi(g + vec3<f32>(e, 0.0, 0.0), t) - wind_psi(g - vec3<f32>(e, 0.0, 0.0), t),
        wind_psi(g + vec3<f32>(0.0, e, 0.0), t) - wind_psi(g - vec3<f32>(0.0, e, 0.0), t),
        wind_psi(g + vec3<f32>(0.0, 0.0, e), t) - wind_psi(g - vec3<f32>(0.0, 0.0, e), t)) / (2.0 * e);
    let gt = grad - g * dot(g, grad);
    return cross(g, gt);
}
