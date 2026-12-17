// Scene 03: zehnerubertrag. Four digit wheels counting a step a beat from
// 984; each passing 9 to 0 kicks its neighbour on by one with its carry
// tooth and lever, and on bar four's downbeat 999 ripples over to 1000.

var<private> r03_pos: array<f32, 4>;
var<private> r03_kick: array<f32, 4>;

fn r03_setup() {
    let b = max(B, 0.0);
    let n = 984.0 + floor(b);
    let f = fract(b);
    var div = 1.0;
    for (var i = 0; i < 4; i++) {
        let c = floor(n / div);
        let prev = floor((n - 1.0) / div);
        let e = smoothstep(0.0, 1.0, clamp((f - 0.14 * f32(i)) / 0.28, 0.0, 1.0));
        r03_pos[i] = c - (c - prev) * (1.0 - e);
        // the lever kicking this wheel on, while it turns from a carry
        r03_kick[i] = select(0.0, sin(e * PI), c != prev && i > 0);
        div *= 10.0;
    }
}

fn map_03(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.7, 2.0);
    let bb = sd_box(p - vec3<f32>(-0.2, 0.0, 0.0), vec3<f32>(2.1, 0.95, 0.7));
    if (bb > 0.1) { return un(res, U2(bb, 2.0)); }
    // the wheel under p: units at the right
    let i = clamp(round((1.2 - p.x) / 0.8), 0.0, 3.0);
    let ii = i32(i);
    let q = vec3<f32>(p.x - (1.2 - i * 0.8), p.y, p.z);
    let pos = r03_pos[ii];
    res = un(res, r00_wheel(q, 0.45, 0.2, pos, 4.0, 2.0));
    // a ten-tooth ratchet on its right flank, turning with it
    let ga = -pos * TAU / 10.0;
    let g = sd_gear(vec3<f32>(q.y, q.x - 0.25, q.z), 10.0, 0.36, 0.04, ga);
    res = un(res, U2(g, 1.0));
    // the carry tooth on its left flank, at the 9 to 0 place, red
    let ct = rot2(ga) * q.yz;
    let tooth = sd_rbox(vec3<f32>(ct.x - 0.4, q.x + 0.25, ct.y), vec3<f32>(0.07, 0.04, 0.04), 0.01);
    res = un(res, U2(tooth, 3.0));
    // the shaft through all
    res = un(res, U2(sd_cyl(vec3<f32>(p.y, p.x + 0.2, p.z), 0.06, 1.95), 7.0));
    // the carry lever between this wheel and the next on the left: a
    // blued rocker over the gap, kicked up by the tooth
    let li = clamp(round((1.2 - p.x - 0.4) / 0.8), 0.0, 2.0);
    let lq = vec3<f32>(p.x - (0.8 - li * 0.8), p.y - 0.5, p.z + 0.1);
    let kick = r03_kick[i32(li) + 1];
    let lr = rot2(-0.35 * kick) * lq.xy;
    let lever = sd_rbox(vec3<f32>(lr.x, lr.y, lq.z), vec3<f32>(0.3, 0.03, 0.05), 0.012);
    let pivot = sd_cyl(vec3<f32>(lq.x, lq.z, lq.y), 0.05, 0.08);
    res = un(res, U2(lever, select(11.0, 3.0, kick > 0.3)));
    res = un(res, U2(pivot, 7.0));
    // the frame: a cast iron cheek at each end and a bed
    let ch = vec3<f32>(abs(p.x + 0.2) - 1.75, p.y + 0.15, p.z);
    res = un(res, U2(sd_rbox(ch, vec3<f32>(0.05, 0.6, 0.5), 0.03), 6.0));
    res = un(res, U2(sd_rbox(p - vec3<f32>(-0.2, -0.65, 0.0), vec3<f32>(1.9, 0.05, 0.6), 0.02), 6.0));
    // the window bar in front: brass, a slot for each digit
    let wb = sd_rbox(p - vec3<f32>(-0.2, 0.0, 0.52), vec3<f32>(1.8, 0.32, 0.02), 0.01);
    let win = sd_box(vec3<f32>(q.x, q.y, p.z - 0.52), vec3<f32>(0.17, 0.2, 0.1));
    res = un(res, U2(max(wb, -win), 1.0));
    return res;
}

fn look_03() -> Look {
    r03_setup();
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let x = mix(0.9, -0.2, smoothstep(0.0, 0.6, k));
    let d = mix(2.2, 3.6, smoothstep(0.0, 0.6, k));
    let eye = vec3<f32>(x + 0.9, 1.3, d);
    var l = r00_look(eye, vec3<f32>(x, 0.1, 0.0));
    l.fov = 0.85;
    l.key = normalize(vec3<f32>(0.3, 0.8, 0.7));
    return l;
}
