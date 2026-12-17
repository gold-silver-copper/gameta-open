// World Tree's field (`world_tree.rs`): the canopy, a forest filling all
// space (`forest.wgsl`).
fn world_tree_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let growth = Growth(world_tree_spread(r), world_tree_ratio(r), world_tree_girth(r), world_tree_twist(r), world_tree_four(r), world_tree_square(r));
    let f = Forest(world_tree_across(r), world_tree_tall(r), world_tree_trunk(r), growth, world_tree_hang(r), world_tree_heart(r), world_tree_lamp(r), WORLD_TREE_CELLS);
    return forest_at(r, f, p, world_tree_scale(r), world_tree_grow(r), cell);
}
