// Einstein Terraces' field (`einstein.rs`): the hat tiling (Smith, Myers,
// Kaplan & Goodman-Strauss 2023) raised in terraces, a height per tile, in
// square courtyards on decks stacked through space.
//
// The tiling is the hat's metatile substitution as Kaplan's `hatviz` builds
// it -- H, T, P and F metatiles, each level's made of the last's by rigid
// motions -- five levels deep, its tables below (`scripts/einstein_tables.py`,
// a port of `hatviz`; checked: no overlaps, no holes). A point is
// found in its hat by a search down the levels. A metatile's outline is
// not the union of its hats -- they reach past it by `EINSTEIN_REACH` --
// so every child whose outline is within that reach of the point is
// searched, not just the one holding it: the hat found is the hat that
// holds the point, exactly (checked against every hat of the root at
// random points: about 40 outlines tested a point, at most about 110).
//
// The bound: within its hat a point is `e` from the hat's edges; its own
// tile is a prism (inset by the gap) it knows exactly, and every other
// tile is at least `e + gap` away across the plane, and no higher than
// the highest terrace.

// Whether `q` is inside the polygon of the `n` points from `base` of
// `points`, and its distance from the edges.
fn einstein_polygon(points: ptr<function, array<vec2<f32>, 133>>, base: u32, n: u32, q: vec2<f32>) -> vec2<f32> {
    var inside = false;
    var d = INF;
    for (var i = 0u; i < n; i++) {
        let a = (*points)[base + i];
        let b = (*points)[base + select(i + 1u, 0u, i + 1u == n)];
        let ab = b - a;
        let t = clamp(dot(q - a, ab) / dot(ab, ab), 0.0, 1.0);
        d = min(d, length(q - a - ab * t));
        if (a.y > q.y) != (b.y > q.y) {
            if q.x < a.x + (q.y - a.y) * ab.x / ab.y {
                inside = !inside;
            }
        }
    }
    return vec2<f32>(select(0.0, 1.0, inside), d);
}

// How many points each type's outline has: H, T, P, F.
fn einstein_corners(t: u32) -> u32 {
    switch t {
        case 0u: { return 6u; }
        case 1u: { return 3u; }
        case 2u: { return 4u; }
        default: { return 5u; }
    }
}

// The hat holding `p` (root units): (its edges' distance, units; its
// terrace's hash; 1 if a reflected hat; 1 if found).
fn einstein_locate(p: vec2<f32>, fine: bool) -> vec4<f32> {
    // The tables, copied once a call into memory the search can index
    // (indexing a constant array at a run-time index copies all of it at
    // every access).
    var points = EINSTEIN_POINTS;
    var children = EINSTEIN_CHILDREN;
    var ranges = EINSTEIN_RANGES;
    var reach = EINSTEIN_REACH;
    var hats = EINSTEIN_HATS;
    var hat_ranges = EINSTEIN_HAT_RANGES;
    var qs: array<vec2<f32>, 6>;
    var types: array<u32, 6>;
    var next: array<u32, 6>;
    var paths: array<u32, 6>;
    qs[0] = p;
    types[0] = 0u;
    next[0] = 0u;
    paths[0] = 1u;
    var depth = 0;
    for (var guard = 0; guard < 200 && depth >= 0; guard++) {
        let level = EINSTEIN_LEVELS - u32(depth);
        let q = qs[depth];
        let t = types[depth];
        if level == 0u {
            let range = hat_ranges[t];
            for (var j = range.x; j < range.x + range.y; j++) {
                let r0 = hats[2u * j];
                let r1 = hats[2u * j + 1u];
                let h = vec2<f32>(dot(r0.xy, q) + r0.z, dot(r1.xy, q) + r1.z);
                let s = einstein_polygon(&points, EINSTEIN_HAT_AT, 13u, h);
                if s.x > 0.5 {
                    // A terrace for the level-2 supertile, a step within it
                    // for the hat.
                    let group = hash_bits(vec3<i32>(i32(paths[EINSTEIN_LEVELS - 2u]), 7, 0), 0x51A7u);
                    let own = hash_bits(vec3<i32>(i32(paths[depth]), i32(j), 0), 0x7A11u);
                    // Hats finer than the cell resolves take their
                    // terrace's middle step.
                    let tier = (group % 4u) * 3u + select(1u, own % 3u, fine);
                    return vec4<f32>(s.y * 0.5, f32(tier), r0.w, 1.0);
                }
            }
            depth -= 1;
            continue;
        }
        let range = ranges[(level - 1u) * 4u + t];
        let i = next[depth];
        if i >= range.y {
            depth -= 1;
            continue;
        }
        next[depth] = i + 1u;
        let c = children[range.x + i];
        // Into the child's frame: back by its turn about its placement.
        let turn = c.z * PI / 3.0;
        let v = q - c.xy;
        let qc = vec2<f32>(cos(turn) * v.x + sin(turn) * v.y, cos(turn) * v.y - sin(turn) * v.x);
        let ct = u32(c.w);
        let s = einstein_polygon(&points, ((level - 1u) * 4u + ct) * 6u, einstein_corners(ct), qc);
        if s.x > 0.5 || s.y <= reach[(level - 1u) * 4u + ct] {
            depth += 1;
            qs[depth] = qc;
            types[depth] = ct;
            next[depth] = 0u;
            paths[depth] = paths[depth - 1] * 16u + i + 1u;
        }
    }
    return vec4<f32>(0.0, 0.0, 0.0, 0.0);
}

fn einstein_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = einstein_unit(r);
    let c = cell_in(r, EINSTEIN_CELLS, p);
    let size = regions[r].frames[EINSTEIN_CELLS].size.xyz;
    let y = c.local.y + size.y * 0.5;
    // Each courtyard the patch turned or mirrored its own way: one of the
    // square's eight symmetries.
    let sym = hash_bits(c.index, einstein_salt(r)) & 7u;
    var v = c.local.xz;
    if (sym & 1u) != 0u {
        v = v.yx;
    }
    v = select(v, -v, vec2<bool>((sym & 2u) != 0u, (sym & 4u) != 0u));
    let top = einstein_floor(r) + einstein_step(r) * 12.0;
    // A hat is about three units across: where the cell is coarser, the
    // gaps close and each terrace stands as one.
    let fine = cell < unit * 3.0;
    let gap = select(0.0, einstein_gap(r), fine);
    // The deck under it all, and the next deck's underside over it.
    var d = min(max(y - einstein_floor(r), -y), size.y - y);
    // The next courtyards' tiles, past this one's edge and the trench.
    let edge = size.x * 0.5 - max(abs(v.x), abs(v.y)) + einstein_trench(r);
    d = min(d, max(edge, y - top));
    let square = (max(abs(v.x), abs(v.y)) / unit - einstein_half(r)) * unit;
    var tone = 0.15;
    var glow = 0.0;
    if square >= 0.0 {
        d = min(d, max(square, y - top));
    } else {
        let hat = einstein_locate(v / unit, fine);
        if hat.w > 0.5 {
            let e = hat.x * unit;
            let height = einstein_floor(r) + einstein_step(r) * (1.0 + hat.y);
            // Its own tile, inset by the gap and cut to the square.
            let s = max(gap - e, square);
            let vv = max(y - height, -y);
            let own = length(max(vec2<f32>(s, vv), vec2<f32>(0.0))) + min(max(s, vv), 0.0);
            // Every other tile, across its edge and the gap.
            let others = max(e + gap, y - top);
            let near = min(own, others);
            if near < d {
                d = near;
                tone = select(0.2 + 0.045 * hat.y, 0.95, hat.z > 0.5);
                if einstein_glows(r) {
                    glow = (1.0 - smoothstep(0.0, cell * 2.0, e - gap)) * 0.8;
                }
            }
        } else {
            d = min(d, max(0.0, y - top));
        }
    }
    return Sample(d, tone, glow);
}

// Generated by `scripts/einstein_tables.py` (a port of Kaplan's hatviz).
const EINSTEIN_LEVELS: u32 = 5u;
// Each metatile's children at levels 1-5: (x, y) of its placement, its turn in sixths, its type (H T P F).
const EINSTEIN_CHILDREN: array<vec4<f32>, 110> = array<vec4<f32>, 110>(
    vec4<f32>(-4.5000000, -2.5980762, 0.0, 0.0),
    vec4<f32>(0.0000000, -3.4641016, 0.0, 0.0),
    vec4<f32>(-0.0000000, 5.1961524, 4.0, 0.0),
    vec4<f32>(1.5000000, 0.8660254, 3.0, 1.0),
    vec4<f32>(-2.0000000, 5.1961524, 4.0, 2.0),
    vec4<f32>(-5.0000000, 1.7320508, 4.0, 3.0),
    vec4<f32>(-3.5000000, -4.3301270, 0.0, 2.0),
    vec4<f32>(1.0000000, -5.1961524, 0.0, 3.0),
    vec4<f32>(2.5000000, 0.8660254, 5.0, 2.0),
    vec4<f32>(4.0000000, 3.4641016, 2.0, 3.0),
    vec4<f32>(-2.5000000, 0.8660254, 5.0, 0.0),
    vec4<f32>(-6.0000000, 0.0000000, 5.0, 3.0),
    vec4<f32>(-2.0000000, -1.7320508, 1.0, 0.0),
    vec4<f32>(0.0000000, -1.7320508, 1.0, 2.0),
    vec4<f32>(5.0000000, -1.7320508, 2.0, 0.0),
    vec4<f32>(6.0000000, 0.0000000, 2.0, 3.0),
    vec4<f32>(-6.9438356, -0.0260994, 5.0, 3.0),
    vec4<f32>(-2.9438356, -1.7581502, 1.0, 0.0),
    vec4<f32>(-0.9438356, -1.7581502, 1.0, 2.0),
    vec4<f32>(4.0561644, -1.7581502, 2.0, 0.0),
    vec4<f32>(0.5561644, -4.3562264, 0.0, 3.0),
    vec4<f32>(5.0561644, -0.0260994, 2.0, 3.0),
    vec4<f32>(-6.0000000, -1.7320508, 0.0, 0.0),
    vec4<f32>(4.5000000, -4.3301270, 0.0, 0.0),
    vec4<f32>(1.5000000, 6.0621778, 4.0, 0.0),
    vec4<f32>(0.0000000, -0.0000000, 0.0, 1.0),
    vec4<f32>(-5.0000000, 8.6602540, 4.0, 2.0),
    vec4<f32>(-12.9493151, 0.0355901, 4.0, 3.0),
    vec4<f32>(-5.0000000, -8.6602540, 0.0, 2.0),
    vec4<f32>(6.4438356, -11.2322309, 0.0, 3.0),
    vec4<f32>(10.0000000, -0.0000000, 5.0, 2.0),
    vec4<f32>(6.5054795, 11.1966408, 2.0, 3.0),
    vec4<f32>(0.0000000, 0.0000000, 5.0, 0.0),
    vec4<f32>(-11.5054795, -2.5363867, 5.0, 3.0),
    vec4<f32>(-6.5000000, 2.5980762, 1.0, 0.0),
    vec4<f32>(-0.0000000, 0.0000000, 1.0, 2.0),
    vec4<f32>(6.5000000, -2.5980762, 2.0, 0.0),
    vec4<f32>(11.5054795, 2.5363867, 2.0, 3.0),
    vec4<f32>(-14.1528479, -2.6001991, 5.0, 3.0),
    vec4<f32>(-9.1473684, 2.5342638, 1.0, 0.0),
    vec4<f32>(-2.6473684, -0.0638124, 1.0, 2.0),
    vec4<f32>(3.8526316, -2.6618886, 2.0, 0.0),
    vec4<f32>(5.7964672, -9.5639924, 0.0, 3.0),
    vec4<f32>(8.8581110, 2.4725743, 2.0, 3.0),
    vec4<f32>(-15.5000000, -4.3301270, 0.0, 0.0),
    vec4<f32>(11.5000000, -11.2583302, 0.0, 0.0),
    vec4<f32>(4.0000000, 15.5884573, 4.0, 0.0),
    vec4<f32>(0.0000000, 0.0000000, 0.0, 1.0),
    vec4<f32>(-13.0000000, 22.5166605, 4.0, 2.0),
    vec4<f32>(-33.7684211, 0.2734817, 4.0, 3.0),
    vec4<f32>(-13.0000000, -22.5166605, 0.0, 2.0),
    vec4<f32>(16.6473684, -29.3810513, 0.0, 3.0),
    vec4<f32>(26.0000000, -0.0000000, 5.0, 2.0),
    vec4<f32>(17.1210526, 29.1075696, 2.0, 3.0),
    vec4<f32>(-0.0000000, 0.0000000, 5.0, 0.0),
    vec4<f32>(-30.1210526, -6.5909091, 5.0, 3.0),
    vec4<f32>(-17.0000000, 6.9282032, 1.0, 0.0),
    vec4<f32>(0.0000000, 0.0000000, 1.0, 2.0),
    vec4<f32>(17.0000000, -6.9282032, 2.0, 0.0),
    vec4<f32>(30.1210526, 6.5909091, 2.0, 3.0),
    vec4<f32>(-37.1200325, -6.7554270, 5.0, 3.0),
    vec4<f32>(-23.9989799, 6.7636854, 1.0, 0.0),
    vec4<f32>(-6.9989799, -0.1645178, 1.0, 2.0),
    vec4<f32>(10.0010201, -7.0927211, 2.0, 0.0),
    vec4<f32>(15.1483885, -25.2154421, 0.0, 3.0),
    vec4<f32>(23.1220728, 6.4263913, 2.0, 3.0),
    vec4<f32>(-40.5000000, -11.2583302, 0.0, 0.0),
    vec4<f32>(30.0000000, -29.4448637, 0.0, 0.0),
    vec4<f32>(10.5000000, 40.7031940, 4.0, 0.0),
    vec4<f32>(-0.0000000, -0.0000000, 0.0, 1.0),
    vec4<f32>(-34.0000000, 58.8897275, 4.0, 2.0),
    vec4<f32>(-88.3570133, 0.7846499, 4.0, 3.0),
    vec4<f32>(-34.0000000, -58.8897275, 0.0, 2.0),
    vec4<f32>(43.4989799, -76.9117431, 0.0, 3.0),
    vec4<f32>(68.0000000, -0.0000000, 5.0, 2.0),
    vec4<f32>(44.8580334, 76.1270932, 2.0, 3.0),
    vec4<f32>(0.0000000, 0.0000000, 5.0, 0.0),
    vec4<f32>(-78.8580334, -17.2373657, 5.0, 3.0),
    vec4<f32>(-44.5000000, 18.1865335, 1.0, 0.0),
    vec4<f32>(-0.0000000, -0.0000000, 1.0, 2.0),
    vec4<f32>(44.5000000, -18.1865335, 2.0, 0.0),
    vec4<f32>(78.8580334, 17.2373657, 2.0, 3.0),
    vec4<f32>(-97.2076430, -17.6670612, 5.0, 3.0),
    vec4<f32>(-62.8496095, 17.7568380, 1.0, 0.0),
    vec4<f32>(-18.3496095, -0.4296955, 1.0, 2.0),
    vec4<f32>(26.1503905, -18.6162289, 2.0, 0.0),
    vec4<f32>(39.6493704, -66.0831083, 0.0, 3.0),
    vec4<f32>(60.5084239, 16.8076702, 2.0, 3.0),
    vec4<f32>(-106.0000000, -29.4448637, 0.0, 0.0),
    vec4<f32>(78.5000000, -77.0762609, 0.0, 0.0),
    vec4<f32>(27.5000000, 106.5211247, 4.0, 0.0),
    vec4<f32>(0.0000000, 0.0000000, 0.0, 1.0),
    vec4<f32>(-89.0000000, 154.1525219, 4.0, 2.0),
    vec4<f32>(-231.3026776, 2.0804578, 4.0, 3.0),
    vec4<f32>(-89.0000000, -154.1525219, 0.0, 2.0),
    vec4<f32>(113.8496095, -201.3542236, 0.0, 3.0),
    vec4<f32>(178.0000000, -0.0000000, 5.0, 2.0),
    vec4<f32>(117.4530681, 199.2737659, 2.0, 3.0),
    vec4<f32>(-0.0000000, 0.0000000, 5.0, 0.0),
    vec4<f32>(-206.4530681, -45.1212440, 5.0, 3.0),
    vec4<f32>(-116.5000000, 47.6313972, 1.0, 0.0),
    vec4<f32>(0.0000000, 0.0000000, 1.0, 2.0),
    vec4<f32>(116.5000000, -47.6313972, 2.0, 0.0),
    vec4<f32>(206.4530681, 45.1212440, 2.0, 3.0),
    vec4<f32>(-254.5029189, -46.2458100, 5.0, 3.0),
    vec4<f32>(-164.5498508, 46.5068312, 1.0, 0.0),
    vec4<f32>(-48.0498508, -1.1245660, 1.0, 2.0),
    vec4<f32>(68.4501492, -48.7559632, 2.0, 0.0),
    vec4<f32>(103.7997587, -173.0339259, 0.0, 3.0),
    vec4<f32>(158.4032173, 43.9966780, 2.0, 3.0),
);
// Where each (level, type)'s children start, and how many (levels 1-5, types H T P F).
const EINSTEIN_RANGES: array<vec2<u32>, 20> = array<vec2<u32>, 20>(
    vec2<u32>(0u, 10u),
    vec2<u32>(10u, 1u),
    vec2<u32>(11u, 5u),
    vec2<u32>(16u, 6u),
    vec2<u32>(22u, 10u),
    vec2<u32>(32u, 1u),
    vec2<u32>(33u, 5u),
    vec2<u32>(38u, 6u),
    vec2<u32>(44u, 10u),
    vec2<u32>(54u, 1u),
    vec2<u32>(55u, 5u),
    vec2<u32>(60u, 6u),
    vec2<u32>(66u, 10u),
    vec2<u32>(76u, 1u),
    vec2<u32>(77u, 5u),
    vec2<u32>(82u, 6u),
    vec2<u32>(88u, 10u),
    vec2<u32>(98u, 1u),
    vec2<u32>(99u, 5u),
    vec2<u32>(104u, 6u),
);
// The outlines of levels 0-4, six points a type (the last repeated), then the hat.
const EINSTEIN_HAT_AT: u32 = 120u;
const EINSTEIN_POINTS: array<vec2<f32>, 133> = array<vec2<f32>, 133>(
    vec2<f32>(0.0000000, 0.0000000),
    vec2<f32>(4.0000000, 0.0000000),
    vec2<f32>(4.5000000, 0.8660254),
    vec2<f32>(2.5000000, 4.3301270),
    vec2<f32>(1.5000000, 4.3301270),
    vec2<f32>(-0.5000000, 0.8660254),
    vec2<f32>(0.0000000, 0.0000000),
    vec2<f32>(3.0000000, 0.0000000),
    vec2<f32>(1.5000000, 2.5980762),
    vec2<f32>(1.5000000, 2.5980762),
    vec2<f32>(1.5000000, 2.5980762),
    vec2<f32>(1.5000000, 2.5980762),
    vec2<f32>(0.0000000, 0.0000000),
    vec2<f32>(4.0000000, 0.0000000),
    vec2<f32>(3.0000000, 1.7320508),
    vec2<f32>(-1.0000000, 1.7320508),
    vec2<f32>(-1.0000000, 1.7320508),
    vec2<f32>(-1.0000000, 1.7320508),
    vec2<f32>(0.0000000, 0.0000000),
    vec2<f32>(3.0000000, 0.0000000),
    vec2<f32>(3.5000000, 0.8660254),
    vec2<f32>(3.0000000, 1.7320508),
    vec2<f32>(-1.0000000, 1.7320508),
    vec2<f32>(-1.0000000, 1.7320508),
    vec2<f32>(-5.2808219, -3.3336046),
    vec2<f32>(4.5000000, -4.3301270),
    vec2<f32>(5.5273973, -2.9065236),
    vec2<f32>(1.5000000, 6.0621778),
    vec2<f32>(-0.2465753, 6.2401283),
    vec2<f32>(-6.0000000, -1.7320508),
    vec2<f32>(4.2534247, 1.9100012),
    vec2<f32>(-3.7808219, 2.7285732),
    vec2<f32>(-0.4726027, -4.6385744),
    vec2<f32>(-0.4726027, -4.6385744),
    vec2<f32>(-0.4726027, -4.6385744),
    vec2<f32>(-0.4726027, -4.6385744),
    vec2<f32>(-3.5000000, -2.5980762),
    vec2<f32>(6.2808219, -3.5945986),
    vec2<f32>(3.5000000, 2.5980762),
    vec2<f32>(-6.2808219, 3.5945986),
    vec2<f32>(-6.2808219, 3.5945986),
    vec2<f32>(-6.2808219, 3.5945986),
    vec2<f32>(-4.4438356, -2.6241756),
    vec2<f32>(4.0561644, -3.4902010),
    vec2<f32>(5.0561644, -0.0260994),
    vec2<f32>(2.5561644, 2.5719768),
    vec2<f32>(-7.2246575, 3.5684992),
    vec2<f32>(-7.2246575, 3.5684992),
    vec2<f32>(-13.7631579, -8.3411920),
    vec2<f32>(11.5000000, -11.2583302),
    vec2<f32>(14.1052632, -7.7486483),
    vec2<f32>(4.0000000, 15.5884573),
    vec2<f32>(-0.3421053, 16.0898404),
    vec2<f32>(-15.5000000, -4.3301270),
    vec2<f32>(11.1578947, 4.8315101),
    vec2<f32>(-9.7631579, 7.2472652),
    vec2<f32>(-1.3947368, -12.0787754),
    vec2<f32>(-1.3947368, -12.0787754),
    vec2<f32>(-1.3947368, -12.0787754),
    vec2<f32>(-1.3947368, -12.0787754),
    vec2<f32>(-9.0000000, -6.9282032),
    vec2<f32>(16.2631579, -9.8453414),
    vec2<f32>(9.0000000, 6.9282032),
    vec2<f32>(-16.2631579, 9.8453414),
    vec2<f32>(-16.2631579, 9.8453414),
    vec2<f32>(-16.2631579, 9.8453414),
    vec2<f32>(-11.6473684, -6.9920156),
    vec2<f32>(10.8526316, -9.5900918),
    vec2<f32>(13.3526316, -0.0638124),
    vec2<f32>(6.3526316, 6.8643908),
    vec2<f32>(-18.9105263, 9.7815290),
    vec2<f32>(-18.9105263, 9.7815290),
    vec2<f32>(-36.0051006, -21.6940713),
    vec2<f32>(30.0000000, -29.4448637),
    vec2<f32>(36.7901672, -20.3342961),
    vec2<f32>(10.5000000, 40.7031940),
    vec2<f32>(-0.7850666, 42.0283674),
    vec2<f32>(-40.5000000, -11.2583302),
    vec2<f32>(29.2149334, 12.5835037),
    vec2<f32>(-25.5051006, 19.0091226),
    vec2<f32>(-3.7098328, -31.5926264),
    vec2<f32>(-3.7098328, -31.5926264),
    vec2<f32>(-3.7098328, -31.5926264),
    vec2<f32>(-3.7098328, -31.5926264),
    vec2<f32>(-23.5000000, -18.1865335),
    vec2<f32>(42.5051006, -25.9373259),
    vec2<f32>(23.5000000, 18.1865335),
    vec2<f32>(-42.5051006, 25.9373259),
    vec2<f32>(-42.5051006, 25.9373259),
    vec2<f32>(-42.5051006, 25.9373259),
    vec2<f32>(-30.4989799, -18.3510513),
    vec2<f32>(28.5010201, -25.2792545),
    vec2<f32>(35.0010201, -0.1645178),
    vec2<f32>(16.5010201, 18.0220156),
    vec2<f32>(-49.5040805, 25.7728080),
    vec2<f32>(-49.5040805, 25.7728080),
    vec2<f32>(-94.2519524, -56.7412502),
    vec2<f32>(78.5000000, -77.0762609),
    vec2<f32>(96.2653403, -53.2539601),
    vec2<f32>(27.5000000, 106.5211247),
    vec2<f32>(-2.0133879, 109.9952102),
    vec2<f32>(-106.0000000, -29.4448637),
    vec2<f32>(76.4866121, 32.9189493),
    vec2<f32>(-66.7519524, 49.7798745),
    vec2<f32>(-9.7346597, -82.6988238),
    vec2<f32>(-9.7346597, -82.6988238),
    vec2<f32>(-9.7346597, -82.6988238),
    vec2<f32>(-9.7346597, -82.6988238),
    vec2<f32>(-61.5000000, -47.6313972),
    vec2<f32>(111.2519524, -67.9664080),
    vec2<f32>(61.5000000, 47.6313972),
    vec2<f32>(-111.2519524, 67.9664080),
    vec2<f32>(-111.2519524, 67.9664080),
    vec2<f32>(-111.2519524, 67.9664080),
    vec2<f32>(-79.8496095, -48.0610927),
    vec2<f32>(74.6503905, -66.2476261),
    vec2<f32>(91.6503905, -0.4296955),
    vec2<f32>(43.1503905, 47.2017017),
    vec2<f32>(-129.6015619, 67.5367125),
    vec2<f32>(-129.6015619, 67.5367125),
    vec2<f32>(0.0000000, 0.0000000),
    vec2<f32>(-1.5000000, -0.8660254),
    vec2<f32>(-1.0000000, -1.7320508),
    vec2<f32>(1.0000000, -1.7320508),
    vec2<f32>(1.5000000, -0.8660254),
    vec2<f32>(3.0000000, -1.7320508),
    vec2<f32>(4.5000000, -0.8660254),
    vec2<f32>(4.0000000, 0.0000000),
    vec2<f32>(3.0000000, 0.0000000),
    vec2<f32>(3.0000000, 1.7320508),
    vec2<f32>(1.5000000, 2.5980762),
    vec2<f32>(1.0000000, 1.7320508),
    vec2<f32>(0.0000000, 1.7320508),
);
// How far past its outline a metatile's hats reach, levels 0-4.
const EINSTEIN_REACH: array<f32, 20> = array<f32, 20>(
    0.4830127, 0.4830127, 0.4830127, 0.4830127, 1.6210894, 0.0500000, 1.6210894, 1.6210894, 5.2118540, 0.0500000, 5.2118540, 5.2118540, 14.9708186, 0.0500000, 14.9708186, 14.9708186, 40.6745047, 0.0500000, 40.6745047, 40.6745047,
);
// The hats of each level-0 metatile, as the map taking the metatile's frame to the hat's: rows (a, b, c), (d, e, f); w 1 for a reflected hat.
const EINSTEIN_HATS: array<vec4<f32>, 18> = array<vec4<f32>, 18>(
    vec4<f32>(-1.0000000, -1.7320508, 4.0000000, 0.0), vec4<f32>(1.7320508, -1.0000000, -0.0000000, 0.0),
    vec4<f32>(-1.0000000, -1.7320508, 7.0000000, 0.0), vec4<f32>(1.7320508, -1.0000000, -5.1961524, 0.0),
    vec4<f32>(-1.0000000, 1.7320508, -2.0000000, 0.0), vec4<f32>(-1.7320508, -1.0000000, 6.9282032, 0.0),
    vec4<f32>(-1.0000000, 1.7320508, 1.0000000, 1.0), vec4<f32>(1.7320508, 1.0000000, -5.1961524, 0.0),
    vec4<f32>(2.0000000, 0.0000000, -1.0000000, 0.0), vec4<f32>(0.0000000, 2.0000000, -1.7320508, 0.0),
    vec4<f32>(2.0000000, 0.0000000, -3.0000000, 0.0), vec4<f32>(0.0000000, 2.0000000, -1.7320508, 0.0),
    vec4<f32>(1.0000000, -1.7320508, 3.0000000, 0.0), vec4<f32>(1.7320508, 1.0000000, -1.7320508, 0.0),
    vec4<f32>(2.0000000, 0.0000000, -3.0000000, 0.0), vec4<f32>(0.0000000, 2.0000000, -1.7320508, 0.0),
    vec4<f32>(1.0000000, -1.7320508, 3.0000000, 0.0), vec4<f32>(1.7320508, 1.0000000, -1.7320508, 0.0),
);
const EINSTEIN_HAT_RANGES: array<vec2<u32>, 4> = array<vec2<u32>, 4>(vec2<u32>(0u, 4u), vec2<u32>(4u, 1u), vec2<u32>(5u, 2u), vec2<u32>(7u, 2u));
