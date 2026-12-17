use glam::{DVec2, DVec3, Vec3};

use crate::{Body, Field, Grid, Solid, Walker, Wish};

/// Numbers spread evenly over [0, 1) from a start: each the last on by the golden ratio's
/// fraction (a Weyl sequence), so cases cover their ranges without clumping.
struct Seq(f64);

impl Seq {
    fn unit(&mut self) -> f64 {
        self.0 = (self.0 + 0.618_033_988_749_895).fract();
        self.0
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
}

/// A person's build.
const PERSON: Body = Body {
    radius: 0.3,
    height: 1.75,
    step: 0.45,
    feet: 0.18,
    walk: 1.5,
    run: 6.0,
    gravity: 9.81,
    jump: 4.0,
    grip: 40.0,
    air: 8.0,
    follow: 8.0,
    steepest: 0.7,
    slide: 2.0,
    braced: 0.0,
};

const DT: f64 = 1.0 / 120.0;

/// The two triangles of a level square from `lo` to `hi` (x, z) at height `y`, facing up.
fn square(lo: (f32, f32), hi: (f32, f32), y: f32) -> [[Vec3; 3]; 2] {
    let (a, b, c, d) = (
        Vec3::new(lo.0, y, lo.1),
        Vec3::new(lo.0, y, hi.1),
        Vec3::new(hi.0, y, hi.1),
        Vec3::new(hi.0, y, lo.1),
    );
    [[a, b, c], [a, c, d]]
}

fn part(tris: impl IntoIterator<Item = [Vec3; 3]>) -> Grid {
    Grid::new(tris.into_iter().map(|t| (t, ())), 2.0)
}

/// Walks `w` with `wish` for `secs`, calling `each` after every step.
fn walk(
    w: &mut Walker,
    body: &Body,
    ground: &mut impl crate::Ground,
    wish: Wish,
    secs: f64,
    mut each: impl FnMut(&Walker),
) {
    for _ in 0..(secs / DT) as usize {
        w.step(body, ground, &wish, DT);
        each(w);
    }
}

/// A floor cut into tiles, each its own part, the seams between them at random places and the
/// tiles' triangles split every way, crossed on random lines walking and running: the feet are
/// never under the floor, and never off it. Over 40 floors, and dropped onto a seam from 2 m.
#[test]
fn a_walker_never_falls_through_a_floor_at_a_seam() {
    let mut seq = Seq(0.3);
    for case in 0..40 {
        let mut solid: Solid<usize> = Solid::default();
        // Seams along x and z at random places over 60 m, each tile a part of its own.
        let mut cuts = |n: usize| {
            let mut c: Vec<f32> = (0..n).map(|_| seq.range(-28.0, 28.0) as f32).collect();
            c.extend([-60.0, 60.0]);
            c.sort_by(f32::total_cmp);
            c
        };
        let (xs, zs) = (cuts(4), cuts(4));
        let mut k = 0;
        for x in xs.windows(2) {
            for z in zs.windows(2) {
                if let ([x0, x1], [z0, z1]) = (x, z) {
                    solid.add(k, part(square((*x0, *z0), (*x1, *z1), 0.0)));
                    k += 1;
                }
            }
        }
        let floor = &solid;
        let start = DVec3::new(seq.range(-20.0, 20.0), 0.0, seq.range(-20.0, 20.0));
        let yaw = seq.range(-3.1, 3.1);
        let run = case % 2 == 0;
        let mut w = Walker::new(
            start + DVec3::Y * if case % 5 == 0 { 2.0 } else { 0.0 },
            yaw,
        );
        let mut ground = floor;
        let wish = Wish {
            go: DVec2::new(seq.range(-0.3, 0.3), 1.0),
            run,
            ..Wish::default()
        };
        walk(&mut w, &PERSON, &mut ground, wish, 2.5, |w| {
            assert!(
                w.pos.y > -0.01,
                "case {case}: the feet went {:.3} m through the floor at {}",
                -w.pos.y,
                w.pos
            );
        });
        assert!(
            w.grounded && w.pos.y.abs() < 0.01 && w.pos.distance(start) > 3.0,
            "case {case}: at {}, on the ground: {}",
            w.pos,
            w.grounded
        );
    }
}

/// A ramp rising along +z from z = 0 at `angle` (degrees), 40 m long, 8 m wide: as triangles.
fn ramp(angle: f64) -> Solid<u8> {
    let rise = (40.0 * angle.to_radians().tan()) as f32;
    let (a, b, c, d) = (
        Vec3::new(-4.0, 0.0, 0.0),
        Vec3::new(4.0, 0.0, 0.0),
        Vec3::new(4.0, rise, 40.0),
        Vec3::new(-4.0, rise, 40.0),
    );
    let mut solid = Solid::default();
    solid.add(0, part([[a, d, c], [a, c, b]]));
    solid.add(1, part(square((-4.0, -20.0), (4.0, 0.0), 0.0)));
    solid
}

/// The slope limit holds: walking straight up a ramp gentler than the steepest ground stood on it
/// climbs, up one steeper it rises no more than a step, and set down on one steeper it slides
/// down. On ramps of 10 to 70 degrees, of triangles and of a heightfield.
#[test]
fn the_slope_limit_holds_on_triangles_and_on_a_heightfield() {
    let limit = PERSON.steepest.acos().to_degrees();
    for angle in [10.0, 20.0, 30.0, 40.0, 48.0, 56.0, 62.0, 70.0] {
        let tan = f64::tan(angle * std::f64::consts::PI / 180.0);
        let solid = ramp(angle);
        let field = |x: f64, z: f64| {
            let _ = x;
            (z.clamp(0.0, 40.0)) * tan
        };
        for on_field in [false, true] {
            let up_ramp = |w: &mut Walker, wish: Wish, secs: f64, top: &mut f64| {
                let mut each = |w: &Walker| *top = top.max(w.pos.y);
                if on_field {
                    let mut g = Field {
                        height: field,
                        reach: 0.5,
                    };
                    walk(w, &PERSON, &mut g, wish, secs, &mut each);
                } else {
                    let mut g = &solid;
                    walk(w, &PERSON, &mut g, wish, secs, &mut each);
                }
            };
            // Walking up it from the level, facing +z (yaw a half turn from -z).
            let mut w = Walker::new(DVec3::new(0.0, 0.0, -3.0), std::f64::consts::PI);
            let mut top = 0.0f64;
            let ahead = Wish {
                go: DVec2::new(0.0, 1.0),
                run: true,
                ..Wish::default()
            };
            up_ramp(&mut w, ahead, 6.0, &mut top);
            let what = if on_field { "heightfield" } else { "triangles" };
            if angle < limit - 3.0 {
                assert!(
                    top > 3.0f64.min(10.0 * tan),
                    "{angle} deg {what}: it climbed only {top:.2} m"
                );
            } else if angle > limit + 3.0 {
                assert!(
                    top < PERSON.step + 0.05,
                    "{angle} deg {what}: it climbed {top:.2} m up ground too steep to stand on"
                );
                // Set down on it, it slides down.
                let on = DVec3::new(0.0, 10.0 * tan, 10.0);
                let mut w = Walker::new(on, 0.0);
                let mut top = 0.0;
                up_ramp(&mut w, Wish::default(), 3.0, &mut top);
                assert!(
                    w.pos.z < 10.0 - 0.5 && w.pos.y < on.y - 0.5,
                    "{angle} deg {what}: set down at {on}, it stayed at {}",
                    w.pos
                );
            }
        }
    }
}

/// Stairs lower than a step are climbed, higher ones are not; a wall stops it at any speed. Each
/// on 6 headings.
#[test]
fn it_climbs_stairs_lower_than_a_step_and_is_stopped_by_walls() {
    for riser in [0.15f32, 0.3, 0.4, 0.55, 0.9] {
        for k in 0..6 {
            let mut solid: Solid<i32> = Solid::default();
            solid.add(-1, part(square((-10.0, -10.0), (10.0, 0.0), 0.0)));
            for s in 0..8 {
                let z0 = s as f32 * 0.4;
                let y = riser * (s + 1) as f32;
                let front = [
                    [
                        Vec3::new(-10.0, y - riser, z0),
                        Vec3::new(-10.0, y, z0),
                        Vec3::new(10.0, y, z0),
                    ],
                    [
                        Vec3::new(-10.0, y - riser, z0),
                        Vec3::new(10.0, y, z0),
                        Vec3::new(10.0, y - riser, z0),
                    ],
                ];
                // (The top tread runs on: a landing.)
                let deep = if s == 7 { 20.0 } else { 0.4 };
                let tread = square((-10.0, z0), (10.0, z0 + deep), y);
                solid.add(s, part(front.into_iter().chain(tread)));
            }
            let yaw = std::f64::consts::PI + (f64::from(k) - 2.5) * 0.15;
            let mut w = Walker::new(DVec3::new(0.0, 0.0, -2.0), yaw);
            let mut g = &solid;
            let wish = Wish {
                go: DVec2::new(0.0, 1.0),
                ..Wish::default()
            };
            walk(&mut w, &PERSON, &mut g, wish, 4.0, |_| {});
            let climbed = w.pos.y > f64::from(riser) * 7.5;
            if f64::from(riser) < PERSON.step - 0.02 {
                assert!(
                    climbed,
                    "{riser} m risers, heading {k}: stopped at {}",
                    w.pos
                );
            } else {
                assert!(
                    !climbed && w.pos.z < 0.05,
                    "{riser} m risers, heading {k}: at {}",
                    w.pos
                );
            }
        }
    }
    // A wall 10 cm thick across the way, run at.
    for speed in [1.0, 3.0, 7.0] {
        let mut solid: Solid<i32> = Solid::default();
        solid.add(0, part(square((-10.0, -10.0), (10.0, 10.0), 0.0)));
        let wall = |z: f32| {
            [
                [
                    Vec3::new(-10.0, 0.0, z),
                    Vec3::new(-10.0, 3.0, z),
                    Vec3::new(10.0, 3.0, z),
                ],
                [
                    Vec3::new(-10.0, 0.0, z),
                    Vec3::new(10.0, 3.0, z),
                    Vec3::new(10.0, 0.0, z),
                ],
            ]
        };
        solid.add(1, part(wall(2.0).into_iter().chain(wall(2.1))));
        let body = Body {
            run: speed,
            ..PERSON
        };
        let mut w = Walker::new(DVec3::ZERO, std::f64::consts::PI);
        let mut g = &solid;
        let wish = Wish {
            go: DVec2::new(0.0, 1.0),
            run: true,
            ..Wish::default()
        };
        walk(&mut w, &body, &mut g, wish, 3.0, |w| {
            assert!(
                w.pos.z < 2.0,
                "at {speed} m/s it went into the wall: {}",
                w.pos
            );
        });
        assert!(w.pos.z > 1.5, "at {speed} m/s it stopped short: {}", w.pos);
    }
}

/// Where a foot may not be set it does not go: walking at open water, it stops at its edge, and
/// walking at it on a slant, it goes on along the edge. Set down in the water, it walks out.
#[test]
fn it_does_not_go_where_a_foot_may_not_be_set() {
    struct Shore;
    impl crate::Ground for Shore {
        fn ground(&mut self, _x: f64, _z: f64, low: f64, top: f64) -> Option<crate::Foot> {
            (low..=top).contains(&0.0).then_some(crate::Foot {
                y: 0.0,
                up: DVec3::Y,
            })
        }
        fn stands(&mut self, _x: f64, z: f64) -> bool {
            z > -5.0
        }
    }
    for k in 0..8 {
        let yaw = (f64::from(k) - 3.5) * 0.3;
        let mut w = Walker::new(DVec3::ZERO, yaw);
        let wish = Wish {
            go: DVec2::new(0.0, 1.0),
            run: true,
            ..Wish::default()
        };
        walk(&mut w, &PERSON, &mut Shore, wish, 4.0, |w| {
            assert!(
                w.pos.z > -5.0,
                "heading {k}: it stepped into the water at {}",
                w.pos
            );
        });
        // On a slant, it slides along the shore as far as it walks along it.
        let along = w.pos.x.abs();
        let slant = (yaw.sin() * PERSON.run * 4.0).abs();
        assert!(
            along > slant * 0.9 - 0.2,
            "heading {k}: {along:.2} m along the shore, for {slant:.2}"
        );
    }
    let mut w = Walker::new(DVec3::new(0.0, 0.0, -8.0), std::f64::consts::PI);
    let wish = Wish {
        go: DVec2::new(0.0, 1.0),
        ..Wish::default()
    };
    walk(&mut w, &PERSON, &mut Shore, wish, 4.0, |_| {});
    assert!(
        w.pos.z > -5.0,
        "set down in the water, it stayed at {}",
        w.pos
    );
}

/// A floor at y = 0 from (0, 0) to (20, 20) with a wall along x = 20, 4 m high.
fn yard() -> Solid<u8> {
    let quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| [[a, b, c], [a, c, d]];
    let floor = quad(
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, 20.0),
        Vec3::new(20.0, 0.0, 20.0),
        Vec3::new(20.0, 0.0, 0.0),
    );
    let wall = quad(
        Vec3::new(20.0, 0.0, 0.0),
        Vec3::new(20.0, 0.0, 20.0),
        Vec3::new(20.0, 4.0, 20.0),
        Vec3::new(20.0, 4.0, 0.0),
    );
    let mut solid = Solid::default();
    solid.add(0, part(floor.into_iter().chain(wall)));
    solid
}

/// Run at a wall, the walker stops against it, a body's width off, and stays on its feet.
#[test]
fn the_walker_stops_at_a_wall_a_body_width_off() {
    let solid = yard();
    let mut g = &solid;
    // Facing +x (a quarter turn right of -z).
    let mut w = Walker::new(DVec3::new(10.0, 0.0, 10.0), std::f64::consts::FRAC_PI_2);
    let wish = Wish {
        go: DVec2::Y,
        run: true,
        ..Wish::default()
    };
    walk(&mut w, &PERSON, &mut g, wish, 1.0, |_| {});
    // (Not there yet: the run is a run.)
    assert!(w.vel.x > PERSON.run - 0.1 && w.pos.x > 15.0, "{w:?}");
    walk(&mut w, &PERSON, &mut g, wish, 3.0, |_| {});
    let gap = 20.0 - w.pos.x;
    assert!(
        (PERSON.radius - 1e-3..PERSON.radius + 0.01).contains(&gap),
        "{gap}"
    );
    assert!(w.vel.x.abs() < 1e-3 && w.grounded && w.pos.y.abs() < 1e-3);
    assert!((w.pos.z - 10.0).abs() < 1e-3, "pushed aside to {}", w.pos.z);
}

/// A jump leaves the ground, rises as high as its speed carries it against the pull, and comes
/// down on the ground again in the time that takes; asking again in the air does nothing.
#[test]
fn a_jump_leaves_the_ground_and_comes_back_to_it() {
    let solid = yard();
    let mut g = &solid;
    let mut w = Walker::new(DVec3::new(10.0, 0.0, 10.0), 0.0);
    let stand = Wish::default();
    let jump = Wish {
        jump: true,
        ..stand
    };
    walk(&mut w, &PERSON, &mut g, stand, 0.25, |_| {});
    assert!(w.grounded && w.pos.y.abs() < 1e-3);
    w.step(&PERSON, &mut g, &jump, DT);
    assert!(!w.grounded && w.vel.y > 0.0);
    let (mut top, mut landed) = (0.0f64, None);
    let rate = (1.0 / DT) as u32;
    for n in 0..2 * rate {
        // (A second press at the top of the first jump.)
        w.step(
            &PERSON,
            &mut g,
            if n == rate / 4 { &jump } else { &stand },
            DT,
        );
        top = top.max(w.pos.y);
        if w.grounded && landed.is_none() {
            landed = Some(n);
        }
    }
    let high = PERSON.jump * PERSON.jump / (2.0 * PERSON.gravity);
    assert!((high - 0.1..high + 0.01).contains(&top), "rose {top}");
    let air = (2.0 * PERSON.jump / PERSON.gravity / DT) as u32;
    assert!(
        landed.is_some_and(|n| n.abs_diff(air) < rate / 10),
        "{landed:?}"
    );
    assert!(w.grounded && w.pos.y.abs() < 1e-3 && w.vel.y == 0.0);
}

/// A walker with no body, on a heightfield: as antarctica's.
const HIKER: Body = Body {
    radius: 0.0,
    height: 1.75,
    step: 0.25,
    feet: 0.0,
    walk: 1.4,
    run: 3.6,
    gravity: 9.81,
    jump: 2.6,
    grip: f64::INFINITY,
    air: f64::INFINITY,
    follow: f64::INFINITY,
    steepest: 0.788,
    slide: 2.0,
    braced: 0.0,
};

/// A running jump up a slope it can walk comes down on the slope, never under it: on slopes of
/// 5 to 38 degrees, run up at 1.4 to 3.6 m/s, straight and slanting, jumping again and again.
#[test]
fn a_running_jump_up_a_slope_lands_on_it() {
    for degrees in [5.0f64, 12.0, 20.0, 28.0, 34.0, 38.0] {
        let tan = degrees.to_radians().tan();
        for speed in [1.4, 2.5, 3.6] {
            for slant in [0.0, 0.4, -0.7] {
                let mut g = Field {
                    height: |_x: f64, z: f64| z * tan,
                    reach: 0.5,
                };
                let body = Body {
                    run: speed,
                    ..HIKER
                };
                // Facing +z, up the slope (a half turn from -z), turned off it by `slant`.
                let mut w = Walker::new(DVec3::ZERO, std::f64::consts::PI + slant);
                let mut t = 0.0;
                for _ in 0..(6.0 / DT) as usize {
                    let wish = Wish {
                        go: DVec2::new(0.0, 1.0),
                        run: true,
                        // Jumping every 0.8 s.
                        jump: (t % 0.8) < DT,
                        ..Wish::default()
                    };
                    w.step(&body, &mut g, &wish, DT);
                    t += DT;
                    let under = w.pos.z * tan - w.pos.y;
                    assert!(
                        under < 0.01,
                        "{degrees} deg at {speed} m/s, slant {slant}, {t:.2} s: {under:.2} m under the ground"
                    );
                }
                assert!(
                    w.pos.z > speed * 3.0,
                    "{degrees} deg at {speed} m/s, slant {slant}: stopped at {}",
                    w.pos
                );
            }
        }
    }
}

/// The shore of a sea whose edge runs at `angle` (radians from x) through the origin, the water
/// on its far side from +z.
struct Coast {
    angle: f64,
}

impl Coast {
    /// How far into the water a point is (negative: on land).
    fn wet(&self, x: f64, z: f64) -> f64 {
        let n = DVec2::new(-self.angle.sin(), self.angle.cos());
        -(DVec2::new(x, z).dot(n))
    }
}

impl crate::Ground for Coast {
    fn ground(&mut self, _x: f64, _z: f64, low: f64, top: f64) -> Option<crate::Foot> {
        (low..=top).contains(&0.0).then_some(crate::Foot {
            y: 0.0,
            up: DVec3::Y,
        })
    }
    fn stands(&mut self, x: f64, z: f64) -> bool {
        self.wet(x, z) < 0.0
    }
}

/// Stopped by an edge at any angle, it goes on along it as fast as it was going along it: walked
/// at a coast running at 0 to 90 degrees, from headings 20 to 70 degrees off straight at it, it
/// never steps into the water and slides along the shore at no less than 0.9 of its speed along
/// it. The same at a rise taller than a step on a heightfield, at the same angles.
#[test]
fn stopped_by_an_edge_at_any_angle_it_slides_along_it() {
    for angle_deg in [0.0f64, 15.0, 30.0, 45.0, 60.0, 75.0, 90.0] {
        let angle = angle_deg.to_radians();
        // Straight at the water: -n.
        let at_water = DVec2::new(angle.sin(), -angle.cos());
        for off_deg in [20.0f64, 45.0, 70.0] {
            for side in [-1.0, 1.0] {
                let off = side * off_deg.to_radians();
                let way = DVec2::new(
                    at_water.x * off.cos() - at_water.y * off.sin(),
                    at_water.x * off.sin() + at_water.y * off.cos(),
                );
                // `view`'s yaw: ahead is (sin yaw, -cos yaw).
                let yaw = way.x.atan2(-way.y);
                let along = DVec2::new(angle.cos(), angle.sin());
                let speed = PERSON.run;
                let expect = (way.dot(along) * speed).abs();
                let wish = Wish {
                    go: DVec2::new(0.0, 1.0),
                    run: true,
                    ..Wish::default()
                };
                // A coast, and a rise of 0.6 m (over a 0.45 m step) along the same line.
                for rise in [false, true] {
                    let start = DVec3::new(-at_water.x, 0.0, -at_water.y) * 1.0;
                    let mut w = Walker::new(start, yaw);
                    let mut coast = Coast { angle };
                    let mut field = Field {
                        height: |x: f64, z: f64| {
                            if coast_into(angle, x, z) >= 0.0 {
                                0.6
                            } else {
                                0.0
                            }
                        },
                        reach: 0.05,
                    };
                    let secs = 3.0;
                    for _ in 0..(secs / DT) as usize {
                        if rise {
                            w.step(&PERSON, &mut field, &wish, DT);
                        } else {
                            w.step(&PERSON, &mut coast, &wish, DT);
                        }
                        let into = coast_into(angle, w.pos.x, w.pos.z);
                        assert!(
                            into < 0.01,
                            "coast at {angle_deg} deg, {off_deg} deg off (side {side}), rise {rise}: {into:.3} m over the edge"
                        );
                    }
                    let moved = DVec2::new(w.pos.x - start.x, w.pos.z - start.z)
                        .dot(along)
                        .abs();
                    // (Less the second or so it takes to reach the edge.)
                    let least = 0.9 * expect * (secs - 1.0);
                    assert!(
                        moved > least,
                        "coast at {angle_deg} deg, {off_deg} deg off (side {side}), rise {rise}: {moved:.2} m along it, for {least:.2}"
                    );
                }
            }
        }
    }
}

fn coast_into(angle: f64, x: f64, z: f64) -> f64 {
    Coast { angle }.wet(x, z)
}

/// A floor at y = 0 from (0, 0) to (10, 10), and a wall at x = 10 up to y = 4.
fn slab() -> Grid {
    let floor = [
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 10.0),
            Vec3::new(10.0, 0.0, 10.0),
        ],
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(10.0, 0.0, 10.0),
            Vec3::new(10.0, 0.0, 0.0),
        ],
    ];
    let wall = [
        [
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(10.0, 0.0, 10.0),
            Vec3::new(10.0, 4.0, 10.0),
        ],
        [
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(10.0, 4.0, 10.0),
            Vec3::new(10.0, 4.0, 0.0),
        ],
    ];
    part(floor.into_iter().chain(wall))
}

/// The surface under a point is found on the floor, and none below the height span asked
/// about, beside the floor, or on the wall (which does not look up).
#[test]
fn the_ground_is_found_under_a_point_and_not_beside_the_floor() {
    let mut s: Solid<u8> = Solid::default();
    s.add(0, slab());
    let y = |x: f32, z: f32, low: f32, top: f32| s.surface(x, z, low, top).map(|(y, _)| y);
    assert_eq!(y(5.0, 5.0, -1.0, 1.0), Some(0.0));
    assert_eq!(
        s.surface(5.0, 5.0, -1.0, 1.0).map(|(_, n)| n),
        Some(Vec3::Y)
    );
    assert_eq!(y(5.0, 5.0, -1.0, -0.5), None);
    assert_eq!(y(-1.0, 5.0, -1.0, 1.0), None);
    assert_eq!(y(10.0, 5.0, 0.5, 5.0), None);
}

/// A ball 0.2 m into the wall (its middle 0.2 m off it, its radius 0.3) is moved 0.1 m back out
/// of it, the way the wall faces; a ball in the open is not moved.
#[test]
fn a_ball_in_a_wall_is_moved_out_of_it() {
    let mut s: Solid<u8> = Solid::default();
    s.add(0, slab());
    let (push, away) = s.push(Vec3::new(9.8, 2.0, 5.0), 0.3).unwrap_or_default();
    assert!((push.x + 0.1).abs() < 1e-3 && push.y.abs() < 1e-3, "{push}");
    assert!(away.x < -0.99, "{away}");
    assert!(s.push(Vec3::new(5.0, 2.0, 5.0), 0.3).is_none());
}

/// A part with nothing in it (a cell whose buildings have no insides) is asked like any other and
/// answers that nothing is there, alone and beside a part that has something.
#[test]
fn a_part_with_nothing_in_it_answers_that_nothing_is_there() {
    let mut s: Solid<u8> = Solid::default();
    s.add(2, part(std::iter::empty()));
    for at in [Vec3::ZERO, Vec3::new(5.0, 0.5, 5.0), Vec3::splat(-300.0)] {
        assert_eq!(s.surface(at.x, at.z, at.y - 1.0, at.y + 1.0), None);
        assert!(s.push(at, 0.3).is_none());
        assert_eq!(s.headroom(at), None);
    }
    s.add(0, slab());
    assert_eq!(s.surface(5.0, 5.0, -1.0, 1.0).map(|(y, _)| y), Some(0.0));
    assert!(s.push(Vec3::new(9.8, 2.0, 5.0), 0.3).is_some());
    // Taken away, the empty one leaves the other as it was.
    s.remove(&2);
    assert_eq!(s.triangles(), 4);
}

/// A step of non-positive or non-finite time leaves the walker completely
/// untouched (even with jump input) and never queries the ground.
#[test]
fn a_step_of_no_time_moves_nothing() {
    use crate::{Foot, Ground};
    struct Counting {
        calls: usize,
    }
    impl Ground for Counting {
        fn ground(&mut self, _x: f64, _z: f64, _low: f64, _top: f64) -> Option<Foot> {
            self.calls += 1;
            None
        }
        fn stands(&mut self, _x: f64, _z: f64) -> bool {
            self.calls += 1;
            true
        }
        fn push(&mut self, _centre: DVec3, _r: f64) -> Option<(DVec3, DVec3)> {
            self.calls += 1;
            None
        }
    }
    let mut g = Field {
        height: |_x: f64, _z: f64| 0.0,
        reach: 0.5,
    };
    let mut w = Walker::new(DVec3::new(0.0, 0.1, 0.0), 0.0);
    walk(&mut w, &HIKER, &mut g, Wish::default(), 1.0, |_| {});
    assert!(w.grounded);
    let snap = (w.pos, w.vel, w.before, w.grounded);
    let jump_wish = Wish {
        go: glam::DVec2::Y,
        jump: true,
        ..Wish::default()
    };
    let mut probe = Counting { calls: 0 };
    for dt in [0.0, -0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        w.step(&HIKER, &mut probe, &jump_wish, dt);
        assert_eq!((w.pos, w.vel, w.before, w.grounded), snap, "dt={dt}");
    }
    assert_eq!(probe.calls, 0);
}
