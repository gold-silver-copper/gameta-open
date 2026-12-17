// Print Gallery's field (`gallery.rs`): a grid of rooms sharing their
// walls, and in each the spiral similarity's orbit of the room -- each
// copy `1 / ratio` the last, turned again. The copies keep to shells about
// the gallery's middle, so the point's radius says which can be near:
// those, exactly, and the rest bounded by the shells they keep to.

// A room of half-size 1 at `p`: a cube's walls, `wall` thick, pierced by
// windows `window` across.
fn gallery_room(r: u32, p: vec3<f32>) -> f32 {
    let wall = gallery_wall(r);
    let window = gallery_window(r);
    let shell = max(cuboid(p, vec3<f32>(1.0)), -cuboid(p, vec3<f32>(1.0 - wall)));
    let a = abs(p);
    var hole = 0.0;
    switch gallery_windows(r) {
        case 1u: {
            hole = min(min(length(p.yz), length(p.xz)), length(p.xy)) - window;
        }
        case 2u: {
            // Through the walls only: the floor and ceiling whole.
            hole = min(max(a.y, a.z), max(a.x, a.y)) - window;
        }
        default: {
            hole = min(min(max(a.y, a.z), max(a.x, a.z)), max(a.x, a.y)) - window;
        }
    }
    return max(shell, -hole);
}

fn gallery_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = gallery_unit(r);
    let ratio = gallery_ratio(r);
    let axis = gallery_axis(r);
    let angle = gallery_angle(r);
    let wall = gallery_wall(r);
    let lr = log(ratio);
    let q = cell_in(r, GALLERY_CELLS, p).local / unit;
    let rho = max(length(q), 1e-6);
    // The gallery itself, its walls shared with the next.
    var d = gallery_room(r, q);
    var depth = 0;
    // The least room drawn: its walls half a cell thick. The one inside it
    // is a solid block, holding all the rest.
    let least = min(i32(ceil(log(cell * 0.5 / (wall * unit)) / lr)), -1);
    let core = least - 1;
    let cs = pow(ratio, f32(core));
    let cq = quat_rotate(quat_axis_angle(axis, -f32(core) * angle), q) / cs;
    let block = cuboid(cq, vec3<f32>(1.0)) * cs;
    if block < d {
        d = block;
        depth = -core;
    }
    // Room `n` keeps between `ratio^n (1 - wall)` and `ratio^n sqrt 3` of
    // the middle: those in the point's shell and the next either side are
    // measured, the rest bounded.
    let s = i32(clamp(floor(log(rho) / lr), -80.0, 4.0));
    if s - 2 >= least {
        d = min(d, rho - pow(ratio, f32(s - 2)) * sqrt(3.0));
    }
    if s + 2 <= -1 {
        d = min(d, pow(ratio, f32(s + 2)) * (1.0 - wall) - rho);
    }
    for (var n = max(s - 1, least); n <= min(s + 1, -1); n++) {
        let size = pow(ratio, f32(n));
        let local = quat_rotate(quat_axis_angle(axis, -f32(n) * angle), q) / size;
        let room = gallery_room(r, local) * size;
        if room < d {
            d = room;
            depth = -n;
        }
    }
    let tone = 0.1 + 0.85 * clamp(f32(depth) / 6.0, 0.0, 1.0);
    var glow = 0.0;
    if gallery_glows(r) {
        glow = smoothstep(2.0, 5.0, f32(depth)) * 0.8;
    }
    return Sample(d * unit, tone, glow);
}
