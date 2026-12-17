// Kissing Schottky's field (`schottky.rs`): the orbit of the seeds (a bubble
// at each lattice point, a ball at each cell's corner) under the inversions
// in six kissing spheres round each lattice point -- the iterated inversion
// system: the point folded into the lattice's cell, the cube's mirrors
// (which carry the spheres to one another, so the orbit is the same) and
// out of the spheres, until it is outside them all.
fn schottky_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = schottky_unit(r);
    let grow = schottky_grow(r);
    let radius = schottky_radius(r);
    let bubble = schottky_bubble(r);
    let corner = schottky_corner(r);
    let r2 = radius * radius;
    // In `x >= y >= z >= 0`, the only sphere that can hold the point is
    // the one on `+x` (its twin across the face is no nearer).
    let centre = vec3<f32>(schottky_reach(r), 0.0, 0.0);
    var q = cell_in(r, SCHOTTKY_CELLS, p).local / unit;
    // The visit's generations (as many more as the lattice is grown, so
    // the least keeps its size), or fewer where the cell resolves no more
    // (each about half the last): the same for every point at a cell.
    let most = folds_for(unit * radius, cell * 2.0, 2.0, grow, 0u, schottky_generations(r));
    var dr = 1.0;
    var depth = 0u;
    // No solid is deeper than any sphere the point was folded past.
    var guard = INF;
    for (var i = 0u; i <= most; i++) {
        q = fold_cube(q - 2.0 * round(q * 0.5));
        let v = q - centre;
        let v2 = dot(v, v);
        guard = min(guard, abs(sqrt(v2) - radius) / dr);
        if v2 >= r2 || depth >= most {
            break;
        }
        let k = r2 / max(v2, 1e-12);
        q = centre + v * k;
        dr *= k;
        depth += 1u;
    }
    let s = length(q - centre) - radius;
    var d = 0.0;
    var pearl = false;
    if s < 0.0 {
        // A sphere the generations leave whole: solid.
        pearl = true;
        d = -min(-s / dr, guard);
    } else {
        // Outside every sphere: the seeds, and the spheres (behind which
        // lie the seeds' images) no nearer than they are.
        var seed = INF;
        if bubble > 0.0 {
            seed = length(q) - bubble;
        }
        if corner > 0.0 {
            seed = min(seed, length(q - vec3<f32>(1.0)) - corner);
        }
        if seed < 0.0 {
            // A seed may reach into the spheres: what lies past them is
            // their images, solid or not.
            d = -min(min(-seed, s) / dr, guard);
        } else {
            d = min(seed, s) / dr;
        }
    }
    // The maps back are Möbius: across a ball that reaches no further than
    // the spheres, the stretch at its far side is at most twice that at the
    // point (the pole of the maps back lies in the last sphere inverted).
    if depth > 0u {
        d *= 0.5;
    }
    let tone = f32(depth) / f32(max(most, 1u));
    var glow = 0.0;
    if schottky_glows(r) && pearl {
        glow = smoothstep(0.4, 1.0, tone) * 0.85;
    }
    return Sample(d * unit, 0.15 + 0.8 * tone, glow);
}
