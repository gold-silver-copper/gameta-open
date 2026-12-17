// Scene 10: roehre. Two valves cross-coupled as a flip-flop: in each a
// clear glass envelope (a rim and its silvered dome), the cathode round its
// filament, the grid wound round it, the anode plates either side. Each
// beat the pair flips: the conducting valve's cathode glows hot, its anode
// lights blue, and the other goes dark.

var<private> r10_on: f32;

fn r10_valve(q: vec3<f32>, on: bool, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    // the base, black, its pins
    res = un(res, U2(sd_cyl(q - vec3<f32>(0.0, 0.0, 0.0), 0.4, 0.18) - 0.02, 2.0));
    let pq = vec3<f32>(sector(q.xz, 8.0) - vec2<f32>(0.25, 0.0), q.y + 0.3).xzy;
    res = un(res, U2(sd_cyl(pq, 0.025, 0.12), 7.0));
    let vb = max(length(q.xz) - 0.45, q.y - 1.9);
    if (vb > 0.02) { return un(res, U2(vb, 2.0)); }
    // the mica spacers
    let mica = sd_cyl(vec3<f32>(q.x, abs(q.y - 0.92) - 0.48, q.z), 0.3, 0.008);
    res = un(res, U2(mica, 4.0));
    // the cathode: hot orange when conducting, a dull red when not
    let cath = sd_cyl(q - vec3<f32>(0.0, 0.92, 0.0), 0.045, 0.5);
    res = un(res, U2(cath, select(3.0, 8.0, on)));
    // the grid: a helix of fine wire on two copper side rods
    let cell = 0.045;
    let ly = q.y - (floor(q.y / cell) + 0.5) * cell;
    let grid = max(sd_torus(vec3<f32>(q.x, ly, q.z), 0.12, 0.006), abs(q.y - 0.92) - 0.42);
    res = un(res, U2(grid, 0.0));
    let rods = sd_cyl(vec3<f32>(abs(q.x) - 0.125, q.y - 0.92, q.z), 0.01, 0.46);
    res = un(res, U2(rods, 5.0));
    // the anode: two plates either side, blue at their inner faces when on
    let an = sd_rbox(vec3<f32>(abs(q.x) - 0.25, q.y - 0.92, q.z), vec3<f32>(0.012, 0.42, 0.2), 0.005);
    res = un(res, U2(an, 0.0));
    if (on) {
        let glow = sd_box(vec3<f32>(abs(q.x) - 0.234, q.y - 0.92, q.z), vec3<f32>(0.003, 0.36, 0.15));
        res = un(res, U2(glow, 9.0));
    }
    // the getter at the top, silvery, and the top cap
    res = un(res, U2(sd_cyl(q - vec3<f32>(0.0, 1.52, 0.0), 0.12, 0.01), 7.0));
    res = un(res, U2(sd_cyl(q - vec3<f32>(0.0, 1.82, 0.0), 0.05, 0.05) - 0.01, 7.0));
    // the glass, clear, so only where it shows: the silvered getter flash
    // on its dome and a rim where its wall meets the base
    let gd = sd_capsule(q, vec3<f32>(0.0, 0.55, 0.0), vec3<f32>(0.0, 1.38, 0.0), 0.38);
    res = un(res, U2(max(abs(gd) - 0.006, 1.56 - q.y), 7.0));
    res = un(res, U2(sd_torus(q - vec3<f32>(0.0, 0.55, 0.0), 0.38, 0.012), 7.0));
    return res;
}

fn map_10(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.2, 2.0);
    let bb = sd_box(p - vec3<f32>(0.0, 0.85, 0.0), vec3<f32>(1.4, 1.1, 0.6));
    if (bb > 0.1) { return un(res, U2(bb, 2.0)); }
    let left = p.x < 0.0;
    let on = (r10_on > 0.5) == left;
    let s = select(1.0, -1.0, left);
    let q = vec3<f32>(p.x - s * 0.7, p.y, p.z);
    res = r10_valve(q, on, res);
    // the cross coupling: from each anode cap down to the other's grid, a
    // resistor on the way; the pair crosses in front
    let w1 = sd_capsule(p, vec3<f32>(-0.7, 1.87, 0.0), vec3<f32>(0.25, 0.25, 0.32), 0.012);
    let w2 = sd_capsule(p, vec3<f32>(0.7, 1.87, 0.0), vec3<f32>(-0.25, 0.25, 0.45), 0.012);
    res = un(res, U2(min(w1, w2), 5.0));
    let r1 = sd_capsule(p, vec3<f32>(-0.32, 1.25, 0.12), vec3<f32>(-0.13, 0.93, 0.18), 0.045);
    let r2 = sd_capsule(p, vec3<f32>(0.32, 1.25, 0.18), vec3<f32>(0.13, 0.93, 0.27), 0.045);
    let band = abs(fract((p.y - 0.9) * 9.0) - 0.5) < 0.12;
    res = un(res, U2(min(r1, r2), select(4.0, 3.0, band)));
    // the chassis
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, -0.2, 0.0), vec3<f32>(1.35, 0.03, 0.55), 0.02), 0.0));
    return res;
}

fn look_10() -> Look {
    r10_on = select(0.0, 1.0, floor(max(B, 0.0)) % 2.0 == 0.0);
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = 0.3 - 0.6 * k;
    let d = mix(2.6, 3.2, k);
    var l = r00_look(vec3<f32>(d * sin(a), 1.3, d * cos(a)), vec3<f32>(0.0, 0.9, 0.0));
    l.fov = 0.9;
    l.key = normalize(vec3<f32>(-0.3, 0.8, 0.6));
    return l;
}
