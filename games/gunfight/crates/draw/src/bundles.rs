//! The overhead view of loose kit. Wrap small supplies in a field pouch,
//! with tape, buckles and a handle big enough to read from above. The pose
//! follows the real item, not its spawn point. Like worn kit these are
//! models in the moving layer, not paint left on the ground in fog.

use glam::{IVec3, Quat};
use gunfight_sim::{World, content::items::Category, items::Place};
use voxphys::matter::{MaterialId, Object, Pose, Voxel};

use crate::{
    look::{Ramp::*, Tone},
    moving::Sampled,
    people::{Group, Groups},
};

pub struct Bundles {
    kit: Object,
    aid: Object,
    case: Object,
}

impl Default for Bundles {
    fn default() -> Self {
        Self {
            kit: sew(Tone(Olive, 3), false),
            aid: sew(Tone(Accent, 1), true),
            case: sew(Tone(Accent, 4), false),
        }
    }
}

fn sew(canvas: Tone, cross: bool) -> Object {
    let mut object = Object::new(gunfight_sim::map::VOXEL_M);
    let mut panel = |(x, y, z), (w, d, h), colour: Tone| {
        for i in x..x + w {
            for j in y..y + d {
                for k in z..z + h {
                    object.set(
                        IVec3::new(i, j, k),
                        Some(Voxel::new(MaterialId(0), colour.code())),
                    );
                }
            }
        }
    };
    let tape = Tone(Accent, 3);
    let piping = Tone(Steel, 0);
    panel((-11, -7, 0), (22, 14, 6), piping);
    panel((-10, -6, 5), (20, 12, 2), canvas);
    panel((-5, 9, 3), (10, 2, 2), piping);
    for x in [-5, 3] {
        panel((x, 7, 3), (2, 3, 2), piping);
    }
    if cross {
        panel((-2, -5, 7), (4, 10, 1), tape);
        panel((-5, -2, 7), (10, 4, 1), tape);
    } else {
        for x in [-8, 5] {
            panel((x, -7, 7), (3, 14, 1), tape);
            panel((x - 1, -6, 8), (5, 3, 1), piping);
        }
        panel((-3, 0, 7), (6, 4, 1), Tone(Earth, 5));
    }
    object
}

impl Bundles {
    pub fn draw(&self, world: &World, groups: &mut Groups) -> Vec<Sampled<'_>> {
        let mut things = Vec::new();
        for (id, item) in world.items.iter() {
            let (Place::Ground(_), Some(body)) = (item.place, item.body) else {
                continue;
            };
            let Some(def) = world.def(id) else { continue };
            let object = match def.category() {
                _ if def.id.starts_with("campaign.") => &self.case,
                Category::Medical => &self.aid,
                Category::Helmet
                | Category::Carrier
                | Category::Rig
                | Category::Soft
                | Category::Clothing
                | Category::Backpack => &self.kit,
                _ => continue,
            };
            let Some(b) = world.physics.body(body) else {
                continue;
            };
            let at = b.middle();
            let key = u64::from(body.0);
            groups.hidden.insert(key);
            things.push(Sampled {
                object,
                pose: Pose::new(at.with_z((at.z - 0.1).max(0.0)), Quat::IDENTITY),
                key: (1u64 << 60) | key,
                group: Some(groups.add(Group::Fixture)),
            });
        }
        things
    }
}
