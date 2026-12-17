//! The eye, the mouse's turn, the free-fly camera and the chase camera:
//! each promise checked with numbers worked out here.
// Tests may panic: that is how they fail.
#![allow(clippy::panic, clippy::unwrap_used, clippy::indexing_slicing)]

use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use view::{CLEARANCE, Chase, Eye, FASTEST_ABOVE, FLY_KEY, Fly, Flyer, Look, PITCH_LIMIT, fly};
use window::{Button, Capture, Input, KeyCode, MouseButton};

const DT: f32 = 1.0 / 60.0;

fn close(a: Vec3, b: Vec3) -> bool {
    a.distance(b) < 1e-5
}

/// The convention, with directions written out by hand: yaw 0 looks along
/// -z, a quarter turn right looks along +x, pitch up looks up; right is
/// the forward turned a quarter clockwise, level.
#[test]
fn the_eye_looks_as_the_convention_says() {
    let eye = |yaw: f32, pitch: f32| Eye {
        pos: Vec3::ZERO,
        yaw,
        pitch,
        roll: 0.0,
    };
    assert!(close(eye(0.0, 0.0).forward(), Vec3::NEG_Z));
    assert!(close(eye(FRAC_PI_2, 0.0).forward(), Vec3::X));
    assert!(close(eye(PI, 0.0).forward(), Vec3::Z));
    assert!(close(eye(-FRAC_PI_2, 0.0).forward(), Vec3::NEG_X));
    let half = std::f32::consts::FRAC_1_SQRT_2;
    assert!(close(
        eye(0.0, PI / 4.0).forward(),
        Vec3::new(0.0, half, -half)
    ));
    assert!(close(eye(0.0, 0.0).right(), Vec3::X));
    assert!(close(eye(FRAC_PI_2, 0.3).right(), Vec3::Z));
    // The view matrix takes the eye to the origin and its forward to -z.
    let e = Eye {
        pos: Vec3::new(3.0, 4.0, 5.0),
        yaw: 1.0,
        pitch: -0.4,
        roll: 0.0,
    };
    let v = e.view();
    assert!(close(v.transform_point3(e.pos), Vec3::ZERO));
    assert!(close(v.transform_vector3(e.forward()), Vec3::NEG_Z));
}

/// The rotation takes the eye's own axes to the world's: forward is
/// `forward()`, and up banks clockwise with the roll (a quarter roll puts
/// up where right was; written out by hand).
#[test]
fn the_rotation_is_the_eyes_axes_and_the_roll_banks_clockwise() {
    let level = Eye {
        pos: Vec3::ZERO,
        yaw: 0.0,
        pitch: 0.0,
        roll: FRAC_PI_2,
    };
    assert!(close(level.rotation() * Vec3::NEG_Z, Vec3::NEG_Z));
    assert!(close(level.up(), Vec3::X), "{}", level.up());
    let e = Eye {
        pos: Vec3::new(1.0, 2.0, 3.0),
        yaw: 2.2,
        pitch: -0.7,
        roll: 0.4,
    };
    assert!(close(e.rotation() * Vec3::NEG_Z, e.forward()));
    assert!(e.up().dot(e.forward()).abs() < 1e-5);
    // The view takes the eye's up to the screen's up.
    assert!(close(e.view().transform_vector3(e.up()), Vec3::Y));
}

/// An eye set from any attitude, a body upside down or nose straight up
/// included, looks along and up as that attitude does.
#[test]
fn an_eye_takes_any_attitude() {
    let rotations = [
        glam::Quat::IDENTITY,
        glam::Quat::from_rotation_z(PI),
        glam::Quat::from_rotation_x(FRAC_PI_2),
        glam::Quat::from_rotation_x(2.5) * glam::Quat::from_rotation_y(1.0),
        glam::Quat::from_axis_angle(Vec3::new(1.0, 2.0, -0.5).normalize(), 4.0),
    ];
    for q in rotations {
        let e = Eye::from_rotation(Vec3::ONE, q);
        assert_eq!(e.pos, Vec3::ONE);
        assert!(close(e.forward(), q * Vec3::NEG_Z), "{q}: {}", e.forward());
        assert!(close(e.up(), q * Vec3::Y), "{q}: {}", e.up());
    }
}

/// Looking straight up or down, however far the mouse goes, the pitch
/// stops at the limit and never flips: the eye still looks the same way
/// round (its forward keeps the yaw's level direction), up stays up, and
/// the view is a real matrix.
#[test]
fn looking_straight_up_or_down_never_flips() {
    for (yaw, push) in [(0.3, 1.0), (2.0, -1.0), (5.5, 1.0), (4.0, -1.0)] {
        let mut eye = Eye {
            pos: Vec3::ZERO,
            yaw,
            pitch: 0.0,
            roll: 0.0,
        };
        let level = Vec3::new(f32::sin(yaw), 0.0, -f32::cos(yaw));
        for step in [0.01, 0.4, 3.0, 100.0, 1e6] {
            eye.turn(Vec2::new(0.0, push * step));
            assert!(eye.pitch.abs() <= PITCH_LIMIT, "{}", eye.pitch);
            let f = eye.forward();
            let flat = Vec3::new(f.x, 0.0, f.z);
            assert!(flat.dot(level) > 0.0, "flipped: {f} for yaw {yaw}");
            assert!(eye.view().is_finite());
            let up = eye.view().inverse().transform_vector3(Vec3::Y);
            assert!(up.y > 0.0, "upside down: {up}");
        }
        assert_eq!(eye.pitch, push * PITCH_LIMIT);
    }
    // Facing straight up or down from where it stands: held at the limit.
    let up = Eye::looking(Vec3::ZERO, Vec3::Y);
    assert_eq!(up.pitch, PITCH_LIMIT);
    let down = Eye::looking(Vec3::ZERO, Vec3::NEG_Y);
    assert_eq!(down.pitch, -PITCH_LIMIT);
}

/// The yaw wraps into 0..2π both ways; a turn that is not a number turns
/// nothing.
#[test]
fn the_yaw_wraps_and_nonsense_turns_nothing() {
    let mut eye = Eye::default();
    eye.turn(Vec2::new(TAU + 1.0, 0.0));
    assert!((eye.yaw - 1.0).abs() < 1e-5, "{}", eye.yaw);
    eye.turn(Vec2::new(-3.0, 0.0));
    assert!((eye.yaw - (TAU - 2.0)).abs() < 1e-5, "{}", eye.yaw);
    let before = eye;
    for bad in [Vec2::new(f32::NAN, 0.0), Vec2::new(0.0, f32::INFINITY)] {
        eye.turn(bad);
        assert_eq!(eye, before);
    }
}

/// A free cursor at the window, with or without the pointer held: (focus,
/// capture, buttons held, raw motion, cursor motion).
fn input(captured: Capture, held: &[MouseButton], look: [f32; 2], cursor: [f32; 2]) -> Input {
    let mut i = focused();
    i.captured = captured;
    i.look = look;
    i.cursor_delta = cursor;
    for b in held {
        i.press(Button::Mouse(*b));
    }
    i
}

/// A window's input with focus and nothing done.
fn focused() -> Input {
    let mut i = Input::default();
    i.focused = true;
    i
}

/// The mouse turns by the sensitivity and invert: 100 pixels right at
/// sensitivity 2 is 0.44 rad right; 50 pixels down is 0.11 rad down at 1,
/// up when inverted.
#[test]
fn the_mouse_turns_by_the_sensitivity_and_invert() {
    let i = input(Capture::Locked, &[], [100.0, 50.0], [0.0; 2]);
    let t = Look {
        sensitivity: 2.0,
        invert: false,
    }
    .turn(&i);
    assert!((t - Vec2::new(0.44, -0.22)).length() < 1e-6, "{t}");
    let t = Look {
        sensitivity: 1.0,
        invert: true,
    }
    .turn(&i);
    assert!((t - Vec2::new(0.22, 0.11)).length() < 1e-6, "{t}");
    // A sensitivity out of its range is held in it (0.02 to 8).
    let wild = Look {
        sensitivity: 1e9,
        invert: false,
    };
    assert!((wild.turn(&i).x - 100.0 * 8.0 * 0.0022).abs() < 1e-5);
}

/// While the pointer is held the raw motion turns, and a free cursor's
/// motion never does. Where the platform refused to hold the pointer
/// (nothing is held although the game asked), the cursor dragged with a
/// mouse button down turns instead, so mouse look is never lost; a cursor
/// crossing with no button down, or a window without focus, turns nothing.
#[test]
fn a_refused_grab_still_looks_by_dragging() {
    let look = Look::default();
    let s = Look::RADIANS_PER_PIXEL;
    let held = input(Capture::Locked, &[], [10.0, 0.0], [500.0, 300.0]);
    assert_eq!(look.turn(&held), Vec2::new(10.0 * s, 0.0));
    let confined = input(
        Capture::Confined,
        &[MouseButton::Left],
        [0.0, 4.0],
        [9.0, 9.0],
    );
    assert_eq!(look.turn(&confined), Vec2::new(0.0, -4.0 * s));
    for b in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] {
        let dragged = input(Capture::Off, &[b], [0.0; 2], [20.0, -5.0]);
        assert_eq!(look.turn(&dragged), Vec2::new(20.0 * s, 5.0 * s), "{b:?}");
    }
    let crossing = input(Capture::Off, &[], [0.0; 2], [400.0, 200.0]);
    assert_eq!(look.turn(&crossing), Vec2::ZERO);
    let mut away = input(Capture::Off, &[MouseButton::Left], [0.0; 2], [400.0, 200.0]);
    away.focused = false;
    assert_eq!(look.turn(&away), Vec2::ZERO);
}

/// Flying never goes under the ground (plus the clearance), whatever the
/// keys ask, over hills and holes; nonsense steps move nothing.
#[test]
fn flying_never_goes_under_the_ground() {
    let ground = |x: f32, z: f32| (x * 0.1).sin() * 20.0 + z * 0.05;
    let mut eye = Eye {
        pos: Vec3::new(0.0, 30.0, 0.0),
        yaw: 0.3,
        pitch: -0.8,
        roll: 0.0,
    };
    for i in 0..2000 {
        let ask = Fly {
            dir: Vec3::new(0.3, -1.0, 1.0),
            turn: Vec2::new(0.01, if i % 300 < 150 { -0.02 } else { 0.02 }),
            fast: i % 2 == 0,
        };
        fly(&mut eye, ask, DT, ground);
        assert!(
            eye.pos.y >= ground(eye.pos.x, eye.pos.z) + CLEARANCE - 1e-3,
            "under the ground at {}",
            eye.pos
        );
    }
    let at = eye.pos;
    let nonsense = Fly {
        dir: Vec3::new(f32::NAN, 0.0, 1.0),
        ..Fly::default()
    };
    fly(&mut eye, nonsense, DT, ground);
    assert_eq!(eye.pos, at);
}

/// Forward at full speed from 1 m over flat ground goes (8 + 0.8) m/s,
/// six times that with Shift; up rises, and the clearance holds the eye
/// up when it sinks.
#[test]
fn flying_goes_as_fast_as_its_height_says() {
    let flat = |_: f32, _: f32| 0.0;
    let start = Eye {
        pos: Vec3::new(0.0, 1.0, 0.0),
        yaw: 0.0,
        pitch: 0.0,
        roll: 0.0,
    };
    let mut eye = start;
    let ahead = Fly {
        dir: Vec3::Z,
        ..Fly::default()
    };
    fly(&mut eye, ahead, 1.0, flat);
    assert!(close(eye.pos, Vec3::new(0.0, 1.0, -8.8)), "{}", eye.pos);
    let mut fast = start;
    fly(
        &mut fast,
        Fly {
            fast: true,
            ..ahead
        },
        0.5,
        flat,
    );
    assert!(close(fast.pos, Vec3::new(0.0, 1.0, -26.4)), "{}", fast.pos);
    let mut sink = start;
    fly(
        &mut sink,
        Fly {
            dir: Vec3::NEG_Y,
            ..Fly::default()
        },
        1.0,
        flat,
    );
    assert_eq!(sink.pos.y, CLEARANCE);
}

/// With no ground at all (space) flying goes at the speed of the highest
/// height, (8 + 0.8 x 2000) m/s, and nothing holds it up.
#[test]
fn flying_with_no_ground_goes_at_the_fastest_height() {
    let none = |_: f32, _: f32| f32::MIN;
    let mut eye = Eye::default();
    let ahead = Fly {
        dir: Vec3::new(0.0, -1.0, 0.0),
        ..Fly::default()
    };
    fly(&mut eye, ahead, 0.5, none);
    let want = -(8.0 + 0.8 * FASTEST_ABOVE) * 0.5;
    assert!((eye.pos.y - want).abs() < 1e-2, "{}", eye.pos.y);
}

/// A level fly camera only moves: dragging the mouse turns nothing.
#[test]
fn a_level_fly_camera_never_turns() {
    let flat = |_: f32, _: f32| 0.0;
    let mut flyer = Flyer::level();
    let mut i = input(Capture::Locked, &[], [300.0, -200.0], [0.0; 2]);
    i.press(Button::Key(FLY_KEY));
    i.press(Button::Key(KeyCode::KeyD));
    let start = Eye {
        pos: Vec3::new(0.0, 50.0, 0.0),
        yaw: 0.0,
        pitch: -PITCH_LIMIT,
        roll: 0.0,
    };
    let e = flyer.frame(&i, &Look::default(), start, DT, flat).unwrap();
    assert_eq!((e.yaw, e.pitch), (start.yaw, start.pitch));
    assert!(e.pos.x > 0.0, "D moves it right: {}", e.pos);
}

/// The fly key switches the fly camera on at the game's own eye and off
/// again; while on it flies by the keys, and the game's eye does not move
/// it.
#[test]
fn the_fly_key_switches_the_fly_camera_at_the_games_eye() {
    let flat = |_: f32, _: f32| 0.0;
    let look = Look::default();
    let game = Eye {
        pos: Vec3::new(5.0, 10.0, 5.0),
        yaw: 1.0,
        pitch: 0.2,
        roll: 0.0,
    };
    let mut flyer = Flyer::default();
    let quiet = focused();
    assert_eq!(flyer.frame(&quiet, &look, game, DT, flat), None);
    let mut press = quiet.clone();
    press.press(Button::Key(FLY_KEY));
    assert_eq!(flyer.frame(&press, &look, game, DT, flat), Some(game));
    let mut ahead = quiet.clone();
    ahead.press(Button::Key(KeyCode::KeyW));
    ahead.seen();
    let moved = flyer
        .frame(&ahead, &look, Eye::default(), DT, flat)
        .unwrap();
    assert!(moved.pos.distance(game.pos) > 0.0);
    assert_eq!((moved.yaw, moved.pitch), (game.yaw, game.pitch));
    assert_eq!(flyer.eye(), Some(moved));
    assert_eq!(flyer.frame(&press, &look, game, DT, flat), None);
    assert_eq!(flyer.eye(), None);
}

#[test]
fn chase_settles_behind_and_above_a_steady_body() {
    let ground = |_: f32, _: f32| 0.0;
    let mut chase = Chase::new(Eye {
        pos: Vec3::new(50.0, 40.0, 50.0),
        yaw: 0.0,
        pitch: 0.0,
        roll: 0.0,
    });
    let heading = Vec3::new(1.0, 0.0, 0.0);
    let mut target = Vec3::ZERO;
    for _ in 0..600 {
        target += heading * 0.1;
        chase.follow(target, heading, DT, ground);
    }
    let back = target - chase.eye.pos;
    assert!(back.dot(heading) > 0.0, "camera should trail the body");
    assert!(
        chase.eye.pos.y > target.y,
        "camera should be above the body"
    );
    assert!(
        chase.eye.forward().dot(back.normalize()) > 0.95,
        "camera should look at the body"
    );
}

/// However fast the body goes, the camera keeps the distance asked for, and
/// bumps under the body hardly move it.
#[test]
fn chase_keeps_its_distance_at_speed_and_rides_out_bumps() {
    let ground = |_: f32, _: f32| -10.0;
    for speed in [5.0, 35.0] {
        let mut chase = Chase::new(Eye {
            pos: Vec3::new(0.0, 2.0, 6.0),
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
        });
        let heading = Vec3::NEG_Z;
        let (mut target, mut lowest, mut highest) = (Vec3::ZERO, f32::MAX, f32::MIN);
        for i in 0..600 {
            let t = i as f32 / 60.0;
            // Bumps at 8 Hz, 0.15 m high.
            target = heading * speed * t + Vec3::Y * 0.15 * (t * 50.0).sin();
            chase.follow(target, heading, DT, ground);
            if i > 300 {
                lowest = lowest.min(chase.eye.pos.y);
                highest = highest.max(chase.eye.pos.y);
            }
        }
        let back = (target - chase.eye.pos) * Vec3::new(1.0, 0.0, 1.0);
        assert!(
            (back.length() - chase.behind).abs() < 0.3,
            "{} m behind at {speed} m/s",
            back.length()
        );
        assert!(
            highest - lowest < 0.06,
            "the eye bobbed {} m",
            highest - lowest
        );
    }
}

/// The chase camera never goes under the ground either.
#[test]
fn chase_stays_above_the_ground() {
    let ground = |x: f32, _: f32| 5.0 + x * 0.5;
    let mut chase = Chase::new(Eye::default());
    for i in 0..600 {
        let target = Vec3::new(i as f32 * 0.2, 6.0, 0.0);
        chase.follow(target, Vec3::X, DT, ground);
        let p = chase.eye.pos;
        assert!(p.y >= ground(p.x, p.z) + CLEARANCE - 1e-4, "{p}");
    }
}
