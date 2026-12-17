//! The skier's body for a fall: the person every game shares (`vehicles::body`: pelvis, torso,
//! head, upper arms, forearms, thighs, shins, joined at spine, neck, shoulders, elbows, hips and
//! knees, each joint carrying a muscle) plus two skis with the boots on them and two poles,
//! joined at the ankles (the bindings, muscled too) and the grips. It is built where the skier
//! crashes, in the stance they had, and thrown at once: the muscles brace a little and go with
//! the fall.
//!
//! The body's own directions: x to its left, y up, z forward.

use glam::{DMat3, DQuat, DVec3};
use vehicles::body::{
    BONES as PERSON, Bone, Frame, HEAD_UP, HIP, Joints, Muscle, Person, SHOULDER, SHOULDER_DOWN,
    SPINE_UP, Skeleton, Strength, TRUNK, two_bone,
};
use xpbd::{BodyId, Collider, Error, Filter, JointId, JointKind, Material, Shape, Sim};

/// The person's eleven bones (in `vehicles::body::Bone` order), then the skis and the poles.
pub const BONES: usize = PERSON + 4;
pub const PELVIS: usize = Bone::Pelvis as usize;
pub const TORSO: usize = Bone::Torso as usize;
pub const HEAD: usize = Bone::Head as usize;
/// Left then right; add the side (0 or 1) times two for arms and legs.
pub const UPPER_ARM: usize = Bone::UpperArmL as usize;
pub const FOREARM: usize = Bone::ForearmL as usize;
pub const THIGH: usize = Bone::ThighL as usize;
pub const SHIN: usize = Bone::ShinL as usize;
pub const SKI: usize = PERSON;
pub const POLE: usize = PERSON + 2;

/// A ski with the boot on it, and a pole.
pub const SKI_MASS: f64 = 3.6;
pub const SKI_LENGTH: f64 = 2.3;
const POLE_MASS: f64 = 0.4;
pub const POLE_LENGTH: f64 = 1.3;
/// The ankle above the snow.
pub const ANKLE: f64 = 0.11;
/// The eyes, from the head's centre, in the head's frame.
pub const EYES: DVec3 = DVec3::new(0.0, 0.04, 0.09);

const WOOL: Material = Material {
    static_friction: 0.6,
    dynamic_friction: 0.5,
    restitution: 0.0,
};

const fn strength(stiffness: f64, most: f64, damping: f64) -> Strength {
    Strength {
        stiffness,
        most,
        damping,
    }
}

/// The legs carry the body and are its springs: with the knees bent as a skier's are, these
/// let the pelvis ride at about 4 Hz on them, damped.
const MUSCLES: Joints<Strength> = Joints {
    spine: strength(1800.0, 500.0, 80.0),
    neck: strength(140.0, 60.0, 7.0),
    shoulders: strength(120.0, 120.0, 5.0),
    elbows: strength(90.0, 100.0, 3.0),
    hips: strength(2000.0, 600.0, 70.0),
    knees: strength(250.0, 600.0, 24.0),
};
/// The ankle in its boot on the binding: the stiffest, since it turns the ski on edge.
const ANKLES: Strength = strength(1200.0, 380.0, 28.0);
/// What a thrown body's muscles keep: it braces a little and goes with the fall.
const THROWN: f64 = 0.3;
/// A thrown body's ankles keep more, so the skis follow the legs and do not whip about;
/// and its joints are damped past ringing, as flesh is.
const THROWN_ANKLES: f64 = 0.7;
const THROWN_DAMPING: f64 = 2.5;
/// What tears a pole out of a mitten in a fall: N, N·m.
const GRIP: (f64, f64) = (350.0, 45.0);
/// What tears a boot out of its binding once the body is thrown: N, N·m.
const RELEASE: (f64, f64) = (1800.0, 160.0);

/// How the body holds itself: the shape the muscles pull towards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stance {
    /// The pelvis leaned off the line straight up from the feet, radians, to the right positive.
    pub lean: f64,
    /// The pelvis above the ankles, m: 0.86 standing as a skier stands, less crouched.
    pub reach: f64,
    /// The pelvis ahead of the ankles, m.
    pub shift: f64,
    /// Each ski (left, right) rolled on edge, radians (right edge down positive), and turned
    /// about the up axis (to the left positive).
    pub edge: [f64; 2],
    pub yaw: [f64; 2],
    /// Each foot out from the middle, m.
    pub width: f64,
    /// The trunk pitched forward, radians.
    pub pitch: f64,
    /// 0 arms out for balance, 1 tucked with the poles under the arms.
    pub tuck: f64,
    /// How hard the legs push, as a multiple of how they carry the body: more to spring up.
    pub spring: f64,
}

impl Default for Stance {
    fn default() -> Stance {
        Stance {
            lean: 0.0,
            reach: 0.86,
            shift: 0.02,
            edge: [0.0; 2],
            yaw: [0.0; 2],
            width: 0.15,
            pitch: 0.3,
            tuck: 0.0,
            spring: 1.0,
        }
    }
}

/// The turn whose y axis lies along `y` and whose x axis is as near `x` as that allows.
fn frame(y: DVec3, x: DVec3) -> DQuat {
    let y = y.normalize_or(DVec3::Y);
    let x = (x - y * x.dot(y)).normalize_or(y.any_orthonormal_vector());
    DQuat::from_mat3(&DMat3::from_cols(x, y, x.cross(y))).normalize()
}

/// Where a stance puts everything, in the body's own directions from the point on the snow
/// between the feet: the person's joints, each ski's centre and turn (its own frame: x across,
/// y up, z to the tip), each ankle on its ski, and each pole's grip and turn (along its y).
struct Solved {
    sk: Skeleton,
    skis: [Frame; 2],
    ankles: [DVec3; 2],
    poles: [Frame; 2],
}

/// Everything where `stance` puts it.
fn solve(s: &Stance) -> Solved {
    let roll = |a: f64| DQuat::from_rotation_z(a);
    // The skis on the snow, and the ankles on them.
    let mut skis = [Frame::IDENTITY; 2];
    let mut ankles = [DVec3::ZERO; 2];
    for (i, side) in [1.0, -1.0].into_iter().enumerate() {
        let edge = s.edge.get(i).copied().unwrap_or(0.0);
        let yaw = s.yaw.get(i).copied().unwrap_or(0.0);
        let turn = DQuat::from_rotation_y(yaw) * roll(edge);
        let foot = DVec3::new(side * s.width, 0.0, 0.0);
        if let (Some(ski), Some(ankle)) = (skis.get_mut(i), ankles.get_mut(i)) {
            *ski = Frame {
                at: foot + turn * DVec3::new(0.0, 0.012, 0.0),
                turn,
            };
            *ankle = foot + turn * DVec3::new(0.0, ANKLE, 0.0);
        }
    }
    let between = ankles.iter().sum::<DVec3>() * 0.5;
    let lean = roll(s.lean);
    // No higher than the outside leg can reach.
    let (w, sin) = (s.width, s.lean.sin().abs());
    let (thigh, shin) = (Bone::ThighL.segment().length, Bone::ShinL.segment().length);
    let longest = thigh + shin - 0.03;
    let reach = s.reach.min(
        -w * sin
            + (w * w * sin * sin - w * w + longest * longest)
                .max(0.0)
                .sqrt(),
    );
    let pelvis = DVec3::new(0.0, between.y, between.z + s.shift) + lean * DVec3::Y * reach;
    // The pelvis rolls half way with the lean; the trunk stays nearer upright over it.
    let left = roll(s.lean * 0.5) * DVec3::X;
    let trunk_turn = roll(s.lean * 0.6) * DQuat::from_rotation_x(s.pitch);
    let trunk = trunk_turn * DVec3::Y;
    let across = roll(s.lean * 0.6) * DVec3::X;
    let chest = pelvis + trunk * TRUNK;
    // The head holds itself level over the chest.
    let head_up = (roll(s.lean * 0.3) * DQuat::from_rotation_x(s.pitch * 0.25)) * DVec3::Y;
    let mut sk = Skeleton {
        pelvis,
        right: -left,
        forward: DVec3::Z,
        spine: pelvis + trunk * SPINE_UP,
        chest,
        head: chest + head_up * HEAD_UP,
        shoulders: [chest; 2],
        elbows: [chest; 2],
        palms: [chest; 2],
        hips: [pelvis; 2],
        knees: [pelvis; 2],
        feet: [pelvis; 2],
    };
    let mut poles = [Frame::IDENTITY; 2];
    let t = s.tuck.clamp(0.0, 1.0);
    for (i, side) in [1.0, -1.0].into_iter().enumerate() {
        let shoulder = chest - trunk * SHOULDER_DOWN + across * (side * SHOULDER);
        // Hands out, low and ahead for balance; drawn in to the chin in a tuck.
        let open = DVec3::new(side * 0.3, -0.06, 0.44);
        let tucked = DVec3::new(side * 0.13, 0.02, 0.4);
        let hand = chest + roll(s.lean * 0.6) * (open + (tucked - open) * t);
        let bend = across * (side * 0.6) - trunk * 0.5 - DVec3::Z * 0.4;
        let (upper, fore) = (Bone::UpperArmL.segment(), Bone::ForearmL.segment());
        let elbow = two_bone(shoulder, hand, upper.length, fore.length, bend);
        let wrist = elbow + (hand - elbow).normalize_or(DVec3::NEG_Y) * fore.length;
        // The pole trails back and down from the mitten; under the arm in a tuck.
        let trail = DVec3::new(side * 0.16, -0.72, -0.68);
        let under = DVec3::new(side * 0.06, -0.1, -1.0);
        let along = (trail + (under - trail) * t).normalize_or(DVec3::NEG_Z);
        if let Some(pole) = poles.get_mut(i) {
            *pole = Frame {
                at: wrist,
                turn: frame(along, across),
            };
        }

        let hip = pelvis + left * (side * HIP);
        let ankle = ankles.get(i).copied().unwrap_or(hip);
        let knee = two_bone(hip, ankle, thigh, shin, DVec3::Z + DVec3::X * (side * 0.08));
        let foot = knee + (ankle - knee).normalize_or(DVec3::NEG_Y) * shin;
        sk.set_side(i, [shoulder, elbow, wrist, hip, knee, foot]);
    }
    Solved {
        sk,
        skis,
        ankles,
        poles,
    }
}

/// What of a body part is drawn: a rounded limb between two points.
#[derive(Debug, Clone, Copy)]
pub struct Limb {
    pub bone: usize,
    pub from: DVec3,
    pub to: DVec3,
}

pub struct Body {
    pub parts: [BodyId; BONES],
    person: Person,
    /// The ankles' muscles (shin to ski), after the person's own.
    ankles: [Muscle; 2],
    /// The skis' and poles' turns as built.
    built: [DQuat; 4],
    /// The bindings (ankles) and the grips on the poles; None once let go.
    pub bindings: [Option<JointId>; 2],
    grips: [Option<JointId>; 2],
    pub thrown: bool,
}

impl Body {
    /// Builds the body standing in `stance` with the point between its feet
    /// at `at` on the snow, its up along `up` and facing `forward`.
    pub fn build(
        sim: &mut Sim,
        at: DVec3,
        up: DVec3,
        forward: DVec3,
        stance: &Stance,
    ) -> Result<Body, Error> {
        let up = up.normalize_or(DVec3::Y);
        let forward = (forward - up * forward.dot(up)).normalize_or(DVec3::Z);
        let place = DQuat::from_mat3(&DMat3::from_cols(up.cross(forward), up, forward)).normalize();
        let solved = solve(stance);
        // One group: the body's parts never collide with each other.
        let filter = Filter {
            layer: 1,
            mask: u32::MAX,
            group: 1,
        };
        let person = Person::build(
            sim,
            Frame { at, turn: place },
            &solved.sk,
            |_, shape| Collider::new(shape, WOOL).with_filter(filter),
            |bone| MUSCLES.of(bone),
        )?;
        let world = |p: DVec3| at + place * p;
        // A ski slides: little friction. (Its own frame: x across, y up, z along it.)
        let board = Shape::cuboid(DVec3::new(0.045, 0.012, SKI_LENGTH * 0.5))?;
        let [first, ..] = person.bones;
        let mut gear = [first; 4];
        for (i, f) in solved.skis.iter().enumerate() {
            let along = SKI_MASS * SKI_LENGTH * SKI_LENGTH / 12.0;
            let mut ski = xpbd::Body::dynamic(
                world(f.at),
                place * f.turn,
                SKI_MASS,
                DVec3::new(along, along, 0.06),
            )?;
            ski.collider = Some(
                Collider::new(board.clone(), Material::new(0.12, 0.08, 0.0)).with_filter(filter),
            );
            if let Some(slot) = gear.get_mut(i) {
                *slot = sim.add_body(ski)?;
            }
        }
        let cane = Shape::Capsule {
            half_height: POLE_LENGTH * 0.5 - 0.02,
            radius: 0.015,
        };
        for (i, f) in solved.poles.iter().enumerate() {
            let turn = place * f.turn;
            let mut pole = xpbd::Body::dynamic(
                world(f.at) + turn * DVec3::Y * (POLE_LENGTH * 0.5),
                turn,
                POLE_MASS,
                DVec3::splat(POLE_MASS * POLE_LENGTH * POLE_LENGTH / 12.0),
            )?;
            pole.collider = Some(Collider::new(cane.clone(), WOOL).with_filter(filter));
            if let Some(slot) = gear.get_mut(2 + i) {
                *slot = sim.add_body(pole)?;
            }
        }
        let mut parts = [first; BONES];
        for (slot, id) in parts.iter_mut().zip(person.bones.iter().chain(&gear)) {
            *slot = *id;
        }
        let [ski_l, ski_r, pole_l, pole_r] = gear;
        let mut bindings = [None; 2];
        let mut grips = [None; 2];
        let mut ankles = Vec::with_capacity(2);
        for (i, (ski, pole)) in [(ski_l, pole_l), (ski_r, pole_r)].into_iter().enumerate() {
            let shin = Bone::shin(i);
            let body = person
                .bones
                .get(shin as usize)
                .copied()
                .ok_or(Error::UnknownId)?;
            let fore = Bone::forearm(i);
            let hand = person
                .bones
                .get(fore as usize)
                .copied()
                .ok_or(Error::UnknownId)?;
            let get = |a: &[DVec3; 2]| a.get(i).copied().unwrap_or(DVec3::ZERO);
            let axis = person
                .built
                .get(shin as usize)
                .map_or(DVec3::Y, |f| f.turn * DVec3::Y);
            let kind = JointKind::Ball {
                swing: Some(0.9),
                twist: Some((-0.7, 0.7)),
                drive: None,
                target: DQuat::IDENTITY,
            };
            let frame = DQuat::from_rotation_arc(DVec3::X, axis);
            let binding =
                sim.add_joint(body, ski, world(get(&solved.ankles)), place * frame, kind)?;
            ankles.push(Muscle {
                joint: binding,
                kind,
                strength: ANKLES,
                bones: (shin as usize, SKI + i),
                frame,
            });
            let grip = sim.add_joint(
                hand,
                pole,
                world(get(&solved.sk.palms)),
                place,
                JointKind::Fixed,
            )?;
            if let (Some(b), Some(g)) = (bindings.get_mut(i), grips.get_mut(i)) {
                *b = Some(binding);
                *g = Some(grip);
            }
        }
        let ankles: [Muscle; 2] = ankles.try_into().map_err(|_| Error::UnknownId)?;
        let [a, b] = solved.skis;
        let [c, d] = solved.poles;
        let mut body = Body {
            parts,
            person,
            ankles,
            built: [a.turn, b.turn, c.turn, d.turn],
            bindings,
            grips,
            thrown: false,
        };
        body.tense(sim, stance)?;
        Ok(body)
    }

    /// Sets every muscle to pull towards `stance`: each joint's target is
    /// how its two bones turn from the stance it was built in to this one.
    /// A thrown body's muscles pull towards a loose curl at a fraction of
    /// their strength.
    pub fn tense(&mut self, sim: &mut Sim, stance: &Stance) -> Result<(), Error> {
        let curl = Stance {
            reach: 0.7,
            pitch: 0.5,
            ..Stance::default()
        };
        let (stance, strength) = if self.thrown {
            (&curl, THROWN)
        } else {
            (stance, 1.0)
        };
        let solved = solve(stance);
        let person = self.person.turned(&solved.sk);
        let [a, b] = solved.skis;
        let [c, d] = solved.poles;
        let gear = [a.turn, b.turn, c.turn, d.turn];
        let turned = |i: usize| match i.checked_sub(PERSON) {
            None => person.get(i).copied().unwrap_or(DQuat::IDENTITY),
            Some(g) => match (gear.get(g), self.built.get(g)) {
                (Some(now), Some(then)) => *now * then.inverse(),
                _ => DQuat::IDENTITY,
            },
        };
        for m in self.person.muscles.iter().chain(&self.ankles) {
            let s = m.strength;
            // The legs push as hard as the stance's spring asks.
            let s = if m.bones.1 >= THIGH {
                Strength {
                    stiffness: s.stiffness * stance.spring,
                    ..s
                }
            } else {
                s
            };
            let (share, s) = if !self.thrown {
                (strength, s)
            } else {
                let s = Strength {
                    damping: s.damping * THROWN_DAMPING,
                    ..s
                };
                (
                    if m.bones.1 >= SKI {
                        THROWN_ANKLES
                    } else {
                        strength
                    },
                    s,
                )
            };
            m.aim(
                sim,
                turned(m.bones.0),
                turned(m.bones.1),
                Some(s.drive(share)),
            )?;
        }
        Ok(())
    }

    /// The stance has failed: the muscles slacken, and the poles and the
    /// bindings will tear free under load.
    pub fn throw(&mut self, sim: &mut Sim) -> Result<(), Error> {
        if self.thrown {
            return Ok(());
        }
        self.thrown = true;
        // The mittens hold the poles until something tears them out.
        for g in self.grips.iter().flatten() {
            sim.set_joint_strength(*g, GRIP.0, GRIP.1)?;
        }
        for b in self.bindings.iter().flatten() {
            sim.set_joint_strength(*b, RELEASE.0, RELEASE.1)?;
        }
        self.tense(sim, &Stance::default())
    }

    /// Notices bindings that have torn open.
    pub fn check(&mut self, sim: &Sim) {
        for b in &mut self.bindings {
            if b.is_some_and(|j| sim.joint(j).is_none()) {
                *b = None;
            }
        }
    }

    pub fn part<'a>(&self, sim: &'a Sim, bone: usize) -> Option<&'a xpbd::Body> {
        sim.body(self.parts.get(bone).copied()?)
    }

    /// The energy of the whole body's motion and height (J), for the tests.
    #[cfg(test)]
    pub fn energy(&self, sim: &Sim) -> f64 {
        (0..BONES)
            .filter_map(|i| {
                let b = self.part(sim, i)?;
                Some(b.kinetic_energy() + b.mass() * 9.81 * b.position.y)
            })
            .sum()
    }

    /// The limbs to draw (not the skis, which have shapes of their own), each from joint to
    /// joint along its body (a pelvis from the left hip to the right); the head, a ball, from
    /// its centre to its crown, so the way it is turned is drawn.
    pub fn limbs(&self, sim: &Sim) -> impl Iterator<Item = Limb> {
        let poles = (POLE..BONES).map(|i| (i, -POLE_LENGTH * 0.5, POLE_LENGTH * 0.5));
        let person = Bone::ALL.into_iter().map(|b| {
            let s = b.segment();
            match b {
                Bone::Head => (b as usize, 0.0, s.radius),
                _ => (b as usize, -s.length * 0.5, s.length * 0.5),
            }
        });
        person.chain(poles).filter_map(|(i, from, to)| {
            let b = self.part(sim, i)?;
            Some(Limb {
                bone: i,
                from: b.world_point(DVec3::Y * from),
                to: b.world_point(DVec3::Y * to),
            })
        })
    }
}
