// A patch of retina at the back of the eye, magnified: the pigment layer above,
// three cones hanging from it (short, middle, long), each an outer segment of
// stacked disc membranes, its inner segment, its cell body, and its fibre down
// to the eye's nerve. The light comes in from below, as the eye's light does,
// through the fibres to the discs: its colour D(0..3) (sRGB, of the
// wavelength), its strength D(3) (0 to 1). Cone k's discs glow as strongly as
// its pigment catches that light, D(4 + k) (its catch times the strength); it
// is there when D(7 + k) is 1 (dim and bare when taken away). Its fibre holds
// D(10 + k) spikes, at D(16 + 40 k + i), shares of the way down it: this half
// second's spikes where they fell.
// Cone k's ink is D(136 + 3k .. 139 + 3k).
// Nothing here moves with time: only the model's numbers move it, through D.

const RT_TOP: f32 = 1.25;
const RT_OS_FOOT: f32 = 0.62;
const RT_DISC: f32 = 0.06;
const RT_FIBRE_TOP: f32 = -0.12;
const RT_FIBRE_FOOT: f32 = -1.25;

fn rt_x(k: i32) -> f32 { return (f32(k) - 1.0) * 0.95; }

// Cone k's ink (sRGB), the flat picture's: D(136 + 3 k .. 139 + 3 k).
fn rt_ink(k: i32) -> vec3<f32> {
    return vec3<f32>(D(136 + 3 * k), D(137 + 3 * k), D(138 + 3 * k));
}

// Cone k, its local x at q.x = 0.
fn rt_cone(q: vec3<f32>, k: i32) -> vec2<f32> {
    let here = D(7 + k) > 0.5;
    // Far from this cone: only as near as its column.
    let col = length(q.xz) - 0.3;
    if (col > 0.05) { return U2(col, 0.0); }
    // The outer segment: discs stacked up to the pigment, tapering toward it.
    let y = clamp(q.y, RT_OS_FOOT, RT_TOP - 0.03);
    let r = 0.07 + 0.14 * (RT_TOP - y) / (RT_TOP - RT_OS_FOOT);
    let cell = q.y - RT_OS_FOOT;
    let yy = cell - RT_DISC * (floor(cell / RT_DISC) + 0.5);
    var disc = sd_cyl(vec3<f32>(q.x, yy, q.z), r, 0.011) - 0.006;
    disc = max(disc, max(RT_OS_FOOT - q.y, q.y - RT_TOP + 0.02));
    var o = U2(disc, select(13.0, 14.0, here));
    // A spine along the stack holds the discs together.
    o = un(o, U2(sd_capsule(q, vec3<f32>(0.0, RT_OS_FOOT, 0.0), vec3<f32>(0.0, RT_TOP - 0.02, 0.0), 0.022), 11.0));
    // The inner segment, full of mitochondria, and the cell body with its nucleus.
    let inner = (length((q - vec3<f32>(0.0, 0.36, 0.0)) / vec3<f32>(0.2, 0.24, 0.2)) - 1.0) * 0.2;
    o = un(o, U2(smin(inner, sd_capsule(q, vec3<f32>(0.0, 0.1, 0.0), vec3<f32>(0.0, 0.58, 0.0), 0.05), 0.06), 12.0));
    o = un(o, U2(sd_sphere(q - vec3<f32>(0.0, 0.0, 0.0), 0.13), 11.0));
    // Its fibre, and the spikes on it.
    o = un(o, U2(sd_capsule(q, vec3<f32>(0.0, RT_FIBRE_TOP, 0.0), vec3<f32>(0.0, RT_FIBRE_FOOT, 0.0), 0.022), select(13.0, 12.0, here)));
    if (here && q.y < RT_FIBRE_TOP + 0.08 && length(q.xz) < 0.12) {
        let n = i32(D(10 + k));
        for (var i = 0; i < 40; i++) {
            if (i >= n) { break; }
            let t = D(16 + 40 * k + i);
            let c = vec3<f32>(0.0, mix(RT_FIBRE_TOP, RT_FIBRE_FOOT, t), 0.0);
            o = un(o, U2(sd_sphere(q - c, 0.045), 14.0));
        }
    }
    return o;
}

fn map_retina(p: vec3<f32>) -> vec2<f32> {
    // The pigment layer the outer segments reach into.
    var o = U2(sd_rbox(p - vec3<f32>(0.0, RT_TOP + 0.12, 0.0), vec3<f32>(1.6, 0.12, 0.55), 0.04), 21.0);
    for (var k = 0; k < 3; k++) {
        o = un(o, rt_cone(p - vec3<f32>(rt_x(k), 0.0, 0.0), k));
    }
    return o;
}

// The light coming up through the patch: a faint column in its own colour.
fn vol_retina(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let lo = vec3<f32>(-1.55, RT_FIBRE_FOOT - 0.1, -0.45);
    let hi = vec3<f32>(1.55, RT_TOP, 0.45);
    let inv = 1.0 / rd;
    let t0 = (lo - ro) * inv;
    let t1 = (hi - ro) * inv;
    let near = max(max(min(t0.x, t1.x), min(t0.y, t1.y)), min(t0.z, t1.z));
    let far = min(min(max(t0.x, t1.x), max(t0.y, t1.y)), max(t0.z, t1.z));
    let a = max(near, 0.0);
    let b = min(far, tmax);
    if (b <= a) { return vec4<f32>(0.0); }
    // Soft at its sides: brightest down the middle of the patch, fading to its edges.
    let mid = ro + rd * (0.5 * (a + b));
    let soft = smoothstep(1.55, 0.6, abs(mid.x)) * smoothstep(0.45, 0.05, abs(mid.z));
    let l = (b - a) * soft;
    let light = lin(vec3<f32>(D(0), D(1), D(2))) * D(3);
    let alpha = 1.0 - exp(-0.03 * l * D(3));
    return vec4<f32>(light * 0.07 * l, alpha);
}

// The discs glow as their pigment catches the light; a spike in its cone's ink.
fn paint_retina(p: vec3<f32>) -> vec3<f32> {
    let k = i32(clamp(round(p.x / 0.95 + 1.0), 0.0, 2.0));
    let ink = lin(rt_ink(k));
    if (p.y < RT_FIBRE_TOP + 0.05) { return ink * 1.6; }
    return ink * (0.04 + 1.4 * D(4 + k));
}
