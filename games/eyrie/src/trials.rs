//! Combat trials: a ladder of fights that teaches the war's birds one at a
//! time, from lures that want to be caught to an eagle with two falcons, and
//! the renown they earn: the strength your bird grows into.

use crate::campaign::ace_name;
use crate::flight::Bird;
use crate::sortie::{ENEMY_TEAM, Goal, PREY_TEAM, Role, Sortie};
use crate::species::{self, Species};
use crate::world::World;
use glam::{Vec3, vec3};
use seed::Rng;

/// One rung of the ladder.
pub struct Trial {
    pub title: &'static str,
    pub brief: &'static str,
    /// Dusk, 0..1: owls see and hunt in it, others are half blind.
    dusk: f32,
    goal: Kind,
    foes: &'static [(Species, Role, u8)],
}

#[derive(Clone, Copy)]
enum Kind {
    Hunt(u32),
    DriveOff,
    /// Guard the nest for this many seconds.
    Defend(f32),
}

use species::{CROW, GOLDEN_EAGLE, PEREGRINE, PIGEON, RAVEN, SKUA, TAWNY_OWL};

pub const TRIALS: [Trial; 8] = [
    Trial {
        title: "FIRST BLOOD",
        brief: "Two lures fly a slow circle with their feet out. Steer for the gold diamond (aim assist draws you to it; the pause menu, or G, changes how much), and open your talons with right mouse or F when the pass marker turns gold.",
        dusk: 0.0,
        goal: Kind::Hunt(2),
        foes: &[(PIGEON, Role::Lure, 2)],
    },
    Trial {
        title: "THE CROW",
        brief: "A carrion crow wants your ridge. It is slower than you but turns tighter: come at it from above, fast, and don't follow it into a turn.",
        dusk: 0.0,
        goal: Kind::DriveOff,
        foes: &[(CROW, Role::Mobber, 1)],
    },
    Trial {
        title: "NEST RAID",
        brief: "Crows are after your eggs. Every second one sits over the nest raids it; keep them off for ninety seconds or break them all. They will not fight you, only dodge.",
        dusk: 0.0,
        goal: Kind::Defend(90.0),
        foes: &[(CROW, Role::Raider, 3)],
    },
    Trial {
        title: "TWO RAVENS",
        brief: "Ravens mob in turns: while one passes, the other climbs for the next. Watch for the red wedge and the warning call, break into the attacker, then punish the one that overshoots.",
        dusk: 0.0,
        goal: Kind::DriveOff,
        foes: &[(RAVEN, Role::Mobber, 2)],
    },
    Trial {
        title: "AMBUSH AT DUSK",
        brief: "Two tawny owls wait low by the woods and strike at whatever passes with its back to them. Fly high, keep them in front, and go down for them on your terms.",
        dusk: 0.75,
        goal: Kind::DriveOff,
        foes: &[(TAWNY_OWL, Role::Ambusher, 2)],
    },
    Trial {
        title: "THE PIRATE'S RAID",
        brief: "A skua leads crows onto your nest. The skua will fight you while the crows raid: choose who to break first.",
        dusk: 0.0,
        goal: Kind::Defend(100.0),
        foes: &[(SKUA, Role::Rival, 1), (CROW, Role::Raider, 2)],
    },
    Trial {
        title: "THE RIVAL",
        brief: "A named peregrine and a crow that follows it. The falcon stoops from above at two hundred kilometres an hour: be somewhere else when it arrives.",
        dusk: 0.0,
        goal: Kind::DriveOff,
        foes: &[(PEREGRINE, Role::Rival, 1), (CROW, Role::Mobber, 1)],
    },
    Trial {
        title: "APEX",
        brief: "A golden eagle and two falcons. The eagle wants to lock talons and fall with you; the falcons strike while you are held.",
        dusk: 0.2,
        goal: Kind::DriveOff,
        foes: &[(GOLDEN_EAGLE, Role::Rival, 1), (PEREGRINE, Role::Rival, 2)],
    },
];

/// Builds trial `k` over `world` for the player's bird.
pub fn build(k: usize, world: World, sp: Species, seed: u64) -> Option<Sortie> {
    let t = TRIALS.get(k)?;
    let face = world.ridge_face(world.mouth().x - 400.0);
    let clear = |w: &World, p: Vec3, agl: f32| {
        let floor = w.surface(p.x, p.z) + w.woodland(p.x, p.z) * 16.0 + agl;
        vec3(p.x, p.y.max(floor), p.z)
    };
    let start = clear(&world, vec3(face.x, face.y + 160.0, face.z + 180.0), 100.0);
    let nest = clear(&world, vec3(face.x, face.y + 10.0, face.z + 40.0), 8.0);
    let player = Bird::new(sp, start, 0.0, sp.v_best * 1.25);
    let goal = match t.goal {
        Kind::Hunt(n) => Goal::Hunt(n),
        Kind::DriveOff => Goal::DriveOff,
        Kind::Defend(hold) => Goal::Defend { nest, hold },
    };
    // A nest fight is about the nest: birds driven off fly away from it.
    let centre = if matches!(t.goal, Kind::Defend(_)) {
        nest
    } else {
        start
    };
    let mut s = Sortie::new(world, player, goal, centre);
    s.dusk = t.dusk;
    s.limit = match t.goal {
        Kind::Defend(_) => None,
        _ => Some(300.0),
    };
    let mut rng = Rng::new(seed ^ 0x7121 ^ k as u64);
    let mut named = 0;
    let mut raiders = 0.0;
    for &(fsp, role, n) in t.foes {
        for _ in 0..n {
            // Raiders come up the valley, never from behind the ridge.
            let ang = if role == Role::Raider {
                rng.range(0.4, std::f32::consts::PI - 0.4)
            } else {
                rng.range(0.0, std::f32::consts::TAU)
            };
            let (r, agl) = match role {
                Role::Lure => (rng.range(60.0, 120.0), 70.0),
                // Raiders come one after another, not all at once.
                Role::Raider => {
                    raiders += 1.0;
                    (250.0 + 150.0 * raiders + rng.range(0.0, 40.0), 90.0)
                }
                Role::Ambusher => (rng.range(250.0, 400.0), 30.0),
                _ => (rng.range(220.0, 330.0), rng.range(60.0, 160.0)),
            };
            let centre = if role == Role::Lure { start } else { nest };
            let at = clear(
                &s.world,
                centre + vec3(ang.cos() * r, 0.0, ang.sin() * r),
                agl,
            );
            let at = vec3(at.x, at.y.max(s.world.surface(at.x, at.z) + agl), at.z);
            let (team, name) = match role {
                Role::Lure => (PREY_TEAM, "LURE"),
                Role::Rival => {
                    named += 1;
                    (ENEMY_TEAM, ace_name(seed ^ k as u64, named))
                }
                _ => (ENEMY_TEAM, fsp.name),
            };
            let i = s.add(fsp, role, team, name, at, ang + 1.6);
            if let Some(a) = s.actors.get_mut(i) {
                a.home = match role {
                    Role::Lure | Role::Ambusher => at,
                    _ => nest,
                };
            }
        }
    }
    Some(s)
}

/// Renown a flight earns: blows, breaks and a win.
pub fn renown(s: &Sortie, won: bool) -> u32 {
    let st = &s.stats;
    st.strikes + 2 * st.clean + 3 * st.driven + st.caught + st.evaded + if won { 10 } else { 0 }
}

/// Medals a won fight earns on top: their names and renown.
pub fn medals(s: &Sortie) -> Vec<(&'static str, u32)> {
    let st = &s.stats;
    let fought = st.strikes + st.taken + st.driven + st.evaded > 0;
    let mut out = Vec::new();
    if fought && st.taken == 0 {
        out.push(("UNTOUCHED: NOT ONE BLOW TAKEN", 5));
    }
    if st.clean >= 3 {
        out.push(("TRUE TALONS: THREE CLEAN STRIKES", 4));
    }
    if st.strikes >= 2 && st.clean == st.strikes {
        out.push(("NOTHING WASTED: EVERY STRIKE CLEAN", 3));
    }
    if let Some(limit) = s.limit
        && s.time < limit * 0.4
    {
        out.push(("SWIFT: DONE IN UNDER TWO-FIFTHS OF THE TIME", 3));
    }
    if st.evaded >= 3 {
        out.push(("UNCATCHABLE: THREE PASSES MADE TO MISS", 3));
    }
    out
}

/// What renown has grown your bird into.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Upgrades {
    /// Sharper talons: levels of extra reach.
    pub talons: u8,
    /// A stronger heart: levels of extra burst reserve.
    pub heart: u8,
    /// Denser plumage: levels of less harm taken.
    pub plumage: u8,
}

/// Renown at which each level comes: (talons, heart, plumage).
const STEPS: [(u32, u32, u32); 3] = [(15, 30, 45), (60, 90, 120), (150, 200, 260)];

pub fn upgrades(renown: u32) -> Upgrades {
    let mut u = Upgrades::default();
    for (t, h, p) in STEPS {
        u.talons += u8::from(renown >= t);
        u.heart += u8::from(renown >= h);
        u.plumage += u8::from(renown >= p);
    }
    u
}

impl Upgrades {
    /// What was gained going from `before` to `self`, in words.
    pub fn gained(self, before: Upgrades) -> Vec<String> {
        let mut out = Vec::new();
        if self.talons > before.talons {
            out.push(format!(
                "SHARPER TALONS {}: YOUR STRIKES REACH FURTHER",
                self.talons
            ));
        }
        if self.heart > before.heart {
            out.push(format!(
                "STRONGER HEART {}: MORE BURST TO SPEND",
                self.heart
            ));
        }
        if self.plumage > before.plumage {
            out.push(format!("DENSER PLUMAGE {}: BLOWS HURT LESS", self.plumage));
        }
        out
    }

    /// Grows the player's bird and the sortie's tuning.
    pub fn apply(self, s: &mut Sortie) {
        s.tuning.reach += 0.25 * f32::from(self.talons);
        s.tuning.harm *= 0.9f32.powi(i32::from(self.plumage));
        if let Some(p) = s.actors.first_mut() {
            let more = 1.0 + 0.15 * f32::from(self.heart);
            p.bird.reserve_max *= more;
            p.bird.reserve = p.bird.reserve_max;
        }
    }
}
