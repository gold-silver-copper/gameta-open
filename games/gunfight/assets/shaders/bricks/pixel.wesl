import package::shaders::bricks::air::{through_air};
import package::shaders::bricks::arith::{hash_3d, noise, to_linear};
import package::shaders::bricks::camera::{camera_ray};
import package::shaders::bricks::data::{F_TOP, Face, Light, PICK_FLOOR, PICK_STANDING, Pass, Pixel, Ray, Seen, W_DYNAMIC, W_NONE, W_STATIC, Who, ground_smoke, lit_kept, pick, tile_lights, view};
import package::shaders::bricks::fog::{bare_code, top_edge};
import package::shaders::bricks::ground::{ground_kind, ground_tone, held_by, owner_moves};
import package::shaders::bricks::light::{all_lights, face_of, lamps_at, lamps_shine, luminance, sky_colour, sky_share, sky_smoke, sun_at_ground, sun_colour, sun_smoke};
import package::shaders::bricks::look::{dimmed, final_look, in_light, tone_map};
import package::shaders::bricks::paint::{paint_at};
import package::shaders::bricks::palette::{palette, palette_lin, seen_lut, unseen_lut};
import package::shaders::bricks::shade::{light_of, static_light};
import package::shaders::bricks::sight::{eye_v, sight_air, sight_ground_bits, view_share};
import package::shaders::bricks::smoke::{transmit};
import package::shaders::bricks::reflect::{fresnel_rough, reflected, to_camera};
import package::shaders::bricks::tones::{flat_lit, gloss_of, glows, ground_as_is, tone_of};
import package::shaders::bricks::walk::{sun_occluded};
import package::shaders::bricks::world::{eye};
// ---- a pixel ----

fn shrink(p: vec2<f32>, z: f32) -> vec2<f32> {
    return eye() + (p - eye()) * (1.0 - z / view.hv);
}

// What world pixel `(i, j)`'s camera ray met: the ground under it where
// nothing stands over its tile, else the bricks from the tile's start
// (`top`); past what the walk passes (`through`).
fn trace_pixel(top: u32, i: i32, j: i32, through: Pass) -> Seen {
    let e = vec2<i32>(floor(eye()));
    let r = Ray(i, j, e.x - i, e.y - j, i32(view.hv));
    if top == 0u {
        return Seen(i, j, -1, F_TOP, Who(W_NONE, 0u), 0.0);
    }
    return camera_ray(r, i32(top), through);
}

// A face as drawn where the eyes see it: its own colour in its light
// (`in_light`), and what a glossy face reflects over what it scatters (the
// light it reflects is not scattered), through the tone curve
// (`final_look`); what glows as it is (its light its own).
fn picture(s: Seen, light: Light) -> Pixel {
    let code = tone_of(s);
    if glows(s) {
        return Pixel(s, final_look(tone_map(palette_lin(code))));
    }
    let gloss = gloss_of(s);
    if gloss.y == 0.0 && view.sky_cell == 0u && view.n_clouds == 0u && (all_lights() == 0u || tile_lights == 0u) {
        let face = select(s.face, F_TOP, flat_lit(s));
        let sky_only = view.sky * select(0.5, 1.0, face == F_TOP);
        return Pixel(s, seen_lut(code, face, light.sight > sky_only + 1e-5));
    }
    let own = palette_lin(code);
    var c = in_light(own, light);
    if gloss.y > 0.0 {
        let f = face_of(s);
        let toward = max(dot(f.normal, to_camera(f.at)), 0.0);
        c = c * (1.0 - fresnel_rough(gloss, toward)) + light.spec / view.white;
    }
    return Pixel(s, final_look(tone_map(c)));
}

// A face as drawn where the eyes do not see it: the standing world's own
// tone (no paint, no marks) in the static light alone, dimmed.
fn unseen(s: Seen) -> Pixel {
    let code = bare_code(s);
    let edge = top_edge(s);
    if view.sky_cell == 0u && view.n_clouds == 0u {
        return Pixel(s, unseen_lut(code, s.face, edge));
    }
    let own = palette_lin(code);
    return Pixel(s, dimmed(tone_map(in_light(own, static_light(s))), edge));
}

// How much of face `s` the eyes see (0 to 1), as the simulation asks it of
// a point (`sim::sight::seen`, the one rule for every pair of eyes): if
// the air the face looks into is in the eyes' line of sight (`sight_air`),
// as much as that lies within the view (`view_share`), times how lit the
// face is for how far off it is (the light sight reads, `Light::sight`,
// seen out to `s_reach · l^s_power`, half at that reach, within the view's
// soft edge), times the light that comes from there through the smoke and
// the haze; nothing under the least contrast. With no eyes, all of it.
fn seen_share(s: Seen) -> f32 {
    return seen_share_by(s, 0u);
}

// The same with the line of sight's bits `shift` up: 16, how much of it
// the eyes would see but for a person's body in the way.
fn seen_share_by(s: Seen, shift: u32) -> f32 {
    if view.has_eye == 0u {
        return select(0.0, 1.0, shift == 0u);
    }
    let air = sight_air(s.x, s.y, s.k, s.face, shift);
    if air.w <= 0.0 {
        return 0.0;
    }
    let eye = eye_v() / view.d;
    let at = air.xyz / view.d;
    let to = at.xy - eye.xy;
    let within = view_share(to);
    if within <= 0.0 {
        return 0.0;
    }
    let dist = length(to);
    if all_lights() == 0u || tile_lights == 0u {
        let max_l = view.sky + max(view.sun, 0.0);
        let max_reach = view.s_reach * pow(max(max_l, 0.0), view.s_power);
        if dist >= max_reach + 0.5 * view.v_fade {
            return 0.0;
        }
    }
    let l = max(light_of(s).sight, 0.0);
    let reach = view.s_reach * pow(l, view.s_power);
    let need = clamp(0.5 + (reach - dist) / view.v_fade, 0.0, 1.0);
    var share = within * need;
    if view.haze > 0.0 {
        share *= exp(-view.haze * distance(eye, at));
    }
    if share > 0.0 && view.n_clouds > 0u {
        share *= eyes_smoke(eye, at);
    }
    return select(0.0, share, share >= view.v_least);
}

// How much light comes through the smoke from `at` to the eyes at `eye`
// (m; the ground pass's pixel, as reckoned with the air over it).
fn eyes_smoke(eye: vec3<f32>, at: vec3<f32>) -> f32 {
    if ground_smoke.w > 0.0 {
        return ground_smoke.x;
    }
    return transmit(eye, at);
}

// World pixel `(i, j)`, its tile's rays starting at `top`:
// what its ray meets (`drawn`); and over it, the air its camera's ray
// comes down through (`air.wesl`: the smoke and the haze, lit, where the
// eyes have it in sight; a cloud is seen, however much it hides).
fn draw_pixel(top: u32, i: i32, j: i32) -> Pixel {
    var p = drawn(top, i, j);
    if view.air_n > 0u {
        p.rgb = through_air(i, j, p.seen.z, p.rgb);
    }
    p.rgb = daylight(p.rgb);
    return p;
}

// The cached palette is already in display space. Both tile paths pass
// through here once, before enlargement and before the interface.
fn daylight(rgb: vec3<f32>) -> vec3<f32> {
    return rgb * vec3<f32>(view.daylight_r, view.daylight_g, view.daylight_b);
}

// Low-frequency world-space puddle mask for wet hard outdoor surfaces.
fn puddle_at(i: i32, j: i32) -> f32 {
    let m = (vec2<f32>(f32(i), f32(j)) + 0.5) / view.d;
    return smoothstep(0.56, 0.74, noise(m * 0.42, 13));
}

// Ground liquid gloss: fresh crimson blood puddles gleam everywhere, and
// exposed outdoor hard surfaces form reflective rain puddles and damp sheen.
fn ground_gloss(i: i32, j: i32, sky_s: f32) -> vec2<f32> {
    if paint_at(i, j).y != 0u {
        return vec2<f32>(0.08, 0.045);
    }
    if view.rain > 0.05 {
        let kind = ground_kind(i, j);
        if kind > 1u && kind != 5u {
            let exposed = smoothstep(0.45, 0.80, sky_s);
            let puddle = puddle_at(i, j);
            return vec2<f32>(
                mix(0.24, 0.07, puddle),
                mix(0.026, 0.058, puddle) * view.rain * exposed,
            );
        }
    }
    return vec2<f32>(0.0);
}

// Lean ground-only pixel path for `ground_pass` (tiles with `top == 0`):
// skips camera_ray and static/dynamic lookups, computing specular only on
// blood puddles or rain-slicked outdoor pavement.
fn ground_light_at(i: i32, j: i32) -> Light {
    let at = vec3<f32>(f32(i) + 0.5, f32(j) + 0.5, 0.001);
    let f = Face(at, vec3<f32>(f32(i) + 0.5, f32(j) + 0.5, 0.25), vec3<f32>(0.0, 0.0, 1.0), false);
    var sky_s = 1.0;
    if view.sky_cell > 0u {
        let s = Seen(i, j, -1, F_TOP, Who(W_NONE, 0u), 0.0);
        sky_s = sky_share(s, f);
    }
    let sky = view.sky * sky_s;
    let smoke = sky_smoke(at);
    let sun = sun_at_ground(i, j);
    var rgb = sky * sky_colour() * smoke + sun * sun_colour();
    var seen = sky * smoke + sun;
    let gloss = ground_gloss(i, j, sky_s);
    var spec = vec3<f32>(0.0);
    let n = all_lights();
    if n > 0u && tile_lights != 0u {
        if gloss.y > 0.0 {
            let lamps = lamps_shine(f, gloss, to_camera(f.at), n);
            rgb += lamps.lit;
            seen += lamps.seen;
            spec += lamps.spec;
        } else {
            let lamps = lamps_at(f, n);
            rgb += lamps.lit;
            seen += lamps.seen;
        }
    }
    if gloss.y > 0.0 {
        spec += reflected(f, sun, gloss);
    }
    let l = luminance(rgb);
    return Light(l, rgb / max(l, 1e-9), spec, seen);
}

fn ground_seen_share_fast(i: i32, j: i32, in_sun: ptr<function, bool>, has_sun: ptr<function, bool>) -> f32 {
    if view.has_eye == 0u {
        return 1.0;
    }
    let eye = eye_v() / view.d;
    let at = vec3<f32>(f32(i) + 0.5, f32(j) + 0.5, 0.5) / view.d;
    let to = at.xy - eye.xy;
    let within = view_share(to);
    if within <= 0.0 {
        return 0.0;
    }
    let dist = length(to);
    let max_l = view.sky + select(0.0, view.sun * max(view.sun_z, 0.0), view.sun > 0.0 && view.sun_z > 0.0);
    let max_reach = view.s_reach * pow(max(max_l, 0.0), view.s_power);
    if dist >= max_reach + 0.5 * view.v_fade {
        return 0.0;
    }
    if !(*has_sun) {
        let g = vec3<f32>(f32(i) + 0.5, f32(j) + 0.5, 0.001);
        *in_sun = view.sun > 0.0 && view.sun_z > 0.0 && !sun_occluded(g, false);
        *has_sun = true;
    }
    let l = view.sky + select(0.0, view.sun * max(view.sun_z, 0.0), *in_sun);
    let reach = view.s_reach * pow(max(l, 0.0), view.s_power);
    let need = clamp(0.5 + (reach - dist) / view.v_fade, 0.0, 1.0);
    var share = within * need;
    if view.haze > 0.0 {
        share *= exp(-view.haze * distance(eye, at));
    }
    return select(0.0, share, share >= view.v_least);
}

fn ground_seen_share(i: i32, j: i32, lit: ptr<function, Light>, has_lit: ptr<function, bool>) -> f32 {
    if view.has_eye == 0u {
        return 1.0;
    }
    let eye = eye_v() / view.d;
    let at = vec3<f32>(f32(i) + 0.5, f32(j) + 0.5, 0.5) / view.d;
    let to = at.xy - eye.xy;
    let within = view_share(to);
    if within <= 0.0 {
        return 0.0;
    }
    if !(*has_lit) {
        *lit = ground_light_at(i, j);
        *has_lit = true;
    }
    let l = max((*lit).sight, 0.0);
    let reach = view.s_reach * pow(l, view.s_power);
    let need = clamp(0.5 + (reach - length(to)) / view.v_fade, 0.0, 1.0);
    var share = within * need;
    if view.haze > 0.0 {
        share *= exp(-view.haze * distance(eye, at));
    }
    if share > 0.0 && view.n_clouds > 0u {
        share *= eyes_smoke(eye, at);
    }
    return select(0.0, share, share >= view.v_least);
}

// One sparse streak per drifting 16x16 world pixels. Shear the grid so
// that drops follow their slant. Wrap before float conversion to keep
// scrolling smooth in old worlds. Snow falls more slowly, in short flecks.
fn falling(i: i32, j: i32, snow: bool) -> f32 {
    let drift = select(view.fall_tick * 2u, view.fall_tick >> 2u, snow);
    let y = j + i32(drift & 65535u);
    let x = i + (j >> 2u);
    let h = hash_3d(x >> 4u, (y >> 4u) & 4095, bitcast<i32>(view.fall_seed));
    let bits = u32(h * 16777216.0);
    let dx = abs((x & 15) - i32(2u + bits % 12u));
    let dy = abs((y & 15) - i32(4u + (bits >> 8u) % 8u));
    let width = max(view.stride, select(1, 2, snow));
    let height = select(4, 1, snow);
    if dx >= width || dy > height {
        return 0.0;
    }
    let rate = select(view.rain, view.snow, snow);
    return smoothstep(h, h + 0.18, rate * 1.18) * select(0.32, 0.58, snow);
}

// Only ground pixels receive the surface treatment. The outdoor recipes
// (tables.rs GROUNDS, one-based) stand in for exposure: skip indoor floor
// finishes and concrete, which also serves as a warehouse floor.
fn weathered(i: i32, j: i32, rgb: vec3<f32>) -> vec3<f32> {
    let kind = ground_kind(i, j);
    if kind == 0u || kind == 5u {
        return rgb;
    }
    var colour = rgb;
    if kind == 1u {
        colour *= vec3<f32>(view.turf_r, view.turf_g, view.turf_b);
    }
    if view.rain > 0.0 {
        let puddle = select(0.0, puddle_at(i, j), kind > 1u);
        colour *= 1.0 - (0.14 + 0.12 * puddle) * view.rain;
        colour = mix(colour, vec3<f32>(0.75, 0.85, 0.95), falling(i, j, false));
    }
    if view.snow > 0.0 {
        if view.snow > 0.05 && paint_at(i, j).y == 0u {
            let m = (vec2<f32>(f32(i), f32(j)) + 0.5) / view.d;
            let drift = noise(m * 0.45, 11) * 0.75 + noise(m * 1.85, 12) * 0.25;
            let cover = smoothstep(0.76 - 0.54 * view.snow, 0.92 - 0.36 * view.snow, drift) * view.snow * 0.62;
            let lit_scale = clamp(max(colour.r, max(colour.g, colour.b)) * 1.65 + 0.08, 0.06, 0.96);
            colour = mix(colour, vec3<f32>(0.88, 0.92, 0.98) * lit_scale, cover);
        }
        colour = mix(colour, vec3<f32>(0.97, 0.98, 1.0), falling(i, j, true));
    }
    return colour;
}

fn draw_ground(i: i32, j: i32) -> vec3<f32> {
    return ground_picture(i, j);
}

fn ground_picture(i: i32, j: i32) -> vec3<f32> {
    let bits = sight_ground_bits(i, j);
    let can_see = (bits & 1u) != 0u;
    let can_behind = (bits & 2u) != 0u;
    let fast_day = view.sky_cell == 0u && view.n_clouds == 0u && view.rain <= 0.05 && (all_lights() == 0u || tile_lights == 0u);
    var rgb: vec3<f32>;
    if fast_day {
        var in_sun = false;
        var has_sun = false;
        if can_see && ground_seen_share_fast(i, j, &in_sun, &has_sun) > 0.0 {
            if !has_sun {
                let g = vec3<f32>(f32(i) + 0.5, f32(j) + 0.5, 0.001);
                in_sun = view.sun > 0.0 && view.sun_z > 0.0 && !sun_occluded(g, false);
            }
            let p = paint_at(i, j).x;
            let code = select(ground_as_is(ground_tone(i, j), i, j), ground_as_is(p - 1u, i, j), p > 0u);
            rgb = seen_lut(code, F_TOP, in_sun);
        } else {
            let base_code = ground_as_is(ground_tone(i, j), i, j);
            rgb = unseen_lut(base_code, F_TOP, false);
            if can_behind {
                let behind = ground_seen_share_fast(i, j, &in_sun, &has_sun) * view.dim_behind;
                if behind > 0.0 {
                    let p = paint_at(i, j).x;
                    let code = select(base_code, ground_as_is(p - 1u, i, j), p > 0u);
                    rgb = mix(rgb, seen_lut(code, F_TOP, in_sun), behind);
                }
            }
        }
    } else {
        var lit = Light();
        var has_lit = false;
        if can_see && ground_seen_share(i, j, &lit, &has_lit) > 0.0 {
            if !has_lit {
                lit = ground_light_at(i, j);
            }
            let p = paint_at(i, j).x;
            let code = select(ground_as_is(ground_tone(i, j), i, j), ground_as_is(p - 1u, i, j), p > 0u);
            var c = in_light(palette_lin(code), lit);
            if any(lit.spec > vec3<f32>(0.0)) {
                c = c * 0.96 + lit.spec / view.white;
            }
            rgb = final_look(tone_map(c));
        } else {
            let base_code = ground_as_is(ground_tone(i, j), i, j);
            let own = palette_lin(base_code);
            let at = vec3<f32>(f32(i) + 0.5, f32(j) + 0.5, 0.001);
            var sky_s = 1.0;
            if view.sky_cell > 0u {
                let s = Seen(i, j, -1, F_TOP, Who(W_NONE, 0u), 0.0);
                let f = Face(at, vec3<f32>(f32(i) + 0.5, f32(j) + 0.5, 0.25), vec3<f32>(0.0, 0.0, 1.0), false);
                sky_s = sky_share(s, f);
            }
            let sun = view.sun * max(view.sun_z, 0.0) * sun_smoke(at);
            let srgb = view.sky * sky_s * sky_colour() + sun * sun_colour();
            let sl = luminance(srgb);
            let slight = Light(sl, srgb / max(sl, 1e-9), vec3<f32>(0.0), 0.0);
            rgb = dimmed(tone_map(in_light(own, slight)), false);
            if can_behind {
                let behind = ground_seen_share(i, j, &lit, &has_lit) * view.dim_behind;
                if behind > 0.0 {
                    let p = paint_at(i, j).x;
                    let code = select(base_code, ground_as_is(p - 1u, i, j), p > 0u);
                    let lit_own = select(own, palette_lin(code), p > 0u);
                    rgb = mix(rgb, final_look(tone_map(in_light(lit_own, lit))), behind);
                }
            }
        }
    }
    if i == view.pick_i && j == view.pick_j {
        let at = vec3<f32>(f32(i) + 0.5, f32(j) + 0.5, 0.0) / view.d;
        pick[0] = bitcast<u32>(at.x);
        pick[1] = bitcast<u32>(at.y);
        pick[2] = bitcast<u32>(at.z);
        pick[3] = PICK_FLOOR;
    }
    return weathered(i, j, rgb);
}

// Inner edge only. Neighbour rays classify the silhouette, never add
// pixels: the primary face must itself pass sight, light and smoke.
fn rim(top: u32, i: i32, j: i32) -> bool {
    let st = view.stride;
    let offsets = array<vec2<i32>, 4>(vec2<i32>(st, 0), vec2<i32>(-st, 0), vec2<i32>(0, st), vec2<i32>(0, -st));
    for (var n = 0; n < 4; n++) {
        let offset = offsets[n];
        let hit = trace_pixel(top, i + offset.x, j + offset.y, Pass(false, false, 0u, 0u, false, false));
        if hit.who.kind != W_DYNAMIC || !held_by(hit.who.e, view.outline_owner) {
            return true;
        }
    }
    return false;
}

// What world pixel `(i, j)`'s ray meets, its tile's rays starting at
// `top`, without the air over it: drawn in its light where the eyes see
// it (`seen_share`), else the standing world alone, dimmed (what moves,
// the doors and what was laid down are not shown out of sight).
fn drawn(top: u32, i: i32, j: i32) -> Pixel {
    lit_kept = false;
    var s = Seen();
    var shown = Seen();
    var is_seen = false;
    for (var pass_i = 0; pass_i < 2; pass_i++) {
        var through = Pass(false, false, 0u, 0u, false, false);
        if pass_i == 1 {
            through = Pass(true, true, 0u, 0u, true, false);
        }
        let hit = trace_pixel(top, i, j, through);
        if pass_i == 0 {
            s = hit;
            if s.who.kind == W_NONE {
                return Pixel(s, ground_picture(i, j));
            }
            shown = hit;
            is_seen = seen_share(s) > 0.0;
            if is_seen || !(s.who.kind == W_DYNAMIC || (s.who.kind == W_STATIC && owner_moves(s.who.e))) {
                break;
            }
        } else {
            shown = hit;
        }
    }
    var p = Pixel();
    if is_seen {
        p = picture(s, light_of(s));
        if view.has_eye != 0u && view.outline_owner != 0u && s.who.kind == W_DYNAMIC
            && held_by(s.who.e, view.outline_owner) && rim(top, i, j) {
            p.rgb = vec3<f32>(1.0, 0.16, 0.1);
        }
    } else {
        p = unseen(shown);
        // The world hidden only behind a person: lighter, as much as the
        // look keeps (`fog.behind`); whoever stands there still unseen.
        let behind = seen_share_by(shown, 16u) * view.dim_behind;
        if behind > 0.0 {
            p.rgb = mix(p.rgb, picture(shown, light_of(shown)).rgb, behind);
        }
    }
    if i == view.pick_i && j == view.pick_j {
        pick_shown(shown);
    }
    // A hidden foreground object must not leave a dry silhouette on
    // the ground shown in its place.
    if shown.who.kind == W_NONE {
        p.rgb = weathered(i, j, p.rgb);
    }
    // (What the ray met, whatever is shown: the air comes down to it.)
    p.seen = s;
    return p;
}

// What the cursor's pixel shows, for the aim: the floor, or something
// standing (the world's,
// another body's, seen; out of sight, the standing world as it is drawn),
// and where the camera's ray meets it (m).
fn pick_shown(s: Seen) {
    let at = vec3<f32>(f32(s.x) + 0.5, f32(s.y) + 0.5, s.z) / view.d;
    pick[0] = bitcast<u32>(at.x);
    pick[1] = bitcast<u32>(at.y);
    pick[2] = bitcast<u32>(at.z);
    // The player's own body is nothing to aim at: as the floor, a way.
    let own = s.who.kind == W_DYNAMIC && held_by(s.who.e, view.player_owner);
    pick[3] = select(PICK_STANDING, PICK_FLOOR, s.k < 0 || own);
}
