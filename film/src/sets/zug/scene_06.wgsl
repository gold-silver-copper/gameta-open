// Scene 06: stellwerk. A mechanical signal box's lever frame: blue point
// levers, red signal levers. Each lever's crank pushes its slide under the
// frame; the slides of the point levers shift the locking bars along, and
// only then do the notches line up for the signal levers to be pulled.
// Behind, the slides drive point rods and signal wires out of the box.
// Points first, then the signals, on the beat; then all back in reverse.

const Z06_GAP: f32 = 0.42;

fn z06_pull(i: i32) -> f32 {
    var on = array<f32, 8>(2.0, 4.0, 10.0, 6.0, 8.0, 12.0, 14.0, 99.0);
    var off = array<f32, 8>(29.0, 28.0, 24.0, 27.0, 26.0, 22.0, 20.0, 99.0);
    let a = on[clamp(i, 0, 7)];
    let b = off[clamp(i, 0, 7)];
    return smoothstep(a, a + 0.75, B) * (1.0 - smoothstep(b, b + 0.75, B));
}

fn z06_colour(i: i32) -> f32 {
    var m = array<f32, 8>(11.0, 11.0, 3.0, 11.0, 11.0, 3.0, 3.0, 2.0);
    return m[clamp(i, 0, 7)];
}

fn map_06(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 2.0, 6.0);
    // the rods and wires running out of the box toward the back
    let fi = clamp(round(p.x / Z06_GAP + 3.5), 0.0, 7.0);
    let ii = i32(fi);
    let lx = p.x - (fi - 3.5) * Z06_GAP;
    let pull = z06_pull(ii);
    let col = z06_colour(ii);
    let mv = pull * 0.3;
    let rq = vec3<f32>(lx, p.y + 1.55, p.z + 3.5);
    var rods = max(length(rq.xy) - select(0.012, 0.035, col > 10.0), abs(rq.z) - 2.5);
    // clamps and joints on the rods show them moving
    let cz = (fract((rq.z - mv) / 0.8) - 0.5) * 0.8;
    rods = min(rods, max(sd_box(vec3<f32>(rq.xy, cz), vec3<f32>(0.05, 0.05, 0.04)), abs(rq.z) - 2.5));
    res = un(res, U2(rods, select(7.0, 0.0, col > 10.0)));
    // rollers carrying them
    res = un(res, U2(max(sd_cyl(vec3<f32>(lx, (fract((p.z + 1.0) / 1.2) - 0.5) * 1.2, p.y + 1.62), 0.045, 0.02), abs(p.z + 3.5) - 2.5), 6.0));
    let bound = sd_box(p - vec3<f32>(0.0, 0.0, -0.4), vec3<f32>(1.9, 2.0, 1.3));
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }

    // the frame: a cast bed with the quadrant guides
    var bed = sd_box(p - vec3<f32>(0.0, -0.15, -0.2), vec3<f32>(1.8, 0.12, 0.35));
    bed = min(bed, sd_box(vec3<f32>(abs(p.x) - 1.75, p.y + 0.9, p.z + 0.2), vec3<f32>(0.06, 0.85, 0.45)));
    res = un(res, U2(bed, 6.0));
    let quad = max(max(abs(length(p.yz - vec2<f32>(-0.15, -0.2)) - 0.6) - 0.03, abs(lx - 0.07) - 0.015), -p.y);
    res = un(res, U2(quad, 6.0));
    // the lever: pivot under the bed, leaning back; pulled, forward
    let ang = mix(-0.32, 0.32, pull);
    let lq = vec2<f32>(p.y + 0.15, p.z + 0.2);
    let rl = rot2(ang) * vec2<f32>(lq.x, lq.y);
    // rl.x along the lever, rl.y across
    let lev = sd_box(vec3<f32>(lx, rl.x - 0.7, rl.y), vec3<f32>(0.025, 0.7, 0.03));
    res = un(res, U2(lev, col));
    res = un(res, U2(sd_cyl(vec3<f32>(lx, rl.x - 1.5, rl.y), 0.035, 0.1), 7.0));
    // the catch handle and the number plate
    res = un(res, U2(sd_box(vec3<f32>(lx, rl.x - 1.25, rl.y + 0.06), vec3<f32>(0.02, 0.12, 0.015)), 7.0));
    res = un(res, U2(sd_box(vec3<f32>(lx, rl.x - 0.5, rl.y - 0.045), vec3<f32>(0.04, 0.05, 0.005)), 4.0));
    // the crank below the pivot and the slide it drives back and forth
    let crank = sd_box(vec3<f32>(lx, rl.x + 0.3, rl.y), vec3<f32>(0.02, 0.3, 0.025));
    res = un(res, U2(crank, 0.0));
    let sz = -0.2 + mv - 0.15;
    let slide = sd_box(vec3<f32>(lx, p.y + 0.55, p.z - sz + 0.3), vec3<f32>(0.03, 0.03, 0.75));
    // the slide's notch for the locking dog
    let notch = sd_box(vec3<f32>(lx, p.y + 0.52, p.z - sz + 0.15), vec3<f32>(0.05, 0.03, 0.05));
    res = un(res, U2(max(slide, -notch), 7.0));
    // down to the bell crank and out along the rods
    res = un(res, U2(sd_box(vec3<f32>(lx, p.y + 1.05, p.z - sz + 1.05), vec3<f32>(0.02, 0.5, 0.02)), 0.0));
    // the locking bars: three along x, each shifted by one point lever
    var lb = 1e5;
    for (var j = 0; j < 3; j++) {
        var drv = array<i32, 3>(1, 4, 0);
        let sh = z06_pull(drv[j]) * 0.16;
        let fj = f32(j);
        let bq = vec3<f32>(p.x - sh, p.y + 0.45, p.z + 0.3 - fj * 0.18);
        lb = min(lb, sd_box(bq, vec3<f32>(1.7, 0.035, 0.035)));
        // dogs every other lever, offset by bar
        let dxr = (fract((bq.x + 0.21 * fj) / 0.84) - 0.5) * 0.84;
        lb = min(lb, sd_box(vec3<f32>(dxr, bq.y + 0.06, bq.z), vec3<f32>(0.04, 0.04, 0.03)));
    }
    res = un(res, U2(lb, 1.0));
    // the floor plate, cut open in front of the frame
    let fl = max(sd_box(p - vec3<f32>(0.0, -0.3, -0.4), vec3<f32>(1.9, 0.03, 1.2)), -sd_box(p - vec3<f32>(0.0, -0.3, 0.2), vec3<f32>(2.0, 0.1, 0.7)));
    res = un(res, U2(fl, 12.0));
    return res;
}

fn look_06() -> Look {
    let k = T / max(LEN, 1.0);
    let a = mix(0.8, 0.3, smoothstep(0.0, 1.0, k));
    var l = look_default(vec3<f32>(3.6 * sin(a), mix(1.6, 0.5, smoothstep(0.3, 0.9, k)), 3.6 * cos(a)), vec3<f32>(0.0, mix(0.0, -0.55, smoothstep(0.3, 0.9, k)), -0.4));
    l.fov = 1.05;
    l.key = normalize(vec3<f32>(0.5, 0.9, 0.6));
    return l;
}
