//! The world's one field asked point by point on the CPU: probes for the
//! spawn's search and the checks, and a ball's flight traced along its arc
//! (the hook). The field itself is the WGSL library (`gpu::library`),
//! compiled to native code by the crate that holds it (it implements
//! [`Field`]); this module is what the map's searches ask it through.

use std::sync::Arc;

use glam::{DVec3, Vec3};

use super::chunks;
use super::map::WorldMap;

/// Closer than this to the surface, metres, a ball's skin has met it.
pub const FLIGHT_BITE: f32 = 0.04;
/// The longest arc a flight is traced whole along, metres.
pub const FLIGHT_LONGEST: f32 = 368.0;
/// The most steps one flight's trace takes.
const FLIGHT_STEPS: u32 = 12_288;

/// A ball's flight: from `from`, at `velocity`, falling at `fall` m/s^2,
/// for `seconds`; the ball `radius` across; the chunks built round
/// `focus`, whose cells say what the world draws where it flies.
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub from: DVec3,
    pub velocity: Vec3,
    pub fall: f32,
    pub seconds: f32,
    pub radius: f32,
    pub focus: DVec3,
}

impl Flight {
    /// Where the ball's centre is `t` seconds out.
    pub fn at(&self, t: f32) -> DVec3 {
        self.from + (self.velocity * t - Vec3::Y * (0.5 * self.fall * t * t)).as_dvec3()
    }
}

/// Where a flight first meets the surface: when, the point of the surface
/// it bit, and the surface's normal there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bite {
    pub seconds: f32,
    pub point: DVec3,
    pub normal: Vec3,
}

/// The field at a point: its bound, its paint and its glow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Probe {
    pub d: f32,
    pub tone: f32,
    pub glow: f32,
}

/// The world's field of `map` at a point of the world, resolved to `cell`
/// metres.
pub trait Field: Send + Sync {
    fn probe(&self, map: &WorldMap, at: DVec3, cell: f32) -> Probe;
}

/// The field, as the searches ask it.
#[derive(Clone)]
pub struct WorldService {
    field: Arc<dyn Field>,
}

/// A flight's answer (it is traced when asked; the name is from when the
/// GPU answered a frame later).
pub struct PendingFlight(Option<Bite>);

impl PendingFlight {
    pub fn finish(self) -> Result<Option<Bite>, String> {
        Ok(self.0)
    }
}

impl WorldService {
    pub fn new(field: Arc<dyn Field>) -> Self {
        Self { field }
    }

    /// The field at each of `points`, resolved to `cell`.
    pub fn probe(
        &mut self,
        map: &WorldMap,
        points: &[DVec3],
        cell: f32,
    ) -> Result<Vec<Probe>, String> {
        self.probe_by(map, points, |_| cell)
    }

    /// The field at each of `points`, each resolved to its own cell.
    pub fn probe_by(
        &mut self,
        map: &WorldMap,
        points: &[DVec3],
        cell: impl Fn(DVec3) -> f32,
    ) -> Result<Vec<Probe>, String> {
        Ok(points
            .iter()
            .map(|p| self.field.probe(map, *p, cell(*p)))
            .collect())
    }

    /// Where `flight` first meets the surface, sphere-traced along its
    /// arc at the cells the chunks round its focus draw.
    pub fn trace(&mut self, map: &WorldMap, flight: &Flight) -> Result<Option<Bite>, String> {
        let fastest = flight.velocity.length() + flight.fall * flight.seconds;
        let at = |p: DVec3| self.field.probe(map, p, chunks::cell_at(flight.focus, p)).d;
        let mut t = 0.0f32;
        for _ in 0..FLIGHT_STEPS {
            let p = flight.at(t);
            let d = at(p) - flight.radius;
            if d < FLIGHT_BITE {
                // The surface's normal there, from four taps.
                let e = 0.25f32;
                let normal = super::mesher::TETRA
                    .iter()
                    .fold(Vec3::ZERO, |n, k| n + *k * at(p + (*k * e).as_dvec3()))
                    .normalize_or(Vec3::Y);
                let point = p - (normal * (d + flight.radius)).as_dvec3();
                return Ok(Some(Bite {
                    seconds: t,
                    point,
                    normal,
                }));
            }
            if t >= flight.seconds {
                break;
            }
            t = (t + d.max(FLIGHT_BITE) / fastest.max(1e-3)).min(flight.seconds);
        }
        Ok(None)
    }

    pub fn trace_begin(
        &mut self,
        map: &WorldMap,
        flight: &Flight,
    ) -> Result<PendingFlight, String> {
        self.trace(map, flight).map(PendingFlight)
    }
}
