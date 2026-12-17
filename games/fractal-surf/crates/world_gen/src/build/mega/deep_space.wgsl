// Deep Space's field (`deep_space.rs`): the asteroid belt, rocks and hills
// of rock among them.
fn deep_space_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let share = deep_space_share(r);
    let veins = deep_space_veins(r);
    let salt = deep_space_salt(r);
    let rocks = belt(r, DEEP_SPACE_ROCK_GRID, p, deep_space_rocks(r), share, veins, cell, salt);
    let hills = belt(r, DEEP_SPACE_HILL_GRID, p, deep_space_hills(r), share * 0.9, veins, cell, salt ^ 0xB16u);
    return sample_or(rocks, hills);
}
