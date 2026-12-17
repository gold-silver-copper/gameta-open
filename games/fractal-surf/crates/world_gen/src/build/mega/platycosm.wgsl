// Platycosms' field (`platycosm.rs`): space as the universal cover of a
// compact flat 3-manifold -- a lattice of cells and, besides its
// translations, a screw or a glide that turns or mirrors what it moves --
// with one sculpture in the manifold, so every copy of it round the player
// is that one sculpture, turned or mirrored as the manifold's holonomy
// says.
//
// The orbit of the sculpture is the union of a few lattices of copies, one
// for each coset of the translations: for each coset's isometry
// `x -> R x + t`, the point taken back by it, `R^-1 (p - t)`, sees that
// lattice as plain translates, so the nearest copy in it is the one in the
// same cell, and the rest are past the cell's faces. Every map is an
// isometry: the bound is the sculpture's own, exact.

// The sculpture, `u` metres from its centre, `size` its scale, `arm` and
// `tube` its arms' and ring's radii: a hub with
// three arms of different lengths along `x`, `y`, `z`, ending in a cube, a
// ball and a ring -- a right-handed triad, so a mirrored copy is told from
// a turned one. (d, tone, ring glow).
fn platycosm_sculpture(u: vec3<f32>, size: f32, arm: f32, tube: f32) -> vec3<f32> {
    var d = sphere(u, size * 0.24);
    var tone = 0.5;
    let x = min(segment(u, vec3<f32>(0.0), vec3<f32>(size, 0.0, 0.0)) - arm,
        cuboid(u - vec3<f32>(size, 0.0, 0.0), vec3<f32>(size * 0.2)));
    if x < d {
        d = x;
        tone = 0.15;
    }
    let y = min(segment(u, vec3<f32>(0.0), vec3<f32>(0.0, size * 0.72, 0.0)) - arm,
        sphere(u - vec3<f32>(0.0, size * 0.72, 0.0), size * 0.2));
    if y < d {
        d = y;
        tone = 0.85;
    }
    let ring = torus_y(vec3<f32>(u.x, u.z - size * 0.62, u.y), size * 0.18, tube);
    let z = min(segment(u, vec3<f32>(0.0), vec3<f32>(0.0, 0.0, size * 0.45)) - arm, ring);
    var glow = 0.0;
    if z < d {
        d = z;
        tone = 0.65;
        glow = select(0.0, 1.0, ring <= z);
    }
    return vec3<f32>(d, tone, glow);
}

// Coset `k` of manifold `kind` taken back from `x` (metres in the cell's
// box from its corner, `s` the box): `R^-1 (x - t)`.
fn platycosm_back(kind: u32, k: u32, x: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    if kind == 0u {
        // The tetracosm: a quarter turn about `y` and a quarter of the
        // box up, `k` times.
        let v = x - vec3<f32>(0.0, f32(k) * 0.25 * s.y, 0.0);
        switch k {
            case 1u: { return vec3<f32>(-v.z, v.y, v.x); }
            case 2u: { return vec3<f32>(-v.x, v.y, -v.z); }
            case 3u: { return vec3<f32>(v.z, v.y, -v.x); }
            default: { return v; }
        }
    }
    if kind == 1u {
        // The didicosm (Hantzsche-Wendt): three half-turn screws about
        // axes that never meet.
        switch k {
            case 1u: { return vec3<f32>(x.x - 0.5 * s.x, 0.5 * s.y - x.y, -x.z); }
            case 2u: { return vec3<f32>(-x.x, x.y - 0.5 * s.y, 0.5 * s.z - x.z); }
            case 3u: { return vec3<f32>(0.5 * s.x - x.x, -x.y, x.z - 0.5 * s.z); }
            default: { return x; }
        }
    }
    // The first amphicosm: a glide, mirrored across `y = 0` and moved half
    // the box along `x`.
    if k == 1u {
        return vec3<f32>(x.x - 0.5 * s.x, -x.y, x.z);
    }
    return x;
}

fn platycosm_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let kind = platycosm_kind(r);
    let c = cell_in(r, PLATYCOSM_CELLS, p);
    let s = regions[r].frames[PLATYCOSM_CELLS].size.xyz;
    let x = c.local + s * 0.5;
    let at = platycosm_centre(r) * s;
    let size = platycosm_size(r);
    // The arms and the ring as thick as authored (`fine`). Parts finer than
    // the cell stand at about half a cell, but never so thick the
    // sculpture leaves its box: what it reaches is its long arm's cube's
    // corner, its arm's end, or its ring's rim.
    let fine = platycosm_fine(r);
    let most = min3(s) * 0.48;
    let arm = min(max(fine * 0.13, cell * 0.6), most - size);
    let tube = min(max(fine * 0.07, cell * 0.6), most - size * 0.8);
    let reach = max(size * 1.35, max(size + arm, size * 0.8 + tube));
    let cosets = select(4u, 2u, kind == 2u);
    var best = Sample(INF, 0.5, 0.0);
    for (var k = 0u; k < cosets; k++) {
        let q = platycosm_back(kind, k, x, s) - at;
        let u = q - s * round(q / s);
        let shape = platycosm_sculpture(u, size, arm, tube);
        // The coset's other copies: past this box's faces, each at most
        // `reach` into its own.
        let rest = min3(s * 0.5 - abs(u)) + min3(s) * 0.5 - reach;
        var glow = 0.0;
        if platycosm_glows(r) {
            glow = shape.z * 0.9;
        }
        best = sample_or(best, Sample(min(shape.x, rest), shape.y, glow));
    }
    return best;
}
