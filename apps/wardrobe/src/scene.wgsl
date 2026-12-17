// The yard and the sprites in it, drawn small: every fragment is lit as
// light (a sun, two lamps, a fill; each counted in whole steps) and then
// pressed to the nearest of the palette's 64 colours. Joined after
// gpu::wgsl's prelude (srgb_encode, srgb_decode, hash2).

struct Globals {
    view_proj: mat4x4<f32>,
    // xyz: where the eye is. w: classic (0), anime (1), manga (2).
    eye: vec4<f32>,
    // xyz: toward the sun.
    sun_dir: vec4<f32>,
    sun: vec4<f32>,
    ambient: vec4<f32>,
    // xyz: where each lamp is; w: how far it reaches.
    lamp_at: array<vec4<f32>, 2>,
    lamp: array<vec4<f32>, 2>,
    // The shadow under the figure: xyz its middle on the ground, w its radius.
    blob: vec4<f32>,
    // The 64 colours, sRGB-encoded: ramp r shade s at r * 8 + s.
    palette: array<vec4<f32>, 64>,
};

@group(0) @binding(0) var<uniform> g: Globals;

// `v` (0..1) counted in `n` whole steps.
fn steps(v: f32, n: f32) -> f32 {
    return floor(clamp(v, 0.0, 1.0) * n + 0.5) / n;
}

fn palette_colour(ramp: f32, shade: f32) -> vec3<f32> {
    let r = clamp(i32(round(ramp)), 0, 7);
    let s = clamp(i32(round(shade)), 0, 7);
    return srgb_decode(g.palette[r * 8 + s].rgb);
}

// The palette colour nearest `c` (linear light), as linear light.
fn press(c: vec3<f32>) -> vec3<f32> {
    let want = srgb_encode(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)));
    var best = 0;
    var least = 1e9;
    for (var i = 0; i < 64; i++) {
        let d = want - g.palette[i].rgb;
        let far = dot(d, d);
        if far < least {
            least = far;
            best = i;
        }
    }
    return srgb_decode(g.palette[best].rgb);
}

struct Lit {
    diffuse: vec3<f32>,
    glint: vec3<f32>,
};

fn glint_of(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, luster: f32) -> f32 {
    // Looked at straight down the light, there is no way half between.
    let h_raw = l + v;
    let h_len = length(h_raw);
    if h_len <= 1e-4 {
        return 0.0;
    }
    return steps(pow(max(dot(n, h_raw / h_len), 0.0), 24.0), 2.0) * luster;
}

// The light on a point facing `n`. `sky` is how much of the sky it sees:
// the sun and most of the fill reach it only so far.
fn lighting(p: vec3<f32>, n: vec3<f32>, sky: f32, luster: f32) -> Lit {
    let v = normalize(g.eye.xyz - p);
    var out: Lit;
    out.diffuse = g.ambient.rgb * (0.25 + 0.75 * sky);
    let facing = steps(max(dot(n, g.sun_dir.xyz), 0.0), 4.0) * sky;
    out.diffuse += g.sun.rgb * facing;
    out.glint = g.sun.rgb * glint_of(n, v, g.sun_dir.xyz, luster) * sky;
    for (var i = 0; i < 2; i++) {
        let to = g.lamp_at[i].xyz - p;
        let far = length(to);
        let l = to / max(far, 0.001);
        // A lamp's pool is rings: its strength falls in whole steps.
        let ring = steps(1.0 - far / max(g.lamp_at[i].w, 0.001), 7.0);
        let turned = steps(max(dot(n, l), 0.0) * 0.75 + 0.25, 4.0);
        out.diffuse += g.lamp[i].rgb * ring * ring * turned;
        out.glint += g.lamp[i].rgb * glint_of(n, v, l, luster) * ring;
    }
    return out;
}

// The light on a surface that also shines by itself: what glows is as
// bright as its own colour at least, and never brighter than that, so a
// flame keeps its colour in any light.
fn glowing(diffuse: vec3<f32>, glow: f32) -> vec3<f32> {
    if glow <= 0.0 {
        return diffuse;
    }
    return min(diffuse + vec3<f32>(glow * 1.2), vec3<f32>(1.0));
}

// Screen tones anchored to the drawing. A sparse dot on light paper
// becomes a dense diagonal weave in the shadows. Both inks belong to
// the stone ramp so the picture stays within the game's palette.
fn print_tone(value: f32, pixel: vec2<i32>) -> vec3<f32> {
    let ink = palette_colour(0.0, 0.0);
    let paper = palette_colour(0.0, 7.0);
    let dots = (pixel.x & 1) == 0 && (pixel.y & 1) == 0;
    let hatch = (pixel.x + pixel.y) % 3 == 0;
    if value < 0.105 { return ink; }
    if value < 0.22 { return select(ink, palette_colour(0.0, 3.0), dots); }
    if value < 0.34 { return select(palette_colour(0.0, 4.0), ink, hatch); }
    if value < 0.49 { return select(palette_colour(0.0, 6.0), palette_colour(0.0, 3.0), hatch); }
    if value < 0.66 { return select(paper, palette_colour(0.0, 5.0), dots); }
    return paper;
}

fn brightness(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.25, 0.65, 0.10));
}

// ---- the yard ----

struct MeshIn {
    // xyz and how much sky the point sees.
    @location(0) at: vec4<f32>,
    // xyz and the pattern's number.
    @location(1) facing: vec4<f32>,
    // ramp, shade, glow, the pattern's second ramp.
    @location(2) paint: vec4<f32>,
};

struct MeshOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) @interpolate(flat) paint: vec4<f32>,
    @location(3) @interpolate(flat) more: vec2<f32>,
};

@vertex
fn mesh_vs(in: MeshIn) -> MeshOut {
    var out: MeshOut;
    out.clip = g.view_proj * vec4<f32>(in.at.xyz, 1.0);
    out.world = in.at.xyz;
    out.normal = in.facing.xyz;
    out.paint = in.paint;
    out.more = vec2<f32>(in.at.w, in.facing.w);
    return out;
}

fn wrap(v: f32, m: f32) -> f32 {
    return v - m * floor(v / m);
}

// A face's texel under `p`: 16 to the metre, laid on the world, not on
// the face, so courses run round corners.
fn face_texel(p: vec3<f32>, n: vec3<f32>) -> vec2<f32> {
    let q = floor(p * 16.0 + n * 0.02);
    let a = abs(n);
    if a.y >= a.x && a.y >= a.z {
        return q.xz;
    }
    if a.x >= a.z {
        return q.zy;
    }
    return q.xy;
}

// What a pattern makes of a texel: x the ramp, y the shade.
fn patterned(kind: i32, t: vec2<f32>, paint: vec4<f32>) -> vec2<f32> {
    var ramp = paint.x;
    var shade = paint.y;
    let second = paint.w;
    let grit = hash2(t + 3.7);
    switch kind {
        // Ashlar: courses six texels high, blocks of a length each course's own.
        case 1 {
            let course = floor(t.y / 6.0);
            let along = t.x + floor(hash2(vec2<f32>(course, 9.0)) * 14.0);
            if wrap(t.y, 6.0) < 1.0 || wrap(along, 14.0) < 1.0 {
                shade -= 2.0;
                ramp = second;
            } else {
                shade += floor(hash2(vec2<f32>(floor(along / 14.0), course)) * 2.0);
                if grit < 0.07 {
                    shade -= 1.0;
                }
            }
        }
        // Flagstones a metre across, two tones in a chequer.
        case 2 {
            let cell = floor(t / 16.0);
            if wrap(t.x, 16.0) < 1.0 || wrap(t.y, 16.0) < 1.0 {
                shade -= 2.0;
                ramp = second;
            } else {
                shade += wrap(cell.x + cell.y, 2.0);
                if grit < 0.08 {
                    shade -= 1.0;
                }
            }
        }
        // Boards with grain.
        case 3 {
            let board = floor(t.x / 6.0);
            if wrap(t.x, 6.0) < 1.0 {
                shade -= 2.0;
            } else if hash2(vec2<f32>(board, floor(t.y / 5.0))) < 0.3 {
                shade -= 1.0;
            }
        }
        // Trodden earth.
        case 4 {
            if grit < 0.2 {
                shade -= 1.0;
            } else if grit > 0.88 {
                shade += 1.0;
            }
        }
        // Tilled earth: furrows.
        case 5 {
            if wrap(t.x, 4.0) < 2.0 {
                shade -= 1.0;
            } else if grit > 0.8 {
                shade += 1.0;
            }
        }
        // Rock with flecks of ore.
        case 6 {
            shade += floor(hash2(floor(t / 3.0)) * 3.0) - 1.0;
            if hash2(t + 17.0) < 0.13 {
                ramp = second;
                shade += 2.0;
            }
        }
        // Straw, and bark: streaks down the face.
        case 7 {
            let streak = hash2(vec2<f32>(t.x, floor(t.y / 5.0)));
            if streak < 0.35 {
                shade -= 1.0;
            } else if streak > 0.85 {
                shade += 1.0;
            }
        }
        // A chequer of two stones, half a metre a square.
        case 8 {
            let cell = floor(t / 8.0);
            if wrap(cell.x + cell.y, 2.0) < 1.0 {
                ramp = second;
                shade -= 2.0;
            }
            if wrap(t.x, 8.0) < 1.0 || wrap(t.y, 8.0) < 1.0 {
                shade -= 1.0;
            }
        }
        // A gilt relief: lozenges.
        case 9 {
            let d = abs(wrap(t.x, 8.0) - 4.0) + abs(wrap(t.y, 8.0) - 4.0);
            if d < 2.0 {
                shade += 2.0;
            } else if d < 3.0 {
                shade -= 1.0;
            }
        }
        default {}
    }
    return vec2<f32>(ramp, shade);
}

@fragment
fn mesh_fs(in: MeshOut) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let t = face_texel(in.world, n);
    let look = patterned(i32(round(in.more.y)), t, in.paint);
    let base = palette_colour(look.x, look.y);
    // Lit at the texel's own middle: a lamp's rings fall on texels.
    let p = (floor(in.world * 16.0) + 0.5) / 16.0;
    var sky = in.more.x;
    // No shadow (the walker's own view) has no radius to divide by.
    if g.blob.w > 0.0 && n.y > 0.5 && abs(p.y - g.blob.y) < 0.1 {
        let under = (p.xz - g.blob.xz) / vec2<f32>(g.blob.w, g.blob.w * 0.6);
        if dot(under, under) < 1.0 {
            sky *= 0.25;
        }
    }
    let light = lighting(p, n, sky, 0.0);
    let colour = base * glowing(light.diffuse, in.paint.z);
    if g.eye.w > 1.5 {
        // Keep the set quieter than the character, like a background wash.
        let value = sqrt(brightness(colour));
        return vec4<f32>(palette_colour(0.0, 3.0 + steps(value, 4.0)*4.0), 1.0);
    }
    return vec4<f32>(press(colour), 1.0);
}

// ---- a sprite ----

struct Sprite {
    // In the world: its bottom left corner, and the way across and up it
    // (their length its size). On the screen: the same in clip space.
    origin: vec4<f32>,
    across: vec4<f32>,
    upward: vec4<f32>,
    // The world's directions for the sprite's own right, up and out.
    right: vec4<f32>,
    up: vec4<f32>,
    front: vec4<f32>,
    // On the screen (w = 1): the place in the world it is lit at.
    lit_at: vec4<f32>,
    // x: how much sky it sees; y, z: its size in texels.
    more: vec4<f32>,
};

@group(1) @binding(0) var<uniform> sprite: Sprite;
@group(1) @binding(1) var sprite_albedo: texture_2d<f32>;
@group(1) @binding(2) var sprite_normal: texture_2d<f32>;

struct SpriteOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn sprite_vs(@builtin(vertex_index) i: u32) -> SpriteOut {
    let u = f32(i & 1u);
    let v = f32((i >> 1u) & 1u);
    let at = sprite.origin.xyz + sprite.across.xyz * u + sprite.upward.xyz * v;
    var out: SpriteOut;
    if sprite.lit_at.w > 0.5 {
        // Over the picture, nearer than anything in it.
        out.clip = vec4<f32>(at.xy, 0.999, 1.0);
    } else {
        out.clip = g.view_proj * vec4<f32>(at, 1.0);
    }
    out.uv = vec2<f32>(u, 1.0 - v);
    return out;
}

// Outside the silhouette, not on top of it: even a one-texel strand
// keeps its colour. Clamp explicitly at the limits of the texture.
fn adjacent(p: vec2<i32>) -> vec4<f32> {
    let last = vec2<i32>(sprite.more.yz) - 1;
    return textureLoad(sprite_albedo, clamp(p, vec2<i32>(0), last), 0);
}

fn outlined(p: vec2<i32>) -> bool {
    return adjacent(p + vec2<i32>(1, 0)).a > 0.5 || adjacent(p - vec2<i32>(1, 0)).a > 0.5 ||
           adjacent(p + vec2<i32>(0, 1)).a > 0.5 || adjacent(p - vec2<i32>(0, 1)).a > 0.5;
}

// A weighted inside stroke only on abrupt folds. Use normals rather
// than changes in colour so patterns, eyes and freckles stay legible.
fn crease(p: vec2<i32>, n: vec3<f32>) -> bool {
    if adjacent(p).a < 0.5 { return false; }
    let other = textureLoad(sprite_normal, max(p, vec2<i32>(0)), 0).xyz * 2.0 - 1.0;
    return dot(n, other) < 0.40;
}

@fragment
fn sprite_fs(in: SpriteOut) -> @location(0) vec4<f32> {
    let size = sprite.more.yz;
    // Keep the print screen finer than the face when zoomed in. A whole
    // number of dots per source texel keeps it pinned to the drawing.
    let zoom = max(1.0, round(1.0 / max(abs(dpdx(in.uv.x)) * size.x, 0.001)));
    let screen = vec2<i32>(floor(in.uv * size * zoom));
    let texel = clamp(vec2<i32>(floor(in.uv * size)), vec2<i32>(0), vec2<i32>(size) - 1);
    let albedo = textureLoad(sprite_albedo, texel, 0);
    if albedo.a < 0.5 {
        if g.eye.w > 0.5 && outlined(texel) {
            return vec4<f32>(palette_colour(0.0, 0.0), 1.0);
        }
        discard;
    }
    let stored = textureLoad(sprite_normal, texel, 0);
    let own = stored.xyz * 2.0 - 1.0;
    let n = normalize(sprite.right.xyz * own.x + sprite.up.xyz * own.y + sprite.front.xyz * own.z);
    // Lit at the texel's own middle.
    let middle = (vec2<f32>(texel) + 0.5) / size;
    var p = sprite.origin.xyz + sprite.across.xyz * middle.x + sprite.upward.xyz * (1.0 - middle.y);
    if sprite.lit_at.w > 0.5 {
        p = sprite.lit_at.xyz;
    }
    let base = palette_colour(albedo.r * 255.0, albedo.g * 7.0);
    let light = lighting(p, n, sprite.more.x, albedo.b);
    if g.eye.w < 0.5 {
        return vec4<f32>(press(base * glowing(light.diffuse, stored.a) + light.glint * 0.7), 1.0);
    }
    // Cel paint: separate the hue of the light from its strength, then
    // cut the diffuse into a cool shadow, a middle tone and a lit face.
    let power = brightness(light.diffuse);
    let hue = light.diffuse / max(power, 0.04);
    let band = select(select(0.24, 0.58, power > 0.34), 1.30, power > 0.70);
    let tint = select(vec3<f32>(0.74, 0.76, 1.1), vec3<f32>(1.08, 1.0, 0.94), power > 0.70);
    let fill = hue * tint * band;
    let glint = select(vec3<f32>(0.0), light.glint, brightness(light.glint) > 0.15);
    var colour = base * glowing(fill, stored.a) + glint;
    if stored.a == 0.0 && (crease(texel - vec2<i32>(1,0), own) || crease(texel - vec2<i32>(0,1), own)) {
        colour *= 0.24;
    }
    if g.eye.w > 1.5 {
        return vec4<f32>(print_tone(sqrt(brightness(colour)), screen), 1.0);
    }
    return vec4<f32>(press(colour), 1.0);
}
