// 4-bounce GPU Compute Monte Carlo Path Tracer for SOLSTICE:
// - Heitz VNDF GGX + cosine diffuse + 1-sample lobe MIS + Russian roulette
// - NEE + power-heuristic MIS for Sun/Eclipse + Hearth/Kintsugi Gold Sphere
// - Cauchy 3-wavelength dispersive flint prisms + exact Bifrost rainbow caustics
// - Beer-Lambert translucent ice/amber crystals + Fresnel mirror-lake water
// - Shan Shui layered ink-wash karst peaks & mist + glowing cinnabar seal
// - Volumetric Newgrange solstice sunbeam & northern aurora curtains
// - Ping-pong RGBA32F/R32F temporal reprojection accumulation + R2 jitter

@group(0) @binding(2) var hist_c: texture_2d<f32>;
@group(0) @binding(3) var hist_d: texture_2d<f32>;
@group(0) @binding(4) var out_c: texture_storage_2d<rgba32float, write>;
@group(0) @binding(5) var out_d: texture_storage_2d<r32float, write>;

const FAR: f32 = 96.0;
const SKY_T: f32 = 10000.0;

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
        if (d < 0.0007 * (1.0 + t)) {
            return Hit(t, h.y);
        }
        t = t + d * 0.88;
        if (t > tmax) { break; }
    }
    return Hit(-1.0, 0.0);
}

fn occluded(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> bool {
    var t = 0.0;
    for (var i = 0; i < 64; i++) {
        let d = map(ro + rd * t).x;
        if (d < 0.001 * (1.0 + t)) { return true; }
        t = t + d * 0.92;
        if (t > tmax) { return false; }
    }
    return false;
}

fn normal(p: vec3<f32>) -> vec3<f32> {
    let e = vec2<f32>(0.0008, -0.0008);
    return normalize(
        e.xyy * map(p + e.xyy).x + e.yyx * map(p + e.yyx).x +
        e.yxy * map(p + e.yxy).x + e.xxx * map(p + e.xxx).x
    );
}

fn water_normal(p: vec3<f32>) -> vec3<f32> {
    let t = u.scene.y;
    let amp = u.anim.z;
    var g = vec2<f32>(0.0);
    var ks = array<vec3<f32>, 4>(
        vec3<f32>(1.2, 0.45, 0.85), vec3<f32>(-0.75, 1.8, 1.2),
        vec3<f32>(2.7, -1.6, 2.0), vec3<f32>(-4.1, -2.9, 2.7)
    );
    var ws = array<f32, 4>(0.011, 0.007, 0.004, 0.0022);
    for (var i = 0; i < 4; i++) {
        let k = ks[i];
        let ph = dot(p.xz, k.xy) + t * k.z;
        g = g + k.xy * cos(ph) * ws[i] * amp;
    }
    return normalize(vec3<f32>(-g.x, 1.0, -g.y));
}

fn lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn clamped(c: vec3<f32>, bounce: i32) -> vec3<f32> {
    if (bounce == 0) { return c; }
    let l = lum(c);
    let lim = u.look.w;
    if (l > lim && lim > 0.0) { return c * (lim / l); }
    return c;
}

// ---------------------------------------------------------------- Shan Shui + Aurora + Eclipse Sky

// Layered Song Dynasty ink-wash karst peaks receding into atmospheric mist.
fn shanshui_horizon(rd: vec3<f32>, base_sky: vec3<f32>, mist_col: vec3<f32>, ink_tint: vec3<f32>) -> vec3<f32> {
    let az = atan2(rd.x, -rd.z);
    let y = rd.y;
    var c = base_sky;
    for (var layer = 0; layer < 3; layer++) {
        let fl = f32(layer);
        let freq = 2.2 + fl * 1.45;
        let phase = fl * 2.7 + u.scene.y * 0.008 * (fl + 1.0);
        // Steep Guilin-style karst spires with gentle ridges.
        let r1 = pow(0.5 + 0.5 * sin(az * freq + phase), 2.4);
        let r2 = pow(0.5 + 0.5 * sin(az * freq * 2.17 - phase * 1.3 + 1.1), 3.0);
        let ridge = (0.045 + 0.16 * r1 + 0.095 * r2) * (1.15 - fl * 0.24);
        if (y < ridge) {
            let depth_fog = 0.26 + fl * 0.24;
            let foot_mist = exp(-max(y + 0.01, 0.0) * (14.0 - fl * 3.0));
            let silhouette = mix(ink_tint * (0.65 + 0.35 * fl), mist_col, sat(depth_fog + foot_mist * 0.65));
            c = mix(c, silhouette, smoothstep(ridge + 0.008, ridge - 0.008, y));
        }
    }
    return c;
}

// Shimmering northern aurora curtains (Futhark).
fn aurora_curtains(rd: vec3<f32>, strength: f32) -> vec3<f32> {
    if (rd.y < 0.04 || strength <= 0.01) { return vec3<f32>(0.0); }
    let t = u.scene.y * 0.28 + u.anim2.z;
    let p = rd.xz / (rd.y + 0.22);
    let wave = sin(p.x * 1.9 + t + 0.8 * sin(p.y * 1.3 - t * 0.7));
    let band = exp(-abs(p.y * 0.85 - wave * 0.55 + 0.65) * 3.8);
    let rays = 0.45 + 0.55 * pow(0.5 + 0.5 * sin(p.x * 13.0 + t * 2.4 + fbm(vec3<f32>(p * 2.5, t * 0.3)) * 5.0), 2.0);
    let height_fade = smoothstep(0.04, 0.24, rd.y) * smoothstep(0.88, 0.32, rd.y);
    let col = mix(vec3<f32>(0.10, 1.05, 0.62), vec3<f32>(0.55, 0.22, 1.05), smoothstep(0.20, 0.56, rd.y));
    return col * band * rays * height_fade * strength * 1.65;
}

fn sky(rd: vec3<f32>) -> vec3<f32> {
    let s = scene_id();
    let y = rd.y;

    // Scene 0: Mist & Ogham — Song ink-wash karst peaks, twilight stars & glowing vermilion cinnabar seal.
    if (s == 0) {
        let mist = vec3<f32>(0.24, 0.31, 0.37);
        let zenith = vec3<f32>(0.018, 0.032, 0.072);
        var c = mix(mist, zenith, pow(sat(y + 0.04), 0.58));
        c = shanshui_horizon(rd, c, mist * 0.85, vec3<f32>(0.022, 0.030, 0.042));
        c = c + aurora_curtains(rd, 0.28);
        // Subtle glowing vermilion cinnabar seal-script stamp high in the upper-right sky mist.
        let seal_uv = vec2<f32>((atan2(rd.x, -rd.z) - 0.52) / 0.11, (rd.y - 0.30) / 0.11);
        if (abs(seal_uv.x) < 1.05 && abs(seal_uv.y) < 1.05 && rd.z < 0.0) {
            let ds = glyph(L_SEAL, seal_uv);
            let stamp = 1.0 - smoothstep(-0.01, 0.04, ds);
            c = mix(c, vec3<f32>(1.55, 0.22, 0.12) * u.anim2.y, stamp * 0.72);
        }
        let sq = floor(rd * 290.0);
        if (y > 0.16 && hash3(sq) > 0.9982) {
            c = c + vec3<f32>(0.7, 0.8, 1.0) * sat(y * 2.0);
        }
        return c;
    }

    // Scene 1: Timber Shrine — Carpathian golden alpenglow over layered Shan Shui karst ridges.
    if (s == 1) {
        let mist = vec3<f32>(0.68, 0.42, 0.26);
        let zenith = vec3<f32>(0.05, 0.09, 0.19);
        var c = mix(mist, zenith, pow(sat(y + 0.04), 0.52));
        let sun_glow = pow(sat(dot(rd, u.sun.xyz)), 14.0);
        c = c + vec3<f32>(1.4, 0.72, 0.26) * sun_glow * 0.75;
        c = shanshui_horizon(rd, c, mist * 0.78, vec3<f32>(0.045, 0.038, 0.052));
        return c;
    }

    // Scene 2: Solstice Chamber — blazing golden dawn sky outside the roof-box aperture.
    if (s == 2) {
        let dawn = u.anim.x;
        let sun_glow = pow(sat(dot(rd, u.sun.xyz)), 8.0);
        return mix(vec3<f32>(0.18, 0.16, 0.24), vec3<f32>(1.8, 0.96, 0.34), sat(dawn * 0.8 + sun_glow));
    }

    // Scene 3: Kintsugi Heart — deep nocturnal indigo sky visible through the timber oculus skylight.
    if (s == 3) {
        let up_glow = pow(sat(y), 0.7);
        return mix(vec3<f32>(0.05, 0.032, 0.024), vec3<f32>(0.10, 0.14, 0.24), up_glow)
            + vec3<f32>(0.55, 0.34, 0.14) * pow(sat(dot(rd, u.sun.xyz)), 10.0);
    }

    // Scene 4: Eclipse Sanctuary — totality corona + diamond ring + aurora + Shan Shui karst peaks!
    let sun = u.sun.xyz;
    let band = exp(-max(y + 0.02, 0.0) * 6.5);
    var c = mix(vec3<f32>(0.012, 0.016, 0.045), vec3<f32>(0.72, 0.18, 0.06), band);
    c = c + vec3<f32>(0.95, 0.44, 0.12) * exp(-max(y + 0.02, 0.0) * 20.0) * 0.75;
    c = c + aurora_curtains(rd, u.glow.z * 0.95);
    c = shanshui_horizon(rd, c, vec3<f32>(0.36, 0.14, 0.08), vec3<f32>(0.012, 0.014, 0.024));

    let cs = dot(rd, sun);
    let ang = acos(clamp(cs, -1.0, 1.0));
    let moon = 0.042;
    if (ang < moon) {
        return vec3<f32>(0.0005, 0.0005, 0.0008);
    }
    var side = normalize(cross(sun, vec3<f32>(0.0, 1.0, 0.0)));
    let up2 = cross(side, sun);
    let phi = atan2(dot(rd, up2), dot(rd, side));
    let streak = 0.55 + 0.45 * (0.6 * sin(phi * 3.0 + 0.7) + 0.4 * sin(phi * 7.0 + 2.1));
    let corona = pow(moon / ang, 3.1) * streak * u.glow.z;
    c = c + vec3<f32>(1.0, 0.82, 0.52) * corona * 5.8;
    c = c + vec3<f32>(1.0, 0.16, 0.08) * exp(-(ang - moon) * 850.0) * 22.0;
    let bead = exp(-length(rd - normalize(sun + up2 * 0.032 + side * 0.029)) * 850.0);
    c = c + vec3<f32>(1.0, 0.95, 0.86) * bead * 55.0 * u.anim2.x;
    let sq = floor(rd * 270.0);
    if (y > 0.22 && hash3(sq) > 0.9974) {
        c = c + vec3<f32>(0.6, 0.68, 0.85);
    }
    return c;
}

// ---------------------------------------------------------------- BSDF + Sampling

fn sun_solid() -> f32 { return TAU * (1.0 - u.sun2.w); }
fn sun_radiance() -> vec3<f32> { return u.sun2.xyz * u.sun.w / max(sun_solid(), 1e-6); }
fn in_sun(rd: vec3<f32>) -> bool { return u.sun.w > 0.0 && dot(rd, u.sun.xyz) > u.sun2.w; }

fn onb(n: vec3<f32>) -> mat3x3<f32> {
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    let b = n.x * n.y * a;
    return mat3x3<f32>(
        vec3<f32>(1.0 + s * n.x * n.x * a, s * b, -s * n.x),
        vec3<f32>(b, s + n.y * n.y * a, -n.y),
        n
    );
}

fn cosine_dir(n: vec3<f32>, r: vec2<f32>) -> vec3<f32> {
    let ph = TAU * r.x;
    let s = sqrt(r.y);
    return normalize(onb(n) * vec3<f32>(cos(ph) * s, sin(ph) * s, sqrt(max(0.0, 1.0 - r.y))));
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

fn alpha(m: Mat) -> f32 { return max(m.rough * m.rough, 0.0018); }

fn spec_prob(m: Mat, co: f32) -> f32 {
    if (m.metal > 0.5) { return 1.0; }
    let f = 0.04 + 0.96 * pow(1.0 - co, 5.0);
    return clamp(f * 2.0 + 0.15, 0.15, 0.9);
}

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
        let h = b * vndf(transpose(b) * wo, alpha(m), rnd2());
        wi = reflect(-wo, h);
    } else {
        wi = cosine_dir(n, rnd2());
    }
    let ev = bsdf(m, wo, wi);
    if (ev.w <= 1e-6) {
        return Sample(wi, vec3<f32>(0.0), 0.0);
    }
    return Sample(wi, ev.xyz / ev.w, ev.w);
}

fn power_mis(a: f32, b: f32) -> f32 {
    let a2 = a * a;
    return a2 / max(a2 + b * b, 1e-12);
}

// ---------------------------------------------------------------- NEE & Bifrost Prism Caustics

fn sun_nee(x: vec3<f32>, m: Mat, wo: vec3<f32>) -> vec3<f32> {
    if (u.sun.w <= 0.0) { return vec3<f32>(0.0); }
    let wi = cone_dir(u.sun.xyz, u.sun2.w, rnd2());
    if (dot(m.n, wi) <= 0.0) { return vec3<f32>(0.0); }
    let ev = bsdf(m, wo, wi);
    if (ev.w <= 1e-6) { return vec3<f32>(0.0); }
    if (occluded(x, wi, FAR)) { return vec3<f32>(0.0); }
    let lpdf = 1.0 / max(sun_solid(), 1e-6);
    return ev.xyz * sun_radiance() * power_mis(lpdf, ev.w) / lpdf;
}

// Direct NEE from the warm golden Kintsugi altar hearth in Scene 3 (or Vegvisir glow in Scene 1).
fn altar_nee(x: vec3<f32>, m: Mat, wo: vec3<f32>) -> vec3<f32> {
    let s = scene_id();
    if (s != 3 && s != 1) { return vec3<f32>(0.0); }
    let center = select(vec3<f32>(0.0, 1.48, 1.65), vec3<f32>(0.0, 1.38, 0.0), s == 3);
    let rad = select(0.55, 0.65, s == 3);
    let to_c = center - x;
    let d2 = dot(to_c, to_c);
    if (d2 <= rad * rad * 1.15) { return vec3<f32>(0.0); }
    let dist = sqrt(d2);
    let axis = to_c / dist;
    let cos_max = sqrt(max(0.0, 1.0 - (rad * rad) / d2));
    let wi = cone_dir(axis, cos_max, rnd2());
    if (dot(m.n, wi) <= 0.0) { return vec3<f32>(0.0); }
    let ev = bsdf(m, wo, wi);
    if (ev.w <= 1e-6) { return vec3<f32>(0.0); }
    if (occluded(x, wi, dist - rad - 0.08)) { return vec3<f32>(0.0); }
    let solid = TAU * (1.0 - cos_max);
    let lpdf = 1.0 / max(solid, 1e-5);
    let col = vec3<f32>(1.0, 0.56, 0.14) * (4.2 + 2.5 * u.glow.y);
    return ev.xyz * col * power_mis(lpdf, ev.w) / lpdf;
}

// Deterministic noise-free Cauchy-dispersed Bifrost prism caustics across the
// Newgrange triple-spiral backstone & floor in Scene 2!
fn prism_caustic(x: vec3<f32>, m: Mat, wo: vec3<f32>) -> vec3<f32> {
    if (scene_id() != 2 || x.z > -0.65) { return vec3<f32>(0.0); }
    let dawn = u.anim.x;
    if (dawn <= 0.05) { return vec3<f32>(0.0); }
    let disp = u.look.z; // 1.0 = spectral Bifrost dispersion, 0.0 = white beam
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        let fi = f32(i) - 1.0;
        let prism_pos = vec3<f32>(fi * 0.82, 1.24, -0.35);
        let to_p = prism_pos - x;
        let dist = length(to_p);
        let wi = to_p / max(dist, 1e-4);
        if (dot(m.n, wi) <= 0.0) { continue; }
        let ev = bsdf(m, wo, wi);
        if (ev.w <= 1e-6) { continue; }
        // Exact Cauchy wavelength deflection fan across the backstone behind each prism.
        let dz = max(0.2, prism_pos.z - x.z);
        let target_y = prism_pos.y - dz * mix(0.06, 0.15, dawn);
        let vert = exp(-pow((x.y - target_y) / (0.34 + dz * 0.08), 2.0));
        // Red (640nm), Green (535nm), Blue (450nm) refract at increasing angles.
        let spread = 0.24 * dz * disp;
        let dx_base = x.x - (prism_pos.x + fi * 0.16 * dz);
        let cr = exp(-pow((dx_base - spread * 0.65) / (0.16 + 0.04 * dz), 2.0));
        let cg = exp(-pow((dx_base - spread * 1.15) / (0.16 + 0.04 * dz), 2.0));
        let cb = exp(-pow((dx_base - spread * 1.68) / (0.16 + 0.04 * dz), 2.0));
        let spec = select(vec3<f32>(cg), vec3<f32>(cr * 1.25, cg * 1.05, cb * 1.35), disp > 0.5);
        sum = sum + ev.xyz * spec * vert * dawn * 18.0 / (1.0 + 0.18 * dist * dist);
    }
    return sum;
}

// Cauchy IOR for dense flint glass n(lambda) = 1.6 + 0.0165 / lambda^2.
fn cauchy_ior(ch: i32) -> f32 {
    if (u.look.z < 0.5) { return 1.655; }
    // Wavelength in micrometres across R/G/B bands.
    let lam = select(select(0.445, 0.535, ch == 1), 0.640, ch == 0) + (rnd() - 0.5) * 0.05;
    return 1.6 + 0.0165 / (lam * lam);
}

// ---------------------------------------------------------------- Path Integrator

struct Rad {
    l: vec3<f32>,
    t: f32,
};

fn radiance(ro0: vec3<f32>, rd0: vec3<f32>) -> Rad {
    var out = Rad(vec3<f32>(0.0), SKY_T);
    var ro = ro0;
    var rd = rd0;
    var thr = vec3<f32>(1.0);
    var inside = false;
    var delta = true;
    var last_pdf = 1.0;
    var chosen_ch = -1;
    let s = scene_id();
    let max_b = clamp(i32(u.look.x + 0.5), 1, 4);

    var b = 0;
    for (var step = 0; step < 10; step++) {
        let hit = march(ro, rd, FAR, inside, select(64, 112, step == 0));

        // Primary volumetric integration: Newgrange solstice sunbeam & Shan Shui lake mist!
        if (step == 0) {
            let max_d = select(hit.t, 28.0, hit.t < 0.0);
            if (s == 2 && u.anim.x > 0.05) {
                // Stratified 16-step volumetric march through Newgrange roof-box beam.
                var beam_acc = 0.0;
                let ds = min(max_d, 9.5) / 16.0;
                for (var vi = 0; vi < 16; vi++) {
                    let vt = (f32(vi) + rnd()) * ds;
                    let vp = ro + rd * vt;
                    let dens = solstice_beam(vp, u.anim.x);
                    if (dens > 0.001) {
                        let swirl = 0.72 + 0.48 * fbm(vp * 1.4 + vec3<f32>(0.0, -u.scene.y * 0.12, 0.0));
                        beam_acc = beam_acc + dens * swirl * ds;
                    }
                }
                out.l = out.l + vec3<f32>(1.0, 0.62, 0.18) * beam_acc * 0.42;
            }
            if ((s == 0 || s == 1 || s == 4) && hit.t > 0.0 && u.anim.w > 0.01) {
                // Low drifting Shan Shui mist ribbons clinging above the mirror lake.
                let hit_p = ro + rd * hit.t;
                let mist_h = exp(-max(hit_p.y, 0.0) * 0.85);
                let haze = 1.0 - exp(-hit.t * u.anim.w * (0.014 + 0.032 * mist_h));
                let mist_col = select(
                    select(vec3<f32>(0.18, 0.25, 0.31), vec3<f32>(0.42, 0.26, 0.18), s == 1),
                    vec3<f32>(0.24, 0.10, 0.07),
                    s == 4
                );
                out.l = out.l + mist_col * haze * 0.32;
                thr = thr * (1.0 - haze * 0.35);
            }
        }

        if (hit.t < 0.0) {
            var env = sky(rd);
            if (in_sun(rd) && s != 4) {
                let lpdf = 1.0 / max(sun_solid(), 1e-6);
                let w = select(power_mis(last_pdf, lpdf), 1.0, delta);
                env = env + sun_radiance() * w;
            }
            out.l = out.l + clamped(thr * env, b);
            break;
        }

        if (step == 0) { out.t = hit.t; }
        let p = ro + rd * hit.t;
        var n = normal(p);
        let wo = -rd;
        var m = material(p, hit.m, n);

        if (inside) {
            // Beer-Lambert absorption through ice/amber or flint prism interior.
            let sigma = select(vec3<f32>(0.02, 0.015, 0.01), vec3<f32>(0.18, 0.42, 0.85), m.kind == 3);
            thr = thr * exp(-sigma * hit.t);
        }

        if (lum(m.emit) > 0.0) {
            out.l = out.l + clamped(thr * m.emit, b);
        }

        // Mirror-lake Fresnel water (does not consume a diffuse bounce).
        if (m.kind == 1) {
            let wn = water_normal(p);
            let c = max(dot(wn, wo), 0.0);
            let fres = 0.02 + 0.98 * pow(1.0 - c, 5.0);
            if (rnd() < clamp(fres, 0.18, 0.98)) {
                rd = reflect(rd, wn);
                ro = p + wn * 0.002;
                thr = thr * (fres / clamp(fres, 0.18, 0.98));
                delta = true;
                continue;
            } else {
                // Dark deep lake water tint with subtle caustic shimmer.
                let x = p + wn * 0.002;
                out.l = out.l + clamped(thr * (sun_nee(x, m, wo) + altar_nee(x, m, wo)), b);
                break;
            }
        }

        // Dispersive flint prism glass (kind 2) or Beer-Lambert amber/ice crystal (kind 3).
        if (m.kind == 2 || m.kind == 3) {
            let gn = select(n, -n, inside);
            var ior = 1.46;
            if (m.kind == 2) {
                if (chosen_ch < 0 && u.look.z > 0.5) {
                    chosen_ch = min(i32(rnd() * 3.0), 2);
                    let mask = select(select(vec3<f32>(0.0, 0.0, 3.0), vec3<f32>(0.0, 3.0, 0.0), chosen_ch == 1), vec3<f32>(3.0, 0.0, 0.0), chosen_ch == 0);
                    thr = thr * mask;
                }
                ior = cauchy_ior(max(chosen_ch, 0));
            }
            let eta = select(1.0 / ior, ior, inside);
            let cosi = clamp(dot(gn, wo), 0.0, 1.0);
            let r0 = pow((1.0 - ior) / (1.0 + ior), 2.0);
            let fres = r0 + (1.0 - r0) * pow(1.0 - cosi, 5.0);
            let refr = refract(rd, gn, eta);
            if (length(refr) < 0.001 || rnd() < fres) {
                rd = reflect(rd, gn);
                ro = p + gn * 0.002;
            } else {
                rd = normalize(refr);
                ro = p - gn * 0.0025;
                inside = !inside;
            }
            delta = true;
            continue;
        }

        // Opaque surface: face normal toward incoming view.
        if (dot(m.n, wo) < 0.01) {
            m.n = normalize(m.n + wo * (0.02 - dot(m.n, wo)));
        }
        let x = p + n * 0.0018;
        var direct = sun_nee(x, m, wo) + altar_nee(x, m, wo);
        if (s == 2 && b <= 1) {
            direct = direct + prism_caustic(x, m, wo);
        }
        out.l = out.l + clamped(thr * direct, b);

        if (b >= max_b - 1) { break; }
        let smp = sample_bsdf(m, wo);
        if (smp.pdf <= 0.0) { break; }
        thr = thr * smp.w;
        if (b >= 2) {
            let q = clamp(max(thr.x, max(thr.y, thr.z)), 0.06, 0.95);
            if (rnd() > q) { break; }
            thr = thr / q;
        }
        ro = x;
        rd = smp.wi;
        last_pdf = smp.pdf;
        delta = false;
        b = b + 1;
    }
    return out;
}

// ---------------------------------------------------------------- Compute Entry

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
            if (abs(hd - pd) < 0.045 * pd + 0.03) {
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
