// Scene 11 (gravitation): two black holes spiralling in. V0 is the chirp:
// its phase counts gravitational-wave cycles (two a orbit, so the orbit
// angle is pi * phase, slowed for the eye), param the separation (1 far ..
// 0 merged), amp the wave's strength. Each hole is a shadow 2.6 r_s wide
// with a thin photon ring, bending the starlight behind it by 2 r_s / b.
// Below them a sheet of space ripples with the waves they send out: a
// two-armed spiral, h ~ cos(2 pi phase(t - r/c) - 2 phi). After the
// merger and ring-down, in the last bars, a laser interferometer: an L of
// vacuum tubes whose arms stretch and squeeze, x against z, as h passes.

const S11_SLOW: f32 = 25.0;   // the wave's cycles slowed for the eye
const S11_C: f32 = 3.0;       // its speed, world units a second
const S11_Y: f32 = -1.3;      // the sheet's rest height
const S11_HY: f32 = 0.35;     // the holes' plane

fn s11_ligo() -> bool { return T > max(LEN - 6.0, 21.5); }
fn s11_cycles() -> f32 { return V0().z / S11_SLOW; }
fn s11_lambda() -> f32 { return S11_C / max(V0().x / S11_SLOW, 0.5); }
fn s11_merged() -> bool { return V0().w < 0.02; }
// The two holes' centres (the same point once merged) and shadow radius.
fn s11_hole(i: i32) -> vec3<f32> {
    let a = PI * s11_cycles();
    let sep = select(0.4 + 2.2 * clamp(V0().w, 0.0, 1.0), 0.0, s11_merged());
    let sg = select(-1.0, 1.0, i == 0);
    return vec3<f32>(cos(a) * sg, 0.0, sin(a) * sg) * sep * 0.5 + vec3<f32>(0.0, S11_HY, 0.0);
}
fn s11_rad() -> f32 { return select(0.22, 0.34, s11_merged()); }

// The wave's strain on the sheet at (x, z).
fn s11_strain(x: vec2<f32>) -> f32 {
    let amp = clamp(V0().y, 0.0, 1.0);
    let lam = s11_lambda();
    let a = 0.2 * amp * min(1.0, lam / 0.9);
    if (s11_ligo()) {
        // far away: the spiral's arms arrive as nearly plane waves
        return a * 0.5 * cos(TAU * (s11_cycles() - (x.x + x.y) * 0.7071 / lam));
    }
    let r = length(x);
    let phi = atan2(x.y, x.x);
    let h = cos(TAU * (s11_cycles() - r / lam) - 2.0 * phi);
    return a * h * smoothstep(0.3, 1.6, r) / sqrt(1.0 + 0.25 * r);
}

fn s11_height(x: vec2<f32>) -> f32 {
    var y = S11_Y + s11_strain(x);
    if (!s11_ligo()) {
        // the wells under the masses, as on the classroom rubber sheet
        let m = select(1.0, 2.0, s11_merged());
        for (var i = 0; i < 2; i++) {
            let c = s11_hole(i).xz;
            let d = x - c;
            y -= 0.25 * m * 0.5 / sqrt(dot(d, d) + 0.35);
        }
    }
    return y;
}

// The interferometer's strain: x stretched while z squeezes.
fn s11_h() -> f32 {
    // (exaggerated by ~10^20, and held up as the ring-down fades)
    return 0.12 * clamp(V0().y * 3.0, 0.0, 1.0) * cos(TAU * s11_cycles());
}

fn s11_arm(q: vec3<f32>, len: f32) -> vec2<f32> {
    // a vacuum tube along x from 0 to len, on piers, with flanges
    let bound = sd_box(q - vec3<f32>(len * 0.5, 0.2, 0.0), vec3<f32>(len * 0.5 + 0.5, 0.5, 0.5));
    if (bound > 0.3) { return U2(bound, 2.0); }
    let c = q - vec3<f32>(0.0, 0.3, 0.0);
    var r = U2(max(length(c.yz) - 0.1, abs(c.x - len * 0.5) - len * 0.5), 0.0);
    let k = c.x - 0.45 * round(c.x / 0.45);
    r = un(r, U2(max(max(length(c.yz) - 0.13, abs(k) - 0.02), abs(c.x - len * 0.5) - len * 0.5), 0.0));
    let pk = c.x - 0.9 * round(c.x / 0.9);
    r = un(r, U2(max(sd_box(vec3<f32>(pk, c.y + 0.2, c.z), vec3<f32>(0.04, 0.2, 0.05)), abs(c.x - len * 0.5) - len * 0.5), 6.0));
    // the end station
    r = un(r, U2(sd_rbox(q - vec3<f32>(len + 0.3, 0.3, 0.0), vec3<f32>(0.3, 0.3, 0.3), 0.03), 4.0));
    return r;
}

fn map_11(p: vec3<f32>) -> vec2<f32> {
    // the sheet of space (the heightfield is bounded and its slope kept
    // under ~2, so the step is scaled)
    var r = U2(p.y - S11_Y - 0.25, 2.0);
    if (r.x < 0.3) {
        r = U2((p.y - s11_height(p.xz)) * 0.45, 2.0);
    }
    if (s11_ligo()) {
        let h = s11_h();
        let base = p - vec3<f32>(0.0, S11_Y, 0.0);
        r = un(r, s11_arm(base, 5.0 * (1.0 + h)));
        r = un(r, s11_arm(vec3<f32>(base.z, base.y, base.x), 5.0 * (1.0 - h)));
        // the corner station with the laser and the detector
        r = un(r, U2(sd_rbox(base - vec3<f32>(0.0, 0.35, 0.0), vec3<f32>(0.45, 0.35, 0.45), 0.04), 4.0));
        r = un(r, U2(sd_rbox(base - vec3<f32>(0.0, 0.73, 0.0), vec3<f32>(0.3, 0.04, 0.3), 0.02), 6.0));
    }
    return r;
}

fn look_11() -> Look {
    var l: Look;
    if (s11_ligo()) {
        let k = clamp((T - max(LEN - 6.0, 21.5)) / 6.0, 0.0, 1.0);
        let eye = vec3<f32>(mix(-3.4, -2.6, k), mix(2.4, 1.8, k), mix(-2.2, -3.2, k));
        l = look_default(eye, vec3<f32>(2.0, S11_Y + 0.2, 2.0));
        l.key_col = vec3<f32>(0.55, 0.6, 0.75);
    } else {
        let k = clamp(T / 21.5, 0.0, 1.0);
        let a = T * 0.07 + 0.3;
        let d = mix(6.8, 4.2, k * k);
        let eye = vec3<f32>(d * sin(a), mix(1.6, 1.1, k), d * cos(a));
        l = look_default(eye, vec3<f32>(0.0, 0.0, 0.0));
        l.key_col = vec3<f32>(0.1, 0.11, 0.15);
    }
    l.top = vec3<f32>(0.0);
    l.bottom = vec3<f32>(0.0);
    l.key = normalize(vec3<f32>(0.4, 0.8, -0.5));
    return l;
}

// The sky: stars in three depths and a faint band of the galaxy.
fn s11_sky(d: vec3<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        let sc = 28.0 + 26.0 * f32(i);
        let q = d * sc;
        let id = floor(q);
        let h = hash(id + vec3<f32>(f32(i) * 17.0));
        if (h > 0.82) {
            let off = vec3<f32>(hash(id + vec3<f32>(1.3, 0.0, 0.0)), hash(id + vec3<f32>(0.0, 2.7, 0.0)), hash(id + vec3<f32>(0.0, 0.0, 5.1))) - 0.5;
            let dd = length(fract(q) - 0.5 - off * 0.6);
            let tint = mix(vec3<f32>(1.0, 0.75, 0.55), vec3<f32>(0.65, 0.8, 1.2), hash(id + vec3<f32>(9.0)));
            c += tint * exp(-dd * dd * 90.0) * (h - 0.82) * 14.0;
        }
    }
    let band = exp(-pow(dot(d, normalize(vec3<f32>(0.3, 1.0, 0.45))) * 3.0, 2.0));
    let cloud = 0.6 + 0.4 * sin(d.x * 23.0 + sin(d.z * 17.0) * 2.0) * sin(d.y * 19.0 + d.z * 11.0);
    c += vec3<f32>(0.07, 0.06, 0.1) * band * cloud;
    return c;
}

fn vol_11(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var col = vec3<f32>(0.0);
    var bent = rd;
    var ring = vec3<f32>(0.0);
    let ligo = s11_ligo();
    if (!ligo) {
        let rad = s11_rad();
        let n = select(2, 1, s11_merged());
        for (var i = 0; i < n; i++) {
            let c = s11_hole(i);
            let oc = c - ro;
            let tc = dot(oc, rd);
            if (tc > 0.0) {
                let perp = oc - rd * tc;
                let b = length(perp);
                if (b < rad) {
                    // the shadow: no light comes out of it
                    let th = tc - sqrt(rad * rad - b * b);
                    if (th < tmax) { return vec4<f32>(vec3<f32>(0.0), 1.0); }
                }
                // the photon ring, and the light bent toward the hole
                let rs = rad / 2.6;
                ring += vec3<f32>(1.3, 1.05, 0.85) * exp(-pow((b - rad) / 0.012, 2.0)) * 0.9;
                ring += vec3<f32>(0.5, 0.45, 0.6) * exp(-(b - rad) / 0.05) * 0.12;
                bent = normalize(bent + perp / max(b, 1e-3) * min(2.0 * rs / max(b, 1e-3), 1.2));
            }
        }
    }
    if (tmax > 59.0) {
        // nothing met: the bent sky, over the backdrop
        return vec4<f32>(s11_sky(bent) + ring, 1.0);
    }
    let p = ro + rd * tmax;
    if (abs(p.y - s11_height(p.xz)) < 0.08) {
        // the sheet's grid: lines glowing where the strain lifts or drops it
        let cell = 0.35;
        let g = abs(fract(p.xz / cell + 0.5) - 0.5) * cell;
        let dl = min(g.x, g.y);
        let w = 0.01 + tmax * 2.2 / u.res.y;
        let line = (1.0 - smoothstep(0.0, w, dl)) * min(1.0, 0.025 / w);
        let s = s11_strain(p.xz) / max(0.2 * clamp(V0().y, 0.05, 1.0), 1e-3);
        let tint = mix(vec3<f32>(0.25, 0.4, 1.0), mix(vec3<f32>(0.2, 1.0, 0.9), vec3<f32>(1.0, 0.35, 0.8), step(s, 0.0)), clamp(abs(s), 0.0, 1.0));
        let fade = exp(-tmax * 0.06);
        col += tint * line * fade * 1.1;
    }
    if (ligo) {
        // the detector's light: dark port brightening as the arms differ
        let c = vec3<f32>(0.0, S11_Y + 0.8, 0.0);
        let tc = dot(c - ro, rd);
        if (tc > 0.0 && tc < tmax + 0.1) {
            let d = length(ro + rd * tc - c);
            let h = s11_h();
            let out = sin(h * 15.0);
            col += vec3<f32>(2.0, 0.2, 0.1) * (0.05 + out * out) * 0.004 / (d * d + 0.002);
        }
    }
    return vec4<f32>(col + ring, 0.0);
}
