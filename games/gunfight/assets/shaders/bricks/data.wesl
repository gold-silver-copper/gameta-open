// ---- (head) ----

struct View {
    origin_x: i32,
    origin_y: i32,
    size_x: u32,
    size_y: u32,
    eye_x: f32,
    eye_y: f32,
    hv: f32,
    zcap: f32,
    d: f32,
    tallest_s: u32,
    tallest_d: u32,
    sg_x: i32,
    sg_y: i32,
    sg_w: u32,
    sg_h: u32,
    dg_x: i32,
    dg_y: i32,
    dg_w: u32,
    dg_h: u32,
    pt_x: i32,
    pt_y: i32,
    pt_w: u32,
    pt_h: u32,
    // 1 the ground wet (a step darker, its material's).
    flags: u32,
    n_paints: u32,
    // The player's eyes (scene.rs `SightView`): whether there are any, where
    // (voxels, snapped to quarters), what they reach (`sim::sight::View`,
    // every pair of eyes' own: which way they face, unit across the ground;
    // the near circle's radius, m; the cone's half-angle; the reach, m; the
    // soft edge's width a metre off, rad, and its least, m; how far the
    // cone's sides curve into the circle, m; the least contrast), how many
    // rays the sight pass sends round them, a band of its volume's height
    // (voxels), and the player's own number (+ 1: its body does not hide
    // anything from its eyes). A lamp's brightest, and how
    // many clouds there are.
    has_eye: u32,
    sight_x: f32,
    sight_y: f32,
    sight_z: f32,
    face_x: f32,
    face_y: f32,
    v_near: f32,
    v_half: f32,
    v_range: f32,
    v_edge: f32,
    v_fade: f32,
    v_join: f32,
    v_least: f32,
    sight_rays: u32,
    sight_band: f32,
    player_owner: u32,
    pick_i: i32,
    pick_j: i32,
    sight_cell: u32,
    s_lamp: f32,
    // The air's blocks held (none, no smoke or dust: smoke.wesl).
    n_clouds: u32,
    n_lamps: u32,
    n_flashes: u32,
    // The lights that are not the weather's (sight/light.rs's model, one
    // unit with the sun's): a muzzle flash's intensity a unit of its size,
    // a tracer's, the nearest a light is reckoned from (m), the least light
    // traced, the eyes' exposure, and how many tracers' streaks lie among
    // the lights.
    s_flash: f32,
    s_tracer: f32,
    s_near: f32,
    s_cull: f32,
    exposure: f32,
    n_streaks: u32,
    // How far over a point the sky's light is reckoned through the smoke
    // (m), and where a lamp's beam is gone (a share of its half-angle).
    s_sky_up: f32,
    s_beam_edge: f32,
    // How far a face lit `l` is seen: `s_reach · l^s_power` (m:
    // `LightNeed::reach`).
    s_reach: f32,
    s_power: f32,
    // Toward the sun (unit, z up), how strongly it lights, and the way its
    // rays climb: voxels across per voxel up.
    sun_x: f32,
    sun_y: f32,
    sun_z: f32,
    sun: f32,
    climb_x: f32,
    climb_y: f32,
    // The sky's strength (the weather's), the eyes' white (the light that
    // shows a face's own colour, adapted to the weather's), the tone curve's
    // knee (`tone_map`), how much brighter light shows a face at most
    // (`seen_light`) and the sky's lattice's cell (voxels; 0 not baked: the
    // sky open).
    sky: f32,
    white: f32,
    knee: f32,
    shoulder: f32,
    sky_cell: u32,
    // The world voxels a pixel of the image stands for across (2 in the far
    // view: every other ray), the marks' table's size (entries, a power of
    // two) and how many owners there are.
    stride: i32,
    n_marks: u32,
    n_owners: u32,
    // The voxel columns the sight pass looks over (sight.wesl): the first,
    // and how many across and along.
    sr_x: i32,
    sr_y: i32,
    sr_w: u32,
    sr_h: u32,
    // The air (air.wesl): its cells this frame (the first, cells from the
    // world's origin, and how many across, along and up), a cell's side
    // (m); the weather's haze (how much light it takes per metre, and its
    // colour, linear sRGB); and the time (s), the smoke's drift.
    air_x: i32,
    air_y: i32,
    air_w: u32,
    air_h: u32,
    air_n: u32,
    air_m: f32,
    haze: f32,
    haze_r: f32,
    haze_g: f32,
    haze_b: f32,
    time: f32,
    // The dimmed world (voxels.ron's `fog`: `dimmed`): the band its
    // lightness is laid into, its chroma at most, how much cooler, a wall's
    // top edge how much lighter.
    dim_dark: f32,
    dim_light: f32,
    dim_chroma: f32,
    dim_cool: f32,
    dim_edge: f32,
    // The lights' colours (linear sRGB): the sun's, the sky's, a lamp's, a
    // flash's (and a tracer's).
    sun_c_r: f32,
    sun_c_g: f32,
    sun_c_b: f32,
    sky_c_r: f32,
    sky_c_g: f32,
    sky_c_b: f32,
    lamp_c_r: f32,
    lamp_c_g: f32,
    lamp_c_b: f32,
    flash_c_r: f32,
    flash_c_g: f32,
    flash_c_b: f32,
    // How much of its look the world hidden only behind a person keeps.
    dim_behind: f32,
    // Display-space multipliers applied after visibility and lighting.
    daylight_r: f32,
    daylight_g: f32,
    daylight_b: f32,
    turf_r: f32,
    turf_g: f32,
    turf_b: f32,
    rain: f32,
    snow: f32,
    fall_tick: u32,
    fall_seed: u32,
    outline_owner: u32,
    dir_x: f32,
    dir_y: f32,
    dir_z: f32,
    half_tan: f32,
    far_m: f32,
}

// A thing's paint (06's `Paint`): its palette tone's code, whether it
// glows, its owner's number + 1 (0 none: a light's holder's own voxels
// stand in no way of its light), and whether sight passes it (an effect's:
// drawn, no matter).
struct Paint {
    tone: u32,
    glow: u32,
    owner: u32,
    passes: u32,
}

@group(0) @binding(0) var<storage, read> view: View;

// The palette (48, RGB in a word), then the look's tables (T_*: the
// materials' recipes, the grounds', the props' parts' tones, the zones).
@group(0) @binding(1) var<storage, read> tables: array<u32>;

// The world's chunk columns: a record's place in the pool + 1.
@group(0) @binding(2) var<storage, read> s_slots: array<u32>;

@group(0) @binding(3) var<storage, read> pool: array<u32>;

// The frame's moving chunk columns, the same.
@group(0) @binding(4) var<storage, read> d_slots: array<u32>;

// The ground's paint, a byte a world pixel: its tone's code + 1, blood 128.
@group(0) @binding(5) var<storage, read> overlay: array<u32>;

// The world's owners by slot, 12 words each (tables.rs `owner_words`): its
// kind's code, material, prop (+ 1), voxels up; where it is (x, y), its
// turn (cos, sin), its half size (x, y), its grid's columns across and its
// voxel (m).
@group(0) @binding(6) var<storage, read> owners: array<u32>;

@group(0) @binding(7) var<storage, read> paints: array<Paint>;

// The lamps (from, way, reach, half angle) and the flashes (at, size).
@group(0) @binding(8) var<storage, read> lights: array<f32>;

@group(0) @binding(9) var out_image: texture_storage_2d<rgba8unorm, write>;

// Per 16 × 16 tile of the image: where its rays start (its highest brick
// voxel, and its detail's, over their footprint).
@group(0) @binding(10) var<storage, read_write> tiles: array<u32>;

// The tiles something stands over (emptied before each frame): their
// count, then their list.
@group(0) @binding(11) var<storage, read_write> work: array<atomic<u32>>;

@group(0) @binding(12) var<storage, read_write> lists: array<u32>;

// What lies on the still matter's voxels (marks.rs): a table of three
// words an entry (the owner's slot + 1, then its column << 8 | its voxel
// up, then what lies there; 0 empty), probed from `mark_hash`.
@group(0) @binding(13) var<storage, read> marks: array<u32>;

// What the player's eyes see (sight.wesl): per voxel column of the sight's
// region, a bit per band of height in their line of sight.
@group(0) @binding(14) var<storage, read_write> sight: array<atomic<u32>>;

// The air (smoke.wesl): its header, its blocks' slots, their cells' codes.
@group(0) @binding(15) var<storage, read> smoke: array<u32>;

// The air (air.wesl): per cell of the frame's, its light (linear sRGB) and
// how much its smoke takes per metre.
@group(0) @binding(16) var<storage, read_write> air: array<f32>;

// The sight's region's voxel columns (sight.wesl), made before the sight's
// rays walk them: a bit each, whether anything solid stands in it (rows of
// whole words), then where it does, its solid voxels from the ground up, a
// bit each (the first 96; four words a column).
@group(0) @binding(17) var<storage, read_write> sight_cols: array<u32>;

// What the cursor's pixel shows (pixel.wesl): where (m, three floats'
// bits) and what (`PICK_*`), read back by the main world.
@group(0) @binding(18) var<storage, read_write> pick: array<u32, 4>;

// The air over the ground (bricks.wesl `ground_air_pass`): at every fourth
// pixel of the image each way, two words: the light it scatters toward the
// camera and how much it lets through (air.wesl `air_over`), and the
// smoke's share of the light on the ground there (`ground_smoke`); rows of
// `ground_air_w()`.
@group(0) @binding(19) var<storage, read_write> ground_air: array<vec4<f32>>;

const PICK_NONE: u32 = 0u;
const PICK_FLOOR: u32 = 1u;
const PICK_STANDING: u32 = 2u;

// The indirect dispatch (a group of its own: a dispatch reads it).
@group(1) @binding(0) var<storage, read_write> args: array<u32>;

const NONE: u32 = 0xffffffffu;

const TAU: f32 = 6.2831855;

const ACCENT: u32 = 7u;

// The look's tables' places (tables.rs `T_*`), a material's words, and
// an owner's.
const T_PAL_LIN: u32 = constants::T_PAL_LIN;

const T_UNSEEN: u32 = constants::T_UNSEEN;

const T_SEEN: u32 = constants::T_SEEN;

const T_MATERIALS: u32 = constants::T_MATERIALS;
const T_GROUNDS: u32 = constants::T_GROUNDS;
const T_GROUND: u32 = constants::T_GROUND;
const MATERIAL_WORDS: u32 = constants::MATERIAL_WORDS;
const OWNER_WORDS: u32 = constants::OWNER_WORDS;

// A moving voxel entry's mark that it is a thing's (dynamic.rs `THING`): a
// door's leaf, the gate, the moving cover, sampled from its
// object of matter; the rest is its owner's static entry.
const THING: u32 = constants::THING;



// A record's words (last-bevy:crates/client/src/native/bricks/gpu/pack.rs).
const R_HEAD: u32 = 0u;

const R_BTOP: u32 = 2u;

const R_CHUNKS: u32 = 10u;

const R_BRICKS: u32 = 11u;

const R_PAL: u32 = 12u;

const R_IDX: u32 = 13u;

const R_SKY: u32 = constants::R_SKY;

const R_VTOP: u32 = constants::R_VTOP;

// What a ray met.
const W_NONE: u32 = 0u;

const W_STATIC: u32 = 2u;

const W_DYNAMIC: u32 = 3u;

// A face: the top, or the side's outward normal.
const F_TOP: u32 = 0u;

const F_XPOS: u32 = 1u;

const F_XNEG: u32 = 2u;

const F_YPOS: u32 = 3u;

const F_YNEG: u32 = 4u;
// A voxel's underside: no camera ray meets it, a light's or a way's from
// below may.
const F_UNDER: u32 = 5u;

// ---- a record ----

// A hit in a column: its voxel (−1 none) and its entry.
struct KE {
    k: i32,
    e: u32,
}

// ---- the world as a frame's rays walk it (dynamic.rs `Full`) ----

struct Who {
    kind: u32,
    e: u32,
}

struct Met {
    k: i32,
    who: Who,
    // The voxel column met (world voxels), and the face of the voxel the
    // ray came in by (`world_ray`'s; others leave it the top).
    x: i32,
    y: i32,
    face: u32,
}

// ---- the ground (recipes.rs `ground`, scene.rs `Grounds::at`) ----

// What a walk passes through as if it were not there: what moves (for a
// camera's ray, what the player's eyes do not reach: `trace_seen`; for the
// eye's ray, always), the paint's pressing of the grass (the dimmed world:
// nothing laid down shows there), one static owner's voxels (its slot + 1;
// 0 none), one owner's moving things (its number + 1, `Paint::owner`; 0
// none: a light's ray passes its holder's own body and gun), and the
// static owners that move (doors, the gate, the moving cover: the unseen
// world shows none), and what glows (a flash, a tracer, a spark: light, so
// a light's ray passes it and it casts no shadow).
struct Pass {
    moving: bool,
    paint: bool,
    slot: u32,
    holder: u32,
    still: bool,
    glow: bool,
}

// ---- the traversal (trace.rs) ----

const AX_NONE: u32 = 0u;

const AX_X: u32 = 1u;

const AX_Y: u32 = 2u;

const ANY_LO: vec2<i32> = vec2<i32>(-2147483647, -2147483647);

const ANY_HI: vec2<i32> = vec2<i32>(2147483647, 2147483647);

struct Seen {
    x: i32,
    y: i32,
    k: i32,
    face: u32,
    who: Who,
    z: f32,
}

// ---- the camera's rays, exact (trace.rs `Ray`, `Z`, `ExactWalk`) ----

//
// A height on the ray to world pixel `(i, j)` is `H·p / m` voxels (`H` the
// camera's height, whole voxels): the eye's pixel is `(dx, dy)` from it, so
// the ray crosses the edge `x = X` at `H·(2(X − i) − 1) / (2·dx)` and starts
// at a whole height. Every comparison that decides which voxel a ray meets
// is in whole numbers (each product well inside 32 bits at the ladder's
// sizes), so it does not hang on how the GPU rounds floats.

struct Ray {
    i: i32,
    j: i32,
    dx: i32,
    dy: i32,
    h: i32,
}

struct Z {
    p: i32,
    m: i32,
}

struct EWalk {
    cell: vec2<i32>,
    size: i32,
    px: i32,
    py: i32,
    mx: i32,
    my: i32,
    step: vec2<i32>,
    z: Z,
    end: Z,
    axis: u32,
    lo: vec2<i32>,
    hi: vec2<i32>,
}

struct EStep {
    ok: bool,
    cell: vec2<i32>,
    zin: Z,
    zout: Z,
    axis: u32,
}

// ---- the eye's ray (sim::voxels::ray, its twin: the same sums in 32 bits) ----

//
// A ray between two points kept in quarters of a voxel walks the chunk
// columns it crosses, and in those that hold anything as high as it is
// there, the voxel columns; in each, the voxels up it spans. Every
// comparison that decides which column it crosses next and which voxels
// it spans is in whole numbers (each product well inside 32 bits for a ray
// under 80 m), so it meets what the simulation's ray meets, to the voxel.
// The eye's ray meets the world's voxels and the living bodies' volumes
// (their own records, `b_col`), never the drawn things'.

// A share of a ray, n / d (d > 0).
struct Frac {
    n: i32,
    d: i32,
}





// ---- the lights ----


// A light that is not the weather's, as one lights a point: where it
// shines from (m), its intensity (at 1 m, square to it), and its holder
// (its owner's number + 1; 0 none); `ok` false where it lights nothing
// there.
struct PointLight {
    ok: bool,
    at: vec3<f32>,
    intensity: f32,
    holder: u32,
    colour: vec3<f32>,
}

// How far light `k` lights anything (m): where its brightest falls under
// the cull (its intensity, times the eyes' exposure, over the square of
// how far); and the ground it shines from (its streak's ends for a
// tracer's).
struct Reach {
    lo: vec2<f32>,
    hi: vec2<f32>,
    r: f32,
    box_lo: vec2<f32>,
    box_hi: vec2<f32>,
}

// The lights that reach the pixel's tile (`tiles_pass`: bit `k`, the 32nd
// standing for itself and all after it); all where no tile is asked.
var<private> tile_lights: u32 = 0xffffffffu;

// Conservative upper bound on height z below which a sun ray from this tile
// can be occluded (`tiles_pass`); rays starting at `p.z >= tile_sun_roof`
// are guaranteed unoccluded. Defaults to 255 outside tiled passes.
var<private> tile_sun_roof: u32 = 255u;

// ---- the light: one tracer ----
// A lamp's words among the lights (where it shines from, m; its way across
// the ground; its half angle; its holder) and a flash's (where it flares, m;
// its size; its shooter): gpu/mod.rs `lights`.
const LAMP_WORDS: u32 = constants::LAMP_WORDS;

const FLASH_WORDS: u32 = constants::FLASH_WORDS;

// A tracer's streak's: tail and head (m), its shooter. A cloud's (centre,
// radius, top, extinction). The numbers in braces are Rust's
// (`gpu::shader_defs`).
const STREAK_WORDS: u32 = constants::STREAK_WORDS;

// The air's header's words (smoke.wesl).
const SMOKE_HEAD: u32 = constants::SMOKE_HEAD;

// A light ray's walk over cells `size` voxels a side, kept within cells
// `lo..=hi`, by how far along the ray (0 at its start, 1 at its end): the
// cell it is over, how far along it crosses the next x and y edge and how
// far apart those are a cell, how far along it is and where it ends.
struct LWalk {
    cell: vec2<i32>,
    step: vec2<i32>,
    next: vec2<f32>,
    delta: vec2<f32>,
    t: f32,
    end: f32,
    lo: vec2<i32>,
    hi: vec2<i32>,
}

// A cell of a light ray's walk and how far along the ray is over it, from
// and to.
struct LStep {
    ok: bool,
    cell: vec2<i32>,
    tin: f32,
    tout: f32,
}

const NEVER: f32 = 3.0e38;

// Where a light ray from what a camera's ray met starts: the middle of the
// face it met (the plane's or a top's, a side's), a hair off it along its
// normal, so it does not meet its own voxel; where a light's light on it is
// reckoned, a quarter of a voxel off (as the simulation's point lit:
// sight/light.rs `Lit`); and that normal.
struct Face {
    at: vec3<f32>,
    lit: vec3<f32>,
    normal: vec3<f32>,
    // Whether what moves stands in no way of its light (a person, lit flat).
    open: bool,
}

// The light at what a camera's ray met: how bright (its colour's
// luminance) and its colour (linear sRGB, over that brightness); and what
// the face reflects toward the camera by its gloss (linear sRGB, the
// light's units; none matte: reflect.wesl).
struct Light {
    l: f32,
    tint: vec3<f32>,
    spec: vec3<f32>,
    // The light sight reads (in the sun's unit, `sim::sight::light`'s
    // model): the sky's baked share, the sun's, the lamps', flashes' and
    // tracers', none of the light the world throws back.
    sight: f32,
}

// The light at `s`, worked out once a pixel (`light_at`) and kept for
// both its shade and whether it is lit enough to be seen; a pixel's trace
// begins by forgetting it (`trace_seen`).
var<private> lit_kept: bool;

var<private> lit_at: vec4<i32>;

var<private> lit_was: Light;

// The smoke's share of the light on the ground pixel drawn, reckoned with
// the air over it (`ground_air`) where the ground pass draws it: how much
// comes through from it to the eyes, from the sky and from the sun (xyz);
// w 1 where given, else 0 (each reckoned on its own).
var<private> ground_smoke: vec4<f32>;

// ---- what a ray met, as drawn ----

// ---- a tile (render.rs `Tile`) ----

// A pixel as drawn: what its ray met, and its colour (sRGB).
struct Pixel {
    seen: Seen,
    rgb: vec3<f32>,
}


// ---- the fog of war ----

// The smoke's tone: the stone ramp's light end, as the flat smoke was.
const SMOKE_TONE: u32 = 4u;
