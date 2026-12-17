//! The body and hook in the fractal world. The window game and the bot
//! use the same fixed ticks, driven by their respective frame clocks.

use crate::body::{Body, Convars, Event, Intent, metres, units};
use crate::field::Spot;
use glam::Vec3;

/// The most ticks one frame steps (a third of a second at 100 Hz).
const CATCH_UP: u32 = 30;

/// A wavefront advances in simulation time, even if several ticks pass
/// between pictures. Its centre stays in the run's frame, not the camera's.
#[derive(Clone, Copy)]
struct Wave {
    at: Vec3,
    age: f32,
}

impl Wave {
    const LIFE: f32 = 0.68;

    fn advance(slot: &mut Option<Self>, dt: f32) {
        if let Some(w) = slot {
            w.age += dt;
            if w.age >= Self::LIFE {
                *slot = None;
            }
        }
    }
}

/// Movement measurements for the bot and landing feedback in play.
#[derive(Default)]
pub struct Tally {
    pub last_takeoff: Option<u64>,
    pub landings: u64,
    pub strafes: u32,
    pub misses: u32,
}

/// The body in the world. The body is the
/// movement's kernel, in Source units; the run is its edge: what it is
/// asked and tells ([`Run::pos`], [`Run::vel`], [`Run::eye`],
/// [`Run::put_at`], `safe`) is in the game's metres.
pub struct Run {
    pub world: std::sync::Arc<dyn Ground>,
    pub sound: Option<crate::sound::Wake>,
    /// The last place the body stood on level ground (metres; R goes back
    /// there), and the yaw it looked along.
    pub safe: (Vec3, f32),
    pub body: Body,
    pub prev: Body,
    pub hook: crate::hook::Hook,
    /// Where the claw was a tick ago (for the picture between ticks).
    pub claw_prev: Option<Vec3>,
    bite: Option<Wave>,
    touch: Option<Wave>,
    /// The movement settings (a preset).
    pub cv: Convars,
    /// Ticks stepped on the current preset.
    pub tick: u64,
    /// Frame clock at the last completed tick, in nanoseconds.
    tick_ns: u64,
    /// Hops in a row, landed with a jump.
    pub chain: u32,
    ground_ticks: u32,
    last_side: f32,
    surf_ticks: u32,
    off_ticks: u32,
    pub surfing: bool,
    pub tally: Tally,
    pub intent: Intent,
    /// The cell of the region the spots are in (home: (0, 0)).
    pub cell: (i32, i32),
}

/// What the body moves through: something to sweep its hull through,
/// whose field the hook is thrown into. Queried in Source units.
pub trait Ground: crate::body::Solid + Send + Sync {
    /// The hook's ball (a box of half-size `r`) swept from `a` by `delta`
    /// through what is drawn.
    fn hook(&self, a: Vec3, delta: Vec3, r: Vec3) -> crate::body::Trace;
    /// Get ready for a body at `pos` moving at `vel`.
    fn warm(&self, _pos: Vec3, _vel: Vec3) {}
}

impl Ground for crate::field::World {
    fn hook(&self, a: Vec3, delta: Vec3, r: Vec3) -> crate::body::Trace {
        crate::body::Solid::trace(self, a, delta, -r, r)
    }

    fn warm(&self, pos: Vec3, vel: Vec3) {
        crate::mesh::Mesh::warm(self, pos, vel);
    }
}

impl Ground for crate::place::PlaceSolid {
    fn hook(&self, a: Vec3, delta: Vec3, r: Vec3) -> crate::body::Trace {
        self.sweep(a, delta, -r, r)
    }
}

impl Run {
    pub fn new() -> Run {
        let (pos, yaw) = Spot::Start.at();
        let body = Body::at(units(pos));
        Run {
            world: std::sync::Arc::new(crate::field::meshed()),
            sound: None,
            safe: (pos, yaw),
            body,
            prev: body,
            hook: crate::hook::Hook::Stowed,
            claw_prev: None,
            bite: None,
            touch: None,
            cv: Convars::surf(),
            tick: 0,
            tick_ns: 0,
            chain: 0,
            ground_ticks: 0,
            last_side: 0.0,
            surf_ticks: 0,
            off_ticks: 0,
            surfing: false,
            tally: Tally::default(),
            intent: Intent {
                yaw,
                ..Intent::default()
            },
            cell: (0, 0),
        }
    }

    // Both tick intervals (10 and 15 ms) are whole milliseconds.
    fn interval_ns(&self) -> u64 {
        (self.cv.interval() * 1000.0).round() as u64 * 1_000_000
    }

    /// Fraction through the current tick, for drawing between ticks.
    pub fn blend(&self, now_ns: u64) -> f32 {
        (now_ns.saturating_sub(self.tick_ns) as f32 / self.interval_ns() as f32).min(1.0)
    }

    pub fn set_convars(&mut self, cv: Convars) {
        self.cv = cv;
        self.tick = 0;
        self.tally.last_takeoff = None;
        self.chain = 0;
    }

    /// Puts the body at `spot` in the region of `self.cell`; R comes back
    /// to that region's floor.
    pub fn put(&mut self, spot: Spot) {
        let (pos, yaw) = spot.at_in(self.cell);
        self.put_at(pos, yaw);
        self.safe = Spot::Start.at_in(self.cell);
    }

    /// Puts the body's feet at `pos` (metres) looking along `yaw`.
    pub fn put_at(&mut self, pos: Vec3, yaw: f32) {
        if let Some(sound) = &mut self.sound {
            sound.quiet();
        }
        self.body = Body::at(units(pos));
        self.hook.let_go();
        self.claw_prev = None;
        self.bite = None;
        self.touch = None;
        self.prev = self.body;
        self.intent.yaw = yaw;
        self.chain = 0;
    }

    /// Resume after a pause without simulating the time spent paused.
    pub fn reseat(&mut self, now_ns: u64) {
        self.tick_ns = now_ns;
    }

    /// One tick with `intent`.
    pub fn step(&mut self) {
        let i = self.intent;
        self.prev = self.body;
        let before = self.body.hspeed();
        self.world.warm(self.body.pos, self.body.vel);
        // The hook, before the body moves.
        self.claw_prev = self.hook.claw();
        let releasing = i.let_go && self.hook.bitten();
        if i.let_go {
            self.hook.let_go();
        }
        if i.throw {
            let aim = view::Eye {
                yaw: i.yaw,
                pitch: i.pitch,
                ..view::Eye::default()
            }
            .forward();
            let eye = self.body.pos + Vec3::Y * self.body.eye;
            self.hook.throw(eye, aim);
            self.claw_prev = Some(eye);
        }
        let world = &self.world;
        Wave::advance(&mut self.bite, self.cv.interval());
        Wave::advance(&mut self.touch, self.cv.interval());
        let bitten = self.hook.tick(
            &|a, d, r| world.hook(a, d, r),
            &mut self.body,
            self.cv.interval(),
        );
        if bitten && let Some(anchor) = self.hook.claw() {
            self.bite = Some(Wave {
                at: metres(anchor),
                age: 0.,
            });
        }
        let towed = self.body.vel;
        let ev = self.body.step(&*self.world, i, &self.cv);
        if let Some(sound) = &self.sound {
            sound.tick(self, towed, bitten, releasing);
        }
        self.tick += 1;
        self.tick_ns += self.interval_ns();
        if self.tick.is_multiple_of(25) && self.body.ground.is_some_and(|n| n.y > 0.95) {
            self.safe = (self.pos(), i.yaw);
        }
        match ev {
            Some(Event::Jump) => self.tally.last_takeoff = Some(self.tick),
            Some(Event::Land { .. }) => {
                self.touch = Some(Wave {
                    at: self.pos(),
                    age: 0.,
                });
                self.tally.landings += 1;
                self.chain += 1;
            }
            None => {}
        }
        // A landing with no jump: the chain is cut.
        if self.body.ground.is_some() {
            self.ground_ticks += 1;
            if self.ground_ticks == 2 && self.chain > 0 {
                self.chain = 0;
                self.tally.misses += 1;
            }
        } else {
            self.ground_ticks = 0;
        }
        // A wall at speed is a cut too: speed lost, not turned (a ramp
        // clipped on the way up turns speed upward and keeps it).
        let (was, now) = (self.prev.vel.length(), self.body.vel.length());
        if before > 300.0 && now < was * 0.7 && self.body.ground.is_none() {
            self.chain = 0;
            self.tally.misses += 1;
        }
        // Strafe switches in the air.
        if self.body.ground.is_none() && i.side != 0.0 {
            if self.last_side != 0.0 && i.side.signum() != self.last_side.signum() {
                self.tally.strafes += 1;
            }
            self.last_side = i.side;
        }
        // Surfing: on a steep face 3 ticks running; off it after 15.
        if self.body.surf.is_some() {
            self.surf_ticks += 1;
            self.off_ticks = 0;
        } else {
            self.off_ticks += 1;
            if self.off_ticks > 15 {
                self.surf_ticks = 0;
            }
        }
        self.surfing = self.surf_ticks >= 3;
    }

    /// Number of ticks to spread this frame's input over.
    pub fn ticks_due(&self, now_ns: u64) -> u32 {
        (now_ns.saturating_sub(self.tick_ns) / self.interval_ns()).min(u64::from(CATCH_UP)) as u32
    }

    /// Step to the frame time. After a long stall discard the excess backlog.
    pub fn play_to(&mut self, now_ns: u64, mut hands: impl FnMut(&mut Run) -> Intent) {
        for _ in 0..self.ticks_due(now_ns) {
            self.intent = hands(self);
            self.step();
        }
        if self.ticks_due(now_ns) > 0 {
            self.reseat(now_ns);
        }
    }

    /// The eye (metres), `blend` of the way from the last tick to this one.
    pub fn eye(&self, blend: f32) -> Vec3 {
        let eye = self.prev.eye + (self.body.eye - self.prev.eye) * blend;
        metres(self.prev.pos.lerp(self.body.pos, blend) + Vec3::Y * eye)
    }

    /// Camera-relative metres and fraction of life remaining. Subtract
    /// the eye before either point is translated to the renderer's origin.
    pub fn waves(&self, eye: Vec3) -> [[f32; 4]; 2] {
        [self.bite, self.touch].map(|wave| {
            wave.map_or([0.; 4], |w| {
                (w.at - eye).extend(1. - w.age / Wave::LIFE).to_array()
            })
        })
    }

    /// The body's feet (metres).
    pub fn pos(&self) -> Vec3 {
        metres(self.body.pos)
    }

    /// The body's velocity (metres a second).
    pub fn vel(&self) -> Vec3 {
        metres(self.body.vel)
    }

    /// The way the player looks, from the eye at `blend` (see [`Run::eye`]).
    pub fn view(&self, blend: f32, pitch: f32) -> view::Eye {
        view::Eye {
            pos: self.eye(blend),
            yaw: self.intent.yaw,
            pitch,
            roll: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{Brush, Solid, Trace, U2M};
    use std::sync::Arc;

    /// A flat floor at y = 0 going on for ever, for the run to stand on.
    struct Flat([Brush; 1]);

    impl Flat {
        fn new() -> Flat {
            Flat([Brush::cuboid(
                Vec3::new(-1e6, -64.0, -1e6),
                Vec3::new(1e6, 0.0, 1e6),
            )])
        }
    }

    impl Solid for Flat {
        fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
            self.0.trace(a, delta, mins, maxs)
        }
    }

    impl Ground for Flat {
        fn hook(&self, a: Vec3, delta: Vec3, r: Vec3) -> Trace {
            self.trace(a, delta, -r, r)
        }
    }

    /// A run on the flat floor at `at` (metres), settled on it.
    fn on_the_floor(at: Vec3, cv: Convars) -> Run {
        let mut run = Run::new();
        run.world = Arc::new(Flat::new());
        run.set_convars(cv);
        run.put_at(at, 0.0);
        for _ in 0..60 {
            run.intent = Intent::default();
            run.step();
        }
        run
    }

    #[test]
    fn a_bite_lights_the_contact_once_and_fades_even_while_held() {
        for cv in [Convars::surf(), Convars::stock()] {
            // Drop onto the plane rather than starting inside the brush.
            let mut run = on_the_floor(Vec3::Y, cv);
            run.intent = Intent {
                throw: true,
                pitch: -1.25,
                ..Intent::default()
            };
            run.step();
            run.intent.throw = false;
            for _ in 0..10 {
                if run.hook.bitten() {
                    break;
                }
                run.step();
            }
            assert!(run.hook.bitten());
            let anchor = metres(run.hook.claw().unwrap());
            for eye in [Vec3::ZERO, Vec3::new(-5., 8., 11.)] {
                let [x, y, z, light] = run.waves(eye)[0];
                assert!(light > 0.9 && (Vec3::new(x, y, z) + eye).distance(anchor) < 1e-4);
            }
            run.reseat(10_000_000_000);
            assert!(run.waves(Vec3::ZERO)[0][3] > 0.9);
            for _ in 0..80 {
                run.step();
            }
            assert!(run.hook.bitten() && run.bite.is_none());
            assert!(
                run.body.ground.is_some(),
                "not grounded before takeoff: {:?}",
                run.body
            );
            run.intent.jump = true;
            run.intent.let_go = true;
            for _ in 0..150 {
                run.step();
                if run.touch.is_some() {
                    break;
                }
            }
            assert!(run.touch.is_some());
            run.put_at(Vec3::X, 0.);
            assert!(run.bite.is_none() && run.touch.is_none());
        }
    }

    #[test]
    fn frame_pacing_preserves_ticks_and_a_stall_does_not_build_a_backlog() {
        for cv in [Convars::stock(), Convars::surf()] {
            let mut run = on_the_floor(Vec3::ZERO, cv);
            let start = run.tick;
            let dt = run.interval_ns();
            run.reseat(0);
            let idle = |_: &mut Run| Intent::default();
            for frame in 1..=60 {
                run.play_to(frame * 1_000_000_000 / 60, idle);
            }
            assert_eq!(run.tick - start, 1_000_000_000 / dt);
            let before = run.tick;
            run.play_to(3_000_000_000, idle);
            assert_eq!(run.tick - before, u64::from(CATCH_UP));
            assert_eq!(run.ticks_due(3_000_000_000 + dt - 1), 0);
            assert_eq!(run.ticks_due(3_000_000_000 + dt), 1);
        }
    }

    /// The level way the run went over `ticks` ticks of `intent`.
    fn went(run: &mut Run, intent: Intent, ticks: u32) -> Vec3 {
        let from = run.pos();
        for _ in 0..ticks {
            run.intent = intent;
            run.step();
        }
        (run.pos() - from).with_y(0.0).normalize_or_zero()
    }

    /// W takes the body along the way the eye looks, level, and D along
    /// the eye's right (`view::Eye`'s), whichever way it faces: a wrong
    /// sign, a mirror or a swap of the body's yaw takes it elsewhere.
    #[test]
    fn w_goes_along_the_eyes_forward_and_d_along_its_right() {
        for k in 0..12 {
            let yaw = k as f32 * 0.55 - 2.0;
            let eye = view::Eye {
                yaw,
                pitch: -0.4,
                ..view::Eye::default()
            };
            let level = eye.forward().with_y(0.0).normalize();
            let mut run = on_the_floor(Vec3::new(3.0, 0.5, -2.0), Convars::surf());
            let w = went(
                &mut run,
                Intent {
                    yaw,
                    pitch: -0.4,
                    fwd: 1.0,
                    ..Intent::default()
                },
                80,
            );
            assert!(
                w.dot(level) > 0.9999,
                "yaw {yaw}: W went {w}, the eye looks {level}"
            );
            let mut run = on_the_floor(Vec3::new(3.0, 0.5, -2.0), Convars::surf());
            let d = went(
                &mut run,
                Intent {
                    yaw,
                    side: 1.0,
                    ..Intent::default()
                },
                80,
            );
            assert!(
                d.dot(eye.right()) > 0.9999,
                "yaw {yaw}: D went {d}, the eye's right is {}",
                eye.right()
            );
        }
    }

    /// The hook flies from the eye along the way it looks
    /// (`view::Eye::forward`), up or down.
    #[test]
    fn the_hook_flies_along_the_eyes_forward() {
        for (yaw, pitch) in [(0.0, 0.0), (1.2, 0.5), (-2.4, -0.7), (3.0, 1.3)] {
            let mut run = on_the_floor(Vec3::ZERO, Convars::surf());
            run.intent = Intent {
                yaw,
                pitch,
                throw: true,
                ..Intent::default()
            };
            let eye = run.eye(1.0);
            run.step();
            let crate::hook::Hook::Flying { from, vel, .. } = run.hook else {
                panic!("no throw: {:?}", run.hook);
            };
            let look = view::Eye {
                yaw,
                pitch,
                ..view::Eye::default()
            };
            assert!(
                vel.normalize().dot(look.forward()) > 0.9999,
                "thrown along {vel}, the eye looks along {}",
                look.forward()
            );
            assert!(crate::body::metres(from).distance(eye) < 1e-4);
        }
    }

    /// The run's edge: a place and an eye go into the body's units and
    /// come back the same metres, to within a part in five million (two of
    /// f32's last bits) anywhere up to 6.5 km out, velocities too; and a
    /// Source number holds in metres: a standing jump at 66 tick peaks
    /// 54.75 u = 1.39065 m up (to within 0.1 u, as the body's own test).
    #[test]
    fn the_runs_edge_gives_back_its_metres_and_keeps_sources_numbers() {
        let mut h = 3u32;
        let mut next = || {
            h = h.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (h >> 8) as f32 / 16_777_216.0 * 2.0 - 1.0
        };
        let mut run = Run::new();
        for _ in 0..1000 {
            let p = Vec3::new(next(), next() * 0.1, next()) * 6500.0;
            let v = Vec3::new(next(), next(), next()) * 120.0;
            run.put_at(p, 0.0);
            run.body.vel = crate::body::units(v);
            let near =
                |a: Vec3, b: Vec3| (a - b).abs().max_element() <= 2e-7 * b.abs().max_element();
            assert!(near(run.pos(), p), "{p} came back {}", run.pos());
            assert!(near(run.vel(), v), "{v} came back {}", run.vel());
            let eye = p + Vec3::Y * (crate::body::EYE * U2M);
            assert!(near(run.eye(1.0), eye), "{eye} came back {}", run.eye(1.0));
        }
        let mut run = on_the_floor(Vec3::new(-40.0, 1.0, 25.0), Convars::stock());
        let y0 = run.pos().y;
        let mut top = y0;
        run.intent = Intent {
            jump: true,
            ..Intent::default()
        };
        run.step();
        for _ in 0..200 {
            run.intent = Intent::default();
            run.step();
            top = top.max(run.pos().y);
        }
        assert!(
            (top - y0 - 1.39065).abs() < 0.1 * U2M,
            "a standing jump peaked {} m up",
            top - y0
        );
    }
}
