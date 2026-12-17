// Cables' field (`cables.rs`): ropes laid crosswise layer on layer, each
// twisted of strands twisted of strands.

// An angle of up to thousands of radians brought into one turn first,
// TAU in two parts so the whole turns come off exactly: a GPU's `sin` and
// `cos` are only good near zero, and Rust's reduce exactly.
fn cables_turned(x: f32) -> f32 {
    let n = floor(x / TAU);
    return (x - n * 6.28125) - n * 0.0019353071795864769;
}

// `cables::stretch`.
fn cables_stretch(rate: f32, reach: f32) -> f32 {
    let h = 0.5 * abs(rate * reach);
    return h + sqrt(1.0 + h * h);
}

// The most generations of strands as authored, and the most a rope built
// larger takes (`grown_levels`; `cables_bundle` keeps one more).
const CABLES_MOST: u32 = 4u;
const CABLES_DEEPEST: u32 = 6u;

// `cables::bundle`, its recursion unrolled: down the generations, at most
// `most`, each one's own cylinder (`outs`) and its other strands
// (`others`) kept, then joined back up from the deepest.
fn cables_bundle(across0: vec2<f32>, along: f32, radius0: f32, strands: u32, pitch: f32, at: f32, thick: f32, least: f32, phase0: f32, most: u32) -> vec2<f32> {
    var outs: array<f32, 7>;
    var others: array<f32, 7>;
    var across = across0;
    var radius = radius0;
    var stretched = 1.0;
    var phase = phase0;
    var first = 0u;
    var d = 0.0;
    var tone = 0.0;
    var generation = 0u;
    for (; generation <= most; generation++) {
        let rho = length(across);
        // The bundle's own cylinder: a bound on everything in it, and all
        // of it far off.
        let outside = (rho - radius) / stretched;
        outs[generation] = outside;
        if generation >= most || radius * thick < least || rho > radius * 1.6 {
            d = outside;
            tone = f32(generation) / f32(most);
            break;
        }
        let sense = select(-1.0, 1.0, generation % 2u == 0u);
        let rate = sense * TAU / (pitch * radius);
        stretched = stretched * cables_stretch(rate, max(rho, radius));
        let turn = cables_turned(-(rate * along + phase));
        let s = sin(turn);
        let c = cos(turn);
        let q = vec2<f32>(c * across.x - s * across.y, s * across.x + c * across.y);
        // The strands' centres, and the core's for six or more.
        let sector = TAU / f32(strands);
        var nearest = INF;
        var centre_of = vec2<f32>(0.0);
        var which = 0u;
        var rest = INF;
        for (var i = 0u; i <= strands; i++) {
            var centre = vec2<f32>(0.0);
            if i == strands {
                if strands < 6u {
                    continue;
                }
            } else {
                let a = sector * f32(i);
                centre = vec2<f32>(cos(a), sin(a)) * at * radius;
            }
            let to = length(q - centre);
            if to < nearest {
                if nearest < INF {
                    rest = min(rest, nearest);
                }
                nearest = to;
                centre_of = centre;
                which = i;
            } else {
                rest = min(rest, to);
            }
        }
        others[generation] = (rest - radius * thick) / stretched;
        if generation == 0u {
            first = which;
        }
        across = q - centre_of;
        radius = radius * thick;
        phase = phase * 1.7 + 0.5;
    }
    for (var g = i32(generation) - 1; g >= 0; g--) {
        d = max(min(d, others[g]), outs[g]);
        if g == 0 {
            // The rope's own strands, by number, at the top generation.
            tone = 0.2 * f32(first % 3u) + 0.4 * tone;
        }
    }
    return vec2<f32>(d, tone);
}

fn cables_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let pitch = cables_pitch(r);
    let at = cables_at(r);
    let thick = cables_thick(r);
    let strands = cables_strands(r);
    let salt = cables_salt(r);
    let glows = cables_glows(r);
    let most = min(CABLES_MOST + grown_levels(cables_grow(r), 1.0 / thick), CABLES_DEEPEST);
    let size = regions[r].frames[CABLES_GRID].size.xyz;
    let half = size * 0.5;
    let room = min(half.x, half.y);
    let c = cell_in(r, CABLES_GRID, p);
    let layer = c.index.y;
    let along_x = rem_floor(layer, 2) == 0;
    // In the layer's own frame: `along` the ropes, `side` across them,
    // shifted by the layer's roll so the cribs never line up.
    let shift = hash_cell(vec3<i32>(0, layer, 0), salt) * size.x;
    var side_index = c.index.x;
    var side_local = c.local.x;
    var along = cables_z(r).x + (cables_z(r).y + p.z);
    if along_x {
        side_index = c.index.z;
        side_local = c.local.z;
        along = cables_x(r).x + (cables_x(r).y + p.x);
    }
    let u = side_local + half.x + shift;
    let k = floor(u / size.x);
    let id = vec3<i32>(side_index + i32(k), layer, 0);
    let local = vec2<f32>(u - (k + 0.5) * size.x, c.local.y);
    // Every other rope: beyond this cell's faces, and no nearer them than
    // its own reach.
    let rest = min(half.x - abs(local.x), half.y - abs(local.y)) + room * (1.0 - 0.62);
    if hash_cell(id, salt ^ 0x1u) < 0.2 {
        return sample_new(rest, 0.5);
    }
    let radius = room * 0.62 * (0.75 + 0.25 * hash_cell(id, salt ^ 0x2u));
    let phase = hash_cell(id, salt ^ 0x3u) * TAU;
    let b = cables_bundle(local, along, radius, strands, pitch, at, thick, cell * 1.1, phase, most);
    // Fibre: the cores of the finest strands glow.
    var glow = 0.0;
    if glows {
        glow = clamp(b.y - 0.55, 0.0, 0.45) * 2.0;
    }
    return Sample(min(b.x, rest), clamp(b.y, 0.0, 1.0), glow);
}
