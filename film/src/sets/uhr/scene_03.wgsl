// Scene 03: hemmung. The Swiss lever escapement up close: the escape wheel
// with its club teeth, the pallet fork with two ruby pallet stones, and the
// balance's roller with its impulse jewel. The fork follows the jewel while
// it is in the notch: the lock lifts, the tooth gives impulse along the
// stone, drops, and the other stone locks; once a beat.
//
// The parts (u03_wheel, u03_fork, u04_balance) and the timing (u03_time)
// are shared by the other scenes. Frame: escape wheel at the origin, axis y,
// the fork's pivot at x = U03_D, the balance at x = U03_BX.

const U03_R: f32 = 0.5;     // escape wheel tip radius
const U03_D: f32 = 0.58;    // fork pivot (tangent locking)
const U03_LF: f32 = 0.55;   // fork length, pivot to notch
const U03_RR: f32 = 0.1;    // impulse jewel radius on the roller
const U03_BX: f32 = 1.23;   // balance centre: D + LF + RR
const U03_FA: f32 = 0.15;   // fork lift to the banking

var<private> u03_bal: f32;  // balance angle
var<private> u03_fk: f32;   // fork angle
var<private> u03_esc: f32;  // escape wheel angle

// The escapement's state at beat b: balance, fork, escape wheel.
fn u03_time(b: f32) {
    u03_bal = -2.6 * sin(b * PI);
    u03_fk = clamp(-asin(clamp(U03_RR * sin(u03_bal) / U03_LF, -1.0, 1.0)), -U03_FA, U03_FA);
    let k = round(b);
    let sg = select(-1.0, 1.0, k % 2.0 == 0.0);
    let pr = (u03_fk * sg + U03_FA) / (2.0 * U03_FA);
    // the tooth slides the impulse face, drops, and recoils a hair
    let st = smoothstep(0.35, 0.95, pr) + 0.06 * smoothstep(0.95, 1.0, pr) * (1.0 - smoothstep(0.98, 1.0, pr));
    u03_esc = radians(35.0) - radians(12.0) * (k - 1.0 + st);
}

// The escape wheel, turned by a: rim, five spokes, fifteen club teeth.
fn u03_wheel(q: vec3<f32>, a: f32) -> f32 {
    let v = rot2(-a) * q.xz;
    let rr = length(v);
    let s = sector(v, 15.0);
    // a finger leaning back against the turn, a club at its tip
    var t = rot2(-0.55) * (s - vec2<f32>(0.36, 0.0));
    let fing = sd_box(vec3<f32>(t.x - 0.075, 0.0, t.y), vec3<f32>(0.085, 1.0, 0.018));
    let club = sd_box(vec3<f32>(t.x - 0.145, 0.0, t.y + 0.012), vec3<f32>(0.022, 1.0, 0.024));
    var d2 = max(min(fing, club), rr - U03_R);
    d2 = min(d2, abs(rr - 0.34) - 0.03);
    let s5 = sector(v, 5.0);
    d2 = min(d2, max(abs(s5.y) - 0.022, rr - 0.33));
    d2 = min(d2, rr - 0.07);
    d2 = max(d2, 0.025 - rr);
    return max(d2, abs(q.y) - 0.025);
}

// The pallet fork, pivot at the origin, turned by phi. Returns the steel
// and the rubies.
fn u03_fork(q: vec3<f32>, phi: f32) -> vec2<f32> {
    let v = rot2(-phi) * q.xz;
    let y = q.y - 0.05;
    // the anchor: two arms to the stones, the lever to the notch
    let s1 = vec2<f32>(-0.147, 0.25);
    let s2 = vec2<f32>(-0.147, -0.25);
    let a1 = length(v - s1 * clamp(dot(v, s1) / dot(s1, s1), 0.0, 0.85)) - 0.03;
    let a2 = length(v - s2 * clamp(dot(v, s2) / dot(s2, s2), 0.0, 0.85)) - 0.03;
    let lv = vec2<f32>(U03_LF - 0.06, 0.0);
    let lev = length(v - lv * clamp(dot(v, lv) / dot(lv, lv), 0.0, 1.0)) - 0.018 - 0.012 * (1.0 - clamp(v.x / 0.5, 0.0, 1.0));
    let horn = sd_box(vec3<f32>(v.x - U03_LF + 0.01, 0.0, abs(v.y) - 0.042), vec3<f32>(0.05, 1.0, 0.014));
    let hub = length(v) - 0.05;
    var steel = min(min(a1, a2), min(lev, min(horn, hub)));
    steel = max(steel, abs(y) - 0.018);
    steel = max(steel, -(length(v) - 0.015));
    // the guard dart under the notch and the arbor
    steel = min(steel, sd_cyl(vec3<f32>(v.x, q.y - 0.05, v.y), 0.015, 0.09));
    // the two ruby stones, each pointing at the wheel's centre
    let wc = vec2<f32>(-U03_D, 0.0);
    let d1 = normalize(wc - s1);
    let d2 = normalize(wc - s2);
    let c1 = s1 + d1 * (-0.005 - 0.045);
    let c2 = s2 + d2 * (-0.005 - 0.045);
    let l1 = vec2<f32>(dot(v - c1, d1), dot(v - c1, vec2<f32>(-d1.y, d1.x)));
    let l2 = vec2<f32>(dot(v - c2, d2), dot(v - c2, vec2<f32>(-d2.y, d2.x)));
    let r1 = sd_box(vec3<f32>(l1.x, q.y - 0.01, l1.y), vec3<f32>(0.07, 0.03, 0.022));
    let r2 = sd_box(vec3<f32>(l2.x, q.y - 0.01, l2.y), vec3<f32>(0.07, 0.03, 0.022));
    return un(U2(steel, 0.0), U2(min(r1, r2), 3.0));
}

// The escapement assembled: wheel, fork, balance; q in the wheel's frame.
fn u03_esc_all(q: vec3<f32>, res0: vec2<f32>, hair: bool) -> vec2<f32> {
    var res = res0;
    if (length(q.xz) - U03_R - 0.03 < res.x) {
        res = un(res, U2(u03_wheel(q, u03_esc), 1.0));
        res = un(res, U2(sd_cyl(q - vec3<f32>(0.0, 0.0, 0.0), 0.028, 0.12), 7.0));
    }
    let fq = q - vec3<f32>(U03_D, 0.0, 0.0);
    if (length(fq.xz - vec2<f32>(0.15, 0.0)) - 0.5 < res.x) {
        res = un(res, u03_fork(fq, u03_fk));
    }
    let bq = q - vec3<f32>(U03_BX, 0.0, 0.0);
    if (length(bq.xz) - 0.66 < res.x) {
        res = u04_balance(bq, u03_bal, res, hair);
    }
    return res;
}

fn map_03(p: vec3<f32>) -> vec2<f32> {
    // the pillar plate, perlage: overlapping circular grain
    var res = U2(p.y + 0.12 + u03_perlage(p.xz), 0.0);
    if (p.y > 0.65) { return un(res, U2(p.y - 0.55, 0.0)); }
    // the banking pins either side of the lever
    let bp = vec3<f32>(p.x - U03_D - 0.36, p.y, abs(p.z) - 0.1);
    res = un(res, U2(sd_cyl(bp, 0.018, 0.1), 7.0));
    res = u03_esc_all(p, res, true);
    // the jewelled bridge foot for the fork, a gold chaton
    let jq = p - vec3<f32>(U03_D, -0.1, 0.0);
    if (length(jq) - 0.15 < res.x) {
        res = un(res, U2(max(sd_cyl(jq, 0.08, 0.02), -(length(jq.xz) - 0.04)), 5.0));
        res = un(res, U2(length(jq) - 0.045, 3.0));
    }
    return res;
}

fn look_03() -> Look {
    u03_time(B);
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(0.4, -0.5, k);
    let r = mix(1.35, 1.05, k);
    let at = vec3<f32>(0.4, 0.0, 0.05);
    let eye = at + vec3<f32>(sin(a) * r * 0.5, r, -cos(a) * r);
    var l = look_default(eye, at);
    l.fov = 0.75;
    l.top = vec3<f32>(0.08, 0.07, 0.06);
    l.bottom = vec3<f32>(0.006);
    l.key = normalize(vec3<f32>(-0.4, 0.85, -0.35));
    l.key_col = vec3<f32>(1.0, 0.94, 0.85) * 1.15;
    return l;
}

// Perlage: big overlapping spots, each a soft dish; low in frequency so
// it reads at half resolution, not as grain.
fn u03_perlage(xz: vec2<f32>) -> f32 {
    let c = round(xz / 0.32);
    let o = xz - c * 0.32;
    let o2 = xz - (round(xz / 0.32 - 0.5) + 0.5) * 0.32;
    let l = min(length(o), length(o2) * 1.1);
    return 0.0015 * cos(l * 22.0) * smoothstep(0.2, 0.05, l);
}
