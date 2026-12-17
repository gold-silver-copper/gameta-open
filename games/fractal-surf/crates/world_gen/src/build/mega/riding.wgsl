// The courses use horizontal mirrored cells (metres), with no ceiling.
// In the measurement atlas alone, repeat them through the vertical layers.
fn course_point(r: u32, grid: u32, p: vec3<f32>) -> vec3<f32> {
    let q = mirrored(r, grid, p);
    return vec3<f32>(q.x, select(q.y, world_y(r, p.y), world.seeds.w != 0u), q.z);
}

// In a dedicated fractal, keep mirroring down into the depths but let
// the highest layer stand free against the sky. The launch is a point
// on the fractal, translated to one metre above the origin (between mesh
// planes). Folding a coordinate about a mirror preserves distance bounds.
fn fractal_point(r: u32, grid: u32, p: vec3<f32>, launch: vec3<f32>) -> vec3<f32> {
    // The mirror lattice is odd about zero: turning the launch and the
    // result together reverses the entire ride, not the opening ground.
    let hand = select(-1.0, 1.0, (world.seeds.y & 1u) == 0u);
    let at = p + vec3<f32>(launch.x * hand, launch.y - 1.0, launch.z);
    let q = mirrored(r, grid, at);
    return vec3<f32>(q.x * hand, max(q.y, world_y(r, at.y)), q.z);
}

// Each deck ends over the steep part of the first face. Its plan
// echoes the ride below; the bright edge marks the last safe jump.
fn diving_board(q: vec3<f32>, edge: f32) -> Sample {
    let d = max(edge, abs(q.y + 6.0) - 7.0);
    let rim = smoothstep(-3.4, -0.6, edge);
    let lane = 1.0 - smoothstep(0.0, 1.6, abs(edge + 5.5));
    let top = smoothstep(-4.0, 0.0, q.y);
    return Sample(d, 0.16 + top * (0.37 + 0.14 * lane) + 0.31 * rim, 0.32 * rim * top);
}

fn course_union(a: Sample, b: Sample) -> Sample {
    if a.d < b.d {
        return a;
    }
    return b;
}

// A lower route below the transfers. Fold the cross-track distance,
// not the height: every 96 m of travel across the bowls brings another
// 54 degree face, even a kilometre from the circuit. Round both turns
// before lifting the floor, leaving short level takeoffs on the crests.
// `across` and `outside` (clear of the upper ride) are 1-Lipschitz.
fn runout(q: vec3<f32>, across: f32, outside: f32) -> Sample {
    let fold = abs(rem_euclid(across + 96.0, 192.0) - 96.0);
    let h = smin(smax(fold * 1.36 - 8.0, 0.0, 18.0), 111.0, 11.0);
    let crest = smoothstep(99.0, 111.0, h);
    let floor_d = (q.y + 282.0 - h) * 0.59;
    let bowls = Sample(floor_d, 0.09 + h * 0.0026 + 0.21 * crest, 0.13 * crest);

    // Far from the main banks, hang transfer ramps *across* the bowls.
    // No supports in the line of travel; at most 128 m along z to the
    // next catch, 168 m up from the deepest trough to its underside.
    // The flat middle rises into a pair of launch lips. Both bounds
    // use .59 < 1 / sqrt(1 + 1.36^2); min and max preserve the bound.
    let along = abs(rem_euclid(q.z + 128.0, 256.0) - 128.0);
    let lift = smax((along - 11.0) * 1.36, 0.0, 9.0);
    let arc = (abs(q.y + 102.0 - lift) - 12.0) * 0.59;
    let edge = max(40.0 - outside, along - 42.0);
    let rim = smoothstep(-7.0, -1.0, edge);
    let transfer = Sample(max(arc, edge), 0.38 + 0.54 * rim, 0.37 * rim);
    return course_union(bowls, transfer);
}
