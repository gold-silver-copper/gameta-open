// Quasi-spheres' field (`quasi_spheres.rs`): in each storey, the tiling of
// space by a sphairahedron's images under its group of inversions -- the
// tiles of the side below solid, those of the side above air, the
// quasi-sphere between them -- found by folding the point into the
// sphairahedron (the iterated inversion system). The spheres a point could
// not leave after the visit's generations are drawn solid: pearls along
// the quasi-sphere, the size the generations leave them.
fn quasi_spheres_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = quasi_spheres_unit(r);
    let grow = quasi_spheres_grow(r);
    let storey = quasi_spheres_storey(r);
    let reach = quasi_spheres_reach(r);
    let ra = quasi_spheres_ra(r);
    let rb = quasi_spheres_rb(r);
    let edge = vec3<f32>(0.5, quasi_spheres_lift(r), 0.5);
    // In the storey's cell, every other one upside down: the prism's
    // mirrors fall on the cell's faces, so the mirror is the group's.
    var q = mirrored(r, QUASI_SPHERES_CELLS, p) / unit;
    let height = abs(q.y);
    // The visit's generations of spheres (as many more as the sheets are
    // grown, so the least keeps its size), or fewer where the cell
    // resolves no more (about half the size each): the same for every
    // point at a cell, so a sphere is drawn whole or opened whole.
    let most = folds_for(unit * ra, cell * 2.0, 2.0, grow, 0u, quasi_spheres_generations(r));
    var dr = 1.0;
    var depth = 0u;
    // How far the point is from every sphere it was folded past, in the
    // world: a point no further inside than that is folded the same way.
    var guard = INF;
    for (var i = 0u; i <= most; i++) {
        // Into the prism's quarter `0 <= x, z <= 1/2`: its mirrors, and
        // the axis's own (the sphairahedron's symmetry, which normalises
        // the group, so the limit set is the same).
        q = vec3<f32>(abs(q.x - round(q.x)), q.y, abs(q.z - round(q.z)));
        let a2 = dot(q, q);
        let vb = q - edge;
        let b2 = dot(vb, vb);
        let in_a = a2 < ra * ra;
        let in_b = b2 < rb * rb;
        guard = min(guard, min(abs(sqrt(a2) - ra), abs(sqrt(b2) - rb)) / dr);
        if !(in_a || in_b) || depth >= most {
            break;
        }
        // Where the two overlap they are orthogonal, so either first
        // takes the point to the same place in as many inversions.
        if in_a {
            let k = ra * ra / max(a2, 1e-12);
            q *= k;
            dr *= k;
        } else {
            let k = rb * rb / max(b2, 1e-12);
            q = edge + vb * k;
            dr *= k;
        }
        depth += 1u;
    }
    // Out of every sphere, the point is in the sphairahedron, on one side
    // of the spheres or the other: below the lowest the vertical through
    // it meets (the spheres cover the prism's floor plan, so they part the
    // two sides), solid, else air -- the spheres the nearest the other side
    // can be. Still in one after the last generation: that sphere is drawn
    // solid, as deep as the point is in it and no deeper than the spheres
    // it was folded past.
    var d = min(length(q) - ra, length(q - edge) - rb) / dr;
    let pearl = d < 0.0;
    if pearl {
        d = max(d, -guard);
    } else {
        var bottom = INF;
        let sa = ra * ra - dot(q.xz, q.xz);
        if sa > 0.0 {
            bottom = -sqrt(sa);
        }
        let off = q.xz - edge.xz;
        let sb = rb * rb - dot(off, off);
        if sb > 0.0 {
            bottom = min(bottom, edge.y - sqrt(sb));
        }
        if q.y < bottom {
            d = -d;
        }
    }
    // The maps back are Möbius: across a ball that reaches no further than
    // the spheres, the stretch at its far side is at most twice that at the
    // point (the pole of the maps back lies in the last sphere inverted).
    if depth > 0u {
        d *= 0.5;
    }
    // The next storey's quasi-sphere is at least the spacing less both
    // reaches away. Every other storey upside down, the air of one faces
    // the air of the next, and the solid the solid.
    let next = storey - height - reach;
    let dist = clamp(d, -next, next) * unit;
    let tone = f32(depth) / f32(max(most, 1u));
    var glow = 0.0;
    if quasi_spheres_glows(r) && pearl {
        glow = smoothstep(0.5, 1.0, tone) * 0.8;
    }
    return Sample(dist, 0.15 + 0.8 * tone, glow);
}
