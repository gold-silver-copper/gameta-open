// Scene 07: nachbrenner. The afterburner behind a jet's turbine, its pipe
// cut open (z > 0 removed): spray bars put fuel into the hot exhaust,
// V-gutter flame holders keep the flame standing in the fast gas, and the
// nozzle's petals, worked by rams round the outside, open wide when it
// lights so the engine does not choke. Lit at the third bar, the flame
// then pulses on every beat with shock diamonds in the jet. Axis x, flow +x.

var<private> l07_on: f32;    // lit 0..1
var<private> l07_puls: f32;  // the beat's pulse
var<private> l07_open: f32;  // nozzle opening 0..1
var<private> l07_spin: f32;

fn map_07(p: vec3f) -> vec2f {
    var r = U2(p.y + 2.0, 2.0);
    let rr = length(p.yz);
    let x = p.x;
    let bound = max(rr - 1.55, abs(x - 0.6) - 4.4);
    if (bound > 0.2) { return un(r, U2(bound, 6.0)); }
    let cut = p.z;
    // the jet pipe with its liner, and flanges
    var pipe = max(abs(rr - 1.05) - 0.04, max(-3.2 - x, x - 2.5));
    pipe = min(pipe, max(abs(rr - 1.12) - 0.07, abs(abs(x + 0.4) - 1.6) - 0.05));
    r = un(r, U2(max(pipe, cut), select(6.0, 3.0, cut > pipe - 0.004)));
    let liner = max(abs(rr - 0.98) - 0.012, max(-1.2 - x, x - 2.4));
    let corr = abs(fract(x * 8.0) - 0.5) * 0.02;
    r = un(r, U2(max(liner - corr, cut), 0.0));
    // the last turbine stage spinning, and the tail cone behind it
    let tq = x + 3.0;
    let tb = abs(tq) - 0.2;
    if (tb > 0.1) {
        r.x = min(r.x, tb);
    } else {
        let ts = sector(rot2(l07_spin) * p.yz, 30.0);
        let bl = max(max(abs(rot2(0.6) * vec2f(tq, ts.y)).x - 0.05, abs(rot2(0.6) * vec2f(tq, ts.y)).y - 0.012), abs(ts.x - 0.75) - 0.25);
        r = un(r, U2(bl * 0.7, 5.0));
    }
    let tail = max(rr - 0.5 * clamp((-1.7 - x) / 1.3, 0.0, 1.0), max(-3.0 - x, x + 1.7));
    r = un(r, U2(tail, 7.0));
    // spray bars: radial tubes, each with its row of jets spraying when lit
    let sq = sector(p.yz, 8.0);
    let bar = sd_capsule(vec3f(x + 1.7, sq.x, sq.y), vec3f(0.0, 0.2, 0.0), vec3f(0.0, 0.98, 0.0), 0.025);
    r = un(r, U2(bar, 1.0));
    if (l07_on > 0.05) {
        let sy = clamp(round((sq.x - 0.3) / 0.15), 0.0, 4.0) * 0.15 + 0.3;
        let dx = x + 1.65;
        let cone = length(vec2f(sq.x - sy, sq.y)) - 0.02 - dx * 0.15;
        let drops = max(cone, max(-dx, dx - 0.35 * l07_on));
        r = un(r, U2(max(drops, -(abs(fract(dx * 14.0 - T * 8.0) - 0.5) - 0.2) * 0.07), 9.0));
    }
    // flame holders: two V-gutter rings, the V opening downstream
    for (var i = 0; i < 2; i++) {
        let rad = select(0.75, 0.4, i == 0);
        let v = vec2f(abs(rr - rad), x + 0.9);
        let vq = rot2(0.7) * vec2f(v.x, -v.y);
        let gut = max(abs(dot(v, normalize(vec2f(1.0, 0.6)))) - 0.012, max(v.x - 0.1, abs(v.y) - 0.09));
        r = un(r, U2(gut + vq.x * 0.0, 0.0));
    }
    // the struts holding them
    r = un(r, U2(max(sd_capsule(vec3f(x + 0.9, sq.x, sq.y).yzx, vec3f(0.35, 0.0, 0.0), vec3f(1.0, 0.0, 0.0), 0.02), 0.0), 0.0));
    // the nozzle: sixteen petals hinged at the pipe's end, rams outside
    let ang = mix(0.3, -0.08, l07_open);
    let nx = x - 2.5;
    let ns = sector(p.yz, 16.0);
    let pq = rot2(ang) * vec2f(nx, ns.x - 1.05);
    let petal = max(max(abs(pq.y) - 0.025, abs(pq.x - 0.4) - 0.4), abs(ns.y) - 0.21 * ns.x);
    r = un(r, U2(max(petal, cut), select(7.0, 3.0, cut > petal - 0.004)));
    let ram_a = vec3f(2.0, 1.35, 0.0);
    let tipr = 1.05 - 0.55 * sin(ang) + 0.1;
    let ram_b = vec3f(2.5 + 0.55 * cos(ang), tipr, 0.0);
    let rs = vec3f(x, sector(p.yz, 4.0));
    let rm = mix(ram_a, ram_b, 0.55);
    r = un(r, U2(max(sd_capsule(rs, ram_a, rm, 0.06), cut), 6.0));
    r = un(r, U2(sd_capsule(rs, rm, ram_b, 0.03), 7.0));
    // the flame: standing behind the gutters, out through the nozzle, pulsing
    if (l07_on > 0.02) {
        let fl = l07_on * (0.75 + 0.35 * l07_puls);
        let w = (0.12 + 0.35 * smoothstep(-0.9, 1.5, x)) * fl - 0.4 * smoothstep(2.6, 4.2, x);
        let fa = atan2(p.z, p.y);
        let flick = 0.05 * sin(x * 11.0 - T * 33.0 + fa * 6.0) * sin(x * 6.0 - T * 19.0 + fa * 3.0) * smoothstep(-0.9, 0.5, x);
        let flame = max((rr - w - flick) * 0.7, max(-0.85 - x, x - 4.2));
        r = un(r, U2(max(flame, select(-1.0, cut + 0.3, x < 2.5)), 8.0));
        // the hottest core: blue, just behind the flame holders
        let core = max((rr - 0.35 * fl * clamp((0.9 - x) / 1.7, 0.0, 1.0) + 0.5 * flick) * 0.7, max(-0.85 - x, x - 0.9));
        r = un(r, U2(max(core, cut + 0.25), 9.0));
        // shock diamonds in the jet beyond the nozzle
        let dxs = x - 3.15 - 0.45 * clamp(round((x - 3.15) / 0.45), 0.0, 3.0);
        let dia = (abs(dxs) * 0.5 + rr) - 0.18 * fl;
        r = un(r, U2(max(dia, 2.9 - x), 9.0));
    }
    return r;
}

fn look_07() -> Look {
    l07_spin = T * 6.0;
    l07_on = smoothstep(8.0, 8.5, B) * (1.0 - smoothstep(30.0, 31.0, B));
    l07_puls = exp(-fract(B) * 4.0);
    l07_open = smoothstep(7.0, 8.5, B) * (1.0 - smoothstep(30.5, 31.5, B));
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(0.35, 1.25, smoothstep(0.0, 1.0, k));
    let at = vec3f(0.6, -0.1, 0.0);
    let d = mix(6.5, 5.5, k);
    var l = look_default(at + vec3f(d * sin(a), 1.4, d * cos(a)), at + vec3f(0.6 * k, 0.0, 0.0));
    l.fov = 0.95;
    l.key = normalize(vec3f(-0.3, 0.9, 0.5));
    return l;
}
