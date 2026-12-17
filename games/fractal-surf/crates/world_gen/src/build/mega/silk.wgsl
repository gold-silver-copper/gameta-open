// The horizontal warp of the near bow has gradient < .9. The far
// one has a fixed centre so the widest bend can't fold it at a seam.
fn silk_bow(x: f32, y: f32, cut: f32, bottom: f32) -> Sample {
    let bow = abs(length(vec2<f32>(x * 0.78, y - 12.0)) - 174.0) - 14.0;
    let arch = max(max(bow, cut), bottom - y);
    let piping = smoothstep(-9.0, -2.0, bow);
    return Sample(arch, 0.34 + 0.59 * piping, 0.32 * piping);
}

// Two currents share a spine. Up and over takes the inside line of
// the next bend; staying on the high wall takes the long way round.
fn silk_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let q = course_point(r, SILK_LOOM, p);
    let phase = q.z * (TAU / 1024.0);
    let axis = 21.0 + silk_bend(r) * (1.0 - cos(phase));
    let split = silk_split(r);
    let x = q.x - axis - split;
    // Round the top of the spine as well as both troughs. Its crest
    // stands 36–60 m off the floor, well below the outer shoulders.
    let u = smax(x, -x, 16.0) - split;
    let base = -44.0 + silk_swell(r) * sin(phase);
    let bank = smin(smax(1.5 * abs(u) - 12.0, 0.0, 17.0), 94.0, 12.0);
    // |axis'| <= .553; |base'| <= .111. Both channels are one
    // 34 m thick sheet with level shoulders above the lower run.
    let panel = (abs(q.y - base - bank + 17.0) - 17.0) * 0.46;
    let outside = (u - 104.0) * 0.87;
    let d = smax(panel, outside, 2.5);
    let crest = smoothstep(66.0, 77.0, u);
    let welt = 1.0 - smoothstep(2.0, 9.0, abs(x));
    let tone = 0.14 + 0.005 * min(abs(u), 86.0) + 0.49 * welt + 0.38 * crest;
    let river = Sample(d, tone, 0.24 * crest + 0.27 * welt);

    // Turn the far bow across the bend. Its right foot comes toward
    // the launch, keeping the entire arc within the meshed view.
    let near_cut = abs(q.z + 128.0 + q.y * 0.27) - 24.0;
    let far_cut = abs(q.z + 354.0 - 0.36 * (q.x - 100.0) - 0.14 * q.y) - 21.0;
    let near_bow = silk_bow(x, q.y, near_cut * 0.96, -96.0);
    let far_bow = silk_bow(q.x - 156.0, q.y, far_cut * 0.93, -42.0);
    let gate = course_union(near_bow, far_bow);
    let ride = course_union(river, runout(q, u * 0.87, outside));
    let edge = max(abs(q.x) - 8.0, abs(q.z - 14.0) - 30.0);
    return course_union(diving_board(q, edge), course_union(ride, gate));
}
