// Scene 11: finale. A room-filling relay computer: two long racks of
// relays and lamps, flickering through their work twice a beat while the
// camera pulls back down the aisle; on the last bar's downbeat everything
// stops, and every lamp holds lit.

var<private> r11_step: f32;
var<private> r11_done: f32;
var<private> r11_k: f32;

fn map_11(p: vec3<f32>) -> vec2<f32> {
    // the floor and the ceiling
    var res = U2(p.y, 2.0);
    res = un(res, U2(3.0 - p.y, 6.0));
    let s = sign(p.x);
    let ax = abs(p.x);
    let bound = max(abs(ax - 1.55) - 0.35, abs(p.y - 1.3) - 1.3);
    if (bound > 0.1 || p.z > 0.5 || p.z < -60.0) { return un(res, U2(max(bound, max(p.z - 0.5, -60.0 - p.z)), 2.0)); }
    // the rack frame: grey uprights every 2.5, a cast iron cabinet back
    res = un(res, U2(sd_box(vec3<f32>(ax - 1.75, p.y - 1.3, p.z + 30.0), vec3<f32>(0.1, 1.3, 30.5)), 13.0));
    let zu = p.z - (floor(p.z / 2.5) + 0.5) * 2.5;
    res = un(res, U2(sd_box(vec3<f32>(ax - 1.45, p.y - 1.3, zu), vec3<f32>(0.2, 1.3, 0.05)), 6.0));
    // the cells: rows of relays and rows of lamps, 0.25 apart
    let cz = floor(p.z / 0.25);
    let cy = clamp(floor(p.y / 0.25), 1.0, 9.0);
    let q = vec3<f32>(ax - 1.55, p.y - (cy + 0.5) * 0.25, p.z - (cz + 0.5) * 0.25);
    let lamp_row = (i32(cy) % 2) == 0;
    let h = hash(vec3<f32>(cz, cy, s + r11_step));
    let on = r11_done > 0.5 || h > mix(0.6, 0.15, r11_k);
    if (lamp_row) {
        res = un(res, U2(length(q + vec3<f32>(0.07, 0.0, 0.0)) - 0.075, select(4.0, 8.0, on)));
        res = un(res, U2(sd_torus(vec3<f32>(q.y, q.x + 0.02, q.z), 0.085, 0.012), 7.0));
    } else {
        // a relay: copper coil along x, an armature at its front
        res = un(res, U2(sd_cyl(vec3<f32>(q.y, q.x - 0.0, q.z), 0.06, 0.08), 5.0));
        let a = select(0.3, 0.0, on);
        let ar = rot2(a) * vec2<f32>(q.x + 0.09, q.y - 0.08);
        res = un(res, U2(sd_box(vec3<f32>(ar.x, ar.y + 0.08, q.z), vec3<f32>(0.008, 0.08, 0.05)), 11.0));
        res = un(res, U2(sd_box(vec3<f32>(q.x - 0.0, q.y - 0.09, q.z), vec3<f32>(0.08, 0.008, 0.04)), 0.0));
    }
    return res;
}

fn look_11() -> Look {
    let stop = max(LEN - 1.92, 1.0);
    r11_done = select(0.0, 1.0, T >= stop);
    r11_step = floor(min(T, stop) * 125.0 / 60.0 * 2.0);
    let k = clamp(T / stop, 0.0, 1.0);
    r11_k = k;
    let z = mix(-24.0, -1.5, 1.0 - (1.0 - k) * (1.0 - k));
    var l = r00_look(vec3<f32>(0.25 * sin(k * 3.0), 1.45, z), vec3<f32>(0.0, 1.25, z - 6.0));
    l.fov = 1.0;
    // a key down the aisle from behind the camera, a lighter room
    l.key = normalize(vec3<f32>(0.15, 0.55, 0.8));
    l.key_col = vec3<f32>(1.0, 0.95, 0.85) * 1.5;
    l.top = vec3<f32>(0.32, 0.3, 0.27);
    l.bottom = vec3<f32>(0.12, 0.1, 0.08);
    return l;
}
