//! The walk every art direction is filmed on: out of the inn, over the
//! bridge, a tiger in the bamboo, night, and a dragon over the temple. The
//! game's own rules play it; only the way, the hour and the weather are
//! given.

use crate::lexicon::Who;
use crate::say;
use crate::world::{ROAD, World};
use seed::num::smoothstep;

/// Seconds of a film.
pub const LONG: f32 = 17.0;
/// Seconds a step takes.
pub const STEP: f32 = 0.2;
/// When the dragon comes.
pub const DRAGON: f32 = 11.4;

/// The sky at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// 0 at noon, 0.5 at dusk, 1 at night.
    pub night: f32,
    /// 0 dry, 1 pouring.
    pub rain: f32,
    /// Seconds since the dragon came, if it has.
    pub dragon: Option<f32>,
}

impl Sky {
    pub fn filmed(now: f32) -> Sky {
        let rain = smoothstep(5.4, 6.4, now) * (1.0 - smoothstep(10.2, 11.4, now));
        Sky {
            night: 0.5 * smoothstep(4.6, 7.0, now) + 0.5 * smoothstep(8.2, 10.8, now),
            rain,
            dragon: (now >= DRAGON).then_some(now - DRAGON),
        }
    }

    /// The hour's name, in both languages.
    pub fn hour(&self) -> (&'static str, &'static str) {
        match self.night {
            n if n < 0.25 => ("午时", "Noon"),
            n if n < 0.75 => ("酉时", "Dusk"),
            _ => ("子时", "Midnight"),
        }
    }

    pub fn weather(&self) -> (&'static str, &'static str) {
        if self.rain > 0.3 {
            ("雨", "rain")
        } else {
            ("晴", "clear")
        }
    }
}

/// Plays the walk by itself.
pub struct Story {
    pub world: World,
    next: f32,
    goal: usize,
    told: usize,
}

const GOALS: [(i32, i32); 4] = [(18, 21), (31, ROAD), (47, ROAD), (66, 21)];

impl Story {
    pub fn new(seed: u64) -> Story {
        Story {
            world: World::new(seed),
            next: 0.9,
            goal: 0,
            told: 0,
        }
    }

    /// Everything up to `now` happens.
    pub fn play(&mut self, now: f32) {
        self.tell(now);
        while self.next <= now {
            let at = self.next;
            let fighting = self.turn(at);
            self.next += if fighting { STEP * 1.9 } else { STEP };
        }
    }

    fn turn(&mut self, at: f32) -> bool {
        let me = self.world.my_place();
        let foe = self.world.actors.iter().find(|a| {
            a.life > 0 && a.who == Who::Tiger && {
                let (dx, dy) = (a.at.0 - me.0, a.at.1 - me.1);
                dx.abs() + dy.abs() == 1
            }
        });
        if let Some((dx, dy)) = foe.map(|a| (a.at.0 - me.0, a.at.1 - me.1)) {
            self.world.go(dx, dy, at);
            return true;
        }
        let Some(goal) = GOALS.get(self.goal) else {
            self.world.go(0, 0, at);
            return false;
        };
        if me == *goal {
            self.goal += 1;
            return self.turn(at);
        }
        let (dx, dy) = self.world.way(*goal).unwrap_or((0, 0));
        self.world.go(dx, dy, at);
        false
    }

    fn tell(&mut self, now: f32) {
        type Told = (f32, fn() -> say::Line);
        const LINES: [Told; 5] = [
            (3.9, || {
                say::arrive(("你走上", "石桥"), ("You step onto the ", "stone bridge"))
            }),
            (5.7, || say::plain("下雨了。", "It starts to rain.")),
            (10.0, || {
                say::plain("天黑了，灯笼亮了。", "Night falls. The lanterns glow.")
            }),
            (11.0, || {
                say::arrive(
                    ("你来到", "山中古寺"),
                    ("You come to the ", "old mountain temple"),
                )
            }),
            (12.0, || say::sight(Who::Dragon, "条")),
        ];
        while let Some((when, line)) = LINES.get(self.told)
            && *when <= now
        {
            self.world.say(*when, line());
            self.told += 1;
        }
    }
}
