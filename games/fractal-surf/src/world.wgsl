// The far world: the one field every region's world makes together
// (`world_at`, the library `world_gen::explore::gpu::library`, appended
// after this file; its numbers in group 1) raymarched at a fraction of
// the window into an HDR target, wherever the chunks (`chunks.wgsl`) do
// not already cover the view. `air.wgsl` comes first.

// How far the chunks' surface is at each march pixel (alpha; 0 none).
@group(0) @binding(1) var cover: texture_2d<f32>;

// The fine islands can keep a ray grazing the archipelago for several
// kilometres. Do not turn exhaustion into an opaque wall across the sky.
const STEPS: i32 = select(96, 144, ISLAND_AIR || PLANETS);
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
    let grid = u.far.xz;
    let centre = frag.xy / grid;
    let uv = (frag.xy + u.jit.xy) / grid * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let th = u.eye.w;
    let dir = normalize(u.fwd.xyz + u.right.xyz * uv.x * th + u.up.xyz * uv.y * th / u.far.w);
    let eye = u.eye.xyz;
    let pix = 2.0 * th / u.jit.z;
    let far = u.air.y;
    // Leave one ray of overlap at silhouettes. Check the footprint on
    // the cover grid, not just five adjacent window pixels at the ray.
    let top = vec2<i32>(textureDimensions(cover)) - 1;
    var covered = true;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let at = centre + vec2<f32>(f32(x), f32(y)) / grid;
            let q = clamp(vec2<i32>(at * u.screen.xy), vec2<i32>(0), top);
            covered = covered && textureLoad(cover, q, 0).a > 0.0;
        }
    }
    if covered { return vec4<f32>(0.0); }
    // One loop asks the field for everything: the march's steps, then,
    // at a hit, the normal's four taps and the two taps out along it for
    // the surface's openness. The field holds every world inlined, so it
    // is called in one place only (a second call would hold them twice).
    var t = u.jit.w;
    var hit = false;
    var cell = COARSEST_CELL;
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
            // Keep the outer mesh's cell through the join. Farther out
            // resolve to the reconstructed picture, not this frame's
            // ray spacing: budget changes must not move the surface.
            let beyond = smoothstep(u.air.z, u.air.z + 600.0, t);
            cell = mix(COARSEST_CELL, max(COARSEST_CELL, t * pix * select(4.0, 2.5, ISLAND_AIR || PLANETS)), beyond);
        } else if phase <= 4 {
            q = p + TAPS[phase - 1] * e;
        } else {
            q = p + n * cell * 0.6 * f32(phase - 4);
        }
        var w = world_at(q, cell);
        if HAS_CLIP { w.s.d = max(w.s.d, clip_sdf(q)); }
        if phase == 0 {
            // In the Chasm even a very wide pixel mustn't turn the
            // guaranteed clearance between two galleries into a hit.
            let radius = cell * select(0.10, 0.06, ISLAND_AIR || PLANETS);
            if w.s.d < select(radius, min(radius, COARSEST_CELL), u.chart.w < 0.0) {
                hit = true;
                ws = w;
                p = q;
                e = cell * 0.18;
                phase = 1;
                continue;
            }
            t += min(w.s.d, u.air.w);
            if t >= far || i + 1 >= STEPS {
                break;
            }
        } else if phase <= 4 {
            n += TAPS[phase - 1] * w.s.d;
            if phase == 4 {
                n = normalize_or(n, -dir);
                if dot(n, dir) > 0.0 { n = -n; }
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
        if !PLANETS && t < far && (!ISLAND_AIR || dir.y < 0.0) {
            // Out of steps short of the sky: something far, in its fog.
            let f = fog_of(t);
            return vec4<f32>(mix(u.horizon.rgb * 0.6, fog_colour(dir), max(f, 0.6)), depth);
        }
        // Sky is composited after reconstruction, never stored as colour.
        return vec4<f32>(0.0, 0.0, 0.0, -far * DEPTH);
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
    // The planetary estimates take deliberately short steps on the
    // folded walls. Low raw openness there doesn't imply deep shade.
    let sun = select(smoothstep(0.22, 0.78, ao), smoothstep(0.25, 0.40, ao), PLANETS);
    var col = lit(rgb, glow, n, sun);
    if u.chart.w != 0.0 {
        let footprint = t * pix / max(0.1, -dot(n, dir));
        col = glaze(col, p, n, dir, sun, footprint, vec4<f32>(rgb, glow), t);
    }
    col += level_lines(rgb, n, p.y, t, pix);
    col += rim_light(n, dir, ao);
    col = apply_air(col, dir, t, p.y - eye.y);
    return vec4<f32>(col, depth);
}

