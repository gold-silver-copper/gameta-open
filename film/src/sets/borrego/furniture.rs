//! The town's street furniture as soft bodies: what each prop is made of (rigid pieces, mass
//! points, beams between them and to the ground, skins), described once and used both to draw
//! it standing and to build it in the solver when a vehicle comes near.
//!
//! A post or pole is a rigid piece held in the ground by a footing of beams that yield and snap:
//! a steel post bends over and stays bent, a timber one snaps, a pole goes over and drags its
//! wires. A rail or wire is a thin rigid piece across its bay, hung from a post at each end by a
//! short beam that yields and snaps, so a wheel meets it anywhere along the bay. A chain-link
//! fence's fabric is a skin over its posts and top rail, with two rails behind it that are not
//! drawn, so it bends with them and tears where they part. A block wall is panels mortared to each other and
//! the ground. Barrels and barriers just stand there and are knocked about.

use crate::sets::borrego::look::{Mesh, Part, Pose, Skin};
use crate::sets::borrego::mesh;
use crate::sets::borrego::sim::DT;
use borrego_world::{Fence, Prop, Sign};
use glam::{DQuat, DVec3, Mat3, Vec2, Vec3};
use xpbd::{BeamId, BeamSpec, Body, BodyId, Collider, Error, Filter, Material, Shape, Sim};

/// One end of a beam.
#[derive(Clone, Copy, Debug)]
pub enum End {
    /// A point on a piece, in the piece's own frame.
    Piece(usize, DVec3),
    Node(usize),
    /// A point in the ground (or on something standing still), in the design's frame.
    Ground(DVec3),
    /// A point on something that is not part of this design (one of the poles a wire spans,
    /// the last post of the run before), in the design's frame: see [`Hold`].
    Tied(usize, DVec3),
}

/// A rigid piece: where it stands in the design's frame, its mass, collider and look (in its
/// own frame).
#[derive(Clone, Debug)]
pub struct Piece {
    pub pose: Pose,
    pub mass: f64,
    pub shape: Shape,
    pub mesh: Mesh,
    /// Too thin to be worth drawing far off.
    pub fine: bool,
}

/// A mass point.
#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub at: DVec3,
    pub mass: f64,
    pub radius: f64,
}

/// How a beam yields and snaps.
#[derive(Clone, Copy, Debug)]
pub struct Strength {
    pub yield_force: f64,
    pub break_strain: f64,
}

/// How a rod is drawn: its half thickness and colour.
pub type RodStyle = (f32, [u8; 4]);

/// A beam, drawn as a rod if `rod` says how.
#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub a: End,
    pub b: End,
    pub strength: Strength,
    pub rod: Option<RodStyle>,
}

/// A prop as built: its frame in the world and what it is made of.
#[derive(Clone, Debug)]
pub struct Design {
    pub frame: Pose,
    pub pieces: Vec<Piece>,
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    /// Meshes in the design's frame skinned to the listed ends (pieces by their centres).
    pub skins: Vec<(Vec<End>, Mesh)>,
    /// The piece others' `Tied` ends hang from.
    pub hold: usize,
}

/// A body something is tied to, and how it stood when built, so a point given where it stood
/// can be found on it wherever it has gone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Holder {
    pub body: BodyId,
    pub pos: DVec3,
    pub rot: DQuat,
}

impl Holder {
    /// Where the point that was at `rest` is now.
    fn point(&self, sim: &Sim, rest: DVec3) -> Option<DVec3> {
        let b = sim.body(self.body)?;
        Some(b.world_point(self.rot.inverse() * (rest - self.pos)))
    }
}

/// What a `Tied` end hangs from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// A body in the solver.
    On(Holder),
    /// A point standing still where it was built: what it is tied to is drawn standing there.
    Still,
    /// Nothing: what it was tied to has been cleared away.
    Cut,
}

/// A beam ending at a `Tied` end.
#[derive(Clone, Copy, Debug)]
pub struct Tie {
    /// `None` once it has snapped or been cut.
    beam: Option<BeamId>,
    /// Which end of the beam is the tied one.
    tied_is_a: bool,
    /// Where the tied end stood when designed, in the world.
    rest: DVec3,
}

/// A prop in the solver: its bodies (the still anchor last, if any), beams and looks.
#[derive(Debug)]
pub struct Built {
    pub bodies: Vec<BodyId>,
    pub beams: Vec<BeamId>,
    pub parts: Vec<Part>,
    /// Where each body stood when built, to tell whether it has been disturbed.
    pub rest: Vec<DVec3>,
    /// The still body `Tied` ends and the ground hang from, if any.
    pub anchor: Option<BodyId>,
    /// The beams tied to each of the two `Tied` slots.
    pub ties: [Vec<Tie>; 2],
    /// What others' `Tied` ends can hang from here.
    pub holder: Option<Holder>,
}

#[cfg(test)]
impl Tie {
    /// Whether its beam is in the solver.
    pub fn is_hung(&self, sim: &Sim) -> bool {
        self.beam.is_some_and(|id| sim.beam(id).is_some())
    }
}

/// The beam spec of `strength` between `a` and `b`: as stiff as the solver resolves.
fn spec_between(sim: &Sim, a: BodyId, b: BodyId, strength: Strength) -> Result<BeamSpec, Error> {
    let limit = sim.beam_stiffness_limit(a, b, DT)?;
    // A still body (an anchor) counts as no mass: the moving one sets the beam's pace.
    let mass = |id: BodyId| {
        sim.body(id)
            .filter(|b| b.is_dynamic())
            .map_or(0.0, |b| b.mass())
    };
    let light = match (mass(a), mass(b)) {
        (0.0, m) | (m, 0.0) => m,
        (ma, mb) => ma * mb / (ma + mb),
    };
    let stiffness = (0.5 * limit).min(1e9);
    Ok(BeamSpec {
        stiffness,
        // A little damping, so a struck fence rings down instead of on.
        damping: 0.05 * (stiffness * light).sqrt(),
        yield_force: strength.yield_force,
        break_strain: strength.break_strain,
    })
}

/// Hangs `ties` from `hold` instead of what they hung from, however far things have moved:
/// the beam's free end stays where it is. Rods drawn along them follow.
pub fn rehang(
    sim: &mut Sim,
    parts: &mut [Part],
    ties: &mut [Tie],
    anchor: Option<BodyId>,
    hold: Hold,
    now: f64,
) -> Result<(), Error> {
    for tie in ties {
        let Some(old) = tie.beam else { continue };
        let Some(beam) = sim.beam(old) else {
            tie.beam = None;
            continue;
        };
        let (ba, bb) = beam.bodies();
        let (la, lb) = beam.anchors();
        let spec = beam.spec();
        let (free, local) = if tie.tied_is_a { (bb, lb) } else { (ba, la) };
        let at = sim.body(free).map(|b| b.world_point(local));
        sim.remove_beam(old);
        let target = match hold {
            Hold::On(h) => h.point(sim, tie.rest).map(|p| (h.body, p)),
            Hold::Still => anchor.map(|id| (id, tie.rest)),
            Hold::Cut => None,
        };
        tie.beam = match (at, target) {
            (Some(at), Some((held, point))) if at.distance(point) > 1e-3 => {
                let strength = Strength {
                    yield_force: spec.yield_force,
                    break_strain: spec.break_strain,
                };
                let spec = spec_between(sim, free, held, strength)?;
                Some(sim.add_beam(free, held, at, point, spec)?)
            }
            _ => None,
        };
        for part in parts.iter_mut() {
            part.rehung(sim, old, tie.beam, now);
        }
    }
    Ok(())
}

fn srgb(r: u8, g: u8, b: u8) -> [u8; 4] {
    [r, g, b, 255]
}

const STEEL: [u8; 4] = [168, 172, 174, 255];
const TIMBER: [u8; 4] = [112, 88, 64, 255];
const WIRE: [u8; 4] = [60, 60, 58, 255];
/// How far a rail's piece stops short of the post at each end: the beam it hangs by, metres.
const RAIL_GAP: f64 = 0.2;
const POLE: [u8; 4] = [92, 72, 54, 255];
const BLOCK: [u8; 4] = [178, 166, 148, 255];

fn grip() -> Material {
    Material::new(0.6, 0.5, 0.1)
}

impl Design {
    /// Nothing yet, standing at `frame`.
    fn new(frame: Pose) -> Design {
        Design {
            frame,
            pieces: Vec::new(),
            nodes: Vec::new(),
            links: Vec::new(),
            skins: Vec::new(),
            hold: 0,
        }
    }

    /// Nothing at all.
    fn none() -> Design {
        Design::new(Pose {
            pos: DVec3::ZERO,
            rot: DQuat::IDENTITY,
        })
    }

    /// A point of an end where the design stands at rest, in the design's frame.
    fn rest_point(&self, end: End) -> DVec3 {
        match end {
            End::Piece(i, local) => self.pieces.get(i).map_or(local, |p| p.pose.apply(local)),
            End::Node(i) => self.nodes.get(i).map_or(DVec3::ZERO, |n| n.at),
            End::Ground(p) | End::Tied(_, p) => p,
        }
    }

    /// Appends the prop as it stands, in the world, to `out`. Fine detail (rods thinner than a
    /// centimetre, skins) only if `fine`.
    pub fn draw_standing(&self, fine: bool, out: &mut Mesh) {
        let place = |p: DVec3| self.frame.apply(p).as_vec3();
        let turn = |n: Vec3| (self.frame.rot * n.as_dvec3()).as_vec3();
        let mut add = |m: &Mesh, to_world: &dyn Fn(Vec3) -> Vec3, turn_n: &dyn Fn(Vec3) -> Vec3| {
            let base = out.positions.len() as u32;
            out.positions
                .extend(m.positions.iter().map(|p| to_world(*p)));
            out.normals.extend(m.normals.iter().map(|n| turn_n(*n)));
            out.colours.extend(&m.colours);
            out.tris.extend(m.tris.iter().map(|t| t.map(|i| i + base)));
        };
        for piece in self.pieces.iter().filter(|p| fine || !p.fine) {
            let pose = Pose {
                pos: self.frame.apply(piece.pose.pos),
                rot: self.frame.rot * piece.pose.rot,
            };
            add(&piece.mesh, &|p| pose.apply(p.as_dvec3()).as_vec3(), &|n| {
                (pose.rot * n.as_dvec3()).as_vec3()
            });
        }
        if fine {
            for (_, skin) in &self.skins {
                add(skin, &|p| place(p.as_dvec3()), &turn);
            }
        }
        for link in &self.links {
            if let Some((r, colour)) = link.rod
                && (fine || r >= 0.01)
            {
                let (a, b) = (
                    place(self.rest_point(link.a)),
                    place(self.rest_point(link.b)),
                );
                mesh::rod(out, a, b, r, colour);
            }
        }
    }

    /// Builds the prop in `sim`, its colliders in collision `group`, its `Tied` ends hanging
    /// from `holds`. On an error nothing of it is left in `sim`.
    pub fn build(&self, sim: &mut Sim, group: u32, holds: [Hold; 2]) -> Result<Built, Error> {
        let mut built = Built {
            bodies: Vec::new(),
            beams: Vec::new(),
            parts: Vec::new(),
            rest: Vec::new(),
            anchor: None,
            ties: [Vec::new(), Vec::new()],
            holder: None,
        };
        let made = self.build_into(sim, group, holds, &mut built);
        if let Err(e) = made {
            for id in &built.bodies {
                sim.remove_body(*id);
            }
            return Err(e);
        }
        Ok(built)
    }

    fn build_into(
        &self,
        sim: &mut Sim,
        group: u32,
        holds: [Hold; 2],
        built: &mut Built,
    ) -> Result<(), Error> {
        let filter = Filter {
            group,
            ..Filter::ALL
        };
        let mut pieces = Vec::with_capacity(self.pieces.len());
        for piece in &self.pieces {
            let pose = Pose {
                pos: self.frame.apply(piece.pose.pos),
                rot: self.frame.rot * piece.pose.rot,
            };
            let collider = Collider::new(piece.shape.clone(), grip()).with_filter(filter);
            // Bodies of uniform density, scaled to the piece's own mass.
            let trial = Body::solid(pose.pos, pose.rot, collider.clone(), 1000.0)?;
            let density = 1000.0 * piece.mass / trial.mass().max(1e-9);
            let id = sim.add_body(Body::solid(pose.pos, pose.rot, collider, density)?)?;
            built.bodies.push(id);
            if let Some(part) = Part::rigid(sim, id, piece.mesh.clone(), pose) {
                built.parts.push(part);
            }
            pieces.push(id);
        }
        let mut nodes = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let at = self.frame.apply(node.at);
            let collider = Collider::new(
                Shape::Sphere {
                    radius: node.radius,
                },
                grip(),
            )
            .with_filter(filter);
            let id = sim.add_body(Body::particle(at, node.mass)?.with_collider(collider))?;
            built.bodies.push(id);
            nodes.push(id);
        }
        let needs_anchor = self.links.iter().any(|l| {
            matches!(l.a, End::Ground(_) | End::Tied(..))
                || matches!(l.b, End::Ground(_) | End::Tied(..))
        });
        let anchor = if needs_anchor {
            let id = sim.add_body(Body::fixed(self.frame.pos, DQuat::IDENTITY))?;
            built.bodies.push(id);
            Some(id)
        } else {
            None
        };
        built.anchor = anchor;
        let body_of = |end: End| -> Option<BodyId> {
            match end {
                End::Piece(i, _) => pieces.get(i).copied(),
                End::Node(i) => nodes.get(i).copied(),
                End::Ground(_) => anchor,
                End::Tied(k, _) => match holds.get(k) {
                    Some(Hold::On(h)) => Some(h.body),
                    Some(Hold::Still) => anchor,
                    _ => None,
                },
            }
        };
        let cut = |end: End| matches!(end, End::Tied(k, _) if holds.get(k) == Some(&Hold::Cut));
        // Rods drawn alike share one part.
        let mut rods: Vec<(RodStyle, Vec<BeamId>)> = Vec::new();
        for link in &self.links {
            if cut(link.a) || cut(link.b) {
                continue;
            }
            let (Some(a), Some(b)) = (body_of(link.a), body_of(link.b)) else {
                return Err(Error::UnknownId);
            };
            // A tied end is found on what holds it, wherever that has gone by now.
            let place = |end: End, sim: &Sim| {
                let rest = self.frame.apply(self.rest_point(end));
                match end {
                    End::Tied(k, _) => match holds.get(k) {
                        Some(Hold::On(h)) => h.point(sim, rest).unwrap_or(rest),
                        _ => rest,
                    },
                    _ => rest,
                }
            };
            let (pa, pb) = (place(link.a, sim), place(link.b, sim));
            let spec = spec_between(sim, a, b, link.strength)?;
            let id = sim.add_beam(a, b, pa, pb, spec)?;
            built.beams.push(id);
            for (end, tied_is_a) in [(link.a, true), (link.b, false)] {
                if let End::Tied(k, _) = end
                    && let Some(list) = built.ties.get_mut(k)
                {
                    list.push(Tie {
                        beam: Some(id),
                        tied_is_a,
                        rest: self.frame.apply(self.rest_point(end)),
                    });
                }
            }
            if let Some(style) = link.rod {
                match rods.iter_mut().find(|(s, _)| *s == style) {
                    Some((_, list)) => list.push(id),
                    None => rods.push((style, vec![id])),
                }
            }
        }
        for ((r, colour), beams) in rods {
            built.parts.push(Part::rods(sim, &beams, r, colour));
        }
        for (ends, mesh) in &self.skins {
            // A skin keeps its nodes, so a tied corner stays on this prop's own still point: what
            // it is tied to may be taken out of the solver before this is.
            let ids: Vec<BodyId> = ends
                .iter()
                .filter_map(|e| match e {
                    End::Tied(..) => anchor,
                    e => body_of(*e),
                })
                .collect();
            if let Some(skin) = Skin::new(sim, ids, mesh, self.frame) {
                built.parts.push(Part::Skinned(skin));
            }
        }
        built.rest = built
            .bodies
            .iter()
            .filter_map(|id| sim.body(*id).map(|b| b.position))
            .collect();
        built.holder = pieces.get(self.hold).and_then(|id| {
            let b = sim.body(*id)?;
            Some(Holder {
                body: *id,
                pos: b.position,
                rot: b.rotation,
            })
        });
        Ok(())
    }
}

/// The frame of a prop standing at `at` with its x along `x` on the ground.
fn frame(at: Vec3, x: Vec2) -> Pose {
    let x = x.normalize_or(Vec2::X);
    Pose {
        pos: at.as_dvec3(),
        // Turning about y by a carries x to (cos a, -sin a) on the ground (x, z).
        rot: DQuat::from_rotation_y(f64::from((-x.y).atan2(x.x))),
    }
}

/// A point of `p` in `frame`'s own coordinates.
fn local(frame: &Pose, p: Vec3) -> DVec3 {
    frame.rot.inverse() * (p.as_dvec3() - frame.pos)
}

/// An upright piece standing on the ground at `foot`: a capsule `height` tall and `r` thick,
/// its look `mesh` given with the foot at the origin. Its collider stops just short of the
/// ground: the footing holds it up, and a post that stands costs no ground contact.
fn post(foot: DVec3, height: f64, r: f64, mass: f64, yaw: DQuat, mut mesh: Mesh) -> Piece {
    let half = height * 0.5;
    for p in &mut mesh.positions {
        p.y -= half as f32;
    }
    Piece {
        pose: Pose {
            pos: foot + DVec3::Y * half,
            rot: yaw,
        },
        mass,
        shape: Shape::Capsule {
            half_height: (half - r - CLEAR_OF_GROUND).max(0.01),
            radius: r,
        },
        mesh,
        fine: false,
    }
}

/// How far a post's collider stops short of the ground at each end, metres.
const CLEAR_OF_GROUND: f64 = 0.03;

/// Holds piece `i` (standing on the ground at `foot`, `height` tall) in the ground: three
/// beams from its foot down and `spread` out, two from a point `lever` up it out to the ground,
/// so it is held in every way but spinning on its own axis.
fn footing(
    d: &mut Design,
    i: usize,
    foot: DVec3,
    height: f64,
    lever: f64,
    spread: f64,
    strength: Strength,
) {
    // Down at 45 degrees, so the foot beams carry the piece's weight as much as its sway.
    let down = foot - DVec3::Y * spread;
    let bottom = DVec3::Y * (-height * 0.5);
    let up = DVec3::Y * (-height * 0.5 + lever);
    for k in 0..3 {
        let a = k as f64 / 3.0 * std::f64::consts::TAU;
        d.links.push(Link {
            a: End::Piece(i, bottom),
            b: End::Ground(down + DVec3::new(a.cos(), 0.0, a.sin()) * spread),
            strength,
            rod: None,
        });
    }
    for dir in [DVec3::X, DVec3::Z] {
        d.links.push(Link {
            a: End::Piece(i, up),
            b: End::Ground(foot + dir * spread),
            strength,
            rod: None,
        });
    }
}

/// The design of `prop`, given its index for anything rolled per prop (colours).
pub fn design(prop: &Prop, index: usize) -> Design {
    let roll = seed::unit(seed::mix(0x960b, index as u64));
    match prop {
        Prop::Fence { kind, posts, tied } => fence(*kind, posts, *tied),
        Prop::Wall { joints, height } => wall(joints, *height),
        Prop::Pole { at, height, arm } => pole(*at, *height, *arm, roll),
        Prop::Sign { at, facing, kind } => sign(*at, *facing, *kind),
        Prop::Mailbox { at, facing } => mailbox(*at, *facing),
        Prop::Barrel { at } => barrel(*at, roll),
        Prop::Barrier { at, facing } => barrier(*at, *facing, index),
    }
}

fn fence(kind: Fence, posts: &[Vec3], tied: bool) -> Design {
    let (Some(first), Some(last)) = (posts.first(), posts.last()) else {
        return Design::none();
    };
    let f = frame(*first, Vec2::new(last.x - first.x, last.z - first.z));
    let mut d = Design::new(f);
    let Kind {
        height,
        r,
        mass,
        foot,
        rails,
        rail,
        rail_mass,
        rail_r,
        look,
    } = Kind::of(kind);
    let yaw = DQuat::IDENTITY;
    // A tied run's first point is the post of the run before: none of its own there.
    let own = usize::from(tied);
    for p in posts.iter().skip(own) {
        let foot_at = local(&f, *p);
        let mut m = Mesh::default();
        match kind {
            Fence::Chain => {
                mesh::prism(
                    &mut m,
                    Vec3::ZERO,
                    (0.0, height as f32),
                    (0.03, 0.03),
                    6,
                    STEEL,
                );
                mesh::prism(
                    &mut m,
                    Vec3::Y * height as f32,
                    (0.0, 0.04),
                    (0.04, 0.02),
                    6,
                    STEEL,
                );
            }
            Fence::Wood => mesh::cuboid(
                &mut m,
                Vec3::Y * (height as f32 * 0.5),
                Vec3::new(0.045, height as f32 * 0.5, 0.045),
                Mat3::IDENTITY,
                TIMBER,
            ),
            Fence::Wire => mesh::cuboid(
                &mut m,
                Vec3::Y * (height as f32 * 0.5),
                Vec3::new(0.02, height as f32 * 0.5, 0.012),
                Mat3::IDENTITY,
                srgb(70, 88, 70),
            ),
        }
        let i = d.pieces.len();
        d.pieces.push(post(foot_at, height, r, mass, yaw, m));
        footing(&mut d, i, foot_at, height, 0.5, 0.35, foot);
    }
    d.hold = posts.len().saturating_sub(own + 1);
    // Where post `k` of the run is, as an end: a piece, or the last post of the run before.
    let post_end = |k: usize, at: DVec3, local: DVec3| match k.checked_sub(own) {
        Some(i) => End::Piece(i, local),
        None => End::Tied(0, at + local + DVec3::Y * (height * 0.5)),
    };
    // Rails or wires from post to post: a thin piece across the bay that a wheel meets anywhere,
    // hung from each post by a short beam.
    for (i, pair) in posts.windows(2).enumerate() {
        let &[pa, pb] = pair else { continue };
        let (a, b) = (local(&f, pa), local(&f, pb));
        let first_rail = d.pieces.len();
        for &(h, shown) in rails {
            let local_h = DVec3::Y * (h - height * 0.5);
            let across = b - a;
            let length = across.length();
            let half = (length * 0.5 - RAIL_GAP).max(0.05);
            let mut m = Mesh::default();
            if shown {
                let (r, colour) = look;
                let end = Vec3::Y * half as f32;
                mesh::rod(&mut m, -end, end, r, colour);
            }
            let piece = d.pieces.len();
            d.pieces.push(Piece {
                pose: Pose {
                    pos: (a + b) * 0.5 + DVec3::Y * h,
                    rot: DQuat::from_rotation_arc(DVec3::Y, across.normalize_or(DVec3::X)),
                },
                mass: rail_mass,
                shape: Shape::Capsule {
                    half_height: (half - rail_r).max(0.01),
                    radius: rail_r,
                },
                mesh: m,
                fine: look.0 < 0.01,
            });
            let rod = shown.then_some(look);
            for (k, at, side) in [(i, a, -1.0), (i + 1, b, 1.0)] {
                d.links.push(Link {
                    a: post_end(k, at, local_h),
                    b: End::Piece(piece, DVec3::Y * (side * half)),
                    strength: rail,
                    rod,
                });
            }
        }
        if kind == Fence::Chain {
            // The fabric over the bay, skinned to both posts and the top rail.
            let ends = vec![
                post_end(i, a, DVec3::ZERO),
                post_end(i + 1, b, DVec3::ZERO),
                End::Piece(first_rail, DVec3::ZERO),
            ];
            d.skins.push((ends, chain_link(a, b, height as f32 - 0.08)));
        }
    }
    d
}

/// How a kind of fence is built: post height and radius, a post's mass, how its footing
/// gives, its rails (height, and whether drawn), how they give, each rail's mass and collider
/// radius, and how they look.
struct Kind {
    height: f64,
    r: f64,
    mass: f64,
    foot: Strength,
    rails: &'static [(f64, bool)],
    rail: Strength,
    rail_mass: f64,
    rail_r: f64,
    look: RodStyle,
}

impl Kind {
    fn of(kind: Fence) -> Kind {
        let give = |yield_force, break_strain| Strength {
            yield_force,
            break_strain,
        };
        match kind {
            Fence::Chain => Kind {
                height: 1.5,
                r: 0.03,
                mass: 6.0,
                foot: give(2_400.0, 0.25),
                // The rails not drawn are what the fabric would stop a wheel with.
                rails: &[(1.45, true), (0.8, false), (0.35, false)],
                rail: give(3_000.0, 0.15),
                rail_mass: 2.0,
                rail_r: 0.03,
                look: (0.022, STEEL),
            },
            Fence::Wood => Kind {
                height: 1.25,
                r: 0.05,
                mass: 14.0,
                foot: give(3_500.0, 0.03),
                rails: &[(1.1, true), (0.7, true), (0.3, true)],
                rail: give(2_000.0, 0.02),
                rail_mass: 3.0,
                rail_r: 0.035,
                look: (0.035, srgb(132, 104, 76)),
            },
            Fence::Wire => Kind {
                height: 1.2,
                r: 0.02,
                mass: 3.0,
                foot: give(1_200.0, 0.4),
                rails: &[(1.05, true), (0.8, true), (0.55, true), (0.3, true)],
                // A wire stretches a long way for its short beam before it parts.
                rail: give(900.0, 1.0),
                rail_mass: 0.5,
                rail_r: 0.03,
                look: (0.004, WIRE),
            },
        }
    }
}

/// Chain-link fabric from post `a` to post `b` (in a fence's frame), `height` tall: thin
/// diamond strands both ways, standing a little off the posts' line.
fn chain_link(a: DVec3, b: DVec3, height: f32) -> Mesh {
    let mut m = Mesh::default();
    let (a, b) = (a.as_vec3(), b.as_vec3());
    let along = b - a;
    let length = along.length();
    if length < 0.1 {
        return m;
    }
    let x = along / length;
    let normal = x.cross(Vec3::Y).normalize_or(Vec3::Z);
    let off = normal * 0.035;
    let pitch = 0.22;
    let width = 0.012;
    let colour = srgb(150, 156, 158);
    let point = |s: f32, y: f32| a + x * s + Vec3::Y * y + off;
    let count = ((length + height) / pitch).ceil() as i32;
    for dir in [1.0f32, -1.0] {
        for k in 0..count {
            // Strand from the bottom at s0 rising at 45 degrees, clipped to the bay.
            let s0 = if dir > 0.0 {
                k as f32 * pitch - height
            } else {
                k as f32 * pitch
            };
            let (mut t0, mut t1) = (0.0f32, height);
            // s = s0 + dir * t must stay within 0..length.
            let lo = if dir > 0.0 { -s0 } else { s0 - length };
            let hi = if dir > 0.0 { length - s0 } else { s0 };
            t0 = t0.max(lo);
            t1 = t1.min(hi);
            if t1 - t0 < 0.05 {
                continue;
            }
            let p0 = point(s0 + dir * t0, t0 + 0.04);
            let p1 = point(s0 + dir * t1, t1 + 0.04);
            let w = x * (width * 0.7);
            mesh::face(&mut m, [p0 - w, p0 + w, p1 + w, p1 - w], colour);
        }
    }
    m
}

fn wall(joints: &[Vec3], height: f32) -> Design {
    let (Some(first), Some(last)) = (joints.first(), joints.last()) else {
        return Design::none();
    };
    let f = frame(*first, Vec2::new(last.x - first.x, last.z - first.z));
    let mut d = Design::new(f);
    let thick = 0.2;
    let mortar = Strength {
        yield_force: 5_000.0,
        break_strain: 0.01,
    };
    let footing = Strength {
        yield_force: 6_000.0,
        break_strain: 0.015,
    };
    for pair in joints.windows(2) {
        let &[pa, pb] = pair else { continue };
        let (a, b) = (local(&f, pa), local(&f, pb));
        let length = a.distance(b);
        // On the higher end's ground and just clear of it, so it wakes touching nothing; what
        // is drawn reaches down to the lower end's ground.
        let base = a.y.max(b.y) + CLEAR_OF_GROUND;
        let skirt = (a.y - b.y).abs() as f32 + CLEAR_OF_GROUND as f32;
        let centre = DVec3::new(
            (a.x + b.x) * 0.5,
            base + f64::from(height) * 0.5,
            (a.z + b.z) * 0.5,
        );
        let x = (b - a).with_y(0.0).normalize_or(DVec3::X);
        let rot = DQuat::from_rotation_arc(DVec3::X, x);
        let half = Vec3::new(length as f32 * 0.5 - 0.005, height * 0.5, thick * 0.5);
        let mut m = Mesh::default();
        mesh::cuboid(&mut m, Vec3::ZERO, half, Mat3::IDENTITY, BLOCK);
        mesh::cuboid(
            &mut m,
            Vec3::Y * -(half.y + skirt * 0.5),
            Vec3::new(half.x, skirt * 0.5, half.z),
            Mat3::IDENTITY,
            BLOCK,
        );
        mesh::cuboid(
            &mut m,
            Vec3::Y * (half.y + 0.03),
            Vec3::new(half.x + 0.005, 0.03, half.z + 0.025),
            Mat3::IDENTITY,
            srgb(150, 140, 126),
        );
        // Courses of block, scored into the face.
        let courses = (height / 0.2).round() as i32;
        for k in 1..courses {
            let y = -half.y + k as f32 * height / courses as f32;
            for s in [-1.0f32, 1.0] {
                // Wound to face out on either side.
                let line = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(i, j)| {
                    let p = Vec3::new(i * s * half.x, y + j * 0.008, s * half.z);
                    ::mesh::lift(p, Vec3::Z * s)
                });
                mesh::face(&mut m, line, srgb(140, 130, 116));
            }
        }
        let volume = f64::from(half.x * half.y * half.z) * 8.0;
        let i = d.pieces.len();
        d.pieces.push(Piece {
            pose: Pose { pos: centre, rot },
            mass: volume * 1_100.0,
            shape: Shape::cuboid(half.as_dvec3()).unwrap_or(Shape::Sphere { radius: 0.2 }),
            mesh: m,
            fine: false,
        });
        // Mortared to the footing along its bottom.
        for s in [-1.0f64, 1.0] {
            for t in [-1.0f64, 1.0] {
                let corner = DVec3::new(
                    s * f64::from(half.x) * 0.9,
                    -f64::from(half.y),
                    t * f64::from(half.z),
                );
                let at = Pose { pos: centre, rot }.apply(corner);
                d.links.push(Link {
                    a: End::Piece(i, corner),
                    b: End::Ground(at - DVec3::Y * 0.3 + rot * DVec3::new(s * 0.2, 0.0, t * 0.2)),
                    strength: footing,
                    rod: None,
                });
            }
        }
        // And held at mid-height either side, against tipping over.
        for t in [-1.0f64, 1.0] {
            let side = DVec3::Z * (t * f64::from(half.z));
            let at = Pose { pos: centre, rot }.apply(side);
            d.links.push(Link {
                a: End::Piece(i, side),
                b: End::Ground(at - DVec3::Y * f64::from(half.y) + rot * DVec3::Z * (t * 0.4)),
                strength: footing,
                rod: None,
            });
        }
        // Mortared to the panel before it: beams from well inside each, long enough that a
        // crack needs millimetres of flow, not hundredths of one.
        if i > 0 {
            for y in [-1.0f64, 1.0] {
                for t in [-1.0f64, 1.0] {
                    let on =
                        |x: f64| DVec3::new(x, y * f64::from(half.y) * 0.9, t * f64::from(half.z));
                    d.links.push(Link {
                        a: End::Piece(i, on(-0.6 * f64::from(half.x))),
                        b: End::Piece(i - 1, on(0.6 * f64::from(half.x))),
                        strength: mortar,
                        rod: None,
                    });
                }
            }
        }
    }
    d
}

/// Where a pole's wires hang from, in the world: the two ends of its cross arm and the
/// telephone line lower down.
pub fn wire_points(at: Vec3, height: f32, arm: Vec2) -> [Vec3; 3] {
    let arm = Vec3::new(arm.x, 0.0, arm.y).normalize_or(Vec3::X);
    let top = at + Vec3::Y * (height - 0.55);
    [
        top + arm * 1.05,
        top - arm * 1.05,
        at + Vec3::Y * (height - 2.6),
    ]
}

fn pole(at: Vec3, height: f32, arm: Vec2, roll: f32) -> Design {
    let f = frame(at, arm);
    let mut d = Design::new(f);
    let h = height;
    let mut m = Mesh::default();
    mesh::prism(&mut m, Vec3::ZERO, (0.0, h), (0.15, 0.11), 8, POLE);
    // Cross arm with its insulators, and a brace.
    let arm_y = h - 0.55;
    mesh::cuboid(
        &mut m,
        Vec3::new(0.0, arm_y, 0.0),
        Vec3::new(1.2, 0.05, 0.05),
        Mat3::IDENTITY,
        TIMBER,
    );
    for x in [-1.05f32, 1.05] {
        mesh::prism(
            &mut m,
            Vec3::new(x, arm_y + 0.05, 0.0),
            (0.0, 0.16),
            (0.04, 0.03),
            6,
            srgb(90, 120, 110),
        );
    }
    mesh::rod(
        &mut m,
        Vec3::new(-0.6, arm_y - 0.03, 0.0),
        Vec3::new(0.0, arm_y - 0.6, 0.0),
        0.02,
        TIMBER,
    );
    mesh::cuboid(
        &mut m,
        Vec3::new(0.0, h - 2.6, 0.12),
        Vec3::new(0.05, 0.05, 0.06),
        Mat3::IDENTITY,
        srgb(70, 70, 66),
    );
    if roll < 0.3 {
        // A transformer can on its bracket.
        mesh::prism(
            &mut m,
            Vec3::new(0.0, h - 2.0, -0.38),
            (0.0, 1.0),
            (0.26, 0.26),
            10,
            srgb(120, 124, 120),
        );
    }
    d.pieces.push(post(
        DVec3::ZERO,
        f64::from(h),
        0.15,
        380.0,
        DQuat::IDENTITY,
        m,
    ));
    footing(
        &mut d,
        0,
        DVec3::ZERO,
        f64::from(h),
        1.5,
        1.0,
        Strength {
            yield_force: 12_000.0,
            break_strain: 0.1,
        },
    );
    d
}

/// The wires between two poles, given their props: each sagging a little under its weight,
/// a chain of mass points with beams between, hung from both poles.
pub fn span(a: &Prop, b: &Prop) -> Design {
    let (
        Prop::Pole {
            at: pa,
            height: ha,
            arm: aa,
        },
        Prop::Pole {
            at: pb,
            height: hb,
            arm: ab,
        },
    ) = (a, b)
    else {
        return Design::none();
    };
    let (wa, mut wb) = (wire_points(*pa, *ha, *aa), wire_points(*pb, *hb, *ab));
    // Arms facing opposite ways would cross the wires: pair each end with its nearer one.
    if let (Some(a0), Some(b0), Some(b1)) = (wa.first(), wb.first(), wb.get(1))
        && a0.distance(*b1) < a0.distance(*b0)
    {
        wb.swap(0, 1);
    }
    let f = frame(*pa, Vec2::new(pb.x - pa.x, pb.z - pa.z));
    let mut d = Design::new(f);
    let segments = 6;
    for (k, (p, q)) in wa.iter().zip(&wb).enumerate() {
        let (p, q) = (local(&f, *p), local(&f, *q));
        let length = p.distance(q);
        let sag = 0.025 * length;
        let strength = Strength {
            yield_force: if k == 2 { 3_000.0 } else { 6_000.0 },
            break_strain: 0.2,
        };
        let style = (if k == 2 { 0.012 } else { 0.009 }, srgb(40, 40, 40));
        let mut prev = End::Tied(0, p);
        for s in 1..segments {
            let t = s as f64 / segments as f64;
            let at = p.lerp(q, t) - DVec3::Y * (4.0 * sag * t * (1.0 - t));
            let n = d.nodes.len();
            d.nodes.push(Node {
                at,
                mass: 0.08 * length / segments as f64,
                radius: 0.02,
            });
            d.links.push(Link {
                a: prev,
                b: End::Node(n),
                strength,
                rod: Some(style),
            });
            prev = End::Node(n);
        }
        d.links.push(Link {
            a: prev,
            b: End::Tied(1, q),
            strength,
            rod: Some(style),
        });
    }
    d
}

fn sign(at: Vec3, facing: Vec2, kind: Sign) -> Design {
    let f = frame(at, facing.perp());
    let mut d = Design::new(f);
    // The frame's x is `facing.perp()`, so its -z is `facing`: the face looks along -z, and
    // reads along -x for someone facing it.
    let normal = Vec3::new(0.0, 0.0, -1.0);
    let (h, mut m) = (2.5f32, Mesh::default());
    mesh::prism(&mut m, Vec3::ZERO, (0.0, h), (0.03, 0.03), 6, STEEL);
    let face = Vec3::new(0.0, h - 0.4, -0.04);
    match kind {
        Sign::Stop => {
            mesh::plate(
                &mut m,
                face + Vec3::Z * 0.005,
                normal,
                0.4,
                8,
                srgb(235, 235, 230),
            );
            mesh::plate(&mut m, face, normal, 0.37, 8, srgb(176, 24, 24));
            mesh::letters(
                &mut m,
                "STOP",
                face,
                Vec3::NEG_X,
                normal,
                0.16,
                srgb(240, 240, 236),
            );
        }
        Sign::Street => {
            let top = Vec3::new(0.0, h - 0.1, 0.0);
            mesh::cuboid(
                &mut m,
                top,
                Vec3::new(0.45, 0.08, 0.01),
                Mat3::IDENTITY,
                srgb(30, 110, 60),
            );
            mesh::cuboid(
                &mut m,
                top + Vec3::Y * 0.17,
                Vec3::new(0.01, 0.08, 0.45),
                Mat3::IDENTITY,
                srgb(30, 110, 60),
            );
        }
        Sign::Speed => {
            mesh::cuboid(
                &mut m,
                face,
                Vec3::new(0.3, 0.38, 0.01),
                Mat3::IDENTITY,
                srgb(236, 236, 232),
            );
            mesh::letters(
                &mut m,
                "SPEED",
                face + Vec3::new(0.0, 0.2, -0.01),
                Vec3::NEG_X,
                normal,
                0.08,
                srgb(20, 20, 20),
            );
            mesh::letters(
                &mut m,
                "25",
                face + Vec3::new(0.0, -0.08, -0.01),
                Vec3::NEG_X,
                normal,
                0.26,
                srgb(20, 20, 20),
            );
        }
    }
    d.pieces.push(post(
        DVec3::ZERO,
        f64::from(h),
        0.03,
        7.0,
        DQuat::IDENTITY,
        m,
    ));
    footing(
        &mut d,
        0,
        DVec3::ZERO,
        f64::from(h),
        0.4,
        0.35,
        Strength {
            yield_force: 800.0,
            break_strain: 0.35,
        },
    );
    d
}

fn mailbox(at: Vec3, facing: Vec2) -> Design {
    let f = frame(at, facing.perp());
    let mut d = Design::new(f);
    let h = 1.15f32;
    let mut m = Mesh::default();
    mesh::cuboid(
        &mut m,
        Vec3::Y * (h * 0.5 - 0.1),
        Vec3::new(0.045, h * 0.5 - 0.1, 0.045),
        Mat3::IDENTITY,
        TIMBER,
    );
    let body = Vec3::new(0.0, h - 0.1, -0.05);
    mesh::cuboid(
        &mut m,
        body,
        Vec3::new(0.1, 0.1, 0.25),
        Mat3::IDENTITY,
        srgb(52, 54, 58),
    );
    mesh::cuboid(
        &mut m,
        body + Vec3::new(0.11, 0.08, 0.1),
        Vec3::new(0.01, 0.07, 0.02),
        Mat3::IDENTITY,
        srgb(200, 30, 26),
    );
    d.pieces.push(post(
        DVec3::ZERO,
        f64::from(h),
        0.06,
        12.0,
        DQuat::IDENTITY,
        m,
    ));
    footing(
        &mut d,
        0,
        DVec3::ZERO,
        f64::from(h),
        0.4,
        0.35,
        Strength {
            yield_force: 1_500.0,
            break_strain: 0.04,
        },
    );
    d
}

fn cylinder_shape(r: f64, h: f64, sides: u32) -> Shape {
    let points: Vec<DVec3> = (0..sides)
        .flat_map(|k| {
            let a = k as f64 / sides as f64 * std::f64::consts::TAU;
            let p = DVec3::new(a.cos() * r, 0.0, a.sin() * r);
            [p - DVec3::Y * (h * 0.5), p + DVec3::Y * (h * 0.5)]
        })
        .collect();
    Shape::hull(&points).unwrap_or(Shape::Sphere { radius: r })
}

fn barrel(at: Vec3, roll: f32) -> Design {
    let f = frame(at, Vec2::X);
    let (r, h) = (0.29f32, 0.88f32);
    let colour = match (roll * 4.0) as u32 {
        0 => srgb(30, 70, 140),
        1 => srgb(120, 60, 34),
        2 => srgb(200, 160, 30),
        _ => srgb(70, 90, 60),
    };
    let mut m = Mesh::default();
    mesh::prism(&mut m, Vec3::Y * -h * 0.5, (0.0, h), (r, r), 12, colour);
    for y in [-0.15f32, 0.15] {
        mesh::prism(
            &mut m,
            Vec3::Y * (y - 0.015),
            (0.0, 0.03),
            (r + 0.01, r + 0.01),
            12,
            colour,
        );
    }
    Design {
        pieces: vec![Piece {
            pose: Pose {
                pos: DVec3::Y * f64::from(h * 0.5 + 0.005),
                rot: DQuat::IDENTITY,
            },
            mass: 22.0,
            shape: cylinder_shape(f64::from(r), f64::from(h), 12),
            mesh: m,
            fine: false,
        }],
        ..Design::new(f)
    }
}

fn barrier(at: Vec3, facing: Vec2, index: usize) -> Design {
    let f = frame(at, facing.perp());
    let (l, w0, w1, h) = (0.95f32, 0.28f32, 0.12f32, 0.8f32);
    let colour = if index.is_multiple_of(2) {
        srgb(230, 100, 20)
    } else {
        srgb(232, 232, 226)
    };
    let corners: Vec<DVec3> = [-1.0f32, 1.0]
        .into_iter()
        .flat_map(|x| {
            [(-h * 0.5, w0), (h * 0.5, w1)]
                .into_iter()
                .flat_map(move |(y, w)| {
                    [-1.0f32, 1.0]
                        .map(|z| DVec3::new(f64::from(x * l), f64::from(y), f64::from(z * w)))
                })
        })
        .collect();
    let mut m = Mesh::default();
    let p = |x: f32, y: f32, z: f32| Vec3::new(x * l, y, z);
    let (b, t) = (-h * 0.5, h * 0.5);
    // Two sloping sides, two ends and a top.
    for s in [-1.0f32, 1.0] {
        let [c0, c1, c2, c3] = [
            p(-1.0, b, s * w0),
            p(1.0, b, s * w0),
            p(1.0, t, s * w1),
            p(-1.0, t, s * w1),
        ];
        if s > 0.0 {
            mesh::face(&mut m, [c1, c0, c3, c2], colour);
        } else {
            mesh::face(&mut m, [c0, c1, c2, c3], colour);
        }
        let [e0, e1, e2, e3] = [p(s, b, -w0), p(s, b, w0), p(s, t, w1), p(s, t, -w1)];
        if s > 0.0 {
            mesh::face(&mut m, [e0, e1, e2, e3], colour);
        } else {
            mesh::face(&mut m, [e1, e0, e3, e2], colour);
        }
    }
    mesh::face(
        &mut m,
        [
            p(-1.0, t, w1),
            p(1.0, t, w1),
            p(1.0, t, -w1),
            p(-1.0, t, -w1),
        ],
        colour,
    );
    Design {
        pieces: vec![Piece {
            pose: Pose {
                pos: DVec3::Y * f64::from(h * 0.5 + 0.005),
                rot: DQuat::IDENTITY,
            },
            mass: 130.0,
            shape: Shape::hull(&corners).unwrap_or(Shape::Sphere { radius: 0.3 }),
            mesh: m,
            fine: false,
        }],
        ..Design::new(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xpbd::Settings;

    fn sim() -> Sim {
        Sim::new(Settings {
            substeps: crate::sets::borrego::sim::SUBSTEPS,
            ..Settings::default()
        })
    }

    /// Every kind of prop builds, and left alone on flat ground for two seconds it stands where
    /// it was built: nothing in it yields, snaps or sags away.
    #[test]
    fn every_prop_stands_still_when_left_alone() {
        let at = |x: f32| Vec3::new(x, 0.0, 0.0);
        let poles = [
            Prop::Pole {
                at: at(0.0),
                height: 10.0,
                arm: Vec2::Y,
            },
            Prop::Pole {
                at: at(45.0),
                height: 10.0,
                arm: Vec2::Y,
            },
        ];
        let props = [
            Prop::Fence {
                kind: Fence::Chain,
                posts: (0..5)
                    .map(|k| Vec3::new(k as f32 * 2.5, 0.0, 5.0))
                    .collect(),
                tied: false,
            },
            Prop::Fence {
                kind: Fence::Wood,
                posts: (0..5)
                    .map(|k| Vec3::new(k as f32 * 2.5, 0.0, 10.0))
                    .collect(),
                tied: false,
            },
            Prop::Fence {
                kind: Fence::Wire,
                posts: (0..5)
                    .map(|k| Vec3::new(k as f32 * 2.5, 0.0, 15.0))
                    .collect(),
                tied: false,
            },
            Prop::Wall {
                joints: (0..4)
                    .map(|k| Vec3::new(k as f32 * 1.2, 0.0, 20.0))
                    .collect(),
                height: 0.9,
            },
            Prop::Sign {
                at: Vec3::new(0.0, 0.0, 25.0),
                facing: Vec2::Y,
                kind: Sign::Stop,
            },
            Prop::Mailbox {
                at: Vec3::new(3.0, 0.0, 25.0),
                facing: Vec2::Y,
            },
            Prop::Barrel {
                at: Vec3::new(6.0, 0.0, 25.0),
            },
            Prop::Barrier {
                at: Vec3::new(9.0, 0.0, 25.0),
                facing: Vec2::X,
            },
        ];
        let mut s = sim();
        let mut built = Vec::new();
        let mut pole_bodies = Vec::new();
        for (i, p) in poles.iter().enumerate() {
            let b = design(p, i)
                .build(&mut s, 1 + i as u32, [Hold::Still, Hold::Still])
                .unwrap();
            pole_bodies.push(Hold::On(b.holder.unwrap()));
            built.push(b);
        }
        built.push(
            span(&poles[0], &poles[1])
                .build(&mut s, 3, [pole_bodies[0], pole_bodies[1]])
                .unwrap(),
        );
        for (i, p) in props.iter().enumerate() {
            built.push(
                design(p, i)
                    .build(&mut s, 10 + i as u32, [Hold::Still, Hold::Still])
                    .unwrap(),
            );
        }
        let ground = xpbd::Plane::tilted(DVec3::ZERO, 0.0, grip());
        for _ in 0..600 {
            s.step(DT, Some(&ground)).unwrap();
        }
        assert!(s.events().broken_beams.is_empty());
        for b in &built {
            for (id, rest) in b.bodies.iter().zip(&b.rest) {
                let now = s.body(*id).unwrap().position;
                assert!(
                    now.distance(*rest) < 0.05,
                    "{id:?} moved from {rest} to {now}"
                );
            }
            for id in &b.beams {
                assert!(s.beam(*id).unwrap().plastic_strain().abs() < 1e-3);
            }
        }
    }

    /// A heavy block thrown at 12 m/s through a wooden fence breaks it: rails snap or posts go
    /// over, and the fence no longer stands as built.
    #[test]
    fn a_fence_hit_hard_gives_way() {
        let mut s = sim();
        let fence = Prop::Fence {
            kind: Fence::Wood,
            posts: (0..5)
                .map(|k| Vec3::new(k as f32 * 2.5, 0.0, 0.0))
                .collect(),
            tied: false,
        };
        let built = design(&fence, 0)
            .build(&mut s, 1, [Hold::Still, Hold::Still])
            .unwrap();
        let shape = Shape::cuboid(DVec3::new(0.8, 0.4, 0.8)).unwrap();
        let block = Body::solid(
            DVec3::new(3.75, 0.6, -4.0),
            DQuat::IDENTITY,
            Collider::new(shape, grip()),
            400.0,
        )
        .unwrap()
        .with_velocity(DVec3::new(0.0, 0.0, 12.0));
        s.add_body(block).unwrap();
        let ground = xpbd::Plane::tilted(DVec3::ZERO, 0.0, grip());
        let mut broke = 0;
        for _ in 0..300 {
            s.step(DT, Some(&ground)).unwrap();
            broke += s.events().broken_beams.len();
        }
        let moved = built
            .bodies
            .iter()
            .zip(&built.rest)
            .filter(|(id, rest)| {
                s.body(**id)
                    .is_some_and(|b| b.position.distance(**rest) > 0.3)
            })
            .count();
        assert!(
            broke > 0 && moved > 0,
            "{broke} beams broke, {moved} bodies moved"
        );
    }

    /// A wheel 0.6 m from a post, or in the middle of a bay, hits every kind of fence: it loses
    /// speed or moves the fence, wherever along the bay it comes.
    #[test]
    fn a_wheel_meets_every_kind_of_fence_anywhere_along_a_bay() {
        for kind in [Fence::Chain, Fence::Wood, Fence::Wire] {
            for x in [2.5 + 0.6, 2.5 + 1.25, 5.0 - 0.6] {
                let mut s = sim();
                let fence = Prop::Fence {
                    kind,
                    posts: (0..4)
                        .map(|k| Vec3::new(k as f32 * 2.5, 0.0, 0.0))
                        .collect(),
                    tied: false,
                };
                design(&fence, 0)
                    .build(&mut s, 1, [Hold::Still, Hold::Still])
                    .unwrap();
                let wheel = Body::solid(
                    DVec3::new(x, 0.33, -1.0),
                    DQuat::IDENTITY,
                    Collider::new(Shape::Sphere { radius: 0.3 }, grip()),
                    880.0,
                )
                .unwrap()
                .with_velocity(DVec3::new(0.0, 0.0, 6.0));
                let wheel = s.add_body(wheel).unwrap();
                let mut touched = false;
                for _ in 0..150 {
                    s.step(DT, None).unwrap();
                    touched |= s.contacts().iter().any(|c| c.a == wheel || c.b == wheel);
                }
                assert!(
                    touched,
                    "{kind:?}: a wheel at x = {x} went through the fence"
                );
            }
        }
    }

    /// A low block wall laid on a slope, left alone, stands: no crack, nothing flows.
    #[test]
    fn a_wall_on_a_slope_wakes_whole() {
        let slope = 0.06f64;
        let at = |k: i32| {
            let x = f64::from(k) * 1.2;
            Vec3::new(x as f32, -(x * slope.tan()) as f32, 0.0)
        };
        let wall = Prop::Wall {
            joints: (0..8).map(at).collect(),
            height: 0.9,
        };
        let mut s = sim();
        let b = design(&wall, 0)
            .build(&mut s, 1, [Hold::Still, Hold::Still])
            .unwrap();
        let ground = xpbd::Plane::tilted(DVec3::ZERO, slope, grip());
        for _ in 0..300 {
            s.step(DT, Some(&ground)).unwrap();
            assert!(s.events().broken_beams.is_empty(), "the wall cracked");
        }
        for id in &b.beams {
            assert!(s.beam(*id).unwrap().plastic_strain().abs() < 1e-3);
        }
    }

    /// Wires tied to a pole that has moved start from where the pole's arm is now, and rehung
    /// from a pole they were not on, follow it there.
    #[test]
    fn wires_hang_from_where_the_pole_is_now() {
        let pole = |x: f32| Prop::Pole {
            at: Vec3::new(x, 0.0, 0.0),
            height: 10.0,
            arm: Vec2::Y,
        };
        let (a, b) = (pole(0.0), pole(45.0));
        let mut s = sim();
        let held = design(&a, 0)
            .build(&mut s, 1, [Hold::Still, Hold::Still])
            .unwrap();
        let moved = DVec3::new(0.0, 0.0, 2.0);
        s.body_mut(held.bodies[0]).unwrap().position += moved;
        let holder = held.holder.unwrap();
        let span_design = span(&a, &b);
        let mut wires = span_design
            .build(&mut s, 2, [Hold::On(holder), Hold::Still])
            .unwrap();
        let end_on_pole = |s: &Sim, id: BeamId| {
            let beam = s.beam(id).unwrap();
            let (ba, _) = beam.bodies();
            s.body(ba).unwrap().world_point(beam.anchors().0)
        };
        for tie in &wires.ties[0] {
            let rest = tie.rest + moved;
            assert!(end_on_pole(&s, tie.beam.unwrap()).distance(rest) < 1e-6);
        }
        // The far end goes from a still point to a pole that has since been moved.
        let other = design(&b, 1)
            .build(&mut s, 3, [Hold::Still, Hold::Still])
            .unwrap();
        s.body_mut(other.bodies[0]).unwrap().position += moved;
        let mut parts = Vec::new();
        rehang(
            &mut s,
            &mut parts,
            &mut wires.ties[1],
            wires.anchor,
            Hold::On(other.holder.unwrap()),
            0.0,
        )
        .unwrap();
        for tie in &wires.ties[1] {
            let beam = s.beam(tie.beam.unwrap()).unwrap();
            let (_, bb) = beam.bodies();
            let point = s.body(bb).unwrap().world_point(beam.anchors().1);
            assert!(point.distance(tie.rest + moved) < 1e-6);
        }
    }
}
