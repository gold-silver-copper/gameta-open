// ---------------------------------------------------------------- scenes
// Each scene is a distance field `map_N(p) -> (distance, material)` in
// metres, y up. Materials are numbered; `material` turns a number into a
// surface, `sky` gives what a ray that escapes sees.

const M_OBSIDIAN: f32 = 1.0;
const M_GOLD: f32 = 2.0;
const M_CHANNEL: f32 = 3.0;
const M_STEEL: f32 = 4.0;
const M_COPPER: f32 = 5.0;
const M_BASALT: f32 = 6.0;
const M_GLASS: f32 = 7.0;
const M_OAK: f32 = 8.0;
const M_STONE: f32 = 9.0;
const M_IRON: f32 = 10.0;
const M_SHIELD: f32 = 11.0;
const M_EMBER: f32 = 12.0;
const M_EARTH: f32 = 13.0;
const M_RUNESTONE: f32 = 14.0;
const M_RUNEGLOW: f32 = 15.0;
const M_DARKSTEEL: f32 = 16.0;
const M_ROOF: f32 = 17.0;
const M_WATER: f32 = 18.0;
const M_STELE: f32 = 19.0;
const M_STELEGLOW: f32 = 20.0;
const M_CHAR: f32 = 21.0;

fn scene_id() -> i32 {
    return i32(u.scene.x + 0.5);
}

fn stave_layer() -> i32 {
    return i32(u.scene.z + 0.5);
}

// ---------------------------------------------------------------- I: Vegvísir

const DISK_R: f32 = 2.0;
const DISK_H: f32 = 0.16;
const DISK_GLYPH: f32 = 1.85;

fn disk_local(p: vec3<f32>) -> vec3<f32> {
    var q = p - vec3<f32>(0.0, 2.45 + u.anim.y, 0.0);
    let xz = rot2(q.xz, -u.anim.x);
    q = vec3<f32>(xz.x, q.y, xz.y);
    return q;
}

// The carved disc: a groove where the stave is drawn, a gold lip round it.
fn stave_disc(q: vec3<f32>, r: f32, h: f32, scale: f32, layer: i32, body: f32) -> vec2<f32> {
    let disc = sd_disc_z(q, r, h, 0.05);
    let g = glyph(layer, q.xy / scale) * scale;
    let qz = abs(q.z);
    let groove = max(g, h - 0.05 - qz);
    var res = vec2<f32>(max(disc, -groove), body);
    let lip = max(abs(g - 0.016) - 0.01, abs(qz - h - 0.004) - 0.014);
    res = un(res, vec2<f32>(max(lip, length(q.xy) - r + 0.06), M_GOLD));
    return res;
}

fn obelisk(p: vec3<f32>, c: vec3<f32>) -> vec2<f32> {
    let q = p - c;
    let taper = 1.0 - 0.1 * clamp(q.y / 3.0, -1.0, 1.0);
    let body = sd_rbox(vec3<f32>(q.x / taper, q.y, q.z / taper), vec3<f32>(0.42, 3.0, 0.42), 0.04) * taper;
    var res = vec2<f32>(body, M_OBSIDIAN);
    let cap = sd_rbox(q - vec3<f32>(0.0, 3.05, 0.0), vec3<f32>(0.42, 0.07, 0.42), 0.02);
    res = un(res, vec2<f32>(cap, M_GOLD));
    let band = sd_box(q - vec3<f32>(0.0, 1.2, 0.0), vec3<f32>(0.43, 0.035, 0.43));
    return un(res, vec2<f32>(band, M_GOLD));
}

fn map_wayfinder(p: vec3<f32>) -> vec2<f32> {
    let q = disk_local(p);
    let bound = length(q) - 2.3;
    var res = vec2<f32>(bound, M_OBSIDIAN);
    if (bound < 0.2) {
        res = stave_disc(q, DISK_R, DISK_H, DISK_GLYPH, stave_layer(), M_OBSIDIAN);
        res = un(res, vec2<f32>(sd_torus_z(q, DISK_R + 0.01, 0.085), M_GOLD));
    }
    res = un(res, obelisk(p, vec3<f32>(-4.8, 0.0, -2.8)));
    res = un(res, obelisk(p, vec3<f32>(4.8, 0.0, -2.8)));
    return res;
}

// ---------------------------------------------------------------- II: Ægishjálmur

const HELM_C: vec3<f32> = vec3<f32>(0.0, 2.3, 0.0);

// A band of radius r round local z: half-thickness t, half-width w.
fn sd_band(q: vec3<f32>, r: f32, t: f32, w: f32) -> f32 {
    let d = abs(vec2<f32>(length(q.xy) - r, q.z)) - vec2<f32>(t, w) + vec2<f32>(0.01);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - 0.01;
}

// Ring `k`'s frame: each turns about axes of its own (a gimbal).
fn ring_local(q: vec3<f32>, k: i32) -> vec3<f32> {
    var a = u.anim.x;
    var b = 0.4;
    if (k == 1) { a = u.anim.y; b = 1.3; }
    if (k == 2) { a = u.anim.z; b = -0.7; }
    var r = q;
    let xz = rot2(r.xz, b);
    r = vec3<f32>(xz.x, r.y, xz.y);
    let yz = rot2(r.yz, a);
    r = vec3<f32>(r.x, yz.x, yz.y);
    let xy = rot2(r.xy, a * 0.37 + b);
    return vec3<f32>(xy.x, xy.y, r.z);
}

const RING_R: vec3<f32> = vec3<f32>(1.38, 1.8, 2.25);

fn map_helm(p: vec3<f32>) -> vec2<f32> {
    let q = p - HELM_C;
    var res = vec2<f32>(p.y, M_OBSIDIAN);
    // The plinth.
    res = un(res, vec2<f32>(sd_post(p - vec3<f32>(0.0, 0.0, 0.0), 0.55, 0.12) - 0.02, M_BASALT));
    let bound = length(q) - 2.45;
    if (bound > 0.2) {
        return un(res, vec2<f32>(bound, M_STEEL));
    }
    // The helm: Ægishjálmur on a forged disc, turning.
    var c = q;
    let cxy = rot2(c.xy, -u.anim.w);
    c = vec3<f32>(cxy.x, cxy.y, c.z);
    res = un(res, stave_disc(c, 0.95, 0.07, 0.9, stave_layer(), M_DARKSTEEL));
    res = un(res, vec2<f32>(sd_torus_z(c, 0.96, 0.035), M_GOLD));
    // Gold, hammered copper, forged steel.
    let r0 = ring_local(q, 0);
    res = un(res, vec2<f32>(sd_band(r0, RING_R.x, 0.035, 0.1), M_GOLD));
    let r1 = ring_local(q, 1);
    res = un(res, vec2<f32>(sd_band(r1, RING_R.y, 0.04, 0.13), M_COPPER));
    let r2 = ring_local(q, 2);
    var steel = sd_band(r2, RING_R.z, 0.05, 0.19);
    // The Futhark round the steel ring's outer face.
    let rr = length(r2.xy);
    let th = atan2(r2.y, r2.x);
    let lq = vec2<f32>(cos(th), sin(th)) * (0.8 + r2.z * 0.4);
    let g = glyph(L_RING, lq) * 2.6;
    steel = max(steel, -max(g, RING_R.z + 0.05 - 0.018 - rr));
    res = un(res, vec2<f32>(steel, M_STEEL));
    // Pins joining the rings.
    for (var k = 0; k < 3; k++) {
        let rl = ring_local(q, k);
        let rad = select(select(RING_R.z, RING_R.y, k == 1), RING_R.x, k == 0);
        let pin = sd_capsule(abs(rl), vec3<f32>(rad - 0.45, 0.0, 0.0), vec3<f32>(rad + 0.02, 0.0, 0.0), 0.028);
        res = un(res, vec2<f32>(pin, M_GOLD));
    }
    return res;
}

// ---------------------------------------------------------------- III: Bifrost

// The prisms: where they stand (on their pedestals), their circumradius,
// height, and the floor of each.
const PRISM_R: f32 = 0.34;
const PRISM_H: f32 = 0.8;
const PED_H: f32 = 1.0;

fn prism_pos(i: i32) -> vec3<f32> {
    if (i == 0) { return vec3<f32>(-1.9, PED_H, -0.6); }
    if (i == 1) { return vec3<f32>(0.3, PED_H, 0.4); }
    return vec3<f32>(2.2, PED_H, -0.9);
}

fn prism_yaw(i: i32) -> f32 {
    if (i == 0) { return u.anim.x; }
    if (i == 1) { return u.anim.y; }
    return u.anim.z;
}

// The outward normal of face k (0..3) of prism i (horizontal).
fn prism_face(i: i32, k: i32) -> vec3<f32> {
    let a = prism_yaw(i) + f32(k) * TAU / 3.0;
    return vec3<f32>(cos(a), 0.0, sin(a));
}

fn sd_prism(p: vec3<f32>, i: i32) -> f32 {
    let q = p - prism_pos(i);
    var d = abs(q.y - PRISM_H * 0.5) - PRISM_H * 0.5;
    for (var k = 0; k < 3; k++) {
        d = max(d, dot(q, prism_face(i, k)) - PRISM_R * 0.5);
    }
    return d;
}

// The wall the sun comes through, and its slits: a slab facing the sun.
const WALL_AT: f32 = 3.6;

fn sun_flat() -> vec2<f32> {
    return normalize(u.sun.xz);
}

fn sun_wall(p: vec3<f32>) -> f32 {
    let nw = sun_flat();
    let tw = vec2<f32>(-nw.y, nw.x);
    var d = abs(dot(p.xz, nw) - WALL_AT) - 0.18;
    d = max(d, abs(dot(p.xz, tw)) - 9.0);
    d = max(d, p.y - 4.6);
    for (var i = 0; i < 3; i++) {
        let c = prism_pos(i) + vec3<f32>(0.0, PRISM_H * 0.5, 0.0);
        let t = (WALL_AT - dot(c.xz, nw)) / max(dot(u.sun.xz, nw), 1e-3);
        let s = c + u.sun.xyz * t;
        let slit = sd_box2(vec2<f32>(dot(p.xz - s.xz, tw), p.y - s.y), vec2<f32>(0.2, 0.36));
        d = max(d, -slit);
    }
    return d;
}

fn columns(p: vec3<f32>, along_x: bool, at: f32, lo: f32, hi: f32) -> f32 {
    var a = p.x;
    var b = p.z;
    if (!along_x) { a = p.z; b = p.x; }
    let cell = floor(a / 0.72 + 0.5);
    var d = 1e3;
    for (var k = -1; k <= 1; k++) {
        let ci = clamp(cell + f32(k), lo, hi);
        let h = hash1(ci * 1.7 + at);
        let c = vec2<f32>(ci * 0.72, at + (h - 0.5) * 0.3);
        var col = sd_hex(vec2<f32>(a, b) - c, 0.34) - 0.02;
        col = max(col, p.y - (2.6 + 1.6 * hash1(ci * 3.1 + at)));
        d = min(d, col);
    }
    return d;
}

const STELE_C: vec3<f32> = vec3<f32>(-0.1, 1.6, -4.6);
const STELE_B: vec3<f32> = vec3<f32>(2.3, 1.3, 0.2);

fn stele_rune(i: i32) -> i32 {
    // Tiwaz, Ansuz, Raido, Dagaz.
    if (i == 0) { return 16; }
    if (i == 1) { return 3; }
    if (i == 2) { return 4; }
    return 22;
}

// The stele's carving: the distance to the four runes (metres).
fn stele_carve(p: vec3<f32>) -> f32 {
    let q = p - STELE_C;
    let i = clamp(floor((q.x + 2.0) / 1.0), 0.0, 3.0);
    let cx = -1.5 + i;
    let uv = vec2<f32>(q.x - cx, q.y - 0.05) / 0.95;
    return rune(stele_rune(i32(i)), uv) * 0.95;
}

fn map_bifrost(p: vec3<f32>) -> vec2<f32> {
    var res = vec2<f32>(p.y, M_BASALT);
    res = un(res, vec2<f32>(columns(p, true, -5.6, -9.0, 9.0), M_BASALT));
    res = un(res, vec2<f32>(columns(p, false, 5.4, -7.0, 2.0), M_BASALT));
    res = un(res, vec2<f32>(sun_wall(p), M_BASALT));
    // The stele with its four runes.
    let q = p - STELE_C;
    var stele = sd_rbox(q, STELE_B, 0.06);
    let g = stele_carve(p);
    stele = max(stele, -max(g, -(q.z - STELE_B.z + 0.035)));
    res = un(res, vec2<f32>(stele, M_STELE));
    res = un(res, vec2<f32>(sd_rbox(q - vec3<f32>(0.0, -1.45, 0.1), vec3<f32>(2.6, 0.2, 0.45), 0.03), M_BASALT));
    for (var i = 0; i < 3; i++) {
        let c = prism_pos(i);
        let ped = max(sd_hex((p - c).xz, 0.3) - 0.02, p.y - PED_H);
        res = un(res, vec2<f32>(ped, M_BASALT));
        res = un(res, vec2<f32>(sd_prism(p, i), M_GLASS));
    }
    return res;
}

// ---------------------------------------------------------------- IV: the hall

const HALL_W: f32 = 4.6;
const WALL_TOP: f32 = 3.2;

fn hearth_c() -> vec3<f32> {
    return u.anim.xyz;
}

fn roof_d(p: vec3<f32>) -> f32 {
    return (WALL_TOP + (HALL_W - abs(p.x)) * 0.75 - p.y) / 1.25;
}

fn map_hall(p: vec3<f32>) -> vec2<f32> {
    let hc = hearth_c();
    // Floor, walls of planks, the end walls.
    var res = vec2<f32>(p.y, M_EARTH);
    let plank = 0.008 * smoothstep(0.42, 0.5, abs(fract(p.z / 0.32) - 0.5) * 2.0 - 0.5);
    res = un(res, vec2<f32>(HALL_W - abs(p.x) + plank, M_OAK));
    res = un(res, vec2<f32>(p.z + 15.0, M_OAK));
    res = un(res, vec2<f32>(9.5 - p.z, M_OAK));
    // The roof, with a smoke hole over the hearth.
    var roof = roof_d(p);
    let hole = sd_box(p - vec3<f32>(0.0, 7.0, hc.z), vec3<f32>(0.7, 2.0, 0.9));
    roof = max(roof, -hole);
    res = un(res, vec2<f32>(roof, M_ROOF));
    // Rafters under it every 2 m, tie beams every 4.
    let zr = p.z - 2.0 * floor(p.z / 2.0 + 0.5);
    let rafter = max(abs(zr) - 0.11, abs(roof_d(p) - 0.16) - 0.14);
    res = un(res, vec2<f32>(max(rafter, abs(p.x) - HALL_W), M_OAK));
    let z4 = p.z - 4.0 * floor(p.z / 4.0 + 0.5);
    res = un(res, vec2<f32>(sd_box(vec3<f32>(p.x, p.y - 3.35, z4), vec3<f32>(HALL_W, 0.14, 0.13)), M_OAK));
    // Two rows of carved oak pillars.
    let z3 = clamp(p.z - 3.0 * floor(p.z / 3.0 + 0.5), -1.5, 1.5);
    let pz = p.z - 3.0 * floor(p.z / 3.0 + 0.5);
    let pq = vec3<f32>(abs(p.x) - 2.7, p.y, pz);
    let th = atan2(pq.z, pq.x);
    let carve = 0.018 * sin(th * 6.0 + p.y * 5.0) + 0.012 * sin(th * 6.0 - p.y * 5.0);
    let pillar = (length(pq.xz) - 0.24 - carve) * 0.85;
    res = un(res, vec2<f32>(max(pillar, p.y - WALL_TOP - 0.2), M_OAK));
    // Benches along the walls.
    res = un(res, vec2<f32>(sd_rbox(vec3<f32>(abs(p.x) - 3.95, p.y - 0.42, p.z + 3.5), vec3<f32>(0.32, 0.06, 11.0), 0.02), M_OAK));
    // Shields on the walls, iron-bossed.
    let sz = p.z - 3.0 * floor((p.z - 1.5) / 3.0 + 0.5) - 1.5;
    let sq = vec3<f32>(HALL_W - abs(p.x), p.y - 1.95, sz);
    let board = max(length(sq.yz) - 0.5, abs(sq.x - 0.05) - 0.025);
    res = un(res, vec2<f32>(board, M_SHIELD));
    res = un(res, vec2<f32>(length(sq - vec3<f32>(0.08, 0.0, 0.0)) - 0.11, M_IRON));
    res = un(res, vec2<f32>(length(vec2<f32>(length(sq.yz) - 0.5, sq.x - 0.06)) - 0.03, M_IRON));
    // The hearth: a ring of stones round a bed of embers, logs on it.
    let hq = p - vec3<f32>(hc.x, 0.0, hc.z);
    let rim = abs(sd_box2(hq.xz, vec2<f32>(1.25, 0.6))) - 0.2;
    let lump = 0.04 * sin(hq.x * 9.0) * sin(hq.z * 11.0);
    res = un(res, vec2<f32>(max(rim + lump, p.y - 0.3 - lump), M_STONE));
    res = un(res, vec2<f32>(length(p - hc) - u.anim.w, M_EMBER));
    let l1 = sd_capsule(p, hc + vec3<f32>(-0.75, 0.38, -0.2), hc + vec3<f32>(0.7, 0.5, 0.25), 0.11);
    let l2 = sd_capsule(p, hc + vec3<f32>(-0.6, 0.52, 0.3), hc + vec3<f32>(0.75, 0.4, -0.2), 0.1);
    res = un(res, vec2<f32>(min(l1, l2), M_CHAR));
    return res;
}

// ---------------------------------------------------------------- V: Ragnarök

const STONES: i32 = 12;
const CIRCLE_R: f32 = 5.2;

fn ground_h(xz: vec2<f32>) -> f32 {
    return 0.35 * fbm(vec3<f32>(xz * 0.35, 0.5)) - 0.18;
}

// Stone k's frame: its face towards the centre.
fn stone_local(p: vec3<f32>, k: f32) -> vec3<f32> {
    let a = k * TAU / f32(STONES);
    let c = vec2<f32>(cos(a), sin(a)) * CIRCLE_R;
    let d = p.xz - c;
    let r = rot2(d, -a);
    let tilt = (hash1(k * 4.3) - 0.5) * 0.12;
    let yr = rot2(vec2<f32>(r.y, p.y), tilt);
    return vec3<f32>(yr.x, yr.y, r.x);
}

fn stone_h(k: f32) -> f32 {
    return 1.8 + 1.1 * hash1(k * 2.7);
}

fn map_ragnarok(p: vec3<f32>) -> vec2<f32> {
    // The promontory: a plateau that ends in cliffs over the sea.
    let r = length(p.xz - vec2<f32>(0.0, -2.0));
    var ground = (p.y - ground_h(p.xz)) * 0.7;
    ground = max(ground, (r - 17.0 - 3.0 * vnoise(vec3<f32>(p.xz * 0.2, 1.0))) * 0.7);
    var res = vec2<f32>(ground, M_EARTH);
    res = un(res, vec2<f32>(p.y + 30.0, M_WATER));
    // The ring of standing stones.
    let a = atan2(p.z, p.x);
    let k0 = floor(a / (TAU / f32(STONES)) + 0.5);
    for (var j = -1; j <= 1; j++) {
        let k = k0 + f32(j);
        let q = stone_local(p, k);
        let h = stone_h(k);
        let w = 0.5 - 0.06 * sat(q.y / h);
        var s = sd_rbox(q - vec3<f32>(0.0, h * 0.5 - 0.3, 0.0), vec3<f32>(w, h * 0.5 + 0.3, 0.22), 0.07);
        s = s + 0.015 * vnoise(q * 6.0);
        res = un(res, vec2<f32>(s, M_RUNESTONE));
    }
    // The altar at the centre.
    res = un(res, vec2<f32>(sd_rbox(p - vec3<f32>(0.0, 0.25, 0.0), vec3<f32>(0.9, 0.45, 0.9), 0.06), M_RUNESTONE));
    return res;
}

// The glowing rune on stone k at local q (metres, negative inside).
fn stone_rune(q: vec3<f32>, k: f32) -> f32 {
    let h = stone_h(k);
    let kk = i32(((k % 24.0) + 24.0) % 24.0);
    let idx = (kk * 7) % 24;
    return rune(idx, vec2<f32>(q.x, q.y - h * 0.62) / 0.75) * 0.75;
}

// ---------------------------------------------------------------- dispatch

fn map(p: vec3<f32>) -> vec2<f32> {
    let s = scene_id();
    if (s == 0) { return map_wayfinder(p); }
    if (s == 1) { return map_helm(p); }
    if (s == 2) { return map_bifrost(p); }
    if (s == 3) { return map_hall(p); }
    return map_ragnarok(p);
}

// Some materials depend on where on the shape the hit is (the carved
// channels glow, a stone's rune burns).
fn refine(p: vec3<f32>, m: f32) -> f32 {
    let s = scene_id();
    if (s == 0 && m == M_OBSIDIAN) {
        let q = disk_local(p);
        if (length(q) < 2.3) {
            let g = glyph(stave_layer(), q.xy / DISK_GLYPH) * DISK_GLYPH;
            if (g < 0.004 && abs(q.z) < DISK_H - 0.01) { return M_CHANNEL; }
        }
    }
    if (s == 1 && m == M_DARKSTEEL) {
        var c = p - HELM_C;
        let cxy = rot2(c.xy, -u.anim.w);
        let g = glyph(stave_layer(), cxy / 0.9) * 0.9;
        if (g < 0.004 && abs(c.z) < 0.06) { return M_CHANNEL; }
    }
    if (s == 1 && m == M_STEEL) {
        let r2 = ring_local(p - HELM_C, 2);
        let th = atan2(r2.y, r2.x);
        let lq = vec2<f32>(cos(th), sin(th)) * (0.8 + r2.z * 0.4);
        if (glyph(L_RING, lq) * 2.6 < 0.004 && length(r2.xy) < RING_R.z + 0.045) { return M_CHANNEL; }
    }
    if (s == 2 && m == M_STELE) {
        let q = p - STELE_C;
        if (stele_carve(p) < 0.004 && q.z < STELE_B.z - 0.01) { return M_STELEGLOW; }
    }
    if (s == 4 && m == M_RUNESTONE) {
        let a = atan2(p.z, p.x);
        let k = floor(a / (TAU / f32(STONES)) + 0.5);
        let q = stone_local(p, k);
        if (abs(q.z) > 0.12 && length(p.xz) > 2.0) {
            if (stone_rune(q, k) < 0.03) { return M_RUNEGLOW; }
        }
        if (length(p.xz) < 1.5 && p.y > 0.6) {
            let g = glyph(L_VALKNUT, p.xz / 0.8) * 0.8;
            if (g < 0.01) { return M_RUNEGLOW; }
        }
    }
    return m;
}
