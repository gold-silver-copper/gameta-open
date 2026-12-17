//! An edge frame from the traversal planner's contact. Two local probes
//! determine its orientation; each palm then checks its own support.
use super::{Body, Mat3, Quat, Space, Vec3};
use crate::render::smooth;

#[derive(Clone, Copy)]
pub(super) struct Grip {
    pub lip: Vec3,
    wrists: [Option<Vec3>; 2],
    palm: Quat,
    outward: Vec3,
}

impl Grip {
    pub fn find(space: &Space, body: &Body, lip: Vec3, h: f32) -> Option<Self> {
        let approach = (lip - body.feet) * Vec3::new(1.0, 0.0, 1.0);
        if !lip.is_finite() || approach.length() > 1.05 {
            return None;
        }
        let dir = approach.normalize_or(Quat::from_rotation_y(-body.yaw) * Vec3::NEG_Z);
        // A thin shelf may end above the first probe. Don't borrow a
        // different wall in front of the planned edge.
        let face = [0.045, 0.012]
            .into_iter()
            .map(|depth| space.ray(lip - dir * 0.19 - Vec3::Y * depth, dir * 0.25))
            .find(|hit| {
                !hit.inside
                    && hit.blocked
                    && hit.normal.y.abs() <= 0.35
                    && hit.end.distance(lip) < 0.095
            })?;
        let surface = |at: Vec3| {
            let hit = space.ray(at + Vec3::Y * 0.065, Vec3::NEG_Y * 0.13);
            (hit.blocked && !hit.inside && hit.normal.y > 0.65).then_some(hit)
        };
        let top = surface(lip)?;
        let up = top.normal.try_normalize()?;
        let across = up.cross(face.normal).try_normalize()?;
        let into = up.cross(across);
        // Finger axes are +Y along the top, curling toward -Z (into it).
        // The middle of the palm is 55 mm past the wrist; the glove pad
        // rests on the plane rather than burying the wrist in the wall.
        let palm = Quat::from_mat3(&Mat3::from_cols(across, into, up));
        let offset = up * 0.021 - into * 0.055;
        // On a diagonal approach slide the pair towards the runner along
        // the edge, so the far shoulder doesn't have to span the diagonal.
        let slide = (0.6 * approach.dot(across)).clamp(-0.28, 0.28);
        let mut wrists = [-1.0, 1.0].map(|side| {
            for span in [0.096, 0.046] {
                let at = top.end + across * (side * h * span - slide);
                if let Some(hit) = surface(at)
                    && hit.end.distance(at) < 0.032
                    && hit.normal.dot(up) > 0.92
                {
                    return Some(hit.end + offset);
                }
            }
            None
        });
        if wrists.iter().all(Option::is_none) {
            wrists = [Some(top.end + offset), None];
        }
        Some(Self {
            lip,
            wrists,
            palm,
            outward: face.normal,
        })
    }

    /// Transfer weight onto the ledge, then unload as the hips clear it.
    /// On cancellation the authoritative climb blend runs this back down.
    fn support(self, feet: Vec3, h: f32, climb: f32) -> f32 {
        let rise = (self.lip.y - feet.y) / h;
        // The descent on the far side of a vault must not re-grip the rail.
        let horizontal = Vec3::new(self.outward.x, 0.0, self.outward.z);
        let near_side = (feet - self.lip).dot(horizontal);
        smooth(0.01, 0.39, climb) * smooth(0.09, 0.38, rise) * smooth(0.0, 0.19, near_side)
    }

    pub fn lean(self, feet: Vec3, h: f32, climb: f32) -> Vec3 {
        let target = match self.wrists {
            [Some(a), Some(b)] => (a + b) * 0.5,
            _ => self.lip,
        };
        let delta = target - feet;
        let flat = Vec3::new(delta.x, 0.0, delta.z);
        let advance = (flat.length() - h * 0.14).clamp(0.0, h * 0.22);
        let fold = 1.0 - smooth(0.35, 0.82, delta.y / h);
        let shift = flat.normalize_or_zero() * advance - Vec3::Y * (h * 0.16 * fold);
        shift * self.support(feet, h, climb)
    }

    pub fn plant(self, body: &Body, h: f32, climb: f32, side: f32) -> Option<(Vec3, Quat, f32)> {
        let [left, right] = self.wrists;
        let wrist = if side < 0.0 { left } else { right }?;
        let transfer = if side < 0.0 {
            1.0
        } else {
            smooth(0.20, 0.60, climb)
        };
        Some((
            wrist,
            self.palm,
            transfer * self.support(body.feet, h, climb),
        ))
    }
}

#[cfg(test)]
#[test]
fn hands_stay_on_the_sampled_edge_and_release_on_the_far_side() {
    use crate::api::{Block, Room};
    for (height, angle) in [(1.2, -0.45), (1.7, 0.32)] {
        let rot = Quat::from_rotation_y(angle);
        let outward = rot * Vec3::Z;
        let lip = Vec3::Y * height - Vec3::Z * 0.52;
        let shelf = Block {
            center: lip - outward * 0.48 - Vec3::Y * 0.5,
            half: Vec3::new(1.0, 0.5, 0.5),
            rot,
            solid: true,
            ..Default::default()
        };
        let space = Space::new(&Room {
            blocks: vec![shelf],
            ..Default::default()
        });
        let mut body = Body::default();
        let grip = Grip::find(&space, &body, lip, 1.8).unwrap();
        for side in [-1.0, 1.0] {
            let (wrist, palm, load) = grip.plant(&body, 1.8, 1.0, side).unwrap();
            assert!(load > 0.99);
            assert!((palm * Vec3::Y).dot(-outward) > 0.99);
            let pad = wrist + palm * Vec3::new(0.0, 0.055, -0.021);
            assert!((pad.y - height).abs() < 0.003);
            assert!((pad - lip).dot(outward).abs() < 0.003);
            body.feet.y += 0.15;
            let (next, _, _) = grip.plant(&body, 1.8, 1.0, side).unwrap();
            assert!(next.distance(wrist) < 0.001);
        }
        assert!(grip.support(body.feet, 1.8, 0.0) < 0.001);
        assert!(grip.support(Vec3::NEG_Z, 1.8, 1.0) < 0.001);
    }
}

#[cfg(test)]
#[test]
fn traversal_publishes_the_contact_and_clears_it_on_cancel() {
    use crate::api::{Block, Kind, Prop};
    use crate::settings::Cmd;
    let mut sim = crate::tests::arena();
    sim.w.props.push(Prop {
        id: 1,
        kind: Kind::Fixed,
        pos: Vec3::new(0.0, 0.75, -1.5),
        parts: vec![Block {
            half: Vec3::new(1.0, 0.75, 1.0),
            solid: true,
            ..Block::default()
        }],
        ..Prop::default()
    });
    sim.space.sync(&sim.w.props);
    sim.tick(Cmd {
        jump: true,
        fwd: 1.0,
        ..Cmd::default()
    });
    let b = sim.w.body;
    assert!(Grip::find(&sim.space, &b, b.hand.unwrap(), b.height).is_some());
    sim.tick(Cmd::default());
    assert!(sim.w.body.hand.is_none());
}
