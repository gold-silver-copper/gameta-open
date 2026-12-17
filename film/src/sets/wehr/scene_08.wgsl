// Scene 08: lenkgetriebe. A tank's steering differential cut away: the
// engine shaft's pinion drives the crown wheel on the differential cage,
// spider gears share the drive between the two half-shafts, a brake drum
// on each, the output flanges and the drive sprockets. Straight ahead both
// turn alike; then a brake band clamps (its lining glowing), that side
// slows and the spiders spin, and the other side speeds up as much.

var<private> w08_a: vec4f;  // pinion, cage, left, right angles
var<private> w08_s: vec2f;  // how hard each brake clamps (0..1)
var<private> w08_sp: f32;   // the spiders' own angle

fn w08_setup() {
    let w0 = PI * 0.5; // the cage: a quarter turn a beat
    let j = floor(B / 8.0);
    let x = B - 8.0 * j;
    let odd = j - 2.0 * floor(j * 0.5);
    let sg = 1.0 - 2.0 * odd;
    // a steer of four beats every two bars, left then right
    let uu = clamp((x - 2.0) / 4.0, 0.0, 1.0);
    let d = 4.0 * odd + sg * 4.0 * uu * uu * (3.0 - 2.0 * uu);
    let st = 4.0 * uu * (1.0 - uu);
    let c = w0 * 0.6;
    let cage = w0 * B;
    w08_a = vec4f(cage * 3.0, cage, cage - c * d, cage + c * d);
    w08_s = vec2f(st * step(0.0, sg), st * step(sg, 0.0));
    w08_sp = (w08_a.w - w08_a.z) * 0.5 * 1.6;
}

// A face gear, its axis x: a ring, teeth standing on its +x face.
fn w08_face(q: vec3f, n: f32, r: f32, w: f32, a: f32) -> f32 {
    let yz = rot2(a) * q.yz;
    let rr = length(yz);
    let ring = abs(rr - (r - w * 0.5)) - w * 0.5;
    let body = max(ring, abs(q.x + 0.07) - 0.07);
    let s = sector(yz, n);
    let taper = 0.5 - 0.22 * clamp(q.x / 0.09, 0.0, 1.0);
    let tooth = max(ring, max(abs(s.y) - taper * PI * rr / n, abs(q.x - 0.045) - 0.045));
    return min(body, tooth * 0.8);
}

// A shaft-mounted disc along x.
fn w08_disc(q: vec3f, r: f32, h: f32) -> f32 { return sd_cyl(q.yxz, r, h); }

// One side: half-shaft, brake drum and band, output flange, sprocket.
fn w08_side(p: vec3f, sx: f32, a: f32, s: f32) -> vec2f {
    let q = vec3f(p.x * sx, p.y, p.z);
    var r = U2(max(length(q.yz) - 0.1, abs(q.x - 2.0) - 1.75), 7.0);
    // the brake drum, turning, with cooling ribs
    let dq = q - vec3f(1.85, 0.0, 0.0);
    let ry = rot2(a) * dq.yz;
    var drum = max(w08_disc(dq, 0.56, 0.24), -max(length(dq.yz) - 0.44, abs(dq.x) - 0.2));
    drum = min(drum, w08_disc(dq + vec3f(0.18, 0.0, 0.0), 0.5, 0.04));
    let rib = sector(ry, 16.0);
    drum = min(drum, max(sd_box(vec3f(dq.x + 0.18, rib.x - 0.3, rib.y), vec3f(0.03, 0.16, 0.02)), 0.0));
    r = un(r, U2(drum, 0.0));
    // the band, open at the bottom where the lever pulls it shut
    let br = 0.6 - 0.025 * s;
    var band = max(abs(length(dq.yz) - br - 0.035) - 0.03, abs(dq.x) - 0.16);
    band = max(band, -(dq.y + 0.5));
    let lever = sd_rbox(dq - vec3f(0.0, -0.75 + 0.06 * s, 0.0), vec3f(0.08, 0.2, 0.12), 0.02);
    r = un(r, U2(min(band, lever), 2.0));
    if (s > 0.05) {
        let glow = max(abs(length(dq.yz) - 0.565) - 0.02 * s, abs(dq.x) - 0.15);
        r = un(r, U2(max(glow, -(dq.y + 0.5)), 8.0));
    }
    // the output flange, its marks counting the turns
    let fq = q - vec3f(2.75, 0.0, 0.0);
    let fy = rot2(a) * fq.yz;
    r = un(r, U2(w08_disc(fq, 0.48, 0.045), 7.0));
    let mk = sector(fy, 4.0);
    let marks = sd_box(vec3f(fq.x + 0.05, mk.x - 0.3, mk.y), vec3f(0.012, 0.15, 0.035));
    r = un(r, U2(marks, 3.0));
    let white = sd_box(vec3f(fq.x + 0.05, fy.x - 0.3, fy.y), vec3f(0.016, 0.16, 0.04));
    r = un(r, U2(white, 4.0));
    // the drive sprocket
    let sq = q - vec3f(3.6, 0.0, 0.0);
    let sb = length(sq.yz) - 1.0;
    if (sb < 0.3) {
        var spr = sd_gear(vec3f(sq.y, sq.x - 0.12, sq.z), 13.0, 0.88, 0.07, a);
        spr = min(spr, sd_gear(vec3f(sq.y, sq.x + 0.12, sq.z), 13.0, 0.88, 0.07, a));
        spr = min(spr, w08_disc(sq, 0.6, 0.1));
        spr = min(spr, w08_disc(sq, 0.2, 0.25));
        r = un(r, U2(spr, 6.0));
    } else {
        r = un(r, U2(sb, 6.0));
    }
    return r;
}

fn map_08(p: vec3f) -> vec2f {
    var r = U2(p.y + 1.6, 2.0);
    let bound = sd_box(p - vec3f(0.0, 0.0, 1.6), vec3f(4.1, 1.3, 3.3));
    if (bound > 0.3) { return un(r, U2(bound, 6.0)); }
    // the casing, cut open in front and above
    let cbox = sd_rbox(p - vec3f(0.0, -0.1, 0.1), vec3f(2.35, 1.05, 1.25), 0.15);
    var shell = abs(cbox) - 0.06;
    shell = max(shell, -(length(p.yz) - 0.16));
    shell = max(shell, -max(length(p.yz - vec2f(0.0, 0.85)) - 0.35, -p.x));
    let cut = max(-p.z, p.y - 0.35);
    r = un(r, U2(max(shell, cut), select(6.0, 3.0, cut > shell - 0.004)));
    // the differential cage, turning with the crown wheel
    let ca = w08_a.y;
    let cq = vec3f(p.x, rot2(ca) * p.yz);
    var cage = w08_disc(vec3f(abs(cq.x) - 0.62, cq.y, cq.z), 0.6, 0.04);
    cage = max(cage, -(length(cq.yz) - 0.12));
    let pin = max(length(cq.xz) - 0.06, abs(cq.y) - 0.6);
    cage = min(cage, pin);
    let bar = sd_box(vec3f(cq.x, abs(cq.y) - 0.52, cq.z), vec3f(0.62, 0.04, 0.08));
    cage = min(cage, bar);
    r = un(r, U2(cage, 0.0));
    // the crown wheel on the cage, the input pinion meshing its face
    let crown = w08_face(p - vec3f(0.75, 0.0, 0.0), 30.0, 1.0, 0.32, ca);
    let web = max(w08_disc(p - vec3f(0.66, 0.0, 0.0), 0.75, 0.03), -(length(p.yz) - 0.12));
    r = un(r, U2(min(crown, web), 1.0));
    let pq = p - vec3f(1.12, 0.0, 0.84);
    let pa = -w08_a.x + PI / 10.0;
    let pinion = sd_gear(vec3f(pq.x, pq.z, pq.y), 10.0, 0.28, 0.09, pa);
    let shaft = max(length(pq.xy) - 0.08, abs(pq.z - 1.8) - 1.8);
    r = un(r, U2(min(pinion, shaft), 1.0));
    // the coupling from the engine, with a mark
    let kq = pq - vec3f(0.0, 0.0, 2.6);
    let kxy = rot2(pa) * kq.xy;
    r = un(r, U2(sd_cyl(kq.xzy, 0.32, 0.06), 7.0));
    r = un(r, U2(sd_box(vec3f(kxy.x - 0.18, kxy.y, kq.z + 0.065), vec3f(0.12, 0.03, 0.01)), 3.0));
    // the spiders on the cross pin, and the two side gears
    var sq = cq;
    if (sq.y < 0.0) { sq = vec3f(sq.x, -sq.y, -sq.z); }
    let spider = sd_gear(sq - vec3f(0.0, 0.42, 0.0), 10.0, 0.25, 0.06, w08_sp);
    r = un(r, U2(spider, 1.0));
    let lside = w08_face(vec3f(p.x + 0.31, p.y, p.z), 16.0, 0.52, 0.22, w08_a.z);
    let rside = w08_face(vec3f(-p.x + 0.31, p.y, p.z), 16.0, 0.52, 0.22, -w08_a.w);
    r = un(r, U2(min(lside, rside), 0.0));
    // both sides out to the sprockets
    r = un(r, w08_side(p, -1.0, w08_a.z, w08_s.x));
    r = un(r, w08_side(p, 1.0, -w08_a.w, w08_s.y));
    return r;
}

fn look_08() -> Look {
    w08_setup();
    let k = smoothstep(0.0, 1.0, clamp(T / max(LEN, 1.0), 0.0, 1.0));
    let a = mix(-0.95, -0.25, k);
    let d = mix(7.6, 5.4, k);
    let at = vec3f(mix(0.0, -0.8, k), -0.15, 0.4);
    let eye = at + vec3f(d * sin(a), mix(3.4, 2.0, k), -d * cos(a));
    var l = look_default(eye, at);
    l.fov = 0.85;
    l.key = normalize(vec3f(-0.5, 0.85, -0.6));
    l.key_col = vec3f(1.0, 0.96, 0.9) * 1.3;
    return l;
}
