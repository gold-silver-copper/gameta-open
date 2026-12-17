// The finish: the resolved HDR picture (the window's size), tone mapped
// (ACES, fitted), graded for the region (exposure, white balance,
// saturation, contrast), with a soft vignette; and at speed, colour fringes
// growing at the screen's edges with the square of the rush.

struct P {
    // x, y: window size; z: rush 0..1; w: time.
    size: vec4<f32>,
    // exposure, saturation, contrast, warmth.
    grade: vec4<f32>,
    // The white balance, a matrix on linear colour (its columns): a
    // region's temperature and tint, as hyper-surf's grade shifts the
    // white point by them.
    balance0: vec4<f32>,
    balance1: vec4<f32>,
    balance2: vec4<f32>,
    // The camera: eye (metres from the view's origin; w tan of half the
    // view across) and its axes.
    eye: vec4<f32>,
    fwd: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    // A scene's effects (`render::FX`): 0 water (height, on, fog rate,
    // time); 1 moon (toward it; w its disc's radius, radians); 2 its light
    // (w the glitter); 3 the sky overhead (w the aircraft on); 4 the haze
    // (w the swell); 5 the aircraft (x, y on screen, wingspan a share of
    // the width, bank); 6, 7 the spotlights on the water (x, z, radius,
    // brightness); 8 the splashes (x, z of the first, z step, its time);
    // 9 (count, time between, life, height); 10 the deep water's colour.
    fx: array<vec4<f32>, 14>,
};
@group(0) @binding(0) var<uniform> post: P;
@group(0) @binding(1) var low: texture_2d<f32>;
@group(0) @binding(2) var low_s: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

fn fxhash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn fxnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u2 = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(fxhash(i), fxhash(i + vec2<f32>(1.0, 0.0)), u2.x),
        mix(fxhash(i + vec2<f32>(0.0, 1.0)), fxhash(i + vec2<f32>(1.0, 1.0)), u2.x),
        u2.y,
    );
}

// The ray through a window pixel.
fn ray(frag: vec2<f32>) -> vec3<f32> {
    let w = post.size.x;
    let h = post.size.y;
    let th = post.eye.w;
    let uv = frag / vec2<f32>(w, h);
    return normalize(post.fwd.xyz + post.right.xyz * (uv.x * 2.0 - 1.0) * th + post.up.xyz * (1.0 - uv.y * 2.0) * th * h / w);
}

// A point's place on screen (uv) and its distance along the view (z).
fn project(x: vec3<f32>) -> vec3<f32> {
    let v = x - post.eye.xyz;
    let z = dot(v, post.fwd.xyz);
    let th = post.eye.w;
    let a = post.size.y / post.size.x;
    let sx = dot(v, post.right.xyz) / (max(z, 1e-3) * th);
    let sy = dot(v, post.up.xyz) / (max(z, 1e-3) * th * a);
    return vec3<f32>(sx * 0.5 + 0.5, 0.5 - sy * 0.5, z);
}

fn depth_at(uv: vec2<f32>) -> f32 {
    let q = vec2<i32>(clamp(uv, vec2<f32>(0.0), vec2<f32>(0.9999)) * post.size.xy);
    return textureLoad(low, q, 0).a / DEPTH;
}

// The swell's slope at a point of the water, fading with distance.
fn swell(p0: vec2<f32>, t: f32, far: f32) -> vec2<f32> {
    // A flood carries its swell down the valley (toward +z).
    let p = p0 - vec2<f32>(0.0, t * select(0.0, post.fx[13].w, post.fx[12].z > 0.0));
    var g = vec2<f32>(0.0);
    var a = 0.06 * post.fx[4].w;
    var k = 0.35;
    var d = vec2<f32>(0.8, 0.6);
    for (var i = 0; i < 6; i++) {
        let ph = dot(p, d) * k + t * sqrt(9.8 * k);
        g += d * cos(ph) * a * k;
        d = vec2<f32>(d.x * 0.8 - d.y * 0.6, d.x * 0.6 + d.y * 0.8);
        k *= 1.9;
        a *= 0.62;
    }
    // Fine chop by noise.
    let e = 0.15;
    let n0 = fxnoise(p * 1.7 + vec2<f32>(t * 0.6, 0.0));
    let nx = fxnoise(p * 1.7 + vec2<f32>(t * 0.6 + e, 0.0));
    let nz = fxnoise(p * 1.7 + vec2<f32>(t * 0.6, e));
    g += vec2<f32>(nx - n0, nz - n0) / e * 0.05 * post.fx[4].w;
    return g / (1.0 + far * 0.004);
}

// The window's picture along a reflected ray from `x`: marched across the
// screen until it passes behind what the picture holds; the sky over it
// where it leaves the screen.
fn reflected(x: vec3<f32>, r: vec3<f32>) -> vec3<f32> {
    var s = max(2.0, length(x - post.eye.xyz) * 0.04);
    for (var i = 0; i < 28; i++) {
        let y = x + r * s;
        let q = project(y);
        if q.z < 0.5 || q.x < 0.0 || q.x > 1.0 || q.y < 0.0 {
            break;
        }
        if q.y <= 1.0 {
            let d = depth_at(q.xy);
            let dist = length(y - post.eye.xyz);
            if dist > d && dist < d * 1.6 + 30.0 {
                return textureSampleLevel(low, low_s, q.xy, 0.0).rgb;
            }
        }
        s *= 1.3;
    }
    return mix(post.fx[4].rgb, post.fx[3].rgb, clamp(r.y * 2.0, 0.0, 1.0));
}

fn sd_box(p: vec2<f32>, b: vec2<f32>) -> f32 {
    let d = abs(p) - b;
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
}

// An aircraft seen from behind (a Lancaster, the bomb slung under it),
// in units of half its span.
fn aircraft(q: vec2<f32>) -> f32 {
    let ax = abs(q.x);
    // Wings, thinning outward, a little dihedral on the outer panels.
    let wy = q.y - 0.035 * max(ax - 0.3, 0.0);
    var d = sd_box(vec2<f32>(ax * 0.5, wy), vec2<f32>(0.5, 0.012 + 0.012 * (1.0 - ax)));
    d = max(d, ax - 1.0);
    // Fuselage, end on.
    d = min(d, length(q / vec2<f32>(0.065, 0.075)) - 1.0);
    d = min(d, length((q - vec2<f32>(0.0, 0.07)) / vec2<f32>(0.03, 0.035)) - 1.0);
    // Engines.
    d = min(d, length(vec2<f32>(ax - 0.2, q.y + 0.01) / vec2<f32>(0.04, 0.045)) - 1.0);
    d = min(d, length(vec2<f32>(ax - 0.42, q.y + 0.004) / vec2<f32>(0.036, 0.042)) - 1.0);
    // Tailplane and the twin fins.
    d = min(d, sd_box(q - vec2<f32>(0.0, 0.03), vec2<f32>(0.3, 0.008)));
    d = min(d, sd_box(vec2<f32>(ax - 0.3, q.y - 0.07), vec2<f32>(0.012, 0.08)));
    // The bouncing bomb under the belly: a drum, end on.
    d = min(d, length(q - vec2<f32>(0.0, -0.085)) - 0.05);
    return d;
}

// How hard the finish sharpens (0 none).
const SHARPEN: f32 = 0.6;

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy / post.size.xy;
    let c = uv - vec2<f32>(0.5);
    let rush = post.size.z;
    // Fringes: red and blue pulled apart along the radius, with rush squared.
    let k = c * rush * rush * 0.0025;
    var hdr = vec3<f32>(
        textureSample(low, low_s, uv + k).r,
        textureSample(low, low_s, uv).g,
        textureSample(low, low_s, uv - k).b,
    );
    if post.balance0.w < 0.5 {
        // Sharpen the reconstructed picture: the centre pushed away from its
        // four neighbours' mean, held inside their range (no halos).
        let px = 1.0 / post.size.xy;
        let m = textureSample(low, low_s, uv).rgb;
        let n0 = textureSample(low, low_s, uv + vec2<f32>(px.x, 0.0)).rgb;
        let n1s = textureSample(low, low_s, uv - vec2<f32>(px.x, 0.0)).rgb;
        let n2s = textureSample(low, low_s, uv + vec2<f32>(0.0, px.y)).rgb;
        let n3 = textureSample(low, low_s, uv - vec2<f32>(0.0, px.y)).rgb;
        let lo = min(min(min(n0, n1s), min(n2s, n3)), m);
        let hi = max(max(max(n0, n1s), max(n2s, n3)), m);
        // Hard on soft detail, backing off where the neighbourhood is already
        // high contrast (there it would only lift speckle).
        let spread = (hi - lo) / (hi + vec3<f32>(0.05));
        let amount = SHARPEN * (1.0 - smoothstep(0.25, 0.7, max(spread.r, max(spread.g, spread.b))));
        let sharp = clamp(m + amount * (m - (n0 + n1s + n2s + n3) * 0.25), lo, hi);
        hdr += sharp - m;
    }
    // Speed: the edges of the view streak toward the centre, and thin wind
    // lines run outward, both with the square of the rush.
    let r = length(c);
    let streak = rush * rush * smoothstep(0.18, 0.62, r);
    if (streak > 0.01) {
        var acc = vec3<f32>(0.0);
        for (var j = 1; j <= 6; j++) {
            acc += textureSample(low, low_s, uv - c * f32(j) * 0.014 * streak).rgb;
        }
        hdr = mix(hdr, acc / 6.0, streak * 0.85);
        let a = atan2(c.y, c.x);
        let lane = floor(a * 90.0);
        let seed = fract(sin(lane * 12.9898) * 43758.5453);
        let dash = fract(r * 2.5 - post.size.w * (1.6 + seed * 1.4) + seed * 7.0);
        let thin = 1.0 - smoothstep(0.05, 0.15, abs(fract(a * 90.0) - 0.5) * 2.0);
        let wind = step(0.86, seed) * smoothstep(0.0, 0.1, dash) * (1.0 - smoothstep(0.25, 0.4, dash)) * thin;
        hdr += vec3<f32>(wind * streak * 0.5);
    }
    hdr = scene_fx(frag.xy, hdr);
    hdr *= post.grade.x;
    let warm = post.grade.w;
    hdr *= vec3<f32>(1.0 + warm, 1.0, 1.0 - warm);
    hdr = max(mat3x3<f32>(post.balance0.xyz, post.balance1.xyz, post.balance2.xyz) * hdr, vec3<f32>(0.0));
    var col = aces(hdr);
    let l = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
    col = mix(vec3<f32>(l), col, post.grade.y);
    col = clamp((col - vec3<f32>(0.5)) * post.grade.z + vec3<f32>(0.5), vec3<f32>(0.0), vec3<f32>(1.0));
    let r2 = dot(c, c) * 2.0;
    col *= 1.0 - (0.22 + 0.25 * rush) * r2 * r2;
    // A little dither so the sky's long gradients don't band at 8 bits.
    // (in the display's own steps: sRGB, a triangle-shaped noise of one step)
    let n1 = fract(sin(dot(frag.xy, vec2<f32>(12.9898, 78.233))) * 43758.5453);
    let n2 = fract(sin(dot(frag.xy, vec2<f32>(39.3467, 11.135))) * 24634.6345);
    let srgb = pow(max(col, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)) + vec3<f32>((n1 + n2 - 1.0) / 255.0);
    col = pow(max(srgb, vec3<f32>(0.0)), vec3<f32>(2.2));
    return vec4<f32>(col, 1.0);
}

fn scene_fx(frag: vec2<f32>, base: vec3<f32>) -> vec3<f32> {
    var hdr = base;
    let dir = ray(frag);
    let d = depth_at(frag / post.size.xy);
    let time = post.fx[0].w;
    var seen = d;
    // The scene's own sky where nothing stands: 1 a clear night, stars
    // and thin cloud; 2 a low overcast at dawn.
    let mode = post.fx[11].z;
    // Over a crest (fx[11].w over the water, when set) nothing stands:
    // what the far march ran out of steps on there is sky.
    let end = post.eye.xyz + dir * d;
    var over = post.fx[11].w > 0.0 && end.y > post.fx[0].x + post.fx[11].w + 30.0;
    // Past a breached wall only its floor's height stands.
    if post.fx[12].z > 0.0 && end.z < post.fx[12].y - 50.0 && end.y > post.fx[0].x + post.fx[12].w + 1.0 {
        over = true;
    }
    if mode > 0.5 && (d > 2500.0 || over) {
        let e = max(dir.y, 0.0);
        var col = mix(post.fx[4].rgb, post.fx[3].rgb, smoothstep(0.0, 0.35, e));
        let cp = dir.xz / max(dir.y, 0.03);
        var cloud = 0.0;
        var amp = 0.5;
        var f = 0.6;
        for (var o = 0; o < 5; o++) {
            cloud += amp * fxnoise(cp * f + vec2<f32>(time * 0.01 * f, 0.0));
            amp *= 0.5;
            f *= 2.1;
        }
        let toward = max(dot(dir, post.fx[1].xyz), 0.0);
        if mode < 1.5 {
            let g = floor(dir.xy / max(dir.z * dir.z, 0.2) * 300.0 + vec2<f32>(dir.z * 977.0));
            let star = step(0.997, fxhash(floor(vec2<f32>(atan2(dir.x, -dir.z), dir.y) * 420.0)));
            col += vec3<f32>(0.5, 0.55, 0.7) * star * smoothstep(0.02, 0.2, e) * 0.08;
            let c = smoothstep(0.45, 0.85, cloud) * smoothstep(0.0, 0.1, e);
            col = mix(col, post.fx[2].rgb * (0.05 + 0.6 * pow(toward, 8.0)), c * 0.8);
            let _g = g;
        } else if mode < 2.5 {
            let c = smoothstep(0.25, 0.75, cloud);
            col = mix(col * 1.2, post.fx[3].rgb * 0.6, c);
            col += post.fx[2].rgb * pow(toward, 6.0) * (1.0 - 0.7 * c) * 0.8;
        } else {
            // Before dawn: the sky paling from the east, the last stars
            // going out overhead, thin cloud dark against the glow.
            let star = step(0.998, fxhash(floor(vec2<f32>(atan2(dir.x, -dir.z), dir.y) * 420.0)));
            col += vec3<f32>(0.6, 0.65, 0.75) * star * smoothstep(0.25, 0.6, e) * 0.06;
            let glow = post.fx[2].rgb * (pow(toward, 3.0) * 0.5 + pow(toward, 12.0) * 0.6) * (1.0 - smoothstep(0.0, 0.4, e));
            col += glow;
            let c = smoothstep(0.5, 0.85, cloud) * smoothstep(0.0, 0.06, e);
            col = mix(col, post.fx[3].rgb * 0.55 + post.fx[2].rgb * pow(toward, 4.0) * 0.7, c * 0.7);
        }
        hdr = col;
    }
    // The moon, its disc mottled, its halo in the haze.
    if post.fx[1].w > 0.0 {
        let m = post.fx[1].xyz;
        let c = dot(dir, m);
        let ang = acos(clamp(c, -1.0, 1.0));
        let rad = post.fx[1].w;
        if d > 2500.0 {
            let disc = 1.0 - smoothstep(rad * 0.92, rad, ang);
            let local = (dir - m * c) / rad;
            let maria = 0.75 + 0.25 * fxnoise(vec2<f32>(dot(local, post.right.xyz), local.y) * 3.0 + vec2<f32>(5.0));
            hdr = mix(hdr, post.fx[2].rgb * 40.0 * maria, disc);
        }
        hdr += post.fx[2].rgb * (0.6 * exp(-ang / (rad * 3.0)) + 0.08 * exp(-ang / (rad * 20.0)));
    }
    // The water.
    let wat = post.fx[0];
    if wat.y > 0.5 && dir.y < 0.0 {
        let tw = (wat.x - post.eye.y) / dir.y;
        if tw > 0.0 && tw < d {
            seen = tw;
            let p = post.eye.xyz + dir * tw;
            let g = swell(p.xz, time, tw);
            let n = normalize(vec3<f32>(-g.x, 1.0, -g.y));
            var r = reflect(dir, n);
            r.y = abs(r.y);
            let cosi = max(dot(-dir, n), 0.0);
            let fres = 0.02 + 0.98 * pow(1.0 - cosi, 5.0);
            var col = reflected(p, r) * (0.25 + 0.75 * fres) + post.fx[10].rgb * (1.0 - fres);
            if post.fx[1].w > 0.0 {
                let m = post.fx[1].xyz;
                let s = max(dot(r, m), 0.0);
                col += post.fx[2].rgb * post.fx[2].w * (pow(s, 900.0) * 12.0 + pow(s, 90.0) * 0.6 + pow(s, 12.0) * 0.05);
            }
            // The spotlights, set to meet at the height to drop.
            for (var k = 6; k <= 7; k++) {
                let sp = post.fx[k];
                if sp.w > 0.0 {
                    let o = (p.xz - sp.xy) / sp.z;
                    col += vec3<f32>(1.0, 0.92, 0.75) * sp.w * exp(-dot(o, o) * 2.0) * (0.7 + 0.3 * fxnoise(p.xz * 3.0 + time));
                }
            }
            if post.fx[12].z > 0.0 {
                // The flood's foam: streaks drawn out down the valley,
                // thickest under the falls.
                let flow = post.fx[13].w;
                let fp = p.xz - vec2<f32>(post.fx[12].x, time * flow);
                var foam = 0.0;
                var fa = 0.5;
                var ff = vec2<f32>(0.045, 0.012);
                for (var o = 0; o < 4; o++) {
                    foam += fa * fxnoise(fp * ff + vec2<f32>(f32(o) * 3.7, 0.0));
                    fa *= 0.5;
                    ff *= 2.2;
                }
                let near_falls = exp(-max(p.z - post.fx[12].y, 0.0) / 450.0) * (1.0 - smoothstep(0.0, 1.0, abs(p.x - post.fx[12].x) / (post.fx[12].z * 6.0 + max(p.z - post.fx[12].y, 0.0) * 0.6)));
                let cover = smoothstep(0.62 - 0.35 * near_falls, 0.95 - 0.2 * near_falls, foam);
                // Mud-brown, churned: less of a mirror.
                col = mix(col, post.fx[10].rgb * 2.0 + post.fx[4].rgb * 0.25, 0.45);
                col = mix(col, (post.fx[3].rgb * 2.2 + post.fx[2].rgb * 0.5) * (0.7 + 0.3 * foam), cover * 0.85);
            }
            let f = 1.0 - exp(-pow(tw * wat.z, 2.0));
            hdr = mix(col, post.fx[4].rgb, f);
        }
    }
    if post.fx[12].z > 0.0 {
        hdr = torrent(frag, dir, seen, hdr);
    }
    // The bombs' splashes: columns of spray on the water, each rising and
    // falling back in its turn.
    let sp = post.fx[8];
    let sq = post.fx[9];
    for (var i = 0; i < i32(sq.x); i++) {
        let age = time - (sp.w + f32(i) * sq.y);
        if age <= 0.0 || age > sq.z {
            continue;
        }
        let big = 1.0 - 0.18 * f32(i);
        let h = sq.w * big * (1.0 - exp(-age * 2.5)) * (1.0 - 0.35 * smoothstep(sq.z * 0.4, sq.z, age));
        let b = vec3<f32>(sp.x + (fxhash(vec2<f32>(f32(i), 3.1)) - 0.5) * post.fx[11].x, wat.x, sp.y + sp.z * f32(i));
        let q0 = project(b);
        if q0.z < 1.0 || q0.z > seen {
            continue;
        }
        let q1 = project(b + vec3<f32>(0.0, h, 0.0));
        let px = (frag - q0.xy * post.size.xy);
        let tall = (q0.y - q1.y) * post.size.y;
        let f = -px.y / max(tall, 1.0);
        if f < -0.05 || f > 1.3 {
            continue;
        }
        // Half its width at that height, pixels.
        let wide = (h * 0.6 * (0.35 + 0.9 * clamp(f, 0.0, 1.0))) / (q0.z * post.eye.w) * 0.5 * post.size.x;
        let x = px.x / max(wide, 1.0);
        let n = fxnoise(vec2<f32>(x * 3.0, f * 6.0 - age * 2.0) + f32(i) * 7.0);
        let edge = 1.0 - smoothstep(0.5, 1.0, abs(x) + (n - 0.5) * 0.6);
        let top = 1.0 - smoothstep(0.75, 1.15, f + (n - 0.5) * 0.35);
        let fade = 1.0 - smoothstep(sq.z * 0.55, sq.z, age);
        let a = clamp(edge * top * fade * (0.35 + 0.65 * n * n), 0.0, 1.0);
        let lit = post.fx[2].rgb * (1.5 + 3.0 * n) + post.fx[3].rgb * 2.0;
        hdr = mix(hdr, lit, a * 0.6);
    }
    // The aircraft ahead, black on the moonlit water.
    let pl = post.fx[5];
    if post.fx[3].w > 0.5 {
        let span = pl.z * post.size.x * 0.5;
        var q = (frag - pl.xy * post.size.xy) / span;
        q.y = -q.y;
        let cb = cos(pl.w);
        let sb = sin(pl.w);
        q = vec2<f32>(cb * q.x + sb * q.y, -sb * q.x + cb * q.y);
        let ad = aircraft(q);
        let px = 1.0 / span;
        let a = 1.0 - smoothstep(-px, px, ad);
        let rim = (1.0 - smoothstep(0.0, 4.0 * px, -ad)) * smoothstep(-0.02, 0.06, q.y + 0.02);
        hdr = mix(hdr, post.fx[2].rgb * 0.02 + post.fx[2].rgb * rim * 0.5, a);
        // Exhaust glow behind each engine.
        for (var e = 0; e < 4; e++) {
            let ex = select(-1.0, 1.0, e >= 2) * select(0.2, 0.42, e % 2 == 1);
            let o = q - vec2<f32>(ex, -0.03);
            let flick = 0.8 + 0.2 * sin(time * 37.0 + f32(e) * 2.1);
            hdr += vec3<f32>(1.0, 0.45, 0.12) * flick * 0.08 * exp(-dot(o, o) / 0.0004);
        }
    }
    return hdr * select(1.0, post.fx[11].y, post.fx[11].y > 0.0);
}

fn hash3(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453);
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash3(i), hash3(i + vec3<f32>(1.0, 0.0, 0.0)), u.x),
        mix(hash3(i + vec3<f32>(0.0, 1.0, 0.0)), hash3(i + vec3<f32>(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(hash3(i + vec3<f32>(0.0, 0.0, 1.0)), hash3(i + vec3<f32>(1.0, 0.0, 1.0)), u.x),
        mix(hash3(i + vec3<f32>(0.0, 1.0, 1.0)), hash3(i + vec3<f32>(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}

fn fbm3(p: vec3<f32>) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    for (var o = 0; o < 4; o++) {
        v += a * noise3(q);
        q = q * 2.03 + vec3<f32>(1.7, 9.2, 3.1);
        a *= 0.5;
    }
    return v / 0.9375;
}

// The breach's water at `p`: how dense, how white (broken water), and
// how deep inside a billow (its shade).
fn breach_at(p: vec3<f32>, time: f32) -> vec3<f32> {
    let b = post.fx[12];
    let r = post.fx[13];
    let base = post.fx[0].x;
    let floor = base + b.w;
    let level = base + r.x;
    let v0 = r.y;
    let dz = p.z - b.y;
    var dens = 0.0;
    var white = 0.0;
    // The torrent: every stream line leaves the gap at its own height
    // and falls; h0 is where this one left.
    let s = max(dz, 0.0) / v0;
    let h0 = p.y + 4.9 * s * s;
    // The surface drawn down toward the lip.
    let top = level - 9.0 * smoothstep(-60.0, 10.0, dz);
    let half = b.z + (h0 - floor) * 0.55 - 4.0 + 5.0 * s;
    let ax = abs(p.x - b.x);
    if dz > -80.0 && h0 > floor - 1.0 && h0 < top && ax < half && p.y > base - 2.0 {
        let edge = smoothstep(0.0, 5.0 + 4.0 * s, half - ax) * smoothstep(0.0, 1.5, top - h0);
        let streak = fxnoise(vec2<f32>(p.x * 0.3, h0 * 0.25 - time * 1.4)) * 0.6
            + fxnoise(vec2<f32>(p.x * 1.3 + 4.0, h0 * 0.8 - time * 3.0)) * 0.4;
        let broken = smoothstep(0.3, 2.4, s);
        dens = edge * (0.15 + 0.5 * streak) * (1.0 - 0.6 * broken * (1.0 - streak));
        white = mix(0.1 + 0.6 * streak * smoothstep(-12.0, 3.0, dz), 0.8 + 0.2 * streak, broken);
    }
    // The spray boiling up where it lands, rising and drifting down the
    // valley.
    let land = b.y + v0 * sqrt(2.0 * max(level - base, 1.0) / 9.8);
    let o = p - vec3<f32>(b.x, base, land + 20.0);
    let reach = vec3<f32>(b.z * 1.5 + max(o.z, 0.0) * 0.35 + max(o.y, 0.0) * 0.45, 150.0, 90.0 + max(o.y, 0.0) * 0.3);
    let shape = length(o / reach);
    var m = 0.0;
    var shade = 0.0;
    if shape < 1.0 {
        let q = vec3<f32>(o.x * 0.022, (o.y - time * 6.0) * 0.022, o.z * 0.022 - time * 0.05);
        let n = fbm3(q + vec3<f32>(0.0, -time * 0.03, 0.0));
        // Billows: thick where the noise is high, thinning to the edge
        // and with height.
        let fall = 1.0 - shape;
        m = smoothstep(0.42, 0.68, n + fall * 0.45 - 0.25) * (0.35 + 0.65 * fall) * r.z * smoothstep(-70.0, -20.0, o.z);
        shade = smoothstep(0.45, 0.85, n);
    }
    let mist = m * 0.07;
    let total = dens + mist;
    let w = (dens * white + mist) / max(total, 1e-5);
    let sh = (mist * shade) / max(total, 1e-5);
    return vec3<f32>(total, w, sh);
}

// The breach in the dam, its torrent and its spray, marched through as a
// volume; a low mist over the flood.
fn torrent(frag: vec2<f32>, dir: vec3<f32>, seen: f32, base: vec3<f32>) -> vec3<f32> {
    let b = post.fx[12];
    let water = post.fx[0].x;
    let time = post.fx[0].w;
    let e = post.eye.xyz;
    let toward = max(dot(dir, post.fx[1].xyz), 0.0);
    // The light on it: the pale sky over it, the glow behind the dam.
    let sky = post.fx[3].rgb * 1.6 + post.fx[4].rgb * 0.7;
    let glow = post.fx[2].rgb * (0.25 + 1.4 * pow(toward, 5.0));
    let dark = post.fx[10].rgb * 1.5 + post.fx[4].rgb * 0.12;
    var out = base;
    // The low mist over the flood: as much as the ray passes through a
    // layer a few metres thick, broken by drifting noise.
    if dir.y < 0.0 {
        let tw = min((water - e.y) / dir.y, seen);
        let t8 = max((water + 8.0 - e.y) / dir.y, 0.0);
        let inside = max(tw - t8, 0.0);
        let at = e + dir * tw;
        let near_falls = exp(-max(at.z - b.y, 0.0) / 600.0);
        let n = fxnoise(at.xz * vec2<f32>(0.012, 0.006) - vec2<f32>(0.0, time * 0.05));
        let a = (1.0 - exp(-inside * 0.006 * post.fx[13].z)) * smoothstep(0.25, 0.75, n) * near_falls;
        out = mix(out, (sky + glow) * 0.9, a);
    }
    let lo = vec3<f32>(b.x - 260.0, water - 1.0, b.y - 85.0);
    let hi = vec3<f32>(b.x + 260.0, water + 240.0, b.y + 330.0);
    let inv = 1.0 / dir;
    let t0 = (lo - e) * inv;
    let t1 = (hi - e) * inv;
    let tn = max(max(min(t0.x, t1.x), min(t0.y, t1.y)), max(min(t0.z, t1.z), 0.0));
    let tf = min(min(min(max(t0.x, t1.x), max(t0.y, t1.y)), max(t0.z, t1.z)), seen);
    if tf <= tn {
        return out;
    }
    let steps = 64;
    let dt = (tf - tn) / f32(steps);
    var t = tn + dt * fxhash(frag + vec2<f32>(fract(time * 7.3) * 91.0));
    var col = vec3<f32>(0.0);
    var trans = 1.0;
    for (var i = 0; i < steps; i++) {
        let p = e + dir * t;
        let s = breach_at(p, time);
        if s.x > 1e-4 {
            let a = 1.0 - exp(-s.x * dt);
            let up = clamp((p.y - water) / 150.0, 0.0, 1.0);
            let lit = mix(dark, (sky + glow) * (1.0 + 0.7 * up) * (1.15 - 0.6 * s.z), s.y);
            col += trans * a * lit;
            trans *= 1.0 - a;
            if trans < 0.02 {
                break;
            }
        }
        t += dt;
    }
    return out * trans + col;
}
