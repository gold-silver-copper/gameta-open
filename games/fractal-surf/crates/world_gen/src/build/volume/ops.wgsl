// The operator library (`docs/gpu-fields.md`, "Operators"): the maps a
// world's field is composed of, each carrying how much it magnifies space,
// so a field built of them is a signed distance bound by construction.
//
// A point is taken through the maps as a `Folded`: the point, and `dr`, the
// most the maps so far stretch a length at it. A distance measured in the
// folded frame, divided by `dr`, is never more than the distance in the
// world's: so the author writes the shape at the end of the maps, and the
// bound comes out right.
//
// - An isometry (a reflection, a fold, a turn, a shift) keeps `dr`.
// - A scale by `s` multiplies it by `|s|`.
// - An inversion in a sphere of radius `r` about `c` multiplies it by
//   `r^2 / |p - c|^2`, the inversion's own stretch at the point.
// - A quaternion Möbius map `(a z + b)(c z + d)^-1` multiplies it by its
//   conformal stretch `|det| / |c z + d|^2`.
//
// A level set `f` whose gradient is never steeper than `L` is a bound when
// divided by `L` (`level_bound`).

struct Folded {
    p: vec3<f32>,
    dr: f32,
}

fn folded(p: vec3<f32>) -> Folded {
    return Folded(p, 1.0);
}

// The bound of a distance `d` measured in the folded frame.
fn unfold(f: Folded, d: f32) -> f32 {
    return d / f.dr;
}

// --- Isometries -----------------------------------------------------------

fn op_shift(f: Folded, by: vec3<f32>) -> Folded {
    return Folded(f.p + by, f.dr);
}

fn op_turn(f: Folded, q: vec4<f32>) -> Folded {
    return Folded(quat_rotate(q, f.p), f.dr);
}

// Every axis folded onto its positive half.
fn op_abs(f: Folded) -> Folded {
    return Folded(abs(f.p), f.dr);
}

// Into `x >= y >= z >= 0`: the cube's 48 mirrors.
fn op_fold_cube(f: Folded) -> Folded {
    return Folded(fold_cube(f.p), f.dr);
}

// Reflected across the plane `dot(n, p) = d` (`n` unit) onto its side
// `dot(n, p) >= d`.
fn op_reflect(f: Folded, n: vec3<f32>, d: f32) -> Folded {
    let t = dot(n, f.p) - d;
    if t >= 0.0 {
        return f;
    }
    return Folded(f.p - 2.0 * t * n, f.dr);
}

// The Mandelbox's box fold: each axis past `limit` reflected back.
fn op_box_fold(f: Folded, limit: f32) -> Folded {
    return Folded(clamp(f.p, vec3<f32>(-limit), vec3<f32>(limit)) * 2.0 - f.p, f.dr);
}

// About the `y` axis into one of `n` sectors (`polar repeat`): the sector
// about `+x`, mirrored so neighbouring sectors meet without a seam.
fn op_polar(f: Folded, n: f32) -> Folded {
    let sector = TAU / n;
    let a = atan2(f.p.z, f.p.x);
    let k = round(a / sector);
    let b = abs(a - k * sector);
    let r = length(f.p.xz);
    return Folded(vec3<f32>(r * cos(b), f.p.y, r * sin(b)), f.dr);
}

// --- Scales and inversions --------------------------------------------------

fn op_scale(f: Folded, s: f32) -> Folded {
    return Folded(f.p * s, f.dr * abs(s));
}

// Inverted in the sphere about `c` of radius `r` if inside it.
fn op_invert_in(f: Folded, c: vec3<f32>, r: f32) -> Folded {
    let v = f.p - c;
    let v2 = dot(v, v);
    if v2 >= r * r {
        return f;
    }
    let k = r * r / max(v2, 1e-12);
    return Folded(c + v * k, f.dr * k);
}

// Inverted in the sphere about `c` of radius `r` if outside it.
fn op_invert_out(f: Folded, c: vec3<f32>, r: f32) -> Folded {
    let v = f.p - c;
    let v2 = dot(v, v);
    if v2 <= r * r {
        return f;
    }
    let k = r * r / v2;
    return Folded(c + v * k, f.dr * k);
}

// The Mandelbox's sphere fold: inside `least` scaled up to `fixed`, between
// them inverted in `fixed`, outside kept (radii squared).
fn op_sphere_fold(f: Folded, least2: f32, fixed2: f32) -> Folded {
    let r2 = dot(f.p, f.p);
    if r2 < least2 {
        let k = fixed2 / least2;
        return Folded(f.p * k, f.dr * k);
    }
    if r2 < fixed2 {
        let k = fixed2 / r2;
        return Folded(f.p * k, f.dr * k);
    }
    return f;
}

// --- Quaternion Möbius maps -------------------------------------------------
//
// A point of space as a quaternion `x + y i + z j` (no `k`): the maps of
// the form `(a z + b)(c z + d)^-1` with `a, b, c, d` quaternions keep that
// space (Ahlfors), so they act on it conformally -- 3D's Möbius maps, whose
// groups make Kleinian limit sets.

fn qmul(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(
        a.x * b.x - a.y * b.y - a.z * b.z - a.w * b.w,
        a.x * b.y + a.y * b.x + a.z * b.w - a.w * b.z,
        a.x * b.z - a.y * b.w + a.z * b.x + a.w * b.y,
        a.x * b.w + a.y * b.z - a.z * b.y + a.w * b.x,
    );
}

fn qinv(a: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(a.x, -a.y, -a.z, -a.w) / max(dot(a, a), 1e-20);
}

// `(a z + b)(c z + d)^-1` at `f`, its stretch `|det| / |c z + d|^2` (`det`
// the map's own, 1 for a map in normal form).
fn op_mobius(f: Folded, a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>, det: f32) -> Folded {
    let z = vec4<f32>(f.p, 0.0);
    let den = qmul(c, z) + d;
    let w = qmul(qmul(a, z) + b, qinv(den));
    let k = abs(det) / max(dot(den, den), 1e-20);
    return Folded(w.xyz, f.dr * k);
}

// --- Spirals and logarithms -------------------------------------------------

// A spiral similarity: space as shells `k` times apart in radius, each
// turned by `turn` from the last, folded into the shell `1 <= |p| < k`.
// Returns the folded point; `dr` is divided by the shells' scale (a shell
// `k^s` out is that much larger, so its distances that much longer).
fn op_spiral(f: Folded, k: f32, turn: vec4<f32>, most: i32) -> Folded {
    let r = max(length(f.p), 1e-12);
    let s = clamp(i32(floor(log(r) / log(k))), -most, most);
    var p = f.p * pow(k, -f32(s));
    // Turned back `s` times.
    let back = vec4<f32>(-turn.xyz, turn.w);
    var q = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    for (var i = 0; i < abs(s); i++) {
        q = quat_mul(q, select(turn, back, s > 0));
    }
    p = quat_rotate(q, p);
    return Folded(p, f.dr * pow(k, -f32(s)));
}

// --- Combining --------------------------------------------------------------

// Smooth union of two bounds within `k` of each other (Quilez's polynomial
// smooth minimum): still a bound, never further than the nearer of the two.
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / max(k, 1e-12);
    return min(a, b) - h * h * k * 0.25;
}

// A level set's bound: `f` at the point, its gradient never steeper than
// `steepest`.
fn level_bound(f: f32, steepest: f32) -> f32 {
    return f / steepest;
}

// --- Four dimensions -------------------------------------------------------

// A 3D point on the hyperplane through `at` (along `n`) spanned by the
// orthonormal `u`, `v`, `w`: a slice keeps distances short of the 4D
// field's, so a 4D bound is a 3D one.
fn slice4(p: vec3<f32>, u: vec4<f32>, v: vec4<f32>, w: vec4<f32>, at: vec4<f32>) -> vec4<f32> {
    return at + u * p.x + v * p.y + w * p.z;
}

fn max4(v: vec4<f32>) -> f32 {
    return max(max(v.x, v.y), max(v.z, v.w));
}

fn min4(v: vec4<f32>) -> f32 {
    return min(min(v.x, v.y), min(v.z, v.w));
}
