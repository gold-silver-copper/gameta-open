//! What the transpiler will not write, and how it says so.

use wgsl2rs::{Options, transpile};

/// A function that samples a texture, one that calls it, an entry point,
/// and one plain function that needs none of them.
const TEXTURED: &str = "
@group(0) @binding(0) var paint: texture_2d<f32>;
@group(0) @binding(1) var paint_sampler: sampler;

fn plain(x: f32) -> f32 { return x * 2.0; }
fn painted(uv: vec2<f32>) -> vec4<f32> { return textureSampleLevel(paint, paint_sampler, uv, 0.0); }
fn tinted(uv: vec2<f32>) -> vec4<f32> { return painted(uv) * 0.5; }

@fragment
fn shade(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> { return tinted(uv); }
";

#[test]
fn what_needs_a_texture_is_left_out_with_a_note() {
    let rust = transpile(TEXTURED, &Options::default());
    let Ok(rust) = rust else {
        assert!(rust.is_ok(), "{rust:?}");
        return;
    };
    assert!(rust.contains("pub fn plain("));
    for left_out in ["painted", "tinted", "shade"] {
        assert!(
            !rust.contains(&format!("pub fn {left_out}(")),
            "{left_out} was written"
        );
        assert!(
            rust.contains(&format!("// - fn {left_out}: ")),
            "{left_out} has no note"
        );
    }
    // Strict, the same module is an error that names what was in the way.
    let strict = transpile(
        TEXTURED,
        &Options {
            strict: true,
            ..Options::default()
        },
    );
    assert!(
        strict
            .as_ref()
            .is_err_and(|e| e.contains("fn painted") && e.contains("texture")),
        "{strict:?}"
    );
    // Without the allows, none are written.
    let bare = transpile(
        TEXTURED,
        &Options {
            allow_lints: false,
            ..Options::default()
        },
    );
    assert!(
        bare.as_ref().is_ok_and(|rust| !rust.contains("#[allow")),
        "{bare:?}"
    );
}

#[test]
fn a_written_private_variable_is_an_error() {
    let wgsl = "
var<private> calls: u32 = 0u;
fn count() -> u32 { calls += 1u; return calls; }
";
    let rust = transpile(wgsl, &Options::default());
    assert!(
        rust.as_ref()
            .is_err_and(|e| e.contains("fn count") && e.contains("`calls`")),
        "{rust:?}"
    );
    // And WGSL that is not WGSL says where.
    let broken = transpile("fn f() -> f32 { return 1.0 }", &Options::default());
    assert!(
        broken.as_ref().is_err_and(|e| e.contains("wgsl:1")),
        "{broken:?}"
    );
}
