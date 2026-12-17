// Scene 00: titel. A gear train drawn on a blueprint, each wheel swept in
// like a compass stroke on the beat, its pitch circle first; then the
// drawing turns into gleaming metal as the camera pushes in. The lower
// left stays clear for the caption.

const S00_M: f32 = 0.1;
var<private> s00_g: array<vec4<f32>, 6>; // centre x, y, angle, teeth
var<private> s00_draw: array<f32, 6>;    // how much of each wheel is drawn
var<private> s00_bp: f32;

fn s00_mesh(a0: f32, n0: f32, n: f32, dir: f32) -> f32 {
    return -a0 * n0 / n - dir * (1.0 + n0 / n) + PI / n + PI;
}

fn s00_setup() {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    s00_bp = 1.0 - smoothstep(0.42, 0.68, k);
    var n = array<f32, 6>(36.0, 18.0, 28.0, 12.0, 24.0, 16.0);
    var dir = array<f32, 6>(0.0, 0.25, 1.35, 2.5, 1.0, -0.35);
    var c = vec2<f32>(0.0);
    // the train starts turning as the drawing comes alive
    let spin = smoothstep(0.3, 0.75, k);
    var a = (B * 0.6 * spin) * TAU / 36.0;
    for (var i = 0; i < 6; i++) {
        if (i > 0) {
            c += vec2<f32>(cos(dir[i]), sin(dir[i])) * (n[i - 1] + n[i]) * S00_M * 0.5;
            a = s00_mesh(a, n[i - 1], n[i], dir[i]);
        }
        s00_g[i] = vec4<f32>(c, a, n[i]);
        // a wheel begins every beat and a quarter, each drawn in a beat and a half
        s00_draw[i] = clamp((B - 1.0 - 1.25 * f32(i)) / 1.5, 0.0, 1.0);
    }
}

fn map_00(p: vec3<f32>) -> vec2<f32> {
    var res = U2(1e5, 0.0);
    // the back plate arrives with the metal
    let plate_z = -0.25 - 6.0 * s00_bp;
    if (s00_bp < 0.98) {
        res = un(res, U2(sd_rbox(p - vec3<f32>(1.6, 1.4, plate_z - 0.1), vec3<f32>(14.0, 10.0, 0.1), 0.03), 2.0));
    }
    for (var i = 0; i < 6; i++) {
        let g0 = s00_g[i];
        let r = g0.w * S00_M * 0.5;
        let q = p - vec3<f32>(g0.x, g0.y, 0.0);
        let bound = max(length(q.xy) - r - S00_M * 1.2, abs(q.z) - 0.3);
        if (bound > res.x) { continue; }
        let f = s00_draw[i];
        if (f <= 0.0) { continue; }
        var g = sd_gear(q.xzy, g0.w, r, 0.12, g0.z);
        var hub = sd_cyl(q.xzy, r * 0.12 + 0.02, 0.18) - 0.01;
        // the compass stroke: only the swept wedge exists yet
        if (f < 1.0) {
            let ang = atan2(q.y, q.x) + PI; // 0..TAU from -x
            let lim = f * TAU;
            let rho = length(q.xy);
            let outside = min(ang - lim, TAU - ang);
            let w = select(-rho * min(ang, lim - ang), rho * outside, ang > lim);
            g = max(g, w * 0.5);
            hub = max(hub, w * 0.5);
        }
        res = un(res, U2(g, select(1.0, 0.0, (i & 1) == 1)));
        res = un(res, U2(hub, 7.0));
        // the pitch circle, drawn just ahead of the wheel, gone with the blueprint
        if (s00_bp > 0.01) {
            let pc = sd_torus(q.xzy, r, 0.012 * s00_bp);
            res = un(res, U2(pc, 10.0));
        }
    }
    return res;
}

fn look_00() -> Look {
    s00_setup();
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let push = smoothstep(0.25, 1.0, k);
    let centre = vec3<f32>(1.2, 1.3, 0.0);
    // the cluster sits upper right: look below and left of it
    let at = centre + mix(vec3<f32>(-1.9, -1.1, 0.0), vec3<f32>(-0.9, -0.5, 0.0), push);
    let eye = at + mix(vec3<f32>(0.0, 0.0, 11.0), vec3<f32>(2.4, 1.6, 5.2), push);
    var l = look_default(eye, at);
    l.fov = 0.75;
    l.blueprint = s00_bp;
    l.top = vec3<f32>(0.09, 0.09, 0.1);
    l.bottom = vec3<f32>(0.01, 0.01, 0.012);
    l.key = normalize(vec3<f32>(-0.4, 0.6, 0.7));
    l.key_col = vec3<f32>(1.0, 0.95, 0.88) * 1.5;
    return l;
}
