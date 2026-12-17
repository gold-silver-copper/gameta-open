// Antoine's Necklace's field (`antoine.rs`): a solid torus holding a closed
// chain of `n` linked tori, each holding its own chain, down to the tori
// the cell resolves; necklaces on a body-centred lattice.
//
// Every torus here is the unit torus (core radius 1 about `y`, tube `a`)
// seen through a similarity: the field follows one chain of them, a scale
// `s` and an isometry a level, so each torus's distance is exact in its own
// frame times the metres a unit is there. The rest of a level's children,
// and every torus inside them, are bounded by the children's own tori.

// Point `q`, in its torus's units, in the frame of child `j` (not yet
// scaled): child `j` stands on the core at `j` steps round, its own core in
// the plane of the core's tangent and the vertical (even `j`) or the
// horizontal (odd `j`), so each child threads its two neighbours.
fn antoine_child(q: vec3<f32>, j: i32, step: f32) -> vec3<f32> {
    let th = f32(j) * step;
    let radial = vec3<f32>(cos(th), 0.0, sin(th));
    let tangent = vec3<f32>(-sin(th), 0.0, cos(th));
    let x = q - radial;
    let t = dot(x, tangent);
    let out = dot(x, radial);
    if (j & 1) == 0 {
        return vec3<f32>(t, out, x.y);
    }
    return vec3<f32>(t, x.y, out);
}

fn antoine_centre(j: i32, step: f32) -> vec3<f32> {
    let th = f32(j) * step;
    return vec3<f32>(cos(th), 0.0, sin(th));
}

// One necklace, `local` metres from its centre: (d, tone, depth drawn).
fn antoine_necklace(local: vec3<f32>, cell: f32, r: u32) -> vec3<f32> {
    let ring = antoine_ring(r);
    let a = antoine_tube(r);
    let s = antoine_shrink(r);
    let n = antoine_count(r);
    let step = TAU / n;
    // The levels whose tubes the cell resolves, a grown necklace's down to
    // tori as small as an authored one's.
    let most = 6 + i32(grown_levels(antoine_grow(r), 1.0 / s));
    var levels = 0;
    var tube = ring * a * s;
    while levels < most && tube >= cell * 0.8 {
        levels += 1;
        tube *= s;
    }
    var q = local / ring;
    var unit = ring;
    var best = vec3<f32>(INF, 0.2, 0.0);
    var parity = 0.0;
    for (var depth = 0; depth <= levels; depth++) {
        let whole = torus_y(q, 1.0, a) * unit;
        let tone = 0.2 + 0.6 * f32(depth) / f32(max(levels, 1)) + parity * 0.1;
        // The last level drawn, or one whose torus (holding all the rest)
        // is already no nearer than what was found.
        if depth == levels || whole >= best.x || whole > unit * a * 0.5 {
            if whole < best.x {
                best = vec3<f32>(whole, tone, f32(depth));
            }
            break;
        }
        let k = i32(round(atan2(q.z, q.x) / step));
        // Children `k - 1` to `k + 1` by their tori; past them the nearest
        // of the rest is `k +- 2`, each in a ball `s (1 + a)` round its
        // centre.
        let next = 0.2 + 0.6 * f32(depth + 1) / f32(max(levels, 1));
        let rest = min(length(q - antoine_centre(k + 2, step)), length(q - antoine_centre(k - 2, step)))
            - s * (1.0 + a);
        if rest * unit < best.x {
            best = vec3<f32>(rest * unit, next, f32(depth + 1));
        }
        var pick = k;
        var near = INF;
        for (var j = k - 1; j <= k + 1; j++) {
            let dj = torus_y(antoine_child(q, j, step), s, s * a);
            if dj < near {
                near = dj;
                pick = j;
            }
        }
        for (var j = k - 1; j <= k + 1; j++) {
            if j == pick {
                continue;
            }
            let dj = torus_y(antoine_child(q, j, step), s, s * a) * unit;
            if dj < best.x {
                best = vec3<f32>(dj, next + f32(j & 1) * 0.1, f32(depth + 1));
            }
        }
        // Into the nearest child (the one holding the point, if any).
        q = antoine_child(q, pick, step) / s;
        unit *= s;
        parity = f32(pick & 1);
    }
    return best;
}

fn antoine_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let reach = antoine_reach(r);
    let salt = antoine_salt(r);
    let period = regions[r].frames[ANTOINE_GRID].size.x;
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, ANTOINE_GRID, grid, p, period, salt, true, reach);
        let n = antoine_necklace(h.local, cell, r);
        var glow = 0.0;
        if antoine_glows(r) {
            glow = smoothstep(0.6, 0.85, n.y) * 0.8;
        }
        nearest = head_join(nearest, Sample(n.x, clamp(n.y, 0.0, 1.0), glow), h);
    }
    return nearest;
}
