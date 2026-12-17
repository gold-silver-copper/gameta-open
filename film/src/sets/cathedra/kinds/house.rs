//! Town houses.

use super::{Built, Lot, Place};
use crate::sets::cathedra::church::FLAME;
use crate::sets::cathedra::geom::{Builder, Frame, mat};
use glam::{Vec2, Vec3};
use seed::Rng;
use std::f32::consts::PI;

/// A timber-framed house as wide as its lot: a jettied upper floor, its
/// ridge along the street or a gable to it, a chimney, sometimes a lantern.
pub fn build(lot: &Lot) -> Built {
    let mut rng = Rng::stream(lot.seed, 0x4057, 1);
    let mut b = Builder::default();
    // Built looking along +z from the line z = 0, then turned to the street.
    let f = &Frame {
        o: Vec3::ZERO,
        x: Vec3::X,
        y: Vec3::Y,
        z: Vec3::Z,
    };
    let w = lot.size.x;
    let depth = lot.size.y - 0.3;
    let eaves = rng.range(6.0, 10.5);
    let jetty = 0.45;
    let seed = rng.below(256) as u8;
    b.of_all([mat::HOUSE, seed, 0, 0]);
    b.mapped(*f, |b| {
        b.block_in(f, Vec3::new(0.0, -0.3, -depth), Vec3::new(w, 3.1, 0.0));
        b.block_in(f, Vec3::new(0.0, 3.1, -depth), Vec3::new(w, eaves, jetty));
    });
    // The roof: its ridge along the street, or a gable to it.
    let (z0, z1) = (-depth - 0.3, jetty + 0.4);
    if rng.chance(0.6) {
        b.of(mat::ROOF);
        let top = eaves + (z1 - z0) * 0.55;
        b.prism(
            &[
                f.at(Vec2::new(0.0, eaves), z0),
                f.at(Vec2::new(0.0, eaves), z1),
                f.at(Vec2::new(0.0, top), (z0 + z1) * 0.5),
            ],
            f.x * w,
        );
    } else {
        let top = eaves + w * 0.75;
        b.mapped(*f, |b| {
            b.prism(
                &[
                    f.at(Vec2::new(0.0, eaves), -depth),
                    f.at(Vec2::new(w, eaves), -depth),
                    f.at(Vec2::new(w * 0.5, top), -depth),
                ],
                f.z * (depth + jetty),
            );
        });
        b.of(mat::ROOF);
        // The slopes end at the lot's sides: the next house's begin there.
        for (x, lean) in [(0.25, 1.0), (w - 0.25, -1.0)] {
            let slope = Vec2::new(w * 0.5 - 0.25, top + 0.3 - eaves).normalize() * 0.25;
            b.prism(
                &[
                    f.at(Vec2::new(x, eaves - 0.1), z0),
                    f.at(Vec2::new(w * 0.5, top + 0.2), z0),
                    f.at(Vec2::new(w * 0.5 - lean * slope.y, top + 0.2 + slope.x), z0),
                    f.at(Vec2::new(x - lean * slope.y, eaves - 0.1 + slope.x), z0),
                ],
                f.z * (z1 - z0),
            );
        }
    }
    b.of(mat::STONE);
    let cx = rng.range(1.0, w - 1.0);
    b.block_in(
        f,
        Vec3::new(cx - 0.45, eaves - 0.5, -depth * 0.5 - 0.5),
        Vec3::new(cx + 0.45, eaves + depth * 0.36 + 1.6, -depth * 0.5 + 0.5),
    );
    if rng.chance(0.25) {
        let at = f.at(Vec2::new(w * 0.5, 3.3), jetty + 0.8);
        b.of(mat::IRON);
        b.fine(|b| {
            b.bar(
                &[f.at(Vec2::new(w * 0.5, 3.9), jetty), at + Vec3::Y * 0.6],
                f.x,
                0.06,
                0.06,
                false,
            );
            b.of(mat::GLOW);
            b.column(at, 0.16, 0.42, 4, 0.0);
        });
        b.of(mat::STONE);
        b.light(at + Vec3::Y * 0.2, FLAME * 1.3, 15.0);
    }
    Built::from(b).placed(Place::new(PI, Vec3::new(w, 0.0, 0.0)))
}
