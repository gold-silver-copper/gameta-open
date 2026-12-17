// Zeta Landscape's field (`zeta.rs`): `log |zeta(sigma + i t)|`, softened
// at the zeros and capped at the pole, raised as land on decks stacked
// through space.

fn zeta_mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

fn zeta_div(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x + a.y * b.y, a.y * b.x - a.x * b.y) / max(dot(b, b), 1e-20);
}

// `n^-s`.
fn zeta_power(n: f32, s: vec2<f32>) -> vec2<f32> {
    let l = log(n);
    let a = -s.y * l;
    return exp(-s.x * l) * vec2<f32>(cos(a), sin(a));
}

// `zeta(s)` by Euler-Maclaurin summation: the first 15 terms of the
// series, the integral of the rest, and five Bernoulli corrections --
// good to about 2e-4 of `|zeta|` for `-1 <= sigma <= 3`, `|t| <= 50`
// (checked against 60 terms and seven corrections).
fn zeta_of(s: vec2<f32>) -> vec2<f32> {
    let big = 16.0;
    var sum = vec2<f32>(0.0);
    for (var n = 1; n < 16; n++) {
        sum += zeta_power(f32(n), s);
    }
    let tail = zeta_power(big, s);
    // `N^(1 - s) / (s - 1)` and half the last term.
    sum += zeta_div(tail * big, s - vec2<f32>(1.0, 0.0)) + tail * 0.5;
    // `B_2k / (2k)! s (s + 1) ... (s + 2k - 2) N^(-s - 2k + 1)`.
    let bernoulli = array<f32, 5>(
        1.0 / 12.0, -1.0 / 720.0, 1.0 / 30240.0, -1.0 / 1209600.0, 1.0 / 47900160.0,
    );
    var rising = s;
    var power = tail / big;
    for (var k = 0; k < 5; k++) {
        sum += zeta_mul(rising, power) * bernoulli[k];
        let j = f32(2 * k + 1);
        rising = zeta_mul(zeta_mul(rising, s + vec2<f32>(j, 0.0)), s + vec2<f32>(j + 1.0, 0.0));
        power /= big * big;
    }
    return sum;
}

fn zeta_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let c = cell_in(r, ZETA_CELLS, p);
    let size = regions[r].frames[ZETA_CELLS].size.xyz;
    // The plane mirrored cell to cell along `sigma` and `t`: the strip
    // `-1 <= sigma <= 3`, and `0 <= t <= span` (`|zeta|` is the same at
    // `-t`).
    let odd = (c.index & vec3<i32>(1)) == vec3<i32>(1);
    let flat = select(c.local.xz, -c.local.xz, odd.xz);
    let s = vec2<f32>(1.0 + flat.x / zeta_unit(r), (flat.y + size.z * 0.5) / zeta_unit(r));
    let eps = zeta_soft(r);
    let top = zeta_cap(r);
    var lift = top;
    var tone = 0.5;
    var near = 1.0;
    // Within `e^-cap` of the pole `|zeta|` is past the cap.
    let pole = s - vec2<f32>(1.0, 0.0);
    if dot(pole, pole) > 0.0025 {
        let z = zeta_of(s);
        let m2 = dot(z, z);
        lift = min(0.5 * log(m2 + eps * eps), top);
        tone = 0.5 + 0.42 * z.x / sqrt(max(m2, 1e-12));
        near = sqrt(m2);
    }
    // Land from the deck up to the relief; the deck's underside is the
    // storey below's ceiling.
    let y = c.local.y + size.y * 0.5;
    let ground = zeta_base(r) + zeta_relief(r) * (lift - log(eps));
    let slope = zeta_relief(r) * zeta_steepest(r) / zeta_unit(r);
    let land = max((y - ground) / sqrt(1.0 + slope * slope), -y);
    let d = min(land, size.y - y);
    var glow = 0.0;
    if zeta_glows(r) {
        glow = (1.0 - smoothstep(0.0, eps * 4.0, near)) * 0.9;
    }
    return Sample(d, clamp(tone, 0.0, 1.0), glow);
}
