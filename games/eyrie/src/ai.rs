//! The other birds' brains: rules, and labelled as rules. They know only what
//! they have seen or heard (see `Sortie::can_see`; a bird out of sight is
//! searched for where it was last seen), think ten times a second, and fly
//! with the same body and the same controls as the player: a direction they
//! want to go, how hard to turn, how much to flap, tuck or brake, and when to
//! open the talons. Nothing they do is free: a rival that stoops spends its
//! height, and one that turns hard bleeds speed.
//!
//! Two things are learned. A rival attacking the player aims at the point the
//! rivals' mind expects the player to be (see mind.rs), and prey flee that
//! point; against other birds they use straight-line prediction. Named aces
//! also carry an aim evolved against a recording of the player (see aces.rs).

use crate::brain::Brain;
use crate::flight::{Bird, Controls};
use crate::flock::closest_on_segment;
use crate::mind::HORIZON;
use crate::sortie::{Actor, ENEMY_TEAM, Goal, Role, Sortie};
use crate::world::World;
use glam::{Vec3, vec3};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tactic {
    Patrol,
    Soar,
    Attack,
    Extend,
    Evade,
    Flee,
    Carry,
    Wander,
    Escort,
    Climb,
    Search,
    Locked,
    Raid,
    Lurk,
    Harry,
}

impl Tactic {
    pub fn label(self) -> &'static str {
        match self {
            Tactic::Patrol => "PATROLLING",
            Tactic::Soar => "SOARING",
            Tactic::Attack => "ATTACKING",
            Tactic::Extend => "EXTENDING",
            Tactic::Evade => "BREAKING",
            Tactic::Flee => "FLEEING",
            Tactic::Carry => "CARRYING",
            Tactic::Wander => "FEEDING",
            Tactic::Escort => "WITH YOU",
            Tactic::Climb => "CLIMBING",
            Tactic::Search => "SEARCHING",
            Tactic::Locked => "TALONS LOCKED",
            Tactic::Raid => "RAIDING THE NEST",
            Tactic::Lurk => "WAITING LOW",
            Tactic::Harry => "ON THE TAIL",
        }
    }
}

/// What a brain wants until it next thinks.
#[derive(Clone, Copy, Debug)]
pub struct Intent {
    pub dir: Vec3,
    /// Turn rate per radian of heading error, 1/s.
    pub gain: f32,
    pub flap: f32,
    pub burst: bool,
    pub tuck: f32,
    pub brake: f32,
    pub talons: bool,
    pub tactic: Tactic,
    pub target: Option<usize>,
    /// A carrier gives up its catch.
    pub drop: bool,
    pub pressure: f32,
    /// Close in a pass: think every tick, not ten times a second.
    pub urgent: bool,
    /// Proportional navigation: a wanted acceleration across the path,
    /// used instead of `dir` in the last seconds of a pass.
    pub guide: Option<Vec3>,
}

impl Default for Intent {
    fn default() -> Intent {
        Intent {
            dir: vec3(0.0, 0.0, -1.0),
            gain: 1.0,
            flap: 0.0,
            burst: false,
            tuck: 0.0,
            brake: 0.0,
            talons: false,
            tactic: Tactic::Patrol,
            target: None,
            drop: false,
            pressure: 0.0,
            urgent: false,
            guide: None,
        }
    }
}

fn flat(v: Vec3) -> Vec3 {
    let f = vec3(v.x, 0.0, v.z);
    if f.length() > 1e-3 {
        f.normalize_or_zero()
    } else {
        vec3(0.0, 0.0, -1.0)
    }
}

/// What the attacker expects `who` to do beyond a straight line, over `t`
/// seconds: the mind's learned residual for the player, nothing for others.
fn residual(s: &Sortie, who: usize, t: f32) -> Vec3 {
    let learned = (who == 0).then_some(s.ghost).flatten();
    match (learned, s.actors.get(who)) {
        (Some(ghost), Some(a)) => {
            (ghost - (a.bird.pos + a.bird.vel * HORIZON)) * (t / HORIZON).min(1.5)
        }
        _ => vec3(0.0, 0.0, 0.0),
    }
}

/// Where `who` will be in `t` seconds, as the attacker can best guess.
fn predict(s: &Sortie, who: usize, t: f32) -> Option<Vec3> {
    let a = s.actors.get(who)?;
    Some(a.bird.pos + a.bird.vel * t + residual(s, who, t))
}

/// The most urgent hostile bird closing on `me`: (index, seconds to contact, distance).
fn threat(s: &Sortie, i: usize) -> Option<(usize, f32, f32)> {
    let me = s.actors.get(i)?;
    s.actors
        .iter()
        .enumerate()
        .filter(|(j, o)| *j != i && o.active() && Sortie::hostile(o, me))
        .filter(|(j, _)| s.can_see(i, *j))
        .filter_map(|(j, o)| {
            let rel = me.bird.pos - o.bird.pos;
            let d = rel.length().max(0.1);
            let closing = (o.bird.vel - me.bird.vel).dot(rel * (1.0 / d));
            let committed = j == 0 || matches!(o.tactic, Tactic::Attack);
            // Tailed closely by an attacker: as urgent as being closed on.
            let tailed = committed && d < 40.0 && o.target == Some(i);
            if tailed && closing <= 3.0 {
                return Some((j, 1.0, d));
            }
            (closing > 3.0 && d < 120.0 && committed).then_some((j, d / closing, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// How steeply to climb: nose up only with airspeed in hand, so a climb
/// happens at climbing speed and not hanging on the stall.
fn climb_nose(b: &Bird) -> f32 {
    if b.tele.airspeed > b.sp.v_best {
        0.45
    } else {
        0.1
    }
}

fn circle(me: &Bird, centre: Vec3, radius: f32) -> Vec3 {
    let rel = vec3(me.pos.x - centre.x, 0.0, me.pos.z - centre.z);
    let r = rel.length().max(1.0);
    let out = rel * (1.0 / r);
    let tangent = Vec3::Y.cross(out);
    (tangent + out * ((radius - r) / radius).clamp(-1.0, 1.0)).normalize_or_zero()
}

fn soar(s: &Sortie, me: &Actor, out: &mut Intent) {
    let b = &me.bird;
    match s.world.nearest_thermal(b.pos) {
        Some((c, w))
            if (c - b.pos).length() < 700.0
                && w > 0.6
                && b.pos.y < crate::world::CLOUD_BASE - 60.0 =>
        {
            let d = (c - b.pos).length();
            out.dir = if d > 90.0 {
                (c - b.pos).normalize_or_zero()
            } else {
                circle(b, c, 35.0)
            };
            out.gain = 1.4;
            out.flap = if b.tele.airspeed < b.polar.v_stall * 1.25 {
                0.6
            } else {
                0.0
            };
        }
        _ => {
            out.dir = circle(b, me.home, 160.0);
            out.gain = 0.8;
            out.flap = if b.pos.y < me.home.y - 20.0 { 0.7 } else { 0.0 };
        }
    }
}

/// One thought for actor `i`.
pub fn think(s: &Sortie, i: usize) -> Intent {
    let Some(me) = s.actors.get(i) else {
        return Intent::default();
    };
    let b = &me.bird;
    let mut out = Intent {
        tactic: me.tactic,
        target: me.target,
        pressure: me.pressure,
        ..Intent::default()
    };
    out.dir = b.path();
    let danger = threat(s, i);
    let raptor = b.sp.fingers == 0 || b.sp.mass > 1.3 || matches!(me.role, Role::Rival);

    // Locked in a grapple: hold while the ground allows and the nerve lasts.
    if b.grip.is_some() {
        let fall = b.vel.length();
        let room = 45.0 + me.rng_mark * 60.0 + fall * fall / crate::world::G;
        out.tactic = Tactic::Locked;
        out.talons = me.resolve > 12.0 && b.tele.agl > room;
        out.flap = 0.2;
        return out;
    }

    // A practice lure holds its course, feet out.
    if me.role == Role::Lure {
        let phase = s.time * 0.09 + i as f32;
        let ahead = me.home + vec3(phase.cos() * 170.0, 0.0, phase.sin() * 170.0);
        out.dir = (ahead - b.pos).normalize_or_zero();
        out.flap = if b.pos.y < me.home.y { 1.0 } else { 0.3 };
        out.gain = 0.8;
        out.talons = true;
        out.tactic = Tactic::Wander;
        return out;
    }

    // Breaking off: fly out of the area.
    if me.tactic == Tactic::Flee || (me.resolve <= 0.0 && me.role != Role::Prey) {
        out.tactic = Tactic::Flee;
        out.dir = (flat(b.pos - s.centre) + Vec3::Y * 0.12).normalize_or_zero();
        out.flap = 1.0;
        out.burst = true;
        return out;
    }

    match me.role {
        Role::Prey => {
            // Silent wings in low light are noticed late, if at all.
            let hushed = danger.is_some_and(|(j, _, _)| {
                s.dusk > 0.5 && s.actors.get(j).is_some_and(|o| o.bird.sp.silent)
            });
            let (react_t, react_d) = if hushed { (0.3, 6.0) } else { (0.7, 14.0) };
            if let Some((j, t, d)) = danger
                && (t < react_t || d < react_d)
            {
                let o = s
                    .actors
                    .get(j)
                    .map(|o| (o.bird.pos, predict(s, j, HORIZON).unwrap_or(o.bird.pos)));
                if let Some((op, ghost)) = o {
                    let q = closest_on_segment(b.pos, op, ghost);
                    let away = flat(b.pos - q);
                    let jink = Vec3::Y.cross(away)
                        * if (s.time * 1.4 + i as f32).sin() > 0.0 {
                            1.0
                        } else {
                            -1.0
                        };
                    out.dir =
                        (away + jink * 0.8 + Vec3::Y * if b.tele.agl < 25.0 { 0.4 } else { -0.2 })
                            .normalize_or_zero();
                }
                out.gain = 2.4;
                out.flap = 1.0;
                out.burst = true;
                out.tactic = Tactic::Evade;
            } else {
                // At dusk the flock is circling the roost, close and slow.
                let (rate, radius) = if s.dusk > 0.5 {
                    (0.11, 45.0)
                } else {
                    (0.05, 160.0)
                };
                let phase = s.time * rate + i as f32 * 1.7;
                let target = me.home + vec3(phase.cos() * radius, 0.0, phase.sin() * radius);
                let ground = s.world.surface(target.x, target.z);
                let want = vec3(target.x, ground + 90.0, target.z);
                out.dir = (want - b.pos).normalize_or_zero();
                out.flap = if b.pos.y < want.y { 0.8 } else { 0.25 };
                if s.dusk > 0.5 {
                    out.flap *= 0.5;
                }
                out.gain = 1.0;
                out.tactic = Tactic::Wander;
            }
            return out;
        }
        Role::Carrier => {
            let mut pressure = (me.pressure - 0.012).max(0.0);
            for (j, o) in s.actors.iter().enumerate() {
                if j == i || !o.active() || !Sortie::hostile(o, me) {
                    continue;
                }
                let d = (o.bird.pos - b.pos).length();
                if d < 35.0 {
                    pressure +=
                        0.035 * (35.0 - d) / 35.0 * if o.bird.talons > 0.5 { 2.0 } else { 1.0 };
                }
            }
            out.pressure = pressure;
            out.drop = me.carrying.is_some() && pressure > 1.0;
            let ground = s.world.surface(me.home.x, me.home.z);
            let want = vec3(me.home.x, ground.max(0.0) + 130.0, me.home.z);
            out.dir = (want - b.pos).normalize_or_zero();
            out.flap = 0.7;
            out.gain = 0.8;
            out.tactic = Tactic::Carry;
            if let Some((j, t, _)) = danger
                && t < 1.5
            {
                evade(s, i, j, t, false, &mut out);
            }
            return out;
        }
        Role::Raider => {
            raid(s, i, me, danger, &mut out);
            return out;
        }
        Role::Ambusher if !me.sprung && !sprung(s, i, me) => {
            // Low over cover, slow, wings quiet: waiting.
            out.dir = circle(b, me.home, 40.0);
            let ground = s.world.surface(b.pos.x, b.pos.z);
            out.dir = (out.dir + Vec3::Y * ((ground + 28.0 - b.pos.y) / 40.0).clamp(-0.4, 0.4))
                .normalize_or_zero();
            out.gain = 1.0;
            out.flap = if b.tele.airspeed < b.polar.v_stall * 1.3 || b.tele.agl < 18.0 {
                0.8
            } else {
                0.1
            };
            out.tactic = Tactic::Lurk;
            if let Some((j, t, _)) = danger
                && t < 1.2
            {
                evade(s, i, j, t, true, &mut out);
            }
            return out;
        }
        Role::Soarer => {
            soar(s, me, &mut out);
            out.tactic = Tactic::Soar;
            if let Some((j, t, _)) = danger
                && t < 1.5
            {
                evade(s, i, j, t, false, &mut out);
            }
            return out;
        }
        _ => {}
    }

    // Under attack: break into the attacker, feet out if built for it.
    if let Some((j, t, _)) = danger
        && (t < 1.1 || (t < 1.8 && me.tactic != Tactic::Attack))
    {
        evade(s, i, j, t, raptor, &mut out);
        return out;
    }

    // Wingmates fly with the player until called, or until something
    // commits to a pass at the player: then they go for it.
    let cover = (me.role == Role::Wingmate && me.called <= 0.0)
        .then(|| covering(s, i))
        .flatten();
    if me.role == Role::Wingmate && me.called <= 0.0 && cover.is_none() {
        if let Some(p) = s.actors.first() {
            let pb = &p.bird;
            let slot =
                pb.pos - pb.path() * 10.0 + pb.right() * (8.0 + i as f32 * 4.0) + Vec3::Y * 2.0;
            let to = slot + pb.vel * 1.0 - b.pos;
            out.dir = to.normalize_or_zero();
            out.gain = 1.5;
            out.flap = if (slot - b.pos).dot(pb.path()) > 0.0 || b.tele.airspeed < pb.tele.airspeed
            {
                0.8
            } else {
                0.0
            };
            out.tactic = Tactic::Escort;
        }
        return out;
    }

    // The quarry is what this bird has seen: nothing in sight, nothing to
    // chase. A called wingmate has been told, and keeps its orders.
    let told = me.target.filter(|_| me.called > 0.0).or(cover);
    let sighting = me.sighting;
    let target = told.or(sighting.map(|m| m.who)).filter(|&t| {
        s.actors
            .get(t)
            .is_some_and(|a| a.active() && Sortie::hostile(me, a))
    });
    out.target = target;
    let Some(t) = target else {
        soar(s, me, &mut out);
        out.tactic = Tactic::Patrol;
        return out;
    };
    // Seen a moment ago but not now: go and look where it was heading.
    if told.is_none()
        && let Some(m) = sighting
        && m.age > 0.0
    {
        let guess = m.pos + m.vel * m.age.min(3.0);
        out.dir = (flat(guess - b.pos) + Vec3::Y * climb_nose(b)).normalize_or_zero();
        out.gain = 1.2;
        out.flap = 0.8;
        out.tactic = Tactic::Search;
        return out;
    }
    let Some(tb) = s.actors.get(t).map(|a| a.bird.clone()) else {
        return out;
    };
    let rel = tb.pos - b.pos;
    let dist = rel.length().max(0.1);

    // Extending after a pass: away and up, to come round again with height.
    if me.tactic == Tactic::Extend && me.tactic_t < if me.role == Role::Mobber { 2.2 } else { 3.2 }
    {
        out.dir = (flat(-rel) + Vec3::Y * climb_nose(b)).normalize_or_zero();
        out.flap = 1.0;
        out.gain = 1.8;
        out.tactic = Tactic::Extend;
        return out;
    }
    let passed = me.cooldown > 0.0 || (dist < 10.0 && (b.vel - tb.vel).dot(rel) < 0.0);
    if me.tactic == Tactic::Attack && passed {
        out.tactic = Tactic::Extend;
        out.dir = (flat(-rel) + Vec3::Y * climb_nose(b)).normalize_or_zero();
        out.flap = 1.0;
        return out;
    }

    // A kite turn-fights: it sits on its quarry's tail, where the quarry's
    // nerve wears away, and reaches with its feet only when right there.
    // Shake it with a hard reversal or by out-climbing it.
    if b.sp.name == crate::species::RED_KITE.name && me.role == Role::Rival && dist < 160.0 {
        let slot = tb.pos - tb.path() * 12.0 + Vec3::Y * 3.0 + tb.vel * 0.4;
        let to = slot - b.pos;
        let ahead = to.dot(b.path());
        out.dir = to.normalize_or_zero();
        out.gain = 2.6;
        out.flap = if ahead > 4.0 || b.tele.airspeed < tb.tele.airspeed {
            1.0
        } else {
            0.2
        };
        out.brake = if ahead < -2.0 { 0.6 } else { 0.0 };
        out.talons = dist < 9.0 && rel.normalize_or_zero().dot(b.path()) > 0.8;
        out.tactic = Tactic::Harry;
        out.urgent = dist < 30.0;
        return out;
    }

    // Boom and zoom: commit to a pass only from above; otherwise climb to
    // a perch above and behind the target, in a thermal if one is near.
    let above = b.pos.y - tb.pos.y;
    let horiz = vec3(rel.x, 0.0, rel.z).length();
    let need = if me.role == Role::Mobber { -15.0 } else { -8.0 } + me.rng_mark * 20.0;
    let closing_now = (tb.vel - b.vel).dot(rel * (-1.0 / dist));
    let closing = closing_now.max(4.0);
    let t_go = (dist / closing).min(4.0);
    // A pass that stops closing, or that the target climbs away from, is over.
    let stale = me.tactic_t > 5.0 && closing_now < 1.5;
    if me.tactic == Tactic::Attack && stale {
        // The pass has failed: pull away and up, and come again.
        out.tactic = Tactic::Extend;
        out.dir = (flat(-rel) + Vec3::Y * climb_nose(b)).normalize_or_zero();
        out.flap = 1.0;
        return out;
    }
    let committed =
        me.tactic == Tactic::Attack && dist < 450.0 && (above > -15.0 || me.tactic_t < 5.0);
    // Height is worth waiting for, but not all afternoon: a bird that has
    // climbed for a while comes anyway with what it has.
    let impatient = me.tactic == Tactic::Climb && me.tactic_t > 7.0 + me.rng_mark * 5.0;
    let in_front = dist < 60.0 && closing_now > 3.0 && rel.normalize_or_zero().dot(b.path()) > 0.7;
    // An ambusher that has sprung does not stop to climb: it is now or never.
    let advantage = ((above > need || b.energy_height() - tb.energy_height() > need + 15.0)
        && horiz < 280.0)
        || in_front
        || (me.role == Role::Ambusher && dist < 260.0)
        // Covering the player is no time to climb for a perch.
        || cover.is_some();
    if !committed && !advantage && !impatient {
        out.tactic = Tactic::Climb;
        match s.world.nearest_thermal(b.pos) {
            Some((c, w)) if (c - b.pos).length() < 260.0 && w > 0.7 && dist < 600.0 => {
                out.dir = if (c - b.pos).length() > 80.0 {
                    (c - b.pos).normalize_or_zero()
                } else {
                    circle(b, c, 32.0)
                };
                out.gain = 1.4;
                out.flap = if b.tele.airspeed < b.polar.v_stall * 1.3 {
                    0.8
                } else {
                    0.0
                };
            }
            _ => {
                let perch = tb.pos - flat(tb.vel) * 70.0 + Vec3::Y * (need + 25.0);
                let to = perch - b.pos;
                out.dir = (flat(to) + Vec3::Y * climb_nose(b)).normalize_or_zero();
                out.gain = 1.2;
                out.flap = 1.0;
            }
        }
        return out;
    }

    // Falcons hunt in pairs: while one is on its pass, the other climbs to
    // the far side of the quarry, so a break away from the first turns
    // into the second.
    if me.role == Role::Rival && me.tactic != Tactic::Attack {
        let partner = s.actors.iter().enumerate().find(|(j, a)| {
            *j != i
                && a.role == Role::Rival
                && a.team == me.team
                && a.active()
                && a.tactic == Tactic::Attack
                && a.target == Some(t)
                && (a.bird.pos - tb.pos).length() < dist
        });
        if let Some((_, a)) = partner
            && dist < 300.0
        {
            let far = flat(tb.pos - a.bird.pos);
            let perch = tb.pos + far * 90.0 + Vec3::Y * 35.0;
            out.tactic = Tactic::Climb;
            out.dir = (perch - b.pos).normalize_or_zero();
            out.gain = 1.4;
            out.flap = if b.pos.y < perch.y { 1.0 } else { 0.3 };
            return out;
        }
    }

    // Corvids take it in turns: one committed bird at a time, the others
    // hold off and come round when it has passed.
    if me.role == Role::Mobber && me.tactic != Tactic::Attack {
        let other_on_it = s.actors.iter().enumerate().any(|(j, a)| {
            j != i
                && a.role == Role::Mobber
                && a.active()
                && a.tactic == Tactic::Attack
                && a.target == Some(t)
                && (a.bird.pos - tb.pos).length() < dist
        });
        if other_on_it && dist < 140.0 {
            out.tactic = Tactic::Climb;
            out.dir = (flat(-rel) * 0.3 + Vec3::Y * climb_nose(b) + b.path()).normalize_or_zero();
            out.gain = 1.2;
            out.flap = 0.8;
            return out;
        }
    }

    // The pass: aim where the target will be.
    let learned = residual(s, t, t_go.min(3.0));
    let prey_bank = tb.tele.bank;
    // Against the player, the difficulty decides how true the aim is: a
    // less skilled pass wanders across the line and steers softer.
    let skill = if t == 0 && me.team == ENEMY_TEAM {
        s.tuning.foe_skill.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let across = rel.cross(Vec3::Y);
    let wander = if across.length() > 1e-3 {
        across.normalize_or_zero() * ((s.time * 0.7 + i as f32 * 2.3).sin() * (1.0 - skill) * 8.0)
    } else {
        vec3(0.0, 0.0, 0.0)
    };
    let mut pass = attack(
        b,
        tb.pos,
        tb.vel,
        learned + wander,
        prey_bank,
        me.ace.as_deref(),
    );
    // Proportional navigation stops closing below a gain of about 2 (3.2
    // here at full skill): soften it, never past where it still connects.
    pass.guide = pass.guide.map(|g| g * skill.max(0.65));
    pass.target = out.target;
    pass.pressure = out.pressure;
    pass
}

/// A hostile bird committed to a pass at the player that wingmate `i` can
/// see and reach: the nearest to it.
fn covering(s: &Sortie, i: usize) -> Option<usize> {
    let me = s.actors.get(i)?;
    s.actors
        .iter()
        .enumerate()
        .filter(|(j, a)| {
            a.active()
                && Sortie::hostile(me, a)
                && matches!(a.tactic, Tactic::Attack | Tactic::Harry)
                && a.target == Some(0)
                && (a.bird.pos - me.bird.pos).length() < 350.0
                && s.can_see(i, *j)
        })
        .min_by(|x, y| {
            (x.1.bird.pos - me.bird.pos)
                .length()
                .total_cmp(&(y.1.bird.pos - me.bird.pos).length())
        })
        .map(|(j, _)| j)
}

/// An ambusher springs on the player close by, or passing with its back to it.
fn sprung(s: &Sortie, i: usize, me: &Actor) -> bool {
    let Some(p) = s.actors.first() else {
        return false;
    };
    if !p.active() || !Sortie::hostile(me, p) {
        return false;
    }
    let rel = me.bird.pos - p.bird.pos;
    let d = rel.length();
    let unseen = rel.normalize_or_zero().dot(p.bird.path()) < 0.1;
    (d < 45.0 || (d < 200.0 && unseen)) && s.can_see(i, 0)
}

/// A nest raider: to the nest and round it low, dodging what comes at it.
fn raid(s: &Sortie, i: usize, me: &Actor, danger: Option<(usize, f32, f32)>, out: &mut Intent) {
    let b = &me.bird;
    let nest = match s.goal {
        Goal::Defend { nest, .. } => nest,
        _ => me.home,
    };
    let over = nest + Vec3::Y * 20.0;
    let across = vec3(nest.x - b.pos.x, 0.0, nest.z - b.pos.z).length();
    out.tactic = Tactic::Raid;
    out.dir = if across > 70.0 {
        (over - b.pos).normalize_or_zero()
    } else {
        (circle(b, nest, 18.0) + Vec3::Y * ((over.y - b.pos.y) / 30.0).clamp(-0.5, 0.5))
            .normalize_or_zero()
    };
    out.gain = 1.6;
    out.flap = if b.pos.y < over.y || b.tele.airspeed < b.polar.v_stall * 1.3 {
        1.0
    } else {
        0.4
    };
    // Harried hard, it gives the nest up for a while and circles wide.
    if me.shaken > 0.0 {
        out.dir = (circle(b, nest, 120.0) + Vec3::Y * 0.2).normalize_or_zero();
        out.burst = true;
    }
    if let Some((j, t, _)) = danger
        && t < 1.4
    {
        evade(s, i, j, t, false, out);
    }
}

/// Inputs to an ace's aim: the target in the ace's own frame, what the ace
/// has in hand, and how the target is banked.
pub const ACE_LAYOUT: [usize; 3] = [12, 10, 3];

/// The shared attack: a proportional-navigation pass aimed where the target
/// is expected. `learned` is what the attacker expects beyond a straight line;
/// an ace's brain then adjusts the lead and the aim point. Used by the game
/// and by the forge, so an ace evolves the very pass it flies.
pub fn attack(
    b: &Bird,
    tpos: Vec3,
    tvel: Vec3,
    learned: Vec3,
    tbank: f32,
    ace: Option<&Brain>,
) -> Intent {
    let mut out = Intent {
        tactic: Tactic::Attack,
        ..Intent::default()
    };
    let rel = tpos - b.pos;
    let dist = rel.length().max(0.1);
    let rv = tvel - b.vel;
    let los = rel * (1.0 / dist);
    let closing_now = -rv.dot(los);
    let closing = closing_now.max(4.0);
    let mut t_go = (dist / closing).min(4.0);
    let mut extra = learned;
    if let Some(brain) = ace {
        let (frame, input) = ace_view(b, rel, rv, tbank, t_go);
        let o = brain.think(&input);
        let at = |i: usize| o.get(i).copied().filter(|x| x.is_finite()).unwrap_or(0.0);
        t_go *= 1.0 + 0.5 * at(0);
        extra += frame.world([0.0, at(1) * 10.0, at(2) * 10.0]);
    }
    let aim = tpos + tvel * t_go.min(3.0) + extra;
    let to = aim - b.pos;
    out.dir = to.normalize_or_zero();
    out.gain = if dist < 100.0 { 5.0 } else { 3.0 };
    // Guidance needs a real closing speed; slower than that, plain pursuit.
    if dist < 260.0 && closing_now > 6.0 {
        // Zero-effort miss guidance (proportional navigation, N about 3, the
        // law real interceptors and, per Brighton et al. 2017, peregrines
        // use): steer against where the pass would miss the expected point.
        let tg = t_go.max(0.25);
        let zem = rel + rv * tg + extra;
        let perp = zem - los * zem.dot(los);
        out.guide = Some(perp * (3.2 / (tg * tg)));
    }
    let stooper = if b.sp.fingers == 0 && b.sp.mass < 1.0 {
        1.0
    } else {
        0.55
    };
    let steep = -out.dir.y;
    out.tuck = if steep > 0.45 && dist > 60.0 + b.tele.airspeed * 2.0 {
        ((steep - 0.45) * 3.0).clamp(0.0, 1.0) * stooper
    } else {
        0.0
    };
    out.flap = if out.tuck > 0.0 || b.tele.airspeed > b.sp.v_best * 1.6 {
        0.0
    } else {
        1.0
    };
    out.burst = dist < 80.0;
    out.urgent = dist < 70.0;
    // Feet down a full second out: the warning you can read.
    out.talons = (t_go < 1.0 || dist < 12.0) && dist < 45.0;
    // An eagle that means to lock feet has to arrive slowly.
    if b.sp.grip > 0.0 && dist < 60.0 && closing_now > 5.0 {
        out.brake = ((closing_now - 5.0) / 12.0).clamp(0.0, 1.0);
        out.flap = 0.0;
        out.tuck = 0.0;
    }
    out
}

/// The ace's view of a target, in its own path-aligned frame.
fn ace_view(
    b: &Bird,
    rel: Vec3,
    rv: Vec3,
    tbank: f32,
    t_go: f32,
) -> (crate::mind::Basis, [f32; 12]) {
    let frame = crate::mind::Basis::along(b.path());
    let [fx, rx, ux] = frame.local(rel);
    let [fv, rvv, uv] = frame.local(rv);
    let squash = |x: f32| x.clamp(-1.5, 1.5);
    (
        frame,
        [
            squash(fx / 120.0),
            squash(rx / 80.0),
            squash(ux / 80.0),
            squash(fv / 30.0),
            squash(rvv / 30.0),
            squash(uv / 30.0),
            squash(b.tele.airspeed / 30.0),
            squash(b.vel.y / 25.0),
            tbank.sin(),
            tbank.cos(),
            squash(t_go / 4.0),
            b.tele.bank.sin(),
        ],
    )
}

fn evade(s: &Sortie, i: usize, j: usize, t: f32, feet: bool, out: &mut Intent) {
    let (Some(me), Some(o)) = (s.actors.get(i), s.actors.get(j)) else {
        return;
    };
    let rel = o.bird.pos - me.bird.pos;
    let approach = (o.bird.vel - me.bird.vel).normalize_or_zero();
    let mut side = approach.cross(Vec3::Y);
    if side.length() < 0.1 {
        side = me.bird.right();
    }
    let side = side.normalize_or_zero() * if side.dot(rel) >= 0.0 { 1.0 } else { -1.0 };
    // Turn across the attack and toward the attacker's side: it must
    // pull harder than it can at its speed, or overshoot.
    out.dir = (side + rel.normalize_or_zero() * 0.3 + Vec3::Y * 0.1).normalize_or_zero();
    out.gain = 6.0;
    out.flap = 1.0;
    out.burst = true;
    out.tuck = 0.0;
    out.talons = feet && t < 0.5;
    out.tactic = Tactic::Evade;
}

/// Turns an intent into controls, every tick, with the ground in mind.
pub fn controls(b: &Bird, it: &Intent, world: &World) -> Controls {
    let mut dir = it.dir;
    let mut flap = it.flap;
    let mut tuck = it.tuck;
    // Pull out when the arc needs it, not before: R = v^2 / (g (n - 1)),
    // and the depth lost in a dive at angle theta is R (1 - cos theta).
    let v = b.vel.length().max(1.0);
    let sin_dive = (-b.vel.y / v).clamp(0.0, 1.0);
    let radius = v * v / (crate::world::G * (b.sp.g_cap - 1.0).max(1.0));
    let needed = radius * (1.0 - (1.0 - sin_dive * sin_dive).sqrt()) * 1.5;
    let ahead = b.pos + b.vel * 0.9;
    let canopy = world.woodland(ahead.x, ahead.z) * 16.0;
    let floor = world.surface(ahead.x, ahead.z) + 8.0 + canopy;
    let low = b.tele.agl < 10.0 + needed + canopy || ahead.y < floor;
    if low {
        dir = (vec3(dir.x, 0.0, dir.z).normalize_or_zero() + Vec3::Y * 1.2).normalize_or_zero();
        flap = 1.0;
        tuck = 0.0;
    }
    if b.tele.airspeed < b.polar.v_stall * 1.25 {
        flap = 1.0;
        tuck = 0.0;
    }
    let (bank, n) = match it.guide {
        Some(a) if !low => b.steer_accel(a),
        _ => b.steer(dir, it.gain),
    };
    Controls {
        bank: bank.clamp(-1.4, 1.4),
        load: Some(if low { n.max(1.5) } else { n }),
        tuck,
        flap,
        burst: it.burst,
        brake: it.brake,
        talons: it.talons,
        ..Controls::default()
    }
}
