// ---------------------------------------------------------------- the tracer
// A Monte Carlo path tracer over the scene's distance field: several
// bounces a path, cosine-weighted diffuse and GGX specular (VNDF sampled)
// with multiple importance sampling of the sun and the hearth, dispersive
// glass that splits light into three wavelengths (Cauchy's law), Fresnel
// water, emissive channels and embers, a firefly clamp, and the frames
// gathered into a reprojected history.

@group(0) @binding(2) var hist_c: texture_2d<f32>;
@group(0) @binding(3) var hist_d: texture_2d<f32>;
@group(0) @binding(4) var out_c: texture_storage_2d<rgba32float, write>;
@group(0) @binding(5) var out_d: texture_storage_2d<r32float, write>;

const FAR: f32 = 120.0;
const SKY_T: f32 = 10000.0;

// ---------------------------------------------------------------- marching

struct Hit {
    t: f32,
    m: f32,
};

fn march(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, inside: bool, steps: i32) -> Hit {
    var t = 0.0;
    for (var i = 0; i < steps; i++) {
        let h = map(ro + rd * t);
        var d = h.x;
        if (inside) { d = -d; }
        if (d < 0.0006 * (1.0 + t)) {
            return Hit(t, h.y);
        }
        t = t + d * 0.92;
        if (t > tmax) { break; }
    }
    return Hit(-1.0, 0.0);
}

fn occluded(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> bool {
    var t = 0.0;
    for (var i = 0; i < 80; i++) {
        let d = map(ro + rd * t).x;
        if (d < 0.0008 * (1.0 + t)) { return true; }
        t = t + d * 0.95;
        if (t > tmax) { return false; }
    }
    return false;
}

fn normal(p: vec3<f32>) -> vec3<f32> {
    let e = vec2<f32>(0.0007, -0.0007);
    return normalize(
        e.xyy * map(p + e.xyy).x + e.yyx * map(p + e.yyx).x +
        e.yxy * map(p + e.yxy).x + e.xxx * map(p + e.xxx).x);
}

// ---------------------------------------------------------------- water

fn water_normal(p: vec3<f32>) -> vec3<f32> {
    let t = u.scene.y;
    let a = u.anim.z;
    var g = vec2<f32>(0.0);
    var ks = array<vec3<f32>, 4>(
        vec3<f32>(1.3, 0.4, 0.9), vec3<f32>(-0.7, 1.9, 1.3),
        vec3<f32>(2.9, -1.7, 2.1), vec3<f32>(-4.3, -3.1, 2.9));
    for (var i = 0; i < 4; i++) {
        let k = ks[i];
        let ph = dot(p.xz, k.xy) + t * k.z;
        g = g + k.xy * cos(ph) * a / (1.0 + f32(i));
    }
    return normalize(vec3<f32>(-g.x, 1.0, -g.y));
}

// ---------------------------------------------------------------- materials

const K_OPAQUE: i32 = 0;
const K_GLASS: i32 = 1;
const K_WATER: i32 = 2;
const K_LIGHT: i32 = 3;

struct Mat {
    base: vec3<f32>,
    emit: vec3<f32>,
    rough: f32,
    metal: f32,
    kind: i32,
    n: vec3<f32>,
};

fn ember_emit(p: vec3<f32>) -> vec3<f32> {
    let t = u.scene.y;
    let c = fbm(p * 7.0 + vec3<f32>(0.0, t * 0.6, 0.0));
    let hot = smoothstep(0.35, 0.75, c);
    return vec3<f32>(1.0, 0.36, 0.07) * u.glow.y * (6.0 + 22.0 * hot);
}

fn shield_paint(p: vec3<f32>) -> vec3<f32> {
    let side = select(0.0, 1.0, p.x > 0.0);
    let k = floor((p.z - 1.5) / 3.0 + 0.5) + side * 7.0;
    let h = hash1(k * 3.3);
    var a = vec3<f32>(0.5, 0.07, 0.04);
    var b = vec3<f32>(0.72, 0.68, 0.6);
    if (h > 0.33) { a = vec3<f32>(0.08, 0.14, 0.38); b = vec3<f32>(0.62, 0.42, 0.12); }
    if (h > 0.66) { a = vec3<f32>(0.1, 0.25, 0.12); b = vec3<f32>(0.5, 0.06, 0.04); }
    let sz = p.z - 3.0 * floor((p.z - 1.5) / 3.0 + 0.5) - 1.5;
    let ang = atan2(p.y - 1.95, sz) + h * 3.0;
    let quarter = select(a, b, fract(ang / PI * 2.0) > 0.5);
    let wear = 0.75 + 0.25 * vnoise(p * 9.0);
    return quarter * wear;
}

fn material(p: vec3<f32>, n: vec3<f32>, id: f32) -> Mat {
    var m = Mat(vec3<f32>(0.5), vec3<f32>(0.0), 0.5, 0.0, K_OPAQUE, n);
    let glow = u.glow.x;
    if (id == M_OBSIDIAN) {
        m.base = vec3<f32>(0.012, 0.012, 0.016);
        m.rough = 0.06 + 0.05 * vnoise(p * 3.0);
    } else if (id == M_GOLD) {
        m.base = vec3<f32>(1.0, 0.74, 0.32);
        m.metal = 1.0;
        m.rough = 0.16 + 0.12 * vnoise(p * 14.0);
    } else if (id == M_CHANNEL) {
        m.base = vec3<f32>(0.9, 0.6, 0.25);
        m.metal = 1.0;
        m.rough = 0.4;
        let flow = 0.75 + 0.25 * vnoise(p * 6.0 + vec3<f32>(0.0, 0.0, u.scene.y * 0.7));
        m.emit = vec3<f32>(1.0, 0.52, 0.14) * 2.6 * glow * flow;
    } else if (id == M_STEEL) {
        m.base = vec3<f32>(0.56, 0.57, 0.6);
        m.metal = 1.0;
        m.rough = 0.22 + 0.1 * vnoise(p * 20.0);
    } else if (id == M_DARKSTEEL) {
        m.base = vec3<f32>(0.22, 0.22, 0.25);
        m.metal = 1.0;
        m.rough = 0.3;
    } else if (id == M_COPPER) {
        m.base = vec3<f32>(0.95, 0.6, 0.45);
        m.metal = 1.0;
        m.rough = 0.2;
        // Hammered: dimples tilt the normal.
        let q = p * 22.0;
        let d = vec3<f32>(vnoise(q), vnoise(q + 11.3), vnoise(q + 23.7)) - 0.5;
        m.n = normalize(n + d * 0.35);
    } else if (id == M_BASALT) {
        let v = vnoise(p * 4.0);
        m.base = vec3<f32>(0.05, 0.052, 0.058) * (0.7 + 0.6 * v);
        m.rough = 0.35 + 0.3 * v;
    } else if (id == M_STELE) {
        m.base = vec3<f32>(0.06, 0.06, 0.065);
        m.rough = 0.22;
    } else if (id == M_STELEGLOW) {
        m.base = vec3<f32>(0.08);
        m.emit = vec3<f32>(1.0, 0.6, 0.25) * 0.5 * glow;
    } else if (id == M_GLASS) {
        m.base = vec3<f32>(0.99, 0.995, 1.0);
        m.kind = K_GLASS;
        m.rough = 0.0;
    } else if (id == M_OAK) {
        let grain = vnoise(vec3<f32>(p.x * 2.0, p.y * 30.0, p.z * 2.0) + vec3<f32>(p.z * 3.0));
        m.base = vec3<f32>(0.3, 0.17, 0.08) * (0.65 + 0.5 * grain);
        m.rough = 0.55;
    } else if (id == M_ROOF) {
        m.base = vec3<f32>(0.1, 0.07, 0.045) * (0.7 + 0.5 * vnoise(p * 8.0));
        m.rough = 0.8;
    } else if (id == M_STONE) {
        m.base = vec3<f32>(0.25, 0.23, 0.21) * (0.6 + 0.6 * vnoise(p * 5.0));
        m.rough = 0.8;
    } else if (id == M_IRON) {
        m.base = vec3<f32>(0.3, 0.29, 0.28);
        m.metal = 1.0;
        m.rough = 0.38;
    } else if (id == M_SHIELD) {
        m.base = shield_paint(p);
        m.rough = 0.65;
    } else if (id == M_EMBER) {
        m.kind = K_LIGHT;
        m.emit = ember_emit(p);
    } else if (id == M_CHAR) {
        let c = fbm(p * 9.0);
        m.base = vec3<f32>(0.03, 0.025, 0.02);
        m.rough = 0.9;
        m.emit = vec3<f32>(1.0, 0.3, 0.05) * u.glow.y * 3.0 * smoothstep(0.55, 0.8, c);
    } else if (id == M_EARTH) {
        let v = fbm(p * 2.5);
        if (scene_id() == 4) {
            m.base = vec3<f32>(0.07, 0.065, 0.07) * (0.6 + 0.8 * v);
        } else {
            m.base = vec3<f32>(0.12, 0.085, 0.06) * (0.6 + 0.7 * v);
        }
        m.rough = 0.85;
    } else if (id == M_RUNESTONE) {
        let v = fbm(p * 3.0);
        m.base = vec3<f32>(0.15, 0.14, 0.135) * (0.6 + 0.7 * v);
        m.rough = 0.8;
    } else if (id == M_RUNEGLOW) {
        m.base = vec3<f32>(0.1);
        m.emit = vec3<f32>(1.0, 0.3, 0.07) * 4.0 * glow;
    } else if (id == M_WATER) {
        m.kind = K_WATER;
        m.base = vec3<f32>(0.004, 0.012, 0.016);
        m.n = water_normal(p);
    }
    return m;
}

// ---------------------------------------------------------------- sky

// Light from the sky, without the sun's disc.
fn sky(rd: vec3<f32>) -> vec3<f32> {
    let s = scene_id();
    let y = rd.y;
    if (s == 0) {
        let up = pow(sat(y), 0.5);
        var c = mix(vec3<f32>(0.2, 0.12, 0.17), vec3<f32>(0.012, 0.02, 0.06), up);
        c = mix(c, vec3<f32>(0.16, 0.2, 0.28), exp(-abs(y) * 30.0) * 0.4);
        // Fjord walls: a ridge line round the horizon.
        let az = atan2(rd.x, -rd.z);
        let ridge = 0.07 + 0.05 * sin(az * 2.1 + 1.0) + 0.025 * sin(az * 6.7) + 0.012 * sin(az * 17.0 + 2.0);
        if (y < ridge && y > -0.02) {
            let snow = smoothstep(ridge - 0.02, ridge, y) * 0.04;
            c = vec3<f32>(0.012, 0.016, 0.03) + vec3<f32>(snow);
        }
        // Stars.
        let sq = floor(rd * 300.0);
        if (y > 0.15 && hash3(sq) > 0.9985) { c = c + vec3<f32>(0.6, 0.7, 0.9) * sat(y * 2.0); }
        return c * 0.9;
    }
    if (s == 1) {
        let warm = vec3<f32>(0.05, 0.03, 0.018) * sat(y * 0.5 + 0.5);
        let rim = vec3<f32>(0.02, 0.04, 0.09) * sat(-rd.z) * sat(y + 0.3);
        return warm + rim;
    }
    if (s == 2) {
        let up = pow(sat(y), 0.6);
        return mix(vec3<f32>(0.32, 0.27, 0.3), vec3<f32>(0.05, 0.09, 0.2), up);
    }
    if (s == 3) {
        var c = vec3<f32>(0.01, 0.016, 0.04) * sat(y + 0.2);
        let sq = floor(rd * 260.0);
        if (y > 0.3 && hash3(sq) > 0.997) { c = c + vec3<f32>(0.5, 0.6, 0.8); }
        return c;
    }
    // Totality: indigo overhead, a crimson dusk all round the horizon, the
    // corona round the moon.
    let sun = u.sun.xyz;
    let band = exp(-max(y + 0.02, 0.0) * 7.0);
    var c = mix(vec3<f32>(0.012, 0.014, 0.04), vec3<f32>(0.7, 0.16, 0.05), band);
    c = c + vec3<f32>(0.9, 0.42, 0.1) * exp(-max(y + 0.02, 0.0) * 22.0) * 0.8;
    let cs = dot(rd, sun);
    let ang = acos(clamp(cs, -1.0, 1.0));
    let moon = 0.04;
    if (ang < moon) {
        return vec3<f32>(0.0005, 0.0005, 0.0008);
    }
    // Streamers round the axis.
    var side = normalize(cross(sun, vec3<f32>(0.0, 1.0, 0.0)));
    let up2 = cross(side, sun);
    let phi = atan2(dot(rd, up2), dot(rd, side));
    let streak = 0.55 + 0.45 * (0.6 * sin(phi * 3.0 + 0.7) + 0.4 * sin(phi * 7.0 + 2.3));
    let corona = pow(moon / ang, 3.2) * streak * u.glow.z;
    c = c + vec3<f32>(1.0, 0.82, 0.55) * corona * 6.0;
    // The chromosphere's red rim, and the diamond ring's bead.
    c = c + vec3<f32>(1.0, 0.15, 0.08) * exp(-(ang - moon) * 900.0) * 25.0;
    let bead = exp(-length(rd - normalize(sun + up2 * 0.03 + side * 0.028)) * 900.0);
    c = c + vec3<f32>(1.0, 0.95, 0.85) * bead * 60.0 * u.anim2.x;
    let sq = floor(rd * 260.0);
    if (y > 0.25 && hash3(sq) > 0.9975) { c = c + vec3<f32>(0.5, 0.55, 0.7); }
    return c;
}

// The sun's own disc (radiance), seen through a delta chain; the eclipse's
// is in the sky already.
fn sun_disc(rd: vec3<f32>) -> vec3<f32> {
    if (scene_id() == 4) { return vec3<f32>(0.0); }
    return sun_radiance();
}

fn sun_solid() -> f32 {
    return TAU * (1.0 - u.sun2.w);
}

fn sun_radiance() -> vec3<f32> {
    return u.sun2.xyz * u.sun.w / sun_solid();
}

fn in_sun(rd: vec3<f32>) -> bool {
    return u.sun.w > 0.0 && dot(rd, u.sun.xyz) > u.sun2.w;
}

// ---------------------------------------------------------------- sampling

fn onb(n: vec3<f32>) -> mat3x3<f32> {
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    let b = n.x * n.y * a;
    let t = vec3<f32>(1.0 + s * n.x * n.x * a, s * b, -s * n.x);
    let bt = vec3<f32>(b, s + n.y * n.y * a, -n.y);
    return mat3x3<f32>(t, bt, n);
}

fn cosine_dir(n: vec3<f32>, r: vec2<f32>) -> vec3<f32> {
    let ph = TAU * r.x;
    let s = sqrt(r.y);
    let l = vec3<f32>(cos(ph) * s, sin(ph) * s, sqrt(max(0.0, 1.0 - r.y)));
    return normalize(onb(n) * l);
}

fn cone_dir(axis: vec3<f32>, cos_max: f32, r: vec2<f32>) -> vec3<f32> {
    let c = 1.0 - r.x * (1.0 - cos_max);
    let s = sqrt(max(0.0, 1.0 - c * c));
    let ph = TAU * r.y;
    return normalize(onb(axis) * vec3<f32>(cos(ph) * s, sin(ph) * s, c));
}

fn ggx_d(nh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let k = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * k * k);
}

fn smith_g1(c: f32, a: f32) -> f32 {
    let a2 = a * a;
    return 2.0 * c / (c + sqrt(a2 + (1.0 - a2) * c * c));
}

fn spec_prob(m: Mat, co: f32) -> f32 {
    if (m.metal > 0.5) { return 1.0; }
    let f = 0.04 + 0.96 * pow(1.0 - co, 5.0);
    return clamp(f * 2.0 + 0.15, 0.15, 0.9);
}

fn alpha(m: Mat) -> f32 {
    return max(m.rough * m.rough, 0.0015);
}

// f cos and the pdf of choosing wi, for an opaque surface.
fn bsdf(m: Mat, wo: vec3<f32>, wi: vec3<f32>) -> vec4<f32> {
    let n = m.n;
    let ci = dot(n, wi);
    let co = dot(n, wo);
    if (ci <= 0.0 || co <= 0.0) { return vec4<f32>(0.0); }
    let a = alpha(m);
    let h = normalize(wo + wi);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(wo, h), 0.0);
    let f0 = mix(vec3<f32>(0.04), m.base, m.metal);
    let f = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vh, 5.0);
    let d = ggx_d(nh, a);
    let g1o = smith_g1(co, a);
    let spec = f * d * g1o * smith_g1(ci, a) / (4.0 * co);
    let diff = m.base * (1.0 - m.metal) * 0.96 * ci / PI;
    let ps = spec_prob(m, co);
    let pdf = ps * d * g1o / (4.0 * co) + (1.0 - ps) * ci / PI;
    return vec4<f32>(spec + diff, pdf);
}

// A visible normal of GGX seen from wo (Heitz 2018), in n's frame.
fn vndf(wo_l: vec3<f32>, a: f32, r: vec2<f32>) -> vec3<f32> {
    let vh = normalize(vec3<f32>(a * wo_l.x, a * wo_l.y, wo_l.z));
    let l2 = vh.x * vh.x + vh.y * vh.y;
    var t1 = vec3<f32>(1.0, 0.0, 0.0);
    if (l2 > 0.0) { t1 = vec3<f32>(-vh.y, vh.x, 0.0) / sqrt(l2); }
    let t2 = cross(vh, t1);
    let rr = sqrt(r.x);
    let ph = TAU * r.y;
    let p1 = rr * cos(ph);
    var p2 = rr * sin(ph);
    let s = 0.5 * (1.0 + vh.z);
    p2 = (1.0 - s) * sqrt(max(0.0, 1.0 - p1 * p1)) + s * p2;
    let nh = p1 * t1 + p2 * t2 + sqrt(max(0.0, 1.0 - p1 * p1 - p2 * p2)) * vh;
    return normalize(vec3<f32>(a * nh.x, a * nh.y, max(1e-6, nh.z)));
}

struct Sample {
    wi: vec3<f32>,
    w: vec3<f32>,
    pdf: f32,
};

fn sample_bsdf(m: Mat, wo: vec3<f32>) -> Sample {
    let n = m.n;
    let co = max(dot(n, wo), 1e-4);
    var wi: vec3<f32>;
    if (rnd() < spec_prob(m, co)) {
        let b = onb(n);
        let wl = transpose(b) * wo;
        let h = b * vndf(wl, alpha(m), rnd2());
        wi = reflect(-wo, h);
    } else {
        wi = cosine_dir(n, rnd2());
    }
    let e = bsdf(m, wo, wi);
    if (e.w <= 0.0) { return Sample(wi, vec3<f32>(0.0), 0.0); }
    return Sample(wi, e.xyz / e.w, e.w);
}

fn power(a: f32, b: f32) -> f32 {
    let a2 = a * a;
    return a2 / max(a2 + b * b, 1e-20);
}

// ---------------------------------------------------------------- dispersion

// Cauchy's law for a dense flint: n(λ) = A + B / λ² (λ in µm). Each RGB
// channel carries its own band of wavelengths (R 590-700, G 490-590,
// B 400-490 nm) and a path samples one wavelength within it (`jit` 0..1),
// so the bands meet in a continuous spectrum; with dispersion off every
// channel sees one IOR.
fn ior_at(ch: i32, jit: f32) -> f32 {
    let a = 1.6;
    let b = 0.0165;
    if (u.look.z < 0.5 || ch < 0) { return a + b / (0.55 * 0.55); }
    var l = mix(0.49, 0.59, jit);
    if (ch == 0) { l = mix(0.59, 0.7, jit); }
    if (ch == 2) { l = mix(0.4, 0.49, jit); }
    return a + b / (l * l);
}

fn fresnel(ci: f32, eta: f32) -> f32 {
    // eta: n_from / n_to.
    let s2 = eta * eta * (1.0 - ci * ci);
    if (s2 >= 1.0) { return 1.0; }
    let ct = sqrt(1.0 - s2);
    let rs = (eta * ci - ct) / (eta * ci + ct);
    let rp = (ci - eta * ct) / (ci + eta * ct);
    return 0.5 * (rs * rs + rp * rp);
}

fn channel_mask(ch: i32) -> vec3<f32> {
    if (ch == 0) { return vec3<f32>(1.0, 0.0, 0.0); }
    if (ch == 1) { return vec3<f32>(0.0, 1.0, 0.0); }
    return vec3<f32>(0.0, 0.0, 1.0);
}

// Whether `p` (on face k's plane) lies on face k of prism i.
fn on_face(p: vec3<f32>, i: i32, k: i32) -> bool {
    let q = p - prism_pos(i);
    if (q.y < 0.0 || q.y > PRISM_H) { return false; }
    for (var j = 0; j < 3; j++) {
        if (j != k && dot(q, prism_face(i, j)) > PRISM_R * 0.5 + 1e-4) { return false; }
    }
    return true;
}

// The sun refracted through the prisms onto the point x: for a prism of
// flat faces a parallel beam leaves each exit face as a parallel beam, so
// the path from the sun through faces a and b to x is found exactly by
// tracing back from x (a deterministic next event through the glass).
fn caustic(x: vec3<f32>, m: Mat, wo: vec3<f32>) -> vec3<f32> {
    let s = cone_dir(u.sun.xyz, u.sun2.w, rnd2());
    let ds = -s;
    var total = vec3<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        let c = prism_pos(i);
        if (length(c.xz - x.xz) < 0.4 && abs(x.y - c.y - 0.4) < 0.6) { continue; }
        for (var ch = 0; ch < 3; ch++) {
            let n_glass = ior_at(ch, rnd());
            for (var fa = 0; fa < 3; fa++) {
                let na = prism_face(i, fa);
                let c1 = dot(s, na);
                if (c1 <= 0.0) { continue; }
                let d1 = refract(ds, na, 1.0 / n_glass);
                if (dot(d1, d1) < 0.5) { continue; }
                let t1 = 1.0 - fresnel(c1, 1.0 / n_glass);
                let ct1 = -dot(d1, na);
                for (var fb = 0; fb < 3; fb++) {
                    if (fb == fa) { continue; }
                    let nb = prism_face(i, fb);
                    let c2 = dot(d1, nb);
                    if (c2 <= 0.0) { continue; }
                    let d2 = refract(d1, -nb, n_glass);
                    if (dot(d2, d2) < 0.5) { continue; }
                    let ct2 = dot(d2, nb);
                    // Back from x along -d2 to face b.
                    let pb0 = c + nb * (PRISM_R * 0.5);
                    let tb = dot(x - pb0, nb) / ct2;
                    if (tb <= 0.02) { continue; }
                    let pb = x - d2 * tb;
                    if (!on_face(pb, i, fb)) { continue; }
                    let pa0 = c + na * (PRISM_R * 0.5);
                    let ta = dot(pb - pa0, na) / dot(d1, na);
                    if (ta <= 0.0) { continue; }
                    let pa = pb - d1 * ta;
                    if (!on_face(pa, i, fa)) { continue; }
                    let wi = -d2;
                    let e = bsdf(m, wo, wi);
                    if (dot(e.xyz, e.xyz) <= 0.0) { continue; }
                    let t2 = 1.0 - fresnel(c2, n_glass);
                    let beam = (c1 / max(ct1, 1e-3)) * (c2 / max(ct2, 1e-3));
                    if (occluded(x + m.n * 0.003, wi, tb - 0.03)) { continue; }
                    if (occluded(pa + s * 0.03, s, 30.0)) { continue; }
                    total = total + e.xyz * channel_mask(ch) * t1 * t2 * min(beam, 4.0);
                }
            }
        }
    }
    return total * u.sun2.xyz * u.sun.w;
}

// ---------------------------------------------------------------- lights

fn sun_nee(x: vec3<f32>, m: Mat, wo: vec3<f32>) -> vec3<f32> {
    if (u.sun.w <= 0.0) { return vec3<f32>(0.0); }
    let wi = cone_dir(u.sun.xyz, u.sun2.w, rnd2());
    if (dot(m.n, wi) <= 0.0) { return vec3<f32>(0.0); }
    let e = bsdf(m, wo, wi);
    if (e.w <= 0.0) { return vec3<f32>(0.0); }
    if (occluded(x + m.n * 0.003, wi, FAR)) { return vec3<f32>(0.0); }
    let pl = 1.0 / sun_solid();
    return e.xyz * sun_radiance() / pl * power(pl, e.w);
}

fn hearth_pdf(x: vec3<f32>) -> f32 {
    let l = hearth_c() - x;
    let d2 = dot(l, l);
    let r = u.anim.w;
    let cm = sqrt(max(0.0, 1.0 - r * r / d2));
    return 1.0 / (TAU * (1.0 - cm));
}

fn hearth_nee(x: vec3<f32>, m: Mat, wo: vec3<f32>) -> vec3<f32> {
    let c = hearth_c();
    let r = u.anim.w;
    let l = c - x;
    let dist = length(l);
    if (dist <= r) { return vec3<f32>(0.0); }
    let cm = sqrt(max(0.0, 1.0 - r * r / (dist * dist)));
    let wi = cone_dir(l / dist, cm, rnd2());
    if (dot(m.n, wi) <= 0.0) { return vec3<f32>(0.0); }
    let e = bsdf(m, wo, wi);
    if (e.w <= 0.0) { return vec3<f32>(0.0); }
    // Where the direction meets the sphere.
    let b = dot(wi, l);
    let th = b - sqrt(max(0.0, b * b - dist * dist + r * r));
    if (occluded(x + m.n * 0.003, wi, th - 0.06)) { return vec3<f32>(0.0); }
    let pl = 1.0 / (TAU * (1.0 - cm));
    return e.xyz * ember_emit(x + wi * th) / pl * power(pl, e.w);
}

// ---------------------------------------------------------------- volumes

// The fire over the hearth: emission only, a few samples through its box.
fn flame(p: vec3<f32>) -> vec3<f32> {
    let c = hearth_c();
    let q = p - vec3<f32>(c.x, 0.3, c.z);
    let y = q.y;
    if (y < 0.0 || y > 1.9) { return vec3<f32>(0.0); }
    let t = u.scene.y;
    let n = fbm(vec3<f32>(q.x * 2.2, y * 1.6 - t * 2.6, q.z * 2.2));
    let r = length(q.xz * vec2<f32>(0.85, 1.5));
    let prof = 0.75 * (1.0 - y / 1.9) * (0.6 + 0.4 * sin(q.x * 3.0 + t * 1.3));
    let dens = smoothstep(0.0, 0.3, prof + (n - 0.5) * 0.6 - r);
    let k = 1.0 - y / 1.9;
    let col = mix(vec3<f32>(1.0, 0.2, 0.03), vec3<f32>(1.0, 0.62, 0.22), k * k);
    return col * dens * k * 3.2 * u.glow.y;
}

fn flame_along(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec3<f32> {
    let c = hearth_c();
    let bmin = vec3<f32>(c.x - 1.4, 0.25, c.z - 1.0);
    let bmax = vec3<f32>(c.x + 1.4, 2.3, c.z + 1.0);
    let inv = 1.0 / rd;
    let ta = (bmin - ro) * inv;
    let tb = (bmax - ro) * inv;
    let t0 = max(max(min(ta.x, tb.x), min(ta.y, tb.y)), max(min(ta.z, tb.z), 0.0));
    let t1 = min(min(max(ta.x, tb.x), max(ta.y, tb.y)), min(max(ta.z, tb.z), tmax));
    if (t1 <= t0) { return vec3<f32>(0.0); }
    let n = 10;
    let dt = (t1 - t0) / f32(n);
    var sum = vec3<f32>(0.0);
    let j = rnd();
    for (var i = 0; i < n; i++) {
        sum = sum + flame(ro + rd * (t0 + (f32(i) + j) * dt));
    }
    return sum * dt;
}

// Embers drifting up: points of light along the eye's rays.
fn embers(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec3<f32> {
    let s = scene_id();
    if (u.glow.w <= 0.0 || (s != 3 && s != 4)) { return vec3<f32>(0.0); }
    let t = u.scene.y;
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < 56; i++) {
        let fi = f32(i);
        let h = vec3<f32>(hash1(fi * 1.3), hash1(fi * 2.7 + 1.0), hash1(fi * 5.1 + 2.0));
        var p: vec3<f32>;
        var size = 0.012;
        if (s == 3) {
            let c = hearth_c();
            let rise = fract(h.y + t * (0.12 + 0.1 * h.x));
            p = c + vec3<f32>((h.x - 0.5) * 1.6 + 0.3 * sin(t * 1.1 + fi), 0.5 + rise * 5.5, (h.z - 0.5) * 1.0 + 0.3 * cos(t * 0.9 + fi));
        } else {
            let rise = fract(h.y + t * (0.05 + 0.05 * h.x));
            p = vec3<f32>((h.x - 0.5) * 14.0 + 0.6 * sin(t * 0.5 + fi), 0.2 + rise * 7.0, (h.z - 0.5) * 14.0 - 1.0);
            size = 0.02;
        }
        let v = p - ro;
        let along = dot(v, rd);
        if (along < 0.0 || along > tmax) { continue; }
        let d2 = dot(v, v) - along * along;
        let fade = sin(PI * fract(h.y + t * 0.1));
        sum = sum + vec3<f32>(1.0, 0.45, 0.12) * exp(-d2 / (size * size)) * fade;
    }
    return sum * 3.0 * u.glow.w;
}

// ---------------------------------------------------------------- paths

fn lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// The firefly clamp: indirect light no brighter than look.w.
fn clamped(c: vec3<f32>, bounce: i32) -> vec3<f32> {
    if (bounce == 0) { return c; }
    let l = lum(c);
    if (l > u.look.w) { return c * (u.look.w / l); }
    return c;
}

struct Path {
    l: vec3<f32>,
    t: f32,
};

fn radiance(ro0: vec3<f32>, rd0: vec3<f32>) -> Path {
    var out = Path(vec3<f32>(0.0), SKY_T);
    var thr = vec3<f32>(1.0);
    var ro = ro0;
    var rd = rd0;
    var delta = true;
    var from_diffuse = false;
    var last_pdf = 0.0;
    var inside = false;
    var ch = -1;
    var lam = 0.5;
    let s = scene_id();
    let bounces = i32(u.look.x + 0.5);
    // `b` counts the scattering off surfaces; glass and mirror water are
    // passed through without counting (up to `it`'s limit).
    var b = 0;
    for (var it = 0; it < bounces + 8; it++) {
        var tmax = FAR;
        // The fjord: an analytic plane under the scene.
        var water_t = -1.0;
        if (s == 0 && rd.y < 0.0 && ro.y > 0.0) {
            water_t = -ro.y / rd.y;
            tmax = min(tmax, water_t);
        }
        let steps = select(110, 170, it == 0);
        var h = march(ro, rd, tmax, inside, steps);
        if (h.t < 0.0 && water_t > 0.0) {
            h = Hit(water_t, M_WATER);
        }
        var seg = FAR;
        if (h.t >= 0.0) { seg = h.t; }
        if (s == 3) {
            out.l = out.l + clamped(thr * flame_along(ro, rd, seg), b);
        }
        if (it == 0) {
            out.l = out.l + embers(ro, rd, seg);
            if (h.t >= 0.0) { out.t = h.t; }
        }
        if (h.t < 0.0) {
            var c = sky(rd);
            if (in_sun(rd)) {
                if (delta) {
                    if (!from_diffuse) { c = c + sun_disc(rd); }
                } else {
                    c = c + sun_radiance() * power(last_pdf, 1.0 / sun_solid());
                }
            }
            out.l = out.l + clamped(thr * c, b);
            break;
        }
        let p = ro + rd * h.t;
        var n = vec3<f32>(0.0, 1.0, 0.0);
        if (h.m != M_WATER || s != 0) { n = normal(p); }
        let id = refine(p, h.m);
        var m = material(p, n, id);
        let wo = -rd;
        // Light the path meets.
        if (m.kind == K_LIGHT) {
            var w = 1.0;
            if (!delta) { w = power(last_pdf, hearth_pdf(ro)); }
            out.l = out.l + clamped(thr * m.emit * w, b);
            break;
        }
        out.l = out.l + clamped(thr * m.emit, b);
        if (b >= bounces) { break; }
        if (m.kind == K_GLASS) {
            if (ch < 0 && u.look.z > 0.5) {
                ch = min(i32(rnd() * 3.0), 2);
                lam = rnd();
                thr = thr * channel_mask(ch) * 3.0;
            }
            let eta_g = ior_at(ch, lam);
            var nn = n;
            var eta = 1.0 / eta_g;
            if (dot(rd, n) > 0.0) { nn = -n; eta = eta_g; }
            let ci = -dot(rd, nn);
            let f = fresnel(ci, eta);
            if (!delta) { from_diffuse = true; }
            if (rnd() < f) {
                rd = reflect(rd, nn);
                ro = p + nn * 0.002;
            } else {
                rd = refract(rd, nn, eta);
                ro = p - nn * 0.002;
                inside = !inside;
            }
            delta = true;
            continue;
        }
        if (m.kind == K_WATER) {
            var wn = m.n;
            if (dot(wn, wo) < 0.02) { wn = normalize(wn + vec3<f32>(0.0, 0.5, 0.0)); }
            let f = fresnel(max(dot(wn, wo), 0.0), 1.0 / 1.333);
            if (rnd() < f + 0.02) {
                rd = reflect(rd, wn);
                ro = vec3<f32>(p.x, max(p.y, 0.0) + 0.002, p.z);
                delta = true;
                continue;
            }
            // Into the water: a little light scattered back from below.
            thr = thr * vec3<f32>(0.02, 0.045, 0.05);
            rd = cosine_dir(vec3<f32>(0.0, 1.0, 0.0), rnd2());
            ro = vec3<f32>(p.x, max(p.y, 0.0) + 0.002, p.z);
            delta = false;
            last_pdf = max(rd.y, 1e-3) / PI;
            b = b + 1;
            continue;
        }
        // An opaque surface: its normal faces the eye.
        if (dot(m.n, wo) < 0.01) {
            m.n = normalize(m.n + wo * (0.02 - dot(m.n, wo)));
        }
        let x = p + n * 0.0015;
        var direct = sun_nee(x, m, wo);
        if (s == 3) { direct = direct + hearth_nee(x, m, wo); }
        if (s == 2 && b <= 1) { direct = direct + caustic(x, m, wo); }
        out.l = out.l + clamped(thr * direct, b);
        let smp = sample_bsdf(m, wo);
        if (smp.pdf <= 0.0) { break; }
        thr = thr * smp.w;
        if (b >= 2) {
            let q = clamp(max(thr.x, max(thr.y, thr.z)), 0.05, 0.95);
            if (rnd() > q) { break; }
            thr = thr / q;
        }
        ro = x;
        rd = smp.wi;
        if (dot(rd, n) < 0.0) { ro = p - n * 0.0015; }
        last_pdf = smp.pdf;
        delta = false;
        from_diffuse = false;
        b = b + 1;
    }
    return out;
}

// ---------------------------------------------------------------- the frame

@compute @workgroup_size(8, 8, 1)
fn trace(@builtin(global_invocation_id) gid: vec3<u32>) {
    let size = textureDimensions(out_c);
    if (gid.x >= size.x || gid.y >= size.y) { return; }
    let w = f32(size.x);
    let hgt = f32(size.y);
    let frame = u32(u.frame.x);
    let spp = max(i32(u.look.y + 0.5), 1);
    let off = pcg(gid.x * 1973u + gid.y * 9277u + 17u);
    let tanh = u.eye.w;
    let aspect = u.fwd.w;
    var sum = vec3<f32>(0.0);
    var depth = SKY_T;
    var dir0 = u.fwd.xyz;
    for (var k = 0; k < spp; k++) {
        rng = pcg(gid.x + pcg(gid.y + pcg(frame * 64u + u32(k))));
        // Jitter from an R2 sequence over frames and samples, turned per pixel.
        let idx = frame * u32(spp) + u32(k);
        let jx = f32((idx * 3242174889u + off) >> 8u) / 16777216.0;
        let jy = f32((idx * 2447445414u + pcg(off)) >> 8u) / 16777216.0;
        let ndc = vec2<f32>((f32(gid.x) + jx) / w * 2.0 - 1.0, 1.0 - (f32(gid.y) + jy) / hgt * 2.0);
        let rd = normalize(u.fwd.xyz + u.right.xyz * ndc.x * tanh * aspect + u.up.xyz * ndc.y * tanh);
        let r = radiance(u.eye.xyz, rd);
        var c = r.l;
        let l = lum(c);
        if (!(l >= 0.0 && l < 1e5)) { c = vec3<f32>(0.0); }
        sum = sum + c;
        if (k == 0) {
            depth = r.t;
            dir0 = rd;
        }
    }
    let colour = sum / f32(spp) * u.frame.w;
    // Where this pixel's surface was last frame.
    let pt = u.eye.xyz + dir0 * depth;
    let v = pt - u.peye.xyz;
    let z = dot(v, u.pfwd.xyz);
    var n_hist = 0.0;
    var hist = vec3<f32>(0.0);
    if (u.frame.z < 0.5 && z > 0.01) {
        let sx = dot(v, u.pright.xyz) / (z * u.peye.w * u.pfwd.w);
        let sy = dot(v, u.pup.xyz) / (z * u.peye.w);
        let pp = vec2<f32>((sx + 1.0) * 0.5 * w, (1.0 - sy) * 0.5 * hgt);
        if (pp.x >= 0.0 && pp.y >= 0.0 && pp.x < w && pp.y < hgt) {
            let pi = vec2<i32>(floor(pp));
            let hd = textureLoad(hist_d, pi, 0).x;
            let pd = length(v);
            if (abs(hd - pd) < 0.04 * pd + 0.03) {
                let hc = textureLoad(hist_c, pi, 0);
                hist = hc.xyz;
                n_hist = hc.w;
            }
        }
    }
    let n = min(n_hist + f32(spp), u.frame.y);
    let k = f32(spp) / max(n, 1.0);
    let res = mix(hist, colour, k);
    textureStore(out_c, vec2<i32>(gid.xy), vec4<f32>(res, n));
    textureStore(out_d, vec2<i32>(gid.xy), vec4<f32>(depth, 0.0, 0.0, 0.0));
}
