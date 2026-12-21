//! People drawn from the authored models (`models`) at the transforms the
//! sim poses them by: each part's model at its part's transform, what the
//! person wears over its part, the held gun at its frame, the hands
//! over the gun. A thing loose (`Prop`: a gun on the floor, a piece shown
//! alone) at its own transform.

use glam::{Affine3A, Vec3};
use voxphys_matter::Pose;

use crate::{Models, PARTS, Part};

/// A person to draw: who it is (`key`, kept from frame to frame; `owner`,
/// its number for the sight pass), each part's transform in `Part::ALL`'s
/// order (`gunfight_sim::body::Rig`), its look (`Models::look`), how it
/// stands, what it holds (a model) and that model's frame.
#[derive(Debug, Clone)]
pub struct Figure {
    pub key: u64,
    pub owner: u32,
    pub parts: [Affine3A; PARTS],
    pub look: usize,
    pub held: Option<(usize, Affine3A)>,
    /// What shows on the held gun (a scope, a suppressor, a foregrip): each
    /// a model and its frame.
    pub attached: Vec<(usize, Affine3A)>,
    /// The worn models, each on its part, in the order they are laid.
    pub worn: Vec<(usize, Part)>,
}

/// A model drawn on its own, lying or shown alone.
#[derive(Debug, Clone)]
pub struct Prop {
    pub key: u64,
    pub model: usize,
    pub at: Affine3A,
    pub look: usize,
}

/// A model placed: which, where, its key, and whose paint (the figure's
/// place among the frame's, or a prop's after them).
pub struct Placed {
    pub model: usize,
    pub pose: Pose,
    pub key: u64,
    pub of: usize,
    /// The body part carrying this piece, including worn layers.
    pub part: Option<Part>,
}

/// How far over its place a hand on a gun is drawn (m): readable from above
/// rather than under the gun's top.
const HAND_LIFT_M: f32 = 0.09;

/// A transform as a pose (its scale left out).
pub fn pose(a: Affine3A) -> Pose {
    let (_, rot, at) = a.to_scale_rotation_translation();
    Pose { at, rot }
}

/// A thing's key: its person's (or prop's) and its piece's.
fn key(of: u64, piece: usize) -> u64 {
    1 << 61 | (of & ((1 << 52) - 1)) << 8 | (piece as u64 & 255)
}

/// The order a person's parts are laid in, a later over an earlier: legs,
/// body, head, arms; the gun then the hands over it.
const ORDER: [Part; 13] = [
    Part::FootL,
    Part::FootR,
    Part::ShinL,
    Part::ShinR,
    Part::ThighL,
    Part::ThighR,
    Part::Pelvis,
    Part::Torso,
    Part::Head,
    Part::UpperArmL,
    Part::UpperArmR,
    Part::ForearmL,
    Part::ForearmR,
];

/// Every model of `figures` and `props` placed, in the order laid.
pub fn placed(models: &Models, figures: &[Figure], props: &[Prop]) -> Vec<Placed> {
    assemble(models, figures, props, HAND_LIFT_M)
}

/// Model transforms before the overhead view's readability adjustments.
pub fn posed(models: &Models, figures: &[Figure]) -> Vec<Placed> {
    assemble(models, figures, &[], 0.)
}

pub(crate) fn assemble(models: &Models, figures: &[Figure], props: &[Prop], hand_lift: f32) -> Vec<Placed> {
    let mut out = Vec::new();
    for (of, f) in figures.iter().enumerate() {
        let at = |p: Part| {
            f.parts
                .get(p as usize)
                .copied()
                .unwrap_or(Affine3A::IDENTITY)
        };
        let mut put = |model: usize, a: Affine3A, piece: usize, part: Option<Part>| {
            out.push(Placed {
                model,
                pose: pose(a),
                key: key(f.key, piece),
                of,
                part,
            });
        };
        for part in ORDER {
            let Some(&m) = models.parts.get(part as usize) else {
                continue;
            };
            put(m, at(part), part as usize, Some(part));
            for (k, (w, on)) in f.worn.iter().enumerate() {
                if *on == part {
                    put(*w, at(part), PARTS + k, Some(part));
                }
            }
        }
        if let Some((gun, a)) = f.held {
            put(gun, a, 100, None);
        }
        for (k, (part, a)) in f.attached.iter().enumerate() {
            put(*part, *a, 110 + k, None);
        }
        // A gripping hand is lifted to show over the gun from above.
        let lift =
            Affine3A::from_translation(Vec3::Z * if f.held.is_some() { hand_lift } else { 0.0 });
        for part in [Part::HandL, Part::HandR] {
            if let Some(&m) = models.parts.get(part as usize) {
                put(m, lift * at(part), part as usize, Some(part));
            }
        }
    }
    for (n, p) in props.iter().enumerate() {
        out.push(Placed {
            model: p.model,
            part: None,
            pose: pose(p.at),
            key: key(p.key, 200),
            of: figures.len() + n,
        });
    }
    out
}
