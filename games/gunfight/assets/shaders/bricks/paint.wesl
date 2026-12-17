import package::shaders::bricks::arith::{div_euclid};
import package::shaders::bricks::data::{F_TOP, F_UNDER, NONE, overlay, view};
import package::shaders::bricks::world::{face_normal};
// ---- the paint ----

// The paint at world pixel `(x, y)`: its code + 1 (0 none) and blood. The
// kept layer, laid at the image's own density (its pixel `stride` world
// pixels across): a table of the chunks' records over its grid (a chunk
// 16 x 16 of its pixels, NONE where nothing is painted), then the records,
// a byte a pixel.
fn paint_at(wx: i32, wy: i32) -> vec2<u32> {
    let x = div_euclid(wx, view.stride);
    let y = div_euclid(wy, view.stride);
    let i = (x >> 4u) - view.pt_x;
    let j = (y >> 4u) - view.pt_y;
    if i < 0 || j < 0 || u32(i) >= view.pt_w || u32(j) >= view.pt_h {
        return vec2<u32>(0u, 0u);
    }
    let slot = overlay[u32(j) * view.pt_w + u32(i)];
    if slot == NONE {
        return vec2<u32>(0u, 0u);
    }
    let n = u32(x & 15) + 16u * u32(y & 15);
    let at = view.pt_w * view.pt_h + slot * 64u + n / 4u;
    let v = (overlay[at] >> ((n % 4u) * 8u)) & 255u;
    return vec2<u32>(v & 127u, v >> 7u);
}

fn face_normal_3d(f: u32) -> vec3<f32> {
    if f == F_TOP {
        return vec3<f32>(0.0, 0.0, 1.0);
    }
    if f == F_UNDER {
        return vec3<f32>(0.0, 0.0, -1.0);
    }
    return vec3<f32>(face_normal(f), 0.0);
}
