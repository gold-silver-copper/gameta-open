// Tetrabrot's field (`tetrabrot.rs`): slices of the bicomplex Mandelbrot
// set on a body-centred lattice.

// The Mandelbrot set of power `n` (`z^n + c`, complex) at `c`: its
// distance estimate, negative inside, and an orbit trap.
fn tetrabrot_mandel(c: vec2<f32>, n: f32, iterations: u32) -> vec2<f32> {
    var z = vec2<f32>(0.0);
    var dz = vec2<f32>(0.0);
    var trap = 3.4e38;
    for (var i = 0u; i < iterations; i++) {
        let rz = length(z);
        // z^(n-1), and dz = n z^(n-1) dz + 1.
        let a = atan2(z.y, z.x);
        let zn1 = pow(rz, n - 1.0) * vec2<f32>(cos(a * (n - 1.0)), sin(a * (n - 1.0)));
        dz = n * vec2<f32>(zn1.x * dz.x - zn1.y * dz.y, zn1.x * dz.y + zn1.y * dz.x) + vec2<f32>(1.0, 0.0);
        z = vec2<f32>(zn1.x * z.x - zn1.y * z.y, zn1.x * z.y + zn1.y * z.x) + c;
        let r2 = length(z);
        trap = min(trap, r2);
        if r2 > 64.0 {
            return vec2<f32>(0.5 * log(r2) * r2 / max(length(dz), 1e-12), trap);
        }
    }
    return vec2<f32>(-INSIDE, trap);
}

fn tetrabrot_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let radius = tetrabrot_radius(r);
    let grow = tetrabrot_grow(r);
    let slice = tetrabrot_slice(r);
    let power = tetrabrot_power(r);
    let salt = tetrabrot_salt(r);
    let period = regions[r].frames[TETRABROT_GRID].size.x;
    // The slice reaches about 2.2 from its centre, centred on the sets'.
    let unit = radius / 2.2;
    // Resolved to its filaments' thickness at every cell: finer would be
    // buried in them, and one step fewer swells the set by more than a far
    // cell (its points that have not escaped yet are all solid).
    let thick = tetrabrot_thick(r);
    let iterations = folds_for(radius, thick, 2.0, grow, 2u, 20u) + 4u;
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, TETRABROT_GRID, grid, p, period, salt, false, radius);
        let q = h.local / unit + vec3<f32>(0.5, 0.0, 0.0);
        // `c = (x + i y) + (z + i w) j` in idempotent coordinates: two
        // complex numbers, each a Mandelbrot set's point.
        let a = tetrabrot_mandel(vec2<f32>(q.x + slice, q.y - q.z), power, iterations);
        let b = tetrabrot_mandel(vec2<f32>(q.x - slice, q.y + q.z), power, iterations);
        // In both sets: each coordinate moves at most sqrt 2 a unit of `q`
        // (`thickened`, safety 0.7).
        let d = max(a.x, b.x) / 1.4143;
        let trap = min(a.y, b.y);
        let glow = select(0.0, clamp(1.0 - trap / 0.4, 0.0, 1.0) * 0.8, tetrabrot_glows(r));
        let dist = max(thickened(d * unit, 0.7, thick), length(h.local) - radius);
        nearest = head_join(nearest, Sample(dist, 0.2 + 0.75 * clamp(trap / 2.0, 0.0, 1.0), glow), h);
    }
    return nearest;
}
