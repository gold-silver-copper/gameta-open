//! What fills the structure: doors, the hero flat, its neighbours, the
//! shop and lobby, the cellar and the open ground. Light groups: 0 always
//! on, 1 living, 2 kitchen, 3 bedroom, 4 bath, 5 studio, 6 loft, 7 flat 3B,
//! 8 shop, 9 parking, 10 laundry.
use super::furnish::*;
use super::*;

impl Site {
    pub(super) fn doors(&mut self) {
        let leaf = vec3(1.0, 2.13, 0.045);
        // Corridor doors hinge on their west jamb and open into the rooms.
        for (n, x) in [
            (-1, -8.6),
            (-1, -2.0),
            (0, -8.6),
            (1, -8.6),
            (1, 1.7),
            (2, -8.6),
            (2, 1.7),
        ] {
            self.swing("Door", spot(x, level(n), 8.0, NORTH), -1.5, leaf, WALNUT);
        }
        let y = level(1);
        self.swing("Door", spot(1.0, y, 3.4, EAST), 1.5, leaf, OAK);
        self.swing(
            "Door",
            spot(1.0, y, 5.7, EAST),
            1.5,
            vec3(0.9, 2.13, 0.045),
            OAK,
        );
        let pane = Skin(Mat::Glass, 0xa9d3da);
        for (x, n, w) in [(-8.2, 1, 1.0), (-8.2, 2, 1.0), (4.0, 2, 1.2)] {
            self.swing(
                "Balcony door",
                spot(x, level(n), 0.0, NORTH),
                -1.5,
                vec3(w, 2.18, 0.04),
                pane,
            );
        }
        self.swing(
            "Deck door",
            spot(12.0, y, 8.5, EAST),
            -1.5,
            vec3(1.2, 2.18, 0.05),
            STEEL,
        );
        self.swing(
            "Shop door",
            spot(-7.4, 0.0, 0.0, NORTH),
            1.5,
            vec3(1.2, 2.28, 0.04),
            pane,
        );
        self.ajar();
    }

    /// Flat 2B, where play starts: living room and kitchen, bedroom, bath, balcony.
    pub(super) fn flat(&mut self) {
        let y = level(1);
        let front = Run {
            along_x: true,
            at: 0.0,
            a: 1.6,
            b: 7.4,
            y,
            h: H,
            t: 0.24,
        };
        self.glaze(front, glass(1.6, 2.6, 0.0, 2.6));
        self.glaze(front, glass(4.6, 7.4, 0.0, 2.6));
        let slider = vec![
            part(vec3(0.0, 0.0, -0.02), vec3(2.0, 2.57, 0.02), GLASS),
            ghost(vec3(0.0, 0.0, -0.03), vec3(0.06, 2.57, 0.03), IRON),
            ghost(vec3(1.94, 0.0, -0.03), vec3(2.0, 2.57, 0.03), IRON),
            ghost(vec3(0.0, 2.51, -0.03), vec3(2.0, 2.57, 0.03), IRON),
            ghost(vec3(0.1, 1.0, -0.06), vec3(0.14, 1.3, 0.06), STEEL),
        ];
        self.prop(
            "Balcony slider",
            spot(2.6, y, 0.07, NORTH),
            Kind::Slide(Vec3::X * 1.9),
            30.0,
            slider,
        );
        self.ajar();
        self.fragile(
            "Window pane",
            vec3(-1.8, y + 0.9, 0.0),
            vec3(2.38, 1.58, 0.03),
            GLASS,
        );

        // Living room.
        self.trim(
            vec3(2.2, y, 1.1),
            vec3(6.1, y + 0.012, 4.7),
            Skin(Mat::Carpet, 0x9c4a3a),
        );
        self.loose(
            "Sofa",
            spot(6.95, y, 2.9, WEST),
            38.0,
            sofa(2.2, Skin(Mat::Fabric, 0x3f5d63)),
        );
        self.loose(
            "Armchair",
            spot(2.1, y, 1.2, 2.3),
            16.0,
            sofa(0.95, Skin(Mat::Leather, 0x7a4a2c)),
        );
        self.loose(
            "Coffee table",
            spot(5.3, y, 2.9, WEST),
            12.0,
            table(1.2, 0.6, 0.4, WALNUT),
        );
        self.item(
            "Mug",
            vec3(5.3, y + 0.4, 2.5),
            vec3(0.09, 0.1, 0.09),
            Skin(Mat::Plastic, 0xe4572e),
        );
        self.item(
            "Magazine",
            vec3(5.35, y + 0.4, 2.85),
            vec3(0.22, 0.02, 0.3),
            Skin(Mat::Paper, 0xd9c9a1),
        );
        self.fragile(
            "Vase",
            vec3(5.25, y + 0.4, 3.2),
            vec3(0.14, 0.3, 0.14),
            Skin(Mat::Glass, 0x7fc6b6),
        );
        self.fixed(spot(1.24, y, 1.9, EAST), shelf(2.4, 2.0, 0.34, 5, OAK));
        for k in 1..=2 {
            self.books(
                vec3(1.23, y + rest(2.0, 5, k), 0.82 + k as f32 * 0.3),
                6,
                true,
            );
        }
        self.item(
            "Speaker",
            vec3(1.23, y + rest(2.0, 5, 0), 1.2),
            vec3(0.2, 0.3, 0.2),
            IRON,
        );
        self.item(
            "Radio",
            vec3(1.23, y + rest(2.0, 5, 2), 2.5),
            vec3(0.16, 0.18, 0.3),
            Skin(Mat::Plastic, 0xc8553d),
        );
        self.fragile(
            "Vase",
            vec3(1.23, y + rest(2.0, 5, 3), 2.3),
            vec3(0.14, 0.28, 0.14),
            Skin(Mat::Glass, 0xd6a04a),
        );
        self.cupboard(
            spot(1.28, y, 5.05, EAST),
            vec3(1.0, 0.5, 0.42),
            1,
            2,
            WALNUT,
        );
        self.fragile(
            "Screen",
            vec3(1.25, y + 0.5, 5.05),
            vec3(0.05, 0.56, 0.92),
            Skin(Mat::Glass, 0x15181c),
        );
        self.fixed(spot(7.45, y, 0.55, NORTH), floor_lamp());
        self.light(vec3(7.45, y + 1.55, 0.6), WARM, 6.0, 1.1, 1);
        self.lamp(vec3(4.4, y + 2.89, 3.0), WARM, 1.6, 1);
        self.switch(spot(3.0, y + 1.25, 7.94, NORTH), 1);
        self.switch(spot(3.2, y + 1.25, 7.94, NORTH), 2);

        // Dining table between lounge and kitchen.
        self.loose(
            "Dining table",
            spot(5.2, y, 5.5, NORTH),
            18.0,
            table(1.5, 0.8, 0.74, OAK),
        );
        for (x, z, yaw) in [(4.75, 4.75, SOUTH), (5.65, 4.75, SOUTH), (5.2, 6.25, NORTH)] {
            self.loose(
                "Chair",
                spot(x, y, z, yaw),
                5.0,
                chair(Skin(Mat::Wood, 0x2f3437)),
            );
        }
        self.item(
            "Fruit bowl",
            vec3(5.2, y + 0.74, 5.5),
            vec3(0.3, 0.08, 0.3),
            Skin(Mat::Wood, 0x8a5a3a),
        );
        for x in [4.85, 5.55] {
            self.fragile(
                "Glass",
                vec3(x, y + 0.74, 5.35),
                vec3(0.07, 0.13, 0.07),
                GLASS,
            );
        }

        // Kitchen along the east wall, fridge on the south wall.
        let pale = Skin(Mat::Wood, 0xd9d4c7);
        let stack = spot(7.58, y, 4.7, WEST);
        self.fixed(stack, shelf(0.6, 0.88, 0.6, 3, PLY));
        for k in 0..3 {
            self.drawer(
                stack.sub(vec3(0.0, rest(0.88, 3, k) + 0.01, -0.3), 0.0),
                vec3(0.53, 0.22, 0.5),
                pale,
            );
        }
        for z in [5.3, 5.9, 7.1] {
            self.cupboard(spot(7.58, y, z, WEST), vec3(0.6, 0.88, 0.6), 2, 1, pale);
        }
        self.solid(vec3(7.28, y, 6.2), vec3(7.88, y + 0.88, 6.8), IRON);
        self.trim(
            vec3(7.27, y + 0.2, 6.27),
            vec3(7.28, y + 0.66, 6.73),
            Skin(Mat::Glass, 0x30363b),
        );
        self.solid(vec3(7.28, y, 7.4), vec3(7.88, y + 0.88, 7.94), pale);
        self.solid(
            vec3(7.24, y + 0.88, 4.4),
            vec3(7.88, y + 0.92, 7.94),
            Skin(Mat::Stone, 0x3a3c3f),
        );
        self.trim(vec3(7.4, y + 0.92, 5.65), vec3(7.8, y + 0.926, 6.15), STEEL);
        self.trim(vec3(7.76, y + 0.92, 5.88), vec3(7.8, y + 1.16, 5.92), STEEL);
        self.cupboard(
            spot(7.705, y + 1.5, 5.6, WEST),
            vec3(1.2, 0.7, 0.35),
            2,
            2,
            pale,
        );
        for z in [5.25, 5.45] {
            self.item(
                "Mug",
                vec3(7.7, y + 1.5 + rest(0.7, 2, 0), z),
                vec3(0.09, 0.1, 0.09),
                WHITE,
            );
        }
        for z in [5.8, 5.95] {
            self.fragile(
                "Glass",
                vec3(7.7, y + 1.5 + rest(0.7, 2, 1), z),
                vec3(0.07, 0.13, 0.07),
                GLASS,
            );
        }
        self.item(
            "Kettle",
            vec3(7.6, y + 0.92, 4.8),
            vec3(0.16, 0.2, 0.16),
            STEEL,
        );
        self.item(
            "Chopping board",
            vec3(7.55, y + 0.92, 5.3),
            vec3(0.26, 0.02, 0.36),
            OAK,
        );
        self.fragile(
            "Bottle",
            vec3(7.62, y + 0.92, 7.0),
            vec3(0.08, 0.28, 0.08),
            Skin(Mat::Glass, 0x4f7a4a),
        );
        self.cupboard(
            spot(6.925, y, 7.64, NORTH),
            vec3(0.65, 1.9, 0.6),
            4,
            1,
            Skin(Mat::Metal, 0xd5d8da),
        );
        for x in [6.8, 7.0] {
            self.fragile(
                "Bottle",
                vec3(x, y + rest(1.9, 4, 1), 7.66),
                vec3(0.07, 0.26, 0.07),
                Skin(Mat::Glass, 0x9c5a2a),
            );
        }
        self.item(
            "Carton",
            vec3(6.9, y + rest(1.9, 4, 2), 7.66),
            vec3(0.09, 0.2, 0.09),
            Skin(Mat::Paper, 0xe9e2cf),
        );
        self.lamp(vec3(6.4, y + 2.89, 6.2), COOL, 1.4, 2);

        // Bedroom.
        self.wall(
            Run {
                along_x: true,
                at: 4.8,
                a: -4.0,
                b: 1.0,
                y,
                h: H - SLAB,
                t: 0.12,
            },
            PLASTER,
            &[],
        );
        self.fixed(
            spot(-2.9, y, 2.2, EAST),
            bed(WALNUT, Skin(Mat::Fabric, 0x52616b)),
        );
        for z in [1.1, 3.3] {
            self.nightstand(spot(-3.66, y, z, EAST));
        }
        self.fragile(
            "Bedside lamp",
            vec3(-3.66, y + 0.5, 1.1),
            vec3(0.16, 0.3, 0.16),
            Skin(Mat::Light, WARM),
        );
        self.light(vec3(-3.5, y + 0.95, 1.1), WARM, 4.5, 0.8, 3);
        self.cupboard(spot(-2.6, y, 4.465, NORTH), vec3(1.6, 2.1, 0.55), 3, 2, OAK);
        self.item(
            "Shoe box",
            vec3(-2.2, y + rest(2.1, 3, 0), 4.47),
            vec3(0.34, 0.14, 0.24),
            Skin(Mat::Paper, 0xb8a888),
        );
        self.item(
            "Folded shirts",
            vec3(-3.0, y + rest(2.1, 3, 1), 4.47),
            vec3(0.4, 0.12, 0.3),
            Skin(Mat::Fabric, 0x8fa3b0),
        );
        self.item(
            "Blanket",
            vec3(-2.3, y + rest(2.1, 3, 2), 4.47),
            vec3(0.5, 0.16, 0.3),
            Skin(Mat::Fabric, 0xc9a66b),
        );
        self.loose(
            "Desk",
            spot(-1.4, y, 0.5, NORTH),
            14.0,
            table(1.3, 0.6, 0.74, OAK),
        );
        self.loose(
            "Chair",
            spot(-1.4, y, 1.15, NORTH),
            5.0,
            chair(Skin(Mat::Fabric, 0x8a3b32)),
        );
        self.item(
            "Laptop",
            vec3(-1.4, y + 0.74, 0.5),
            vec3(0.32, 0.02, 0.22),
            STEEL,
        );
        self.books(vec3(-1.08, y + 0.74, 0.5), 3, false);
        self.loose("Plant", spot(0.5, y, 0.5, NORTH), 7.0, plant(1.1));
        self.trim(
            vec3(-1.7, y, 1.5),
            vec3(0.4, y + 0.012, 3.2),
            Skin(Mat::Carpet, 0xd7cdb8),
        );
        self.lamp(vec3(-1.5, y + 2.89, 2.4), WARM, 1.4, 3);
        self.switch(spot(0.94, y + 1.25, 3.2, WEST), 3);

        // Bathroom: a filled tub you can float in.
        self.basin(vec3(-3.88, y, 5.0), vec3(-3.08, y + 0.58, 6.8), 0.06, WHITE);
        self.solid(vec3(-1.75, y, 7.3), vec3(-1.35, y + 0.42, 7.9), WHITE);
        self.solid(
            vec3(-1.8, y + 0.42, 7.74),
            vec3(-1.3, y + 0.85, 7.94),
            WHITE,
        );
        self.cupboard(
            spot(-1.3, y, 5.08, SOUTH),
            vec3(0.9, 0.82, 0.42),
            1,
            2,
            pale,
        );
        self.trim(
            vec3(-1.6, y + 0.82, 4.95),
            vec3(-1.0, y + 0.86, 5.25),
            WHITE,
        );
        self.trim(
            vec3(-1.7, y + 1.1, 4.86),
            vec3(-0.9, y + 1.9, 4.875),
            Skin(Mat::Glass, 0xdfeef0),
        );
        self.trim(
            vec3(-2.9, y, 5.4),
            vec3(-2.3, y + 0.012, 6.4),
            Skin(Mat::Carpet, 0x5f8f8a),
        );
        self.fragile(
            "Soap bottle",
            vec3(-0.95, y + 0.82, 5.1),
            vec3(0.07, 0.2, 0.07),
            Skin(Mat::Glass, 0xe9b7c4),
        );
        self.item(
            "Bucket",
            vec3(-2.6, y, 7.5),
            vec3(0.3, 0.3, 0.3),
            Skin(Mat::Plastic, 0x3f78c4),
        );
        self.item(
            "Towels",
            vec3(-0.3, y, 7.6),
            vec3(0.4, 0.24, 0.3),
            Skin(Mat::Fabric, 0xe6dfd0),
        );
        self.lamp(vec3(-1.3, y + 2.89, 6.3), COOL, 1.2, 4);
        self.switch(spot(0.94, y + 1.25, 6.8, WEST), 4);

        // Balcony.
        self.loose("Chair", spot(5.7, y, -0.9, EAST), 5.0, chair(TEAL));
        self.loose("Chair", spot(7.1, y, -0.9, WEST), 5.0, chair(TEAL));
        self.loose(
            "Side table",
            spot(6.4, y, -0.9, NORTH),
            6.0,
            table(0.6, 0.6, 0.6, STEEL),
        );
        self.fragile(
            "Glass",
            vec3(6.4, y + 0.6, -0.9),
            vec3(0.07, 0.13, 0.07),
            GLASS,
        );
        self.loose("Plant", spot(7.6, y, -0.4, NORTH), 7.0, plant(1.3));
        self.item(
            "Extinguisher",
            vec3(7.6, y, 9.75),
            vec3(0.14, 0.5, 0.14),
            Skin(Mat::Metal, 0xc4281c),
        );
    }

    /// Studio 2A, west of the hero flat.
    pub(super) fn neighbour(&mut self) {
        let y = level(1);
        self.fixed(
            spot(-5.1, y, 2.4, WEST),
            bed(OAK, Skin(Mat::Fabric, 0xc79a3a)),
        );
        self.nightstand(spot(-4.28, y, 3.6, WEST));
        let teal = Skin(Mat::Wood, 0x3d6f73);
        for z in [4.4, 5.0] {
            self.cupboard(spot(-11.57, y, z, EAST), vec3(0.6, 0.88, 0.6), 2, 1, teal);
        }
        self.solid(
            vec3(-11.88, y + 0.88, 4.1),
            vec3(-11.24, y + 0.92, 5.3),
            OAK,
        );
        self.item(
            "Kettle",
            vec3(-11.55, y + 0.92, 4.4),
            vec3(0.16, 0.2, 0.16),
            SIGNAL,
        );
        self.fragile(
            "Plates",
            vec3(-11.55, y + 0.92, 4.95),
            vec3(0.24, 0.08, 0.24),
            WHITE,
        );
        self.loose(
            "Table",
            spot(-8.4, y, 4.4, NORTH),
            12.0,
            table(0.9, 0.9, 0.74, PLY),
        );
        self.loose("Chair", spot(-8.4, y, 3.6, SOUTH), 5.0, chair(SIGNAL));
        self.loose("Chair", spot(-8.4, y, 5.2, NORTH), 5.0, chair(SIGNAL));
        self.loose(
            "Sofa",
            spot(-9.9, y, 0.75, SOUTH),
            34.0,
            sofa(2.0, Skin(Mat::Fabric, 0x8a4b5a)),
        );
        self.solid(vec3(-10.6, y, 6.7), vec3(-10.56, y + 2.0, 7.94), GLASS);
        self.solid(vec3(-11.88, y, 6.7), vec3(-11.3, y + 2.0, 6.74), GLASS);
        self.trim(vec3(-11.88, y, 6.74), vec3(-10.6, y + 0.03, 7.94), WHITE);
        self.fixed(spot(-4.24, y, 5.6, WEST), shelf(1.6, 1.8, 0.34, 4, OAK));
        self.books(vec3(-4.25, y + rest(1.8, 4, 1), 5.0), 5, true);
        self.item(
            "Console",
            vec3(-4.25, y + rest(1.8, 4, 1), 6.0),
            vec3(0.2, 0.08, 0.3),
            IRON,
        );
        self.fragile(
            "Vase",
            vec3(-4.25, y + rest(1.8, 4, 2), 5.9),
            vec3(0.13, 0.26, 0.13),
            Skin(Mat::Glass, 0x5a8fc4),
        );
        let wood = Skin(Mat::Wood, 0xa98455);
        self.loose(
            "Crate",
            spot(-4.6, y, 7.4, NORTH),
            14.0,
            crate_box(0.6, wood),
        );
        self.loose(
            "Crate",
            spot(-5.3, y, 7.45, NORTH),
            14.0,
            crate_box(0.6, wood),
        );
        self.loose(
            "Crate",
            spot(-4.6, y + 0.6, 7.4, NORTH),
            10.0,
            crate_box(0.5, wood),
        );
        self.item(
            "Beanbag",
            vec3(-6.4, y, 6.4),
            vec3(0.8, 0.4, 0.8),
            Skin(Mat::Fabric, 0xd65a3a),
        );
        self.loose("Plant", spot(-4.6, y, 0.6, NORTH), 7.0, plant(1.4));
        self.fixed(spot(-11.4, y, 0.6, NORTH), floor_lamp());
        self.light(vec3(-11.3, y + 1.55, 0.7), WARM, 6.0, 1.0, 5);
        self.lamp(vec3(-8.0, y + 2.89, 4.2), WARM, 1.5, 5);
        self.switch(spot(-7.3, y + 1.25, 7.94, NORTH), 5);
    }

    /// Second floor: the skate loft and flat 3B.
    pub(super) fn upper(&mut self) {
        let y = level(2);
        // Mini ramp: two walkable 34 degree banks between plywood decks.
        for (x0, x1) in [(-11.88, -11.0), (-5.4, -4.6)] {
            self.solid(vec3(x0, y, 1.0), vec3(x1, y + 1.2, 5.2), PLY);
        }
        self.slope(
            vec3(-11.0, y + 1.2, 3.1),
            Vec3::X,
            0.6,
            vec3(4.2, 0.08, 2.125),
            PLY,
        );
        self.slope(
            vec3(-5.4, y + 1.2, 3.1),
            Vec3::NEG_X,
            0.6,
            vec3(4.2, 0.08, 2.125),
            PLY,
        );
        // Workshop bay.
        self.fixed(spot(-1.8, y, 0.55, NORTH), table(2.0, 0.7, 0.9, STEEL));
        self.item(
            "Toolbox",
            vec3(-2.2, y + 0.9, 0.55),
            vec3(0.4, 0.18, 0.2),
            SIGNAL,
        );
        self.fragile("Jar", vec3(-1.4, y + 0.9, 0.5), vec3(0.1, 0.16, 0.1), GLASS);
        self.fixed(spot(0.72, y, 4.0, WEST), shelf(2.4, 2.0, 0.4, 4, STEEL));
        self.item(
            "Parts bin",
            vec3(0.72, y + rest(2.0, 4, 0), 4.6),
            vec3(0.3, 0.3, 0.35),
            Skin(Mat::Plastic, 0x3f78c4),
        );
        for z in [3.2, 3.5] {
            self.item(
                "Paint can",
                vec3(0.72, y + rest(2.0, 4, 1), z),
                vec3(0.16, 0.18, 0.16),
                STEEL,
            );
        }
        for z in [3.3, 3.6, 4.4] {
            self.fragile(
                "Jar",
                vec3(0.72, y + rest(2.0, 4, 2), z),
                vec3(0.1, 0.16, 0.1),
                Skin(Mat::Glass, 0xd6a04a),
            );
        }
        let wood = Skin(Mat::Wood, 0xa98455);
        for (x, h, z) in [(-2.5, 0.0, 6.6), (-1.7, 0.0, 6.8), (-2.5, 0.7, 6.6)] {
            self.loose(
                "Crate",
                spot(x, y + h, z, NORTH),
                16.0,
                crate_box(0.7, wood),
            );
        }
        for h in [0.0, 0.05] {
            self.item("Plank", vec3(-0.8, y + h, 2.6), vec3(0.3, 0.05, 2.4), PLY);
        }
        for z in [1.0, 1.7] {
            self.item(
                "Drum",
                vec3(-3.2, y, z),
                vec3(0.5, 0.8, 0.5),
                Skin(Mat::Metal, 0x2f5d8a),
            );
        }
        self.lamp(vec3(-8.2, y + 2.89, 3.1), COOL, 1.6, 6);
        self.lamp(vec3(-1.5, y + 2.89, 4.0), WARM, 1.4, 6);
        self.switch(spot(-7.3, y + 1.25, 7.94, NORTH), 6);
        // Flat 3B.
        self.fixed(
            spot(6.84, y, 5.5, WEST),
            bed(WALNUT, Skin(Mat::Fabric, 0xa5482f)),
        );
        self.loose(
            "Sofa",
            spot(3.2, y, 4.2, NORTH),
            32.0,
            sofa(1.9, Skin(Mat::Fabric, 0x6b6f52)),
        );
        self.loose(
            "Coffee table",
            spot(3.2, y, 2.8, NORTH),
            10.0,
            table(1.0, 0.55, 0.4, OAK),
        );
        self.fragile(
            "Vase",
            vec3(3.2, y + 0.4, 2.8),
            vec3(0.14, 0.3, 0.14),
            Skin(Mat::Glass, 0xc46a8a),
        );
        self.fixed(spot(1.24, y, 4.5, EAST), shelf(1.8, 1.6, 0.34, 3, WALNUT));
        self.books(vec3(1.23, y + rest(1.6, 3, 1), 3.8), 5, true);
        self.item(
            "Record box",
            vec3(1.23, y + rest(1.6, 3, 0), 4.8),
            vec3(0.2, 0.3, 0.34),
            Skin(Mat::Paper, 0x8a6a4a),
        );
        self.loose("Plant", spot(7.4, y, 0.6, NORTH), 7.0, plant(1.5));
        self.lamp(vec3(4.4, y + 2.89, 3.6), WARM, 1.5, 7);
        self.switch(spot(3.0, y + 1.25, 7.94, NORTH), 7);
        self.loose("Chair", spot(-6.0, y, -0.9, NORTH), 5.0, chair(SIGNAL));
        self.loose(
            "Crate",
            spot(6.6, y, -0.9, NORTH),
            14.0,
            crate_box(0.6, wood),
        );
    }

    /// Ground floor: corner shop and lobby.
    pub(super) fn street(&mut self) {
        for x in [-11.65, -9.6] {
            self.fixed(spot(x, 0.0, 3.8, EAST), shelf(2.6, 1.5, 0.45, 3, STEEL));
            for k in 0..3 {
                for j in 0..3 {
                    let at = vec3(x + 0.02, rest(1.5, 3, k), 3.0 + j as f32 * 0.7);
                    match (k + j) % 3 {
                        0 => self.item(
                            "Tin",
                            at,
                            vec3(0.08, 0.11, 0.08),
                            Skin(Mat::Metal, 0xc4472e),
                        ),
                        1 => self.item(
                            "Cereal box",
                            at,
                            vec3(0.1, 0.26, 0.2),
                            Skin(Mat::Paper, 0xe0b23a),
                        ),
                        _ => self.fragile(
                            "Bottle",
                            at,
                            vec3(0.07, 0.27, 0.07),
                            Skin(Mat::Glass, 0x3f8a5a),
                        ),
                    }
                }
            }
        }
        self.solid(vec3(-6.0, 0.0, 3.0), vec3(-4.6, 0.95, 3.6), WALNUT);
        self.trim(
            vec3(-6.04, 0.95, 2.96),
            vec3(-4.56, 0.98, 3.64),
            Skin(Mat::Stone, 0xd8d2c4),
        );
        self.item("Till", vec3(-5.0, 0.95, 3.3), vec3(0.3, 0.2, 0.3), IRON);
        self.cupboard(
            spot(-4.37, 0.0, 6.0, WEST),
            vec3(1.4, 2.0, 0.6),
            4,
            2,
            GLASS,
        );
        for k in 1..=2 {
            for z in [5.6, 6.0, 6.4] {
                self.fragile(
                    "Bottle",
                    vec3(-4.37, rest(2.0, 4, k), z),
                    vec3(0.07, 0.27, 0.07),
                    Skin(Mat::Glass, 0xd6803a),
                );
            }
        }
        let wood = Skin(Mat::Wood, 0xa98455);
        self.loose(
            "Crate",
            spot(-11.2, 0.0, 7.2, NORTH),
            14.0,
            crate_box(0.6, wood),
        );
        self.loose(
            "Crate",
            spot(-10.5, 0.0, 7.3, NORTH),
            14.0,
            crate_box(0.6, wood),
        );
        self.trim(
            vec3(-9.6, 2.72, -0.2),
            vec3(-5.4, 3.0, -0.13),
            Skin(Mat::Light, 0xff7a3d),
        );
        self.light(vec3(-7.5, 2.4, -1.0), 0xff9a5c, 7.0, 1.2, 0);
        self.lamp(vec3(-8.0, 2.89, 2.5), COOL, 1.5, 8);
        self.lamp(vec3(-8.0, 2.89, 5.8), COOL, 1.5, 8);
        self.switch(spot(-7.3, 1.25, 7.94, NORTH), 8);
        // Lobby and lounge.
        self.fixed(spot(7.74, 0.0, 5.5, WEST), shelf(2.0, 1.5, 0.25, 5, STEEL));
        self.fixed(spot(6.6, 0.0, 1.0, NORTH), table(1.6, 0.45, 0.45, OAK));
        self.loose("Plant", spot(4.3, 0.0, 0.7, NORTH), 7.0, plant(1.6));
        self.loose(
            "Sofa",
            spot(-3.3, 0.0, 3.0, EAST),
            34.0,
            sofa(2.0, Skin(Mat::Leather, 0x3a3f45)),
        );
        self.loose(
            "Coffee table",
            spot(-1.9, 0.0, 3.0, EAST),
            10.0,
            table(1.0, 0.55, 0.4, STEEL),
        );
        self.item(
            "Magazine",
            vec3(-1.9, 0.4, 3.0),
            vec3(0.22, 0.02, 0.3),
            Skin(Mat::Paper, 0x9cc4d6),
        );
        self.solid(vec3(-3.88, 0.0, 6.4), vec3(-3.1, 1.9, 7.4), SIGNAL);
        self.trim(
            vec3(-3.1, 0.5, 6.5),
            vec3(-3.09, 1.7, 7.1),
            Skin(Mat::Glass, 0x20282c),
        );
        self.trim(
            vec3(-3.1, 1.72, 6.5),
            vec3(-3.09, 1.84, 7.3),
            Skin(Mat::Light, COOL),
        );
        self.fixed(spot(-3.4, 0.0, 0.7, NORTH), floor_lamp());
        self.light(vec3(-3.3, 1.55, 0.8), WARM, 6.0, 1.0, 0);
        self.lamp(vec3(3.5, 2.89, 4.0), WARM, 1.6, 0);
        self.lamp(vec3(-1.5, 2.89, 4.6), WARM, 1.3, 0);
    }

    /// Parking, laundry and plant room.
    pub(super) fn cellar(&mut self) {
        let y = -H;
        let top = -SLAB - 0.01;
        let gate = vec![
            part(vec3(0.0, 0.0, -0.03), vec3(4.0, 2.58, 0.03), STEEL),
            ghost(vec3(0.0, 0.9, -0.04), vec3(4.0, 1.1, 0.04), SIGNAL),
        ];
        self.prop(
            "Parking gate",
            spot(11.93, y, -6.5, EAST),
            Kind::Slide(Vec3::NEG_Z * 3.9),
            80.0,
            gate,
        );
        self.ajar();
        self.fixed(
            spot(-6.65, y, -15.6, SOUTH),
            car(Skin(Mat::Metal, 0xa8322a)),
        );
        self.fixed(spot(1.45, y, -15.6, SOUTH), car(TEAL));
        self.fixed(spot(4.5, y, 4.0, WEST), car(Skin(Mat::Metal, 0xd9d2bf)));
        for (x, z) in [(-6.0, -10.5), (6.0, -10.5), (0.0, -15.5), (4.5, 1.5)] {
            self.lamp(vec3(x, top, z), COOL, 1.3, 9);
        }
        for x in [-6.0, 5.0] {
            self.lamp(vec3(x, top, 9.0), COOL, 1.0, 0);
        }
        // Laundry.
        let floor = y + 0.02;
        for z in [1.0, 1.8, 2.6] {
            self.washer(spot(-3.58, floor, z, EAST));
        }
        self.fixed(spot(0.4, floor, 3.0, EAST), table(1.6, 0.7, 0.85, PLY));
        self.fragile(
            "Detergent",
            vec3(0.4, floor + 0.85, 2.6),
            vec3(0.1, 0.28, 0.1),
            Skin(Mat::Glass, 0x4a7fd6),
        );
        self.item(
            "Folded towels",
            vec3(0.4, floor + 0.85, 3.3),
            vec3(0.3, 0.12, 0.4),
            Skin(Mat::Fabric, 0xe6dfd0),
        );
        for (x, z) in [(-2.2, 2.0), (-1.2, 5.6)] {
            self.item(
                "Laundry basket",
                vec3(x, floor, z),
                vec3(0.5, 0.34, 0.38),
                Skin(Mat::Plastic, 0x6fae9a),
            );
        }
        self.trim(vec3(-3.8, y + 2.1, 5.0), vec3(0.8, y + 2.11, 5.02), IRON);
        for (x, color) in [(-2.8, 0xd65a3a), (-1.6, 0xe6dfd0), (-0.2, 0x3f5d8a)] {
            self.trim(
                vec3(x, y + 1.4, 5.0),
                vec3(x + 0.7, y + 2.1, 5.02),
                Skin(Mat::Fabric, color),
            );
        }
        self.lamp(vec3(-1.5, top, 3.5), COOL, 1.4, 10);
        self.switch(spot(-0.7, y + 1.25, 7.88, NORTH), 10);
        // Plant room: tanks, pipes and the breaker for the parking lights.
        self.solid(vec3(-11.6, y, 0.8), vec3(-10.4, y + 2.2, 2.0), TEAL);
        self.solid(vec3(-11.6, y, 2.6), vec3(-10.4, y + 2.2, 3.8), SIGNAL);
        self.trim(
            vec3(-11.05, y + 2.2, 0.2),
            vec3(-10.95, y + 2.5, 7.8),
            STEEL,
        );
        self.trim(vec3(-11.0, y + 2.4, 5.0), vec3(-4.2, y + 2.5, 5.1), STEEL);
        self.solid(vec3(-4.3, y + 0.9, 4.4), vec3(-4.12, y + 1.7, 5.6), IRON);
        self.switch(spot(-4.3, y + 1.3, 5.0, WEST), 9);
        self.fixed(spot(-6.0, y, 0.36, SOUTH), shelf(2.4, 2.0, 0.45, 3, IRON));
        for x in [-6.6, -5.6] {
            self.item(
                "Spares box",
                vec3(x, y + rest(2.0, 3, 1), 0.36),
                vec3(0.4, 0.3, 0.3),
                Skin(Mat::Paper, 0xa98455),
            );
        }
        for x in [-9.0, -8.3] {
            self.item(
                "Drum",
                vec3(x, y, 6.2),
                vec3(0.5, 0.8, 0.5),
                Skin(Mat::Metal, 0x2f5d8a),
            );
        }
        self.lamp(vec3(-8.0, top, 4.0), WARM, 1.2, 0);
    }

    /// Courtyard, terrace, roof and street furniture.
    pub(super) fn yard(&mut self) {
        // Reflecting pool: deep enough to float in.
        self.basin(vec3(-3.0, 0.0, -11.0), vec3(3.0, 0.6, -7.0), 0.25, CONCRETE);
        self.tree(-6.5, -14.8);
        self.tree(7.0, -12.5);
        self.fixed(spot(0.0, 0.0, -5.8, NORTH), table(1.8, 0.45, 0.45, OAK));
        self.fixed(spot(5.0, 0.0, -2.2, NORTH), table(1.8, 0.45, 0.45, OAK));
        self.fixed(spot(-18.0, 0.0, -14.0, EAST), table(1.8, 0.45, 0.45, OAK));
        for (x, z) in [(-8.5, -4.0), (8.5, -14.5), (-2.0, 12.2)] {
            self.solid(
                vec3(x - 0.06, 0.0, z - 0.06),
                vec3(x + 0.06, 3.6, z + 0.06),
                IRON,
            );
            self.trim(
                vec3(x - 0.2, 3.6, z - 0.2),
                vec3(x + 0.2, 3.72, z + 0.2),
                Skin(Mat::Light, WARM),
            );
            self.light(vec3(x, 3.4, z), WARM, 11.0, 1.3, 0);
        }
        // Loose things to stack under the balconies.
        let wood = Skin(Mat::Wood, 0xa98455);
        for (x, h, z, size) in [
            (-1.6, 0.0, -1.0, 0.7),
            (-2.5, 0.0, -1.1, 0.7),
            (-1.6, 0.7, -1.0, 0.6),
        ] {
            self.loose("Crate", spot(x, h, z, NORTH), 16.0, crate_box(size, wood));
        }
        self.item("Plank", vec3(-0.5, 0.0, -2.0), vec3(0.3, 0.05, 2.6), PLY);
        for x in [9.0, 9.8] {
            self.item(
                "Bin",
                vec3(x, 0.0, -0.8),
                vec3(0.6, 1.0, 0.6),
                Skin(Mat::Plastic, 0x3f6f4a),
            );
        }
        self.item(
            "Ball",
            vec3(4.0, 0.0, -6.0),
            vec3(0.3, 0.3, 0.3),
            Skin(Mat::Rubber, 0xf08a2c),
        );
        for (x, z) in [(10.0, -12.0), (10.0, -14.0), (-9.0, -7.5)] {
            self.item(
                "Cone",
                vec3(x, 0.0, z),
                vec3(0.25, 0.45, 0.25),
                Skin(Mat::Plastic, 0xf06a2c),
            );
        }
        // Terrace above the surf wall, roof, walkway, south street.
        let t = level(2);
        self.fixed(spot(-6.0, t, -23.6, SOUTH), table(1.8, 0.45, 0.45, OAK));
        self.loose(
            "Crate",
            spot(8.0, t, -23.5, NORTH),
            14.0,
            crate_box(0.6, wood),
        );
        let r = level(3);
        self.loose("Chair", spot(-6.0, r, 8.6, NORTH), 5.0, chair(SIGNAL));
        self.loose("Chair", spot(-5.2, r, 8.6, NORTH), 5.0, chair(SIGNAL));
        self.loose(
            "Crate",
            spot(3.0, r, 8.4, NORTH),
            14.0,
            crate_box(0.6, wood),
        );
        let w = level(1);
        self.solid(vec3(15.0, w, 3.0), vec3(15.9, w + 0.5, 6.0), CONCRETE);
        self.trim(
            vec3(15.05, w + 0.5, 3.1),
            vec3(15.85, w + 1.0, 5.9),
            Skin(Mat::Foliage, 0x4c8a4a),
        );
        self.fixed(spot(-4.0, 0.0, 14.0, EAST), car(Skin(Mat::Metal, 0x39506b)));
    }
}
