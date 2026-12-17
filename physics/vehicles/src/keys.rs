//! Keys as hands and feet. A key is all or nothing, so a held key moves what it asks for at a
//! hand's pace: the throttle rolls on in a quarter second and shuts in half that, a steering
//! key leans in over a fifth of a second, so a tap is a small correction and a slide can be
//! caught. A stick or trigger is the player's own hand and goes straight through.

use crate::Controls;

/// How fast held keys move what they ask for (share of full per second): on while the ask
/// grows, off while it falls back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pace {
    pub throttle: (f64, f64),
    pub brake: (f64, f64),
    pub steer: (f64, f64),
}

impl Pace {
    /// The pace borrego's bike and buggy are driven at.
    pub const DIRT: Pace = Pace {
        throttle: (4.0, 8.0),
        brake: (6.0, 10.0),
        steer: (5.0, 8.0),
    };
}

/// `now` moved towards `to` over `dt` seconds, at `on` per second while the ask grows and `off`
/// while it falls back.
pub fn ease(now: f64, to: f64, (on, off): (f64, f64), dt: f64) -> f64 {
    let rate = if to.abs() > now.abs() && to * now >= 0.0 {
        on
    } else {
        off
    };
    now + (to - now).clamp(-rate * dt, rate * dt)
}

/// What held keys ask for so far.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Eased {
    pub now: Controls,
}

impl Eased {
    /// The keys' ask `want` (each all or nothing) after `dt` more seconds at `pace`: throttle,
    /// brake and steer eased, the rest as asked.
    pub fn step(&mut self, want: &Controls, pace: &Pace, dt: f64) -> Controls {
        self.now = Controls {
            throttle: ease(self.now.throttle, want.throttle, pace.throttle, dt),
            brake: ease(self.now.brake, want.brake, pace.brake, dt),
            steer: ease(self.now.steer, want.steer, pace.steer, dt),
            lean: want.lean,
            start: want.start,
        };
        self.now
    }
}
