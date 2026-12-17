// Circle Limit's field (`circle_limit.rs`): Poincaré discs on a
// body-centred lattice, each tiled `{p, q}` by folding, built as beams
// along the tiles' edges.

// The tiling `k` of the visit's (its normal, the circle's centre and
// radius) at `x`: (edge, spoke, corner, steps).
fn circle_limit_at(r: u32, k: u32, x: vec2<f32>) -> vec4<f32> {
    let t = circle_limit_tilings(r, k);
    let normal = t.xy;
    let centre = t.z;
    let radius = t.w;
    var z = x;
    var magnified = 1.0;
    var steps = 0u;
    for (var n = 0; n < 48; n++) {
        var moved = false;
        if z.y < 0.0 {
            z.y = -z.y;
            moved = true;
        }
        let d = dot(z, normal);
        if d > 0.0 {
            z -= 2.0 * d * normal;
            moved = true;
        }
        let to = z - vec2<f32>(centre, 0.0);
        let r2 = dot(to, to);
        if r2 < radius * radius {
            let k = radius * radius / max(r2, 1e-12);
            z = vec2<f32>(centre, 0.0) + to * k;
            magnified *= k;
            steps += 1u;
            moved = true;
        }
        if !moved {
            break;
        }
    }
    let edge = abs(length(z - vec2<f32>(centre, 0.0)) - radius);
    let spoke = abs(z.y);
    let corner = abs(dot(z, normal));
    let scale = 0.8 / magnified;
    return vec4<f32>(edge * scale, spoke * scale, corner * scale, f32(steps));
}

fn circle_limit_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let reach = circle_limit_reach(r);
    let beam = circle_limit_beam(r);
    let salt = circle_limit_salt(r);
    let kit = circle_limit_kit(r);
    let period = regions[r].frames[CIRCLE_LIMIT_GRID].size.x;
    // The beams and the disc's thickness keep their authored size.
    let authored = circle_limit_authored(r);
    let thick = max(authored * 0.018, cell * 1.2);
    let least = cell * 1.1;
    let spokes = kit == 0u;
    let glazed = kit != 0u;
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, CIRCLE_LIMIT_GRID, grid, p, period, salt, true, reach);
        let local = h.local;
        let pick = cell_index(hash_cell(h.id, salt ^ 0x7u) * 3.0, 3u);
        let radius = reach * 0.98;
        let own = authored * 0.98;
        let x = local.xz / radius;
        let t = circle_limit_at(r, pick, x);
        let edge = t.x;
        let spoke = t.y;
        let corner = t.z;
        let steps = u32(t.w);
        // How big the tiles are here to the centre's: what a beam's width
        // shrinks by.
        let size = max(1.0 - dot(x, x), 0.0);
        let width = max(beam * own * size, least);
        var lace = edge * radius - width;
        if spokes {
            lace = min(lace, spoke * radius - max(width * 0.5, least));
        }
        // A thin glazing in every other ring of tiles.
        let ring = steps % 2u == 1u;
        let mirror = min(spoke, corner) * radius;
        var pane = INF;
        if glazed && ring {
            pane = max(abs(local.y) - least, -mirror);
        } else if glazed {
            pane = max(mirror, abs(local.y) - least);
        }
        let rim = length(x) * radius - radius;
        let d = max(min(max(lace, abs(local.y) - thick), pane), rim);
        let tone = 0.12 + 0.55 * f32(min(steps, 6u)) / 6.0 + 0.3 * size;
        var glow = 0.0;
        if kit == 2u && ring && pane <= lace {
            glow = 0.6 + 0.3 * size;
        } else if kit == 1u && ring && pane <= lace {
            glow = 0.15;
        }
        nearest = head_join(nearest, Sample(d, clamp(tone, 0.0, 1.0), glow), h);
    }
    return nearest;
}
