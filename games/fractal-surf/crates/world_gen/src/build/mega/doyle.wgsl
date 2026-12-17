// Doyle Spirals' field (`doyle.rs`): on a body-centred lattice, a horn of
// Coxeter's loxodromic sequence of kissing spheres about each point. The
// spheres are a spiral similarity's orbit, so the shell of the point's own
// radius says which spheres can be near: those, exactly, and the rest
// bounded by the shells they keep to.

// Sphere `n`'s distance at `q` (radius `ratio^n`, centre `c`): solid, or a
// shell open on its side away from the axis while its wall is thicker than
// the cell.
fn doyle_sphere(r: u32, q: vec3<f32>, c: vec3<f32>, radius: f32, wall_least: f32) -> f32 {
    let v = q - c;
    let d = length(v) - radius;
    let wall = doyle_wall(r) * radius;
    if wall < wall_least {
        return d;
    }
    let shell = abs(d + wall * 0.5) - wall * 0.5;
    let out = normalize_or(vec3<f32>(c.x, 0.0, c.z), vec3<f32>(1.0, 0.0, 0.0));
    return max(shell, dot(v, out) - radius * doyle_opening(r));
}

fn doyle_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = doyle_unit(r);
    let ratio = doyle_ratio(r);
    let turn = doyle_turn(r);
    let spread = doyle_spread(r);
    let lift = doyle_lift(r);
    let outer = doyle_outer(r);
    let inner = doyle_inner(r);
    let salt = doyle_salt(r);
    let period = regions[r].frames[DOYLE_GRID].size.x;
    let lr = log(ratio);
    // The least sphere drawn on its own: half a cell across. Those inside
    // it are a core, as solid as they are small.
    let least = i32(clamp(ceil(log(cell * 0.5 / unit) / lr), -60.0, 0.0));
    let wall_least = cell * 0.6 / unit;
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, DOYLE_GRID, grid, p, period, salt, true, outer * unit);
        let q = h.local / unit;
        let rho = max(length(q), 1e-6);
        // The shell of spheres the point's radius is in.
        let s = i32(clamp(floor(log(rho) / lr), -80.0, 4.0));
        // The core, holding every sphere before the least.
        var d = rho - pow(ratio, f32(least - 1)) * outer;
        var tone = 1.0;
        // Spheres `s - 2` to `s + 4` can reach the point's radius; those
        // before keep within `ratio^n * outer` of the fixed point, those
        // after outside `ratio^n * inner`.
        let first = max(s - 2, least);
        let last = min(s + 4, 0);
        if s - 3 >= least {
            d = min(d, rho - pow(ratio, f32(s - 3)) * outer);
        }
        if s + 5 <= 0 {
            d = min(d, pow(ratio, f32(s + 5)) * inner - rho);
        }
        if first <= last {
            let n0 = f32(first);
            var size = pow(ratio, n0);
            var angle = n0 * turn;
            var up = select(lift, -lift, (first & 1) != 0);
            for (var n = first; n <= last; n++) {
                let c = size * vec3<f32>(spread * cos(angle), up, spread * sin(angle));
                let b = doyle_sphere(r, q, c, size, wall_least);
                if b < d {
                    d = b;
                    // Five colours: each five in a row kiss one another.
                    tone = f32(rem_floor(n, 5)) / 4.0;
                }
                size *= ratio;
                angle += turn;
                up = -up;
            }
        }
        var glow = 0.0;
        if doyle_glows(r) {
            glow = clamp(1.0 - rho * 4.0, 0.0, 1.0) * 0.85;
        }
        nearest = head_join(nearest, Sample(d * unit, tone, glow), h);
    }
    return nearest;
}
