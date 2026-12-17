//! Meridian Airport. Arrivals at grade, departures on the viaduct, parking
//! and hotel terraces above that. A glass spine looks through to reclaim.
use super::*;

const PEARL: Skin = Skin(Mat::Tile, 0xe1dfd9);
const SKY: Skin = Skin(Mat::Metal, 0x3678b0);
const SEA: Skin = Skin(Mat::Leather, 0x195a77);
const WINE: Skin = Skin(Mat::Fabric, 0x983d50);
const SAND: Skin = Skin(Mat::Stone, 0xd2b68b);
const CROWN: f32 = 3.0 * H;

pub fn terminal() -> Room {
    let mut s = Site {
        room: Room::default(),
        next: 20000,
    };
    s.ring(
        vec3(-39.0, -0.42, -34.0),
        vec3(39.0, 0.0, 34.0),
        vec3(-16.0, 0.0, -13.0),
        vec3(16.0, 0.0, 12.0),
        ROAD,
    );
    perimeter(&mut s, 39.0, 34.0, INK);
    concourse(&mut s);
    departures(&mut s);
    s.next = 21000;
    arrivals(&mut s);
    s.next = 22000;
    viaduct(&mut s);
    parking(&mut s);
    s.next = 23000;
    hotel(&mut s);
    s.next = 24000;
    airside(&mut s);
    s.room.spawn = vec3(0.0, H, 9.75);
    s.room.yaw = NORTH;
    s.room.bots = vec![
        vec3(0.0, H, 4.0),
        vec3(-3.0, H, 1.85),
        vec3(3.55, H, 2.1),
        vec3(0.8, H, -8.2),
        vec3(-11.0, H, 3.5),
        vec3(13.0, H, 2.0),
        vec3(0.0, 0.0, 8.5),
        vec3(9.0, 0.0, -5.0),
        vec3(-9.0, 0.0, 1.0),
        vec3(11.0, H, 15.3),
        vec3(-25.0, H, 3.0),
        vec3(24.0, TWIN, 1.0),
        vec3(14.0, CROWN, -9.0),
        vec3(-20.0, 0.0, -19.0),
        vec3(5.0, 0.0, 24.0),
    ];
    finish(
        s,
        &[
            ("Departures", vec3(0.0, H, 9.75)),
            ("Gate lounge", vec3(0.0, H, -10.0)),
            ("Sky diner", vec3(-9.0, H, -4.0)),
            ("Crew room", vec3(12.0, H, -7.0)),
            ("Arrivals", vec3(0.0, 0.0, 10.0)),
            ("Reclaim", vec3(3.0, 0.0, 4.0)),
            ("Shuttle lane", vec3(-4.0, H, 16.0)),
            ("Park deck", vec3(23.0, TWIN, 4.0)),
            ("Hotel lobby", vec3(-23.0, 0.0, 4.0)),
            ("Suite", vec3(-27.0, H, -2.0)),
            ("Terrace", vec3(-24.0, TWIN, 2.0)),
            ("Sky fin", vec3(0.0, CROWN, -11.0)),
            ("Apron", vec3(14.0, 0.0, -22.0)),
            ("Ground services", vec3(26.0, 0.0, -18.0)),
        ],
    )
}

fn concourse(s: &mut Site) {
    s.solid(vec3(-16.0, -0.42, -13.0), vec3(16.0, 0.0, 12.0), PEARL);
    s.ring(
        vec3(-16.0, H - SLAB, -13.0),
        vec3(16.0, H, 12.0),
        vec3(-5.0, H, -6.0),
        vec3(5.0, H, 1.0),
        PEARL,
    );
    s.solid(vec3(-1.6, H - 0.16, -6.0), vec3(1.6, H, 1.0), GLASS);
    s.stairs(vec3(-3.3, 0.0, -3.8), Vec3::Z, 3.1, 16, SAND);
    hoist(s, "Observation lift", spot(3.76, 0.0, -0.22, SOUTH), H, SKY);
    for sign in [-1.0, 1.0] {
        s.solid(
            vec3(sign * 1.5, H - 0.24, -6.0),
            vec3(sign * 1.6, H + 0.03, 1.0),
            INK,
        );
        s.trim(
            vec3(sign * 1.48, H + 0.03, -6.0),
            vec3(sign * 1.61, H + 0.04, 1.0),
            ICE,
        );
        // Brass guide strips carry from the curb over the bridge to the gate.
        for (a, b) in [(1.0, 12.0), (-13.0, -6.0)] {
            s.trim(
                vec3(sign * 1.48, H, a),
                vec3(sign * 1.61, H + 0.012, b),
                GOLD,
            );
        }
        for y in [0.0, H] {
            let h = if y == 0.0 { H - SLAB } else { TWIN - SLAB };
            s.wall(
                along(sign * 16.0, -13.0, 12.0, y, h),
                PLASTER,
                &[
                    glass(-12.0, -6.5, 0.45, h - 0.25),
                    glass(-6.0, 1.6, 0.45, h - 0.25),
                    open(2.0, 5.0, 0.0, 2.7),
                    glass(5.4, 11.6, 0.45, h - 0.25),
                ],
            );
        }
        s.solid(
            vec3(sign * 16.0, H - 0.22, 2.0),
            vec3(sign * 19.0, H, 5.0),
            SAND,
        );
        for z in [-10.0, -1.0, 10.0] {
            let x = sign * 6.1;
            s.solid(
                vec3(x - 0.23, 0.0, z - 0.23),
                vec3(x + 0.23, CROWN - SLAB, z + 0.23),
                PLASTER,
            );
            for y in [0.0, H] {
                s.solid(
                    vec3(x - 0.27, y, z - 0.27),
                    vec3(x + 0.27, y + 0.45, z + 0.27),
                    INK,
                );
                s.trim(
                    vec3(x - 0.24, y + 2.23, z - 0.24),
                    vec3(x + 0.24, y + 2.39, z + 0.24),
                    SKY,
                );
            }
            // Splayed timber capitals carry the skylight beam.
            for dir in [-1.0, 1.0] {
                bank(
                    s,
                    vec3(x + dir * 2.2, 9.03, z),
                    Vec3::X * -dir,
                    0.34,
                    2.2,
                    2.45,
                    OAK,
                );
            }
        }
    }
    for y in [0.0, H] {
        let h = if y == 0.0 { H - SLAB } else { TWIN - SLAB };
        for z in [-13.0, 12.0] {
            s.wall(
                across(z, -16.0, 16.0, y, h),
                INK,
                &[
                    glass(-15.6, -10.8, 0.32, h - 0.2),
                    open(-10.4, -8.2, 0.0, 2.65),
                    glass(-7.8, -2.2, 0.32, h - 0.2),
                    open(-1.9, 1.9, 0.0, 2.7),
                    glass(2.2, 7.8, 0.32, h - 0.2),
                    open(8.2, 10.4, 0.0, 2.65),
                    glass(10.8, 15.6, 0.32, h - 0.2),
                ],
            );
        }
        slider(
            s,
            "Curbside screen",
            spot(0.0, y, 12.16, NORTH),
            3.82,
            2.72,
            GLASS,
            SKY,
        );
        s.ajar();
    }
    s.ring(
        vec3(-16.0, CROWN - SLAB, -13.0),
        vec3(16.0, CROWN, 12.0),
        vec3(-5.0, CROWN, -9.0),
        vec3(5.0, CROWN, 9.0),
        PLASTER,
    );
    s.solid(vec3(-5.0, CROWN - 0.1, -9.0), vec3(5.0, CROWN, 9.0), GLASS);
    for i in -3..=3 {
        let z = i as f32 * 3.0;
        s.solid(vec3(-16.0, 9.0, z - 0.11), vec3(16.0, 9.31, z + 0.11), OAK);
        s.trim(vec3(-14.0, 8.98, z - 0.06), vec3(14.0, 9.0, z + 0.06), ICE);
        if i % 2 == 0 {
            for x in [-10.0, 0.0, 10.0] {
                s.light(vec3(x, 8.7, z), COOL, 11.0, 3.4, 201);
            }
        }
    }
    s.switch(spot(6.1, H + 1.2, 9.77, NORTH), 201);
}

fn suitcase(s: &mut Site, at: Spot, shell: Skin) {
    let mut parts = vec![
        part(vec3(-0.25, 0.04, -0.16), vec3(0.25, 0.67, 0.16), shell),
        ghost(vec3(-0.26, 0.04, -0.018), vec3(0.26, 0.68, 0.018), IRON),
        part(vec3(-0.1, 0.7, -0.03), vec3(0.1, 0.75, 0.03), INK),
        ghost(vec3(0.08, 0.48, -0.17), vec3(0.21, 0.6, -0.16), WHITE),
    ];
    for x in [-0.18, 0.18] {
        parts.push(part(
            vec3(x - 0.04, 0.0, -0.12),
            vec3(x + 0.04, 0.05, 0.12),
            IRON,
        ));
        parts.push(ghost(
            vec3(x * 0.45 - 0.012, 0.67, -0.02),
            vec3(x * 0.45 + 0.012, 0.71, 0.02),
            STEEL,
        ));
    }
    s.loose("Cabin roller", at, 7.0, parts);
}

fn seats(s: &mut Site, at: Spot) {
    let mut parts = vec![part(
        vec3(-1.63, 0.29, -0.08),
        vec3(1.63, 0.39, 0.08),
        STEEL,
    )];
    for x in [-1.17, 1.17] {
        parts.push(part(
            vec3(x - 0.06, 0.0, -0.29),
            vec3(x + 0.06, 0.29, 0.29),
            INK,
        ));
    }
    for i in -2..=2 {
        let x = i as f32 * 0.68;
        parts.push(part(
            vec3(x - 0.29, 0.39, -0.27),
            vec3(x + 0.29, 0.47, 0.26),
            SEA,
        ));
        parts.push(part(
            vec3(x - 0.29, 0.47, 0.18),
            vec3(x + 0.29, 0.99, 0.27),
            SEA,
        ));
        parts.push(ghost(
            vec3(x - 0.29, 0.9, 0.17),
            vec3(x + 0.29, 1.0, 0.28),
            SKY,
        ));
        parts.push(part(
            vec3(x + 0.29, 0.41, -0.19),
            vec3(x + 0.33, 0.65, 0.21),
            STEEL,
        ));
    }
    s.fixed(at, parts);
}

/// Suspended split-flap boards. Group rows into columns and status chips
/// rather than building individual characters from hundreds of tiny solids.
fn board(s: &mut Site, at: Spot, hang: f32) {
    let mut parts = vec![
        part(vec3(-2.0, 0.0, -0.09), vec3(2.0, 1.38, 0.09), INK),
        ghost(vec3(-2.01, 1.24, -0.1), vec3(2.01, 1.39, 0.1), GOLD),
    ];
    for x in [-1.7, 1.7] {
        parts.push(part(
            vec3(x - 0.025, 1.38, -0.025),
            vec3(x + 0.025, hang, 0.025),
            IRON,
        ));
    }
    for (i, w) in [1.3, 1.75, 0.96, 1.47, 1.2].into_iter().enumerate() {
        let y = 0.14 + i as f32 * 0.22;
        let status = if i == 2 { EMBER } else { TEAL };
        for (x, length, color) in [(-1.8, 0.35, ICE), (-1.14, w, WHITE), (1.06, 0.72, status)] {
            parts.push(ghost(
                vec3(x, y, -0.1),
                vec3(x + length, y + 0.063, 0.1),
                color,
            ));
        }
    }
    s.fixed(at, parts);
}

fn departures(s: &mut Site) {
    board(s, spot(0.0, H + 2.82, -5.4, SOUTH), CROWN - SLAB - H - 2.82);
    // A couple of late check-ins within reach on the way through the doors.
    suitcase(s, spot(-1.92, H, 8.48, 0.28), WINE);
    suitcase(s, spot(2.35, H, 8.9, -0.2), TEAL);
    for side in [-1.0, 1.0] {
        for z in [-10.75, -8.7] {
            seats(s, spot(side * 4.0, H, z, SOUTH));
        }
        for x in [4.0, 8.0, 11.0] {
            let at = spot(side * x, H, 6.6, SOUTH);
            s.fixed(
                at,
                vec![
                    part(vec3(-0.9, 0.0, -0.42), vec3(0.9, 1.02, 0.42), SKY),
                    part(vec3(-0.98, 1.02, -0.47), vec3(0.98, 1.11, 0.47), PEARL),
                    part(vec3(0.11, 1.11, -0.06), vec3(0.73, 1.49, 0.06), INK),
                    ghost(vec3(0.14, 1.14, -0.07), vec3(0.7, 1.46, -0.06), TEAL),
                    ghost(vec3(-0.91, 0.21, -0.43), vec3(0.91, 0.26, -0.42), ICE),
                ],
            );
            s.item(
                "Boarding folio",
                at.at(vec3(-0.49, 1.11, 0.0)),
                vec3(0.28, 0.03, 0.19),
                Skin(Mat::Paper, 0xefcf94),
            );
            suitcase(
                s,
                at.sub(vec3(-1.36, 0.0, -0.17), 0.0),
                if x > 6.0 { WINE } else { GOLD },
            );
        }
        s.loose(
            "Concourse palm",
            spot(14.7 * side, H, 10.6, NORTH),
            14.0,
            plant(2.15),
        );
    }
    // Crew office opens onto the east lounge, with a second apron exit.
    s.wall(
        across(-3.0, 8.0, 16.0, H, 3.0),
        PLASTER,
        &[window(8.4, 11.8), door(12.6), window(14.0, 15.6)],
    );
    s.wall(
        along(8.0, -13.0, -3.0, H, 3.0),
        SKY,
        &[open(-11.5, -9.7, 0.0, 2.5), window(-9.0, -4.0)],
    );
    s.solid(
        vec3(8.0, H + 3.0, -13.0),
        vec3(16.0, H + 3.2, -3.0),
        PLASTER,
    );
    s.swing(
        "Crew room",
        spot(12.6, H, -3.0, NORTH),
        WEST,
        vec3(1.0, 2.13, 0.055),
        OAK,
    );
    for z in [-10.5, -6.0] {
        workstation(s, spot(14.95, H, z, WEST), PLY);
        s.lamp(vec3(12.0, H + 3.0, z), COOL, 1.5, 202);
    }
    s.switch(spot(12.23, H + 1.15, -3.09, NORTH), 202);
    s.loose("Crew sofa", spot(8.8, H, -6.2, EAST), 19.0, sofa(2.4, SEA));
    diner(s);
}

fn diner(s: &mut Site) {
    s.trim(vec3(-15.9, H, -12.8), vec3(-7.0, H + 0.012, 0.2), OAK);
    s.solid(vec3(-14.1, H, -10.0), vec3(-13.32, H + 1.04, -2.1), WALNUT);
    s.solid(
        vec3(-14.2, H + 1.04, -10.1),
        vec3(-13.22, H + 1.13, -2.0),
        SAND,
    );
    for z in [-8.7, -6.0, -3.3] {
        s.fixed(spot(-15.52, H, z, EAST), shelf(2.44, 2.3, 0.59, 4, WALNUT));
        for k in 0..3 {
            let y = H + furnish::rest(2.3, 4, k);
            s.fragile("Carafe", vec3(-15.49, y, z), vec3(0.16, 0.32, 0.16), GLASS);
        }
        let at = spot(-10.6, H, z, NORTH);
        s.loose("Bistro table", at, 11.0, table(1.35, 0.8, 0.78, OAK));
        for sign in [-1.0, 1.0] {
            s.loose(
                "Dining chair",
                at.sub(vec3(sign * 1.04, 0.0, 0.0), -sign * EAST),
                4.0,
                chair(WINE),
            );
            s.fragile(
                "Espresso",
                at.at(vec3(sign * 0.46, 0.78, 0.0)),
                vec3(0.092, 0.09, 0.092),
                WHITE,
            );
        }
        s.solid(
            vec3(-10.62, H + 2.62, z - 0.02),
            vec3(-10.58, 9.28, z + 0.02),
            IRON,
        );
        s.solid(
            vec3(-10.95, H + 2.49, z - 0.3),
            vec3(-10.25, H + 2.7, z + 0.3),
            GOLD,
        );
        s.lamp(vec3(-10.6, H + 2.49, z), WARM, 1.35, 203);
    }
    s.switch(spot(-13.32, H + 0.87, -2.42, EAST), 203);
}

fn arrivals(s: &mut Site) {
    for side in [-1.0, 1.0] {
        let x = side * 10.6;
        // Two open-centred baggage loops. A low tug traverses the long
        // straight beneath the mezzanine with the same rider logic as lifts.
        s.ring(
            vec3(x - 2.1, 0.0, 2.0),
            vec3(x + 2.1, 0.48, 9.0),
            vec3(x - 1.12, 0.0, 3.0),
            vec3(x + 1.12, 0.0, 8.0),
            IRON,
        );
        for dx in [-1.6, 1.6] {
            for i in 0..23 {
                let z = 2.1 + i as f32 * 0.3;
                s.trim(
                    vec3(x + dx - 0.47, 0.48, z),
                    vec3(x + dx + 0.47, 0.49, z + 0.27),
                    STEEL,
                );
            }
            for z in [2.7, 5.7, 8.3] {
                suitcase(
                    s,
                    spot(x + dx, 0.48, z, side * 0.23),
                    if z > 5.0 { SKY } else { GOLD },
                );
            }
        }
        s.prop(
            "Baggage shuttle",
            spot(side * 7.44, 0.0, -9.0, NORTH),
            Kind::Lift(Vec3::Z * 18.0),
            95.0,
            vec![
                part(vec3(-0.53, 0.11, -0.83), vec3(0.53, 0.42, 0.83), GOLD),
                part(vec3(-0.46, 0.42, -0.81), vec3(0.46, 0.79, -0.72), INK),
                ghost(vec3(-0.54, 0.21, -0.84), vec3(0.54, 0.29, 0.84), ICE),
                part(vec3(-0.36, 0.01, -0.66), vec3(0.36, 0.11, 0.66), IRON),
            ],
        );
        for z in [-10.0, -6.0, 5.0, 9.0] {
            s.lamp(vec3(x, H - SLAB, z), COOL, 1.7, 204);
        }
        for z in [-10.0, -5.0, 6.0] {
            seats(s, spot(side * 14.7, 0.0, z, -side * EAST));
        }
        s.loose(
            "Waiting bench",
            spot(side * 4.4, 0.0, 7.5, -side * EAST),
            16.0,
            sofa(2.5, SEA),
        );
    }
    s.switch(spot(-6.1, 1.24, 9.77, NORTH), 204);
    for z in [-9.0, 5.0, 10.0] {
        s.lamp(vec3(0.0, H - SLAB, z), WARM, 1.6, 204);
    }
}

fn viaduct(s: &mut Site) {
    s.solid(vec3(-22.0, H - SLAB, 12.0), vec3(22.0, H, 19.0), ROAD);
    s.trim(vec3(-22.0, H, 12.0), vec3(22.0, H + 0.01, 13.9), PEARL);
    for side in [-1.0, 1.0] {
        bank(
            s,
            vec3(side * 22.0, H, 15.5),
            Vec3::X * side,
            7.0,
            11.0,
            H,
            ROAD,
        );
        for x in [5.0, 13.5, 20.5] {
            s.solid(
                vec3(side * x - 0.27, 0.0, 14.3),
                vec3(side * x + 0.27, H - SLAB, 17.8),
                CONCRETE,
            );
            s.lamp(vec3(side * x, H - SLAB, 13.4), WARM, 1.8, 205);
        }
        // A continuous bank along the outboard edge of the drop-off lane.
        bank(s, vec3(side * 11.0, H, 19.0), Vec3::Z, 22.0, 1.9, H, SKY);
        s.fixed(
            spot(side * 16.0, H, 17.45, -side * EAST),
            car(if side > 0.0 { SKY } else { GOLD }),
        );
        for i in 0..5 {
            let x = side * (2.0 + i as f32 * 4.22);
            s.trim(
                vec3(x - 0.92, H, 16.34),
                vec3(x + 0.92, H + 0.014, 16.48),
                WHITE,
            );
        }
        for x in [2.6, 7.7, 10.9] {
            s.solid(
                vec3(x * side - 0.08, H, 13.46),
                vec3(x * side + 0.08, H + 0.88, 13.62),
                STEEL,
            );
            s.trim(
                vec3(x * side - 0.09, H + 0.73, 13.45),
                vec3(x * side + 0.09, H + 0.82, 13.63),
                ICE,
            );
        }
    }
    s.switch(spot(5.0, 1.18, 14.3, NORTH), 205);
    // Shelter suspended from the head of the departures facade.
    s.solid(vec3(-15.0, 6.72, 12.0), vec3(15.0, 6.88, 15.7), GLASS);
    for x in [-14.0, -7.0, 0.0, 7.0, 14.0] {
        s.solid(vec3(x - 0.09, 6.56, 12.0), vec3(x + 0.09, 6.72, 15.88), INK);
        bank(s, vec3(x, 8.8, 12.0), Vec3::Z, 0.09, 3.6, 1.92, STEEL);
    }
    for x in [-30.0, -18.0, -6.0, 6.0, 18.0, 30.0] {
        s.tree(x, 26.8);
    }
}

fn parking(s: &mut Site) {
    for x in [19.4, 25.0, 30.6] {
        for z in [-8.6, 0.72, 11.6] {
            s.solid(
                vec3(x - 0.2, 0.0, z - 0.2),
                vec3(x + 0.2, TWIN, z + 0.2),
                CONCRETE,
            );
            for y in [0.0, H] {
                s.trim(
                    vec3(x - 0.21, y + 0.67, z - 0.21),
                    vec3(x + 0.21, y + 1.32, z + 0.21),
                    SKY,
                );
            }
        }
    }
    for y in [0.0, H] {
        s.ring(
            vec3(19.0, y + H - SLAB, -9.0),
            vec3(31.0, y + H, 12.0),
            vec3(19.8, y, -4.8),
            vec3(22.2, y, 0.0),
            CONCRETE,
        );
        s.stairs(vec3(21.0, y, -4.8), Vec3::Z, 2.36, 16, CONCRETE);
        for z in [-6.0, 5.0] {
            s.lamp(vec3(24.0, y + H - SLAB, z), COOL, 2.0, 206);
        }
    }
    s.switch(spot(25.0, 1.16, 0.92, SOUTH), 206);
    for y in [0.0, H, TWIN] {
        for i in 0..7 {
            let z = -8.0 + i as f32 * 3.1;
            s.trim(vec3(25.4, y, z), vec3(30.6, y + 0.01, z + 0.09), WHITE);
            if i < 6 && (i + (y / H) as i32) % 3 != 0 {
                let paint = match i {
                    0 | 4 => INK,
                    1 | 3 => SIGNAL,
                    _ => STEEL,
                };
                s.fixed(spot(28.0, y, z + 1.55, WEST), car(paint));
            }
        }
        s.solid(vec3(19.0, y, -9.0), vec3(31.0, y + 0.63, -8.82), CONCRETE);
    }
    bank(s, vec3(31.0, TWIN, 1.5), Vec3::X, 21.0, 4.0, TWIN, STEEL);
    hoist(s, "Garage express", spot(17.77, 0.0, -6.7, WEST), TWIN, SKY);
}

fn hotel(s: &mut Site) {
    for y in [0.0, H] {
        s.ring(
            vec3(-31.0, y + H - SLAB, -9.0),
            vec3(-19.0, y + H, 12.0),
            vec3(-30.6, y, 5.2),
            vec3(-28.2, y, 10.0),
            SAND,
        );
        s.stairs(vec3(-29.4, y, 10.0), Vec3::NEG_Z, 2.36, 16, OAK);
        s.wall(
            along(-19.0, -9.0, 12.0, y, H - SLAB),
            PLASTER,
            &[
                window(-8.0, -1.0),
                open(2.0, 5.0, 0.0, 2.6),
                window(6.0, 11.0),
            ],
        );
        s.wall(
            along(-31.0, -9.0, 12.0, y, H - SLAB),
            SAND,
            &[window(-8.0, -1.0), window(1.0, 4.0)],
        );
        s.wall(
            across(12.0, -31.0, -19.0, y, H - SLAB),
            PLASTER,
            &[window(-27.3, -23.4), open(-21.9, -19.75, 0.0, 2.55)],
        );
        s.wall(
            across(-9.0, -31.0, -19.0, y, H - SLAB),
            SAND,
            &[window(-30.3, -25.7), window(-24.3, -19.7)],
        );
        for x in [-29.0, -21.0] {
            s.lamp(vec3(x, y + H - SLAB, 3.0), WARM, 1.65, 207);
        }
        s.lamp(vec3(-24.0, y + H - SLAB, 8.0), WARM, 1.65, 207);
        s.loose(
            "Lobby palm",
            spot(-19.74, y, 6.03, NORTH),
            10.0,
            plant(1.84),
        );
        s.loose(
            "Window settee",
            spot(-24.9, y, 11.21, NORTH),
            16.0,
            sofa(2.45, WINE),
        );
        s.loose(
            "Tea table",
            spot(-24.9, y, 9.83, NORTH),
            7.0,
            table(1.6, 0.78, 0.48, WALNUT),
        );
        s.fragile(
            "Bud vase",
            vec3(-24.9, y + 0.48, 9.83),
            vec3(0.12, 0.24, 0.12),
            GLASS,
        );
    }
    s.switch(spot(-19.09, 1.2, 1.62, WEST), 207);
    // Left-luggage reception and a sunken-colour reading lounge.
    workstation(s, spot(-23.0, 0.0, -1.0, SOUTH), WALNUT);
    s.fixed(
        spot(-23.0, 0.0, -3.0, SOUTH),
        shelf(4.2, 2.32, 0.85, 2, OAK),
    );
    for x in [-24.5, -23.5, -22.5, -21.5] {
        suitcase(s, spot(x, furnish::rest(2.32, 2, 0), -3.0, SOUTH), SEA);
    }
    s.loose(
        "Reading sofa",
        spot(-29.9, 0.0, -4.0, EAST),
        22.0,
        sofa(2.8, SEA),
    );
    s.loose(
        "Reading sofa",
        spot(-27.0, 0.0, -7.9, SOUTH),
        22.0,
        sofa(2.8, WINE),
    );
    s.lamp(vec3(-26.0, H - SLAB, -4.0), WARM, 2.1, 207);
    s.wall(along(-25.0, -9.0, 0.0, H, H - SLAB), PLASTER, &[]);
    for (x, group) in [(-28.0, 208), (-22.0, 209)] {
        s.wall(
            across(0.0, x - 3.0, x + 3.0, H, H - SLAB),
            PLASTER,
            &[door(x + 0.4)],
        );
        s.swing(
            "Suite door",
            spot(x + 0.4, H, 0.0, NORTH),
            WEST,
            vec3(1.0, 2.13, 0.06),
            WALNUT,
        );
        s.switch(spot(x, H + 1.2, -0.09, NORTH), group);
        s.lamp(vec3(x, TWIN - SLAB, -4.6), WARM, 1.71, group);
        s.trim(
            vec3(x - 2.85, H, -8.85),
            vec3(x + 2.85, H + 0.01, -0.14),
            Skin(Mat::Carpet, 0x59737d),
        );
        s.fixed(spot(x, H, -7.78, SOUTH), bed(WALNUT, WINE));
        for dx in [-1.2, 1.2] {
            s.nightstand(spot(x + dx, H, -8.4, SOUTH));
        }
        workstation(s, spot(x - 2.36, H, -3.25, EAST), OAK);
        suitcase(s, spot(x + 2.33, H, -4.17, WEST), SKY);
    }
    bank(
        s,
        vec3(-31.0, TWIN, 1.5),
        Vec3::NEG_X,
        21.0,
        4.0,
        TWIN,
        SAND,
    );
    // Last flight climbs from the open terrace to the glazed crown.
    s.solid(vec3(-19.0, TWIN - 0.23, 2.0), vec3(-16.0, TWIN, 5.0), STEEL);
    s.stairs(vec3(-17.5, TWIN, 2.0), Vec3::NEG_Z, 2.35, 16, STEEL);
    s.solid(
        vec3(-19.0, CROWN - 0.23, -5.0),
        vec3(-16.0, CROWN, -2.8),
        STEEL,
    );
}

fn airside(s: &mut Site) {
    // Leave both ends open underneath the north wind deflector. The upper
    // exits share a balcony; drop from either end to reach the apron.
    s.solid(vec3(-16.0, H - 0.26, -15.22), vec3(16.0, H, -13.0), STEEL);
    bank(
        s,
        vec3(0.0, CROWN, -13.0),
        Vec3::NEG_Z,
        32.0,
        6.0,
        CROWN,
        SKY,
    );
    for x in [-13.0, -4.0, 4.0, 13.0] {
        s.lamp(vec3(x, H - 0.26, -14.0), COOL, 1.4, 210);
    }
    s.switch(spot(10.6, 1.22, -13.09, NORTH), 210);
    for i in -5..=5 {
        let x = i as f32 * 6.0;
        s.trim(vec3(x - 1.5, 0.0, -31.4), vec3(x + 1.5, 0.013, -31.0), GOLD);
        s.trim(vec3(x - 1.5, 0.0, 30.7), vec3(x + 1.5, 0.013, 30.93), WHITE);
    }
    // Line shop: two roll-through bays, a dispatch station and parcel bins.
    for z in [-23.0, -13.0] {
        s.wall(
            across(z, 20.0, 32.0, 0.0, 4.0),
            STEEL,
            &[open(21.0, 24.5, 0.0, 3.1), window(25.0, 30.8)],
        );
    }
    s.wall(
        along(20.0, -23.0, -13.0, 0.0, 4.0),
        SKY,
        &[open(-19.0, -16.5, 0.0, 2.7)],
    );
    s.wall(
        along(32.0, -23.0, -13.0, 0.0, 4.0),
        SKY,
        &[window(-21.5, -14.5)],
    );
    s.solid(vec3(19.65, 4.0, -23.4), vec3(32.35, 4.27, -12.6), WHITE);
    slider(
        s,
        "Service bay",
        spot(22.75, 0.0, -12.84, NORTH),
        3.56,
        3.12,
        INK,
        GOLD,
    );
    workstation(s, spot(30.8, 0.0, -15.0, WEST), STEEL);
    for z in [-21.3, -19.5] {
        for x in [27.0, 28.4, 29.8] {
            s.loose(
                "Air cargo",
                spot(x, 0.0, z, NORTH),
                12.5,
                crate_box(1.15, SKY),
            );
        }
    }
    for x in [22.6, 28.6] {
        s.lamp(vec3(x, 4.0, -18.0), COOL, 1.8, 211);
    }
    s.switch(spot(20.09, 1.2, -16.1, EAST), 211);
    s.fixed(spot(22.75, 0.0, -25.8, SOUTH), car(GOLD));
    commuter(s);
}

/// A grounded short-hop airliner. Three intersecting spars make a faceted
/// cabin cross-section; the wing roots and tailplanes are real platforms.
fn commuter(s: &mut Site) {
    let z = -25.6;
    for angle in [0.0, PI / 3.0, -PI / 3.0] {
        let rot = Quat::from_rotation_x(angle);
        for (x, width, radius, y) in [
            (0.0, 8.6, 1.6, 2.95),
            (-9.35, 0.75, 1.35, 2.84),
            (-10.65, 0.55, 0.94, 2.67),
            (-11.48, 0.28, 0.54, 2.59),
            (9.6, 1.0, 1.22, 3.27),
            (11.32, 0.72, 0.82, 3.56),
        ] {
            s.room.blocks.push(Block {
                center: vec3(x, y, z),
                half: vec3(width, radius, radius * 0.577),
                rot,
                mat: Mat::Metal,
                color: WHITE.1,
                solid: true,
            });
        }
    }
    s.solid(
        vec3(-10.85, 3.2, z - 0.98),
        vec3(-9.23, 3.86, z + 0.98),
        INK,
    );
    s.solid(vec3(8.5, 3.7, z - 0.21), vec3(11.2, 6.2, z + 0.21), SKY);
    s.solid(vec3(9.8, 6.2, z - 0.19), vec3(11.2, 7.46, z + 0.19), SKY);
    s.solid(vec3(9.6, 6.91, z - 3.6), vec3(11.67, 7.11, z + 3.6), GOLD);
    for side in [-1.0, 1.0] {
        let edge = z + side * 1.86;
        s.trim(
            vec3(-8.6, 2.83, z + side * 1.59),
            vec3(8.6, 3.29, edge),
            SKY,
        );
        for i in -8..=8 {
            let x = i as f32 * 0.94;
            s.trim(
                vec3(x - 0.17, 2.91, edge),
                vec3(x + 0.17, 3.22, edge + side * 0.02),
                INK,
            );
        }
        // Swept, slightly upswept wings with contrasting tip lights.
        let root = vec3(0.5, 1.98, z + side * 0.94);
        let span = vec3(1.25, 0.0, side * 4.9);
        bank(
            s,
            root + span + Vec3::Y * 0.49,
            -span,
            3.38,
            span.length(),
            0.49,
            WHITE,
        );
        let tip = root + span + Vec3::Y * 0.49;
        s.solid(
            tip - vec3(0.58, 0.11, 0.09),
            tip + vec3(0.58, 0.77, 0.09),
            SKY,
        );
        s.trim(
            tip + vec3(-0.59, 0.61, -0.1),
            tip + vec3(0.59, 0.78, 0.1),
            if side > 0.0 { ICE } else { EMBER },
        );
        let pod = z + side * 3.65;
        s.solid(
            vec3(-2.0, 0.87, pod - 0.59),
            vec3(0.52, 2.08, pod + 0.59),
            SKY,
        );
        s.solid(
            vec3(-2.05, 1.0, pod - 0.46),
            vec3(-2.0, 1.91, pod + 0.46),
            IRON,
        );
        for x in [-8.4, 2.05] {
            let track = z + side * if x < 0.0 { 0.22 } else { 1.8 };
            s.solid(
                vec3(x - 0.09, 0.34, track - 0.09),
                vec3(x + 0.09, 2.0, track + 0.09),
                STEEL,
            );
            s.solid(
                vec3(x - 0.36, 0.0, track - 0.16),
                vec3(x + 0.36, 0.72, track + 0.16),
                Skin(Mat::Rubber, 0x25232a),
            );
        }
    }
    // Service steps up to the port wing, just above the blue nacelle.
    s.stairs(vec3(-6.0, 0.0, z - 4.3), Vec3::X, 1.4, 12, STEEL);
    s.solid(vec3(-2.4, 2.24, z - 5.0), vec3(-0.74, 2.4, z - 3.6), STEEL);
}
