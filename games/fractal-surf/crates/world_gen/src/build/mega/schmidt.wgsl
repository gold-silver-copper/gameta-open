// Schmidt Domes' field (`schmidt.rs`): the Schmidt arrangement of a Bianchi
// group -- the orbit of the real line under `PSL2(O_K)` -- raised as the
// geodesic planes of hyperbolic space over it: a hemisphere over every
// circle, a wall over every line, each a shell of one hyperbolic
// thickness, on floors stacked through space.
//
// The distance is found where the group puts it (Stange 2017): the point
// is taken by the group into the region over the lattice's cell about 0
// and above the unit sphere -- translations by `O_K` and the inversion
// `z -> -1/z` (with the mirrors `z -> -z` and `z -> conj z`, which keep
// the arrangement too), none of which moves a hyperbolic distance -- and
// there only a handful of the arrangement's planes can be the nearest:
// they were found by search (`references/papers/worlds/stange2017_schmidt.md`)
// and checked against every plane of the orbit out to entries of norm 144.

// The planes near the reduced region, per field: a hemisphere as (centre,
// radius, 1), a wall as (unit normal, offset, -1).
const SCHMIDT_GAUSS: array<vec4<f32>, 4> = array<vec4<f32>, 4>(
    vec4<f32>(0.0, 1.0, 0.0, -1.0),
    vec4<f32>(0.0, 1.0, 1.0, -1.0),
    vec4<f32>(0.0, 0.5, 0.5, 1.0),
    vec4<f32>(1.0, 0.5, 0.5, 1.0),
);
const SCHMIDT_ROOT2: array<vec4<f32>, 8> = array<vec4<f32>, 8>(
    vec4<f32>(0.0, 1.0, 0.0, -1.0),
    vec4<f32>(0.0, 1.0, 1.41421356, -1.0),
    vec4<f32>(0.0, 0.35355339, 0.35355339, 1.0),
    vec4<f32>(1.0, 0.35355339, 0.35355339, 1.0),
    vec4<f32>(0.0, 1.06066017, 0.35355339, 1.0),
    vec4<f32>(1.0, 1.06066017, 0.35355339, 1.0),
    vec4<f32>(0.5, 0.53033009, 0.17677670, 1.0),
    vec4<f32>(0.5, 0.88388348, 0.17677670, 1.0),
);
const SCHMIDT_EISENSTEIN: array<vec4<f32>, 7> = array<vec4<f32>, 7>(
    vec4<f32>(0.0, 1.0, 0.0, -1.0),
    vec4<f32>(0.0, 1.0, 0.86602540, -1.0),
    vec4<f32>(0.86602540, 0.5, 0.0, -1.0),
    vec4<f32>(-0.86602540, 0.5, 0.0, -1.0),
    vec4<f32>(0.86602540, 0.5, 0.86602540, -1.0),
    vec4<f32>(0.0, 0.57735027, 0.57735027, 1.0),
    vec4<f32>(0.5, 0.28867513, 0.57735027, 1.0),
);

// `sinh` of the hyperbolic distance from `(z, t)` to a plane.
fn schmidt_plane(v: vec4<f32>, z: vec2<f32>, t: f32) -> f32 {
    if v.w < 0.0 {
        return abs(dot(v.xy, z) - v.z) / t;
    }
    let w = z - v.xy;
    return abs(dot(w, w) + t * t - v.z * v.z) / (2.0 * v.z * t);
}

// The nearest point of `O_K` to `z`: Z[i], Z[sqrt -2], or the Eisenstein
// integers (the nearer of two rectangular lattices).
fn schmidt_lattice(kind: u32, z: vec2<f32>) -> vec2<f32> {
    if kind == 0u {
        return round(z);
    }
    if kind == 1u {
        let h = 1.41421356;
        return vec2<f32>(round(z.x), round(z.y / h) * h);
    }
    let period = vec2<f32>(1.0, 1.73205081);
    let a = round(z / period) * period;
    let b = (round(z / period - 0.5) + 0.5) * period;
    return select(b, a, dot(z - a, z - a) <= dot(z - b, z - b));
}

// (`sinh` of the hyperbolic distance to the arrangement, how many
// inversions it took, whether a wall is the nearest).
fn schmidt_distance(kind: u32, z0: vec2<f32>, t0: f32) -> vec3<f32> {
    var z = z0;
    var t = t0;
    var flips = 0.0;
    for (var i = 0; i < 24; i++) {
        z -= schmidt_lattice(kind, z);
        let n = dot(z, z) + t * t;
        if n >= 1.0 {
            break;
        }
        z = vec2<f32>(-z.x, z.y) / n;
        t /= n;
        flips += 1.0;
    }
    z = abs(z);
    var best = INF;
    var wall = 0.0;
    if kind == 0u {
        // Copied once (a constant array indexed at run time is copied
        // whole at every access).
        var planes = SCHMIDT_GAUSS;
        for (var i = 0; i < 4; i++) {
            let s = schmidt_plane(planes[i], z, t);
            if s < best {
                best = s;
                wall = select(0.0, 1.0, planes[i].w < 0.0);
            }
        }
    } else if kind == 1u {
        // Copied once (a constant array indexed at run time is copied
        // whole at every access).
        var planes = SCHMIDT_ROOT2;
        for (var i = 0; i < 8; i++) {
            let s = schmidt_plane(planes[i], z, t);
            if s < best {
                best = s;
                wall = select(0.0, 1.0, planes[i].w < 0.0);
            }
        }
    } else {
        // Copied once (a constant array indexed at run time is copied
        // whole at every access).
        var planes = SCHMIDT_EISENSTEIN;
        for (var i = 0; i < 7; i++) {
            let s = schmidt_plane(planes[i], z, t);
            if s < best {
                best = s;
                wall = select(0.0, 1.0, planes[i].w < 0.0);
            }
        }
    }
    return vec3<f32>(best, flips, wall);
}

fn schmidt_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = schmidt_unit(r);
    let kind = schmidt_kind(r);
    let c = cell_in(r, SCHMIDT_CELLS, p);
    let size = regions[r].frames[SCHMIDT_CELLS].size.xyz;
    // The plane's point from the lattice point at the cell's corner, and
    // the height over the storey's floor plane, in units.
    let z = (c.local.xz + size.xz * 0.5) / unit;
    let t = (c.local.y + size.y * 0.5) / unit;
    let storey = size.y / unit;
    // Domes finer than the cell resolves are the floor: a slab on the
    // storey's lower face, the storey below's air under it.
    let ground = max(cell * 1.5 / unit, schmidt_floor(r));
    var d = min(max(t - ground, -t), storey - t);
    var tone = 0.1;
    var glow = 0.0;
    if t > ground * 0.5 {
        let h = schmidt_distance(kind, z, t);
        // A Euclidean step `e` from height `t` moves at most
        // `ln(t / (t - e))` hyperbolically: so a hyperbolic margin `m` is
        // at least `t (1 - e^-m)` of Euclidean room, in or out.
        let m = asinh(h.x) - schmidt_shell(r);
        // Inside a wall the air may be just over the storey's top: the
        // walls start thin again over the next floor.
        let shell = max(sign(m) * t * (1.0 - exp(-abs(m))), t - storey);
        if shell < d {
            d = shell;
            tone = clamp(0.3 + 0.14 * h.y + 0.2 * h.z, 0.0, 1.0);
            if schmidt_glows(r) {
                glow = smoothstep(1.5, 4.0, h.y) * 0.8;
            }
        }
    }
    return Sample(d * unit, tone, glow);
}
