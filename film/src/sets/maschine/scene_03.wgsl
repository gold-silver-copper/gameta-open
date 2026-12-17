// Scene 03: viertakt. An inline four cut away: crankshaft, rods, pistons
// in their bores, an overhead camshaft opening the valves, firing 1-3-4-2,
// one cylinder each beat. The cut faces are signal red.

const S03_RC: f32 = 0.42;   // crank radius
const S03_L: f32 = 1.45;    // rod length
const S03_SP: f32 = 1.2;    // bore spacing
const S03_HEAD: f32 = 2.6;  // the head's face
const S03_CAMY: f32 = 3.62; // camshaft axis
const S03_RB: f32 = 0.12;   // cam base circle
const S03_LIFT: f32 = 0.11;

// Per cylinder, once a pixel: crank angle, cycle phase (0 = firing TDC).
var<private> s03_phi: array<f32, 4>;
var<private> s03_psi: array<f32, 4>;
var<private> s03_th: f32;

fn s03_mod(x: f32, m: f32) -> f32 { return x - m * floor(x / m); }

fn s03_setup() {
    // half a turn a beat: every beat a power stroke, the cycle a bar
    s03_th = B * PI;
    var off = array<f32, 4>(0.0, PI, PI, 0.0);
    var sh = array<f32, 4>(0.0, 3.0 * PI, PI, 2.0 * PI);
    for (var i = 0; i < 4; i++) {
        s03_phi[i] = s03_th + off[i];
        s03_psi[i] = s03_mod(s03_th - sh[i], 4.0 * PI);
    }
}

// The valve lift and the cam nose angle for a valve centred on phase c.
fn s03_bump(psi: f32, c: f32) -> f32 {
    let d = s03_mod(psi - c + 2.0 * PI, 4.0 * PI) - 2.0 * PI;
    let w = 2.1;
    return select(0.0, 0.5 + 0.5 * cos(PI * d / w), abs(d) < w);
}

// Moving parts of cylinder i: piston, rod, crank throw, valves, cams, spark.
fn s03_cyl(p: vec3<f32>, i: i32) -> vec2<f32> {
    let x0 = (f32(i) - 1.5) * S03_SP;
    let q = p - vec3<f32>(x0, 0.0, 0.0);
    let phi = s03_phi[i];
    let psi = s03_psi[i];
    let pin = vec2<f32>(S03_RC * cos(phi), S03_RC * sin(phi)); // (y, z)
    let yp = pin.x + sqrt(S03_L * S03_L - pin.y * pin.y);
    var res = U2(1e5, 0.0);
    // the piston: crown, skirt, three ring grooves
    let pq = q - vec3<f32>(0.0, yp + 0.18, 0.0);
    var pis = sd_cyl(pq, 0.43, 0.32);
    let ring = abs(fract((pq.y - 0.1) / 0.07) - 0.5) * 0.07;
    pis = max(pis, -max(max(0.022 - ring, length(pq.xz) - 0.415), abs(pq.y - 0.2) - 0.1));
    pis = max(pis, -max(length(pq.xz) - 0.36, pq.y + 0.12));
    res = un(res, U2(pis, 7.0));
    // the gudgeon pin and the rod, its big end round the crank pin
    let gp = max(length(pq.yz + vec2<f32>(0.18, 0.0)) - 0.07, abs(pq.x) - 0.3);
    let rod = sd_capsule(q, vec3<f32>(0.0, yp, 0.0), vec3<f32>(0.0, pin.x, pin.y), 0.065);
    let big = max(length(q.yz - pin) - 0.17, abs(q.x) - 0.12);
    let small = max(length(q.yz - vec2<f32>(yp, 0.0)) - 0.11, abs(q.x) - 0.1);
    res = un(res, U2(min(gp, min(smin(rod, min(big, small), 0.06), 1e5)), 0.0));
    // the throw: two webs with their counterweights, the crank pin
    let cpin = max(length(q.yz - pin) - 0.12, abs(q.x) - 0.25);
    let pd = pin / S03_RC;
    let wx = abs(q.x) - 0.26;
    let web2 = sd_capsule(vec3<f32>(0.0, q.y, q.z), vec3<f32>(0.0), vec3<f32>(0.0, pin.x, pin.y), 0.2);
    let cw = max(length(q.yz) - 0.52, dot(q.yz, pd) + 0.02);
    let web = max(min(web2, cw), abs(wx) - 0.055);
    res = un(res, U2(min(cpin, web), 6.0));
    // valves: exhaust (+x), intake (-x), cams above
    let open = vec2<f32>(s03_bump(psi, 1.5 * PI), s03_bump(psi, 2.5 * PI)) * S03_LIFT;
    for (var v = 0; v < 2; v++) {
        let vx = select(-0.2, 0.2, v == 0);
        let lift = open[v];
        let vq = q - vec3<f32>(vx, S03_HEAD - lift, 0.0);
        let vh = sd_cyl(vq - vec3<f32>(0.0, 0.03, 0.0), 0.15, 0.025);
        let stem = smin(sd_cyl(vq - vec3<f32>(0.0, 0.45, 0.0), 0.028, 0.45), vh, 0.05);
        let bucket = sd_cyl(vq - vec3<f32>(0.0, S03_CAMY - S03_RB - S03_HEAD - 0.1, 0.0), 0.11, 0.1);
        res = un(res, U2(min(stem, bucket), 0.0));
        // the cam: base circle, the nose down when the valve is fullest
        let cq = q - vec3<f32>(vx, S03_CAMY, 0.0);
        let c = select(2.5 * PI, 1.5 * PI, v == 0);
        let d = s03_mod(psi - c + 2.0 * PI, 4.0 * PI) - 2.0 * PI;
        let ang = atan2(cq.z, -cq.y) + d * 0.5;
        let lobe_w = 1.05;
        let bump = select(0.0, 0.5 + 0.5 * cos(PI * ang / lobe_w), abs(ang) < lobe_w);
        let lobe = max((length(cq.yz) - S03_RB - S03_LIFT * bump) * 0.7, abs(cq.x) - 0.07);
        res = un(res, U2(lobe, 7.0));
    }
    // the spark plug, leaning toward us
    let a = vec3<f32>(0.0, 2.9, -0.15);
    let b = vec3<f32>(0.0, 3.5, -0.6);
    let ins = sd_capsule(q, a + vec3<f32>(0.0, 0.25, -0.19), b, 0.07);
    let hex = sd_capsule(q, a, a + vec3<f32>(0.0, 0.2, -0.15), 0.1);
    res = un(res, U2(ins, 4.0));
    res = un(res, U2(hex, 7.0));
    // the spark at firing TDC, then the burning charge through the power stroke
    // (a quarter beat of spark, half a beat of burning charge: sized to read)
    let flash = exp(-psi * 3.0);
    if (flash > 0.1) {
        let sp = length(q - vec3<f32>(0.0, S03_HEAD - 0.08, -0.05)) - 0.05 - 0.16 * flash;
        res = un(res, U2(sp, 9.0));
    }
    if (psi < 1.6) {
        let top = yp + 0.5;
        let gas = max(sd_cyl(q - vec3<f32>(0.0, (top + S03_HEAD + 0.1) * 0.5, 0.0), 0.44, (S03_HEAD + 0.1 - top) * 0.5), -q.z - 0.02);
        res = un(res, U2(gas, 8.0));
    }
    return res;
}

fn map_03(p: vec3<f32>) -> vec2<f32> {
    // the block, crankcase and head as one casting, cut at z = 0
    let outer = sd_rbox(p - vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(2.6, 2.75, 0.8), 0.06);
    let bound = outer - 0.1;
    if (bound > 0.4) { return U2(bound, 6.0); }
    var bx = p.x + 1.5 * S03_SP;
    bx = bx - S03_SP * clamp(round(bx / S03_SP), 0.0, 3.0);
    let bore = max(length(vec2<f32>(bx, p.z)) - 0.46, abs(p.y - 1.75) - 0.86);
    let crank = sd_box(p - vec3<f32>(0.0, -0.1, 0.0), vec3<f32>(2.45, 0.85, 0.62));
    // the main bearing bulkheads stand between the throws
    let mx = p.x - S03_SP * clamp(round(p.x / S03_SP), -2.0, 2.0);
    let cavity = max(crank, 0.09 - abs(mx));
    let chamber = max(length(vec2<f32>(bx, p.z)) - 0.46, abs(p.y - S03_HEAD - 0.06) - 0.06);
    let camway = max(length(p.yz - vec2<f32>(S03_CAMY, 0.0)) - 0.32, abs(p.x) - 2.45);
    let valvebore = sd_box(vec3<f32>(bx, p.y - 3.1, p.z), vec3<f32>(0.32, 0.4, 0.14));
    var blk = max(outer, -min(min(min(bore, cavity), chamber), min(camway, valvebore)));
    let journal = length(p.yz) - 0.15;
    blk = max(blk, -journal);
    // the cut: whatever of the casting lies before z = 0 is gone, its face red
    let cut = -p.z;
    var res = U2(max(blk, cut), select(6.0, 3.0, cut > blk - 0.004));
    // the valve cover in black enamel, also cut
    let cover = sd_rbox(p - vec3<f32>(0.0, 3.85, 0.0), vec3<f32>(2.55, 0.12, 0.75), 0.1);
    res = un(res, U2(max(cover, cut), select(2.0, 3.0, cut > cover - 0.004)));
    // the main journals and the camshaft: whole
    let mj = max(journal, abs(p.x) - 2.75);
    let cs = max(length(p.yz - vec2<f32>(S03_CAMY, 0.0)) - 0.07, abs(p.x) - 2.7);
    res = un(res, U2(min(mj, cs), 7.0));
    // the flywheel at the back
    let fw = sd_cyl((p - vec3<f32>(2.95, 0.0, 0.0)).yxz, 1.0, 0.07);
    res = un(res, U2(fw, 6.0));
    // the two nearest cylinders' moving parts
    let f = clamp((p.x + 1.5 * S03_SP) / S03_SP, 0.0, 3.0);
    let i0 = i32(min(floor(f), 2.0));
    res = un(res, s03_cyl(p, i0));
    res = un(res, s03_cyl(p, i0 + 1));
    return res;
}

fn look_03() -> Look {
    s03_setup();
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(-0.75, -0.25, k);
    let r = mix(8.0, 6.4, k);
    let eye = vec3<f32>(r * sin(a), 2.6 + k * 0.6, -r * cos(a));
    var l = look_default(eye, vec3<f32>(0.1, 1.55, 0.0));
    l.fov = 0.85;
    l.top = vec3<f32>(0.09, 0.09, 0.1);
    l.bottom = vec3<f32>(0.01, 0.01, 0.012);
    l.key = normalize(vec3<f32>(-0.6, 0.8, -0.55));
    l.key_col = vec3<f32>(1.0, 0.96, 0.9) * 1.4;
    return l;
}
