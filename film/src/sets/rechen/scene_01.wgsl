// Scene 01: staffelwalze. Leibniz's stepped drum: nine teeth of graded
// length; a ten-tooth gear slides along a square shaft above it to meet
// n of them, and each turn of the drum (one a bar) steps the counter n.

// The stepped drum on the x axis: radius 0.3, x in -0.5..0.5, turned by a.
// Tooth k (0..8) is (k+1)/9 long, from the +x end, at angle (k+0.5)/20 turn.
fn r01_drum(q: vec3<f32>, a: f32) -> f32 {
    let yzx = vec3<f32>(q.y, q.x, q.z);
    let bound = sd_cyl(yzx, 0.4, 0.52);
    if (bound > 0.05) { return bound; }
    let core = sd_cyl(yzx, 0.3, 0.5) - 0.005;
    let sw = TAU / 20.0;
    let yz = rot2(a) * q.yz;
    let phi = atan2(yz.y, yz.x);
    let k = clamp(floor(phi / sw), 0.0, 8.0);
    let r = rot2(-(k + 0.5) * sw) * yz;
    let len = (k + 1.0) / 9.0;
    let tooth = sd_rbox(vec3<f32>(q.x - (0.5 - len * 0.5), r.x - 0.34, r.y), vec3<f32>(len * 0.5, 0.05, 0.042), 0.01);
    // a flange at the +x end
    let fl = sd_cyl(yzx - vec3<f32>(0.0, 0.5, 0.0), 0.36, 0.02);
    return min(min(core, tooth), fl);
}

var<private> r01_n: array<f32, 8>;
var<private> r01_count: f32;
var<private> r01_slide: f32;
var<private> r01_turn: f32;

fn r01_pos(n: f32) -> f32 { return 0.5 - (9.5 - n) / 9.0; }

fn r01_setup() {
    r01_n = array<f32, 8>(3.0, 5.0, 2.0, 7.0, 9.0, 4.0, 6.0, 8.0);
    let bar = clamp(floor(BAR), 0.0, 7.0);
    let f = fract(BAR);
    var c = 0.0;
    for (var i = 0; i < 8; i++) {
        if (f32(i) < bar) { c += r01_n[i]; }
    }
    let n = r01_n[i32(bar)];
    c += clamp(f * 20.0 - (9.0 - n), 0.0, n);
    r01_count = c;
    let nn = r01_n[min(i32(bar) + 1, 7)];
    r01_slide = mix(r01_pos(n), r01_pos(nn), smoothstep(0.55, 0.95, f));
    r01_turn = BAR * TAU;
}

fn map_01(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.7, 2.0);
    let bb = sd_box(p - vec3<f32>(0.2, 0.15, 0.0), vec3<f32>(1.6, 0.9, 0.6));
    if (bb > 0.1) { return un(res, U2(bb, 2.0)); }
    // the drum and its shaft, the crank end to the left
    res = un(res, U2(r01_drum(p, r01_turn), 1.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.y, p.x + 0.4, p.z), 0.05, 0.75), 7.0));
    // the frame: two cast iron cheeks on the bed
    let ch = vec3<f32>(abs(p.x - 0.2) - 1.0, p.y + 0.05, p.z);
    res = un(res, U2(max(sd_rbox(ch, vec3<f32>(0.05, 0.65, 0.4), 0.03), -(length(vec2<f32>(p.y, p.z)) - 0.06)), 6.0));
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.2, -0.66, 0.0), vec3<f32>(1.3, 0.05, 0.5), 0.02), 6.0));
    // the square shaft above and the sliding gear on it
    let gy = 0.6;
    let sq = vec3<f32>(p.x - 0.2, p.y - gy, p.z);
    res = un(res, U2(sd_box(vec3<f32>(sq.x, rot2(r01_count * TAU / 10.0) * sq.yz), vec3<f32>(1.3, 0.03, 0.03)), 7.0));
    let gq = vec3<f32>(p.x - r01_slide, p.y - gy, p.z);
    let ga = -r01_count * TAU / 10.0 + PI / 10.0;
    let g = sd_gear(vec3<f32>(gq.y, gq.x, gq.z), 10.0, 0.19, 0.035, ga);
    res = un(res, U2(g, 0.0));
    // its shifting fork, in red, and the setting rod
    let fk = sd_box(vec3<f32>(gq.x, p.y - 0.92, p.z), vec3<f32>(0.08, 0.04, 0.05));
    let fk2 = sd_box(vec3<f32>(abs(gq.x) - 0.06, p.y - 0.84, p.z), vec3<f32>(0.012, 0.08, 0.04));
    res = un(res, U2(min(fk, fk2), 3.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.y - 0.92, p.x - 0.2, p.z), 0.022, 1.0), 7.0));
    // the counter: units and tens wheels on the shaft's end, the tens
    // stepping on the units' carry
    let units = r01_count;
    let tens = floor(units / 10.0) + clamp(fract(units / 10.0) * 10.0 - 9.0, 0.0, 1.0);
    let wq = vec3<f32>(p.x - 1.66, p.y - gy, p.z);
    res = un(res, r00_wheel(wq, 0.22, 0.07, units, 4.0, 2.0));
    res = un(res, r00_wheel(wq + vec3<f32>(0.18, 0.0, 0.0), 0.22, 0.07, tens, 4.0, 2.0));
    return res;
}

fn look_01() -> Look {
    r01_setup();
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = -0.25 + 0.55 * k;
    let eye = vec3<f32>(0.3 + 2.9 * sin(a), 1.5 - 0.3 * k, 2.9 * cos(a));
    var l = r00_look(eye, vec3<f32>(0.35, 0.25, 0.0));
    l.fov = 0.8;
    l.key = normalize(vec3<f32>(-0.4, 0.8, 0.5));
    return l;
}
