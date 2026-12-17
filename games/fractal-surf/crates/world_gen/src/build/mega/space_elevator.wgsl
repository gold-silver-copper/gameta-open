// Space Elevator's field (`space_elevator.rs`): tethers on a grid of
// columns, ringed, hung with climbers or decks, or broken.
fn space_elevator_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let how = Tethers(
        space_elevator_period(r),
        space_elevator_radius(r),
        space_elevator_rings(r),
        space_elevator_climbers(r),
        space_elevator_decks(r),
        space_elevator_broken(r),
        space_elevator_trusses(r),
    );
    return tethers(r, SPACE_ELEVATOR_COLUMNS, p, how, cell, space_elevator_salt(r));
}
