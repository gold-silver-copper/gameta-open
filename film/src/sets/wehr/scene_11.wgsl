// Scene 11: das Finale. A whole tank on a turning plinth, its tracks and
// wheels running. Then the armour lifts away in sections (roof, sides,
// turret) to show every system running at once: the V12 and its fans, the
// propeller shaft, the gearbox, the steering drums, the sprockets, the
// turret ring and its traverse pinion, the gun's sliding breech. The camera
// pulls back; on the last bars everything runs down and stops dead on the
// final downbeat, a still frame with the lower left left free.

var<private> w11_tr: f32;   // track travel
var<private> w11_a: f32;    // engine angle
var<private> w11_pl: f32;   // plinth angle
var<private> w11_rev: vec3f; // roof, sides, turret: how far gone (0..1)
var<private> w11_trv: f32;  // turret traverse
var<private> w11_br: f32;   // breech block drop

fn w11_stop() -> f32 { return max(4.0 * floor((LEN * 125.0 / 60.0 - 1.5) / 4.0), 12.0); }

// Integrated speed: up over a bar, steady, down over the last two bars.
fn w11_run() -> f32 {
    let bs = w11_stop();
    let bd = bs - 8.0;
    if (B < 4.0) { return B * B / 8.0; }
    if (B < bd) { return 2.0 + (B - 4.0); }
    let x = min(B - bd, 8.0);
    return 2.0 + (bd - 4.0) + x - x * x / 16.0;
}

fn w11_setup() {
    let u = w11_run();
    let bs = w11_stop();
    w11_tr = u * 0.45;
    w11_a = u * PI;
    w11_pl = 0.9 - u * 0.05;
    let f = bs / 28.0;
    w11_rev = vec3f(smoothstep(5.0 * f, 9.0 * f, B), smoothstep(7.0 * f, 11.0 * f, B), smoothstep(9.0 * f, 13.0 * f, B));
    w11_trv = 0.5 * sin(u * TAU / 24.0);
    let ph = fract(u / 4.0);
    w11_br = smoothstep(0.0, 0.1, ph) * (1.0 - smoothstep(0.5, 0.6, ph));
}

// One side's running gear (x mirrored): the track loop with its grousers,
// the road wheels, sprocket and idler.
fn w11_run_gear(q: vec3f) -> vec2f {
    let tq = q - vec3f(1.45, 0.0, 0.0);
    let bb = sd_box(tq - vec3f(0.0, 0.58, 0.0), vec3f(0.32, 0.7, 3.4));
    if (bb > 0.2) { return U2(bb, 6.0); }
    // the loop: a stadium in yz, 0.55 round each end
    let c = vec2f(clamp(tq.z, -2.65, 2.65), 0.58);
    let v = tq.zy - c;
    let rr = length(v);
    let band = max(abs(rr - 0.58) - 0.05, abs(tq.x) - 0.27);
    // the distance along the loop, for the grousers
    var s = 0.0;
    if (abs(tq.z) < 2.65) { s = select(-tq.z, tq.z, tq.y > 0.58); }
    else { s = atan2(v.y, v.x * sign(tq.z)) * 0.58 * sign(tq.z) + 2.65 * sign(tq.z); }
    let g = fract((s - w11_tr) / 0.2) - 0.5;
    let grouser = max(max(abs(rr - 0.65) - 0.03, abs(g * 0.2) - 0.03), abs(tq.x) - 0.26);
    var r = U2(min(band, grouser), 6.0);
    // road wheels in pairs, the sprocket ahead, the idler behind
    let wa = w11_tr / 0.38;
    let wz = tq.z - 0.85 * clamp(round(tq.z / 0.85), -2.0, 2.0);
    let wq = vec3f(abs(tq.x) - 0.13, tq.y - 0.42, wz);
    let wheel = sd_cyl(wq.yxz, 0.38, 0.08);
    let spk = sector(rot2(wa) * wq.yz, 8.0);
    let hole = length(spk - vec2f(0.22, 0.0)) - 0.06;
    r = un(r, U2(max(wheel, -hole), 0.0));
    r = un(r, U2(max(abs(length(wq.yz) - 0.36) - 0.025, abs(wq.x) - 0.085), 2.0));
    let sq = vec3f(tq.x, tq.y - 0.58, abs(tq.z) - 2.65);
    let spr = sd_gear(vec3f(sq.y, abs(sq.x) - 0.12, sq.z), 13.0, 0.5, 0.05, wa * 1.15);
    r = un(r, U2(spr, select(6.0, 1.0, tq.z > 0.0)));
    return r;
}

fn w11_inside(q: vec3f) -> vec2f {
    let b = sd_box(q - vec3f(0.0, 0.95, 0.0), vec3f(1.2, 0.65, 3.0));
    if (b > 0.2) { return U2(b, 6.0); }
    var r = U2(1e5, 0.0);
    // the V12 at the back: two banks, pistons bobbing in open bores
    let eq = q - vec3f(0.0, 0.75, -1.65);
    for (var k = 0; k < 2; k++) {
        let sgn = select(-1.0, 1.0, k == 1);
        let bq = vec3f(rot2(sgn * 0.52) * eq.xy, eq.z);
        let zi = clamp(round(bq.z / 0.3 + 2.5), 0.0, 5.0);
        let dz = bq.z - (zi - 2.5) * 0.3;
        let blk = sd_box(bq - vec3f(0.0, 0.32, 0.0), vec3f(0.17, 0.2, 0.9));
        let bore = max(length(vec2f(bq.x, dz)) - 0.1, bq.y - 0.6);
        r = un(r, U2(max(blk, -bore), 6.0));
        let py = 0.42 + 0.07 * cos(w11_a + zi * 2.094 + sgn * 0.52);
        r = un(r, U2(sd_cyl(vec3f(bq.x, bq.y - py, dz), 0.095, 0.05), 7.0));
        r = un(r, U2(sd_rbox(bq - vec3f(0.0, 0.57, 0.0), vec3f(0.12, 0.04, 0.88), 0.03), 2.0));
    }
    r = un(r, U2(sd_rbox(eq - vec3f(0.0, -0.05, 0.0), vec3f(0.3, 0.2, 0.95), 0.05), 6.0));
    // the fans behind
    let fq = vec3f(abs(q.x) - 0.55, q.y - 1.15, q.z + 2.75);
    let bl = sector(rot2(w11_a * 2.0 * sign(q.x)) * fq.xy, 7.0);
    r = un(r, U2(min(sd_box(vec3f(bl.x - 0.2, bl.y, fq.z + bl.y * 0.4), vec3f(0.17, 0.05, 0.01)) * 0.8, sd_cyl(fq.xzy, 0.06, 0.06)), 1.0));
    r = un(r, U2(max(abs(length(fq.xy) - 0.4) - 0.02, abs(fq.z) - 0.1), 2.0));
    // the propeller shaft forward, with a red mark turning
    let shaft = max(length(q.xy - vec2f(0.0, 0.62)) - 0.05, abs(q.z - 0.45) - 1.3);
    r = un(r, U2(shaft, 7.0));
    let mq = rot2(w11_a) * (q.xy - vec2f(0.0, 0.62));
    r = un(r, U2(sd_box(vec3f(mq.x, mq.y - 0.05, q.z - 0.3), vec3f(0.02, 0.02, 0.25)), 3.0));
    // the gearbox: two gears meshing, axis x
    let gq = q - vec3f(0.0, 0.62, 2.0);
    let g1 = sd_gear(vec3f(gq.y, gq.x, gq.z), 16.0, 0.3, 0.06, w11_a);
    let g2q = gq - vec3f(0.0, 0.0, 0.5);
    let g2 = sd_gear(vec3f(g2q.y, g2q.x, g2q.z), 12.0, 0.22, 0.06, mesh_angle(w11_a, 16.0, 12.0, 0.0));
    r = un(r, U2(min(g1, g2), 1.0));
    // the steering cross shaft out to the sprockets, its drums
    let cq = q - vec3f(0.0, 0.58, 2.65);
    r = un(r, U2(max(length(cq.yz) - 0.06, abs(cq.x) - 1.3), 7.0));
    let dq = vec3f(abs(cq.x) - 0.75, cq.y, cq.z);
    let da = rot2(w11_tr / 0.5) * dq.yz;
    let dr = max(sd_cyl(dq.yxz, 0.24, 0.1), -sd_box(vec3f(dq.x, da.x - 0.2, da.y), vec3f(0.11, 0.04, 0.04)));
    r = un(r, U2(dr, 0.0));
    r = un(r, U2(max(abs(length(dq.yz) - 0.27) - 0.02, abs(dq.x) - 0.07), 2.0));
    return r;
}

fn w11_turret(q: vec3f) -> vec2f {
    let b = sd_box(q - vec3f(0.0, 1.8, 0.8), vec3f(1.3, 0.6, 3.6));
    if (b > 0.2) { return U2(b, 6.0); }
    var r = U2(1e5, 0.0);
    // the ring gear on the hull roof, the traverse pinion walking round it
    let rg = sd_gear(q - vec3f(0.0, 1.4, -0.1), 48.0, 0.95, 0.05, 0.0);
    r = un(r, U2(max(rg, -(length(q.xz - vec2f(0.0, -0.1)) - 0.8)), 1.0));
    let tq = vec3f(rot2(w11_trv) * (q.xz - vec2f(0.0, -0.1)), 0.0);
    let t = vec3f(tq.x, q.y, tq.y);
    let pq = t - vec3f(0.0, 1.4, -0.8);
    r = un(r, U2(sd_gear(pq, 10.0, 0.2, 0.05, -w11_trv * 4.8 + PI / 10.0), 7.0));
    r = un(r, U2(sd_rbox(t - vec3f(0.0, 1.55, -0.8), vec3f(0.12, 0.08, 0.12), 0.03), 2.0));
    // the turret basket and its armour
    if (w11_rev.z < 0.99) {
        let lift = w11_rev.z * 3.0;
        var tur = sd_rbox(t - vec3f(0.0, 1.85 + lift, 0.0), vec3f(0.95, 0.38, 1.05), 0.2);
        tur = max(abs(tur) - 0.05, -(t.y - 1.5 - lift));
        let mant = sd_rbox(t - vec3f(0.0, 1.85 + lift, 1.12), vec3f(0.45, 0.25, 0.12), 0.06);
        r = un(r, U2(min(tur, mant), 6.0));
    }
    r = un(r, U2(max(abs(length(t.xz) - 0.9) - 0.03, abs(t.y - 1.48) - 0.04), 6.0));
    // the gun: barrel, breech ring, its block dropping on the beat
    let gq = t - vec3f(0.0, 1.85, 0.0);
    let gun = max(length(gq.xy) - mix(0.09, 0.075, clamp(gq.z / 4.0, 0.0, 1.0)), abs(gq.z - 2.4) - 2.3);
    let brake = max(length(gq.xy) - 0.13, abs(gq.z - 4.6) - 0.12);
    let ring = sd_box(gq - vec3f(0.0, 0.0, -0.2), vec3f(0.16, 0.2, 0.22));
    let ringc = max(ring, -sd_box(gq - vec3f(0.0, 0.0, -0.3), vec3f(0.1, 0.25, 0.06)));
    r = un(r, U2(min(min(gun, brake), ringc), 0.0));
    r = un(r, U2(sd_box(gq - vec3f(0.0, -0.12 * w11_br, -0.3), vec3f(0.095, 0.15, 0.055)), 7.0));
    r = un(r, U2(sd_capsule(gq, vec3f(0.0, -0.25, -0.35), vec3f(0.0, -0.25, 0.4), 0.05), 2.0));
    return r;
}

fn map_11(p: vec3f) -> vec2f {
    var r = U2(p.y + 0.6, 2.0);
    // the plinth, turning
    r = un(r, U2(sd_cyl(p - vec3f(0.0, -0.35, 0.0), 4.4, 0.25), 6.0));
    r = un(r, U2(sd_cyl(p - vec3f(0.0, -0.08, 0.0), 4.2, 0.03), 2.0));
    let bound = sd_box(p - vec3f(0.0, 1.5, 0.0), vec3f(5.3, 2.0, 5.3));
    if (bound > 0.3) { return un(r, U2(bound, 6.0)); }
    let xz = rot2(w11_pl) * p.xz;
    let q = vec3f(xz.x, p.y + 0.02, xz.y);
    let aq = vec3f(abs(q.x), q.y, q.z);
    r = un(r, w11_run_gear(aq));
    // the hull's lower tub, cut red along its top
    let tub = sd_box(q - vec3f(0.0, 0.62, 0.0), vec3f(1.12, 0.32, 2.9));
    let tubs = max(max(abs(tub) - 0.05, -(q.y - 0.32)), q.y - 0.8);
    r = un(r, U2(tubs, select(6.0, 3.0, q.y > 0.79)));
    let nose = max(dot(q - vec3f(0.0, 0.6, 2.95), normalize(vec3f(0.0, 0.3, 1.0))), sd_box(q - vec3f(0.0, 0.62, 3.0), vec3f(1.12, 0.3, 0.3)));
    r = un(r, U2(max(abs(nose) - 0.04, -(q.z - 2.95)), 6.0));
    // the upper armour: sides out, roof up, then gone
    if (w11_rev.y < 0.99) {
        let sx = w11_rev.y * 2.5;
        let side = sd_box(vec3f(aq.x - 1.62 - sx, q.y - 1.12, q.z), vec3f(0.04, 0.3, 2.95));
        r = un(r, U2(side, 6.0));
        let upper = sd_box(vec3f(aq.x - 1.15 - sx, q.y - 1.12, q.z), vec3f(0.04, 0.3, 2.9));
        r = un(r, U2(upper, 6.0));
    }
    if (w11_rev.x < 0.99) {
        let up = w11_rev.x * 3.5;
        let roof = sd_box(q - vec3f(0.0, 1.43 + up, 0.0), vec3f(1.66, 0.04, 3.0));
        let roofh = max(roof, -(length(q.xz - vec2f(0.0, -0.1)) - 0.95 - step(0.5, w11_rev.x) * 10.0));
        r = un(r, U2(roofh, 6.0));
        let glacis = max(abs(dot(q - vec3f(0.0, 1.2 + up, 3.1), normalize(vec3f(0.0, 0.5, 1.0)))) - 0.04, sd_box(q - vec3f(0.0, 1.15 + up, 3.05), vec3f(1.12, 0.3, 0.35)));
        r = un(r, U2(glacis, 6.0));
    }
    r = un(r, w11_inside(q));
    r = un(r, w11_turret(q));
    return r;
}

fn look_11() -> Look {
    w11_setup();
    let bs = w11_stop();
    let k = smoothstep(0.0, bs * 60.0 / 125.0, T);
    let a = mix(0.6, 0.95, k);
    let d = mix(6.5, 8.6, k);
    let tgt = vec3f(0.0, 1.0, 0.0);
    let eye = tgt + vec3f(sin(a) * d, mix(2.4, 4.0, k), cos(a) * d);
    let fw = normalize(tgt - eye);
    let rt = normalize(cross(fw, vec3f(0.0, 1.0, 0.0)));
    // aim left of and below the tank: it sits upper right, the caption lower left
    let at = tgt - rt * d * 0.13 - vec3f(0.0, d * 0.07, 0.0);
    var l = look_default(eye, at);
    l.fov = 0.9;
    l.key = normalize(vec3f(0.5, 0.85, 0.55));
    return l;
}
