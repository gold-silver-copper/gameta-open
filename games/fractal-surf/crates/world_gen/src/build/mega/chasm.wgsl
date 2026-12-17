// Villarceau circles. Tilt by asin(r/R), offset by r in the plane of
// the ring. Every point has axial height r sin(t) and radial distance
// R + r cos(t) from the original torus axis. Rotating a circle about
// that axis gives a whole family of linked rides. No angular search.
fn chasm_suns(q: vec3<f32>, radius: f32, small: f32) -> Sample {
    let s = small / radius;
    let c = sqrt(1.0 - s * s);
    var u = vec2<f32>(0.0, -1.0);
    var best = AIR;
    for (var i = 0; i < 3; i++) {
        let x = dot(u, q.xy) - small;
        let y = dot(vec2<f32>(-u.y, u.x), q.xy);
        let along = c * y - s * q.z;
        let out = s * y + c * q.z;
        let around = length(vec2<f32>(x, along)) - radius;
        let d = length(vec2<f32>(around, out)) - 8.5;
        let seam = 1.0 - smoothstep(0.0, 2.0, abs(around));
        best = course_union(best, Sample(d, 0.09 + 0.078 * f32(i) + 0.045 * seam, seam * 0.22));
        u = -0.5 * u + vec2<f32>(-u.y, u.x) * 0.8660254;
    }
    return best;
}

fn chasm_chute(q: vec3<f32>, roll: f32) -> Sample {
    // Bank one wing up to the circles. Let the other fall away so the
    // west gallery is visible and a cast can clear the lip.
    // Bend towards the rising bank so its steep face stays in the
    // opening view even when the other side is open to the west.
    let lateral = q.x - abs(roll) * (q.z - 74.0);
    let x = abs(lateral);
    let rise = max(0.0, x - 9.0) * select(-1.08, 1.36, lateral > 0.0);
    let h = 0.76 * min(q.z - 79.0, 0.0) - 3.0 + rise;
    let sheet = (abs(q.y - h) - 8.0) * 0.5;
    let edge = max(x - 43.0, abs(q.z - 70.0) - 27.0);
    let lip = smoothstep(28.0, 40.0, x);
    return Sample(max(sheet, edge * 0.9), 0.03 + lip * 0.24, 0.14 * lip);
}

// A vault pierced on three axes, pierced again at one third the span.
// Suspend a cut octahedron in its open middle. Its six eyes are large
// enough to ride through; the more slender ribs take a hook.
fn chasm_nave(q: vec3<f32>, radius: f32, cut: f32) -> Sample {
    let arch = vaults(q / 112.0, 2u, radius);
    let eave = (abs(q.y) + 0.56 * (112.0 - max(abs(q.x), abs(q.z))) - 96.0) * 0.86;
    let crown = smoothstep(-15.0, 0.0, eave);
    let ribs = Sample(max(arch.x * 112.0, eave), 0.36 + 0.34 * arch.y + 0.05 * crown, crown * 0.12);
    let p = q - vec3<f32>(0.0, 30.0, 0.0);
    let a = abs(p);
    let face = (a.x + a.y + a.z - 72.0) * 0.57735026;
    let eyes = cut - min(length(p.xy), min(length(p.yz), length(p.xz)));
    let rim = smoothstep(-10.0, -1.0, eyes);
    let rose = Sample(max(face, eyes), 0.56 + 0.09 * rim, 0.06 + 0.44 * rim);
    // A tilted collar under each lantern. Ride a circuit round the
    // throat or take the slot straight through to the caverns.
    let radial = length(q.xz);
    let height = 1.36 * (radial - 55.0) + 0.23 * q.x;
    let neck = (abs(q.y - height) - 13.0) * 0.52;
    let outer = 89.0;
    let edge = max(24.0 - radial, radial - outer);
    let collar = Sample(max(edge, neck), 0.36 + 0.2 * smoothstep(26.0, 90.0, radial), 0.13 * smoothstep(-8.0, 0.0, edge));
    // The arches repeat continuously, but at a seam one collar tilts
    // away and its neighbour towards us. Bound the next lip, too.
    var nave = course_union(course_union(ribs, rose), collar);
    nave.d = min(nave.d, 224.0 - outer - max(a.x, a.z));
    return nave;
}

// Each cosine triple is bounded by three. The roof bias therefore
// guarantees open air above CAVE_TOP (about -345.27 m); use the
// whole clearance on both sides of the join, not a tiny step cap
// which can itself be mistaken for a wall at grazing angles.
const CAVE_SWELL: f32 = 0.082;
const CAVE_BIAS: f32 = 0.64;
const CAVE_MIX: f32 = 0.72;
const CAVE_DEPTH: f32 = 416.0;
const CAVE_TOP: f32 = (3.0 * (1.0 + CAVE_MIX) + CAVE_BIAS) / CAVE_SWELL - CAVE_DEPTH;

// Two Schwarz P nodal fields, at wavelengths in the golden ratio.
// Each cosine triple has gradient <= sqrt(3) * TAU / period. Divide by
// the sum of these bounds: a march can't tunnel through their beats.
fn chasm_caves(r: u32, p: vec3<f32>, y: f32, grow: f32, phase: f32) -> Sample {
    let k = 3.0 * TAU / regions[r].frames[CHASM_STONE].size.x;
    let l = TAU / regions[r].frames[CHASM_WATER].size.x;
    // Tilt the tubes off the vertical. Orthogonal integer rows of
    // length three preserve both the bound and continuity at a wrap.
    let v = cell_in(r, CHASM_STONE, p).local * (k / 3.0);
    let a = cos(vec3<f32>(
        2.0 * v.x - 2.0 * v.y + v.z,
        v.x + 2.0 * v.y + 2.0 * v.z,
        -2.0 * v.x - v.y + 2.0 * v.z,
    ));
    let b = cos(cell_in(r, CHASM_WATER, p).local * l + phase);
    let f = a + b * CAVE_MIX;
    let swell = max(0.0, y + CAVE_DEPTH) * CAVE_SWELL;
    let cave = (f.x + f.y + f.z - CAVE_BIAS + swell) / (1.733 * (k + CAVE_MIX * l) + CAVE_SWELL / grow);
    let stream = 1.0 - smoothstep(0.0, 0.32, abs(b.x + b.z - a.y));
    let nave = (-320.0 - y) * grow;
    let d = min(max(cave, (y - CAVE_TOP) * grow), nave);
    return Sample(d, 0.78 + 0.073 * b.y + 0.14 * stream, 0.045 + 0.48 * stream);
}

// A ruled helicoid threading the space between the staggered layers.
// Its normal turns by at most .017 radians/metre. At any point on the
// sheet r <= 92, so |delta dot| <= |delta xz| + .017 * 92 * |delta y|.
fn chasm_stair(xz: vec2<f32>, y: f32, roll: f32) -> Sample {
    let radius = length(xz);
    let edge = max(radius - 92.0, 18.0 - radius);
    let hand = select(-1.0, 1.0, roll > 0.5);
    let phase = roll * TAU + hand * (y + 151.0) * 0.017;
    let ruled = abs(dot(xz, vec2<f32>(cos(phase), sin(phase))));
    let band = max(edge, (ruled - 12.0) * 0.53);
    let d = min(max(band, abs(y + 177.0) - 122.0), 132.0 - max(abs(xz.x), abs(xz.y)));
    let lip = smoothstep(-10.0, -1.0, edge);
    let shade = smoothstep(-240.0, -90.0, y);
    return Sample(d, mix(0.42, 0.11, shade) + 0.11 * lip, 0.18 * lip);
}

// The single nautilus across the nave. The radial residual wraps once
// per turn. For a target at radius >= 36 the change in polar angle is
// at most pi * planar distance / 36, including across the branch cut.
// Thus the residual stretches by at most 1 + pitch/72. At the pole
// the inner clip dominates; choose any defined angle there.
fn nautilus(p: vec3<f32>, best: Sample) -> Sample {
    let r = length(p.xy);
    let box = max(max(r - 222.0, 36.0 - r), abs(p.z) - 36.0);
    if box >= best.d { return best; }
    let angle = atan2(p.y, select(p.x, 1.0, r < 1.0));
    let pitch = 88.0;
    let strand = abs(fract(r / pitch - angle / TAU + 0.5) - 0.5) * pitch;
    // Open the section towards the lip: land between the luminous
    // rails, cross the spiral between turns or ride the curved trough.
    let tube = length(vec2<f32>(strand, p.z * 0.9));
    let shell = max((abs(tube - 23.0) - 8.0) * 0.44, p.z - 6.0);
    let spine = smoothstep(-14.0, 4.0, p.z);
    return course_union(best, Sample(max(shell, box), 0.82 + 0.12 * spine, 0.08 + 0.56 * spine));
}

// Some of the helicoids wind around a crystal belfry instead of a sun.
fn chasm_spire(q: vec3<f32>, roll: f32) -> Sample {
    let axis = normalize(vec3<f32>(0.15 * (roll - 0.5), 1.0, 0.11));
    let tower = crystal(q, vec3<f32>(0.0, -97.0, 0.0), axis, 215.0 + 204.0 * roll, 47.0);
    let holes = vaults(q / 71.0, 1u, 0.41);
    let seam = 1.0 - smoothstep(0.0, 6.0, abs(holes.x * 71.0));
    return Sample(max(tower.x, holes.x * 71.0), 0.35 + 0.20 * seam, 0.14 * seam);
}

// The chart has one horizontal address per sun, one shifted by half a
// cell for the vaults. Their common refinement is a half-width lattice:
// the sum of the two x (or z) indices uniquely determines both. Below
// the nave there's a single field with no discrete choices at all.
struct Gallery {
    index: vec3<i32>,
    q: vec3<f32>,
    vault: vec3<f32>,
}

fn chasm_growth(r: u32) -> f32 {
    return regions[r].frames[CHASM_GALLERY].size.x / 224.0;
}

fn chasm_gallery(r: u32, p: vec3<f32>, grow: f32) -> Gallery {
    let y = world_y(r, p.y) / grow;
    if y < -336.0 {
        return Gallery(vec3<i32>(0, -2, 0), vec3<f32>(0.0, y, 0.0), vec3<f32>(0.0));
    }
    let room = cell_in(r, CHASM_GALLERY, p);
    let q = vec3<f32>(room.local.x / grow, y, room.local.z / grow);
    if y < -112.0 {
        let vault = cell_in(r, CHASM_GALLERY, p + vec3<f32>(112.0, 0.0, 112.0) * grow);
        return Gallery(vec3<i32>(room.index.x + vault.index.x, -1, room.index.z + vault.index.z), q, vault.local / grow);
    }
    return Gallery(vec3<i32>(room.index.x, 0, room.index.z), q, vec3<f32>(0.0));
}

struct GalleryPlan {
    id: vec3<i32>,
    roll: f32,
    turn: vec4<f32>,
    spire: bool,
    radius: f32,
    cut: f32,
}

fn chasm_prepare(index: vec3<i32>) -> GalleryPlan {
    let seed = world.seeds.y;
    var plan: GalleryPlan;
    if index.y == -1 {
        plan.id = vec3<i32>(div_floor(index.x, 2), 0, div_floor(index.z, 2));
        plan.radius = 0.62 + 0.12 * hash_cell(vec3<i32>(0), seed ^ 71u);
        plan.cut = 12.0 + hash_cell(index - plan.id, seed) * 9.0;
    } else if index.y == 0 {
        plan.id = index;
        plan.spire = (hash_bits(index, seed ^ 29u) & 3u) == 0u;
        if !plan.spire { plan.turn = turn_of(index, seed); }
    }
    plan.roll = hash_cell(plan.id, seed);
    return plan;
}

// The Tetracosm (Hyper Surf, platycosm): the generator is a quarter
// turn followed by a translation. Sweep a pierced gallery under that
// screw instead of copying discrete sculptures. The helical bore and
// the windows both advance by a quarter turn from station to station.
const SCREW_STEP: f32 = 204.0;
const SCREW_AXIS: vec2<f32> = vec2<f32>(-14.0, -96.0);

fn screw(p: vec3<f32>, old: Sample) -> Sample {
    let s = -p.x;
    let offset = 18.0;
    let clear = 53.0;
    let across = p.yz - SCREW_AXIS;
    let end = max(102.0 - s, s - 886.0);
    // Both the gallery and the space carved around it stay inside
    // this box. Most of the sky never has to evaluate a turn.
    let side = max(abs(across.x), abs(across.y)) - (clear + offset);
    if max(end - 16.0, side * 0.94) >= abs(old.d) { return old; }
    let phase = (s - 146.0) * (0.5 * PI / SCREW_STEP);
    let axis = vec2<f32>(cos(phase), sin(phase));
    let uv = across - offset * axis;
    let radius = length(uv);
    let station = abs(fract((s - 108.0) / SCREW_STEP + 0.5) - 0.5) * SCREW_STEP;
    let coordinates = vec2<f32>(dot(uv, axis), dot(uv, vec2<f32>(-axis.y, axis.x)));
    // For angular rate k = pi / (2 pitch), radius changes at most
    // sqrt(1 + (k * offset)^2) per metre. The rotating cut has lever
    // arm at most offset + 44 at a wall point. Bound both slopes.
    let opening = min(10.0 - station, 0.6 * (coordinates.x - 16.0));
    let wall = (abs(radius - 36.5) - 7.5) * 0.94;
    let edge = max(end, opening);
    let rim = smoothstep(-7.0, -1.0, edge);
    // One bright meridian under the windows and three dimmer ones.
    // Follow any line along the bore to see its quarter turn.
    let crest = 1.0 - smoothstep(1.0, 6.0, min(abs(coordinates.x), abs(coordinates.y)));
    let high = smoothstep(12.0, 19.0, coordinates.x);
    let tide = 0.77 + 0.058 * coordinates.y / 36.5 + crest * (0.09 + 0.08 * high);
    // Across-axis paint is extrapolated on air probes, too.
    let enamel = clamp(mix(tide, 0.98, rim), 0.0, 1.0);
    let sheen = 0.035 + 0.22 * crest + 0.44 * rim;
    var base = old;
    base.d = max(base.d, -max((radius - clear) * 0.94, end - 16.0));
    return course_union(base, Sample(max(edge, wall), enamel, sheen));
}

fn chasm_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let grow = chasm_growth(r);
    let room = chasm_gallery(r, p, grow);
    return chasm_at(r, p, grow, room, chasm_prepare(room.index));
}

fn chasm_at(r: u32, p: vec3<f32>, grow: f32, room: Gallery, plan: GalleryPlan) -> Sample {
    let q = room.q;
    let y = q.y;
    let roll = plan.roll;
    if room.index.y == -2 { return chasm_caves(r, p, y, grow, roll * TAU); }
    let id = plan.id;
    let stair = chasm_stair(q.xz, y, roll);
    let centre = vec3<f32>(id) * 224.0 - vec3<f32>(0.0, 0.0, 80.0);
    let shell = q + (centre + vec3<f32>(32.0, 50.0, 481.0));
    if room.index.y == -1 {
        let local = room.vault;
        var nave = chasm_nave(local, plan.radius, plan.cut);
        nave = nautilus(shell, course_union(nave, stair));
        nave.d = min(nave.d, min(124.0 - local.y, y - CAVE_TOP)) * grow;
        return nave;
    }
    let home = all(id == vec3<i32>(0));
    var sky: Sample;
    if home {
        let sun = q + vec3<f32>(0.0, 10.0, 0.0);
        sky = chasm_suns(sun, 55.0 + 8.0 * roll, 26.0 + 6.0 * roll);
        sky = course_union(sky, chasm_chute(sun, 0.44 * (roll - 0.5)));
    } else if id.x == 0 && (id.z == -1 || id.z == -2) {
        sky = AIR;
    } else if plan.spire {
        sky = chasm_spire(q, roll);
    } else {
        let lifted = q - vec3<f32>(0.0, 183.0 * roll - 22.0, 0.0);
        let sun = quat_rotate(plan.turn, lifted);
        sky = chasm_suns(sun, 37.0 + 23.0 * roll, 19.0 + 9.0 * roll);
    }
    // Leave room along each seam. Limit the step by the nearest possible
    // neighbour without evaluating it, even through the space above.
    sky.d = max(sky.d, -100.0 - y);
    sky = course_union(sky, stair);
    let edge = max(abs(q.x), abs(q.z));
    sky.d = max(q.y - 322.0, min(max(sky.d, edge - 100.0), min(124.0 - edge, y + 128.0)));
    sky = nautilus(shell, sky);
    sky = screw(q + centre, sky);
    sky.d *= grow;
    if home {
        let lip = length(q.xz - vec2<f32>(0.0, 83.0)) - 14.0;
        sky = course_union(sky, diving_board(q * grow, lip * grow));
    }
    return sky;
}
