//! Whose each moving thing is, for its paint (`moving`'s paint groups): a
//! person's authored models (`figures`, `models`) in its look's colours; an
//! item's matter in its own; the effects that are light glow.

use std::collections::{HashMap, HashSet};

use glam::Affine3A;
use gunfight_sim::{
    ItemId, PersonId, World,
    content::items::{Category, Layer, Region},
    items::{Place, Wear},
};

use crate::figures::{Figure, Prop};
use crate::look::{Look, Ramp, Tone};
use crate::{
    Part,
    models::{Models, Slot},
};

/// A painted voxel lit flat (its paint's tone's bit 12, `tones.wesl`'s
/// `flat_lit`): nothing that moves shadows it, every face lit as a top.
pub const FLAT_LIT: u32 = 1 << 12;

/// The infected's exposed skin. The hand and forearm models have their
/// own clothing slots, so only use this there when the slot is bare.
const PALLOR: Tone = Tone(Ramp::Olive, 5);

/// A paint group: how the voxels of the things in it are painted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Group {
    /// A shot's effects (`effects`), glowing: each voxel's tone a palette
    /// colour's code.
    Glow,
    /// Outdoor fixtures, authored directly in palette tones.
    Fixture,
    /// An item's matter, lying (`owner` 0) or held: each voxel its
    /// material's tone; matter made from its shape (`item`), taking the
    /// colour of the part it is of as much as its material is dyed.
    Item { owner: u32, item: Option<ItemId> },
    /// An authored model: each voxel's slot in its look's colours, `skin`
    /// and `hair` its own.
    Model {
        owner: u32,
        look: usize,
        skin: Tone,
        hair: Tone,
    },
}

/// The frame's paint groups, and which body is in which.
#[derive(Default)]
pub struct Groups {
    pub list: Vec<Group>,
    /// By the engine's body (its id's number).
    pub of_body: HashMap<u64, u32>,
    /// The player's owner number (0: no player).
    pub player_owner: u32,
    /// Owners with the outbreak's pallid complexion.
    infected: HashSet<u32>,
    /// The fallen's bodies in the engine: drawn as their rigs' models.
    pub hidden: HashSet<u64>,
}

impl Groups {
    pub fn add(&mut self, g: Group) -> u32 {
        let at = self
            .list
            .iter()
            .position(|x| *x == g)
            .unwrap_or(self.list.len());
        if at == self.list.len() {
            self.list.push(g);
        }
        at as u32
    }

    /// The group of the shots' effects.
    pub fn glow(&mut self) -> u32 {
        self.add(Group::Glow)
    }

    /// Each figure's and prop's paint group, in that order
    /// (`figures::Placed::of`).
    pub fn models(&mut self, models: &Models, figures: &[Figure], props: &[Prop]) -> Vec<u32> {
        let figures = figures.iter().map(|f| (f.owner, f.look, f.key));
        let props = props.iter().map(|p| (0, p.look, p.key));
        let group = |(owner, look, key)| {
            let (skin, hair) = if self.infected.contains(&owner) {
                // Keep the red tell on the crown, visible above any shirt.
                (PALLOR, Tone(Ramp::Accent, 1))
            } else {
                models.complexion(look, key)
            };
            self.add(Group::Model {
                owner,
                look,
                skin,
                hair,
            })
        };
        figures.chain(props).map(group).collect()
    }
}

/// What of what is mounted on gun `gun` shows on it: each part with a model
/// of its own, at the point on `gun_model` its socket's tag says, using the
/// pre-indexed `mounted` list.
fn attached_from(
    world: &World,
    models: &Models,
    mounted: &[(ItemId, usize, &'static str)],
    (gun_model, at, gun): (usize, Affine3A, ItemId),
) -> Vec<(usize, Affine3A)> {
    let mut out = Vec::new();
    for &(id, model, point) in mounted {
        if !gunfight_sim::items::holds(&world.items, gun, id) {
            continue;
        }
        let Some(p) = models.mount(gun_model, point) else {
            continue;
        };
        out.push((model, at * Affine3A::from_translation(p)));
    }
    out
}

/// The slots item `def` gives a person's look, its tones, and whether it
/// lies over what was there: a garment's cloth on what it covers, the item's
/// colour on its carrier or helmet.
fn dress_tones(def: &gunfight_sim::ItemDef, look: &Look) -> Vec<(Slot, Tone, bool)> {
    let near = |c: (f32, f32, f32)| look.nearest([c.0, c.1, c.2]);
    let colour = |slot, over| def.look.color.map(|c| (slot, near(c), over));
    let mut out = Vec::new();
    match def.category() {
        Category::Clothing => {
            let Some(worn) = &def.worn else { return out };
            let Some(cloth) = def.look.cloth else {
                return out;
            };
            let [a, b, c] = cloth.tones.map(near);
            let outer = matches!(worn.layer, Layer::Outer);
            if worn.covers.contains(&Region::Torso) {
                out.extend([
                    (Slot::Top, a, outer),
                    (Slot::TopB, b, outer),
                    (Slot::TopC, c, outer),
                ]);
                if worn.covers.contains(&Region::LeftArm) {
                    out.extend([
                        (Slot::Sleeve, a, outer),
                        (Slot::SleeveB, b, outer),
                        (Slot::Forearm, a, outer),
                    ]);
                } else {
                    out.push((Slot::Sleeve, a, outer));
                }
            }
            if worn.covers.contains(&Region::LeftLeg) {
                out.extend([
                    (Slot::Legs, a, outer),
                    (Slot::LegsB, b, outer),
                    (Slot::LegsC, c, outer),
                ]);
            }
            if worn.covers.contains(&Region::LeftFoot) {
                out.push((Slot::Boots, a, true));
            }
            if worn.covers.contains(&Region::LeftHand) {
                out.push((Slot::Gloves, a, true));
            }
            if worn.covers == [Region::Head] {
                out.push((Slot::Helmet, a, true));
            }
        }
        Category::Helmet | Category::Mask => out.extend(colour(Slot::Helmet, true)),
        Category::Carrier => {
            out.extend(colour(Slot::Plate, true));
            out.extend(def.look.accent.map(|c| (Slot::Webbing, near(c), true)));
        }
        Category::Soft => out.extend(colour(Slot::Vest, true)),
        Category::Rig => out.extend(colour(Slot::Webbing, false)),
        Category::Backpack => out.extend(colour(Slot::Pack, true)),
        _ => {}
    }
    out
}

/// Every person as its figure (a person's owner number is its place + 1),
/// the items' bodies in their groups, and the fallen's bodies to leave out.
pub fn groups(world: &World, models: &mut Models, look: &Look) -> (Groups, Vec<Figure>) {
    let mut out = Groups::default();
    let mut owners: HashMap<PersonId, u32> = HashMap::new();
    let content = &world.content;
    // What each person wears, in the order it is laid, and the tones its
    // clothes and gear give its look.
    let mut worn: HashMap<PersonId, Vec<(usize, usize, Part)>> = HashMap::new();
    let mut tones: HashMap<PersonId, Vec<(Slot, Tone)>> = HashMap::new();
    let mut mounted: Vec<(ItemId, usize, &'static str)> = Vec::new();
    let mut item_bodies: Vec<(ItemId, Place, u64)> = Vec::new();
    for (id, item) in world.items.iter() {
        if let Some(parked) = item.parked {
            out.hidden.insert(u64::from(parked.0));
        }
        if let Some(body) = item.body {
            item_bodies.push((id, item.place, u64::from(body.0)));
        }
        if matches!(item.place, Place::Mounted { .. }) {
            if let Some(def) = content.item(item.def)
                && let Some(a) = def.attachment()
            {
                let point = match a.mount.as_str() {
                    "rail_bottom" => Some("under"),
                    m if m.starts_with("thread") => Some("muzzle"),
                    "rail_top" | "reflex_rear" | "micro_rail" => Some("rail"),
                    _ => None,
                };
                if let (Some(point), Some(model)) =
                    (point, def.model.as_deref().and_then(|m| models.id(m)))
                {
                    mounted.push((id, model, point));
                }
            }
            continue;
        }
        let Place::Worn { person, on } = item.place else {
            continue;
        };
        let Some(def) = content.item(item.def) else {
            continue;
        };
        let (piece, given) = match on {
            Wear::Dressed => (models.worn_item(def), dress_tones(def, look)),
            Wear::Band(part) => {
                // A band's colour in its side's slot.
                let piece = models.band(def, part);
                let colour = piece.zip(def.look.color).map(|((.., part), (r, g, b))| {
                    (Models::band_slot(part), look.nearest([r, g, b]), true)
                });
                (piece, colour.into_iter().collect())
            }
            _ => continue,
        };
        if let Some(piece) = piece {
            worn.entry(person).or_default().push(piece);
        }
        for over in given {
            let list = tones.entry(person).or_default();
            // Later pieces lie over earlier ones: an outer layer's colour wins.
            if !list.iter().any(|(s, _)| *s == over.0) || over.2 {
                list.retain(|(s, _)| *s != over.0);
                list.push((over.0, over.1));
            }
        }
    }
    // In the vertical view the head and shoulders carry most of the
    // silhouette. Keep these colours in the normal sight and light passes.
    if gunfight_sim::residents::outbreak(world)
        && let Some(player) = world.player
    {
        let blue = Tone(Ramp::Accent, 2);
        let tape = Tone(Ramp::Accent, 3);
        tones.entry(player).or_default().extend([
            (Slot::Helmet, tape),
            (Slot::Sleeve, blue),
            (Slot::SleeveB, tape),
            (Slot::Forearm, blue),
            (Slot::Pack, blue),
            (Slot::Webbing, tape),
        ]);
    }
    let mut figures = Vec::with_capacity(world.people.len());
    for (n, (id, person)) in world.people.iter().enumerate() {
        let owner = n as u32 + 1;
        owners.insert(id, owner);
        if world.player == Some(id) {
            out.player_owner = owner;
        }
        if let Some(pool) = &person.pool {
            out.hidden.extend(pool.iter().map(|b| u64::from(b.0)));
        }
        if gunfight_sim::residents::former(&world.settlement.residents, id) {
            out.infected.insert(owner);
            let dressed = tones.entry(id).or_default();
            for bare in [Slot::Forearm, Slot::Gloves] {
                if !dressed.iter().any(|&(slot, _)| slot == bare) {
                    dressed.push((bare, PALLOR));
                }
            }
        }
        let base = models.look(content.look_name(person.look)).unwrap_or(0);
        let over = tones.get(&id).map_or(&[][..], Vec::as_slice);
        let held = person.held.and_then(|h| {
            let model = models.id(content.model_name(h.model))?;
            let ahead = h.at.inverse().transform_point3(h.muzzle).x;
            Some((models.fit(model, ahead), h.at, h.item))
        });
        let attached = held.map_or_else(Vec::new, |(m, at, gun)| {
            attached_from(world, models, &mounted, (m, at, gun))
        });
        figures.push(Figure {
            key: u64::from(owner),
            owner,
            parts: person.rig.parts,
            look: models.dressed(base, over),
            held: held.map(|(m, at, _)| (m, at)),
            attached,
            worn: worn.get_mut(&id).map_or_else(Vec::new, |w| {
                w.sort_unstable_by_key(|(at, ..)| *at);
                w.iter().map(|&(_, model, part)| (model, part)).collect()
            }),
        });
    }
    for (id, place, body) in item_bodies {
        let owner = gunfight_sim::items::carrier(&world.items, place)
            .and_then(|p| owners.get(&p))
            .copied()
            .unwrap_or(0);
        // Matter made from the item's shape (`gunfight_sim::items::model`), lying
        // loose.
        let shaped = matches!(place, Place::Hands(_) | Place::Ground(_));
        let g = out.add(Group::Item {
            owner,
            item: shaped.then_some(id),
        });
        out.of_body.insert(body, g);
    }
    (out, figures)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infection_leaves_the_wearers_cloth_visible() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../games/gunfight/assets/data");
        let content = gunfight_sim::Content::load(&data).unwrap();
        let world = gunfight_sim::map::neighborhood(content.into(), 1).unwrap();
        let mut models = Models::load().unwrap();
        let look = Look::load().unwrap();
        let (groups, figures) = groups(&world, &mut models, &look);
        assert!(!groups.infected.is_empty());
        for ((id, _), figure) in world.people.iter().zip(figures) {
            if !groups.infected.contains(&figure.owner) {
                continue;
            }
            let palette = &models.looks[figure.look].palette;
            for (_, item) in world.items.iter() {
                let Place::Worn {
                    person,
                    on: Wear::Dressed,
                } = item.place
                else {
                    continue;
                };
                if person != id {
                    continue;
                }
                let def = world.content.item(item.def).unwrap();
                for (slot, tone, _) in dress_tones(def, &look) {
                    assert_eq!(palette.get(&slot), Some(&tone), "{slot:?}");
                }
            }
        }
    }
}
