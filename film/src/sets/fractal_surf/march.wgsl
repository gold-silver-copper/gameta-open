// The picture: the field (field.wgsl, prepended) raymarched at a fraction
// of the window (counted in at most a 1080p screen's pixels, in its shape)
// into an HDR target, lit by the region's sun, its sky's fill and
// occlusion in the creases, with soft shadows; fogged, squared-
// exponentially, into the sky's horizon colour at the region's own
// distance, so far layers pale and sort in depth. Glow only where the
// field's orbit marks it. Surf faces carry faint level lines.

struct U {
    // Camera: eye.xyz (metres), tan(half fov) in w; its axes, `view::Eye`'s.
    eye: vec4<f32>,
    // Forward, and the shadow march's steps in w.
    fwd: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    // x: width, y: height, z: time, w: kick pulse.
    screen: vec4<f32>,
    // x, y: the table's first cell; z: the look's hue; w: fog distance.
    base: vec4<f32>,
    // The sun's direction; w its glow on the field.
    sun: vec4<f32>,
    sun_col: vec4<f32>,
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    // The march's sub-pixel jitter this frame.
    jit: vec4<f32>,
    regions: array<vec4<f32>, ENTRIES>,
};
@group(0) @binding(0) var<uniform> u: U;

const PI2: f32 = 6.2831853;

fn palette(t: f32) -> vec3<f32> {
    return vec3<f32>(0.5) + vec3<f32>(0.5) * cos(PI2 * (vec3<f32>(t) + vec3<f32>(0.0, 0.33, 0.67)));
}

// The region's material (look.rs MATERIALS, `mat` made from it): the
// dominant, the complement and the glow's accent.
fn mat_base(hue: f32) -> vec3<f32> { return mat(hue, 0); }
fn mat_comp(hue: f32) -> vec3<f32> { return mat(hue, 1); }
fn mat_accent(hue: f32) -> vec3<f32> { return mat(hue, 2); }

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

// The sky: Kali's folds over the view direction, a slow nebula in the
// region's sky palette, the sun's disc and halo, settling to exactly the
// horizon colour at the horizon (the fog's colour).
// How thick the fog is along a ray from height y0 to y1, against a ray
// all at ground level: density exp(-y / FOG_HEIGHT), averaged over the ray.
const FOG_HEIGHT: f32 = 5000.0;
fn height_fog(y0: f32, y1: f32) -> f32 {
    let a = max(y0, 0.0) / FOG_HEIGHT;
    let b = max(y1, 0.0) / FOG_HEIGHT;
    if (abs(b - a) < 1e-3) { return exp(-a); }
    return (exp(-a) - exp(-b)) / (b - a);
}

// The fog's colour: the sky's horizon, warmed toward the sun so the sun's
// side of the view still reads through it.
fn fog_colour(dir: vec3<f32>, sky_col: vec3<f32>) -> vec3<f32> {
    let toward = pow(max(dot(dir, u.sun.xyz), 0.0), 6.0);
    return mix(mix(u.horizon.rgb, sky_col, 0.3), u.sun_col.rgb * 0.45, toward * 0.35);
}

fn sky(dir: vec3<f32>) -> vec3<f32> {
    let g = clamp(dir.y, 0.0, 1.0);
    var base = mix(u.horizon.rgb, u.zenith.rgb, pow(g, 0.6));
    var q = dir * 1.6 + vec3<f32>(0.31, 0.0, u.screen.z * 0.002);
    var acc = 0.0;
    var edge = 0.0;
    for (var i = 0; i < 10; i++) {
        q = abs(q) / dot(q, q) - vec3<f32>(0.84, 0.69, 0.93);
        let l = length(q);
        acc += exp(-5.0 * abs(l - 1.0));
        edge = max(edge, exp(-40.0 * abs(l - 1.0)));
    }
    // Only the folds' thin lit lines, high in the sky, quiet.
    base += mix(u.horizon.rgb, vec3<f32>(1.0), 0.3) * edge * 0.022 * smoothstep(0.12, 0.45, g);
    let s = max(dot(dir, u.sun.xyz), 0.0);
    let disc = smoothstep(0.99955, 0.99985, s);
    base += u.sun_col.rgb * (disc * 3.0 + pow(s, 220.0) * 0.35 + pow(s, 24.0) * 0.12 + pow(s, 4.0) * 0.05);
    return base;
}

fn normal_at(p: vec3<f32>, e: f32, finest: f32) -> vec3<f32> {
    let k1 = vec3<f32>(1.0, -1.0, -1.0);
    let k2 = vec3<f32>(-1.0, -1.0, 1.0);
    let k3 = vec3<f32>(-1.0, 1.0, -1.0);
    let k4 = vec3<f32>(1.0, 1.0, 1.0);
    return normalize(k1 * field_fast(p + k1 * e, finest) + k2 * field_fast(p + k2 * e, finest)
        + k3 * field_fast(p + k3 * e, finest) + k4 * field_fast(p + k4 * e, finest));
}

// How much of the sun reaches `p`, softened by how near the way passes.
fn shadow(p: vec3<f32>) -> f32 {
    let sun = u.sun.xyz;
    var res = 1.0;
    var t = 8.0;
    let steps = i32(u.fwd.w);
    for (var i = 0; i < steps; i++) {
        let q = p + sun * t;
        if (q.y > TOP) { break; }
        let run = air_run(q, sun);
        if (run > 60.0) {
            t += run - 20.0;
            if (t > 20000.0) { break; }
            continue;
        }
        // A shadow is as soft as its distance: the fractal's parts finer
        // than a tenth of it don't show in it.
        let h = field_fast(q, max(100.0, t * 0.1));
        if (h < 0.5) { return 0.0; }
        res = min(res, 8.0 * h / t);
        // Over the roof only the spires stand: once the nearest is farther
        // than the rest of the ray, nothing is left to shade it.
        var cap = 2500.0;
        if (q.y > ROOF + SWELL) {
            if (h > min((TOP - q.y) / max(sun.y, 0.01), 20000.0 - t)) { break; }
            cap = 3.4e38;
        }
        t += clamp(h * 0.9, 10.0, cap);
        if (t > 20000.0) { break; }
    }
    return clamp(res, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let w = u.screen.x;
    let h = u.screen.y;
    let fj = frag.xy + u.jit.xy;
    let uv = vec2<f32>(fj.x / w * 2.0 - 1.0, 1.0 - fj.y / h * 2.0);
    let th = u.eye.w;
    let dir = normalize(u.fwd.xyz + u.right.xyz * uv.x * th + u.up.xyz * uv.y * th * h / w);
    // The camera is the game's, in metres; the field is in Source units:
    // the march is the field's, and gives its distance back in metres.
    let eye = u.eye.xyz / U2M;
    let pix = 2.0 * th / w;
    // Detail is chosen by the window's pixel (counted in at most a 1080p
    // screen's pixels, so a big window costs no more), not the march's: the
    // temporal resolve rebuilds the window's resolution from it.
    let lod_pix = 2.0 * th / u.jit.z;
    let fogd = u.base.w;
    let far = fogd * FAR;
    var t = 2.0;
    var tmax = far;
    if (eye.y > TOP) {
        if (dir.y >= 0.0) { tmax = 0.0; } else { t = max(t, (eye.y - TOP) / -dir.y); }
    } else if (dir.y > 0.0) {
        tmax = min(tmax, (TOP - eye.y) / dir.y);
    }
    var hit = false;
    for (var i = 0; i < 180; i++) {
        if (t >= tmax) { break; }
        let p = eye + dir * t;
        let finest = max(8.0, t * select(pix, lod_pix, t < 3000.0) * u.right.w);
        let run = air_run(p, dir);
        if (run > 60.0) {
            // In a gallery's air: straight to where it leaves it.
            t += run - 20.0;
            continue;
        }
        let d = field_fast(p, finest);
        if (d < max(0.15, t * pix * 0.7)) { hit = true; break; }
        t += d * 0.8;
    }
    let sky_col = sky(dir);
    if (!hit) {
        if (t < tmax) {
            // Out of steps short of the sky (skimming far ranges): it is
            // something far, seen through its fog, not sky; otherwise far
            // silhouettes break up into speckle.
            let f = t / fogd * height_fog(eye.y, eye.y + dir.y * t);
            let fog = 1.0 - exp(-0.9 * f - 2.2 * f * f);
            return vec4<f32>(mix(u.horizon.rgb * 0.8, fog_colour(dir, sky_col), fog), t * U2M * DEPTH);
        }
        return vec4<f32>(sky_col, far * U2M * DEPTH);
    }
    let p = eye + dir * t;
    let finest = max(8.0, t * select(pix, lod_pix, t < 3000.0) * u.right.w);
    let e = max(1.0, t * lod_pix);
    let n = normal_at(p, e, finest);
    let s = sample(p, finest);
    // The region's material: its dominant stone, banded by the fractal's
    // orbit; the spires a lighter blend toward the complement.
    // Across a frontier the two regions' stones mix by place.
    let base = mix(mat_base(s.hue), mat_base(s.hue_b), s.melt);
    let comp = mix(mat_comp(s.hue), mat_comp(s.hue_b), s.melt);
    let accent = mix(mat_accent(s.hue), mat_accent(s.hue_b), s.melt);
    let band = 0.5 + 0.5 * cos(PI2 * (s.trap * 1.7 + s.kind * 0.23));
    var albedo = base * (0.72 + 0.5 * band) * mix(vec3<f32>(1.0), vec3<f32>(1.06, 1.0, 0.92), band);
    if (s.shell > 0.5) {
        albedo = base * 1.08;
    }
    if (s.tower > 0.5) {
        albedo = mix(base, comp, 0.45) * (1.0 + 0.35 * band);
    }
    // Fog: the sky's horizon colour at the region's own distance. Where it
    // hides nine tenths of the surface, occlusion and shadow are not asked.
    // The fog lies in the galleries' country and thins with height (its
    // density along the ray, integrated): spires and ridges stand up out of
    // it in layers, each paler than the one before.
    let f = t / fogd * height_fog(eye.y, p.y);
    let fog = 1.0 - exp(-0.9 * f - 2.2 * f * f);
    let veiled = fog > 0.9;
    // Occlusion: how far the field falls short along the normal.
    var ao = 1.0;
    var sc = 1.0;
    let ao_taps = select(i32(u.up.w), 0, veiled);
    for (var k = 1; k <= ao_taps; k++) {
        let hk = e * 1.5 + f32(k * k) * 18.0;
        ao -= max(hk - field_fast(p + n * hk, max(finest, hk * 0.5)), 0.0) / hk * 0.2 * sc;
        sc *= 0.8;
    }
    ao = clamp(ao, 0.1, 1.0);
    // The complement carries real area: whole recessed faces, the pools'
    // walls, and one band of the fractal's orbit; banded and lit like the
    // dominant, never a flat fill.
    let recess = clamp((1.0 - ao) * 1.8, 0.0, 1.0);
    let pool_wall = step(1.0, s.sunk) * (1.0 - smoothstep(0.6, 0.8, n.y));
    let orbit = smoothstep(0.52, 0.56, s.trap) * (1.0 - smoothstep(0.68, 0.72, s.trap)) * (1.0 - s.shell);
    let k = clamp(max(max(recess, pool_wall), orbit * 0.85), 0.0, 0.85);
    albedo = mix(albedo, comp * (0.7 + 0.5 * band), k);
    albedo = clamp(albedo, vec3<f32>(0.02), vec3<f32>(0.9));
    var diff = max(dot(n, u.sun.xyz), 0.0);
    if (diff > 0.0 && u.fwd.w > 0.0 && !veiled) {
        diff *= shadow(p + n * max(2.0, e * 2.0));
    }
    // The sky's light: cool from above, a little of the horizon's warmth
    // from the side, so what the sun misses holds cool shadow.
    let fill = mix(u.horizon.rgb * 0.45, u.zenith.rgb * 1.3, 0.5 + 0.5 * n.y);
    let bounce = u.sun_col.rgb * 0.05 * clamp(-n.y * 0.5 + 0.5, 0.0, 1.0);
    var col = albedo * (u.sun_col.rgb * diff + fill * ao + bounce * ao);
    // Grazing faces take a little of the horizon in their rims.
    col += u.horizon.rgb * pow(1.0 - abs(dot(n, dir)), 4.0) * 0.3 * ao;
    // Where you can ride reads from the surface: faint level lines on
    // faces steep enough to surf, only where they stand apart on screen.
    let ride = smoothstep(0.3, 0.36, n.y) * (1.0 - smoothstep(0.68, 0.72, n.y));
    let gap = 96.0;
    let apart = smoothstep(4.0, 10.0, gap / (t * pix));
    let line = 1.0 - smoothstep(0.0, max(1.5, t * pix * 1.2), abs(fract(p.y / gap + 0.5) - 0.5) * gap);
    col = mix(col, accent * (fill + u.sun_col.rgb * diff) * 0.6, ride * apart * line * 0.12);
    // Glow where the field marks it (more at night, and on the heard
    // kick): the deepest folds' creases, the spires' seams, the floors of
    // the pools from the second step down.
    let crease = smoothstep(0.7, 0.8, s.trap) * (1.0 - s.shell) * (1.0 - ao) * (1.0 - ao);
    let seam = s.tower * smoothstep(0.76, 0.84, fract(s.trap * 5.0)) * (0.4 + 0.6 * (1.0 - ao));
    let deep = smoothstep(HOP_DEPTH + POOL * 0.5, HOP_DEPTH + POOL * 2.0, s.sunk) * step(0.9, n.y);
    col += accent * ((crease + seam) * (1.2 * u.sun.w + 0.4) + deep * 0.7 + 0.8 * u.screen.w * crease);
    // The spires' sun-side silhouettes keep a rim of light through it.
    let rim = pow(1.0 - abs(dot(n, dir)), 3.0) * smoothstep(-0.2, 0.4, dot(n, u.sun.xyz));
    col += u.sun_col.rgb * mix(base, vec3<f32>(1.0), 0.5) * rim * s.tower * 0.25 * (0.3 + fog);
    col = mix(col, fog_colour(dir, sky_col), fog);
    return vec4<f32>(col, t * U2M * DEPTH);
}
