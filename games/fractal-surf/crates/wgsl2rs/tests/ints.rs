//! Where WGSL's integers and indices differ from Rust's
//! (`fixtures/ints.wgsl`): every value here is what the WGSL specification
//! says, worked out by hand.

use glam::{IVec2, IVec3, Mat2, Vec2, Vec3};

mod ints {
    include!(concat!(env!("OUT_DIR"), "/ints.rs"));
}

const MAX: i32 = i32::MAX;
const MIN: i32 = i32::MIN;

#[test]
fn integer_arithmetic_wraps() {
    let g = ints::Globals::default();
    assert_eq!(ints::add(&g, MAX, 1), MIN);
    assert_eq!(ints::sub_u(&g, 0, 1), u32::MAX);
    assert_eq!(ints::mul(&g, 65_536, 65_536), 0);
    assert_eq!(ints::mul(&g, MAX, 2), -2);
    assert_eq!(ints::neg(&g, MIN), MIN);
    assert_eq!(ints::abs_i(&g, MIN), MIN);
    assert_eq!(ints::abs_i(&g, -5), 5);
    // Up from 2147483646: the greatest, the least, the one after.
    assert_eq!(ints::counter(&g, 3), MIN + 1);
    assert_eq!(
        ints::vec_ops(&g, IVec3::new(MAX, 7, -7), IVec3::new(2, 0, 2)),
        IVec3::new(1_073_741_821, 7, -17)
    );
    assert_eq!(
        ints::scalar_vec(&g, 3, IVec2::new(MAX, 2)),
        IVec2::new(2_147_483_642, 3)
    );
    assert_eq!(ints::dot_i(&g, IVec2::new(MAX, 2), IVec2::new(2, 3)), 4);
}

#[test]
fn division_by_zero_gives_the_dividend_and_shifts_wrap_their_count() {
    let g = ints::Globals::default();
    assert_eq!(ints::div(&g, 7, 0), 7);
    assert_eq!(ints::div(&g, MIN, -1), MIN);
    assert_eq!(ints::div(&g, -7, 2), -3);
    assert_eq!(ints::rem(&g, 7, 0), 0);
    assert_eq!(ints::rem(&g, MIN, -1), 0);
    assert_eq!(ints::rem(&g, -7, 2), -1);
    assert_eq!(ints::div_u(&g, 7, 0), 7);
    assert_eq!(ints::rem_u(&g, 7, 0), 0);
    assert_eq!(ints::rem_u(&g, 7, 4), 3);

    assert_eq!(ints::shl(&g, 1, 32), 1);
    assert_eq!(ints::shl(&g, 1, 33), 2);
    assert_eq!(ints::shl(&g, 0x8000_0000, 1), 0);
    assert_eq!(ints::shr(&g, -8, 1), -4);
    assert_eq!(ints::shr(&g, -8, 33), -4);
    assert_eq!(ints::shr_u(&g, 0x8000_0000, 31), 1);
}

#[test]
fn conversions_saturate_and_bitcasts_keep_the_bits() {
    let g = ints::Globals::default();
    assert_eq!(ints::to_int(&g, 3e9), MAX);
    assert_eq!(ints::to_int(&g, -3e9), MIN);
    assert_eq!(ints::to_int(&g, f32::NAN), 0);
    assert_eq!(ints::to_int(&g, -1.9), -1);
    assert_eq!(ints::to_uint(&g, -5.0), 0);
    assert_eq!(ints::to_uint(&g, 5e9), u32::MAX);
    assert_eq!(ints::reinterpret(&g, -1), u32::MAX);
    assert_eq!(ints::bits(&g, -0.0), MIN);
    assert_eq!(ints::unbits(&g, 0x3f80_0000), 1.0);
}

#[test]
fn an_index_out_of_range_lands_on_the_nearest_element() {
    let g = ints::Globals::default();
    assert_eq!(ints::table(&g, 2), 30);
    assert_eq!(ints::table(&g, -3), 10);
    assert_eq!(ints::table(&g, 99), 40);
    // A private variable that is never written is a constant.
    assert_eq!(ints::seed, 7);
    assert_eq!(ints::seeded(&g, 1), 6);

    assert_eq!(ints::local_table(&g, 1, 9), 1 + 90 + 300);
    assert_eq!(ints::local_table(&g, 7, 9), 1 + 20 + 900);
    let v = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!(ints::component(&g, v, 1), 2.0);
    assert_eq!(ints::component(&g, v, 5), 3.0);
    let m = Mat2::from_cols(Vec2::new(1.0, 2.0), Vec2::new(3.0, 4.0));
    assert_eq!(ints::column(&g, m, -1), Vec2::new(1.0, 2.0));
    assert_eq!(ints::column(&g, m, 9), Vec2::new(3.0, 4.0));

    // Through a pointer: the indexed component up one, x down five.
    let v = IVec3::new(1, 2, 3);
    assert_eq!(ints::nudged(&g, v, 2), IVec3::new(-4, 2, 4));
    assert_eq!(ints::nudged(&g, v, 8), IVec3::new(-4, 2, 4));
    assert_eq!(ints::nudged(&g, v, 0), IVec3::new(-3, 2, 3));
    let mut w = v;
    ints::nudge(&g, &mut w, 1);
    assert_eq!(w, IVec3::new(-4, 3, 3));
}
