//! RESORT out of doors: the mountain, the runs down it, the lift, the
//! forest, the road, the railway and the frozen lake.
//!
//! Everything lies on x -48..46. From north to south: the summit plateau
//! (y 30, z -62..-48), the main slope (27.6 degrees, z -48..-6), the
//! village terrace (y 8, z -6..22), the lower slope (33.7 degrees,
//! z 22..34), the shore with the railway (y 0, z 34..46) and the lake ice
//! (z 46..66). Both slopes are floors: crouch at speed to ski them. The
//! spine east of the lift and the steep roofs are surf.
use super::*;
use crate::room::furnish::*;

/// Village terrace and summit heights.
pub(super) const V: f32 = 8.0;
pub(super) const TOP: f32 = 30.0;
/// Fall of the main slope per metre south.
const FALL: f32 = 22.0 / 42.0;
/// How far the gondolas travel.
const LINE: Vec3 = vec3(0.0, 23.6, -45.0);
const ICE: Skin = Skin(Mat::Tile, 0xa9d4e0);
pub(super) const STONE: Skin = Skin(Mat::Stone, 0x8d9094);

/// Height of the main slope at `z` (-48..-6).
fn piste(z: f32) -> f32 {
    V + (-6.0 - z) * FALL
}

/// Height of the lower slope at `z` (22..34).
fn lower(z: f32) -> f32 {
    (34.0 - z) * (2.0 / 3.0)
}

/// Snow-laden spruce standing on `at`.
fn pine(s: &mut Site, at: Vec3, h: f32) {
    let needle = Skin(Mat::Foliage, 0x2f5a44);
    s.solid(
        at - vec3(0.14, 0.8, 0.14),
        at + vec3(0.14, h * 0.45, 0.14),
        WALNUT,
    );
    for (i, r) in [1.5_f32, 1.1, 0.65].into_iter().enumerate() {
        let y = h * (0.25 + 0.25 * i as f32);
        let lid = y + h * 0.27;
        s.trim(
            at + vec3(-r, y, -r),
            at + vec3(r, lid, r),
            shade(needle, 1.0 + 0.12 * i as f32),
        );
        s.trim(
            at + vec3(-r * 0.8, lid, -r * 0.8),
            at + vec3(r * 0.8, lid + 0.07, r * 0.8),
            SNOW,
        );
    }
}

fn terrain(s: &mut Site) {
    s.solid(vec3(-50.0, -2.0, -64.0), vec3(50.0, -1.2, 68.0), ROCK);
    // The lake: a metre of ice with one hole sawn in it beside the sauna.
    s.ring(
        vec3(-48.0, -1.2, 46.0),
        vec3(48.0, 0.0, 66.0),
        vec3(29.4, 0.0, 48.6),
        vec3(32.2, 0.0, 51.4),
        ICE,
    );
    s.trim(
        vec3(29.4, -1.2, 48.6),
        vec3(32.2, -0.1, 51.4),
        Skin(Mat::Water, 0x2f6f86),
    );
    s.solid(vec3(-48.0, -1.2, 34.0), vec3(48.0, 0.0, 46.0), SNOW);
    ramp(
        s,
        vec3(-5.0, V, 22.0),
        Vec3::Z,
        (12.0, 8.0),
        (86.0, 1.0),
        SNOW,
    );
    // Forty steps from the shore to the village, proud of the snow.
    s.stairs(vec3(0.0, 0.0, 34.0), Vec3::NEG_Z, 4.0, 40, STONE);
    s.solid(vec3(-48.0, 6.6, -6.0), vec3(46.0, V, 12.0), SNOW);
    s.solid(vec3(-48.0, 6.6, 12.0), vec3(38.0, V, 22.0), SNOW);
    ramp(
        s,
        vec3(-1.0, TOP, -48.0),
        Vec3::Z,
        (42.0, 22.0),
        (94.0, 1.2),
        SNOW,
    );
    s.solid(vec3(-48.0, 28.0, -62.0), vec3(46.0, TOP, -48.0), SNOW);
    // Ridges that close the valley; they are mass, not places.
    let crags = [
        (vec3(-56.0, -2.0, -66.0), vec3(54.0, 42.0, -62.0), 0x676c73),
        (vec3(-56.0, -2.0, -62.0), vec3(-48.0, 40.0, -30.0), 0x70757b),
        (vec3(-56.0, -2.0, -30.0), vec3(-48.0, 29.0, 0.0), 0x696e74),
        (vec3(-56.0, -2.0, 0.0), vec3(-48.0, 19.0, 34.0), 0x747980),
        (vec3(-56.0, -2.0, 34.0), vec3(-48.0, 9.0, 69.0), 0x6b7076),
        (vec3(46.0, -2.0, -62.0), vec3(54.0, 41.0, -30.0), 0x6c7177),
        (vec3(46.0, -2.0, -30.0), vec3(54.0, 30.0, 0.0), 0x73787e),
        (vec3(46.0, -2.0, 0.0), vec3(54.0, 20.0, 40.0), 0x686d73),
        (vec3(46.0, -2.0, 40.0), vec3(54.0, 10.0, 69.0), 0x71767c),
        (vec3(-48.0, -2.0, 66.0), vec3(46.0, 6.0, 69.0), 0x6a6f75),
    ];
    for (a, b, color) in crags {
        s.solid(a, b, Skin(Mat::Stone, color));
        s.trim(vec3(a.x, b.y, a.z), vec3(b.x, b.y + 0.3, b.z), SNOW);
    }
}

/// The piste, its kickers and gates, and the surf spine.
fn runs(s: &mut Site) {
    // Kickers: shallow wedges standing two metres proud at the lip.
    for (x, z) in [(-3.0, -34.0), (6.0, -19.0)] {
        s.slope(
            vec3(x, piste(z), z),
            Vec3::Z,
            0.12,
            vec3(7.0, 2.4, 5.0),
            shade(SNOW, 0.93),
        );
    }
    // Slalom gates are flags on sprung poles: skied through, not into.
    for i in 0..6 {
        let z = -42.0 + i as f32 * 6.0;
        let (x, color) = if i % 2 == 0 {
            (-5.0, 0xc4281c)
        } else {
            (5.0, 0x2a5fb0)
        };
        let foot = vec3(x, piste(z), z);
        for dx in [-0.5, 0.5] {
            s.trim(
                foot + vec3(dx - 0.02, -0.2, -0.02),
                foot + vec3(dx + 0.02, 1.5, 0.02),
                IRON,
            );
        }
        s.trim(
            foot + vec3(-0.5, 0.9, -0.01),
            foot + vec3(0.5, 1.4, 0.01),
            Skin(Mat::Fabric, color),
        );
    }
    // Start and finish arches.
    for (z, y) in [(-48.8, TOP), (-5.2, V)] {
        for x in [-9.0, 9.0] {
            s.solid(
                vec3(x - 0.15, y, z - 0.15),
                vec3(x + 0.15, y + 4.2, z + 0.15),
                IRON,
            );
        }
        s.trim(
            vec3(-9.15, y + 3.5, z - 0.08),
            vec3(9.15, y + 4.2, z + 0.08),
            SIGNAL,
        );
    }
    for (x, z) in [(-14.6, -38.0), (14.6, -27.0), (-14.6, -16.0)] {
        mast(s, vec3(x, piste(z), z), 7.0, COOL, 24.0);
    }
    // The spine: two 54 degree ice faces back to back, 38 m long, falling
    // with the mountain from a pad on the summit edge to the village.
    let ice = Skin(Mat::Tile, 0x8fc3d6);
    let (a, b) = (
        vec3(35.0, TOP + 0.6, -45.0),
        vec3(35.0, piste(-10.0) + 5.0, -10.0),
    );
    for side in [Vec3::X, Vec3::NEG_X] {
        chute(s, a, b, side, 0.9425, (6.8, 0.3), ice);
    }
    gable(
        s,
        vec3(35.0, piste(-12.6) - 0.3, -12.6),
        Vec3::X,
        (3.2, 4.4),
        6,
        ROCK,
    );
    s.solid(vec3(33.4, 27.0, -49.0), vec3(36.6, TOP + 0.6, -45.0), ROCK);
    s.stairs(vec3(35.0, TOP, -49.9), Vec3::Z, 3.2, 3, STONE);
    s.trim(
        vec3(33.4, TOP + 0.6, -45.2),
        vec3(36.6, TOP + 0.62, -45.0),
        SIGNAL,
    );
}

/// Two gondolas on parallel cables, one waiting at each end. Each is a
/// lift: it carries whoever stands in it the whole 51 m.
fn lift(s: &mut Site) {
    let red = Skin(Mat::Metal, 0xb5332b);
    for (i, x) in [17.0_f32, 21.0].into_iter().enumerate() {
        let cabin = vec![
            part(vec3(-0.95, -0.12, -1.2), vec3(0.95, 0.0, 1.2), STEEL),
            part(vec3(-0.95, 0.0, -1.2), vec3(-0.89, 1.0, 1.2), red),
            part(vec3(0.89, 0.0, -1.2), vec3(0.95, 1.0, 1.2), red),
            part(vec3(-0.95, 1.0, -1.2), vec3(-0.91, 2.2, 1.2), GLASS),
            part(vec3(0.91, 1.0, -1.2), vec3(0.95, 2.2, 1.2), GLASS),
            part(vec3(-0.95, 2.2, -1.2), vec3(0.95, 2.28, 1.2), red),
            part(
                vec3(-0.89, 0.0, -0.9),
                vec3(-0.5, 0.45, 0.9),
                Skin(Mat::Leather, 0x2c2f33),
            ),
            ghost(vec3(-0.05, 2.28, -0.05), vec3(0.05, 3.45, 0.05), IRON),
            ghost(vec3(-0.3, 2.17, -0.3), vec3(0.3, 2.2, 0.3), lit(WARM)),
        ];
        s.prop(
            "Gondola",
            spot(x, V + 0.4, -4.5, NORTH),
            Kind::Lift(LINE),
            600.0,
            cabin,
        );
        if i == 1 {
            s.ajar();
        }
        beam(
            s,
            vec3(x, V + 2.54, -2.0),
            vec3(x, 36.76, -52.0),
            0.05,
            IRON,
        );
        for (y, z) in [(V + 2.45, -2.0), (36.2, -52.6)] {
            s.trim(
                vec3(x - 0.7, y, z - 0.7),
                vec3(x + 0.7, y + 0.15, z + 0.7),
                SIGNAL,
            );
        }
    }
    // Gantries at both ends, a boarding plinth below and a deck above.
    for (y, top, z) in [(V, V + 3.3, -2.0), (TOP, 36.9, -52.6)] {
        for x in [15.0, 22.6] {
            s.solid(vec3(x, y, z - 0.2), vec3(x + 0.4, top, z + 0.2), SHADOW);
        }
        s.solid(
            vec3(15.0, top - 0.7, z - 0.5),
            vec3(23.0, top, z + 0.5),
            SHADOW,
        );
    }
    s.solid(vec3(15.8, V, -3.3), vec3(22.2, V + 0.25, -1.0), CONCRETE);
    s.solid(vec3(15.5, TOP, -54.5), vec3(22.5, 31.8, -50.75), CONCRETE);
    s.stairs(vec3(19.0, TOP, -57.2), Vec3::Z, 3.0, 9, CONCRETE);
    let rails = [
        (15.5, 15.58, -54.5, -50.75),
        (22.42, 22.5, -54.5, -50.75),
        (15.5, 16.0, -50.83, -50.75),
        (18.0, 20.0, -50.83, -50.75),
        (22.0, 22.5, -50.83, -50.75),
        (15.5, 17.5, -54.5, -54.42),
        (20.5, 22.5, -54.5, -54.42),
    ];
    for (x0, x1, z0, z1) in rails {
        s.solid(vec3(x0, 31.8, z0), vec3(x1, 32.8, z1), STEEL);
    }
    // Towers between the two lines carry the cables over the slope.
    for z in [-20.0, -36.0] {
        let cable = V + 3.85 + (-4.5 - z) * (LINE.y / -LINE.z);
        s.solid(
            vec3(18.8, piste(z) - 1.0, z - 0.2),
            vec3(19.2, cable + 0.4, z + 0.2),
            SHADOW,
        );
        s.trim(
            vec3(16.6, cable + 0.05, z - 0.1),
            vec3(21.4, cable + 0.25, z + 0.1),
            SHADOW,
        );
    }
    mast(s, vec3(23.6, V, -3.6), 4.5, COOL, 14.0);
    mast(s, vec3(14.6, TOP, -52.0), 4.5, COOL, 14.0);
}

fn forest(s: &mut Site) {
    for i in 0..44 {
        let (x, z) = (-45.0 + scatter(i) * 28.0, -46.0 + scatter(i + 97) * 38.0);
        pine(s, vec3(x, piste(z), z), 5.0 + scatter(i + 31) * 3.0);
    }
    for i in 0..14 {
        let x = if i % 2 == 0 {
            24.5 + scatter(i + 200) * 5.0
        } else {
            40.5 + scatter(i + 200) * 4.5
        };
        let z = -44.0 + scatter(i + 300) * 34.0;
        pine(s, vec3(x, piste(z), z), 4.5 + scatter(i + 400) * 3.0);
    }
    for (x, z) in [
        (-46.0, 8.5),
        (-45.0, 18.0),
        (-6.5, 19.5),
        (6.5, 19.5),
        (20.2, 17.0),
    ] {
        pine(s, vec3(x, V, z), 6.0);
    }
    for (x, z) in [
        (-40.0, 27.0),
        (-34.0, 30.0),
        (-28.0, 25.5),
        (26.0, 27.0),
        (31.0, 30.0),
        (14.0, 25.0),
    ] {
        pine(s, vec3(x, lower(z), z), 5.5);
    }
}

/// The street, the road down the east flank and what stands on them.
fn road(s: &mut Site) {
    ramp(
        s,
        vec3(42.0, V, 12.0),
        Vec3::Z,
        (28.0, 8.0),
        (8.0, 0.8),
        TAR,
    );
    // Stepped retaining wall between the road and the snow.
    for (z0, z1, top) in [
        (12.0, 25.0, 9.0),
        (25.0, 28.0, 7.0),
        (28.0, 31.0, 5.0),
        (31.0, 34.0, 3.6),
        (34.0, 37.0, 2.7),
        (37.0, 40.0, 1.9),
    ] {
        s.solid(vec3(37.4, -1.2, z0), vec3(38.0, top, z1), STONE);
    }
    for (a, b) in [
        (vec3(38.0, V, -6.0), vec3(46.0, V + 0.02, 12.0)),
        (vec3(-44.0, V, 6.0), vec3(38.0, V + 0.02, 12.0)),
        (vec3(38.0, 0.0, 40.0), vec3(46.0, 0.02, 46.0)),
    ] {
        s.trim(a, b, TAR);
    }
    for (x, z) in [
        (-20.0, 12.5),
        (-6.0, 12.5),
        (6.0, 12.5),
        (20.2, 12.5),
        (36.4, 12.5),
        (-10.0, 5.6),
        (12.0, 5.6),
        (28.0, 5.6),
    ] {
        mast(s, vec3(x, V, z), 3.8, WARM, 12.0);
    }
    // The road leaves through a tunnel, shut for the winter.
    for z in [2.0, 9.4] {
        s.solid(vec3(45.6, V, z), vec3(46.0, V + 5.2, z + 0.6), STONE);
    }
    s.solid(vec3(45.6, V + 4.6, 2.0), vec3(46.0, V + 5.2, 10.0), STONE);
    s.trim(vec3(45.9, V, 2.6), vec3(45.98, V + 4.6, 9.4), DARK);
    s.solid(vec3(38.3, V, 10.7), vec3(38.6, V + 1.1, 10.9), IRON);
    s.swing(
        "Road barrier",
        spot(38.6, V + 0.95, 10.8, NORTH),
        -1.5,
        vec3(6.6, 0.12, 0.08),
        SIGNAL,
    );
    // The valley bus, parked at the road head.
    let paint = Skin(Mat::Metal, 0xd8b83a);
    s.solid(vec3(39.6, V + 0.4, -4.5), vec3(42.0, V + 3.0, 5.5), paint);
    s.solid(vec3(39.7, V + 0.15, -4.4), vec3(41.9, V + 0.4, 5.4), IRON);
    s.trim(
        vec3(39.57, V + 1.5, -4.2),
        vec3(42.03, V + 2.5, 5.2),
        Skin(Mat::Glass, 0x2c3a40),
    );
    s.trim(
        vec3(39.9, V + 2.55, 5.5),
        vec3(41.7, V + 2.85, 5.53),
        lit(0xffb347),
    );
    for x in [39.6, 41.7] {
        for z in [-3.4, 3.5] {
            s.solid(
                vec3(x, V, z),
                vec3(x + 0.3, V + 0.9, z + 0.9),
                Skin(Mat::Rubber, 0x1c1d1f),
            );
        }
    }
    for (x, z) in [(43.0, 11.4), (44.2, 11.4), (39.0, 7.5)] {
        s.item(
            "Cone",
            vec3(x, V, z),
            vec3(0.25, 0.45, 0.25),
            Skin(Mat::Plastic, 0xf06a2c),
        );
    }
}

/// The railway along the shore: platform, track and a hand trolley.
fn shore(s: &mut Site) {
    s.trim(
        vec3(-46.0, 0.0, 42.2),
        vec3(46.0, 0.03, 44.8),
        Skin(Mat::Stone, 0x4b4d50),
    );
    for z in [42.75, 44.15] {
        s.trim(vec3(-46.0, 0.03, z), vec3(46.0, 0.13, z + 0.1), STEEL);
    }
    for i in 0..31 {
        let x = -45.0 + i as f32 * 3.0;
        s.trim(
            vec3(x - 0.12, 0.03, 42.5),
            vec3(x + 0.12, 0.07, 44.5),
            WALNUT,
        );
    }
    s.trim(vec3(38.0, 0.03, 42.2), vec3(46.0, 0.14, 44.8), PLY);
    for x in [-48.0, 45.9] {
        s.trim(vec3(x, 0.0, 41.8), vec3(x + 0.1, 4.0, 45.2), DARK);
        s.trim(vec3(x, 4.0, 41.4), vec3(x + 0.12, 4.5, 45.6), STONE);
    }
    s.solid(vec3(-30.0, 0.0, 39.2), vec3(34.0, 0.25, 41.8), STONE);
    s.solid(vec3(5.6, 0.0, 41.8), vec3(20.4, 0.25, 42.3), STONE);
    s.trim(
        vec3(-30.0, 0.25, 41.5),
        vec3(34.0, 0.26, 41.62),
        Skin(Mat::Plastic, 0xe0b23a),
    );
    for x in [-26.0, 3.0, 28.0] {
        mast(s, vec3(x, 0.25, 39.5), 3.6, WARM, 12.0);
    }
    // The trolley is a lift laid on its side: stand on it and pull the lever.
    let mut trolley = vec![
        part(vec3(-1.3, 0.3, -0.9), vec3(1.3, 0.42, 0.9), PLY),
        part(vec3(-1.3, 0.1, -1.15), vec3(1.3, 0.2, -0.9), IRON),
        part(vec3(-0.05, 0.42, 0.5), vec3(0.05, 1.35, 0.6), SIGNAL),
    ];
    for (x, z) in [(-0.9, -0.72), (0.9, -0.72), (-0.9, 0.72), (0.9, 0.72)] {
        trolley.push(ghost(
            vec3(x - 0.25, 0.0, z - 0.06),
            vec3(x + 0.25, 0.3, z + 0.06),
            IRON,
        ));
    }
    s.prop(
        "Rail trolley",
        spot(-8.0, 0.0, 43.5, NORTH),
        Kind::Lift(Vec3::NEG_X * 26.0),
        180.0,
        trolley,
    );
    s.loose(
        "Luggage cart",
        spot(-2.0, 0.25, 40.4, EAST),
        20.0,
        table(1.4, 0.7, 0.3, STEEL),
    );
    s.item(
        "Suitcase",
        vec3(-2.0, 0.55, 40.4),
        vec3(0.3, 0.5, 0.7),
        Skin(Mat::Leather, 0x6b4a32),
    );
    for x in [-23.0, 24.0] {
        s.fixed(spot(x, 0.25, 39.8, SOUTH), bench(1.8, OAK));
    }
}

/// The lake: a rink, a rock island and the ice hole.
fn lake(s: &mut Site) {
    s.trim(
        vec3(-0.06, 0.0, 51.0),
        vec3(0.06, 0.012, 61.0),
        Skin(Mat::Plastic, 0xc4281c),
    );
    for x in [-8.0, 8.0] {
        s.trim(
            vec3(x - 0.04, 0.0, 51.0),
            vec3(x + 0.04, 0.012, 61.0),
            Skin(Mat::Plastic, 0x2a5fb0),
        );
    }
    for (x, yaw) in [(-9.0, EAST), (9.0, WEST)] {
        let goal = vec![
            part(vec3(-0.9, 0.0, -0.03), vec3(-0.84, 1.2, 0.03), SIGNAL),
            part(vec3(0.84, 0.0, -0.03), vec3(0.9, 1.2, 0.03), SIGNAL),
            part(vec3(-0.9, 1.14, -0.03), vec3(0.9, 1.2, 0.03), SIGNAL),
            part(vec3(-0.9, 0.0, 0.55), vec3(0.9, 0.06, 0.6), STEEL),
            ghost(
                vec3(-0.9, 0.0, 0.57),
                vec3(0.9, 1.1, 0.585),
                Skin(Mat::Fabric, 0xdfe5ea),
            ),
        ];
        s.loose("Hockey goal", spot(x, 0.0, 56.0, yaw), 9.0, goal);
    }
    s.item(
        "Puck",
        vec3(0.6, 0.0, 56.0),
        vec3(0.12, 0.04, 0.12),
        Skin(Mat::Rubber, 0x17181a),
    );
    for (x, z) in [(-2.0, 54.6), (3.0, 57.8)] {
        s.item("Hockey stick", vec3(x, 0.0, z), vec3(1.3, 0.04, 0.08), PLY);
    }
    let sled = vec![
        part(vec3(-0.22, 0.0, -0.9), vec3(-0.18, 0.04, 0.9), STEEL),
        part(vec3(0.18, 0.0, -0.9), vec3(0.22, 0.04, 0.9), STEEL),
        part(vec3(-0.2, 0.35, -0.2), vec3(0.2, 0.4, 0.2), OAK),
        part(vec3(-0.22, 0.04, 0.15), vec3(0.22, 0.95, 0.2), OAK),
    ];
    s.loose("Kick sled", spot(12.0, 0.0, 49.0, NORTH), 6.0, sled);
    mast(s, vec3(-13.0, 0.0, 50.5), 6.0, COOL, 18.0);
    mast(s, vec3(13.0, 0.0, 61.5), 6.0, COOL, 18.0);
    // The island and its cairn are the lake's landmark.
    s.solid(vec3(-36.0, 0.0, 57.0), vec3(-28.0, 1.0, 63.0), ROCK);
    s.solid(vec3(-35.0, 1.0, 58.0), vec3(-29.0, 1.5, 62.0), SNOW);
    s.solid(vec3(-34.3, 1.5, 58.4), vec3(-33.7, 2.4, 59.0), STONE);
    for (x, z) in [(-32.6, 60.4), (-30.5, 59.2), (-31.4, 61.3)] {
        pine(s, vec3(x, 1.5, z), 4.5);
    }
    for z in [48.9, 49.5] {
        beam(s, vec3(29.36, -1.0, z), vec3(29.36, 0.9, z), 0.05, STEEL);
    }
}

pub(super) fn build() -> Room {
    let mut s = site(4_000_000);
    terrain(&mut s);
    runs(&mut s);
    lift(&mut s);
    forest(&mut s);
    road(&mut s);
    shore(&mut s);
    lake(&mut s);
    lodges::hotel(&mut s);
    lodges::chalets(&mut s);
    lodges::shop(&mut s);
    lodges::station(&mut s);
    lodges::sauna(&mut s);
    lodges::hut(&mut s);
    let f = V + 3.25;
    // The first four stand on the piste run-out, in view from the terrace.
    let bots = [
        vec3(-4.0, V, 0.5),
        vec3(1.0, V, -3.0),
        vec3(4.0, V, 3.5),
        vec3(9.0, V, 0.0),
        vec3(-12.0, V, 9.0),
        vec3(24.0, V, 9.0),
        vec3(43.6, V, 8.0),
        vec3(6.0, 0.0, 36.5),
        vec3(0.0, 0.0, 52.0),
        vec3(-14.0, 0.0, 58.0),
        vec3(14.0, 0.0, 60.0),
        vec3(0.0, TOP, -53.0),
        vec3(-20.0, TOP, -54.0),
    ];
    let places = [
        ("Hotel terrace", vec3(-14.5, V + 0.05, 0.0)),
        ("Piste foot", vec3(0.0, V, -3.5)),
        ("Summit", vec3(0.0, TOP, -52.0)),
        ("Spine start", vec3(35.0, TOP + 0.6, -47.0)),
        ("Lift deck", vec3(19.0, 31.8, -53.8)),
        ("Hotel landing", vec3(-39.5, f, 1.0)),
        ("Street", vec3(0.0, V, 9.0)),
        ("Ski shop", vec3(29.0, V + 0.05, 17.0)),
        ("Road head", vec3(43.5, V, -2.0)),
        ("Station", vec3(-11.0, 0.05, 36.6)),
        ("Rink", vec3(0.0, 0.0, 54.0)),
        ("Sauna pier", vec3(28.0, 0.25, 51.0)),
    ];
    posts(&mut s, vec3(-14.5, V + 0.05, 0.0), EAST, &bots, &places);
    s.room
}
