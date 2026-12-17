// Imagery from a streamed tile pyramid: a window of 4 x 4 Web Mercator
// tiles round the view's centre at each of a few zooms (texture layers);
// each pixel takes the finest zoom it needs that is there. Sentinel-2 by
// day (Blue Marble shows where no tile is) and Black Marble's lights on
// the night side.

import package::engine::math::{PI, sat};
import package::engine::geo::{Surf, black_marble_lights, geo_lat, geo_lift, geo_lon, geo_sun, surface};
import package::geo::tiles::{TileLevel, tile_has, tile_uv};

const LEVELS: u32 = 6u;

struct S2 {
    // Fade, lift, exposure, the zoom it fades in from.
    look: vec4<f32>,
    lv: array<TileLevel, 6>,
};

@group(2) @binding(0) var<uniform> S: S2;
@group(2) @binding(1) var tiles: texture_2d_array<f32>;
@group(2) @binding(2) var smp: sampler;

@vertex
fn vs_s2(@builtin(vertex_index) vi: u32) -> Surf {
    return surface(vi, geo_lift(S.look.y));
}

// A change of Web Mercator x across a pixel, kept off the wrap at 180.
fn unwrap(d: f32) -> f32 {
    return d - round(d);
}

// The finest tile texel the pixel needs that is there (linear, filtered
// through the tile's mips), and how far it shows (0: none).
fn streamed(in: Surf) -> vec4<f32> {
    let g = normalize(in.g);
    let lat = clamp(geo_lat(g), -1.484, 1.484);
    let mx0 = geo_lon(g) / (2.0 * PI) + 0.5;
    let my0 = (1.0 - log(tan(PI / 4.0 + lat / 2.0)) / PI) * 0.5;
    let gx = vec2<f32>(unwrap(dpdx(mx0)), dpdx(my0));
    let gy = vec2<f32>(unwrap(dpdy(mx0)), dpdy(my0));
    let fp = max(max(max(abs(gx.x), abs(gy.x)), max(abs(gx.y), abs(gy.y))), 1e-12);
    // The zoom at which a texel is about a pixel.
    let need = log2(1.0 / (fp * 256.0));
    if (in.valid < 0.0) { return vec4<f32>(0.0); }
    for (var j = 0u; j < LEVELS; j = j + 1u) {
        let l = LEVELS - 1u - j;
        let v = S.lv[l];
        if (v.a.x < 0.0 || v.a.x > need + 1.5) { continue; }
        let n = exp2(v.a.x);
        let span = v.a.w;
        let m = vec2<f32>(((mx0 * n - v.a.y) % n + n) % n, my0 * n - v.a.z);
        if (!tile_has(v, m)) { continue; }
        let lod = max(log2(fp * n * 256.0), 0.0);
        let uv = tile_uv(m, span, lod);
        let c = textureSampleGrad(tiles, smp, uv, i32(l), gx * n / span, gy * n / span);
        // Fade in over the zoom it starts at, so the coarser layer hands over.
        return vec4<f32>(c.rgb * S.look.z, c.a * S.look.x * sat((need - S.look.w) * 0.7));
    }
    return vec4<f32>(0.0);
}

// The day imagery, or a raster layer: the tiles' own colour and
// transparency.
@fragment
fn fs_raster(in: Surf) -> @location(0) vec4<f32> {
    let t = streamed(in);
    if (t.a <= 0.0) { discard; }
    return vec4<f32>(t.rgb * t.a, t.a);
}

// The lights on the night side, added (alpha 0) over the night layer.
@fragment
fn fs_lights(in: Surf) -> @location(0) vec4<f32> {
    let t = streamed(in);
    let dark = smoothstep(0.04, -0.12, geo_sun(normalize(in.g)));
    let k = t.a * dark;
    if (k <= 0.0) { discard; }
    return vec4<f32>(black_marble_lights(t.rgb) * k, 0.0);
}
