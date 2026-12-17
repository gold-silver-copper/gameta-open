// The atmosphere, physically based (HDR): single scattering of sunlight by
// air (Rayleigh) and haze (Mie, forward-peaked), with ozone's absorption,
// in a spherical shell 100 km thick, marched along each ray; the light
// reaching each sample through the air towards the Sun comes from
// Schüler's approximation of the Chapman function (no tables). A small
// share of light scattered more than once is added back so twilight and
// the horizon aren't too dark.
//
// It gives the sky from anywhere (on the ground, in the cockpit, or from
// orbit at the globe's limb), the Sun's disc reddened through the air,
// the haze between the eye and anything it sees (aerial perspective), and
// the colour of sunlight and skylight at a point (to light surfaces).
//
// Every direction and the Sun are in one frame (geographic in the geo
// layers); `up` is the eye's zenith and `height_m` its height above the
// ground (sea level).

const ATMOS_EARTH_M: f32 = 6371000.0;
const ATMOS_TOP_M: f32 = 100000.0;
const ATMOS_HR: f32 = 8000.0;
const ATMOS_HM: f32 = 1200.0;
// Scattering per metre at sea level.
const ATMOS_RAY: vec3<f32> = vec3<f32>(5.802e-6, 13.558e-6, 33.1e-6);
const ATMOS_MIE: f32 = 3.996e-6;
const ATMOS_MIE_EXT: f32 = 4.44e-6;
// Ozone's absorption per metre at its peak (25 km), and its column (m of
// peak density) straight up.
const ATMOS_OZONE: vec3<f32> = vec3<f32>(0.650e-6, 1.881e-6, 0.085e-6);
const ATMOS_OZONE_COL: f32 = 15000.0;
const ATMOS_G: f32 = 0.8;
// The Sun's light (the scene's HDR units).
const ATMOS_SUN: f32 = 18.0;

// The column (metres of sea-level density) from a point `h` above the
// ground towards a direction with cosine `mu` from its zenith, out of a
// layer of scale height `hs` (Schüler 2012; through the ground: the
// light is gone).
fn atmos_chapman(h: f32, mu: f32, hs: f32) -> f32 {
    let hh = max(h, 0.0);
    let r = ATMOS_EARTH_M + hh;
    let x = r / hs;
    let c = sqrt(1.5707963 * x);
    let e = exp(-hh / hs);
    if (mu >= 0.0) {
        return hs * e * c / ((c - 1.0) * mu + 1.0);
    }
    // Twice the column through the ray's lowest point (`-low` up), less
    // the part behind the point.
    let s = sqrt(1.0 - mu * mu);
    let low = r * mu * mu / (1.0 + s) - hh;
    let c0 = sqrt(1.5707963 * s * x);
    return hs * (2.0 * c0 * exp(min(low, 0.0) / hs) - e * c / ((c - 1.0) * -mu + 1.0));
}

// The light of the Sun reaching a point `h` above the ground, its zenith
// at `mu` from the Sun's direction: 1 in space, red and dim through the
// air near the horizon, 0 past the Earth's shadow (softened over the
// Sun's disc and the refraction near it).
fn atmos_sun_through(h: f32, mu: f32) -> vec3<f32> {
    let r = ATMOS_EARTH_M + max(h, 0.0);
    // The horizon's dip from the point: below it the Earth hides the Sun.
    let horizon = -sqrt(max(1.0 - (ATMOS_EARTH_M / r) * (ATMOS_EARTH_M / r), 0.0));
    let lit = smoothstep(horizon - 0.01, horizon + 0.004, mu);
    let m = max(mu, horizon + 0.001);
    let cr = atmos_chapman(h, m, ATMOS_HR);
    let cm = atmos_chapman(h, m, ATMOS_HM);
    let co = ATMOS_OZONE_COL * cr / (ATMOS_HR * exp(-max(h, 0.0) / ATMOS_HR) + 1.0);
    return exp(-(ATMOS_RAY * cr + ATMOS_MIE_EXT * cm + ATMOS_OZONE * co)) * lit;
}

fn atmos_phase_r(c: f32) -> f32 {
    return 3.0 / (16.0 * 3.14159265) * (1.0 + c * c);
}

fn atmos_phase_m(c: f32) -> f32 {
    let g = ATMOS_G;
    let k = 3.0 / (8.0 * 3.14159265) * (1.0 - g * g) / (2.0 + g * g);
    return k * (1.0 + c * c) / pow(max(1.0 + g * g - 2.0 * g * c, 1e-4), 1.5);
}

struct AtmosRay {
    // The light scattered into the ray towards the eye (HDR).
    light: vec3<f32>,
    // What is left of light from its end.
    through: vec3<f32>,
};

// Where a ray from `o` (metres from the Earth's centre) along `d` meets
// the sphere of radius `r`: (near, far), far < 0 if it misses.
fn atmos_sphere(o: vec3<f32>, d: vec3<f32>, r: f32) -> vec2<f32> {
    let b = dot(o, d);
    let c = dot(o, o) - r * r;
    let disc = b * b - c;
    if (disc < 0.0) { return vec2<f32>(-1.0); }
    let s = sqrt(disc);
    return vec2<f32>(-b - s, -b + s);
}

// The air along the ray from `o` (metres from the Earth's centre) along
// `d` for up to `tmax` metres (past the top, or to the ground), in
// `steps` samples; `sun` the direction to the Sun.
fn atmos_march(o: vec3<f32>, d: vec3<f32>, tmax: f32, sun: vec3<f32>, steps: u32) -> AtmosRay {
    var out: AtmosRay;
    out.light = vec3<f32>(0.0);
    out.through = vec3<f32>(1.0);
    let top = atmos_sphere(o, d, ATMOS_EARTH_M + ATMOS_TOP_M);
    if (top.y <= 0.0) { return out; }
    let t0 = max(top.x, 0.0);
    var t1 = min(top.y, tmax);
    let ground = atmos_sphere(o, d, ATMOS_EARTH_M);
    if (ground.x > 0.0) { t1 = min(t1, ground.x); }
    if (t1 <= t0) { return out; }
    let cs = dot(d, sun);
    let pr = atmos_phase_r(cs);
    let pm = atmos_phase_m(cs);
    var depth_r = 0.0;
    var depth_m = 0.0;
    var depth_o = 0.0;
    var sr = vec3<f32>(0.0);
    var sm = vec3<f32>(0.0);
    var ms = vec3<f32>(0.0);
    var prev = t0;
    let n = f32(steps);
    for (var i = 0u; i < steps; i = i + 1u) {
        // Samples closer together near the eye (where the haze is).
        let a = (f32(i) + 1.0) / n;
        let t = t0 + (t1 - t0) * a * a;
        let tm = 0.5 * (prev + t);
        let dt = t - prev;
        prev = t;
        let p = o + d * tm;
        let r = length(p);
        let h = r - ATMOS_EARTH_M;
        let dr = exp(-max(h, 0.0) / ATMOS_HR) * dt;
        let dm = exp(-max(h, 0.0) / ATMOS_HM) * dt;
        let doz = max(1.0 - abs(h - 25000.0) / 15000.0, 0.0) * dt;
        depth_r += dr;
        depth_m += dm;
        depth_o += doz;
        let view = exp(-(ATMOS_RAY * depth_r + ATMOS_MIE_EXT * depth_m + ATMOS_OZONE * depth_o));
        let mu = dot(p / r, sun);
        let lit = atmos_sun_through(h, mu) * view;
        sr += lit * dr;
        sm += lit * dm;
        // Light scattered more than once: roughly isotropic, from the
        // daylit sky round the sample.
        ms += view * dr * smoothstep(-0.25, 0.3, mu) * (0.35 + 0.65 * sat_a(mu));
    }
    out.through = exp(-(ATMOS_RAY * depth_r + ATMOS_MIE_EXT * depth_m + ATMOS_OZONE * depth_o));
    out.light = ATMOS_SUN * (ATMOS_RAY * (sr * pr + ms * 0.035) + ATMOS_MIE * sm * pm);
    return out;
}

fn sat_a(x: f32) -> f32 {
    return clamp(x, 0.0, 1.0);
}

// The eye `height_m` up along `up`, in metres from the Earth's centre.
fn atmos_eye(up: vec3<f32>, height_m: f32) -> vec3<f32> {
    return up * (ATMOS_EARTH_M + max(height_m, 0.5));
}

// The light of the air alone along `d` (no Sun's disc).
fn atmos_air(d: vec3<f32>, up: vec3<f32>, sun: vec3<f32>, height_m: f32) -> vec3<f32> {
    let r = atmos_march(atmos_eye(up, height_m), d, 1e9, sun, 24u);
    // Night: a faint deep blue that is lighter at the horizon (airglow).
    let low = 1.0 - sat_a(dot(d, up));
    return r.light + vec3<f32>(0.0012, 0.0024, 0.006) * (0.4 + low);
}

// The colour of the sky looking along `d`, with the Sun's disc.
fn atmos_sky(d: vec3<f32>, up: vec3<f32>, sun: vec3<f32>, height_m: f32) -> vec3<f32> {
    let o = atmos_eye(up, height_m);
    let r = atmos_march(o, d, 1e9, sun, 24u);
    let low = 1.0 - sat_a(dot(d, up));
    var c = r.light + vec3<f32>(0.0012, 0.0024, 0.006) * (0.4 + low);
    // The disc (0.27 degrees), a little darker at its rim, unless the
    // ground is in the way.
    let cs = dot(d, sun);
    let ground = atmos_sphere(o, d, ATMOS_EARTH_M);
    if (ground.x < 0.0) {
        let disc = smoothstep(0.999986, 0.999991, cs) * (0.6 + 0.4 * smoothstep(0.999986, 0.999996, cs));
        c += r.through * disc * ATMOS_SUN * 2.5;
    }
    return c;
}

// `colour` at `dist_m` along `d`: dimmed by the air between and with the
// light the air scatters towards the eye added (aerial perspective).
fn atmos_haze(colour: vec3<f32>, dist_m: f32, d: vec3<f32>, up: vec3<f32>, sun: vec3<f32>, height_m: f32) -> vec3<f32> {
    let r = atmos_march(atmos_eye(up, height_m), d, max(dist_m, 1.0), sun, 8u);
    return colour * r.through + r.light;
}

// Sunlight reaching a point `height_m` up (zenith `up`), as surfaces are
// lit by it: white at noon, golden low down, red at sunset, 0 at night.
fn atmos_sunlight(up: vec3<f32>, sun: vec3<f32>, height_m: f32) -> vec3<f32> {
    return atmos_sun_through(height_m, dot(up, sun)) * ATMOS_SUN * 0.075;
}

// Skylight on a surface facing up at a point `height_m` up: the sky's
// blue by day, deep blue at dusk.
fn atmos_skylight(up: vec3<f32>, sun: vec3<f32>, height_m: f32) -> vec3<f32> {
    let s = dot(up, sun);
    let day = smoothstep(-0.2, 0.3, s);
    let t = atmos_sun_through(height_m, max(s, 0.02));
    return (vec3<f32>(0.32, 0.45, 0.75) * day + vec3<f32>(0.002, 0.004, 0.01)) * mix(vec3<f32>(1.0), t, 0.4) * 0.5;
}
