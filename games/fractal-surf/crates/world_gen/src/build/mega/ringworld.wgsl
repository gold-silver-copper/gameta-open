// Ringworld's field (`ringworld.rs`): terraced rim walls across the band,
// pierced by arches.
fn ringworld_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    return walls(r, RINGWORLD_COLUMNS, p, ringworld_period(r), ringworld_thick(r), ringworld_arch(r), cell);
}
