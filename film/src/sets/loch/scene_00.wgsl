// Scene 00 (titel): falling towards a Schwarzschild black hole from 2000 M
// to 14 M. Every pixel's photon is traced back through curved spacetime
// (the orbit equation u'' = -u + 3 M u^2 in the photon's own plane, RK4 in
// phi), so the Milky Way and the stars bend round the hole for real; at
// the end the galactic bulge lines up behind it and becomes an Einstein
// ring. Units: G = c = M = 1, so the horizon is at r = 2.
//
// This file also holds SCHWARZES LOCH's shared tracing helpers (h00_*):
// the Schwarzschild tracer, the sky, the blackbody colours and the
// Novikov-Thorne disc, used by the scenes after it.

// ---------- noise ----------

fn h00_hash3(p: vec3<f32>) -> vec3<f32> {
    let q = vec3<f32>(dot(p, vec3<f32>(127.1, 311.7, 74.7)), dot(p, vec3<f32>(269.5, 183.3, 246.1)), dot(p, vec3<f32>(113.5, 271.9, 124.6)));
    return fract(sin(q) * 43758.5453);
}

fn h00_noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let a = mix(hash(i), hash(i + vec3<f32>(1.0, 0.0, 0.0)), w.x);
    let b = mix(hash(i + vec3<f32>(0.0, 1.0, 0.0)), hash(i + vec3<f32>(1.0, 1.0, 0.0)), w.x);
    let c = mix(hash(i + vec3<f32>(0.0, 0.0, 1.0)), hash(i + vec3<f32>(1.0, 0.0, 1.0)), w.x);
    let d = mix(hash(i + vec3<f32>(0.0, 1.0, 1.0)), hash(i + vec3<f32>(1.0, 1.0, 1.0)), w.x);
    return mix(mix(a, b, w.y), mix(c, d, w.y), w.z);
}

fn h00_fbm(p0: vec3<f32>, oct: i32) -> f32 {
    var p = p0;
    var s = 0.0;
    var a = 0.5;
    for (var i = 0; i < 6; i++) {
        if (i >= oct) { break; }
        s += a * h00_noise(p);
        p = p * 2.03 + vec3<f32>(1.7, 9.2, 3.1);
        a *= 0.5;
    }
    return s;
}

// ---------- light ----------

// The colour of a blackbody at temperature `k` kelvin, normalised to unit
// luminance (a fit to the Planck locus in linear sRGB).
fn h00_bb(k: f32) -> vec3<f32> {
    let t = clamp(k, 800.0, 40000.0) / 100.0;
    var r = 1.0;
    var g = 0.0;
    var b = 1.0;
    if (t <= 66.0) {
        g = 0.3900816 * log(t) - 0.6318414;
        b = select(0.5432068 * log(t - 10.0) - 1.1962541, 0.0, t <= 19.0);
    } else {
        r = 1.2929362 * pow(t - 60.0, -0.1332048);
        g = 1.1298909 * pow(t - 60.0, -0.0755148);
    }
    let c = pow(clamp(vec3<f32>(r, g, b), vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
    return c / max(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 1e-3);
}

// The sky: a procedural starfield and a Milky Way band with a bulge and
// dust lanes. `px` is the angular size of a pixel there (radians), so
// stars stay a pixel or so wide however the hole magnifies them.
const H00_GAL: vec3<f32> = vec3<f32>(0.38, 0.86, -0.34);
const H00_CORE: vec3<f32> = vec3<f32>(0.0, 0.0, -1.0);

fn h00_stars(d: vec3<f32>, px: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    for (var l = 0; l < 3; l++) {
        let k = 90.0 * pow(2.6, f32(l));
        let p = d * k;
        let cell = floor(p);
        let h = h00_hash3(cell + vec3<f32>(f32(l) * 17.0));
        if (h.x < 0.07) {
            let sp = cell + 0.25 + 0.5 * h00_hash3(cell + 3.1);
            let dist = length(p - sp) / k;
            let w = max(px * 0.7, 0.0004);
            let mag = pow(h.y, 8.0) * 9.0 + 0.12;
            let tk = mix(3200.0, 14000.0, pow(h.z, 1.6));
            c += h00_bb(tk) * mag * exp(-dist * dist / (w * w)) * (0.0004 / (w * w + 0.0004 * 0.25)) * 0.18 / (1.0 + f32(l));
        }
    }
    return c;
}

fn h00_milky(d: vec3<f32>) -> vec3<f32> {
    let lat = dot(d, H00_GAL);
    let core = dot(d, H00_CORE);
    let band = exp(-lat * lat / 0.01);
    let bulge = exp(-(1.0 - core) * 22.0) * exp(-lat * lat / 0.012);
    let dust = h00_fbm(d * 7.0, 5);
    let lane = smoothstep(0.38, 0.7, dust) * exp(-lat * lat / 0.004);
    let clouds = h00_fbm(d * 3.0 + 4.0, 4);
    var c = vec3<f32>(0.55, 0.6, 0.8) * band * (0.15 + clouds * clouds * 1.2) * 0.07;
    c += vec3<f32>(1.0, 0.8, 0.55) * bulge * 0.8;
    c *= 1.0 - 0.85 * lane;
    // faint pink nebulae in the band
    c += vec3<f32>(0.9, 0.25, 0.35) * smoothstep(0.62, 0.8, h00_fbm(d * 11.0 + 9.0, 3)) * band * 0.12;
    return c;
}

fn h00_sky(d: vec3<f32>, px: f32) -> vec3<f32> {
    return h00_milky(d) + h00_stars(d, px) + vec3<f32>(0.0006, 0.0008, 0.0014);
}

// ---------- the Schwarzschild tracer ----------

// What a traced photon did: escaped (esc 1) towards `dir`, its asymptote
// passing through `p0`; or fell in. Up to three crossings of the plane
// y = 0 (xyz, and 1 where there is one), its impact parameter b and its
// plane's normal n (the traced photon's angular momentum is b n), and how
// many radians it turned.
struct H00Ray {
    dir: vec3<f32>,
    esc: f32,
    p0: vec3<f32>,
    b: f32,
    n: vec3<f32>,
    turn: f32,
    c0: vec4<f32>,
    c1: vec4<f32>,
    c2: vec4<f32>,
    rmin: f32,
};

fn h00_f(y: vec2<f32>) -> vec2<f32> { return vec2<f32>(y.y, -y.x + 3.0 * y.x * y.x); }

fn h00_trace(ro: vec3<f32>, rd: vec3<f32>, hstep: f32, nmax: i32) -> H00Ray {
    var o: H00Ray;
    o.c0 = vec4<f32>(0.0);
    o.c1 = vec4<f32>(0.0);
    o.c2 = vec4<f32>(0.0);
    let r0 = length(ro);
    let e1 = ro / r0;
    let cr = dot(rd, e1);
    var tv = rd - cr * e1;
    var sp = length(tv);
    if (sp < 1e-6) {
        tv = normalize(cross(e1, vec3<f32>(0.3, 1.0, 0.1)));
        sp = 1e-6;
    } else {
        tv = tv / sp;
    }
    let e2 = tv;
    o.n = cross(e1, e2);
    // a static observer's angle to the radial direction gives b
    let b = r0 * sp / sqrt(max(1.0 - 2.0 / r0, 1e-4));
    o.b = b;
    var y = vec2<f32>(1.0 / r0, 0.0);
    y.y = -sign(cr) * sqrt(max(1.0 / (b * b) - y.x * y.x * (1.0 - 2.0 * y.x), 0.0));
    var phi = 0.0;
    var nc = 0;
    var rmin = r0;
    o.esc = 0.0;
    o.dir = rd;
    for (var i = 0; i < nmax; i++) {
        // finer steps near the photon sphere, where orbits wind
        let h = hstep * select(1.0, 0.5, y.x > 0.25);
        let k1 = h00_f(y);
        let k2 = h00_f(y + 0.5 * h * k1);
        let k3 = h00_f(y + 0.5 * h * k2);
        let k4 = h00_f(y + h * k3);
        let yn = y + h / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
        // a crossing of the equatorial plane between phi and phi + h
        let s0 = cos(phi) * e1.y + sin(phi) * e2.y;
        let s1 = cos(phi + h) * e1.y + sin(phi + h) * e2.y;
        if (s0 * s1 < 0.0 && nc < 3) {
            let f = s0 / (s0 - s1);
            let pc = phi + h * f;
            let uc = mix(y.x, yn.x, f);
            if (uc > 0.0) {
                let p = (cos(pc) * e1 + sin(pc) * e2) / uc;
                if (nc == 0) { o.c0 = vec4<f32>(p, 1.0); } else if (nc == 1) { o.c1 = vec4<f32>(p, 1.0); } else { o.c2 = vec4<f32>(p, 1.0); }
                nc++;
            }
        }
        if (yn.x <= 0.0) {
            let f = y.x / (y.x - yn.x);
            let pf = phi + h * f;
            o.esc = 1.0;
            o.dir = cos(pf) * e1 + sin(pf) * e2;
            o.p0 = b * (sin(pf) * e1 - cos(pf) * e2);
            phi = pf;
            break;
        }
        y = yn;
        phi += h;
        rmin = min(rmin, 1.0 / y.x);
        if (y.x >= 0.5) { break; }
    }
    o.turn = phi;
    o.rmin = rmin;
    return o;
}

// ---------- the Novikov-Thorne disc ----------

// The thin disc round a Schwarzschild hole (spinning about +y, from its
// ISCO at 6 M to rout), seen at the crossing p by the traced photon whose
// angular momentum is b n: redshift g from the disc's Keplerian orbit and
// gravity (g = sqrt(1 - 3/r) / (1 + Omega b n.y)), the observed colour a
// blackbody at g T(r), the brightness g^4 F(r), and turbulence carried
// round at the Keplerian rate Omega = r^-1.5 (t in M). Returns colour and
// opacity.
fn h00_flux(r: f32) -> f32 {
    // F(r) ~ r^-3 (1 - sqrt(6/r)), normalised to its peak (r = 49/6)
    return max(pow(r, -3.0) * (1.0 - sqrt(6.0 / r)), 0.0) / 0.0002624;
}

fn h00_disc(p: vec3<f32>, b: f32, ny: f32, tm: f32, rout: f32, tpeak: f32) -> vec4<f32> {
    let r = length(p.xz);
    if (r < 6.0 || r > rout) { return vec4<f32>(0.0); }
    let om = pow(r, -1.5);
    let g = sqrt(max(1.0 - 3.0 / r, 1e-4)) / (1.0 + om * b * ny);
    let ang = atan2(p.x, p.z) - om * tm;
    let lr = log(r);
    let q = vec3<f32>(cos(ang) * 2.2, sin(ang) * 2.2, lr * 3.5);
    let turb = h00_fbm(q * vec3<f32>(1.0, 1.0, 2.5) + vec3<f32>(0.0, 0.0, 0.0), 5);
    let fil = h00_fbm(vec3<f32>(cos(ang) * 5.0, sin(ang) * 5.0, lr * 14.0), 3);
    let dens = 0.25 + 1.6 * turb * turb + 0.5 * fil;
    let f = h00_flux(r);
    let tk = tpeak * pow(f, 0.25) * g;
    let edge = smoothstep(6.0, 6.6, r) * (1.0 - smoothstep(rout * 0.6, rout, r));
    let lum = g * g * g * g * f * dens;
    let a = clamp(edge * (0.55 + 0.6 * turb), 0.0, 1.0);
    return vec4<f32>(h00_bb(tk) * lum * edge, a);
}

// Composites up to three disc crossings over what lies behind (front to back).
fn h00_shade_disc(ry: H00Ray, tm: f32, rout: f32, tpeak: f32, gain: f32, behind: vec3<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    var tr = 1.0;
    if (ry.c0.w > 0.0) {
        let d = h00_disc(ry.c0.xyz, ry.b, ry.n.y, tm, rout, tpeak);
        c += tr * d.rgb * gain;
        tr *= 1.0 - d.a;
    }
    if (ry.c1.w > 0.0) {
        let d = h00_disc(ry.c1.xyz, ry.b, ry.n.y, tm, rout, tpeak);
        c += tr * d.rgb * gain;
        tr *= 1.0 - d.a;
    }
    if (ry.c2.w > 0.0) {
        let d = h00_disc(ry.c2.xyz, ry.b, ry.n.y, tm, rout, tpeak);
        c += tr * d.rgb * gain;
        tr *= 1.0 - d.a;
    }
    return c + tr * behind;
}

// The size of a pixel in radians for the current look.
fn h00_px(l: Look) -> f32 {
    return tan(l.fov * 0.5) * 2.0 / u.res.y;
}

// ---------- the scene ----------

fn h00_dist() -> f32 {
    // from 2000 M to 14 M, slowing as it nears
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let k = 1.0 - pow(1.0 - s, 1.6);
    return 2000.0 * exp(-k * log(2000.0 / 14.0));
}

fn h00_eye() -> vec3<f32> {
    // the hole drifts in front of the galactic bulge as we come in
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let r = h00_dist();
    let off = (1.0 - smoothstep(0.35, 0.92, s)) * 0.22;
    return normalize(-H00_CORE + vec3<f32>(off, off * 0.35, 0.0)) * r;
}

fn map_00(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_00() -> Look {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let e = h00_eye();
    // aim a little off the hole at first, then straight at it
    let aim = vec3<f32>(1.0, 0.5, 0.0) * length(e) * 0.06 * (1.0 - smoothstep(0.2, 0.7, s));
    var l = look_default(e, aim);
    l.fov = mix(0.9, 1.15, smoothstep(0.6, 1.0, s));
    l.top = vec3<f32>(0.0);
    l.bottom = vec3<f32>(0.0);
    return l;
}

fn vol_00(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_00();
    let ry = h00_trace(ro, rd, 0.035, 420);
    var c = vec3<f32>(0.0);
    if (ry.esc > 0.0) {
        // magnification spreads a pixel over more sky near the hole
        let mag = clamp(1.0 + 30.0 / max(ry.rmin * ry.rmin - 9.0, 0.3), 1.0, 40.0);
        c = h00_sky(ry.dir, h00_px(l) * mag) * 1.6;
    }
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    c *= smoothstep(0.0, 0.08, s);
    return vec4<f32>(c, 1.0);
}
