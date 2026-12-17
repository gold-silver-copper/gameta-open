// Scene 10 (atom): hydrogen. The electron's cloud |psi_nlm|^2 for the
// state in V0.param (n*100 + l*10 + m), drawn from the real radial
// functions R_nl (n <= 3) and the spherical harmonics Y_lm (l <= 2), the
// quantisation axis vertical. The colour is psi's complex phase, turning
// at the state's note (V0.freq, slowed for the eye). During a jump to
// V1.param's state the electron is in the superposition
//   psi = sqrt(1 - a) psi_0 + sqrt(a) psi_1,   a = V1.amp,
// whose density sloshes at the photon's frequency (V1.freq): the
// oscillating charge that radiates. A photon leaves (or, jumping up,
// arrives) as a wave packet, its colour from V1.freq on the spectrum, its
// direction from the selection rule: dm = 0 radiates sideways, dm = +-1
// along the axis.

const S10_SC: f32 = 0.11;     // world units per Bohr radius
const S10_SLOW: f32 = 150.0;  // the phases slowed for the eye

// (n, l, m) from the code n*100 + l*10 + m (m may be negative).
fn s10_qn(code: f32) -> vec3<f32> {
    let n = clamp(round(code / 100.0), 1.0, 6.0);
    let rest = code - 100.0 * round(code / 100.0);
    let l = clamp(round(rest / 10.0), 0.0, min(n - 1.0, 2.0));
    let m = clamp(rest - 10.0 * round(rest / 10.0), -l, l);
    return vec3<f32>(n, l, m);
}

// The radial function R_nl(r), r in Bohr radii, for any n (the score's
// states climb to n = 6): N (2r/n)^l e^{-r/n} L_{n-l-1}^{2l+1}(2r/n).
fn s10_radial(n: i32, l: i32, r: f32) -> f32 {
    let nf = f32(n);
    let x = 2.0 * r / nf;
    let al = f32(2 * l + 1);
    let k = n - l - 1;
    // the generalised Laguerre polynomial by its recurrence
    var l0 = 1.0;
    var l1 = 1.0 + al - x;
    var lk = select(l1, l0, k == 0);
    for (var j = 1; j < k; j++) {
        let jf = f32(j);
        let l2 = ((2.0 * jf + 1.0 + al - x) * l1 - (jf + al) * l0) / (jf + 1.0);
        l0 = l1;
        l1 = l2;
        lk = l2;
    }
    // N^2 = (2/n)^3 (n-l-1)! / (2n (n+l)!)
    var fa = 1.0;
    for (var j = 2; j <= k; j++) { fa *= f32(j); }
    var fb = 1.0;
    for (var j = 2; j <= n + l; j++) { fb *= f32(j); }
    let norm = sqrt(pow(2.0 / nf, 3.0) * fa / (2.0 * nf * fb));
    return norm * pow(x, f32(l)) * exp(-x * 0.5) * lk;
}

// |Y_lm| up to its sign (the phase e^{i m phi} is applied apart): c = cos
// theta, s = sin theta.
fn s10_angular(l: i32, m: i32, c: f32, s: f32) -> f32 {
    let am = abs(m);
    if (l == 0) { return 0.2820948; }
    if (l == 1) {
        if (am == 0) { return 0.4886025 * c; }
        return 0.3454941 * s;
    }
    if (am == 0) { return 0.3153916 * (3.0 * c * c - 1.0); }
    if (am == 1) { return 0.7725484 * s * c; }
    return 0.3862742 * s * s;
}

// psi at q (Bohr radii) for state (n, l, m): its real amplitude, scaled by
// n^2 so every shell shows alike (its density by n^4).
fn s10_amp(q: vec3<f32>, r: f32, st: vec3<f32>) -> f32 {
    let n = i32(st.x);
    let c = q.y / max(r, 1e-4);
    let s = sqrt(max(1.0 - c * c, 0.0));
    return s10_radial(n, i32(st.y), r) * s10_angular(i32(st.y), i32(st.z), c, s) * st.x * st.x;
}

fn s10_jump() -> f32 { return clamp(V1().y, 0.0, 1.0); }
// How big the cloud is now, in shells: n, eased across a jump.
fn s10_neff() -> f32 {
    return mix(s10_qn(V0().w).x, s10_qn(V1().w).x, smoothstep(0.0, 1.0, s10_jump()));
}

fn map_10(p: vec3<f32>) -> vec2<f32> {
    // the proton: a speck of light at the centre
    return U2(sd_sphere(p, 0.012), 8.0);
}

fn look_10() -> Look {
    let n = s10_neff();
    let d = 0.5 + 0.52 * n * n;
    let a = T * 0.12 + 0.6;
    let e = 0.32 + 0.22 * sin(T * 0.11);
    let eye = d * vec3<f32>(sin(a) * cos(e), sin(e), cos(a) * cos(e));
    var l = look_default(eye, vec3<f32>(0.0));
    l.top = vec3<f32>(0.008, 0.01, 0.02);
    l.bottom = vec3<f32>(0.0, 0.0, 0.002);
    l.key_col = vec3<f32>(0.0);
    return l;
}

// A wavelength in nm to a colour.
fn s10_spectrum(nm: f32) -> vec3<f32> {
    let r = exp(-pow((nm - 615.0) / 55.0, 2.0)) + 0.4 * exp(-pow((nm - 405.0) / 28.0, 2.0));
    let g = exp(-pow((nm - 535.0) / 48.0, 2.0));
    let b = exp(-pow((nm - 450.0) / 38.0, 2.0));
    return vec3<f32>(r, g, b);
}

fn vol_10(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var col = vec3<f32>(0.0);
    let s0 = s10_qn(V0().w);
    let s1 = s10_qn(V1().w);
    let a = s10_jump();
    let w0 = sqrt(1.0 - a);
    let w1 = sqrt(a);
    let wt0 = TAU * V0().z / S10_SLOW;
    // the beat at the photon's note, slowed to at most ~2.5 Hz for the eye
    let wt1 = wt0 + TAU * V1().z * min(1.0 / S10_SLOW, 2.5 / max(V1().x, 1.0));
    let nmax = max(s0.x, select(s0.x, s1.x, a > 0.001));
    let rb = S10_SC * (3.2 * nmax * nmax + 3.0);
    let b = dot(ro, rd);
    let h = b * b - dot(ro, ro) + rb * rb;
    if (h > 0.0) {
        let t0 = max(-b - sqrt(h), 0.0);
        let t1 = min(-b + sqrt(h), tmax + 1.0);
        let steps = 56;
        let dt = (t1 - t0) / f32(steps);
        var t = t0 + dt * hash(vec3<f32>(rd * 557.0 + vec3<f32>(T)));
        for (var i = 0; i < steps; i++) {
            let q = (ro + rd * t) / S10_SC;
            let r = length(q);
            let phi = atan2(q.z, q.x);
            let A0 = s10_amp(q, r, s0) * w0;
            var re = A0 * cos(s0.z * phi - wt0);
            var im = A0 * sin(s0.z * phi - wt0);
            if (a > 0.001) {
                let A1 = s10_amp(q, r, s1) * w1;
                re += A1 * cos(s1.z * phi - wt1);
                im += A1 * sin(s1.z * phi - wt1);
            }
            let dens = re * re + im * im;
            // the phase: amber one way, blue the other
            let k = 0.5 + 0.5 * re * inverseSqrt(dens + 1e-12);
            let hue = mix(vec3<f32>(0.25, 0.55, 1.4), vec3<f32>(1.4, 0.6, 0.22), k);
            // a little contrast, so the lobes and nodes read through the haze
            col += hue * pow(dens * 3.0, 1.35) * 0.9 * dt / S10_SC;
            t += dt;
        }
    }
    // the proton's glow
    let tc = max(dot(-ro, rd), 0.0);
    let dc = length(ro + rd * tc);
    col += vec3<f32>(1.6, 0.8, 0.4) * 0.00015 / (dc * dc + 0.00004);
    // the photon: only between shells of different energy
    if (a > 0.002 && a < 0.998 && s0.x != s1.x) {
        let dm = s1.z - s0.z;
        let ang = hash(vec3<f32>(V0().w, V1().w, 7.0)) * TAU;
        var dir = vec3<f32>(cos(ang), 0.0, sin(ang));
        if (dm != 0.0) { dir = vec3<f32>(0.0, sign(dm), 0.0); }
        let emit = s1.x < s0.x;
        // sized to the view: it crosses the frame while the jump lasts
        let view = 0.5 + 0.52 * nmax * nmax;
        let start = S10_SC * 3.0 * nmax * nmax;
        let rc = start + 1.3 * view * select(1.0 - a, a, emit);
        // its colour from its note: wavelength ~ 1 / frequency, the score
        // tuned so H-alpha (656 nm) sounds as A3 (220 Hz)
        let nm = clamp(656.0 * 220.0 / max(V1().x, 1.0), 380.0, 720.0);
        let lam = 0.035 * view * nm / 550.0;
        // the ray's closest approach to the photon's line
        let bb = dot(rd, dir);
        let dd = dot(rd, ro);
        let ee = dot(dir, ro);
        let den = max(1.0 - bb * bb, 1e-4);
        let s = (ee - bb * dd) / den;
        let tt = dot(dir * s - ro, rd);
        if (tt > 0.0 && tt < tmax) {
            let dist = length(ro + rd * tt - dir * s);
            let env = exp(-pow((s - rc) / (0.12 * view), 2.0)) * smoothstep(start * 0.6, start, s);
            let crest = cos(TAU * (s - rc) / lam);
            let shine = env * (0.25 + 0.75 * crest * crest);
            let w = 0.005 * view;
            let core = exp(-dist * dist / (w * w)) * 1.8 + exp(-dist * dist / (w * w * 40.0)) * 0.25;
            col += s10_spectrum(nm) * 3.0 * shine * core / sqrt(den);
        }
    }
    return vec4<f32>(col, 0.0);
}
