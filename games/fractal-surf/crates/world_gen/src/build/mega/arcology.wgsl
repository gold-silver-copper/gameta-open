// Arcology's field (`arcology.rs`): terraces stacked through all of space
// on a grid of streets, sky bridges and habitat rings between. Its block
// is `Terraces::gpu`'s.

// One block's terraces, bridges and rings.
fn arcology_piece(r: u32, index: vec3<i32>, local: vec3<f32>, half: vec3<f32>, least: f32) -> Sample {
    let broad = arcology_broad(r);
    let setback = arcology_setback(r);
    let bridges = arcology_bridges(r);
    let rings = arcology_rings(r);
    let salt = arcology_salt(r);
    let kit = arcology_kit(r);
    let size = half * 2.0;
    var nearest = AIR;
    let width = select(0.4, 0.3, kit == 2u) * broad * (0.85 + 0.15 * roll(index, salt ^ 0x31u));
    if kit == 1u {
        // Four towers to the block, each its own height of setback.
        for (var k = 0; k < 4; k++) {
            let east = (k & 1) != 0;
            let south = (k & 2) != 0;
            let dx = select(-1.0, 1.0, east);
            let dz = select(-1.0, 1.0, south);
            let at = vec3<f32>(dx * size.x * 0.2, 0.0, dz * size.z * 0.2);
            let tower = vec3<i32>(index.x * 2 + select(0, 1, east), index.y, index.z * 2 + select(0, 1, south));
            let w = size.x * 0.13 * (0.8 + 0.3 * roll(tower, salt ^ 0x77u));
            let step = roll(tower, salt ^ 0x78u);
            let lower = city_block(local, at - vec3<f32>(0.0, size.y * 0.25, 0.0), max(vec3<f32>(w, size.y * 0.25, w), vec3<f32>(least)));
            let upper = city_block(
                local,
                at + vec3<f32>(0.0, size.y * 0.25, 0.0),
                max(vec3<f32>(w * (0.7 + 0.2 * step), size.y * 0.25, w * (0.7 + 0.2 * step)), vec3<f32>(least)),
            );
            let lit = windows(local, 24.0, select(0.0, 1.0, step < 0.5)) * 0.25;
            nearest = sample_or(nearest, Sample(min(lower, upper), 0.35 + 0.3 * step, lit));
        }
    } else {
        // Four tiers as authored, as many more as the block grew, so each
        // keeps its height; each set back from the one under it, as far
        // in all from the bottom to the top; the top of each a garden.
        let tiers = max(u32(round(4.0 * arcology_grow(r))), 4u);
        // Half a tier's height and its setback, in the stack's.
        let rise = 0.5 / f32(tiers);
        let back = setback * 4.0 / f32(tiers);
        for (var tier = 0u; tier < tiers; tier++) {
            let t = f32(tier);
            let h = max(vec3<f32>(size.x * width * (1.0 - back * t), size.y * rise, size.z * width * (1.0 - back * t)), vec3<f32>(least));
            let centre = vec3<f32>(0.0, size.y * ((-0.5 + rise) + 2.0 * rise * t), 0.0);
            let d = city_block(local, centre, h);
            // The garden: the step's top, in the palette's green.
            let top = local.y > centre.y + h.y - 3.0;
            var tone = 0.4 + 0.12 * t;
            var lit = windows(local, 20.0, select(0.0, 1.0, roll(index, salt ^ tier) < 0.4)) * 0.2;
            if top {
                tone = 0.95;
                lit = 0.0;
            }
            nearest = sample_or(nearest, Sample(d, tone, lit));
        }
    }
    // Sky bridges over the streets: each half drawn by its own block.
    for (var a = 0; a < 2; a++) {
        let axis = a * 2;
        let other = 2 - axis;
        let lane = axis;
        for (var s = 0; s < 2; s++) {
            let side = s * 2 - 1;
            var edge = index;
            if side > 0 {
                edge[axis] += 1;
            }
            let street = vec3<i32>(edge.x, index.y, edge.z) * 4 + vec3<i32>(lane);
            if roll(street, salt ^ 0xB71Du) > bridges {
                continue;
            }
            var centre = vec3<f32>(0.0);
            centre[axis] = f32(side) * size[axis] * 0.35;
            centre.y = (roll(street, salt ^ 0x41u) - 0.5) * size.y * 0.5;
            var h = vec3<f32>(max(8.0, least));
            h[axis] = size[axis] * 0.15;
            h[other] = max(12.0, least);
            nearest = sample_or(nearest, sample_new(city_block(local, centre, h), 0.5));
        }
    }
    // Habitat rings in the streets, standing across them.
    if kit == 2u && rem_floor(index.y, 2) == 0 {
        var edge = index.x + 1;
        var x = size.x * 0.5;
        if local.x < 0.0 {
            edge = index.x;
            x = -x;
        }
        let street = vec3<i32>(edge, index.y, index.z);
        if roll(street, salt ^ 0x217u) < rings {
            let q = local - vec3<f32>(x, 0.0, 0.0);
            // Its axis along x: a torus about x.
            let big = size.y * 0.42;
            let ring = length(vec2<f32>(length(q.yz) - big, q.x)) - max(9.0, least);
            nearest = sample_or(nearest, Sample(ring, 0.98, 0.35));
        }
    }
    return nearest;
}

fn arcology_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let least = cell * 0.6;
    let c = celled_in(r, ARCOLOGY_BLOCKS, p);
    let own = arcology_piece(r, c.index, c.local, c.half, least);
    let across = arcology_piece(r, c.next, c.across, c.half, least);
    return celled_join(c, own, across);
}
