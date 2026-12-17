//! RESORT indoors: the hotel and its terrace, three A-frame chalets, the
//! ski shop, the railway station with its railcar, the sauna on the lake
//! and the warming hut on the summit. Light groups: 0 always on, 1 hotel
//! ground floor, 2 to 5 its rooms, 6 to 8 the chalets, 9 ski shop,
//! 10 station, 12 summit hut.
use super::slopes::{STONE, TOP, V};
use super::*;
use crate::room::furnish::*;

const TIMBER: Skin = Skin(Mat::Wood, 0x5e3d2a);
const RED: Skin = Skin(Mat::Wood, 0x8a3a2a);
const LEAF: Vec3 = vec3(1.0, 2.13, 0.045);
const EMBER: u32 = 0xff9a4a;

/// Iron stove with a lit mouth on its south face, and the glow it throws.
fn stove(s: &mut Site, at: Vec3) {
    s.solid(at - vec3(0.35, 0.0, 0.35), at + vec3(0.35, 0.9, 0.35), IRON);
    s.trim(
        at + vec3(-0.2, 0.25, 0.35),
        at + vec3(0.2, 0.6, 0.36),
        lit(0xff8a3a),
    );
    s.light(at + vec3(0.0, 0.5, 0.8), EMBER, 6.0, 1.3, 0);
}

pub(super) fn hotel(s: &mut Site) {
    let (y, f) = (V + 0.05, V + 3.25);
    let ext = |along_x, at, a, b, y, h| Run {
        along_x,
        at,
        a,
        b,
        y,
        h,
        t: 0.3,
    };
    // Stone below, tarred timber above, a 50 degree steel roof to surf.
    s.wall(
        ext(true, 5.0, -42.0, -18.0, V, 3.25),
        STONE,
        &[
            glass(-40.5, -37.0, 0.5, 2.6),
            glass(-35.5, -32.0, 0.5, 2.6),
            glass(-30.5, -27.0, 0.5, 2.6),
            open(-25.2, -23.2, 0.0, 2.4),
            glass(-22.0, -19.0, 0.5, 2.6),
        ],
    );
    s.wall(
        ext(true, -5.0, -42.0, -18.0, V, 3.25),
        STONE,
        &[open(-31.0, -30.0, 0.0, 2.2)],
    );
    s.wall(ext(false, -42.0, -5.0, 5.0, V, 3.25), STONE, &[]);
    s.wall(
        ext(false, -18.0, -5.0, 5.0, V, 3.25),
        STONE,
        &[open(-1.6, 1.6, 0.0, 2.5)],
    );
    s.wall(
        ext(true, 5.0, -42.0, -18.0, f, 3.2),
        TIMBER,
        &[
            glass(-40.0, -35.0, 0.4, 2.6),
            window(-31.2, -29.2),
            window(-28.4, -26.4),
            window(-24.0, -22.0),
            window(-21.2, -19.2),
        ],
    );
    s.wall(
        ext(true, -5.0, -42.0, -18.0, f, 3.2),
        TIMBER,
        &[window(-30.0, -28.0), window(-22.5, -20.5)],
    );
    s.wall(
        ext(false, -42.0, -5.0, 5.0, f, 3.2),
        TIMBER,
        &[window(-1.0, 1.0)],
    );
    s.wall(
        ext(false, -18.0, -5.0, 5.0, f, 3.2),
        TIMBER,
        &[open(-0.6, 0.6, 0.0, 2.2)],
    );
    s.solid(vec3(-41.85, V, -4.85), vec3(-18.15, y, 4.85), OAK);
    s.ring(
        vec3(-42.0, f - 0.3, -5.0),
        vec3(-18.0, f, 5.0),
        vec3(-37.8, 0.0, -4.85),
        vec3(-32.6, 0.0, -3.1),
        Skin(Mat::Wood, 0xb08a5e),
    );
    s.solid(vec3(-42.0, f + 2.9, -5.0), vec3(-18.0, f + 3.2, 5.0), PLY);
    s.stairs(vec3(-33.0, y, -3.95), Vec3::NEG_X, 1.6, 16, OAK);
    s.solid(vec3(-37.8, f, -3.1), vec3(-32.6, f + 1.0, -3.02), WALNUT);
    for d in [Vec3::Z, Vec3::NEG_Z] {
        s.slope(
            vec3(-30.0, V + 12.8, 0.0),
            d,
            0.8727,
            vec3(25.2, 0.25, 8.72),
            Skin(Mat::Metal, 0x3e5560),
        );
    }
    for x in [-41.85, -18.15] {
        gable(s, vec3(x, V + 6.45, 0.0), Vec3::Z, (4.9, 5.9), 8, TIMBER);
    }
    // Upstairs: a landing, then four rooms off a middle corridor.
    let int = |along_x, at, a, b| Run {
        along_x,
        at,
        a,
        b,
        y: f,
        h: 2.9,
        t: 0.12,
    };
    s.wall(
        int(false, -32.4, -4.85, 4.85),
        PLASTER,
        &[open(-0.74, 0.74, 0.0, 2.3)],
    );
    s.wall(
        int(true, -0.8, -32.4, -18.15),
        PLASTER,
        &[door(-30.6), door(-23.4)],
    );
    s.wall(
        int(true, 0.8, -32.4, -18.15),
        PLASTER,
        &[door(-28.2), door(-21.0)],
    );
    s.wall(int(false, -25.2, -4.85, -0.8), PLASTER, &[]);
    s.wall(int(false, -25.2, 0.8, 4.85), PLASTER, &[]);
    for (x, z, arc) in [
        (-30.6, -0.8, -1.5),
        (-23.4, -0.8, -1.5),
        (-28.2, 0.8, 1.5),
        (-21.0, 0.8, 1.5),
    ] {
        s.swing("Door", spot(x, f, z, NORTH), arc, LEAF, OAK);
    }
    s.swing(
        "Deck door",
        spot(-18.0, f, -0.6, EAST),
        -1.5,
        vec3(1.2, 2.18, 0.04),
        Skin(Mat::Glass, 0xa9d3da),
    );
    s.swing(
        "Hotel door",
        spot(-25.2, V, 5.0, NORTH),
        1.5,
        vec3(1.0, 2.38, 0.05),
        WALNUT,
    );
    s.ajar();
    s.swing(
        "Hotel door",
        spot(-23.2, V, 5.0, SOUTH),
        -1.5,
        vec3(1.0, 2.38, 0.05),
        WALNUT,
    );
    s.swing(
        "Back door",
        spot(-31.0, V, -5.0, NORTH),
        1.5,
        vec3(1.0, 2.18, 0.05),
        WALNUT,
    );
    terrace(s, y, f);
    lounge(s, y, f);
    rooms(s, f);
}

/// The covered terrace where play starts, and the sun deck on its roof.
fn terrace(s: &mut Site, y: f32, f: f32) {
    let deck = Skin(Mat::Wood, 0x7a5a40);
    s.solid(vec3(-18.0, V, -4.2), vec3(-11.0, y, 4.2), deck);
    s.solid(vec3(-18.0, f - 0.3, -4.2), vec3(-11.0, f, 4.2), deck);
    for z in [-4.1, 3.9] {
        s.solid(vec3(-11.3, y, z), vec3(-11.1, f - 0.3, z + 0.2), TIMBER);
    }
    for z in [-4.2, 4.12] {
        s.solid(vec3(-18.0, f, z), vec3(-11.0, f + 1.0, z + 0.08), TIMBER);
    }
    s.solid(vec3(-11.08, f, -4.2), vec3(-11.0, f + 1.0, 4.2), GLASS);
    // A hot tub to float in, a fire bowl, somewhere to sit.
    s.basin(
        vec3(-13.6, y, -4.0),
        vec3(-11.6, y + 0.7, -2.0),
        0.12,
        TIMBER,
    );
    s.solid(vec3(-12.7, y, 2.2), vec3(-11.9, y + 0.4, 3.0), IRON);
    s.trim(
        vec3(-12.5, y + 0.4, 2.4),
        vec3(-12.1, y + 0.62, 2.8),
        lit(0xff8a3a),
    );
    s.light(vec3(-12.3, y + 1.0, 2.6), EMBER, 6.0, 1.2, 0);
    s.lamp(vec3(-14.5, f - 0.31, 0.0), WARM, 1.3, 0);
    s.loose(
        "Terrace table",
        spot(-16.2, y, 2.8, NORTH),
        9.0,
        table(0.8, 0.8, 0.74, STEEL),
    );
    s.loose("Chair", spot(-16.2, y, 2.05, SOUTH), 5.0, chair(TIMBER));
    s.loose("Chair", spot(-16.2, y, 3.55, NORTH), 5.0, chair(TIMBER));
    for x in [-16.4, -16.0] {
        s.item(
            "Mug",
            vec3(x, y + 0.74, 2.8),
            vec3(0.09, 0.1, 0.09),
            Skin(Mat::Plastic, 0xe4572e),
        );
    }
    s.fixed(spot(-16.4, y, -3.4, NORTH), bench(1.8, OAK));
    s.loose("Deck chair", spot(-15.0, f, -2.0, EAST), 5.0, chair(SIGNAL));
    s.loose("Deck chair", spot(-15.0, f, 2.0, EAST), 5.0, chair(SIGNAL));
    s.loose(
        "Side table",
        spot(-15.0, f, 0.0, NORTH),
        6.0,
        table(0.5, 0.5, 0.5, STEEL),
    );
    s.fragile(
        "Glass",
        vec3(-15.0, f + 0.5, 0.0),
        vec3(0.07, 0.13, 0.07),
        GLASS,
    );
}

/// Ground floor: hearth and sofas west, dining south, bar and reception north.
fn lounge(s: &mut Site, y: f32, f: f32) {
    s.solid(vec3(-41.85, y, -1.2), vec3(-41.1, f - 0.3, 1.2), STONE);
    s.solid(vec3(-41.1, y, -1.0), vec3(-40.6, y + 0.12, 1.0), STONE);
    s.trim(
        vec3(-41.1, y + 0.15, -0.6),
        vec3(-41.06, y + 1.0, 0.6),
        DARK,
    );
    s.trim(
        vec3(-41.06, y + 0.15, -0.35),
        vec3(-41.0, y + 0.5, 0.35),
        lit(0xff8a3a),
    );
    s.light(vec3(-40.5, y + 0.6, 0.0), EMBER, 7.0, 1.4, 0);
    s.trim(
        vec3(-40.4, y, -1.5),
        vec3(-36.0, y + 0.012, 1.5),
        Skin(Mat::Carpet, 0x7a2f2a),
    );
    let wool = Skin(Mat::Fabric, 0x4a5d52);
    s.loose("Sofa", spot(-38.6, y, 2.2, NORTH), 36.0, sofa(2.2, wool));
    s.loose("Sofa", spot(-38.6, y, -2.2, SOUTH), 36.0, sofa(2.2, wool));
    s.loose(
        "Armchair",
        spot(-36.4, y, 0.0, WEST),
        16.0,
        sofa(0.95, Skin(Mat::Leather, 0x7a4a2c)),
    );
    s.loose(
        "Coffee table",
        spot(-38.6, y, 0.0, NORTH),
        12.0,
        table(1.2, 0.6, 0.4, WALNUT),
    );
    s.item(
        "Mug",
        vec3(-38.95, y + 0.4, 0.1),
        vec3(0.09, 0.1, 0.09),
        WHITE,
    );
    s.item(
        "Board game",
        vec3(-38.4, y + 0.4, 0.0),
        vec3(0.3, 0.04, 0.3),
        Skin(Mat::Paper, 0x2f5d62),
    );
    s.loose("Plant", spot(-40.9, y, 4.0, NORTH), 7.0, plant(1.5));
    for x in [-34.0, -29.0] {
        s.loose(
            "Dining table",
            spot(x, y, 3.2, NORTH),
            16.0,
            table(1.2, 0.8, 0.74, OAK),
        );
        s.loose("Chair", spot(x, y, 2.45, SOUTH), 5.0, chair(WALNUT));
        s.loose("Chair", spot(x, y, 3.95, NORTH), 5.0, chair(WALNUT));
        s.fragile(
            "Candle glass",
            vec3(x, y + 0.74, 3.2),
            vec3(0.08, 0.12, 0.08),
            Skin(Mat::Glass, 0xd6a04a),
        );
    }
    // Bar: a wall of bottles behind a counter.
    s.fixed(
        spot(-26.2, y, -4.68, SOUTH),
        shelf(3.0, 2.0, 0.3, 4, WALNUT),
    );
    for k in 1..=3 {
        for j in 0..4 {
            let at = vec3(-27.25 + j as f32 * 0.7, y + rest(2.0, 4, k), -4.68);
            let tint = if (j + k) % 2 == 0 { 0x9c5a2a } else { 0x3f7a55 };
            s.fragile("Bottle", at, vec3(0.07, 0.27, 0.07), Skin(Mat::Glass, tint));
        }
    }
    s.solid(vec3(-28.0, y, -3.3), vec3(-24.4, y + 1.05, -2.7), WALNUT);
    for x in [-27.3, -26.2, -25.1] {
        s.loose(
            "Bar stool",
            spot(x, y, -2.2, NORTH),
            4.0,
            stool(0.72, Skin(Mat::Leather, 0x3a2a22)),
        );
    }
    for x in [-27.0, -25.4] {
        s.fragile(
            "Glass",
            vec3(x, y + 1.05, -3.0),
            vec3(0.07, 0.13, 0.07),
            GLASS,
        );
    }
    // Reception: desk, key rack, the rack for guests' skis.
    s.solid(vec3(-23.0, y, -3.5), vec3(-19.4, y + 1.05, -2.8), OAK);
    s.fixed(spot(-21.2, y, -4.68, SOUTH), shelf(2.4, 1.9, 0.3, 4, OAK));
    for j in 0..4 {
        s.item(
            "Room key",
            vec3(-22.0 + j as f32 * 0.5, y + rest(1.9, 4, 2), -4.68),
            vec3(0.04, 0.1, 0.02),
            Skin(Mat::Metal, 0xc9a24a),
        );
    }
    s.item(
        "Desk bell",
        vec3(-22.4, y + 1.05, -3.15),
        vec3(0.1, 0.07, 0.1),
        Skin(Mat::Metal, 0xc9a24a),
    );
    s.item(
        "Guest ledger",
        vec3(-21.2, y + 1.05, -3.15),
        vec3(0.3, 0.03, 0.22),
        Skin(Mat::Paper, 0x5a2f2a),
    );
    s.item(
        "Brochures",
        vec3(-20.0, y + 1.05, -3.15),
        vec3(0.2, 0.12, 0.14),
        Skin(Mat::Paper, 0xdfe6e4),
    );
    s.solid(vec3(-18.45, y, 2.2), vec3(-18.15, y + 0.4, 4.4), TIMBER);
    for (z, color) in [
        (2.5, 0xc4281c),
        (3.0, 0x2a5fb0),
        (3.5, 0xe0b23a),
        (4.0, 0x2f8f8c),
    ] {
        s.item(
            "Skis",
            vec3(-18.3, y + 0.4, z),
            vec3(0.1, 1.7, 0.12),
            Skin(Mat::Plastic, color),
        );
    }
    for (x, z) in [(-38.5, 0.0), (-30.0, 0.8), (-21.5, 0.0)] {
        s.lamp(vec3(x, f - 0.31, z), WARM, 1.5, 1);
    }
    s.switch(spot(-25.6, V + 1.3, 4.85, NORTH), 1);
}

/// First floor: reading landing, two bedrooms, a suite and the linen store.
fn rooms(s: &mut Site, f: f32) {
    let top = f + 2.89;
    s.lamp(vec3(-38.0, top, 1.5), WARM, 1.3, 0);
    s.lamp(vec3(-25.0, top, 0.0), WARM, 1.0, 0);
    s.fixed(spot(-41.68, f, 2.5, EAST), shelf(2.0, 1.8, 0.34, 4, OAK));
    s.books(vec3(-41.69, f + rest(1.8, 4, 1), 1.8), 6, true);
    s.fragile(
        "Vase",
        vec3(-41.69, f + rest(1.8, 4, 2), 3.0),
        vec3(0.14, 0.28, 0.14),
        Skin(Mat::Glass, 0x5a8fc4),
    );
    s.loose(
        "Armchair",
        spot(-39.8, f, 3.6, NORTH),
        16.0,
        sofa(0.95, Skin(Mat::Fabric, 0x8a4b5a)),
    );
    s.loose("Plant", spot(-33.2, f, 4.2, NORTH), 7.0, plant(1.3));
    // Room 1, north-west.
    s.fixed(
        spot(-27.0, f, -3.82, SOUTH),
        bed(WALNUT, Skin(Mat::Fabric, 0x52616b)),
    );
    s.nightstand(spot(-25.9, f, -4.62, SOUTH));
    s.fragile(
        "Bedside lamp",
        vec3(-25.9, f + 0.5, -4.62),
        vec3(0.16, 0.3, 0.16),
        lit(WARM),
    );
    s.cupboard(spot(-32.05, f, -3.0, EAST), vec3(1.4, 2.1, 0.55), 3, 2, OAK);
    s.loose(
        "Desk",
        spot(-29.0, f, -4.5, NORTH),
        14.0,
        table(1.2, 0.6, 0.74, OAK),
    );
    s.loose("Chair", spot(-29.0, f, -3.85, NORTH), 5.0, chair(WALNUT));
    s.item(
        "Guidebook",
        vec3(-29.0, f + 0.74, -4.5),
        vec3(0.16, 0.03, 0.22),
        Skin(Mat::Paper, 0xc4472e),
    );
    s.item(
        "Suitcase",
        vec3(-26.6, f, -1.7),
        vec3(0.7, 0.45, 0.25),
        Skin(Mat::Leather, 0x6b4a32),
    );
    s.lamp(vec3(-28.8, top, -2.9), WARM, 1.3, 2);
    s.switch(spot(-29.3, f + 1.25, -0.86, NORTH), 2);
    // Room 2, south-west.
    s.fixed(
        spot(-31.3, f, 3.4, EAST),
        bed(OAK, Skin(Mat::Fabric, 0xa5482f)),
    );
    s.nightstand(spot(-32.1, f, 2.1, EAST));
    s.cupboard(spot(-25.55, f, 3.4, WEST), vec3(1.4, 2.1, 0.55), 3, 2, OAK);
    s.item(
        "Ski boots",
        vec3(-29.0, f, 4.4),
        vec3(0.3, 0.32, 0.34),
        Skin(Mat::Plastic, 0x31394a),
    );
    s.lamp(vec3(-28.8, top, 2.9), WARM, 1.3, 3);
    s.switch(spot(-27.0, f + 1.25, 0.86, SOUTH), 3);
    // Linen and ski store, north-east.
    s.fixed(spot(-18.36, f, -3.0, WEST), shelf(2.6, 2.0, 0.4, 4, STEEL));
    let linen = Skin(Mat::Fabric, 0xe6dfd0);
    s.item(
        "Linen box",
        vec3(-18.36, f + rest(2.0, 4, 0), -3.0),
        vec3(0.3, 0.3, 0.5),
        Skin(Mat::Paper, 0xb8a888),
    );
    s.item(
        "Folded towels",
        vec3(-18.36, f + rest(2.0, 4, 1), -3.8),
        vec3(0.3, 0.14, 0.4),
        linen,
    );
    s.item(
        "Blanket",
        vec3(-18.36, f + rest(2.0, 4, 1), -2.5),
        vec3(0.3, 0.16, 0.5),
        Skin(Mat::Fabric, 0xc9a66b),
    );
    s.item(
        "Helmet",
        vec3(-18.36, f + rest(2.0, 4, 2), -2.4),
        vec3(0.24, 0.2, 0.28),
        Skin(Mat::Plastic, 0xf06a2c),
    );
    let wood = Skin(Mat::Wood, 0xa98455);
    s.loose(
        "Crate",
        spot(-24.3, f, -4.2, NORTH),
        14.0,
        crate_box(0.6, wood),
    );
    s.loose(
        "Crate",
        spot(-24.3, f + 0.6, -4.2, NORTH),
        10.0,
        crate_box(0.5, wood),
    );
    s.lamp(vec3(-21.8, top, -2.9), COOL, 1.2, 4);
    s.switch(spot(-22.1, f + 1.25, -0.86, NORTH), 4);
    // The suite, south-east.
    s.fixed(
        spot(-19.2, f, 3.3, WEST),
        bed(WALNUT, Skin(Mat::Fabric, 0x3f5d63)),
    );
    s.nightstand(spot(-18.4, f, 2.0, WEST));
    s.loose(
        "Desk",
        spot(-23.6, f, 4.5, SOUTH),
        14.0,
        table(1.2, 0.6, 0.74, OAK),
    );
    s.loose("Chair", spot(-23.6, f, 3.85, SOUTH), 5.0, chair(WALNUT));
    s.item(
        "Laptop",
        vec3(-23.6, f + 0.74, 4.5),
        vec3(0.32, 0.02, 0.22),
        STEEL,
    );
    s.loose("Plant", spot(-24.6, f, 1.5, NORTH), 7.0, plant(1.1));
    s.lamp(vec3(-21.6, top, 2.9), WARM, 1.3, 5);
    s.switch(spot(-21.4, f + 1.25, 0.86, SOUTH), 5);
}

/// A-frame shell centred on `x`: 60 degree roof faces from the ridge to
/// knee walls, glazed gables north and south. Returns its floor height.
fn chalet(s: &mut Site, x: f32, roof: Skin, group: u16) -> f32 {
    let y = V + 0.05;
    s.solid(vec3(x - 3.8, V, 13.1), vec3(x + 3.8, y, 20.9), PLY);
    for side in [Vec3::X, Vec3::NEG_X] {
        s.slope(
            vec3(x, V + 8.52, 17.0),
            side,
            PI / 3.0,
            vec3(9.0, 0.2, 8.8),
            roof,
        );
        s.solid(
            vec3(x, V, 13.0) + side * 3.8,
            vec3(x, V + 1.2, 21.0) + side * 4.0,
            TIMBER,
        );
        for z in [13.0, 21.0] {
            s.solid(
                vec3(x, V, z - 0.1) + side * 3.3,
                vec3(x, V + 1.2, z + 0.1) + side * 4.0,
                TIMBER,
            );
            s.solid(
                vec3(x, V + 1.2, z - 0.1) + side * 3.3,
                vec3(x, V + 1.8, z + 0.1) + side * 3.65,
                TIMBER,
            );
        }
    }
    let band = |at| Run {
        along_x: true,
        at,
        a: x - 3.3,
        b: x + 3.3,
        y: V,
        h: 2.4,
        t: 0.2,
    };
    s.wall(
        band(13.0),
        TIMBER,
        &[door(x - 2.6), glass(x - 0.6, x + 2.8, 0.6, 2.2)],
    );
    s.wall(
        band(21.0),
        TIMBER,
        &[
            glass(x - 2.8, x + 0.4, 0.4, 2.3),
            open(x + 1.4, x + 2.4, 0.0, 2.15),
        ],
    );
    for z in [13.0, 21.0] {
        gable(s, vec3(x, V + 2.4, z), Vec3::X, (3.25, 5.6), 6, TIMBER);
    }
    s.swing("Chalet door", spot(x - 2.6, V, 13.0, NORTH), 1.5, LEAF, RED);
    s.swing(
        "Chalet door",
        spot(x + 1.4, V, 21.0, NORTH),
        -1.5,
        LEAF,
        RED,
    );
    s.trim(
        vec3(x - 0.01, y + 3.2, 16.99),
        vec3(x + 0.01, y + 7.9, 17.01),
        IRON,
    );
    s.lamp(vec3(x, y + 3.2, 17.0), WARM, 1.5, group);
    s.switch(spot(x - 2.95, V + 1.3, 13.1, SOUTH), group);
    y
}

pub(super) fn chalets(s: &mut Site) {
    // The hytte: stove, sofa, bed under the lake window, a kitchen under the eave.
    let x = -27.0;
    let y = chalet(s, x, Skin(Mat::Metal, 0x7d3028), 6);
    stove(s, vec3(x + 2.5, y, 17.0));
    s.trim(
        vec3(x + 2.44, y + 0.9, 16.94),
        vec3(x + 2.56, y + 3.6, 17.06),
        IRON,
    );
    s.trim(
        vec3(x - 2.4, y, 15.8),
        vec3(x + 1.2, y + 0.012, 18.2),
        Skin(Mat::Carpet, 0x8a6a4a),
    );
    s.loose(
        "Sofa",
        spot(x - 1.4, y, 17.0, EAST),
        30.0,
        sofa(1.9, Skin(Mat::Fabric, 0x4f6b4a)),
    );
    s.loose(
        "Coffee table",
        spot(x + 0.3, y, 17.0, EAST),
        10.0,
        table(1.0, 0.55, 0.4, OAK),
    );
    s.item(
        "Mug",
        vec3(x + 0.3, y + 0.4, 16.8),
        vec3(0.09, 0.1, 0.09),
        WHITE,
    );
    s.fixed(
        spot(x - 2.7, y, 19.6, NORTH),
        bed(OAK, Skin(Mat::Fabric, 0xb0483a)),
    );
    let pale = Skin(Mat::Wood, 0xd9d4c7);
    for z in [14.2, 14.8, 15.4] {
        s.cupboard(spot(x + 3.45, y, z, WEST), vec3(0.6, 0.88, 0.6), 2, 1, pale);
    }
    s.solid(
        vec3(x + 3.13, y + 0.88, 13.9),
        vec3(x + 3.76, y + 0.92, 15.7),
        Skin(Mat::Stone, 0x3a3c3f),
    );
    s.item(
        "Kettle",
        vec3(x + 3.45, y + 0.92, 14.2),
        vec3(0.16, 0.2, 0.16),
        STEEL,
    );
    s.item(
        "Mug",
        vec3(x + 3.45, y + 0.92, 15.0),
        vec3(0.09, 0.1, 0.09),
        Skin(Mat::Plastic, 0x3f78c4),
    );
    s.loose(
        "Table",
        spot(x + 1.2, y, 14.7, NORTH),
        12.0,
        table(1.0, 0.7, 0.74, OAK),
    );
    s.loose("Chair", spot(x + 1.2, y, 15.45, NORTH), 5.0, chair(TIMBER));
    s.loose("Chair", spot(x + 0.3, y, 14.7, EAST), 5.0, chair(TIMBER));
    s.fixed(spot(x - 1.1, y, 13.27, SOUTH), shelf(0.8, 1.6, 0.3, 3, OAK));
    s.books(vec3(x - 1.4, y + rest(1.6, 3, 1), 13.27), 5, false);
    s.fragile(
        "Lantern",
        vec3(x - 1.1, y + rest(1.6, 3, 2), 13.27),
        vec3(0.14, 0.24, 0.14),
        Skin(Mat::Glass, 0xd6a04a),
    );

    // The bunkhouse: two beds, a table, the gear of whoever is out skiing.
    let x = -13.0;
    let y = chalet(s, x, Skin(Mat::Metal, 0x2f4a3e), 7);
    s.fixed(
        spot(x - 2.7, y, 19.6, NORTH),
        bed(OAK, Skin(Mat::Fabric, 0x39506b)),
    );
    s.fixed(
        spot(x + 2.7, y, 15.4, SOUTH),
        bed(OAK, Skin(Mat::Fabric, 0xc79a3a)),
    );
    s.fixed(spot(x, y, 17.0, NORTH), table(1.4, 0.8, 0.74, PLY));
    for (dx, z) in [(-0.5, 16.3), (0.5, 16.3), (0.0, 17.75)] {
        s.loose("Stool", spot(x + dx, y, z, NORTH), 3.0, stool(0.45, RED));
    }
    s.item(
        "Thermos",
        vec3(x - 0.4, y + 0.74, 17.0),
        vec3(0.09, 0.26, 0.09),
        STEEL,
    );
    s.item(
        "Trail map",
        vec3(x + 0.2, y + 0.74, 17.0),
        vec3(0.4, 0.012, 0.3),
        Skin(Mat::Paper, 0xd9c9a1),
    );
    s.fragile(
        "Lantern",
        vec3(x + 0.55, y + 0.74, 17.2),
        vec3(0.14, 0.24, 0.14),
        Skin(Mat::Glass, 0xd6a04a),
    );
    s.loose(
        "Crate",
        spot(x - 2.95, y, 14.3, NORTH),
        14.0,
        crate_box(0.6, Skin(Mat::Wood, 0xa98455)),
    );
    for (dx, color) in [(0.4, 0x2f8f8c), (0.9, 0xe4572e)] {
        s.item(
            "Snowboard",
            vec3(x + dx, y, 20.7),
            vec3(0.28, 1.5, 0.05),
            Skin(Mat::Plastic, color),
        );
    }
    for dx in [-1.2, -0.8] {
        s.item(
            "Ski boots",
            vec3(x + dx, y, 14.0),
            vec3(0.3, 0.32, 0.34),
            Skin(Mat::Plastic, 0x31394a),
        );
    }

    // The cafe: counter along the west eave, two tables, a sofa at the window.
    let x = 13.0;
    let y = chalet(s, x, Skin(Mat::Metal, 0x7d3028), 8);
    s.solid(vec3(x - 3.0, y, 15.2), vec3(x - 2.3, y + 1.05, 19.2), OAK);
    s.item(
        "Till",
        vec3(x - 2.65, y + 1.05, 15.6),
        vec3(0.3, 0.2, 0.3),
        IRON,
    );
    for z in [16.6, 17.5] {
        s.fragile(
            "Cake stand",
            vec3(x - 2.65, y + 1.05, z),
            vec3(0.3, 0.18, 0.3),
            Skin(Mat::Glass, 0xe9d7c4),
        );
    }
    s.item(
        "Espresso machine",
        vec3(x - 2.65, y + 1.05, 18.6),
        vec3(0.4, 0.4, 0.5),
        STEEL,
    );
    for (dx, z) in [(0.4, 15.0), (1.6, 18.2)] {
        s.loose(
            "Cafe table",
            spot(x + dx, y, z, NORTH),
            10.0,
            table(0.8, 0.8, 0.74, OAK),
        );
        s.loose("Chair", spot(x + dx, y, z - 0.75, SOUTH), 5.0, chair(RED));
        s.loose("Chair", spot(x + dx, y, z + 0.75, NORTH), 5.0, chair(RED));
        s.fragile(
            "Cup",
            vec3(x + dx, y + 0.74, z),
            vec3(0.09, 0.08, 0.09),
            WHITE,
        );
    }
    s.loose(
        "Sofa",
        spot(x - 0.6, y, 20.3, NORTH),
        28.0,
        sofa(1.8, Skin(Mat::Leather, 0x5a3a2a)),
    );
}

/// Ski hire under a mono-pitch roof you can walk.
pub(super) fn shop(s: &mut Site) {
    let y = V + 0.05;
    let clad = Skin(Mat::Metal, 0x3b4248);
    let run = |along_x, at, a, b, h| Run {
        along_x,
        at,
        a,
        b,
        y: V,
        h,
        t: 0.24,
    };
    s.wall(
        run(true, 13.0, 23.0, 35.0, 4.45),
        clad,
        &[
            glass(23.6, 27.4, 0.3, 2.8),
            open(28.0, 30.0, 0.0, 2.4),
            glass(30.6, 34.4, 0.3, 2.8),
        ],
    );
    s.wall(
        run(true, 21.0, 23.0, 35.0, 2.85),
        clad,
        &[window(24.5, 27.5), door(31.0)],
    );
    for x in [23.0, 35.0] {
        s.wall(run(false, x, 13.0, 21.0, 2.85), clad, &[]);
        for i in 0..3 {
            let z = 13.0 + i as f32 * 2.0;
            s.solid(
                vec3(x - 0.12, V + 2.85, z),
                vec3(x + 0.12, V + 4.05 - i as f32 * 0.4, z + 2.0),
                clad,
            );
        }
    }
    ramp(
        s,
        vec3(29.0, V + 4.75, 12.6),
        Vec3::Z,
        (8.8, 1.76),
        (12.6, 0.2),
        shade(SNOW, 0.95),
    );
    s.solid(
        vec3(23.12, V, 13.12),
        vec3(34.88, y, 20.88),
        Skin(Mat::Rubber, 0x4f5a5c),
    );
    panel(
        s,
        "Shop door",
        spot(28.0, V, 12.84, NORTH),
        (2.0, 2.38),
        Vec3::X * 1.9,
        GLASS,
    );
    s.ajar();
    s.swing("Door", spot(31.0, V, 21.0, NORTH), -1.5, LEAF, clad);
    s.trim(
        vec3(24.0, V + 3.2, 12.84),
        vec3(34.0, V + 3.7, 12.87),
        lit(0x7fd6ff),
    );
    s.light(vec3(29.0, V + 3.0, 12.0), 0x9fdcff, 7.0, 1.0, 0);
    // Hire skis along the west wall, boots along the east.
    s.solid(vec3(23.12, y, 14.0), vec3(23.5, y + 0.3, 20.0), TIMBER);
    for (i, color) in [
        0xc4281c, 0x2a5fb0, 0xe0b23a, 0x2f8f8c, 0xeeece6, 0x31394a, 0xf06a2c, 0x6b7f4e,
    ]
    .into_iter()
    .enumerate()
    {
        let at = vec3(23.32, y + 0.3, 14.4 + i as f32 * 0.7);
        if i % 3 == 2 {
            s.item(
                "Snowboard",
                at,
                vec3(0.06, 1.5, 0.28),
                Skin(Mat::Plastic, color),
            );
        } else {
            s.item("Skis", at, vec3(0.1, 1.7, 0.12), Skin(Mat::Plastic, color));
        }
    }
    s.fixed(spot(34.66, y, 15.0, WEST), shelf(2.6, 1.8, 0.4, 3, PLY));
    for k in 0..3 {
        for j in 0..3 {
            let tint = if (j + k) % 2 == 0 { 0x31394a } else { 0xb3261e };
            s.item(
                "Ski boots",
                vec3(34.66, y + rest(1.8, 3, k), 14.2 + j as f32 * 0.8),
                vec3(0.28, 0.3, 0.3),
                Skin(Mat::Plastic, tint),
            );
        }
    }
    s.solid(vec3(30.6, y, 16.2), vec3(33.4, y + 1.0, 16.9), OAK);
    s.item(
        "Till",
        vec3(33.0, y + 1.0, 16.55),
        vec3(0.3, 0.2, 0.3),
        IRON,
    );
    s.item(
        "Wax block",
        vec3(31.2, y + 1.0, 16.55),
        vec3(0.1, 0.05, 0.07),
        Skin(Mat::Plastic, 0xe0b23a),
    );
    s.fixed(spot(26.0, y, 20.4, SOUTH), table(2.2, 0.7, 0.9, STEEL));
    s.item(
        "Wax iron",
        vec3(25.4, y + 0.9, 20.4),
        vec3(0.12, 0.12, 0.22),
        IRON,
    );
    s.item(
        "Edge file",
        vec3(26.0, y + 0.9, 20.5),
        vec3(0.3, 0.02, 0.04),
        STEEL,
    );
    s.loose(
        "Display table",
        spot(26.4, y, 16.0, NORTH),
        12.0,
        table(1.2, 0.8, 0.6, PLY),
    );
    for (x, color) in [(26.1, 0xf06a2c), (26.7, 0x2f8f8c)] {
        s.item(
            "Goggles",
            vec3(x, y + 0.6, 16.0),
            vec3(0.18, 0.09, 0.1),
            Skin(Mat::Plastic, color),
        );
    }
    s.loose(
        "Crate",
        spot(33.9, y, 19.9, NORTH),
        14.0,
        crate_box(0.6, Skin(Mat::Wood, 0xa98455)),
    );
    for x in [26.5, 31.5] {
        s.lamp(vec3(x, V + 2.9, 17.0), COOL, 1.5, 9);
    }
    s.switch(spot(30.3, V + 1.3, 13.12, SOUTH), 9);
}

/// Waiting room and ticket office under a roof low enough to land on,
/// and the railcar standing at the platform.
pub(super) fn station(s: &mut Site) {
    let run = |along_x, at, a, b| Run {
        along_x,
        at,
        a,
        b,
        y: 0.0,
        h: 3.0,
        t: 0.24,
    };
    s.wall(
        run(true, 38.6, -22.0, -6.0),
        RED,
        &[
            glass(-21.2, -18.2, 0.9, 2.3),
            open(-15.0, -13.0, 0.0, 2.3),
            glass(-12.0, -7.0, 0.6, 2.5),
        ],
    );
    s.wall(run(true, 34.6, -22.0, -6.0), RED, &[]);
    s.wall(run(false, -22.0, 34.6, 38.6), RED, &[door(36.0)]);
    s.wall(
        run(false, -6.0, 34.6, 38.6),
        RED,
        &[open(35.6, 37.6, 0.0, 2.3)],
    );
    s.wall(
        Run {
            t: 0.12,
            ..run(false, -16.0, 34.6, 38.6)
        },
        PLASTER,
        &[door(36.4)],
    );
    s.solid(
        vec3(-21.88, 0.0, 34.72),
        vec3(-6.12, 0.05, 38.48),
        Skin(Mat::Tile, 0xb9b2a4),
    );
    s.solid(vec3(-22.0, 3.0, 34.6), vec3(-6.0, 3.2, 38.6), PLY);
    for d in [Vec3::Z, Vec3::NEG_Z] {
        s.slope(
            vec3(-14.0, 4.75, 36.6),
            d,
            PI / 6.0,
            vec3(17.2, 0.2, 3.0),
            Skin(Mat::Metal, 0x3e5560),
        );
    }
    for x in [-21.9, -6.1] {
        gable(s, vec3(x, 3.2, 36.6), Vec3::Z, (2.0, 1.25), 4, RED);
    }
    s.swing(
        "Office door",
        spot(-22.0, 0.0, 36.0, EAST),
        -1.5,
        LEAF,
        WALNUT,
    );
    s.swing("Door", spot(-16.0, 0.0, 36.4, EAST), -1.5, LEAF, OAK);
    s.fixed(spot(-10.0, 0.05, 35.0, SOUTH), bench(2.4, OAK));
    s.item(
        "Thermos",
        vec3(-10.6, 0.5, 35.0),
        vec3(0.09, 0.26, 0.09),
        STEEL,
    );
    s.item(
        "Suitcase",
        vec3(-8.2, 0.05, 35.4),
        vec3(0.7, 0.45, 0.25),
        Skin(Mat::Leather, 0x39506b),
    );
    s.solid(vec3(-15.8, 0.05, 34.75), vec3(-14.9, 1.9, 35.4), SIGNAL);
    s.trim(vec3(-15.7, 0.6, 35.4), vec3(-15.0, 1.7, 35.41), lit(COOL));
    s.trim(
        vec3(-9.0, 1.2, 34.73),
        vec3(-7.0, 2.2, 34.74),
        Skin(Mat::Paper, 0xe9e2cf),
    );
    s.loose(
        "Desk",
        spot(-19.7, 0.05, 37.9, SOUTH),
        14.0,
        table(1.6, 0.7, 0.74, OAK),
    );
    s.loose("Chair", spot(-19.7, 0.05, 37.2, SOUTH), 5.0, chair(WALNUT));
    s.item(
        "Ticket punch",
        vec3(-20.1, 0.79, 37.9),
        vec3(0.1, 0.1, 0.16),
        IRON,
    );
    s.item(
        "Cash box",
        vec3(-19.4, 0.79, 37.9),
        vec3(0.3, 0.12, 0.2),
        Skin(Mat::Metal, 0x2f5d8a),
    );
    s.cupboard(
        spot(-18.0, 0.05, 35.0, SOUTH),
        vec3(1.2, 1.9, 0.5),
        3,
        2,
        STEEL,
    );
    s.lamp(vec3(-11.0, 2.99, 36.6), WARM, 1.4, 10);
    s.lamp(vec3(-19.0, 2.99, 36.6), WARM, 1.2, 10);
    s.switch(spot(-16.06, 1.3, 35.9, WEST), 10);

    // The railcar: floor a step above the platform, both doors on its north side.
    let body = Skin(Mat::Metal, 0xa32e2a);
    s.solid(vec3(4.0, 0.0, 42.3), vec3(22.0, 0.5, 44.7), IRON);
    let side = |at| Run {
        along_x: true,
        at,
        a: 4.0,
        b: 22.0,
        y: 0.5,
        h: 2.3,
        t: 0.12,
    };
    s.wall(
        side(42.36),
        body,
        &[
            open(6.0, 7.4, 0.0, 2.0),
            glass(8.2, 12.4, 0.8, 1.9),
            glass(13.6, 17.8, 0.8, 1.9),
            open(18.6, 20.0, 0.0, 2.0),
        ],
    );
    s.wall(
        side(44.64),
        body,
        &[
            glass(5.0, 9.0, 0.8, 1.9),
            glass(10.0, 14.0, 0.8, 1.9),
            glass(15.0, 19.0, 0.8, 1.9),
        ],
    );
    for x in [4.06, 21.94] {
        s.wall(
            Run {
                along_x: false,
                at: x,
                a: 42.3,
                b: 44.7,
                y: 0.5,
                h: 2.3,
                t: 0.12,
            },
            body,
            &[glass(42.8, 44.2, 0.9, 1.9)],
        );
    }
    s.solid(vec3(3.9, 2.8, 42.2), vec3(22.1, 3.0, 44.8), STEEL);
    panel(
        s,
        "Railcar door",
        spot(6.0, 0.5, 42.27, NORTH),
        (1.4, 2.0),
        Vec3::X * 1.3,
        body,
    );
    panel(
        s,
        "Railcar door",
        spot(18.6, 0.5, 42.27, NORTH),
        (1.4, 2.0),
        Vec3::NEG_X * 1.3,
        body,
    );
    s.ajar();
    let seat = Skin(Mat::Fabric, 0x2f5d62);
    for (x, yaw) in [(9.0, EAST), (10.6, WEST), (14.6, EAST), (16.2, WEST)] {
        s.fixed(spot(x, 0.5, 44.05, yaw), sofa(1.0, seat));
    }
    s.item(
        "Backpack",
        vec3(12.6, 0.5, 44.2),
        vec3(0.3, 0.45, 0.2),
        Skin(Mat::Fabric, 0xc4472e),
    );
    s.lamp(vec3(13.0, 2.79, 43.5), WARM, 1.2, 0);
}

/// Sauna on a pier beside the ice hole.
pub(super) fn sauna(s: &mut Site) {
    let tar = Skin(Mat::Wood, 0x3a2c24);
    s.solid(
        vec3(23.0, 0.0, 46.0),
        vec3(29.0, 0.25, 52.0),
        Skin(Mat::Wood, 0x8a6a4a),
    );
    let run = |along_x, at, a, b| Run {
        along_x,
        at,
        a,
        b,
        y: 0.25,
        h: 2.3,
        t: 0.15,
    };
    s.wall(run(true, 46.6, 23.4, 27.0), tar, &[]);
    s.wall(
        run(true, 50.2, 23.4, 27.0),
        tar,
        &[glass(24.6, 25.8, 1.0, 1.7)],
    );
    s.wall(run(false, 23.4, 46.6, 50.2), tar, &[]);
    s.wall(run(false, 27.0, 46.6, 50.2), tar, &[door(47.6)]);
    s.solid(vec3(23.2, 2.55, 46.4), vec3(27.2, 2.75, 50.4), tar);
    s.trim(vec3(23.2, 2.75, 46.4), vec3(27.2, 2.95, 50.4), SNOW);
    s.swing("Sauna door", spot(27.0, 0.25, 47.6, EAST), -1.5, LEAF, PLY);
    s.solid(vec3(23.48, 0.25, 46.68), vec3(24.3, 0.7, 50.12), PLY);
    s.solid(vec3(23.48, 0.7, 46.68), vec3(23.9, 1.15, 50.12), PLY);
    s.solid(vec3(26.2, 0.25, 49.3), vec3(26.8, 0.95, 49.9), IRON);
    s.trim(vec3(26.25, 0.95, 49.35), vec3(26.75, 1.05, 49.85), ROCK);
    s.trim(vec3(26.19, 0.4, 49.4), vec3(26.2, 0.7, 49.8), lit(0xff8a3a));
    s.light(vec3(25.6, 1.4, 49.0), EMBER, 5.0, 1.2, 0);
    s.item("Bucket", vec3(24.1, 0.7, 48.2), vec3(0.26, 0.26, 0.26), OAK);
    s.item("Ladle", vec3(24.1, 0.7, 48.8), vec3(0.08, 0.05, 0.4), OAK);
    s.item(
        "Towels",
        vec3(24.1, 0.7, 47.2),
        vec3(0.3, 0.14, 0.4),
        Skin(Mat::Fabric, 0xe6dfd0),
    );
}

/// Warming hut and radio mast on the summit.
pub(super) fn hut(s: &mut Site) {
    let y = TOP + 0.05;
    let run = |along_x, at, a, b| Run {
        along_x,
        at,
        a,
        b,
        y: TOP,
        h: 2.6,
        t: 0.24,
    };
    s.wall(
        run(true, -55.0, -14.0, -6.0),
        TIMBER,
        &[door(-12.5), glass(-10.5, -7.0, 0.7, 2.2)],
    );
    s.wall(run(true, -60.5, -14.0, -6.0), TIMBER, &[]);
    s.wall(run(false, -14.0, -60.5, -55.0), TIMBER, &[]);
    s.wall(
        run(false, -6.0, -60.5, -55.0),
        TIMBER,
        &[window(-58.6, -57.0)],
    );
    s.solid(vec3(-13.88, TOP, -60.38), vec3(-6.12, y, -55.12), PLY);
    s.solid(
        vec3(-14.4, TOP + 2.6, -60.9),
        vec3(-5.6, TOP + 2.85, -54.6),
        TIMBER,
    );
    s.trim(
        vec3(-14.4, TOP + 2.85, -60.9),
        vec3(-5.6, TOP + 3.1, -54.6),
        SNOW,
    );
    s.swing("Hut door", spot(-12.5, TOP, -55.0, NORTH), -1.5, LEAF, RED);
    stove(s, vec3(-6.6, y, -59.8));
    s.fixed(spot(-10.5, y, -60.0, SOUTH), bench(2.4, OAK));
    s.fixed(spot(-10.5, y, -58.9, NORTH), table(1.8, 0.7, 0.74, OAK));
    for x in [-11.0, -10.0] {
        s.loose("Stool", spot(x, y, -58.1, NORTH), 3.0, stool(0.45, RED));
        s.item(
            "Mug",
            vec3(x, y + 0.74, -58.8),
            vec3(0.09, 0.1, 0.09),
            WHITE,
        );
    }
    s.item(
        "Thermos",
        vec3(-10.5, y + 0.74, -59.0),
        vec3(0.09, 0.26, 0.09),
        STEEL,
    );
    s.item(
        "Radio",
        vec3(-9.9, y + 0.74, -59.05),
        vec3(0.3, 0.18, 0.16),
        Skin(Mat::Plastic, 0xc8553d),
    );
    s.fragile(
        "Lantern",
        vec3(-11.1, y + 0.74, -59.05),
        vec3(0.14, 0.24, 0.14),
        Skin(Mat::Glass, 0xd6a04a),
    );
    s.item(
        "First aid box",
        vec3(-13.4, y, -59.8),
        vec3(0.4, 0.3, 0.25),
        Skin(Mat::Plastic, 0xc4281c),
    );
    s.lamp(vec3(-10.0, TOP + 2.59, -57.5), WARM, 1.4, 12);
    s.switch(spot(-11.2, TOP + 1.3, -55.12, NORTH), 12);
    s.solid(vec3(-30.2, TOP, -58.2), vec3(-29.8, 41.0, -57.8), IRON);
    s.trim(
        vec3(-30.3, 41.0, -58.3),
        vec3(-29.7, 41.3, -57.7),
        lit(0xff3b30),
    );
    s.light(vec3(-30.0, 40.6, -58.0), 0xff3b30, 10.0, 1.0, 0);
}
