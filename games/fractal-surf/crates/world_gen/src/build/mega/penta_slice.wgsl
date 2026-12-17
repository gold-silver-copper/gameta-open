// Penta Slices' field (`penta_slice.rs`): Hocking's pentagonal sponges --
// a dodecahedron, or a pentagon, with a star-shaped hole cut through it
// and a copy a scale smaller at each of its vertices and edge midpoints
// cut the same way, without end -- on a body-centred lattice; or the 3D
// slice of a 4D sponge, two pentagon sponges crossed.
//
// A sponge's every hole is reached the same way: the point folded by the
// shape's mirrors into one chamber (an isometry, `|z|` kept), the hole
// there measured, and the point taken into the copies at the chamber's
// vertex and edge midpoint, scaled `s` about them. Every hole of a copy
// lies within the copy's circumscribed ball (radius 1 in its own frame),
// so a copy whose ball is farther than the nearest hole found is never
// opened: the least over every hole is exact, and a least of bounds is a
// bound.

// The icosahedral mirrors' chamber: `x >= 0`, `y >= 0` and `dot(z, W) >=
// 0`; its corners the dodecahedron's face centre `F`, vertex `V` and edge
// midpoint (`z`), the dodecahedron's circumradius 1.
const PENTA_SLICE_W: vec3<f32> = vec3<f32>(-0.80901699, -0.5, 0.30901699);
const PENTA_SLICE_F: vec3<f32> = vec3<f32>(0.0, 0.52573111, 0.85065081);
const PENTA_SLICE_V: vec3<f32> = vec3<f32>(0.35682209, 0.0, 0.93417236);
// The dodecahedron's inradius and midradius, and its face's circumradius.
const PENTA_SLICE_IN: f32 = 0.79465447;
const PENTA_SLICE_MID: f32 = 0.93417236;
const PENTA_SLICE_FACE: f32 = 0.607062;
// The face's plane: `B` toward the vertex `V`, `A` across.
const PENTA_SLICE_A: vec3<f32> = vec3<f32>(0.80901699, 0.5, -0.30901699);
const PENTA_SLICE_B: vec3<f32> = vec3<f32>(0.58778525, -0.68819096, 0.4253254);
// The pentagon's: the edge midpoint's direction, at `cos(pi / 5)`.
const PENTA_SLICE_EDGE: vec2<f32> = vec2<f32>(0.80901699, 0.58778525);
// The deepest a sponge is opened, and its stack.
const PENTA_SLICE_DEPTH: u32 = 5u;

// Into the chamber of the icosahedron's 120 symmetries: every axis's
// mirror, then `W` and the two coordinate mirrors in turn (three rounds
// reach the chamber from anywhere; four for rounding).
fn penta_slice_fold3(z0: vec3<f32>) -> vec3<f32> {
    var z = abs(z0);
    for (var i = 0; i < 4; i++) {
        z -= 2.0 * min(dot(z, PENTA_SLICE_W), 0.0) * PENTA_SLICE_W;
        z = vec3<f32>(abs(z.xy), z.z);
    }
    return z;
}

// Into the pentagon's chamber: the sector between its vertex on `+x` and
// the edge midpoint at `pi / 5`, mirrored.
fn penta_slice_fold2(q: vec2<f32>) -> vec2<f32> {
    let sector = TAU / 5.0;
    let a = atan2(q.y, q.x);
    let b = abs(a - round(a / sector) * sector);
    return length(q) * vec2<f32>(cos(b), sin(b));
}

// A pentagram's exact distance, its tips `r` out, one along `+y` (Quilez).
fn penta_slice_star(p0: vec2<f32>, r: f32) -> f32 {
    let v1 = vec2<f32>(0.80901699, -0.58778525);
    let v2 = vec2<f32>(-0.80901699, -0.58778525);
    let v3 = vec2<f32>(0.30901699, -0.95105652);
    var p = vec2<f32>(abs(p0.x), p0.y);
    p -= 2.0 * max(dot(v1, p), 0.0) * v1;
    p -= 2.0 * max(dot(v2, p), 0.0) * v2;
    p = vec2<f32>(abs(p.x), p.y - r);
    let t = clamp(dot(p, v3), 0.0, 0.72654253 * r);
    return length(p - v3 * t) * sign(p.y * v3.x - p.x * v3.y);
}

// The dodecahedron's hole at a folded point: a tunnel of pentagram section
// through each face, its tips toward the face's vertices, `tip` of the
// way out; kept to the dodecahedron and its ball.
fn penta_slice_hole3(f: vec3<f32>, tip: f32) -> f32 {
    let q = vec2<f32>(dot(f, PENTA_SLICE_A), dot(f, PENTA_SLICE_B));
    let star = penta_slice_star(q, tip * PENTA_SLICE_FACE);
    return max(max(star, dot(f, PENTA_SLICE_F) - PENTA_SLICE_IN), length(f) - 1.0);
}

// The pentagon's: a pentagram, its tips toward the vertices.
fn penta_slice_hole2(f: vec2<f32>, tip: f32) -> f32 {
    let star = penta_slice_star(f.yx, tip);
    return max(max(star, dot(f, PENTA_SLICE_EDGE) - PENTA_SLICE_EDGE.x), length(f) - 1.0);
}

// The least of every hole of the dodecahedral sponge `depth` deep, and the
// depth of the nearest (`x`, `y`); and the outermost hole alone (`z`).
fn penta_slice_holes3(z0: vec3<f32>, s: f32, tip: f32, depth: u32) -> vec3<f32> {
    let cv = PENTA_SLICE_V * (1.0 - 1.0 / s);
    let ce = vec3<f32>(0.0, 0.0, PENTA_SLICE_MID * (1.0 - 1.0 / s));
    var stack: array<vec4<f32>, 8>;
    var levels: array<u32, 8>;
    stack[0] = vec4<f32>(z0, 1.0);
    levels[0] = 0u;
    var n = 1u;
    var best = INF;
    var level = 0u;
    var outer = INF;
    // Every node is visited once: at most `2^depth - 1`.
    for (var visits = 0u; visits < 64u && n > 0u; visits++) {
        n -= 1u;
        let z = stack[n].xyz;
        let k = stack[n].w;
        let l = levels[n];
        // Nothing in the copy is nearer than its ball.
        if (length(z) - 1.0) / k >= best {
            continue;
        }
        let f = penta_slice_fold3(z);
        let h = penta_slice_hole3(f, tip) / k;
        if l == 0u {
            outer = h;
        }
        if h < best {
            best = h;
            level = l;
        }
        if l + 1u < depth && n + 2u <= 8u {
            stack[n] = vec4<f32>((f - ce) * s, k * s);
            levels[n] = l + 1u;
            stack[n + 1u] = vec4<f32>((f - cv) * s, k * s);
            levels[n + 1u] = l + 1u;
            n += 2u;
        }
    }
    return vec3<f32>(best, f32(level), outer);
}

// The same for the pentagon sponge.
fn penta_slice_holes2(q0: vec2<f32>, s: f32, tip: f32, depth: u32) -> vec2<f32> {
    let cv = vec2<f32>(1.0 - 1.0 / s, 0.0);
    let ce = PENTA_SLICE_EDGE * (PENTA_SLICE_EDGE.x * (1.0 - 1.0 / s));
    var stack: array<vec3<f32>, 8>;
    var levels: array<u32, 8>;
    stack[0] = vec3<f32>(q0, 1.0);
    levels[0] = 0u;
    var n = 1u;
    var best = INF;
    var level = 0u;
    for (var visits = 0u; visits < 64u && n > 0u; visits++) {
        n -= 1u;
        let q = stack[n].xy;
        let k = stack[n].z;
        let l = levels[n];
        if (length(q) - 1.0) / k >= best {
            continue;
        }
        let f = penta_slice_fold2(q);
        let h = penta_slice_hole2(f, tip) / k;
        if h < best {
            best = h;
            level = l;
        }
        if l + 1u < depth && n + 2u <= 8u {
            stack[n] = vec3<f32>((f - ce) * s, k * s);
            levels[n] = l + 1u;
            stack[n + 1u] = vec3<f32>((f - cv) * s, k * s);
            levels[n + 1u] = l + 1u;
            n += 2u;
        }
    }
    return vec2<f32>(best, f32(level));
}

// The pentagon sponge: (bound, depth of its nearest hole).
fn penta_slice_pentagon(q: vec2<f32>, s: f32, tip: f32, depth: u32) -> vec2<f32> {
    let f = penta_slice_fold2(q);
    let holes = penta_slice_holes2(q, s, tip, depth);
    let solid = dot(f, PENTA_SLICE_EDGE) - PENTA_SLICE_EDGE.x;
    return vec2<f32>(max(solid, -holes.x), select(0.0, holes.y + 1.0, -holes.x > solid));
}

fn penta_slice_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let radius = penta_slice_radius(r);
    let grow = penta_slice_grow(r);
    let s = penta_slice_scale(r);
    let tip = penta_slice_tip(r);
    let salt = penta_slice_salt(r);
    let four = penta_slice_four(r);
    let period = regions[r].frames[PENTA_SLICE_GRID].size.x;
    // Each hole a few cells across at least: the outermost is `tip` of a
    // face's (or the pentagon's) breadth, each copy `s` times smaller.
    let reach = select(PENTA_SLICE_FACE, 1.0, four) * tip;
    let depth = folds_for(radius * reach, cell * 4.0, s, grow, 1u, PENTA_SLICE_DEPTH);
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, PENTA_SLICE_GRID, grid, p, period, salt, true, radius);
        var d: f32;
        var tone: f32;
        var glow = 0.0;
        if four {
            // A slice of the 4D sponge whose every point is a pair of
            // points of two pentagon sponges, solid where both are: the
            // slice keeps the bound (`slice4`). Its points reach `sqrt 2`
            // out, and a little more off its centre.
            let unit = radius / 1.5;
            let x = slice4(
                h.local / unit,
                penta_slice_basis(r, 0u),
                penta_slice_basis(r, 1u),
                penta_slice_basis(r, 2u),
                penta_slice_at(r),
            );
            let a = penta_slice_pentagon(x.xy, s, tip, depth);
            let b = penta_slice_pentagon(x.zw, s, tip, depth);
            let m = select(a, b, b.x > a.x);
            d = m.x * unit;
            tone = 0.2 + 0.75 * m.y / f32(depth);
        } else {
            let q = h.local / radius;
            let holes = penta_slice_holes3(q, s, tip, depth);
            let solid = dot(penta_slice_fold3(q), PENTA_SLICE_F) - PENTA_SLICE_IN;
            d = max(solid, -holes.x) * radius;
            tone = 0.2 + 0.75 * select(0.0, (holes.y + 1.0) / f32(depth), -holes.x > solid);
            if penta_slice_glows(r) {
                // The great star windows' rims, where the outer hole meets
                // the faces.
                let rim = max(abs(solid), abs(holes.z)) * radius;
                glow = clamp(1.0 - rim / (cell * 2.0 + radius * 0.01), 0.0, 1.0) * 0.85;
            }
        }
        let dist = max(d, length(h.local) - radius);
        nearest = head_join(nearest, Sample(dist, clamp(tone, 0.0, 1.0), glow), h);
    }
    return nearest;
}
