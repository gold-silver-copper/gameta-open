// The fractal world on the GPU: the same field as field.rs, line for line
// (keep them in step). Its numbers come from field.rs (wgsl_consts, put in
// front of this file); regions from a table round the eye Rust fills, so
// both sides read the same numbers.

struct Reg {
    centre: vec2<f32>,
    kind: f32,
    size: f32,
    turn: f32,
    tilt: f32,
    hue: f32,
    day: f32,
};

fn reg(cx: i32, cz: i32) -> Reg {
    let ix = clamp(cx - i32(u.base.x), 0, TABLE - 1);
    let iz = clamp(cz - i32(u.base.y), 0, TABLE - 1);
    let k = (ix + iz * TABLE) * 2;
    let a = u.regions[k];
    let b = u.regions[k + 1];
    return Reg(a.xy, a.z, a.w, b.x, b.y, b.z, b.w);
}

fn octa(p: vec3<f32>, h: f32) -> f32 {
    return (abs(p.x) + abs(p.y) + abs(p.z) - h) * 0.5773503;
}

fn wrap(x: f32, period: f32) -> f32 {
    let m = 2.0 * period;
    let t = (x + period * 0.5) - m * floor((x + period * 0.5) / m);
    if (t < period) { return t - period * 0.5; }
    return period * 1.5 - t;
}

fn wrap3(p: vec3<f32>, period: f32) -> vec3<f32> {
    return vec3<f32>(wrap(p.x, period), wrap(p.y, period), wrap(p.z, period));
}

fn emod(x: vec3<f32>, m: f32) -> vec3<f32> {
    return x - m * floor(x / m);
}

// x: distance, y: orbit number 0..1.
fn menger_lattice(p: vec3<f32>, s: f32, levels: i32) -> vec2<f32> {
    let q = p / (s * 0.5);
    var d = -1e9;
    var k = 1.0;
    var trap = 0.0;
    for (var i = 0; i < levels; i++) {
        let a = emod(q * k, 2.0) - 1.0;
        k *= 3.0;
        let r = abs(vec3<f32>(1.0) - abs(a) * 3.0);
        let c = (min(min(max(r.x, r.y), max(r.y, r.z)), max(r.z, r.x)) - 1.0) / k;
        if (c > d) { d = c; trap = f32(i) / f32(max(levels, 1)); }
    }
    return vec2<f32>(d * s * 0.5, trap);
}

fn octa_lattice(p: vec3<f32>, h0: f32, finest: f32) -> vec2<f32> {
    var q = wrap3(p, 2.0 * h0);
    var h = h0;
    var i = 0.0;
    for (var n = 0; n < 14; n++) {
        if (h <= finest * 2.0) { break; }
        q = abs(q);
        if (q.y > q.x) { q = vec3<f32>(q.y, q.x, q.z); }
        if (q.z > q.x) { q = vec3<f32>(q.z, q.y, q.x); }
        q.x -= h * 0.5;
        h *= 0.5;
        i += 1.0;
    }
    return vec2<f32>(octa(q, h), fract(i * 0.13));
}

fn mandelbox_halls(p: vec3<f32>, cell: f32) -> vec2<f32> {
    let unit = cell / 8.0;
    let c = wrap3(p, cell) / unit;
    var z = c;
    var dr = 1.0;
    var trap = 1e9;
    for (var i = 0; i < 9; i++) {
        z = clamp(z, vec3<f32>(-1.0), vec3<f32>(1.0)) * 2.0 - z;
        let r2 = dot(z, z);
        if (r2 < 0.25) {
            z *= 4.0; dr *= 4.0;
        } else if (r2 < 1.0) {
            z /= r2; dr /= r2;
        }
        trap = min(trap, r2);
        z = z * 2.0 + c;
        dr = dr * 2.0 + 1.0;
    }
    return vec2<f32>((length(z) / abs(dr)) * unit * 0.45, fract(sqrt(trap) * 0.6));
}


fn spire_size(r: Reg) -> f32 {
    return SPIRE_LOW + SPIRE_SPAN * fract(r.hue * 13.0);
}

fn spire(r: Reg, p: vec3<f32>, finest: f32) -> vec2<f32> {
    let local = p - vec3<f32>(r.centre.x, 0.0, r.centre.y);
    // Far off, the double cone round every turn bounds it.
    let around = (abs(local.y) + length(local.xz) - spire_size(r)) * 0.70710678;
    if (around > spire_size(r) * 0.5) { return vec2<f32>(around, 0.0); }
    let s = sin(r.turn);
    let c = cos(r.turn);
    var q = vec3<f32>(c * local.x + s * local.z, local.y, -s * local.x + c * local.z);
    var h = spire_size(r);
    let whole = octa(q, h);
    if (whole > h * 0.5) { return vec2<f32>(whole, 0.0); }
    var i = 0.0;
    for (var n = 0; n < 14; n++) {
        if (h <= finest * SPIRE_PIECE) { break; }
        q = abs(q);
        if (q.y > q.x) { q = vec3<f32>(q.y, q.x, q.z); }
        if (q.z > q.x) { q = vec3<f32>(q.z, q.y, q.x); }
        q.x -= h * 0.5;
        h *= 0.5;
        i += 1.0;
    }
    // Never under the cone: what calls this skips a spire by its cone.
    return vec2<f32>(max(octa(q, h), around), fract(i * 0.17));
}

// A spire turned any way about y lies in the double cone |y| + r <= h:
// the cone's distance bounds it for every turn.
fn cone(r: Reg, p: vec3<f32>) -> f32 {
    let q = p - vec3<f32>(r.centre.x, 0.0, r.centre.y);
    return (abs(q.y) + length(q.xz) - spire_size(r)) * 0.70710678;
}

// The cells whose spires can reach `p` (x: how many cells out, 0 or 1) and
// a bound for every other (y). A spire reaches at most SPIRE_REACH into a
// neighbour's cell: deeper in, only the cell's own counts.
fn spire_reach(p: vec3<f32>) -> vec2<f32> {
    let f = p.xz / REGION - floor(p.xz / REGION);
    let inner = min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y)) * REGION - SPIRE_REACH;
    // Only where that way is long: a bound that shrinks to nothing on an
    // empty line would make rays crawl along it.
    if (inner * 0.70710678 > SHORTCUT) { return vec2<f32>(0.0, inner * 0.70710678); }
    return vec2<f32>(1.0, 3.4e38);
}

fn spires_bound(p: vec3<f32>) -> f32 {
    let cx = i32(floor(p.x / REGION));
    let cz = i32(floor(p.z / REGION));
    let reach = spire_reach(p);
    let n = i32(reach.x);
    var d = reach.y;
    for (var dz = -n; dz <= n; dz++) {
        for (var dx = -n; dx <= n; dx++) {
            d = min(d, cone(reg(cx + dx, cz + dz), p));
        }
    }
    return d;
}

// The spires at `p`: every spire that can reach it, not only the nearest
// regions' (x: distance, y: orbit, z: the spire's region's hue). All nine
// cells round it, so the field stays continuous; a spire is only asked
// where its cone comes nearer than the best so far.
fn spires(p: vec3<f32>, finest: f32) -> vec3<f32> {
    let cx = i32(floor(p.x / REGION));
    let cz = i32(floor(p.z / REGION));
    var best = vec3<f32>(3.4e38, 0.0, 0.0);
    for (var dz = -1; dz <= 1; dz++) {
        for (var dx = -1; dx <= 1; dx++) {
            let r = reg(cx + dx, cz + dz);
            if (cone(r, p) < best.x) {
                let t = spire(r, p, finest);
                if (t.x < best.x) { best = vec3<f32>(t.x, t.y, r.hue); }
            }
        }
    }
    return best;
}

fn world(r: Reg, p: vec3<f32>, finest: f32) -> vec2<f32> {
    let local = p - vec3<f32>(r.centre.x, 0.0, r.centre.y);
    let s = sin(r.turn);
    let c = cos(r.turn);
    let q = vec3<f32>(c * local.x + s * local.z, local.y, -s * local.x + c * local.z);
    if (r.kind < 0.5) {
        let ts = sin(r.tilt);
        let tc = cos(r.tilt);
        let q2 = vec3<f32>(q.x, tc * q.y - ts * q.z, ts * q.y + tc * q.z);
        // A level only while its holes are 3 cells across (field.rs).
        let levels = clamp(i32(floor(log(r.size / (3.0 * finest)) / log(3.0))), 3, 5);
        return menger_lattice(q2, r.size, levels);
    } else if (r.kind < 1.5) {
        return octa_lattice(q, r.size, finest);
    }
    return mandelbox_halls(q, r.size);
}


fn box2(x: f32, z: f32, bx: f32, bz: f32) -> f32 {
    let q = vec2<f32>(abs(x) - bx, abs(z) - bz);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
}


fn pools(across: f32, along: f32, y: f32, half: f32) -> f32 {
    // The hop line: pads at floor level, troughs a step down, RAMP deg
    // ramps between, a pad every carpet cell (field.rs).
    let channel = abs(across) - half * 0.45;
    let period = half * 1.4;
    let x = along - period * floor(along / period) - period * 0.5;
    // Sloped at its ends and its sides (field.rs).
    let ends = max(abs(x) - period * PAD, 0.0);
    let sides = max(-channel, 0.0);
    let low = -min(HOP_DEPTH, min(ends, sides) * HOP_SIN / HOP_COS);
    var d = (low - y) * HOP_COS;
    var depth = HOP_DEPTH;
    var cell = half * 4.2;
    for (var k = 0; k < 3; k++) {
        let x = across - cell * floor((across + cell * 0.5) / cell);
        let z = along - cell * floor((along + cell * 0.5) / cell);
        // Only pools wide enough for ramps (field.rs).
        if (cell / 6.0 < RAMP_WIDE) { break; }
        let square = max(box2(x, z, cell / 6.0, cell / 6.0), channel);
        depth += POOL;
        let side = square * RAMP_SIN - (y + depth - POOL) * RAMP_COS;
        d = min(d, max(side, -depth - y));
        if (square >= 0.0) { depth -= POOL; }
        cell /= 3.0;
    }
    return d;
}

// x: the galleries' air (negative inside), y: the shell behind their ride
// band, z: the floors' pools (negative inside), w: 1 if the nearest gallery
// surface is a floor.
fn galleries(p: vec3<f32>) -> vec4<f32> {
    let sw = sin(radians(WALL_DEG));
    let cw = cos(radians(WALL_DEG));
    var air = 3.4e38;
    var shell = 3.4e38;
    var pool = 3.4e38;
    var floorish = 0.0;
    for (var i = 0; i < 3; i++) {
        let gal = GAL[i * 2];
        let spacing = gal.x;
        let floor_y = gal.y;
        let half = gal.z;
        let turn = gal.w;
        let ride = GAL[i * 2 + 1].x;
        let s = sin(turn);
        let c = cos(turn);
        let uu = c * p.x + s * p.z + spacing * 0.31;
        let vv = -s * p.x + c * p.z + spacing * 0.17;
        let y = p.y - floor_y;
        var level = 3.4e38;
        var on_floor = 0.0;
        for (var k = 0; k < 2; k++) {
            var across = wrap(uu, spacing);
            var along = vv;
            if (k == 1) { across = wrap(vv, spacing); along = uu; }
            let d = abs(across);
            let floor_term = -y;
            let wall_term = -(y * cw - (d - half) * sw);
            let trough = max(floor_term, wall_term);
            if (trough < level) {
                level = trough;
                on_floor = select(0.0, 1.0, floor_term > wall_term);
            }
            if (d >= half || y < -150.0) {
                pool = min(pool, max(d - half * 0.92, -4.0 * POOL - y));
            } else if (y < 150.0) {
                pool = min(pool, pools(across, along, y, half));
            }
        }
        if (level < air) { air = level; floorish = on_floor; }
        shell = min(shell, max(max(-level, level - SHELL), y - ride));
    }
    return vec4<f32>(air, shell, pool, floorish);
}

fn roof(x: f32, z: f32) -> f32 {
    return ROOF + SWELL * (sin(x * 0.00011 + 0.7) * sin(z * 0.00009 + 1.9));
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return b + (a - b) * h - k * h * (1.0 - h);
}

fn past(j: vec2<f32>, k: vec2<f32>, q: vec2<f32>) -> f32 {
    let ab = k - j;
    if (dot(ab, ab) <= 0.0) { return -3.4e38; }
    return dot(q - (j + k) * 0.5, normalize(ab));
}

struct Paint {
    d: f32,
    trap: f32,
    hue: f32,
    kind: f32,
    // 1 on a gallery's shell, 0 on the fractal.
    shell: f32,
    // 1 on a spire.
    tower: f32,
    // Depth below the nearest gallery floor (u, 0 above it).
    sunk: f32,
    // The next region's hue and how far into its colour this point is
    // (0 deep in this region, 0.5 on the frontier): colour melts across
    // the band either side of it, whatever surface stands there.
    hue_b: f32,
    melt: f32,
};

// One region's part melted into `acc` (x d, y trap, z hue, w kind).
fn join(acc: vec4<f32>, j: Reg, sj: f32, p: vec3<f32>, finest: f32) -> vec4<f32> {
    let cut = sj - BAND;
    if (cut >= acc.x + MELT) { return acc; }
    let w = world(j, p, finest);
    let t = max(w.x + max(BAND + sj, 0.0) * FADE_SLOPE * 0.5, cut);
    let h = clamp(0.5 + 0.5 * (acc.x - t) / MELT, 0.0, 1.0);
    var kind = acc.w;
    if (h > 0.5) { kind = j.kind; }
    return vec4<f32>(smin(acc.x, t, MELT), mix(acc.y, w.y, h), mix(acc.z, j.hue, h), kind);
}

fn sample(p: vec3<f32>, finest: f32) -> Paint {
    return sample_with(p, finest, galleries(p));
}

// The field with the galleries already asked (`g` = galleries(p)).
fn sample_with(p: vec3<f32>, finest: f32, g: vec4<f32>) -> Paint {
    let q = p.xz;
    let cx = i32(floor(q.x / REGION));
    let cz = i32(floor(q.y / REGION));
    var a = reg(cx, cz);
    var b = a;
    var c = a;
    var da = 3.4e38;
    var db = 3.4e38;
    var dc = 3.4e38;
    for (var k = 0; k < 9; k++) {
        let r = reg(cx + (k % 3) - 1, cz + (k / 3) - 1);
        let dd = dot(r.centre - q, r.centre - q);
        if (dd < da) {
            c = b; dc = db; b = a; db = da; a = r; da = dd;
        } else if (dd < db) {
            c = b; dc = db; b = r; db = dd;
        } else if (dd < dc) {
            c = r; dc = dd;
        }
    }
    var acc = vec4<f32>(CAP, 0.0, a.hue, a.kind);
    acc = join(acc, a, max(past(a.centre, b.centre, q), past(a.centre, c.centre, q)), p, finest);
    acc = join(acc, b, max(past(b.centre, a.centre, q), past(b.centre, c.centre, q)), p, finest);
    acc = join(acc, c, max(past(c.centre, a.centre, q), past(c.centre, b.centre, q)), p, finest);
    let air = g.x;
    let shell = g.y;
    let mass = min(acc.x, shell);
    let rooft = p.y - roof(p.x, p.z);
    let under_roof = max(mass, rooft * 0.99);
    let sp = spires(p, finest);
    let tower = sp.xy;
    let tower_hue = sp.z;
    let spires = max(tower.x, -max(air, rooft));
    let carved = max(under_roof, -air);
    var tower_paint = false;
    if (spires <= carved) { tower_paint = true; }
    let cut = min(carved, spires);
    var dd = min(cut, p.y - BEDROCK);
    var trap = acc.y;
    if (tower_paint) { trap = tower.y; }
    var on_shell = 0.0;
    if (shell < acc.x) { trap = 0.95 * acc.y + 0.02; on_shell = 1.0; }
    let on_cut = -air > under_roof - 1.0;
    let fine = clamp((16.0 - finest) / 8.0, 0.0, 1.0);
    if ((on_cut || on_shell > 0.5) && fine > 0.0 && dd < 60.0) {
        let m = skin(a.kind, p);
        dd = max(dd, min(m, dd + select(SKIN_DEPTH, FLOOR_SKIN_DEPTH, g.w > 0.5) * fine));
    }
    // The floors' pools, carved into the shell.
    dd = max(dd, -g.z);
    // How deep under a gallery floor (the pools' depths glow).
    var sunk = 0.0;
    for (var i = 0; i < 3; i++) {
        let below = GAL[i * 2].y - p.y;
        if (below > 0.0 && below < 170.0 && g.z < 1.0e30) { sunk = max(sunk, below); }
    }
    // Colour melts by place, not by which surface won: a's palette eases
    // into b's across the band, so a frontier is a stretch of mixed stone.
    let tm = clamp(0.5 + 0.5 * past(a.centre, b.centre, q) / BAND, 0.0, 0.5);
    var melt = tm * tm * (3.0 - 2.0 * tm);
    var hue = a.hue;
    var hue_b = b.hue;
    // A spire is its own region's stone.
    if (tower_paint) { hue = tower_hue; hue_b = tower_hue; melt = 0.0; }
    return Paint(dd, trap, hue, acc.w, on_shell, select(0.0, 1.0, tower_paint), sunk, hue_b, melt);
}


fn skin(kind: f32, p: vec3<f32>) -> f32 {
    if (kind < 0.5) { return menger_lattice(p, 243.0, 3).x; }
    if (kind < 1.5) { return -octa_lattice(p, 160.0, 10.0).x; }
    // The halls' own field engraves soft blobs: a lattice turned 45 deg
    // about y carves them as crisply as home (field.rs).
    let q = vec3<f32>((p.x + p.z) * 0.70710678, p.y, (p.z - p.x) * 0.70710678);
    return menger_lattice(q, 360.0, 3).x;
}

fn field(p: vec3<f32>, finest: f32) -> f32 {
    return sample(p, finest).d;
}

// How far a ray from `p` along `dir` stays in one gallery's air (0 if `p`
// is in none). Each gallery is convex (above its floor, inside its two
// walls) and nothing solid is ever in a gallery's air, so a march may jump
// that far at once: the long skim along a floor or a wall is one step.
fn air_run(p: vec3<f32>, dir: vec3<f32>) -> f32 {
    let cot = cos(radians(WALL_DEG)) / sin(radians(WALL_DEG));
    var best = 0.0;
    for (var i = 0; i < 3; i++) {
        let gal = GAL[i * 2];
        let spacing = gal.x;
        let floor_y = gal.y;
        let half = gal.z;
        let turn = gal.w;
        let y = p.y - floor_y;
        if (y <= 0.0) { continue; }
        let s = sin(turn);
        let c = cos(turn);
        var exit_floor = 3.4e38;
        if (dir.y < 0.0) { exit_floor = y / -dir.y; }
        // A gallery's air ends at the roof, no lower than ROOF_LOW.
        if (p.y >= ROOF_LOW) { continue; }
        if (dir.y > 0.0) { exit_floor = min(exit_floor, (ROOF_LOW - p.y) / dir.y); }
        for (var k = 0; k < 2; k++) {
            var uu = c * p.x + s * p.z + spacing * 0.31;
            var rate = c * dir.x + s * dir.z;
            if (k == 1) {
                uu = -s * p.x + c * p.z + spacing * 0.17;
                rate = -s * dir.x + c * dir.z;
            }
            // The mirrored cell: x runs with u, or against it.
            let m = 2.0 * spacing;
            let t0 = (uu + spacing * 0.5) - m * floor((uu + spacing * 0.5) / m);
            var x = t0 - spacing * 0.5;
            var r = rate;
            if (t0 >= spacing) { x = spacing * 1.5 - t0; r = -rate; }
            let reach = half + y * cot;
            if (abs(x) >= reach) { continue; }
            // Out through the wall on either side, or the floor.
            var run = exit_floor;
            let up = r - dir.y * cot;
            if (up > 0.0) { run = min(run, (reach - x) / up); }
            let down = -r - dir.y * cot;
            if (down > 0.0) { run = min(run, (reach + x) / down); }
            best = max(best, run);
        }
    }
    return best;
}

// A lower bound of the field that costs no fractal: solid stands only
// outside the galleries' air and under the roof. Deep in a gallery or high
// over the roof a march steps by this alone.
fn field_fast(p: vec3<f32>, finest: f32) -> f32 {
    let g = galleries(p);
    let mass = max(-g.x, (p.y - roof(p.x, p.z)) * 0.99);
    if (mass > 120.0 && p.y > BEDROCK + mass) {
        let lb = min(mass, spires_bound(p));
        if (lb > 120.0) { return lb; }
    }
    return sample_with(p, finest, g).d;
}
