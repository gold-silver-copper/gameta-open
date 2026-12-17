import package::shaders::bricks::arith::{div_euclid};
import package::shaders::bricks::data::{FLASH_WORDS, F_TOP, Face, LAMP_WORDS, NONE, Pass, PointLight, R_SKY, Reach, STREAK_WORDS, Seen, TAU, ground_smoke, lights, pool, tile_lights, view};
import package::shaders::bricks::paint::{face_normal_3d};
import package::shaders::bricks::smoke::{clouds_top, transmit};
import package::shaders::bricks::walk::{sun_occluded, world_ray};
import package::shaders::bricks::world::{pbyte, s_col};
// ---- the direct light: the sun, the lamps, flashes and tracers; the sky's bake ----

// Light `k` of the lamps, then the flashes, then the tracers' streaks, as
// it lights a point at `spot` (m): a lamp in its beam (`beam`), a flash, a
// streak's nearest point; and whose it is (its holder's owner, + 1; 0
// none), whose voxels stand in no way of its light.
fn light_k(k: u32, spot: vec3<f32>) -> PointLight {
    let none = PointLight(false, vec3<f32>(0.0), 0.0, 0u, vec3<f32>(0.0));
    if k < view.n_lamps {
        let o = k * LAMP_WORDS;
        let held = vec3<f32>(lights[o], lights[o + 1u], lights[o + 2u]);
        // Its beam a cone about the axis.
        let axis = normalize(vec3<f32>(lights[o + 3u], lights[o + 4u], lights[o + 5u]));
        let to = spot - held;
        let dist2 = dot(to, to);
        if dist2 < 0.0025 {
            return none;
        }
        let half = lights[o + 6u];
        let cos_off = dot(axis, to * inverseSqrt(dist2));
        if half * view.s_beam_edge <= 1.5707963 && cos_off <= 0.0 {
            return none;
        }
        let off = acos(clamp(cos_off, -1.0, 1.0));
        let share = beam(off, half);
        if share <= 0.0 {
            return none;
        }
        let inten = lights[o + 8u];
        let col = vec3<f32>(lights[o + 9u], lights[o + 10u], lights[o + 11u]);
        return PointLight(true, held, inten * share, bitcast<u32>(lights[o + 7u]), col);
    }
    let f = k - view.n_lamps;
    if f < view.n_flashes {
        let o = view.n_lamps * LAMP_WORDS + f * FLASH_WORDS;
        let at = vec3<f32>(lights[o], lights[o + 1u], lights[o + 2u]);
        return PointLight(true, at, view.s_flash * lights[o + 3u], bitcast<u32>(lights[o + 4u]), flash_colour());
    }
    let t = f - view.n_flashes;
    let o = view.n_lamps * LAMP_WORDS + view.n_flashes * FLASH_WORDS + t * STREAK_WORDS;
    let tail = vec3<f32>(lights[o], lights[o + 1u], lights[o + 2u]);
    let head = vec3<f32>(lights[o + 3u], lights[o + 4u], lights[o + 5u]);
    let d = head - tail;
    let len2 = dot(d, d);
    var u = 0.0;
    if len2 >= 1e-9 {
        u = clamp(dot(spot - tail, d) / len2, 0.0, 1.0);
    }
    return PointLight(true, tail + d * u, view.s_tracer, bitcast<u32>(lights[o + 6u]), flash_colour());
}

// How far light `k` lights anything (m): where its brightest falls under
// the cull; and the ground it shines from (its streak's ends for a
// tracer's).
fn light_reach(k: u32) -> Reach {
    var i = view.s_tracer;
    var lo = vec2<f32>(0.0);
    var hi = vec2<f32>(0.0);
    if k < view.n_lamps {
        let o = k * LAMP_WORDS;
        i = lights[o + 8u];
        let r = sqrt(i * view.exposure / view.s_cull);
        let origin = vec3<f32>(lights[o], lights[o + 1u], lights[o + 2u]);
        let axis = normalize(vec3<f32>(lights[o + 3u], lights[o + 4u], lights[o + 5u]));
        let alpha = min(lights[o + 6u] * view.s_beam_edge, 3.1415926);
        var box_lo = origin.xy - r;
        var box_hi = origin.xy + r;
        if alpha < 1.50 {
            if axis.z < -0.99 {
                let hr = min(r, max(origin.z, 0.25) * tan(alpha));
                box_lo = origin.xy - hr;
                box_hi = origin.xy + hr;
            } else {
                let ca = cos(alpha);
                let sa = sin(alpha);
                let sx = sqrt(max(1.0 - axis.x * axis.x, 0.0));
                let sy = sqrt(max(1.0 - axis.y * axis.y, 0.0));
                let max_x = select(axis.x * ca + sx * sa, 1.0, axis.x >= ca);
                let min_x = select(axis.x * ca - sx * sa, -1.0, axis.x <= -ca);
                let max_y = select(axis.y * ca + sy * sa, 1.0, axis.y >= ca);
                let min_y = select(axis.y * ca - sy * sa, -1.0, axis.y <= -ca);
                box_lo = origin.xy + vec2<f32>(min(0.0, min_x), min(0.0, min_y)) * r;
                box_hi = origin.xy + vec2<f32>(max(0.0, max_x), max(0.0, max_y)) * r;
            }
        }
        return Reach(origin.xy, origin.xy, r, box_lo, box_hi);
    } else if k - view.n_lamps < view.n_flashes {
        let o = view.n_lamps * LAMP_WORDS + (k - view.n_lamps) * FLASH_WORDS;
        i = view.s_flash * lights[o + 3u];
        lo = vec2<f32>(lights[o], lights[o + 1u]);
        hi = lo;
    } else {
        let t = k - view.n_lamps - view.n_flashes;
        let o = view.n_lamps * LAMP_WORDS + view.n_flashes * FLASH_WORDS + t * STREAK_WORDS;
        let a = vec2<f32>(lights[o], lights[o + 1u]);
        let b = vec2<f32>(lights[o + 3u], lights[o + 4u]);
        lo = min(a, b);
        hi = max(a, b);
    }
    let r = sqrt(i * view.exposure / view.s_cull);
    return Reach(lo, hi, r, lo - r, hi + r);
}

fn lights_here(k: u32) -> bool {
    return ((tile_lights >> min(k, 31u)) & 1u) == 1u;
}

// How much of a lamp's beam falls `off` its way (rad), its half-angle
// `half`: all within it, none past `s_beam_edge` of it, smoothly between.
fn beam(off: f32, half: f32) -> f32 {
    let t = clamp((off - half) / (half * (view.s_beam_edge - 1.0)), 0.0, 1.0);
    return 1.0 - t * t * (3.0 - 2.0 * t);
}

// A point light's on a face at `at` looking `normal`: its intensity from
// `q` times the cosine to it over the square of how far (no nearer than
// `s_near`), times the eyes' exposure.
fn point_light(at: vec3<f32>, normal: vec3<f32>, q: vec3<f32>, intensity: f32) -> f32 {
    let to = q - at;
    let r = length(to);
    if r < 1e-6 {
        return intensity * view.exposure / (view.s_near * view.s_near);
    }
    let c = dot(normal, to / r);
    if c <= 0.0 {
        return 0.0;
    }
    let near = max(r, view.s_near);
    return intensity * view.exposure * c / (near * near);
}

// Whether the ray from `p` (voxels) reaches the light at `q`, past its
// holder's own voxels (`holder`: its owner + 1; 0 none), and past all that
// moves if `open`.
fn reaches(p: vec3<f32>, q: vec3<f32>, holder: u32, open: bool) -> bool {
    return world_ray(p, q - p, 1.0, Pass(open, false, 0u, holder, false, true)).k < 0;
}

fn face_of(s: Seen) -> Face {
    let n = face_normal_3d(s.face);
    let middle = vec3<f32>(f32(s.x) + 0.5, f32(s.y) + 0.5, f32(s.k) + 0.5);
    return Face(middle + n * 0.501, middle + n * 0.75, n, false);
}

// The sun's light on face `f`: its strength times the cosine to it, none
// where anything stands in its way, less what the smoke takes.
fn sun_at(f: Face) -> f32 {
    let to_sun = vec3<f32>(view.sun_x, view.sun_y, view.sun_z);
    let toward = max(dot(f.normal, to_sun), 0.0);
    if toward <= 0.0 || view.sun <= 0.0 {
        return 0.0;
    }
    if sun_occluded(f.at, f.open) {
        return 0.0;
    }
    return view.sun * toward * sun_smoke(f.at);
}

// The sun's light on a ground pixel `(i, j)` (normal +z, open = false).
fn sun_at_ground(i: i32, j: i32) -> f32 {
    let toward = max(view.sun_z, 0.0);
    if toward <= 0.0 || view.sun <= 0.0 {
        return 0.0;
    }
    let at = vec3<f32>(f32(i) + 0.5, f32(j) + 0.5, 0.001);
    if sun_occluded(at, false) {
        return 0.0;
    }
    return view.sun * toward * sun_smoke(at);
}

// How much of the sun's light comes through the smoke to `at` (voxels):
// along its ray up over the clouds' tops (the ground pass's pixel, as
// reckoned with the air over it).
fn sun_smoke(at: vec3<f32>) -> f32 {
    if view.n_clouds == 0u {
        return 1.0;
    }
    if ground_smoke.w > 0.0 {
        return ground_smoke.z;
    }
    let a = at / view.d;
    let top = clouds_top();
    if a.z >= top {
        return 1.0;
    }
    let way = vec3<f32>(view.sun_x, view.sun_y, view.sun_z);
    return transmit(a, a + way * ((top - a.z) / max(way.z, 0.05)));
}

// How much of the sky's light comes through the smoke to `at` (voxels):
// straight up, `s_sky_up` (the ground pass's pixel, as reckoned with the
// air over it).
fn sky_smoke(at: vec3<f32>) -> f32 {
    if ground_smoke.w > 0.0 {
        return ground_smoke.y;
    }
    let up = at / view.d;
    return transmit(up, up + vec3<f32>(0.0, 0.0, view.s_sky_up));
}

// What the lamps, flashes and tracers give a face: their light on it, the
// lamps' and the others' apart (their colours differ), and the highlight
// they put on it toward the camera if it is glossy.
struct Lamps {
    lit: vec3<f32>,
    seen: f32,
    spec: vec3<f32>,
}

// A face of normal `n` and gloss `gloss` (roughness, how much it reflects
// at its normal): what it reflects toward `v` of the light coming from `l`,
// for each of that light on it (its irradiance), times pi, so as a matte
// face of its own colour would show that much light.
fn shine(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, gloss: vec2<f32>) -> f32 {
    let h = normalize(l + v);
    let nh = max(dot(n, h), 0.0);
    let lh = max(dot(l, h), 1e-3);
    let a2 = gloss.x * gloss.x * gloss.x * gloss.x;
    let dd = nh * nh * (a2 - 1.0) + 1.0;
    let lobe = a2 / (0.5 * TAU * dd * dd);
    let f = gloss.y + (1.0 - gloss.y) * pow(1.0 - clamp(lh, 0.0, 1.0), 5.0);
    return 0.5 * TAU * lobe * f / (4.0 * lh * lh);
}

// The first `n` of the lamps', flashes' and tracers' light on face `f`
// (the lamps first), and on a face of gloss `gloss` (none: matte) the
// highlight each puts on it seen from `v` (`shine`): each light's ray to
// the face cast once for both.
fn lamps_shine(f: Face, gloss: vec2<f32>, v: vec3<f32>, n: u32) -> Lamps {
    let spot = f.lit / view.d;
    var out = Lamps(vec3<f32>(0.0), 0.0, vec3<f32>(0.0));
    var mask = tile_lights;
    while mask != 0u {
        let k = countTrailingZeros(mask);
        mask &= mask - 1u;
        if k >= n {
            break;
        }
        let light = light_k(k, spot);
        if !light.ok {
            continue;
        }
        let e = point_light(spot, f.normal, light.at, light.intensity);
        if e < view.s_cull || !reaches(f.at, light.at * view.d, light.holder, f.open) {
            continue;
        }
        let got = e * transmit(spot, light.at);
        out.lit += light.colour * got;
        out.seen += got;
        if gloss.y > 0.0 {
            out.spec += light.colour * (got * shine(f.normal, v, normalize(light.at - spot), gloss));
        }
    }
    return out;
}

// The first `n` of the lamps', flashes' and tracers' light on face `f`.
fn lamps_at(f: Face, n: u32) -> Lamps {
    return lamps_shine(f, vec2<f32>(0.0), vec3<f32>(0.0, 0.0, 1.0), n);
}

// How many lamps, flashes and tracers there are.
fn all_lights() -> u32 {
    return view.n_lamps + view.n_flashes + view.n_streaks;
}

// The sky's share a face sees, baked into the world by the simulation
// (`voxels::sky`): its lattice point `(gx, gy, gl)`'s face `f` (0 to 1),
// the open sky over the lattice's layers and where nothing is.
fn sky_point(gx: i32, gy: i32, gl: i32, f: u32) -> f32 {
    let n = 16 / i32(view.sky_cell);
    let cx = div_euclid(gx, n);
    let cy = div_euclid(gy, n);
    let b = s_col(cx, cy);
    if b == NONE || u32(gl) >= pool[b + R_SKY + 1u] {
        return 1.0;
    }
    let p = (gl * n + (gy - cy * n)) * n + (gx - cx * n);
    return f32(pbyte(b, pool[b + R_SKY], u32(p) * 5u + f)) / 255.0;
}

// The share of the sky a face sees: the lattice point nearest the point
// half a brick off it; a side looks half into the ground, so half its
// share.
fn sky_share(s: Seen, f: Face) -> f32 {
    var share = 1.0;
    if view.sky_cell > 0u {
        let middle = vec3<f32>(f32(s.x) + 0.5, f32(s.y) + 0.5, f32(s.k) + 0.5);
        let u = max((middle + f.normal * 2.5 - 2.0) / f32(view.sky_cell), vec3<f32>(-1.0e9, -1.0e9, 0.0));
        let g = vec3<i32>(floor(u + 0.5));
        share = sky_point(g.x, g.y, g.z, min(s.face, 4u));
    }
    if s.face != F_TOP {
        share *= 0.5;
    }
    return share;
}

// The lights' colours (linear sRGB).
fn sun_colour() -> vec3<f32> {
    return vec3<f32>(view.sun_c_r, view.sun_c_g, view.sun_c_b);
}

fn sky_colour() -> vec3<f32> {
    return vec3<f32>(view.sky_c_r, view.sky_c_g, view.sky_c_b);
}

fn lamp_colour() -> vec3<f32> {
    return vec3<f32>(view.lamp_c_r, view.lamp_c_g, view.lamp_c_b);
}

fn flash_colour() -> vec3<f32> {
    return vec3<f32>(view.flash_c_r, view.flash_c_g, view.flash_c_b);
}

// How bright a light of colour `c` is (its luminance, linear sRGB).
fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}
