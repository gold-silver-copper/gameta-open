// Mesas' field (`mesas.rs`): deserts stacked in decks, each its own land
// cut into terraces, hoodoos at the cliffs, roots hanging under. Its block
// is `Deserts::gpu`'s.

const MESAS_DECK: f32 = 1500.0;
const MESAS_FLOOR: f32 = -300.0;
const MESAS_HARD: f32 = 32.0;
const MESAS_SOFT: f32 = 13.0;
const MESAS_LEVELS: u32 = 8u;
const MESAS_CANYON: f32 = -0.35;
const MESAS_BATTER: f32 = 0.0004;
const MESAS_ROOT: f32 = 18.0;
const MESAS_ROOT_DEPTH: f32 = 200.0;
const MESAS_LAND_COUNT: u32 = 7u;
const MESAS_LAND_GAIN: f32 = 0.56;
const MESAS_LAND_SALT: u32 = 0x3E5Au;
const MESAS_HOODOO_CELL: f32 = 40.0;
const MESAS_SHAFT: f32 = 3.5;
const MESAS_CAP: f32 = 8.0;
const MESAS_CAP_HEIGHT: f32 = 5.0;
const MESAS_HOODOOS: f32 = 0.6;
const MESAS_BELOW: f32 = 298.0;
const MESAS_ABOVE: f32 = 262.0;

// `Steps::top`: the top of step `k` over the floor.
fn mesas_top(k: u32) -> f32 {
    return f32(k / 2u) * (MESAS_HARD + MESAS_SOFT) + select(0.0, MESAS_HARD, k % 2u == 1u);
}

// `Steps::threshold`: where the plan of step `k` starts.
fn mesas_threshold(k: u32, first: f32, rise: f32) -> f32 {
    if k == 0u {
        return MESAS_CANYON;
    }
    return first + rise * f32(k - 1u);
}

// `Land::at`.
fn mesas_land(r: u32, o: Octaves, at: vec2<f32>) -> f32 {
    return clamp(0.75 * octaves_sum(r, o, at, false), -1.0, 1.0);
}

// The hoodoo in the grid cell of `at` (`mesas::hoodoo`).
// The grid is `spacing` unscaled metres (`MESAS_HOODOO_CELL` grown).
fn mesas_hoodoo(r: u32, o: Octaves, first: f32, rise: f32, at: vec2<f32>, y: f32, salt: u32, spacing: f32) -> f32 {
    let c = cell_in(r, MESAS_HOODOO_GRID, vec3<f32>(at.x, 0.0, at.y));
    let half = spacing * 0.5;
    let others = half - max(abs(c.local.x), abs(c.local.z)) + (half - MESAS_CAP);
    let id = vec3<i32>(c.index.x, 0, c.index.z);
    if hash_cell(id, salt ^ 0x40D0u) > MESAS_HOODOOS {
        return others;
    }
    // Off the centre, as far as the cap allows.
    let jitter = vec2<f32>(hash_cell(id, salt ^ 0x11u) - 0.5, hash_cell(id, salt ^ 0x22u) - 0.5)
        * (spacing - 2.0 * MESAS_CAP);
    let flat = c.local.xz - jitter;
    let n = mesas_land(r, o, at - flat);
    // On a step, close under the next one's cliff.
    var k = MESAS_LEVELS;
    for (var i = 0u; i < MESAS_LEVELS; i++) {
        if n > mesas_threshold(i, first, rise) && n < mesas_threshold(i + 1u, first, rise) {
            k = i;
            break;
        }
    }
    if k == MESAS_LEVELS || mesas_threshold(k + 1u, first, rise) - n > rise * 0.4 {
        return others;
    }
    let foot = mesas_top(k);
    let height = mesas_top(k + 1u) - mesas_top(k) + 6.0 + 16.0 * hash_cell(id, salt ^ 0x33u);
    let rr = length(flat);
    let waist = MESAS_SHAFT * (0.8 + 0.3 * sin((y - foot) * 0.15));
    let shaft = 0.9 * max(rr - waist, max(foot - 4.0 - y, y - foot - height));
    let cap = max(rr - MESAS_CAP, abs(y - foot - height) - MESAS_CAP_HEIGHT * 0.5);
    return min(min(shaft, cap), others);
}

fn mesas_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let scale = mesas_scale(r);
    let grow = mesas_grow(r);
    let first = mesas_first(r);
    let rise = mesas_rise(r);
    let wavelength = mesas_wavelength(r);
    let decks = cell_in(r, MESAS_DECKS, p);
    let salt = hash_bits(vec3<i32>(0, decks.index.y, 0), mesas_salt(r));
    // Unscaled metres from here on, each deck its own land.
    let at = p.xz / scale;
    let o = octaves_resolved(octaves_grown(Octaves(wavelength, MESAS_LAND_COUNT, MESAS_LAND_GAIN, MESAS_LAND_SALT ^ salt, MESAS_LAND), grow), cell / scale);
    let middle = decks.local.y / scale;
    let y = middle - MESAS_FLOOR;
    let n = mesas_land(r, o, at);
    let slope = 0.75 * 0.5 * octaves_slope(o);
    let lean = sqrt(slope * slope + MESAS_BATTER * MESAS_BATTER);
    var d = INF;
    for (var k = 0u; k <= MESAS_LEVELS; k++) {
        let foot = mesas_top(max(k, 1u) - 1u);
        let cliff = (mesas_threshold(k, first, rise) + MESAS_BATTER * max(y - foot, 0.0) - n) / lean;
        d = min(d, max(y - mesas_top(k), cliff));
    }
    let root = MESAS_ROOT + MESAS_ROOT_DEPTH * max(n - MESAS_CANYON, 0.0);
    d = max(d, (-root - y) / (1.0 + MESAS_ROOT_DEPTH * slope));
    d = min(d, mesas_hoodoo(r, o, first, rise, at, y, salt, MESAS_HOODOO_CELL * grow));
    // Every other deck: the one above no nearer than its roots' reach, the
    // one below than its hoodoos'.
    let deck = MESAS_DECK * grow;
    let others = min(deck + MESAS_FLOOR - MESAS_BELOW - middle, middle - (MESAS_FLOOR + MESAS_ABOVE - deck));
    // Sediment: beds a few metres to tens thick, wavering.
    let bed0 = y + 60.0 * hash_cell(vec3<i32>(0), salt ^ 0xBEDu);
    let bed = sin(bed0 * 0.17 + 1.3 * sin(bed0 * 0.031) + 0.4 * n);
    let tone = 0.15 + 0.45 * (0.5 + 0.5 * bed) + 0.35 * clamp(y / mesas_top(MESAS_LEVELS), 0.0, 1.0);
    return sample_new(min(d, others) * scale, clamp(tone, 0.0, 1.0));
}
