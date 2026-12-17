// Minimal Surfaces' field (`minimal.rs`): a triply periodic minimal
// surface's labyrinth turning into another's with height, its walls pierced
// by a finer one's.

// Surface `kind` at `q` (radians), held to `[-1, 1]` by its half-range
// (x), and its gradient's steepest a radian, so held (y): the nodal
// approximations (Wohlgemuth et al. 2001).
fn minimal_surface(kind: u32, q: vec3<f32>) -> vec2<f32> {
    let s = sin(q);
    let c = cos(q);
    let s2 = sin(2.0 * q);
    let c2 = cos(2.0 * q);
    switch kind {
        // Schwarz D.
        case 1u: {
            let f = s.x * s.y * s.z + s.x * c.y * c.z + c.x * s.y * c.z + c.x * c.y * s.z;
            return vec2<f32>(f / 1.42, 2.45 / 1.42);
        }
        // Neovius: each partial at most 3 + 4, so 7 √3 in all.
        case 2u: {
            let f = 3.0 * (c.x + c.y + c.z) + 4.0 * c.x * c.y * c.z;
            return vec2<f32>(f / 13.0, 12.13 / 13.0);
        }
        // I-WP: each partial at most 2 (1 + 1) + 2.
        case 3u: {
            let f = 2.0 * (c.x * c.y + c.y * c.z + c.z * c.x) - (c2.x + c2.y + c2.z);
            return vec2<f32>(f / 9.0, 10.4 / 9.0);
        }
        // Fischer-Koch S: each partial at most 2 + 1 + 1.
        case 4u: {
            let f = c2.x * s.y * c.z + c2.y * s.z * c.x + c2.z * s.x * c.y;
            return vec2<f32>(f / 1.6, 6.93 / 1.6);
        }
        // Lidinoid: each partial at most (2 + 1 + 1) / 2 + (2 + 2) / 2.
        case 5u: {
            let f = 0.5 * (s2.x * c.z * s.y + s2.y * c.x * s.z + s2.z * c.y * s.x)
                - 0.5 * (c2.x * c2.y + c2.y * c2.z + c2.z * c2.x) + 0.15;
            return vec2<f32>(f / 1.2, 6.93 / 1.2);
        }
        // Schwarz P.
        default: {
            let f = c.x + c.y + c.z;
            return vec2<f32>(f / 3.0, 1.75 / 3.0);
        }
    }
}

fn minimal_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let period = minimal_period(r);
    let k = TAU / period;
    let q = minimal_phase(r) + p * k;
    let a = minimal_surface(minimal_first(r), q);
    let b = minimal_surface(minimal_second(r), q);
    // The turn from one to the other, by height: a sine, so its steepest is
    // `PI / morph` a metre.
    let morph = minimal_morph(r);
    let t = 0.5 + 0.5 * sin(world_y(r, p.y) * PI / morph);
    let f = mix(a.x, b.x, t) - minimal_level(r);
    // Steepest a metre: each surface's, mixed, and the turn's -- the turn
    // at most `PI / (2 morph)` a metre, the two surfaces at most 4 apart
    // (each held to about `[-1, 1]` by its usual half-range, its peaks to
    // twice that).
    let steepest = max(a.y, b.y) * k + 2.0 * PI / morph;
    let wall = minimal_wall(r);
    var d = (abs(f) - wall) / steepest;
    var tone = clamp(0.5 + 0.5 * f / max(wall, 1e-3), 0.0, 1.0);
    var glow = 0.0;
    // Pierced by the finer surface where the cell resolves it.
    let times = minimal_times(r);
    if period / times > cell * 6.0 {
        let g = minimal_surface(minimal_fine(r), q * times);
        let hole = (minimal_pierce(r) - abs(g.x)) / (g.y * k * times);
        d = max(d, hole);
        tone = mix(tone, 1.0, clamp(1.0 - abs(hole) / (cell * 2.0), 0.0, 1.0) * 0.5);
        if minimal_glows(r) {
            glow = clamp(1.0 - abs(hole) / (cell * 1.5), 0.0, 1.0) * 0.6;
        }
    }
    return glowing(sample_new(d, tone), glow);
}
