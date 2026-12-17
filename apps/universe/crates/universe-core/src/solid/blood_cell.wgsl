// A red blood cell in a dish of its bath. D(0) its volume over its volume
// as it was put in the bath (1: the biconcave disc; above 1 it rounds toward the sphere of the same membrane,
// reached at 1.67; below 1 it flattens and its rim puckers into spikes as it
// loses water). Solute on a lattice of places inside and out, each place
// filled by its lot against D(1) inside the cell and D(2) in the bath (the
// solute's crowding on that side, from the model's counts; those inside are
// hidden by the cell, their count is its label).

const BC_TILT: f32 = 0.55;

fn bc_shape(p0: vec3<f32>) -> f32 {
    // Tilted a little toward the eye, so its dimple shows.
    let r = rot2(-BC_TILT);
    let p = vec3<f32>(p0.x, (r * p0.yz).x, (r * p0.yz).y);
    let v = D(0);
    let round_ = clamp((v - 1.0) / 0.67, 0.0, 1.0);
    let lose = clamp(1.0 - v, 0.0, 0.8);
    // The disc: half thickness by radius (diameter 2 here, about 7.8 µm).
    let rr = length(p.xz);
    let x2 = min(rr * rr, 1.0);
    let half = sqrt(1.0 - x2) * (0.12 + 0.95 * x2 - 0.62 * x2 * x2) * (1.0 - 0.55 * lose);
    var disc = max(abs(p.y) - half, rr - 1.0) * 0.6;
    disc = smin(disc, sd_torus(p, 0.86, 0.16 * (1.0 - 0.55 * lose) + 0.02), 0.12);
    // Spikes round the rim as it shrinks.
    if (lose > 0.02) {
        let a = atan2(p.z, p.x);
        let k = round(a / (TAU / 14.0)) * (TAU / 14.0);
        let tip = vec3<f32>(cos(k), 0.0, sin(k)) * (1.0 + 0.1 * lose);
        disc = smin(disc, sd_sphere(p - tip, 0.05 + 0.1 * lose), 0.06);
    }
    let ball = length(p) - 0.84;
    return mix(disc, ball, round_);
}

fn map_blood_cell(p: vec3<f32>) -> vec2<f32> {
    // The dish: its floor and rim.
    var o = U2(p.y + 0.55, 0.0);
    o = un(o, U2(sd_torus(p - vec3<f32>(0.0, -0.5, 0.0), 2.7, 0.06), 13.0));
    let b = length(p) - 1.3;
    let body = select(b, bc_shape(p), b < 0.1);
    o = un(o, U2(body, 20.0));
    // Near the cell, only the cell: its own shade is not darkened by the places about.
    if (body < 0.15) { return o; }
    // The solute in the bath: places on a lattice, each filled by its lot against D(2).
    let lo = vec3<f32>(-2.4, -0.48, -1.6);
    let hi = vec3<f32>(2.4, 0.72, 1.6);
    let outside = sd_box(p - (lo + hi) * 0.5, (hi - lo) * 0.5);
    if (outside > 0.05) { return un(o, U2(outside, 0.0)); }
    let gap = 0.15;
    let cell = floor((p - lo) / gap);
    let mid = lo + (cell + 0.5) * gap;
    let to_edge = gap * 0.5 - max(max(abs(p.x - mid.x), abs(p.y - mid.y)), abs(p.z - mid.z));
    var m = U2(max(to_edge, 0.0) + 0.05, 0.0);
    let at = mid;
    let wall = bc_shape(at);
    let lot = hash(cell + vec3<f32>(2.0, 7.0, 3.0));
    let crowd = D(2);
    if (wall > 0.2 && lot < crowd && outside < 0.0) {
        m = un(m, U2(sd_sphere(p - at, 0.022), 4.0));
    }
    return un(o, m);
}

fn vol_blood_cell(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_blood_cell(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
