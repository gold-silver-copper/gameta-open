//! The vehicles in the game: the vehicles crate's soft-body bike and buggy, with their rider and
//! driver, on the desert. A vehicle is a `sim::Thing` whose `ride` this is: it is drawn like any
//! other thing (its looks become `look::Part`s), and its trails, dust, scrapes and impacts come
//! from its bodies' contacts with the ground like everything else's.

use crate::sets::borrego::look::{Mesh, Part, Pose, Skin};
use crate::sets::borrego::people::Blend;
use crate::sets::borrego::sim::Desert;
use crate::sets::borrego::sound::EngineNote;
use glam::DVec3;
use vehicles::{Controls, Grip, Kind, Look, Vehicle};
use xpbd::BodyId;

/// What the desert's surface gives a tyre.
impl vehicles::Ground for Desert<'_> {
    fn grip(&self, x: f64, z: f64) -> Grip {
        let s = self.world.ground(x as f32, z as f32).surface;
        Grip {
            grip: f64::from(s.grip.max(0.0)),
            firmness: f64::from(s.firmness.max(0.0)),
            rolling: f64::from(s.rolling.max(0.0)),
        }
    }
}

/// A vehicle and its rider in the game's simulation.
pub struct Ride {
    pub vehicle: Vehicle,
}

impl Ride {
    pub fn kind(&self) -> Kind {
        self.vehicle.kind
    }

    /// The body the chase camera follows: the rider once thrown clear, else the vehicle.
    pub fn chased(&self) -> Option<BodyId> {
        match self.vehicle.rider() {
            Some(r) if r.thrown => Some(r.torso),
            _ => None,
        }
    }

    /// Whether a rider is aboard and holding on.
    pub fn ridden(&self) -> bool {
        self.vehicle.telemetry().ridden
    }

    /// Sets up the next step from `controls`.
    pub fn drive(
        &mut self,
        sim: &mut xpbd::Sim,
        ground: &Desert,
        controls: &Controls,
        dt: f64,
    ) -> Result<(), xpbd::Error> {
        self.vehicle.drive(sim, ground, controls, dt)
    }

    /// What its engine is doing, while it runs.
    pub fn engine(&self) -> Option<EngineNote> {
        let t = self.vehicle.telemetry();
        t.running.then_some(EngineNote {
            revs: t.rpm as f32,
            limit: t.limit as f32,
            cylinders: t.cylinders as f32,
            load: t.load as f32,
            throttle: t.opening as f32,
            cut: t.cut,
        })
    }
}

/// The game's parts for a vehicle's looks, made as its bodies stand now (just spawned or
/// seated, so as they were built).
pub fn parts(sim: &xpbd::Sim, looks: &[Look]) -> Vec<Part> {
    looks.iter().filter_map(|look| part(sim, look)).collect()
}

fn part(sim: &xpbd::Sim, look: &Look) -> Option<Part> {
    match look {
        Look::Rigid { body, mesh } => {
            // The mesh is in the body's own frame: placed where the body stands.
            let b = sim.body(*body)?;
            let placed = Pose {
                pos: b.position,
                rot: b.rotation,
            };
            Part::rigid(sim, *body, mesh_of(mesh), placed)
        }
        Look::Skinned { nodes, mesh } => {
            let world = Pose {
                pos: DVec3::ZERO,
                rot: glam::DQuat::IDENTITY,
            };
            Skin::new(sim, nodes.clone(), &mesh_of(mesh), world).map(Part::Skinned)
        }
        Look::Rods {
            beams,
            radius,
            colour,
        } => Some(Part::rods(sim, beams, *radius, *colour)),
        Look::Strut(strut) => Some(Part::strut(strut.clone())),
        Look::Chain(chain) => Some(Part::chain(chain.clone())),
        Look::Blended {
            bones,
            mesh,
            weights,
        } => Some(Part::Blended(Blend::new(
            bones.clone(),
            mesh.clone(),
            weights.clone(),
        ))),
    }
}

fn mesh_of(m: &vehicles::Mesh) -> Mesh {
    Mesh {
        positions: m.vertices.iter().map(|v| v.p).collect(),
        normals: m.vertices.iter().map(|v| v.n).collect(),
        colours: m.vertices.iter().map(|v| v.colour).collect(),
        tris: m.indices.as_chunks::<3>().0.to_vec(),
    }
}
