// Scene 00: titel. A stepped-drum calculator drawn as a blueprint, line by
// line from left to right, then turning to metal. Also the shared helpers
// of RECHENMASCHINE: seven-segment digits, digit wheels and the beat tick.

// A beat count that snaps: each beat it jumps a step in the first `w` of
// the beat and holds.
fn r00_tick(b: f32, w: f32) -> f32 {
    return floor(b) + smoothstep(0.0, w, fract(b));
}

fn r00_segh(q: vec2<f32>) -> f32 { return length(max(abs(q) - vec2<f32>(0.16, 0.0), vec2<f32>(0.0))) - 0.055; }
fn r00_segv(q: vec2<f32>) -> f32 { return length(max(abs(q) - vec2<f32>(0.0, 0.15), vec2<f32>(0.0))) - 0.055; }

// The lit segments of digit d, in a cell of height 1 (x in -0.3..0.3,
// y in -0.5..0.5): negative inside a segment.
fn r00_seg7(q: vec2<f32>, d: i32) -> f32 {
    var masks = array<i32, 10>(63, 6, 91, 79, 102, 109, 125, 7, 127, 111);
    let m = masks[clamp(d, 0, 9)];
    var r = 1.0;
    if ((m & 1) != 0) { r = min(r, r00_segh(q - vec2<f32>(0.0, 0.4))); }
    if ((m & 2) != 0) { r = min(r, r00_segv(q - vec2<f32>(0.2, 0.2))); }
    if ((m & 4) != 0) { r = min(r, r00_segv(q - vec2<f32>(0.2, -0.2))); }
    if ((m & 8) != 0) { r = min(r, r00_segh(q - vec2<f32>(0.0, -0.4))); }
    if ((m & 16) != 0) { r = min(r, r00_segv(q - vec2<f32>(-0.2, -0.2))); }
    if ((m & 32) != 0) { r = min(r, r00_segv(q - vec2<f32>(-0.2, 0.2))); }
    if ((m & 64) != 0) { r = min(r, r00_segh(q)); }
    return r;
}

// A digit wheel on the x axis, radius R, half width h, its ten digits round
// the rim; `count` (fractional: rolling) is the digit facing +z. Seen from
// +z the digits read upright and roll upwards as the count grows.
fn r00_wheel(q: vec3<f32>, R: f32, h: f32, count: f32, body: f32, ink: f32) -> vec2<f32> {
    let d = sd_cyl(vec3<f32>(q.y, q.x, q.z), R, h) - 0.008;
    var m = body;
    if (d < 0.01 && abs(q.x) < h * 0.85) {
        let sw = TAU / 10.0;
        let phi = atan2(q.z, q.y) - PI * 0.5 + count * sw;
        let k = round(phi / sw);
        let v = (phi - k * sw) * R;
        let digit = ((i32(k) % 10) + 10) % 10;
        let c = vec2<f32>(q.x, -v) / (sw * R * 0.78);
        if (r00_seg7(c, digit) < 0.0) { m = ink; }
    }
    return U2(d, m);
}

fn map_00(p: vec3<f32>) -> vec2<f32> {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    // the pen: everything left of it is drawn
    let pen = mix(-2.7, 2.8, smoothstep(0.02, 0.5, k));
    var res = U2(p.y + 0.62, 2.0);
    let bb = sd_box(p - vec3<f32>(0.0, 0.2, 0.0), vec3<f32>(3.0, 1.0, 1.2));
    if (bb > 0.1) { return un(res, U2(bb, 2.0)); }
    let spin = r00_tick(B * 0.5, 0.6) * TAU * 0.5;
    // the bed
    var d = U2(sd_rbox(p - vec3<f32>(0.0, -0.5, 0.0), vec3<f32>(2.3, 0.12, 0.95), 0.03), 6.0);
    // five stepped drums, axes along z
    let xi = clamp(round(p.x / 0.85), -2.0, 2.0);
    let q = p - vec3<f32>(xi * 0.85, -0.02, 0.0);
    let qd = vec3<f32>(q.z, q.y, q.x) / 0.7;
    d = un(d, U2(r01_drum(qd, spin + xi) * 0.7, 1.0));
    // their bearings and the long shaft behind
    d = un(d, U2(sd_rbox(vec3<f32>(q.x, q.y + 0.2, abs(q.z) - 0.42), vec3<f32>(0.1, 0.22, 0.04), 0.02), 6.0));
    d = un(d, U2(sd_cyl(vec3<f32>(q.z, q.x, q.y), 0.04, 0.48), 7.0));
    // the top plate and the digit wheels in their windows
    let top = sd_rbox(p - vec3<f32>(0.0, 0.42, -0.2), vec3<f32>(2.3, 0.03, 0.55), 0.01);
    d = un(d, U2(top, 1.0));
    let wq = vec3<f32>(q.x, p.y - 0.72, p.z - 0.62);
    let val = floor(hash(vec3<f32>(xi, 1.0, 2.0)) * 10.0) + r00_tick(B * 0.25 + xi * 0.13, 0.3);
    d = un(d, r00_wheel(wq, 0.36, 0.2, val, 2.0, 4.0));
    d = un(d, U2(sd_cyl(vec3<f32>(wq.y, wq.x, wq.z), 0.035, 0.42), 7.0));
    // the crank on the right
    let cq = p - vec3<f32>(2.45, -0.02, 0.0);
    let cr = rot2(spin) * cq.xy;
    let crank = min(sd_box(vec3<f32>(cr.x, cr.y - 0.2, cq.z - 0.0), vec3<f32>(0.03, 0.22, 0.025)), sd_cyl(vec3<f32>(cr.x, cq.z - 0.12, cr.y - 0.4), 0.04, 0.12));
    d = un(d, U2(crank, 7.0));
    d.x = max(d.x, p.x - pen);
    return un(res, d);
}

fn look_00() -> Look {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = 0.35 - 0.5 * k;
    var l = r00_look(vec3<f32>(4.6 * sin(a), 2.2 - 0.6 * k, 4.6 * cos(a)), vec3<f32>(0.0, -0.05, 0.0));
    l.fov = 0.8;
    l.blueprint = 1.0 - smoothstep(0.55, 0.75, k);
    return l;
}

// The RECHENMASCHINE studio: a dark warm backdrop, a warm key.
fn r00_look(eye: vec3<f32>, at: vec3<f32>) -> Look {
    var l = look_default(eye, at);
    l.top = vec3<f32>(0.07, 0.065, 0.06);
    l.bottom = vec3<f32>(0.008, 0.008, 0.01);
    l.key_col = vec3<f32>(1.0, 0.93, 0.82) * 1.15;
    return l;
}
