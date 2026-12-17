// Scene 08 (jets): two jets at 0.99 c from the poles of a spinning hole
// (a = 0.9) with a hot magnetised disc. The rays are bent by the hole
// (h06_acc) and march the jets as emitting plasma: a sheath, helical field
// lines wound by the disc's rotation, and the knots the CPU launches
// (sim/s08.rs), each placed at its retarded position (the light from a
// point s further along the ray left it s earlier), so knots coming at us
// run faster than light across the sky. Every bit of jet is beamed by its
// Doppler factor delta^(2 + alpha); the camera's exposure adapts to it.

const H08_A: f32 = 0.9;
const H08_BETA: f32 = 0.99;
const H08_GAMMA: f32 = 7.0888;
const H08_RATE: f32 = 9.0;
const H08_GAP: f32 = 4.5;

fn h08_incl() -> f32 {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let k = s * s * (3.0 - 2.0 * s);
    return 1.25 - 1.03 * k;
}

fn h08_radius(y: f32) -> f32 { return 0.45 + 0.42 * sqrt(abs(y)); }

fn h08_delta(c: f32) -> f32 { return 1.0 / (H08_GAMMA * (1.0 - H08_BETA * c)); }

fn map_08(p: vec3<f32>) -> vec2<f32> {
    return U2(100.0, 7.0);
}

fn look_08() -> Look {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let th = h08_incl();
    let az = 0.4 + 0.5 * s;
    let r = mix(40.0, 30.0, s);
    let eye = vec3<f32>(r * sin(th) * cos(az), r * cos(th), r * sin(th) * sin(az));
    var l = look_default(eye, vec3<f32>(0.0, mix(9.0, 2.0, s), 0.0));
    l.fov = mix(1.15, 0.95, s);
    return l;
}

// The jets' emission (comoving, before beaming) at p, seen at retarded
// time tr (M).
fn h08_jet(p: vec3<f32>, tr: f32) -> vec3<f32> {
    let y = abs(p.y);
    if (y < 1.6 || y > 75.0) { return vec3<f32>(0.0); }
    let rad = h08_radius(y);
    let rho = length(p.xz);
    if (rho > rad * 1.6) { return vec3<f32>(0.0); }
    let q = rho / rad;
    let fade = smoothstep(1.6, 4.0, y) * (1.0 - smoothstep(50.0, 75.0, y));
    let sheath = exp(-q * q * 2.5) * 0.25;
    // field lines wound into helices by the turning disc, the winding
    // carried out at the jet's speed
    let phi = atan2(-p.z, p.x);
    let wind = phi - 2.4 * log(1.0 + y) + 0.12 * (tr - y / H08_BETA);
    let strand = pow(0.5 + 0.5 * cos(3.0 * wind), 14.0) * exp(-pow((q - 0.72) / 0.18, 2.0));
    // the knots: launched every H08_GAP M at the base, out at beta
    let k0 = round((tr - y / H08_BETA + 40.0) / H08_GAP);
    var knot = 0.0;
    for (var j = -1; j <= 1; j++) {
        let k = i32(k0) + j;
        if (k < 0 || k >= 48) { continue; }
        let te = D(4 * k);
        let yk = H08_BETA * (tr - te);
        if (yk < 0.0) { continue; }
        let tw = D(4 * k + 2) + yk * 0.15;
        let c = vec3<f32>(cos(tw) * 0.3 * rad, yk, -sin(tw) * 0.3 * rad);
        let d = vec3<f32>(p.x, y, p.z) - c;
        let sg = 0.35 + 0.07 * yk;
        knot += D(4 * k + 1) * exp(-dot(d, d) / (sg * sg)) * 3.0;
    }
    let sync = vec3<f32>(0.5, 0.68, 1.5);
    return (sync * (sheath + strand * 1.2) + vec3<f32>(1.0, 0.95, 1.2) * knot) * fade / (1.0 + y * 0.04);
}

fn vol_08(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let a = H08_A;
    let tm = T * H08_RATE;
    let rp = 1.0 + sqrt(1.0 - a * a);
    let rin = h06_isco(a);
    let pix = h06_pix();
    // the camera's iris: it stops down as the jet turns toward it
    let dc = h08_delta(cos(h08_incl()));
    let expo = 1.0 / (1.0 + 0.5 * pow(dc, 2.7));
    var x = ro;
    var v = rd;
    var col = vec3<f32>(0.0);
    var tr = 1.0;
    var s = 0.0;
    let jit = hash(rd * 811.0 + vec3<f32>(fract(T * 3.0)));
    var first = true;
    var r = length(x);
    var captured = false;
    for (var i = 0; i < 420; i++) {
        r = length(x);
        if (r < rp * 1.02) { captured = true; break; }
        if (r > 90.0 && dot(x, v) > 0.0) { break; }
        var dl = clamp(0.07 * r, 0.02, 5.0);
        let y = abs(x.y);
        let near = y < 78.0 && length(x.xz) < h08_radius(y) * 1.7 + 0.8;
        if (near) { dl = min(dl, 0.1 * h08_radius(y) + 0.12); }
        if (first) { dl *= 0.3 + jit; first = false; }
        let vh = v + 0.5 * dl * h06_acc(x, v, 1.0, a);
        let xn = x + dl * vh;
        let vn = vh + 0.5 * dl * h06_acc(xn, vh, 1.0, a);
        if (x.y * xn.y < 0.0) {
            let f = x.y / (x.y - xn.y);
            let p = mix(x, xn, f);
            let d = h06_disc(p, vh, a, rin, 26.0, tm, 7800.0);
            col += tr * d.rgb * 0.22 * expo;
            tr *= 1.0 - d.a * 0.85;
        }
        if (near) {
            let e = h08_jet(xn, tm - s);
            if (e.x + e.y + e.z > 0.0) {
                // beamed: toward us along the jet's motion
                let c = dot(sign(xn.y) * vec3<f32>(0.0, 1.0, 0.0), -normalize(vh));
                let bo = pow(h08_delta(c), 2.7);
                col += tr * e * bo * dl * 3.0 * expo;
            }
        }
        s += dl;
        x = xn;
        v = vn;
        if (tr < 0.01) { break; }
    }
    if (!captured && tr > 0.01) {
        col += tr * h06_sky(normalize(v), pix, 1.0) * mix(1.0, expo, 0.7);
    }
    return vec4<f32>(col, 1.0);
}
