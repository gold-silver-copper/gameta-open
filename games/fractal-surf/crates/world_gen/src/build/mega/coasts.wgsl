// Each province spans three islands on a side. The undertow crosses
// every frontier. In the middle cell the ordinary stack gives way to
// one continuous structure, reaching well into the eight neighbours.
const COAST_LAGOON: u32 = 0u;
const COAST_SUN: u32 = 1u;
const COAST_GROVE: u32 = 2u;
const COAST_RIME: u32 = 3u;
const COAST_LOOM: u32 = 4u;
const PROVINCE_CELLS: i32 = 3;
const PROVINCE: f32 = f32(PROVINCE_CELLS) * 224.0;
const COAST_ORIGIN: vec3<f32> = vec3<f32>(0.0, 36.0, 0.0);
const BERTH: f32 = 88.0;
const SUN_PORT: vec3<i32> = vec3<i32>(0, 0, -1);
const GROVE_PORT: vec3<i32> = vec3<i32>(1, 0, 0);
const RIME_PORT: vec3<i32> = vec3<i32>(-1, 0, 0);
const LOOM_PORT: vec3<i32> = vec3<i32>(0, 0, 1);

// The same origin-local reconstruction for the scenery and for the
// rider's name and light. No large floating-point world coordinates.
fn province(c: Cell, grow: f32) -> Cell {
    let tile = vec3<i32>(div_floor(c.index.x + 1, PROVINCE_CELLS), 0, div_floor(c.index.z + 1, PROVINCE_CELLS));
    let offset = c.index - tile * PROVINCE_CELLS;
    return Cell(tile, c.local + vec3<f32>(offset) * (224.0 * grow));
}

// A gear on this dial fits inside two cylinders: the wheel out to
// the corner of a tooth and the shaft. Use the larger of radial and
// axial separation as a lower bound; don't even fold its angles when
// another surface is strictly closer. The slack covers the rotation.
fn brass(g: Gear, p: vec3<f32>, phase: f32, limit: f32) -> vec2<f32> {
    let radius = length(p.xz);
    let rim = length(vec2<f32>(g.radius + g.depth, PI * g.radius / g.teeth * 0.42));
    let hub = max(g.radius * 0.16, g.rim);
    let wheel = max(radius - rim, abs(p.y) - g.thick * 1.4);
    let shaft = max(radius - hub * 0.45, abs(p.y) - g.axle);
    if min(wheel, shaft) > limit + 0.01 { return vec2<f32>(INF); }
    return gear_at(g, turn_y(p, phase));
}

// The Clockwork gears stand on edge. Dive through their spokes to
// circle the back of the wheel on the steep inner face of the dial.
fn sunwheel(p: vec3<f32>, roll: f32, limit: f32) -> Sample {
    let q = p + vec3<f32>(0.0, 0.0, 64.0);
    let radius = length(q.xz);
    let drop = max(144.0 - radius, 0.0);
    let turn = smin(1.31 * drop, 63.0 + 1.27 * (radius - 96.0), 14.0);
    let face = (abs(q.y + 11.0 + turn) - 12.0) * 0.60;
    // A slot splits the inner lip into a left and right kicker. Take
    // the high line around them or shoot straight under the teeth.
    let slot = min(29.0 - abs(q.x), 109.0 - radius);
    let edge = max(abs(radius - 113.0) - 58.0, slot);
    let rim = smoothstep(-10.0, 0.0, edge);
    var best = Sample(max(face, edge), 0.28 + 0.53 * rim, 0.21 * rim);
    let phase = 0.24 + 0.32 * roll;
    let centre = vec3<f32>(32.0, 162.0, 0.0);
    let a = brass(Gear(151.0, 18.0, 21.0, 16.0, 28.0, 6.0, 79.0, 6.0), (q - centre).xzy, phase, min(best.d, limit));
    let hub = 1.0 - smoothstep(20.0, 120.0, a.y);
    best = course_union(best, Sample(a.x, 0.56 + 0.41 * hub, 0.33 * hub));
    let side = abs(q.x) - 224.0;
    let b = brass(Gear(73.0, 11.0, 14.0, 13.0, 18.0, 4.0, 51.0, 6.0),
        vec3<f32>(side, q.z - 25.0, q.y - 132.0), -phase, min(best.d, limit));
    return course_union(best, Sample(b.x, 0.32 + 0.45 * smoothstep(32.0, 87.0, b.y), 0.12));
}

// A forest grown from the Branching world's rule. Two roots climb
// around opposite sides of the bole. Their outside banks feed a jump
// into the lower forks; the open centre leaves room for a long swing.
fn hanging_grove(p: vec3<f32>, roll: f32) -> Sample {
    let unit = 184.0 + 32.0 * roll;
    let root = p + vec3<f32>(0.0, 112.0, 68.0);
    let wood = tree(root / unit, 5u, Growth(0.86 + 0.24 * roll, 0.69, 0.21, 0.67, true, false), 9.0 / unit);
    let bud = 1.0 - smoothstep(0.0, 0.14, wood.z);
    let top = max(wood.x * unit * 0.89, 64.0 - p.y);
    var crown = Sample(top, 0.37 + 0.56 * wood.y, 0.27 * bud);
    let forks = vec3<f32>(abs(p.x), p.y, p.z);
    let brace = segment(forks, vec3<f32>(126.0, -44.0, -128.0), vec3<f32>(4.0, 90.0, -68.0));
    crown = course_union(crown, Sample(brace - 18.0, 0.46, 0.1));
    // The sunlit crossing branch bridges the arch, clear of a low swing.
    let twig = segment(p, vec3<f32>(-92.0, -8.0, -116.0), vec3<f32>(58.0, 69.0, -92.0));
    let knot = 1.0 - smoothstep(0.0, 25.0, abs(p.x + 6.0));
    crown = course_union(crown, Sample(twig - 15.0, 0.59 + 0.37 * knot, 0.28 * knot));
    let run = BERTH - p.z;
    let split = min(142.0, max(run - 8.0, 0.0) * 0.61);
    let across = abs(abs(p.x) - split);
    let tilt = max(across - 6.0, 0.0);
    let h = 1.0 - 1.28 * tilt + max(run - 42.0, 0.0) * 0.29;
    let rise = (abs(p.y - h + 12.0) - 12.0) * 0.51;
    let end = max((across - 49.0) * 0.82, abs(run - 144.0) - 172.0);
    let seam = 1.0 - smoothstep(0.0, 15.0, across);
    return course_union(crown, Sample(max(rise, end), 0.28 + 0.62 * seam, 0.23 * seam));
}

// A Frozen Wave barrel, open on one side, rolling past a comb of
// leaning crystals. Carve the inside or climb on top and jump through
// the needles. The radius is constant; the axis bends along the run.
fn rime(p: vec3<f32>, roll: f32) -> Sample {
    let phase = (p.z - BERTH) / 104.0;
    let q = vec2<f32>(p.x - 16.0 - 39.0 * sin(phase), p.y - 26.0);
    let shell = arc(q, 99.0, 0.79, 4.78);
    // Vaults open skylights in the curling lip, but never cut the run.
    let vents = vaults((p - vec3<f32>(0.0, 54.0, 0.0)) / 97.0, 2u, 0.42);
    let cut = min(vents.x * 97.0, p.y + 12.0);
    let wall = max(max((shell.x - 14.0) * 0.8, abs(p.z + 24.0) - 231.0), cut);
    let lip = smoothstep(0.74, 1.0, shell.y);
    var best = Sample(wall, 0.14 + 0.76 * shell.y, 0.32 * lip);
    let tooth = min(2.0, max(-1.0, round_away(-p.z / 116.0)));
    let peak = 331.0 + 92.0 * sin(roll * TAU + tooth * 1.59);
    let base = vec3<f32>(190.0, -108.0, -116.0 * tooth);
    let blade = crystal(p, base, normalize(vec3<f32>(-0.37, 1.0, 0.0)), peak, 40.0);
    let spark = 1.0 - smoothstep(0.0, 96.0, blade.y);
    // The next blade stands at least one pitch minus its circumradius
    // away. Keep the step conservative as the heights change.
    let others = 69.0 - min(58.0, abs(p.z - base.z));
    best = course_union(best, Sample(min(blade.x * 0.8, others), 0.37 + 0.6 * spark, 0.37 * spark));
    // One tilted needle leans through the distant mouth of the wave.
    let tip = crystal(p, vec3<f32>(-87.0, -66.0, -143.0), vec3<f32>(0.6, 0.8, 0.0), 172.0, 24.0);
    best = course_union(best, Sample(tip.x * 0.79, 0.91, 0.34));
    // Don't strand a missed throw on a shelf. The ledge rolls over
    // after the run-up and disappears into the belly of the tube.
    let run = BERTH - p.z;
    let fall = 1.29 * max(run - 8.0, 0.0);
    let ramp = (abs(p.y + 9.0 + fall) - 10.0) * 0.61;
    let edge = max(abs(p.x) - 30.0, abs(run - 24.0) - 41.0);
    let deck = Sample(max(edge, ramp), 0.24 + 0.57 * smoothstep(-10.0, 0.0, edge), 0.09);
    return course_union(best, deck);
}

// Two orders of the Hilbert curve. Roll the whole loom onto a 53 degree
// bank. The run-in splits over the finer thread.
fn violet_loom(p: vec3<f32>, roll: f32) -> Sample {
    let run = BERTH - p.z;
    let ridge = max(abs(p.x - 24.0 * sin(run / 98.0)) - 7.0, 0.0);
    let fall = 1.32 * ridge + 0.21 * max(run - 7.0, 0.0);
    let track = max((abs(p.y + 10.0 + fall) - 11.0) * 0.58, max(abs(p.x) - 51.0, abs(run - 56.0) - 75.0));
    let deck = Sample(track, 0.54 + 0.44 * smoothstep(30.0, 44.0, ridge), 0.12);
    let v = p - vec3<f32>(0.0, 192.0, -119.0);
    let q = vec3<f32>(0.6 * v.x - 0.8 * v.y, 0.8 * v.x + 0.6 * v.y, v.z);
    let bound = cuboid(q, vec3<f32>(208.0));
    if bound > 4.0 { return course_union(deck, Sample(bound, 0.5, 0.0)); }
    let unit = q / 416.0 + vec3<f32>(0.5);
    let rail = hilbert(unit, 1u, 2u, 0.12 + 0.035 * roll, false, 0.02);
    let node = 1.0 - smoothstep(0.7, 1.7, rail.z);
    let along = 0.5 + 0.5 * cos(rail.y * TAU * 9.0);
    let path = Sample(max(bound, rail.x * 416.0), 0.1 + 0.44 * along + 0.46 * node, node * 0.31);
    return course_union(deck, path);
}

// A staged field: fixed by cell, then evaluated at a point in it.
struct AtlasCell {
    island: Island,
    shift: vec3<f32>,
    coast: u32,
    harbour: bool,
    wind: u32,
    roll: f32,
}

fn atlas_prepare(id: vec3<i32>, grow: f32) -> AtlasCell {
    let region = province(Cell(id, vec3<f32>(0.0)), grow);
    let tile = region.index;
    let coast = select(COAST_LAGOON, atlas_colour(tile, 0), id.y == 0 && world.seeds.w != 0u);
    let centre = coast != COAST_LAGOON && all(id == tile * PROVINCE_CELLS);
    // The menu's harbours face north. Out at sea the whole sweep can
    // be reversed or turned across the tide.
    let wind = select(0u, hash_bits(tile, world.seeds.y ^ 93u), abs(tile.x) + abs(tile.z) > 1);
    return AtlasCell(prepare_island(id, ISLE_MIXED), region.local, coast, centre, wind,
        hash_cell(tile, world.seeds.y ^ 0xBEEFu));
}

fn atlas_growth(r: u32) -> f32 {
    return regions[r].frames[ATLAS_ISLANDS].size.x / 224.0;
}

fn atlas_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let c = island_cell(r, ATLAS_ISLANDS, p);
    let grow = atlas_growth(r);
    return atlas_at(c, grow, atlas_prepare(c.index, grow));
}

fn atlas_at(c: Cell, grow: f32, plot: AtlasCell) -> Sample {
    let coast = plot.coast;
    var sea = island_at(c, grow, ISLE_MIXED, plot.harbour, plot.island);
    if world.seeds.w == 0u { return sea; }
    // The coasts share one palette record. The loom threads the
    // lagoon’s violet pearl ramp; the others take the upper stops.
    sea.tone *= 0.56;
    if coast == COAST_LAGOON { return sea; }
    let q = c.local + plot.shift;
    let extent = max(abs(q.x), abs(q.z));
    let roof = select(384.0, 732.0, coast == COAST_GROVE || coast == COAST_LOOM);
    let box = max(extent - 314.0, max(-q.y - 96.0, q.y - roof));
    if box >= sea.d { return sea; }
    var local = q - COAST_ORIGIN;
    if (plot.wind & 1u) != 0u { local = local.zyx; }
    if (plot.wind & 2u) != 0u { local.x = -local.x; }
    if (plot.wind & 4u) != 0u { local.z = -local.z; }
    let roll = plot.roll;
    var port: Sample;
    if coast == COAST_SUN {
        port = sunwheel(local, roll, sea.d);
        port.tone = 0.70 - 0.14 * port.tone;
    } else if coast == COAST_GROVE {
        port = hanging_grove(local, roll);
        port.tone = 0.70 + 0.14 * port.tone;
    } else if coast == COAST_RIME {
        port = rime(local, roll);
        port.tone = 0.86 + 0.14 * port.tone;
    } else {
        port = violet_loom(local, roll);
        port.tone = 0.30 + 0.064 * port.tone;
    }
    // A clear pocket above each level takeoff. The tops stand at y=1,
    // between mesh planes; keep true vertical distance here for stand_at.
    port.d = max(port.d, min(local.y - 1.0, 14.0 - length(local.xz - vec2<f32>(0.0, BERTH))));
    port.d = max(port.d, box);
    return course_union(sea, port);
}
