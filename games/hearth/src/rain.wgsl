// RGB8 pigments, looked up before interpolating. The sun and the eye draw
// the same triangles, except that the panes transmit the sun.
struct Frame {
    clip: mat4x4f,
    sun: mat4x4f,
    eye: vec4f,      // origin, seconds
    light: vec4f,    // toward the sun, daylight
    weather: vec4f,  // rain, house lamps, shelter, output exponent
    aim: vec4f,      // direction, torch
    beacon: vec4f,
}
@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var shade: texture_depth_2d;
@group(0) @binding(2) var shadow_filter: sampler_comparison;

struct Vertex {
    @builtin(position) clip: vec4f,
    @location(0) p: vec3f,
    @location(1) color: vec3f,
}

@vertex fn shadow(@location(0) v: vec4f) -> @builtin(position) vec4f {
    return f.sun * vec4f(v.xyz, 1.);
}

@vertex fn main(@location(0) v: vec4f) -> Vertex {
    let n = u32(v.w);
    let rgb = vec3f(vec3u(n >> 16u, n >> 8u, n) & vec3u(255u)) / 255.;
    return Vertex(f.clip * vec4f(v.xyz, 1.), v.xyz, rgb);
}

fn lantern(v: vec3f, n: vec3f) -> vec3f {
    let falloff = 2.1 / (.48 + dot(v,v));
    return vec3f(1., .46, .14) * (.14 + max(dot(n, normalize(v)), 0.)) * falloff;
}

fn pigment(p: vec3f, n: vec3f, color: vec3f) -> vec3f {
    var base = color;
    let coord = select(select(p.xy, p.zy, abs(n.x) > .6), p.xz, abs(n.y) > .65);
    let grain = hash2(floor(coord * 95.));
    let patina = value_noise(coord * 2.4);
    if distance(base, vec3f(100.,112.,69.) / 255.) < .004 {
        let lane = abs(p.x - 1.4 * sin(p.z * .23) * smoothstep(5., 15., p.z));
        let rut = 1. - smoothstep(.05, .3, abs(lane - .78));
        base = mix(base, vec3f(.47,.35,.26) * (1. - .24 * rut), 1. - smoothstep(1., 1.6, lane + patina * .44));
        base *= .63 + .48 * value_noise(p.xz * .48);
    } else if distance(base, vec3f(117.,104.,91.) / 255.) < .006 {
        let brick = coord * vec2f(2.3, 5.);
        let edge = fract(brick + vec2f(floor(brick.y) * .5, 0.));
        base *= select(.62, 1., edge.x > .03 && edge.y > .055);
    } else if base.r > base.b * 1.4 && base.r < .8 {
        let board = coord * vec2f(3., 5.);
        base *= .83 + .22 * value_noise(coord * vec2f(3., 67.));
        if distance(color, vec3f(183.,122.,73.) / 255.) < .006 {
            base *= select(.62, 1., fract(board.y) > .028);
        }
    }
    return base * (.87 + .16 * patina + .06 * grain);
}

@fragment fn paint(v: Vertex) -> @location(0) vec4f {
    let p = v.p;
    let d = p - f.eye.xyz;
    let dir = normalize(d);
    let t = f.eye.w;
    let normal = normalize(cross(dpdx(p), dpdy(p)));
    let n = select(normal, -normal, dot(normal, d) > 0.);
    let q = (f.sun * vec4f(p + n * .019, 1.)).xyz;
    let uv = q.xy * vec2f(.5, -.5) + .5;
    var sun = textureSampleCompareLevel(shade, shadow_filter, uv, q.z - .00024);
    if max(abs(q.x), abs(q.y)) > 1. { sun = 1.; }
    let daylight = f.light.w;
    let rain = f.weather.x;
    let haze = mix(vec3f(.07,.095,.155), vec3f(.61,.69,.73), daylight);
    let fog = 1. - exp(-length(d) * (.006 + rain * .012));
    let inside = abs(p.x) < 3.95 && abs(p.z) < 2.9 && p.y < 6.;
    let sky = vec3f(.42,.56,.74) * (.7 + .29 * n.y) * (.19 + .81 * daylight) * select(1., .29, inside);
    let direct = vec3f(1.36,1.01,.71) * max(dot(n, f.light.xyz), 0.) * sun * daylight;
    let lamps = lantern(f.beacon.xyz-p, n) + f.weather.y * (
        lantern(vec3f(0.,2.25,3.45)-p,n) + lantern(vec3f(1.35,1.33,0.)-p,n) +
        lantern(vec3f(-1.,4.6,-1.)-p,n) + lantern(vec3f(0.,-1.4,0.)-p,n));
    let torch = smoothstep(.91, .992, dot(dir, f.aim.xyz)) * f.aim.w * 11. / (1. + dot(d,d) * .36);
    let wet = rain * max(n.y,0.) * select(1.,0.,inside) * pow(max(1.-abs(dot(n,dir)),0.),4.);
    var rgb = pigment(p,n,v.color) * sqrt(sky + direct + lamps + vec3f(torch)) + haze * wet * .38;
    if v.color.r > .99 && v.color.g > .7 { rgb = vec3f(1.,.86,.48); }
    rgb = mix(rgb, haze, fog);
    if all(v.color == vec3f(0.)) {
        let at = dir.xz / max(.09, dir.y+.1);
        let cloud = value_noise(at*1.3 + vec2f(t*.021,0.))*.62 + value_noise(at*4.)*.27 + value_noise(at*10.)*.11;
        rgb = mix(haze, vec3f(.22,.32,.43)*daylight, smoothstep(-.1,.6,dir.y));
        rgb *= 1. + (cloud-.58)*.85;
        rgb += vec3f(.55,.29,.11) * pow(max(dot(dir,f.light.xyz),0.),12.) * daylight;
    }
    let streak = vec2f((v.clip.x + v.clip.y*.17)*.65, (v.clip.y-t*840.)*.019);
    let drops = smoothstep(.968,1.,hash2(floor(streak))) * sin(fract(streak.y)*3.14159);
    rgb = mix(rgb, haze+.24, drops*rain*.25*(1.-f.weather.z)*smoothstep(.3,3.,length(d)));
    var alpha = 1.;
    if distance(v.color, vec3f(141.,160.,158.) / 255.) < .002 {
        let trail = value_noise(p.xy*vec2f(86.,5.) + vec2f(0.,t*.78));
        alpha = .12 + .46*pow(max(1.-abs(dot(dir,n)),0.),3.) + .33*smoothstep(.76,1.,trail)*rain;
        rgb = haze * vec3f(.76,.93,1.);
    }
    return vec4f(pow(max(rgb,vec3f(0.)),vec3f(f.weather.w)),alpha);
}
