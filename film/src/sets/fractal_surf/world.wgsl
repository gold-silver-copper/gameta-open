// The far world: the one field every region's world makes together
// (`world_at`, the library `world_gen::explore::gpu::library`, appended
// after this file; its numbers in group 1) raymarched at a fraction of
// the window into an HDR target, wherever the chunks (`chunks.wgsl`) do
// not already cover the view. `air.wgsl` comes first.

// How far the chunks' surface is at each march pixel (alpha; 0 none).
@group(0) @binding(1) var cover: texture_2d<f32>;

const STEPS: i32 = 64;
const COVER_TAPS: array<vec2<i32>, 5> = array<vec2<i32>, 5>(
    vec2<i32>(0, 0),
    vec2<i32>(1, 0),
    vec2<i32>(-1, 0),
    vec2<i32>(0, 1),
    vec2<i32>(0, -1),
);

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

const TAPS: array<vec3<f32>, 4> = array<vec3<f32>, 4>(
    vec3<f32>(1.0, -1.0, -1.0),
    vec3<f32>(-1.0, -1.0, 1.0),
    vec3<f32>(-1.0, 1.0, -1.0),
    vec3<f32>(1.0, 1.0, 1.0),
);

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let w = u.screen.x;
    let h = u.screen.y;
    // This target is a fraction of the march's size: each frame it holds
    // one pixel of every FAR_BLOCK by FAR_BLOCK block of the march's, each in its
    // turn (`u.fill.w`), and the resolve keeps the rest from the frames
    // before. The far world is far, hazed and dear to march.
    // And of that picture only one band a frame is marched, where a
    // world's field is dear (`render::FarShare`): every so-manieth 8 by 8
    // tile (whole tiles: a lone pixel left out of a GPU's group of pixels
    // saves nothing, the group runs as long as its dearest).
    let code = i32(u.fill.w);
    if code < 0 {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let turn = code % 1000;
    let bands = max(code / 100000, 1);
    let tile = vec2<i32>(frag.xy) / 8;
    if (tile.x + tile.y * 3) % bands != (code / 1000) % 100 {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let at = vec2<i32>(frag.xy) * FAR_BLOCK + vec2<i32>(turn % FAR_BLOCK, turn / FAR_BLOCK);
    let fj = vec2<f32>(at) + vec2<f32>(0.5) + u.jit.xy;
    let uv = vec2<f32>(fj.x / w * 2.0 - 1.0, 1.0 - fj.y / h * 2.0);
    let th = u.eye.w;
    let dir = normalize(u.fwd.xyz + u.right.xyz * uv.x * th + u.up.xyz * uv.y * th * h / w);
    let eye = u.eye.xyz;
    // A march pixel's width a metre out, and the window's (detail is
    // chosen by the window's pixel; the temporal resolve rebuilds it).
    let pix = 2.0 * th / w;
    let lod_pix = 2.0 * th / u.jit.z;
    let far = u.air.y;
    // What the chunks hide is theirs to draw: where they cover this pixel
    // and those beside it, nothing is marched.
    let top = vec2<i32>(textureDimensions(cover)) - vec2<i32>(1);
    var covered = true;
    for (var k = 0; k < 5; k++) {
        let q = clamp(at + COVER_TAPS[k], vec2<i32>(0), top);
        covered = covered && textureLoad(cover, q, 0).a > 0.0;
    }
    if covered {
        return vec4<f32>(0.0);
    }
    // One loop asks the field for everything: the march's steps, then,
    // at a hit, the normal's four taps and the two taps out along it for
    // the surface's openness. The field holds every world inlined, so it
    // is called in one place only (a second call would hold them twice).
    var t = u.jit.w;
    var hit = false;
    var cell = u.air.z;
    var ws: WorldSample;
    var p = eye;
    var e = 0.02;
    var n = vec3<f32>(0.0);
    var taps = vec2<f32>(0.0);
    // 0: marching; 1 to 4: the normal's taps; 5 and 6: the openness's.
    var phase = 0;
    for (var i = 0; i < STEPS + 6; i++) {
        var q = p;
        if phase == 0 {
            q = eye + dir * t;
            cell = max(t * lod_pix * 4.0 * u.far.x, u.air.z);
        } else if phase <= 4 {
            q = p + TAPS[phase - 1] * e;
        } else {
            q = p + n * cell * 0.6 * f32(phase - 4);
        }
        var w = world_at(q, cell);
        w.s.d = max(w.s.d, clip_sdf(q));
        if phase == 0 {
            if w.s.d < max(0.01, t * pix * 0.7) {
                hit = true;
                ws = w;
                p = q;
                e = max(0.02, max(t * lod_pix, cell * 0.25));
                phase = 1;
                continue;
            }
            t += min(w.s.d, u.air.w);
            if t >= far || f32(i) * u.far.x >= f32(STEPS) {
                break;
            }
        } else if phase <= 4 {
            n += TAPS[phase - 1] * w.s.d;
            if phase == 4 {
                n = normalize(n);
            }
            phase += 1;
        } else {
            taps[phase - 5] = w.s.d;
            phase += 1;
            if phase > 6 {
                break;
            }
        }
    }
    let depth = t * DEPTH;
    if !hit {
        if t < far {
            // Out of steps short of the sky: something far, in its fog.
            let f = fog_of(t);
            return vec4<f32>(mix(u.horizon.rgb * 0.6, fog_colour(dir), max(f, 0.6)), depth);
        }
        return vec4<f32>(sky(dir), far * DEPTH);
    }
    let ao = occlusion(ws.s.d, taps, cell);
    // Lit as the far march lights it.
    var rgb = vec3<f32>(0.1);
    var glow = 0.0;
    if ws.region != NO_WORLD {
        let paint = surface_between(ws.s, ao, ws.region, ws.other, ws.share);
        var albedo = regions[ws.region].look.x;
        if ws.other != NO_WORLD {
            albedo = mix(albedo, regions[ws.other].look.x, ws.share);
        }
        rgb = paint.rgb * albedo;
        glow = 1.0 - paint.a;
    }
    var col = lit(rgb, glow, n, 1.0);
    col += level_lines(rgb, n, p.y, t, pix);
    col = mix(col, fog_colour(dir), fog_of(t));
    return vec4<f32>(col, depth);
}

