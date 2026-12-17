import package::shaders::bricks::data::{F_TOP, NONE, Seen, W_STATIC, view};
import package::shaders::bricks::ground::{ground_tone};
import package::shaders::bricks::tones::{bare_tone, ground_as_is};
import package::shaders::bricks::world::{c_vtop, s_col};
// ---- the unseen world ----

// A face's own tone, without paint or marks (what the unseen world shows:
// nothing laid down since).
fn bare_code(s: Seen) -> u32 {
    if s.who.kind == W_STATIC {
        return bare_tone(s.x, s.y, s.k, s.who.e);
    }
    return ground_as_is(ground_tone(s.x, s.y), s.x, s.y);
}

// Whether face `s` is a wall's top edge (a top over a lower neighbour):
// drawn a little lighter in the unseen world, so the map reads.
fn top_edge(s: Seen) -> bool {
    if s.who.kind != W_STATIC || s.face != F_TOP {
        return false;
    }
    let k = s.k + 1;
    for (var n = 0; n < 4; n++) {
        let dx = select(select(0, -1, n == 1), 1, n == 0);
        let dy = select(select(0, -1, n == 3), 1, n == 2);
        if static_top(s.x + dx, s.y + dy) < k {
            return true;
        }
    }
    return false;
}

// How high the world's voxels stand at voxel column `(x, y)` (voxels).
fn static_top(x: i32, y: i32) -> i32 {
    let cx = x >> 4u;
    let cy = y >> 4u;
    let b = s_col(cx, cy);
    if b == NONE {
        return 0;
    }
    return i32(c_vtop(b, u32((x & 15) + 16 * (y & 15))));
}

fn tile_index(x: i32, y: i32) -> u32 {
    return u32(y >> 3u) * ((view.size_x + 7u) >> 3u) + u32(x >> 3u);
}
