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
    // x: width, y: height, z: time, w: kick pulse.
    screen: vec4<f32>,
    // x: the fog's rate (sqrt 3 over where it hides 95%), 1/m; y: how far
    // the march goes, m; z: the finest cell asked, m; w: the widest step.
    air: vec4<f32>,
    // The sun's direction; w how much the field's glow shows.
    sun: vec4<f32>,
    sun_col: vec4<f32>,
    // The fill's direction (opposite the sun, mostly overhead) and light.
    fill: vec4<f32>,
    fill_col: vec4<f32>,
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
    // The march's sub-pixel jitter this frame; z: the width detail is
    // counted in.
    jit: vec4<f32>,
    // The sun's view of the chunks round the eye (its shadow map): metres
    // from the view's origin to its clip space.
    light: mat4x4<f32>,
    // The far march's rays: how much coarser they resolve the field, and
    // so how many times fewer steps they take (x): `render::FarShare`.
    far: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;

const WORLD_SELF_LIGHT: f32 = 4.0;
// The sky: the horizon's colour rising to the zenith's, the sun's disc
// and halo. (hyper-surf's fractal skies come later.)
fn sky(dir: vec3<f32>) -> vec3<f32> {
    let g = clamp(dir.y, 0.0, 1.0);
    var base = mix(u.horizon.rgb, u.zenith.rgb, pow(g, 0.6));
    // Below the horizon it darkens.
    base *= 1.0 - 0.45 * smoothstep(0.0, -0.5, dir.y);
    let s = max(dot(dir, u.sun.xyz), 0.0);
    let disc = smoothstep(0.99955, 0.99985, s);
    base += u.sun_col.rgb * (disc * 1.5 + pow(s, 220.0) * 0.2 + pow(s, 24.0) * 0.06);
    return base;
}

// How much of what is `t` metres off the air takes, and its colour.
fn fog_of(t: f32) -> f32 {
    let x = t * u.air.x;
    return 1.0 - exp(-x * x);
}

fn fog_colour(dir: vec3<f32>) -> vec3<f32> {
    let toward = pow(max(dot(dir, u.sun.xyz), 0.0), 9.0);
    return u.haze.rgb + u.sun_col.rgb * 0.02 * toward;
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
