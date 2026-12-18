//! Generated WGSL: the dot-matrix logo's bitmap and distance field, which
//! [`crate::shader::Shaders::with_logo`] adds as the `engine::logo` module.

/// The dot-matrix logo spelling `text` in the 5x7 font: `LOGO_CHARS`,
/// `LOGO_COLS` (its width in dots), `logo_bit(col, row)` and
/// `logo_dots(q, half, r)`, the distance from `q` (in dots, the logo's
/// centre at the origin, rows going down from y = 3.5) to its nearest dot:
/// a box of half-size `half` rounded by `r`, pushed to z = `dot_z(col,
/// row)`, which the demo defines (its fly-in and sway).
pub fn logo(text: &str) -> String {
    let words: Vec<String> = text
        .chars()
        .flat_map(|c| {
            let b = crate::font::glyph(c);
            [b as u32, (b >> 32) as u32]
        })
        .map(|w| format!("{w}u"))
        .collect();
    let chars = text.chars().count();
    format!(
        "
const LOGO_CHARS: i32 = {chars};
const LOGO_COLS: f32 = {cols:?};
var<private> LOGO_BITS: array<u32, {n}> = array<u32, {n}>({bits});

fn logo_bit(col: i32, row: i32) -> bool {{
    if (col < 0 || row < 0 || row > 6) {{ return false; }}
    let ch = col / 6;
    let cc = col % 6;
    if (ch >= LOGO_CHARS || cc > 4) {{ return false; }}
    let i = u32(row * 5 + cc);
    let w0 = LOGO_BITS[u32(ch) * 2u];
    let w1 = LOGO_BITS[u32(ch) * 2u + 1u];
    if (i < 32u) {{ return ((w0 >> i) & 1u) == 1u; }}
    return ((w1 >> (i - 32u)) & 1u) == 1u;
}}

fn logo_dots(q: vec3<f32>, half: vec3<f32>, r: f32) -> f32 {{
    let gx = q.x + LOGO_COLS * 0.5;
    let gy = 3.5 - q.y;
    let cx = i32(floor(gx));
    let cy = i32(floor(gy));
    var d = 0.6;
    for (var dy = -1; dy <= 1; dy = dy + 1) {{
        for (var dx = -1; dx <= 1; dx = dx + 1) {{
            let col = cx + dx;
            let row = cy + dy;
            if (logo_bit(col, row)) {{
                let c = vec3<f32>(f32(col) + 0.5 - LOGO_COLS * 0.5, 3.5 - (f32(row) + 0.5), dot_z(col, row));
                let b = abs(q - c) - half;
                d = min(d, length(max(b + r, vec3<f32>(0.0))) + min(max(b.x + r, max(b.y + r, b.z + r)), 0.0) - r);
            }}
        }}
    }}
    return d;
}}
",
        cols = (chars * 6).saturating_sub(1) as f32,
        n = words.len().max(1),
        bits = if words.is_empty() { "0u".to_string() } else { words.join(", ") },
    )
}


/// Shared group-1 uniform module (`package::engine::logo_u`) for 3D dot-matrix
/// title overlays.
pub const LOGO_U: &str = r#"
struct Logo {
    // Shown 0..1 (assembles), kick/hit, spin (radians), lens (screen size).
    a: vec4<f32>,
    // Height on screen (dots above the centre), material param(s).
    b: vec4<f32>,
};

@group(1) @binding(0) var<uniform> O: Logo;
"#;

/// Shared fullscreen vertex shader and dot-matrix raymarcher (`package::engine::logo_ray`).
pub const LOGO_RAY: &str = r#"
import package::engine::view::eng;
import package::engine::logo::{logo_dots, LOGO_COLS};
import package::engine::logo_u::O;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

struct LogoHit {
    hit: bool,
    p: vec3<f32>,
    n: vec3<f32>,
    rd: vec3<f32>,
};

fn logo_vertex(vi: u32) -> VOut {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    var o: VOut;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.ndc = vec2<f32>(x, y);
    return o;
}

fn logo_normal(p: vec3<f32>, half: vec3<f32>, r: f32) -> vec3<f32> {
    let e = 0.004;
    return normalize(vec3<f32>(
        logo_dots(p + vec3<f32>(e, 0.0, 0.0), half, r) - logo_dots(p - vec3<f32>(e, 0.0, 0.0), half, r),
        logo_dots(p + vec3<f32>(0.0, e, 0.0), half, r) - logo_dots(p - vec3<f32>(0.0, e, 0.0), half, r),
        logo_dots(p + vec3<f32>(0.0, 0.0, e), half, r) - logo_dots(p - vec3<f32>(0.0, 0.0, e), half, r)));
}

fn logo_march_at(ndc: vec2<f32>, half: vec3<f32>, r: f32, ro_z: f32, bound_z: f32) -> LogoHit {
    var out: LogoHit;
    out.hit = false;
    let aspect = eng.viewport.x / eng.viewport.y;
    let size = O.a.w;
    let spin = O.a.z;
    let ro0 = vec3<f32>(0.0, -O.b.x, ro_z);
    let rd0 = normalize(vec3<f32>(ndc.x * aspect, ndc.y, -size));
    let cs = cos(spin);
    let sn = sin(spin);
    let rot = mat3x3<f32>(vec3<f32>(cs, 0.0, -sn), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(sn, 0.0, cs));
    let ro = rot * ro0;
    let rd = rot * rd0;
    out.rd = rd;
    let bound = vec3<f32>(LOGO_COLS * 0.5 + 1.0, 4.5, bound_z);
    let inv = 1.0 / rd;
    let t0 = (-bound - ro) * inv;
    let t1 = (bound - ro) * inv;
    let tn = max(max(min(t0.x, t1.x), min(t0.y, t1.y)), min(t0.z, t1.z));
    let tf = min(min(max(t0.x, t1.x), max(t0.y, t1.y)), max(t0.z, t1.z));
    if (tn > tf || tf < 0.0) { return out; }
    var t = max(tn, 0.0);
    for (var i = 0; i < 96; i = i + 1) {
        let d = logo_dots(ro + rd * t, half, r);
        if (d < 0.002) {
            out.hit = true;
            out.p = ro + rd * t;
            out.n = logo_normal(out.p, half, r);
            return out;
        }
        t = t + d;
        if (t > tf) { break; }
    }
    return out;
}

fn logo_march(ndc: vec2<f32>, half: vec3<f32>, r: f32) -> LogoHit {
    return logo_march_at(ndc, half, r, 30.0, 2.0);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    /// The logo module, with a `dot_z` as a demo gives it, links and is
    /// valid WGSL.
    #[test]
    fn the_logo_links() {
        let s = crate::shader::Shaders::new()
            .with_logo("ABYSS")
            .with("logo_z", "fn dot_z(col: i32, row: i32) -> f32 { return 0.0; }")
            .with(
                "main",
                "import package::engine::logo::logo_dots;\n@fragment fn fs() -> @location(0) vec4<f32> { return vec4<f32>(logo_dots(vec3<f32>(0.0), vec3<f32>(0.4), 0.1)); }",
            );
        crate::shader::validate(&s, &["main"]).unwrap();
        assert!(logo("ABYSS").contains("const LOGO_COLS: f32 = 29.0;"));
    }
}
