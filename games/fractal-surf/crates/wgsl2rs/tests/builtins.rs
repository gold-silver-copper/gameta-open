//! Every builtin and operator form (`fixtures/builtins.wgsl`) on a couple
//! of inputs, scalar and vector, against values worked out by hand from the
//! WGSL specification.

use glam::{IVec2, IVec3, Mat2, Mat3, UVec2, UVec4, Vec2, Vec3, Vec4};

mod b {
    include!(concat!(env!("OUT_DIR"), "/builtins.rs"));
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-5 * (1.0 + b.abs())
}

fn close3(a: Vec3, b: Vec3) -> bool {
    close(a.x, b.x) && close(a.y, b.y) && close(a.z, b.z)
}

const PI: f32 = std::f32::consts::PI;

#[test]
fn rounding_and_remainders_are_wgsls() {
    let g = b::Globals::default();
    // Halves go to the even neighbour.
    for (x, rounded) in [(2.5, 2.0), (3.5, 4.0), (-2.5, -2.0), (0.5, 0.0), (1.4, 1.0)] {
        assert_eq!(b::b_round(&g, x), rounded);
    }
    assert_eq!(
        b::b_sign(&g, Vec3::new(-3.0, 0.0, 2.0)),
        Vec3::new(-1.0, 0.0, 1.0)
    );
    assert_eq!(b::b_sign_i(&g, -9), -1);
    assert_eq!(b::b_sign_i(&g, 0), 0);
    // `fract` is what is left above the floor, so never negative.
    assert_eq!(b::b_fract(&g, -0.25), 0.75);
    assert_eq!(b::b_fract(&g, 2.5), 0.5);
    // `%` keeps the dividend's sign.
    assert_eq!(b::b_rem(&g, -7.5, 2.0), -1.5);
    assert_eq!(b::b_rem(&g, 7.5, -2.0), 1.5);
    assert_eq!(
        b::b_rem_v(&g, Vec2::new(-7.5, 7.5), Vec2::splat(2.0)),
        Vec2::new(-1.5, 1.5)
    );
    assert_eq!(b::b_abs(&g, Vec2::new(-1.5, 2.0)), Vec2::new(1.5, 2.0));
    assert_eq!(b::b_floors(&g, -1.5), Vec3::new(-2.0, -1.0, -1.0));
    assert_eq!(b::b_modf(&g, -1.75), Vec2::new(-0.75, -1.0));
    assert_eq!(b::b_frexp(&g, 8.0), Vec2::new(0.5, 4.0));
    assert_eq!(b::b_frexp(&g, -0.75), Vec2::new(-0.75, 0.0));
    assert_eq!(b::b_frexp(&g, 0.0), Vec2::ZERO);
    assert_eq!(b::b_ldexp(&g, 0.75, 3), 6.0);
    assert_eq!(b::b_ldexp(&g, 1.0, -2), 0.25);
    assert_eq!(b::b_fma(&g, 2.0, 3.0, 4.0), 10.0);
}

#[test]
fn blends_clamps_and_choices() {
    let g = b::Globals::default();
    let mixed = b::b_mix(
        &g,
        Vec3::new(0.0, 10.0, -4.0),
        Vec3::new(4.0, 20.0, 4.0),
        0.25,
    );
    assert_eq!(mixed, Vec3::new(1.0, 12.5, -2.0));
    assert_eq!(
        b::b_mix_v(&g, Vec2::ZERO, Vec2::splat(10.0), Vec2::new(0.5, 1.0)),
        Vec2::new(5.0, 10.0)
    );
    assert_eq!(b::b_smoothstep(&g, 0.0, 2.0, 1.0), 0.5);
    assert_eq!(b::b_smoothstep(&g, 0.0, 2.0, -1.0), 0.0);
    assert_eq!(b::b_smoothstep(&g, 0.0, 2.0, 3.0), 1.0);
    assert_eq!(b::b_smoothstep(&g, 0.0, 4.0, 1.0), 0.15625);
    assert_eq!(
        b::b_step(&g, Vec2::ONE, Vec2::new(0.5, 1.0)),
        Vec2::new(0.0, 1.0)
    );
    assert_eq!(b::b_clamp(&g, 5.0, 0.0, 1.0), 1.0);
    assert_eq!(b::b_clamp(&g, -5.0, 0.0, 1.0), 0.0);
    // With the bounds crossed it is still min(max(x, low), high).
    assert_eq!(b::b_clamp(&g, 5.0, 3.0, 1.0), 1.0);
    assert_eq!(b::b_clamp_i(&g, -7, -2, 3), -2);
    assert_eq!(b::b_clamp_i(&g, 7, -2, 3), 3);
    let clamped = b::b_clamp_v(
        &g,
        Vec3::new(-1.0, 0.5, 9.0),
        Vec3::ZERO,
        Vec3::new(1.0, 1.0, 2.0),
    );
    assert_eq!(clamped, Vec3::new(0.0, 0.5, 2.0));
    assert_eq!(
        b::b_saturate(&g, Vec2::new(-1.0, 0.25)),
        Vec2::new(0.0, 0.25)
    );
    assert_eq!(b::b_saturate(&g, Vec2::new(2.0, 1.0)), Vec2::ONE);
    // `select` gives its second where the condition holds.
    assert_eq!(b::b_select(&g, 1.0, 2.0, true), 2.0);
    assert_eq!(b::b_select(&g, 1.0, 2.0, false), 1.0);
    let chosen = b::b_select_v(&g, Vec3::new(1.0, 5.0, 3.0), Vec3::new(2.0, 4.0, 3.0));
    assert_eq!(chosen, Vec3::new(2.0, 5.0, 3.0));
    let both = b::b_minmax(&g, Vec3::new(1.0, 5.0, -2.0), Vec3::new(3.0, 4.0, -2.0));
    assert_eq!(both, Vec3::new(31.0, 54.0, -22.0));
    assert_eq!(
        b::b_minmax_i(&g, IVec2::new(1, -5), IVec2::new(3, 4)),
        IVec2::new(31, 35)
    );
    assert!(b::b_any(&g, Vec3::new(-1.0, -1.0, 1.0)));
    assert!(!b::b_any(&g, Vec3::splat(-1.0)));
    assert!(b::b_all(&g, Vec3::ONE));
    assert!(!b::b_all(&g, Vec3::new(1.0, -1.0, 1.0)));
}

#[test]
fn powers_roots_and_angles() {
    let g = b::Globals::default();
    let powers = b::b_exp(&g, 2.0);
    let expected = Vec4::new(8.0, 7.389_056, 4.0, std::f32::consts::LN_2);
    assert!((powers - expected).abs().max_element() < 1e-5, "{powers}");
    assert_eq!(b::b_roots(&g, 4.0), Vec3::new(2.0, 2.0, 0.5));
    assert_eq!(b::b_sqrt_v(&g, Vec2::new(4.0, 9.0)), Vec2::new(2.0, 3.0));
    assert_eq!(b::b_trig(&g, 0.0), Vec3::new(0.0, 1.0, 0.0));
    assert!(close3(
        b::b_trig(&g, PI / 6.0),
        Vec3::new(0.5, 0.866_025_4, 0.577_350_3)
    ));
    assert!(close3(
        b::b_inverse_trig(&g, 0.5),
        Vec3::new(PI / 6.0, PI / 3.0, 0.463_647_6)
    ));
    // The first argument is the height, so this is in the second quadrant.
    assert!(close(b::b_atan2(&g, 1.0, -1.0), 0.75 * PI));
    assert!(close(b::b_atan2(&g, -1.0, 0.0), -0.5 * PI));
    assert!(close3(
        b::b_hyperbolic(&g, 1.0),
        Vec3::new(1.175_201_2, 1.543_080_6, 0.761_594_2)
    ));
    assert!(close3(
        b::b_inverse_hyperbolic(&g, 0.5),
        Vec3::new(0.481_211_8, 0.962_423_7, 0.549_306_1)
    ));
    let angles = b::b_angles(&g, PI);
    assert!(
        close(angles.x, 180.0) && close(angles.y, 0.054_831_14),
        "{angles}"
    );
}

#[test]
fn geometry() {
    let g = b::Globals::default();
    assert_eq!(
        b::b_geometry(&g, Vec3::new(3.0, 4.0, 0.0), Vec3::ZERO),
        Vec3::new(5.0, 5.0, 0.0)
    );
    let measured = b::b_geometry(&g, Vec3::new(3.0, 4.0, 0.0), Vec3::new(1.0, 2.0, 3.0));
    assert!(close3(measured, Vec3::new(5.0, 17.0f32.sqrt(), 11.0)));
    assert_eq!(b::b_cross(&g, Vec3::X, Vec3::Y), Vec3::Z);
    assert!(close3(
        b::b_normalize(&g, Vec3::new(3.0, 0.0, 4.0)),
        Vec3::new(0.6, 0.0, 0.8)
    ));
    assert_eq!(
        b::b_reflect(&g, Vec3::new(1.0, -1.0, 0.0), Vec3::Y),
        Vec3::new(1.0, 1.0, 0.0)
    );
    // Straight down through a surface goes straight on; a grazing ray
    // into the thinner side is reflected entirely, which reads as zero.
    assert_eq!(b::b_refract(&g, -Vec3::Y, Vec3::Y, 0.5), -Vec3::Y);
    assert_eq!(
        b::b_refract(&g, Vec3::new(0.8, -0.6, 0.0), Vec3::Y, 2.0),
        Vec3::ZERO
    );
    assert_eq!(b::b_face_forward(&g, Vec3::Z, -Vec3::Z, Vec3::Z), Vec3::Z);
    assert_eq!(b::b_face_forward(&g, Vec3::Z, Vec3::Z, Vec3::Z), -Vec3::Z);
}

#[test]
fn bits() {
    let g = b::Globals::default();
    assert_eq!(b::b_bits(&g, 0xf0), UVec4::new(4, 24, 4, 0x0f00_0000));
    assert_eq!(b::b_bits(&g, 0), UVec4::new(0, 32, 32, 0));
    // -1 where no bit answers; a negative's leading bit is its highest 0.
    assert_eq!(b::b_first_bits(&g, 0), IVec2::splat(-1));
    assert_eq!(b::b_first_bits(&g, -1), IVec2::new(-1, 0));
    assert_eq!(b::b_first_bits(&g, 8), IVec2::new(3, 3));
    assert_eq!(b::b_first_bits(&g, -8), IVec2::new(2, 3));
    assert_eq!(b::b_first_bits_u(&g, 0), UVec2::splat(u32::MAX));
    assert_eq!(b::b_first_bits_u(&g, 0x8000_0000), UVec2::splat(31));
    // A signed field is extended from its top bit.
    assert_eq!(b::b_extract(&g, 0xf0, 4, 4), -1);
    assert_eq!(b::b_extract(&g, 0x50, 4, 4), 5);
    assert_eq!(b::b_extract(&g, -1, 0, 32), -1);
    assert_eq!(b::b_extract_u(&g, 0xf0, 4, 4), 15);
    // An offset and count past the word are clamped into it.
    assert_eq!(b::b_extract_u(&g, u32::MAX, 40, 5), 0);
    assert_eq!(b::b_extract_u(&g, u32::MAX, 28, 16), 15);
    assert_eq!(b::b_insert(&g, 0, 0xff, 4, 4), 0xf0);
    assert_eq!(b::b_insert(&g, u32::MAX, 0, 0, 32), 0);
    assert_eq!(b::b_insert(&g, 5, 9, 32, 4), 5);
}

#[test]
fn matrices() {
    let g = b::Globals::default();
    let m = Mat3::from_cols(
        Vec3::new(1.0, 2.0, 3.0),
        Vec3::new(4.0, 5.0, 6.0),
        Vec3::new(7.0, 8.0, 9.0),
    );
    let rows = Mat3::from_cols(
        Vec3::new(1.0, 4.0, 7.0),
        Vec3::new(2.0, 5.0, 8.0),
        Vec3::new(3.0, 6.0, 9.0),
    );
    assert_eq!(b::b_transpose(&g, m), rows);
    assert_eq!(
        b::b_determinant(&g, Mat3::from_diagonal(Vec3::new(2.0, 3.0, 4.0))),
        24.0
    );
    let v = Vec3::new(1.0, 0.0, 2.0);
    // A matrix times a vector mixes its columns; a vector times a matrix
    // dots with each of them.
    assert_eq!(b::b_mat_vec(&g, m, v), Vec3::new(15.0, 18.0, 21.0));
    assert_eq!(b::b_vec_mat(&g, v, m), Vec3::new(7.0, 16.0, 25.0));
    let a = Mat2::from_cols(Vec2::new(1.0, 2.0), Vec2::new(3.0, 4.0));
    let swap = Mat2::from_cols(Vec2::Y, Vec2::X);
    assert_eq!(
        b::b_mat_mat(&g, a, swap),
        Mat2::from_cols(Vec2::new(3.0, 4.0), Vec2::new(1.0, 2.0))
    );
}

#[test]
fn vectors_are_built_converted_and_assigned_through() {
    let g = b::Globals::default();
    assert_eq!(
        b::b_scalar_vec(&g, 2.0, Vec3::new(1.0, 2.0, 4.0)),
        Vec3::new(1.0, 7.0, 17.5)
    );
    let built = b::b_construct(&g, 1.0, Vec2::new(2.0, 3.0), Vec3::new(4.0, 5.0, 6.0));
    assert_eq!(built, Vec4::new(10.0, 16.0, 15.0, 12.0));
    // To an integer: toward zero, and no further than it reaches.
    assert_eq!(
        b::b_convert(&g, Vec3::new(1.9, -1.9, 3e9)),
        IVec3::new(1, -1, i32::MAX)
    );
    assert_eq!(
        b::b_convert_u(&g, IVec3::new(-1, 2, 0)),
        Vec3::new(4_294_967_296.0, 2.0, 0.0)
    );
    assert_eq!(b::b_bool(&g, Vec2::new(0.0, -3.0)), Vec2::new(0.0, 1.0));
    assert_eq!(
        b::b_swizzle(&g, Vec4::new(1.0, 2.0, 3.0, 4.0)),
        Vec4::new(3.0, 4.0, 2.0, 2.0)
    );
    assert_eq!(
        b::b_assign(&g, Vec3::new(1.0, 2.0, 3.0)),
        Vec3::new(7.0, 4.0, 15.0)
    );
}
