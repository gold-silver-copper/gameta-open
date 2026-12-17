// Sierpinski's field (`sierpinski.rs`): Sierpinski tetrahedra, a framework
// of them one to a cell, or scattered on a body-centred lattice. Its block
// is `Tetrahedra::gpu`'s.
fn sierpinski_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    if world.seeds.w != 0u {
        // Five exact bisections: each 1,536 m tetrahedron ends in 48 m
        // facets. Truncate the thickened tips at the leaf cube plus 3 m;
        // the joints still overlap, with level faces among the 55° banks.
        let q = fractal_point(r, SIERPINSKI_LANDSCAPE, p, vec3<f32>(-584.0, 435.0, -537.0));
        let s = sierpinski(q / 768.0, 5u, 2.0);
        let face = s.x * 768.0 - sierpinski_joint(r);
        let tip = s.z * 768.0 - 27.0;
        let rim = smoothstep(-4.0, 0.0, tip - face);
        let tone = 0.16 + 0.43 * s.y + 0.25 * smoothstep(-768.0, 768.0, q.y);
        return Sample(max(face, tip), mix(tone, 0.97, rim), 0.24 * rim);
    }
    let fold = sierpinski_fold(r);
    let grow = sierpinski_grow(r);
    let habit = sierpinski_habit(r);
    let salt = sierpinski_salt(r);
    let thick = sierpinski_thick(r);
    let period = regions[r].frames[SIERPINSKI_GRID].size.x;
    if habit == 2u {
        let reach = period * 0.48;
        let half = reach / sqrt(3.0);
        let iterations = folds_for(half * 2.0, cell * 3.0, fold, grow, 1u, 5u);
        var nearest = AIR;
        for (var grid = 0u; grid < 2u; grid++) {
            let h = head_in(r, SIERPINSKI_GRID, grid, p, period, salt, true, reach);
            let s = sierpinski(h.local / half, iterations, fold);
            // Held within its reach: thickened, a tip runs out three times
            // as far along its corner, past the cell its head is found in.
            let d = max(thickened(s.x * half, 1.0, thick), length(h.local) - reach);
            nearest = head_join(nearest, sample_new(d, 0.3 + 0.6 * s.y), h);
        }
        return nearest;
    }
    let half = period * 0.5;
    let c = cell_in(r, SIERPINSKI_GRID, p);
    var local = c.local;
    let faces = to_faces(local, half);
    // Every other cell mirrored: the corners on a shared face meet.
    if ((c.index.x + c.index.y + c.index.z) & 1) == 1 {
        local.x = -local.x;
    }
    if habit == 1u {
        local.y = -local.y;
    }
    let iterations = folds_for(half * 2.0, cell * 3.0, fold, grow, 1u, 5u);
    let s = sierpinski(local / half, iterations, fold);
    return sample_new(min(thickened(s.x * half, 1.0, thick), faces), 0.3 + 0.6 * s.y);
}
