// Viaduct's field (`viaduct.rs`): arcades along both axes of a grid, tier
// on tier, each bay's arch carrying three bays a third its size.

// A rectangle in its plane (`viaduct::rect`).
fn viaduct_rect(p: vec2<f32>, half: vec2<f32>) -> f32 {
    let q = abs(p) - half;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
}

// One bay of a fractal arcade in its wall's plane (`viaduct::arcade`).
fn viaduct_arcade(p0: vec2<f32>, half: vec2<f32>, least: f32, span_share: f32, band_share: f32) -> f32 {
    var p = p0;
    var scale = 1.0;
    var nearest = INF;
    let top = half.y * (2.0 * band_share - 1.0);
    for (var step = 0; step < 32; step++) {
        let wall = viaduct_rect(p - vec2<f32>(0.0, (top - half.y) * 0.5), vec2<f32>(half.x, (top + half.y) * 0.5));
        let span = half.x * span_share;
        let spring = top - half.y * 0.1 - span;
        var below = INF;
        if p.y < spring {
            below = abs(p.x);
        }
        let arch = min(length(vec2<f32>(p.x, p.y - spring)), below) - span;
        nearest = min(nearest, max(wall, -arch) * scale);
        // Over it, three bays a third the size: this point's of them.
        let third = half.x * 2.0 / 3.0;
        let upper = vec2<f32>(p.x, p.y - (top + half.y) * 0.5);
        if half.x * scale / 3.0 < least * 2.0 {
            // Too fine to cut: the band left solid.
            let band = viaduct_rect(upper, vec2<f32>(half.x, (half.y - top) * 0.5));
            return min(nearest, band * scale);
        }
        let i = clamp(round_away(upper.x / third), -1.0, 1.0);
        let local = vec2<f32>(upper.x - i * third, upper.y);
        var side: f32;
        if i == 0.0 {
            side = half.x / 3.0 - abs(local.x);
        } else {
            side = half.x / 3.0 + local.x * i;
        }
        let band = abs(local.y) - (half.y - top) * 0.5;
        nearest = min(nearest, max(side, band) * scale);
        p = local * 3.0;
        scale /= 3.0;
    }
    return nearest;
}

// The viaducts through one bay's cell, in its frame.
fn viaduct_piece(r: u32, index: vec3<i32>, local: vec3<f32>, half: vec3<f32>, least: f32) -> Sample {
    let lines = viaduct_lines(r);
    let breadth = viaduct_width(r);
    let span = viaduct_span(r);
    let falls = viaduct_falls(r);
    let band = viaduct_band(r);
    let salt = viaduct_salt(r);
    let kit = viaduct_kit(r);
    var nearest = AIR;
    // A viaduct along x down this row, along z down this column.
    for (var axis = 0u; axis < 2u; axis++) {
        let along_x = axis == 0u;
        var line = vec3<i32>(index.x, div_floor(index.y, 2), 0);
        var q = local.zyx;
        var bay = index.zyx;
        if along_x {
            line = vec3<i32>(0, div_floor(index.y, 2), index.z);
            q = local;
            bay = index;
        }
        if roll(line, salt ^ select(0u, 1u, along_x)) > lines {
            continue;
        }
        let rr = roll(bay, salt ^ 0x3u);
        let width = max(breadth, least);
        let deck = max(18.0, least);
        var d: f32;
        var lit = 0.0;
        if kit == 1u {
            // Twin columns at the bay's ends, a box girder over.
            let radius = max(width * 0.3, least);
            let a = cylinder_y(vec3<f32>(abs(q.x) - half.x, q.y, q.z - width * 0.7), radius, half.y);
            let b = cylinder_y(vec3<f32>(abs(q.x) - half.x, q.y, q.z + width * 0.7), radius, half.y);
            let girder = city_block(q, vec3<f32>(0.0, half.y - deck * 1.5, 0.0), vec3<f32>(half.x, deck * 1.5, width));
            d = min(min(a, b), girder);
            let edge = abs(vec2<f32>(half.y - deck * 3.0 - q.y, width - abs(q.z)));
            lit = clamp(1.0 - min(edge.x, edge.y) / (least * 1.5), 0.0, 1.0) * 0.8;
        } else {
            d = max(viaduct_arcade(q.xy, half.xy, least, span, band), abs(q.z) - width);
            if kit == 2u && rr < falls {
                // The span gone, the piers broken off short.
                let broken = -half.y * (0.1 + 0.6 * roll(bay, salt ^ 0x4u));
                d = max(d, q.y - broken);
            }
        }
        nearest = sample_or(nearest, Sample(d, 0.35 + 0.4 * rr, lit));
    }
    return nearest;
}

fn viaduct_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let least = cell * 0.6;
    let c = celled_in(r, VIADUCT_BAYS, p);
    let own = viaduct_piece(r, c.index, c.local, c.half, least);
    let across = viaduct_piece(r, c.next, c.across, c.half, least);
    return celled_join(c, own, across);
}
