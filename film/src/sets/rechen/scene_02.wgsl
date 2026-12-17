// Scene 02: sprossenrad. A pinwheel: the setting lever on the disc's face
// pushes n of its ten pins out of the rim; each turn of the disc (one a
// bar) the pins step the counter gear on top n teeth.

var<private> r02_count: f32;
var<private> r02_set: f32;
var<private> r02_turn: f32;

fn r02_setup() {
    var nv = array<f32, 7>(4.0, 7.0, 2.0, 9.0, 5.0, 3.0, 6.0);
    let bar = clamp(floor(BAR), 0.0, 5.0);
    let f = fract(BAR);
    var c = 0.0;
    for (var i = 0; i < 6; i++) {
        if (f32(i) < bar) { c += nv[i]; }
    }
    let n = nv[i32(bar)];
    r02_count = c + clamp(f * 20.0, 0.0, n);
    r02_set = mix(n, nv[i32(bar) + 1], smoothstep(0.6, 0.92, f));
    r02_turn = f * TAU;
}

fn map_02(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.z + 0.45, 2.0);
    let bb = sd_box(p - vec3<f32>(0.0, 0.4, 0.0), vec3<f32>(1.1, 1.3, 0.4));
    if (bb > 0.1) { return un(res, U2(bb, 2.0)); }
    // the disc, axis z, turning clockwise
    let sw = TAU / 20.0;
    let xy = rot2(r02_turn - PI * 0.5) * p.xy;
    let rr = length(xy);
    let disc = sd_cyl(vec3<f32>(p.x, p.z, p.y), 0.8, 0.07) - 0.01;
    let phi = atan2(xy.y, xy.x);
    let k = clamp(floor(phi / sw), 0.0, 9.0);
    let s = rot2(-(k + 0.5) * sw) * xy;
    // a slot for each pin in the rim
    let slot = sd_box(vec3<f32>(s.x - 0.8, s.y, p.z), vec3<f32>(0.12, 0.025, 0.09));
    res = un(res, U2(max(disc, -select(1.0, slot, phi > 0.0 && phi < 10.0 * sw)), 0.0));
    // the pins: out when k < the setting
    let e = clamp(r02_set - k, 0.0, 1.0);
    if (phi > 0.0 && phi < 10.0 * sw) {
        let pin = sd_box(vec3<f32>(s.x - (0.7 + 0.11 * e), s.y, p.z), vec3<f32>(0.1, 0.018, 0.04)) - 0.008;
        res = un(res, U2(pin, 7.0));
    }
    // the setting lever on the face: an arm to the boundary of the set pins
    let la = r02_set * sw;
    let ls = rot2(-la) * xy;
    let lever = sd_rbox(vec3<f32>(ls.x - 0.4, ls.y, p.z - 0.1), vec3<f32>(0.36, 0.025, 0.02), 0.01);
    let knob = length(vec3<f32>(ls.x - 0.72, ls.y, p.z - 0.15)) - 0.05;
    res = un(res, U2(min(lever, knob), 3.0));
    // the scale of the setting slot: a brass arc ring and the hub
    let arc = max(abs(rr - 0.55) - 0.03, abs(p.z - 0.085) - 0.01);
    res = un(res, U2(max(arc, -(abs(phi - 5.0 * sw) - 5.0 * sw)), 1.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.x, p.z - 0.05, p.y), 0.12, 0.08) - 0.01, 1.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.x, p.z, p.y), 0.05, 0.25), 7.0));
    // the counter gear on top, stepped a tooth by each pin
    let gc = vec3<f32>(p.x, p.y - 1.08, p.z);
    let g = sd_gear(vec3<f32>(gc.x, gc.z, gc.y), 10.0, 0.18, 0.04, r02_count * TAU / 10.0 + PI / 10.0);
    res = un(res, U2(g, 1.0));
    res = un(res, U2(sd_cyl(vec3<f32>(gc.x, gc.z, gc.y), 0.03, 0.2), 7.0));
    // its digit wheels above, units and tens
    let units = r02_count;
    let tens = floor(units / 10.0) + clamp(fract(units / 10.0) * 10.0 - 9.0, 0.0, 1.0);
    let wq = vec3<f32>(p.x, p.y - 1.5, p.z);
    res = un(res, r00_wheel(wq - vec3<f32>(0.1, 0.0, 0.0), 0.2, 0.08, units, 2.0, 4.0));
    res = un(res, r00_wheel(wq + vec3<f32>(0.1, 0.0, 0.0), 0.2, 0.08, tens, 2.0, 4.0));
    res = un(res, U2(sd_cyl(vec3<f32>(wq.y, wq.x, wq.z), 0.025, 0.35), 7.0));
    // a cast iron bracket holding both
    let br = sd_rbox(vec3<f32>(abs(p.x) - 0.32, p.y - 1.25, p.z + 0.1), vec3<f32>(0.03, 0.35, 0.05), 0.01);
    res = un(res, U2(br, 6.0));
    // the backplate
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, 0.3, -0.36), vec3<f32>(1.05, 1.3, 0.04), 0.03), 6.0));
    return res;
}

fn look_02() -> Look {
    r02_setup();
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = 0.45 - 0.7 * k;
    let eye = vec3<f32>(3.0 * sin(a), 1.1 + 0.4 * k, 3.0 * cos(a));
    var l = r00_look(eye, vec3<f32>(0.0, 0.55, 0.0));
    l.fov = 0.85;
    l.key = normalize(vec3<f32>(0.5, 0.8, 0.6));
    return l;
}
