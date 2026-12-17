// A sensory ending (a capsule round the nerve's tip) pressed by a
// probe glowing as strongly as the stimulus D(1) (the log of its intensity
// over the log of 1000), its axon running right. Each spike of the current
// half second is a glowing ring on the axon, as far along as the time since
// it fired (the whole axon is one half second): D(2) of them, their moments
// D(16 + j) as shares of the window, and the time into it D(3). Behind, the
// last RC_ROWS half seconds as rows of ticks, D(48 + r) spikes in row r at
// D(64 + 40 r + j).

const RC_X0: f32 = -1.4;
const RC_L: f32 = 3.8;
const RC_ROWS: i32 = 12;

fn map_receptor(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.2, 0.0);
    // The ending's capsule of layers, and the axon from it.
    let e = p - vec3<f32>(RC_X0 - 0.35, 0.5, 0.0);
    let shells = length(e * vec3<f32>(0.7, 1.0, 1.0)) - 0.3;
    o = un(o, U2(shells * 0.7, 6.0));
    o = un(o, U2(sd_capsule(p, vec3<f32>(RC_X0 - 0.35, 0.5, 0.0), vec3<f32>(RC_X0 + RC_L, 0.5, 0.0), 0.05), 12.0));
    // The probe pressing on it.
    o = un(o, U2(sd_capsule(p, vec3<f32>(RC_X0 - 0.35, 0.8, 0.0), vec3<f32>(RC_X0 - 0.35, 1.6, 0.0), 0.05), 13.0));
    o = un(o, U2(sd_sphere(p - vec3<f32>(RC_X0 - 0.35, 0.8, 0.0), 0.08), 14.0));
    // The spikes of this half second along the axon.
    let n = i32(round(D(2)));
    let a = p - vec3<f32>(0.0, 0.5, 0.0);
    if (length(a.yz) < 0.3 && a.x > RC_X0 - 0.1 && a.x < RC_X0 + RC_L + 0.1) {
        for (var j = 0; j < 40; j++) {
            if (j >= n) { break; }
            let x = RC_X0 + (D(3) - D(16 + j)) * RC_L;
            let q = vec3<f32>(a.y, a.x - x, a.z);
            o = un(o, U2(sd_torus(q, 0.08, 0.025), 8.0));
        }
    }
    // The raster behind: a board, a row a half second, a tick a spike.
    let b = p - vec3<f32>(0.5, 1.15, -0.9);
    o = un(o, U2(sd_rbox(b, vec3<f32>(2.0, 0.95, 0.02), 0.01), 21.0));
    if (abs(b.x) < 1.9 && abs(b.y) < 0.9 && b.z < 0.1) {
        let r = clamp(round((0.8 - b.y) / 0.14), 0.0, f32(RC_ROWS - 1));
        let y = 0.8 - r * 0.14;
        let m = i32(round(D(48 + i32(r))));
        var d = 1e3;
        for (var j = 0; j < 40; j++) {
            if (j >= m) { break; }
            let x = -1.85 + D(64 + 40 * i32(r) + j) * 3.7;
            d = min(d, sd_box(b - vec3<f32>(x, y, 0.025), vec3<f32>(0.008, 0.05, 0.01)));
        }
        o = un(o, U2(d, 16.0));
        o = un(o, U2(sd_box(b - vec3<f32>(0.0, y, 0.022), vec3<f32>(1.85, 0.002, 0.004)), 13.0));
    }
    return o;
}

fn vol_receptor(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
// The probe's tip glows as strongly as the stimulus.
fn paint_receptor(p: vec3<f32>) -> vec3<f32> {
    return lin(vec3<f32>(1.0, 0.78, 0.35)) * (0.2 + 2.5 * clamp(D(1), 0.0, 1.0));
}
