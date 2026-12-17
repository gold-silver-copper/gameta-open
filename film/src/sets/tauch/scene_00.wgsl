// Scene 00: titel. A submarine in profile drawing itself as a blueprint,
// nose to tail, its starboard side cut open to show the pressure hull and
// what is inside; then the lines become metal. Also holds the boat and the
// studio every other scene of UNTERWASSER uses (t00_look, t00_boat).

// The deep blue-green studio.
fn t00_look(eye: vec3f, at: vec3f) -> Look {
    var l = look_default(eye, at);
    l.top = vec3f(0.025, 0.12, 0.14);
    l.bottom = vec3f(0.002, 0.018, 0.028);
    l.key_col = vec3f(0.85, 0.97, 1.0) * 0.95;
    return l;
}

// The outer hull's radius at z (bow at +6, stern at -6).
fn t00_rad(z: f32) -> f32 {
    let s = min(abs(z / 6.0), 1.0);
    let e = select(2.2, 4.0, z > 0.0);
    return 0.85 * sqrt(max(1.0 - pow(s, e), 0.0));
}

// The cut: a window on the starboard side (x > 0), |z - cz| < cw. Removes
// what lies in it from d and paints the cut faces red.
fn t00_cut(d: vec2f, p: vec3f, cz: f32, cw: f32) -> vec2f {
    if (cw <= 0.0) { return d; }
    let c = max(-p.x, abs(p.z - cz) - cw);
    return U2(max(d.x, -c), select(d.y, 3.0, -c > d.x - 0.004));
}

// What is inside the pressure hull: decks, diesels, motors, batteries,
// torpedo tubes, the periscope well. `spin` turns the shaft.
fn t00_inside(p: vec3f, spin: f32) -> vec2f {
    var r = U2(sd_box(p - vec3f(0.0, -0.28, 0.0), vec3f(0.5, 0.02, 4.3)), 0.0);
    // diesels: two blocks with their cylinder heads
    let dq = vec3f(abs(p.x) - 0.24, p.y + 0.05, p.z + 2.45);
    r = un(r, U2(sd_rbox(dq, vec3f(0.14, 0.2, 0.65), 0.03), 6.0));
    let hz = dq.z - 0.2 * clamp(round(dq.z / 0.2), -3.0, 3.0);
    r = un(r, U2(sd_rbox(vec3f(dq.x, dq.y - 0.24, hz), vec3f(0.1, 0.05, 0.08), 0.02), 7.0));
    // the motors and shafts
    let mq = vec3f(abs(p.x) - 0.24, p.y + 0.05, p.z + 3.55);
    r = un(r, U2(sd_cyl(mq.xzy, 0.16, 0.3), 5.0));
    let sq = vec3f(abs(p.x) - 0.24, p.y + 0.05, p.z + 4.6);
    let sh = rot2(spin) * sq.xy;
    r = un(r, U2(max(length(sh) - 0.03, abs(sq.z) - 1.6), 7.0));
    // batteries under the deck
    let bq = vec3f(p.x - 0.16 * clamp(round(p.x / 0.16), -2.0, 2.0), p.y + 0.42, p.z - 0.18 * clamp(round(p.z / 0.18), -6.0, 6.0));
    r = un(r, U2(sd_rbox(bq, vec3f(0.065, 0.1, 0.075), 0.01), 2.0));
    // four torpedo tubes in the bow
    let tq = vec3f(abs(p.x) - 0.17, abs(p.y + 0.02) - 0.17, p.z - 4.4);
    r = un(r, U2(max(abs(length(tq.xy) - 0.1) - 0.015, abs(tq.z) - 0.9), 0.0));
    // control room: the periscope well and the plotting table
    r = un(r, U2(max(length(p.xz - vec2f(0.0, 0.9)) - 0.05, abs(p.y - 0.6) - 0.9), 7.0));
    r = un(r, U2(sd_box(p - vec3f(0.25, -0.1, 0.3), vec3f(0.12, 0.16, 0.25)), 1.0));
    return r;
}

// The whole boat. cz, cw: the cut window (cw <= 0, closed). spin turns
// the screws.
fn t00_boat(p: vec3f, cz: f32, cw: f32, spin: f32) -> vec2f {
    let bound = sd_box(p - vec3f(0.0, 0.4, -0.2), vec3f(1.3, 1.7, 6.9));
    if (bound > 0.3) { return U2(bound, 6.0); }
    let rr = length(p.xy);
    let r0 = t00_rad(p.z);
    var hull = max((rr - r0) * 0.7, abs(p.z) - 6.0);
    if (cw > 0.0) { hull = abs(hull + 0.025) - 0.025; }
    var r = t00_cut(U2(hull, 6.0), p, cz, cw);
    // the deck casing and the conning tower
    let fz = clamp(1.0 - abs(p.z + 0.3) / 4.8, 0.0, 1.0);
    var deck = sd_box(p - vec3f(0.0, 0.8, -0.3), vec3f(0.24 * sqrt(fz) + 0.01, 0.07, 4.8));
    let tq = p - vec3f(0.0, 1.12, 0.9);
    let tw = 0.22 - 0.05 * (tq.y + 0.35);
    var tower = sd_rbox(tq, vec3f(tw, 0.36, 0.62 - 0.12 * clamp(tq.y, 0.0, 1.0)), 0.12);
    tower = max(tower, -sd_box(tq - vec3f(0.0, 0.4, 0.0), vec3f(tw - 0.03, 0.1, 0.5)));
    deck = min(deck, tower);
    // the periscope standards, the gun on the deck
    deck = min(deck, max(length(p.xz - vec2f(0.0, 0.9)) - 0.035, abs(p.y - 1.7) - 0.25));
    deck = min(deck, max(length(p.xz - vec2f(0.0, 0.62)) - 0.05, abs(p.y - 1.6) - 0.15));
    deck = min(deck, sd_capsule(p, vec3f(0.0, 1.0, 2.4), vec3f(0.0, 1.05, 3.0), 0.035));
    r = un(r, U2(deck, 6.0));
    // the rudder, stern planes, bow planes
    let rq = p - vec3f(0.0, 0.0, -5.75);
    var fin = sd_box(rq, vec3f(0.02, 0.5, 0.18));
    fin = min(fin, sd_box(rq - vec3f(0.0, 0.0, 0.05), vec3f(0.62, 0.02, 0.16)));
    fin = min(fin, sd_box(p - vec3f(0.0, 0.1, 4.8), vec3f(0.95, 0.02, 0.14)));
    r = un(r, U2(fin, 6.0));
    // two screws
    let pq = vec3f(abs(p.x) - 0.25, p.y + 0.05, p.z + 6.1);
    if (length(pq) - 0.25 < r.x) {
        let pr = rot2(spin * sign(p.x)) * pq.xy;
        let s = sector(pr, 3.0);
        let blade = max(sd_box(vec3f(s.x - 0.14, s.y - pq.z * 0.6, pq.z), vec3f(0.12, 0.03, 0.04)), length(pq) - 0.25);
        r = un(r, U2(min(blade, length(pq) - 0.05), 1.0));
    }
    // what is inside, kept to the window's reach: clipped by it, and
    // skipped only when the clip is further than what is already found
    let win = max(max(rr - 0.66, abs(p.z - cz) - cw - 0.1), abs(p.z) - 4.5);
    if (cw > 0.0 && win < r.x) {
        // the pressure hull and its frames, cut the same
        let ph = max(abs(rr - 0.6) - 0.02, abs(p.z) - 4.4);
        let kz = p.z - 0.3 * round(p.z / 0.3);
        let fr = max(max(abs(rr - 0.56) - 0.04, abs(kz) - 0.015), abs(p.z) - 4.4);
        var ins = t00_cut(U2(ph, 6.0), p, cz, cw);
        ins = un(ins, t00_cut(U2(fr, 0.0), p, cz, cw));
        ins = un(ins, t00_inside(p, spin));
        r = un(r, U2(max(ins.x, win), ins.y));
    }
    return r;
}

var<private> t00_draw: f32;

fn map_00(p: vec3f) -> vec2f {
    let r = t00_boat(p, 0.0, 4.5, T * 3.0);
    // drawn from the bow aft
    return U2(max(r.x, -(p.z - t00_draw)), r.y);
}

fn look_00() -> Look {
    let s = T / LEN;
    t00_draw = mix(7.0, -7.2, smoothstep(0.03, 0.5, s));
    let a = mix(0.0, 0.55, smoothstep(0.45, 1.0, s));
    let d = mix(10.5, 8.5, s);
    var l = t00_look(vec3f(d * cos(a), 0.9 + 1.5 * s, d * sin(a) * 0.9 - 0.5), vec3f(0.0, 0.25, -0.2));
    l.fov = 0.9;
    l.blueprint = 1.0 - smoothstep(0.55, 0.78, s);
    return l;
}
