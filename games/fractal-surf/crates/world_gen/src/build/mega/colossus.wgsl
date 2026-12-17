// Colossus' field (`colossus.rs`): a figure the size of a mountain to each
// cell of a grid, half buried in a plain.

// A limb of the figure: a capsule from `a` to `b` in body units `u`.
fn colossus_limb(q: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32, u: f32, girth: f32, least: f32) -> f32 {
    return capsule(q, a * u, b * u, max(r * girth * u, least));
}

// How far from the eyes of a head at `at`.
fn colossus_eyes(q: vec3<f32>, at: vec3<f32>, u: f32) -> f32 {
    let e = vec3<f32>(abs(q.x / u - at.x) - 0.2, q.y / u - at.y - 0.05, q.z / u - at.z - 0.45);
    return length(e) * u - 0.1 * u;
}

// One cell's figure and plain (`colossi`' piece).
fn colossus_piece(index: vec3<i32>, local: vec3<f32>, half: vec3<f32>, cell: f32, r: u32) -> Sample {
    let broken = colossus_broken(r);
    let head = colossus_head(r);
    let girth = colossus_girth(r);
    let kit = colossus_kit(r);
    let salt = colossus_salt(r);
    let least = cell * 0.6;
    let rr = roll(index, salt ^ 0x1u);
    let plain_y = -half.y + 20.0;
    var nearest = AIR;
    if roll(index, salt ^ 0x2u) > broken {
        nearest = sample_new(
            city_block(local, vec3<f32>(0.0, plain_y, 0.0), vec3<f32>(half.x, 20.0, half.z)),
            0.15,
        );
    }
    let turn = roll(index, salt ^ 0x3u) * TAU;
    // The figure's frame: its feet (or chin) at the plain, facing +z.
    let q = turn_y(local - vec3<f32>(0.0, plain_y, 0.0), turn);
    // A body unit: about a head's height.
    let u = half.x * head;
    var body: f32;
    var eye: f32;
    switch kit {
        case 0u: {
            // Kneeling: shins along the plain, thighs up, torso, head
            // bowed, hands on the knees.
            let shins = min(
                min(
                    colossus_limb(q, vec3<f32>(0.0, 0.3, -1.0), vec3<f32>(0.0, 0.3, 1.0), 0.45, u, girth, least),
                    colossus_limb(q, vec3<f32>(0.7, 0.3, -1.0), vec3<f32>(0.7, 0.3, 1.0), 0.45, u, girth, least),
                ),
                colossus_limb(q, vec3<f32>(-0.7, 0.3, -1.0), vec3<f32>(-0.7, 0.3, 1.0), 0.45, u, girth, least),
            );
            let torso = colossus_limb(q, vec3<f32>(0.0, 1.0, -0.6), vec3<f32>(0.0, 3.4, -0.3), 1.0, u, girth, least);
            let shoulders = colossus_limb(q, vec3<f32>(-1.2, 3.3, -0.3), vec3<f32>(1.2, 3.3, -0.3), 0.55, u, girth, least);
            var arms = INF;
            for (var k = 0; k < 2; k++) {
                let s = 1.0 - 2.0 * f32(k);
                let arm = min(
                    colossus_limb(q, vec3<f32>(s * 1.3, 3.2, -0.3), vec3<f32>(s * 1.2, 1.6, 0.4), 0.35, u, girth, least),
                    colossus_limb(q, vec3<f32>(s * 1.2, 1.6, 0.4), vec3<f32>(s * 0.8, 0.9, 1.0), 0.32, u, girth, least),
                );
                arms = min(arms, arm);
            }
            let at = vec3<f32>(0.0, 4.1, 0.2);
            body = min(min(min(shins, torso), shoulders), min(arms, sphere(q - at * u, 0.55 * u)));
            eye = colossus_eyes(q, at, u);
        }
        case 1u: {
            // Only the head, huge, tilted, half in the plain.
            let tilt = (rr - 0.5) * 0.8;
            let h = vec3<f32>(
                q.x * cos(tilt) - q.y * sin(tilt),
                q.x * sin(tilt) + q.y * cos(tilt),
                q.z,
            ) / (4.5 * u);
            let skull = sphere(h - vec3<f32>(0.0, 0.6, 0.0), 0.62);
            let jaw = sphere(h - vec3<f32>(0.0, 0.3, 0.12), 0.48);
            let nose = capsule(h, vec3<f32>(0.0, 0.62, 0.55), vec3<f32>(0.0, 0.42, 0.68), 0.1);
            let brow = capsule(h, vec3<f32>(-0.3, 0.78, 0.48), vec3<f32>(0.3, 0.78, 0.48), 0.09);
            let e = length(vec3<f32>(abs(h.x) - 0.22, h.y - 0.66, h.z - 0.5)) - 0.08;
            body = min(min(min(skull, jaw), nose), brow) * 4.5 * u;
            eye = e * 4.5 * u;
        }
        default: {
            // Standing: legs, torso, head, the right arm raised.
            let legs = min(
                colossus_limb(q, vec3<f32>(0.5, 0.0, 0.0), vec3<f32>(0.4, 3.6, 0.0), 0.5, u, girth, least),
                colossus_limb(q, vec3<f32>(-0.5, 0.0, 0.2), vec3<f32>(-0.4, 3.6, 0.0), 0.5, u, girth, least),
            );
            let torso = colossus_limb(q, vec3<f32>(0.0, 3.8, 0.0), vec3<f32>(0.0, 6.2, 0.0), 1.0, u, girth, least);
            let shoulders = colossus_limb(q, vec3<f32>(-1.2, 6.1, 0.0), vec3<f32>(1.2, 6.1, 0.0), 0.55, u, girth, least);
            let raised = min(
                colossus_limb(q, vec3<f32>(1.3, 6.1, 0.0), vec3<f32>(1.7, 7.6, 0.3), 0.35, u, girth, least),
                colossus_limb(q, vec3<f32>(1.7, 7.6, 0.3), vec3<f32>(1.9, 9.0, 0.6), 0.32, u, girth, least),
            );
            let hanging = colossus_limb(q, vec3<f32>(-1.3, 6.1, 0.0), vec3<f32>(-1.5, 3.6, 0.3), 0.35, u, girth, least);
            let at = vec3<f32>(0.0, 7.0, 0.0);
            body = min(min(min(legs, torso), min(shoulders, raised)), min(hanging, sphere(q - at * u, 0.55 * u)));
            eye = colossus_eyes(q, at, u);
        }
    }
    let glow = clamp(1.0 - max(eye, 0.0) / (u * 0.15), 0.0, 1.0);
    return sample_or(nearest, glowing(sample_new(body, 0.35 + 0.4 * rr), glow));
}

fn colossus_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let c = celled_in(r, COLOSSUS_CELLS, p);
    let own = colossus_piece(c.index, c.local, c.half, cell, r);
    let across = colossus_piece(c.next, c.across, c.half, cell, r);
    return celled_join(c, own, across);
}
