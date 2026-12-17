// Branching's field (`branching.rs`): a forest filling all space
// (`forest.wgsl`).
fn branching_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let growth = Growth(
        branching_spread(r),
        branching_ratio(r),
        branching_girth(r),
        branching_twist(r),
        branching_four(r),
        branching_square(r),
    );
    let forest = Forest(
        branching_across(r),
        branching_tall(r),
        branching_trunk(r),
        growth,
        branching_hang(r),
        branching_heart(r),
        branching_lamp(r),
        BRANCHING_CELLS,
    );
    return forest_at(r, forest, p, branching_scale(r), branching_grow(r), cell);
}
