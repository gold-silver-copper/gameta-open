// Isoelectric focusing: a gel strip GL_LEN long (the model's 10 cm) on a
// tray, coloured by its pH from the acid end (left, pH 2) to the basic end
// (right, pH 12) in a universal indicator's colours; an electrode across each
// end, lit when the field is on (D(1)); the D(0) molecules at their places
// along it, D(16 + i) (the share of the length), each set across the strip by
// its own fixed lot.

const GL_LEN: f32 = 4.4;
const GL_W: f32 = 0.5;
const GL_AT: i32 = 16;

// A universal indicator's colour at a pH from 2 to 12.
fn gl_ph(ph: f32) -> vec3<f32> {
    let t = clamp((ph - 2.0) / 10.0, 0.0, 1.0);
    let a = vec3<f32>(0.85, 0.15, 0.12);
    let b = vec3<f32>(0.95, 0.75, 0.1);
    let c = vec3<f32>(0.2, 0.7, 0.25);
    let d = vec3<f32>(0.15, 0.35, 0.85);
    let e = vec3<f32>(0.45, 0.15, 0.6);
    if (t < 0.25) { return mix(a, b, t / 0.25); }
    if (t < 0.5) { return mix(b, c, (t - 0.25) / 0.25); }
    if (t < 0.75) { return mix(c, d, (t - 0.5) / 0.25); }
    return mix(d, e, (t - 0.75) / 0.25);
}

fn map_gel(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.12, 0.0);
    // The tray, the strip on it, an electrode across each end.
    o = un(o, U2(sd_rbox(p - vec3<f32>(0.0, -0.08, 0.0), vec3<f32>(GL_LEN * 0.5 + 0.45, 0.04, GL_W + 0.2), 0.02), 13.0));
    o = un(o, U2(sd_rbox(p - vec3<f32>(0.0, -0.02, 0.0), vec3<f32>(GL_LEN * 0.5, 0.025, GL_W * 0.5), 0.01), 14.0));
    for (var k = 0; k < 2; k++) {
        let x = select(-1.0, 1.0, k == 1) * (GL_LEN * 0.5 + 0.18);
        o = un(o, U2(sd_capsule(p, vec3<f32>(x, 0.0, -GL_W), vec3<f32>(x, 0.0, GL_W), 0.04), select(13.0, 8.0, D(1) > 0.5)));
    }
    return o;
}

fn vol_gel(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let n = i32(D(0));
    var tb = tmax;
    var hit = vec3<f32>(0.0);
    let reach = ball(ro, rd, vec3<f32>(0.0), GL_LEN * 0.5 + 0.2);
    if (reach.y < max(reach.x, 0.0)) { return vec4<f32>(0.0); }
    for (var i = 0; i < n; i++) {
        let z = (hash(vec3<f32>(f32(i), 3.0, 1.0)) - 0.5) * (GL_W - 0.08);
        let c = vec3<f32>((D(GL_AT + i) - 0.5) * GL_LEN, 0.035, z);
        let s = ball(ro, rd, c, 0.022);
        if (s.y >= s.x && s.x > 0.0 && s.x < tb) {
            tb = s.x;
            hit = normalize(ro + rd * s.x - c);
        }
    }
    if (tb >= tmax) { return vec4<f32>(0.0); }
    let lit = 0.4 + 0.6 * max(dot(hit, normalize(KEY)), 0.0);
    return vec4<f32>(vec3<f32>(1.0, 0.97, 0.9) * lit * 1.2, 1.0);
}

fn paint_gel(p: vec3<f32>) -> vec3<f32> {
    let ph = 2.0 + 10.0 * clamp(p.x / GL_LEN + 0.5, 0.0, 1.0);
    return lin(gl_ph(ph)) * 0.55;
}
