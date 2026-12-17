// A cell fed through its membrane, RC_UM world units a µm: round (D(1) = 1), a
// ball of radius D(0) µm with its front half cut away; or flat (D(1) = 0), a
// sheet 2 µm thick and 2 D(0) µm wide. Carriers (gold) stud the membrane at
// one density a µm² and the things that use what comes in (red) fill the
// inside at one density a µm³, so their numbers grow as the surface and the
// volume do. A green ring on the floor at D(2) µm: the largest ball that is
// fed.

const RC_UM: f32 = 0.04;
const RC_CARRIER: f32 = 0.085;
const RC_USER: f32 = 0.13;

fn rc_users(p: vec3<f32>) -> vec2<f32> {
    let cell = floor(p / RC_USER);
    let mid = (cell + 0.5) * RC_USER + (hash3(cell) - 0.5) * RC_USER * 0.3;
    let dir = normalize(hash3(cell + 4.0) - 0.5);
    var o = U2(sd_capsule(p - mid, -dir * 0.025, dir * 0.025, 0.018), 20.0);
    let inner = RC_USER * 0.5 - max(max(abs(p.x - (cell.x + 0.5) * RC_USER), abs(p.y - (cell.y + 0.5) * RC_USER)), abs(p.z - (cell.z + 0.5) * RC_USER));
    o.x = min(o.x, max(inner, 0.0) + 0.02);
    return o;
}

fn rc_carriers(p: vec3<f32>, surface: f32, n: vec3<f32>) -> vec2<f32> {
    // The lattice place nearest p, pushed onto the surface: a knob there.
    let cell = round(p / RC_CARRIER);
    let c = cell * RC_CARRIER + (hash3(cell) - 0.5) * RC_CARRIER * 0.5;
    let on = c - n * dot(c - p, n) - n * surface;
    return U2(sd_sphere(p - on, 0.016), 2.0);
}

fn map_roundcell(p: vec3<f32>) -> vec2<f32> {
    let r = D(0) * RC_UM;
    let lift = select(0.04 + 1.0 * RC_UM, r + 0.03, D(1) > 0.5);
    var o = U2(p.y + lift, 0.0);
    // The largest fed ball's ring on the floor.
    let rf = D(2) * RC_UM;
    o = un(o, U2(length(vec2<f32>(length(p.xz) - rf, p.y + lift)) - 0.012, 9.0));
    if (D(1) > 0.5) {
        let d = length(p) - r;
        let wall = max(abs(d) - 0.012, p.z);
        o = un(o, U2(wall, 6.0));
        if (abs(d) < 0.05 && p.z < 0.0) {
            let n = normalize(p);
            var c = rc_carriers(p, d, n);
            o = un(o, c);
        }
        if (d < -0.02 && p.z < 0.0) {
            o = un(o, rc_users(p));
        } else {
            o.x = min(o.x, max(d + 0.02, p.z) + 0.01);
        }
    } else {
        let half = vec3<f32>(r, 1.0 * RC_UM, r * 0.6);
        let slab = sd_box(p, half);
        o = un(o, U2(max(abs(slab) - 0.012, p.z), 6.0));
        if (abs(abs(p.y) - half.y) < 0.05 && abs(p.x) < r && abs(p.z) < half.z) {
            let n = vec3<f32>(0.0, sign(p.y), 0.0);
            o = un(o, rc_carriers(p, abs(p.y) - half.y, n));
        }
        if (slab < -0.02 && p.z < 0.0) {
            o = un(o, rc_users(p));
        } else {
            o.x = min(o.x, max(slab, p.z) + 0.03);
        }
    }
    return o;
}

fn vol_roundcell(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_roundcell(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
