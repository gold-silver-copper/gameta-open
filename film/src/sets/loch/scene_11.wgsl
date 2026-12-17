// Scene 11 (finale): the merged hole (0.952 M, spin 0.686) at rest with its
// disc, ray-traced as before (h06_acc, h06_disc). The camera pulls back
// along a logarithmic path from 22 M to 200 000 M: the hole shrinks to a
// point, its light falls off as 1/d^2 (drawn as a point of the same total
// flux once smaller than a pixel) while the exposure lengthens like a
// deep-field image and the galaxies come up behind. It settles on the
// last downbeat. Outside 60 M the bending (4M/b, below a pixel) is left out.

const H11_M: f32 = 0.952;
const H11_A: f32 = 0.686;

fn h11_dist() -> f32 {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let e = smoothstep(0.08, 1.0, s);
    return 22.0 * exp(log(200000.0 / 22.0) * e);
}

fn map_11(p: vec3<f32>) -> vec2<f32> {
    return U2(100.0, 7.0);
}

fn look_11() -> Look {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let d = h11_dist();
    let el = mix(0.2, 0.55, smoothstep(0.0, 0.6, s));
    let az = 1.0 + 0.5 * s;
    let dir = vec3<f32>(cos(el) * cos(az), sin(el), cos(el) * sin(az));
    // the frame drifts off centre a little as the hole becomes a point
    let side = normalize(cross(dir, vec3<f32>(0.0, 1.0, 0.0)));
    var l = look_default(dir * d, side * d * 0.05 * smoothstep(0.4, 1.0, s));
    l.fov = 1.0;
    return l;
}

// Galaxies at infinity: small tilted ellipses, spirals and ellipticals.
fn h11_galaxies(d: vec3<f32>, pix: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    for (var layer = 0; layer < 2; layer++) {
        let k = select(40.0, 90.0, layer == 1);
        let q = d * k;
        let cell = floor(q);
        let h = hash(cell + vec3<f32>(f32(layer) * 17.0));
        if (h < 0.9) { continue; }
        let j = vec3<f32>(hash(cell + 3.1), hash(cell + 8.7), hash(cell + 13.3)) * 0.5 + 0.25;
        let ctr = normalize(cell + j);
        // a tangent frame at the galaxy, turned and squashed at random
        let t1 = normalize(cross(ctr, vec3<f32>(0.3, 1.0, 0.1)));
        let t2 = cross(ctr, t1);
        let off = d - ctr;
        let ang = hash(cell + 21.0) * TAU;
        let u = dot(off, t1) * cos(ang) + dot(off, t2) * sin(ang);
        let w = -dot(off, t1) * sin(ang) + dot(off, t2) * cos(ang);
        let size = (0.004 + 0.012 * pow(hash(cell + 31.0), 3.0)) * select(1.0, 0.5, layer == 1);
        let flat = 0.25 + 0.75 * hash(cell + 41.0);
        let rr = sqrt(u * u + (w / flat) * (w / flat)) / size;
        let spiral = hash(cell + 51.0) > 0.4;
        var b = exp(-rr * rr * 2.0) * 1.2 + exp(-rr * 1.6) * 0.5;
        if (spiral) {
            let th = atan2(w / flat, u);
            b += 0.45 * exp(-rr * 0.9) * pow(0.5 + 0.5 * cos(2.0 * th - 4.0 * log(rr + 0.2)), 3.0);
        }
        let col = select(vec3<f32>(1.0, 0.82, 0.62), vec3<f32>(0.7, 0.8, 1.1), spiral);
        let fl = (0.15 + 0.85 * pow(hash(cell + 61.0), 2.0)) * select(1.0, 0.45, layer == 1);
        c += col * b * fl * smoothstep(size * 6.0, size * 2.0, length(off)) * 0.6;
    }
    return c;
}

fn vol_11(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let a = H11_A;
    let m = H11_M;
    let tm = T * 8.0;
    let pix = h06_pix();
    let dist = length(ro);
    // the exposure lengthens as the light falls off
    let expo = pow(dist / 22.0, 0.45);
    var col = vec3<f32>(0.0);
    var tr = 1.0;
    var captured = false;
    var x = ro;
    var v = rd;
    // carry the ray straight to the sphere of 60 M, if it meets it
    let bq = dot(x, v);
    let disc = bq * bq - dot(x, x) + 3600.0;
    var traced = dist < 60.0;
    if (!traced && disc > 0.0 && -bq - sqrt(disc) > 0.0) {
        x = x + v * (-bq - sqrt(disc));
        traced = true;
    }
    if (traced) {
        let rp = (1.0 + sqrt(1.0 - a * a)) * m;
        let rin = h06_isco(a) * m;
        let jit = hash(rd * 613.0 + vec3<f32>(fract(T * 3.0)));
        for (var i = 0; i < 300; i++) {
            let r = length(x);
            if (r < rp * 1.02) { captured = true; break; }
            if (r > 62.0 && dot(x, v) > 0.0) { break; }
            var dl = clamp(0.07 * r, 0.02, 4.0);
            if (i == 0) { dl *= 0.3 + jit; }
            let vh = v + 0.5 * dl * h06_acc(x, v, m, a);
            let xn = x + dl * vh;
            let vn = vh + 0.5 * dl * h06_acc(xn, vh, m, a);
            if (x.y * xn.y < 0.0) {
                let f = x.y / (x.y - xn.y);
                let p = mix(x, xn, f);
                let d = h06_disc(p / m, vh, a, rin / m, 28.0, tm, 7200.0);
                col += tr * d.rgb * 0.3;
                tr *= 1.0 - d.a * 0.85;
            }
            x = xn;
            v = vn;
            if (tr < 0.01) { break; }
        }
    }
    col *= min(expo, 3.0);
    // once the disc is under a few pixels: a point of its flux, 1/d^2
    let ang = 28.0 / dist;
    if (ang < pix * 4.0) {
        let th = acos(clamp(dot(rd, -ro / dist), -1.0, 1.0));
        let w = max(pix * 1.2, ang);
        let flux = 900.0 * 3.0 * (22.0 / dist) * (22.0 / dist) * expo * expo;
        col += vec3<f32>(1.0, 0.9, 0.8) * flux * pix * pix * exp(-th * th / (w * w)) / (w * w) * smoothstep(pix * 4.0, pix * 2.0, ang);
    }
    if (!captured && tr > 0.01) {
        col += tr * (h06_sky(normalize(v), pix, 1.0) * 0.6 / (1.0 + expo * 0.05) + h11_galaxies(normalize(v), pix) * clamp(expo * 0.12, 0.05, 1.6));
    }
    return vec4<f32>(col, 1.0);
}
