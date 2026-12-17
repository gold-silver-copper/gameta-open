// Mandelbulb's field (`bulbs.rs`): bulbs of the 3D Mandelbrot set on a
// body-centred lattice, each its own power, size and turn.

// A flared eight-lobed calyx below a staggered Mandelbulb: an axial capsule
// banked at ~53 deg from level with opposite azimuthal phase (-cos(8*theta))
// so its petals interleave with the upper rim. Fading the ripple to zero on
// axis bounds its angular slope (<= 0.44), keeping the scaled bound <= 1.
fn bulbs_flared_calyx(q: vec3<f32>) -> Sample {
    let rho = length(q.xz);
    let theta = atan2(q.z, select(q.x, 1.0, rho == 0.0));
    let c8 = cos(8.0 * theta);
    let wave = min(rho, 240.0) * 0.055 * c8;
    let py = q.y + wave;
    // Profile segment from (205, -105) to (290, 7.2): slope 1.32 (~53 deg).
    let base = vec2<f32>(205.0, -105.0);
    let span = vec2<f32>(85.0, 112.2);
    let rel = vec2<f32>(rho, py) - base;
    let t = clamp(dot(rel, span) / dot(span, span), 0.0, 1.0);
    let d = (length(rel - span * t) - 16.0) * 0.68;
    let rib = 0.5 - 0.5 * c8;
    let rim = smoothstep(0.65, 1.0, t);
    let tone = clamp(0.30 + 0.28 * rib + 0.26 * rim, 0.0, 1.0);
    let glow = clamp(0.05 + 0.09 * rib + 0.08 * rim, 0.0, 1.0);
    return Sample(d, tone, glow);
}

// Evaluate one escape-time Mandelbulb only when its conservative sphere
// bound can beat `best`. `cut_launch` levels the opening bud tip on the
// primary lattice without disturbing the staggered lower bulbs.
fn bulbs_body(q: vec3<f32>, unit: f32, cut_launch: bool, launch: vec3<f32>, best: Sample) -> Sample {
    let radial = length(q) / unit;
    let envelope = (radial - 1.18) * unit;
    if (radial - 1.22) * unit >= best.d {
        return best;
    }
    if radial > 1.4 {
        if envelope < best.d {
            return Sample(envelope, 0.97, 0.0);
        }
        return best;
    }
    let m = mandelbulb(vec3<f32>(q.xy, -q.z) / unit, 8.0, 8u);
    var d = m.x * unit - 1.15;
    if cut_launch {
        let cut = min(q.y - launch.y, 12.0 - length(q.xz - launch.xz));
        d = max(d, cut);
    }
    // Use the enclosing sphere well outside the set. The escape estimate
    // there grows faster than distance to the next mirror.
    let far = smoothstep(1.25, 1.4, radial);
    let bulb = mix(d, envelope, far);
    if bulb >= best.d {
        return best;
    }
    let tone = 0.13 + 0.52 * smoothstep(0.5, 1.0, m.y) + 0.32 * smoothstep(0.72, 1.10, radial);
    return Sample(bulb, tone, 0.28 * (1.0 - m.y));
}

fn bulbs_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    if world.seeds.w != 0u {
        // Face the polar rosette across a gap the hook can cross. Level
        // the tip of one bud, leaving air between it and its neighbours.
        let launch = vec3<f32>(-82.0, 24.0, -236.0);
        let half = regions[r].frames[BULBS_LANDSCAPE].size.x * 0.5;
        let q0 = fractal_point(r, BULBS_LANDSCAPE, p, launch);
        // Body-centred lower archipelago: offset half a cell in every axis
        // so staggered bulbs and flared calyces sit beneath the upper gaps
        // while staying below the open sky (clamped by `world_y`).
        let q1 = fractal_point(r, BULBS_LANDSCAPE, p, launch + vec3<f32>(half, half, half));
        // Primary eight-lobed calyx below the upper rosette.
        let rho0 = length(q0.xz);
        let theta0 = atan2(q0.z, select(q0.x, 1.0, rho0 == 0.0));
        let wave0 = min(rho0, 240.0) * 0.055 * cos(8.0 * theta0);
        let lip0 = vec2<f32>(rho0 - 273.0, q0.y + 83.0 - wave0);
        let calyx0 = (length(lip0) - 23.0) * 0.68;
        let rib0 = 0.5 + 0.5 * cos(8.0 * theta0);
        var best = Sample(calyx0, 0.36 + 0.35 * rib0, 0.075 * rib0);
        let lower_bank = bulbs_flared_calyx(q1);
        if lower_bank.d < best.d {
            best = lower_bank;
        }
        // Evaluate the closer Mandelbulb envelope first so the farther bulb
        // is culled almost everywhere without changing the union.
        let env0 = (length(q0) / 240.0 - 1.18) * 240.0;
        let env1 = (length(q1) / 200.0 - 1.18) * 200.0;
        if env0 <= env1 {
            best = bulbs_body(q0, 240.0, true, launch, best);
            best = bulbs_body(q1, 200.0, false, launch, best);
        } else {
            best = bulbs_body(q1, 200.0, false, launch, best);
            best = bulbs_body(q0, 240.0, true, launch, best);
        }
        return best;
    }
    let radius = bulbs_radius(r);
    let grow = bulbs_grow(r);
    let least = bulbs_least(r);
    let spread = bulbs_spread(r);
    let sizes = bulbs_sizes(r);
    let deep = bulbs_deep(r);
    let salt = bulbs_salt(r);
    let period = regions[r].frames[BULBS_GRID].size.x;
    // A bulb reaches about 1.15 from its centre.
    let unit = radius / 1.15;
    // Resolved to its buds' thickness at every cell: finer would be
    // buried in them, and one step fewer swells the set by more than a far
    // cell (its points that have not escaped yet are all solid).
    let thick = bulbs_thick(r);
    let iterations = folds_for(radius, thick, 2.5, grow, 4u, 9u);
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, BULBS_GRID, grid, p, period, salt, true, radius);
        let size = 1.0 - sizes + sizes * hash_cell(h.id, salt ^ 0x5Eu);
        let own = unit * size;
        let n = least + floor(hash_cell(h.id, salt ^ 0x90u) * spread);
        let m = mandelbulb(h.local / own, n, iterations);
        let glow = clamp(1.0 - m.y / deep, 0.0, 1.0) * 0.7;
        let d = max(thickened(m.x * own, 1.0, thick), length(h.local) - radius);
        nearest = head_join(nearest, Sample(d, 0.25 + 0.7 * m.y, glow), h);
    }
    return nearest;
}
