import package::shaders::bricks::data::{Face, view};
import package::shaders::bricks::light::{shine, sky_colour, sun_colour};
import package::shaders::bricks::world::{eye};
// ---- what a glossy face reflects ----
//
// Only the still world's voxels of a glossy material reflect (its look's
// `gloss`: glass, sheet metal, steel); everything else is matte, the ground
// too (`tones.wesl`'s `gloss_of`). Such a
// face reflects toward the camera the sun's and each light's highlight
// (the GGX lobe of its roughness) and the sky.

// How much of what is about it a face of gloss `gloss` reflects seen at
// cosine `c`: Schlick's toward grazing, a rough face's no more than its
// smoothness at the last.
fn fresnel_rough(gloss: vec2<f32>, c: f32) -> f32 {
    let most = max(1.0 - gloss.x, gloss.y);
    return gloss.y + (most - gloss.y) * pow(1.0 - clamp(c, 0.0, 1.0), 5.0);
}

// The way from `at` (voxels) to the camera.
fn to_camera(at: vec3<f32>) -> vec3<f32> {
    let camera = vec3<f32>(floor(eye()) + 0.5, view.hv);
    return normalize(camera - at);
}

// What face `s` (its face `f`), lit by the sun `sun` (its light on it),
// reflects toward the camera by its gloss `gloss` (linear sRGB, the
// light's units): the sun's highlight, and the sky over it times its
// Fresnel's (no ray walked: what stands over a glossy face is not
// mirrored in it). (The lights' highlights come with their light on it:
// `lamps_shine`.)
fn reflected(f: Face, sun: f32, gloss: vec2<f32>) -> vec3<f32> {
    let n = f.normal;
    let v = to_camera(f.at);
    let to_sun = vec3<f32>(view.sun_x, view.sun_y, view.sun_z);
    let spec = sun_colour() * (sun * shine(n, v, to_sun, gloss));
    return spec + view.sky * sky_colour() * fresnel_rough(gloss, dot(n, v));
}
