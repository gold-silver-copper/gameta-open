// Scene 06 (ergosphaere): a Kerr hole (a = 0.95) seen through its own
// curved spacetime. Every pixel's photon is integrated backwards: the
// Schwarzschild orbit equation u'' + u = 3Mu^2 in Cartesian form
// (a = -3/2 h^2 x / r^5) plus the gravitomagnetic (frame-dragging) force of
// the spin, a = 2 v x w with w = 2J/r^3. The ergosphere (r = 1 +
// sqrt(1 - a^2 cos^2 th)) is a glowing shell whose grid turns at the local
// frame-dragging rate; 65536 test particles (Kerr geodesics in
// Boyer-Lindquist coordinates on the GPU, sim/s06_kerr.wgsl) dive in, the
// counter-rotating ones turned round by the dragging. Particles reach the
// renderer as a density grid the curved rays march through: lensed for real.
//
// The h06_ helpers below are the SCHWARZES LOCH kit, used by scenes 06-11.

// ---------- the kit: noise, light, sky ----------

fn h06_n3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let a = mix(hash(i), hash(i + vec3<f32>(1.0, 0.0, 0.0)), w.x);
    let b = mix(hash(i + vec3<f32>(0.0, 1.0, 0.0)), hash(i + vec3<f32>(1.0, 1.0, 0.0)), w.x);
    let c = mix(hash(i + vec3<f32>(0.0, 0.0, 1.0)), hash(i + vec3<f32>(1.0, 0.0, 1.0)), w.x);
    let d = mix(hash(i + vec3<f32>(0.0, 1.0, 1.0)), hash(i + vec3<f32>(1.0, 1.0, 1.0)), w.x);
    return mix(mix(a, b, w.y), mix(c, d, w.y), w.z);
}

fn h06_fbm(p0: vec3<f32>) -> f32 {
    var p = p0;
    var s = 0.0;
    var w = 0.5;
    for (var i = 0; i < 4; i++) {
        s += w * h06_n3(p);
        p = p * 2.03 + vec3<f32>(1.7, 9.2, 3.1);
        w *= 0.5;
    }
    return s;
}

// Planck's law at three wavelengths (610, 550, 465 nm), 1 at 550 nm for a
// 6500 K body. A body at T seen with frequency shift g looks exactly like a
// body at g T (I_nu / nu^3 is invariant), so Doppler and gravitational
// shifts go in as h06_planck(g * T).
fn h06_planck(temp: f32) -> vec3<f32> {
    let l = vec3<f32>(0.61, 0.55, 0.465);
    let x = min(vec3<f32>(14388.0) / (l * max(temp, 200.0)), vec3<f32>(80.0));
    let l5 = l * l * l * l * l;
    return vec3<f32>(1.0) / (l5 * (exp(x) - vec3<f32>(1.0)) * 0.3617);
}

// One pixel's angular size, for stars a pixel wide.
fn h06_pix() -> f32 {
    return 2.0 * tan(look().fov * 0.5) / max(u.res.y, 1.0);
}

// Stars of one layer: a jittered star in some cells of a grid of directions.
fn h06_layer(d: vec3<f32>, k: f32, pix: f32, g: f32, gain: f32) -> vec3<f32> {
    let q = d * k;
    let cell = floor(q);
    let h = hash(cell);
    if (h < 0.45) { return vec3<f32>(0.0); }
    let j = vec3<f32>(hash(cell + 11.3), hash(cell + 27.1), hash(cell + 41.9)) * 0.6 + 0.2;
    let s = normalize(cell + j);
    let dd = length(d - s);
    let w = max(pix * 0.9, 1e-4);
    let flux = pow(hash(cell + 5.7), 14.0) * 3.0 + 0.02;
    let temp = 2800.0 + 9000.0 * pow(hash(cell + 3.3), 2.0);
    let c = h06_planck(temp * g);
    let lum = max(dot(c, vec3<f32>(0.3, 0.5, 0.2)), 1e-4);
    // a star's colour from its temperature, its brightness from its flux
    // (boosted by g^4 when Doppler shifted)
    let g4 = g * g * g * g;
    return c / pow(lum, 0.7) * flux * g4 * gain * exp(-dd * dd / (w * w)) * 2e-6 / (w * w + 4e-6);
}

// The sky at infinity: stars in two layers and the Milky Way's band (dust
// lanes, a bulge), all seen with frequency shift g.
fn h06_sky(d: vec3<f32>, pix: f32, g: f32) -> vec3<f32> {
    var c = h06_layer(d, 55.0, pix, g, 1.0) + h06_layer(d, 140.0, pix, g, 0.35);
    let n = normalize(vec3<f32>(0.25, 0.9, 0.36));
    let lat = dot(d, n);
    let core = normalize(vec3<f32>(-0.8, 0.12, 0.55));
    let bul = pow(max(dot(d, core), 0.0), 6.0);
    let band = exp(-lat * lat / (0.010 + 0.05 * bul));
    let dust = smoothstep(0.35, 0.75, h06_fbm(d * 9.0 + vec3<f32>(3.0)));
    let lanes = 1.0 - 0.8 * dust * exp(-lat * lat / 0.002);
    let glow = h06_fbm(d * 22.0) * 0.6 + 0.4;
    let mw = band * lanes * glow * glow * (0.012 + 0.1 * bul);
    let mwc = h06_planck(4200.0 * g) * g * g * g * g;
    c += mwc / max(dot(mwc, vec3<f32>(0.3, 0.5, 0.2)), 1e-3) * mw * min(g * g * g * g, 30.0);
    // the stars too dense to tell apart, in the band
    c += h06_layer(d, 380.0, pix, g, 0.3) * band * 3.0;
    return c;
}

// ---------- the kit: curved light ----------

// A photon's acceleration about a hole of mass m at the origin, spin a
// (along +y, in units of m): the Schwarzschild bending in the photon's plane
// (exact for the orbit's shape) and the frame dragging of the spin.
fn h06_acc(x: vec3<f32>, v: vec3<f32>, m: f32, a: f32) -> vec3<f32> {
    let r2 = max(dot(x, x), 1e-4);
    let r = sqrt(r2);
    let h = cross(x, v);
    let bend = -1.5 * m * dot(h, h) * x / (r2 * r2 * r);
    let w = vec3<f32>(0.0, 2.0 * a * m * m / (r2 * r), 0.0);
    return bend + 2.0 * cross(v, w);
}

// The innermost stable circular orbit of a hole of spin a (prograde).
fn h06_isco(a: f32) -> f32 {
    let z1 = 1.0 + pow(1.0 - a * a, 1.0 / 3.0) * (pow(1.0 + a, 1.0 / 3.0) + pow(max(1.0 - a, 0.0), 1.0 / 3.0));
    let z2 = sqrt(3.0 * a * a + z1 * z1);
    return 3.0 + z2 - sqrt(max((3.0 - z1) * (3.0 + z1 + 2.0 * z2), 0.0));
}

// The thin disc where the ray crosses the equator at p (moving v): a
// Novikov-Thorne temperature (Tin its scale), the frequency shift of an
// emitter on a circular Kerr orbit seen by this photon (Doppler and gravity
// together, g = 1 / (u^t (1 - W lambda))), and turbulence sheared at the
// Keplerian rate. tm is the time in units of M. rgb premultiplied, alpha.
fn h06_disc(p: vec3<f32>, v: vec3<f32>, a: f32, rin: f32, rout: f32, tm: f32, tin: f32) -> vec4<f32> {
    let r = length(p.xz);
    if (r < rin * 0.98 || r > rout) { return vec4<f32>(0.0); }
    let r15 = r * sqrt(r);
    let om = 1.0 / (r15 + a);
    let ut = (r15 + a) / (pow(r, 0.75) * sqrt(max(r15 - 3.0 * sqrt(r) + 2.0 * a, 1e-3)));
    let lam = cross(p, -v).y / max(length(v), 1e-3);
    let g = clamp(1.0 / (ut * max(1.0 - om * lam, 0.05)), 0.02, 6.0);
    return h06_discg(p, a, rin, rout, tm, tin, g);
}

// The same disc seen with a frequency shift g worked out by the caller.
fn h06_discg(p: vec3<f32>, a: f32, rin: f32, rout: f32, tm: f32, tin: f32, g: f32) -> vec4<f32> {
    let r = length(p.xz);
    if (r < rin * 0.98 || r > rout) { return vec4<f32>(0.0); }
    let om = 1.0 / (r * sqrt(r) + a);
    let x = rin / r;
    let f = pow(x, 0.75) * pow(max(1.0 - sqrt(x), 0.0), 0.25) / 0.488;
    let psi = atan2(-p.z, p.x) - om * tm;
    let lr = log(r);
    let q = vec3<f32>(cos(psi) * 3.0, sin(psi) * 3.0, lr * 7.0);
    let turb = h06_fbm(q + vec3<f32>(0.0, 0.0, tm * 0.004));
    let fine = h06_n3(vec3<f32>(cos(psi) * 14.0, sin(psi) * 14.0, lr * 40.0));
    let dens = clamp(0.25 + 1.1 * turb + 0.25 * fine, 0.0, 1.3);
    let edge = smoothstep(rin * 0.98, rin * 1.15, r) * (1.0 - smoothstep(rout * 0.7, rout, r));
    let temp = tin * max(f, 0.03) * (0.85 + 0.3 * turb);
    let al = clamp(dens * edge, 0.0, 0.97);
    return vec4<f32>(h06_planck(temp * g) * al * (0.5 + 0.7 * dens), al);
}

// ---------- the ergosphere and the particles ----------

const H06_A: f32 = 0.95;
// The particles' density grid (sim/s06_kerr.wgsl): its size and half extent.
const H06_NX: i32 = 128;
const H06_NY: i32 = 48;
const H06_NZ: i32 = 128;
const H06_EXT: vec3<f32> = vec3<f32>(16.0, 6.0, 16.0);
const H06_OFF: i32 = 16;

fn h06_time() -> f32 { return T * 130.0 / max(LEN, 1.0); }

// Inside the ergosphere where f < 0.
fn h06_ergo(x: vec3<f32>, a: f32) -> f32 {
    let r = length(x);
    let c = x.y / max(r, 1e-4);
    return r - (1.0 + sqrt(max(1.0 - a * a * c * c, 0.0)));
}

// The grid's density and co-rotating part, nearest cell.
fn h06_grid(p: vec3<f32>) -> vec2<f32> {
    let q = (p + H06_EXT) / (2.0 * H06_EXT) * vec3<f32>(f32(H06_NX), f32(H06_NY), f32(H06_NZ));
    let i = vec3<i32>(floor(q));
    if (any(i < vec3<i32>(0)) || i.x >= H06_NX || i.y >= H06_NY || i.z >= H06_NZ) { return vec2<f32>(0.0); }
    let k = (i.z * H06_NY + i.y) * H06_NX + i.x;
    return vec2<f32>(G(H06_OFF + k), G(H06_OFF + H06_NX * H06_NY * H06_NZ + k));
}

fn map_06(p: vec3<f32>) -> vec2<f32> {
    return U2(100.0, 7.0);
}

fn look_06() -> Look {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let k = s * s * (3.0 - 2.0 * s);
    let az = 0.6 + 0.9 * s;
    let el = mix(0.42, 0.14, k);
    let r = mix(24.0, 12.5, k);
    let eye = vec3<f32>(r * cos(el) * cos(az), r * sin(el), r * cos(el) * sin(az));
    var l = look_default(eye, vec3<f32>(0.0, mix(0.0, -0.6, k), 0.0));
    l.fov = mix(0.95, 1.15, k);
    return l;
}

fn vol_06(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let a = H06_A;
    let tm = h06_time();
    let rp = 1.0 + sqrt(1.0 - a * a);
    let rin = h06_isco(a);
    let pix = h06_pix();
    var x = ro;
    var v = rd;
    var col = vec3<f32>(0.0);
    var tr = 1.0;
    let jit = hash(rd * 917.0 + vec3<f32>(fract(T * 7.0)));
    var first = true;
    var r = length(x);
    for (var i = 0; i < 320; i++) {
        r = length(x);
        if (r < rp * 1.02) { tr = 0.0; break; }
        if (r > 50.0 && dot(x, v) > 0.0) { break; }
        var dl = clamp(0.07 * r, 0.02, 4.0);
        let inside = all(abs(x) < H06_EXT);
        if (inside) { dl = min(dl, 0.22); }
        if (first) { dl *= 0.3 + jit; first = false; }
        let a0 = h06_acc(x, v, 1.0, a);
        let vh = v + 0.5 * dl * a0;
        let xn = x + dl * vh;
        let vn = vh + 0.5 * dl * h06_acc(xn, vh, 1.0, a);
        // the disc, where the ray crosses the equator
        if (x.y * xn.y < 0.0) {
            let f = x.y / (x.y - xn.y);
            let p = mix(x, xn, f);
            let d = h06_disc(p, vh, a, rin, 30.0, tm, 7500.0);
            col += tr * d.rgb * 0.25;
            tr *= 1.0 - d.a * 0.7;
        }
        // the ergosphere's shell: a grid turning at the local dragging rate
        let e0 = h06_ergo(x, a);
        let e1 = h06_ergo(xn, a);
        if (e0 * e1 < 0.0) {
            let f = e0 / (e0 - e1);
            let p = mix(x, xn, f);
            let rr = length(p);
            let c = p.y / rr;
            let s2 = 1.0 - c * c;
            let del = rr * rr - 2.0 * rr + a * a;
            let big = (rr * rr + a * a) * (rr * rr + a * a) - a * a * del * s2;
            let om = 2.0 * a * rr / big;
            let psi = atan2(-p.z, p.x) - om * tm;
            let lon = abs(fract(psi / TAU * 16.0) - 0.5);
            let lat = abs(fract(acos(clamp(c, -1.0, 1.0)) / PI * 10.0) - 0.5);
            let lines = smoothstep(0.43, 0.5, lon) + 0.6 * smoothstep(0.42, 0.5, lat);
            let cosi = abs(dot(normalize(vh), p / rr));
            let fres = 1.0 / max(cosi, 0.12);
            let pulse = 0.7 + 0.3 * sin(B * PI);
            col += tr * vec3<f32>(0.25, 0.55, 1.4) * (0.006 * fres + 0.10 * lines * pulse);
        }
        // the falling particles
        if (inside) {
            let g = h06_grid(xn);
            if (g.x > 0.0) {
                let pro = clamp(g.y / g.x, 0.0, 1.0);
                let pc = mix(vec3<f32>(1.6, 0.32, 0.08), vec3<f32>(0.45, 0.85, 2.0), pro);
                col += tr * pc * g.x * dl * 0.045;
                tr *= exp(-g.x * dl * 0.004);
            }
        }
        x = xn;
        v = vn;
        if (tr < 0.01) { break; }
    }
    if (tr > 0.01 && r > rp * 1.02) {
        col += tr * h06_sky(normalize(v), pix, 1.0);
    }
    return vec4<f32>(col, 1.0);
}
