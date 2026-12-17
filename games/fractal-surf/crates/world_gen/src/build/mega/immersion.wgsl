// Klein Bottles' field (`immersion.rs`): the Klein bottle immersed in space
// as the zero set of Stewart's sextic, drawn as a shell of even thickness,
// bottles on a body-centred lattice.
//
// The sextic `f = A (B^2 - 8 z^2) + 16 x z B` (`A = s + 2y - 1`,
// `B = s - 2y - 1`, `s = |p|^2`) is divided by `w = (1 + |p - c|^2)^2.5`,
// which evens its slope across the bottle: `g = f / w`. The shell is
// `|g| < t |grad g|`: a slab `t` either side of each sheet, and where the
// bottle passes through itself (the double circle, where `grad g` is 0) the
// two sheets' slabs simply cross -- the shell needs no special case there,
// and the march no tolerance. Its level function `|g| - t |grad g|` climbs
// at most `L + t H` a unit (`L` the most `|grad g|` and `H` the most
// `|hess g|` over the bottle's ball, searched with a third more), so it
// divided by that is a bound.

// `g` and its gradient at `q` (the bottle's own units).
fn immersion_klein(q: vec3<f32>) -> vec4<f32> {
    let s = dot(q, q);
    let a = s + 2.0 * q.y - 1.0;
    let b = s - 2.0 * q.y - 1.0;
    let f = a * (b * b - 8.0 * q.z * q.z) + 16.0 * q.x * q.z * b;
    let da = vec3<f32>(2.0 * q.x, 2.0 * q.y + 2.0, 2.0 * q.z);
    let db = vec3<f32>(2.0 * q.x, 2.0 * q.y - 2.0, 2.0 * q.z);
    let df = da * (b * b - 8.0 * q.z * q.z) + a * (2.0 * b * db - vec3<f32>(0.0, 0.0, 16.0 * q.z))
        + 16.0 * vec3<f32>(q.z * b, 0.0, q.x * b) + 16.0 * q.x * q.z * db;
    let c = q - vec3<f32>(0.0, 0.2, 0.0);
    let base = 1.0 + dot(c, c);
    let w = base * base * sqrt(base);
    let dw = 5.0 * base * sqrt(base) * c;
    return vec4<f32>(df / w - f * dw / (w * w), f / w);
}

fn immersion_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let reach = immersion_reach(r);
    let salt = immersion_salt(r);
    let period = regions[r].frames[IMMERSION_GRID].size.x;
    // The bottle's ball: radius 4.2 about (0, 0.2, 0) in its own units.
    let ball = 4.2;
    let unit = reach / ball;
    // A shell thinner than the cell resolves stands at about half a cell.
    let t = max(immersion_shell(r), cell * 0.6 / unit);
    let lip = immersion_steepest(r) + t * immersion_bend(r);
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, IMMERSION_GRID, grid, p, period, salt, true, reach);
        let q = h.local / unit + vec3<f32>(0.0, 0.2, 0.0);
        let out = length(q - vec3<f32>(0.0, 0.2, 0.0)) - ball;
        var d = out;
        var tone = 0.5;
        var glow = 0.0;
        if out < 0.0 {
            let g = immersion_klein(q);
            let slope = length(g.xyz);
            d = max((abs(g.w) - t * slope) / lip, out);
            // Each side of the sheet its own paint: the two meet along
            // the double circle, the one-sided surface showing.
            tone = select(0.3, 0.7, g.w > 0.0) + 0.15 * clamp(q.y / ball, -1.0, 1.0);
            if immersion_glows(r) {
                glow = (1.0 - smoothstep(0.15, 0.6, slope)) * 0.9;
            }
        }
        nearest = head_join(nearest, Sample(d * unit, clamp(tone, 0.0, 1.0), glow), h);
    }
    return nearest;
}
