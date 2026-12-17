// Hoops' field (`hoops.rs`): hoops on a body-centred lattice, each
// threaded with a ring of smaller hoops, each threaded again.

// The deepest a hoop's threading goes here (at least `MOST`).
const HOOPS_DEPTH: u32 = 8u;

// `hoops::about_y`.
fn hoops_about_y(p: vec3<f32>, angle: f32) -> vec3<f32> {
    let s = sin(angle);
    let c = cos(angle);
    return vec3<f32>(c * p.x + s * p.z, p.y, c * p.z - s * p.x);
}

// `hoops::hoop` without recursion: the same walk, depth first, the same
// order, on a stack. (d, generation).
fn hoops_hoop(r: u32, q0: vec3<f32>, generations: u32, scale0: f32, least: f32) -> vec2<f32> {
    let tube = hoops_tube(r);
    let child = hoops_child(r);
    let turn = hoops_turn(r);
    let extent = hoops_extent(r);
    let count = hoops_count(r);
    let reach = child * extent;
    let sector = TAU / f32(max(count, 1u));
    var qs: array<vec3<f32>, HOOPS_DEPTH>;
    var scales: array<f32, HOOPS_DEPTH>;
    var owns: array<f32, HOOPS_DEPTH>;
    var next: array<u32, HOOPS_DEPTH>;
    var best = vec2<f32>(INF, 0.0);
    var depth = 0u;
    qs[0] = q0;
    scales[0] = scale0;
    var entering = true;
    for (var guard = 0u; guard < 100000u; guard++) {
        if entering {
            // The hoop's own tube.
            let q = qs[depth];
            let scale = scales[depth];
            let d = torus_y(q, 1.0, max(tube, least / scale)) * scale;
            if d < best.x {
                best = vec2<f32>(d, f32(depth));
            }
            owns[depth] = round_away(atan2(q.z, q.x) / sector);
            next[depth] = 0u;
            if depth + 1u >= generations {
                next[depth] = count;
            }
            entering = false;
        }
        if next[depth] >= count {
            if depth == 0u {
                break;
            }
            depth -= 1u;
            continue;
        }
        let k = next[depth];
        next[depth] = k + 1u;
        // Its own sector's hoop first, then out either side.
        let step = f32((k + 1u) / 2u);
        var offset = -step;
        if k % 2u == 1u {
            offset = step;
        }
        let at = (owns[depth] + offset) * sector;
        let local = hoops_about_y(qs[depth], -at) - vec3<f32>(1.0, 0.0, 0.0);
        if (length(local) - reach) * scales[depth] >= best.x {
            continue;
        }
        // Into the threaded hoop's frame.
        let into = hoops_about_y(vec3<f32>(local.x, local.z, -local.y), turn);
        qs[depth + 1u] = into / child;
        scales[depth + 1u] = scales[depth] * child;
        depth += 1u;
        entering = true;
    }
    return best;
}

fn hoops_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let reach = hoops_reach(r);
    let radius = hoops_radius(r);
    let tube0 = hoops_tube(r);
    let child = hoops_child(r);
    let lit = hoops_lit(r);
    let salt = hoops_salt(r);
    // As many more generations as take the larger hoops back down to the
    // authored least, each `child` its parent.
    let most = min(hoops_most(r) + grown_levels(hoops_grow(r), 1.0 / child), HOOPS_DEPTH);
    let period = regions[r].frames[HOOPS_GRID].size.x;
    let least = cell * 1.1;
    // The generations whose tubes are still a cell or so across.
    var generations = 1u;
    var tube = radius * tube0;
    while generations < most && tube * child > cell * 0.8 {
        generations += 1u;
        tube *= child;
    }
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, HOOPS_GRID, grid, p, period, salt, true, reach);
        let best = hoops_hoop(r, h.local / radius, generations, radius, least);
        let generation = best.y / f32(max(generations, 2u) - 1u);
        let tone = 0.15 + 0.6 * generation + 0.2 * hash_cell(h.id, salt ^ 0x70u);
        var glow = 0.0;
        if lit {
            glow = generation * generation;
        }
        nearest = head_join(nearest, Sample(best.x, clamp(tone, 0.0, 1.0), glow), h);
    }
    return nearest;
}
