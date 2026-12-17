//! Identity never depends on a grid address. All transfers, including world
//! drops, commit only if the resulting containment graph and packing are valid.
use crate::api::{Avatar, Base, Belt, Gear, Mat, Outfit, Weave};
use crate::maps::Map;
use glam::{Vec3, vec3};
use serde::{Deserialize, Serialize};

pub const SWATCHES: &[u32] = &[
    0x122028, 0x303944, 0x67727d, 0xede6d1, 0xceb698, 0x844c39, 0xf85e38, 0xf4ab41, 0x8ea43a,
    0x235542, 0x1d8d83, 0x56ffdc, 0x83d7f4, 0x2855ad, 0x594778, 0xb05478,
];
pub const GLOWS: &[u32] = &[0x75ffff, 0xff9238, 0xff5599, 0x91ff73, 0xe6baff];
pub const SKIN: &[u32] = &[
    0x57352a, 0x79503b, 0xa46346, 0xb9835c, 0xd69d76, 0xeab88e, 0xf3cdb3,
];
pub const HAIR: &[u32] = &[
    0x20181a, 0x392920, 0x653a25, 0xa65c39, 0xc09460, 0xf4d68c, 0xadb2af, 0x42677a,
];
pub const BASES: &[Base] = &[Base::Shirt, Base::Undershirt, Base::Sweater];
pub const BELTS: &[Belt] = &[Belt::Standard, Belt::Utility, Belt::Bare];
pub const WEAVES: &[Weave] = &[
    Weave::Auto,
    Weave::Cotton,
    Weave::Canvas,
    Weave::Nylon,
    Weave::Wool,
    Weave::Denim,
    Weave::Leather,
    Weave::Rubber,
];
pub const FABRICS: &[Mat] = &[
    Mat::Fabric,
    Mat::Leather,
    Mat::Rubber,
    Mat::Carpet,
    Mat::Plastic,
];
pub const FINISH: &[Mat] = &[Mat::Metal, Mat::Plastic, Mat::Glass, Mat::Wood, Mat::Rubber];

pub fn cycle<T: Copy + PartialEq>(list: &[T], value: &mut T, by: i32) {
    if list.is_empty() {
        return;
    }
    let i = list.iter().position(|v| v == value).unwrap_or(0) as i32;
    if let Some(next) = list.get((i + by).rem_euclid(list.len() as i32) as usize) {
        *value = *next;
    }
}

pub struct Dice(pub u64);
impl Dice {
    pub fn next(&mut self, count: u8) -> u8 {
        self.0 = seed::mix(self.0, 0x626c_6f63_6b21);
        ((self.0 >> 32) % u64::from(count.max(1))) as u8
    }
    pub fn pick<T: Copy + Default>(&mut self, list: &[T]) -> T {
        list.get(self.next(list.len() as u8) as usize)
            .copied()
            .unwrap_or_default()
    }
    pub fn avatar(&mut self) -> Avatar {
        Avatar {
            height: 1.55 + self.next(25) as f32 * 0.02,
            build: self.next(11) as f32 / 10.0,
            legs: self.next(11) as f32 / 10.0,
            skin: self.pick(SKIN),
            hair: self.pick(HAIR),
            eyes: self.pick(SWATCHES),
            face: self.next(6),
            cut: self.next(6),
            beard: self.next(6),
            scar: self.next(2) == 0,
            shirt: self.pick(SWATCHES),
            coat: self.pick(SWATCHES),
            pants: self.pick(SWATCHES),
            boots: self.pick(HAIR),
            gloves: self.pick(SWATCHES),
            trim: self.pick(SWATCHES),
            jacket: self.next(5),
            hat: self.next(5),
            mask: self.next(3) == 0,
            glasses: self.next(2) == 0,
            pack: true,
            headset: self.next(3) == 0,
            textile: self.pick(FABRICS),
            outfit: Outfit {
                base: self.pick(BASES),
                shorts: self.next(2) == 0,
                shoes: self.next(2) == 0,
                belt: self.pick(BELTS),
                top: self.pick(WEAVES),
                bottom: self.pick(WEAVES),
                footwear: self.pick(WEAVES),
            },
        }
    }
    pub fn gear(&mut self) -> Gear {
        let shape = self.next(6);
        Gear {
            voice_id: None,
            shape,
            core: self.next(6),
            fins: self.next(6),
            shell: self.pick(SWATCHES),
            accent: self.pick(SWATCHES),
            glow: self.pick(GLOWS),
            mat: self.pick(FINISH),
            wear: self.next(21) as f32 / 20.0,
            decal: self.next(6),
        }
    }
}

pub fn valid_avatar(a: &Avatar) -> bool {
    (1.5..=2.1).contains(&a.height)
        && (0.0..=1.0).contains(&a.build)
        && (0.0..=1.0).contains(&a.legs)
        && a.face < 6
        && a.cut < 6
        && a.beard < 6
        && a.hat < 5
        && a.jacket < 5
        && FABRICS.contains(&a.textile)
}

pub fn valid_gear(g: Gear) -> bool {
    [g.shape, g.core, g.fins, g.decal]
        .into_iter()
        .all(|n| n < 6)
        && (0.0..=1.0).contains(&g.wear)
        && FINISH.contains(&g.mat)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Bin {
    Pocket,
    Pack,
    Case(u32),
    Quick(u8),
}
impl Bin {
    pub fn capacity_ml(self) -> u32 {
        match self {
            Self::Pocket => 4_500,
            Self::Pack => 12_000,
            Self::Case(_) => 3_600,
            Self::Quick(_) => 1_500,
        }
    }
    pub fn size(self) -> (u8, u8) {
        match self {
            Self::Pocket => (6, 3),
            Self::Pack => (8, 6),
            Self::Case(_) => (4, 3),
            Self::Quick(_) => (3, 2),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Place {
    Grid(Bin, u8, u8),
    /// The item's loose body in World.props. The position lives only there.
    Floor(u32),
    /// Not carried: the physical parcel belongs to another map's props.
    Away(Map),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Cargo {
    Pulse(Gear),
    Case,
    Charge,
    Float,
    Prism,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: u32,
    pub cargo: Cargo,
    pub place: Place,
    pub rotated: bool,
    pub condition: f32,
    pub count: u8,
}

impl Item {
    pub fn size(self) -> (u8, u8) {
        let (w, h) = match self.cargo {
            Cargo::Pulse(_) => (3, 1),
            Cargo::Case => (3, 2),
            Cargo::Float => (2, 1),
            _ => (1, 1),
        };
        if self.rotated { (h, w) } else { (w, h) }
    }
    pub fn name(self) -> &'static str {
        match self.cargo {
            Cargo::Pulse(_) => "Pulse",
            Cargo::Case => "Case",
            Cargo::Charge => "Flux",
            Cargo::Float => "Lift",
            Cargo::Prism => "Prism",
        }
    }
    pub fn detail(self) -> &'static str {
        match self.cargo {
            Cargo::Pulse(_) => "Equip in a numbered dock",
            Cargo::Case => "Nested storage  /  4 x 3",
            Cargo::Charge => "Restore full sync",
            Cargo::Float => "Low gravity  /  15s",
            Cargo::Prism => "Double pulse power  /  10s",
        }
    }
    /// External packed volume, independent of rotation, cosmetics and wear.
    /// The rigid case occupies the same space empty or full.
    pub fn volume_ml(self) -> u32 {
        u32::from(self.count)
            * match self.cargo {
                Cargo::Pulse(_) => 1_500,
                Cargo::Case => 4_200,
                Cargo::Charge => 250,
                Cargo::Float => 400,
                Cargo::Prism => 100,
            }
    }
    pub fn kg(self) -> f32 {
        self.count as f32
            * match self.cargo {
                Cargo::Pulse(g) => 0.9 + g.fins as f32 * 0.1,
                Cargo::Case => 0.6,
                Cargo::Charge => 0.2,
                Cargo::Float => 0.3,
                Cargo::Prism => 0.08,
            }
    }
    pub fn color(self) -> u32 {
        match self.cargo {
            Cargo::Pulse(g) => g.glow,
            Cargo::Case => 0xc3ad90,
            Cargo::Charge => 0x8df9bd,
            Cargo::Float => 0x7cbcf9,
            Cargo::Prism => 0xffab6a,
        }
    }
    pub fn parcel(self, pos: Vec3) -> crate::api::Prop {
        use crate::api::{Block, Kind, Prop};
        let (x, y) = self.size();
        let half = vec3(0.09 * x as f32, 0.062, 0.09 * y as f32);
        let mut parts = vec![Block {
            half,
            mat: Mat::Rubber,
            color: 0x243340,
            solid: true,
            ..Block::default()
        }];
        for side in [-1.0, 1.0] {
            parts.push(Block {
                center: Vec3::X * half.x * side * 0.73,
                half: vec3(0.011, half.y + 0.003, half.z + 0.003),
                mat: Mat::Metal,
                color: self.color(),
                ..Block::default()
            });
        }
        parts.push(Block {
            center: Vec3::Y * 0.064,
            half: vec3(half.x * 0.37, 0.004, 0.024),
            color: self.color(),
            mat: Mat::Light,
            ..Block::default()
        });
        Prop {
            id: self.parcel_id(),
            pos,
            parts,
            name: self.name().into(),
            kind: Kind::Loose,
            mass: self.kg(),
            ..Prop::default()
        }
    }
    pub fn parcel_id(self) -> u32 {
        self.id | PARCEL
    }
    pub fn bin(self) -> Option<Bin> {
        if let Place::Grid(b, ..) = self.place {
            Some(b)
        } else {
            None
        }
    }
    pub fn covers(self, b: Bin, x: u8, y: u8) -> bool {
        let Place::Grid(bin, u, v) = self.place else {
            return false;
        };
        let (w, h) = self.size();
        b == bin && x >= u && x - u < w && y >= v && y - v < h
    }
}

pub const PARCEL: u32 = 1 << 31;

/// References existing devices, never a second copy of the inventory.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Loadout {
    pub slot: u8,
    pub docks: [Option<(u32, Gear)>; 3],
}

impl Loadout {
    pub fn capture(bag: &Bag) -> Self {
        let docks = std::array::from_fn(|n| {
            let item = bag.dock(n as u8)?;
            if let Cargo::Pulse(g) = item.cargo {
                Some((item.id, g))
            } else {
                None
            }
        });
        Self {
            slot: bag.slot,
            docks,
        }
    }
    pub fn valid(&self, bag: &Bag) -> bool {
        self.docks
            .get(self.slot as usize)
            .is_some_and(Option::is_some)
            && self.docks.iter().flatten().all(|&(id, gear)| {
                valid_gear(gear)
                    && self.docks.iter().flatten().filter(|v| v.0 == id).count() == 1
                    && bag
                        .get(id)
                        .is_some_and(|it| matches!(it.cargo, Cargo::Pulse(_)))
            })
    }
    pub fn apply(&self, bag: &mut Bag) -> Result<(), String> {
        if !self.valid(bag) {
            return Err("Invalid loadout".into());
        }
        let mut next = bag.clone();
        let mut displaced = Vec::new();
        for it in &mut next.items {
            if let Some((n, (_, g))) = self
                .docks
                .iter()
                .enumerate()
                .find_map(|(n, dock)| dock.filter(|(id, _)| *id == it.id).map(|pair| (n, pair)))
            {
                if !bag.carried(*it) {
                    return Err(format!("Recover device {} first", it.id));
                }
                it.place = Place::Grid(Bin::Quick(n as u8), 0, 0);
                it.rotated = false;
                it.cargo = Cargo::Pulse(g);
            } else if matches!(it.bin(), Some(Bin::Quick(_))) {
                displaced.push(it.id);
                // Reserve no grid cells until every new dock is in place.
                it.place = Place::Floor(it.parcel_id());
            }
        }
        next.slot = self.slot;
        for id in displaced {
            if !next.recover(id) {
                return Err("Make space in pockets or pack first".into());
            }
        }
        if !next.valid() {
            return Err("Loadout does not fit".into());
        }
        *bag = next;
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Bag {
    pub items: Vec<Item>,
    pub slot: u8,
}

impl Default for Bag {
    fn default() -> Self {
        let mut bag = Self {
            items: vec![],
            slot: 0,
        };
        let mut dice = Dice(71);
        let mut add = |cargo, b, x, y, count| {
            bag.items.push(Item {
                id: bag.items.len() as u32 + 1,
                cargo,
                place: Place::Grid(b, x, y),
                rotated: false,
                condition: 1.0,
                count,
            });
        };
        add(Cargo::Case, Bin::Pack, 0, 0, 1);
        for n in 0..6 {
            let mut g = dice.gear();
            g.shape = n;
            if n == 0 {
                g.shell = 0xe8dfca;
                g.glow = 0x60ffe0;
                g.accent = 0xee5a2f;
                g.wear = 0.1;
            }
            if n < 3 {
                add(Cargo::Pulse(g), Bin::Quick(n), 0, 0, 1);
            } else {
                add(Cargo::Pulse(g), Bin::Pack, 4, n - 3, 1);
            }
        }
        add(Cargo::Charge, Bin::Pocket, 0, 0, 6);
        add(Cargo::Charge, Bin::Pocket, 2, 0, 3);
        add(Cargo::Float, Bin::Pocket, 0, 2, 4);
        add(Cargo::Prism, Bin::Case(1), 0, 0, 6);
        bag
    }
}

impl Bag {
    pub fn used_ml(&self, bin: Bin) -> u32 {
        self.items
            .iter()
            .filter(|it| it.bin() == Some(bin))
            .fold(0, |used, it| used.saturating_add(it.volume_ml()))
    }

    // Early feedback for dragging. The final layout is checked by valid(),
    // including dock swaps, loadout changes and deserialized inventories.
    pub fn over_capacity(&self, item: Item, bin: Bin) -> bool {
        item.bin() != Some(bin)
            && !matches!(bin, Bin::Quick(_))
            && self.used_ml(bin).saturating_add(item.volume_ml()) > bin.capacity_ml()
    }

    pub fn get(&self, id: u32) -> Option<Item> {
        self.items.iter().find(|i| i.id == id).copied()
    }
    pub fn dock(&self, n: u8) -> Option<Item> {
        self.items
            .iter()
            .find(|i| i.bin() == Some(Bin::Quick(n)))
            .copied()
    }
    pub fn gear(&self) -> Gear {
        match self.dock(self.slot).map(|i| i.cargo) {
            Some(Cargo::Pulse(g)) => g,
            _ => Gear::default(),
        }
    }
    /// Use changes the surface, never the timing or strength of a voice.
    pub fn worn(&self) -> Gear {
        let mut gear = self.gear();
        if let Some(it) = self.dock(self.slot) {
            gear.wear = 1.0 - (1.0 - gear.wear) * it.condition;
        }
        gear
    }
    pub fn scuff(&mut self) {
        if let Some(item) = self
            .items
            .iter_mut()
            .find(|i| i.bin() == Some(Bin::Quick(self.slot)))
        {
            item.condition = (item.condition - 0.0003).max(0.35);
        }
    }
    pub fn dress(&mut self, gear: Gear) {
        if let Some(item) = self
            .items
            .iter_mut()
            .find(|i| i.bin() == Some(Bin::Quick(self.slot)))
        {
            item.cargo = Cargo::Pulse(gear);
        }
    }
    pub fn carried(&self, item: Item) -> bool {
        let mut cursor = item;
        for _ in 0..=self.items.len() {
            match cursor.bin() {
                Some(Bin::Case(id)) => match self.get(id) {
                    Some(p) if p.cargo == Cargo::Case => cursor = p,
                    _ => return false,
                },
                Some(_) => return true,
                None => return false,
            }
        }
        false
    }
    pub fn cross(&self, source: Map, target: Map) -> Self {
        let mut bag = self.clone();
        for item in &mut bag.items {
            item.place = match item.place {
                Place::Floor(_) if source != target => Place::Away(source),
                Place::Away(map) if map == target => Place::Floor(item.parcel_id()),
                other => other,
            };
        }
        bag
    }
    fn storage(&self, item: Item) -> Place {
        if let Some(Bin::Case(id)) = item.bin()
            && let Some(case) = self.get(id)
        {
            return case.place;
        }
        item.place
    }
    // Include nested contents, not just the parcel ID. Neither a map switch
    // nor an older manual save may duplicate an item left on another map.
    pub fn same_parcels(&self, other: &Self, away: bool) -> bool {
        let belongs = |p: Place| {
            if away {
                matches!(p, Place::Away(_))
            } else {
                matches!(p, Place::Floor(_))
            }
        };
        let same = |a: &Self, b: &Self| {
            a.items
                .iter()
                .all(|it| !belongs(a.storage(*it)) || b.get(it.id) == Some(*it))
        };
        same(self, other) && same(other, self)
    }
    pub fn valid(&self) -> bool {
        if self.items.len() > 96
            || self.dock(self.slot).is_none()
            || self
                .items
                .iter()
                .filter(|it| it.cargo == Cargo::Case)
                .count()
                > 1
        {
            return false;
        }
        for &it in &self.items {
            if it.id == 0
                || it.id >= PARCEL
                || it.count == 0
                || it.count > 20
                || !(0.0..=1.0).contains(&it.condition)
                || self.items.iter().filter(|i| i.id == it.id).count() != 1
            {
                return false;
            }
            match it.cargo {
                Cargo::Pulse(g) if !valid_gear(g) => return false,
                Cargo::Case | Cargo::Pulse(_) if it.count != 1 => return false,
                _ => {}
            }
            let Place::Grid(b, x, y) = it.place else {
                if !matches!(it.place, Place::Away(_)) && it.place != Place::Floor(it.parcel_id()) {
                    return false;
                }
                continue;
            };
            match b {
                Bin::Quick(n)
                    if n >= 3 || x != 0 || y != 0 || !matches!(it.cargo, Cargo::Pulse(_)) =>
                {
                    return false;
                }
                Bin::Case(id)
                    if it.cargo == Cargo::Case
                        || !self.get(id).is_some_and(|i| i.cargo == Cargo::Case) =>
                {
                    return false;
                }
                _ => {}
            }
            let (w, h) = it.size();
            let (bw, bh) = b.size();
            if x.saturating_add(w) > bw
                || y.saturating_add(h) > bh
                || self.used_ml(b) > b.capacity_ml()
            {
                return false;
            }
            for u in x..x + w {
                for v in y..y + h {
                    if self
                        .items
                        .iter()
                        .any(|j| j.id != it.id && j.covers(b, u, v))
                    {
                        return false;
                    }
                }
            }
        }
        true
    }
    pub fn transfer(&mut self, id: u32, to: Place, rotate: bool) -> bool {
        let Some(old) = self.get(id) else {
            return false;
        };
        if matches!(self.storage(old), Place::Away(_)) || matches!(to, Place::Away(_)) {
            return false;
        }
        if let Place::Grid(bin, ..) = to
            && self.over_capacity(old, bin)
        {
            return false;
        }
        if let Place::Grid(Bin::Case(parent), ..) = to
            && !self.get(parent).is_some_and(|case| self.carried(case))
        {
            return false;
        }
        let mut next = self.clone();
        let target = if let Place::Grid(b, x, y) = to {
            self.items
                .iter()
                .find(|i| i.id != id && i.covers(b, x, y))
                .copied()
        } else {
            None
        };
        if let Some(t) = target
            && t.cargo == old.cargo
            && !matches!(old.cargo, Cargo::Pulse(_) | Cargo::Case)
            && t.count + old.count <= 20
            && t.condition == old.condition
        {
            next.items.retain(|i| i.id != id);
            if let Some(dst) = next.items.iter_mut().find(|i| i.id == t.id) {
                dst.count += old.count;
            }
        } else {
            for i in &mut next.items {
                if i.id == id {
                    i.place = to;
                    i.rotated ^= rotate;
                } else if target.is_some_and(|t| i.id == t.id)
                    && matches!(to, Place::Grid(Bin::Quick(_), ..))
                    && !matches!(old.place, Place::Floor(_))
                {
                    i.place = old.place;
                }
            }
            if next.dock(next.slot).is_none()
                && let Some(n) = (0..3).find(|&n| next.dock(n).is_some())
            {
                next.slot = n;
            }
        }
        if !next.valid() {
            return false;
        }
        *self = next;
        true
    }
    pub fn recover(&mut self, id: u32) -> bool {
        for rotate in [false, true] {
            for b in [Bin::Pocket, Bin::Pack] {
                for y in 0..b.size().1 {
                    for x in 0..b.size().0 {
                        if !self.items.iter().any(|i| i.covers(b, x, y))
                            && self.transfer(id, Place::Grid(b, x, y), rotate)
                        {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}

#[cfg(test)]
#[test]
fn full_case_rejects_a_free_row_and_round_trips_its_contents() {
    let mut bag = Bag::default();
    let case = bag
        .items
        .iter()
        .find(|it| it.cargo == Cargo::Case)
        .unwrap()
        .id;
    let bin = Bin::Case(case);
    let spares: Vec<_> = bag
        .items
        .iter()
        .filter(|it| matches!(it.cargo, Cargo::Pulse(_)) && it.bin() == Some(Bin::Pack))
        .map(|it| it.id)
        .collect();
    let pack = bag.used_ml(Bin::Pack);
    assert!(bag.transfer(spares[0], Place::Grid(bin, 1, 0), false));
    assert!(bag.transfer(spares[1], Place::Grid(bin, 0, 1), false));
    assert_eq!(bag.used_ml(bin), bin.capacity_ml());
    assert_eq!(
        bag.used_ml(Bin::Pack),
        pack - 2 * bag.get(spares[0]).unwrap().volume_ml()
    );
    let before = bag.clone();
    let empty_row = Place::Grid(bin, 0, 2);
    assert!(!bag.transfer(spares[2], empty_row, false));
    assert_eq!(bag, before);
    // A save can bypass transfer. Keep the entire grid legal while overfilling it.
    let mut edited = bag.clone();
    edited
        .items
        .iter_mut()
        .find(|i| i.id == spares[2])
        .unwrap()
        .place = empty_row;
    let encoded = ron::ser::to_string(&edited).unwrap();
    let invalid: Bag = ron::from_str(&encoded).unwrap();
    assert!(invalid.used_ml(bin) > bin.capacity_ml());
    assert!(!invalid.valid());
    let text = ron::ser::to_string(&bag).unwrap();
    let mut loaded: Bag = ron::from_str(&text).unwrap();
    assert!(loaded.valid());
    assert_eq!(loaded.used_ml(bin), bag.used_ml(bin));
    assert!(loaded.transfer(spares[0], Place::Grid(Bin::Pack, 4, 0), false));
    assert!(loaded.transfer(spares[2], empty_row, false));
    // Merging into a stack uses no more cells but still adds volume.
    assert!(loaded.transfer(spares[1], Place::Grid(Bin::Pack, 4, 1), false));
    let mut flux = loaded.items.iter().filter(|it| it.cargo == Cargo::Charge);
    let first = flux.next().unwrap().id;
    let second = flux.next().unwrap().id;
    let target = Place::Grid(bin, 1, 0);
    assert!(loaded.transfer(first, target, false));
    let before = loaded.clone();
    assert!(!loaded.transfer(second, target, false));
    assert_eq!(loaded, before);
}
