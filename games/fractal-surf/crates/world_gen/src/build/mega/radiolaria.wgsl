// Radiolaria's field (`radiolaria.rs`): chambers, the Voronoi cells of a
// jittered grid, walled in lace laced again.

// How far a cell's centre may stray from its cell's middle (`JITTER`).
const RADIOLARIA_JITTER: f32 = 0.3;

// `Place`: how far from the boundary of the Voronoi cell the point lies in,
// half the gap between its third-nearest and nearest sites, and which
// site's cell it is.
struct RadiolariaPlace {
    boundary: f32,
    ridge: f32,
    site: vec3<i32>,
}

// `place`, on the grid of frame `k`.
fn radiolaria_place(r: u32, k: u32, p: vec3<f32>, salt: u32) -> RadiolariaPlace {
    let c = cell_in(r, k, p);
    let side = regions[r].frames[k].size.x;
    var at: array<vec3<f32>, 27>;
    var d2: array<f32, 27>;
    var n = 0u;
    var nearest = 0u;
    var least = INF;
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            for (var z = -1; z <= 1; z++) {
                let o = vec3<i32>(x, y, z);
                let id = c.index + o;
                let jitter = vec3<f32>(
                    hash_cell(id, salt),
                    hash_cell(id, salt ^ 0x5Au),
                    hash_cell(id, salt ^ 0xA5u),
                ) - vec3<f32>(0.5);
                let a = (vec3<f32>(o) + jitter * (2.0 * RADIOLARIA_JITTER)) * side;
                let v = c.local - a;
                at[n] = a;
                d2[n] = dot(v, v);
                if d2[n] < least {
                    least = d2[n];
                    nearest = n;
                }
                n += 1u;
            }
        }
    }
    // The distance to each bisector plane between the nearest site and
    // another, and the second and third nearest distances.
    let centre = at[nearest];
    var boundary = INF;
    var second = INF;
    var third = INF;
    for (var i = 0u; i < 27u; i++) {
        if i == nearest {
            continue;
        }
        let apart = max(length(at[i] - centre), 1e-3);
        boundary = min(boundary, (d2[i] - least) / (2.0 * apart));
        if d2[i] < second {
            third = second;
            second = d2[i];
        } else if d2[i] < third {
            third = d2[i];
        }
    }
    let o = vec3<i32>(i32(nearest / 9u), i32(nearest / 3u % 3u), i32(nearest % 3u)) - vec3<i32>(1);
    return RadiolariaPlace(boundary, 0.5 * (sqrt(third) - sqrt(least)), c.index + o);
}

fn radiolaria_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let wall_ = radiolaria_wall(r);
    let rim_ = radiolaria_rim(r);
    let strut_ = radiolaria_strut(r);
    let salt = radiolaria_salt(r);
    let lit = radiolaria_lit(r);
    let big = radiolaria_place(r, RADIOLARIA_CHAMBERS, p, salt);
    let least = cell * 1.1;
    let wall = big.boundary - max(wall_, least);
    let strut = big.ridge - max(strut_, least);
    let tone = 0.2 + 0.25 * hash_cell(big.site, salt ^ 0x70u);
    // Off the plate, its lace cannot matter: the plate bounds it.
    if wall > cell * 2.0 {
        return sample_new(min(wall, strut), tone);
    }
    // Each generation of lace: the plate kept only near its cells' walls.
    var d = wall;
    var generation = 0.0;
    for (var k = 0u; k < 2u; k++) {
        let side = regions[r].frames[RADIOLARIA_LACE + k].size.x;
        if side * rim_ < least * 1.5 {
            break;
        }
        let lace = radiolaria_place(r, RADIOLARIA_LACE + k, p, salt ^ (0x1111u * (k + 1u)));
        let rim = lace.boundary - side * rim_ * 0.5;
        if rim > d {
            d = rim;
            generation = f32(k + 1u) * 0.5;
        }
    }
    var glow = 0.0;
    if lit {
        glow = 0.3 + 0.6 * generation;
    }
    let solid = glowing(sample_new(d, tone + 0.5 * generation), glow);
    return sample_or(solid, sample_new(strut, tone + 0.1));
}
