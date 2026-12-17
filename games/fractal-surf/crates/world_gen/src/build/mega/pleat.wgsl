// Launch between two flat-topped ridges. As the fan opens, the
// centre pleat lifts out of the valley to divide it in two. Follow
// the rising knife edge or carve down either chute to the merge.
fn pleat_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let q = course_point(r, PLEAT_FANS, p);
    let phase = q.z * (TAU / 768.0);
    // Keep a broad line above the split even at the narrowest point.
    // Shallow flare leaves the crowns clear of the hanging fold.
    let half_span = 70.0 + 0.35 * pleat_flare(r) * (1.0 - cos(phase));
    let u = abs(q.x - 21.0);
    let side = u - half_span;
    let fold = max(abs(side) - 9.0, 0.0);
    let base = -46.0 + 24.0 * sin(phase);
    // On the inner faces the flare cancels; on the outer faces
    // |h'| <= .2 + 2*1.46*.15. The fold rises at most .95 m/m.
    let banks = smax(1.46 * (half_span - 13.0 - fold), 0.0, 11.0);
    let lift = smin(pleat_blade(r), 0.95 * (204.0 - abs(q.z + 252.0)), 16.0);
    let ridge = lift - 1.46 * max(u - 6.0, 0.0);
    let h = base + smax(banks, ridge, 14.0);
    let top = (q.y - h) * 0.44;
    let lower = (base - q.y - 42.0) * 0.97;
    let outside = (u - 2.0 * half_span - 14.0) * 0.77;
    let slab = max(max(top, lower), outside);
    let crown = 1.0 - smoothstep(8.0, 14.0, abs(side));
    let vein = (1.0 - smoothstep(5.0, 11.0, u)) * smoothstep(0.0, 16.0, lift);
    let face = mix(select(0.19, 0.42, side < 0.0), 0.62, smoothstep(-7.0, 7.0, ridge - banks));
    let leaf = mix(face, 0.98, max(crown, vein));
    let valley = Sample(slab, leaf, 0.39 * crown + 0.47 * vein);

    // A hanging fold mirrors the split. Its wings are surf faces in
    // their own right, tipping a rider onto the outer lines below.
    let wing = (abs(q.y + 1.18 * u - 157.0) - 15.0) * 0.64;
    let ends = max(u - 92.0, abs(q.z + 103.0) - 29.0);
    let bevel = smoothstep(-11.0, -2.0, ends);
    let lintel = Sample(max(wing, ends), 0.36 + 0.61 * bevel, 0.43 * bevel);

    // Two staggered ranks of slant-cut monoliths. The projecting prow
    // faces the valley; the reverse face falls away into the space beyond.
    let peak = pleat_peak(r) + 0.16 * q.x;
    let along = q.z + 416.0 - 0.36 * q.x;
    let keel = abs(u - 357.0) - 38.0;
    let prow = (abs(along) + 0.47 * q.y - 242.0) * 0.85;
    let roof = (q.y - peak + 0.83 * along) * 0.72;
    let spire = max(max(keel, prow), max(roof, -q.y - 160.0));
    let line = smoothstep(-18.0, -6.0, roof);
    let city = Sample(spire, 0.18 + 0.73 * line, 0.44 * line);
    let ride = course_union(valley, runout(q, u, outside));
    let point = (abs(q.x) * 0.85 - q.z - 19.0) * 0.76;
    let edge = max(max(abs(q.x) - 14.0, q.z - 36.0), point);
    let start = course_union(diving_board(q, edge), lintel);
    return course_union(start, course_union(ride, city));
}
