// Kleinian Curtains' field (`curtains.rs`): galleries between a floor and a
// ceiling, and down each a curtain, the orbit of the two slabs under a
// group of a translation and two inversions in kissing spheres -- found by
// folding the point back into the group's fundamental domain.
fn curtains_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = curtains_unit(r);
    let grow = curtains_grow(r);
    let half = curtains_height(r) * 0.5;
    let radius = curtains_radius(r);
    let shift = curtains_shift(r);
    let reach = curtains_reach(r);
    let r2 = radius * radius;
    var q = cell_in(r, CURTAINS_CELLS, p).local / unit;
    let level = abs(q.y);
    let across = abs(q.z);
    // The spheres, their centres on the floor and the ceiling.
    let low = vec3<f32>(0.0, -half, 0.0);
    let high = vec3<f32>(shift.x, half, shift.y);
    // The visit's generations of pearls (as many more as the galleries
    // are grown, so the least keeps its size), or fewer where the cell
    // resolves no more (each about half the last): the same for every
    // point at a cell, so a pearl is drawn whole or opened whole.
    let most = folds_for(unit * radius, cell * 2.0, 2.0, grow, 0u, curtains_generations(r));
    var dr = 1.0;
    var depth = 0u;
    // No solid is deeper than the next storey's gallery, nor than any
    // sphere the point was folded past.
    var guard = curtains_storey(r) - half - level;
    var slab = false;
    for (var i = 0u; i <= most; i++) {
        // Into the translation's period.
        q.x -= 2.0 * floor((q.x + 1.0) * 0.5);
        // In a slab: solid (each sphere keeps its own slab).
        if abs(q.y) >= half {
            slab = true;
            break;
        }
        // The nearest of each sphere's translates: the only one that can
        // hold the point (none is wider than the period).
        let a = low + vec3<f32>(2.0 * round((q.x - low.x) * 0.5), 0.0, 0.0);
        let b = high + vec3<f32>(2.0 * round((q.x - high.x) * 0.5), 0.0, 0.0);
        let va = q - a;
        let vb = q - b;
        let a2 = dot(va, va);
        let b2 = dot(vb, vb);
        guard = min(guard, min(abs(sqrt(a2) - radius), abs(sqrt(b2) - radius)) / dr);
        let in_a = a2 < r2;
        let in_b = b2 < r2;
        if !(in_a || in_b) || depth >= most {
            break;
        }
        // The spheres only kiss, so a point is in one at most.
        if in_a {
            let k = r2 / max(a2, 1e-12);
            q = a + va * k;
            dr *= k;
        } else {
            let k = r2 / max(b2, 1e-12);
            q = b + vb * k;
            dr *= k;
        }
        depth += 1u;
    }
    var d = 0.0;
    var pearl = false;
    if slab {
        // As deep as the slab, no deeper than the folds allow.
        d = -min((abs(q.y) - half) / dr, guard);
    } else {
        let a = low + vec3<f32>(2.0 * round((q.x - low.x) * 0.5), 0.0, 0.0);
        let b = high + vec3<f32>(2.0 * round((q.x - high.x) * 0.5), 0.0, 0.0);
        let s = min(length(q - a), length(q - b)) - radius;
        if s < 0.0 {
            // A pearl the generations leave whole.
            pearl = true;
            d = -min(-s / dr, guard);
        } else {
            // In the fundamental domain: air, the slabs and the spheres
            // (behind which lie their images) the nearest anything is.
            d = min(half - abs(q.y), s) / dr;
        }
    }
    // The maps back are Möbius: across a ball that reaches no further than
    // the spheres, the stretch at its far side is at most twice that at the
    // point (the pole of the maps back lies in the last sphere inverted).
    if depth > 0u {
        d *= 0.5;
    }
    // The next curtain across is at least the spacing less both reaches
    // away.
    d = min(d, curtains_spacing(r) - across - reach);
    let tone = f32(depth) / f32(max(most, 1u));
    var glow = 0.0;
    if curtains_glows(r) && pearl {
        glow = smoothstep(0.4, 1.0, tone) * 0.85;
    }
    return Sample(d * unit, 0.15 + 0.8 * tone, glow);
}
