// Scene 06 (spin): Stern-Gerlach with 2^20 silver atoms flown on the GPU
// (sim/s06.rs, s06_atoms.wgsl), splatted into a picture from this camera
// (gstate: camera 0..8, the picture at 64, its nearest depth after it, the
// screen's hit map after that). A brass oven fires the atoms (white:
// spin unknown) through three magnets, knife-edge pole over grooved pole.
// A splits the beam up (orange) and down (blue); the down beam dies on a
// stop. B, turned a quarter, splits the up beam sideways (+x on, -x to a
// stop). C splits the +x beam up and down again, half and half. The white
// screen collects two spots, dot by dot. Data: s06.rs.

const Z06_S: f32 = 0.09;
const Z06_BEAM: f32 = 1.2;

fn z06_g(x: f32, a: f32, b: f32) -> f32 {
    if (x < a) { return 0.0; }
    if (x < b) { return Z06_S * (x - a) * (x - a) / (2.0 * (b - a)); }
    return Z06_S * ((b - a) * 0.5 + (x - b));
}
fn z06_off(p: i32, x: f32) -> vec2<f32> {
    let ga = z06_g(x, -4.6, -3.4);
    let gb = z06_g(x, -1.0, 0.4);
    let gc = z06_g(x, 2.4, 3.6);
    if (p == 0) { return vec2<f32>(-ga, 0.0); }
    if (p == 1) { return vec2<f32>(ga, -gb); }
    if (p == 2) { return vec2<f32>(ga + gc, gb); }
    return vec2<f32>(ga - gc, gb);
}
fn z06_end(p: i32) -> f32 {
    if (p == 0) { return -2.2; }
    if (p == 1) { return 1.4; }
    return 6.0;
}

// A magnet: q local, x along the beam, y along the gradient (knife up).
fn z06_magnet(q: vec3<f32>, hl: f32) -> vec2<f32> {
    let up = max(sd_box(q - vec3<f32>(0.0, 0.42, 0.0), vec3<f32>(hl, 0.3, 0.32)), (0.08 + 1.1 * abs(q.z) - q.y) / 1.5);
    let lo = max(sd_box(q - vec3<f32>(0.0, -0.42, 0.0), vec3<f32>(hl, 0.28, 0.32)), -(length(q.yz - vec2<f32>(-0.1, 0.0)) - 0.12));
    var r = U2(min(up, lo), 6.0);
    let yoke = sd_rbox(q - vec3<f32>(0.0, 0.0, -0.5), vec3<f32>(hl * 0.92, 0.72, 0.16), 0.03);
    r = un(r, U2(yoke, 3.0));
    return r;
}

fn map_06(p: vec3<f32>) -> vec2<f32> {
    var r = z00_floor(p, 0.0);
    let bd = sd_box(p - vec3<f32>(0.0, 1.4, 0.0), vec3<f32>(7.2, 1.4, 1.6));
    if (bd > r.x) { return r; }
    // A: vertical gradient
    r = un(r, z06_magnet(p - vec3<f32>(-4.0, Z06_BEAM, 0.0), 0.6));
    // B: turned a quarter about the beam, centred on the up beam
    let qb = p - vec3<f32>(-0.3, Z06_BEAM + z06_g(-0.3, -4.6, -3.4), 0.0);
    r = un(r, z06_magnet(vec3<f32>(qb.x, -qb.z, qb.y), 0.7));
    // C: vertical, on the +x beam
    let qc = p - vec3<f32>(3.0, Z06_BEAM + z06_g(3.0, -4.6, -3.4), z06_g(3.0, -1.0, 0.4));
    r = un(r, z06_magnet(qc, 0.6));
    // the oven
    let qo = p - vec3<f32>(-6.8, Z06_BEAM, 0.0);
    r = un(r, U2(sd_cyl(vec3<f32>(qo.y, qo.x, qo.z), 0.3, 0.35), 1.0));
    r = un(r, U2(sd_cyl(p - vec3<f32>(-6.8, Z06_BEAM * 0.5 - 0.15, 0.0), 0.06, Z06_BEAM * 0.5 - 0.15), 6.0));
    // the stops
    let s0 = z06_off(0, -2.2);
    r = un(r, U2(sd_box(p - vec3<f32>(-2.17, Z06_BEAM + s0.x, 0.0), vec3<f32>(0.02, 0.12, 0.12)), 2.0));
    let s1 = z06_off(1, 1.4);
    r = un(r, U2(sd_box(p - vec3<f32>(1.43, Z06_BEAM + s1.x, s1.y), vec3<f32>(0.02, 0.12, 0.12)), 2.0));
    // the screen
    r = un(r, U2(sd_box(p - vec3<f32>(6.1, 1.8, 0.0), vec3<f32>(0.05, 1.2, 1.2)), 4.0));
    return r;
}

const Z06_PW: i32 = 1280;
const Z06_PH: i32 = 720;
const Z06_IMG: i32 = 64;
const Z06_DEP: i32 = 64 + 1280 * 720 * 3;
const Z06_HIT: i32 = 64 + 1280 * 720 * 4;

fn look_06() -> Look {
    var l = z00_look(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = G(3);
    return l;
}

// The atoms' picture at pixel (x, y), hidden where a surface is nearer.
fn z06_px(x: i32, y: i32, tmax: f32, cosr: f32) -> vec3<f32> {
    let xx = clamp(x, 0, Z06_PW - 1);
    let yy = clamp(y, 0, Z06_PH - 1);
    let i = yy * Z06_PW + xx;
    // depth along the view axis, against the surface's along the ray
    if (G(Z06_DEP + i) > tmax * cosr + 0.06) { return vec3<f32>(0.0); }
    let at = Z06_IMG + i * 3;
    return vec3<f32>(f32(bitcast<u32>(G(at))), f32(bitcast<u32>(G(at + 1))), f32(bitcast<u32>(G(at + 2)))) / 65536.0;
}

fn z06_hits(g: vec2<f32>, base: i32) -> f32 {
    let q = clamp(g - 0.5, vec2<f32>(0.0), vec2<f32>(255.0));
    let i = vec2<i32>(floor(q));
    let f = q - vec2<f32>(i);
    let j = min(i + 1, vec2<i32>(255));
    let a = f32(bitcast<u32>(G(base + i.y * 256 + i.x)));
    let b = f32(bitcast<u32>(G(base + i.y * 256 + j.x)));
    let c = f32(bitcast<u32>(G(base + j.y * 256 + i.x)));
    let d = f32(bitcast<u32>(G(base + j.y * 256 + j.x)));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

fn vol_06(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_06();
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let cosr = max(dot(rd, fw), 1e-3);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / cosr;
    let px = vec2<f32>(uv.x * f32(Z06_PH) + 0.5 * f32(Z06_PW), -uv.y * f32(Z06_PH) + 0.5 * f32(Z06_PH));
    let ip = vec2<i32>(floor(px));
    var c = z06_px(ip.x, ip.y, tmax, cosr) * 1.6;
    // a soft glow of the dense streams round them
    var halo = vec3<f32>(0.0);
    for (var j = 0; j < 8; j++) {
        let a = f32(j) * 0.785 + 0.3;
        let o = vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * 3.0));
        halo += z06_px(ip.x + o.x, ip.y + o.y, tmax, cosr);
    }
    c += halo * 0.12;
    c = c / (1.0 + 0.15 * c);
    var a = 0.0;
    // the screen: where the atoms landed, dot by dot
    let ts = z00_plane(ro, rd, vec3<f32>(1.0, 0.0, 0.0), 6.045);
    if (ts > 0.0 && ts < tmax + 0.02) {
        let p = ro + rd * ts;
        let g = vec2<f32>((p.z + 1.2) / 2.4 * 256.0, (p.y - 0.6) / 2.4 * 256.0);
        if (all(g > vec2<f32>(0.0)) && all(g < vec2<f32>(256.0))) {
            let ku = 1.0 - exp(-z06_hits(g, Z06_HIT) * 0.02);
            let kd = 1.0 - exp(-z06_hits(g, Z06_HIT + 65536) * 0.02);
            let k = max(ku, kd);
            c += (vec3<f32>(1.6, 0.6, 0.15) * ku + vec3<f32>(0.35, 0.6, 1.6) * kd) * (1.2 + 0.8 * G(14)) + vec3<f32>(1.0) * smoothstep(0.6, 1.0, k) * 0.6;
            a = max(a, 0.8 * k);
        }
    }
    return vec4<f32>(c, a);
}
