//! Wing anatomy in wingspans: a jointed arm under the flight pose and the
//! feather tracts that grow from its bones. `Wing::bend` still owns the
//! stroke; this module puts a humerus, ulna and hand inside it, folds them
//! as a bird does (elbow back, wrist forward, hand back) and never stretches
//! a bone on the way.
use super::Wing;
use crate::flight::{Bird, Kind};
use glam::{Vec3, vec3};

/// Heritable build of one individual. Every field is a ratio near one, so a
/// bird differs from its neighbour in silhouette and wear, never in span:
/// the flight model and the wing tips stay those of the species.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Phenotype {
    /// Girth of breast and belly. Female raptors are the heavier sex.
    pub build: f32,
    /// Wing chord: broad or narrow for the same span.
    pub chord: f32,
    pub tail: f32,
    pub bill: f32,
    /// 0 fresh from the moult, 1 a year of sun and abrasion.
    pub wear: f32,
    /// One inner primary still growing, the same on both wings.
    pub moult: Option<usize>,
}

impl Phenotype {
    /// `gene` maps a lane to a stable value in [-1, 1] for this individual.
    pub fn new(kind: Kind, gene: &dyn Fn(f32) -> f32) -> Self {
        let dimorphism = match kind {
            Kind::Falcon => 0.06,
            Kind::Hawk | Kind::Eagle | Kind::Owl | Kind::Kite => 0.04,
            Kind::Jay | Kind::Albatross => -0.015,
        };
        let sex = if gene(300.) > 0. { 1. } else { -1. };
        Self {
            build: 1. + dimorphism * sex + 0.025 * gene(301.),
            chord: 1. + 0.05 * gene(302.),
            tail: 1. + 0.06 * gene(303.),
            bill: 1. + 0.07 * gene(304.),
            wear: (0.5 + 0.5 * gene(305.)).clamp(0., 1.),
            moult: (gene(306.) > 0.35).then(|| (((0.5 + 0.5 * gene(307.)) * 6.99) as usize).min(6)),
        }
    }
}

// Species skeleton and feather counts: secondaries on the ulna, slotted
// outer primaries, chord, and the humerus share of the arm. Soaring birds
// carry many secondaries on a long forearm; the jay's arm is short.
struct Frame {
    secondaries: usize,
    slots: usize,
    chord: f32,
    humerus: f32,
}

const PRIMARIES: usize = 10;
const TERTIALS: usize = 3;

fn frame(kind: Kind) -> Frame {
    let (secondaries, slots, chord, humerus) = match kind {
        Kind::Albatross => (20, 0, 0.12, 0.52),
        Kind::Hawk => (12, 5, 0.205, 0.47),
        Kind::Kite => (12, 5, 0.154, 0.46),
        Kind::Jay => (9, 4, 0.188, 0.42),
        Kind::Eagle => (14, 7, 0.24, 0.48),
        Kind::Falcon => (11, 0, 0.12, 0.44),
        Kind::Owl => (12, 4, 0.215, 0.47),
    };
    Frame {
        secondaries,
        slots,
        chord,
        humerus,
    }
}

/// Joint centres of one wing, body frame.
#[derive(Clone, Copy)]
pub struct Arm {
    pub shoulder: Vec3,
    pub elbow: Vec3,
    pub wrist: Vec3,
    /// End of the hand, where the outermost primary roots.
    pub tip: Vec3,
}

// Two-bone solve: the joint between `a` and `b` for bone lengths `h` and
// `u`, bent toward `pole`. An unreachable target is met as nearly as the
// bones allow, so the lengths hold whatever the pose asks.
fn hinge(a: Vec3, b: Vec3, h: f32, u: f32, pole: Vec3) -> Vec3 {
    let d = (b - a).length().clamp((h - u).abs() + 1e-4, h + u - 1e-5);
    let dir = (b - a).normalize_or(Vec3::X);
    let x = (h * h - u * u + d * d) / (2. * d);
    let r = (h * h - x * x).max(0.).sqrt();
    let across = (pole - dir * pole.dot(dir)).normalize_or(Vec3::Z);
    a + dir * x + across * r
}

/// The spread skeleton before the stroke bends it, and the posed one.
/// The elbow trails the leading edge even at full stretch: a bird's arm
/// never straightens, and the skin between shoulder and wrist is wing.
pub fn arms(wing: &Wing, kind: Kind, side: f32, fold: f32) -> (Arm, Arm) {
    let falcon = kind == Kind::Falcon;
    let shoulder = vec3(side * 0.031, 0.027, -0.078);
    let wrist = vec3(side * (0.034 + wing.reach), 0.038, -0.113);
    // The falcon's hand rakes back to a point: a sickle, not a paddle.
    let tip = vec3(side * (0.29 + 0.5 * wing.reach), 0.026, -0.05)
        + if falcon {
            vec3(side * 0.035, 0., 0.06)
        } else {
            Vec3::ZERO
        };
    let chain = 1.1 * wrist.distance(shoulder);
    let h = frame(kind).humerus * chain;
    let u = chain - h;
    let pole = vec3(side * 0.12, -0.12, 1.);
    let rest = Arm {
        shoulder,
        elbow: hinge(shoulder, wrist, h, u, pole),
        wrist,
        tip,
    };
    // Closed: the wrist rides up and forward of the shoulder, which swings
    // the elbow back along the flank, and the hand points to the tail. The
    // falcon holds its carpals tighter on the breast.
    // Derive the carpal target from the two bone lengths. A fixed point
    // can be unreachable for a short humerus or invert a long elbow.
    let upper = vec3(side * if falcon { 0.27 } else { 0.36 }, -0.08, 1.).normalize();
    let lower = vec3(-0.12 * side, 0.27, -1.).normalize();
    let carpal = shoulder + h * upper + u * lower;
    let lie = vec3(side * if falcon { 0.02 } else { 0.06 }, 0., 1.);
    let open = wing.bend(wrist, 0.);
    let posed_wrist = open.lerp(carpal, fold);
    // As the wrist comes in, the elbow moves out round the ribcage;
    // a short humerus must not drive it across the breastbone.
    let elbow = hinge(shoulder, posed_wrist, h, u, pole.lerp(upper, fold));
    // The elbow is solved for a reachable wrist; keep the forearm exact.
    let posed_wrist = elbow + (posed_wrist - elbow).normalize_or(Vec3::X * side) * u;
    let reach = (wing.bend(tip, 0.) - open).normalize_or(Vec3::X * side);
    let hand = reach.lerp(lie.normalize(), fold).normalize_or(reach);
    let posed = Arm {
        shoulder,
        elbow,
        wrist: posed_wrist,
        tip: posed_wrist + hand * tip.distance(wrist),
    };
    (rest, posed)
}

/// Pigments of the wing, and the pale covert bar's place and breadth.
#[derive(Clone, Copy)]
pub struct Dye {
    pub coat: Vec3,
    pub pale: Vec3,
    pub ink: Vec3,
    pub patch: Vec3,
    pub bar: (f32, f32),
    pub pattern: f32,
}

/// One feather: shaft from `base` to `tip`, half-breadth `width`, vane
/// `tone` and the colour of its band and fringe.
pub struct Quill {
    pub base: Vec3,
    pub tip: Vec3,
    pub width: Vec3,
    pub tone: Vec3,
    pub bar: Vec3,
}

/// Every feather of one wing, tract by tract, innermost flight feather
/// drawn last so each overlaps its outer neighbour as on the bird:
/// tertials on the humerus, secondaries on the ulna, ten primaries on the
/// hand, three rows of coverts over their roots, marginal coverts over the
/// patagium, scapulars over the shoulder and the alula on the thumb.
pub fn feathers(
    wing: &Wing,
    b: Bird,
    side: f32,
    phenotype: Phenotype,
    dye: Dye,
    gene: &dyn Fn(f32) -> f32,
    emit: &mut dyn FnMut(Quill),
) {
    let Dye {
        coat,
        pale,
        ink,
        patch,
        bar: (bar_center, bar_width),
        pattern,
    } = dye;
    let kind = b.kind;
    let frame = frame(kind);
    let (rest, arm) = arms(wing, kind, side, b.fold);
    let out = Vec3::X * side;
    let spread = 1. - b.fold;
    let (falcon, owl, jay, eagle) = (
        kind == Kind::Falcon,
        kind == Kind::Owl,
        kind == Kind::Jay,
        kind == Kind::Eagle,
    );
    let sickle = if falcon { 1. } else { 0. };
    let load = b.flex.x.max(0.) * spread;
    let chord = frame.chord * phenotype.chord;
    let bleach = 0.35 * phenotype.wear;
    let ns = frame.secondaries;
    // Vanes lie along the bent span, so the fan stays closed instead of
    // turning edge-on into a comb at the upstroke.
    let grainline = |root: Vec3| {
        (wing.bend(root + out * 0.01, 0.) - wing.bend(root, 0.))
            .normalize_or(out)
            .lerp(out, b.fold)
    };
    let count = TERTIALS + ns + PRIMARIES;
    for i in (0..count).rev() {
        let lane = i as f32;
        // Span station of the tip, the unbent root and the posed root.
        let (t, root, joint, primary) = if i < TERTIALS {
            let f = 0.5 + 0.5 * lane / TERTIALS as f32;
            (
                0.035 * lane,
                rest.shoulder.lerp(rest.elbow, f),
                arm.shoulder.lerp(arm.elbow, f),
                None,
            )
        } else if i < TERTIALS + ns {
            let f = ((i - TERTIALS) as f32 + 0.5) / ns as f32;
            (
                0.10 + 0.52 * f,
                rest.elbow.lerp(rest.wrist, f),
                arm.elbow.lerp(arm.wrist, f),
                None,
            )
        } else {
            let k = i - TERTIALS - ns;
            // The outer primaries crowd together on the last finger bone.
            let f = 0.92 * k as f32 / PRIMARIES as f32;
            (
                0.62 + 0.38 * (k + 1) as f32 / PRIMARIES as f32,
                rest.wrist.lerp(rest.tip, f),
                arm.wrist.lerp(arm.tip, f),
                Some(k),
            )
        };
        let along = grainline(root);
        let grain = 1. + 0.084 * gene(160. + lane);
        let finger = ((t - 0.59) / 0.41).max(0.);
        // Emarginated outer primaries are narrow, slotted fingers; lift
        // load curls them up and splays them apart.
        let slot = primary.map_or(0, |k| (k + 1 + frame.slots).saturating_sub(PRIMARIES)) as f32;
        let slots = frame.slots.max(1) as f32;
        let end = vec3(
            side * (0.059 + 0.358 * t + 0.103 * finger - 0.054 * finger.powi(5)),
            -0.012 + finger * finger * 0.069 + b.brake * 0.029 - 0.024 * (t * 4.9).sin(),
            chord * (1. - 0.92 * finger * finger) - 0.087 + 0.044 * (t * 4.1).sin()
                - 0.021 * (t * 8.2).sin(),
        ) + if slot > 0. {
            vec3(
                0.,
                (0.012 + 0.11 * load) * finger * finger,
                -0.056 * (slot / slots - 0.55) * (1. + 2. * load),
            )
        } else {
            vec3(side * 0.02, 0., 0.19) * (sickle * finger * finger)
        };
        let closed = if falcon {
            vec3(side * (0.03 - 0.016 * t), 0.02 + t * 0.014, 0.17 + t * 0.1)
        } else {
            vec3(
                side * (0.039 + 0.024 * t),
                0.012 + t * 0.018,
                0.161 + t * 0.05,
            )
        };
        // A growing feather is half length; old ones are abraded short.
        let grown = if primary.is_some() && primary == phenotype.moult {
            0.55
        } else {
            1. - 0.035 * phenotype.wear * (0.5 + 0.5 * gene(260. + lane))
        };
        let tip = joint.lerp(wing.bend(end, end.z + 0.095).lerp(closed, b.fold), grown);
        let width = (along * (1. - finger * 0.7) + Vec3::Z * finger)
            * ((0.019 - 0.003 * finger) * spread + 0.004)
            * if slot > 0. {
                0.7 - 0.16 * slot / slots
            } else {
                1.
            };
        // Owl flight feathers are pale buff with soft cream scallops.
        let (vane, fringe) = if owl {
            (coat.lerp(pale, 0.3 + 0.3 * finger), pale)
        } else if t > 0.74 {
            (ink, coat)
        } else {
            (coat * 0.8, patch)
        };
        let bar = (1. - ((t - bar_center) / bar_width).abs()).max(0.);
        emit(Quill {
            base: joint,
            tip,
            width,
            tone: grain * vane,
            // Sun bleaches the exposed fringe of an old feather.
            bar: fringe.lerp(pale, (0.55 * bar + bleach).min(1.)),
        });
        // Greater, median and lesser coverts shingle over the roots, each
        // row shorter and higher. The greater row lightens in a broken arc
        // over the secondaries; the dark outer hand should stay distinct.
        let blanket = if eagle {
            let fleck = 0.16 * gene(230. + lane);
            coat.lerp(patch, (0.55 + fleck) * (1. - finger))
        } else {
            patch * 0.84
        };
        let greater = if primary.is_some() { 0.5 } else { 0.64 };
        for (layer, color) in [
            (greater, blanket),
            (0.62 * greater, coat),
            (0.3 * greater, coat * 1.12),
        ] {
            let color = color.lerp(pale, 0.23 * bar) * grain;
            let base = joint + vec3(0., 0.017 * (1. - layer), 0.008 * spread);
            emit(Quill {
                base,
                tip: base.lerp(tip, layer + 0.038 * gene(190. + lane) + 0.049 * pattern)
                    + Vec3::Y * (0.008 + 0.014 * (1. - layer)),
                width: along * (0.015 * spread + 0.004),
                tone: color,
                bar: if jay && i % 3 == 0 {
                    ink
                } else if owl || i % 3 == 0 {
                    color.lerp(pale, 0.5)
                } else {
                    color * 1.12
                },
            });
        }
        // A short swept row wraps the leading edge of the hand.
        if let Some(k) = primary
            && k < 7
        {
            let depth = 1. - 0.55 * t;
            emit(Quill {
                base: joint + vec3(0., -0.008, 0.003) * depth,
                tip: joint
                    + (vec3(side * 0.009, 0.024 * grain, 0.041) * spread + Vec3::Z * 0.03 * b.fold)
                        * depth,
                width: along * (0.021 * depth),
                tone: coat * grain,
                bar: coat * 1.16,
            });
        }
    }
    // Marginal coverts: from the tendon that strings shoulder to wrist,
    // back over the patagium and past the bones, so the arm reads as one
    // rounded leading edge and no elbow shows through.
    let edge = (arm.wrist - arm.shoulder)
        .normalize_or(out)
        .lerp(out, b.fold)
        .normalize_or(out);
    for m in 0..9 {
        let f = (m as f32 + 0.5) / 9.;
        let lead = arm.shoulder.lerp(arm.wrist, f);
        let bone = if f < frame.humerus {
            arm.shoulder.lerp(arm.elbow, f / frame.humerus)
        } else {
            arm.elbow
                .lerp(arm.wrist, (f - frame.humerus) / (1. - frame.humerus))
        };
        let grain = 1. + 0.07 * gene(330. + m as f32);
        emit(Quill {
            base: lead + vec3(0., -0.004, -0.006),
            tip: lead.lerp(bone, 1.3) + vec3(0., 0.02, 0.012),
            width: edge * 0.02,
            tone: coat * grain,
            bar: coat.lerp(patch, 0.4) * 1.08,
        });
    }
    // Scapulars grow from the back and drape the humerus, closing the gap
    // between wing and body through the whole stroke.
    for s in 0..4 {
        let f = s as f32 / 3.;
        let x = side * 0.024;
        let z = -0.07 + 0.03 * f;
        let lift = (1. - (x / 0.065).powi(2) - ((z - 0.012) / 0.155).powi(2)).max(0.);
        emit(Quill {
            base: vec3(x, 0.012 + 0.056 * lift.sqrt(), z),
            tip: arm.shoulder.lerp(arm.elbow, 0.4 + 0.25 * f) + vec3(0., 0.02, 0.035),
            width: Vec3::X * 0.014,
            tone: coat * (0.86 + 0.06 * gene(340. + s as f32)),
            bar: patch * 0.8,
        });
    }
    // The alula: three stiff quills on the thumb. It lies along the hand
    // in cruise and lifts forward as a slat when the wing is braking or
    // loaded, which is what keeps a landing bird's flow attached.
    let hand = (arm.tip - arm.wrist).normalize_or(out);
    let slat = (b.brake.min(1.) + 2. * load).min(1.) * spread;
    for (a, length) in [0.052, 0.043, 0.034].into_iter().enumerate() {
        let base = arm.wrist + vec3(0., 0.004, -0.004) + hand * (0.004 * a as f32);
        emit(Quill {
            base,
            tip: base + hand * length + vec3(0., 0.016, -0.02) * slat,
            width: Vec3::Z.lerp(out, b.fold) * 0.0065,
            tone: if owl { coat } else { ink.lerp(coat, 0.2) },
            bar: coat,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::Pose;
    use super::*;
    use crate::range::Range;

    // Bones are rigid: through a whole beat and a whole fold, on every
    // species, humerus, ulna and hand keep the lengths of the spread wing.
    #[test]
    fn folding_and_beating_never_stretch_a_bone() {
        for kind in Kind::ALL {
            let mut b = Bird::new(Range::new(0));
            (b.kind, b.effort) = (kind, 1.);
            let lengths = |a: Arm| {
                [
                    a.elbow.distance(a.shoulder),
                    a.wrist.distance(a.elbow),
                    a.tip.distance(a.wrist),
                ]
            };
            let wing = Pose::new(b, 0.).wing(b, 1.);
            let (rest, _) = arms(&wing, kind, 1., 0.);
            for step in 0..40 {
                b.phase = step as f32 * 0.37;
                b.fold = step as f32 / 39.;
                let wing = Pose::new(b, 0.3).wing(b, 1.);
                let (_, posed) = arms(&wing, kind, 1., b.fold);
                for (bone, want) in lengths(posed).into_iter().zip(lengths(rest)) {
                    assert!(bone.is_finite() && (bone - want).abs() < 1e-4);
                }
            }
        }
    }

    // The fold is a Z: elbow behind the shoulder, wrist ahead of the
    // elbow, hand pointing back again, and left mirrors right.
    #[test]
    fn a_closed_wing_folds_in_a_z_and_mirrors() {
        for kind in Kind::ALL {
            let mut b = Bird::new(Range::new(0));
            (b.kind, b.fold) = (kind, 1.);
            let pose = Pose::new(b, 0.);
            let (_, right) = arms(&pose.wing(b, 1.), kind, 1., 1.);
            let (_, left) = arms(&pose.wing(b, -1.), kind, -1., 1.);
            assert!(right.elbow.z > right.shoulder.z && right.wrist.z < right.elbow.z);
            assert!(right.tip.z > right.wrist.z && right.elbow.x > 0.);
            for (r, l) in [
                (right.elbow, left.elbow),
                (right.wrist, left.wrist),
                (right.tip, left.tip),
            ] {
                assert!(r.distance(l * vec3(-1., 1., 1.)) < 1e-5);
            }
            b.fold = 0.;
            let (rest, open) = arms(&Pose::new(b, 0.).wing(b, 1.), kind, 1., 0.);
            assert!(rest.elbow.z > rest.shoulder.z.max(rest.wrist.z));
            assert!(open.tip.x > open.wrist.x && open.wrist.x > open.elbow.x);
        }
    }

    #[test]
    fn a_phenotype_is_stable_bounded_and_keeps_the_wing_tip() {
        let land = Range::new(3);
        for kind in Kind::ALL {
            let mut seen = 0;
            for who in 0..24 {
                let gene = |lane: f32| 2. * land.scatter(glam::vec2(who as f32, lane)) - 1.;
                let p = Phenotype::new(kind, &gene);
                assert!(p == Phenotype::new(kind, &gene));
                for ratio in [p.build, p.chord, p.tail, p.bill] {
                    assert!((0.9..1.1).contains(&ratio));
                }
                assert!((0. ..=1.).contains(&p.wear));
                // The moult never shortens the feathers that set the tip.
                assert!(p.moult.is_none_or(|k| k < PRIMARIES - 3));
                seen += usize::from(p.build > 1.);
            }
            assert!((1..24).contains(&seen), "{kind:?} has one build");
        }
    }
}
