//! What to draw, handed to the game as plain data (the game section of docs/architecture.md):
//! each part a triangle mesh carried rigidly by one body, a mesh skinned to frame nodes (so dents
//! show), rods along beams (gone when they snap), or a mesh blended between the bones of a
//! ragdoll (so joints bend smoothly). Built in code with the vehicle.
//!
//! A colour's alpha says what the surface is made of (`Finish`), so painted, metal, rubber and
//! cloth parts catch the sun differently; the game's body shader reads it.
//!
//! The meshes are built here too, beside the physics but apart from it: `forms` puts a look
//! together from `mesh::build`'s shapes, `person` dresses a body, `bike` and `buggy` are those
//! vehicles' looks.

pub(crate) mod bike;
pub(crate) mod buggy;
pub mod forms;
pub mod person;

use crate::body::Frame;
use crate::chain::Chain;
use glam::{Quat, Vec3};
use xpbd::{BeamId, BodyId, DQuat, DVec3};

/// A vertex of a look: where it is, the way it faces, and its sRGB colour (alpha: the
/// `Finish` code).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Painted {
    pub p: Vec3,
    pub n: Vec3,
    pub colour: [u8; 4],
}

impl ::mesh::Vertex for Painted {
    fn corner(&self) -> ::mesh::Corner {
        ::mesh::Corner {
            p: self.p,
            n: self.n,
        }
    }

    fn at(self, c: ::mesh::Corner) -> Painted {
        Painted {
            p: c.p,
            n: c.n,
            ..self
        }
    }
}

/// A triangle mesh with sRGB colours, counter-clockwise seen from outside.
pub type Mesh = ::mesh::Mesh<Painted>;

/// Which two bones move a blended vertex, and the first one's share (the second has the rest).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weight {
    pub bones: [u8; 2],
    pub share: f32,
}

impl Weight {
    /// Wholly on one bone.
    pub fn one(bone: u8) -> Weight {
        Weight {
            bones: [bone, bone],
            share: 1.0,
        }
    }
}

/// One drawn part.
#[derive(Debug, Clone, PartialEq)]
pub enum Look {
    /// A mesh in `body`'s own frame as it stood at spawn.
    Rigid { body: BodyId, mesh: Mesh },
    /// A mesh in world coordinates at spawn, skinned to these nodes.
    Skinned { nodes: Vec<BodyId>, mesh: Mesh },
    /// A rod of `radius` (m) along each beam while it holds.
    Rods {
        beams: Vec<BeamId>,
        radius: f32,
        colour: [u8; 4],
    },
    /// A mesh between two bodies' real mount points, placed each frame from where they have got
    /// to: a shock's body rides one end, its rod the other, its spring stretches between.
    Strut(Strut),
    /// The bike's chain, rebuilt each frame round its two sprockets at the wheel's turn.
    Chain(Chain),
    /// A mesh in its own rest space, each vertex moved by a blend of two bones' moves (dual
    /// quaternion skinning, so a bent joint keeps its volume). A bone is a body and where the
    /// rest space sits in that body's frame: a vertex drawn wholly on bone `i` is at
    /// `pose(body_i) * place_i * p`.
    Blended {
        bones: Vec<(BodyId, Frame)>,
        mesh: Mesh,
        weights: Vec<Weight>,
    },
}

impl Look {
    /// Whether anything it draws is still in `sim`.
    pub fn drawn(&self, sim: &xpbd::Sim) -> bool {
        match self {
            Look::Rigid { body, .. } => sim.body(*body).is_some(),
            Look::Skinned { nodes, .. } => nodes.iter().any(|n| sim.body(*n).is_some()),
            Look::Rods { beams, .. } => beams.iter().any(|b| sim.beam(*b).is_some()),
            Look::Strut(s) => s.ends.iter().any(|e| sim.body(e.body).is_some()),
            Look::Chain(c) => sim.body(c.hub).is_some(),
            Look::Blended { bones, .. } => bones.iter().any(|(b, _)| sim.body(*b).is_some()),
        }
    }
}

/// One end of a strut: the body it rides, the end's point in the mesh's space, and where the
/// body stood at spawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct End {
    pub body: BodyId,
    pub rest: DVec3,
    pub spawn: Frame,
}

/// How far a strut may stretch, as a share of its length at spawn, before it has come apart.
pub const STRUT_TEARS: f64 = 1.4;

/// A part between two bodies. `shares` says, per vertex, how much it rides the first end
/// (1) or the second (0); between the two, it stretches, as a spring does. The first end's
/// body must be a rigid part: its turning says how the strut twists about its own axis.
#[derive(Debug, Clone, PartialEq)]
pub struct Strut {
    pub ends: [End; 2],
    pub mesh: Mesh,
    pub shares: Vec<f32>,
}

impl Strut {
    /// Whether the ends, with their bodies at `a` and `b`, have pulled it apart.
    pub fn torn(&self, a: &Frame, b: &Frame) -> bool {
        let [ea, eb] = self.ends;
        let (pa, pb) = (
            a.after(&ea.spawn.inverse()).apply(ea.rest),
            b.after(&eb.spawn.inverse()).apply(eb.rest),
        );
        pa.distance(pb) > STRUT_TEARS * ea.rest.distance(eb.rest)
    }

    /// Where each end carries its vertices, with the bodies at `a` and `b`: along the line
    /// between the two mount points while `whole`, otherwise each piece on its own body.
    pub fn moves(&self, a: &Frame, b: &Frame, whole: bool) -> [Dual; 2] {
        let [ea, eb] = self.ends;
        let (ra, rb) = (a.after(&ea.spawn.inverse()), b.after(&eb.spawn.inverse()));
        if !whole {
            return [Dual::new(&ra), Dual::new(&rb)];
        }
        let (pa, pb) = (ra.apply(ea.rest), rb.apply(eb.rest));
        // The first end's turning, then the shortest swing that lines the axis up.
        let was = (ra.turn * (eb.rest - ea.rest)).normalize_or(DVec3::Y);
        let swing = DQuat::from_rotation_arc(was, (pb - pa).normalize_or(was));
        let turn = (swing * ra.turn).normalize();
        let end = |rest: DVec3, now: DVec3| {
            Dual::new(&Frame {
                at: now - turn * rest,
                turn,
            })
        };
        [end(ea.rest, pa), end(eb.rest, pb)]
    }

    /// The weights that say which end moves each vertex (bone 0 the first end, 1 the second).
    pub fn weights(&self) -> Vec<Weight> {
        self.shares
            .iter()
            .map(|&share| Weight {
                bones: [0, 1],
                share,
            })
            .collect()
    }
}

/// Marks a vertex that casts its shadow but is not drawn in the scene (a colour's alpha): a
/// walker's own head, seen through its eyes.
pub const SHADOW_ONLY: u8 = 254;

/// What a surface is made of: how rough it is and whether it is metal. The code goes in a
/// colour's alpha, and `Surface::ALL`'s table goes into the game's body shader. Alpha 255 is
/// plain matte, what everything not from here draws with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Surface {
    /// Moulded plastic, glossy.
    Plastic = 0,
    /// Paint under clear coat.
    Gloss = 1,
    /// Satin plastic, vinyl.
    Satin = 2,
    Rubber = 3,
    /// Woven cloth and leather.
    Cloth = 4,
    /// Bare or anodised metal.
    Metal = 5,
    /// Hard chrome, polished steel.
    Polished = 6,
    /// Cast, oily or dull metal.
    Cast = 7,
    /// Glass and lenses.
    Glass = 8,
    /// A lamp, glowing.
    Lamp = 9,
    /// Powder coat.
    Coat = 10,
    /// Painted stucco: a sand-float plaster wall.
    Stucco = 11,
    /// Concrete block and mud brick, laid in courses.
    Masonry = 12,
    /// Painted corrugated sheet metal.
    Sheet = 13,
    /// Weathered timber boards.
    Timber = 14,
    /// Clay roof tiles.
    Tile = 15,
    /// A flat roof's tar and gravel, and cast concrete.
    Tar = 16,
}

/// The fine relief the shader draws on a surface, too small to model: how it catches the light
/// close up, faded out where a pixel covers more than it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Grain {
    /// Smooth.
    None = 0,
    /// Trowelled plaster: soft lumps and patchy colour.
    Plaster = 1,
    /// Corrugations running up the face.
    Ribs = 2,
    /// Courses of blocks with mortar joints.
    Courses = 3,
    /// Lapped boards along the face, with the wood's grain.
    Boards = 4,
    /// Rows of half-round tiles down a roof's slope.
    Tiles = 5,
    /// Loose gravel and grit: speckled colour.
    Gravel = 6,
}

impl Grain {
    /// Every grain, in code order.
    pub const ALL: [Grain; 7] = [
        Grain::None,
        Grain::Plaster,
        Grain::Ribs,
        Grain::Courses,
        Grain::Boards,
        Grain::Tiles,
        Grain::Gravel,
    ];
}

impl Surface {
    /// Every surface, in code order.
    pub const ALL: [Surface; 17] = [
        Surface::Plastic,
        Surface::Gloss,
        Surface::Satin,
        Surface::Rubber,
        Surface::Cloth,
        Surface::Metal,
        Surface::Polished,
        Surface::Cast,
        Surface::Glass,
        Surface::Lamp,
        Surface::Coat,
        Surface::Stucco,
        Surface::Masonry,
        Surface::Sheet,
        Surface::Timber,
        Surface::Tile,
        Surface::Tar,
    ];

    /// Roughness and metalness, both 0 to 1.
    pub fn roughness_metalness(self) -> (f32, f32) {
        match self {
            Surface::Plastic => (0.32, 0.0),
            Surface::Gloss => (0.16, 0.0),
            Surface::Satin => (0.5, 0.0),
            Surface::Rubber => (0.88, 0.0),
            Surface::Cloth => (0.95, 0.0),
            Surface::Metal => (0.32, 1.0),
            Surface::Polished => (0.08, 1.0),
            Surface::Cast => (0.5, 0.75),
            Surface::Glass => (0.05, 0.0),
            Surface::Lamp => (0.2, 0.0),
            Surface::Coat => (0.38, 0.1),
            Surface::Stucco => (0.92, 0.0),
            Surface::Masonry => (0.9, 0.0),
            Surface::Sheet => (0.45, 0.2),
            Surface::Timber => (0.85, 0.0),
            Surface::Tile => (0.6, 0.0),
            Surface::Tar => (0.95, 0.0),
        }
    }

    /// The fine relief drawn on it.
    pub fn grain(self) -> Grain {
        match self {
            Surface::Stucco => Grain::Plaster,
            Surface::Masonry => Grain::Courses,
            Surface::Sheet => Grain::Ribs,
            Surface::Timber => Grain::Boards,
            Surface::Tile => Grain::Tiles,
            Surface::Tar => Grain::Gravel,
            _ => Grain::None,
        }
    }
}

/// The finishes things are made in: a colour and a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Finish {
    /// Glossy red: the bike's tank and shrouds, the buggy's panels.
    Paint,
    /// Glossy white plastic.
    White,
    /// Satin black plastic, and black decals.
    Black,
    /// The bike frame's powder coat.
    FrameCoat,
    /// Bare cast and machined aluminium.
    Aluminium,
    /// Dark anodised aluminium: fork tubes, rims, hubs.
    Anodised,
    /// Hard chrome: fork inner tubes, shock shafts.
    Chrome,
    /// Plain steel: spokes, discs, exhaust.
    Steel,
    /// The engine's dark die-cast cases.
    Cases,
    /// Tyres, grips, hoses.
    Rubber,
    /// The seat's cover.
    Seat,
    /// The chain's oily steel.
    Chain,
    /// Springs, painted.
    Spring,
    /// Headlights, lit.
    Lamp,
    /// Tail lights.
    Tail,
    /// The buggy's cage and arms: powder-coated chromoly.
    Cage,
    /// Harness webbing.
    Webbing,
    /// Heat-blued exhaust steel.
    Header,
    /// The rider's kit: jersey, its trim, pants, boots, gloves, helmet shell, goggle lens and
    /// strap, the chest protector.
    Jersey,
    Trim,
    Pants,
    Boot,
    Buckle,
    Glove,
    Helmet,
    Lens,
    Strap,
    Armour,
}

impl Finish {
    /// Each finish's surface and sRGB colour.
    fn row(self) -> (Surface, [u8; 3]) {
        match self {
            Finish::Paint => (Surface::Gloss, [184, 18, 14]),
            Finish::White => (Surface::Plastic, [226, 226, 222]),
            Finish::Black => (Surface::Satin, [26, 26, 28]),
            Finish::FrameCoat => (Surface::Coat, [150, 20, 16]),
            Finish::Aluminium => (Surface::Metal, [190, 192, 196]),
            Finish::Anodised => (Surface::Metal, [64, 66, 74]),
            Finish::Chrome => (Surface::Polished, [215, 217, 220]),
            Finish::Steel => (Surface::Metal, [170, 172, 176]),
            Finish::Cases => (Surface::Cast, [92, 92, 96]),
            Finish::Rubber => (Surface::Rubber, [30, 30, 30]),
            Finish::Seat => (Surface::Satin, [32, 32, 34]),
            Finish::Chain => (Surface::Cast, [110, 104, 98]),
            Finish::Spring => (Surface::Coat, [214, 170, 30]),
            Finish::Lamp => (Surface::Lamp, [255, 250, 225]),
            Finish::Tail => (Surface::Lamp, [210, 20, 16]),
            Finish::Cage => (Surface::Coat, [222, 150, 22]),
            Finish::Webbing => (Surface::Cloth, [170, 16, 14]),
            Finish::Header => (Surface::Cast, [150, 120, 100]),
            Finish::Jersey => (Surface::Cloth, [222, 222, 226]),
            Finish::Trim => (Surface::Cloth, [176, 22, 20]),
            Finish::Pants => (Surface::Cloth, [38, 40, 48]),
            Finish::Boot => (Surface::Satin, [214, 214, 210]),
            Finish::Buckle => (Surface::Metal, [175, 177, 182]),
            Finish::Glove => (Surface::Cloth, [40, 40, 44]),
            Finish::Helmet => (Surface::Gloss, [232, 232, 228]),
            Finish::Lens => (Surface::Glass, [70, 56, 30]),
            Finish::Strap => (Surface::Cloth, [220, 90, 20]),
            Finish::Armour => (Surface::Satin, [30, 30, 34]),
        }
    }

    pub fn surface(self) -> Surface {
        self.row().0
    }

    /// The sRGB colour, the surface code in alpha.
    pub fn colour(self) -> [u8; 4] {
        let (surface, [r, g, b]) = self.row();
        [r, g, b, surface as u8]
    }
}

/// The mesh with every vertex moved and turned: `p -> at + turn * p`.
pub fn place(mut mesh: Mesh, at: DVec3, turn: DQuat) -> Mesh {
    for v in &mut mesh.vertices {
        v.p = (at + turn * v.p.as_dvec3()).as_vec3();
        v.n = (turn * v.n.as_dvec3()).as_vec3();
    }
    mesh
}

/// A rigid move as a unit dual quaternion: real part the turn, dual part half the shift times
/// it. Blending these and normalising moves a point rigidly between two bones' moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dual {
    pub real: Quat,
    pub dual: Quat,
}

impl Dual {
    pub fn new(f: &Frame) -> Dual {
        let real = f.turn.normalize().as_quat();
        let t = f.at.as_vec3();
        let dual = Quat::from_xyzw(t.x, t.y, t.z, 0.0) * real * 0.5;
        Dual { real, dual }
    }

    /// `share` of `a` and the rest of `b`, the shorter way round.
    pub fn blend(a: &Dual, b: &Dual, share: f32) -> Dual {
        let sb = if a.real.dot(b.real) < 0.0 {
            share - 1.0
        } else {
            1.0 - share
        };
        let real = a.real * share + b.real * sb;
        let dual = a.dual * share + b.dual * sb;
        let len = real.length();
        if len < 1e-6 {
            return *a;
        }
        Dual {
            real: real / len,
            dual: dual / len,
        }
    }

    /// A point and a normal moved.
    pub fn apply(&self, p: Vec3, n: Vec3) -> (Vec3, Vec3) {
        let r = self.real;
        let t = self.dual * r.conjugate() * 2.0;
        (r * p + Vec3::new(t.x, t.y, t.z), r * n)
    }
}

/// Where each vertex of a blended mesh goes with its bones moved by `moves` (rest space to
/// world): positions and normals, in vertex order.
pub fn blend(mesh: &Mesh, weights: &[Weight], moves: &[Dual]) -> Vec<(Vec3, Vec3)> {
    let get = |i: u8| moves.get(usize::from(i));
    mesh.vertices
        .iter()
        .zip(weights)
        .map(|(v, w)| {
            let [a, b] = w.bones;
            match (get(a), get(b)) {
                (Some(da), Some(_)) if a == b => da.apply(v.p, v.n),
                (Some(da), Some(db)) => Dual::blend(da, db, w.share).apply(v.p, v.n),
                (Some(d), None) | (None, Some(d)) => d.apply(v.p, v.n),
                (None, None) => (v.p, v.n),
            }
        })
        .collect()
}
