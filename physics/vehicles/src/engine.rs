//! An engine with its clutch and gearbox (ported from vectorcraft): the bike's 450 cc single and
//! the buggy's 1000 cc twin each say what they are in a `Spec`.
//!
//! The revs are a state of their own: combustion and pumping losses turn the crank and flywheel,
//! and the clutch couples them to the gearbox. Slipping, the clutch passes as much torque as its
//! plates hold; gripping, crank and wheels turn as one, so the flywheel feels heavier at the
//! wheels by each gear's ratio squared. The clutch is centrifugal, as enduro riders and sand rails
//! fit: its plates close as the revs rise, so opening the throttle slips the vehicle away, and at
//! idle it freewheels. The rider works the lever only to change gear.
//!
//! The engine stalls when its revs fall under `stall` (a crank stopped by the wheels faster than
//! the plates open), or when the vehicle stops it (`stop`): the bike's tip-over switch, or its
//! engine knocked loose in the frame. `start` turns the starter.

use crate::smooth;

/// What an engine and its gearbox are.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    /// Revs: idle, the limiter, and the revs under which a running engine dies.
    pub idle: f64,
    pub limit: f64,
    pub stall: f64,
    /// Torque at the crank (N·m): the peak, and where along the revs it is.
    pub peak_torque: f64,
    pub peak_revs: f64,
    /// Shut throttle, the engine holds back with this much torque per 1000 rpm.
    pub engine_braking: f64,
    /// Crank, flywheel and what turns with them, at crank speed (kg·m²).
    pub crank_inertia: f64,
    /// The most torque the clutch plates pass (N·m at the crank), and the revs between which
    /// they close.
    pub clutch_most: f64,
    pub clutch_closes: (f64, f64),
    /// The gearbox's ratio in each forward gear and in reverse, and the fixed reductions
    /// (primary and chain, or transaxle) multiplied together.
    pub gears: &'static [f64],
    pub reverse: Option<f64>,
    pub drive: f64,
    /// What turns with the driven wheels, at their speed (kg·m²).
    pub wheels_inertia: f64,
    /// Up at these revs, flat out or not; down below these.
    pub shift_up_hard: f64,
    pub shift_up_easy: f64,
    pub shift_down: f64,
    /// Firings in two turns of the crank: one a cylinder.
    pub cylinders: f64,
}

/// How far the idle circuit opens per rpm below idle, and at idle.
const IDLE_OPENING: (f64, f64) = (1.0 / 300.0, 0.1);
/// The lever is in this long for a gear change, easing out over the last of it (s).
const SHIFT_TIME: f64 = 0.14;
const LEVER_RELEASE: f64 = 0.06;
/// The blip opens the throttle wide this many rpm short of the next gear's speed.
const BLIP_SPAN: f64 = 500.0;
/// The starter spins the crank up at this rate (rpm/s) until it fires at idle.
const STARTER: f64 = 4000.0;
const DEAD_FRICTION: f64 = 3.0;
const TO_RPM: f64 = 60.0 / std::f64::consts::TAU;

/// What the engine and gearbox are doing.
#[derive(Debug, Clone, PartialEq)]
pub struct Engine {
    pub spec: &'static Spec,
    /// Revs (rpm).
    pub revs: f64,
    /// 1 and up forwards; 0 in reverse.
    pub gear: usize,
    /// Whether it is firing.
    pub running: bool,
    /// The torque that changed the crank's speed last step (N·m), which the frame feels the
    /// other way.
    pub spinning_up: f64,
    shifting: f64,
    opening: f64,
    /// The wheels' speed last step and the drive's torque on them then.
    last: Option<(f64, f64)>,
    /// The driver changes gear (`shift`); the box does not by itself.
    pub manual: bool,
}

impl Spec {
    fn full_torque(&self, revs: f64) -> f64 {
        let x = (revs - self.peak_revs) / self.peak_revs;
        if revs > self.limit {
            0.0
        } else {
            self.peak_torque * (1.0 - 0.9 * x * x).max(0.0)
        }
    }

    fn crank_torque(&self, revs: f64, throttle: f64, running: bool) -> f64 {
        let open = if running {
            throttle
                .max((self.idle - revs) * IDLE_OPENING.0 + IDLE_OPENING.1)
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        // A dead engine's compression and friction stop it within a second.
        let made = if running {
            self.full_torque(revs) * open
        } else {
            -DEAD_FRICTION
        };
        made - self.engine_braking * revs / 1000.0 * (1.0 - open)
    }

    fn ratio(&self, gear: usize) -> f64 {
        let box_ratio = match gear {
            0 => -self.reverse.unwrap_or(0.0),
            g => self
                .gears
                .get(g - 1)
                .or(self.gears.last())
                .copied()
                .unwrap_or(1.0),
        };
        box_ratio * self.drive
    }
}

impl Engine {
    /// The engine idling in first gear.
    pub fn new(spec: &'static Spec) -> Engine {
        Engine {
            spec,
            revs: spec.idle,
            gear: 1,
            running: true,
            spinning_up: 0.0,
            shifting: 0.0,
            opening: 0.0,
            last: None,
            manual: false,
        }
    }

    /// The driver's own gear change: one up or one down. Down from first is reverse (take it
    /// standing); down in reverse stays in reverse; up from reverse is first.
    pub fn shift(&mut self, up: bool) {
        let gear = match (self.gear, up) {
            (0, true) => 1,
            (0, false) => 0,
            (g, true) => (g + 1).min(self.spec.gears.len()),
            (1, false) if self.spec.reverse.is_some() => 0,
            (g, false) => g.saturating_sub(1).max(1),
        };
        if gear != self.gear {
            self.gear = gear;
            self.shifting = SHIFT_TIME;
        }
    }

    /// Puts the box in the gear for driven wheels turning at `wheel` (rad/s) and the crank at
    /// their speed, clutch home: a rolling start.
    pub fn roll(&mut self, wheel: f64) {
        self.settle_gear(wheel);
        self.revs = (wheel * self.ratio() * TO_RPM).max(self.spec.idle);
        self.last = None;
    }

    /// The box in the gear for driven wheels turning at `wheel` (rad/s), no shift under way.
    fn settle_gear(&mut self, wheel: f64) {
        let top = self.spec.gears.len();
        self.gear = (1..top)
            .find(|&g| wheel * self.spec.ratio(g) * TO_RPM < self.spec.shift_up_easy)
            .unwrap_or(top);
        self.shifting = 0.0;
    }

    /// What the crank makes, as a share of its peak torque; negative when it holds back.
    pub fn load(&self) -> f64 {
        self.spec
            .crank_torque(self.revs, self.opening, self.running)
            / self.spec.peak_torque
    }

    /// How far the throttle really is open.
    pub fn opening(&self) -> f64 {
        self.opening
    }

    /// Whether the limiter has cut the ignition.
    pub fn cut(&self) -> bool {
        self.revs > self.spec.limit
    }

    /// The crank's spin (kg·m²/s), forwards like the wheels'.
    pub fn spin(&self) -> f64 {
        self.spec.crank_inertia * self.revs / TO_RPM
    }

    pub fn reversing(&self) -> bool {
        self.gear == 0
    }

    /// Into reverse, or out of it into first. An engine with no reverse stays forwards.
    pub fn select_reverse(&mut self, reverse: bool) {
        if reverse && self.spec.reverse.is_some() {
            self.gear = 0;
        } else if self.gear == 0 {
            self.gear = 1;
        }
    }

    /// Kills the ignition.
    pub fn stop(&mut self) {
        self.running = false;
    }

    fn ratio(&self) -> f64 {
        self.spec.ratio(self.gear)
    }

    /// Runs for `dt` with the driven wheels turning forwards at `wheel` (rad/s) against the
    /// frame; returns the torque the drive puts on them (N·m). The rider asks for `throttle` but
    /// opens it only by `ease` of that; `start` turns the starter while the engine is dead.
    pub fn drive(&mut self, throttle: f64, ease: f64, wheel: f64, start: bool, dt: f64) -> f64 {
        self.shifting = (self.shifting - dt).max(0.0);
        if self.shifting == 0.0 && self.gear > 0 && !self.manual {
            let locked = wheel * self.ratio() * TO_RPM;
            let up = if throttle > 0.5 {
                self.spec.shift_up_hard
            } else {
                self.spec.shift_up_easy
            };
            if locked > up && self.gear < self.spec.gears.len() {
                self.gear += 1;
                self.shifting = SHIFT_TIME;
            } else if locked < self.spec.shift_down && self.gear > 1 {
                self.gear -= 1;
                self.shifting = SHIFT_TIME;
            }
        }
        let ratio = self.ratio();
        let locked = wheel * ratio * TO_RPM;
        let (throttle, lever) = if self.shifting > 0.0 {
            let blip = ((locked - self.revs) / BLIP_SPAN).clamp(0.0, 1.0);
            (blip, (self.shifting / LEVER_RELEASE).min(1.0))
        } else {
            (throttle * ease, 0.0)
        };
        if !self.running && start {
            // The starter turns the crank with the clutch open; it fires at idle. The frame
            // takes the torque that spun the crank up this step.
            let was = self.revs;
            self.revs = (self.revs + STARTER * dt).min(self.spec.idle);
            self.spinning_up = self.spec.crank_inertia * (self.revs - was) / TO_RPM / dt;
            self.running = self.revs >= self.spec.idle;
            self.last = Some((wheel, 0.0));
            return 0.0;
        }
        let through = self.turn(throttle, lever, wheel, ratio, dt);
        if self.running && self.revs < self.spec.stall {
            self.running = false;
        }
        let torque = through * ratio;
        self.last = Some((wheel, torque));
        torque
    }

    /// With no one aboard the lever is held in and the engine idles; the gearbox is left in the
    /// gear for this speed.
    pub fn coast(&mut self, wheel: f64, dt: f64) {
        self.settle_gear(wheel);
        self.turn(0.0, 1.0, wheel, self.ratio(), dt);
        self.last = Some((wheel, 0.0));
    }

    /// One step of crank and clutch; returns the torque through the clutch.
    fn turn(&mut self, throttle: f64, lever: f64, wheel: f64, ratio: f64, dt: f64) -> f64 {
        let spec = self.spec;
        self.opening = if self.running { throttle } else { 0.0 };
        let crank = self.revs / TO_RPM;
        let made = spec.crank_torque(self.revs, self.opening, self.running);
        let plates = spec.clutch_most
            * smooth(spec.clutch_closes.0, spec.clutch_closes.1, self.revs)
            * (1.0 - lever);
        // What the tyres and brakes did to the wheels last step, beyond the drive.
        let wheels = spec.wheels_inertia;
        let others = self
            .last
            .map_or(0.0, |(was, torque)| wheels * (wheel - was) / dt - torque);
        // The torque that brings crank and wheels to one speed by the end of this step, solved
        // rather than chased: a coupling this stiff worked out from the speeds alone would ring.
        let to_crank = dt / spec.crank_inertia;
        let to_wheel = ratio * ratio * dt / wheels;
        let carried = others * ratio * dt / wheels;
        let gripping = (crank - wheel * ratio + made * to_crank - carried) / (to_crank + to_wheel);
        let through = gripping.clamp(-plates, plates);
        self.revs = ((crank + (made - through) * to_crank) * TO_RPM).max(0.0);
        // What really changed the crank's speed: a stopped dead engine's friction turns nothing,
        // so the frame feels nothing from it.
        self.spinning_up = spec.crank_inertia * (self.revs / TO_RPM - crank) / dt;
        through
    }
}
