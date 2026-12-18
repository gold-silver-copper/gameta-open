//! A bot's mind: what it knows of by its senses (its contacts: who it saw
//! where, where it heard something, how long ago, whether a friend), what
//! it plans (fight, search, look around, fall back, or idle by its
//! posture), and the state its plans keep (a route, a wander, which side
//! it flanks to). Its aim is where it saw its foe; where its rounds go is
//! the body's business.

use std::collections::VecDeque;

use glam::Vec2;

use super::data::{Archetype, Minds};
use crate::{ids::PersonId, intent::Pace, nav::CoverSpot};

/// What a hostile does when nothing is known of a foe, and where.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Posture {
    /// Wander about home, and hunt.
    Free,
    /// Hold its post facing a point.
    Guard { face: Vec2 },
    /// Walk between home and a point.
    Patrol { to: Vec2 },
    /// Hold still until it perceives a foe.
    Ambush,
}

/// Something a bot knows of: a person it saw (who, and whether a friend),
/// or a place it heard a sound at (whose, unknown).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Contact {
    pub person: Option<PersonId>,
    pub friend: bool,
    pub at: Vec2,
    /// How high what was seen of it was (m); none if only heard.
    pub z: Option<f32>,
    /// Since it was last seen, and last heard (s; infinite: never).
    pub seen_s: f32,
    pub heard_s: f32,
    /// It shows now, and has been noticed.
    pub sees: bool,
    /// How far a sighting of it has registered (0 to 1: noticed).
    pub noticing: f32,
}

impl Contact {
    /// Since the last news of it (s).
    pub fn age_s(&self) -> f32 {
        self.seen_s.min(self.heard_s)
    }

    /// Seen or heard at all (a person glimpsed but not yet noticed is not).
    pub fn known(&self) -> bool {
        self.age_s().is_finite()
    }
}

/// What the bot is doing about what it knows.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Plan {
    /// Nothing known: as its posture says.
    Idle,
    /// It sees a foe.
    Fight,
    /// Going to where it believes a foe is.
    Search,
    /// At the place, looking round.
    LookAround { left_s: f32 },
    /// Nothing to fight with: away from the threat.
    FallBack,
}

/// A route over the walking grid.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Route {
    /// The next first.
    pub waypoints: VecDeque<Vec2>,
    pub goal: Vec2,
    pub age_s: f32,
    /// The last search found no way to `goal`: not searched again until
    /// the route is old, the goal moves, or navigation topology changes.
    pub failed: bool,
    /// `Nav::topology_rev` when this route was last computed.
    #[serde(default)]
    pub nav_rev: u32,
}

/// A response can last across plans (e.g. taking cover, then lying in wait).
#[derive(Debug, Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Reaction {
    #[default]
    Normal,
    Panic,
    Flight(Vec2),
    Ambush,
    Surrender,
    Escaped,
}

impl Reaction {
    pub fn resolved(self) -> bool {
        matches!(self, Self::Surrender | Self::Escaped)
    }
}

/// A bot.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Mind {
    /// Whose side it is on: the hostiles', or the player's (a mind playing
    /// the player). Every person not a bot is on the player's.
    pub hostile: bool,
    /// The ranges it fights at (m), its gun's (`loadout.fight`).
    pub engage_m: f32,
    pub ideal_m: f32,
    /// How much longer it holds the trigger of its automatic (s).
    pub burst_left_s: f32,
    pub pace: Pace,
    /// Never leaves its position (a gun position, or a guard at its post).
    pub holds: bool,
    pub posture: Posture,
    pub home: Vec2,
    pub contacts: Vec<Contact>,
    /// The contact it fights or looks for (`choose`).
    chosen: Option<usize>,
    pub plan: Plan,
    pub reaction: Reaction,
    /// Incoming passes, distinct from this bot's outgoing bursts.
    pub pressure_s: f32,
    pub loss_s: f32,
    pub nerve: f32,
    pub(crate) trail: Option<super::trail::Track>,
    /// It sees what it fights.
    pub sees: bool,
    pub route: Route,
    /// Which side it strafes and flanks to (±1).
    pub side: f32,
    pub wander: Option<Vec2>,
    pub pause_s: f32,
    pub stuck_s: f32,
    /// The way it backs off when it found itself stuck, and for how long
    /// yet (s).
    pub back_off: Vec2,
    pub back_off_s: f32,
    /// Where it looks when it has nothing to look at (a unit vector).
    pub look: Vec2,
    /// The trigger was pulled at its last thought (a new pull each shot).
    pub pulled: bool,
    /// Expecting a foe from the start (the mind playing the player).
    pub alert: bool,
    /// Until its gun is on the foe it fights (s), and which foe that is.
    pub settle_s: f32,
    pub on: Option<PersonId>,
    /// How long it is shaken off the fight still (s), what shakes it each
    /// fresh wound, and its body's voxels gone as last counted.
    pub shaken_s: f32,
    pub shakes_s: f32,
    pub gone: u32,
    /// A patrol's leg: out to its point, or back home.
    pub outbound: bool,
    /// Where the grenade it drew is meant to land, and how long until it
    /// may draw another (s).
    pub throw_at: Option<Vec2>,
    pub throw_s: f32,
    /// How unsettled its aim is, 1 (first shot) to 0 (settled), its own
    /// skill (the archetype's `aim`), and where its next shot goes off the
    /// mark (across, up, each a share of the error).
    pub poor: f32,
    pub skill: f32,
    /// The sight picture found again between aimed shots (s).
    pub refire_s: f32,
    /// How long it has seen what it fights without a clear shot (s).
    pub blocked_s: f32,
    pub miss: Vec2,
    /// Current tactical cover spot on `Nav`, and the threat position it covers against.
    pub cover: Option<CoverSpot>,
    pub cover_threat: Vec2,
    /// Remaining alerted time after combat, shots, or vocal callouts (s).
    pub alert_s: f32,
    /// Time spent alerted in combat without direct visual (breaks `holds` at `hold_break_s`).
    pub combat_quiet_s: f32,
    /// Minimum time until this bot may emit another vocal callout (s).
    pub callout_s: f32,
    /// Remaining time in a short wall-bang / suppressive burst (s).
    pub suppress_left_s: f32,
    /// Remaining time sprinting away from a live grenade, and where it is.
    pub flee_grenade_s: f32,
    pub flee_from: Vec2,
    /// Dynamic squad role: true when assigned to flank around cover.
    pub role_flank: bool,
    /// Archetype tactical preferences (0..=1) and hold-break delay (s).
    pub cover_bias: f32,
    pub flank_bias: f32,
    pub suppress_chance: f32,
    pub hold_break_s: f32,
    rng: seed::Rng,
}

impl Mind {
    pub fn new(archetype: &Archetype, posture: Posture, home: Vec2, look: Vec2, seed: u32) -> Self {
        let guard = matches!(posture, Posture::Guard { .. });
        Self {
            hostile: true,
            engage_m: 20.0,
            ideal_m: 12.0,
            burst_left_s: 0.0,
            pace: archetype.pace,
            holds: archetype.holds_position || guard,
            posture,
            home,
            contacts: Vec::new(),
            chosen: None,
            plan: Plan::Idle,
            reaction: Reaction::Normal,
            pressure_s: 0.0,
            loss_s: 0.0,
            nerve: 1.0,
            trail: None,
            sees: false,
            route: Route::default(),
            side: if seed.is_multiple_of(2) { 1.0 } else { -1.0 },
            wander: None,
            pause_s: 0.0,
            stuck_s: 0.0,
            back_off: Vec2::ZERO,
            back_off_s: 0.0,
            look: look.normalize_or(Vec2::X),
            pulled: false,
            alert: false,
            settle_s: 0.0,
            on: None,
            shaken_s: 0.0,
            shakes_s: archetype.shaken_s,
            gone: 0,
            outbound: true,
            throw_at: None,
            throw_s: 0.0,
            poor: 1.0,
            skill: archetype.aim,
            refire_s: archetype.refire_s,
            blocked_s: 0.0,
            miss: Vec2::ZERO,
            cover: None,
            cover_threat: Vec2::ZERO,
            alert_s: 0.0,
            combat_quiet_s: 0.0,
            callout_s: 0.0,
            suppress_left_s: 0.0,
            flee_grenade_s: 0.0,
            flee_from: Vec2::ZERO,
            role_flank: false,
            cover_bias: archetype.cover_bias,
            flank_bias: archetype.flank_bias,
            suppress_chance: archetype.suppress_chance,
            hold_break_s: archetype.hold_break_s,
            rng: seed::Rng::new(u64::from(seed)),
        }
    }

    /// A new shot's miss, off the mark by a share of the error (half to
    /// all of it across, a smaller share up or down).
    pub fn roll_miss(&mut self) {
        let side = if self.roll() < 0.5 { -1.0 } else { 1.0 };
        let across = side * (0.5 + 0.5 * self.roll());
        self.miss = Vec2::new(across, (self.roll() * 2.0 - 1.0) * 0.4);
    }

    /// How long the whole of a foe in view takes it to register (s):
    /// sooner when it expects one.
    fn notice_s(&self, minds: &Minds) -> f32 {
        let expecting = self.alert
            || self.alert_s > 0.0
            || self.contacts.iter().any(|c| c.known() && !c.friend);
        if expecting {
            minds.alert_notice_s
        } else {
            minds.notice_s
        }
    }

    /// What it fights or looks for.
    pub fn belief(&self) -> Option<&Contact> {
        self.contacts.get(self.chosen?)
    }

    /// Uniform in [0, 1): the mind's own choices (where to wander, how a
    /// heard sound is misplaced), never outcomes of matter.
    pub fn roll(&mut self) -> f32 {
        self.rng.unit()
    }

    pub fn unit(&mut self) -> Vec2 {
        Vec2::from_angle(self.rng.bipolar() * std::f32::consts::PI)
    }

    /// Time passes: every contact's news ages by `dt` (s); one with no news
    /// for `forget_s` is forgotten, and one glimpsed whose sighting faded
    /// unregistered.
    pub fn age(&mut self, minds: &Minds, dt: f32) {
        self.alert_s = (self.alert_s - dt).max(0.0);
        self.pressure_s = (self.pressure_s - dt).max(0.0);
        self.loss_s = (self.loss_s - dt).max(0.0);
        self.callout_s = (self.callout_s - dt).max(0.0);
        self.suppress_left_s = (self.suppress_left_s - dt).max(0.0);
        self.flee_grenade_s = (self.flee_grenade_s - dt).max(0.0);
        for c in &mut self.contacts {
            c.seen_s += dt;
            c.heard_s += dt;
        }
        let forget = minds.forget_s;
        self.contacts
            .retain(|c| c.age_s() <= forget || !c.known() && c.noticing > 0.0);
        self.chosen = None;
    }

    /// The bot's eyes asked of `person` (a friend, if `friend`) over the
    /// last `elapsed` (s): `glimpse`, the share of it seen and where (none:
    /// nothing of it shows). The whole of a person registers in
    /// `notice_s`, a part in as much longer as less shows; once noticed,
    /// it is seen as long as any of it shows, and out of sight the
    /// sighting fades as fast. A sound placed near it (`spread`) was its
    /// own.
    pub fn sighted(
        &mut self,
        (minds, spread): (&Minds, &dyn Fn(&Contact) -> f32),
        (person, friend): (PersonId, bool),
        glimpse: Option<(f32, glam::Vec3)>,
        elapsed: f32,
    ) {
        let share = glimpse.map_or(0.0, |(s, _)| s);
        let i = match self.contacts.iter().position(|c| c.person == Some(person)) {
            Some(i) => i,
            None if share > 0.0 => {
                let at = glimpse.map_or(Vec2::ZERO, |(_, p)| p.truncate());
                let never = f32::INFINITY;
                self.contacts.push(Contact {
                    person: Some(person),
                    friend,
                    at,
                    z: None,
                    seen_s: never,
                    heard_s: never,
                    sees: false,
                    noticing: 0.0,
                });
                self.contacts.len() - 1
            }
            None => return,
        };
        let rate = elapsed / self.notice_s(minds);
        let Some(c) = self.contacts.get_mut(i) else {
            return;
        };

        c.noticing = if share <= 0.0 {
            (c.noticing - rate).max(0.0)
        } else if c.noticing >= 1.0 {
            1.0
        } else {
            (c.noticing + share * rate).min(1.0)
        };
        c.sees = share > 0.0 && c.noticing >= 1.0;
        let Some((_, p)) = glimpse.filter(|_| c.sees) else {
            return;
        };
        (c.at, c.z, c.seen_s) = (p.truncate(), Some(p.z), 0.0);
        let seen = *c;
        // A place heard near where it is now seen was its own sound.
        self.contacts
            .retain(|o| o.person.is_some() || o.friend || o.at.distance(seen.at) > spread(o));
    }

    /// `person` seen lying dead: no longer fought or looked for.
    pub fn seen_dead(&mut self, person: PersonId) {
        self.contacts.retain(|c| c.person != Some(person));
    }

    /// Its eyes left off `person` (out of their view): it is not seen, and
    /// an unregistered sighting fades over `dt` (s).
    pub fn unseen(&mut self, minds: &Minds, person: PersonId, dt: f32) {
        if let Some(c) = self.contacts.iter_mut().find(|c| c.person == Some(person)) {
            c.sees = false;
            c.noticing = (c.noticing - dt / minds.notice_s).max(0.0);
        }
    }

    /// Something heard seeming to come from `at`: news of the contact
    /// nearest it within its spread (`spread`: how far off the ears place
    /// it, and how far that contact could have walked since), a friend's
    /// too; or a new one, unknown, if what made it is where it is
    /// (`maker`: a shot, a footfall) or the bot knows of no foe (a round's
    /// strike: someone is about).
    pub fn news(&mut self, at: Vec2, spread: &dyn Fn(&Contact) -> f32, maker: bool) {
        let near = self
            .contacts
            .iter_mut()
            .filter(|c| c.known() && c.at.distance(at) <= spread(c))
            .min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
        if let Some(c) = near {
            c.heard_s = 0.0;
            if !c.sees {
                (c.at, c.z) = (at, None);
            }
            return;
        }
        if maker || !self.contacts.iter().any(|c| c.known() && !c.friend) {
            let never = f32::INFINITY;
            self.contacts.push(Contact {
                person: None,
                friend: false,
                at,
                z: None,
                seen_s: never,
                heard_s: 0.0,
                sees: false,
                noticing: 0.0,
            });
        }
    }

    /// What it fights or looks for, from where it is (`at`): among the
    /// foes it knows of, the nearest it sees and may fairly shoot (`fair`);
    /// else the one it last had news of (the nearer of two as recent).
    pub fn choose(&mut self, at: Vec2, fair: impl Fn(&Contact) -> bool) {
        self.chosen = self
            .contacts
            .iter()
            .enumerate()
            .filter(|(_, c)| c.known() && !c.friend)
            .min_by(|(_, a), (_, b)| {
                let (da, db) = (a.at.distance_squared(at), b.at.distance_squared(at));
                let ok = |c: &Contact| c.sees && fair(c);
                ok(b)
                    .cmp(&ok(a))
                    .then(b.sees.cmp(&a.sees))
                    .then(if a.sees {
                        da.total_cmp(&db)
                    } else {
                        a.age_s().total_cmp(&b.age_s())
                    })
                    .then(da.total_cmp(&db))
            })
            .map(|(i, _)| i);
        self.sees = self.belief().is_some_and(|c| c.sees);
    }

    /// The plan from what it knows, and whether it can fight. Looked round
    /// where it expected a foe and found nothing, it lets that contact go.
    pub fn replan(&mut self, helpless: bool, dt: f32) {
        let known = self.chosen.is_some();
        self.plan = match self.plan {
            _ if helpless && known => Plan::FallBack,
            _ if helpless => Plan::Idle,
            _ if self.sees => Plan::Fight,
            Plan::LookAround { left_s } if left_s > 0.0 => Plan::LookAround {
                left_s: left_s - dt,
            },
            Plan::LookAround { .. } => {
                if let Some(i) = self.chosen.take().filter(|i| *i < self.contacts.len()) {
                    self.contacts.remove(i);
                }
                Plan::Idle
            }
            _ if known => Plan::Search,
            _ => Plan::Idle,
        };
    }
}
