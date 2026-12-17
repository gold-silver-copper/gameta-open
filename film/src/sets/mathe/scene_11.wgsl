// Scene 11 (symmetrie): Noether (sim/s11.rs). A tesseract turning in 4D,
// seen in perspective from the fourth dimension, its edges coloured by how
// far along w they lie; the 16-cell's vertices rise from the centre and it
// is the 24-cell. Then Penrose's tiling, computed per pixel from de
// Bruijn's pentagrid: for each pair of the five grids, the crossings near
// the pixel give rhombi, and the one holding the pixel is its tile (thick
// gold where the grids meet at 72 degrees, thin lapis at 36). The grids'
// offsets drift (tiles flip) and settle at 1/5: fivefold symmetry, still.
// All in vol_11; the set itself is empty.

fn map_11(p: vec3<f32>) -> vec2<f32> {
    return U2(100.0, -1.0);
}

fn look_11() -> Look {
    var l = look_default(vec3<f32>(0.0, 0.0, -3.0), vec3<f32>(0.0));
    l.fov = 0.75;
    return l;
}

fn s11_e(k: i32) -> vec2<f32> {
    let a = TAU * f32(k) / 5.0;
    return vec2<f32>(cos(a), sin(a));
}

fn s11_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-12), 0.0, 1.0);
    return vec2<f32>(length(pa - ba * h), h);
}

// The polytope: 96 edges between the 24 projected vertices.
fn s11_poly(uv: vec2<f32>, px: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    let ne = i32(D(10));
    for (var k = 0; k < 96; k++) {
        if (k >= ne) { break; }
        let shown = D(200 + k * 3 + 2);
        if (shown <= 0.001) { continue; }
        let i = i32(D(200 + k * 3));
        let j = i32(D(201 + k * 3));
        let a = vec2<f32>(D(16 + i * 5), D(17 + i * 5));
        let b = vec2<f32>(D(16 + j * 5), D(17 + j * 5));
        let sa = D(20 + i * 5);
        let sb = D(20 + j * 5);
        if (sa * sb <= 0.0) { continue; }
        // the edge grows from its first vertex
        let bb = mix(a, b, clamp(shown * 1.02, 0.0, 1.0));
        let d = s11_seg(uv, a, bb);
        let w = mix(D(19 + i * 5), D(19 + j * 5), d.y);
        let z = mix(D(18 + i * 5), D(18 + j * 5), d.y);
        let col = mix(vec3<f32>(0.25, 0.45, 1.0), vec3<f32>(1.0, 0.72, 0.32), smoothstep(-2.0, 2.0, w));
        let near = 3.2 / z;
        let core = clamp(1.0 - (d.x - px * 0.7 * near) / px, 0.0, 1.0);
        c += col * (core * 0.9 + 0.000006 / (d.x * d.x + 0.000006) * 0.35) * near * near * 0.5 * min(shown * 3.0, 1.0);
    }
    let nv = i32(D(11));
    for (var i = 0; i < 24; i++) {
        if (i >= nv) { break; }
        let s = D(20 + i * 5);
        if (s <= 0.0) { continue; }
        let p = vec2<f32>(D(16 + i * 5), D(17 + i * 5));
        let r = length(uv - p);
        let col = mix(vec3<f32>(0.5, 0.65, 1.0), vec3<f32>(1.0, 0.85, 0.6), smoothstep(-2.0, 2.0, D(19 + i * 5)));
        c += col * s * (clamp(1.0 - (r - px * 2.2) / px, 0.0, 1.0) * 0.8 + 0.00003 / (r * r + 0.00003) * 0.4);
    }
    return c;
}

// The tile at x (tiling units, edge 1): its pair of grids (r, s), where in
// it (alpha, beta), and its first vertex. r < 0: none found.
struct Tile { r: i32, s: i32, ab: vec2<f32>, base: vec2<f32> };

fn s11_tile(x: vec2<f32>) -> Tile {
    var g: array<f32, 5>;
    var gs = vec2<f32>(0.0);
    for (var k = 0; k < 5; k++) {
        g[k] = D(5 + k);
        gs += g[k] * s11_e(k);
    }
    // the grid point whose vertex is near x: the vertex map is 5/2 p + sum gamma e
    let pg = (x - gs) * 0.4;
    for (var r = 0; r < 4; r++) {
        let er = s11_e(r);
        for (var s = r + 1; s < 5; s++) {
            let es = s11_e(s);
            let det = er.x * es.y - er.y * es.x;
            let a = dot(pg, er) + g[r];
            let b = dot(pg, es) + g[s];
            for (var i = -1; i <= 1; i++) {
                for (var j = -1; j <= 1; j++) {
                    let kr = floor(a) + f32(i);
                    let ks = floor(b) + f32(j);
                    // the crossing of line kr of grid r and ks of grid s
                    let u0 = kr - g[r];
                    let v0 = ks - g[s];
                    let P = vec2<f32>(u0 * es.y - v0 * er.y, v0 * er.x - u0 * es.x) / det;
                    var base = kr * er + ks * es;
                    for (var k = 0; k < 5; k++) {
                        if (k != r && k != s) {
                            base += ceil(dot(P, s11_e(k)) + g[k]) * s11_e(k);
                        }
                    }
                    let q = x - base;
                    let al = (q.x * es.y - q.y * es.x) / det;
                    let be = (er.x * q.y - er.y * q.x) / det;
                    if (al >= 0.0 && al <= 1.0 && be >= 0.0 && be <= 1.0) {
                        return Tile(r, s, vec2<f32>(al, be), base);
                    }
                }
            }
        }
    }
    return Tile(-1, -1, vec2<f32>(0.0), vec2<f32>(0.0));
}

fn s11_penrose(uv: vec2<f32>, px0: f32) -> vec3<f32> {
    let zoom = D(3);
    let ang = D(4);
    let ca = cos(ang);
    let sa = sin(ang);
    let x = vec2<f32>(ca * uv.x - sa * uv.y, sa * uv.x + ca * uv.y) * zoom;
    let px = px0 * zoom;
    let t = s11_tile(x);
    if (t.r < 0) { return vec3<f32>(0.0); }
    let er = s11_e(t.r);
    let es = s11_e(t.s);
    let det = abs(er.x * es.y - er.y * es.x);
    let ds = t.s - t.r;
    let thick = ds == 1 || ds == 4;
    let cen = t.base + (er + es) * 0.5;
    // the reveal: tiles appear outward from the centre
    let rr = length(cen) - D(2) * 2.5;
    if (rr > 0.0) { return vec3<f32>(0.0); }
    // which of the five orientations: a quiet shift in tone between them
    let o = f32((t.r + t.s) % 5) / 5.0;
    var col = vec3<f32>(0.0);
    if (thick) {
        col = mix(vec3<f32>(0.5, 0.31, 0.1), vec3<f32>(0.66, 0.46, 0.18), o);
    } else {
        col = mix(vec3<f32>(0.025, 0.06, 0.22), vec3<f32>(0.05, 0.12, 0.34), o);
    }
    col *= 0.62;
    // a bevel: each rhombus a little darker toward its rim
    let ab = t.ab;
    let edge = min(min(ab.x, 1.0 - ab.x), min(ab.y, 1.0 - ab.y)) * det;
    col *= 0.7 + 0.3 * smoothstep(0.0, 0.2, edge);
    // the tiles' edges: fine ivory lines
    let line = clamp(1.0 - (edge - 0.018) / px, 0.0, 1.0);
    col = mix(col, vec3<f32>(0.9, 0.84, 0.72), line * 0.8);
    // fresh tiles glow briefly at the rim of the reveal
    col += vec3<f32>(1.0, 0.85, 0.6) * exp(rr * 1.5) * 0.25;
    // a soft vignette in the tiling itself, the eye drawn to the star
    col *= 1.0 - 0.35 * smoothstep(4.0, 22.0, length(x));
    return col;
}

fn vol_11(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_11();
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let cs = max(dot(rd, fw), 1e-3);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / cs;
    let px = 1.0 / u.res.y;
    var c = vec3<f32>(0.004, 0.005, 0.01) + vec3<f32>(0.015, 0.02, 0.04) * max(1.0 - length(uv) * 1.2, 0.0);
    let tiling = D(1);
    if (tiling > 0.0) {
        c = mix(c, s11_penrose(uv, px), tiling);
    }
    let poly = D(0);
    if (poly > 0.0) {
        c += s11_poly(uv, px) * poly;
    }
    return vec4<f32>(c, 1.0);
}
