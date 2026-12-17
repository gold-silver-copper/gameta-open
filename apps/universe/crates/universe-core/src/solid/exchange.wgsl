// Two blood vessels side by side along x, touching along their whole length,
// cut open along the top so the blood shows: the warm stream's (behind, z < 0)
// flowing toward +x, the cold stream's (in front) toward −x when D(1) is 1
// (opposite ways) or +x when it is 0. Each of their EX_N stretches of blood lit
// by its warmth, D(16 + i) and D(16 + EX_N + i) (0 cold, 1 warm), from blue
// through white to red. Red cells drift along each stream its own way, a wall's
// length for each unit of the model's time (D(2), that time's fraction), with
// chevrons over the blood pointing the same way. Over every fourth stretch,
// above the shared wall, a glowing arrow for the heat crossing it there: from
// the warmer stream to the colder, as large as their difference there.

const EX_N: i32 = 40;
const EX_L: f32 = 2.4;
const EX_R: f32 = 0.22;
const EX_WALL: f32 = 0.03;
const EX_Y: f32 = 0.23;
const EX_CELLS: f32 = 0.4;

fn ex_stretch(x: f32) -> i32 { return clamp(i32(floor((x + EX_L) / (2.0 * EX_L) * f32(EX_N))), 0, EX_N - 1); }

// The way stream `s` flows along x.
fn ex_dir(s: i32) -> f32 { return select(1.0, select(1.0, -1.0, D(1) > 0.5), s == 1); }

fn map_exchange(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y, 0.0);
    for (var s = 0; s < 2; s++) {
        let z = select(-EX_R, EX_R, s == 1);
        let c = vec3<f32>(0.0, EX_Y, z);
        let a = c - vec3<f32>(EX_L, 0.0, 0.0);
        let b = c + vec3<f32>(EX_L, 0.0, 0.0);
        let outer = sd_capsule(p, a, b, EX_R - 0.004);
        let inner = sd_capsule(p, a, b, EX_R - 0.004 - EX_WALL);
        let top = p.y - (EX_Y + 0.05);
        o = un(o, U2(max(max(outer, -inner), top), 6.0));
        // The blood, filled to just over the middle.
        o = un(o, U2(max(inner, p.y - (EX_Y + 0.02)), 14.0));
        // Red cells on the blood, a row along the vessel, moving with the stream.
        let dir = ex_dir(s);
        let shift = dir * D(2) * 2.0 * EX_L;
        let k = round((p.x - shift) / EX_CELLS);
        let cx = shift + k * EX_CELLS;
        if (abs(cx) < EX_L - 0.1) {
            let wob = (hash(vec3<f32>(k, f32(s), 3.0)) - 0.5) * 0.14;
            let q = p - vec3<f32>(cx, EX_Y + 0.022, z + wob);
            let disc = max(length(q.xz) - 0.045, abs(q.y) - 0.009) - 0.004;
            o = un(o, U2(disc, 20.0));
        }
        // Chevrons every 0.8 just over the blood, pointing the way it flows.
        let kc = clamp(round((p.x - 0.4) / 0.8), -3.0, 2.0) * 0.8 + 0.4;
        var q = p - vec3<f32>(kc, EX_Y + 0.075, z);
        q.x *= dir;
        let v = q.x + abs(q.z) * 0.9;
        let chevron = max(sd_box(vec3<f32>(v, q.y, q.z), vec3<f32>(0.02, 0.01, 0.1)), abs(q.z) - 0.1);
        o = un(o, U2(chevron * 0.7, 13.0));
    }
    // The heat's arrows over the shared wall: stretch 2 + 4j, j = 0..9.
    let w = 2.0 * EX_L / f32(EX_N);
    let x0 = -EX_L + 2.5 * w;
    let j = clamp(round((p.x - x0) / (4.0 * w)), 0.0, 9.0);
    let i = 2 + 4 * i32(j);
    let d = D(16 + i) - D(16 + EX_N + i);
    if (abs(d) > 0.01) {
        var q = p - vec3<f32>(x0 + j * 4.0 * w, EX_Y + 0.26, 0.0);
        q.z *= sign(d);
        let r = 0.02 + 0.14 * abs(d);
        let shaft = sd_capsule(q, vec3<f32>(0.0, 0.0, -0.2), vec3<f32>(0.0, 0.0, 0.0), r * 0.4);
        let t = clamp(q.z / (2.5 * r), 0.0, 1.0);
        let head = max(length(q.xy) - r * (1.0 - t), max(-q.z, q.z - 2.5 * r)) * 0.7;
        o = un(o, U2(min(shaft, head), 18.0));
    }
    return o;
}

fn vol_exchange(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
// Each stretch's warmth: cold blue, through white, to warm red.
fn paint_exchange(p: vec3<f32>) -> vec3<f32> {
    let i = ex_stretch(p.x);
    let t = clamp(select(D(16 + i), D(16 + EX_N + i), p.z > 0.0), 0.0, 1.0);
    let c = lin(vec3<f32>(0.44, 0.73, 1.0));
    let w = lin(vec3<f32>(0.95, 0.95, 0.9));
    let h = lin(vec3<f32>(1.0, 0.40, 0.36));
    return select(mix(w, h, t * 2.0 - 1.0), mix(c, w, t * 2.0), t < 0.5) * 0.75;
}
