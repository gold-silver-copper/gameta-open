//! Cloisters.

use super::{Built, Door, Lot, Room, RoomKind};
use glam::{Vec2, Vec3};
use gothic::church::sconce;
use gothic::stone::{Builder, Frame, lancet, mat};

/// The outer wall's thickness.
const THICK: f32 = 0.7;

/// Four covered walks round a square garth, open to it through arches,
/// entered by a door in its front and its back wall. It is as wide as
/// the lot's shorter side, at the lot's front, in the middle.
pub fn build(lot: &Lot) -> Built {
    let mut b = Builder::default();
    let side = lot.size.x.min(lot.size.y);
    let walk = 3.6;
    let (floor, eaves, top) = (0.16, 3.9, 5.3);
    let o = Vec3::new((lot.size.x - side) * 0.5, 0.0, 0.0);
    // The four sides, each seen from the garth: its outer wall runs from `a` to `c`.
    let corners = [
        Vec2::ZERO,
        Vec2::new(side, 0.0),
        Vec2::new(side, side),
        Vec2::new(0.0, side),
    ];
    let bays = 6;
    let bay = (side - 2.0 * walk) / bays as f32;
    for (k, &a) in corners.iter().enumerate() {
        let c = corners.get((k + 1) % 4).copied().unwrap_or(a);
        // Along the wall; the frame faces in, towards the garth.
        let f = Frame::wall(o + Vec3::new(a.x, 0.0, a.y), o + Vec3::new(c.x, 0.0, c.y));
        b.of(mat::STONE);
        // The outer wall (a door through the front and back ones).
        let door = if k % 2 == 0 {
            lancet(side * 0.5, 1.2, floor - 0.1, 2.3, 1.5, 6)
        } else {
            Vec::new()
        };
        b.panel(
            &f,
            Vec2::new(0.0, -0.3),
            Vec2::new(side, top),
            &door,
            0.0,
            THICK,
        );
        // The arcade: an arch a bay, on the walk's inner edge.
        for i in 0..bays {
            let x = walk + i as f32 * bay;
            b.panel(
                &f,
                Vec2::new(x, -0.3),
                Vec2::new(x + bay, eaves),
                &lancet(x + bay * 0.5, bay * 0.5 - 0.3, floor - 0.1, 2.0, 1.5, 6),
                walk - 0.5,
                walk,
            );
        }
        // The corner pier where two arcades meet, the paving, the roof.
        b.block_in(
            &f,
            Vec3::new(walk - 0.5, -0.3, walk - 0.5),
            Vec3::new(walk, eaves, walk),
        );
        // (The paving runs between the walls' inner faces; the roof rests
        // on the outer wall from its middle line, its hips at 45 degrees to
        // the next walk's. Out to a wall's outer face, either would lie in
        // that face's plane.)
        b.of(mat::FLOOR);
        b.block_in(
            &f,
            Vec3::new(THICK, -0.3, THICK),
            Vec3::new(side - walk, floor, walk - 0.5),
        );
        b.of(mat::ROOF);
        let rest = THICK * 0.5;
        b.prism(
            &[
                f.at(Vec2::new(rest, top + 0.1), rest),
                f.at(Vec2::new(side - rest, top + 0.1), rest),
                f.at(Vec2::new(side - walk - 0.3, eaves + 0.1), walk + 0.3),
                f.at(Vec2::new(walk + 0.3, eaves + 0.1), walk + 0.3),
            ],
            Vec3::Y * -0.25,
        );
        // A sconce on the outer wall's inner face, in the walk.
        // (Beside the wall's door, if it has one: never in an opening.)
        let u = if door.is_empty() {
            side * 0.5
        } else {
            gothic::church::beside(&door)
        };
        let wall = f.at(Vec2::new(u, 0.0), THICK);
        sconce(&mut b, wall, f.z, floor, 11.0);
        b.of(mat::STONE);
    }
    let mut built = Built::from(b);
    let mid = o + Vec3::X * side * 0.5;
    let front = Door {
        outside: mid - Vec3::Z * 1.2,
        inside: mid + Vec3::new(0.0, floor, 2.0),
    };
    built.doors = vec![
        front,
        Door {
            outside: mid + Vec3::Z * (side + 1.2),
            inside: mid + Vec3::new(0.0, floor, side - 2.0),
        },
    ];
    built.rooms = vec![
        Room {
            kind: RoomKind::Walk,
            name: "the cloister walk",
            lo: o + Vec3::new(THICK, floor, THICK),
            hi: o + Vec3::new(side - THICK, eaves, walk - 0.5),
            way: vec![front.outside, front.inside],
        },
        Room {
            kind: RoomKind::Garth,
            name: "the garth",
            lo: o + Vec3::new(walk, 0.0, walk),
            hi: o + Vec3::new(side - walk, top, side - walk),
            way: vec![
                front.outside,
                front.inside,
                // Through an arch of the arcade (the third bay's middle).
                o + Vec3::new(walk + bay * 2.5, floor, 2.0),
                o + Vec3::new(walk + bay * 2.5, 0.0, side * 0.5),
            ],
        },
    ];
    built
}
