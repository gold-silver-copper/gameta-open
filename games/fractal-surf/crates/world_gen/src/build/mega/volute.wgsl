// Ride the tall outside wall or cut the corner over the low inside
// rail. Both turns share the same downhill sweep past the lighthouse.
fn volute_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let q = course_point(r, VOLUTE_TOWERS, p);
    let radius = volute_radius(r);
    let v = vec2<f32>(q.x - radius - 22.0, q.z);
    let rho = length(v);
    let side = rho - radius;
    let u = abs(side);
    // Less than the inner rail's rise from trough to sill. A long
    // level carve shouldn't run into the bottom on the next crest.
    let sweep = 13.0 * sin(q.z * (TAU / 640.0));
    // Lower the inner sill on the approach so the gap is visible
    // before takeoff. Both landings are nearly level here. The cap's
    // gradient stays <= 1.54; |sweep'| <= .128.
    let sill = clamp(0.22 * (abs(q.z) - 114.0), 0.0, 14.0) + 30.0;
    let face = smax(1.54 * u - 12.0, 0.0, 23.0);
    let height = smin(face, clamp(30.0 + side * 1.54, sill, 138.0), 10.0);
    let dy = q.y + 46.0 - height - sweep;
    let edge = max(side - 121.0, -side - 56.0);
    let ring = smax((abs(dy + 20.0) - 20.0) * 0.47, edge, 3.0);
    let lip = smoothstep(-22.0, -14.0, edge);
    let inlay = 1.0 - smoothstep(1.0, 5.0, abs(side - 33.0));
    let tone = 0.13 + 0.0039 * min(u, 122.0) + 0.34 * lip + 0.18 * inlay;
    let circuit = Sample(ring, tone, 0.32 * lip + 0.09 * inlay);

    // The shorter orbit rises away from the 24 m gap. Show its whole
    // bank to the incoming rider, with a wide shelf to land on before
    // climbing the far face and turning back toward the main lap.
    let inside = side + 108.0;
    let cut_bank = smax(-inside * 1.34, 0.0, 12.0);
    let cut = (abs(q.y + 27.0 - sweep - cut_bank) - 13.0) * 0.5;
    // Keep the 28 m landing shelf; give the climbing face another
    // 24 m of width so the rider can hold the turn above the shelf.
    let cut_edge = abs(inside + 12.0) - 40.0;
    let rim = smoothstep(-10.0, -1.0, cut_edge);
    let shortcut = Sample(max(cut, cut_edge), 0.35 + 0.57 * rim, 0.29 * rim);

    // The inverted lighthouse at the centre: a tapered shaft carrying
    // a cantilevered disk, and a second, detached counterweight above.
    let high = volute_crown(r);
    let cap = high - 122.0;
    let shaft = max((rho - 34.0 - 0.11 * q.y) * 0.99, q.y - cap);
    let bell = max((rho - 131.0 + 0.9 * abs(q.y - cap)) * 0.74, abs(q.y - cap) - 42.0);
    let crown = max(rho - 92.0, abs(q.y - high) - 21.0);
    let tower = min(min(shaft, bell), crown);
    let band = 1.0 - smoothstep(4.0, 15.0, abs(q.y - cap));
    let beacon = Sample(tower, 0.28 + 0.62 * band, 0.46 * band);

    // Counter-bank the half-orbit. Its low edge faces the outside
    // wall for transfers; the underside cuts across the path of a
    // forward throw instead of rising away at the same angle.
    let rail = abs(side - 9.0) - 46.0;
    let lift = volute_rise(r) - 0.32 * q.z + smax((32.0 - side) * 1.26, 0.0, 10.0);
    let roof = (abs(q.y - lift) - 13.0) * 0.53;
    let span = max(max(rail, roof), q.z + 96.0);
    let trim = smoothstep(-8.0, -1.0, rail);
    let balcony = Sample(span, 0.48 + 0.48 * trim, 0.39 * trim);
    let ride = course_union(course_union(circuit, balcony), course_union(shortcut, beacon));
    let lower = runout(q, u, u - 136.0);
    let launch = diving_board(q, length(q.xz - vec2<f32>(0.0, 1.0)) - 15.0);
    return course_union(launch, course_union(ride, lower));
}
