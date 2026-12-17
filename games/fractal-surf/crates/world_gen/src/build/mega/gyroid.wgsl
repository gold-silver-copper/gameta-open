// Gyroid's field (`gyroid.rs`): one of a triply periodic surface's two
// labyrinths, its walls pierced by a finer gyroid.
fn gyroid_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    if world.seeds.w != 0u {
        return archipelago(r, GYROID_ISLANDS, p, ISLE_GYROID);
    }
    let period = gyroid_period(r);
    let wall = gyroid_wall(r);
    let pierce = gyroid_pierce(r);
    let level = gyroid_level(r);
    let fine = gyroid_fine(r);
    let kind = gyroid_kind(r);
    let glass = gyroid_glass(r);
    let local = cell_in(r, GYROID_CELLS, p).local;
    let thickness = max(wall, cell * 1.5);
    let t = tpms(local, period, thickness, level, kind);
    var s = sample_new(t.x, 0.3 + 0.5 * t.y);
    if fine > cell * 4.0 {
        // The finer labyrinth's air: holes through the walls.
        let holes = tpms(local + vec3<f32>(fine * 0.37), fine, fine * (1.0 - pierce), 0.0, TPMS_GYROID).x;
        s = sample_and(s, holes);
        // The rims of the holes, lit in glass.
        if glass {
            let rim = clamp(1.0 - abs(holes) / (cell * 0.6), 0.0, 1.0);
            s = glowing(s, rim * rim * 0.8);
        }
    }
    return s;
}
