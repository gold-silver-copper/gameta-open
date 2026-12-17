// The sky behind everything, and the cumulus raymarched in front of
// whatever the scene put at each pixel.

struct SOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_full(@builtin(vertex_index) v: u32) -> SOut {
    var o: SOut;
    // Depth 0 is infinitely far (reverse z).
    o.clip = fullscreen(v);
    o.ndc = o.clip.xy;
    return o;
}

fn view_ray(ndc: vec2<f32>) -> vec3<f32> {
    let t = u.right.w;
    return normalize(u.fwd.xyz + u.right.xyz * ndc.x * t + u.up.xyz * ndc.y * t / u.up.w);
}

@fragment
fn fs_sky(i: SOut) -> @location(0) vec4<f32> {
    let d = view_ray(i.ndc);
    var c = sky(d);
    let cs = dot(d, u.sun.xyz);
    let disc = smoothstep(0.99996, 0.99999, cs);
    c += u.sun_col.rgb * disc * 40.0 * step(0.0, d.y + 0.02);
    // Stars come out as the light goes (the owls' dusk).
    let night = clamp((1.0 - u.sun.w) / 0.6, 0.0, 1.0);
    if (night > 0.0 && d.y > 0.0) {
        let g = d * 420.0;
        let cell = floor(g);
        let h = hash3(cell);
        if (h > 0.9975) {
            let at = cell + 0.5 + (vec3<f32>(hash3(cell + 1.3), hash3(cell + 2.7), hash3(cell + 4.1)) - 0.5) * 0.6;
            let r = length(g - at);
            let twinkle = 0.7 + 0.3 * sin(u.cam.w * (2.0 + h * 40.0) + h * 900.0);
            let star = smoothstep(0.35, 0.0, r) * twinkle * (h - 0.9975) * 400.0;
            c += vec3<f32>(0.9, 0.93, 1.0) * star * night * smoothstep(0.0, 0.15, d.y) * 0.25;
        }
    }
    return vec4<f32>(c, 1.0);
}

@group(1) @binding(0) var scene_depth: texture_depth_2d;

const NEAR: f32 = 0.15;
const STEPS: i32 = 40;
const MAX_HITS: i32 = 16;
// A heap's bounding sphere and its twelve puffs.
const HEAP: i32 = 13;

fn cloud_density(p: vec3<f32>, hit: array<vec4<f32>, MAX_HITS>, n: i32) -> f32 {
    var s = 0.0;
    for (var k = 0; k < n; k++) {
        let c = hit[k];
        let q = (p - c.xyz) / c.w;
        s = max(s, 1.0 - dot(q, q));
    }
    // A flat base at the condensation level.
    let base = smoothstep(0.0, 25.0, p.y - u.wind.w);
    let w = p * 0.012 + vec3<f32>(u.cam.w * 0.02, 0.0, 0.0);
    let billow = noise3(w) * 0.55 + noise3(w * 2.3) * 0.3 + noise3(w * 5.1) * 0.15;
    return clamp((s * 1.25 - 0.35 + (billow - 0.5) * 0.9) * base, 0.0, 1.0);
}

// The sea of cloud: a lumpy height field over the whole world, with gaps.
fn deck_h(xz: vec2<f32>, fine: bool) -> f32 {
    let q = (xz + vec2<f32>(u.deck.w, u.deck.w * 0.3)) * 0.0006;
    var lump = fbm2(q) - 0.47;
    if (fine) {
        lump += (fbm2(q * 4.1 + vec2<f32>(3.1, 8.7)) - 0.47) * 0.45 + (fbm2(q * 13.0) - 0.47) * 0.15;
    }
    let cov = fbm2(q * 0.21 + vec2<f32>(7.0, 2.0));
    let cloud = smoothstep(0.98 - u.deck.z, 1.06 - u.deck.z, cov + lump * 0.25);
    return u.deck.x + u.deck.y * lump * 1.8 - (1.0 - cloud) * u.deck.y * 4.0;
}

// The deck along a ray: distance to its surface (or -1) and its colour.
fn deck_hit(o: vec3<f32>, d: vec3<f32>, far: f32, jitter: f32) -> vec4<f32> {
    if (u.deck.z <= 0.0 || d.y > -0.002) {
        return vec4<f32>(-1.0);
    }
    let top = u.deck.x + u.deck.y * 1.2;
    let bottom = u.deck.x - u.deck.y * 1.4;
    let ta = max((top - o.y) / d.y, 0.0);
    let tb = min((bottom - o.y) / d.y, min(far, 60000.0));
    if (tb <= ta) {
        return vec4<f32>(-1.0);
    }
    let n = 56;
    var prev = ta;
    var hit = -1.0;
    for (var k = 0; k <= n; k++) {
        let f = (f32(k) + jitter * select(1.0, 0.0, k == 0)) / f32(n);
        let t = mix(ta, tb, f * f * 0.6 + f * 0.4);
        let p = o + d * t;
        if (p.y < deck_h(p.xz, t < 9000.0)) {
            // Refine between the last step above and this one.
            var a = prev;
            var b = t;
            for (var r = 0; r < 5; r++) {
                let m = 0.5 * (a + b);
                let q = o + d * m;
                if (q.y < deck_h(q.xz, m < 9000.0)) { b = m; } else { a = m; }
            }
            hit = b;
            break;
        }
        prev = t;
    }
    if (hit < 0.0) {
        return vec4<f32>(-1.0);
    }
    let p = o + d * hit;
    let fine = hit < 9000.0;
    let e = 12.0 + hit * 0.004;
    let nrm = normalize(vec3<f32>(
        deck_h(p.xz - vec2<f32>(e, 0.0), fine) - deck_h(p.xz + vec2<f32>(e, 0.0), fine),
        2.0 * e,
        deck_h(p.xz - vec2<f32>(0.0, e), fine) - deck_h(p.xz + vec2<f32>(0.0, e), fine)));
    // Long shadows of the billows in the low sun.
    var lit = 1.0;
    for (var k = 1; k <= 6; k++) {
        let s = f32(k * k) * 30.0;
        let q = p + u.sun.xyz * s + vec3<f32>(0.0, 8.0, 0.0);
        lit *= mix(1.0, 0.55, smoothstep(-10.0, 30.0, deck_h(q.xz, false) - q.y));
    }
    let wrap = clamp(dot(nrm, u.sun.xyz) * 1.6 + 0.08, 0.0, 1.0);
    let depth = smoothstep(u.deck.x - u.deck.y * 1.5, u.deck.x + u.deck.y, p.y);
    let silver = henyey(dot(d, u.sun.xyz), 0.6) * 1.5;
    let light = u.sun_col.rgb * (wrap * lit * (0.8 + silver) + 0.03)
        + u.ambient.rgb * (0.5 + 0.8 * depth) * (0.6 + 0.4 * nrm.y);
    return vec4<f32>(haze(light * (0.75 + 0.25 * depth), p), hit);
}

@fragment
fn fs_clouds(i: SOut) -> @location(0) vec4<f32> {
    let heaps = i32(u.wind.z);
    if (heaps == 0 && u.deck.z <= 0.0) {
        discard;
    }
    let d = view_ray(i.ndc);
    let o = u.cam.xyz;
    // Drawn at half resolution: the scene's depth at this pixel's centre.
    let dims = vec2<i32>(textureDimensions(scene_depth));
    let px = min(vec2<i32>(i.clip.xy * 2.0), dims - 1);
    let z = textureLoad(scene_depth, px, 0);
    var far = 1e9;
    if (z > 0.0) {
        far = (NEAR / z) / max(dot(d, u.fwd.xyz), 1e-3);
    }
    let dk = deck_hit(o, d, far, hash2(i.clip.xy * 1.7 + fract(u.cam.w) * 13.0));
    if (dk.w > 0.0) {
        far = dk.w;
    }
    var hit: array<vec4<f32>, MAX_HITS>;
    var n = 0;
    var t0 = 1e9;
    var t1 = 0.0;
    // Each heap: a bounding sphere, then its puffs. Only the heaps the ray
    // passes through have their puffs tested.
    for (var k = 0; k < heaps; k++) {
        let head = puffs[k * HEAP];
        let hc = o - head.xyz;
        let hb = dot(hc, d);
        let hd = hb * hb - (dot(hc, hc) - head.w * head.w);
        if (hd <= 0.0 || -hb + sqrt(hd) <= 0.0 || -hb - sqrt(hd) >= far) {
            continue;
        }
        for (var j = 1; j < HEAP; j++) {
            let c = puffs[k * HEAP + j];
            let r = c.w * 1.15;
            let oc = o - c.xyz;
            let b = dot(oc, d);
            let disc = b * b - (dot(oc, oc) - r * r);
            if (disc > 0.0 && r > 0.0) {
                let s = sqrt(disc);
                let a0 = -b - s;
                let a1 = -b + s;
                if (a1 > 0.0 && a0 < far) {
                    // Full: the nearest puffs matter, so a nearer one
                    // replaces the farthest kept.
                    var slot = n;
                    if (n == MAX_HITS) {
                        slot = -1;
                        var worst = -1e30;
                        for (var m = 0; m < MAX_HITS; m++) {
                            let e = dot(hit[m].xyz - o, d) - hit[m].w;
                            if (e > worst) {
                                worst = e;
                                slot = m;
                            }
                        }
                        if (worst < a0) {
                            slot = -1;
                        }
                    } else {
                        n++;
                    }
                    if (slot >= 0) {
                        hit[slot] = vec4<f32>(c.xyz, r);
                    }
                }
            }
        }
    }
    // The march spans the puffs kept (an evicted one no longer stretches it).
    for (var m = 0; m < n; m++) {
        let oc = o - hit[m].xyz;
        let b = dot(oc, d);
        let disc = b * b - (dot(oc, oc) - hit[m].w * hit[m].w);
        if (disc > 0.0) {
            let s = sqrt(disc);
            t0 = min(t0, max(-b - s, 0.0));
            t1 = max(t1, min(-b + s, far));
        }
    }
    if (n == 0 || t1 <= t0) {
        if (dk.w > 0.0) {
            return vec4<f32>(dk.rgb, 1.0);
        }
        discard;
    }
    let len = t1 - t0;
    let dt = len / f32(STEPS);
    var tr = 1.0;
    var acc = vec3<f32>(0.0);
    let phase = henyey(dot(d, u.sun.xyz), 0.55) * 4.0 + 0.6;
    var t = t0 + dt * hash2(i.clip.xy + fract(u.cam.w) * 61.0);
    for (var s = 0; s < STEPS; s++) {
        let p = o + d * t;
        let dens = cloud_density(p, hit, n);
        if (dens > 0.0) {
            // Lit from above and toward the sun: one short step at the sun.
            // Light that reaches here through the heap: three samples
            // toward the sun (thin edges glow, deep bases go grey), plus a
            // softer second-scattered share that never goes fully dark.
            let toward = cloud_density(p + u.sun.xyz * 15.0, hit, n) * 15.0
                + cloud_density(p + u.sun.xyz * 45.0, hit, n) * 30.0
                + cloud_density(p + u.sun.xyz * 100.0, hit, n) * 55.0;
            let sun_t = exp(-toward * 0.045) + 0.35 * exp(-toward * 0.011);
            // Powder: the inside of a dense heap scatters less back out.
            let powder = 1.0 - exp(-dens * 4.0);
            let up = clamp((p.y - u.wind.w) / 300.0, 0.0, 1.0);
            let light = u.sun_col.rgb * sun_t * phase * (0.5 + 0.5 * powder) * (0.6 + 0.4 * up)
                + u.ambient.rgb * (0.9 + 0.8 * up) + u.haze.rgb * 0.15;
            let a = 1.0 - exp(-dens * dt * 0.05);
            acc += tr * a * haze(light, p);
            tr *= 1.0 - a;
            if (tr < 0.02) {
                break;
            }
        }
        t += dt;
    }
    if (dk.w > 0.0) {
        return vec4<f32>(acc + tr * dk.rgb, 1.0);
    }
    return vec4<f32>(acc, 1.0 - tr);
}
