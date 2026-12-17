//! A world in the style of the real ones (`fixtures/sdf.wgsl`), transpiled
//! by the build script and called here natively, against values worked out
//! by hand or by plain Rust written in this file.

use glam::{IVec3, Mat3, Vec3, Vec4};

mod sdf {
    include!(concat!(env!("OUT_DIR"), "/sdf.rs"));
}

use sdf::{Ball, Globals, Sample, Scene};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-5 * (1.0 + b.abs())
}

fn words(floats: &[f32]) -> Vec<u32> {
    floats.iter().map(|x| x.to_bits()).collect()
}

/// Three balls, as their buffer holds them, with a ragged end the GPU
/// would not count as a fourth.
fn ball_words() -> Vec<u32> {
    words(&[
        0.0, 0.0, 0.0, 1.0, 10.0, 0.0, 0.0, 2.0, 0.0, 5.0, 0.0, 0.5, 7.0, 7.0,
    ])
}

/// A scene at the origin, unturned, counting `count` balls.
fn plain_scene(count: u32) -> Scene {
    Scene {
        count,
        turn: Mat3::IDENTITY,
        ..Scene::default()
    }
}

#[test]
fn a_struct_is_read_from_the_words_of_its_buffer() {
    // A vec3 takes three words and the next member the fourth; a mat3x3's
    // columns are padded to four words each (the 99s must be skipped).
    let mut buffer = words(&[1.0, 2.0, 3.0]);
    buffer.push(7);
    buffer.extend(words(&[
        0.0, 0.0, -1.0, 99.0, 0.0, 1.0, 0.0, 99.0, 1.0, 0.0, 0.0, 99.0,
    ]));
    buffer.extend(words(&[1.0, 10.0, 100.0, 1000.0, 2.0, 20.0, 200.0, 2000.0]));
    assert_eq!(Scene::WORDS, 24);
    assert_eq!(buffer.len(), Scene::WORDS);
    let scene = Scene::from_words(&buffer);
    let expected = Scene {
        origin: Vec3::new(1.0, 2.0, 3.0),
        count: 7,
        turn: Mat3::from_cols(Vec3::new(0.0, 0.0, -1.0), Vec3::Y, Vec3::X),
        weights: [
            Vec4::new(1.0, 10.0, 100.0, 1000.0),
            Vec4::new(2.0, 20.0, 200.0, 2000.0),
        ],
    };
    assert_eq!(scene, expected);
    // Words that are not there read as zero, which is also the default
    // (WGSL's zero value: a zero matrix, not the identity).
    assert_eq!(Scene::from_words(&[]), Scene::default());
    assert_eq!(Ball::WORDS, 4);
    let balls = sdf::balls_from_words(&ball_words());
    assert_eq!(balls.len(), 3);
    assert_eq!(
        balls.get(1),
        Some(&Ball {
            centre: Vec3::new(10.0, 0.0, 0.0),
            radius: 2.0
        })
    );
}

#[test]
fn storage_buffers_are_read_through_globals() {
    let balls = sdf::balls_from_words(&ball_words());
    let heights = sdf::heights_from_words(&words(&[
        1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0,
    ]));
    let mut scene = plain_scene(2);
    scene.weights = [
        Vec4::new(1.0, 10.0, 100.0, 1000.0),
        Vec4::new(2.0, 20.0, 200.0, 2000.0),
    ];
    let g = Globals {
        scene: &scene,
        balls: &balls,
        heights: &heights,
    };

    // On the second ball's centre: its radius deep, and its index the tone.
    assert_eq!(
        sdf::nearest_ball(&g, Vec3::new(10.0, 0.0, 0.0)),
        Sample {
            d: -2.0,
            tone: 1.0,
            glow: 0.0
        }
    );
    // The scene counts two balls, so the third is not seen...
    assert_eq!(sdf::nearest_ball(&g, Vec3::new(0.0, 5.0, 0.0)).d, 4.0);
    // ...and a count past the buffer's end stops at its end.
    let all = plain_scene(9);
    let g_all = Globals { scene: &all, ..g };
    assert_eq!(
        sdf::nearest_ball(&g_all, Vec3::new(0.0, 5.0, 0.0)),
        Sample {
            d: -0.5,
            tone: 2.0,
            glow: 0.0
        }
    );

    // An index out of range reads the nearest element; an empty buffer, zero.
    assert_eq!(sdf::ball_radius(&g, 1), 2.0);
    assert_eq!(sdf::ball_radius(&g, 99), 0.5);
    let empty = Globals { balls: &[], ..g };
    assert_eq!(sdf::ball_radius(&empty, 0), 0.0);
    assert_eq!(sdf::nearest_ball(&empty, Vec3::ZERO).d, 1e30);
    assert_eq!(sdf::height(&g, 1, 2), 7.0 * 200.0);
    assert_eq!(sdf::height(&g, -5, 9), 4.0 * 1000.0);
    assert_eq!(sdf::height(&g, 7, 0), 9.0 * 2.0);

    // A turned, moved scene, against the same sum written here.
    let turned = Scene {
        origin: Vec3::new(1.0, -2.0, 0.5),
        turn: Mat3::from_rotation_z(0.7),
        ..plain_scene(3)
    };
    let g_turned = Globals {
        scene: &turned,
        ..g
    };
    let p = Vec3::new(3.0, 4.0, -1.0);
    let nearest = balls
        .iter()
        .map(|b| (turned.turn * (p - turned.origin) - b.centre).length() - b.radius)
        .fold(f32::INFINITY, f32::min);
    assert!(close(sdf::nearest_ball(&g_turned, p).d, nearest));
}

/// `hash_u32`, written again with Rust's own wrapping arithmetic.
fn hash(x: u32) -> u32 {
    let mut h = x;
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^ (h >> 16)
}

/// `fold_fractal`, written again: the distance and the steps taken.
fn fold(p0: Vec3, most: u32) -> (f32, u32) {
    let (mut p, mut scale, mut steps) = (p0, 1.0f32, 0u32);
    for _ in 0..most {
        p = p.abs();
        if p.x < p.y {
            p = Vec3::new(p.y, p.x, p.z);
        }
        if p.x < p.z {
            p = Vec3::new(p.z, p.y, p.x);
        }
        p = p * 2.0 - Vec3::ONE;
        scale *= 2.0;
        steps += 1;
        if p.dot(p) > 64.0 {
            break;
        }
    }
    ((p.length() - 1.0) / scale, steps)
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b * (1.0 - h) + a * h - k * h * (1.0 - h)
}

#[test]
fn a_fractal_folds_hashes_and_blends_as_wgsl_says() {
    let scene = plain_scene(3);
    let balls = sdf::balls_from_words(&ball_words());
    let g = Globals {
        scene: &scene,
        balls: &balls,
        heights: &[],
    };

    // The hash: wrapping multiplies and shifts, bit for bit.
    assert_eq!(sdf::hash_u32(&g, 0), 0);
    for x in [1, 2, 0xdead_beef, u32::MAX] {
        assert_eq!(sdf::hash_u32(&g, x), hash(x));
    }
    // A negative cell's bits are taken as they are.
    let cell = IVec3::new(-1, 2, -3);
    let h = hash(u32::MAX ^ hash(2 ^ hash((-3i32 as u32) ^ 5)));
    let hashed = sdf::hash_cell(&g, cell, 5);
    assert_eq!(hashed, (h >> 8) as f32 / 16_777_216.0);
    assert!((0.0..1.0).contains(&hashed));
    assert_eq!(sdf::float_bits(&g, 1.0), 0x3f80_0000);

    // The fold: (1, 1, 1) is its fixed point, so it runs all six steps;
    // (3, 0, 0) escapes on the second and breaks out.
    let mut steps = 99;
    let d = sdf::fold_fractal(&g, Vec3::ONE, 6, &mut steps);
    assert_eq!(steps, 6);
    assert!(close(d, (3.0f32.sqrt() - 1.0) / 64.0));
    let d = sdf::fold_fractal(&g, Vec3::new(3.0, 0.0, 0.0), 6, &mut steps);
    assert_eq!(steps, 2);
    assert!(close(d, (83.0f32.sqrt() - 1.0) / 4.0));
    for p in [
        Vec3::new(0.3, -0.7, 0.2),
        Vec3::new(-1.2, 0.4, 2.5),
        Vec3::new(0.01, 0.02, -0.03),
    ] {
        let mut steps = 0;
        let d = sdf::fold_fractal(&g, p, 5, &mut steps);
        assert_eq!((d, steps), fold(p, 5));
        assert!(close(
            sdf::field(&g, p),
            smin(sdf::nearest_ball(&g, p).d, fold(p, 6).0, 0.3)
        ));
    }

    // The smooth minimum: the lesser when far apart, below both when level.
    assert!(close(sdf::smin(&g, 1.0, 2.0, 0.5), 1.0));
    assert!(close(sdf::smin(&g, 1.0, 1.0, 0.4), 0.9));

    // A quarter turn about y takes x to -z.
    let turned = sdf::turned(&g, Vec3::X, std::f32::consts::FRAC_PI_2);
    assert!((turned - Vec3::new(0.0, 0.0, -1.0)).length() < 1e-6);
}

#[test]
fn loops_and_switches_take_the_paths_wgsl_takes() {
    let scene = plain_scene(0);
    let g = Globals {
        scene: &scene,
        balls: &[],
        heights: &[],
    };

    // `continue` still runs the `continuing` part: 1 + 3 + 5 + 7 + 9.
    assert_eq!(sdf::sum_odd(&g, 10), 25);
    assert_eq!(sdf::sum_odd(&g, 0), 0);

    let p = Vec3::new(1.0, -4.0, 2.0);
    assert_eq!(
        sdf::shape(&g, 0, Vec3::new(3.0, 0.0, 0.0)),
        Sample {
            d: 2.0,
            tone: 0.5,
            glow: 0.0
        }
    );
    // Two cases share a body.
    assert_eq!(
        sdf::shape(&g, 1, p),
        Sample {
            d: 3.0,
            tone: 0.25,
            glow: 1.0
        }
    );
    assert_eq!(
        sdf::shape(&g, 2, p),
        Sample {
            d: 3.0,
            tone: 0.25,
            glow: 2.0
        }
    );
    // A `break` leaves the switch, not the function.
    assert_eq!(
        sdf::shape(&g, 3, Vec3::Y),
        Sample {
            d: 1e30,
            tone: 0.5,
            glow: 3.0
        }
    );
    assert_eq!(
        sdf::shape(&g, 3, p),
        Sample {
            d: -4.0,
            tone: 0.5,
            glow: 3.0
        }
    );
    // The default returns from inside.
    assert_eq!(
        sdf::shape(&g, 9, p),
        Sample {
            d: -1e30,
            tone: 0.0,
            glow: 1.0
        }
    );
    assert_eq!(
        sdf::shape(&g, -1, p),
        Sample {
            d: -1e30,
            tone: 0.0,
            glow: 1.0
        }
    );
}
