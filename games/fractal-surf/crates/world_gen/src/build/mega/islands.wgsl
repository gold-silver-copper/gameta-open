// Hook-scale frontiers. One field and one palette across a sea of islands;
// the same bodies stand in the single-family visits without a cell-dependent
// change of topology between the finest mesh and the far march.
const ISLE_GYROID: u32 = 0u;
const ISLE_JULIA: u32 = 1u;
const ISLE_APOLLONIAN: u32 = 2u;
const ISLE_TETRA: u32 = 3u;
const ISLE_BOX: u32 = 4u;
const ISLE_MIXED: u32 = 5u;

// Five colours on a square lattice: adding ±1 and ±2 modulo five puts
// all four other colours in reach. Use it at both scales of the atlas.
fn atlas_colour(id: vec3<i32>, phase: i32) -> u32 {
    let k = 2 * rem_i32(id.x, 5) - rem_i32(id.z, 5) - rem_i32(id.y, 5);
    return u32(rem_floor(k + phase, 5));
}

fn island_kind(id: vec3<i32>) -> u32 {
    let seed = world.seeds.y;
    let turn = vec3<i32>(select(-1, 1, (seed & 2u) == 0u), 1, select(1, -1, (seed & 1u) == 0u));
    return atlas_colour(id * turn, i32((seed >> 2u) % 5u));
}

fn island_cell(r: u32, frame: u32, p: vec3<f32>) -> Cell {
    // Stagger the islands below a gap. Leave the uppermost row against
    // open sky and give its towers as much headroom as they need.
    let y = world_y(r, p.y);
    let at = vec3<f32>(p.x, p.y - max(y, 0.0), p.z);
    var c = cell_in(r, frame, at);
    if (c.index.y & 1) != 0 {
        let shift = regions[r].frames[frame].size.x * 0.5;
        c = cell_in(r, frame, at + vec3<f32>(shift, 0.0, shift));
    }
    c.local.y += max(y, 0.0);
    return c;
}

// An Apollonian gasket in a meridian. Fold the three identical sectors
// onto one. In a unit circle the three kissing discs have radius
// 2*sqrt(3)-3; reflect one across the other two and the enclosing circle
// (Descartes' theorem) for the next generation. Revolve each disc about
// its own diameter to open up the two sides as spherical banks.
fn pearls(p: vec3<f32>, radius: f32) -> Sample {
    var q = vec2<f32>(abs(p.x), p.y);
    // Reflect across the 30-degree ray, then fold the part that went
    // past vertical back onto the fundamental 30..90 degree wedge.
    let side = vec2<f32>(-0.5, 0.8660254);
    q -= 2.0 * min(dot(q, side), 0.0) * side;
    q.x = abs(q.x);
    let a = length(vec3<f32>(q - vec2<f32>(0.0, 0.5358984) * radius, p.z)) - 0.4641016 * radius;
    let b = length(vec3<f32>(q - vec2<f32>(0.6720277, 0.3880) * radius, p.z)) - 0.2240092 * radius;
    // Reflect the surrounding discs again: six smaller outer pearls
    // and three in the crooks between the large ones.
    let c = length(vec3<f32>(q - vec2<f32>(0.550485, 0.699210) * radius, p.z)) - 0.110097 * radius;
    let e = length(vec3<f32>(q - vec2<f32>(0.431336, 0.249032) * radius, p.z)) - 0.053917 * radius;
    let heart = length(p) - 0.0717968 * radius;
    let d = min(min(a, b), min(heart, min(c, e)));
    let nacre = clamp(0.5 + 0.5 * p.y / radius, 0.0, 1.0);
    return Sample(d - 1.5, 0.48 + nacre * 0.19, select(0.035, 0.24, d < a));
}

fn island_body(kind: u32, q: vec3<f32>, radius: f32, habit: f32) -> Sample {
    let edge = length(q) - radius;
    if edge >= 6.0 { return Sample(edge, 0.5, 0.0); }
    if kind == ISLE_GYROID {
        // A sheet, not a filled labyrinth. Both sides can be ridden.
        let g = tpms(q, radius * (1.65 + 0.54 * habit), 28.0, 0.0, TPMS_GYROID);
        let rim = smoothstep(-10.0, 0.0, edge);
        return Sample(max(g.x, edge), 0.14 + 0.17 * g.y + 0.10 * rim, 0.26 * rim);
    }
    if kind == ISLE_JULIA {
        let unit = radius * 0.75;
        let c = select(vec4<f32>(-0.291, -0.399, 0.339, 0.437),
            vec4<f32>(-0.137, -0.63, -0.338, -0.18), habit > 0.55);
        let j = julia4(q / unit, c, 0.13 + habit * 0.20, 0.08, 8u);
        let d = 0.64 * j.x * unit - 3.0;
        let tips = smoothstep(-0.55 * radius, 0.0, edge);
        return Sample(max(d, edge), 0.7 + 0.11 * j.y + 0.16 * tips, 0.2 * tips);
    }
    if kind == ISLE_APOLLONIAN {
        return pearls(q, radius);
    }
    if kind == ISLE_TETRA {
        let half = radius * 0.58;
        let t = sierpinski(q / half, 2u, 2.0);
        let d = max(t.x * half - 4.0, t.z * half - half * 0.25 - 2.5);
        return Sample(max(d, edge), 0.74 + 0.29 * t.y, 0.14 * t.y);
    }
    // Positive scales near three open up the nested crosses; the
    // negative-scale solid closes them at riding thickness.
    let unit = radius * 0.33;
    let m = mandelbox(q / unit, 3.0 + habit * 0.32, 9u);
    let d = m.x * unit - 1.6;
    return Sample(max(d, edge), 0.08 + 0.33 * m.y, 0.28 * (1.0 - m.y));
}

// Only the integer cell and the visit decide these rolls. A ray can
// prepare them on demand; a chunk can reuse them for a whole patch.
struct Tide {
    lower: bool,
    transverse: bool,
    part: f32,
    roll: f32,
    swing: f32,
    left: f32,
    right: f32,
}

fn tide_of(id: vec3<i32>) -> Tide {
    // Roll a pair of layers together. Keep the half-cell stagger across
    // the bank but cancel it along the bank. Their widths add to 124 m
    // over the 112 m stagger, even through the narrow end.
    let layer = vec3<i32>(0, div_floor(id.y + 1, 2), 0);
    let seed = world.seeds.y;
    let transverse = ((seed ^ bitcast<u32>(layer.y)) & 1u) == 0u;
    let index = select(id.z, id.x, transverse);
    return Tide((id.y & 1) != 0, transverse, f32(rem_i32(index, 3)) / 3.0,
        hash_cell(layer, seed ^ 19u), hash_cell(layer, seed ^ 61u),
        1.13 + 0.27 * hash_cell(layer, seed ^ 79u),
        1.13 + 0.27 * hash_cell(layer, seed ^ 71u));
}

// The lower tide: meandering 48 to 54 degree banks and a rounded trough.
fn undertow(q: vec3<f32>, tide: Tide, grow: f32) -> Sample {
    let lower = tide.lower;
    let transverse = tide.transverse;
    let along = select(q.z, q.x, transverse) - select(0.0, 112.0, lower);
    let swing = tide.swing;
    let phase = TAU * (along / 672.0 + tide.part + (tide.roll - 0.5) * 0.36);
    let bend = (32.0 + 20.0 * swing) * sin(phase);
    // In a transverse sea put the first swell under the end of the
    // launch, not in the lee of the home island, 72 m behind it.
    let lateral = select(q.x, q.z + 92.0, transverse);
    let x = rem_euclid(lateral + 112.0 + bend, 224.0) - 112.0;
    let cross = abs(x);
    let camber = select(tide.right, tide.left, x < 0.0);
    let rise = -smin(0.0, (19.0 - cross) * camber, 18.0);
    let h = q.y + 76.0 + 9.0 * swing - rise + 5.0 * cos(phase * 3.0);
    // Return to metres before thickening: a wider layout still has
    // the same thickness and edge highlights, not a magnified mesh.
    let sheet = (abs(h) * grow - 14.0) * 0.50;
    let width = 58.0 + 12.0 * sin(phase * 2.0);
    let end = (cross - select(width, 124.0 - width, lower)) * grow * 0.75;
    let lip = smoothstep(-12.0, -1.0, end);
    let wave = Sample(max(end, sheet), 0.09 + 0.0018 * rise + 0.19 * lip, 0.2 * lip);
    if !lower { return wave; }

    // A miss through the upper gap can fall straight down to the bottom
    // of this trough. Hang a bank over its centre between the islands.
    // Keep the tips short: a glancing hit farther out can throw the
    // rider past the wave. The oval covers just 9% of a cell in plan.
    // With bend's along-slope <= 0.49, the oval's gradient is at most
    // length(1, 0.49 + 2/3) and the bank's length(1.29, 0.70, 1).
    let span = rem_euclid(along + 112.0, 224.0) - 112.0;
    let edge = (length(vec2<f32>(x - 4.0, span * (2.0 / 3.0))) - 31.0) * grow * 0.64;
    let lift = 32.0 + 1.29 * x + 3.0 * sin(2.0 * phase);
    let wing = (abs(q.y - lift) * grow - 14.0) * 0.5;
    let rim = smoothstep(-8.0, 0.0, edge);
    return course_union(wave, Sample(max(edge, wing), 0.17 + 0.24 * rim, 0.29 * rim));
}

// Two banks folded out of the same solid. Trim the leaf cubes as well
// as the faces, leaving little flat tips at the ends of the ride.
fn reef_spur(p: vec3<f32>, half: f32, depth: u32) -> Sample {
    let t = sierpinski(p / half, depth, 2.0);
    let face = t.x * half - 2.8;
    let joint = t.z * half - half * exp2(-f32(depth)) - 1.7;
    let seam = smoothstep(-3.0, 0.0, joint - face);
    let tone = 0.70 + 0.19 * t.y + 0.14 * seam;
    return Sample(max(face, joint), min(tone, 1.0), 0.18 * seam);
}

// A fork in the lip of the home island. The outer edges curl upwards
// and the trough falls away, so a straight jump, a carve out to the side
// and a high swing all lead to different places.
fn wishbone(p: vec3<f32>) -> Sample {
    let across = abs(p.x);
    let drop = max(0.0, -p.z - 6.0);
    let height = max(1.0 - 1.28 * drop, -20.0 + 1.28 * across);
    // Low right shoulder for a side cast, high left comb for a wall ride.
    let side = max(p.x - 19.0, -p.x - 33.0);
    let edge = max(side, max(drop - 16.0 - 0.31 * across, p.z - 48.0));
    let d = max((abs(p.y - height + 8.0) - 8.0) * 0.61, edge * 0.95);
    let rim = smoothstep(-7.0, 0.0, edge);
    return Sample(d, 0.15 + 0.007 * across + 0.07 * rim, 0.28 * rim);
}

struct Island {
    tide: Tide,
    kind: u32,
    habit: f32,
    radius: f32,
    levels: f32,
    turn: vec4<f32>,
}

fn prepare_island(id: vec3<i32>, family: u32) -> Island {
    let seed = world.seeds.y;
    let kind = select(family, island_kind(id), family == ISLE_MIXED);
    let habit = hash_cell(id, seed ^ 13u);
    let tall = hash_cell(id, seed ^ 97u);
    let tower = id.y == 0 && !all(id == vec3<i32>(0)) && !all(id == vec3<i32>(0, 0, -1));
    let levels = select(0.0, floor(max(0.0, (tall - 0.44) * 7.0)), tower);
    return Island(tide_of(id), kind, habit, 66.0 + 30.0 * habit, levels, turn_of(id, seed ^ 89u));
}

fn archipelago(r: u32, frame: u32, p: vec3<f32>, family: u32) -> Sample {
    let grow = regions[r].frames[frame].size.x / 224.0;
    let c = island_cell(r, frame, p);
    return island_at(c, grow, family, false, prepare_island(c.index, family));
}

fn island_at(c: Cell, grow: f32, family: u32, harbour: bool, island: Island) -> Sample {
    let id = c.index;
    let q = c.local;
    let top = id.y == 0;
    let home = all(id == vec3<i32>(0));
    let gate = all(id == vec3<i32>(0, 0, -1));
    // The undertow passes through both kinds of cell. Even in a
    // harbour, a far ray must not step over the next cell's island.
    let vertical = select(abs(q.y), -q.y, top);
    let extent = max(max(abs(q.x), abs(q.z)), vertical);
    var wave = undertow(q / grow, island.tide, grow);
    if harbour {
        wave.d = min(wave.d, 120.0 * grow - extent);
        return wave;
    }
    // Fold crowns above the keel instead of stretching the banks.
    let pitch = 1.56 * island.radius;
    let tier = clamp(floor(q.y / pitch + 0.5), 0.0, island.levels);
    let y = (q.y - tier * pitch) * select(1.0, -1.0, (u32(tier) & 1u) != 0u);
    var local = vec3<f32>(q.x, y, q.z);
    if home { local.y += 15.0; }
    if gate { local.y -= 45.0; }
    var body = island_body(island.kind, quat_rotate(island.turn, local), island.radius, island.habit);
    if home {
        body.d = max(body.d, -q.z - 55.0);
    }
    if gate {
        // Split the first island along a rising fault. Daylight on the
        // right, a high shoulder on the left, a clear swing underneath.
        let lip = 72.0 + 0.35 * q.x - 0.006 * q.x * q.x;
        let arch = (lip - q.y) * 0.50;
        body.d = max(body.d, min(arch, q.y + 15.0));
        if family != ISLE_MIXED {
            let rib = length(vec2<f32>(length(q.xy - vec2<f32>(0.0, 16.0)) - 57.0, q.z - 40.0)) - 15.0;
            body = course_union(body, Sample(max(rib, q.x - q.y), 0.81, 0.12));
        }
    }
    // A body never reaches a neighbouring prism. Cap the step to its
    // nearest possible neighbour without having to evaluate that fractal.
    body.d = min(max(body.d, extent - 100.0 * grow), 120.0 * grow - extent);
    var best = course_union(body, wave);
    let offset = (vec3<f32>(id) * 224.0 + vec3<f32>(0.0, -36.0, 72.0)) * grow;
    if home {
        best = course_union(best, wishbone(q + offset));
    }
    if family == ISLE_MIXED && top && abs(id.x) <= 1 && id.z <= 1 && id.z >= -2 {
        // Fold two outcrops across the opening, not clipped at a frontier.
        // The lower left comb reaches back to the bank; the hanging spur
        // forks across the sky and can pull a rider over either shoulder.
        let at = q + offset;
        let lower = at - vec3<f32>(-53.0, -7.0, -53.0) * grow;
        let upper = at - vec3<f32>(17.0, 85.0, -128.0) * grow;
        // Every fold preserves the infinity norm before doubling and
        // subtracting one. The final joint therefore can't be nearer
        // than the initial cube plus 1.7 m. Leave ties to the field.
        if max3(abs(lower)) <= best.d + 38.71 {
            best = course_union(best, reef_spur(lower, 37.0, 2u));
        }
        if max3(abs(upper)) <= best.d + 65.71 {
            best = course_union(best, reef_spur(vec3<f32>(upper.xy, -upper.z), 64.0, 3u));
        }
    }
    if top { best.d = max(best.d, q.y - 768.0 * grow); }
    return best;
}
