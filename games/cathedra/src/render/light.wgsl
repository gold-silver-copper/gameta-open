// Light, as the scene reads it (light.rs keeps it): the key light through
// its maps (sun.wgsl), the probes' light (sky, bounce, the fill of
// flames), and the flames themselves, each with its own shadows.

struct Lamp {
    // Where, and how far it reaches.
    at: vec4<f32>,
    colour: vec4<f32>,
}

struct Lamps {
    lamps: array<Lamp, 256>,
    // Two cells a vector: each cell is eight lamp numbers (0: none), a byte each.
    cells: array<vec4<u32>, 1152>,
}

@group(1) @binding(0) var<uniform> light: Light;
@group(1) @binding(1) var<uniform> lamps: Lamps;
@group(1) @binding(2) var sun_map: texture_depth_2d;
@group(1) @binding(3) var compare: sampler_comparison;
@group(1) @binding(4) var glass_map: texture_2d<f32>;
@group(1) @binding(5) var glass_depth: texture_depth_2d;
@group(1) @binding(6) var probes: texture_3d<f32>;
@group(1) @binding(7) var smooth_sampler: sampler;
@group(1) @binding(8) var lamp_maps: texture_depth_2d;

// A flame's maps are squares this many pixels a side, six in a row for
// its six sides, four flames to a row of the sheet.
const LAMP_MAP: f32 = 64.0;

// The probes' light at `p`: the sky that reaches it, the key light
// bounced once, a share of the flames'; and in `a`, how open to the sky
// the place is. Beyond the probes' grid all is open ground under the sky:
// the sky's light and what the lit ground round it gives back, as a probe
// over open ground has it (`OPEN_BACK` of its rays find lit ground), so
// the land is lit alike on both sides of the grid's edge.
fn probe(p: vec3<f32>) -> vec4<f32> {
    let size = light.probe_dims.xyz * light.probe_lo.w;
    let q = (p - light.probe_lo.xyz) / size;
    let open_ground = vec4<f32>(light.sky_colour.rgb + light.key_colour.rgb * STONE_BACK * OPEN_BACK, 1.0);
    // Metres inside the grid's nearest side.
    let inside = min(min(q.x, 1.0 - q.x) * size.x, min(q.z, 1.0 - q.z) * size.z);
    if inside <= 0.0 {
        return open_ground;
    }
    let v = textureSampleLevel(probes, smooth_sampler, vec3<f32>(q.x, q.z, clamp(q.y, 0.0, 1.0)), 0.0);
    return mix(open_ground, v, clamp(inside / 16.0, 0.0, 1.0));
}

// Whether lamp `id` (from 0) sees `p`: its six small maps hold how far
// it sees each way.
fn lamp_sees(id: u32, lamp: Lamp, p: vec3<f32>) -> f32 {
    let v = (p - lamp.at.xyz) * 0.96;
    let a = abs(v);
    var face = 0u;
    var f = vec3<f32>(sign(v.x), 0.0, 0.0);
    var u = vec3<f32>(0.0, 1.0, 0.0);
    if a.y >= a.x && a.y >= a.z {
        face = 2u;
        f = vec3<f32>(0.0, sign(v.y), 0.0);
        u = vec3<f32>(0.0, 0.0, 1.0);
    } else if a.z >= a.x {
        face = 4u;
        f = vec3<f32>(0.0, 0.0, sign(v.z));
    }
    if dot(f, vec3<f32>(1.0)) < 0.0 {
        face += 1u;
    }
    let r = cross(f, u);
    let w = max(dot(v, f), 1e-4);
    let uv = clamp(vec2<f32>(dot(v, r), -dot(v, u)) / w * 0.5 + 0.5, vec2<f32>(0.5 / LAMP_MAP), vec2<f32>(1.0 - 0.5 / LAMP_MAP));
    let square = vec2<f32>(f32((id % 4u) * 6u + face), f32(id / 4u));
    let sheet = (square + uv) * LAMP_MAP / vec2<f32>(textureDimensions(lamp_maps));
    let near = 0.05;
    let far = lamp.at.w;
    let depth = far / (far - near) - near * far / ((far - near) * w);
    return textureSampleCompareLevel(lamp_maps, compare, sheet, depth);
}

// The candles and lanterns near `p`, on a face that looks along `n`:
// each falls off in rings, flickers by a step, and is hidden by what
// stands between.
fn lamp_light(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let g = (p.xz - light.grid.xy) / light.grid.z;
    let side = i32(light.grid.w);
    let cell = vec2<i32>(floor(g));
    if cell.x < 0 || cell.y < 0 || cell.x >= side || cell.y >= side {
        return vec3<f32>(0.0);
    }
    let i = cell.y * side + cell.x;
    let word = lamps.cells[i >> 1];
    var ids = word.xy;
    if (i & 1) == 1 {
        ids = word.zw;
    }
    var sum = vec3<f32>(0.0);
    for (var k = 0u; k < 8u; k += 1u) {
        var id = (ids.x >> (8u * k)) & 255u;
        if k >= 4u {
            id = (ids.y >> (8u * (k - 4u))) & 255u;
        }
        if id == 0u {
            break;
        }
        let lamp = lamps.lamps[id - 1u];
        let to = lamp.at.xyz - p;
        let far = length(to);
        let reach = max(1.0 - far / lamp.at.w, 0.0);
        if reach <= 0.0 {
            continue;
        }
        let facing = max(dot(n, to / max(far, 1e-3)), 0.0) * 0.85 + 0.15;
        // A flame's light jumps between three strengths, eight times a second.
        let tick = floor(frame.eye.w * 8.0);
        let flicker = 0.86 + 0.14 * floor(fract(sin(tick * 12.9898 + f32(id) * 78.233) * 43758.5453) * 3.0);
        // Looked up off the face by a map pixel's width there (a face of
        // the flame's cube spans 2 units a unit away over LAMP_MAP pixels),
        // more the more it slants away from the flame: a wall the flame
        // grazes would otherwise shadow itself in whole faces of the cube.
        let slant = max(dot(n, to / max(far, 1e-3)), 0.25);
        let seen = lamp_sees(id - 1u, lamp, p + n * (0.06 + far * 2.0 / LAMP_MAP * 1.5 / slant));
        sum += lamp.colour.rgb * (reach * reach * facing * flicker * seen / (1.0 + far * far * FADE));
    }
    return sum;
}
