// Scene 01: zahnraeder. A train of twelve spur gears, steel and brass,
// on a black enamel plate, driven by a worm; each turns on the beat.

// The phase a gear of n teeth needs to mesh with one of n0 teeth turned
// by a0, its centre at angle `dir` (in the gear's xz plane) from the first.
fn s01_mesh(a0: f32, n0: f32, n: f32, dir: f32) -> f32 {
    return -a0 * n0 / n - dir * (1.0 + n0 / n) + PI / n + PI;
}

// Beats, eased: each beat the train jumps a step and settles.
fn s01_beat(b: f32) -> f32 {
    let f = clamp(fract(b) / 0.45, 0.0, 1.0);
    return floor(b) + 1.0 - (1.0 - f) * (1.0 - f) * (1.0 - f);
}

const S01_M: f32 = 0.08;
// The train, laid out once a pixel (in look_01): centre x, z, angle, teeth.
var<private> s01_g: array<vec4<f32>, 12>;

fn s01_layout() {
    var n = array<f32, 12>(30.0, 14.0, 24.0, 40.0, 12.0, 20.0, 32.0, 16.0, 28.0, 18.0, 36.0, 22.0);
    var dir = array<f32, 12>(0.0, 0.4, -0.45, 0.5, -0.3, 0.65, -0.5, 0.3, -0.6, 0.45, -0.25, 0.5);
    var c = vec2<f32>(0.0);
    var a = s01_beat(B) * TAU / 30.0;
    for (var i = 0; i < 12; i++) {
        if (i > 0) {
            c += vec2<f32>(cos(dir[i]), sin(dir[i])) * (n[i - 1] + n[i]) * S01_M * 0.5;
            a = s01_mesh(a, n[i - 1], n[i], dir[i]);
        }
        s01_g[i] = vec4<f32>(c, a, n[i]);
    }
}

fn map_01(p: vec3<f32>) -> vec2<f32> {
    // the plate, its edge chamfered
    var res = U2(sd_rbox(p - vec3<f32>(10.0, -0.2, 0.3), vec3<f32>(13.0, 0.2, 3.2), 0.04), 2.0);
    if (p.y > 0.6) {
        // above everything: a cheap bound
        return un(res, U2(p.y - 0.55, 2.0));
    }
    for (var i = 0; i < 12; i++) {
        let g0 = s01_g[i];
        let q = vec3<f32>(p.x - g0.x, p.y - 0.22, p.z - g0.y);
        let r = g0.w * S01_M * 0.5;
        let bound = max(length(q.xz) - r - S01_M * 1.2, abs(q.y) - 0.3);
        if (bound < res.x) {
            let g = sd_gear(q, g0.w, r, 0.1, g0.z);
            res = un(res, U2(g, select(1.0, 0.0, (i & 1) == 1)));
            // the hub collar and the axle pin, polished
            let hub = sd_cyl(q - vec3<f32>(0.0, -0.05, 0.0), max(r * 0.12, 0.05) + 0.012, 0.17);
            let pin = sd_cyl(q - vec3<f32>(0.0, 0.1, 0.0), 0.035, 0.12);
            res = un(res, U2(min(hub, pin) - 0.004, 7.0));
        }
    }
    // the worm driving the first gear, its axis along z
    let rw = 0.16;
    let wq = p - vec3<f32>(-(1.2 + rw), 0.22, 0.0);
    let wb = max(length(wq.xy) - rw - S01_M * 1.3, abs(wq.z) - 1.6);
    if (wb < res.x) {
        let spin = s01_beat(B) * TAU;
        let phi = atan2(wq.y, wq.x);
        let u = wq.z / (PI * S01_M) + (phi - spin) / TAU;
        let tri = abs(fract(u) - 0.5) * 2.0;
        let rr = rw + S01_M * clamp((tri - 0.5) * 3.0, -1.0, 1.0);
        let thread = max((length(wq.xy) - rr) * 0.5, abs(wq.z) - 0.7);
        let shaft = max(length(wq.xy) - 0.07, abs(wq.z) - 1.5);
        res = un(res, U2(min(thread, shaft), 7.0));
        // two brass bearing blocks
        let bz = vec3<f32>(wq.x, wq.y, abs(wq.z) - 1.15);
        let blk = max(sd_rbox(bz + vec3<f32>(0.0, 0.08, 0.0), vec3<f32>(0.16, 0.22, 0.1), 0.03), -(length(bz.xy) - 0.075));
        res = un(res, U2(blk, 1.0));
    }
    return res;
}

fn look_01() -> Look {
    s01_layout();
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let x = mix(-1.2, 12.0, smoothstep(0.0, 1.0, k));
    let eye = vec3<f32>(x - 1.4, 1.5 + 0.3 * sin(k * PI), -3.0);
    let at = vec3<f32>(x + 0.6, 0.15, 0.2);
    var l = look_default(eye, at);
    l.fov = 0.75;
    l.top = vec3<f32>(0.07, 0.065, 0.06);
    l.bottom = vec3<f32>(0.008, 0.008, 0.01);
    l.key = normalize(vec3<f32>(-0.45, 0.75, 0.5));
    l.key_col = vec3<f32>(1.0, 0.93, 0.82) * 1.15;
    return l;
}
