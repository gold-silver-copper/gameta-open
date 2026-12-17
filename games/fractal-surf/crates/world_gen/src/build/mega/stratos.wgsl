// Stratos's field (`stratos.rs`): sky islands on a body-centred lattice,
// and great ones among them on another.
fn stratos_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let share = stratos_share(r);
    let salt = stratos_salt(r);
    let a = sky_islands(r, STRATOS_NEAR_GRID, p, stratos_near(r), share, cell, salt);
    let b = sky_islands(r, STRATOS_GREAT_GRID, p, stratos_great(r), share * 0.9, cell, salt ^ 0x6EA7u);
    return sample_or(a, b);
}
