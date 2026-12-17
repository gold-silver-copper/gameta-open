// What the world's passes share (`world.wgsl`'s march, `chunks.wgsl`'s
// triangles): the camera and the light, the air a surface is seen
// through, and how a surface is lit.
//
// The camera and the world are in metres.

struct U {
    // Camera: eye.xyz (metres from the view's origin), tan(half fov) in w;
    // its axes, `view::Eye`'s.
    eye: vec4<f32>,
    fwd: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    // x: width, y: height, z: time, w: landing pulse.
    screen: vec4<f32>,
    // x: the fog's rate (sqrt 3 over where it hides 95%), 1/m; y: how far
    // the march goes, m; z: the mesh reach, m; w: the widest step.
    air: vec4<f32>,
    // The sun's direction; w how much the field's glow shows.
    sun: vec4<f32>,
    sun_col: vec4<f32>,
    // The fill's direction (opposite the sun, mostly overhead) and light.
    fill: vec4<f32>,
    fill_col: vec4<f32>,
    // w: planetary surface material.
    ambient: vec4<f32>,
    // The sky's light on a surface (hyper-surf's environment map): the
    // zenith's colour from above, the horizon's from the side, the ground's
    // from below; w of zenith: how strong.
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    ground: vec4<f32>,
    // The haze: the sky's own horizon colour, which the far world fades to.
    haze: vec4<f32>,
    // Where the view's origin is in the world, metres, wrapped (surface
    // detail is patterned where a surface stands in the world).
    origin: vec4<f32>,
    // Origin in provinces and provinces/metre. The Chasm counts gallery
    // depths (positive down, so w < 0). Zero on the single landscapes.
    chart: vec4<f32>,
    // The march's sub-pixel jitter this frame; z: the width detail is
    // counted in.
    jit: vec4<f32>,
    // The sun's view of the chunks round the eye (its shadow map): metres
    // from the view's origin to its clip space.
    light: mat4x4<f32>,
    // xz: active ray grid; y: open sky instead of a far march;
    // w: the aspect of the camera (independent of grid rounding).
    far: vec4<f32>,
    // Hook bite and landing: centre relative to the eye, remaining life.
    waves: array<vec4<f32>, 2>,
};
@group(0) @binding(0) var<uniform> u: U;

const WORLD_SELF_LIGHT: f32 = 4.0;
// How much of what is `t` metres off the air takes, and its colour.
fn fog_of(t: f32) -> f32 {
    let x = t * u.air.x;
    // On the open courses keep the next bank clear, then let the same
    // veil close over the mesh boundary (x = sqrt(3)) as before.
    let rate = mix(1.0, smoothstep(0.0, 1.73205, x), u.far.y);
    return 1.0 - exp(-x * x * rate);
}

fn fog_colour(dir: vec3<f32>) -> vec3<f32> {
    let toward = pow(max(dot(dir, u.sun.xyz), 0.0), 8.0);
    if u.chart.w != 0.0 {
        let polar = mix(vec3<f32>(0.16, 0.19, 0.40), vec3<f32>(0.055, 0.20, 0.33), smoothstep(-0.3, 0.3, dir.y));
        return polar + vec3<f32>(0.51, 0.21, 0.14) * toward;
    }
    return u.haze.rgb + u.sun_col.rgb * 0.05 * toward;
}

// Grazing sky-rim and subtle backlit sun-edge separation, shared by near
// chunks and far SDF hits so overlapping kilometre-scale silhouettes read.
fn rim_light(n: vec3<f32>, dir: vec3<f32>, ao: f32) -> vec3<f32> {
    let fresnel = pow(1.0 - saturate(dot(n, -dir)), 3.1);
    let back = smoothstep(-0.15, 0.65, dot(dir, u.sun.xyz));
    if u.chart.w != 0.0 {
        return mix(vec3<f32>(0.05, 0.14, 0.24), vec3<f32>(0.58, 0.27, 0.12), back) * fresnel * ao;
    }
    return (u.haze.rgb * 0.11 + u.sun_col.rgb * (0.045 * back)) * fresnel * ao;
}

// Unified atmospheric perspective for near chunks and far SDF hits. On
// fractals (u.far.y == 0), air thins gently above the eye so towering
// distant silhouettes layer in depth while deep abysses sink into mist.
fn apply_air(col: vec3<f32>, dir: vec3<f32>, t: f32, dy: f32) -> vec3<f32> {
    let lift = mix(1.0, 0.74, smoothstep(120.0, 1600.0, dy) * (1.0 - u.far.y));
    let haze = fog_of(t * lift);
    let deep = mix(0.75, 0.20, u.ambient.w) * smoothstep(800.0, 3800.0, -dy);
    var near = col;
    if u.chart.w < 0.0 {
        // Look through the transition rather than recolouring the
        // camera at a threshold. Seen from below, the apertures still
        // carry warm daylight high above the cool submerged labyrinth.
        let depth = u.chart.y + (u.eye.y + dy * 0.7) * u.chart.w;
        let shade = smoothstep(0.22, 1.16, depth);
        let below = smoothstep(1.25, 1.9, depth);
        let mist = mix(vec3<f32>(0.095, 0.054, 0.15), vec3<f32>(0.025, 0.043, 0.12), shade);
        let water = mix(mist, vec3<f32>(0.012, 0.076, 0.122), below);
        let path = max(0.0, t - 18.0) * (0.0019 + 0.0015 * shade + 0.0025 * below)
            + 3.0 * smoothstep(440.0, 1100.0, t);
        near = mix(col, water, path / (1.0 + path));
    } else if u.chart.w > 0.0 {
        // A shorter scattering length in the spray above the sea. Even
        // on a high arc the lower stacks fade before the crowns do.
        let height = u.chart.y + (u.eye.y + dy * 0.72) * u.chart.w;
        let mist = 1.0 - smoothstep(0.02, 0.54, height);
        let path = max(0.0, t - 44.0) * (0.00045 + 0.00055 * mist);
        let twilight = mix(vec3<f32>(0.011, 0.036, 0.095), vec3<f32>(0.044, 0.038, 0.105), mist);
        let sunset = smoothstep(0.60, 1.0, dot(dir, u.sun.xyz));
        let air = mix(twilight, vec3<f32>(0.32, 0.115, 0.066), sunset);
        near = mix(near, air, path / (1.0 + path));
    }
    return mix(near, fog_colour(dir), mix(haze, 1.0, deep));
}

// The sky's light arriving along a normal.
fn sky_light(n: vec3<f32>) -> vec3<f32> {
    var c = mix(u.horizon.rgb, u.zenith.rgb, pow(max(n.y, 0.0), 0.6));
    if n.y < 0.0 {
        c = mix(u.horizon.rgb, u.ground.rgb, min(-n.y * 3.0, 1.0));
    }
    return c * u.zenith.w;
}

// A surface lit as hyper-surf's far march lights it: its paint times its
// material's albedo (`rgb`), Lambert under the sun (`sun`: how much of it
// reaches the surface) and the fill, the
// ambient, and its own glow where the field marks it.
fn lit(rgb: vec3<f32>, glow: f32, n: vec3<f32>, sun: f32) -> vec3<f32> {
    return rgb / 3.14159265
        * (u.sun_col.rgb * max(dot(n, u.sun.xyz), 0.0) * sun
            + u.fill_col.rgb * max(dot(n, u.fill.xyz), 0.0))
        + rgb * u.ambient.rgb
        + rgb * sky_light(n)
        + rgb * glow * WORLD_SELF_LIGHT * (0.4 + u.sun.w + 0.6 * u.screen.w);
}

// Fine orbital striations on the banks. Warp each octave by the previous
// one. Filter both the edges and the last visible octave, so a fast turn
// or zoom never lights subpixel details across a whole slope.
fn flux(p: vec3<f32>, footprint: f32) -> vec2<f32> {
    var phase = 6.2831853 * (p / 128.0);
    var f = footprint / 128.0;
    var ink = vec2<f32>(0.0);
    for (var i = 0; i < 6; i++) {
        if f >= 0.08 { break; }
        let curl = sin(phase.zxy + 0.68 * sin(phase.yzx));
        let a = abs(dot(curl, vec3<f32>(0.72, 0.47, 0.31)));
        let b = abs(a - 0.46);
        let fade = 1.0 - smoothstep(0.01, 0.08, f);
        let groove = 1.0 - smoothstep(0.0, 0.17 + f, b);
        let vein = 1.0 - smoothstep(0.0, 0.036 + f, abs(b - 0.08));
        ink += vec2<f32>(groove, vein * 0.036 / (0.036 + f)) * fade;
        phase = 4.0 * phase.yzx + 1.7 * curl;
        f *= 4.0;
    }
    return ink;
}

// Coloured glass in a family of nested shells. The same slice runs
// through a whole province, so it bends with every surface encountered
// (including the reefs between the landmarks). No UV seams, and no
// texture that follows the camera. All periods divide the wrapped origin.
fn shell(p: vec3<f32>, coast: i32) -> f32 {
    let x = fract(p) - 0.5;
    let v = abs(x);
    if coast == 1 { // Brass: linked races.
        return abs(dot(x, x) - 0.18) - 0.046;
    }
    if coast == 2 { // Leaves: a gyroid with parabolic sine and cosine.
        let y = fract(p + 0.25) - 0.5;
        let s = x * (1.0 - 2.0 * v);
        let c = y * (1.0 - 2.0 * abs(y));
        return 8.0 * dot(s, c.yzx);
    }
    if coast == 3 { // Ice: octahedral cleavage.
        return (v.x + v.y + v.z - 0.76) * 0.58;
    }
    if coast == 4 { // The loom: interleaved bias cuts.
        return min(max(v.x, v.y), max(v.z, 0.5 - v.y)) - 0.19;
    }
    if coast == 5 { // Caverns: curved veins on Schwarz-like shells.
        let a = v * (1.0 - v);
        return 0.65 * (a.x + a.y + a.z - 0.47);
    }
    // Lagoon: a scalloped diamond.
    return 0.5 * (v.x + v.y + v.z - dot(x, x) * 1.42 - 0.38);
}

struct Glaze {
    coast: i32,
    inland: f32,
};

fn coating(at: vec3<f32>) -> Glaze {
    let q = at * u.chart.w + u.chart.xyz;
    if u.chart.w < 0.0 {
        if q.y < 0.5 {
            // Four chambers west: change from round to interleaved cuts.
            let edge = min(2.0 - abs(q.x - 2.5), 0.5 - abs(q.z));
            let fade = smoothstep(0.0, 0.08, abs(edge));
            return Glaze(select(1, 4, edge > 0.0), fade * (1.0 - smoothstep(0.34, 0.5, q.y)));
        }
        if q.y < 1.5 {
            return Glaze(3, smoothstep(0.5, 0.72, q.y) * (1.0 - smoothstep(1.32, 1.5, q.y)));
        }
        return Glaze(5, smoothstep(1.5, 1.88, q.y));
    }
    let tile = floor(q.xz + 0.5);
    // atlas_colour of the top layer. Fade the dye entirely before a
    // border, including the staggered stacks under the province.
    let phase = tile.x * 2.0 - tile.y;
    let port = i32(phase - 5.0 * floor(phase * 0.2));
    let edge = 0.5 - abs(q.xz - tile);
    let inland = smoothstep(0.0, 0.15, min(min(edge.x, edge.y), q.y + 1.0 / 6.0));
    return Glaze(select(0, port, inland > 0.0), inland);
}

// Groove, bright edge and direction of the glint. Withdraw the whole
// pattern as its broadest bands shrink into a silhouette. Use the
// footprint, not distance: zooming in should bring the bands back.
fn inlay(at: vec3<f32>, coat: Glaze, n: vec3<f32>, footprint: f32) -> vec3<f32> {
    if footprint >= 1.0 { return vec3<f32>(0.0); }
    let coast = coat.coast;
    let inland = coat.inland;
    var p = at / 64.0 + fract(u.origin.xyz / 64.0);
    // Refract organic cuts through the next larger ripple. Keep the
    // machined coasts regular, and all material fixed to the surface.
    let flow = sin(6.2831853 * (p.yzx + p.zxy * 2.0));
    let organic = select(1.0 - inland, 1.0, coast == 0 || coast == 2 || coast == 5);
    p += flow * (0.034 * organic);
    var width = footprint / 64.0;
    var ink = vec2<f32>(0.0);
    var strength = 0.62;
    for (var i = 0; i < 7; i++) {
        if width >= 0.062 { break; }
        var f = shell(p, coast);
        if inland < 1.0 && coast != 0 {
            f = mix(shell(p, 0), f, inland);
        }
        let visible = 1.0 - smoothstep(0.012, 0.062, width);
        let groove = 1.0 - smoothstep(0.0, 0.035 + width, abs(f - 0.009));
        let vein = 1.0 - smoothstep(0.0, 0.009 + width, abs(f + 0.012));
        ink += vec2<f32>(groove, vein * 0.01 / (0.01 + width)) * visible * strength;
        strength = 0.57 + 0.36 * smoothstep(0.0, 0.13, f);
        p = p.yzx * 4.0 + vec3<f32>(0.31, 0.19, 0.47);
        width *= 4.0;
    }
    let amount = 1.0 - smoothstep(0.13, 1.0, footprint);
    return vec3<f32>(ink * amount, saturate(0.5 + dot(flow, n) * 0.42));
}

fn glaze(col: vec3<f32>, at: vec3<f32>, n: vec3<f32>, dir: vec3<f32>,
         sun: f32, footprint: f32, paint: vec4<f32>, distance_m: f32) -> vec3<f32> {
    let coat = coating(at);
    let dyes = array<vec3<f32>, 6>(
        vec3<f32>(0.21, 0.87, 1.0), vec3<f32>(1.0, 0.52, 0.12),
        vec3<f32>(0.74, 1.0, 0.18), vec3<f32>(0.36, 0.74, 1.0), vec3<f32>(1.0, 0.32, 0.84),
        vec3<f32>(0.17, 1.0, 0.73),
    );
    let dye = mix(dyes[0], dyes[coat.coast], coat.inland);
    let ink = inlay(at, coat, n, footprint);
    let grazing = 1.0 - saturate(-dot(dir, n));
    let glass = col * (0.91 + dye * 0.23);
    let body = glass * (1.0 - 0.61 * saturate(0.54 * ink.x));
    let lustre = dye * (0.026 + 0.059 * ink.z) + glass * 0.21;
    // The upper glaze picks up a long, cool sky reflection and a
    // tighter, warm one only on faces actually reached by the sun.
    let reflected = reflect(dir, n);
    let horizon = 1.0 - smoothstep(0.0, 0.36, abs(reflected.y - 0.12));
    let sky = mix(vec3<f32>(0.025, 0.067, 0.12), dye * 0.32, horizon);
    let spec = saturate(dot(reflected, u.sun.xyz));
    let clear = 1.0 - smoothstep(0.2, 1.25, footprint);
    // The shadow map stops at the terminator; the march estimates
    // visibility from occlusion. Take the beam smoothly to zero in both.
    let incidence = smoothstep(0.0, 0.18, dot(n, u.sun.xyz));
    let beam = vec3<f32>(1.0, 0.76, 0.44) * (sun * incidence)
        * (0.31 * pow(spec, 11.0) + 1.36 * pow(spec, 90.0) * clear);
    // No mirror of the sun deep in a closed gallery. The reflected
    // band takes on the colour of the luminous seams instead.
    let cave = select(0.0, coat.inland, coat.coast == 5);
    let reflection = sky * (0.07 + grazing * grazing) + beam * (1.0 - cave);
    var finish = body + reflection * (1.0 - 0.4 * saturate(ink.x)) + lustre * (1.0 + grazing) * ink.y;
    // At a distance the inlay has already faded. Let the exposed
    // enamel still catch the sky on the bronze and turquoise lips;
    // leave the shadows between the two sides of a channel intact.
    if coat.coast == 1 && distance_m > 80.0 {
        let brass = u.chart.w > 0.0;
        let warm = smoothstep(0.02, 0.16, paint.r - max(paint.g, paint.b));
        let sunlit_edge = warm * (0.15 + 0.85 * smoothstep(0.04, 0.21, paint.a));
        let edge = select(smoothstep(0.28, 0.6, paint.a), sunlit_edge, brass);
        let flash = select(vec3<f32>(0.01, 0.46, 0.38), vec3<f32>(1.0, 0.37, 0.04), brass);
        let reach = smoothstep(80.0, 300.0, distance_m) * (1.0 - smoothstep(760.0, 1250.0, distance_m));
        // Both renderers face the normal toward us. Use unsigned slope
        // so crossing a grazing angle cannot flip the enamel highlight.
        let bevel = 1.0 - smoothstep(0.0, 0.38, abs(abs(n.y) - 0.32));
        finish += flash * edge * (0.44 + 1.4 * bevel) * reach * coat.inland;
    }
    return finish;
}

// Where you can ride reads from the surface: faint level lines every 4 m
// of height on faces steep enough to surf, only where they stand apart on
// screen (`pix`: a pixel's width a metre out).
fn level_lines(rgb: vec3<f32>, n: vec3<f32>, y: f32, t: f32, pix: f32) -> vec3<f32> {
    let ride = smoothstep(0.38, 0.44, n.y) * (1.0 - smoothstep(0.64, 0.7, n.y));
    let gap = 4.0;
    let apart = smoothstep(8.0, 20.0, gap / (t * pix));
    let line = 1.0 - smoothstep(0.0, max(0.04, t * pix * 1.2), abs(fract(y / gap + 0.5) - 0.5) * gap);
    return (vec3<f32>(1.0) - rgb / max(max(rgb.r, max(rgb.g, rgb.b)), 1e-3) * 0.65)
        * u.horizon.rgb * ride * apart * line * 0.25;
}
