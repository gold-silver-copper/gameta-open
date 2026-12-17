//! What stands on the desert and stops a vehicle, in the physics: the world's
//! rocks as fixed hulls, the same shapes the renderer draws, and the trunks of
//! trees and the bodies of cacti as fixed capsules. What bends and breaks
//! above them (bushes, grass, limbs, cactus joints) is `brush.rs`'s. All of it is kept in the solver only around things that
//! move, so the desert's many thousands cost nothing where nothing is.

use crate::sets::borrego::sim::Desert;
use borrego_world::{Bed, Rock, World};
use glam::{DQuat, DVec3, Vec2, Vec3};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use xpbd::{Body, Collider, Filter, Material, Shape, Sim, Statics};

/// Movers within one cell of this many metres ask for the same things.
const CELL: f32 = 4.0;
/// What lies within these distances of a moving body is in the solver. Each
/// is over the widest such thing plus half `CELL`'s diagonal (2.83 m): a boulder reaches
/// about 4 m from its middle.
const BOULDER_REACH: f32 = 14.0;
const STONE_REACH: f32 = 6.0;
const TRUNK_REACH: f32 = 6.0;
/// What is in already stays until this much further out, so it does not come
/// and go at the edge.
const KEEP: f32 = 4.0;
/// Rock on dirt: grippy, with a little bounce.
const STONE: Material = Material {
    static_friction: 0.9,
    dynamic_friction: 0.75,
    restitution: 0.15,
};
/// Wood and cactus flesh: no bounce to speak of.
const WOOD: Material = Material {
    static_friction: 0.6,
    dynamic_friction: 0.5,
    restitution: 0.05,
};

/// A thing's name, the same from any query: ordered, so bodies enter and
/// leave the solver in the same order every run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Id {
    Rock(Bed, i32, i32),
    /// Where a plant stands, in centimetres.
    Plant(i32, i32),
}

enum Felt {
    Rock(Rock),
    Trunk { a: Vec3, b: Vec3, radius: f32 },
}

#[derive(Default)]
pub struct Obstacles {
    placed: Statics<Id>,
    /// One hull per shape and size, shared by every rock of both.
    hulls: HashMap<(u8, u8), Shape>,
    /// The cells of the last update's movers: nothing new is wanted until
    /// they change.
    cells: BTreeSet<(i32, i32)>,
}

impl Obstacles {
    /// Puts what is near `movers` into `sim` and takes out what is now far
    /// from all of them.
    pub fn update(&mut self, sim: &mut Sim, world: &World, movers: &[DVec3]) {
        let cells: BTreeSet<(i32, i32)> = movers
            .iter()
            .map(|p| {
                (
                    (p.x as f32 / CELL).floor() as i32,
                    (p.z as f32 / CELL).floor() as i32,
                )
            })
            .collect();
        if cells == self.cells {
            return;
        }
        let mut wanted: BTreeMap<Id, Felt> = BTreeMap::new();
        for &(cx, cz) in &cells {
            let at = (Vec2::new(cx as f32, cz as f32) + 0.5) * CELL;
            let rocks = world
                .rocks_near(at, BOULDER_REACH, Bed::Boulders)
                .chain(world.rocks_near(at, STONE_REACH, Bed::Stones));
            for rock in rocks {
                let (bed, x, z) = rock.id;
                wanted.insert(Id::Rock(bed, x, z), Felt::Rock(rock));
            }
            let plants = world
                .plants_near(at, TRUNK_REACH)
                .chain(world.scrub_near(at, TRUNK_REACH));
            for plant in plants {
                if let Some(borrego_world::Collider { a, b, radius }) = plant.collider {
                    let id = Id::Plant((plant.at.x * 100.0) as i32, (plant.at.z * 100.0) as i32);
                    wanted.insert(id, Felt::Trunk { a, b, radius });
                }
            }
        }
        self.cells = cells;
        let near = |at: DVec3, reach: f32| {
            let at = Vec2::new(at.x as f32, at.z as f32);
            movers
                .iter()
                .any(|m| Vec2::new(m.x as f32, m.z as f32).distance(at) <= reach)
        };
        let reach = |id: &Id| match id {
            Id::Rock(Bed::Boulders, ..) => BOULDER_REACH,
            Id::Rock(Bed::Stones, ..) => STONE_REACH,
            Id::Plant(..) => TRUNK_REACH,
        };
        // What is in already stays while it is within its reach and `KEEP` of a mover.
        let stays: Vec<Id> = self
            .placed
            .iter()
            .filter(|(id, _)| !wanted.contains_key(id))
            .filter(|(id, b)| {
                sim.body(*b)
                    .is_some_and(|b| near(b.position, reach(id) + KEEP))
            })
            .map(|(id, _)| id)
            .collect();
        let keys: Vec<Id> = wanted.keys().copied().chain(stays).collect();
        let hulls = &mut self.hulls;
        let made = self.placed.keep(sim, keys, |id| {
            Ok(match wanted.remove(&id) {
                Some(Felt::Rock(rock)) => {
                    hull(hulls, rock.shape, rock.rung).map(|h| rock_body(&rock, h))
                }
                Some(Felt::Trunk { a, b, radius }) => Some(trunk_body(a, b, radius)),
                None => None,
            })
        });
        if let Err(e) = made {
            eprintln!("borrego: a rock or trunk could not be put in the solver: {e}");
        }
    }
}

/// The hull of `shape` at size rung `rung`, built once into `hulls`.
fn hull(hulls: &mut HashMap<(u8, u8), Shape>, shape: u8, rung: u8) -> Option<Shape> {
    if let Some(s) = hulls.get(&(shape, rung)) {
        return Some(s.clone());
    }
    let size = f64::from(borrego_world::rock_size(rung));
    let points: Vec<DVec3> = borrego_world::shape_points(shape)
        .iter()
        .map(|p| p.as_dvec3() * size)
        .collect();
    let made = Shape::hull(&points).ok()?;
    hulls.insert((shape, rung), made.clone());
    Some(made)
}

/// A rock as a body: where and how turned it is drawn (`render::rocks`).
fn rock_body(rock: &Rock, hull: Shape) -> Body {
    Body::fixed(
        rock.at.as_dvec3(),
        DQuat::from_rotation_y(-f64::from(rock.turn)),
    )
    .with_collider(Collider::new(hull, STONE).with_filter(filter()))
}

/// An upright trunk from `a` to `b`, as a body.
fn trunk_body(a: Vec3, b: Vec3, radius: f32) -> Body {
    let (a, b) = (a.as_dvec3(), b.as_dvec3());
    let shape = Shape::Capsule {
        half_height: (b - a).length() * 0.5,
        radius: f64::from(radius),
    };
    Body::fixed((a + b) * 0.5, DQuat::IDENTITY)
        .with_collider(Collider::new(shape, WOOD).with_filter(filter()))
}

/// Like the ground, these touch everything but a vehicle's seat, which only
/// its rider's seat bones do, and the stems of plants, which grow among them.
fn filter() -> Filter {
    let all_but_seats = !vehicles::rig::SEAT;
    Filter {
        layer: all_but_seats,
        mask: all_but_seats & !crate::sets::borrego::brush::STEM,
        group: 0,
    }
}

/// The desert to set a vehicle down on: the ground, or the top of a rock
/// where one stands, so a vehicle picked up or reset by a boulder does not
/// appear inside it.
pub struct OnTop<'a>(pub &'a World);

impl xpbd::Terrain for OnTop<'_> {
    fn height(&self, at: DVec3) -> f64 {
        let (x, z) = (at.x, at.z);
        let at = Vec2::new(x as f32, z as f32);
        let ground = self.0.height(at.x, at.y);
        let rocks = self
            .0
            .rocks_near(at, BOULDER_REACH, Bed::Boulders)
            .chain(self.0.rocks_near(at, STONE_REACH, Bed::Stones));
        let top = rocks
            .filter_map(|rock| {
                let points = borrego_world::shape_points(rock.shape);
                let size = rock.size();
                let wide = points.iter().map(|p| p.x.hypot(p.z)).fold(0.0, f32::max);
                let high = points.iter().map(|p| p.y).fold(0.0, f32::max);
                (Vec2::new(rock.at.x, rock.at.z).distance(at) <= wide * size)
                    .then_some(rock.at.y + high * size)
            })
            .fold(ground, f32::max);
        f64::from(top)
    }

    fn sample(&self, at: DVec3) -> (f64, DVec3) {
        (self.height(at), { Desert::new(self.0).sample(at).1 })
    }

    fn material(&self, at: DVec3) -> Material {
        Desert::new(self.0).material(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sets::borrego::render;
    use xpbd::Settings;

    fn rock() -> Rock {
        Rock {
            id: (Bed::Boulders, 0, 0),
            at: Vec3::new(10.0, 2.0, -5.0),
            shape: 5,
            rung: 12,
            turn: 0.9,
            colour: Vec3::ONE,
        }
    }

    fn hull(rock: &Rock) -> Shape {
        let size = f64::from(rock.size());
        let points: Vec<DVec3> = borrego_world::shape_points(rock.shape)
            .iter()
            .map(|p| p.as_dvec3() * size)
            .collect();
        Shape::hull(&points).expect("a rock's hull")
    }

    /// The body a rock becomes carries each of its points to where the
    /// renderer's instance draws it.
    #[test]
    fn a_rock_is_felt_where_it_is_drawn() {
        let rock = rock();
        let body = rock_body(&rock, hull(&rock));
        for local in borrego_world::shape_points(rock.shape) {
            let felt = body.world_point(local.as_dvec3() * f64::from(rock.size()));
            let drawn = render::drawn_rock_point(&rock, local);
            assert!(
                felt.distance(drawn.as_dvec3()) < 1e-3,
                "{felt} against {drawn}"
            );
        }
    }

    /// In the solver, a ball dropped over a rock's highest drawn point first
    /// touches it there.
    #[test]
    fn a_ball_falls_onto_the_drawn_top_of_a_rock() {
        let rock = rock();
        let top = borrego_world::shape_points(rock.shape)
            .into_iter()
            .map(|p| render::drawn_rock_point(&rock, p))
            .fold(Vec3::splat(f32::MIN), |t, p| if p.y > t.y { p } else { t })
            .as_dvec3();
        let mut sim = Sim::new(Settings::default());
        sim.add_body(rock_body(&rock, hull(&rock)))
            .expect("the rock");
        let radius = 0.1;
        let ball = Body::solid(
            top + DVec3::Y * (radius + 0.3),
            DQuat::IDENTITY,
            Collider::new(Shape::Sphere { radius }, STONE),
            1000.0,
        )
        .expect("the ball");
        let id = sim.add_body(ball).expect("the ball");
        for _ in 0..600 {
            sim.step(1.0 / 300.0, None).expect("a step");
            if !sim.contacts().is_empty() {
                let y = sim.body(id).expect("the ball").position.y;
                assert!(
                    (y - radius - top.y).abs() < 0.04,
                    "touched at {y}, top {top}"
                );
                return;
            }
        }
        panic!("the ball never touched the rock");
    }
}
