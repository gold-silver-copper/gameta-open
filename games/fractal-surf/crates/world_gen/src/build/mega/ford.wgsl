// Ford Spheres' field (`ford.rs`): floors stacked through space, and on each,
// above and below, a sphere resting at every Gaussian rational `a / b`, its
// radius `1 / (2 |b|^2)`.
fn ford_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = ford_unit(r);
    let grow = ford_grow(r);
    let storey = ford_storey(r);
    let slab = ford_floor(r);
    let c = cell_in(r, FORD_CELLS, p);
    let q = c.local / unit;
    // Above the floor and below it alike.
    let y = abs(q.y);
    let w = q.xz;
    var d = y - slab;
    var tone = 0.1;
    // Every `b` whose spheres the cell resolves, up to its associates (`a /
    // b` is `ia / ib`): for each, the sphere at the nearest `a / b`. The
    // least are as small as authored however much the plane is grown.
    let least = cell * 0.5 / unit;
    let most = i32(floor(sqrt(min(0.5 / least, 48.0 * grow))));
    for (var m = 1; m <= most; m++) {
        for (var n = 0; n <= most; n++) {
            let b2 = f32(m * m + n * n);
            let radius = 0.5 / b2;
            if radius < least {
                continue;
            }
            let b = vec2<f32>(f32(m), f32(n));
            // `b w`, rounded: the nearest `a`.
            let bw = vec2<f32>(b.x * w.x - b.y * w.y, b.x * w.y + b.y * w.x);
            let a = round(bw);
            // `a / b = a conj(b) / |b|^2`.
            let centre = vec2<f32>(a.x * b.x + a.y * b.y, a.y * b.x - a.x * b.y) / b2;
            let s = length(vec3<f32>(centre.x - w.x, y - slab - radius, centre.y - w.y)) - radius;
            if s < d {
                d = s;
                tone = 0.3 + 0.65 * clamp(log2(b2) / 5.0, 0.0, 1.0);
            }
        }
    }
    // The next storey's floor and spheres stand at least the gap between
    // the spheres' tops and the cell's face beyond that face.
    let gap = storey * 0.5 - 1.0 - slab;
    d = min(d, storey * 0.5 - y + gap);
    var glow = 0.0;
    if ford_glows(r) {
        glow = smoothstep(0.55, 0.9, tone) * 0.8;
    }
    return Sample(d * unit, tone, glow);
}
