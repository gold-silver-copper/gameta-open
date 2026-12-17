// Scene 10: geschuetzturm. A naval twin turret in cross-section, cut at
// its centre line: the magazine at the bottom, the barbette and its decks,
// the hoist bringing a shell and two bag charges up its trunk, the chain
// rammer pushing them into the open breech, the screw block swinging shut,
// both guns elevating together, the flash and the recoil.

// Where everything is this frame.
var<private> w10_hoist: f32;  // the cage's height (its shell tier)
var<private> w10_ram: vec2f;  // the shell's and the charges' push (0..1)
var<private> w10_rh: f32;     // the rammer head's travel
var<private> w10_close: f32;  // the breech block: 0 open, 1 shut
var<private> w10_el: f32;     // elevation
var<private> w10_rec: f32;    // recoil
var<private> w10_fl: f32;     // the flash
var<private> w10_fired: f32;

const W10_GX: f32 = 1.05;
const W10_TY: f32 = 1.35;
const W10_TZ: f32 = 0.8;
const W10_HZ: f32 = -2.05;    // the hoist trunk
const W10_PUSH: f32 = 2.1;
const W10_PUSH_S: f32 = 3.4;

fn w10_ss(a: f32, b: f32, x: f32) -> f32 { return smoothstep(a, b, x); }

fn w10_setup() {
    let nb = max(4.0 * floor(LEN * 125.0 / 60.0 / 4.0), 24.0);
    let b = B * 28.0 / nb;
    w10_hoist = mix(-7.6, W10_TY, w10_ss(0.0, 8.0, b)) + 0.45 * w10_ss(12.5, 13.5, b) - 9.4 * w10_ss(18.0, 25.0, b);
    w10_ram = vec2f(w10_ss(8.5, 11.0, b), w10_ss(13.6, 16.0, b));
    w10_rh = W10_PUSH_S * w10_ram.x * (1.0 - w10_ss(11.0, 12.3, b)) + W10_PUSH * w10_ram.y * (1.0 - w10_ss(16.0, 17.5, b));
    w10_close = w10_ss(17.2, 18.8, b);
    w10_el = 0.32 * w10_ss(19.0, 23.0, b) * (1.0 - w10_ss(27.5, 31.0, b));
    let tf = b - 24.0;
    w10_fired = step(0.0, tf);
    w10_rec = select(0.0, select(1.0 - w10_ss(0.5, 3.0, tf), tf / 0.15, tf < 0.15), tf > 0.0) * 1.1;
    w10_fl = select(0.0, exp(-tf * 2.5), tf > 0.0);
}

// A shell along +z, its base at z = 0.
fn w10_shell(q: vec3f) -> vec2f {
    let rr = length(q.xy);
    let body = max(rr - 0.16, abs(q.z - 0.45) - 0.45);
    let k = clamp((q.z - 0.9) / 0.5, 0.0, 1.0);
    let nose = max(rr - 0.16 * sqrt(1.0 - k * k), abs(q.z - 1.15) - 0.25);
    var r = U2(min(body, nose * 0.8), 6.0);
    r = un(r, U2(max(rr - 0.168, abs(q.z - 0.12) - 0.05), 5.0));
    r = un(r, U2(max(rr - 0.163, abs(q.z - 0.95) - 0.06), 1.0));
    return r;
}

// Two bag charges in a row, along +z from z = 0.
fn w10_bags(q: vec3f) -> f32 {
    let a = sd_rbox(q - vec3f(0.0, 0.0, 0.32), vec3f(0.15, 0.15, 0.3), 0.07);
    return min(a, sd_rbox(q - vec3f(0.0, 0.0, 0.98), vec3f(0.15, 0.15, 0.3), 0.07));
}

// One gun, its loading and its hoist, at x = +W10_GX (q mirrored).
fn w10_gun(q: vec3f, cut: bool) -> vec2f {
    let gq = q - vec3f(W10_GX, W10_TY, W10_TZ);
    let lyz = rot2(w10_el) * gq.yz;
    let cr = vec3f(gq.x, lyz);  // the cradle's frame
    let g = cr + vec3f(0.0, 0.0, w10_rec); // the gun's, recoiling
    var r = U2(1e5, 0.0);
    // the cradle with its trunnions and the recoil cylinders above
    var cradle = max(abs(length(cr.xy) - 0.66) - 0.06, abs(cr.z - 0.6) - 0.9);
    cradle = min(cradle, max(length(cr.yz) - 0.18, abs(cr.x) - 0.9));
    let rcyl = max(length(vec2f(abs(cr.x) - 0.32, cr.y - 0.75)) - 0.14, abs(cr.z - 0.3) - 1.4);
    cradle = min(cradle, rcyl);
    r = un(r, U2(cradle, 0.0));
    let rod = max(length(vec2f(abs(g.x) - 0.32, g.y - 0.75)) - 0.06, abs(g.z + 1.0) - 0.15 - w10_rec * 0.0);
    r = un(r, U2(min(rod, max(length(vec2f(abs(g.x) - 0.32, g.y - 0.75)) - 0.07, max(-g.z - 1.25, g.z + 1.5 - w10_rec))), 7.0));
    // the barrel: breech ring, tapering chase, muzzle swell; the bore
    let rr = length(g.xy);
    let tz = clamp((g.z - 0.6) / 8.4, 0.0, 1.0);
    var gun = max(rr - mix(0.44, 0.24, tz), abs(g.z - 3.8) - 5.2);
    gun = min(gun, max(rr - 0.62, abs(g.z + 0.9) - 0.55));
    gun = min(gun, max(rr - 0.29, abs(g.z - 8.75) - 0.25));
    gun = max(gun, -max(rr - 0.18, -g.z - 1.2));
    gun = max(gun, -max(rr - 0.2, abs(g.z + 0.8) - 0.65));
    var gm = 0.0;
    if (cut) {
        // cut away the near half (+x, towards the camera) of the breech end
        let c = -max(-g.x, g.z - 1.5);
        gm = select(0.0, 3.0, c > gun - 0.004);
        gun = max(gun, c);
    }
    r = un(r, U2(gun, gm));
    // the screw block on its hinge, swung open to +x
    let hz = g - vec3f(0.36, 0.0, -1.45);
    let sw = (1.0 - w10_close) * 1.65;
    let bxz = rot2(-sw) * hz.xz;
    let bq = vec3f(bxz.x + 0.36, hz.y, bxz.y + 0.2);
    var blk = max(length(bq.xy) - 0.195, abs(bq.z) - 0.2);
    let thr = abs(fract(bq.z / 0.05) - 0.5) * 0.05;
    blk = max(blk, -max(0.012 - thr, -(length(bq.xy) - 0.18)));
    let carrier = sd_box(vec3f(bxz.x + 0.18, hz.y, bxz.y - 0.03), vec3f(0.2, 0.12, 0.03));
    r = un(r, U2(min(blk, carrier), 7.0));
    // the shell and charges: in the cage, then pushed, then riding the gun
    if (w10_fired < 0.5) {
        let z0 = W10_HZ - 0.7;
        var sq = vec3f(gq.x, q.y - w10_hoist, q.z - z0 - W10_PUSH_S * w10_ram.x);
        if (w10_ram.x > 0.999) { sq = g + vec3f(0.0, 0.0, 0.15); }
        r = un(r, w10_shell(sq));
        var cq = vec3f(gq.x, q.y - w10_hoist + 0.45, q.z - z0 - W10_PUSH * w10_ram.y);
        if (w10_ram.y > 0.999) { cq = g + vec3f(0.0, 0.0, 1.45); }
        r = un(r, U2(w10_bags(cq), 3.0));
    }
    // the cage: a frame with two tiers, its hoist cables
    let cq2 = vec3f(gq.x, q.y - w10_hoist + 0.2, q.z - W10_HZ);
    let fr = sd_box(cq2, vec3f(0.26, 0.5, 0.78));
    let frame = max(max(fr, -sd_box(cq2, vec3f(0.3, 0.44, 0.72))), -sd_box(cq2, vec3f(0.2, 0.6, 0.72)));
    let tier = min(sd_box(cq2 - vec3f(0.0, 0.02, 0.0), vec3f(0.24, 0.02, 0.76)), sd_box(cq2 + vec3f(0.0, 0.43, 0.0), vec3f(0.24, 0.02, 0.76)));
    r = un(r, U2(min(frame, tier), 0.0));
    let cable = length(vec2f(abs(gq.x) - 0.2, q.z - W10_HZ)) - 0.025;
    r = un(r, U2(max(cable, max(-(q.y - w10_hoist - 0.3), q.y - 3.0)), 2.0));
    // the chain rammer behind the loading position
    let rz = W10_HZ - 0.72 + w10_rh;
    let rq = vec3f(gq.x, q.y - W10_TY, q.z);
    let head = sd_rbox(rq - vec3f(0.0, 0.0, rz - 0.08), vec3f(0.16, 0.16, 0.08), 0.03);
    let lk = rq.z - 0.12 * floor(rq.z / 0.12) - 0.06;
    let chain = max(sd_box(vec3f(rq.x, rq.y, lk), vec3f(0.07, 0.06, 0.05)), max(rq.z - rz + 0.15, -rq.z - 3.25));
    r = un(r, U2(min(head, chain), 1.0));
    let rbox = sd_rbox(rq - vec3f(0.0, -0.1, -3.45), vec3f(0.3, 0.35, 0.25), 0.04);
    r = un(r, U2(rbox, 2.0));
    return r;
}

fn map_10(p: vec3f) -> vec2f {
    let cut = -p.x; // structure left of the centre line is cut away
    var r = U2(1e5, 0.0);
    // the gunhouse: armour, sloped face, gun ports
    let gh = sd_box(p - vec3f(0.0, 1.6, 0.0), vec3f(3.3, 1.9, 3.8));
    if (gh < 3.0 || p.y > 0.0) {
        var house = sd_rbox(p - vec3f(0.0, 1.55, -0.2), vec3f(3.0, 1.55, 3.2), 0.12);
        house = max(house, dot(p - vec3f(0.0, 2.2, 2.6), normalize(vec3f(0.0, 0.6, 0.8))));
        house = max(abs(house + 0.15) - 0.15, -p.y + 0.0);
        let port = max(length(vec2f(abs(p.x) - W10_GX, (p.y - W10_TY) * 0.6)) - 0.5, -(p.z - 1.5));
        house = max(house, -port);
        r = un(r, U2(max(house, cut), select(6.0, 3.0, cut > house - 0.004)));
        let floor0 = sd_box(p - vec3f(0.0, 0.05, -0.2), vec3f(3.0, 0.05, 3.2));
        let fl = max(floor0, -sd_box(vec3f(abs(p.x) - W10_GX, p.y, p.z - W10_HZ), vec3f(0.35, 0.3, 0.85)));
        r = un(r, U2(max(fl, cut), select(0.0, 3.0, cut > fl - 0.004)));
    } else {
        r = un(r, U2(gh, 6.0));
    }
    // the barbette and the decks it passes through
    var barb = max(abs(length(p.xz) - 3.0) - 0.22, abs(p.y + 4.3) - 4.3);
    let dy = p.y + 3.0 * clamp(round(-p.y / 3.0), 0.0, 2.0);
    let deck = max(max(abs(dy) - 0.09, max(abs(p.x) - 9.0, abs(p.z) - 6.0)), -(length(p.xz) - 3.22));
    barb = min(barb, deck);
    r = un(r, U2(max(barb, cut), select(6.0, 3.0, cut > barb - 0.004)));
    // the hoist trunks from the magazine up
    let tq = vec3f(abs(p.x) - W10_GX, p.y + 3.6, p.z - W10_HZ);
    var trunk = max(sd_box(tq, vec3f(0.36, 4.5, 0.88)), -sd_box(tq, vec3f(0.3, 4.7, 0.82)));
    r = un(r, U2(max(trunk, cut), select(2.0, 3.0, cut > trunk - 0.004)));
    // the magazine: a floor, and shells standing in racks behind
    let mag = max(abs(p.y + 8.7) - 0.1, max(abs(p.x) - 9.0, abs(p.z) - 6.0));
    r = un(r, U2(max(mag, cut), select(6.0, 3.0, cut > mag - 0.004)));
    let rq = vec3f(p.x - 0.45 * clamp(round(p.x / 0.45), 1.0, 12.0), p.y + 7.9, p.z - 0.45 * clamp(round(p.z / 0.45), 8.0, 12.0));
    let rkb = sd_box(p - vec3f(2.925, -7.9, 4.5), vec3f(2.65, 0.72, 1.08));
    if (rkb > 0.1) {
        r = un(r, U2(rkb, 6.0));
    } else {
        let k = clamp((rq.y - 0.3) / 0.4, 0.0, 1.0);
        let sh = max(length(rq.xz) - 0.16 * sqrt(1.0 - k * k), abs(rq.y) - 0.7);
        r = un(r, U2(sh * 0.8, 6.0));
        r = un(r, U2(max(length(rq.xz) - 0.168, abs(rq.y + 0.55) - 0.04), 5.0));
    }
    // the guns and their loading gear, the left one cut open
    let gb = sd_box(vec3f(abs(p.x) - W10_GX, p.y - 0.0, p.z - 2.0), vec3f(1.0, 9.5, 8.0));
    if (gb < 0.3) {
        let left = p.x < 0.0;
        r = un(r, w10_gun(vec3f(abs(p.x), p.y, p.z), left));
    } else {
        r = un(r, U2(gb, 0.0));
    }
    // the flash at the muzzles
    if (w10_fl > 0.02) {
        let m = vec3f(W10_GX, W10_TY, W10_TZ) + vec3f(0.0, sin(w10_el), cos(w10_el)) * (9.1 - w10_rec);
        let ax = vec3f(0.0, sin(w10_el), cos(w10_el));
        let fq = vec3f(abs(p.x), p.y, p.z) - m;
        let len = 1.0 + 4.5 * (1.0 - w10_fl * w10_fl);
        // the flame: a glowing spindle along the bore, and a ring of side jets
        let h = clamp(dot(fq, ax) / len, 0.0, 1.0);
        // h * (2 - h) swells fast like sqrt(h) but with a finite slope, and
        // the distance is divided by that slope, so rays don't leap past the muzzle
        let a = 0.25 + 0.9 * w10_fl;
        let rad = a * sin(PI * h * (2.0 - h)) + 0.05;
        let k = 1.0 + 2.0 * PI * a * w10_fl / len;
        let flame = (length(fq - ax * h * len) - rad * w10_fl) / k;
        let jet = sd_torus(vec3f(fq.x, dot(fq, ax) - 0.3, fq.z * ax.y - fq.y * ax.z), 0.5 * w10_fl, 0.12 * w10_fl);
        r = un(r, U2(min(flame, jet) * 0.8, 8.0));
    }
    // then the smoke, rolling forward and up
    let sm = 1.0 - w10_fl;
    if (w10_fired > 0.5 && sm > 0.3) {
        let ax = vec3f(0.0, sin(w10_el), cos(w10_el));
        let m = vec3f(W10_GX, W10_TY, W10_TZ) + ax * 9.1;
        let sq = vec3f(abs(p.x), p.y, p.z) - m - ax * (2.0 + 3.0 * sm) - vec3f(0.0, 1.2 * sm, 0.0);
        let wob = 0.12 * sin(sq.x * 5.0 + sq.y * 4.0 + T) * sin(sq.z * 4.0 - T);
        let puff = smin(length(sq) - 1.1 * sm, length(sq - ax * 1.2 + vec3f(0.0, 0.3, 0.0)) - 0.8 * sm, 0.5) + wob;
        r = un(r, U2(puff * 0.7, 6.0));
    }
    return r;
}

fn look_10() -> Look {
    w10_setup();
    let nb = max(4.0 * floor(LEN * 125.0 / 60.0 / 4.0), 24.0);
    let b = B * 28.0 / nb;
    let up = smoothstep(0.0, 9.0, b);
    let ey = mix(-7.2, 1.6, up) + 3.2 * smoothstep(17.0, 26.0, b);
    let at = vec3f(0.6, mix(-7.6, 1.2, up) + 0.4 * smoothstep(17.0, 26.0, b), mix(-1.5, 0.2, up) + 2.0 * smoothstep(17.0, 26.0, b));
    let d = mix(7.5, 13.0, smoothstep(6.0, 26.0, b));
    let eye = vec3f(-d * 0.88, ey, at.z - d * 0.5);
    var l = look_default(eye, at);
    l.fov = 0.95;
    l.key = normalize(vec3f(-0.6, 0.8, -0.3));
    l.key_col = vec3f(1.0, 0.96, 0.9) * 1.35;
    return l;
}
