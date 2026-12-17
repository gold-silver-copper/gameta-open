//! Close forest-floor detail at real trees: fungi, snapped litter, root
//! moss and lichen, needles hanging from a low snag at the drip edge.
//! Visual only: all below a metre, clear of the grip and of the bird.
use crate::botany::soil;
use crate::flight::Bird;
use crate::plumage::{Mesh, tint};
use crate::range::{Range, TREE_CELL, point};
use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use std::f32::consts::TAU;

#[path = "duff.rs"]
mod duff;

const BUDGET: usize = 18_000;
fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn quad(m: &mut Mesh, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: Vec3) {
    m.tri(a, b, c, col, 0.);
    m.tri(a, c, d, col, 0.);
}
/// Small diamond: a moss pad, lichen rosette or snapped pale end grain.
fn patch(m: &mut Mesh, c: Vec3, side: Vec3, up: Vec3, col: Vec3) {
    quad(m, c - side, c - up, c + side, c + up, col);
}
fn mushroom(m: &mut Mesh, root: Vec3, slope: Vec2, s: f32, lean: Vec2, v: f32) {
    let cap = tint(if v < 0.4 {
        0xc94f2e
    } else if v < 0.75 {
        0xe0a458
    } else {
        0xefe3c8
    });
    let at = |o: Vec2, h: f32| root + point(o, h + o.dot(slope)) * s;
    let (w, top) = (lean.perp() * 0.012, at(lean * 0.03, 0.11));
    let edge = point(w, 0.) * s;
    quad(
        m,
        at(-w, -0.01),
        at(w, -0.01),
        top + edge,
        top - edge,
        tint(0xe8dcc3),
    );
    let apex = top + Vec3::Y * (0.035 * s);
    for j in 0..5 {
        let a = v * TAU + j as f32 * TAU / 5.;
        let rim = |k: f32| top + point(Vec2::from_angle(a + k * TAU / 5.) * 0.055, -0.012) * s;
        m.tri(rim(0.), rim(1.), apex, cap * (0.85 + 0.07 * j as f32), 0.);
    }
}
pub fn draw(mesh: &mut Mesh, land: Range, b: Bird, time: f32) {
    let eye = b.pos.xz();
    let agl = b.pos.y - land.floor(eye);
    if land.vale.is_some() && agl < 66. {
        duff::draw(mesh, land, eye, agl);
    }
    if land.canyon || agl >= 20. {
        return;
    }
    let (start, home) = (mesh.0.len(), (eye / TREE_CELL).floor());
    for (dx, dz) in (-3..=3).flat_map(|dz| (-3..=3).map(move |dx| (dx, dz))) {
        // 243 detail vertices plus at most 48 for the root fan.
        if mesh.0.len() - start > BUDGET - 300 {
            return;
        }
        let cell = home + vec2(dx as f32, dz as f32);
        let Some(tree) = land.tree(cell) else {
            continue;
        };
        let (tp, dist) = (tree.base.xz(), tree.base.xz().distance(eye));
        if dist >= 17. {
            continue;
        }
        let (gy, slope) = soil(land, tp);
        let (grade, surf) = (slope.length(), land.surface(tp));
        if surf.wet() || gy - surf.water_y < 0.25 || grade > 1.05 {
            continue;
        }
        let hash = |k: f32| land.scatter(cell + vec2(613. * k, -389. * k));
        let moist =
            0.49 + 0.22 * (tp.x * 0.17 + (tp.y * 0.083).sin()).cos() - 0.22 * grade - 0.0007 * gy
                + 0.18 * (land.noise(tp * 0.05) - 0.5);
        let fade = ease((17. - dist) / 4.) * ease((20. - agl) / 7.);
        let away = |p: Vec2| ease((p.distance(eye) - 0.75) / 0.75);
        let (r0, ground, s) = (tree.height * 0.022, point(tp, gy), fade * away(tp));
        if land.vale.is_some() && gy - surf.water_y > 1.5 {
            duff::collar(mesh, tree, ground, slope, fade, moist);
        }
        if moist > 0.3 && s > 0.02 {
            for j in 0..5 {
                let d = Vec2::from_angle((j as f32 + hash(1.)) * TAU / 5.);
                let o = d * (r0 + 0.15);
                let c = ground + point(o, 0.05 + o.dot(slope)) * s;
                let (side, up) = (point(d.perp() * 0.14, 0.) * s, point(d * 0.17, 0.02) * s);
                patch(mesh, c, side, up, tint(0x4a6b2a));
                if j < 4 {
                    let e = Vec2::from_angle(hash(2. + j as f32) * TAU);
                    let h = 0.18 + 0.13 * j as f32;
                    let rad = r0 * (1. - (1.5 + h) / tree.height) + 0.006;
                    let col = tint(if j % 3 == 0 { 0xd98a3d } else { 0xb9c4a3 });
                    let c = point(tp + e * rad, gy + h * s);
                    patch(
                        mesh,
                        c,
                        point(e.perp() * 0.045, 0.) * s,
                        Vec3::Y * (0.04 * s),
                        col,
                    );
                }
            }
        }
        if moist > 0.52 && grade < 0.55 {
            let ang = hash(3.) * TAU;
            let cp = tp + Vec2::from_angle(ang) * (r0 + 0.35 + 0.4 * hash(4.));
            let (cy, cslope) = soil(land, cp);
            let (cs, s) = (land.surface(cp), fade * away(cp) * (0.8 + 0.5 * hash(5.)));
            if !cs.wet() && cy - cs.water_y >= 0.2 && s > 0.02 {
                for j in 0..7 {
                    let s = s * ease((19. - 1.5 * j as f32 - dist) / 3.);
                    if s < 0.01 {
                        continue;
                    }
                    let jf = j as f32;
                    let off = Vec2::from_angle(ang + jf * 2.4) * (0.05 + 0.03 * jf);
                    let root = point(cp + off, cy + off.dot(cslope));
                    let lean = Vec2::from_angle(ang + jf);
                    mushroom(
                        mesh,
                        root,
                        cslope,
                        s * (0.65 + 0.11 * jf),
                        lean,
                        hash(10. + jf),
                    );
                }
            }
        }
        if grade < 0.85 {
            let dir = Vec2::from_angle(hash(20.) * TAU);
            let p0 = tp + dir * (r0 + 0.5);
            let (p1, p2) = (p0 + dir * 0.55 + dir.perp() * 0.08, p0 + dir * 1.05);
            let s = fade * away(p1);
            if !land.surface(p1).wet() && s > 0.02 {
                let lie = |p: Vec2| point(p, soil(land, p).0 + 0.03 * s);
                let (c0, c1, c2) = (lie(p0), lie(p1), lie(p2));
                let (w, bark) = (point(dir.perp() * 0.04, 0.) * s, tint(0x5a4030));
                quad(
                    mesh,
                    c0 - w,
                    c0 + w,
                    c1 + w * 0.7,
                    c1 - w * 0.7,
                    bark * 0.85,
                );
                quad(
                    mesh,
                    c1 - w * 0.7,
                    c1 + w * 0.7,
                    c2 + w * 0.4,
                    c2 - w * 0.4,
                    bark,
                );
                patch(mesh, c2, w * 0.4, Vec3::Y * (0.03 * s), tint(0xd8c8a8));
            }
        }
        let ang = hash(30.) * TAU;
        let pd = |p: crate::range::Perch| (p.joint - p.root).xz().normalize_or(Vec2::X);
        let flip = tree
            .perch
            .is_some_and(|p| Vec2::from_angle(ang).dot(pd(p)) > 0.);
        let dir = Vec2::from_angle(ang + if flip { TAU / 2. } else { 0. });
        let ap = tp + dir * (1.4 + 0.5 * hash(31.));
        let (ay, aslope) = soil(land, ap);
        let s = fade * away(ap);
        if !land.surface(ap).wet() && s > 0.02 {
            let base = point(ap - dir * 0.35, ay - 0.35 * dir.dot(aslope));
            let (anchor, w) = (point(ap, ay + 0.75 * s), point(dir.perp() * 0.02, 0.) * s);
            quad(
                mesh,
                base - w,
                base + w,
                anchor + w * 0.5,
                anchor - w * 0.5,
                tint(0x6b4c36),
            );
            let sway = (time * 1.3 + hash(32.) * TAU).sin() * 0.012 * s;
            for j in 0..6 {
                let jf = j as f32;
                let top = anchor + point(dir.perp() * ((jf - 2.5) * 0.04 * s), -0.015 * jf * s);
                let tip = top + point(vec2(sway, sway * 0.6), -(0.16 + 0.03 * (jf % 3.)) * s);
                let side = point(dir.perp() * 0.007, 0.) * s;
                let col = tint(if j % 3 == 0 { 0xa96a35 } else { 0x2c5a3a });
                mesh.tri(top - side, top + side, tip, col, 0.);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detail_is_bounded_low_finite_and_repeatable() {
        let mut found = false;
        for seed in 0..8 {
            let land = Range::new(seed);
            let cells = (-20..=20).flat_map(|z| (-20..=20).map(move |x| vec2(x as f32, z as f32)));
            let Some(tree) = cells.filter_map(|c| land.tree(c)).next() else {
                continue;
            };
            let mut b = Bird::new(land);
            let at = tree.base.xz() + vec2(3., 2.);
            b.pos = point(at, land.floor(at) + 1.);
            let make = || {
                let mut m = Mesh::default();
                draw(&mut m, land, b, 1.);
                m.0
            };
            let verts = make();
            if verts.is_empty() {
                continue;
            }
            found = true;
            assert_eq!(verts, make());
            assert!(verts.len() <= BUDGET && verts.len() % 3 == 0);
            for v in &verts {
                assert!(v.iter().all(|n| n.is_finite()));
                let xz = vec2(
                    v.first().copied().unwrap_or(0.),
                    v.get(2).copied().unwrap_or(0.),
                );
                let agl = v.get(1).copied().unwrap_or(0.) - land.floor(xz);
                assert!((-1. ..2.5).contains(&agl), "understory floats at {agl} m");
            }
            b.pos.y = land.floor(at) + 25.;
            let mut high = Mesh::default();
            draw(&mut high, land, b, 1.);
            assert!(high.0.is_empty());
            break;
        }
        assert!(found, "some seed places detail at a real tree");
    }
}
