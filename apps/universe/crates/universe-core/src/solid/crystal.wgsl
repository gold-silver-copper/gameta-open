// A salt crystal dissolving in a beaker of water. The solid: D(0) ions stacked in their
// rock-salt order, layer by layer from the floor, D(1) ions an edge, D(2) apart, A+ (blue,
// small) and B- (orange, large) alternating. The water: a lattice of places from CR_LO in
// steps of CR_GAP, CR_NX by CR_NY by CR_NZ, place k holding nothing, an A+ or a B- as
// D(CR_CELLS + k) is 0, 1 or 2 (the model's counts, laid out by the lens).

const CR_FLOOR: f32 = -1.0;
const CR_TOP: f32 = 1.5;
const CR_R: f32 = 2.0;
const CR_LO: vec3<f32> = vec3<f32>(-1.7, -1.0, -1.3);
const CR_GAP: f32 = 0.2;
const CR_NX: i32 = 17;
const CR_NY: i32 = 12;
const CR_NZ: i32 = 13;
const CR_CELLS: i32 = 16;

fn cr_ion(p: vec3<f32>, centre: vec3<f32>, cation: bool, a: f32) -> vec2<f32> {
    let r = select(a * 0.47, a * 0.33, cation);
    return U2(sd_sphere(p - centre, r), select(20.0, 19.0, cation));
}

fn map_crystal(p: vec3<f32>) -> vec2<f32> {
    // The bench under the beaker, and the beaker's foot and rim: two rings of glass.
    var o = U2(p.y - CR_FLOOR + 0.02, 0.0);
    o = un(o, U2(sd_torus(p - vec3<f32>(0.0, CR_FLOOR, 0.0), CR_R, 0.025), 13.0));
    o = un(o, U2(sd_torus(p - vec3<f32>(0.0, CR_TOP + 0.25, 0.0), CR_R, 0.025), 13.0));
    let n = D(0);
    let s = max(D(1), 1.0);
    let a = max(D(2), 0.01);
    // The crystal.
    if (n > 0.5) {
        let half = (s - 1.0) * 0.5;
        let layers = ceil(n / (s * s));
        let lo = vec3<f32>(-half * a, CR_FLOOR + a * 0.5, -half * a);
        let top = lo.y + (layers - 1.0) * a;
        let bound = sd_box(
            p - vec3<f32>(0.0, (lo.y + top) * 0.5, 0.0),
            vec3<f32>(half * a + a * 0.5, (top - lo.y) * 0.5 + a * 0.5, half * a + a * 0.5),
        );
        if (bound < 0.1) {
            // The ions of the eight places round p (no other can be nearer).
            let f = (p - lo) / a;
            let base = floor(f);
            var d = U2(max(bound, 0.0) + a * 0.5, 0.0);
            for (var i = 0; i < 8; i++) {
                let c = base + vec3<f32>(f32(i & 1), f32((i >> 1) & 1), f32((i >> 2) & 1));
                if (any(c < vec3<f32>(0.0)) || c.x > s - 1.0 || c.z > s - 1.0 || c.y > layers - 1.0) { continue; }
                let idx = c.y * s * s + c.z * s + c.x;
                if (idx >= n) { continue; }
                d = un(d, cr_ion(p, lo + c * a, (u32(c.x + c.y + c.z) % 2u) == 0u, a));
            }
            o = un(o, d);
        } else {
            o = un(o, U2(bound, 0.0));
        }
    }
    return o;
}

// The place of the ion in water cell `c` (a fixed small offset in its cell).
fn cr_place(c: vec3<f32>) -> vec3<f32> {
    return CR_LO + (c + 0.5) * CR_GAP + (hash3(c) - 0.5) * CR_GAP * 0.15;
}

// The water: a faint blue body in the beaker, brighter where the ray grazes its wall; and the
// ions in it, found cell by cell along the ray through the water's lattice (an ion stays
// inside its cell, so the first one hit is the nearest), lit by the key light.
fn vol_crystal(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let oc = ro.xz;
    let b = dot(oc, rd.xz);
    let aa = dot(rd.xz, rd.xz);
    let c = dot(oc, oc) - CR_R * CR_R;
    let h = b * b - aa * c;
    if (h < 0.0 || aa < 1e-6) { return vec4<f32>(0.0); }
    var t0 = (-b - sqrt(h)) / aa;
    var t1 = (-b + sqrt(h)) / aa;
    let ty0 = (CR_FLOOR - ro.y) / rd.y;
    let ty1 = (CR_TOP - ro.y) / rd.y;
    t0 = max(t0, min(ty0, ty1));
    t1 = min(t1, max(ty0, ty1));
    t0 = max(t0, 0.0);
    t1 = min(t1, tmax);
    if (t1 <= t0) { return vec4<f32>(0.0); }
    // The ions: march the lattice's cells from where the ray enters the water.
    let a = max(D(2), 0.01);
    let n = vec3<f32>(f32(CR_NX), f32(CR_NY), f32(CR_NZ));
    let start = ro + rd * (t0 + 1e-4);
    var cell = floor((start - CR_LO) / CR_GAP);
    let stepv = sign(rd);
    let inv = 1.0 / max(abs(rd), vec3<f32>(1e-6));
    let next_edge = CR_LO + (cell + max(stepv, vec3<f32>(0.0))) * CR_GAP;
    var tnext = t0 + 1e-4 + (next_edge - start) * stepv * inv;
    let tstep = CR_GAP * inv;
    var hit_t = t1;
    var hit_c = vec3<f32>(0.0);
    var cation = false;
    var found = false;
    for (var i = 0; i < 64; i++) {
        let tcell = min(min(tnext.x, tnext.y), tnext.z);
        if (all(cell >= vec3<f32>(0.0)) && all(cell < n)) {
            let k = i32(cell.x) + CR_NX * (i32(cell.y) + CR_NY * i32(cell.z));
            let held = D(CR_CELLS + k);
            if (held > 0.5) {
                let is_cation = held < 1.5;
                let r = select(a * 0.47, a * 0.33, is_cation);
                let centre = cr_place(cell);
                let hit = ball(ro, rd, centre, r);
                if (hit.y >= hit.x && hit.x > 0.0 && hit.x < hit_t) {
                    hit_t = hit.x;
                    hit_c = centre;
                    cation = is_cation;
                    found = true;
                    break;
                }
            }
        }
        if (tcell > t1) { break; }
        if (tnext.x <= tnext.y && tnext.x <= tnext.z) {
            cell.x += stepv.x; tnext.x += tstep.x;
        } else if (tnext.y <= tnext.z) {
            cell.y += stepv.y; tnext.y += tstep.y;
        } else {
            cell.z += stepv.z; tnext.z += tstep.z;
        }
    }
    let len = hit_t - t0;
    let edge = pow(1.0 - clamp(sqrt(h) / (CR_R * sqrt(aa)), 0.0, 1.0), 6.0);
    let water = lin(vec3<f32>(0.44, 0.73, 1.0)) * (len * 0.03 + edge * 0.5);
    let wa = clamp(len * 0.04, 0.0, 0.25);
    if (!found) { return vec4<f32>(water, wa); }
    let p = ro + rd * hit_t;
    let nrm = normalize(p - hit_c);
    let albedo = select(lin(INK_HOT) * 0.65, lin(INK_COOL) * 0.6, cation);
    let dif = max(dot(nrm, KEY), 0.0);
    let fill = 0.35 + 0.25 * nrm.y;
    let spec = pow(max(dot(reflect(rd, nrm), KEY), 0.0), 40.0) * 0.5;
    let rim = pow(1.0 - max(dot(nrm, -rd), 0.0), 3.0) * 0.25;
    let col = albedo * (dif * 1.1 + fill * 0.35) + vec3<f32>(spec) + albedo * rim;
    return vec4<f32>(water + col * (1.0 - wa), 1.0);
}

fn paint_crystal(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
