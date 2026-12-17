// Scene 07's surfaces for the splatter: 0 the knot as a tube, 1 its
// Seifert surface (the unknot's disc, or the torus knot's Milnor fibre).
// P(8) the knot (0 unknot with R1 amount P(9) and R2 amount P(10), 1 the
// torus knot z^p = w^q with p = P(9), q = P(10), eta0 = P(11), 2 the
// figure-eight); P(12) the fibre's angle. Must match curve() in s07.rs.

const M07_PI: f32 = 3.14159265;
const M07_TAU: f32 = 6.2831853;

fn m07_stereo(e: f32, a: f32, b: f32) -> vec3<f32> {
    let x = vec4<f32>(cos(e) * cos(a), cos(e) * sin(a), sin(e) * cos(b), sin(e) * sin(b));
    let k = 0.75 / max(1.0 - x.w, 1e-4);
    return vec3<f32>(x.x, x.z, x.y) * k;
}

fn m07_curve(phi: f32) -> vec3<f32> {
    let kind = u32(P(8u) + 0.5);
    if (kind == 0u) {
        let s = sin(phi);
        let c = cos(phi);
        var p = vec3<f32>(c * 1.1, 0.0, s * 1.1);
        let w = 0.95;
        let d = (phi + M07_PI) - floor((phi + M07_PI) / M07_TAU) * M07_TAU - M07_PI;
        let ka = P(9u);
        if (abs(d) < w) {
            let sg = (d / w + 1.0) * 0.5;
            let r = ka * 0.5;
            let tn = r * sin(M07_TAU * sg);
            let ou = r * (1.0 - cos(M07_TAU * sg));
            p.x += ou;
            p.z += tn;
            p.y += 0.22 * ka * sin(M07_TAU * sg);
        }
        let g = exp(-(c * c) / 0.09);
        p.z -= sign(s) * P(10u) * 1.7 * g;
        p.y += s * P(10u) * 0.25 * g;
        return p;
    }
    if (kind == 1u) {
        return m07_stereo(P(11u), P(10u) * phi, P(9u) * phi);
    }
    let r = 2.0 + cos(2.0 * phi);
    return vec3<f32>(0.42 * r * cos(3.0 * phi), 0.42 * sin(4.0 * phi), 0.42 * r * sin(3.0 * phi));
}

// Milnor's fibre of z^p - w^q at angle th: u the latitude eta on the
// 3-sphere, v the angle of w with the branch and the sheet folded in.
fn m07_fibre(u: f32, v: f32) -> vec4<f32> {
    let p = P(9u);
    let q = P(10u);
    let th = P(12u);
    let eta = u * M07_PI * 0.5;
    let bands = 2.0 * p;
    let band = floor(v * bands);
    let beta = fract(v * bands) * M07_TAU;
    let branch = band - 2.0 * floor(band * 0.5);
    let sheet = floor(band * 0.5);
    let a = pow(cos(eta), p);
    let b = pow(sin(eta), q);
    let g = q * beta - th;
    let disc = a * a - b * b * sin(g) * sin(g);
    if (disc < 0.0) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let s = -b * cos(g) + select(-1.0, 1.0, branch < 0.5) * sqrt(disc);
    if (s < 0.0) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let al = (th + atan2(b * sin(g), s + b * cos(g)) + M07_TAU * sheet) / p;
    let x = m07_stereo(eta, al, beta);
    if (length(x) > 3.2) { return vec4<f32>(x, -1.0); }
    return vec4<f32>(x, 1.0);
}

fn surf(kind: u32, u: f32, v: f32) -> vec4<f32> {
    if (kind == 0u) {
        let phi = u * M07_TAU;
        let c = m07_curve(phi);
        let tg = normalize(m07_curve(phi + 0.002) - m07_curve(phi - 0.002));
        let helper = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(tg.y) > 0.9);
        let n = normalize(cross(tg, helper));
        let bn = cross(tg, n);
        let a = v * M07_TAU;
        return vec4<f32>(c + (n * cos(a) + bn * sin(a)) * 0.042, 1.0);
    }
    if (u32(P(8u) + 0.5) == 0u) {
        // the unknot's disc
        let r = u * 1.1;
        let a = v * M07_TAU;
        return vec4<f32>(r * cos(a), 0.0, r * sin(a), 1.0);
    }
    return m07_fibre(u, v);
}
