// Newton Basins' field (`newton.rs`): the membranes between the basins of
// Newton's method for `z^n - 1` over the quaternions, sliced to 3D and
// mirrored cell to cell.
//
// The polynomial's coefficients are real, so a quaternion `a + v` stays in
// its own complex plane `a + |v| i` under the method: the 4D basins are the
// complex basins turned about the real axis, and the field is the complex
// one at `(a, |v|)` -- a map that never stretches a length.

fn newton_cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

fn newton_cdiv(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x + a.y * b.y, a.y * b.x - a.x * b.y) / max(dot(b, b), 1e-30);
}

// How near a root the method stops: well above `f32`'s resolution there,
// where the next step (quadratic) would fall below it.
const NEWTON_NEAR: f32 = 3e-3;

// The root of `z^n = 1` nearest `z`'s argument.
fn newton_root(z: vec2<f32>, n: f32) -> vec2<f32> {
    let k = round(atan2(z.y, z.x) * n / TAU);
    let a = k * TAU / n;
    return vec2<f32>(cos(a), sin(a));
}

// At `zeta`: the distance estimate to the basins' common boundary (the
// Julia set), 0 on it as far as `iterations` tell; and which root the
// point goes to, as a share of the way round (`y`), and how fast (`z`).
fn newton_basins(zeta: vec2<f32>, n: u32, iterations: u32) -> vec3<f32> {
    let m = f32(n);
    var z = zeta;
    var dz = vec2<f32>(1.0, 0.0);
    var used = 0u;
    for (var i = 0u; i < iterations; i++) {
        if length(z - newton_root(z, m)) < NEWTON_NEAR {
            break;
        }
        // `z^(n-1)` and `z^n`.
        var zn1 = vec2<f32>(1.0, 0.0);
        for (var k = 1u; k < n; k++) {
            zn1 = newton_cmul(zn1, z);
        }
        let zn = newton_cmul(zn1, z);
        // Near the pole at 0, or thrown far out by it: on the Julia set
        // as far as these steps tell (0 and infinity are on it).
        if dot(zn, zn) < 1e-24 || dot(z, z) > 1e8 {
            return vec3<f32>(0.0, 0.0, 1.0);
        }
        // N' = (n - 1)(z^n - 1) / (n z^n).
        // Held finite: a step past the pole at 0 can't make it NaN.
        dz = newton_cmul(dz, newton_cdiv((m - 1.0) * (zn - vec2<f32>(1.0, 0.0)), m * zn));
        dz = clamp(dz, vec2<f32>(-1e30), vec2<f32>(1e30));
        z -= newton_cdiv(zn - vec2<f32>(1.0, 0.0), m * zn1);
        used++;
    }
    let root = newton_root(z, m);
    let eps = length(z - root);
    let fast = f32(used) / f32(max(iterations, 1u));
    let side = abs(atan2(root.y, root.x)) / PI;
    if eps >= NEWTON_NEAR {
        return vec3<f32>(0.0, side, fast);
    }
    // Superattracting: Hart's estimate, halved.
    let e = max(eps, 1e-12);
    return vec3<f32>(0.5 * e * log(1.0 / e) / max(length(dz), 1e-30), side, fast);
}

fn newton_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = newton_unit(r);
    let grow = newton_grow(r);
    let n = newton_power(r);
    let local = mirrored(r, NEWTON_CELLS, p);
    let x = slice4(
        local / unit,
        newton_basis(r, 0u),
        newton_basis(r, 1u),
        newton_basis(r, 2u),
        newton_at(r),
    );
    let zeta = vec2<f32>(x.x, length(x.yzw));
    // Each step resolves the lobes about twice as finely: resolved to the
    // films' thickness at every cell, as a point not yet run to a root is
    // on a film (one step fewer thickens them).
    let thick = newton_thick(r);
    let iterations = folds_for(unit * 2.0, thick, 2.0, grow, 2u, 24u) + 8u;
    let b = newton_basins(zeta, n, iterations);
    // Hart's estimate, halved (`thickened`, safety 0.5).
    let d = thickened(b.x * unit, 0.5, thick);
    var glow = 0.0;
    if newton_glows(r) {
        glow = clamp((b.z - 0.5) * 2.5, 0.0, 1.0) * 0.8;
    }
    return Sample(d, 0.15 + 0.7 * b.y + 0.15 * b.z, glow);
}
