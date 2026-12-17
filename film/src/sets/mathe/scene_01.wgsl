// Scene 01 (gauss): Galton's board (sim/s01.rs). 4096 balls fall through
// sixteen rows of pegs on the GPU, left or right at each with even odds,
// and pile up in seventeen bins into the binomial, which the normal density
// of mean 8 and variance 4 is drawn over; beside it the variance measured
// so far against the number of balls, converging on 4.
// gstate: camera 0..8, bin counts (u32) 8..25, falling balls from 64 (u32
// 1/4096, 1280x720). data: the variance's history 0..256.

const M01_DX: f32 = 0.3;
const M01_DY: f32 = 0.2;
const M01_TOP: f32 = 2.4;
const M01_MOUTH: f32 = -0.8;
const M01_FLOOR: f32 = -3.1;
const M01_PER: f32 = 10.0;
const M01_LAYER: f32 = 0.02425;
const M01_BALLD: f32 = 0.028;
// the plot: its corner and size
const M01_PX: f32 = 3.0;
const M01_PY: f32 = -0.7;
const M01_PW: f32 = 2.7;
const M01_PH: f32 = 2.1;

fn map_01(p: vec3<f32>) -> vec2<f32> {
    return U2(p.z + 0.05, 2.0);
}

fn look_01() -> Look {
    var l = look_default(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = max(G(3), 0.5);
    l.top = vec3<f32>(0.016, 0.017, 0.024);
    l.bottom = vec3<f32>(0.002, 0.002, 0.004);
    l.key = normalize(vec3<f32>(-0.4, 0.7, 0.6));
    l.key_col = vec3<f32>(0.05);
    return focus(l, 0.0, 0.25);
}

fn m01_count(j: i32) -> f32 {
    return f32(bitcast<u32>(G(8 + clamp(j, 0, 16))));
}

fn m01_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

// A line `w` pixels wide at distance d (world), pixel size px.
fn m01_ink(d: f32, px: f32, w: f32) -> f32 {
    return 1.0 - smoothstep(w * 0.5 * px, (w * 0.5 + 1.0) * px, d);
}

// The falling balls from the GPU's picture.
fn m01_img(x: i32, y: i32) -> f32 {
    let xx = clamp(x, 0, 1279);
    let yy = clamp(y, 0, 719);
    return f32(bitcast<u32>(G(64 + yy * 1280 + xx))) / 4096.0;
}

fn vol_01(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (rd.z > -1e-4) { return vec4<f32>(0.0); }
    let t = -ro.z / rd.z;
    if (t < 0.0 || t > tmax + 0.1) { return vec4<f32>(0.0); }
    let l = look_01();
    let p = (ro + rd * t).xy;
    let px = t * tan(l.fov * 0.5) * 2.0 / u.res.y;
    var c = vec3<f32>(0.0);
    let steel = vec3<f32>(0.42, 0.55, 0.75);
    let gold = vec3<f32>(1.0, 0.7, 0.32);
    let cyan = vec3<f32>(0.35, 0.85, 1.0);
    let n = M().z;
    let var_ = M1().x;
    let mean = M1().y;

    // the pegs: the nearest one on the triangle lattice
    let kr = round((M01_TOP - p.y) / M01_DY);
    if (kr >= 0.0 && kr < 16.0) {
        let jr = clamp(round(p.x / M01_DX + kr * 0.5), 0.0, kr);
        let pc = vec2<f32>((jr - kr * 0.5) * M01_DX, M01_TOP - kr * M01_DY);
        let d = length(p - pc);
        c += steel * (m01_ink(abs(d - 0.026), px, 1.4) * 0.9 + exp(-d * d / 0.0009) * 0.18);
        c += vec3<f32>(0.8, 0.9, 1.0) * (1.0 - smoothstep(0.0, 0.012, d)) * 0.5;
    }
    // the funnel, the bins' walls and the floor
    var dl = m01_seg(p, vec2<f32>(-0.75, 3.35), vec2<f32>(-0.07, 2.75));
    dl = min(dl, m01_seg(p, vec2<f32>(0.75, 3.35), vec2<f32>(0.07, 2.75)));
    let wj = round(p.x / M01_DX - 0.5) + 0.5;
    if (abs(wj) <= 8.5) {
        dl = min(dl, m01_seg(p, vec2<f32>(wj * M01_DX, M01_MOUTH + 0.1), vec2<f32>(wj * M01_DX, M01_FLOOR)));
    }
    dl = min(dl, m01_seg(p, vec2<f32>(-8.5 * M01_DX, M01_FLOOR), vec2<f32>(8.5 * M01_DX, M01_FLOOR)));
    c += steel * m01_ink(dl, px, 1.2) * 0.55;

    // the pile: ten balls a layer, the layers staggered
    let bj = round(p.x / M01_DX);
    if (abs(bj) <= 8.0 && p.y > M01_FLOOR && p.y < M01_MOUTH) {
        let cnt = m01_count(i32(bj) + 8);
        let layer = floor((p.y - M01_FLOOR) / M01_LAYER);
        let off = select(-0.25, 0.25, (i32(layer) & 1) == 1) * M01_BALLD;
        let left = bj * M01_DX - 0.143 + off;
        let col = floor((p.x - left) / M01_BALLD);
        let idx = layer * M01_PER + col;
        if (col >= 0.0 && col < 10.0 && idx < cnt) {
            let ctr = vec2<f32>(left + (col + 0.5) * M01_BALLD, M01_FLOOR + (layer + 0.5) * M01_LAYER);
            let q = (p - ctr) / (M01_BALLD * 0.5);
            let r2 = dot(q, q);
            if (r2 < 1.0) {
                let nz = sqrt(1.0 - r2);
                let nrm = vec3<f32>(q, nz);
                let lit = max(dot(nrm, normalize(vec3<f32>(-0.5, 0.7, 0.6))), 0.0);
                let spec = pow(max(dot(reflect(vec3<f32>(0.0, 0.0, -1.0), nrm), normalize(vec3<f32>(-0.5, 0.7, 0.6))), 0.0), 24.0);
                // the newest layer is still warm
                let fresh = 1.0 - smoothstep(0.0, 3.0, ceil(cnt / M01_PER) - layer - 1.0);
                c += gold * (0.12 + 1.2 * lit) * (0.55 + 0.45 * nz) + vec3<f32>(1.0, 0.95, 0.85) * spec * 1.4 + gold * fresh * 0.6;
            }
        }
    }

    // the falling balls, splatted by the GPU from the same camera
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / max(dot(rd, fw), 1e-3);
    let ip = vec2<f32>(uv.x * 720.0 + 640.0, -uv.y * 720.0 + 360.0) - 0.5;
    let i0 = vec2<i32>(floor(ip));
    let fr = ip - floor(ip);
    let b = mix(mix(m01_img(i0.x, i0.y), m01_img(i0.x + 1, i0.y), fr.x), mix(m01_img(i0.x, i0.y + 1), m01_img(i0.x + 1, i0.y + 1), fr.x), fr.y);
    c += (gold * 1.6 + vec3<f32>(0.6)) * min(b, 2.0);

    // the bell: n times the normal density N(8, 4), in the pile's units
    let show = smoothstep(15.0, 160.0, n);
    if (show > 0.0) {
        let ub = p.x / M01_DX + 8.0;
        let z = (ub - 8.0) / 2.0;
        let dens = n * exp(-0.5 * z * z) / (2.0 * 2.5066283);
        let yc = M01_FLOOR + dens / M01_PER * M01_LAYER;
        let slope = -z / 2.0 * dens / M01_PER * M01_LAYER / M01_DX;
        let dc = abs(p.y - yc) / sqrt(1.0 + slope * slope);
        if (abs(z) < 5.5) {
            c += cyan * (m01_ink(dc, px, 2.0) * 1.4 + exp(-dc * dc / (px * px * 30.0)) * 0.25) * show;
        }
        // the measured mean +- the measured deviation (where the bell
        // turns: its inflection points), dashed up to the curve
        let sd = sqrt(max(var_, 0.0));
        for (var s = -1.0; s <= 1.0; s += 2.0) {
            let xm = (mean + s * sd - 8.0) * M01_DX;
            let zm = (mean + s * sd - 8.0) / 2.0;
            let ym = M01_FLOOR + n * exp(-0.5 * zm * zm) / (2.0 * 2.5066283) / M01_PER * M01_LAYER;
            let dash = step(0.5, fract(p.y * 12.0));
            if (p.y < ym && p.y > M01_FLOOR) {
                c += gold * m01_ink(abs(p.x - xm), px, 1.5) * dash * show * 0.8;
            }
        }
        let xmu = (mean - 8.0) * M01_DX;
        if (p.y < M01_FLOOR + n * 0.19947 / M01_PER * M01_LAYER && p.y > M01_FLOOR) {
            c += gold * m01_ink(abs(p.x - xmu), px, 1.0) * step(0.5, fract(p.y * 12.0)) * show * 0.5;
        }
    }

    // the plot: the variance of the first n balls against log n; 4 dashed
    let pq = (p - vec2<f32>(M01_PX, M01_PY)) / vec2<f32>(M01_PW, M01_PH);
    let pshow = smoothstep(0.25, 0.45, T / max(LEN, 1.0));
    if (pshow > 0.0 && pq.x > -0.05 && pq.x < 1.05 && pq.y > -0.05 && pq.y < 1.05) {
        var pc = vec3<f32>(0.0);
        // axes
        let ax = min(abs(p.x - M01_PX), abs(p.y - M01_PY));
        if (pq.x >= -0.002 && pq.y >= -0.002) { pc += steel * m01_ink(ax, px, 1.0) * 0.6; }
        // ticks on the log axis: 1, 10, 100, 1000
        for (var d = 0.0; d < 4.0; d += 1.0) {
            let xt = M01_PX + d * 2.302585 / 8.317766 * M01_PW;
            pc += steel * m01_ink(m01_seg(p, vec2<f32>(xt, M01_PY), vec2<f32>(xt, M01_PY - 0.06)), px, 1.0) * 0.6;
        }
        // the true variance, 4 (half way up: the axis runs 0..8)
        let y4 = M01_PY + 0.5 * M01_PH;
        pc += cyan * m01_ink(abs(p.y - y4), px, 1.4) * step(0.5, fract(p.x * 10.0)) * step(0.0, pq.x) * step(pq.x, 1.0) * 0.8;
        // the measured variance so far: sample k at n = 4096^(k/255)
        let done = clamp(log(max(n, 1.0)) / 8.317766, 0.0, 1.0);
        if (pq.x >= 0.0 && pq.x <= done) {
            let fk = pq.x * 255.0;
            let k0 = i32(floor(fk));
            var dmin = 1e3;
            for (var k = k0 - 2; k <= k0 + 2; k++) {
                let ka = clamp(k, 0, 255);
                let kb = clamp(k + 1, 0, 255);
                let a = vec2<f32>(M01_PX + f32(ka) / 255.0 * M01_PW, M01_PY + min(D(ka), 8.0) / 8.0 * M01_PH);
                let bb = vec2<f32>(M01_PX + f32(kb) / 255.0 * M01_PW, M01_PY + min(D(kb), 8.0) / 8.0 * M01_PH);
                dmin = min(dmin, m01_seg(p, a, bb));
            }
            pc += gold * (m01_ink(dmin, px, 1.8) * 1.3 + exp(-dmin * dmin / (px * px * 20.0)) * 0.2);
        }
        // now: a bright point
        let kn = done * 255.0;
        let ka = i32(floor(kn));
        let yn = mix(D(ka), D(min(ka + 1, 255)), fract(kn));
        let pn = vec2<f32>(M01_PX + done * M01_PW, M01_PY + min(yn, 8.0) / 8.0 * M01_PH);
        let dn = length(p - pn);
        pc += vec3<f32>(1.0, 0.9, 0.7) * (exp(-dn * dn / (px * px * 6.0)) * 1.5 + exp(-dn * dn / (px * px * 60.0)) * 0.3 * (1.0 + M().w)) * step(1.0, n);
        c += pc * pshow;
    }
    return vec4<f32>(c, 0.0);
}
