// Scene 09: der Zeppelin. Inside a rigid airship's frame: polygonal ring
// girders of lattice bracing, longitudinal girders, the keel walkway and
// the pale gas cells above it. The camera flies down the keel, a ring
// passing on every beat, then out through the nose to see the whole frame
// against the dusk.

const S09_GAP: f32 = 1.6;      // ring spacing
const S09_RINGS: f32 = 22.0;   // rings, nose to tail
const S09_R: f32 = 2.4;        // the hull's widest radius

// The hull's radius at z: a long parallel middle, rounded nose and tail.
fn s09_radius(z: f32) -> f32 {
    let half = S09_GAP * S09_RINGS * 0.5;
    let zn = clamp(z / half - 1.0, -1.0, 1.0);
    return S09_R * sqrt(max(1.0 - pow(abs(zn), 3.0), 0.02));
}

// A lattice girder lying along local y: two chords and zigzag bracing.
fn s09_girder(q: vec3<f32>, w: f32, cell: f32) -> f32 {
    let chords = min(length(vec2<f32>(q.x, q.z - w)), length(vec2<f32>(q.x, q.z + w))) - 0.018;
    let apex = length(vec2<f32>(q.x - w * 1.3, q.z)) - 0.014;
    let y = q.y - cell * round(q.y / cell);
    let b1 = sd_capsule(vec3<f32>(q.x, y, q.z), vec3<f32>(0.0, -cell * 0.5, w), vec3<f32>(0.0, cell * 0.5, -w), 0.008);
    let b2 = sd_capsule(vec3<f32>(q.x, y, abs(q.z)), vec3<f32>(0.0, -cell * 0.5, w), vec3<f32>(w * 1.3, cell * 0.5, 0.0), 0.007);
    return min(min(chords, apex), min(b1, b2));
}

fn map_09(p: vec3<f32>) -> vec2<f32> {
    let len = S09_GAP * S09_RINGS;
    // which ring: the nearest within the hull
    let k = clamp(round(p.z / S09_GAP), 0.0, S09_RINGS);
    let zk = k * S09_GAP;
    let rk = s09_radius(zk);
    let rz = s09_radius(p.z);
    let rr = length(p.xy);
    // everything lies within the hull: a cheap bound first
    let hull = max(rr - S09_R - 0.2, max(-p.z - 0.3, p.z - len - 0.3));
    if (hull > 0.15) {
        return U2(hull, 0.0);
    }
    var r = U2(1e9, 0.0);
    // the ring: a 16-sided polygon of lattice girder
    let sk = sector(p.xy, 16.0);
    let ring = s09_girder(vec3<f32>(sk.x - rk * cos(PI / 16.0) + 0.0, sk.y, p.z - zk), 0.07, 0.16);
    // and its wire bracing: a few radial chords
    let sw = sector(rot2(PI / 8.0) * p.xy, 8.0);
    let wire = max(length(vec2<f32>(sw.y, p.z - zk)) - 0.004, rr - rk);
    r = un(r, U2(min(ring, wire), 7.0));
    // the longitudinal girders at the polygon's corners, between rings
    let sc = sector(rot2(PI / 16.0) * p.xy, 16.0);
    let lon = s09_girder(vec3<f32>(sc.x - rz + 0.02, p.z, sc.y), 0.04, 0.4);
    r = un(r, U2(max(lon, max(-p.z, p.z - len)), 0.0));
    // the keel: a walkway with handrails at the bottom
    let ky = -rz + 0.22;
    let plank = sd_box(vec3<f32>(p.x, p.y - ky, p.z - len * 0.5), vec3<f32>(0.18, 0.012, len * 0.5));
    r = un(r, U2(plank, 2.0));
    let rail = length(vec2<f32>(abs(p.x) - 0.2, p.y - ky - 0.3)) - 0.01;
    let pz = p.z - 0.4 * round(p.z / 0.4);
    let post = length(vec2<f32>(abs(p.x) - 0.2, pz)) - 0.008;
    r = un(r, U2(max(min(rail, max(post, abs(p.y - ky - 0.15) - 0.15)), max(-p.z, p.z - len)), 7.0));
    // the gas cells: pale soft bags filling each bay above the keel
    let bay = clamp(floor(p.z / S09_GAP), 0.0, S09_RINGS - 1.0);
    let zc = (bay + 0.5) * S09_GAP;
    let bz = (p.z - zc) / (S09_GAP * 0.5);
    let rc = min(s09_radius(zc - S09_GAP * 0.45), s09_radius(zc + S09_GAP * 0.45)) - 0.22;
    var cell = rr - rc * (1.0 - 0.1 * bz * bz) + 0.01 * sin(atan2(p.y, p.x) * 24.0);
    cell = max(cell, abs(p.z - zc) - S09_GAP * 0.46);
    cell = max(cell, -p.y - rk * 0.62);
    r = un(r, U2(cell * 0.8, 4.0));
    return r;
}

fn look_09() -> Look {
    let len = S09_GAP * S09_RINGS;
    // a ring a beat down the keel, then out of the nose and around
    let zin = S09_GAP * (B + 1.0);
    let out = smoothstep(len - 3.0, len + 4.0, zin);
    let ein = vec3<f32>(0.0, -s09_radius(min(zin, len)) + 0.62, zin);
    let ain = ein + vec3<f32>(0.0, 0.05, 2.0);
    let k = smoothstep(len + 1.0, len + 15.0, zin);
    let a = mix(0.2, 2.1, k);
    let d = mix(4.0, 26.0, k);
    let c = vec3<f32>(0.0, 0.0, mix(len, len * 0.5, k));
    let eout = c + vec3<f32>(sin(a) * d, mix(0.5, 6.0, k), cos(a) * d);
    var l = look_default(mix(ein, eout, out), mix(ain, c, out));
    l.fov = mix(1.25, 0.95, out);
    l.top = mix(vec3<f32>(0.05, 0.06, 0.08), vec3<f32>(0.08, 0.09, 0.22), out);
    l.bottom = mix(vec3<f32>(0.02), vec3<f32>(0.75, 0.35, 0.15), out);
    l.key = normalize(vec3<f32>(-0.5, 0.35, -0.8));
    l.key_col = vec3<f32>(1.0, 0.8, 0.6);
    return l;
}
