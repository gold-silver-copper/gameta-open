//! Structure: ground, parking level, the slab block, stair core, lift,
//! roof, decks and the surrounding city mass.
use super::*;

type Patch = (f32, f32, f32, f32, Skin);

/// One storey of the slab: wall openings and floor finishes.
struct Plan<'a> {
    north: &'a [Gap],
    hall: &'a [Gap],
    south: &'a [Gap],
    west: &'a [Gap],
    east: &'a [Gap],
    a: &'a [Gap],
    b: &'a [Gap],
    floors: &'a [Patch],
}

impl Site {
    pub(super) fn ground(&mut self) {
        let stone = Skin(Mat::Stone, 0xa39d92);
        let tar = Skin(Mat::Asphalt, 0x3b3d40);
        self.solid(
            vec3(-40.0, -4.2, -40.0),
            vec3(40.0, -H, 30.0),
            Skin(Mat::Asphalt, 0x4a4b4d),
        );
        // Earth around the parking hall and the ramp trench; its faces are their walls.
        let masses = [
            (-40.0, -12.0, -40.0, 30.0, stone),
            (16.0, 40.0, -40.0, 30.0, tar),
            (-12.0, 16.0, -40.0, -18.0, tar),
            (-12.0, 16.0, 10.0, 30.0, tar),
            (12.0, 16.0, -2.0, 10.0, stone),
        ];
        for (x0, x1, z0, z1, top) in masses {
            self.solid(vec3(x0, -H, z0), vec3(x1, -0.06, z1), SHADOW);
            self.solid(vec3(x0, -0.06, z0), vec3(x1, 0.0, z1), top);
        }
        // Car ramp from the north street down to the parking gate.
        self.slope(
            vec3(14.15, 0.0, -18.0),
            Vec3::Z,
            0.2958,
            vec3(3.7, 0.3, 10.98),
            tar,
        );
        self.wall(
            Run {
                along_x: false,
                at: 12.15,
                a: -18.0,
                b: -2.0,
                y: -H,
                h: H,
                t: 0.3,
            },
            CONCRETE,
            &[open(-6.5, -2.5, 0.0, 2.6)],
        );
        self.solid(vec3(16.0, 0.0, -18.0), vec3(16.2, 1.0, -2.0), CONCRETE);
        self.solid(vec3(11.9, 0.0, -2.2), vec3(16.2, 1.0, -2.0), CONCRETE);
        self.solid(vec3(11.9, 0.0, -18.0), vec3(12.3, 1.0, -2.2), CONCRETE);
        // Courtyard deck over the parking, with the stair down in its west corner.
        self.ring(
            vec3(-12.0, -SLAB, -18.0),
            vec3(12.0, 0.0, 0.0),
            vec3(-11.4, 0.0, -13.0),
            vec3(-10.0, 0.0, -8.2),
            stone,
        );
        self.stairs(vec3(-10.7, -H, -13.0), Vec3::Z, 1.4, 16, CONCRETE);
        self.solid(vec3(-10.0, 0.0, -13.0), vec3(-9.88, 0.9, -8.2), CONCRETE);
        self.solid(vec3(-11.4, 0.0, -13.12), vec3(-9.88, 0.9, -13.0), CONCRETE);
        self.wall(
            Run {
                along_x: false,
                at: -12.0,
                a: -18.0,
                b: -0.12,
                y: 0.0,
                h: 2.2,
                t: 0.24,
            },
            CONCRETE,
            &[open(-6.0, -3.4, 0.0, 2.2)],
        );
    }

    pub(super) fn basement(&mut self) {
        let y = -H;
        let run = |along_x, at, a, b| Run {
            along_x,
            at,
            a,
            b,
            y,
            h: H - SLAB,
            t: 0.24,
        };
        self.wall(
            run(true, 0.0, -12.0, 8.0),
            CONCRETE,
            &[open(1.6, 7.4, 0.0, 2.6)],
        );
        self.wall(
            run(true, 8.0, -12.0, 8.0),
            CONCRETE,
            &[door(-8.6), door(-2.0), open(2.5, 6.5, 0.0, 2.6)],
        );
        for x in [-4.0, 1.0, 8.0] {
            self.wall(run(false, x, 0.0, 8.0), CONCRETE, &[]);
        }
        for x in [-6.0, 0.0, 6.0] {
            for z in [-12.5, -8.5, -4.5] {
                self.solid(
                    vec3(x - 0.25, y, z - 0.25),
                    vec3(x + 0.25, -SLAB, z + 0.25),
                    CONCRETE,
                );
                self.trim(
                    vec3(x - 0.26, y, z - 0.26),
                    vec3(x + 0.26, y + 1.0, z + 0.26),
                    Skin(Mat::Concrete, 0xd9b23c),
                );
            }
        }
        for i in 0..7 {
            let x = -8.0 + i as f32 * 2.7;
            self.trim(
                vec3(x - 0.05, y, -17.8),
                vec3(x + 0.05, y + 0.008, -13.2),
                WHITE,
            );
        }
        self.solid(
            vec3(-3.88, y, 0.12),
            vec3(0.88, y + 0.02, 7.88),
            Skin(Mat::Tile, 0xc9d6d3),
        );
    }

    fn storey(&mut self, n: i32, p: &Plan<'_>) {
        let y = level(n);
        let ext = |along_x, at, a, b| Run {
            along_x,
            at,
            a,
            b,
            y,
            h: H,
            t: 0.24,
        };
        let int = |along_x, at, a, b| Run {
            along_x,
            at,
            a,
            b,
            y,
            h: H - SLAB,
            t: 0.12,
        };
        self.wall(ext(true, 0.0, -12.0, 8.0), CONCRETE, p.north);
        self.wall(ext(true, 10.0, -12.0, 12.0), CONCRETE, p.south);
        self.wall(ext(false, -12.0, 0.0, 10.0), CONCRETE, p.west);
        self.wall(ext(false, 12.0, 0.0, 10.0), CONCRETE, p.east);
        self.wall(int(true, 8.0, -12.0, 8.0), PLASTER, p.hall);
        self.wall(int(false, -4.0, 0.0, 8.0), PLASTER, p.a);
        self.wall(int(false, 1.0, 0.0, 8.0), PLASTER, p.b);
        self.wall(
            Run {
                t: 0.24,
                ..int(false, 8.0, 0.0, 8.0)
            },
            CONCRETE,
            &[],
        );
        // Structural slab, then finishes whose tops are all at floor level.
        self.solid(
            vec3(-12.0, y - SLAB, 0.0),
            vec3(8.0, y - 0.04, 10.0),
            CONCRETE,
        );
        self.solid(
            vec3(8.0, y - SLAB, 8.0),
            vec3(12.0, y - 0.04, 10.0),
            CONCRETE,
        );
        for &(x0, x1, z0, z1, skin) in p.floors {
            self.solid(vec3(x0, y - 0.04, z0), vec3(x1, y, z1), skin);
        }
        for x in [-6.0, 5.0] {
            self.lamp(vec3(x, y + H - SLAB - 0.01, 9.0), COOL, 1.1, 0);
        }
    }

    pub(super) fn tower(&mut self) {
        let hall = (-12.0, 12.0, 8.0, 10.0, Skin(Mat::Rubber, 0x4f5a5c));
        let oak = Skin(Mat::Wood, 0xa97c50);
        let ends = [glass(8.4, 9.6, 0.9, 2.5)];
        self.storey(
            0,
            &Plan {
                north: &[
                    glass(-11.2, -8.2, 0.4, 2.6),
                    open(-7.4, -6.2, 0.0, 2.3),
                    glass(-5.6, -4.5, 0.4, 2.6),
                    glass(-3.4, 0.4, 0.3, 2.6),
                    open(1.8, 3.8, 0.0, 2.5),
                    glass(4.4, 7.4, 0.3, 2.6),
                ],
                hall: &[door(-8.6), open(2.0, 6.0, 0.0, 2.6)],
                south: &[
                    window(-10.5, -8.5),
                    window(-6.5, -4.5),
                    window(-1.5, 0.5),
                    open(3.0, 5.0, 0.0, 2.4),
                    open(9.4, 10.6, 0.0, 2.2),
                ],
                west: &[open(8.5, 9.7, 0.0, 2.2)],
                east: &[open(8.5, 9.7, 0.0, 2.2)],
                a: &[],
                b: &[open(1.5, 6.5, 0.0, 2.6)],
                floors: &[
                    (-12.0, -4.0, 0.0, 8.0, Skin(Mat::Tile, 0xd8d2c4)),
                    (-4.0, 8.0, 0.0, 8.0, Skin(Mat::Stone, 0x8f8b86)),
                    hall,
                ],
            },
        );
        self.storey(
            1,
            &Plan {
                north: &[
                    window(-11.0, -9.0),
                    open(-8.2, -7.2, 0.0, 2.2),
                    window(-6.4, -4.6),
                    open(-3.0, -0.6, 0.9, 2.5),
                    open(1.6, 7.4, 0.0, 2.6),
                ],
                hall: &[door(-8.6), door(1.7)],
                south: &[
                    window(-10.5, -8.5),
                    window(-6.5, -4.5),
                    window(-1.5, 0.5),
                    window(4.0, 6.0),
                    open(9.4, 10.6, 0.0, 2.2),
                ],
                west: &ends,
                east: &[open(8.5, 9.7, 0.0, 2.2)],
                a: &[],
                b: &[door(3.4), open(5.7, 6.6, 0.0, 2.15)],
                floors: &[
                    (-12.0, -4.0, 0.0, 8.0, oak),
                    (-4.0, 1.0, 0.0, 4.8, Skin(Mat::Carpet, 0x77808a)),
                    (-4.0, 1.0, 4.8, 8.0, Skin(Mat::Tile, 0xdfe6e4)),
                    (1.0, 8.0, 0.0, 8.0, OAK),
                    hall,
                ],
            },
        );
        self.storey(
            2,
            &Plan {
                north: &[
                    window(-11.0, -9.0),
                    open(-8.2, -7.2, 0.0, 2.2),
                    window(-6.4, -4.6),
                    window(-3.0, -0.6),
                    glass(1.6, 3.6, 0.0, 2.6),
                    open(4.0, 5.2, 0.0, 2.2),
                    window(5.8, 7.4),
                ],
                hall: &[door(-8.6), door(1.7)],
                south: &[
                    window(-10.5, -8.5),
                    window(-6.5, -4.5),
                    window(-1.5, 0.5),
                    window(4.0, 6.0),
                ],
                west: &ends,
                east: &ends,
                a: &[open(1.0, 7.0, 0.0, 2.6)],
                b: &[],
                floors: &[
                    (-12.0, 1.0, 0.0, 8.0, Skin(Mat::Concrete, 0x6c6f72)),
                    (1.0, 8.0, 0.0, 8.0, oak),
                    hall,
                ],
            },
        );
        // Balconies over the courtyard: upstand, glass, rail.
        for n in 1..=2 {
            let y = level(n);
            self.solid(vec3(-12.12, y - 0.2, -1.8), vec3(8.0, y, -0.12), CONCRETE);
            self.solid(vec3(-12.12, y, -1.8), vec3(8.0, y + 0.45, -1.66), CONCRETE);
            for x in [-12.12, 7.86] {
                self.solid(vec3(x, y, -1.8), vec3(x + 0.14, y + 1.05, -0.12), CONCRETE);
            }
            let panes: &[(f32, f32)] = if n == 1 {
                &[(-11.98, 2.6), (4.6, 7.86)]
            } else {
                &[(-11.98, 7.86)]
            };
            for &(a, b) in panes {
                self.solid(vec3(a, y + 0.45, -1.75), vec3(b, y + 1.05, -1.71), GLASS);
            }
            self.trim(
                vec3(-11.98, y + 1.05, -1.78),
                vec3(7.86, y + 1.09, -1.68),
                IRON,
            );
        }
        // The bay in front of the living room is a loose pane: pulse it out.
        let pane = vec![part(vec3(-1.0, 0.0, -0.02), vec3(1.0, 0.6, 0.02), GLASS)];
        self.prop(
            "Balustrade pane",
            spot(3.6, level(1) + 0.45, -1.73, NORTH),
            Kind::Breakable,
            14.0,
            pane,
        );
    }

    pub(super) fn core(&mut self) {
        let top = level(3) + 2.8;
        for (a, b) in [(7.88, 9.2), (10.8, 12.12)] {
            self.solid(vec3(a, -H, -0.12), vec3(b, top, 0.12), CONCRETE);
        }
        // North face: a ribbon of landing windows between the piers.
        let mut from = -H;
        for n in 0..=2 {
            let y = level(n) + 1.6;
            self.solid(vec3(9.2, from, -0.1), vec3(10.8, y + 0.7, 0.1), SHADOW);
            self.glaze(
                Run {
                    along_x: true,
                    at: 0.0,
                    a: 9.2,
                    b: 10.8,
                    y,
                    h: H,
                    t: 0.2,
                },
                glass(9.2, 10.8, 0.7, 2.3),
            );
            from = y + 2.3;
        }
        self.solid(vec3(9.2, from, -0.1), vec3(10.8, top, 0.1), SHADOW);
        // Dog-leg stair, parking to roof: up the west half, back down the east.
        for n in -1..=3 {
            let y = level(n);
            if n >= 0 {
                self.solid(vec3(8.12, y - SLAB, 5.6), vec3(11.88, y, 8.0), CONCRETE);
            }
            if n < 3 {
                self.stairs(vec3(9.05, y, 5.6), Vec3::NEG_Z, 1.6, 8, CONCRETE);
                self.solid(
                    vec3(8.12, y + 1.3, 0.12),
                    vec3(11.88, y + 1.6, 3.2),
                    CONCRETE,
                );
                self.stairs(vec3(10.95, y + 1.6, 3.2), Vec3::Z, 1.6, 8, CONCRETE);
                let ceiling = if n < 2 { y + 1.6 + H - SLAB } else { top };
                self.lamp(vec3(10.0, ceiling - 0.01, 1.7), COOL, 1.3, 0);
            }
        }
        // Head house on the roof.
        let y = level(3);
        let run = |along_x, at, a, b| Run {
            along_x,
            at,
            a,
            b,
            y,
            h: 2.8,
            t: 0.24,
        };
        self.wall(
            run(false, 8.0, 0.0, 8.0),
            CONCRETE,
            &[open(6.3, 7.5, 0.0, 2.2)],
        );
        self.wall(run(false, 12.0, 0.0, 8.0), CONCRETE, &[]);
        self.wall(run(true, 8.0, 8.0, 12.0), CONCRETE, &[]);
        self.solid(vec3(7.88, top, -0.12), vec3(12.12, top + 0.3, 8.12), SHADOW);
        self.solid(vec3(8.12, y, 5.48), vec3(9.9, y + 1.0, 5.6), CONCRETE);
    }

    pub(super) fn lift(&mut self) {
        let top = level(3) + 1.0;
        let shaft = [
            (vec3(8.8, 0.0, 10.12), vec3(9.0, top, 12.4)),
            (vec3(11.0, 0.0, 10.12), vec3(11.2, top, 12.4)),
            (vec3(8.8, 0.0, 12.2), vec3(11.2, top, 12.4)),
            (vec3(8.8, top - 0.2, 10.12), vec3(11.2, top, 12.4)),
            (vec3(8.8, level(3), 9.88), vec3(11.2, top, 10.12)),
        ];
        for (a, b) in shaft {
            self.solid(a, b, SHADOW);
        }
        // The orange call post rides with the car and is long enough to be
        // reached through the doorway of whichever floor the car has left.
        let panel = Skin(Mat::Metal, 0xc9c2b4);
        let car = vec![
            part(vec3(-0.94, -0.12, -0.98), vec3(0.94, 0.0, 0.98), STEEL),
            part(vec3(-0.94, 0.0, 0.9), vec3(0.94, 2.3, 0.98), panel),
            part(vec3(-0.94, 0.0, -0.98), vec3(-0.88, 2.3, 0.98), panel),
            part(vec3(0.88, 0.0, -0.98), vec3(0.94, 2.3, 0.98), panel),
            part(vec3(-0.94, 2.3, -0.98), vec3(0.94, 2.36, 0.98), panel),
            part(vec3(0.46, -H, -0.98), vec3(0.58, H + 2.3, -0.9), SIGNAL),
            ghost(
                vec3(-0.5, 2.27, -0.3),
                vec3(0.5, 2.3, 0.3),
                Skin(Mat::Light, COOL),
            ),
            ghost(vec3(-0.94, 0.9, 0.88), vec3(0.94, 0.96, 0.9), STEEL),
        ];
        self.prop(
            "Lift",
            spot(10.0, 0.0, 11.16, NORTH),
            Kind::Lift(Vec3::Y * H),
            400.0,
            car,
        );
        self.ajar();
    }

    pub(super) fn roof(&mut self) {
        let y = level(3);
        let felt = Skin(Mat::Asphalt, 0x55575a);
        for (a, b) in [
            (vec3(-12.12, y, -0.12), vec3(8.0, y, 10.12)),
            (vec3(8.0, y, 8.0), vec3(12.12, y, 10.12)),
        ] {
            self.solid(a - Vec3::Y * SLAB, b - Vec3::Y * 0.05, CONCRETE);
            self.solid(a - Vec3::Y * 0.05, b, felt);
        }
        // Parapets, open where the buttress slide leaves the west edge.
        let parapets = [
            (vec3(-12.12, y, -0.12), vec3(8.0, y + 0.7, 0.12)),
            (vec3(-12.12, y, 9.88), vec3(12.12, y + 0.7, 10.12)),
            (vec3(-12.12, y, -0.12), vec3(-11.88, y + 0.7, 1.0)),
            (vec3(-12.12, y, 8.0), vec3(-11.88, y + 0.7, 10.12)),
            (vec3(11.88, y, 8.0), vec3(12.12, y + 0.7, 10.12)),
        ];
        for (a, b) in parapets {
            self.solid(a, b, CONCRETE);
        }
        // Surf ridge: two 54 degree zinc faces, 16 m long, reached from the plant deck.
        for d in [Vec3::Z, Vec3::NEG_Z] {
            self.slope(
                vec3(-2.0, y + 2.6, 5.0),
                d,
                0.9425,
                vec3(16.0, 0.2, 3.214),
                TEAL,
            );
        }
        self.solid(vec3(-10.0, y, 4.3), vec3(6.0, y + 1.15, 5.7), SHADOW);
        self.solid(vec3(6.0, y, 3.6), vec3(7.7, y + 2.0, 6.4), CONCRETE);
        self.stairs(vec3(6.85, y, 0.6), Vec3::Z, 1.5, 10, CONCRETE);
        self.solid(vec3(-9.0, y, 7.6), vec3(-7.6, y + 0.9, 8.8), STEEL);
        self.solid(vec3(0.0, y, 7.8), vec3(1.2, y + 0.6, 9.0), STEEL);
        self.trim(vec3(11.0, y + 3.1, 7.0), vec3(11.06, y + 6.5, 7.06), IRON);
        self.light(vec3(7.4, y + 2.4, 7.2), WARM, 10.0, 1.2, 0);
        // West buttress: a 50 degree concrete slide from the roof to the plaza.
        self.slope(
            vec3(-12.12, y, 4.5),
            Vec3::NEG_X,
            0.8727,
            vec3(7.0, 0.4, 12.53),
            CONCRETE,
        );
        self.solid(vec3(-14.7, 0.0, 1.2), vec3(-12.12, 5.8, 7.8), SHADOW);
        self.solid(vec3(-17.3, 0.0, 1.2), vec3(-14.7, 2.75, 7.8), SHADOW);
    }

    pub(super) fn decks(&mut self) {
        let y = level(1);
        // East walkway from the first-floor corridor, over the car ramp.
        self.solid(vec3(12.12, y - 0.25, -17.0), vec3(16.3, y, 10.0), CONCRETE);
        self.solid(vec3(10.5, y - 0.25, -9.8), vec3(12.12, y, -8.3), CONCRETE);
        self.stairs(vec3(11.2, 0.0, -3.5), Vec3::NEG_Z, 1.4, 16, CONCRETE);
        let rails = [
            (vec3(16.15, y, -17.0), vec3(16.3, y + 1.0, 10.0)),
            (vec3(12.12, y, 9.85), vec3(16.3, y + 1.0, 10.0)),
            (vec3(12.12, y, -17.0), vec3(12.27, y + 1.0, -9.8)),
            (vec3(12.12, y, -8.3), vec3(12.27, y + 1.0, -0.12)),
            (vec3(10.5, y, -9.8), vec3(10.62, y + 1.0, -8.3)),
            (vec3(10.5, y, -9.92), vec3(12.12, y + 1.0, -9.8)),
            (vec3(12.12, y, -17.15), vec3(13.2, y + 1.0, -17.0)),
            (vec3(15.2, y, -17.15), vec3(16.3, y + 1.0, -17.0)),
        ];
        for (a, b) in rails {
            self.solid(a, b, CONCRETE);
        }
        for i in 0..7 {
            let z = -16.0 + i as f32 * 4.0;
            self.solid(
                vec3(15.95, 0.0, z - 0.2),
                vec3(16.3, y - 0.25, z + 0.2),
                SHADOW,
            );
        }
        for z in [-12.0, 2.0] {
            self.light(vec3(14.2, y + 2.2, z), WARM, 9.0, 1.0, 0);
        }
        // Up to the north terrace, which tops the surf wall.
        let t = level(2);
        self.stairs(vec3(14.2, y, -17.0), Vec3::NEG_Z, 2.0, 16, CONCRETE);
        self.solid(vec3(-14.0, 0.0, -24.5), vec3(12.0, t, -21.6), SHADOW);
        self.solid(vec3(12.0, t - SLAB, -24.5), vec3(16.3, t, -21.6), CONCRETE);
        self.solid(vec3(16.0, 0.0, -24.5), vec3(16.3, t - SLAB, -21.6), SHADOW);
        self.solid(vec3(-14.0, t, -24.5), vec3(16.3, t + 0.9, -24.35), CONCRETE);
        self.solid(vec3(16.15, t, -24.35), vec3(16.3, t + 0.9, -21.6), CONCRETE);
        // Surf wall: 26 m of 54 degree painted steel falling into the courtyard.
        self.slope(
            vec3(-1.0, t, -21.6),
            Vec3::Z,
            0.9475,
            vec3(26.0, 0.3, 7.882),
            TEAL,
        );
        self.solid(vec3(-14.0, 0.0, -21.6), vec3(12.0, 3.9, -20.2), SHADOW);
        self.solid(vec3(-14.0, 0.0, -20.2), vec3(12.0, 1.95, -18.8), SHADOW);
        // Grand stair from the terrace down to the west plaza: 32 risers to chain hops on.
        self.stairs(vec3(-23.6, 0.0, -23.05), Vec3::X, 2.6, 32, CONCRETE);
        self.light(vec3(0.0, t + 2.6, -23.0), COOL, 14.0, 1.2, 0);
        self.light(vec3(-16.0, 4.0, -19.0), WARM, 12.0, 1.0, 0);
    }

    pub(super) fn skyline(&mut self) {
        // Neighbouring blocks close the site; they are mass, not places.
        let towers = [
            (vec3(-40.0, 0.0, -34.0), vec3(-31.0, 19.0, 22.0), 0x9a958d),
            (vec3(31.0, 0.0, -36.0), vec3(40.0, 26.0, 12.0), 0xa7a29a),
            (vec3(-28.0, 0.0, -40.0), vec3(26.0, 15.0, -33.0), 0x8e8a85),
            (vec3(-34.0, 0.0, 23.0), vec3(32.0, 22.0, 30.0), 0xa09b94),
            (vec3(-40.0, 0.0, -40.0), vec3(-28.0, 9.0, -34.0), 0x86827c),
            (vec3(26.0, 0.0, -40.0), vec3(40.0, 11.0, -36.0), 0x959089),
            (vec3(-40.0, 0.0, 22.0), vec3(-34.0, 12.0, 30.0), 0x8b8781),
            (vec3(32.0, 0.0, 12.0), vec3(40.0, 8.0, 30.0), 0x99948c),
        ];
        for (a, b, color) in towers {
            self.solid(a, b, Skin(Mat::Concrete, color));
        }
        // A few lit windows give the mass its scale after dark.
        for i in 0..14 {
            let (x, y) = (-30.0 + (i * 37 % 60) as f32, 4.0 + (i * 5 % 6) as f32 * 3.0);
            self.trim(
                vec3(x, y, 22.9),
                vec3(x + 1.6, y + 1.3, 23.0),
                Skin(Mat::Light, if i % 3 == 0 { COOL } else { WARM }),
            );
            let z = -30.0 + (i * 23 % 38) as f32;
            self.trim(
                vec3(30.9, y + 3.0, z),
                vec3(31.0, y + 4.3, z + 1.6),
                Skin(Mat::Light, WARM),
            );
        }
    }
}
