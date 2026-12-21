//! An open fruit bar. Designed for the vertical camera: the awning rolls
//! back from the bins, the water level reads as concentric rings and the
//! glass catches the sky in broken diagonals. As with the garden markers,
//! the usable apron remains walkable. No second simulation in the renderer.

use glam::{IVec3, Quat};
use gunfight_sim::{
    World,
    utilities::{OrchardView, orchard},
};
use voxphys::matter::{MaterialId, Object, Pose, Voxel};

use crate::{
    look::{Ramp::*, Tone},
    moving::Sampled,
    people::{Group, Groups},
};

#[derive(Default)]
pub struct Stand {
    built: Option<(OrchardView, Carving, Carving)>,
    animation: Option<(u64, OrchardView, Carving)>,
}

impl Stand {
    pub fn draw<'a>(
        &'a mut self,
        world: &World,
        groups: &mut Groups,
        things: &mut Vec<Sampled<'a>>,
    ) {
        if gunfight_sim::residents::outbreak(world) {
            return;
        }
        let Some(o) = orchard(world) else { return };
        if self.built.as_ref().is_none_or(|(view, ..)| *view != o) {
            let mut bar = Carving::new();
            let mut lights = Carving::new();
            bar.build(o, &mut lights);
            self.built = Some((o, bar, lights));
        }
        let Some((_, bar, lights)) = &self.built else {
            return;
        };
        let group = groups.add(Group::Fixture);
        let glow = groups.glow();
        let pose = Pose::new(o.at.extend(0.), Quat::IDENTITY);
        let mut add = |part: &'a Carving, layer: u64, g| {
            things.push(Sampled {
                object: &part.0,
                group: Some(g),
                pose,
                key: (1u64 << 62) | layer,
            })
        };
        add(bar, 0, group);
        add(lights, 1, glow);
        if o.litter || o.pumping {
            let tick = world.steps / 8;
            if self
                .animation
                .as_ref()
                .is_none_or(|(t, view, _)| *t != tick || *view != o)
            {
                let mut bits = Carving::new();
                let t = (tick % 360) as f32;
                for i in 0..7 {
                    if o.litter {
                        let a = t * 0.23 + i as f32 * 2.4;
                        let x = (a.sin() * 12.) as i32;
                        let y = (a.mul_add(1.8, 2.).cos() * 5.) as i32;
                        bits.dot(x, y, 19 + i, Tone(Stone, 0));
                    }
                    if o.pumping {
                        let x = -24 + ((tick % 48) as i32 + i * 7) % 48;
                        bits.dot(x, 18, 29, BLUE);
                    }
                }
                self.animation = Some((tick, o, bits));
            }
            if let Some((_, _, bits)) = &self.animation {
                add(bits, 2, group);
            }
        }
    }
}

struct Carving(Object);

const BLUE: Tone = Tone(Accent, 2);
const HONEY: Tone = Tone(Accent, 4);
const LINEN: Tone = Tone(Accent, 3);
const RED: Tone = Tone(Accent, 1);

impl Carving {
    fn new() -> Self {
        Self(Object::new(1. / 32.))
    }

    fn dot(&mut self, x: i32, y: i32, z: i32, tone: Tone) {
        self.0.set(
            IVec3::new(x, y, z),
            Some(Voxel::new(MaterialId(0), tone.code())),
        );
    }

    fn plank(&mut self, x: i32, y: i32, z: i32, w: i32, d: i32, tone: Tone) {
        for dx in 0..w {
            for dy in 0..d {
                self.dot(x + dx, y + dy, z, tone);
            }
        }
    }

    fn disc(&mut self, x: i32, y: i32, z: i32, r: i32, tone: Tone) {
        for dx in -r..=r {
            for dy in -r..=r {
                if dx * dx + dy * dy <= r * r {
                    self.dot(x + dx, y + dy, z, tone);
                }
            }
        }
    }

    fn build(&mut self, o: OrchardView, lights: &mut Self) {
        let cold = o.mode == "cold";
        let pump = o.mode == "pump";
        let powered = o.charge > 0;
        let rail = if cold {
            BLUE
        } else if pump {
            HONEY
        } else {
            Tone(Brick, 1)
        };
        // Honeyed boards on legs. The real bags lie just in front, not
        // buried in scenery. A little red or white napkin marks a visit.
        for x in [-30, 28] {
            for z in 1..=11 {
                self.plank(x, -4, z, 3, 28, Tone(Earth, 1));
            }
        }
        for i in 0..10 {
            self.plank(-31, i * 3 - 5, 11, 63, 3, Tone(Earth, 2));
            self.plank(-31, i * 3 - 5, 12, 63, 2, Tone(Earth, 4));
        }
        if matches!(o.visitor, "shared" | "collected") {
            let cloth = if o.visitor == "shared" { RED } else { LINEN };
            for i in 0..6 {
                self.plank(18, i - 5, 13, 10 - i, 1, cloth);
            }
            self.plank(20, -5, 14, 1, 5, Tone(Earth, 5));
        }
        // Solar cells, each with the clipped corners of a wafer. Five
        // illuminated fuses below the panel double as a charge gauge.
        self.plank(17, 1, 14, 14, 16, Tone(Steel, 5));
        for col in 0..3 {
            for row in 0..3 {
                let (x, y) = (18 + col * 4, 3 + row * 5);
                self.plank(x, y, 15, 3, 3, Tone(Steel, 0));
                self.plank(x + 1, y - 1, 15, 1, 5, Tone(Steel, 1));
                self.dot(x + 1, y + 1, 16, BLUE);
            }
        }
        for i in 0..5 {
            self.plank(18 + i * 3, -1, 15, 2, 2, Tone(Steel, 0));
            if i < i32::from(o.charge.div_ceil(20)) {
                lights.plank(18 + i * 3, -1, 16, 2, 2, HONEY);
            }
        }
        // Copper water butt and a bent pipe running into the canopy.
        self.disc(-23, 6, 14, 8, Tone(Brick, 1));
        self.disc(-23, 6, 15, 7, Tone(Skin, 5));
        self.disc(-23, 6, 16, 6, Tone(Earth, 1));
        if o.tank > 0 {
            let r = i32::from((o.tank * 6).div_ceil(100));
            self.disc(-23, 6, 17, r, if pump { BLUE } else { Tone(Steel, 3) });
            self.plank(-23, 5 + r, 18, r / 2, 1, LINEN);
        }
        self.plank(-24, 10, 20, 3, 10, Tone(Brick, 4));
        self.plank(-24, 18, 21, 48, 2, Tone(Skin, 4));
        // Three slatted trays, one apricot for each of twelve servings.
        for tray in 0..3 {
            let x = tray * 10 - 14;
            self.plank(x, -4, 13, 10, 14, Tone(Earth, 5));
            self.plank(
                x + 1,
                -3,
                14,
                8,
                12,
                if cold { Tone(Steel, 2) } else { Tone(Earth, 1) },
            );
            for row in 0..4 {
                self.plank(x + 1, row * 3 - 2, 15, 8, 1, Tone(Earth, 2));
            }
            for i in 0..4 {
                let n = tray * 4 + i;
                if n >= o.food.min(12) as i32 {
                    continue;
                }
                let (u, v) = (x + 2 + 5 * (i % 2), i / 2 * 6);
                let bruised = (n as u32) < o.spoiling;
                self.disc(u, v, 16, 2, Tone(Brick, 2));
                let face = if powered { &mut *lights } else { &mut *self };
                face.plank(u - 1, v - 1, 17, 3, 3, if bruised { RED } else { HONEY });
                if bruised {
                    self.dot(u, v, 18, Tone(Brick, 0));
                } else {
                    face.dot(u - 1, v, 18, Tone(Accent, 5));
                    self.dot(u + 1, v + 1, 18, Tone(Green, 5));
                }
            }
        }
        if cold {
            // Catch the glass at the edges, leaving each fruit visible.
            for x in [-14, -4, 6] {
                for i in 0..4 {
                    self.dot(x + 4 + i / 2, 2 + i, 19, Tone(Steel, 5));
                }
                lights.plank(x, -5, 18, 9, 1, BLUE);
            }
        }
        if o.litter {
            for x in [-18, 13, -21, 6, 22] {
                self.disc(x, -8 - x % 3, 1, 2, Tone(Brick, 2));
            }
        }
        // A striped canvas valance, scalloped edge and a string of lamps.
        for i in 0..10 {
            let x = -14 + i * 3;
            let cloth = if i % 2 == 0 { rail } else { LINEN };
            self.plank(x, 11, 23, 3, 7, cloth);
            self.dot(x + 1, 10, 23, cloth);
            if i % 2 == 0 {
                self.disc(x + 1, 10, 24, 1, Tone(Earth, 1));
                if powered {
                    lights.disc(x + 1, 10, 25, 1, if cold { LINEN } else { HONEY });
                }
            }
        }
        // Round paper lantern over the striped roof: a copper hoop, warm
        // silk and a pale core. The unpowered shade stays visible by day.
        self.disc(1, 15, 26, 5, Tone(Brick, 0));
        self.plank(-1, 20, 27, 5, 2, Tone(Earth, 1));
        self.plank(-1, 9, 27, 5, 2, Tone(Earth, 1));
        self.disc(1, 15, 27, 4, Tone(Brick, 4));
        if powered {
            lights.disc(1, 15, 28, 4, HONEY);
            lights.disc(1, 15, 29, 2, Tone(Accent, 5));
        }
        // Tangled canopy with highlighted edges and clusters that ripen
        // from cream blossom through red to gold on the same stems.
        for i in 0..19 {
            let x = -27 + i * 3;
            let y = 22 + (i * 7 % 5);
            let r = 2 + i % 3 + i32::from(o.growth / 40);
            self.disc(x, y, 22, r + 1, Tone(Green, 0));
            self.disc(x, y, 23, r, Tone(Green, 2));
            self.disc(x - 1, y + 1, 24, r - 1, Tone(Green, 4));
            self.dot(x - 2, y + 2, 25, Tone(Olive, 5));
            if i * 5 < i32::from(o.growth) {
                self.disc(
                    x,
                    y - 1,
                    26,
                    1,
                    if o.growth < 40 {
                        LINEN
                    } else if i % 2 == 0 {
                        HONEY
                    } else {
                        RED
                    },
                );
                self.dot(x, y, 27, LINEN);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_stock_tracks_servings_and_bruises_until_blackout() {
        let mut view = OrchardView {
            at: glam::Vec2::ZERO,
            mode: "cold",
            charge: 1,
            tank: 0,
            growth: 0,
            food: 0,
            spoiling: 0,
            pumping: false,
            empty: 0,
            litter: false,
            visitor: "due",
            warm_hours: 0,
        };
        let glow = |view| {
            let mut lights = Carving::new();
            Carving::new().build(view, &mut lights);
            lights.0
        };
        let mut previous = glow(view).len();
        assert!(previous > 0);
        for food in 1..=12 {
            view.food = food;
            let lit = glow(view).len();
            assert!(lit > previous);
            previous = lit;
        }
        let bruises = |view| {
            glow(view)
                .voxels()
                .filter(|(_, v)| v.tone == RED.code())
                .count()
        };
        let mut red = bruises(view);
        for n in 1..=view.food {
            view.spoiling = n;
            let next = bruises(view);
            assert!(next > red);
            red = next;
        }
        view.charge = 0;
        view.mode = "blackout";
        assert!(glow(view).is_empty());
    }
}
