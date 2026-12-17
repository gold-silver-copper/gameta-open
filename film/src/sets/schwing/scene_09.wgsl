// Scene 09 (laser): Maiman's ruby laser, 1960, opened up on an optical
// bench. A ruby rod inside a helical flash lamp, between two mirrors: the
// back one fully silvered, the output one partly. Between them the light
// stands as V0.param half-waves: intensity ~ sin^2(N pi x / L), growing
// with V0.amp; through the output mirror a thin bright beam leaves and
// lands on a white card.

const S09_L: f32 = 4.6;      // mirror to mirror
const S09_X0: f32 = -2.3;    // the back mirror's face
const S09_CARD: f32 = 6.2;   // where the beam lands

fn s09_n() -> f32 { return max(round(V0().w), 1.0); }
fn s09_amp() -> f32 { return clamp(V0().y, 0.0, 1.0); }
// The flash lamp: a flash on every beat, pumping the ruby.
fn s09_pump() -> f32 {
    let f = 0.8 + 0.2 * hash(vec3<f32>(floor(T * 30.0), 3.0, 1.0));
    return exp(-fract(B) * 5.0) * f;
}

// A helix of tube radius r round the x axis: radius R, pitch k, over |x| < h.
fn s09_helix(p: vec3<f32>, R: f32, k: f32, r: f32, h: f32) -> f32 {
    let a = atan2(p.z, p.y);
    let x = p.x - k * a / TAU;
    let xx = x - k * round(x / k);
    let d = length(vec2<f32>(length(p.yz) - R, xx)) - r;
    return max(d * 0.8, abs(p.x) - h);
}

fn s09_mount(q: vec3<f32>, out: f32) -> vec2<f32> {
    // q: relative to the mirror's face centre, x pointing out of the cavity
    var r = U2(max(sd_box(q - vec3<f32>(0.1, 0.0, 0.0), vec3<f32>(0.05, 0.45, 0.45)), 0.3 - length(q.yz)), 2.0);
    // the mirror itself
    r = un(r, U2(sd_cyl(vec3<f32>(q.y, q.x - 0.03, q.z), 0.31, 0.03), select(7.0, 0.0, out > 0.5)));
    // three brass adjusting screws
    let s = vec3<f32>(q.x - 0.2, abs(q.y) - 0.33, q.z - 0.33);
    r = un(r, U2(sd_capsule(s, vec3<f32>(-0.05, 0.0, 0.0), vec3<f32>(0.12, 0.0, 0.0), 0.025), 1.0));
    r = un(r, U2(sd_cyl(vec3<f32>(q.y, q.x - 0.27, q.z - 0.33) - vec3<f32>(0.33, 0.0, 0.0), 0.05, 0.02), 1.0));
    // the post down to the rail
    r = un(r, U2(sd_cyl(q - vec3<f32>(0.1, -0.5, 0.0), 0.05, 0.12), 0.0));
    r = un(r, U2(sd_box(q - vec3<f32>(0.1, -0.64, 0.0), vec3<f32>(0.14, 0.04, 0.2)), 6.0));
    return r;
}

fn map_09(p: vec3<f32>) -> vec2<f32> {
    // the floor and the bench rail
    var r = U2(p.y + 0.95, 2.0);
    r = un(r, U2(sd_rbox(p - vec3<f32>(0.0, -0.78, 0.0), vec3<f32>(3.0, 0.1, 0.24), 0.02), 6.0));
    let bound = sd_box(p - vec3<f32>(0.0, -0.1, 0.0), vec3<f32>(2.8, 0.65, 0.55));
    if (bound < 0.3) {
        r = un(r, s09_mount(vec3<f32>(-(p.x - S09_X0), p.y, p.z), 0.0));
        r = un(r, s09_mount(vec3<f32>(p.x - (S09_X0 + S09_L), p.y, p.z), 1.0));
        // the flash lamp: a quartz helix round the rod, lit while pumping
        let lit = select(4.0, 14.0, s09_pump() > 0.45);
        r = un(r, U2(s09_helix(p, 0.3, 0.17, 0.032, 1.05), lit));
        // its electrodes down to the rail
        let ax = vec3<f32>(abs(p.x) - 1.12, p.y, p.z);
        r = un(r, U2(sd_capsule(ax, vec3<f32>(0.0, -0.3, 0.0), vec3<f32>(0.0, -0.7, 0.0), 0.03), 0.0));
        // the rod's clamps, black rings at its ends
        let cl = vec3<f32>(p.y, abs(p.x) - 1.3, p.z);
        r = un(r, U2(max(sd_cyl(cl, 0.2, 0.05), 0.135 - length(p.yz)), 2.0));
        r = un(r, U2(sd_box(vec3<f32>(abs(p.x) - 1.3, p.y + 0.48, p.z), vec3<f32>(0.04, 0.3, 0.06)), 2.0));
    }
    // the card the beam lands on
    let cq = p - vec3<f32>(S09_CARD + 0.03, -0.2, 0.0);
    r = un(r, U2(sd_box(cq, vec3<f32>(0.02, 0.5, 0.5)), 4.0));
    r = un(r, U2(sd_box(cq - vec3<f32>(0.0, -0.62, 0.0), vec3<f32>(0.08, 0.13, 0.25)), 6.0));
    return r;
}

fn look_09() -> Look {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let eye = vec3<f32>(mix(-0.6, 2.4, k), mix(1.5, 0.9, k), mix(5.4, 4.6, k));
    var l = look_default(eye, vec3<f32>(mix(0.8, 1.5, k), -0.15, 0.0));
    l.top = vec3<f32>(0.02, 0.02, 0.03);
    l.bottom = vec3<f32>(0.004, 0.003, 0.004);
    l.key = normalize(vec3<f32>(-0.3, 1.0, 0.6));
    l.key_col = vec3<f32>(0.55, 0.55, 0.62);
    return l;
}

// The glow of a thin line from a along unit dir (length len) seen by the
// ray: a Gaussian tube of width w, integrated across.
fn s09_line(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, a: vec3<f32>, dir: vec3<f32>, len: f32, w: f32) -> f32 {
    let w0 = ro - a;
    let b = dot(rd, dir);
    let d = dot(rd, w0);
    let e = dot(dir, w0);
    let den = max(1.0 - b * b, 1e-4);
    let s = clamp((e - b * d) / den, 0.0, len);
    let t = max(dot(a + dir * s - ro, rd), 0.0);
    if (t > tmax + 0.02) { return 0.0; }
    let dist = length(ro + rd * t - a - dir * s);
    return exp(-dist * dist / (w * w)) * w / sqrt(den);
}

fn vol_09(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var col = vec3<f32>(0.0);
    let amp = s09_amp();
    let n = s09_n();
    let pump = s09_pump();
    // the cavity: a box round the axis between the mirrors
    let bmin = vec3<f32>(S09_X0, -0.36, -0.36);
    let bmax = vec3<f32>(S09_X0 + S09_L, 0.36, 0.36);
    let inv = 1.0 / rd;
    let ta = (bmin - ro) * inv;
    let tb = (bmax - ro) * inv;
    let tn = min(ta, tb);
    let tf = max(ta, tb);
    let t0 = max(max(max(tn.x, tn.y), tn.z), 0.0);
    let t1 = min(min(min(tf.x, tf.y), tf.z), tmax);
    if (t1 > t0) {
        let steps = 40;
        let dt = (t1 - t0) / f32(steps);
        var t = t0 + dt * hash(vec3<f32>(rd * 913.0 + vec3<f32>(T)));
        for (var i = 0; i < steps; i++) {
            let p = ro + rd * t;
            let rr = dot(p.yz, p.yz);
            let s = sin(n * PI * (p.x - S09_X0) / S09_L);
            let inten = s * s;
            // the standing wave: a beam 0.07 wide, its antinodes bright
            col += vec3<f32>(2.2, 0.12, 0.05) * amp * inten * exp(-rr / 0.005) * 9.0 * dt;
            col += vec3<f32>(0.9, 0.05, 0.03) * amp * inten * exp(-rr / 0.05) * 0.6 * dt;
            // the ruby: a pink glass rod, fluorescing as it is pumped,
            // its skin catching the light
            if (abs(p.x) < 1.3) {
                let rho = sqrt(rr);
                let skin = exp(-pow((rho - 0.12) / 0.012, 2.0));
                let body = select(0.0, 1.0, rho < 0.12);
                col += vec3<f32>(1.0, 0.12, 0.22) * (body * (0.25 + 1.2 * pump * (0.3 + amp)) + skin * 3.0) * dt;
            }
            // the lamp's light in the air round the helix
            let lr = abs(sqrt(rr) - 0.3);
            col += vec3<f32>(0.6, 0.7, 1.0) * pump * exp(-lr * 9.0) * step(abs(p.x), 1.1) * 0.25 * dt;
            t += dt;
        }
    }
    // the beam out of the partly silvered mirror to the card
    let out = vec3<f32>(S09_X0 + S09_L + 0.08, 0.0, 0.0);
    let lx = vec3<f32>(1.0, 0.0, 0.0);
    let lenb = S09_CARD - out.x;
    col += vec3<f32>(3.0, 0.5, 0.3) * amp * s09_line(ro, rd, tmax, out, lx, lenb, 0.012) * 40.0;
    col += vec3<f32>(1.2, 0.05, 0.02) * amp * s09_line(ro, rd, tmax, out, lx, lenb, 0.06) * 4.0;
    // its spot on the card
    let c = vec3<f32>(S09_CARD, 0.0, 0.0);
    let tc = dot(c - ro, rd);
    if (tc > 0.0 && tc < tmax + 0.1) {
        let d = length(ro + rd * tc - c);
        col += vec3<f32>(2.5, 0.3, 0.15) * amp * (0.004 / (d * d + 0.002) + exp(-d * d / 0.003) * 3.0);
    }
    return vec4<f32>(col, 0.0);
}
