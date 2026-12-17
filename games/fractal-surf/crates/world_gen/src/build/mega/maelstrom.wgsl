// Maelstrom's field (`maelstrom.rs`): sea stacks and wrecks on columns
// over the sea.
fn maelstrom_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    return stacks(r, MAELSTROM_COLUMNS, p, maelstrom_period(r), maelstrom_share(r), maelstrom_wrecks(r), cell, maelstrom_salt(r));
}
