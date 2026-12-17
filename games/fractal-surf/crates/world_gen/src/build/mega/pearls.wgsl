// Pearls' field (`pearls.rs`): sphereflakes on a body-centred lattice.

// The most generations of spheres as authored (`MOST`), the most a grown
// flake may take (crowns 0.38 their parent's, the largest rolled, take two
// more at 3 times authored), and how many crown each.
const PEARLS_MOST: u32 = 5u;
const PEARLS_DEEPEST: u32 = 7u;
const PEARLS_CROWN: u32 = 9u;

// The nearest sphere of a flake to `q` (radius 1, metres to its unit
// `scale`): `flake` walked in the same order without recursion, a stack of
// the spheres entered. Returns the bound and the generation it is of.
fn pearls_flake(r: u32, q: vec3<f32>, generations: u32, scale: f32) -> vec2<f32> {
    let size = pearls_size(r);
    let reach = size * pearls_extent(r);
    var at_: array<vec3<f32>, PEARLS_DEEPEST>;
    var scales: array<f32, PEARLS_DEEPEST>;
    var next: array<u32, PEARLS_DEEPEST>;
    var best = vec2<f32>((length(q) - 1.0) * scale, 0.0);
    at_[0] = q;
    scales[0] = scale;
    next[0] = 0u;
    var depth = 0u;
    // Every sphere is entered once and each child asked once: the bound
    // on the walk's steps.
    for (var step = 0u; step < 80000u; step++) {
        if depth + 1u >= generations || next[depth] >= PEARLS_CROWN {
            if depth == 0u {
                break;
            }
            depth -= 1u;
            continue;
        }
        let into = pearls_turns(r, next[depth]);
        next[depth] += 1u;
        let dir = quat_rotate(quat_inverse(into), vec3<f32>(0.0, 1.0, 0.0));
        let at = at_[depth] - dir * (1.0 + size);
        if (length(at) - reach) * scales[depth] >= best.x {
            continue;
        }
        let child = quat_rotate(into, at) / size;
        let child_scale = scales[depth] * size;
        depth += 1u;
        at_[depth] = child;
        scales[depth] = child_scale;
        next[depth] = 0u;
        let d = (length(child) - 1.0) * child_scale;
        if d < best.x {
            best = vec2<f32>(d, f32(depth));
        }
    }
    return best;
}

fn pearls_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let reach = pearls_reach(r);
    let size = pearls_size(r);
    let extent = pearls_extent(r);
    let lit = pearls_lit(r);
    let salt = pearls_salt(r);
    let period = regions[r].frames[PEARLS_GRID].size.x;
    let radius = reach / extent;
    // A grown flake's spheres as small as an authored one's.
    let most = min(PEARLS_MOST + grown_levels(pearls_grow(r), 1.0 / size), PEARLS_DEEPEST);
    var generations = 1u;
    var sphere_size = radius;
    while generations < most && sphere_size * size > cell * 1.5 {
        generations += 1u;
        sphere_size *= size;
    }
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, PEARLS_GRID, grid, p, period, salt, true, reach);
        let best = pearls_flake(r, h.local / radius, generations, radius);
        let generation = best.y / f32(max(generations, 2u) - 1u);
        let tone = 0.2 + 0.55 * generation + 0.2 * hash_cell(h.id, salt ^ 0x70u);
        var glow = 0.0;
        if lit && u32(best.y) + 1u == generations {
            glow = 0.8;
        }
        nearest = head_join(nearest, glowing(sample_new(best.x, clamp(tone, 0.0, 1.0)), glow), h);
    }
    return nearest;
}
