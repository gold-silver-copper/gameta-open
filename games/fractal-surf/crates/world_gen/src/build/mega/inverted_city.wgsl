// Inverted City's field (`inverted_city.rs`): cities hung from slabs of
// land, layer over layer.

// The land and towers of one block's cell.
fn inverted_city_piece(r: u32, index: vec3<i32>, local: vec3<f32>, half: vec3<f32>, least: f32) -> Sample {
    let holes = inverted_city_holes(r);
    let broad = inverted_city_broad(r);
    let deep = inverted_city_deep(r);
    let salt = inverted_city_salt(r);
    let kit = inverted_city_kit(r);
    let tiers = inverted_city_tiers(r);
    let size = half * 2.0;
    let rr = roll(index, salt ^ 0x1u);
    // The land overhead, a block in four left open, the way down.
    if roll(index, salt ^ 0x2u) < holes {
        return AIR;
    }
    let slab = max(18.0, least);
    let roots = half.y - slab * 2.0;
    let land = city_block(local, vec3<f32>(0.0, half.y - slab, 0.0), vec3<f32>(half.x, slab, half.z));
    var nearest = sample_new(land, 0.2);
    let q = local;
    let w = half.x * (broad + 0.15 * rr);
    var shorter = 1.0;
    if kit == 2u {
        shorter = 0.6;
    }
    let depth = size.y * (deep + 0.45 * roll(index, salt ^ 0x3u)) * shorter;
    let bottom = roots - depth;
    var tower = INF;
    if kit == 1u {
        tower = city_taper(-q, -roots, -bottom, w * 0.7, least);
    } else {
        // Tiers, each narrower than the one above.
        let count = f32(tiers);
        for (var i = 0u; i < tiers; i++) {
            let t = f32(i);
            let top = roots - depth * t / count;
            let low = roots - depth * (t + 1.0) / count;
            let wt = max(w * (1.0 - 0.66 / count * t), least);
            tower = min(tower, city_block(q, vec3<f32>(0.0, (top + low) * 0.5, 0.0), vec3<f32>(wt, (top - low) * 0.5, wt)));
        }
    }
    let lit = windows(q, 16.0, 0.4 + 0.6 * select(0.0, 1.0, rr < 0.6)) * 0.45;
    nearest = sample_or(nearest, Sample(tower, 0.3 + 0.4 * rr, lit));
    if kit == 2u {
        // A ring of light hung at a corner of the block, on cables.
        let corner = vec3<f32>(half.x * 0.7, 0.0, half.z * 0.7);
        let qr = local - vec3<f32>(corner.x * inverted_city_signum(local.x), roots - size.y * 0.35, corner.z * inverted_city_signum(local.z));
        let radius = half.x * 0.22;
        let ring = torus_y(qr, radius, max(4.0, least));
        nearest = sample_or(nearest, Sample(ring, 1.0, 0.9));
        // Two cables up to the land, either side of the ring.
        let side = vec3<f32>(abs(qr.x), qr.y, qr.z);
        let cable = capsule(side, vec3<f32>(radius, 0.0, 0.0), vec3<f32>(radius, size.y * 0.35, 0.0), least);
        nearest = sample_or(nearest, sample_new(cable, 0.1));
    }
    return nearest;
}

// `f32::signum`: 1 for +0, -1 for -0 (WGSL's `sign` gives 0 at zero).
fn inverted_city_signum(x: f32) -> f32 {
    return select(1.0, -1.0, bitcast<u32>(x) >> 31u == 1u);
}

fn inverted_city_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let least = cell * 0.6;
    let c = celled_in(r, INVERTED_CITY_BLOCKS, p);
    let own = inverted_city_piece(r, c.index, c.local, c.half, least);
    let across = inverted_city_piece(r, c.next, c.across, c.half, least);
    return celled_join(c, own, across);
}
