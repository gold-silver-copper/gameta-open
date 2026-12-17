// Scene 06 (resonanz): a suspension bridge at dusk, driven. Under mid-span
// a motor turns a red crank at the drive (V0, slowed for the eye); a
// coil spring couples the crank pin to the deck. The deck swings in its
// first mode, a half sine between the towers,
//   w(x, t) = A sin(pi (x + S) / 2S) cos(theta - delta),
// with A = V0.amp (the swing the score gives), theta the crank's angle and
// delta the driven oscillator's lag behind its drive:
//   r = drive / natural = 1 / V0.param,  delta = atan2(2 zeta r, 1 - r^2)
// in phase below resonance, a quarter cycle behind at it, opposed above.
// The volume pass draws the mode's envelope at the deck's edge, a pale
// long exposure, and the river mist.

const S06_S: f32 = 4.5;       // half the main span: the towers at +-S
const S06_TOP: f32 = 3.1;     // the towers' saddles
const S06_SAG: f32 = 0.45;    // the main cable's lowest point
const S06_Z: f32 = 0.66;      // the cable planes
const S06_ZETA: f32 = 0.08;   // the deck's damping ratio
const S06_WATER: f32 = -2.3;
const S06_CRANK: vec3<f32> = vec3<f32>(0.0, -1.6, 0.0);
const S06_CR: f32 = 0.24;

fn s06_theta() -> f32 { return TAU * fract(V0().z / 220.0); }
fn s06_delta() -> f32 {
    let r = 1.0 / max(V0().w, 0.05);
    return atan2(2.0 * S06_ZETA * r, 1.0 - r * r);
}
fn s06_amp() -> f32 { return 0.9 * clamp(V0().y, 0.0, 1.0); }
// The mode shape, zero outside the main span.
fn s06_mode(x: f32) -> f32 {
    return select(0.0, sin(PI * (x + S06_S) / (2.0 * S06_S)), abs(x) < S06_S);
}
fn s06_w(x: f32) -> f32 {
    return s06_amp() * s06_mode(x) * cos(s06_theta() - s06_delta());
}
fn s06_cable(x: f32) -> f32 {
    let k = x / S06_S;
    return S06_SAG + (S06_TOP - S06_SAG) * k * k;
}

// A coil spring from a to b (its axis mostly in the xy plane).
fn s06_spring(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, R: f32, r: f32, turns: f32) -> f32 {
    let ba = b - a;
    let L = length(ba);
    let ax = ba / L;
    let pa = p - a;
    let s = dot(pa, ax);
    let radial = pa - ax * s;
    let e1 = normalize(cross(ax, vec3<f32>(0.0, 0.0, 1.0)));
    let e2 = cross(ax, e1);
    let ang = atan2(dot(radial, e2), dot(radial, e1));
    let pitch = L / turns;
    let k = s / pitch - ang / TAU;
    let dy = (k - round(k)) * pitch;
    let coil = length(vec2<f32>(length(radial) - R, dy)) - r;
    return max(coil * 0.6, abs(s - 0.5 * L) - 0.5 * L);
}

fn s06_deck(p: vec3<f32>) -> vec2<f32> {
    let w = s06_w(p.x);
    let q = vec3<f32>(p.x, p.y - w, p.z);
    // the road slab, the kerbs
    var res = U2(sd_box(q - vec3<f32>(0.0, 0.0, 0.0), vec3<f32>(9.5, 0.05, 0.6)), 6.0);
    // the stiffening trusses (Warren) along each edge
    let zz = abs(q.z) - S06_Z;
    let u = (fract(q.x / 0.5) - 0.5) * 0.5;
    let au = abs(u);
    let yb = -0.32;
    let ch = min(length(vec2<f32>(q.y - 0.02, zz)) - 0.035, length(vec2<f32>(q.y - yb, zz)) - 0.03);
    let pa = vec2<f32>(au, q.y - yb);
    let ba = vec2<f32>(0.25, 0.02 - yb);
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    let diag = length(vec2<f32>(length(pa - ba * h), zz)) - 0.018;
    var truss = min(ch, diag);
    truss = max(truss, abs(q.x) - 9.5);
    res = un(res, U2(truss * 0.8, 3.0));
    // the floor beams under the slab
    let fb = max(sd_box(vec3<f32>(au - 0.25, q.y + 0.14, q.z), vec3<f32>(0.02, 0.12, S06_Z)), abs(q.x) - 9.5);
    res = un(res, U2(fb * 0.8, 3.0));
    return res;
}

fn s06_towers(p: vec3<f32>) -> vec2<f32> {
    let q = vec3<f32>(abs(p.x) - S06_S, p.y, abs(p.z) - S06_Z);
    // two legs a tower, battered inwards
    let lean = 0.06 * (p.y - S06_WATER) / (S06_TOP - S06_WATER);
    var d = sd_box(vec3<f32>(q.x, p.y - 0.4, q.z + lean), vec3<f32>(0.14, 2.75, 0.13));
    // portals
    let qq = vec3<f32>(q.x, p.y, p.z);
    d = min(d, sd_box(qq - vec3<f32>(0.0, 2.85, 0.0), vec3<f32>(0.12, 0.13, S06_Z)));
    d = min(d, sd_box(qq - vec3<f32>(0.0, 1.7, 0.0), vec3<f32>(0.1, 0.1, S06_Z)));
    d = min(d, sd_box(qq - vec3<f32>(0.0, -0.45, 0.0), vec3<f32>(0.1, 0.1, S06_Z)));
    var res = U2(d, 3.0);
    // the piers in the river
    res = un(res, U2(sd_rbox(qq - vec3<f32>(0.0, S06_WATER - 0.3, 0.0), vec3<f32>(0.42, 0.65, 1.0), 0.06), 13.0));
    // the saddles
    res = un(res, U2(sd_box(vec3<f32>(q.x, p.y - S06_TOP - 0.06, q.z), vec3<f32>(0.18, 0.06, 0.1)), 6.0));
    return res;
}

fn s06_cables(p: vec3<f32>) -> f32 {
    let zz = abs(p.z) - S06_Z;
    var d = 1e9;
    if (abs(p.x) < S06_S) {
        let yc = s06_cable(p.x);
        let sl = 2.0 * (S06_TOP - S06_SAG) * p.x / (S06_S * S06_S);
        let dy = (p.y - yc) / sqrt(1.0 + sl * sl);
        d = length(vec2<f32>(dy, zz)) - 0.045;
        // the hangers, from cable to the moving deck
        let xc = clamp(round(p.x / 0.5) * 0.5, -S06_S + 0.5, S06_S - 0.5);
        let y0 = s06_w(xc) + 0.02;
        let y1 = s06_cable(xc);
        let hy = clamp(p.y, y0, y1);
        d = min(d, length(vec3<f32>(p.x - xc, p.y - hy, zz)) - 0.012);
    }
    // the backstays to the anchorages
    let ax = abs(p.x);
    d = min(d, sd_capsule(vec3<f32>(ax, p.y, zz), vec3<f32>(S06_S, S06_TOP, 0.0), vec3<f32>(8.6, -0.1, 0.0), 0.045));
    return d;
}

fn s06_drive(p: vec3<f32>) -> vec2<f32> {
    let th = s06_theta();
    let c = S06_CRANK;
    // the pier and the motor
    var res = U2(sd_rbox(p - vec3<f32>(0.0, (S06_WATER + c.y - 0.3) * 0.5, -0.1), vec3<f32>(0.4, (c.y - 0.3 - S06_WATER) * 0.5, 0.4), 0.04), 13.0);
    let q = p - c;
    res = un(res, U2(sd_cyl(vec3<f32>(q.x, q.z + 0.32, q.y), 0.26, 0.2), 2.0));
    res = un(res, U2(sd_cyl(vec3<f32>(q.x, q.z + 0.32, q.y), 0.28, 0.02) , 1.0));
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, c.y - 0.2, -0.32), vec3<f32>(0.2, 0.12, 0.22), 0.02), 6.0));
    // the crank disc with its spokes, the pin
    var disc = sd_cyl(vec3<f32>(q.x, q.z, q.y), S06_CR + 0.08, 0.04);
    let qr = rot2(th) * q.xy;
    let spoke = sector(qr, 4.0);
    let window = max(max(length(q.xy) - (S06_CR + 0.01), 0.07 - length(q.xy)), 0.03 - abs(spoke.y));
    disc = max(disc, -window);
    res = un(res, U2(disc, 3.0));
    let pin = c + vec3<f32>(S06_CR * cos(th), S06_CR * sin(th), 0.08);
    res = un(res, U2(sd_capsule(p, c + vec3<f32>(0.0, 0.0, 0.0), c + vec3<f32>(0.0, 0.0, 0.08), 0.06), 7.0));
    res = un(res, U2(sd_capsule(p, pin - vec3<f32>(0.0, 0.0, 0.05), pin + vec3<f32>(0.0, 0.0, 0.04), 0.03), 7.0));
    // the spring, pin to the deck's underside
    let top = vec3<f32>(0.0, s06_w(0.0) - 0.08, 0.08);
    let sb = sd_capsule(p, pin, top, 0.12);
    if (sb < 0.1) {
        res = un(res, U2(s06_spring(p, pin + vec3<f32>(0.0, 0.05, 0.0), top - vec3<f32>(0.0, 0.05, 0.0), 0.075, 0.016, 9.0), 11.0));
        res = un(res, U2(sd_capsule(p, pin, pin + normalize(top - pin) * 0.06, 0.02), 7.0));
        res = un(res, U2(sd_capsule(p, top, top - normalize(top - pin) * 0.06, 0.02), 7.0));
        res = un(res, U2(sd_box(p - top - vec3<f32>(0.0, 0.03, -0.08), vec3<f32>(0.12, 0.03, 0.12)), 6.0));
    } else {
        res = un(res, U2(sb, 11.0));
    }
    return res;
}

fn map_06(p: vec3<f32>) -> vec2<f32> {
    // the river: dark glass
    var res = U2(p.y - S06_WATER + 0.004 * sin(p.x * 3.0 + T) * sin(p.z * 2.3 - T * 0.7), 2.0);
    // the banks with their anchorages and the approach roads
    let bank = sd_rbox(vec3<f32>(abs(p.x) - 11.5, p.y + 2.2, p.z), vec3<f32>(2.6, 0.75, 30.0), 0.3);
    res = un(res, U2(bank, 6.0));
    res = un(res, U2(sd_rbox(vec3<f32>(abs(p.x) - 8.7, p.y + 1.15, p.z), vec3<f32>(0.5, 1.15, 1.0), 0.04), 13.0));
    let bd = sd_box(p - vec3<f32>(0.0, -0.15, 0.0), vec3<f32>(9.6, 0.32, 0.75));
    if (bd < res.x) { res = un(res, s06_deck(p)); }
    let bt = sd_box(vec3<f32>(abs(p.x) - S06_S, p.y - 0.3, p.z), vec3<f32>(0.5, 3.0, 1.1));
    if (bt < res.x) { res = un(res, s06_towers(p)); }
    let bc = sd_box(vec3<f32>(p.x, p.y - 1.4, abs(p.z) - S06_Z), vec3<f32>(9.0, 2.0, 0.1));
    if (bc < res.x) { res = un(res, U2(s06_cables(p), 0.0)); }
    let bm = sd_box(p - vec3<f32>(0.0, -0.7, 0.0), vec3<f32>(0.6, 1.7, 0.6));
    if (bm < res.x) { res = un(res, s06_drive(p)); }
    return res;
}

fn look_06() -> Look {
    let k = smoothstep(0.0, 1.0, clamp(T / max(LEN, 1.0), 0.0, 1.0));
    let eye = mix(vec3<f32>(-6.5, 0.6, 9.5), vec3<f32>(2.6, -0.3, 4.2), k);
    let at = mix(vec3<f32>(0.4, 0.3, 0.0), vec3<f32>(-0.2, -0.3, 0.0), k);
    var l = look_default(eye, at);
    l.top = vec3<f32>(0.05, 0.07, 0.14);
    l.bottom = vec3<f32>(0.08, 0.045, 0.04);
    l.key = normalize(vec3<f32>(-0.55, 0.32, -0.75));
    l.key_col = vec3<f32>(1.25, 0.72, 0.42);
    return l;
}

fn vol_06(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var rgb = vec3<f32>(0.0);
    var alpha = 0.0;
    // the mode's envelope, drawn in the plane before the deck's front edge
    let ze = S06_Z + 0.12;
    if (abs(rd.z) > 1e-4) {
        let t = (ze - ro.z) / rd.z;
        if (t > 0.0 && t < tmax) {
            let q = ro + rd * t;
            if (abs(q.x) < S06_S) {
                let env = s06_amp() * s06_mode(q.x);
                let w = 0.008 + 0.0011 * t;
                let e = exp(-pow((abs(q.y) - env) / w, 2.0)) * (0.5 + 0.5 * smoothstep(0.02, 0.1, env));
                let rest = exp(-pow(q.y / w, 2.0)) * 0.25 * step(0.5, fract(q.x * 3.0));
                rgb += vec3<f32>(0.55, 0.75, 1.0) * (e * 0.7 + rest);
            }
        }
    }
    // the river mist, lit from the low sun behind
    let y0 = S06_WATER;
    let y1 = S06_WATER + 1.4;
    if (abs(rd.y) > 1e-4) {
        let ta = (y0 - ro.y) / rd.y;
        let tb = (y1 - ro.y) / rd.y;
        let t0 = max(min(ta, tb), 0.0);
        let t1 = min(min(max(ta, tb), tmax), 40.0);
        if (t1 > t0) {
            let n = 20;
            let dt = (t1 - t0) / f32(n);
            let jit = hash(vec3<f32>(rd.xy * 517.0, T));
            let l = look_06();
            let sun = pow(max(dot(rd, l.key), 0.0), 8.0) * 1.4 + 0.2;
            for (var i = 0; i < n; i++) {
                let p = ro + rd * (t0 + (f32(i) + jit) * dt);
                let h = (p.y - y0) / (y1 - y0);
                let wisp = 0.55 + 0.45 * sin(p.x * 0.9 + T * 0.15 + sin(p.z * 0.7)) * sin(p.z * 1.3 - T * 0.1);
                let dens = exp(-h * 3.0) * wisp * 0.045;
                rgb += l.key_col * vec3<f32>(1.0, 0.8, 0.7) * dens * sun * dt * (1.0 - alpha);
                alpha += dens * dt * 0.6;
            }
        }
    }
    return vec4<f32>(rgb, clamp(alpha, 0.0, 0.8));
}
