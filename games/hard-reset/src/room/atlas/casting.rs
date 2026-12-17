//! Sluice Works. Two long sheds face across a wet tailrace. The gantries
//! cross above the road bridges so both levels make complete circuits.
use super::*;

const CLAY: Skin = Skin(Mat::Brick, 0xa8533e);
const OXIDE: Skin = Skin(Mat::Metal, 0x93452e);
const MINT: Skin = Skin(Mat::Metal, 0x559b93);
const SLATE: Skin = Skin(Mat::Metal, 0x45515c);

pub fn foundry() -> Room {
    let mut s = Site {
        room: Room::default(),
        next: 10000,
    };
    sluice(&mut s);
    transit(&mut s);
    s.next = 11000;
    machine_shop(&mut s);
    s.next = 12000;
    stores(&mut s);
    s.next = 13000;
    boiler_house(&mut s);
    s.next = 14000;
    shift_gate(&mut s);
    s.room.spawn = vec3(-9.0, 0.0, 16.0);
    s.room.yaw = NORTH;
    s.room.bots = vec![
        vec3(-9.0, 0.0, 10.0),
        vec3(-6.1, 0.0, 6.5),
        vec3(-11.7, 0.0, 3.0),
        vec3(-8.0, 0.0, -12.0),
        vec3(0.0, H, -7.5),
        vec3(7.0, 0.0, 7.0),
        vec3(-16.0, 0.0, -4.0),
        vec3(21.0, 0.0, 2.0),
        vec3(15.4, H, 3.0),
        vec3(-23.95, TWIN, 2.0),
        vec3(6.0, 0.0, -17.0),
        vec3(-6.0, H, 10.5),
        vec3(21.0, TWIN, -11.0),
        vec3(-21.6, H, 0.0),
        vec3(12.0, 0.0, 17.0),
    ];
    finish(
        s,
        &[
            ("Shift gate", vec3(-9.0, 0.0, 16.0)),
            ("Press line", vec3(-17.0, 0.0, 2.0)),
            ("Service chase", vec3(-23.5, 0.0, -5.0)),
            ("Dispatch", vec3(-22.0, H, 6.0)),
            ("Crane walk", vec3(0.0, H, 10.5)),
            ("West spill", vec3(-24.0, TWIN, 6.0)),
            ("Tailrace", vec3(0.0, -H, 0.0)),
            ("Crossing", vec3(1.0, 0.0, -7.5)),
            ("Rail stop", vec3(12.5, 0.0, -14.0)),
            ("Receiving", vec3(16.0, 0.0, 7.0)),
            ("Stock loft", vec3(15.5, H, -3.0)),
            ("Kiln roof", vec3(23.8, TWIN, -4.0)),
            ("Heat exchange", vec3(0.0, 0.0, -21.0)),
        ],
    )
}

fn shift_gate(s: &mut Site) {
    // Scraps of the night shift. Keep the centre of the first lane open
    // all the way to the hoist; the left table sits just within reach.
    let desk = spot(-11.25, 0.0, 15.0, EAST);
    s.fixed(desk, table(2.2, 0.88, 0.87, STEEL));
    s.item(
        "Shift register",
        desk.at(vec3(-0.6, 0.87, 0.0)),
        vec3(0.26, 0.05, 0.37),
        WALNUT,
    );
    s.fragile(
        "Enamel mug",
        desk.at(vec3(-0.25, 0.87, -0.2)),
        vec3(0.12, 0.15, 0.12),
        MINT,
    );
    s.loose(
        "Gauge case",
        desk.sub(vec3(0.53, 0.87, 0.0), 0.0),
        2.2,
        crate_box(0.41, GOLD),
    );
    for (x, z, size) in [(-6.25, 14.0, 0.88), (-6.1, 15.2, 1.06), (-7.1, 15.48, 0.68)] {
        s.loose(
            "Returnable",
            spot(x, 0.0, z, NORTH),
            10.0,
            crate_box(size, OAK),
        );
    }
    for x in [-12.5, -5.5] {
        s.solid(vec3(x - 0.14, 0.0, 17.4), vec3(x + 0.14, 4.3, 17.68), SLATE);
        s.solid(
            vec3(x - 0.29, 0.0, 17.25),
            vec3(x + 0.29, 0.6, 17.83),
            CONCRETE,
        );
        s.trim(
            vec3(x - 0.15, 1.6, 17.39),
            vec3(x + 0.15, 1.94, 17.69),
            SIGNAL,
        );
    }
    s.solid(vec3(-12.75, 4.3, 17.3), vec3(-5.25, 4.9, 17.78), OXIDE);
    s.trim(vec3(-11.9, 4.26, 17.42), vec3(-6.1, 4.3, 17.67), ICE);
    s.light(vec3(-9.0, 4.02, 17.5), COOL, 8.0, 2.4, 107);
    s.switch(spot(-12.36, 1.2, 17.54, EAST), 107);
    for x in [-10.35, -7.65] {
        for i in 0..9 {
            let z = 15.0 - i as f32 * 3.8;
            s.trim(vec3(x, 0.0, z), vec3(x + 0.12, 0.012, z + 2.4), GOLD);
        }
    }
}

fn sluice(s: &mut Site) {
    perimeter(s, 33.0, 26.0, CLAY);
    s.ring(
        vec3(-33.0, -0.45, -26.0),
        vec3(33.0, 0.0, 26.0),
        vec3(-4.0, 0.0, -18.0),
        vec3(4.0, 0.0, 18.0),
        ROAD,
    );
    s.solid(vec3(-4.0, -3.6, -18.0), vec3(4.0, -H, 18.0), SHADOW);
    s.trim(
        vec3(-2.54, -H, -17.9),
        vec3(2.54, -2.06, 17.9),
        Skin(Mat::Water, 0x387279),
    );
    for sign in [-1.0, 1.0] {
        let side = Vec3::X * sign;
        // A pair of uninterrupted surf faces below the road; run out on the
        // two shallow spillways rather than against an end wall.
        bank(s, vec3(4.0 * sign, 0.0, 0.0), -side, 36.0, 2.0, H, CONCRETE);
        bank(
            s,
            vec3(0.0, 0.0, sign * 18.0),
            Vec3::Z * -sign,
            8.0,
            6.0,
            H,
            SHADOW,
        );
        s.solid(
            vec3(4.0 * sign, -H, -18.0),
            vec3(4.25 * sign, -0.42, 18.0),
            SHADOW,
        );
        s.solid(
            vec3(-4.0, -H, sign * 18.0),
            vec3(4.0, -0.42, sign * 18.25),
            SHADOW,
        );
        s.trim(
            vec3(4.13 * sign, 0.001, -18.0),
            vec3(4.26 * sign, 0.01, 18.0),
            GOLD,
        );
        // Folded outer roofs drop to long, clear service alleys.
        bank(
            s,
            vec3(25.0 * sign, TWIN, -3.0),
            side,
            30.0,
            4.1,
            TWIN,
            SLATE,
        );
        for z in [-15.0, -5.0, 5.0, 15.0] {
            s.trim(
                vec3(30.7 * sign, 0.0, z - 2.0),
                vec3(30.82 * sign, 0.01, z + 2.0),
                WHITE,
            );
        }
    }
    for z in [-7.5, 10.5] {
        s.solid(vec3(-4.0, -0.25, z - 1.5), vec3(4.0, 0.0, z + 1.5), STEEL);
        s.solid(vec3(-20.0, H - 0.2, z - 1.5), vec3(14.0, H, z + 1.5), SLATE);
        for side in [-1.0, 1.0] {
            let edge = z + side * 1.44;
            s.solid(
                vec3(-14.0, H - 0.35, edge - 0.06),
                vec3(14.0, H, edge + 0.06),
                GOLD,
            );
            // Central guardrails stop short of the drop-ins by both banks.
            s.solid(
                vec3(-3.0, H + 0.86, edge - 0.04),
                vec3(3.0, H + 0.95, edge + 0.04),
                GOLD,
            );
            for x in [-2.95, 0.0, 2.95] {
                s.solid(
                    vec3(x - 0.04, H, edge - 0.04),
                    vec3(x + 0.04, H + 0.86, edge + 0.04),
                    IRON,
                );
            }
        }
        for x in [-5.1, 5.1] {
            s.solid(
                vec3(x - 0.19, 0.0, z - 1.36),
                vec3(x + 0.19, H - 0.2, z + 1.36),
                CLAY,
            );
            for y in [0.25, 0.63, 1.01] {
                s.trim(
                    vec3(x - 0.2, y, z - 1.37),
                    vec3(x + 0.2, y + 0.15, z + 1.37),
                    GOLD,
                );
            }
        }
        for x in [-9.0, 0.0, 9.0] {
            s.lamp(vec3(x, H - 0.2, z), WARM, 1.9, 101);
        }
    }
    s.switch(spot(-5.1, 1.26, 11.86, SOUTH), 101);
}

fn transit(s: &mut Site) {
    for x in [9.2, 10.8] {
        s.solid(
            vec3(x - 0.07, 0.0, -24.0),
            vec3(x + 0.07, 0.08, 24.0),
            STEEL,
        );
        s.solid(
            vec3(x - 0.19, 0.0, 23.0),
            vec3(x + 0.19, 0.87, 23.38),
            SIGNAL,
        );
    }
    for i in -19..=19 {
        let z = i as f32 * 1.2;
        s.trim(
            vec3(8.64, 0.0, z - 0.12),
            vec3(11.36, 0.022, z + 0.12),
            WALNUT,
        );
    }
    let mut truck = vec![
        part(vec3(-1.22, 0.32, -2.6), vec3(1.22, 0.57, 2.6), MINT),
        part(vec3(-1.18, 0.57, -2.55), vec3(1.18, 0.88, -2.4), IRON),
        ghost(vec3(-1.23, 0.46, -2.61), vec3(1.23, 0.53, 2.61), GOLD),
    ];
    for x in [-0.8, 0.8] {
        for z in [-1.85, 1.85] {
            truck.push(part(
                vec3(x - 0.12, 0.09, z - 0.22),
                vec3(x + 0.12, 0.32, z + 0.22),
                IRON,
            ));
        }
    }
    s.prop(
        "Transfer bogie",
        spot(10.0, 0.0, 17.0, NORTH),
        Kind::Lift(Vec3::NEG_Z * 34.0),
        800.0,
        truck,
    );
    // A travelling crane above both roofs, with a short-stroke moving block.
    for x in [-13.4, 13.4] {
        for z in [-15.0, -2.5, 14.0] {
            s.solid(
                vec3(x - 0.21, 0.0, z - 0.21),
                vec3(x + 0.21, 9.0, z + 0.21),
                OXIDE,
            );
            s.solid(
                vec3(x - 0.32, 0.0, z - 0.32),
                vec3(x + 0.32, 0.5, z + 0.32),
                SHADOW,
            );
        }
        s.solid(vec3(x - 0.22, 9.0, -16.0), vec3(x + 0.22, 9.5, 15.0), IRON);
    }
    for z in [-3.4, -1.6] {
        s.solid(vec3(-14.0, 9.5, z - 0.24), vec3(14.0, 10.3, z + 0.24), GOLD);
        s.trim(
            vec3(-14.0, 9.82, z - 0.25),
            vec3(14.0, 9.96, z + 0.25),
            IRON,
        );
    }
    s.prop(
        "Bridge crane",
        spot(-9.0, 0.0, -2.5, NORTH),
        Kind::Lift(Vec3::X * 15.0),
        950.0,
        vec![
            part(vec3(-1.3, 10.32, -1.32), vec3(1.3, 11.0, 1.32), OXIDE),
            part(vec3(-0.65, 2.65, -0.34), vec3(0.65, 3.17, 0.34), GOLD),
            part(vec3(-0.47, 3.17, -0.04), vec3(-0.4, 10.32, 0.04), IRON),
            part(vec3(0.4, 3.17, -0.04), vec3(0.47, 10.32, 0.04), IRON),
            ghost(vec3(-0.66, 2.66, -0.35), vec3(0.66, 2.81, 0.35), EMBER),
        ],
    );
}

fn shed(s: &mut Site, side: f32, paint: Skin, group: u16) {
    let (a, b) = if side < 0.0 {
        (-25.0, -14.0)
    } else {
        (14.0, 25.0)
    };
    let h = TWIN - SLAB;
    for z in [-18.0, 12.0] {
        let middle = side * 17.0;
        s.wall(
            across(z, a, b, 0.0, h),
            CLAY,
            &[
                open(middle - 1.7, middle + 1.7, 0.0, 2.82),
                glass(side * 22.0 - 1.9, side * 22.0 + 1.9, 1.15, 2.45),
            ],
        );
        s.trim(vec3(a, 5.45, z - 0.1), vec3(b, 5.68, z + 0.1), paint);
    }
    s.wall(
        along(25.0 * side, -18.0, 12.0, 0.0, h),
        CLAY,
        &[
            glass(-16.0, -9.0, 4.0, 5.7),
            glass(-7.0, 1.0, 4.0, 5.7),
            glass(3.0, 10.0, 4.0, 5.7),
        ],
    );
    s.wall(
        along(14.0 * side, -18.0, 12.0, 0.0, h),
        paint,
        &[
            open(-13.8, -10.4, 0.0, 2.8),
            open(-9.0, -6.0, 0.0, h),
            glass(-4.9, -1.0, 3.8, 5.8),
            open(0.0, 4.0, 0.0, 2.85),
            glass(5.0, 8.0, 1.0, 2.4),
            open(9.0, 11.9, 0.0, h),
        ],
    );
    for z in [-17.6, -9.6, -0.5, 8.5] {
        let x = 13.87 * side;
        s.solid(
            vec3(x - 0.12, 0.0, z - 0.12),
            vec3(x + 0.12, h, z + 0.12),
            IRON,
        );
        s.trim(
            vec3(x - 0.13, 0.4, z - 0.13),
            vec3(x + 0.13, 1.4, z + 0.13),
            GOLD,
        );
        if z == -9.6 {
            s.solid(
                vec3(a, 5.82, z - 0.11),
                vec3(side * 18.8 - 1.2, h, z + 0.11),
                SLATE,
            );
            s.solid(
                vec3(side * 18.8 + 1.2, 5.82, z - 0.11),
                vec3(b, h, z + 0.11),
                SLATE,
            );
        } else {
            s.solid(vec3(a, 5.82, z - 0.11), vec3(b, h, z + 0.11), SLATE);
        }
        s.lamp(vec3(side * 16.0, 5.82, z), COOL, 2.2, group);
    }
    s.switch(
        spot(
            side * 14.09,
            1.21,
            4.55,
            if side < 0.0 { WEST } else { EAST },
        ),
        group,
    );
    // The stairwell is cut out of the roof, not covered by a sloping decal.
    let x = side * 18.8;
    s.ring(
        vec3(a, h, -18.0),
        vec3(b, TWIN, 12.0),
        vec3(x - 1.2, h, -12.8),
        vec3(x + 1.2, h, -7.6),
        SLATE,
    );
    s.stairs(vec3(x, H, -8.0), Vec3::NEG_Z, 2.2, 16, GOLD);
    for z in [-5.0, 1.0, 7.0] {
        let x = side * 21.5;
        // Sawtooth monitors double as small launch banks on the upper run.
        bank(s, vec3(x, TWIN + 1.4, z), Vec3::Z, 4.0, 3.3, 1.4, STEEL);
        s.solid(
            vec3(x - 2.0, TWIN, z - 0.08),
            vec3(x + 2.0, TWIN + 1.4, z),
            GLASS,
        );
        for dx in [-1.96, 0.0, 1.96] {
            s.trim(
                vec3(x + dx - 0.04, TWIN, z - 0.09),
                vec3(x + dx + 0.04, TWIN + 1.4, z + 0.01),
                IRON,
            );
        }
    }
}

fn machine_shop(s: &mut Site) {
    shed(s, -1.0, MINT, 102);
    s.solid(vec3(-25.0, H - 0.24, -18.0), vec3(-20.0, H, 12.0), SLATE);
    s.solid(vec3(-20.0, H - 0.2, -1.9), vec3(-17.6, H, 0.0), SLATE);
    s.stairs(vec3(-18.8, 0.0, 4.8), Vec3::NEG_Z, 2.2, 16, STEEL);
    hoist(s, "Die lift", spot(-16.0, 0.0, 7.78, SOUTH), H, GOLD);
    // Service chase behind the presses with copper-coloured steam risers.
    s.wall(
        along(-22.25, -18.0, 12.0, 0.0, H - 0.24),
        SHADOW,
        &[
            open(-17.5, -15.0, 0.0, 2.5),
            open(-7.8, -6.0, 0.0, 2.5),
            open(-0.5, 1.0, 0.0, 2.5),
            open(8.0, 10.5, 0.0, 2.5),
        ],
    );
    for y in [1.85, 2.33] {
        s.solid(vec3(-24.78, y, -17.9), vec3(-24.53, y + 0.25, 11.9), OXIDE);
        for z in [-16.0, -10.0, -4.0, 2.0, 8.0] {
            s.solid(
                vec3(-24.91, y - 0.04, z),
                vec3(-24.49, y + 0.29, z + 0.14),
                IRON,
            );
        }
    }
    for z in [-12.0, -3.0, 6.0] {
        s.lamp(vec3(-23.5, H - 0.24, z), WARM, 1.3, 103);
        let at = spot(-21.25, 0.0, z, EAST);
        s.fixed(
            at,
            vec![
                part(vec3(-1.3, 0.0, -0.63), vec3(1.3, 0.67, 0.63), MINT),
                part(vec3(-1.25, 0.67, 0.3), vec3(1.25, 2.4, 0.64), IRON),
                part(vec3(-1.3, 2.24, -0.63), vec3(1.3, 2.72, 0.63), MINT),
                part(vec3(-0.85, 0.67, -0.52), vec3(0.85, 0.77, 0.27), STEEL),
                ghost(vec3(-1.05, 2.36, -0.65), vec3(1.05, 2.49, -0.63), EMBER),
            ],
        );
        for x in [-1.07, 1.07] {
            s.solid(
                at.at(vec3(x - 0.07, 0.67, -0.5)),
                at.at(vec3(x + 0.07, 2.24, -0.36)),
                STEEL,
            );
        }
        s.prop(
            "Stamping platen",
            at,
            Kind::Slide(Vec3::NEG_Y * 0.92),
            220.0,
            vec![
                part(vec3(-0.8, 1.78, -0.51), vec3(0.8, 2.08, 0.25), GOLD),
                part(vec3(-0.24, 2.08, -0.28), vec3(0.24, 2.23, 0.2), STEEL),
            ],
        );
        s.item(
            "Cast blank",
            at.at(vec3(0.1, 0.77, -0.12)),
            vec3(0.26, 0.06, 0.51),
            OXIDE,
        );
    }
    s.switch(spot(-22.34, 1.2, 7.65, WEST), 103);
    // Glazed control room; both the lift and west staircase reach it.
    s.wall(
        across(4.0, -25.0, -20.0, H, H - SLAB),
        PLASTER,
        &[window(-24.4, -22.2), door(-21.6)],
    );
    s.swing(
        "Dispatch door",
        spot(-21.6, H, 4.0, NORTH),
        EAST,
        vec3(1.0, 2.13, 0.055),
        MINT,
    );
    s.wall(
        along(-20.0, 4.0, 12.0, H, H - SLAB),
        PLASTER,
        &[window(4.6, 8.6), open(9.3, 11.2, 0.0, 2.5)],
    );
    workstation(s, spot(-24.2, H, 7.0, EAST), OAK);
    workstation(s, spot(-22.5, H, 11.2, NORTH), OAK);
    s.fixed(spot(-24.34, H, 10.5, EAST), shelf(1.9, 2.1, 0.5, 4, IRON));
    s.lamp(vec3(-22.4, TWIN - SLAB, 7.6), WARM, 1.6, 104);
    s.switch(spot(-20.09, H + 1.18, 8.95, WEST), 104);
    for z in [-14.0, -4.0, 2.0] {
        let bench = spot(-24.2, H, z, EAST);
        s.fixed(bench, table(2.3, 1.0, 0.9, PLY));
        for x in [-0.8, -0.5, -0.2] {
            s.fragile(
                "Sample jar",
                bench.at(vec3(x, 0.9, 0.0)),
                vec3(0.14, 0.24, 0.14),
                GLASS,
            );
        }
        s.loose(
            "Parts bin",
            bench.sub(vec3(0.53, 0.9, 0.0), 0.0),
            3.5,
            crate_box(0.42, MINT),
        );
    }
}

fn stores(s: &mut Site) {
    shed(s, 1.0, OXIDE, 105);
    s.solid(vec3(14.0, H - 0.2, -18.0), vec3(17.0, H, 12.0), STEEL);
    for z in [-9.0, -3.0] {
        s.solid(vec3(17.0, H - 0.2, z), vec3(20.0, H, z + 3.0), STEEL);
    }
    s.stairs(vec3(18.8, 0.0, 4.8), Vec3::NEG_Z, 2.2, 16, STEEL);
    hoist(s, "Pallet lift", spot(18.22, 0.0, 8.0, NORTH), H, SIGNAL);
    slider(
        s,
        "Goods shutter",
        spot(17.0, 0.0, 12.16, NORTH),
        3.44,
        2.84,
        SLATE,
        GOLD,
    );
    s.ajar();
    slider(
        s,
        "North shutter",
        spot(17.0, 0.0, -18.16, NORTH),
        3.44,
        2.84,
        SLATE,
        GOLD,
    );
    for z in [-14.0, -8.0, -2.0, 4.0, 10.0] {
        // Steel picking racks, each with three bays and a different load.
        s.fixed(spot(23.8, 0.0, z, WEST), shelf(3.7, 4.35, 1.45, 3, SLATE));
        for k in 0..3 {
            let y = furnish::rest(4.35, 3, k);
            s.trim(
                vec3(23.06, y - 0.09, z - 1.85),
                vec3(23.08, y, z + 1.85),
                SIGNAL,
            );
            for dz in [-1.12, 0.0, 1.12] {
                if dz == 0.0 && k == 1 {
                    continue;
                }
                let paint = if k == 2 {
                    MINT
                } else if dz < 0.0 {
                    PLY
                } else {
                    OAK
                };
                s.loose(
                    "Freight case",
                    spot(23.75, y, z + dz, WEST),
                    18.0,
                    crate_box(0.96, paint),
                );
            }
        }
        s.lamp(vec3(21.0, TWIN - SLAB, z), WARM, 2.5, 105);
    }
    for z in [-16.0, -12.0, 7.0] {
        let at = spot(20.9, 0.0, z, NORTH);
        s.loose(
            "Shipping skid",
            at,
            8.0,
            vec![
                part(vec3(-0.64, 0.09, -0.6), vec3(0.64, 0.14, 0.6), PLY),
                part(vec3(-0.59, 0.0, -0.6), vec3(-0.48, 0.09, 0.6), OAK),
                part(vec3(0.48, 0.0, -0.6), vec3(0.59, 0.09, 0.6), OAK),
            ],
        );
        for x in [-0.29, 0.29] {
            s.loose(
                "Transit box",
                at.sub(vec3(x, 0.14, 0.0), 0.0),
                4.2,
                crate_box(0.54, PLY),
            );
        }
    }
    for x in [15.0, 19.0] {
        s.trim(vec3(x, 0.0, 12.3), vec3(x + 0.11, 0.01, 21.5), GOLD);
        s.solid(vec3(x, 0.0, 13.0), vec3(x + 0.23, 1.03, 13.23), GOLD);
        s.trim(
            vec3(x - 0.01, 0.64, 12.99),
            vec3(x + 0.24, 0.88, 13.24),
            IRON,
        );
    }
}

fn boiler_house(s: &mut Site) {
    // The stack pair marks the head of the sluice even from the alleys.
    for x in [-4.8, 4.8] {
        s.solid(vec3(x - 1.7, 0.0, -24.7), vec3(x + 1.7, 3.6, -20.3), SHADOW);
        let h = if x < 0.0 { 16.0 } else { 12.5 };
        for angle in [0.0, PI * 0.25] {
            let at = spot(x, 3.6, -22.5, angle);
            s.fixed(
                at,
                vec![
                    part(vec3(-0.98, 0.0, -0.98), vec3(0.98, h, 0.98), CLAY),
                    part(vec3(-1.06, h, -1.06), vec3(1.06, h + 0.35, 1.06), IRON),
                    ghost(vec3(-1.0, h - 1.2, -1.0), vec3(1.0, h - 0.6, 1.0), WHITE),
                    ghost(vec3(-1.0, h - 2.5, -1.0), vec3(1.0, h - 1.9, 1.0), WHITE),
                ],
            );
        }
        s.solid(
            vec3(x - 0.19, h + 3.95, -22.69),
            vec3(x + 0.19, h + 4.18, -22.31),
            EMBER,
        );
        for dx in [-1.1, -0.55, 0.0, 0.55, 1.1] {
            s.trim(
                vec3(x + dx - 0.12, 0.6, -20.3),
                vec3(x + dx + 0.12, 2.7, -20.28),
                EMBER,
            );
        }
        s.light(vec3(x, 1.54, -19.8), 0xff7631, 8.0, 2.9, 106);
    }
    s.switch(spot(-3.1, 1.18, -21.0, EAST), 106);
    for z in [-23.0, -22.0] {
        s.solid(vec3(-3.1, 3.1, z), vec3(3.1, 3.48, z + 0.38), OXIDE);
    }
}
