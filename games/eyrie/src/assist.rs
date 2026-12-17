//! Help in a fight, and what the HUD should say about it.
//!
//! Aim assist flies the same attack the rivals fly (`ai::attack`, a
//! proportional-navigation pass at where the target will be) and blends it
//! into the player's stick: gently inside a cone ahead of the nose (ASSIST),
//! or fully whenever there is a target (AUTO). The body is never overruled:
//! the blend asks for a bank and a pull, and the flight model's own limits
//! still decide what the wings can do. Difficulty widens the feet's reach on
//! the player's strikes (magnetism on near misses), softens what the player
//! takes, and sets how much nerve rivals start with.
//!
//! `Aim` is plain data for the HUD renderer: the target, the lead point,
//! how hard the assist is pulling, who is attacking you and from where you
//! were last struck.

use crate::ai::{self, Tactic};
use crate::flight::{Bird, Controls};
use crate::sortie::{ENEMY_TEAM, Goal, Role, Sortie};
use glam::{Vec3, vec3};

/// How much the aim is helped.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AimMode {
    /// Your stick alone.
    Off,
    /// A soft lock: inside a cone ahead, the nose is drawn toward the lead.
    Assist,
    /// The bird flies the pass for you and strikes when the feet will reach;
    /// a firm stick still takes it back.
    Auto,
}

pub const AIM_MODES: [AimMode; 3] = [AimMode::Off, AimMode::Assist, AimMode::Auto];

impl AimMode {
    pub fn label(self) -> &'static str {
        match self {
            AimMode::Off => "AIM ASSIST: OFF",
            AimMode::Assist => "AIM ASSIST: SOFT LOCK",
            AimMode::Auto => "AIM ASSIST: AUTO-AIM AND STRIKE",
        }
    }
    pub fn index(self) -> usize {
        AIM_MODES.iter().position(|m| *m == self).unwrap_or(1)
    }
    pub fn from_index(i: usize) -> AimMode {
        AIM_MODES.get(i).copied().unwrap_or(AimMode::Assist)
    }
    pub fn next(self) -> AimMode {
        AimMode::from_index((self.index() + 1) % AIM_MODES.len())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}

pub const DIFFICULTIES: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];

impl Difficulty {
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "DIFFICULTY: FLEDGLING (EASY)",
            Difficulty::Normal => "DIFFICULTY: HUNTER",
            Difficulty::Hard => "DIFFICULTY: APEX (HARD)",
        }
    }
    pub fn index(self) -> usize {
        DIFFICULTIES.iter().position(|m| *m == self).unwrap_or(1)
    }
    pub fn from_index(i: usize) -> Difficulty {
        DIFFICULTIES.get(i).copied().unwrap_or(Difficulty::Normal)
    }
    pub fn next(self) -> Difficulty {
        Difficulty::from_index((self.index() + 1) % DIFFICULTIES.len())
    }
    pub fn tuning(self) -> Tuning {
        match self {
            Difficulty::Easy => Tuning {
                reach: 1.4,
                harm: 0.5,
                foe_resolve: 0.7,
                cone: 0.5,
                pull: 0.6,
                foe_skill: 0.55,
            },
            Difficulty::Normal => Tuning {
                reach: 0.6,
                harm: 0.85,
                foe_resolve: 0.9,
                cone: 0.32,
                pull: 0.4,
                foe_skill: 0.85,
            },
            Difficulty::Hard => Tuning {
                reach: 0.0,
                harm: 1.25,
                foe_resolve: 1.15,
                cone: 0.2,
                pull: 0.2,
                foe_skill: 1.0,
            },
        }
    }
}

/// What difficulty changes in a sortie. The default changes nothing.
#[derive(Clone, Copy, Debug)]
pub struct Tuning {
    /// Extra metres of reach on the player's strikes: near misses connect.
    pub reach: f32,
    /// Multiplies the injury and lost nerve the player takes.
    pub harm: f32,
    /// Multiplies the nerve hostile birds start with.
    pub foe_resolve: f32,
    /// The soft lock's half angle, radians.
    pub cone: f32,
    /// The soft lock's strongest pull, 0..1.
    pub pull: f32,
    /// How well hostile birds aim at the player, 0..1: below 1 their pass
    /// wanders off the point by up to `(1 - skill) * 8` m and steers softer.
    pub foe_skill: f32,
}

impl Default for Tuning {
    fn default() -> Tuning {
        Tuning {
            reach: 0.0,
            harm: 1.0,
            foe_resolve: 1.0,
            cone: 0.0,
            pull: 0.0,
            foe_skill: 1.0,
        }
    }
}

/// A hostile bird committed to a pass at you.
#[derive(Clone, Copy, Debug)]
pub struct Threat {
    pub who: usize,
    /// Seconds to contact if it keeps closing.
    pub seconds: Option<f32>,
    /// Where it is, in words: "BEHIND LEFT", "ABOVE".
    pub side: &'static str,
}

/// Everything the HUD needs to show about the fight. Plain data.
#[derive(Clone, Debug, Default)]
pub struct Aim {
    /// The bird the assist and the pass predictor are about.
    pub target: Option<usize>,
    /// Where to steer to meet it (an intercept at your speed).
    pub lead: Option<Vec3>,
    /// How hard the assist is pulling right now, 0..1.
    pub pull: f32,
    /// The target sits inside the soft-lock cone.
    pub in_cone: bool,
    /// Open the feet now and the pass connects.
    pub in_reach: bool,
    /// Who is attacking you, most urgent first.
    pub threats: Vec<Threat>,
    /// Directions (unit, from you) you were struck from, with seconds left to show.
    pub hurt_from: Vec<(Vec3, f32)>,
    /// A landed blow of yours: seconds left on the hit marker, and whether clean.
    pub hit: f32,
    pub hit_clean: bool,
    /// Your target went down or broke off: seconds left on the marker.
    pub kill: f32,
    /// Rivals already announced as attacking, with seconds before they may be again.
    pub announced: Vec<(usize, f32)>,
    /// Rivals whose current pass has had its "break now" cue.
    pub cued: Vec<usize>,
    /// The place the goal is about (the nest to guard, home, the ledge), if any.
    pub objective: Option<Vec3>,
}

impl Aim {
    pub fn age(&mut self, dt: f32) {
        self.hit = (self.hit - dt).max(0.0);
        self.kill = (self.kill - dt).max(0.0);
        for h in &mut self.hurt_from {
            h.1 -= dt;
        }
        self.hurt_from.retain(|h| h.1 > 0.0);
        for a in &mut self.announced {
            // Four seconds without attacking, in one go, before it is told again.
            if self.threats.iter().any(|t| t.who == a.0) {
                a.1 = 4.0;
            } else {
                a.1 -= dt;
            }
        }
        self.announced.retain(|a| a.1 > 0.0);
        let threats = &self.threats;
        self.cued.retain(|w| threats.iter().any(|t| t.who == *w));
    }
}

/// `dir` (from the bird) in words relative to where the bird is flying.
pub fn side_of(b: &Bird, dir: Vec3) -> &'static str {
    let e = b.path();
    let right = e.cross(Vec3::Y);
    let right = if right.length() > 1e-3 {
        right.normalize_or_zero()
    } else {
        b.right()
    };
    let (ahead, across, up) = (dir.dot(e), dir.dot(right), dir.y);
    if up > 0.75 {
        return "ABOVE";
    }
    if up < -0.75 {
        return "BELOW";
    }
    match (ahead > 0.4, ahead < -0.4, across > 0.0) {
        (true, _, true) => "AHEAD RIGHT",
        (true, _, false) => "AHEAD LEFT",
        (_, true, true) => "BEHIND RIGHT",
        (_, true, false) => "BEHIND LEFT",
        (_, _, true) => "RIGHT",
        (_, _, false) => "LEFT",
    }
}

/// The time at which `speed` can reach a target `rel` away moving at `tvel`.
pub fn intercept_time(rel: Vec3, tvel: Vec3, speed: f32) -> Option<f32> {
    let a = tvel.dot(tvel) - speed * speed;
    let b = 2.0 * rel.dot(tvel);
    let c = rel.dot(rel);
    let t = if a.abs() < 1e-3 {
        (b.abs() > 1e-3).then_some(-c / b)?
    } else {
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            return None;
        }
        let root = disc.sqrt();
        let (x, y) = ((-b - root) / (2.0 * a), (-b + root) / (2.0 * a));
        if x > 0.0 && (y <= 0.0 || x < y) { x } else { y }
    };
    (t > 0.0 && t < 8.0).then_some(t)
}

/// The cone, radians, inside which an unlocked hostile bird becomes the target.
const SIGHT_CONE: f32 = 0.93;

/// The one target the assist, the HUD and the pass coach share: the locked
/// bird while it is about and inside `HELP_RANGE`, else the hostile bird
/// nearest the nose inside `SIGHT_CONE` and 320 m. With `anywhere` (AUTO,
/// which flies the whole fight), else the nearest hostile bird inside
/// `HELP_RANGE` wherever it is, so the bird turns to find the next one. A
/// lock out of range is kept only when nothing else is found.
fn pick(s: &Sortie, anywhere: bool) -> Option<usize> {
    let p = s.player()?;
    let b = &p.bird;
    let e = b.path();
    let locked = s
        .lock
        .filter(|&l| s.actors.get(l).is_some_and(|a| a.active()));
    let far = locked
        .and_then(|l| s.actors.get(l))
        .is_some_and(|a| (a.bird.pos - b.pos).length() > HELP_RANGE);
    let ahead = || {
        s.actors
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, a)| a.active() && Sortie::hostile(p, a))
            .filter_map(|(i, a)| {
                let rel = a.bird.pos - b.pos;
                let d = rel.length();
                let off = rel.normalize_or_zero().dot(e).clamp(-1.0, 1.0).acos();
                (d < 320.0 && off < SIGHT_CONE).then_some((i, off + d / 600.0))
            })
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(i, _)| i)
    };
    let nearest = || {
        s.actors
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, a)| a.active() && Sortie::hostile(p, a))
            .map(|(i, a)| (i, (a.bird.pos - b.pos).length()))
            .filter(|(_, d)| *d < HELP_RANGE)
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(i, _)| i)
    };
    if locked.is_some() && !far {
        return locked;
    }
    let found = if anywhere {
        ahead().or_else(nearest)
    } else {
        ahead()
    };
    found.or(locked)
}

/// The assist helps only with a target this close, metres.
const HELP_RANGE: f32 = 450.0;

/// Reads the fight for the HUD and blends the aim assist into `ctrl`.
pub fn steer(s: &Sortie, ctrl: Controls, mode: AimMode, t: &Tuning, aim: &mut Aim) -> Controls {
    aim.threats = threats(s);
    aim.pull = 0.0;
    aim.objective = match &s.goal {
        Goal::Defend { nest, .. } => Some(*nest),
        Goal::Deliver(at) | Goal::Escape(at) | Goal::Pirate(_, at) => Some(*at),
        _ => None,
    };
    let Some(p) = s.player() else { return ctrl };
    let b = &p.bird;
    aim.target = pick(s, mode == AimMode::Auto);
    aim.lead = None;
    aim.in_cone = false;
    aim.in_reach = false;
    let Some(a) = aim.target.and_then(|i| s.actors.get(i)) else {
        return ctrl;
    };
    let rel = a.bird.pos - b.feet();
    let off = rel
        .normalize_or_zero()
        .dot(b.path())
        .clamp(-1.0, 1.0)
        .acos();
    aim.in_cone = off < t.cone.max(0.3);
    aim.lead = intercept_time(rel, a.bird.vel, b.vel.length().max(8.0))
        .map(|lead| a.bird.pos + a.bird.vel * lead);
    let rv = a.bird.vel - b.vel;
    let tc = (-rel.dot(rv) / rv.dot(rv).max(0.01)).clamp(0.0, 12.0);
    let miss = (rel + rv * tc).length();
    let reach = a.bird.sp.span * 0.2 + b.sp.span * 0.12 + 0.7 + t.reach;
    aim.in_reach = tc < 1.0 && miss < reach && rel.length() < 45.0;
    if mode == AimMode::Off || ctrl.manual || b.grip.is_some() || b.perched {
        return ctrl;
    }
    let intent = ai::attack(
        b,
        a.bird.pos,
        a.bird.vel,
        vec3(0.0, 0.0, 0.0),
        a.bird.bank(),
        None,
    );
    let auto = ai::controls(b, &intent, &s.world);
    let stick = ctrl.roll.abs().max(ctrl.pull.abs());
    let w = match mode {
        _ if rel.length() > HELP_RANGE => 0.0,
        // A firm stick takes it back entirely.
        AimMode::Auto => ((0.7 - stick) / 0.7).clamp(0.0, 1.0),
        AimMode::Assist if aim.in_cone => {
            let centre = (1.0 - off / t.cone.max(0.3)).clamp(0.0, 1.0);
            t.pull.max(0.25) * centre.sqrt() * (1.0 - 0.6 * stick)
        }
        _ => 0.0,
    }
    .clamp(0.0, 1.0);
    if w <= 0.0 {
        return ctrl;
    }
    aim.pull = w;
    // Blend loads, not sticks: the flight model's own mapping says what the
    // player's pull asks for, and the attack asks for a load outright.
    let (e, v) = (b.path(), b.tele.airspeed);
    let mine = b.load_for(&ctrl, e, v);
    let theirs = b.load_for(&auto, e, v);
    let mut out = Controls {
        bank: ctrl.bank + (auto.bank - ctrl.bank) * w,
        load: Some(mine + (theirs - mine) * w),
        ..ctrl
    };
    if mode == AimMode::Auto {
        out.talons = ctrl.talons || intent.talons || aim.in_reach;
        out.flap = ctrl.flap.max(auto.flap * w);
        out.tuck = ctrl.tuck.max(auto.tuck * w);
        out.brake = ctrl.brake.max(auto.brake * w);
    }
    out
}

/// Which way to break from a pass by `who`: across the attack and toward
/// the attacker's side, so it has to pull harder than it can. In words,
/// relative to the player's bird.
pub fn break_from(s: &Sortie, who: usize) -> Option<&'static str> {
    let (p, o) = (s.player()?, s.actors.get(who)?);
    let rel = o.bird.pos - p.bird.pos;
    let approach = o.bird.vel - p.bird.vel;
    let side = approach.cross(Vec3::Y);
    let side = if side.length() < 0.1 {
        p.bird.right()
    } else {
        side
    };
    let side = if side.dot(rel) >= 0.0 {
        side
    } else {
        side * -1.0
    };
    Some(if side.dot(p.bird.right()) > 0.0 {
        "BREAK RIGHT"
    } else {
        "BREAK LEFT"
    })
}

/// Hostile birds committed to a pass at the player, most urgent first.
pub fn threats(s: &Sortie) -> Vec<Threat> {
    let Some(p) = s.player() else {
        return Vec::new();
    };
    let b = &p.bird;
    let mut out: Vec<Threat> = s
        .actors
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, a)| {
            a.active()
                && a.team == ENEMY_TEAM
                && a.target == Some(0)
                && matches!(a.tactic, Tactic::Attack | Tactic::Harry)
                && a.role != Role::Prey
        })
        .filter_map(|(i, a)| {
            let rel = a.bird.pos - b.pos;
            let d = rel.length();
            if d > 600.0 {
                return None;
            }
            let dir = rel.normalize_or_zero();
            let closing = (a.bird.vel - b.vel).dot(dir * -1.0);
            Some(Threat {
                who: i,
                seconds: (closing > 2.0).then_some(d / closing),
                side: side_of(b, dir),
            })
        })
        .collect();
    out.sort_by(|x, y| {
        x.seconds
            .unwrap_or(99.0)
            .total_cmp(&y.seconds.unwrap_or(99.0))
    });
    out
}
