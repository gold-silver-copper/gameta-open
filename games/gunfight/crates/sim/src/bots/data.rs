//! The bots' data: their minds' shared timings (`minds.ron`), the
//! archetypes (`archetypes.ron`: kit, pace, the ranges they fight at),
//! and the kits (`kits.ron`: the gun each carries). Each validated as it
//! loads.

use serde::Deserialize;

use crate::{
    content::{
        Content,
        plan::{Span, Weighted},
    },
    intent::Pace,
};

/// `minds.ron`.
#[derive(Debug, Clone, Deserialize)]
pub struct Minds {
    /// How long the whole of a foe in view takes to register (s).
    pub notice_s: f32,
    /// The same for a mind expecting a foe: one that knows of one, or is
    /// out looking (s).
    pub alert_notice_s: f32,
    /// How long bringing the gun onto a newly seen foe takes before the
    /// first aimed shot (s), and the sight picture found again between
    /// aimed shots (s).
    pub acquire_s: f32,
    /// The same for one caught idle, its gun down and its mind elsewhere (s).
    pub surprised_acquire_s: f32,
    /// A figure standing up less than this angle (rad) is noticed as much
    /// more slowly as it is smaller.
    pub notice_angle_rad: f32,
    /// A belief goes after this long without news (s).
    pub forget_s: f32,
    /// How long a bot looks around where it expected a foe (s).
    pub look_around_s: f32,
    /// A route is planned again after this long (s).
    pub replan_s: f32,
    /// How far from home an idle bot wanders (m).
    pub wander_m: f32,
    pub idle_look_m: IdleLook,
    /// How far off a heard sound is placed, straight ahead and behind
    /// (rad), smoothly between.
    pub heard_error_rad: HeardError,
    pub tactics: Tactics,
    pub throws: Throws,
    pub nav: crate::nav::Reach,
    pub fair: Fair,
    pub aim: BotAim,
}

/// How far a hostile may shoot the player from: inside what the player's
/// camera shows, less `margin_m` at each edge. `view_half_m` is that view
/// when no screen says so (`gunfight --sim`, 1280 x 800 at play density).
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Fair {
    pub view_half_m: (f32, f32),
    pub margin_m: f32,
}

/// How a bot's aim goes: its first shots at range wide of the mark, the
/// error tightening each shot to its best (rad), recovering if it loses
/// what it fights. The error is `first_rad` past `far_m` (`near_rad` inside
/// `near_m`), times the archetype's `aim`, and wider the faster the target
/// goes. The `tighten` share of it is kept each shot; losing the foe, it is
/// all back in `lost_s`.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct BotAim {
    pub first_rad: f32,
    pub near_rad: f32,
    pub near_m: f32,
    pub far_m: f32,
    pub best_rad: f32,
    pub tighten: f32,
    pub lost_s: f32,
    pub per_mps: f32,
}

impl BotAim {
    /// How far off this bot's next shot goes (rad): `poor` from 1 (its
    /// first) to 0 (settled), at `distance_m`, the target going `speed`.
    pub fn error_rad(&self, poor: f32, distance_m: f32, speed: f32) -> f32 {
        let range = ((distance_m - self.near_m) / (self.far_m - self.near_m)).clamp(0.0, 1.0);
        let first = self.near_rad + (self.first_rad - self.near_rad) * range;
        (self.best_rad + (first - self.best_rad) * poor) * (1.0 + self.per_mps * speed)
    }
}

/// When a bot throws a frag grenade it carries, by the same hand tasks as
/// the player (the quick key, the trigger): at a foe it knows of but
/// cannot see (behind cover, in a room), whose news is fresh.
#[derive(Debug, Clone, Deserialize)]
pub struct Throws {
    /// The nearest and farthest it throws (m).
    pub near_m: f32,
    pub far_m: f32,
    /// No friend within this of where it means it to land (m).
    pub clear_m: f32,
    /// The flight it reckons (the arc the throw takes) must first touch
    /// matter within this of the foe (m): not a wall on the way.
    pub land_m: f32,
    /// News of the foe no older than this (s).
    pub fresh_s: f32,
    /// How often a bot that may throw does (1/s), and the least time
    /// between one bot's throws (s).
    pub rate_per_s: f32,
    pub every_s: f32,
}

/// How far off an idle bot looks (m), by its posture.
#[derive(Debug, Clone, Deserialize)]
pub struct IdleLook {
    pub guard: f32,
    pub ambush: f32,
    pub patrol: f32,
    pub free: f32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct HeardError {
    pub ahead: f32,
    pub behind: f32,
}

impl HeardError {
    /// The error for a sound `off` (rad) from straight ahead.
    pub fn at(&self, off: f32) -> f32 {
        let t = (off.abs() / std::f32::consts::PI).clamp(0.0, 1.0);
        self.ahead + (self.behind - self.ahead) * t
    }
}

fn default_cover_radius_m() -> f32 {
    8.5
}
fn default_flank_penalty() -> u32 {
    45
}
fn default_alert_hold_s() -> f32 {
    35.0
}
fn default_suppress_fresh_s() -> f32 {
    2.5
}
fn default_grenade_flee_m() -> f32 {
    7.5
}
fn default_callout_cooldown_s() -> f32 {
    4.5
}
fn default_cover_bias() -> f32 {
    0.7
}
fn default_flank_bias() -> f32 {
    0.4
}
fn default_suppress_chance() -> f32 {
    0.3
}
fn default_hold_break_s() -> f32 {
    10.0
}

/// How a bot moves about a fight and a search.
#[derive(Debug, Clone, Deserialize)]
pub struct Tactics {
    pub replan_far_m: f32,
    pub waypoint_m: f32,
    pub arrive_m: f32,
    pub retreat_share: f32,
    pub retreat_side: f32,
    pub close_in: f32,
    pub search_near_m: f32,
    pub flank_from_m: f32,
    pub flank_share: f32,
    pub flank_most_m: f32,
    pub sweep_rate: f32,
    pub sweep_rad: f32,
    pub sweep_look_m: f32,
    pub fall_back_m: f32,
    pub pause_s: f32,
    pub pause_more_s: f32,
    pub stuck_mps: f32,
    pub stuck_s: f32,
    /// Fire is held while anyone but the foe stands within this of the
    /// line from the muzzle to the foe (m): a round's spread and a body's
    /// half breadth.
    pub hold_fire_m: f32,
    /// How far ahead of its walk a bot looks for low cover to vault (m).
    pub vault_ahead_m: f32,
    /// How far off news it has not seen sends it looking (m); farther, it
    /// stays where it is, on its guard.
    pub respond_m: f32,
    /// A foe seen this near (m) is kicked away.
    pub shove_m: f32,
    #[serde(default = "default_cover_radius_m")]
    pub cover_radius_m: f32,
    #[serde(default = "default_flank_penalty")]
    pub flank_penalty: u32,
    #[serde(default = "default_alert_hold_s")]
    pub alert_hold_s: f32,
    #[serde(default = "default_suppress_fresh_s")]
    pub suppress_fresh_s: f32,
    #[serde(default = "default_grenade_flee_m")]
    pub grenade_flee_m: f32,
    #[serde(default = "default_callout_cooldown_s")]
    pub callout_cooldown_s: f32,
}

/// An archetype: its kit, its pace, and whether it holds its position (the
/// ranges it fights at are its gun's: `loadout.fight`).
#[derive(Debug, Clone, Deserialize)]
pub struct Archetype {
    pub id: String,
    pub kit: String,
    pub pace: Pace,
    pub holds_position: bool,
    /// How long a fresh wound shakes it off the fight (s): it backs away
    /// from the threat and holds its fire.
    pub shaken_s: f32,
    /// The sight picture found again between its aimed shots (s).
    pub refire_s: f32,
    /// Its first shots' error, times `minds.aim`'s.
    pub aim: f32,
    /// Preference for seeking and holding cover over open engagement (0..=1).
    #[serde(default = "default_cover_bias")]
    pub cover_bias: f32,
    /// Preference for threat-weighted flanking maneuvers (0..=1).
    #[serde(default = "default_flank_bias")]
    pub flank_bias: f32,
    /// Likelihood of firing short suppressive bursts through soft cover (0..=1).
    #[serde(default = "default_suppress_chance")]
    pub suppress_chance: f32,
    /// Seconds of nearby combat without visual before a stationary guard breaks hold.
    #[serde(default = "default_hold_break_s")]
    pub hold_break_s: f32,
}

/// A kit: how a person's loadout is drawn (`loadout::issue`). Its side and
/// its look's name; the range of its tier; its guns, the first in the
/// hands, the rest slung by chance; the tags its clothes are drawn from;
/// the chances of each piece of armour and carrying gear; what it carries;
/// its spare feeds, where not the plan's (`loadout.spare_feeds`).
#[derive(Debug, Clone, Deserialize)]
pub struct Kit {
    pub id: String,
    pub team: crate::body::Team,
    pub look: String,
    pub tier: (f32, f32),
    pub guns: Vec<GunDraw>,
    #[serde(default)]
    pub clothes: Vec<String>,
    #[serde(default)]
    pub armour: ArmourDraw,
    #[serde(default)]
    pub carried: Vec<(crate::content::items::Category, Span)>,
    #[serde(default)]
    pub spare_feeds: Option<Span>,
}

/// A gun a kit draws: one of `classes` by weight, with one of `tags` (none:
/// any), the second and later guns by `chance`.
#[derive(Debug, Clone, Deserialize)]
pub struct GunDraw {
    pub classes: Weighted<crate::content::items::GunClass>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "always")]
    pub chance: f32,
}

fn always() -> f32 {
    1.0
}

/// The chance a kit draws each piece of what it wears over its clothes.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default)]
pub struct ArmourDraw {
    pub rig: f32,
    pub pack: f32,
    pub soft: f32,
    pub carrier: f32,
    pub helmet: f32,
    pub mask: f32,
    pub hat: f32,
    /// Its side's armbands (`loadout.armbands`).
    pub armband: f32,
}

/// What a hostile does when nothing is known of a foe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum PostureKind {
    /// Wander about home, and hunt.
    Free,
    /// Hold its post facing a point.
    Guard,
    /// Walk between home and a point.
    Patrol,
    /// Hold still until it perceives a foe.
    Ambush,
}

impl Minds {
    pub(crate) fn problem(&self) -> Option<String> {
        let t = &self.tactics;
        let positive = [
            ("notice_s", self.notice_s),
            ("alert_notice_s", self.alert_notice_s),
            ("acquire_s", self.acquire_s),
            ("surprised_acquire_s", self.surprised_acquire_s),
            ("notice_angle_rad", self.notice_angle_rad),
            ("forget_s", self.forget_s),
            ("replan_s", self.replan_s),
            ("tactics.waypoint_m", t.waypoint_m),
            ("tactics.arrive_m", t.arrive_m),
            ("tactics.stuck_s", t.stuck_s),
            ("tactics.hold_fire_m", t.hold_fire_m),
            ("tactics.cover_radius_m", t.cover_radius_m),
            ("tactics.alert_hold_s", t.alert_hold_s),
            ("tactics.suppress_fresh_s", t.suppress_fresh_s),
            ("tactics.grenade_flee_m", t.grenade_flee_m),
            ("tactics.callout_cooldown_s", t.callout_cooldown_s),
            ("throws.near_m", self.throws.near_m),
            ("throws.land_m", self.throws.land_m),
            ("throws.fresh_s", self.throws.fresh_s),
            ("throws.rate_per_s", self.throws.rate_per_s),
            ("throws.every_s", self.throws.every_s),
            ("nav.head_m", self.nav.head_m),
            ("nav.pad_m", self.nav.pad_m),
            ("fair.view_half_m.0", self.fair.view_half_m.0),
            ("fair.view_half_m.1", self.fair.view_half_m.1),
            ("aim.first_rad", self.aim.first_rad),
            ("aim.best_rad", self.aim.best_rad),
            ("aim.lost_s", self.aim.lost_s),
        ];
        if let Some((field, _)) = positive.iter().find(|(_, v)| !(v.is_finite() && *v > 0.0)) {
            return Some(format!("{field}: above 0"));
        }
        let a = &self.aim;
        if !(a.near_m < a.far_m && (0.0..1.0).contains(&a.tighten) && self.fair.margin_m >= 0.0) {
            return Some("aim: near_m below far_m, tighten 0 to 1; fair.margin_m from 0".into());
        }
        let w = &self.throws;
        if !(w.near_m < w.far_m && w.far_m.is_finite() && w.clear_m >= 0.0) {
            return Some("throws: near_m below far_m, clear_m at least 0".into());
        }
        let n = &self.nav;
        if !(0.0 <= n.step_m && n.step_m <= n.vault_m && n.vault_m <= n.head_m) {
            return Some("nav: step_m, vault_m, head_m in that order, from 0".into());
        }
        if n.head_m > 3.9 {
            return Some("nav.head_m: at most 3.9 (the grid reads 127 voxels)".into());
        }
        if n.vault_cost == 0 {
            return Some("nav.vault_cost: at least 1".into());
        }
        None
    }
}

/// Every archetype the plan names is in the data, every archetype's kit
/// too, and every kit's guns, parts, magazines and rounds are items that
/// fit together.
pub(crate) fn check(content: &Content) -> Result<(), String> {
    let themes = content.plan.map.themes.values();
    for (name, _) in themes.flat_map(|t| &t.archetypes) {
        let archetype = content
            .archetype(name)
            .ok_or_else(|| format!("people: {name}: no such archetype"))?;
        if !(archetype.shaken_s.is_finite() && archetype.shaken_s >= 0.0) {
            return Err(format!("{name}: shaken_s at least 0"));
        }
    }
    for archetype in &content.archetypes {
        content
            .kit(&archetype.kit)
            .ok_or_else(|| format!("{}: {}: no such kit", archetype.id, archetype.kit))?;
        for (name, v) in [
            ("cover_bias", archetype.cover_bias),
            ("flank_bias", archetype.flank_bias),
            ("suppress_chance", archetype.suppress_chance),
        ] {
            if !(v.is_finite() && (0.0..=1.0).contains(&v)) {
                return Err(format!("{}: {name}: between 0 and 1", archetype.id));
            }
        }
        if !(archetype.hold_break_s.is_finite() && archetype.hold_break_s > 0.0) {
            return Err(format!("{}: hold_break_s: above 0", archetype.id));
        }
    }
    Ok(())
}
