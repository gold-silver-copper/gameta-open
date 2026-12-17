// Scene 10: klappen. A wing section, its cut end red: a thick cambered
// aerofoil in three pieces. The leading-edge slat runs out on its curved
// tracks, forward and down; the slotted flap rolls aft on its carriage
// and turns down, first to take-off, then to landing on the beat. Blue
// airflow lines follow the surfaces over and under; once the slots open,
// air from below runs through them and over the next piece. Chord x
// (flow +x), up y, span z.

var<private> l10_s: f32; // slat out 0..1
var<private> l10_f: f32; // flap out 0..1
var<private> l10_sa: f32; // slat turned about its track centre
var<private> l10_fa: f32; // flap turned down
var<private> l10_off: vec2f; // flap carried aft and down
var<private> l10_pt: array<vec2f, 70>; // flow lines, ten points a line
var<private> l10_n: array<i32, 7>; // points in each line, 0 when hidden

const L10_C: f32 = 3.0; // chord, nose at x = -1.5
const L10_G: f32 = 0.025; // the gap round slat and flap
const L10_CC: vec2f = vec2f(-1.0, -0.05); // the main piece's nose circle
const L10_RC: f32 = 0.3;
const L10_CS: vec2f = vec2f(-0.4, -1.1); // the slat tracks' centre
const L10_CF: vec2f = vec2f(0.72, 0.06); // the flap's nose circle
const L10_RF: f32 = 0.11;
const L10_XSE: f32 = 1.05; // where the shroud over the flap ends

// the section at x: camber line and half thickness (a NACA 4414-like foil)
fn l10_ys(x: f32) -> vec2f {
    let u = clamp((x + 1.5) / L10_C, 0.0, 1.0);
    let yt = 5.0 * 0.14 * L10_C * (0.2969 * sqrt(u) - 0.126 * u - 0.3516 * u * u + 0.2843 * u * u * u - 0.1036 * u * u * u * u);
    let m = 0.035;
    let pc = 0.4;
    let yc = select(m / ((1.0 - pc) * (1.0 - pc)) * (1.0 - 2.0 * pc + 2.0 * pc * u - u * u), m / (pc * pc) * (2.0 * pc * u - u * u), u < pc) * L10_C;
    return vec2f(yc, yt);
}
fn l10_up(x: f32) -> f32 { let s = l10_ys(x); return s.x + s.y; }
fn l10_lo(x: f32) -> f32 { let s = l10_ys(x); return s.x - s.y; }

// the whole aerofoil's distance: vertical distance to the near surface
// over its slope, the nose rounded by its leading-edge circle
fn l10_foil(q: vec2f) -> f32 {
    let s = l10_ys(q.x);
    let upper = q.y > s.x;
    let x1 = clamp(q.x, -1.5, 1.5 - 0.06);
    let s1 = l10_ys(x1);
    let s2 = l10_ys(x1 + 0.06);
    let g = select((s2.x - s2.y) - (s1.x - s1.y), (s2.x + s2.y) - (s1.x + s1.y), upper) / 0.06;
    var d = (abs(q.y - s.x) - s.y) / sqrt(1.0 + g * g);
    d = max(d, max(-1.5 - q.x, q.x - 1.5));
    let rle = 1.1019 * 0.14 * 0.14 * L10_C;
    d = min(d, length(q - vec2f(-1.5 + rle, l10_ys(-1.5 + rle).x)) - rle);
    return d * 0.8;
}

// the pieces, each in its own frame and given the foil distance there
fn l10_slat(q: vec2f, f: f32) -> f32 {
    return max(max(f, L10_RC - length(q - L10_CC)), q.x - L10_CC.x);
}
fn l10_flap(q: vec2f, f: f32) -> f32 {
    var d = max(f, min(length(q - L10_CF) - L10_RF, L10_CF.x - q.x));
    // below the shroud: the shroud thins to nothing at its end
    let sh = 0.06 * clamp((L10_XSE - q.x) / 0.25, 0.0, 1.0);
    return max(d, min(q.y - (l10_up(q.x) - sh), q.x - L10_XSE));
}

fn l10_slat_w(l: vec2f) -> vec2f { return rot2(l10_sa) * (l - L10_CS) + L10_CS; }
fn l10_flap_w(l: vec2f) -> vec2f { return rot2(-l10_fa) * (l - L10_CF) + L10_CF + l10_off; }
fn l10_dir(a: f32) -> vec2f { return vec2f(cos(a), sin(a)); }

fn map_10(p: vec3f) -> vec2f {
    var r = U2(p.y + 2.0, 2.0);
    let bound = sd_box(p - vec3f(0.3, -0.1, 0.0), vec3f(3.6, 1.6, 3.0));
    if (bound > 0.2) { return un(r, U2(bound, 6.0)); }
    let sp = abs(p.z) - 2.4;
    let q = p.xy;
    // the main piece: the foil less the slat and flap with their gaps,
    // its nose rounded where the slat sits, the shroud over the flap
    let f0 = l10_foil(q);
    var main = max(f0, min(length(q - L10_CC) - (L10_RC - L10_G), L10_CC.x - q.x));
    main = max(main, -(l10_slat(q, f0) - L10_G));
    main = max(main, -(l10_flap(q, f0) - L10_G));
    main = max(main, -max(L10_CF.x - L10_RF - L10_G - q.x, q.y - L10_CF.y));
    r = un(r, U2(max(main, sp), select(13.0, 3.0, sp > main - 0.004)));
    // the slat: out along its circular tracks, forward and down
    let sq = rot2(-l10_sa) * (q - L10_CS) + L10_CS;
    let slat = l10_slat(sq, l10_foil(sq));
    r = un(r, U2(max(slat, sp), select(12.0, 3.0, sp > slat - 0.004)));
    // its tracks: arcs fixed to the slat, sliding into the main piece
    let tz = abs(abs(p.z) - 1.2) - 0.03;
    let ta = atan2(sq.x - L10_CS.x, sq.y - L10_CS.y);
    let tr = abs(length(sq - L10_CS) - 1.33) - 0.025;
    r = un(r, U2(max(max(tr, max(-0.72 - ta, ta + 0.3)), tz), 7.0));
    // the flap: rolled aft and down on its carriage, turned down
    let fq = rot2(l10_fa) * (q - L10_CF - l10_off) + L10_CF;
    let flap = l10_flap(fq, l10_foil(fq));
    r = un(r, U2(max(flap, sp), select(12.0, 3.0, sp > flap - 0.004)));
    // the carriage: a fairing below with its rail, a roller and the link up
    let rail = sd_box(vec3f(p.x - 1.0, p.y + 0.22, tz + 0.03), vec3f(0.55, 0.03, 0.03));
    let roll = vec2f(0.75 + l10_off.x, -0.16);
    let hang = sd_capsule(vec3f(q, tz + 0.03), vec3f(0.62, l10_lo(0.62), 0.0), vec3f(0.62, -0.22, 0.0), 0.03);
    let link = sd_capsule(vec3f(q, tz + 0.03), vec3f(roll, 0.0), vec3f(l10_flap_w(vec2f(0.95, l10_lo(0.95) + 0.02)), 0.0), 0.03);
    r = un(r, U2(min(min(rail, hang), link), 7.0));
    r = un(r, U2(max(length(q - roll) - 0.05, tz - 0.01), 6.0));
    // airflow: dashes along the lines, in two lanes across the span
    let lz = p.z - 0.3 - 0.8 * clamp(round((p.z - 0.3) / 0.8), 2.0, 3.0);
    let fb = abs(lz) - 0.02;
    if (fb > 0.1) {
        r.x = min(r.x, fb);
    } else {
        var best = vec2f(1e5, 0.0);
        for (var li = 0; li < 7; li++) {
            var acc = 0.0;
            for (var k = 0; k < l10_n[li] - 1; k++) {
                let a = l10_pt[li * 10 + k];
                let ba = l10_pt[li * 10 + k + 1] - a;
                let ll = length(ba);
                let h = clamp(dot(q - a, ba) / (ll * ll), 0.0, 1.0);
                let d = length(q - a - ba * h);
                best = select(best, vec2f(d, acc + h * ll), d < best.x);
                acc += ll;
            }
        }
        let dash = abs(fract(best.y * 1.5 - T * 2.2) - 0.5) - 0.25;
        let flow = length(vec3f(best.x, max(dash, 0.0) / 1.5, lz)) - 0.018;
        r = un(r, U2(flow, 9.0));
    }
    return r;
}

// a line's last point: on from the flap's trailing edge, turned down with it
fn l10_wake(a: vec2f, b: vec2f) -> vec2f {
    let d = normalize(mix(vec2f(1.0, 0.0), normalize(b - a), 0.6));
    return b + d * (3.5 - b.x) / max(d.x, 0.3);
}

fn look_10() -> Look {
    // take-off setting on the downbeat of bar 2, landing on bar 4, in again on bar 7
    let take = smoothstep(8.0, 9.0, B);
    let land = smoothstep(16.0, 17.5, B);
    let home = 1.0 - smoothstep(28.0, 30.0, B);
    l10_s = max(take, land) * home;
    l10_f = (take * 0.4 + land * 0.6) * home;
    l10_sa = 0.22 * l10_s;
    l10_fa = 0.7 * l10_f;
    l10_off = vec2f(0.42, -0.12) * smoothstep(0.0, 0.6, l10_f);
    // over and under: lines at a height off the surfaces, riding with the pieces
    for (var i = 0; i < 5; i++) {
        let top = i < 3;
        let h = array<f32, 5>(0.1, 0.32, 0.65, 0.14, 0.42)[i];
        let s = select(-1.0, 1.0, top);
        let b = i * 10;
        let y = select(l10_lo(-1.4) - h, l10_up(-1.35) + h, top);
        l10_pt[b] = vec2f(-3.2, select(-0.15, 0.1, top) + s * h * 1.4);
        l10_pt[b + 1] = vec2f(-2.0, select(-0.1, 0.1, top) + s * h * 1.2);
        l10_pt[b + 2] = l10_slat_w(vec2f(select(-1.4, -1.35, top), y));
        l10_pt[b + 3] = vec2f(-0.6, select(l10_lo(-0.6), l10_up(-0.6), top) + s * h);
        l10_pt[b + 4] = vec2f(0.4, select(l10_lo(0.4), l10_up(0.4), top) + s * h);
        l10_pt[b + 5] = l10_flap_w(vec2f(1.0, select(l10_lo(1.0), l10_up(1.0), top) + s * h));
        l10_pt[b + 6] = l10_flap_w(vec2f(1.5, l10_ys(1.5).x + s * h * 0.9));
        l10_pt[b + 7] = l10_wake(l10_pt[b + 5], l10_pt[b + 6]);
        l10_n[i] = 8;
    }
    // through the slot behind the slat: up from below, between the main
    // piece's nose and the slat's inner face, then along the top
    for (var k = 0; k < 5; k++) {
        let t = radians(array<f32, 5>(235.0, 190.0, 150.0, 115.0, 95.0)[k]);
        let m = L10_CC + (L10_RC - L10_G) * l10_dir(t);
        let s = l10_slat_w(L10_CC + L10_RC * l10_dir(t));
        l10_pt[52 + k] = 0.5 * (m + s);
    }
    l10_pt[50] = vec2f(-3.2, -0.55);
    l10_pt[51] = vec2f(-1.9, -0.5);
    l10_pt[57] = vec2f(-0.4, l10_up(-0.4) + 0.05);
    l10_pt[58] = l10_flap_w(vec2f(1.1, l10_up(1.1) + 0.05));
    l10_pt[59] = l10_wake(l10_pt[57], l10_pt[58]);
    l10_n[5] = select(0, 10, l10_s > 0.15);
    // through the slot ahead of the flap: under the main piece, round the
    // flap's nose below the shroud, then over the flap
    l10_pt[60] = vec2f(-3.2, -0.75);
    l10_pt[61] = vec2f(-1.0, l10_lo(-1.0) - 0.3);
    l10_pt[62] = vec2f(0.2, l10_lo(0.2) - 0.15);
    for (var k = 0; k < 4; k++) {
        let t = radians(array<f32, 4>(250.0, 200.0, 150.0, 110.0)[k]);
        let m = L10_CF + (L10_RF + L10_G) * l10_dir(t);
        let s = l10_flap_w(L10_CF + L10_RF * l10_dir(t));
        l10_pt[63 + k] = 0.5 * (m + s);
    }
    l10_pt[67] = l10_flap_w(vec2f(1.1, l10_up(1.1) + 0.04));
    l10_pt[68] = l10_flap_w(vec2f(1.5, l10_ys(1.5).x + 0.035));
    l10_pt[69] = l10_wake(l10_pt[67], l10_pt[68]);
    l10_n[6] = select(0, 10, l10_f > 0.15);
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(0.22, -0.12, smoothstep(0.0, 1.0, k));
    let at = vec3f(0.3, -0.15, 1.5);
    var l = look_default(at + vec3f(5.0 * sin(a), 0.5, 5.0 * cos(a)), at);
    l.fov = 0.95;
    l.key = normalize(vec3f(0.3, 0.8, 0.6));
    return l;
}
