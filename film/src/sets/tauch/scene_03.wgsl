// Scene 03: tiefenruder. The boat in profile, cut open: two handwheels in
// the control room drive push rods fore and aft; each rod works a crank
// on a hydroplane's shaft, and the bow and stern planes turn. Bow planes
// down, stern planes follow, and the whole boat pitches down by the head
// and goes deeper, then levels off.

var<private> t03_bow: f32;
var<private> t03_stern: f32;
var<private> t03_pitch: f32;
var<private> t03_dep: f32;

const T03_BZ: f32 = 4.75;
const T03_SZ: f32 = -5.7;

// A hydroplane on its shaft (axis x) at z0, y0, turned by a; with a crank
// arm inside the hull.
fn t03_plane(p: vec3f, z0: f32, y0: f32, a: f32, span: f32) -> vec2f {
    var q = vec3f(abs(p.x), p.y - y0, p.z - z0);
    let yz = rot2(a) * q.yz;
    let fq = vec3f(q.x - span * 0.5 - 0.2, yz.x, yz.y + 0.05);
    let th = 0.035 * (1.0 - abs(fq.z / 0.22));
    let foil = sd_box(fq, vec3f(span * 0.5, max(th, 0.004), 0.22));
    var r = U2(foil * 0.9, 12.0);
    r = un(r, U2(max(length(q.yz) - 0.035, q.x - span - 0.25), 7.0));
    // the crank: an arm from the shaft at the middle
    let arm = sd_capsule(vec3f(q.x, yz.x, yz.y), vec3f(0.12, 0.0, 0.0), vec3f(0.12, 0.28, 0.0), 0.025);
    r = un(r, U2(arm, 1.0));
    return r;
}

// A handwheel with axis x at (x0, y0, z0), turned by a.
fn t03_wheel(p: vec3f, c: vec3f, a: f32) -> f32 {
    let q = p - c;
    let w = rot2(a) * q.yz;
    let rim = length(vec2f(length(w) - 0.16, q.x)) - 0.018;
    let s = sector(w, 6.0);
    let spoke = max(length(vec2f(s.y, q.x)) - 0.01, length(w) - 0.16);
    let knob = length(vec3f(q.x - 0.05, s.x - 0.16, s.y)) - 0.03;
    return min(min(rim, spoke), knob);
}

fn map_03(p0: vec3f) -> vec2f {
    // the boat's frame: pitched and sunk
    var p = p0 - vec3f(0.0, -t03_dep, 0.0);
    let yz = rot2(t03_pitch) * p.yz;
    p = vec3f(p.x, yz);
    var r = t00_boat(p, -0.3, 4.7, B * 0.6);
    // everything else lies in the boat's box: skip it only past that
    if (sd_box(p - vec3f(0.0, 0.4, -0.2), vec3f(1.3, 1.7, 6.9)) > r.x) { return r; }
    r = un(r, t03_plane(p, T03_BZ, 0.1, t03_bow, 0.95));
    r = un(r, t03_plane(p, T03_SZ, 0.0, t03_stern, 0.6));
    // the handwheels and the push rods from them to the cranks
    let w1 = t03_wheel(p, vec3f(0.42, 0.25, 0.25), t03_bow * 12.0);
    let w2 = t03_wheel(p, vec3f(0.42, 0.25, -0.15), t03_stern * 12.0);
    r = un(r, U2(min(w1, w2), 3.0));
    let bt = vec3f(0.12, 0.1 + 0.28 * cos(t03_bow), T03_BZ + 0.28 * sin(t03_bow));
    let st = vec3f(0.12, 0.28 * cos(t03_stern), T03_SZ + 0.28 * sin(t03_stern));
    let br = sd_capsule(p, vec3f(0.38, 0.25, 0.25 + t03_bow * 0.28), bt + vec3f(0.0, 0.0, 0.0), 0.018);
    let sr = sd_capsule(p, vec3f(0.38, 0.25, -0.15 + t03_stern * 0.28), st, 0.018);
    r = un(r, U2(min(br, sr), 7.0));
    // the depth gauge: a dial whose needle follows the depth
    let gq = p - vec3f(0.5, 0.48, 0.05);
    let dial = max(length(gq.yz) - 0.11, abs(gq.x) - 0.012);
    r = un(r, U2(dial, 4.0));
    let na = -t03_dep * 1.2;
    let nq = rot2(na) * gq.yz;
    r = un(r, U2(sd_box(vec3f(gq.x - 0.02, nq.x - 0.045, nq.y), vec3f(0.006, 0.05, 0.008)), 2.0));
    return r;
}

fn look_03() -> Look {
    let nb = LEN * 125.0 / 60.0;
    let b = B * 32.0 / nb;
    // the wheels go over on the beat: bow first, stern after
    let bw = floor(clamp(b - 2.0, 0.0, 4.0)) + smoothstep(0.0, 0.4, fract(clamp(b - 2.0, 0.0, 4.0)));
    let back = smoothstep(20.0, 24.0, b);
    t03_bow = -0.1 * bw * (1.0 - back) + 0.12 * back * (1.0 - smoothstep(26.0, 30.0, b));
    t03_stern = -0.32 * smoothstep(5.0, 9.0, b) * (1.0 - back) + 0.2 * back * (1.0 - smoothstep(27.0, 31.0, b));
    t03_pitch = -0.2 * smoothstep(6.0, 14.0, b) * (1.0 - smoothstep(20.0, 28.0, b));
    t03_dep = 2.5 * smoothstep(6.0, 28.0, b);
    // close on the bow planes, then aft along the rods to the stern planes
    let zb = mix(4.4, -5.2, smoothstep(11.0, 17.0, b));
    let wyz = rot2(-t03_pitch) * vec2f(0.1, zb);
    let at = vec3f(0.5, wyz.x - t03_dep, wyz.y);
    let a = 0.55 + 0.25 * sin(b * 0.2);
    var l = t00_look(at + vec3f(2.9 * cos(a), 0.9, 2.9 * sin(a) - select(0.0, 1.2, zb > 0.0)), at);
    l.fov = 0.95;
    return l;
}
