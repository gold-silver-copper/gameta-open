// Scene 02: uhrwerk. A fine movement: a striped brass three-quarter plate,
// ruby jewels in gold chatons held by blued screws, ratchet and crown
// wheel, and a flying tourbillon turning once a bar; inside it the balance
// swings a half beat a beat and the escape wheel ticks.

const S02_C: vec3<f32> = vec3<f32>(1.2, 0.0, 1.0); // the tourbillon's axis
var<private> s02_cage: f32;
var<private> s02_bal: f32;
var<private> s02_esc: f32;
var<private> s02_fork: f32;

fn s02_setup() {
    s02_cage = BAR * TAU;
    // the balance: one vibration a beat
    s02_bal = 2.2 * sin(B * PI);
    // the escape wheel: half a tooth a beat, a sharp tick and a recoil
    let f = fract(B);
    let tick = smoothstep(0.0, 0.08, f) - 0.12 * exp(-f * 30.0) * step(0.02, f);
    s02_esc = -(floor(B) + tick) * TAU / 30.0;
    s02_fork = 0.16 * clamp(sin(B * PI) * 5.0, -1.0, 1.0);
}

// A screw head with its slot, axis y, lying on y = 0.
fn s02_screw(q: vec3<f32>, r: f32, a: f32) -> f32 {
    let head = sd_cyl(q - vec3<f32>(0.0, r * 0.35, 0.0), r, r * 0.35) - r * 0.08;
    let sq = rot2(a) * q.xz;
    let slot = sd_box(vec3<f32>(sq.x, q.y - r * 0.8, sq.y), vec3<f32>(r * 1.2, r * 0.4, r * 0.14));
    return max(head, -slot);
}

// A ruby jewel in a gold chaton, three blued screws round it.
fn s02_jewel(q: vec3<f32>, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    let chaton = sd_cyl(q - vec3<f32>(0.0, 0.02, 0.0), 0.15, 0.02) - 0.008;
    res = un(res, U2(max(chaton, -(length(q.xz) - 0.085)), 5.0));
    let ruby = max(length(q - vec3<f32>(0.0, -0.02, 0.0)) - 0.085, -(length(q.xz) - 0.014));
    res = un(res, U2(ruby, 3.0));
    let s = sector(q.xz, 3.0) - vec2<f32>(0.215, 0.0);
    res = un(res, U2(s02_screw(vec3<f32>(s.x, q.y, s.y), 0.04, 0.7), 2.0));
    return res;
}

fn s02_tourbillon(p: vec3<f32>, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    var q = p - S02_C;
    q = vec3<f32>(rot2(s02_cage) * q.xz, q.y).xzy;
    // the cage: two rings, three pillars, a three-armed bridge
    let rr = length(q.xz);
    let rings = min(sd_torus(q - vec3<f32>(0.0, -0.3, 0.0), 0.86, 0.035), sd_torus(q - vec3<f32>(0.0, 0.3, 0.0), 0.86, 0.03));
    let s3 = sector(q.xz, 3.0);
    let pillar = max(length(s3 - vec2<f32>(0.86, 0.0)) - 0.035, abs(q.y) - 0.3);
    let arm = sd_rbox(vec3<f32>(s3.x - 0.45, q.y - 0.32, s3.y), vec3<f32>(0.42, 0.018, 0.04 + 0.025 * (1.0 - s3.x)), 0.012);
    let hub = sd_cyl(q - vec3<f32>(0.0, 0.32, 0.0), 0.13, 0.03) - 0.01;
    res = un(res, U2(min(min(rings, pillar), min(arm, hub)), 7.0));
    res = un(res, U2(length(q - vec3<f32>(0.0, 0.33, 0.0)) - 0.06, 3.0));
    // the lower bridge under the cage, steel
    let low = sd_rbox(vec3<f32>(s3.x - 0.45, q.y + 0.34, s3.y), vec3<f32>(0.42, 0.015, 0.05), 0.01);
    res = un(res, U2(low, 7.0));
    // the balance: rim, cross arms, timing screws, swinging
    let bq = vec3<f32>(rot2(s02_bal) * q.xz, q.y).xzy - vec3<f32>(0.0, 0.1, 0.0);
    let rim = sd_rbox(vec3<f32>(rr - 0.5, bq.y, 0.0), vec3<f32>(0.035, 0.028, 1.0), 0.01);
    let s2 = sector(bq.xz, 2.0);
    let cross = sd_box(vec3<f32>(s2.x - 0.25, bq.y, s2.y), vec3<f32>(0.25, 0.012, 0.022));
    let s8 = sector(bq.xz, 8.0);
    let tscrew = length(vec3<f32>(s8.x - 0.55, bq.y, s8.y)) - 0.028;
    res = un(res, U2(min(min(rim, cross), tscrew), 1.0));
    // the hairspring breathing with the balance
    let ang = atan2(bq.z, bq.x);
    let sp = 0.032;
    let k = (rr - 0.08) / sp - ang / TAU + s02_bal * 0.04;
    let hs = max(max((abs(fract(k) - 0.5) * sp - 0.0035) * 0.8, abs(bq.y + 0.06) - 0.012), max(rr - 0.36, 0.09 - rr));
    res = un(res, U2(hs, 0.0));
    let staff = sd_cyl(bq, 0.035, 0.2);
    res = un(res, U2(staff, 7.0));
    // the escape wheel and the pallet fork
    let eq = q - vec3<f32>(0.64, -0.16, 0.0);
    let ew = sd_gear(eq, 15.0, 0.19, 0.018, s02_esc);
    res = un(res, U2(min(ew, sd_cyl(eq, 0.03, 0.2)), 0.0));
    var fq = q - vec3<f32>(0.3, -0.1, 0.0);
    fq = vec3<f32>(rot2(s02_fork) * fq.xz, fq.y).xzy;
    let fork = min(sd_box(fq - vec3<f32>(0.08, 0.0, 0.0), vec3<f32>(0.18, 0.012, 0.02)),
        sd_box(vec3<f32>(fq.x - 0.22, fq.y, abs(fq.z) - 0.07), vec3<f32>(0.03, 0.012, 0.07)));
    res = un(res, U2(fork, 0.0));
    let pallets = sd_box(vec3<f32>(fq.x - 0.26, fq.y, abs(fq.z) - 0.13), vec3<f32>(0.02, 0.014, 0.02));
    res = un(res, U2(pallets, 3.0));
    return res;
}

fn map_02(p: vec3<f32>) -> vec2<f32> {
    // the lower plate, frosted, under the openings
    var res = U2(sd_cyl(p - vec3<f32>(0.0, -0.62, 0.0), 3.1, 0.1) - 0.02, 1.0);
    // the three-quarter plate: Glashuette stripes as fine ribs on its face
    let sd = dot(p.xz, vec2<f32>(0.6, 0.8)) / 0.26;
    let sv = abs(fract(sd) - 0.5) * 2.0;
    let rib = 0.006 * (1.0 - sv * sv);
    var plate = sd_cyl(p - vec3<f32>(0.0, -0.12, 0.0), 3.0, 0.12 + rib) - 0.015;
    plate = max(plate, -(length(p.xz - S02_C.xz) - 1.02));
    res = un(res, U2(plate, 1.0));
    if (p.y > 0.75) {
        return un(res, U2(p.y - 0.7, 1.0));
    }
    // the tourbillon in its aperture
    if (length(p - S02_C) < 1.15 + res.x) {
        res = s02_tourbillon(p, res);
    }
    // jewels
    var jp = array<vec2<f32>, 6>(vec2<f32>(-0.3, 0.95), vec2<f32>(0.75, -0.6), vec2<f32>(-2.0, 0.6),
        vec2<f32>(1.6, -1.4), vec2<f32>(-0.6, 2.1), vec2<f32>(2.45, -0.25));
    for (var i = 0; i < 6; i++) {
        let q = p - vec3<f32>(jp[i].x, 0.0, jp[i].y);
        if (length(q) - 0.3 < res.x) {
            res = s02_jewel(q, res);
        }
    }
    // the ratchet wheel and the crown wheel, steel, on the plate
    let ra = -BAR * TAU / 60.0;
    let rq = p - vec3<f32>(-1.1, 0.05, -0.9);
    if (length(rq) - 0.95 < res.x) {
        res = un(res, U2(sd_gear(rq, 60.0, 0.85, 0.04, ra), 7.0));
        res = un(res, U2(s02_screw(rq - vec3<f32>(0.0, 0.04, 0.0), 0.16, 0.3), 7.0));
    }
    let dir = 0.9;
    let cc = vec3<f32>(-1.1 + cos(dir) * 1.27, 0.05, -0.9 + sin(dir) * 1.27);
    let cq = p - cc;
    if (length(cq) - 0.52 < res.x) {
        let rc = -ra * 60.0 / 30.0 - dir * 3.0 + PI / 30.0 + PI;
        res = un(res, U2(sd_gear(cq, 30.0, 0.42, 0.04, rc), 7.0));
        res = un(res, U2(s02_screw(cq - vec3<f32>(0.0, 0.04, 0.0), 0.09, 1.2), 7.0));
    }
    // plate screws, blued
    var sp = array<vec2<f32>, 4>(vec2<f32>(-2.5, -0.9), vec2<f32>(0.2, -2.5), vec2<f32>(-1.6, 2.1), vec2<f32>(2.6, 0.9));
    for (var i = 0; i < 4; i++) {
        let q = p - vec3<f32>(sp[i].x, 0.0, sp[i].y);
        if (length(q) - 0.2 < res.x) {
            res = un(res, U2(s02_screw(q, 0.11, f32(i) * 1.3), 2.0));
        }
    }
    return res;
}

fn look_02() -> Look {
    s02_setup();
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(-0.9, 0.1, k);
    let r = mix(4.4, 2.5, smoothstep(0.0, 1.0, k));
    let at = S02_C + vec3<f32>(-0.4 * (1.0 - k), 0.0, -0.1);
    let eye = at + vec3<f32>(-sin(a) * r, r * 0.75, -cos(a) * r);
    var l = look_default(eye, at);
    l.fov = 0.7;
    l.top = vec3<f32>(0.1, 0.085, 0.07);
    l.bottom = vec3<f32>(0.01, 0.008, 0.006);
    l.key = normalize(vec3<f32>(0.5, 0.8, 0.45));
    l.key_col = vec3<f32>(1.0, 0.92, 0.8) * 1.1;
    return l;
}
