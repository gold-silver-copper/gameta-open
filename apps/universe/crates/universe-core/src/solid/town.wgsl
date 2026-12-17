// A town of houses in rows, D(1) columns by D(2) rows of plots.
// D(0) = 0: people. Each house has D(3) people standing at its door; person k
//   is in state D(16 + k): 0 well (blue), 1 sick (glowing red), 2 recovered (dim),
//   3 immune from the start (green), 4 taken it up (gold), -1 no one there.
// D(0) = 1: households. Plot k holds D(16 + k): 0 an empty lot, 1 a gold
//   household, 2 a blue one, 3 and 4 the same wanting to move; a household's
//   roof and its person in its colour, at the door, or out in the street if it
//   wants to move.
// D(0) = 2: lit windows. House k has taken the idea up when D(16 + k) is 1: its
//   window glows.
// D(0) = 3: a crowd on a square, D(4) apart. Person k is D(16 + k): 0 waiting
//   (pale), 1 joined (gold, arms raised), 2 holding up B (blue), 3 holding up
//   A (gold).
// D(0) = 4: a ring of D(1) people, radius D(2), facing in, each tied to the
//   next by a cord on the ground; person k knows the news when D(16 + k) is
//   1 (gold, lit). D(5) shortcut tellings, the j-th from person D(16 + D(1) + 2j)
//   to person D(17 + D(1) + 2j), each a glowing line across the ring.
// D(0) = 5: walkers on a square town of side D(2), cut into D(1) by D(1) cells;
//   cell c's people are D(4) + 3 i for i from D(16 + 2c) on, D(17 + 2c) of
//   them, each x, z and state (0 well, 1 sick, 2 recovered); round each sick
//   one a ring as wide as the model's meeting distance D(3).
// D(0) = 6: houses on streets, each with a sign on its lawn: D(16 + k) 3 for A
//   (gold), 2 for B (blue).
// D(0) = 7: the council ring (see tw_council). D(0) = 8: a building of open
//   storeys (see tw_storeys).
// Modes 0 and 2 stand the houses in an old town: rings of houses round a market
// square with its well, pairs of rings back to back with a ring road between
// pairs, the main streets running out through gates in the town wall and an
// alley of its own cutting each pair. The plan is at D(D(5)): D(6) rings, each
// radius, doors out (1) or in (0), first run, runs; then each run from (an
// angle), span (radians), houses, first house. D(7) is the wall's radius, D(8)
// the square's. Modes 1 and 6 keep their plots on the model's grid (the
// households' neighbours are its grid neighbours), in blocks along streets. Each house
// is turned a little on its plot. House k is the same place for the same k.
// Nothing here moves with time: only the model's numbers move it, through D.

const TW_GAP: vec2<f32> = vec2<f32>(0.36, 0.5);
const TW_BLOCK: vec2<f32> = vec2<f32>(4.0, 2.0);
const TW_STREET: vec2<f32> = vec2<f32>(0.2, 0.28);

// Along one axis of the town: n plots of width g in blocks of b, a street st wide
// between blocks. For a coordinate u (the town centred on 0): the plot index, its
// centre, and the stretch of ground belonging to it (its plot and half of any
// street beside it).
fn tw_axis(u_in: f32, n: f32, g: f32, b: f32, st: f32) -> vec4<f32> {
    let blocks = max(ceil(n / b), 1.0);
    let total = n * g + (blocks - 1.0) * st;
    let u = u_in + total * 0.5;
    let bw = b * g + st;
    let bi = clamp(floor((u + st * 0.5) / bw), 0.0, blocks - 1.0);
    let inb = min(b, n - bi * b);
    let ci = clamp(floor((u - bi * bw) / g), 0.0, inb - 1.0);
    let start = bi * bw + ci * g;
    var lo = start;
    var hi = start + g;
    if (ci < 0.5 && bi > 0.5) { lo = start - st * 0.5; }
    if (ci > inb - 1.5 && bi < blocks - 1.5) { hi = start + g + st * 0.5; }
    let o = total * 0.5;
    return vec4<f32>(bi * b + ci, start + g * 0.5 - o, lo - o, hi - o);
}

// The town's width along one axis.
fn tw_total(n: f32, g: f32, b: f32, st: f32) -> f32 {
    return n * g + (max(ceil(n / b), 1.0) - 1.0) * st;
}

// A gable roof standing on y = 0, its ridge along x at height h, eaves at z = +-w.
fn tw_roof(q: vec3<f32>, hx: f32, w: f32, h: f32) -> f32 {
    let slope = (abs(q.z) * h + q.y * w - w * h) / sqrt(h * h + w * w);
    return max(max(slope, -q.y), abs(q.x) - hx);
}

// A person standing at q (feet at y = 0), in material m.
fn tw_person(q: vec3<f32>, m: f32) -> vec2<f32> {
    let body = sd_capsule(q, vec3<f32>(0.0, 0.03, 0.0), vec3<f32>(0.0, 0.075, 0.0), 0.026);
    let head = sd_sphere(q - vec3<f32>(0.0, 0.125, 0.0), 0.024);
    return U2(min(body, head), m);
}

// A person in a crowd at q: waiting, joined with arms raised, or holding up a placard.
fn tw_crowd(q: vec3<f32>, s: f32) -> vec2<f32> {
    if (s < 0.5) { return tw_person(q, 13.0); }
    if (s < 1.5) {
        var o = tw_person(q, 2.0);
        let qa = vec3<f32>(abs(q.x), q.y, q.z);
        let arm = sd_capsule(qa, vec3<f32>(0.022, 0.09, 0.0), vec3<f32>(0.05, 0.165, 0.0), 0.009);
        return un(o, U2(arm, 2.0));
    }
    let m = select(2.0, 19.0, s < 2.5);
    var o = tw_person(q, m);
    let stick = sd_capsule(q, vec3<f32>(0.03, 0.06, 0.02), vec3<f32>(0.03, 0.2, 0.02), 0.005);
    o = un(o, U2(stick, 7.0));
    let board = sd_rbox(q - vec3<f32>(0.03, 0.215, 0.022), vec3<f32>(0.05, 0.035, 0.006), 0.004);
    return un(o, U2(board, m));
}

fn tw_state_mat(s: f32) -> f32 {
    if (s < 0.5) { return 19.0; }
    if (s < 1.5) { return 16.0; }
    if (s < 2.5) { return 7.0; }
    if (s < 3.5) { return 9.0; }
    return 2.0;
}

// The plot at q (its centre at the origin), number `slot`, turned by `seed`.
fn tw_plot(q_in: vec3<f32>, slot: f32, seed: f32) -> vec2<f32> {
    // Each house turned a little on its plot, as no street is ruled.
    let yaw = (fract(seed * 13.7) - 0.5) * 0.22;
    let cy = cos(yaw);
    let sy = sin(yaw);
    let q = vec3<f32>(cy * q_in.x - sy * q_in.z, q_in.y, sy * q_in.x + cy * q_in.z);
    // Far from everything on this plot: only as near as its box.
    let bound = sd_box(q - vec3<f32>(0.0, 0.1, -0.01), vec3<f32>(0.17, 0.1, 0.24));
    if (bound > 0.03) { return U2(bound, 0.0); }
    let households = D(0) > 0.5 && D(0) < 1.5;
    let windows = D(0) > 1.5 && D(0) < 2.5;
    let signs = D(0) > 5.5;
    var o = U2(1e3, 0.0);
    // Roofs of tile or of slate, as each house was built.
    var roof_m = select(21.0, 13.0, fract(seed * 5.1) < 0.3);
    var door_m = -1.0;
    if (households) {
        let k = D(16 + i32(slot));
        if (k < 0.5) {
            // An empty lot: a low kerb round bare ground.
            let lot = abs(sd_box(q - vec3<f32>(0.0, 0.004, -0.05), vec3<f32>(0.14, 0.004, 0.2))) - 0.004;
            return U2(lot, 7.0);
        }
        let unhappy = k > 2.5;
        let kind = select(k, k - 2.0, unhappy);
        roof_m = select(19.0, 2.0, kind < 1.5);
        door_m = roof_m;
        // One who wants to move stands out in the street; one content, at the door.
        let stand = select(0.0, 0.17, unhappy);
        o = tw_person(q - vec3<f32>(0.0, 0.0, stand), door_m);
    }
    // The house, set back on its plot; its size varies a little by plot.
    let hw = 0.1 + 0.025 * seed;
    let hh = 0.035 + 0.02 * fract(seed * 7.3);
    let hq = q - vec3<f32>(0.0, 0.0, -0.15);
    let walls = sd_box(hq - vec3<f32>(0.0, hh, 0.0), vec3<f32>(hw, hh, 0.07));
    let door = sd_box(hq - vec3<f32>(0.0, 0.025, 0.072), vec3<f32>(0.015, 0.025, 0.006));
    let person_o = o;
    o = U2(max(walls, -door), 6.0);
    o = un(o, U2(tw_roof(hq - vec3<f32>(0.0, 2.0 * hh, 0.0), hw + 0.012, 0.085, 0.06 + 0.02 * seed), roof_m));
    if (households) {
        return un(o, person_o);
    }
    if (signs) {
        // A sign on the lawn before the house, on its post, in the colour of the
        // view the household holds: A gold, B blue.
        let a = D(16 + i32(slot)) > 2.5;
        let sq = q - vec3<f32>(0.07, 0.0, 0.06);
        let post = sd_capsule(sq, vec3<f32>(0.0, 0.0, 0.0), vec3<f32>(0.0, 0.11, 0.0), 0.006);
        o = un(o, U2(post, 7.0));
        let board = sd_rbox(sq - vec3<f32>(0.0, 0.12, 0.0), vec3<f32>(0.065, 0.045, 0.006), 0.004);
        return un(o, U2(board, select(19.0, 2.0, a)));
    }
    if (windows) {
        // A window either side of the door and two at the back, lit once this
        // house has taken it up.
        let lit = D(16 + i32(slot)) > 0.5;
        let wq = vec3<f32>(abs(hq.x) - hw * 0.55, hq.y - hh, abs(hq.z) - 0.07);
        let pane = sd_box(wq, vec3<f32>(hw * 0.36, hh * 0.7, 0.006));
        return un(o, U2(pane, select(21.0, 18.0, lit)));
    }
    // The people of this house, two by two before its door.
    let per = D(3);
    for (var j = 0; j < 6; j++) {
        if (f32(j) >= per) { break; }
        let s = D(16 + i32(slot * per) + j);
        if (s < -0.5) { continue; }
        let x = (f32(j % 2) - 0.5) * 0.1;
        let z = f32(j / 2) * 0.1 - 0.02;
        o = un(o, tw_person(q - vec3<f32>(x, 0.0, z), tw_state_mat(s)));
    }
    return o;
}

fn tw_ring_at(k: f32, n: f32, r: f32) -> vec3<f32> {
    let a = TAU * k / n;
    return vec3<f32>(cos(a) * r, 0.0, sin(a) * r);
}

fn tw_ring(p: vec3<f32>) -> vec2<f32> {
    let n = max(D(1), 1.0);
    let r = D(2);
    var o = U2(p.y, 0.0);
    let rad = length(p.xz);
    // The people: only the nearest two to p's angle.
    let band = abs(rad - r);
    if (band < 0.12 && p.y < 0.2) {
        let a = atan2(p.z, p.x);
        let k0 = floor(a / TAU * n);
        for (var j = 0; j < 2; j++) {
            let k = (k0 + f32(j) + n) % n;
            let c = tw_ring_at(k, n, r);
            let lit = D(16 + i32(k)) > 0.5;
            o = un(o, tw_person(p - c, select(13.0, 18.0, lit)));
        }
        // The cord from each to the next.
        let cord = abs(sd_torus(p - vec3<f32>(0.0, 0.035, 0.0), r, 0.004));
        o = un(o, U2(cord, 7.0));
    } else if (p.y < 0.2) {
        o = un(o, U2(max(band - 0.1, 0.0) + 0.01, 0.0));
    } else {
        o = un(o, U2(p.y - 0.18, 0.0));
    }
    // The latest tellings by shortcut, lines across the ring, low over the ground.
    if (p.y < 0.06) {
        let h = i32(D(5));
        let base = 16 + i32(n);
        for (var j = 0; j < 16; j++) {
            if (j >= h) { break; }
            let a = tw_ring_at(D(base + 2 * j), n, r * 0.97) + vec3<f32>(0.0, 0.025, 0.0);
            let b = tw_ring_at(D(base + 2 * j + 1), n, r * 0.97) + vec3<f32>(0.0, 0.025, 0.0);
            o = un(o, U2(sd_capsule(p, a, b, 0.014), 8.0));
        }
    }
    return o;
}

fn tw_walkers(p: vec3<f32>) -> vec2<f32> {
    let g = max(D(1), 1.0);
    let side = D(2);
    let cell = side / g;
    let near = D(3);
    let base = i32(D(4));
    var o = U2(p.y, 0.0);
    // The town's square, a low paved slab.
    let slab = sd_box(p - vec3<f32>(0.0, -0.01, 0.0), vec3<f32>(side * 0.5 + 0.08, 0.012, side * 0.5 + 0.08));
    o = un(o, U2(slab, 0.0));
    let kerb = max(sd_box(p - vec3<f32>(0.0, 0.0, 0.0), vec3<f32>(side * 0.5 + 0.08, 0.02, side * 0.5 + 0.08)),
                   -sd_box(p, vec3<f32>(side * 0.5 + 0.05, 0.05, side * 0.5 + 0.05)));
    o = un(o, U2(kerb, 13.0));
    if (p.y > 0.2) { return un(o, U2(p.y - 0.17, 0.0)); }
    let local = (p.xz + side * 0.5) / cell;
    let c = floor(local);
    if (any(c < vec2<f32>(-1.0)) || any(c > vec2<f32>(g))) {
        let out = sd_box(p, vec3<f32>(side * 0.5 + cell, 0.2, side * 0.5 + cell));
        return un(o, U2(max(out, 0.0) + 0.01, 0.0));
    }
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let cc = c + vec2<f32>(f32(dx), f32(dy));
            if (any(cc < vec2<f32>(0.0)) || any(cc >= vec2<f32>(g))) { continue; }
            let k = i32(cc.y * g + cc.x);
            let start = i32(D(16 + 2 * k));
            let count = i32(D(17 + 2 * k));
            for (var i = 0; i < 12; i++) {
                if (i >= count) { break; }
                let j = base + 3 * (start + i);
                let at = vec3<f32>(D(j), 0.0, D(j + 1));
                let st = D(j + 2);
                let m = select(select(19.0, 16.0, st > 0.5), 7.0, st > 1.5);
                o = un(o, tw_person(p - at, m));
                if (st > 0.5 && st < 1.5) {
                    let ring = sd_torus(p - at - vec3<f32>(0.0, 0.004, 0.0), near, 0.005);
                    o = un(o, U2(ring, 8.0));
                }
            }
        }
    }
    // Anything in a cell further off is at least a cell away.
    let inner = fract(local) - 0.5;
    let edge = (0.5 - max(abs(inner.x), abs(inner.y))) * cell;
    o.x = min(o.x, edge + cell - near - 0.01);
    return o;
}

// The old town is not round: at angle th each ring stands at its radius times
// this (as socio/town.rs plans it, never under 0.8).
fn tw_shape(th: f32) -> f32 {
    return 1.0 + 0.15 * cos(2.0 * th) + 0.05 * sin(3.0 * th + 1.3);
}

// The ring of the old town nearest the plan radius r: rings come in pairs a
// ring's depth D(13) apart, the pairs D(12) apart from the first ring at D(11).
fn tw_ring_near(r: f32, rings: i32) -> i32 {
    let pitch = D(12);
    let depth = D(13);
    let f = r - D(11);
    let pair = floor(f / pitch);
    let into = f - pair * pitch;
    var i = i32(pair) * 2;
    if (into > (depth + pitch) * 0.5) { i += 2; } else if (into > depth * 0.5) { i += 1; }
    return clamp(i, 0, max(rings - 1, 0));
}

// The old town: the ground (lawns on the plots, cobbles on the square, dark
// roads), the well on the square, the wall with its gates, and the house whose
// plot holds p, with the people of mode 0 at its door.
fn tw_old(p: vec3<f32>) -> vec2<f32> {
    let rings = i32(D(6));
    let wall_r = D(7);
    let th = atan2(p.z, p.x);
    let shape = tw_shape(th);
    // r: where p stands in the plan's radii.
    let r = length(p.xz) / shape;
    var o = U2(p.y, 14.0);
    // The well on the square: a round stone basin and its roof on two posts.
    if (length(p.xz) < 0.5 && p.y < 0.4) {
        let basin = max(abs(length(p.xz) - 0.16) - 0.025, abs(p.y - 0.04) - 0.04);
        o = un(o, U2(basin, 6.0));
        let qx = vec3<f32>(abs(p.x), p.y, p.z);
        let post = sd_capsule(qx, vec3<f32>(0.15, 0.0, 0.0), vec3<f32>(0.15, 0.22, 0.0), 0.012);
        o = un(o, U2(post, 7.0));
        o = un(o, U2(tw_roof(p - vec3<f32>(0.0, 0.22, 0.0), 0.2, 0.13, 0.08), 21.0));
    }
    // The wall, a gate where each main street runs out.
    if (abs(r - wall_r) * shape < 0.4 && p.y < 0.35) {
        var wall = max(abs(r - wall_r) * shape * 0.8 - 0.05, p.y - 0.15);
        let mains = array<f32, 5>(0.35, 1.62, 2.78, 3.9, 5.12);
        for (var i = 0; i < 5; i++) {
            let d = abs(fract((th - mains[i]) / TAU + 0.5) - 0.5) * TAU * wall_r * shape;
            wall = max(wall, 0.2 - d);
        }
        o = un(o, U2(wall, 13.0));
    }
    if (p.y > 0.3 || rings < 1) { return un(o, U2(max(p.y - 0.27, 0.0) + 0.01, 0.0)); }
    // Outside the wall nothing stands.
    if (r > wall_r + 0.3) { return un(o, U2((r - wall_r - 0.2) * shape * 0.8, 0.0)); }
    let at = tw_old_house(p);
    // The plot's own frame: +z towards the road its door gives on, x along the ring.
    let u = vec2<f32>(cos(at.ang), sin(at.ang)) * at.facing;
    let q0 = p - at.centre;
    let q = vec3<f32>(dot(q0.xz, vec2<f32>(-u.y, u.x)), q0.y, dot(q0.xz, u));
    var h = tw_plot(q, at.slot, hash(vec3<f32>(at.slot, 3.0, 5.0)));
    h.x = min(h.x, max(at.edge, 0.0) + 0.02);
    h.x *= 0.8;
    return un(o, h);
}

// The house of the old town whose plot is nearest p: its number, its centre, the
// angle it stands at, +1 if its door faces out (-1 in), and how far p is inside
// its plot (anything on another plot is at least that far; off the rings, on a
// road, as far as the nearest ring; in a lane, as the run's end).
struct TwHouse { slot: f32, centre: vec3<f32>, ang: f32, facing: f32, edge: f32 };

fn tw_old_house(p: vec3<f32>) -> TwHouse {
    let base = i32(D(5));
    let rings = i32(D(6));
    let th = atan2(p.z, p.x);
    let shape = tw_shape(th);
    let r = length(p.xz) / shape;
    let ring = tw_ring_near(r, rings);
    // In true distance, near enough.
    let bd = abs(r - D(base + 4 * ring)) * shape;
    let rr = D(base + 4 * ring);
    let out = D(base + 4 * ring + 1) > 0.5;
    let first = i32(D(base + 4 * ring + 2));
    let runs = i32(D(base + 4 * ring + 3));
    let rbase = base + 4 * rings;
    // The run holding p's angle, or the nearest to it.
    var run = first;
    var rd = 1e9;
    var tt = 0.0;
    for (var s = 0; s < 12; s++) {
        if (s >= runs) { break; }
        let k = rbase + 4 * (first + s);
        let t = fract((th - D(k)) / TAU) * TAU;
        var d = 0.0;
        if (t > D(k + 1)) { d = min(t - D(k + 1), TAU - t); }
        if (d < rd) { rd = d; run = first + s; tt = t; }
    }
    let k = rbase + 4 * run;
    let span = D(k + 1);
    let count = max(D(k + 2), 1.0);
    var tc = tt;
    if (tt > span) { tc = select(span, 0.0, TAU - tt < tt - span); }
    let da = span / count;
    let j = clamp(floor(tc / da), 0.0, count - 1.0);
    let ang = D(k) + (j + 0.5) * da;
    let along = min(tc - j * da, (j + 1.0) * da - tc) * length(p.xz) * 0.8;
    var edge = select(rd * length(p.xz) * 0.8, min(along, 0.25 - bd), tt <= span);
    if (bd > 0.25) { edge = bd - 0.25; }
    return TwHouse(D(k + 3) + j, vec3<f32>(cos(ang), 0.0, sin(ang)) * rr * tw_shape(ang), ang,
                   select(-1.0, 1.0, out), edge);
}

// The council ring (mode 7): D(1) people round a ring of radius D(2), person k
// on a column D(16 + k) tall (a view of 100 is D(3) tall), a mark on it at
// D(16 + D(1) + k) where its view began; each tied to the next by a cord on
// the ground; a gold ring at D(4), the height of the views' mean at the start.
// The columns glow from D(9..11) (low views) to D(12..14) (high), in paint.
fn tw_council(p: vec3<f32>) -> vec2<f32> {
    let n = max(D(1), 1.0);
    let r = D(2);
    var o = U2(p.y, 0.0);
    let rad = length(p.xz);
    let band = abs(rad - r);
    // The mean's ring, hung at its height over the ring of people.
    o = un(o, U2(sd_torus(p - vec3<f32>(0.0, D(4), 0.0), r, 0.006), 18.0));
    if (band > 0.15) { return un(o, U2(band - 0.12, 0.0)); }
    // The cord on the ground from each to the next.
    o = un(o, U2(abs(sd_torus(p - vec3<f32>(0.0, 0.03, 0.0), r, 0.005)), 7.0));
    let a = atan2(p.z, p.x);
    let k0 = floor(a / TAU * n);
    for (var j = 0; j < 2; j++) {
        let k = (k0 + f32(j) + n) % n;
        let c = tw_ring_at(k, n, r);
        let h = D(16 + i32(k));
        let q = p - c;
        let column = max(length(q.xz) - 0.032, abs(q.y - h * 0.5) - h * 0.5);
        o = un(o, U2(column, 14.0));
        let began = D(16 + i32(n) + i32(k));
        o = un(o, U2(sd_torus(q - vec3<f32>(0.0, began, 0.0), 0.045, 0.006), 13.0));
        o = un(o, tw_person(q - vec3<f32>(0.0, h, 0.0), 6.0));
    }
    return o;
}

// A building of open storeys (mode 8): D(3) storeys D(4) high, each D(1)
// places across by D(2) deep, D(5) apart; place i of storey f holds
// D(16 + f D(1) D(2) + i): -1 no one, else the kind k of the person standing
// there, who glows in the colour D(D(6) + 3k ..). The places fill from the
// front row (the last) back; a gold post on storey f where a count of D(D(7) + f)
// would end.
fn tw_storey_place(p: vec3<f32>) -> vec4<f32> {
    // The storey under p, the place's column and row, and the slot.
    let cols = max(D(1), 1.0);
    let rows = max(D(2), 1.0);
    let floors = max(D(3), 1.0);
    let cell = D(5);
    let f = clamp(floor(p.y / D(4)), 0.0, floors - 1.0);
    let cx = clamp(floor(p.x / cell + cols * 0.5), 0.0, cols - 1.0);
    let cz = clamp(floor(p.z / cell + rows * 0.5), 0.0, rows - 1.0);
    return vec4<f32>(f, cx, cz, f * cols * rows + cz * cols + cx);
}

fn tw_storeys(p: vec3<f32>) -> vec2<f32> {
    let cols = max(D(1), 1.0);
    let rows = max(D(2), 1.0);
    let floors = max(D(3), 1.0);
    let high = D(4);
    let cell = D(5);
    let half = vec2<f32>(cols, rows) * cell * 0.5;
    var o = U2(p.y + 0.03, 0.0);
    // The slabs, the roof the last, and the pillars at the corners.
    let fs = clamp(round(p.y / high), 0.0, floors);
    let slab = sd_box(p - vec3<f32>(0.0, fs * high - 0.025, 0.0), vec3<f32>(half.x + 0.12, 0.025, half.y + 0.12));
    o = un(o, U2(slab, 13.0));
    let qc = vec3<f32>(abs(p.x) - half.x - 0.08, p.y, abs(p.z) - half.y - 0.08);
    let pillar = max(length(qc.xz) - 0.04, abs(p.y - floors * high * 0.5) - floors * high * 0.5);
    o = un(o, U2(pillar, 6.0));
    let outside = sd_box(p - vec3<f32>(0.0, floors * high * 0.5, 0.0), vec3<f32>(half.x, floors * high * 0.5, half.y));
    if (outside > 0.05) { return un(o, U2(outside, 0.0)); }
    let at = tw_storey_place(p);
    let base = vec3<f32>((at.y + 0.5) * cell - half.x, at.x * high, (at.z + 0.5) * cell - half.y);
    let k = D(16 + i32(at.w));
    let q = p - base;
    if (k > -0.5) {
        o = un(o, tw_person(q, 14.0));
    }
    // The law's mark: a gold post where the storey's count would end.
    let mark = D(i32(D(7)) + i32(at.x));
    let mi = vec2<f32>(mark % cols, rows - 1.0 - floor(mark / cols));
    let mp = vec3<f32>((mi.x + 0.5) * cell - half.x, at.x * high, (mi.y + 0.5) * cell - half.y);
    let post = sd_capsule(p - mp, vec3<f32>(0.0, 0.0, 0.0), vec3<f32>(0.0, 0.26, 0.0), 0.01);
    o = un(o, U2(post, 18.0));
    // Anything in another place is at least as far as this place's edge.
    let inner = vec2<f32>(q.x, q.z);
    let edge = cell * 0.5 - max(abs(inner.x), abs(inner.y));
    o.x = min(o.x, max(edge, 0.0) + 0.01);
    return o;
}

fn map_town(p: vec3<f32>) -> vec2<f32> {
    if (D(0) > 7.5) { return tw_storeys(p); }
    if (D(0) > 6.5) { return tw_council(p); }
    if (D(0) > 5.5) { return tw_streets(p, max(D(1), 1.0), max(D(2), 1.0)); }
    if (D(0) > 4.5) { return tw_walkers(p); }
    if (D(0) > 3.5) { return tw_ring(p); }
    if (D(0) < 0.5 || (D(0) > 1.5 && D(0) < 2.5)) { return tw_old(p); }
    let cols = max(D(1), 1.0);
    let rows = max(D(2), 1.0);
    let crowd = D(0) > 2.5;
    if (!crowd) { return tw_streets(p, cols, rows); }
    let gap = select(TW_GAP, vec2<f32>(max(D(4), 0.1)), crowd);
    let top = select(0.24, 0.27, crowd);
    var o = U2(p.y, 0.0);
    let half = vec2<f32>((cols - 1.0) * 0.5, (rows - 1.0) * 0.5);
    let c = clamp(round(p.xz / gap + half), vec2<f32>(0.0), vec2<f32>(cols - 1.0, rows - 1.0));
    let slot = c.y * cols + c.x;
    if (p.y < top) {
        let centre = vec3<f32>((c.x - half.x) * gap.x, 0.0, (c.y - half.y) * gap.y);
        let inner = abs(p.xz / gap + half - c);
        let edge = min((0.5 - inner.x) * gap.x, (0.5 - inner.y) * gap.y);
        let grid = sd_box(p, vec3<f32>(half.x * gap.x + gap.x * 0.5, top, half.y * gap.y + gap.y * 0.5));
        var h: vec2<f32>;
        if (crowd) {
            // A crowd, not a drill: each stands a little off its place, turned its own way.
            let jit = (hash3(vec3<f32>(c, 9.0)) - 0.5) * gap.x * 0.24;
            let qq = p - centre - vec3<f32>(jit.x, 0.0, jit.z);
            let yaw = (hash(vec3<f32>(c, 4.0)) - 0.5) * 1.2;
            let q = vec3<f32>(cos(yaw) * qq.x - sin(yaw) * qq.z, qq.y, sin(yaw) * qq.x + cos(yaw) * qq.z);
            let bound = sd_box(q - vec3<f32>(0.0, 0.13, 0.0), vec3<f32>(0.09, 0.13, 0.05));
            if (bound > 0.03) { h = U2(bound, 0.0); } else { h = tw_crowd(q, D(16 + i32(slot))); }
        } else {
            h = tw_plot(p - centre, slot, hash(vec3<f32>(c, 5.0)));
        }
        if (grid < 0.0) { h.x = min(h.x, max(edge, 0.0) + 0.02); }
        o = un(o, h);
    } else {
        o = un(o, U2(p.y - top + 0.03, 0.0));
    }
    return o;
}

// The plots of modes 1 and 6 laid out in blocks of D(9) by D(10) plots along
// straight streets, the two rows of a block back to back, each house's door on
// the street before it.
fn tw_streets(p: vec3<f32>, cols: f32, rows: f32) -> vec2<f32> {
    let block = vec2<f32>(max(D(9), 1.0), max(D(10), 1.0));
    let street = TW_STREET;
    let q = p;
    let ax = tw_axis(q.x, cols, TW_GAP.x, block.x, street.x);
    let az = tw_axis(q.z, rows, TW_GAP.y, block.y, street.y);
    let slot = az.x * cols + ax.x;
    // The ground: each plot a faintly lit lawn, the streets between them dark.
    let on_plot = abs(q.x - ax.y) < TW_GAP.x * 0.47 && abs(q.z - az.y) < TW_GAP.y * 0.47;
    var o = U2(p.y, select(0.0, 14.0, on_plot));
    let top = 0.24;
    if (p.y < top) {
        let centre = vec3<f32>(ax.y, 0.0, az.y);
        let edge = min(min(q.x - ax.z, ax.w - q.x), min(q.z - az.z, az.w - q.z));
        let w = tw_total(cols, TW_GAP.x, block.x, street.x);
        let d = tw_total(rows, TW_GAP.y, block.y, street.y);
        let inside = sd_box(q, vec3<f32>(w * 0.5, top, d * 0.5)) < 0.0;
        // The first row of a block of two turns its back on the second.
        var lq = q - centre;
        if (block.y > 1.5 && (az.x % block.y) < 0.5) { lq = vec3<f32>(-lq.x, lq.y, -lq.z); }
        var h = tw_plot(lq, slot, hash(vec3<f32>(ax.x, az.x, 5.0)));
        if (inside) { h.x = min(h.x, max(edge, 0.0) + 0.02); }
        h.x *= 0.95;
        o = un(o, h);
    } else {
        o = un(o, U2(p.y - top + 0.03, 0.0));
    }
    return o;
}

fn vol_town(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
// The lawns' faint glow (only the plots' ground uses it).
fn paint_town(p: vec3<f32>) -> vec3<f32> {
    if (D(0) > 7.5) {
        // A person glows in the colour of its kind.
        let k = D(16 + i32(tw_storey_place(p).w));
        let at = i32(D(6)) + 3 * i32(max(k, 0.0));
        return lin(vec3<f32>(D(at), D(at + 1), D(at + 2))) * 0.8;
    }
    if (D(0) > 6.5) {
        // A column glows in the colour of its view, low to high.
        let n = max(D(1), 1.0);
        let k = (round(atan2(p.z, p.x) / TAU * n) + n) % n;
        let v = clamp(D(16 + i32(k)) / max(D(3), 1e-3), 0.0, 1.0);
        let low = vec3<f32>(D(9), D(10), D(11));
        let high = vec3<f32>(D(12), D(13), D(14));
        return lin(mix(low, high, v)) * 0.9;
    }
    if ((D(0) > 0.5 && D(0) < 1.5) || D(0) > 5.5) { return vec3<f32>(0.016, 0.028, 0.02); }
    // The old town's ground: lawns on the rings of plots, cobbles on the square, the
    // roads and lanes dark.
    let shape = tw_shape(atan2(p.z, p.x));
    let r = length(p.xz) / shape;
    if (r < D(8)) {
        let c = hash(vec3<f32>(floor(p.xz * 14.0), 2.0));
        return vec3<f32>(0.035, 0.03, 0.026) * (0.7 + 0.6 * c);
    }
    let ring = tw_ring_near(r, i32(D(6)));
    if (abs(r - D(i32(D(5)) + 4 * ring)) * shape < 0.24) {
        // At night, a house that has taken the idea up lights its garden.
        if (D(0) > 1.5) {
            let at = tw_old_house(p);
            if (D(16 + i32(at.slot)) > 0.5) {
                let fall = exp(-6.0 * length(p.xz - at.centre.xz));
                return vec3<f32>(0.016, 0.03, 0.018) + vec3<f32>(0.5, 0.3, 0.06) * fall;
            }
        }
        return vec3<f32>(0.016, 0.03, 0.018);
    }
    return vec3<f32>(0.006, 0.007, 0.01);
}
