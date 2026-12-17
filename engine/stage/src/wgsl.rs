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
