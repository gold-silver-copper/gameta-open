//! Free flight's chance meetings: now and then the valley sends something
//! your way (a crow mob, a rival testing your ridge, an osprey with a fish
//! worth taking) and says so. Take it on for renown, or fly on: it leaves on
//! its own after a while. Free flight stays free.

use crate::ai::Tactic;
use crate::campaign::ace_name;
use crate::sortie::{ENEMY_TEAM, NEUTRAL_TEAM, Role, Sortie};
use crate::species::{CROW, OSPREY, PEREGRINE, RAVEN, SKUA};
use glam::{Vec3, vec3};
use seed::Rng;

/// Seconds a meeting stays before it gives up and leaves.
const STAY: f32 = 150.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Mob,
    Rival,
    Pirate,
}

pub struct Encounters {
    rng: Rng,
    /// Seconds until the next meeting.
    next: f32,
    active: Option<Meeting>,
    /// Meetings won this flight.
    pub won: u32,
}

struct Meeting {
    kind: Kind,
    birds: Vec<usize>,
    t: f32,
    stolen_before: u32,
}

/// What a step of the encounters has to tell.
pub enum News {
    /// A meeting begins: the words for the banner.
    Begins(String),
    /// Won: words and renown earned.
    Won(String, u32),
    /// It left without being settled.
    Left(String),
}

impl Encounters {
    pub fn new(seed: u64) -> Encounters {
        Encounters {
            rng: Rng::new(seed ^ 0xE7C0),
            next: 45.0,
            active: None,
            won: 0,
        }
    }

    pub fn step(&mut self, s: &mut Sortie, dt: f32) -> Option<News> {
        let Some(m) = self.active.as_mut() else {
            self.next -= dt;
            if self.next > 0.0 {
                return None;
            }
            return self.begin(s);
        };
        m.t += dt;
        let settled = match m.kind {
            Kind::Pirate => s.stats.stolen > m.stolen_before,
            _ => m.birds.iter().all(|&i| {
                s.actors
                    .get(i)
                    .is_none_or(|a| !a.active() || a.tactic == Tactic::Flee)
            }),
        };
        let gone = m
            .birds
            .iter()
            .all(|&i| s.actors.get(i).is_none_or(|a| !a.active()));
        let news = if settled {
            let (words, renown) = match m.kind {
                Kind::Mob => ("THE MOB IS BROKEN", 8),
                Kind::Rival => ("YOUR RIDGE IS YOURS", 12),
                Kind::Pirate => ("THE FISH IS YOURS", 6),
            };
            self.won += 1;
            Some(News::Won(words.to_string(), renown))
        } else if gone || m.t > STAY {
            for &i in &m.birds {
                if let Some(a) = s.actors.get_mut(i) {
                    a.tactic = Tactic::Flee;
                    a.resolve = 0.0;
                }
            }
            Some(News::Left("THEY HAVE MOVED ON".to_string()))
        } else {
            None
        };
        if news.is_some() {
            self.active = None;
            self.next = self.rng.range(60.0, 120.0);
        }
        news
    }

    fn begin(&mut self, s: &mut Sortie) -> Option<News> {
        let p = s.player()?;
        if !p.active() || p.bird.perched {
            self.next = 10.0;
            return None;
        }
        let (pos, heading) = (p.bird.pos, p.bird.heading());
        let kind = match self.rng.range(0.0, 3.0) as u32 {
            0 => Kind::Mob,
            1 => Kind::Rival,
            _ => Kind::Pirate,
        };
        // Somewhere ahead and to one side, at a height that can be flown.
        let side = if self.rng.unit() < 0.5 { -1.0 } else { 1.0 };
        let ang = heading + side * self.rng.range(0.4, 1.1);
        let dir = vec3(ang.sin(), 0.0, -ang.cos());
        let at = |s: &Sortie, r: f32, up: f32, rng: &mut Rng| -> Vec3 {
            let p = pos + dir * r + vec3(rng.range(-40.0, 40.0), 0.0, rng.range(-40.0, 40.0));
            let floor = s.world.surface(p.x, p.z).max(0.0) + s.world.woodland(p.x, p.z) * 16.0;
            vec3(p.x, (pos.y + up).max(floor + 60.0), p.z)
        };
        let back = ang + std::f32::consts::PI;
        let seed = s.world.seed ^ s.ticks;
        let mut birds = Vec::new();
        let words = match kind {
            Kind::Mob => {
                let (sp, n) = if self.rng.unit() < 0.5 {
                    (CROW, 3)
                } else {
                    (RAVEN, 2)
                };
                for _ in 0..n {
                    let p = at(s, 380.0, 20.0, &mut self.rng);
                    birds.push(s.add(sp, Role::Mobber, ENEMY_TEAM, sp.name, p, back));
                }
                format!(
                    "{} {}S ARE COMING TO MOB YOU. BREAK THEM, OR OUTFLY THEM.",
                    n, sp.name
                )
            }
            Kind::Rival => {
                let sp = if self.rng.unit() < 0.6 {
                    PEREGRINE
                } else {
                    SKUA
                };
                let name = ace_name(seed, 1 + (self.won as usize % 5));
                let p = at(s, 450.0, 80.0, &mut self.rng);
                birds.push(s.add(sp, Role::Rival, ENEMY_TEAM, name, p, back));
                format!(
                    "{name} THE {} IS TESTING YOUR RIDGE. DRIVE IT OFF.",
                    sp.name
                )
            }
            Kind::Pirate => {
                let p = at(s, 300.0, -30.0, &mut self.rng);
                let i = s.add(OSPREY, Role::Carrier, NEUTRAL_TEAM, OSPREY.name, p, ang);
                if let Some(a) = s.actors.get_mut(i) {
                    a.home = p + dir * 1500.0;
                }
                birds.push(i);
                "AN OSPREY IS CARRYING A FISH HOME. PRESS IT HARD AND CATCH WHAT IT DROPS."
                    .to_string()
            }
        };
        for &i in &birds {
            if let Some(a) = s.actors.get_mut(i) {
                a.nerve *= s.tuning.foe_resolve;
                a.resolve = a.nerve;
            }
        }
        if s.lock
            .is_none_or(|l| s.actors.get(l).is_none_or(|a| !a.active()))
        {
            s.lock = birds.first().copied();
        }
        self.active = Some(Meeting {
            kind,
            birds,
            t: 0.0,
            stolen_before: s.stats.stolen,
        });
        Some(News::Begins(words))
    }
}
