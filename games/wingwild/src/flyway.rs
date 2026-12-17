//! On the water: seasonal flocks move even when out of sight.
use crate::{
    chorus::Cue,
    plumage::{Mesh, tint},
    range::{Range, point},
    render::View,
};
use glam::{FloatExt, Vec2, Vec3, Vec3Swizzles, vec2};
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
struct Group {
    at: Vec3,
    dir: Vec2,
    phase: f32,
    open: f32,
    count: usize,
}

fn nearby(r: Range, eye: Vec3, time: f32, seasons: [f32; 4], mut visit: impl FnMut(Group)) {
    let here = eye.xz();
    if eye.y > 1120. {
        return;
    }
    let [spring, _, autumn, _] = seasons;
    let centre = (here / 800.).floor();
    for x in -2..=2 {
        for z in -2..=2 {
            let cell = centre + vec2(x as f32, z as f32);
            let phase = r.scatter(cell + 781.);
            if phase > 0.6 {
                continue;
            }
            let home = (cell + vec2(r.scatter(cell - 328.), r.scatter(cell + 132.))) * 800.;
            if home.distance(here) > 1250. || r.bed(home) > -1. {
                continue;
            }
            let radius = 160. + 155. * r.scatter(cell * 3.);
            let angle = TAU * phase + time * 14. / radius;
            let radial = Vec2::from_angle(angle);
            let open = (spring + autumn).smoothstep(0.04, 0.56);
            let q = home + radial * radius * open;
            let at = point(q, 0.12 + open * (r.floor(q) + 72. + phase * 87.));
            if eye.distance(at) < 850. {
                visit(Group {
                    at,
                    dir: radial.perp(),
                    phase,
                    open,
                    count: 5 + (phase * 20.) as usize,
                });
            }
        }
    }
}

pub(super) fn voices(
    r: Range,
    ear: Vec3,
    seasons: [f32; 4],
    old: f32,
    now: f32,
    emit: &mut impl FnMut(Cue, Vec3, f32),
) {
    nearby(r, ear, now, seasons, |g| {
        let call = |t: f32| (t / (12. - 9. * g.open) + g.phase).floor();
        if call(old) != call(now) {
            emit(Cue::Goose, g.at, 0.3 + 0.5 * g.open);
        }
        if g.open > 0.6 && ear.distance_squared(g.at) < 100. * 100. {
            emit(Cue::WingRush, g.at, 0.5);
        }
    });
}

pub(crate) fn draw(mesh: &mut Mesh, r: Range, view: &View) {
    let eye = view.eye;
    let clock = view.time;
    let [_, summer, _, _] = view.seasons;
    nearby(r, eye, clock, view.seasons, |g| {
        let fade = 1. - g.at.distance(eye).smoothstep(640., 850.);
        for i in 0..g.count {
            let id = i as f32;
            let rank = (id * 0.5).ceil();
            let side = if i % 2 == 0 { 1. } else { -1. };
            let order = rank * (side * g.dir.perp() * 1.8 - g.dir * 2.1);
            let phase = g.phase * TAU + id * 2.4;
            let drift = Vec2::from_angle(phase) * id.sqrt() * 2.;
            let q = g.at.xz() + drift.lerp(order, g.open);
            let s = r.surface(q);
            if g.open < 0.05 && !s.wet() {
                continue;
            }
            let alarm = 1. - view.bird.distance(g.at).smoothstep(8., 54.);
            let open = g.open.max(alarm);
            let level = g.at.y.max(s.water_y + 0.12).max(s.bed + 38. * g.open);
            let pos = point(
                q,
                level + alarm * 16. + g.open * (phase + clock * 1.3).sin(),
            );
            let far = eye.distance(pos).smoothstep(40., 440.);
            let juvenile = if i >= 9 { 1. - 0.56 * summer } else { 1. };
            goose(
                mesh,
                eye,
                (pos, g.dir),
                [clock * 13. + phase, open, fade * juvenile * (1. + far), far],
                g.phase,
            );
        }
    });
}

// Whichever way a triangle was built, it faces the eye.
fn face(mesh: &mut Mesh, eye: Vec3, [a, b, c]: [Vec3; 3], color: Vec3) {
    if (b - a).cross(c - a).dot(eye - a) >= 0. {
        mesh.tri(a, b, c, color, 0.);
    } else {
        mesh.tri(a, c, b, color, 0.);
    }
}

/// One goose: long black neck held straight out, heavy brown body, white
/// stern, slow deep beats of broad wings. On the water the wings close and
/// the neck stands up. `far` broadens the wing that carries at range.
fn goose(
    mesh: &mut Mesh,
    eye: Vec3,
    (pos, dir): (Vec3, Vec2),
    [stroke, open, scale, far]: [f32; 4],
    warmth: f32,
) {
    let fwd = point(dir, 0.);
    let side = fwd.cross(Vec3::Y);
    let at = |x: f32, y: f32, z: f32| pos + (side * x + Vec3::Y * y + fwd * z) * scale;
    let black = tint(0x16150f);
    let brown = tint(0x5c554c).lerp(tint(0x796449), warmth);
    let pale = tint(0xd8d0bd) * (0.95 + 0.1 * warmth);
    let above = eye.y > pos.y;
    let body = if above { brown } else { pale };
    let (chest, stern) = (at(0., 0., 0.2), at(0., 0., -0.42));
    face(mesh, eye, [chest, at(0.13, 0., -0.08), stern], body);
    face(mesh, eye, [chest, stern, at(-0.13, 0., -0.08)], body);
    // Neck: stretched ahead in flight, raised as the bird settles.
    let lift = 1. - open;
    let head = at(0., 0.02 + 0.36 * lift, 0.66 - 0.36 * lift);
    face(
        mesh,
        eye,
        [head, at(0.05, 0., 0.16), at(-0.05, 0., 0.16)],
        black,
    );
    face(
        mesh,
        eye,
        [head, at(0., 0.07, 0.2), at(0., -0.02, 0.12)],
        black,
    );
    if open <= 0.05 {
        // A hull on the water, flanks showing.
        let keel = at(0., 0.16, -0.1);
        face(mesh, eye, [chest, keel, stern], brown);
        return;
    }
    if far < 1. {
        face(
            mesh,
            eye,
            [at(0.07, 0.01, -0.3), stern, at(-0.07, 0.01, -0.3)],
            pale,
        );
    }
    let beat = 0.12 + 0.6 * stroke.sin();
    let reach = 0.82 * open;
    let wing = brown * if above { 0.69 } else { 1.03 };
    // Worn, pale covert edges taper into the wrist. Fade to the plain
    // wing before dropping the extra facet, keeping the silhouette intact.
    let detail = (1. - eye.distance_squared(pos) / (80. * 80.)).max(0.);
    let wear = (warmth * 7.).fract();
    for s in [-1., 1.] {
        let lead = at(s * 0.08, 0.02, 0.14);
        let trail = at(s * 0.08, 0.02, -0.16 - 0.08 * far);
        // The hand lags the arm: the wing bends through each beat.
        let wrist = at(s * 0.5 * reach * beat.cos(), 0.5 * reach * beat.sin(), 0.04);
        let hand = beat - 0.5 * stroke.cos();
        let tip = at(
            s * reach * (0.5 * beat.cos() + 0.5 * hand.cos()),
            reach * (0.5 * beat.sin() + 0.5 * hand.sin()),
            -0.14,
        );
        if detail > 0. {
            let edge = trail.lerp(lead, 0.12 + 0.15 * wear);
            face(mesh, eye, [lead, wrist, edge], wing);
            face(
                mesh,
                eye,
                [edge, wrist, trail],
                wing.lerp(pale, detail * (0.12 + 0.16 * wear)),
            );
        } else {
            face(mesh, eye, [lead, wrist, trail], wing);
        }
        face(mesh, eye, [wrist, tip, trail], wing * 0.8);
    }
}
