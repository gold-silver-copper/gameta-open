//! Colours as `0xRRGGBB`, blended in whole steps of 1/256 on the encoded
//! values (not in linear light): the palettes, the sky's tints and the HUD.

/// Blends two 0xRRGGBB colours. `t` of 0.0 gives `a`, 1.0 gives `b`.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let s = (t.clamp(0.0, 1.0) * 256.0) as u32;
    let channel = |shift: u32| {
        let (x, y) = ((a >> shift) & 0xFF, (b >> shift) & 0xFF);
        ((x * (256 - s) + y * s) >> 8) << shift
    };
    channel(16) | channel(8) | channel(0)
}
