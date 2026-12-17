import package::shaders::bricks::data::{F_TOP, Light, Seen, lit_at, lit_kept, lit_was, tile_lights, view};
import package::shaders::bricks::reflect::{reflected, to_camera};
import package::shaders::bricks::tones::{flat_lit, gloss_of};
import package::shaders::bricks::light::{Lamps, all_lights, face_of, flash_colour, lamp_colour, lamps_shine, luminance, sky_colour, sky_share, sky_smoke, sun_at, sun_colour, sun_smoke};
// ---- the light at a face ----

// The light at `s`, worked out once a pixel and kept (a pixel's trace
// begins by forgetting it: `trace_seen`).
fn light_of(s: Seen) -> Light {
    let at = vec4<i32>(s.x, s.y, s.k, i32(s.face));
    if !lit_kept || any(at != lit_at) {
        lit_was = light_at(s);
        lit_at = at;
        lit_kept = true;
    }
    return lit_was;
}

// The light at what the eyes see: what comes from the sky (its share
// baked into the world, `sky_share`), through the smoke over it; the sun's (its ray
// walked), and every lamp's, flash's and tracer's (each its ray); and what
// a glossy face reflects. And the light sight reads, the simulation's own
// model (`sim::sight::light::lit_share`'s): the sky's baked share, the
// sun's and the lamps', flashes' and tracers', in the sun's unit.
fn light_at(met: Seen) -> Light {
    var s = met;
    // A person and what it holds: every voxel lit as a top face, nothing
    // that moves in the way of its light, so its shapes read clean.
    let flat = flat_lit(met);
    if flat {
        s.face = F_TOP;
    }
    var f = face_of(s);
    f.open = flat;
    let sky = view.sky * sky_share(s, f);
    let about = sky * sky_colour();
    let smoke = sky_smoke(f.at);
    let sun = sun_at(f);
    var rgb = about * smoke + sun * sun_colour();
    var seen = sky * smoke + sun;
    let gloss = gloss_of(s);
    var lamps = Lamps(vec2<f32>(0.0), vec3<f32>(0.0));
    if all_lights() > 0u && tile_lights != 0u {
        lamps = lamps_shine(f, gloss, to_camera(f.at), all_lights());
        rgb += lamps.lit.x * lamp_colour() + lamps.lit.y * flash_colour();
        seen += lamps.lit.x + lamps.lit.y;
    }
    let l = luminance(rgb);
    var spec = vec3<f32>(0.0);
    if gloss.y > 0.0 {
        spec = reflected(f, sun, gloss) + lamps.spec;
    }
    return Light(l, rgb / max(l, 1e-9), spec, seen);
}

// The static light at `s` alone (the dimmed world's): the sky's and the
// sun's by its cosine, no ray walked and no lamp, flash or tracer, so the
// dimmed world gives away no one.
fn static_light(s: Seen) -> Light {
    let f = face_of(s);
    let to_sun = vec3<f32>(view.sun_x, view.sun_y, view.sun_z);
    let sun = view.sun * max(dot(f.normal, to_sun), 0.0) * sun_smoke(f.at);
    let rgb = view.sky * sky_share(s, f) * sky_colour() + sun * sun_colour();
    let l = luminance(rgb);
    return Light(l, rgb / max(l, 1e-9), vec3<f32>(0.0), 0.0);
}
