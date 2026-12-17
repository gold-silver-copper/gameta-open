import package::shaders::bricks::data::{ACCENT, T_PAL_LIN, T_SEEN, T_UNSEEN, tables};
// ---- tones ----

fn tone(ramp: u32, step: u32) -> u32 {
    return ramp * 6u + min(step, 5u);
}

// A tone moved `by` steps along its ramp (an accent has none: its colour
// is moved by its light's step instead, `shaded_rgb`).
fn shift(t: u32, by: i32) -> u32 {
    let ramp = t / 6u;
    let step = t % 6u;
    if ramp == ACCENT {
        return t;
    }
    return ramp * 6u + u32(clamp(i32(step) + by, 0, 5));
}

fn palette(code: u32) -> vec4<f32> {
    let c = tables[code];
    return vec4<f32>(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u), 255.0) / 255.0;
}

fn palette_lin(code: u32) -> vec3<f32> {
    let b = T_PAL_LIN + code * 3u;
    return vec3<f32>(bitcast<f32>(tables[b]), bitcast<f32>(tables[b + 1u]), bitcast<f32>(tables[b + 2u]));
}

fn unpack_srgb(c: u32) -> vec3<f32> {
    return vec3<f32>(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u)) / 255.0;
}

fn unseen_lut(code: u32, face: u32, edge: bool) -> vec3<f32> {
    return unpack_srgb(tables[T_UNSEEN + (face * 2u + u32(edge)) * 48u + code]);
}

fn seen_lut(code: u32, face: u32, in_sun: bool) -> vec3<f32> {
    return unpack_srgb(tables[T_SEEN + (face * 2u + u32(in_sun)) * 48u + code]);
}
