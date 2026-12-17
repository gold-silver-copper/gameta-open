//! CONCRETE, the fit-out: eight units on the upper level, the food court,
//! store rooms and staff rooms below, and what stands in the metro hall.
//! Light groups: 0 always on, 1 arcade, 2 noodle bar, 3 record shop,
//! 4 stock room, 5 cafe, 6 clothes, 7 grocer, 8 canyon floodlight, 9 security
//! office, 10 store rooms, 11 plant and locker rooms, 13 lowest parking deck.
use super::depths::{M, S, U};
use super::*;
use crate::room::furnish::*;

/// Ceiling fittings hang here on the two mall levels.
const HIGH: f32 = 3.99;
const LOW: f32 = -0.31;
const CRATE: Skin = Skin(Mat::Wood, 0xa98455);
const HAZARD: Skin = Skin(Mat::Plastic, 0xe0b23a);

/// Arcade cabinet: screen and control deck on its front.
fn cabinet(s: &mut Site, at: Spot, color: u32) {
    let parts = vec![
        part(
            vec3(-0.35, 0.0, -0.3),
            vec3(0.35, 1.75, 0.35),
            Skin(Mat::Plastic, 0x1d1f26),
        ),
        part(
            vec3(-0.33, 0.8, -0.5),
            vec3(0.33, 0.9, -0.3),
            Skin(Mat::Plastic, color),
        ),
        ghost(vec3(-0.28, 1.0, -0.31), vec3(0.28, 1.45, -0.3), lit(color)),
        ghost(
            vec3(-0.33, 1.55, -0.33),
            vec3(0.33, 1.72, -0.3),
            lit(0xfff1c9),
        ),
    ];
    s.fixed(at, parts);
}

/// Box with a lit face on its south side: vending and ticket machines.
fn machine(s: &mut Site, a: Vec3, b: Vec3, skin: Skin) {
    s.solid(a, b, skin);
    s.trim(
        vec3(a.x + 0.1, a.y + 0.6, b.z),
        vec3(b.x - 0.1, b.y - 0.2, b.z + 0.01),
        lit(COOL),
    );
}

/// Cafe table with a chair either side along X and something to break on it.
fn cafe_set(s: &mut Site, at: Vec3, seat: Skin) {
    s.loose(
        "Table",
        Spot {
            pos: at,
            yaw: NORTH,
        },
        10.0,
        table(0.8, 0.8, 0.74, OAK),
    );
    s.loose(
        "Chair",
        Spot {
            pos: at - Vec3::X * 0.75,
            yaw: EAST,
        },
        5.0,
        chair(seat),
    );
    s.loose(
        "Chair",
        Spot {
            pos: at + Vec3::X * 0.75,
            yaw: WEST,
        },
        5.0,
        chair(seat),
    );
    s.fragile("Cup", at + Vec3::Y * 0.74, vec3(0.09, 0.08, 0.09), WHITE);
}

/// Lit name board over a shopfront, on the gallery side of the wall at `z`.
fn sign(s: &mut Site, x: (f32, f32), z: f32, color: u32) {
    let face = z - z.signum() * 0.13;
    s.trim(
        vec3(x.0, 2.95, face - 0.01),
        vec3(x.1, 3.35, face + 0.01),
        lit(color),
    );
}

pub(super) fn upper(s: &mut Site) {
    // Halls and galleries.
    for (x, z) in [(-34.0, 0.0), (-16.0, -9.0), (-16.0, 9.0), (2.0, 0.0)] {
        s.lamp(vec3(x, HIGH, z), WARM, 1.6, 0);
    }
    s.solid(vec3(-38.9, U, -0.4), vec3(-38.6, 2.2, 0.4), IRON);
    s.trim(
        vec3(-38.6, 0.5, -0.32),
        vec3(-38.59, 2.1, 0.32),
        lit(0x9fdcff),
    );
    for (x, z, yaw) in [
        (-38.5, 7.0, EAST),
        (-38.5, -7.0, EAST),
        (-24.0, -7.6, NORTH),
        (-8.0, 7.6, SOUTH),
        (7.5, 8.5, WEST),
    ] {
        s.fixed(spot(x, U, z, yaw), bench(2.0, OAK));
    }
    for x in [-29.6, 6.4] {
        s.solid(vec3(x, U, -9.8), vec3(x + 1.2, 0.5, -8.6), CONCRETE);
        s.trim(
            vec3(x + 0.1, 0.5, -9.7),
            vec3(x + 1.1, 1.5, -8.7),
            Skin(Mat::Foliage, 0x3f7a45),
        );
    }

    // Pulse Hall, the arcade.
    for (i, z) in [-17.6, -16.6, -15.6, -14.6].into_iter().enumerate() {
        let color = if i % 2 == 0 { 0xff5ad0 } else { 0x4ad8ff };
        cabinet(s, spot(-39.5, U, z, EAST), color);
        if i < 3 {
            cabinet(
                s,
                spot(-28.5, U, z, WEST),
                if i % 2 == 0 { 0x7dffb0 } else { 0xffb347 },
            );
        }
    }
    s.fixed(spot(-31.5, U, -15.5, NORTH), table(2.0, 1.1, 0.8, WHITE));
    s.item(
        "Puck",
        vec3(-31.5, 0.8, -15.5),
        vec3(0.08, 0.02, 0.08),
        Skin(Mat::Plastic, 0xc4281c),
    );
    s.solid(
        vec3(-36.6, U, -18.6),
        vec3(-33.6, 1.0, -18.0),
        Skin(Mat::Plastic, 0x31394a),
    );
    for (x, color) in [(-36.2, 0xff5ad0), (-35.6, 0x4ad8ff), (-35.0, 0xffb347)] {
        s.item(
            "Plush robot",
            vec3(x, 1.0, -18.3),
            vec3(0.2, 0.26, 0.16),
            Skin(Mat::Fabric, color),
        );
    }
    s.item(
        "Token cup",
        vec3(-34.1, 1.0, -18.3),
        vec3(0.09, 0.12, 0.09),
        Skin(Mat::Plastic, 0xe0b23a),
    );
    for z in [-17.1, -15.1] {
        s.loose(
            "Stool",
            spot(-38.6, U, z, NORTH),
            3.0,
            stool(0.6, Skin(Mat::Plastic, 0xc4281c)),
        );
    }
    s.lamp(vec3(-34.0, HIGH, -15.0), 0xb9a2ff, 1.2, 1);
    s.light(vec3(-36.0, 1.6, -15.6), 0xff5ad0, 6.0, 0.9, 1);
    s.switch(spot(-31.7, 1.25, -11.12, NORTH), 1);
    sign(s, (-36.0, -32.0), -11.0, 0xff5ad0);

    // Noodle bar: counter and stools in front, kitchen behind.
    s.solid(vec3(-27.0, U, -15.2), vec3(-19.0, 1.05, -14.5), WALNUT);
    for x in [-26.0, -24.5, -23.0, -21.5, -20.0] {
        s.loose(
            "Bar stool",
            spot(x, U, -13.9, NORTH),
            4.0,
            stool(0.72, Skin(Mat::Leather, 0x8a3b32)),
        );
    }
    for x in [-24.5, -21.5] {
        s.fragile("Bowl", vec3(x, 1.05, -14.85), vec3(0.18, 0.08, 0.18), WHITE);
    }
    s.item(
        "Chopsticks",
        vec3(-23.0, 1.05, -14.85),
        vec3(0.24, 0.012, 0.03),
        PLY,
    );
    s.solid(vec3(-26.5, U, -18.8), vec3(-24.5, 0.9, -18.1), STEEL);
    s.item(
        "Stock pot",
        vec3(-26.0, 0.9, -18.45),
        vec3(0.34, 0.3, 0.34),
        STEEL,
    );
    s.item("Wok", vec3(-25.0, 0.9, -18.45), vec3(0.4, 0.12, 0.4), IRON);
    s.fixed(spot(-22.0, U, -18.7, SOUTH), shelf(2.4, 1.8, 0.3, 3, STEEL));
    for j in 0..4 {
        s.fragile(
            "Bowl",
            vec3(-22.9 + j as f32 * 0.6, rest(1.8, 3, 1), -18.7),
            vec3(0.16, 0.08, 0.16),
            WHITE,
        );
    }
    for x in [-22.6, -21.6] {
        s.fragile(
            "Soy bottle",
            vec3(x, rest(1.8, 3, 2), -18.7),
            vec3(0.07, 0.24, 0.07),
            Skin(Mat::Glass, 0x3a2418),
        );
    }
    s.cupboard(
        spot(-27.59, U, -17.0, EAST),
        vec3(1.0, 1.9, 0.6),
        3,
        2,
        Skin(Mat::Metal, 0xd5d8da),
    );
    for x in [-25.5, -18.5] {
        s.loose(
            "Table",
            spot(x, U, -12.4, NORTH),
            10.0,
            table(0.8, 0.8, 0.74, OAK),
        );
        s.loose("Chair", spot(x, U, -13.15, SOUTH), 5.0, chair(WALNUT));
    }
    s.lamp(vec3(-22.0, HIGH, -15.0), WARM, 1.5, 2);
    s.switch(spot(-20.7, 1.25, -11.12, NORTH), 2);
    sign(s, (-24.0, -20.0), -11.0, 0xffb347);

    // Record shop.
    for (i, x) in [-14.5, -13.6, -12.7].into_iter().enumerate() {
        s.loose(
            "Record crate",
            spot(x, U, -13.0, NORTH),
            9.0,
            crate_box(0.6, CRATE),
        );
        let sleeve = if i % 2 == 0 { 0x2f5d62 } else { 0x9c3b2e };
        s.item(
            "Record",
            vec3(x, 0.6, -13.0),
            vec3(0.31, 0.02, 0.31),
            Skin(Mat::Paper, sleeve),
        );
    }
    s.fixed(spot(-15.72, U, -16.0, EAST), shelf(2.4, 2.0, 0.34, 4, OAK));
    s.books(vec3(-15.73, rest(2.0, 4, 1), -17.0), 6, true);
    s.books(vec3(-15.73, rest(2.0, 4, 2), -16.2), 5, true);
    s.solid(vec3(-7.4, U, -17.6), vec3(-4.6, 1.0, -16.9), WALNUT);
    s.item("Till", vec3(-5.2, 1.0, -17.25), vec3(0.3, 0.2, 0.3), IRON);
    s.item(
        "Turntable",
        vec3(-6.6, 1.0, -17.25),
        vec3(0.4, 0.12, 0.34),
        Skin(Mat::Plastic, 0x25272c),
    );
    s.loose(
        "Sofa",
        spot(-10.0, U, -18.3, SOUTH),
        26.0,
        sofa(1.6, Skin(Mat::Fabric, 0x6b6f52)),
    );
    for x in [-11.4, -8.6] {
        s.item("Speaker", vec3(x, U, -18.4), vec3(0.3, 0.9, 0.3), IRON);
    }
    s.lamp(vec3(-10.0, HIGH, -15.0), WARM, 1.4, 3);
    s.switch(spot(-8.5, 1.25, -11.12, NORTH), 3);
    sign(s, (-11.6, -7.6), -11.0, 0x7dffb0);

    // The shut unit: slide the shutter aside and it is a stock room.
    panel(
        s,
        "Shop shutter",
        spot(0.0, U, -10.85, NORTH),
        (4.0, 2.8),
        Vec3::X * 3.9,
        STEEL,
    );
    s.fixed(spot(-3.68, U, -15.0, EAST), shelf(3.0, 2.0, 0.4, 3, STEEL));
    for (k, z) in [(0, -16.0), (0, -14.4), (1, -15.6), (2, -14.6)] {
        s.item(
            "Carton",
            vec3(-3.68, rest(2.0, 3, k), z),
            vec3(0.3, 0.3, 0.5),
            Skin(Mat::Paper, 0xb8a888),
        );
    }
    for (x, y, z) in [(2.0, U, -17.8), (2.8, U, -17.9), (2.0, 0.7, -17.8)] {
        s.loose("Crate", spot(x, y, z, NORTH), 14.0, crate_box(0.7, CRATE));
    }
    s.item(
        "Step ladder",
        vec3(6.8, U, -13.0),
        vec3(0.5, 1.2, 0.5),
        STEEL,
    );
    s.lamp(vec3(2.0, HIGH, -15.0), COOL, 1.2, 4);
    s.switch(spot(-0.5, 1.25, -11.12, NORTH), 4);

    // Cafe, with tables at the windows over the platform.
    s.solid(vec3(-39.4, U, 13.0), vec3(-38.7, 1.05, 17.0), OAK);
    for z in [14.0, 15.0] {
        s.fragile(
            "Cake stand",
            vec3(-39.05, 1.05, z),
            vec3(0.3, 0.18, 0.3),
            Skin(Mat::Glass, 0xe9d7c4),
        );
    }
    s.item(
        "Coffee machine",
        vec3(-39.05, 1.05, 16.3),
        vec3(0.4, 0.45, 0.5),
        STEEL,
    );
    for (x, z) in [(-36.0, 17.6), (-32.5, 17.6), (-30.5, 14.2)] {
        cafe_set(s, vec3(x, U, z), TEAL);
    }
    s.lamp(vec3(-34.0, HIGH, 15.0), WARM, 1.5, 5);
    s.switch(spot(-32.7, 1.25, 11.12, SOUTH), 5);
    sign(s, (-36.0, -32.0), 11.0, 0xfff1c9);

    // Clothes: two rails, a table of jumpers, fitting rooms at the back.
    for z in [13.5, 16.0] {
        for x in [-26.5, -22.5] {
            s.solid(
                vec3(x - 0.03, U, z - 0.03),
                vec3(x + 0.03, 1.6, z + 0.03),
                STEEL,
            );
        }
        s.trim(
            vec3(-26.5, 1.56, z - 0.02),
            vec3(-22.5, 1.6, z + 0.02),
            STEEL,
        );
        for (i, color) in [0x8a3b32, 0x39506b, 0xd9c9a1, 0x4f6b4a, 0x25272c, 0xc79a3a]
            .into_iter()
            .enumerate()
        {
            let x = -26.1 + i as f32 * 0.65;
            s.trim(
                vec3(x, 0.7, z - 0.2),
                vec3(x + 0.05, 1.5, z + 0.2),
                Skin(Mat::Fabric, color),
            );
        }
    }
    s.loose(
        "Display table",
        spot(-18.8, U, 14.0, NORTH),
        12.0,
        table(1.4, 0.8, 0.7, PLY),
    );
    for (x, color) in [(-19.2, 0x8fa3b0), (-18.8, 0xb0483a), (-18.4, 0xe6dfd0)] {
        s.item(
            "Folded jumper",
            vec3(x, 0.7, 14.0),
            vec3(0.3, 0.1, 0.36),
            Skin(Mat::Fabric, color),
        );
    }
    s.wall(
        Run {
            along_x: true,
            at: 17.2,
            a: -27.9,
            b: -23.1,
            y: U,
            h: 2.2,
            t: 0.06,
        },
        PLY,
        &[door(-27.3), door(-24.9)],
    );
    for x in [-25.5, -23.1] {
        s.solid(vec3(x - 0.03, U, 17.2), vec3(x + 0.03, 2.2, 18.88), PLY);
    }
    for x in [-27.3, -24.9] {
        s.swing(
            "Fitting room door",
            spot(x, U, 17.2, NORTH),
            -1.5,
            vec3(1.0, 2.0, 0.03),
            PLY,
        );
        s.trim(
            vec3(x + 0.1, 0.3, 18.86),
            vec3(x + 0.9, 1.9, 18.875),
            Skin(Mat::Glass, 0xdfeef0),
        );
    }
    s.solid(vec3(-18.6, U, 17.4), vec3(-16.4, 1.0, 18.1), WHITE);
    s.item("Till", vec3(-17.0, 1.0, 17.75), vec3(0.3, 0.2, 0.3), IRON);
    s.lamp(vec3(-22.0, HIGH, 15.0), COOL, 1.5, 6);
    s.switch(spot(-24.3, 1.25, 11.12, SOUTH), 6);
    sign(s, (-24.0, -20.0), 11.0, 0x9fdcff);

    // Grocer.
    for x in [-15.66, -9.0] {
        s.fixed(spot(x, U, 15.5, EAST), shelf(2.6, 1.5, 0.45, 3, STEEL));
        for k in 0..3 {
            for j in 0..3 {
                let at = vec3(x, rest(1.5, 3, k), 14.7 + j as f32 * 0.8);
                match (k + j) % 3 {
                    0 => s.item(
                        "Tin",
                        at,
                        vec3(0.08, 0.11, 0.08),
                        Skin(Mat::Metal, 0xc4472e),
                    ),
                    1 => s.item(
                        "Cereal box",
                        at,
                        vec3(0.1, 0.26, 0.2),
                        Skin(Mat::Paper, 0xe0b23a),
                    ),
                    _ => s.fragile(
                        "Bottle",
                        at,
                        vec3(0.07, 0.27, 0.07),
                        Skin(Mat::Glass, 0x3f8a5a),
                    ),
                }
            }
        }
    }
    s.cupboard(spot(-4.42, U, 15.0, WEST), vec3(1.4, 2.0, 0.6), 4, 2, GLASS);
    for (k, z) in [(1, 14.6), (1, 15.4), (2, 14.6), (2, 15.4)] {
        s.fragile(
            "Bottle",
            vec3(-4.42, rest(2.0, 4, k), z),
            vec3(0.07, 0.27, 0.07),
            Skin(Mat::Glass, 0xd6803a),
        );
    }
    s.solid(vec3(-9.2, U, 12.2), vec3(-7.2, 0.95, 12.8), WALNUT);
    s.item("Till", vec3(-7.7, 0.95, 12.5), vec3(0.3, 0.2, 0.3), IRON);
    for x in [-13.4, -12.9] {
        s.item(
            "Basket",
            vec3(x, U, 12.0),
            vec3(0.4, 0.24, 0.3),
            Skin(Mat::Plastic, 0x3f78c4),
        );
    }
    s.lamp(vec3(-10.0, HIGH, 15.0), COOL, 1.5, 7);
    s.switch(spot(-12.3, 1.25, 11.12, SOUTH), 7);
    sign(s, (-12.4, -8.4), 11.0, 0x7dffb0);

    // Security office: screens, lockers and the switch for the canyon light.
    s.fixed(spot(4.6, U, 11.6, NORTH), table(2.4, 0.7, 0.74, STEEL));
    for x in [3.8, 4.6, 5.4] {
        s.fragile(
            "Monitor",
            vec3(x, 0.74, 11.5),
            vec3(0.5, 0.34, 0.06),
            Skin(Mat::Glass, 0x15181c),
        );
    }
    s.item("Radio", vec3(3.7, 0.74, 11.8), vec3(0.08, 0.18, 0.05), IRON);
    s.item(
        "Torch",
        vec3(5.5, 0.74, 11.8),
        vec3(0.2, 0.05, 0.05),
        HAZARD,
    );
    s.loose(
        "Chair",
        spot(4.6, U, 12.5, NORTH),
        5.0,
        chair(Skin(Mat::Fabric, 0x31394a)),
    );
    for i in 0..4 {
        let z = 13.4 + i as f32 * 0.95;
        s.trim(vec3(7.95, 1.2, z), vec3(8.0, 1.8, z + 0.8), lit(0x7fd6ff));
    }
    s.cupboard(spot(-3.63, U, 15.5, EAST), vec3(1.6, 1.9, 0.5), 3, 2, STEEL);
    s.lamp(vec3(2.0, HIGH, 15.0), COOL, 1.3, 9);
    s.switch(spot(0.5, 1.25, 11.12, SOUTH), 9);
    s.switch(spot(2.3, 1.25, 11.12, SOUTH), 8);
}

pub(super) fn lower(s: &mut Site) {
    // Food court in the west hall.
    for (z, color) in [(-12.0, 0xffb347), (6.0, 0x7dffb0)] {
        s.solid(vec3(-39.6, M, z), vec3(-38.9, M + 1.05, z + 6.0), WALNUT);
        s.trim(
            vec3(-39.99, M + 2.2, z + 0.5),
            vec3(-39.95, M + 2.9, z + 5.5),
            lit(color),
        );
        s.fragile(
            "Bottle",
            vec3(-39.25, M + 1.05, z + 1.0),
            vec3(0.07, 0.27, 0.07),
            Skin(Mat::Glass, 0x9c5a2a),
        );
        s.item(
            "Tray",
            vec3(-39.25, M + 1.05, z + 4.6),
            vec3(0.3, 0.02, 0.44),
            Skin(Mat::Plastic, 0x8a3b32),
        );
    }
    s.item(
        "Steamer",
        vec3(-39.25, M + 1.05, -9.4),
        vec3(0.4, 0.3, 0.4),
        PLY,
    );
    s.item(
        "Waffle iron",
        vec3(-39.25, M + 1.05, 8.6),
        vec3(0.4, 0.2, 0.4),
        IRON,
    );
    for (x, z) in [(-35.5, -9.0), (-31.5, -11.0), (-35.5, 9.0), (-31.5, 11.0)] {
        cafe_set(s, vec3(x, M, z), SIGNAL);
    }
    for z in [-17.5, 17.5] {
        s.loose("Plant", spot(-29.2, M, z, NORTH), 7.0, plant(1.6));
        s.lamp(vec3(-34.0, LOW, z * 0.5), WARM, 1.5, 0);
    }
    // East hall: a bench, a vending machine, the way to the cars.
    s.fixed(spot(6.5, M, -14.0, WEST), bench(2.0, OAK));
    machine(s, vec3(6.9, M, -10.4), vec3(7.9, M + 1.9, -9.8), SIGNAL);
    s.lamp(vec3(2.0, LOW, 0.0), WARM, 1.5, 0);

    // Store rooms behind the north flank, from west to east.
    s.fixed(
        spot(-24.0, M, -7.54, NORTH),
        shelf(3.0, 2.4, 0.45, 3, STEEL),
    );
    for (k, x) in [(0, -25.0), (0, -23.4), (1, -24.6), (1, -23.0)] {
        s.item(
            "Carton",
            vec3(x, M + rest(2.4, 3, k), -7.54),
            vec3(0.5, 0.4, 0.36),
            Skin(Mat::Paper, 0xb8a888),
        );
    }
    for (x, y, z) in [
        (-27.2, M, -17.5),
        (-26.4, M, -17.6),
        (-27.2, M + 0.7, -17.5),
    ] {
        s.loose("Crate", spot(x, y, z, NORTH), 16.0, crate_box(0.7, CRATE));
    }
    let jack = vec![
        part(vec3(-0.28, 0.0, -1.1), vec3(-0.12, 0.09, 0.2), HAZARD),
        part(vec3(0.12, 0.0, -1.1), vec3(0.28, 0.09, 0.2), HAZARD),
        part(vec3(-0.3, 0.0, 0.2), vec3(0.3, 0.4, 0.45), HAZARD),
        part(vec3(-0.03, 0.4, 0.3), vec3(0.03, 1.15, 0.36), IRON),
    ];
    s.loose("Pallet jack", spot(-21.6, M, -15.5, NORTH), 30.0, jack);
    s.fixed(
        spot(-16.0, M, -7.54, NORTH),
        shelf(3.0, 2.0, 0.45, 3, STEEL),
    );
    for j in 0..4 {
        let x = -17.0 + j as f32 * 0.65;
        s.fragile(
            "Bottle",
            vec3(x, M + rest(2.0, 3, 2), -7.54),
            vec3(0.07, 0.27, 0.07),
            Skin(Mat::Glass, 0x3f8a5a),
        );
        s.item(
            "Tin",
            vec3(x, M + rest(2.0, 3, 1), -7.54),
            vec3(0.08, 0.11, 0.08),
            Skin(Mat::Metal, 0xc4472e),
        );
    }
    s.loose(
        "Crate",
        spot(-19.2, M, -18.0, NORTH),
        16.0,
        crate_box(0.7, CRATE),
    );
    s.fixed(spot(-8.0, M, -7.67, NORTH), table(2.4, 0.7, 0.9, STEEL));
    s.item(
        "Toolbox",
        vec3(-8.7, M + 0.9, -7.67),
        vec3(0.4, 0.18, 0.2),
        SIGNAL,
    );
    s.item(
        "Drill",
        vec3(-7.9, M + 0.9, -7.67),
        vec3(0.24, 0.2, 0.07),
        TEAL,
    );
    s.fragile(
        "Jar",
        vec3(-7.3, M + 0.9, -7.6),
        vec3(0.1, 0.16, 0.1),
        GLASS,
    );
    s.cupboard(
        spot(-11.63, M, -15.0, EAST),
        vec3(1.6, 1.9, 0.5),
        3,
        2,
        STEEL,
    );
    for x in [-24.0, -16.0, -8.0] {
        s.lamp(vec3(x, LOW, -13.0), COOL, 1.3, 10);
    }
    s.switch(spot(-9.0, M + 1.25, -18.88, SOUTH), 10);

    // Plant room and staff lockers behind the south flank.
    s.solid(vec3(-27.4, M, 14.5), vec3(-26.0, M + 2.4, 15.9), TEAL);
    s.solid(vec3(-27.4, M, 16.6), vec3(-26.0, M + 2.4, 18.0), SIGNAL);
    s.trim(
        vec3(-26.75, M + 2.4, 8.0),
        vec3(-26.65, M + 2.5, 18.6),
        STEEL,
    );
    s.trim(
        vec3(-26.7, M + 2.4, 10.0),
        vec3(-16.2, M + 2.5, 10.1),
        STEEL,
    );
    s.solid(
        vec3(-22.0, M + 0.9, 18.7),
        vec3(-20.8, M + 1.7, 18.88),
        IRON,
    );
    s.switch(spot(-21.4, M + 1.3, 18.7, NORTH), 13);
    s.switch(spot(-28.0, M + 1.25, 14.0, EAST), 11);
    for z in [14.5, 16.2] {
        s.cupboard(spot(-15.63, M, z, EAST), vec3(1.6, 1.9, 0.5), 3, 2, STEEL);
    }
    s.fixed(spot(-10.0, M, 16.0, NORTH), bench(2.4, OAK));
    s.item(
        "Laundry basket",
        vec3(-11.8, M, 17.6),
        vec3(0.5, 0.34, 0.38),
        Skin(Mat::Plastic, 0x6fae9a),
    );
    for x in [-8.0, -7.2] {
        s.washer(spot(x, M, 18.56, NORTH));
    }
    for x in [-22.0, -10.0] {
        s.lamp(vec3(x, LOW, 13.0), COOL, 1.3, 11);
    }
}

/// The metro hall: a newsstand under the mezzanine, gates above it.
pub(super) fn concourse(s: &mut Site) {
    for x in [-30.0, -13.0, 4.0] {
        s.fixed(spot(x, S, 19.5, SOUTH), bench(2.0, STEEL));
    }
    machine(s, vec3(-25.0, S, 19.05), vec3(-24.0, S + 1.9, 19.7), SIGNAL);
    s.solid(vec3(-22.0, S, 19.9), vec3(-18.6, S + 1.0, 20.5), WALNUT);
    s.fixed(spot(-20.3, S, 19.2, SOUTH), shelf(3.0, 1.8, 0.3, 3, OAK));
    s.books(vec3(-21.4, S + rest(1.8, 3, 1), 19.2), 6, false);
    for x in [-20.0, -19.6, -19.2] {
        s.fragile(
            "Bottle",
            vec3(x, S + rest(1.8, 3, 2), 19.2),
            vec3(0.07, 0.27, 0.07),
            Skin(Mat::Glass, 0x4a7fd6),
        );
    }
    for (x, color) in [(-21.5, 0x9cc4d6), (-21.0, 0xd9c9a1), (-20.5, 0xc4472e)] {
        s.item(
            "Magazine",
            vec3(x, S + 1.0, 20.2),
            vec3(0.22, 0.02, 0.3),
            Skin(Mat::Paper, color),
        );
    }
    s.item(
        "Newspapers",
        vec3(-19.2, S + 1.0, 20.2),
        vec3(0.3, 0.12, 0.4),
        Skin(Mat::Paper, 0xdfe6e4),
    );
    for x in [-36.0, -2.0] {
        s.item(
            "Bin",
            vec3(x, S, 19.4),
            vec3(0.4, 0.7, 0.4),
            Skin(Mat::Plastic, 0x3f6f4a),
        );
    }
    s.item(
        "Suitcase",
        vec3(-28.4, S, 19.9),
        vec3(0.7, 0.45, 0.25),
        Skin(Mat::Leather, 0x6b4a32),
    );
    // Mezzanine: ticket machines, a bench, and gates across the east arch.
    for x in [-30.0, -28.5] {
        machine(s, vec3(x, M, 19.15), vec3(x + 1.0, M + 1.8, 19.7), TEAL);
    }
    s.fixed(spot(-12.0, M, 19.5, SOUTH), bench(2.0, STEEL));
    for x in [0.0, 1.33, 2.67, 3.9] {
        s.solid(vec3(x, M, 19.5), vec3(x + 0.1, M + 1.0, 19.7), STEEL);
    }
    for x in [0.1, 1.43, 2.77] {
        s.swing(
            "Ticket gate",
            spot(x, M, 19.6, NORTH),
            -1.4,
            vec3(1.1, 0.95, 0.04),
            GLASS,
        );
    }
}
