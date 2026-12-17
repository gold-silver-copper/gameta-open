// A Galton board standing upright: D(0) rows of pegs, the balls now falling
// (D(2) of them, ball j D(GB_FALL + j) pegs right of the middle) between rows
// D(1) - 1 and D(1); below, D(0) + 1 bins, bin k filled with balls to a height
// D(GB_BINS + k) of the tallest, and a glowing mark at the binomial law's
// height for it, D(GB_LAW + k), on the same scale.
// Nothing here moves with time: only the model's numbers move it, through D.

const GB_DX: f32 = 0.2;
const GB_DY: f32 = 0.16;
const GB_H: f32 = 1.1;
const GB_R: f32 = 0.038;
const GB_BINS: i32 = 8;
const GB_LAW: i32 = 32;
const GB_FALL: i32 = 56;

// Where peg row r is, its height.
fn gb_row_y(r: f32, rows: f32) -> f32 { return GB_H + 0.3 + (rows - 1.0 - r) * GB_DY; }

fn map_galton(p: vec3<f32>) -> vec2<f32> {
    let rows = max(D(0), 1.0);
    var o = U2(p.y + 0.02, 0.0);
    let half_w = (rows + 2.0) * 0.5 * GB_DX;
    let top = gb_row_y(0.0, rows) + 0.2;
    // The board behind it all.
    let board = sd_rbox(p - vec3<f32>(0.0, top * 0.5, -0.1), vec3<f32>(half_w + 0.1, top * 0.5 + 0.05, 0.03), 0.02);
    o = un(o, U2(board, 21.0));
    // The pegs: the nearest of the nearest row, standing out of the board.
    let r = clamp(round((GB_H + 0.3 + (rows - 1.0) * GB_DY - p.y) / GB_DY), 0.0, rows - 1.0);
    let i = clamp(round(p.x / GB_DX + r * 0.5), 0.0, r);
    let peg_at = vec3<f32>((i - r * 0.5) * GB_DX, gb_row_y(r, rows), -0.02);
    let pq = p - peg_at;
    let peg = sd_cyl(vec3<f32>(pq.x, pq.z, pq.y), 0.022, 0.06);
    o = un(o, U2(peg, 13.0));
    // The balls falling now, between two rows.
    let s = D(1);
    let fall_y = gb_row_y(s - 0.5, rows);
    if (abs(p.y - fall_y) < 0.3) {
        let n = i32(D(2));
        for (var j = 0; j < 32; j++) {
            if (j >= n) { break; }
            let x = D(GB_FALL + j) * GB_DX;
            let lift = f32(j % 5) * 0.012;
            o = un(o, U2(sd_sphere(p - vec3<f32>(x, fall_y + lift, 0.05), GB_R), 4.0));
        }
    } else {
        o = un(o, U2(abs(p.y - fall_y) - 0.25, 0.0));
    }
    // The bins: dividers, the balls piled in each, the law's mark.
    if (p.y < GB_H + 0.1) {
        let k = clamp(round(p.x / GB_DX + rows * 0.5), 0.0, rows);
        let cx = (k - rows * 0.5) * GB_DX;
        let q = p - vec3<f32>(cx, 0.0, 0.0);
        let wall_x = abs(q.x) - GB_DX * 0.5;
        let wall = max(max(abs(wall_x) - 0.008, abs(p.y - GB_H * 0.5) - GB_H * 0.5), abs(p.z - 0.02) - 0.09);
        o = un(o, U2(wall, 13.0));
        let h = D(GB_BINS + i32(k)) * GB_H;
        if (h > 0.001) {
            // Balls in a lattice, cut to the pile's height and the bin's width.
            let cell = GB_R * 2.0;
            let lx = (fract(q.x / cell + 0.5) - 0.5) * cell;
            let ly = (fract(p.y / cell) - 0.5) * cell;
            let ball = length(vec3<f32>(lx, ly, p.z - 0.04)) - GB_R * 0.95;
            let pile = sd_box(q - vec3<f32>(0.0, h * 0.5, 0.04), vec3<f32>(GB_DX * 0.5 - 0.012, h * 0.5, GB_R));
            o = un(o, U2(max(ball, pile), 4.0));
        }
        let law = D(GB_LAW + i32(k)) * GB_H;
        let mark = sd_box(q - vec3<f32>(0.0, law, 0.1), vec3<f32>(GB_DX * 0.45, 0.006, 0.006));
        o = un(o, U2(mark, 8.0));
        // No nearer than the next bin's edge.
        o.x = min(o.x, max(GB_DX * 0.5 - abs(q.x), 0.0) + 0.02);
    }
    return o;
}

fn vol_galton(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_galton(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
