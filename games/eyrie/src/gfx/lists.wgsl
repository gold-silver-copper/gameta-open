// What the game draws as lists: lit triangles (birds, feathers, items),
// lines (rings, the air, vapour, speed), and the murmuration as soft dots.

struct LOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_list(@location(0) pos: vec3<f32>, @location(1) color: vec4<f32>) -> LOut {
    var o: LOut;
    o.world = pos;
    o.clip = u.view_proj * vec4<f32>(pos, 1.0);
    o.color = vec4<f32>(srgb_decode(color.rgb / 255.0), color.a);
    return o;
}

@vertex
fn vs_list_shadow(@location(0) pos: vec3<f32>, @location(1) color: vec4<f32>) -> @builtin(position) vec4<f32> {
    return u.shadow_vp * vec4<f32>(pos, 1.0);
}

@fragment
fn fs_solid(i: LOut) -> @location(0) vec4<f32> {
    // Lit on the CPU from the flight state; the land's shadow dims it
    // unless u.ambient.w disables terrain shadowing for solid lists.
    let sun = select(sun_seen(i.world), 1.0, u.ambient.w > 0.5);
    let shade = mix(0.5, 1.0, sun);
    // A glint off the feathers: the face's own normal (from the screen
    // derivatives), turned toward the eye, catching the sun.
    var n = normalize(cross(dpdx(i.world), dpdy(i.world)));
    let v = normalize(u.cam.xyz - i.world);
    if (dot(n, v) < 0.0) {
        n = -n;
    }
    let glint = pow(max(dot(reflect(-v, n), u.sun.xyz), 0.0), 24.0) * 0.35 * sun;
    let lit = i.color.rgb * shade + u.sun_col.rgb * glint;
    return vec4<f32>(haze(lit, i.world), 1.0);
}

@fragment
fn fs_glow(i: LOut) -> @location(0) vec4<f32> {
    // Light added to the scene, thinned by the air on its way.
    let dist = length(i.world - u.cam.xyz);
    let k = exp(-dist / 6000.0);
    return vec4<f32>(i.color.rgb * i.color.a * k, 0.0);
}

struct DOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) corner: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_dot(@builtin(vertex_index) v: u32, @location(0) at: vec4<f32>) -> DOut {
    let corner = vec2<f32>(f32(v & 1u), f32((v >> 1u) & 1u)) * 2.0 - 1.0;
    let c = u.view_proj * vec4<f32>(at.xyz, 1.0);
    let focal = u.screen.x * 0.5 / u.right.w;
    let px = at.w * focal / max(c.w, 0.01);
    let shown = max(px, 1.3);
    var o: DOut;
    o.clip = c + vec4<f32>(corner * shown / u.screen.xy * c.w, 0.0, 0.0);
    o.corner = corner;
    let p = at.xyz;
    let ink = haze(vec3<f32>(0.012, 0.011, 0.016), p);
    o.color = vec4<f32>(ink, min(1.0, (px / 1.3) * (px / 1.3)) * 0.9);
    return o;
}

@fragment
fn fs_dot(i: DOut) -> @location(0) vec4<f32> {
    let r = dot(i.corner, i.corner);
    if (r > 1.0) {
        discard;
    }
    let a = i.color.a * (1.0 - r * r);
    return vec4<f32>(i.color.rgb * a, a);
}

// Specks in the air around the camera, made in the shader: snow in winter,
// otherwise seeds and pollen that only show where they catch the sun.
// Each lives in a box that wraps around the camera, drifting with the wind.
const MOTE_BOX: f32 = 60.0;

struct MOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) corner: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_mote(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> MOut {
    let corner = vec2<f32>(f32(v & 1u), f32((v >> 1u) & 1u)) * 2.0 - 1.0;
    let fi = f32(i);
    let seed = vec3<f32>(hash2(vec2<f32>(fi, 1.7)), hash2(vec2<f32>(fi, 5.3)), hash2(vec2<f32>(fi, 9.1)));
    let snow = u.weather.x > 2.5;
    let fall = select(0.15, 1.1, snow);
    let t = u.cam.w;
    let drift = vec3<f32>(u.wind.x, -fall, u.wind.y) * t * select(0.3, 0.8, snow)
        + vec3<f32>(sin(t * 0.7 + fi), sin(t * 0.5 + fi * 1.3) * 0.3, cos(t * 0.6 + fi * 0.7)) * 1.5;
    // Wrapped into a box around the camera.
    let p = u.cam.xyz + (fract(seed + drift / MOTE_BOX - u.cam.xyz / MOTE_BOX) - 0.5) * MOTE_BOX;
    let c = u.view_proj * vec4<f32>(p, 1.0);
    let focal = u.screen.x * 0.5 / u.right.w;
    let size = select(0.012, 0.035, snow);
    let px = size * focal / max(c.w, 0.01);
    let shown = max(px, 0.8);
    var o: MOut;
    o.clip = c + vec4<f32>(corner * shown / u.screen.xy * c.w, 0.0, 0.0);
    o.corner = corner;
    let d = length(p - u.cam.xyz);
    let near = 1.0 - smoothstep(MOTE_BOX * 0.3, MOTE_BOX * 0.5, d);
    let cover = min(1.0, px / 0.8);
    var col: vec3<f32>;
    var a: f32;
    if (snow) {
        col = u.sun_col.rgb * 0.6 + u.ambient.rgb * 1.6;
        a = 0.8 * cover * near;
    } else {
        // Seen against the sun they glint; otherwise barely there.
        let v = normalize(p - u.cam.xyz);
        let glint = henyey(dot(v, u.sun.xyz), 0.8) * 3.0;
        col = u.sun_col.rgb * (0.4 + glint) * vec3<f32>(1.0, 0.9, 0.7);
        a = clamp(0.15 + glint * 0.3, 0.0, 0.9) * cover * near * u.sun.w;
    }
    o.color = vec4<f32>(col, a * u.weather.y);
    return o;
}

@fragment
fn fs_mote(i: MOut) -> @location(0) vec4<f32> {
    let r = dot(i.corner, i.corner);
    if (r > 1.0) {
        discard;
    }
    let a = i.color.a * (1.0 - r);
    return vec4<f32>(i.color.rgb * a, a);
}

// Soft coloured puffs: spray off the sea, dust off the land.
@vertex
fn vs_sprite(@builtin(vertex_index) v: u32, @location(0) at: vec4<f32>, @location(1) color: vec4<f32>) -> DOut {
    let corner = vec2<f32>(f32(v & 1u), f32((v >> 1u) & 1u)) * 2.0 - 1.0;
    let c = u.view_proj * vec4<f32>(at.xyz, 1.0);
    let focal = u.screen.x * 0.5 / u.right.w;
    let px = at.w * focal / max(c.w, 0.01);
    let shown = max(px, 1.0);
    var o: DOut;
    o.clip = c + vec4<f32>(corner * shown / u.screen.xy * c.w, 0.0, 0.0);
    o.corner = corner;
    let lit = color.rgb * (u.sun_col.rgb * max(u.sun.y, 0.2) + u.ambient.rgb * 1.5);
    o.color = vec4<f32>(haze(lit, at.xyz), color.a * min(1.0, px));
    return o;
}

// A line as a quad a few pixels wide, its ends clipped to the near plane.
fn line_quad(v: u32, a: vec3<f32>, ca: vec4<f32>, b: vec3<f32>, cb: vec4<f32>, width: f32) -> LOut {
    var pa = u.view_proj * vec4<f32>(a, 1.0);
    var pb = u.view_proj * vec4<f32>(b, 1.0);
    var wa = a;
    var wb = b;
    let near = 0.2;
    if (pa.w < near && pb.w < near) {
        var o: LOut;
        o.clip = vec4<f32>(2.0, 2.0, 0.0, 1.0);
        return o;
    }
    if (pa.w < near) {
        let t = (near - pa.w) / (pb.w - pa.w);
        pa = mix(pa, pb, t);
        wa = mix(a, b, t);
    }
    if (pb.w < near) {
        let t = (near - pb.w) / (pa.w - pb.w);
        pb = mix(pb, pa, t);
        wb = mix(b, a, t);
    }
    // In pixels.
    let px = u.screen.xy * 0.5;
    let sa = pa.xy / pa.w * px;
    let sb = pb.xy / pb.w * px;
    var dir = sb - sa;
    if (dot(dir, dir) < 1e-6) {
        dir = vec2<f32>(1.0, 0.0);
    }
    let side = normalize(vec2<f32>(-dir.y, dir.x)) * width;
    let end = (v >> 1u) & 1u;
    let s = select(-1.0, 1.0, (v & 1u) == 1u);
    var o: LOut;
    if (end == 0u) {
        o.clip = vec4<f32>((sa + side * s) / px * pa.w, pa.zw);
        o.world = wa;
        o.color = ca;
    } else {
        o.clip = vec4<f32>((sb + side * s) / px * pb.w, pb.zw);
        o.world = wb;
        o.color = cb;
    }
    return o;
}

// Half a line's width in pixels: `px` wide at 1000 pixels tall, wider on
// bigger windows, never under a pixel and a bit (no anti-aliasing here).
fn line_width(px: f32) -> f32 {
    return max(px, px * u.screen.y / 1000.0) * 0.5;
}

@vertex
fn vs_line(@builtin(vertex_index) v: u32, @location(0) a: vec3<f32>, @location(1) ca: vec4<f32>, @location(2) b: vec3<f32>, @location(3) cb: vec4<f32>) -> LOut {
    var o = line_quad(v, a, ca, b, cb, line_width(1.3));
    o.color = vec4<f32>(srgb_decode(o.color.rgb / 255.0), o.color.a);
    return o;
}

@vertex
fn vs_glow_line(@builtin(vertex_index) v: u32, @location(0) a: vec3<f32>, @location(1) ca: vec4<f32>, @location(2) b: vec3<f32>, @location(3) cb: vec4<f32>) -> LOut {
    var o = line_quad(v, a, ca, b, cb, line_width(1.8));
    // Glow colours are light, faded in linear terms.
    o.color = vec4<f32>(o.color.rgb / 255.0, o.color.a);
    return o;
}
