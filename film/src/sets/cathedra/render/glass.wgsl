// Stained glass as pixel art, drawn by rule (LOOK.md): big flat pieces
// of a few strong colours with dark leads between them, on a grid of 8
// to the metre (two of the stone's texels), so a window reads as a
// picture from across the nave. Each window has its own scheme (a ground
// and an accent ramp) and one of four designs, from its seed; a rose has
// its own. Far off the leads are let go and the pieces drawn coarser, so
// a window never breaks into noise. Used twice: for the window as seen,
// and for the light the sun or the moon throws through it, so the patch
// on the floor is the window's own picture.
// (The palette, `pal`, `scheme` and TEXELS come from pixel.rs.)

// The glass's own grid: pieces a metre.
const GLASS: f32 = 8.0;
// Beyond this many metres a window has no leads; beyond the next its pieces are twice the size.
const NO_LEADS: f32 = 55.0;
const COARSE: f32 = 110.0;

fn ihash(x: i32, y: i32, s: u32) -> u32 {
    var h = (u32(x) * 0x9e3779b1u) ^ (u32(y) * 0x85ebca6bu) ^ (s * 0xc2b2ae35u);
    h ^= h >> 15u;
    h *= 0x2c1b3c6du;
    h ^= h >> 12u;
    return h;
}

// `a / b`, rounded down.
fn fdiv(a: i32, b: i32) -> i32 {
    return i32(floor(f32(a) / f32(b)));
}

// A jewel's ramp (its first colour's number): ruby, blue, green, gold, violet, white.
fn jewel(i: u32) -> u32 {
    switch i % 6u {
        case 0u: { return 24u; }
        case 1u: { return 48u; }
        case 2u: { return 40u; }
        case 3u: { return 32u; }
        case 4u: { return 56u; }
        default: { return 0u; }
    }
}

// A piece: its colour's number, and above that a number of its own, so
// two pieces of one colour still have a lead between them.
fn piece(colour: u32, tag: u32) -> u32 {
    return colour | ((tag & 0xffffu) << 6u);
}

// The plain ground of a light: one colour, a bar across every 75 cm.
fn ground_of(t: vec2<i32>, ramp: u32) -> u32 {
    return piece(ramp + 4u, 2000u + u32(fdiv(t.y, 6) & 255));
}

// Clear glass in big diamond quarries of two pale tones: a metre from
// point to point, so a house window shows a pane or two in its leads, not
// a lattice of leads with specks of glass between them.
fn clear_pane(t: vec2<i32>) -> u32 {
    let q = vec2<i32>(fdiv(t.x + t.y, 8), fdiv(t.x - t.y, 8));
    return piece(6u + u32((q.x + q.y) & 1), 3000u + u32((q.x * 31 + q.y * 17) & 1023));
}

// A tall window, `hw` pieces from its middle to its side, in the ramps `sc`.
fn lancet_pane(t: vec2<i32>, seed: u32, sc: vec2<u32>, hw: i32) -> u32 {
    let ground = sc.x;
    let accent = sc.y;
    var third = 32u;
    if ground == 32u || accent == 32u {
        third = 0u;
    }
    let design = (seed / 3u) % 4u;
    // Pieces from the middle, the same on both sides.
    var ax = t.x;
    if t.x < 0 {
        ax = -t.x - 1;
    }
    // A border of blocks in two colours up each side.
    var border = 1;
    if hw >= 10 {
        border = 2;
    }
    if hw - 1 - ax < border {
        let k = fdiv(t.y, 3);
        var c = accent + 5u;
        if (k & 1) == 0 {
            c = third + 6u;
        }
        return piece(c, u32(k & 255) * 2u + u32(t.x < 0));
    }
    // One light, or two side by side when the window is wide.
    var x = f32(t.x) + 0.5;
    var lw = f32(hw - border);
    if hw >= 9 {
        x = abs(x) - f32(hw) * 0.5;
        lw = f32(hw) * 0.5 - f32(border);
        // The mullion's lead between the two lights.
        if ax == 0 {
            return piece(0u, 1u);
        }
    }
    let y = f32(t.y) + 0.5;
    if design == 0u {
        // Medallions: rounds and lozenges by turns: a ring, a field, an eye.
        let s = max(round(lw * 2.4), 6.0);
        let row = floor(y / s);
        let l = vec2<f32>(x, y - (row + 0.5) * s);
        var d = length(l) - s * 0.42;
        if (i32(row) & 1) == 1 {
            d = (abs(l.x) + abs(l.y)) * 0.74 - s * 0.4;
        }
        if d < 0.0 {
            let ring = -d / (s * 0.42);
            let h = ihash(i32(row), 7, seed);
            var field = jewel(h >> 4u);
            if field == ground {
                field = jewel((h >> 4u) + 1u);
            }
            if ring < 0.3 {
                return piece(third + 6u, 10u + u32(i32(row) & 63));
            }
            if ring > 0.75 {
                return piece(accent + 6u, 100u);
            }
            return piece(field + 4u, 200u);
        }
        return ground_of(t, ground);
    }
    if design == 1u {
        // Standing figures, one over another, each on a step under a canopy.
        let tall = clamp(round(lw * 5.0), 14.0, 30.0);
        let row = floor(y / tall);
        let f = (y - row * tall) / tall;
        let h = ihash(i32(row), 11, seed);
        var robe = jewel(h);
        if robe == ground {
            robe = jewel(h + 1u);
        }
        var mantle = jewel(h + 3u);
        if mantle == ground || mantle == robe {
            mantle = jewel(h + 4u);
        }
        if f < 0.08 {
            return piece(third + 5u, 300u);
        }
        if f > 0.9 {
            // The canopy: a gable of gold over each figure.
            if abs(x) < (1.0 - f) * 10.0 * lw * 0.9 + 0.5 {
                return piece(third + 6u, 301u);
            }
            return piece(accent + 4u, 302u);
        }
        let head = length(vec2<f32>(x, (f - 0.76) * tall));
        let face = max(lw * 0.28, 0.9);
        if head < face {
            return piece(14u, 310u);
        }
        if head < face * 1.9 {
            return piece(38u, 311u);
        }
        let half = min(lw * 0.3 + (0.68 - f) * lw * 0.9, lw - 0.5);
        if f < 0.68 && abs(x) < half {
            if x > half * 0.15 {
                return piece(mantle + 5u, 320u);
            }
            return piece(robe + 4u, 321u);
        }
        return ground_of(t, ground);
    }
    if design == 2u {
        // A lattice: big lozenges of two colours by turns, a jewel where four meet.
        let q = vec2<i32>(fdiv(t.x + t.y, 4), fdiv(t.x - t.y, 4));
        let l = vec2<i32>(t.x + t.y - q.x * 4, t.x - t.y - q.y * 4);
        let tag = u32((q.x * 13 + q.y * 7) & 255);
        if l.x == 0 && l.y == 0 {
            return piece(third + 6u, 400u);
        }
        if ((q.x + q.y) & 1) == 0 {
            return piece(accent + 5u, 500u + tag);
        }
        return piece(ground + 4u, 800u + tag);
    }
    // Pale glass in big squares with a coloured boss in every other one,
    // and a band of the ground every metre and a half.
    if fdiv(t.y, 2) % 6 == 0 {
        return piece(ground + 5u, 700u);
    }
    let cell = vec2<i32>(fdiv(t.x + 64, 4), fdiv(t.y, 4));
    let l = vec2<f32>(f32(t.x + 64 - cell.x * 4), f32(t.y - cell.y * 4)) - 1.5;
    if ((cell.x + cell.y) & 1) == 0 && length(l) < 1.2 {
        return piece(accent + 5u, 900u);
    }
    return piece(6u, 1000u + u32((cell.x * 5 + cell.y * 3) & 255));
}

// A rose, `radius` pieces: a gold eye, eight petals by turns, a ring of
// eight jewelled eyes in the ground, a border of blocks.
fn rose_pane(t: vec2<i32>, seed: u32, sc: vec2<u32>, radius: i32) -> u32 {
    let ground = sc.x;
    let accent = sc.y;
    var third = 32u;
    if ground == 32u || accent == 32u {
        third = 0u;
    }
    let p = vec2<f32>(t) + 0.5;
    let big = f32(radius);
    let r = length(p) / big;
    let turn = atan2(p.y, p.x) / 6.2831853 + 0.5;
    if r < 0.14 {
        return piece(38u, 1u);
    }
    if r < 0.55 {
        let k = u32(turn * 8.0) % 8u;
        // Each petal's pointed head.
        let across = abs(fract(turn * 8.0) - 0.5);
        if r > 0.4 && across > (0.56 - r) * 3.2 {
            return piece(ground + 4u, 3u);
        }
        if (k & 1u) == 0u {
            return piece(accent + 5u, 16u + k);
        }
        return piece(third + 6u, 16u + k);
    }
    if r < 0.9 {
        let k = floor(turn * 8.0);
        let a = (k + 0.5) / 8.0 * 6.2831853 - 3.14159265;
        let e = length(p - vec2<f32>(cos(a), sin(a)) * 0.73 * big) / big;
        let h = ihash(i32(k), 5, seed);
        if e < 0.06 {
            return piece(third + 6u, 500u);
        }
        if e < 0.15 {
            var c = jewel(h);
            if c == ground {
                c = jewel(h + 1u);
            }
            return piece(c + 5u, 501u + u32(k));
        }
        return piece(ground + 4u, 3u);
    }
    let k = u32(turn * 24.0);
    var c = accent + 5u;
    if (k & 1u) == 0u {
        c = third + 6u;
    }
    return piece(c, 600u + k);
}

// A window's glass. `mat`: glass, a seed, lancet or rose, the half
// width in units of 5 cm. `tint`: all 255 for a window of this game's own
// (its colours come from its seed); else the old generator's palette
// number (255: clear quarries) and the light's width.
fn pane(t: vec2<i32>, mat: vec4<u32>, tint: vec4<u32>) -> u32 {
    let size = i32(round(f32(mat.w) * 0.05 * GLASS));
    var sc = scheme(mat.y);
    if tint.x != 255u || tint.y != 255u || tint.z != 255u {
        if tint.x == 255u {
            return clear_pane(t);
        }
        sc = old_scheme(tint.x);
    }
    if mat.z == 1u {
        return rose_pane(t, mat.y, sc, size);
    }
    return lancet_pane(t, mat.y, sc, size);
}

// The glass at `uv` (metres from the window's middle and sill) of the
// window `mat` describes, seen from `far` metres: a piece's colour, or a
// lead (ink) where the piece to the right or above is another.
fn glass(uv: vec2<f32>, mat: vec4<u32>, tint: vec4<u32>, far: f32) -> vec3<f32> {
    var t = vec2<i32>(floor(uv * GLASS));
    if far > COARSE {
        t = vec2<i32>(fdiv(t.x, 2), fdiv(t.y, 2)) * 2;
    }
    let a = pane(t, mat, tint);
    if far < NO_LEADS && (a != pane(t + vec2<i32>(1, 0), mat, tint) || a != pane(t + vec2<i32>(0, 1), mat, tint)) {
        return STONE0;
    }
    return pal(a & 63u);
}
