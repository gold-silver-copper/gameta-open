// An axon along x, AX_N pieces from AX_X0 (piece i centred at AX_X0 + (i + 0.5)
// AX_DX), its radius D(1); the patch that fires is the cell body at its left
// end, voltage D(0). Each piece's voltage D(AX_V + i), mV, lights its stretch of
// membrane from cool (−80 mV) through white to hot (+50 mV); its channels stand
// in a ring round it, Na⁺ on even pieces, K⁺ on odd, glowing in their ion's
// colour as open as the piece's m³h (D(AX_NA + i)) or n⁴ (D(AX_K + i)). Above,
// the voltage along the axon, piece for piece, as a glowing line, with the
// 0 mV level; a tick under the axon every centimetre.

const AX_N: i32 = 120;
const AX_DX: f32 = 0.05;
const AX_X0: f32 = -3.0;
const AX_V: i32 = 16;
const AX_NA: i32 = 136;
const AX_K: i32 = 256;
const AX_PLOT: f32 = 0.55;

fn ax_heat(t: f32) -> vec3<f32> {
    let c = lin(vec3<f32>(0.44, 0.73, 1.0));
    let w = lin(vec3<f32>(0.95, 0.95, 0.9));
    let h = lin(vec3<f32>(1.0, 0.40, 0.36));
    return select(mix(w, h, t * 2.0 - 1.0), mix(c, w, t * 2.0), t < 0.5);
}

fn ax_v(i: i32) -> f32 { return D(AX_V + clamp(i, 0, AX_N - 1)); }

// Height of the voltage line over the axon at voltage v.
fn ax_y(v: f32) -> f32 { return D(1) + AX_PLOT + clamp((v + 80.0) / 130.0, -0.1, 1.2) * 0.9; }

fn ax_piece(x: f32) -> i32 { return clamp(i32(floor((x - AX_X0) / AX_DX)), 0, AX_N - 1); }

fn map_axon(p: vec3<f32>) -> vec2<f32> {
    let r = D(1);
    let x1 = AX_X0 + f32(AX_N) * AX_DX;
    var o = U2(p.y + r + 0.5, 0.0);
    // The axon and its cell body.
    let tube = sd_capsule(p, vec3<f32>(AX_X0, 0.0, 0.0), vec3<f32>(x1, 0.0, 0.0), r);
    let soma = sd_sphere(p - vec3<f32>(AX_X0 - 0.3, 0.0, 0.0), r + 0.2);
    o = un(o, U2(smin(tube, soma, 0.15), 14.0));
    // The channels in rings round each piece.
    if (tube < 0.06 && p.x > AX_X0 && p.x < x1) {
        let j = clamp(round((p.x - AX_X0) / AX_DX - 0.5), 0.0, f32(AX_N - 1));
        let a = atan2(p.z, p.y);
        let k = round(a / (TAU / 8.0) + select(0.0, 0.5, i32(j) % 2 == 1));
        let ak = (k - select(0.0, 0.5, i32(j) % 2 == 1)) * (TAU / 8.0);
        let c = vec3<f32>(AX_X0 + (j + 0.5) * AX_DX, cos(ak) * r, sin(ak) * r);
        o = un(o, U2(sd_sphere(p - c, 0.02), 17.0));
    }
    // The voltage along it, above, and its 0 mV level.
    if (p.y > r + AX_PLOT - 0.3 && abs(p.z) < 0.4) {
        let i = ax_piece(p.x);
        var d = 1e3;
        for (var k = -1; k <= 1; k++) {
            let a = i + k;
            let b = a + 1;
            if (a >= 0 && b < AX_N) {
                let pa = vec3<f32>(AX_X0 + (f32(a) + 0.5) * AX_DX, ax_y(ax_v(a)), 0.0);
                let pb = vec3<f32>(AX_X0 + (f32(b) + 0.5) * AX_DX, ax_y(ax_v(b)), 0.0);
                d = min(d, sd_capsule(p, pa, pb, 0.014));
            }
        }
        o = un(o, U2(d, 18.0));
        let zero = sd_box(p - vec3<f32>(0.0, ax_y(0.0), -0.02), vec3<f32>(3.0, 0.004, 0.004));
        o = un(o, U2(zero, 13.0));
    } else if (p.y > r + 0.1) {
        o = un(o, U2(max(r + AX_PLOT - 0.3 - p.y, abs(p.z) - 0.4) + 0.01, 0.0));
    }
    // A tick every centimetre, under the axon.
    let tx = clamp(round((p.x - AX_X0) / 1.0), 0.0, 6.0) + AX_X0;
    o = un(o, U2(sd_box(p - vec3<f32>(tx, -r - 0.16, 0.0), vec3<f32>(0.006, 0.05, 0.006)), 13.0));
    o = un(o, U2(sd_box(p - vec3<f32>(0.0, -r - 0.2, 0.0), vec3<f32>(3.0, 0.006, 0.006)), 13.0));
    return o;
}

fn vol_axon(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }

// The membrane lit by its piece's voltage; a channel by its gate, in its ion's colour.
fn paint_axon(p: vec3<f32>) -> vec3<f32> {
    let r = D(1);
    if (p.x < AX_X0) {
        return ax_heat(clamp((D(0) + 80.0) / 130.0, 0.0, 1.0)) * 0.7;
    }
    let i = ax_piece(p.x);
    let t = clamp((ax_v(i) + 80.0) / 130.0, 0.0, 1.0);
    if (length(p.yz) < r + 0.004) {
        return ax_heat(t) * (0.12 + 0.9 * t * t);
    }
    let j = clamp(i32(round((p.x - AX_X0) / AX_DX - 0.5)), 0, AX_N - 1);
    if (j % 2 == 0) {
        return lin(vec3<f32>(1.0, 0.62, 0.42)) * D(AX_NA + j) * 6.0;
    }
    return lin(vec3<f32>(0.45, 0.87, 0.56)) * D(AX_K + j) * 4.0;
}
