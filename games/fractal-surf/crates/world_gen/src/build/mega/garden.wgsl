// Fractal Garden's field (`garden.rs`): a forest filling all space
// (`forest.wgsl`).
fn garden_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let growth = Growth(
        garden_spread(r),
        garden_ratio(r),
        garden_girth(r),
        garden_twist(r),
        garden_four(r),
        garden_square(r),
    );
    let forest = Forest(
        garden_across(r),
        garden_tall(r),
        garden_trunk(r),
        growth,
        garden_hang(r),
        garden_heart(r),
        garden_lamp(r),
        GARDEN_CELLS,
    );
    return forest_at(r, forest, p, garden_scale(r), garden_grow(r), cell);
}
