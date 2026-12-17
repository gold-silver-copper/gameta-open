// Scene 08 (antenne): Hertz, Karlsruhe 1887. An induction coil drives a
// dipole: two brass rods with big spheres at their ends and a spark gap in
// the middle that fires once per cycle of V0. The dipole (along x) rings
// at V1's note and radiates: E ~ sin(theta)/r * sin(k r - w t), the field
// shells leaving in sin^2(theta) lobes at V1's wavelength (its phase
// slowed for the eye), each spark's burst travelling out with them.
// Across the room a receiver loop sparks when the burst arrives.

const S08_DIP: vec3<f32> = vec3<f32>(0.0, 1.15, 0.0);
const S08_RX: vec3<f32> = vec3<f32>(0.0, 1.15, -4.6);
// The wave's speed (world units a second) and the slowing of V1 for the eye.
const S08_C: f32 = 2.4;
const S08_SLOW: f32 = 200.0;

// The spark: a flash at each cycle of V0, dying fast.
fn s08_flash() -> f32 {
    let v = V0();
    return v.y * exp(-fract(v.z) * 9.0);
}
fn s08_lambda() -> f32 { return S08_C / max(V1().x / S08_SLOW, 0.4); }
// The field at distance r from the dipole (on its equator): the carrier at
// V1's wavelength times the burst of the spark that fired r/c ago.
fn s08_field(r: f32) -> f32 {
    let v0 = V0();
    let car = sin(TAU * (V1().z / S08_SLOW - r / s08_lambda()));
    let age = fract(v0.z - v0.x * r / S08_C);
    return car * (0.3 + 0.7 * exp(-age * 3.0));
}
// The receiver's spark: the field across its gap near a crest.
fn s08_rx() -> f32 {
    let e = s08_field(length(S08_RX - S08_DIP));
    return smoothstep(0.55, 0.95, e * e) * 1.6;
}

fn s08_coil(p: vec3<f32>) -> vec2<f32> {
    let q = p - vec3<f32>(0.0, 0.0, 1.1);
    let bound = sd_box(q - vec3<f32>(0.0, 0.45, 0.0), vec3<f32>(0.95, 0.5, 0.45));
    if (bound > 0.3) { return U2(bound, 2.0); }
    // the base, a varnished board
    var r = U2(sd_rbox(q - vec3<f32>(0.0, 0.08, 0.0), vec3<f32>(0.85, 0.08, 0.36), 0.02), 12.0);
    // the winding: copper, ribbed by its turns, lying along x
    let c = q - vec3<f32>(0.0, 0.45, 0.0);
    let ridge = 0.006 * abs(sin(c.x * 110.0));
    let wind = max(length(c.yz) - 0.21 - ridge, abs(c.x) - 0.56);
    r = un(r, U2(wind * 0.9, 5.0));
    // the end cheeks and the feet
    let cheek = max(length(c.yz) - 0.29, abs(abs(c.x) - 0.6) - 0.035);
    r = un(r, U2(cheek, 2.0));
    let foot = sd_box(vec3<f32>(abs(c.x) - 0.6, c.y + 0.22, c.z), vec3<f32>(0.035, 0.1, 0.2));
    r = un(r, U2(foot, 2.0));
    // the terminals
    let post = sd_cyl(vec3<f32>(abs(c.x) - 0.6, c.y - 0.36, c.z), 0.03, 0.07);
    r = un(r, U2(post, 1.0));
    return r;
}

fn s08_dipole(p: vec3<f32>) -> vec2<f32> {
    let q = p - S08_DIP;
    let ax = abs(q.x);
    let bound = sd_box(vec3<f32>(q.x, q.y + 0.55, q.z), vec3<f32>(1.75, 0.85, 0.3));
    if (bound > 0.3) { return U2(bound, 2.0); }
    var r = U2(sd_capsule(vec3<f32>(ax, q.y, q.z), vec3<f32>(0.07, 0.0, 0.0), vec3<f32>(1.35, 0.0, 0.0), 0.022), 1.0);
    r = un(r, U2(sd_sphere(vec3<f32>(ax - 1.47, q.y, q.z), 0.2), 1.0));
    r = un(r, U2(sd_sphere(vec3<f32>(ax - 0.075, q.y, q.z), 0.04), 1.0));
    // white porcelain stands
    r = un(r, U2(sd_cyl(vec3<f32>(ax - 0.85, q.y + 0.58, q.z), 0.035, 0.57), 4.0));
    r = un(r, U2(sd_cyl(vec3<f32>(ax - 0.85, q.y + 1.13, q.z), 0.12, 0.02), 2.0));
    // the spark across the gap, a jagged thread while it burns
    if (s08_flash() > 0.2) {
        let j = (hash(vec3<f32>(floor(V0().z), 1.0, 2.0)) - 0.5) * 0.012;
        let s = sd_capsule(q, vec3<f32>(-0.04, j, 0.0), vec3<f32>(0.04, -j, 0.0), 0.006);
        r = un(r, U2(s, 9.0));
    }
    return r;
}

fn s08_receiver(p: vec3<f32>) -> vec2<f32> {
    let q = p - S08_RX;
    let bound = sd_box(vec3<f32>(q.x, q.y + 0.55, q.z), vec3<f32>(0.7, 1.25, 0.25));
    if (bound > 0.3) { return U2(bound, 2.0); }
    // a copper ring in the xy plane, facing the dipole, cut at the top
    var ring = sd_torus(vec3<f32>(q.x, q.z, q.y), 0.55, 0.016);
    ring = max(ring, -sd_box(q - vec3<f32>(0.0, 0.55, 0.0), vec3<f32>(0.035, 0.06, 0.06)));
    var r = U2(ring, 5.0);
    r = un(r, U2(sd_sphere(vec3<f32>(abs(q.x) - 0.04, q.y - 0.55, q.z), 0.022), 1.0));
    r = un(r, U2(sd_cyl(q + vec3<f32>(0.0, 0.85, 0.0), 0.03, 0.27), 4.0));
    r = un(r, U2(sd_cyl(q + vec3<f32>(0.0, 1.13, 0.0), 0.14, 0.02), 2.0));
    if (s08_rx() > 0.3) {
        r = un(r, U2(sd_capsule(q, vec3<f32>(-0.02, 0.55, 0.0), vec3<f32>(0.02, 0.55, 0.0), 0.005), 9.0));
    }
    return r;
}

fn s08_wire(p: vec3<f32>) -> f32 {
    // from the coil's terminals up to the inner rods
    let a = vec3<f32>(abs(p.x), p.y, p.z);
    let bound = sd_box(a - vec3<f32>(0.4, 0.95, 0.55), vec3<f32>(0.3, 0.3, 0.65));
    if (bound > 0.2) { return bound; }
    let w1 = sd_capsule(a, vec3<f32>(0.6, 0.93, 1.1), vec3<f32>(0.6, 1.1, 0.6), 0.01);
    let w2 = sd_capsule(a, vec3<f32>(0.6, 1.1, 0.6), vec3<f32>(0.3, 1.15, 0.0), 0.01);
    return min(w1, w2);
}

fn map_08(p: vec3<f32>) -> vec2<f32> {
    var r = U2(p.y, 2.0);
    r = un(r, s08_coil(p));
    r = un(r, s08_dipole(p));
    r = un(r, s08_receiver(p));
    r = un(r, U2(s08_wire(p), 5.0));
    return r;
}

fn look_08() -> Look {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(0.62, 0.25, k);
    let eye = vec3<f32>(6.6 * sin(a), mix(4.6, 3.6, k), 6.6 * cos(a) - 0.4);
    var l = look_default(eye, vec3<f32>(0.0, 0.7, -1.9));
    l.top = vec3<f32>(0.015, 0.02, 0.035);
    l.bottom = vec3<f32>(0.003, 0.004, 0.006);
    l.key = normalize(vec3<f32>(-0.5, 0.9, 0.5));
    l.key_col = vec3<f32>(0.5, 0.46, 0.4);
    return l;
}

// The ray's entry and exit of a sphere (c, r), or (1, 0) when it misses.
fn s08_ball(ro: vec3<f32>, rd: vec3<f32>, c: vec3<f32>, r: f32) -> vec2<f32> {
    let oc = ro - c;
    let b = dot(oc, rd);
    let h = b * b - dot(oc, oc) + r * r;
    if (h < 0.0) { return vec2<f32>(1.0, 0.0); }
    let s = sqrt(h);
    return vec2<f32>(-b - s, -b + s);
}

// A point's glow seen along the ray: 1 / (distance^2 + e), integrated.
fn s08_spot(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, c: vec3<f32>, e: f32) -> f32 {
    let t = dot(c - ro, rd);
    if (t < 0.0 || t > tmax + 0.05) { return 0.0; }
    let d = length(ro + rd * t - c);
    return 1.0 / (d * d + e);
}

// Hertz's own figure: the electric field lines in a plane through the
// dipole's axis are the level curves of
//   Q = sin^2(theta) * (cos(k r - w t) - sin(k r - w t) / (k r)),
// closed loops that pinch off the dipole and travel out at c.
fn s08_q(x: vec2<f32>) -> f32 {
    let r = max(length(x), 0.05);
    let ct = x.x / r;
    let kr = TAU * r / s08_lambda();
    let ph = kr - TAU * V1().z / S08_SLOW;
    return (1.0 - ct * ct) * (cos(ph) - sin(ph) / kr);
}

fn vol_08(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var col = vec3<f32>(0.0);
    // each spark's damped ring (V1.amp dying after it) rides out in
    // s08_field's burst, r/c behind the spark
    let amp = 0.8;
    // the field lines, drawn in the horizontal plane through the dipole
    let tp = (S08_DIP.y - ro.y) / rd.y;
    if (tp > 0.0 && tp < tmax) {
        let x = (ro + rd * tp - S08_DIP).xz;
        let r = length(x);
        if (r < 7.0) {
            let e = 0.01;
            let q = s08_q(x);
            let g = vec2<f32>(s08_q(x + vec2<f32>(e, 0.0)) - q, s08_q(x + vec2<f32>(0.0, e)) - q) / e;
            let lv = q * 2.2;
            let dist = abs(fract(lv + 0.5) - 0.5) / max(length(g) * 2.2, 1e-3);
            let px = tp * 1.6 / u.res.y;
            let w = px + 0.012;
            let line = (1.0 - smoothstep(0.0, w, dist)) * min(1.0, 0.02 / w);
            // each spark's burst rides out with the wave, r/c behind it
            let age = fract(V0().z - V0().x * r / S08_C);
            let burst = 0.35 + 0.65 * exp(-age * 3.0);
            let ax = x.y / max(r, 1e-3);
            let fade = smoothstep(0.12, 0.45, r) * (1.0 - smoothstep(5.0, 7.0, r)) * smoothstep(0.0, 0.25, abs(ax));
            let tint = select(vec3<f32>(1.0, 0.35, 1.3), vec3<f32>(0.3, 0.7, 1.6), q > 0.0);
            col += tint * line * fade * burst * amp * 1.3;
            // and a faint sheet of the intensity, sin^2(theta) lobes
            let ct = x.x / max(r, 1e-3);
            let s = s08_field(r);
            col += tint * (1.0 - ct * ct) * s * s * fade * amp * 0.05;
        }
    }
    // the same wave in space around it: faint crests in the lobes
    let span = s08_ball(ro, rd, S08_DIP, 6.5);
    let t0 = max(span.x, 0.0);
    let t1 = min(span.y, tmax);
    if (t1 > t0) {
        let n = 28;
        let dt = (t1 - t0) / f32(n);
        var t = t0 + dt * hash(vec3<f32>(rd * 731.0 + vec3<f32>(T)));
        for (var i = 0; i < n; i++) {
            let d = ro + rd * t - S08_DIP;
            let r = max(length(d), 1e-3);
            let ct = d.x / r;
            let e = s08_field(r);
            let crest = pow(abs(e), 8.0);
            let near = smoothstep(0.3, 1.0, r) * (1.0 - smoothstep(4.5, 6.5, r));
            col += vec3<f32>(0.25, 0.45, 1.0) * (crest * (1.0 - ct * ct) * near * amp * 0.12 / (0.5 + 0.3 * r)) * dt;
            t += dt;
        }
    }
    // the spark's own light, and the receiver's
    let f = s08_flash();
    col += vec3<f32>(0.5, 0.75, 1.6) * f * 0.0012 * s08_spot(ro, rd, tmax, S08_DIP, 0.0008);
    col += vec3<f32>(0.4, 0.55, 1.2) * f * 0.02 * s08_spot(ro, rd, tmax, S08_DIP, 0.05);
    let rx = s08_rx();
    let g = S08_RX + vec3<f32>(0.0, 0.55, 0.0);
    col += vec3<f32>(0.5, 0.75, 1.6) * rx * 0.0006 * s08_spot(ro, rd, tmax, g, 0.0006);
    col += vec3<f32>(0.4, 0.55, 1.2) * rx * 0.01 * s08_spot(ro, rd, tmax, g, 0.04);
    return vec4<f32>(col, 0.0);
}
