// A beaker of solution: the molecules a lens counts, each the molecule it is. The water's
// lattice of places from SL_LO in steps of SL_GAP, SL_NX by SL_NY by SL_NZ; place k holds
// D(SL_CELLS + k): 0 nothing, else 1 + its kind j + 16 x its turn's code (three angles about
// x, y, z in 64ths of a turn, six bits each). Kind j has D(1 + j) atoms at
// D(SL_TEMPLATES + 5 (16 j + a) ..): x, y, z from the molecule's middle, radius, element (0 C,
// 1 H, 2 O, 3 Cl, 4 the nucleophile's atom, 5 the carbocation's carbon, 6 a lobe of its empty
// p orbital, drawn as a glow, 7 a sodium ion, 8 and 9 where an ion's negative or positive
// charge sits, drawn as a glow). A burette stands over the beaker when D(SL_BURETTE) is 1, as
// full as D(SL_BURETTE + 1) (0 to 1) of its graduated length.

const SL_FLOOR: f32 = -1.0;
const SL_TOP: f32 = 1.4;
const SL_RIM: f32 = 1.65;
const SL_R: f32 = 2.0;
const SL_LO: vec3<f32> = vec3<f32>(-1.95, -1.0, -1.95);
const SL_GAP: f32 = 0.3;
const SL_NX: i32 = 13;
const SL_NY: i32 = 8;
const SL_NZ: i32 = 13;
const SL_CELLS: i32 = 16;
const SL_TEMPLATES: i32 = 1400;
const SL_BURETTE: i32 = 12;
// The burette: its axis at (SL_BX, SL_BZ), its glass SL_BR wide, graduated from SL_B0 up to SL_B1.
const SL_BX: f32 = 0.85;
const SL_BZ: f32 = -0.55;
const SL_BR: f32 = 0.1;
const SL_B0: f32 = 2.1;
const SL_B1: f32 = 4.5;

// The rotation a turn's code stands for: Rz(g) Ry(b) Rx(a), as the lens's Rust has it.
fn sl_turn(code: u32) -> mat3x3<f32> {
    let a = f32(code & 63u) / 64.0 * 6.2831853;
    let b = f32((code >> 6u) & 63u) / 64.0 * 6.2831853;
    let g = f32((code >> 12u) & 63u) / 64.0 * 6.2831853;
    let sa = sin(a); let ca = cos(a);
    let sb = sin(b); let cb = cos(b);
    let sg = sin(g); let cg = cos(g);
    // Columns of the matrix whose rows are the Rust's.
    return mat3x3<f32>(
        vec3<f32>(cg * cb, sg * cb, -sb),
        vec3<f32>(cg * sb * sa - sg * ca, sg * sb * sa + cg * ca, cb * sa),
        vec3<f32>(cg * sb * ca + sg * sa, sg * sb * ca - cg * sa, cb * ca),
    );
}

fn map_solution(p: vec3<f32>) -> vec2<f32> {
    // The bench, and the beaker's foot, rim and the water's edge: rings of glass.
    var o = U2(p.y - SL_FLOOR + 0.02, 0.0);
    o = un(o, U2(sd_torus(p - vec3<f32>(0.0, SL_FLOOR, 0.0), SL_R, 0.03), 13.0));
    o = un(o, U2(sd_torus(p - vec3<f32>(0.0, SL_RIM, 0.0), SL_R, 0.03), 13.0));
    if (D(SL_BURETTE) > 0.5) {
        // The burette's stopcock and tip, its top's lip and its graduation rings.
        let b = p - vec3<f32>(SL_BX, 0.0, SL_BZ);
        o = un(o, U2(sd_box(b - vec3<f32>(0.0, SL_B0 - 0.12, 0.0), vec3<f32>(0.16, 0.04, 0.04)), 13.0));
        o = un(o, U2(sd_capsule(b, vec3<f32>(0.0, SL_B0 - 0.1, 0.0), vec3<f32>(0.0, SL_RIM - 0.25, 0.0), 0.022), 13.0));
        o = un(o, U2(sd_torus(b - vec3<f32>(0.0, SL_B1 + 0.1, 0.0), SL_BR, 0.014), 13.0));
        let g = clamp(round((b.y - SL_B0) / 0.24), 0.0, 10.0);
        o = un(o, U2(sd_torus(b - vec3<f32>(0.0, SL_B0 + g * 0.24, 0.0), SL_BR + 0.004, 0.006), 13.0));
    }
    return o;
}

fn sl_albedo(e: f32) -> vec3<f32> {
    if (e < 0.5) { return lin(vec3<f32>(0.20, 0.21, 0.23)); }
    if (e < 1.5) { return lin(vec3<f32>(0.90, 0.91, 0.94)); }
    if (e < 2.5) { return lin(vec3<f32>(0.90, 0.18, 0.14)); }
    if (e < 3.5) { return lin(vec3<f32>(0.36, 0.84, 0.30)); }
    if (e < 4.5) { return lin(vec3<f32>(0.52, 0.30, 0.80)); }
    if (e > 6.5) { return lin(vec3<f32>(0.80, 0.62, 0.98)); }
    return lin(vec3<f32>(0.34, 0.30, 0.22));
}

// The burette's glass and the base in it, as see-through as the beaker's water.
fn sl_burette(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (D(SL_BURETTE) < 0.5) { return vec4<f32>(0.0); }
    let oc = ro.xz - vec2<f32>(SL_BX, SL_BZ);
    let b = dot(oc, rd.xz);
    let aa = dot(rd.xz, rd.xz);
    let c = dot(oc, oc) - SL_BR * SL_BR;
    let h = b * b - aa * c;
    if (h < 0.0 || aa < 1e-6) { return vec4<f32>(0.0); }
    let tw0 = (-b - sqrt(h)) / aa;
    let tw1 = (-b + sqrt(h)) / aa;
    let graze = pow(1.0 - clamp(sqrt(h) / (SL_BR * sqrt(aa)), 0.0, 1.0), 4.0);
    var col = vec3<f32>(0.0);
    for (var s = 0; s < 2; s++) {
        let tw = select(tw1, tw0, s == 0);
        let y = ro.y + rd.y * tw;
        if (tw > 0.0 && tw < tmax && y > SL_B0 - 0.08 && y < SL_B1 + 0.1) {
            col += lin(vec3<f32>(0.62, 0.80, 0.92)) * (0.05 + graze * 0.7);
        }
    }
    // The base inside, from the stopcock up to its level.
    let top = SL_B0 + clamp(D(SL_BURETTE + 1), 0.0, 1.0) * (SL_B1 - SL_B0);
    let ty0 = (SL_B0 - ro.y) / rd.y;
    let ty1 = (top - ro.y) / rd.y;
    let t0 = max(max(tw0, min(ty0, ty1)), 0.0);
    let t1 = min(min(tw1, max(ty0, ty1)), tmax);
    var a = clamp(length(col), 0.0, 0.4);
    if (t1 > t0) {
        let len = t1 - t0;
        col += lin(INK_VIOLET) * (0.25 + len * 1.6 + graze * 0.5);
        a = max(a, clamp(0.3 + len * 2.0, 0.0, 0.7));
        // The liquid's meniscus: a bright line at its level.
        let ym = ro.y + rd.y * t1;
        col += lin(INK_VIOLET) * smoothstep(0.03, 0.0, abs(ym - top)) * 0.8;
    }
    return vec4<f32>(col, a);
}

// The water: a faint blue body, brighter where the ray grazes the beaker's wall, and the
// molecules in it, found place by place along the ray through the lattice (a molecule stays
// inside its place, so the first one hit is the nearest), lit by the key light.
fn vol_solution(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let bu = sl_burette(ro, rd, tmax);
    let w = sl_water(ro, rd, tmax);
    return vec4<f32>(w.xyz + bu.xyz, max(w.w, bu.w));
}

fn sl_water(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let oc = ro.xz;
    let b = dot(oc, rd.xz);
    let aa = dot(rd.xz, rd.xz);
    let c = dot(oc, oc) - SL_R * SL_R;
    let h = b * b - aa * c;
    if (h < 0.0 || aa < 1e-6) { return vec4<f32>(0.0); }
    let tw0 = (-b - sqrt(h)) / aa;
    let tw1 = (-b + sqrt(h)) / aa;
    // The glass wall from the foot to the rim: a faint sheen where the ray crosses it.
    var glass = vec3<f32>(0.0);
    let graze = pow(1.0 - clamp(sqrt(h) / (SL_R * sqrt(aa)), 0.0, 1.0), 5.0);
    for (var s = 0; s < 2; s++) {
        let tw = select(tw1, tw0, s == 0);
        let y = ro.y + rd.y * tw;
        if (tw > 0.0 && tw < tmax && y > SL_FLOOR && y < SL_RIM) {
            glass += lin(vec3<f32>(0.62, 0.80, 0.92)) * (0.03 + graze * 0.5);
        }
    }
    let ty0 = (SL_FLOOR - ro.y) / rd.y;
    let ty1 = (SL_TOP - ro.y) / rd.y;
    var t0 = max(tw0, min(ty0, ty1));
    var t1 = min(tw1, max(ty0, ty1));
    t0 = max(t0, 0.0);
    t1 = min(t1, tmax);
    if (t1 <= t0) { return vec4<f32>(glass, clamp(length(glass), 0.0, 0.3)); }
    let n = vec3<f32>(f32(SL_NX), f32(SL_NY), f32(SL_NZ));
    let start = ro + rd * (t0 + 1e-4);
    var cell = floor((start - SL_LO) / SL_GAP);
    let stepv = sign(rd);
    let inv = 1.0 / max(abs(rd), vec3<f32>(1e-6));
    let next_edge = SL_LO + (cell + max(stepv, vec3<f32>(0.0))) * SL_GAP;
    var tnext = t0 + 1e-4 + (next_edge - start) * stepv * inv;
    let tstep = SL_GAP * inv;
    var hit_t = t1;
    var hit_c = vec3<f32>(0.0);
    var hit_e = 0.0;
    var found = false;
    var glow = vec3<f32>(0.0);
    for (var i = 0; i < 48; i++) {
        let tcell = min(min(tnext.x, tnext.y), tnext.z);
        if (all(cell >= vec3<f32>(0.0)) && all(cell < n)) {
            let k = i32(cell.x) + SL_NX * (i32(cell.y) + SL_NY * i32(cell.z));
            let v = u32(D(SL_CELLS + k));
            if (v > 0u) {
                let j = i32(v % 16u) - 1;
                let m = sl_turn(v / 16u);
                let mid = SL_LO + (cell + 0.5) * SL_GAP;
                let count = i32(D(1 + j));
                for (var q = 0; q < 16; q++) {
                    if (q >= count) { break; }
                    let at = SL_TEMPLATES + 5 * (16 * j + q);
                    let centre = mid + m * vec3<f32>(D(at), D(at + 1), D(at + 2));
                    let r = D(at + 3);
                    let e = D(at + 4);
                    if ((e > 5.5 && e < 6.5) || e > 7.5) {
                        // A glow, not a ball: a lobe of the empty p orbital (gold), or where an
                        // ion's charge sits (blue for negative, warm for positive).
                        let o2 = ro - centre;
                        let along = -dot(o2, rd);
                        let d2 = dot(o2, o2) - along * along;
                        var ink = lin(INK_GOLD) * 0.7;
                        if (e > 7.5 && e < 8.5) { ink = lin(INK_COOL) * 0.6; }
                        if (e > 8.5) { ink = lin(INK_HOT) * 0.55; }
                        if (along > 0.0) {
                            glow += ink * exp(-d2 / (r * r * 0.6));
                        }
                        continue;
                    }
                    let hit = ball(ro, rd, centre, r);
                    if (hit.y >= hit.x && hit.x > 0.0 && hit.x < hit_t) {
                        hit_t = hit.x;
                        hit_c = centre;
                        hit_e = e;
                        found = true;
                    }
                }
            }
            if (found) { break; }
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
    let water = lin(vec3<f32>(0.44, 0.73, 1.0)) * (len * 0.025 + graze * 0.4);
    let wa = clamp(len * 0.035, 0.0, 0.22);
    if (!found) { return vec4<f32>(water + glow + glass, clamp(wa + length(glow) * 0.5, 0.0, 1.0)); }
    let p = ro + rd * hit_t;
    let nrm = normalize(p - hit_c);
    let albedo = sl_albedo(hit_e);
    let dif = max(dot(nrm, KEY), 0.0);
    let fill = 0.35 + 0.25 * nrm.y;
    let spec = pow(max(dot(reflect(rd, nrm), KEY), 0.0), 40.0) * 0.45;
    let rim = pow(1.0 - max(dot(nrm, -rd), 0.0), 3.0) * 0.25;
    var col = albedo * (dif * 1.1 + fill * 0.4) + vec3<f32>(spec) + albedo * rim;
    if (abs(hit_e - 5.0) < 0.5) {
        // The carbocation's charged carbon glows faintly gold.
        col += lin(INK_GOLD) * 0.5;
    }
    return vec4<f32>(water + glass + glow + col * (1.0 - wa), 1.0);
}

fn paint_solution(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
