//! Light effects (a beam, a spark, a ring, an orb, a marker) as added,
//! glowing shapes, and the light the bright ones throw on the room.

use super::draw::{Item, Look, Pen, Vis, lin};
use crate::api::{Fx, FxKind, Light, Mat};
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

/// How the effect shader knows each kind: the number an instance carries
/// where a solid carries its material (0 beam, 1 spark, 2 ring, 3 orb, 4 marker).
fn code(kind: FxKind) -> Mat {
    match kind {
        FxKind::Beam => Mat::Concrete,
        FxKind::Spark => Mat::Plaster,
        FxKind::Ring => Mat::Wood,
        FxKind::Orb => Mat::Metal,
        FxKind::Marker => Mat::Glass,
    }
}

/// Draws `fx`; `facing` turns a card toward the eye.
pub fn draw(out: &mut Vec<Item>, fx: &Fx, facing: Quat) {
    let life = fx.life.clamp(0.0, 1.0);
    let size = fx.size.max(0.005);
    let look = |kind: FxKind, glow: f32| Look {
        color: lin(fx.color),
        mat: code(kind) as u8,
        glow,
        wear: 0.0,
    };
    let mut p = Pen {
        out,
        base: Mat4::IDENTITY,
        vis: Vis::Main,
        flag: 0.0,
    };
    match fx.kind {
        FxKind::Beam => {
            p.rod(
                fx.a,
                fx.b,
                size * (0.35 + 0.65 * life),
                look(FxKind::Beam, life),
            );
            p.card(fx.b, size * 5.0, facing, look(FxKind::Spark, life * 0.7));
        }
        FxKind::Spark => p.card(
            fx.a,
            size * (1.6 - 0.6 * life),
            facing,
            look(FxKind::Spark, life),
        ),
        FxKind::Ring => p.card(
            fx.a,
            size * (1.0 + 1.5 * (1.0 - life)),
            facing,
            look(FxKind::Ring, life),
        ),
        FxKind::Orb => {
            p.ball(
                fx.a,
                Vec3::splat(size),
                Quat::IDENTITY,
                look(FxKind::Orb, life),
            );
            p.card(fx.a, size * 3.2, facing, look(FxKind::Spark, life * 0.45));
        }
        FxKind::Marker => {
            p.rod(
                fx.a,
                fx.a + Vec3::Y * 2.2,
                size * 0.5,
                look(FxKind::Marker, life),
            );
            let flat = Quat::from_rotation_x(-FRAC_PI_2);
            p.card(
                fx.a + Vec3::Y * 0.03,
                size * 1.4,
                flat,
                look(FxKind::Ring, life),
            );
        }
    }
}

/// The light an effect throws, if it is one that lights the room.
pub fn light(fx: &Fx) -> Option<Light> {
    let (pos, radius) = match fx.kind {
        FxKind::Orb => (fx.a, 3.5),
        FxKind::Beam => (fx.b, 2.5),
        FxKind::Spark => (fx.a, 2.0),
        FxKind::Ring | FxKind::Marker => return None,
    };
    let power = 0.5 * fx.life.clamp(0.0, 1.0);
    (power > 0.01).then_some(Light {
        pos,
        color: fx.color,
        radius,
        power,
        group: 0,
    })
}
