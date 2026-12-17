import package::shaders::bricks::arith::{from_oklab, oklab, to_srgb};
import package::shaders::bricks::data::{Light, view};
// ---- the picture's colour (last-bevy:docs/history/ray-tracing-revival-prompt.md, stage 3) ----

// A face's colour in its light (linear sRGB): its own colour (its palette
// tone, made linear: what the surface is) times the light on it over the
// eyes' white (`view.white`, adapted to the weather's light), in the
// light's colour. A face in the eyes' white light shows its own colour;
// under it, darker as the light is less; over it, the eyes take more light
// in less and less (`seen_light`).
fn in_light(own: vec3<f32>, light: Light) -> vec3<f32> {
    return own * light.tint * seen_light(light.l / view.white);
}

// How much brighter than its own colour a face lit `e` whites shows: as
// lit up to the white, rolling off over it toward `1 + shoulder` (voxels.ron's
// `light.shoulder`): a lamp's spot at night lights a face its own colour and
// brighter, not white.
fn seen_light(e: f32) -> f32 {
    let s = view.shoulder;
    if e <= 1.0 {
        return max(e, 0.0);
    }
    return 1.0 + s * (1.0 - exp(-(e - 1.0) / s));
}

// The tone curve (voxels.ron's `light.knee`): as it is up to the knee, so a
// face in the eyes' white light keeps its palette colour, rolling off
// smoothly above it toward white (a lamp's spot, a flash, the sun's glare
// off a pale wall), each channel on its own (the brightest go toward
// white).
fn tone_map(c: vec3<f32>) -> vec3<f32> {
    let k = view.knee;
    let over = max(c - vec3<f32>(k), vec3<f32>(0.0));
    let rolled = vec3<f32>(k) + (1.0 - k) * (vec3<f32>(1.0) - exp(-over / (1.0 - k)));
    return select(max(c, vec3<f32>(0.0)), rolled, c > vec3<f32>(k));
}

// The picture's colour of a colour in light (`c`, linear, through the
// tone curve): as the light makes it (the user's choice of the finishes,
// stage 3), in sRGB.
fn final_look(c: vec3<f32>) -> vec3<f32> {
    return clamp(to_srgb(c), vec3<f32>(0.0), vec3<f32>(1.0));
}

// The world out of the eyes' sight (no remembered map: the whole static
// world, whether ever seen or not), from its colour in the static light
// alone (`c`, linear, through the tone curve): its lightness laid into the
// dimmed band (voxels.ron's `fog`: `dark` to `light`, a wall's top edge
// `edge` lighter), its chroma at most `chroma`, shifted `cool` toward blue.
// In sRGB.
fn dimmed(c: vec3<f32>, edge: bool) -> vec3<f32> {
    let lab = oklab(c);
    let l = mix(view.dim_dark, view.dim_light, clamp(lab.x, 0.0, 1.0)) + select(0.0, view.dim_edge, edge);
    let chroma = length(lab.yz);
    var ab = lab.yz;
    if chroma > view.dim_chroma {
        ab = ab * (view.dim_chroma / chroma);
    }
    ab.y -= view.dim_cool;
    return clamp(to_srgb(from_oklab(vec3<f32>(l, ab))), vec3<f32>(0.0), vec3<f32>(1.0));
}
