use crate::range::{BOUGH_REACH, Perch, Range, Surface, TREE_CELL, point};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Hawk,
    Jay,
    Kite,
    Eagle,
    Falcon,
    Owl,
    Albatross,
}
impl Kind {
    #[cfg(test)]
    pub const ALL: [Self; 7] = [
        Self::Jay,
        Self::Hawk,
        Self::Kite,
        Self::Eagle,
        Self::Falcon,
        Self::Owl,
        Self::Albatross,
    ];
    // Mass (kg), planform (m²), span (m), beats per second.
    pub fn anatomy(self) -> (f32, f32, f32, f32) {
        match self {
            Self::Hawk => (1.12, 0.29, 1.32, 3.6),
            Self::Albatross => (8.5, 0.62, 3.2, 1.9),
            Self::Owl => (0.36, 0.165, 0.98, 3.8),
            Self::Jay => (0.093, 0.043, 0.51, 6.8),
            Self::Kite => (0.86, 0.30, 1.57, 3.1),
            Self::Eagle => (4.5, 0.65, 2.1, 2.6),
            // Peregrine: game tuning, not measured biomechanics.
            Self::Falcon => (0.9, 0.135, 1.02, 4.5),
        }
    }
    // Soft fringes suppress the aerodynamic rustle, not the wind itself.
    pub fn quiet(self) -> f32 {
        if self == Self::Owl { 0.18 } else { 1. }
    }
    fn float_height(self, surface: &Surface) -> f32 {
        surface.water_y + 0.036 * self.span()
    }
    pub fn floats(self, surface: &Surface) -> bool {
        self.float_height(surface) > surface.bed + 0.133 * self.span()
    }
    pub fn contact_height(self, surface: &Surface) -> f32 {
        // Feet follow the bed until water supports the lower breast.
        if self.floats(surface) {
            self.float_height(surface)
        } else {
            surface.bed + 0.133 * self.span()
        }
    }
    pub fn trim(self) -> f32 {
        let (m, s, ..) = self.anatomy();
        (m * G / (0.60 * s * 0.55)).sqrt()
    }
    // Full push budget (net m/s, not absolute exit speed). Game estimates
    // including the opening wings; the seabird spends most of this running.
    fn spring(self, forward: Vec3) -> Vec3 {
        let (run, rise) = match self {
            Self::Jay => (4.65, 3.92),
            Self::Owl => (4.1, 4.1),
            Self::Kite => (5.6, 4.25),
            Self::Hawk => (6.3, 4.3),
            Self::Falcon => (7.8, 3.9),
            Self::Eagle => (6.4, 3.8),
            Self::Albatross => (11.6, 3.55),
        };
        forward * run + Vec3::Y * rise
    }
    // Seconds gathering the legs, then extending. A quick passerine bound
    // versus a deep squat under the weight of an eagle. The contact stroke
    // is shorter on a branch: no need to clear a second footfall.
    fn stance(self, grip: bool) -> (f32, f32) {
        let (load, drive) = match self {
            Self::Jay => (0.047, 0.038),
            Self::Falcon => (0.062, 0.048),
            Self::Hawk => (0.076, 0.060),
            Self::Owl => (0.084, 0.056),
            Self::Kite => (0.088, 0.066),
            Self::Eagle => (0.119, 0.085),
            Self::Albatross => (0.125, 0.115),
        };
        if grip {
            (0.8 * load, 0.85 * drive)
        } else {
            (load, drive)
        }
    }
    pub fn span(self) -> f32 {
        self.anatomy().2
    }
    // Clean-wing profile and induced drag coefficients, shared with the
    // summit survey. Eagle and falcon span efficiency estimate: e = 0.85.
    pub(crate) fn polar(self) -> (f32, f32) {
        let (_, area, span, _) = self.anatomy();
        match self {
            Self::Albatross => (0.021, area / (PI * 0.87 * span * span)),
            Self::Eagle => (0.028, area / (PI * 0.85 * span * span)),
            Self::Falcon => (0.030, area / (PI * 0.85 * span * span)),
            _ => (0.033, area / (2.48 * span * span)),
        }
    }
}
pub const HZ: u32 = 120;
pub const TUCK: f32 = 0.84;
const G: f32 = 9.81;
pub const MAX_BANK: f32 = 1.19;
// Peak aerodynamic output, not metabolic power (game tuning).
const EAGLE_PEAK_FORCE: f32 = 38.; // N
const EAGLE_PEAK_POWER: f32 = 320.; // W
/// Seconds before the grip just released can catch again.
const REGRIP: f32 = 0.6;
const MAX_SLIP: f32 = 0.50;
#[derive(Default, Clone, Copy)]
pub struct Stick {
    pub roll: f32,
    pub pull: f32,
    /// Pilot pitch targets an air path; the soaring controller supplies raw load.
    pub guided: bool,
    /// Speed trim in [-1, 1]: -1 slow search, 0 cruise, +1 fast crossing.
    pub trim: f32,
    /// Tail yaw in [-1, 1]: -1 left, +1 right.
    pub tail: f32,
    pub beat: bool,
    pub flare: bool,
    pub dive: bool,
    pub hop: bool,
}

/// One committed takeoff. While feet are planted the collision proxy
/// tracks the support, not the breast bobbing above it. Store the part of
/// breast velocity relative to this proxy (all axes on a fixed grip, only
/// up during a running push); it joins world velocity exactly once.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Push {
    pub(crate) progress: f32,
    pub(crate) run: bool,
    pub(crate) pinned: Vec3,
}

fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl Push {
    // A water run gets two rowing cycles before the final vault. In both
    // gaits the end of loading coincides with the start of positive work.
    const PLANT: f32 = 0.86;
    // Rowing and the final vault share a single impulse budget, including
    // when checking a suspended launch read from a checkpoint.
    fn budget(self, kind: Kind, forward: Vec3) -> (Vec3, f32) {
        let total = kind.spring(forward);
        let paddle = if self.run {
            0.84 * total.dot(forward)
        } else {
            0.
        };
        (total - forward * paddle, paddle)
    }
    fn legs(self, kind: Kind, grip: bool) -> (f32, f32) {
        let (load, drive) = kind.stance(grip);
        let plant = if self.run {
            Self::PLANT
        } else {
            load / (load + drive)
        };
        let load = if self.run {
            ease(self.progress / 0.12) * (0.45 + 0.55 * ease((self.progress - plant + 0.12) / 0.12))
        } else {
            ease(self.progress / plant)
        };
        // Integral of a bell-shaped contact force; differencing this curve
        // apportions exactly the same impulse at different tick rates.
        let extension = ease((self.progress - plant) / (1. - plant));
        (load * (1. - extension), extension)
    }
    pub(crate) fn valid(self, bird: &Bird) -> bool {
        let grip = bird.perch.is_some();
        let (_, delivered) = self.legs(bird.kind, grip);
        let forward = bird.forward();
        let budget = self.budget(bird.kind, forward).0.length() * delivered;
        // No lateral kick, no banking an impulse while crouched, and no
        // deferred forward component on a surface where it was spent.
        let aligned = if grip {
            self.pinned.dot(forward) >= 0. && self.pinned.dot(forward.cross(Vec3::Y)).abs() < 1e-4
        } else {
            self.pinned.xz() == Vec2::ZERO
        };
        bird.walking
            && self.progress > 0.
            && self.progress < 1.
            && (!self.run || (bird.kind == Kind::Albatross && !grip))
            && aligned
            && self.pinned.y >= 0.
            && self.pinned.length() <= budget * 1.001
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Bird {
    pub kind: Kind,
    // Stable world/role identity, reconstructed on load rather than saved
    // as an independent copy of all of the measured proportions.
    pub(crate) ring: u32,
    pub pos: Vec3,
    pub v: Vec3,
    /// Body heading, including slip.
    pub yaw: f32,
    /// Radians; positive when the bill points right of the air path.
    pub slip: f32,
    pub(crate) slip_rate: f32,
    pub bank: f32,
    pub pitch: f32,
    // Radians/s, positive right wing down and nose up. Yaw inertia lives
    // in slip_rate, i.e. in the turning air-path frame rather than world Y.
    pub(crate) roll_rate: f32,
    pub(crate) pitch_rate: f32,
    pub phase: f32,
    /// Symmetric wing bend and differential twist, in radians.
    pub flex: Vec2,
    pub(crate) flex_rate: Vec2,
    // Refreshed by `tick` before every `fly`: right-minus-left vertical wind
    // across the span (m/s, clamped) and ground-effect proximity (0..1).
    // Both stay zero for direct `fly` calls, i.e. uniform air, no ground.
    pub(crate) span_gust: f32,
    pub(crate) ground: f32,
    pub fold: f32,
    pub effort: f32,
    pub brake: f32,
    pub fatigue: f32,
    pub walking: bool,
    pub(crate) push: Option<Push>,
    /// The bough gripped while perched; `pos` then sits above its axis.
    pub perch: Option<Perch>,
    pub(crate) regrip: f32,
    pub(crate) released: Option<Perch>,
    pub stalled: bool,
    pub speed: f32,
    // Pose timers. The rig reads them; the solver never does.
    /// Foot extension in [0, 1]: into a flare or slow low approach, and
    /// trailing just after a launch.
    pub reach: f32,
    /// 1 at touchdown, decaying while the legs take the catch.
    pub settle: f32,
    /// Seconds supported with no command; any command restarts it.
    pub still: f32,
    /// Metres of water over the bed under a resting bird, else zero.
    pub wade: f32,
}
impl Bird {
    pub(crate) fn gene(&self, lane: f32) -> f32 {
        let key = 814. + self.kind as u8 as f32 * 3.;
        2. * Range::new(self.ring).scatter(vec2(key, lane)) - 1.
    }
    pub fn new(land: Range) -> Self {
        let kind = Kind::Hawk;
        let pos = vec3(0., 165., 0.);
        Self {
            kind,
            ring: land.seed,
            pos,
            v: land.wind(pos, 0.) + vec3(0., -1., -kind.trim()),
            yaw: 0.,
            slip: 0.,
            slip_rate: 0.,
            bank: 0.,
            pitch: 0.,
            roll_rate: 0.,
            pitch_rate: 0.,
            phase: 0.,
            flex: Vec2::ZERO,
            flex_rate: Vec2::ZERO,
            span_gust: 0.,
            ground: 0.,
            fold: 0.,
            effort: 0.,
            brake: 0.,
            fatigue: 0.,
            walking: false,
            push: None,
            perch: None,
            regrip: 0.,
            released: None,
            stalled: false,
            speed: kind.trim(),
            reach: 0.,
            settle: 0.,
            still: 0.,
            wade: 0.,
        }
    }
    fn release(&mut self) {
        self.push = None;
        self.walking = false;
        self.released = self.perch.take();
        self.regrip = REGRIP;
    }
    /// (compression, extension), both 0..1. Keep planted soles fixed while
    /// lowering the hips on compression; reach takes over after toe-off.
    pub fn takeoff_pose(self) -> (f32, f32) {
        self.push
            .map_or((0., 0.), |push| push.legs(self.kind, self.perch.is_some()))
    }
    pub(crate) fn fits_perch(&self, land: Range, p: Perch) -> bool {
        self.has_footing(p) && crate::wood::perch_clear(land, *self)
    }
    fn has_footing(&self, p: Perch) -> bool {
        // Level grips only. Reserve the palm spacing (±0.031 span) plus
        // toe room at both ends. Minimum load-bearing radius scales with
        // size; a broad limb can support standing without wrapping toes.
        let span = self.kind.span();
        let margin = 0.04 * span;
        let axis = p.tip - p.joint;
        let dir = axis.normalize_or_zero();
        let along = (self.pos - p.joint).dot(dir);
        let nearest = p.joint + dir * along;
        axis.y == 0.
            && p.radius >= 0.045 * span
            && along >= margin
            && axis.length() - along >= margin
            && self.pos.xz().distance(nearest.xz()) <= p.radius + 0.001
            && (self.pos.y - (p.joint.y + p.radius + 0.133 * span)).abs() <= 0.001
    }
    pub fn energy_height(self) -> f32 {
        self.pos.y + self.speed * self.speed / (2. * G)
    }
    pub fn forward(self) -> Vec3 {
        vec3(self.yaw.sin(), 0., -self.yaw.cos())
    }
    // A bridge is support only from above. Never put the deck into the
    // valley's floor: there must be open air underneath it.
    pub fn support(self, land: Range) -> Surface {
        let mut surface = land.surface(self.pos.xz());
        if self.pos.y > surface.bed && crate::arch::near(land, self.pos, self.pos, 0.) {
            let above = self.pos + Vec3::Y * 0.5;
            let below = if land.vale.is_some() {
                point(self.pos.xz(), surface.bed)
            } else {
                self.pos - Vec3::Y * 190.
            };
            if let Some((t, n)) = crate::arch::hit(land, above, below, 0.)
                && n.y > 0.6
                && t > 0.
            {
                surface.bed = surface.bed.max(above.lerp(below, t).y);
            }
        }
        surface
    }
    pub fn clearance(self, land: Range) -> f32 {
        self.pos.y - self.kind.contact_height(&self.support(land))
    }
    pub fn pose(self) -> Quat {
        Quat::from_rotation_y(-self.yaw)
            * Quat::from_rotation_x(self.pitch)
            * Quat::from_rotation_z(-self.bank)
    }
    // Wave air uses a horizontal pair at body height. Blend both the reach
    // and the inland surface guard with the same exposure as Range::wind.
    fn span_flow(self, land: Range, wind: impl Fn(Vec3) -> Vec3) -> f32 {
        let span = self.kind.span();
        let sea = land.marine(self.pos.xz());
        let mut off = self.forward().cross(Vec3::Y) * (0.4 * span);
        let mut weight = 1.;
        if sea < 1. {
            let recovery = self.effort * self.phase.cos().max(0.);
            let reach = 0.4 * span * (1. - self.fold) * (1. - 0.25 * recovery);
            off = (self.pose() * Vec3::X * reach).lerp(off, sea);
            let gap = |p: Vec3| p.y - land.floor(p.xz());
            let clearance = gap(self.pos - off).min(gap(self.pos + off));
            weight -= (1. - sea) * (1. - clearance / (0.025 * span)).clamp(0., 1.);
            if weight <= 0. {
                return 0.;
            }
        }
        let (wl, wr) = (wind(self.pos - off), wind(self.pos + off));
        if wl.is_finite() && wr.is_finite() {
            (wr.y - wl.y).clamp(-0.4, 0.4) * weight
        } else {
            0.
        }
    }
    /// Forecast only. Rehearse releasing tuck, levelling the wings and
    /// pulling on a copy, including wind drift and the ground ahead. None
    /// means contact or no recovery within the forecast horizon.
    #[cfg(test)]
    pub fn pullout(
        mut self,
        mut land: Range,
        mut day: crate::day::Day,
        mountain: bool,
        mut time: f32,
        dt: f32,
    ) -> Option<f32> {
        let mut margin = self.clearance(land);
        let pull = Stick {
            guided: true,
            pull: 1.,
            ..Stick::default()
        };
        for _ in 0..4 * HZ {
            time += dt;
            land.advance(&mut day, mountain, time, dt);
            if self.tick(land, time, pull, dt) {
                return None;
            }
            margin = margin.min(self.clearance(land));
            if self.v.y >= 0. {
                return Some(margin);
            }
        }
        None
    }
    // Lift the stance constraint, keeping both the velocity of the support
    // (including the moving wave) and the work already done against it.
    fn toe_off(&mut self, push: Push) {
        self.release();
        self.v += push.pinned;
        self.brake = 0.;
        self.reach = 1.;
    }
    fn drive(&mut self, land: Range, time: f32, surface: &Surface, dt: f32, mut push: Push) {
        let grip = self.perch.is_some();
        let forward = self.forward();
        let head = -land.wind(self.pos, time).dot(forward) / self.kind.trim();
        let (load, extend) = self.kind.stance(grip);
        let duration = if push.run {
            // The long hand needs flow over it. Get onto the step sooner
            // into wind; even downwind, never require a second key press.
            let running = self.v.dot(forward).max(0.) / self.kind.trim();
            (1.35 - 0.95 * head - 0.32 * running).clamp(0.94, 1.54)
        } else {
            load + extend
        };
        let old = push.progress;
        let (_, previous) = self.takeoff_pose();
        push.progress = (old + dt / duration).min(1.);
        let t = push.progress;
        let (coil, extension) = push.legs(self.kind, grip);
        let (mut spring, paddle) = push.budget(self.kind, forward);
        let spread = if push.run {
            let run = |x: f32| (x / Push::PLANT).min(1.);
            // Two downstrokes, four alternating kicks. Integrate the pulses
            // rather than sampling at frame end. All coefficients sum to
            // less than one in the derivative, so thrust never reverses.
            let distance = |x: f32| {
                let w = TAU * 2.;
                let a = w * run(x);
                (a + 0.44 * (1. - a.cos()) - 0.17 * (2. * a).sin()) / w
            };
            let stroke = distance(t) - distance(old);
            let speed = self.v.dot(forward).max(0.);
            // Drag on the feet and breast falls as translational lift
            // unloads them. Never replace drift or the initial paddle.
            let flow = (speed / self.kind.trim() + head).max(0.);
            let drag = if self.kind.floats(surface) {
                0.037 * speed * speed * (1. - ease(flow / 0.74))
            } else {
                0.
            };
            self.v += forward * (stroke * paddle - (drag * dt).min(speed));
            self.phase = PI * 0.5 + 2. * TAU * run(t);
            ease(t / 0.37)
        } else {
            if grip {
                // On a bough there is air below the feet. Trade a little
                // rise for range without changing the impulse budget.
                spring = (spring - Vec3::Y * 0.56).normalize_or(forward) * spring.length();
            } else if !surface.wet() && extension > previous {
                // Resolve the slope over a foot-length rather than a dt-
                // dependent interval. The deck may be above the valley bed.
                let stride = 0.15 * self.kind.span();
                let ahead = self.pos.xz() + forward.xz() * stride;
                let grade = ((land.bed(ahead) - surface.bed) / stride).clamp(0., 1.4);
                let uphill = spring + Vec3::Y * (grade * spring.dot(forward));
                spring = uphill.normalize_or_zero() * spring.length();
            }
            self.phase = PI * 0.5 * ease(t / 0.91);
            ease(t)
        };
        let impulse = leg_lean(spring, forward, head) * (extension - previous);
        if grip {
            push.pinned += impulse;
        } else {
            self.v += point(impulse.xz(), 0.);
            push.pinned.y += impulse.y;
        }
        // Elbows lead, hands finish opening in the air. The wing phase
        // arrives at the high reversal, not the last phase of the walk.
        let wrist = if push.run {
            0.07
        } else if grip {
            0.27
        } else {
            0.19
        };
        self.fold = self.fold.min(1. - (1. - wrist) * spread);
        self.effort = if push.run { 0.73 } else { 0.54 } * spread;
        self.pitch = -0.21 * coil + 0.25 * extension;
        self.bank *= (-18. * dt).exp();
        self.brake *= 1. - spread;
        self.flex = Vec2::ZERO;
        self.flex_rate = Vec2::ZERO;
        self.span_gust = 0.;
        self.ground = 0.;
        self.stalled = false;
        self.speed = if grip { 0. } else { self.v.xz().length() };
        if t >= 1. {
            self.toe_off(push);
        } else {
            self.push = Some(push);
        }
    }
    /// Return contact even for a glancing strike.
    pub fn tick(&mut self, land: Range, time: f32, u: Stick, dt: f32) -> bool {
        let before = *self;
        let surface = self.support(land);
        let gap0 = self.pos.y - self.kind.contact_height(&surface);
        // Contact belongs to the surface at the beginning of this tick.
        // A falling wave must not strand a floating bird above the sea.
        let afloat =
            self.walking && self.kind.floats(&surface) && land.marine(self.pos.xz()) > 0. && {
                let mut previous = land;
                previous.sea_time -= dt;
                self.clearance(previous) < 0.002
            };
        let contact = gap0 < 0.002 || afloat;
        if contact || self.walking {
            self.clear_slip();
        }
        // Pose timers only. Feet come down for a flare or a slow, low
        // approach; idle care waits for real rest and any command ends it.
        let slow = (3. - 3. * self.speed / self.kind.trim()).clamp(0., 1.);
        let near = (1. - gap0 / (1.5 * self.kind.span())).clamp(0., 1.) * slow * (1. - self.fold);
        let want = if self.walking {
            0.
        } else {
            self.brake.max(near)
        };
        let rate = if want > self.reach { 7. } else { 2.5 };
        self.reach = (self.reach + (want - self.reach) * dt * rate).clamp(0., 1.);
        self.settle *= (-6. * dt).exp();
        if self.settle < 1e-3 {
            self.settle = 0.;
        }
        let idle =
            u.roll == 0. && u.pull == 0. && u.tail == 0. && !(u.beat || u.flare || u.dive || u.hop);
        let resting =
            self.walking && self.push.is_none() && idle && (contact || self.perch.is_some());
        self.still = if resting { self.still + dt } else { 0. };
        self.wade = if resting && self.perch.is_none() {
            (surface.water_y - surface.bed).max(0.)
        } else {
            0.
        };
        let wet = surface.wet();
        self.regrip = (self.regrip - dt).max(0.);
        if self.regrip == 0. {
            self.released = None;
        }
        self.fatigue = (self.fatigue + dt * (0.26 * self.effort - 0.115)).clamp(0., 1.);
        // Walking persists through a short hop, but a stroke in that gap
        // starts in flight, without a second push from the feet.
        if self.walking && (u.beat || self.push.is_some()) && !contact && self.perch.is_none() {
            if let Some(push) = self.push {
                // Out over a lip: the remaining force needs support. Never
                // finish a ground push on the far side of a gap.
                self.toe_off(push);
            } else {
                self.walking = false;
            }
        }
        if self.walking && self.push.is_none() && u.beat && self.fatigue < 0.98 {
            self.push = Some(Push {
                run: self.kind == Kind::Albatross
                    && self.perch.is_none()
                    && self.kind.floats(&surface),
                ..Push::default()
            });
        }
        let mut current = Vec2::ZERO;
        if let Some(push) = self.push {
            if push.run {
                self.yaw += dt * u.roll * (1.2 - 0.8 * push.progress);
            }
            self.drive(land, time, &surface, dt, push);
            if self.walking && self.perch.is_some() {
                // Feet lock here, even if Space was only sampled once. Keep
                // the final shuffle velocity for the instant of release.
                return true;
            }
        }
        if self.push.is_some() {
            self.v.y -= G * dt;
        } else if self.walking {
            self.yaw += dt * u.roll * 2.9;
            if let Some(p) = self.perch {
                // Shuffle along the level grip; stepping off an end or
                // hopping lets go and leaves terrain contact in charge.
                let axis = (p.tip - p.joint).normalize_or_zero();
                self.v = axis * axis.dot(self.forward()) * u.pull * 0.8;
                let next = Bird {
                    pos: self.pos + self.v * dt,
                    ..*self
                };
                let moved = next.pos != self.pos || self.yaw != before.yaw;
                if u.hop || (moved && !next.has_footing(p)) {
                    self.release();
                    if u.hop {
                        // Aim across the limb as well as along it. Trade height
                        // for range within the same 2.8 m/s leg budget.
                        let push = Vec3::Y + self.forward() * u.pull;
                        self.v = push.normalize_or_zero() * 2.8;
                    }
                    self.v.y -= G * dt;
                } else if moved && !crate::wood::perch_clear(land, next) {
                    // Keep the last launchable pose without giving up the grip.
                    self.yaw = before.yaw;
                    self.v = Vec3::ZERO;
                }
            } else {
                let pace = if u.flare {
                    0.75
                } else if wet {
                    0.9
                } else {
                    2.4
                };
                if contact
                    && !u.hop
                    && self.kind.floats(&surface)
                    && let Some(vale) = land.vale
                {
                    current = vale.current(self.pos.xz(), surface.water_y - surface.bed);
                    current *= 1. + land.sky.runoff * crate::west::weight(self.pos.xz());
                }
                // Paddle and dissipate slip relative to the water. Keep
                // momentum in the ground frame even on the launch tick.
                if contact {
                    let step = self.forward() * u.pull * pace;
                    self.v += (step - point(self.v.xz() - current, 0.)) * dt * 10.;
                }
                if u.hop && contact {
                    self.v.y = if afloat { self.v.y } else { 0. } + 2.8;
                }
                self.v.y -= G * dt;
            }
            self.phase += dt * 9. * (self.v.xz() - current).length();
            self.brake *= 1. - dt * 9.;
            self.fold += (1. - self.fold) * dt * 10.;
            self.bank *= 1. - dt * 10.;
            self.pitch *= 1. - dt * 10.;
            self.effort = 0.;
            self.flex = Vec2::ZERO;
            self.flex_rate = Vec2::ZERO;
            self.span_gust = 0.;
            self.ground = 0.;
            self.stalled = false;
            self.speed = if self.walking {
                self.v.xz().length()
            } else {
                (self.v - land.wind(self.pos, time)).length()
            };
        } else {
            let span = self.kind.span();
            self.span_gust = self.span_flow(land, |p| land.wind(p, time));
            self.ground = (1. - gap0 / (0.9 * span)).clamp(0., 1.);
            let tail = if contact { 0. } else { u.tail };
            self.fly(land.wind(self.pos, time), Stick { tail, ..u }, dt);
        }
        let from = self.pos;
        self.pos += self.v * dt;
        let planted = self.push.is_some() || !u.hop;
        if land.ocean && self.walking && afloat && planted {
            let end = land.surface(self.pos.xz());
            if self.kind.floats(&end) {
                self.pos.y = self.kind.contact_height(&end);
                let (rate, slope) = crate::ocean::motion(land, self.pos.xz());
                self.v.y = rate + slope.dot(self.v.xz());
                return true;
            }
        }
        if !self.walking && land.marine(self.pos.xz()) > 0. {
            // A wet wingtip slows the bird but leaves the tail in the air.
            crate::ocean::skim(self, land, dt);
            // Refresh the instrument at the end of a shear crossing.
            // Momentum stays in the ground frame throughout.
            self.speed = (self.v - land.wind(self.pos, time)).length();
        }
        if crate::arch::near(land, from, self.pos, self.kind.span())
            && self.rock_contact(land, from)
        {
            return true;
        }
        // A grip can win only if the foot reaches it before the breast
        // or either wing hits solid wood. Foliage stays flexible.
        let wood = if self.perch.is_none() {
            crate::wood::flight(land, before, *self, time, dt, u.flare)
        } else {
            None
        };
        if let Some((t, _, _)) = wood {
            self.pos = from.lerp(self.pos, t);
        }
        if !self.walking && u.flare && (self.regrip == 0. || self.released.is_some()) {
            self.grip(land, from);
        }
        if self.perch.is_some() {
            return true;
        }
        if let Some((t, normal, wing)) = wood {
            // The hand yields for the rest of this step. Only inward body
            // speed loads the bird, never the speed of the stroke itself.
            if !wing {
                self.deflect(normal);
            } else if self.v.dot(normal) < 0. {
                let climb = self.v.y.max(0.);
                self.deflect(normal);
                self.v.y = self.v.y.min(climb);
            }
            // Spend the rest of the tick sliding, without tunnelling through
            // another limb at a fork. A second contact ends the sweep.
            let end = self.pos + self.v * ((1. - t) * dt);
            let limit = crate::wood::hit(land, self.pos, end, 0.10 * self.kind.span());
            self.pos = self.pos.lerp(end, limit.map_or(1., |(u, _)| u));
            if !self.walking {
                self.speed = (self.v - land.wind(self.pos, time)).length();
            }
        }
        let end = self.support(land);
        let gap = self.pos.y - self.kind.contact_height(&end);
        // Follow a receding wave only while still supported by water.
        // Keep the Vale sweep ahead of splashdown: a stack can intercept
        // the bird before it reaches the water at the end of the step.
        // Stay on a receding riffle, not on a falling sheet. Bound the
        // descent by both local grade and distance per tick, never lift.
        let riffle = current != Vec2::ZERO
            && gap > 0.
            && gap <= 0.25 * self.pos.xz().distance(from.xz()).min(0.08);
        // A planted leg can track a short downhill stride, not a sheer
        // drop. Keep the sweep below in charge of rock and water impacts.
        let step_down = self.push.is_some()
            && contact
            && gap > 0.
            && gap
                <= (1.33 * from.xz().distance(self.pos.xz()) + 0.001).min(0.07 * self.kind.span());
        let follow =
            step_down || (self.walking && (afloat || riffle) && planted && self.kind.floats(&end));
        if gap <= 0. || follow {
            if land.vale.is_some() {
                let face = self.kind.vale_face(land, from, &surface, self.pos, &end);
                if face.y >= FOOTING {
                    if follow {
                        self.pos.y = self.kind.contact_height(&end);
                    } else {
                        self.pos.y -= gap;
                    }
                    self.settle(land, &end, face);
                } else {
                    let floats = self.kind.floats(&surface);
                    // A receding wave can expose the wall under a swimmer
                    // between ticks. Only carry support from actual water.
                    let swimming = self.walking && planted && land.marine(from.xz()) > 0. && {
                        let mut previous = land;
                        previous.sea_time -= dt;
                        let s = previous.surface(from.xz());
                        self.kind.floats(&s)
                            && (from.y - self.kind.contact_height(&s)).abs() < 0.002
                    };
                    self.walking = swimming
                        || (self.walking
                            && contact
                            && Kind::vale_normal(land, from.xz(), floats).y >= FOOTING);
                    self.slide(land, from, &surface, face, dt, swimming);
                    if !self.walking {
                        self.push = None;
                    }
                    self.speed = if self.walking {
                        self.v.xz().length()
                    } else {
                        (self.v - land.wind(self.pos, time)).length()
                    };
                }
                return true;
            }
            let floating = land.ocean && self.kind.floats(&end);
            let normal = if land.ocean && !floating {
                let p = self.pos.xz();
                let slope = |axis| (land.bed(p + axis * 0.25) - land.bed(p - axis * 0.25)) * 2.;
                point(-vec2(slope(Vec2::X), slope(Vec2::Y)), 1.).normalize()
            } else {
                point(-land.slope(self.pos.xz()), 1.).normalize()
            };
            if !floating
                && (land.canyon || land.ocean)
                && normal.y < 0.6
                && land.floor(self.pos.xz()) >= self.pos.y - self.kind.span() * 0.14
            {
                // A vertical descent can strike a wall too. Keep the last
                // clear point and shed only inward speed, allowing a slide.
                self.pos = from;
                self.deflect(normal);
            } else {
                self.pos.y -= gap;
                if floating {
                    self.splash(land);
                } else {
                    self.land_on(normal);
                }
            }
            return true;
        }
        if self.walking && gap > 0.55 {
            if let Some(push) = self.push {
                self.toe_off(push);
                self.speed = (self.v - land.wind(self.pos, time)).length();
            }
            self.walking = false;
            self.fold = 0.;
        }
        wood.is_some()
    }
    fn slide(
        &mut self,
        land: Range,
        from: Vec3,
        start: &Surface,
        face: Vec3,
        dt: f32,
        swimming: bool,
    ) {
        if self.walking {
            // Feet still on a shelf: block only the uphill component. Keep
            // the stride along the wall, without converting thrust to lift.
            let out = point(face.xz().normalize(), 0.);
            self.v -= out * self.v.dot(out).min(0.);
            self.v.y = self.v.y.max(0.);
        } else {
            let climb = self.v.y.max(0.);
            self.deflect(face);
            self.v.y = self.v.y.min(climb);
        }
        self.pos = from + self.v * dt;
        // A tangent step can cross a crease, switch from water to rock,
        // or round just inside the same face. Resolve the remaining depth
        // horizontally, preserving travel along the contour and downhill.
        for attempt in 0..=3 {
            let p = self.pos.xz();
            let surface = land.surface(p);
            // Resolve the wall at the current waterline, not the old
            // shelf height. Recompute swell after each sideways correction.
            if swimming {
                self.pos.y = self.kind.float_height(&surface);
                if self.kind.floats(&surface) {
                    self.splash(land);
                    return;
                }
            }
            let depth = self.kind.contact_height(&surface) - self.pos.y;
            if !swimming && depth <= 0. {
                return;
            }
            if attempt == 3 {
                break;
            }
            let n = self.kind.vale_face(land, from, start, self.pos, &surface);
            if n.y >= FOOTING {
                self.pos.y += depth;
                self.settle(land, &surface, n);
                return;
            }
            let out = point(n.xz().normalize(), 0.);
            let distance = depth * n.y / n.xz().length();
            let roundoff = f32::EPSILON * self.pos.abs().max_element().max(1.);
            self.pos += out * (distance + roundoff);
            // A second constraint absorbs inward motion without a bounce.
            let normal = if self.walking { out } else { n };
            let climb = self.v.y.max(0.);
            self.v -= normal * self.v.dot(normal).min(0.);
            self.v.y = self.v.y.min(climb);
        }
        // No feasible step at a tight corner: don't bank blocked speed.
        self.pos = from;
        self.v = Vec3::ZERO;
        if swimming {
            self.walking = self.kind.floats(start);
            if self.walking {
                self.pos.y = self.kind.float_height(start);
                self.splash(land);
            }
        }
    }
    fn settle(&mut self, land: Range, surface: &Surface, normal: Vec3) {
        if self.kind.floats(surface) && land.marine(self.pos.xz()) > 0. {
            self.splash(land);
        } else {
            self.land_on(normal);
        }
    }
    fn splash(&mut self, land: Range) {
        // Impact and tangential speed belong to the moving wave frame.
        let (rate, slope) = crate::ocean::motion(land, self.pos.xz());
        self.v.y -= rate;
        let n = point(-slope, 1.).normalize();
        self.speed = (self.v - n * self.v.dot(n)).length();
        self.land_on(n);
        self.v.y = rate + slope.dot(self.v.xz());
        self.speed = self.v.xz().length();
    }
    fn land_on(&mut self, normal: Vec3) {
        self.clear_slip();
        if !self.walking {
            self.settle = 1.;
            let impact = (-self.v.dot(normal) - 3.5).max(0.) + 0.22 * (self.speed - 8.).max(0.);
            self.fatigue = (self.fatigue + impact * 0.055).min(1.);
            self.v *= 0.27;
        }
        self.walking = true;
        self.v.y = 0.;
    }
    fn deflect(&mut self, normal: Vec3) {
        self.clear_slip();
        let inward = (-self.v.dot(normal)).max(0.);
        self.fatigue = (self.fatigue + (inward - 3.5).max(0.) * 0.055).min(1.);
        self.v += normal * (1.15 * inward);
    }
    /// Resolve just the first contact. A foot crossing the deck must
    /// land before a later wingtip strike can reverse the incoming speed.
    fn rock_contact(&mut self, land: Range, from: Vec3) -> bool {
        let span = self.kind.span();
        let foot = Vec3::NEG_Y * (0.133 * span);
        let mut first = None;
        if !self.walking
            && self.v.y <= 0.
            && let Some((t, n)) = crate::arch::hit(land, from + foot, self.pos + foot, 0.)
            && n.y > 0.6
        {
            first = Some((t, n, true));
        }
        let tip = self.pose() * Vec3::X * (0.46 * span * (1. - self.fold));
        for offset in [Vec3::ZERO, tip, -tip] {
            let center = offset == Vec3::ZERO;
            let r = span * if center { 0.11 } else { 0.025 };
            if let Some((t, n)) = crate::arch::hit(land, from + offset, self.pos + offset, r)
                && !(center && n.y > 0.6 && self.v.y <= 0.)
                && first.is_none_or(|(old, _, _)| t < old)
            {
                first = Some((t, n, false));
            }
        }
        let Some((t, normal, landing)) = first else {
            return false;
        };
        self.pos = from.lerp(self.pos, t);
        if landing {
            self.land_on(normal);
        } else {
            self.pos += normal * 0.005;
            self.deflect(normal);
        }
        true
    }
    /// Catch the first bough whose grip the foot swept down onto this step,
    /// within the game's gentle-landing limits. Looks at no more than 5x5
    /// tree cells; a longer sweep is a clean miss.
    fn grip(&mut self, land: Range, from: Vec3) {
        let normal = -self.v.y;
        let reach = Vec2::splat(BOUGH_REACH);
        let lo = ((from.xz().min(self.pos.xz()) - reach) / TREE_CELL).floor();
        let hi = ((from.xz().max(self.pos.xz()) + reach) / TREE_CELL).floor();
        if !(normal > 0.
            && normal <= 6.
            && self.bank.abs() <= 0.35
            && self.v.xz().length() <= 1.2 * self.kind.trim()
            && hi.cmple(lo + 4.).all())
        {
            return;
        }
        for i in 0..25 {
            let cell = lo + vec2((i % 5) as f32, (i / 5) as f32);
            if cell.cmpgt(hi).any() {
                continue;
            }
            let Some(p) = land.tree(cell).and_then(|tree| tree.perch) else {
                continue;
            };
            if let Some(g) = self.catch(from, p) {
                let landing = Bird {
                    pos: g + Vec3::Y * (p.radius + 0.133 * self.kind.span()),
                    ..*self
                };
                if !landing.fits_perch(land, p) {
                    continue;
                }
                // The ground-impact cost, with the grip's top as the normal.
                let impact = (normal - 3.5).max(0.) + 0.22 * (self.speed - 8.).max(0.);
                self.fatigue = (self.fatigue + impact * 0.055).min(1.);
                self.clear_slip();
                self.settle = 1.;
                self.walking = true;
                self.perch = Some(p);
                self.released = None;
                self.regrip = 0.;
                self.speed = 0.;
                self.v = Vec3::ZERO;
                self.pos = landing.pos;
                return;
            }
        }
    }
    /// Support at joint height under a downward crossing of the grip top.
    fn catch(&self, from: Vec3, p: Perch) -> Option<Vec3> {
        let foot = Vec3::Y * (0.133 * self.kind.span());
        let (a, b) = (from - foot, self.pos - foot);
        let top = p.joint.y + p.radius;
        let axis = p.tip - p.joint;
        if !(a.y >= top && b.y < top && axis.length_squared() > 0.) {
            return None;
        }
        let q = a.lerp(b, (a.y - top) / (a.y - b.y));
        let along = (q - p.joint).dot(axis) / axis.length_squared();
        let g = p.joint + axis * along.clamp(0., 1.);
        let offset = (q - g).xz().length();
        if let Some(old) = self.released {
            // A short transfer needs wood directly underfoot. Stop on the
            // sweep, without drawing the bird sideways onto the axis.
            return (p != old && (0. ..=1.).contains(&along) && offset <= p.radius)
                .then_some(point(q.xz(), p.joint.y));
        }
        (offset <= p.radius + 0.06 * self.kind.span()).then_some(g)
    }
    fn clear_slip(&mut self) {
        // Contact dissipates the angular momentum as well as the slip.
        self.slip = 0.;
        self.slip_rate = 0.;
        self.roll_rate = 0.;
        self.pitch_rate = 0.;
    }
    fn update_slip(&mut self, tail: f32, flat_ratio: f32, adverse: f32, dt: f32) {
        let tail = if tail.is_finite() {
            tail.clamp(-1., 1.)
        } else {
            0.
        };
        if tail == 0. && self.slip == 0. && self.slip_rate == 0. {
            return;
        }
        // Yaw rate relative to the air path. Weathercock stiffness grows
        // with horizontal dynamic pressure, then saturates. A small spring
        // remains when the air path is nearly vertical or too slow to steer.
        let q = flat_ratio.min(3.).powi(2);
        let authority = q / (q + 0.5);
        // A centred tail coordinates the turn, cancelling differential
        // drag. A deflected fan spends some of that authority on yaw.
        let inertia = 1. + 0.12 * (self.kind.span() - 1.) - 0.23 * self.fold;
        let stiffness = (9. + 27. * authority) / inertia;
        let rudder = 17. * authority * (1. - 0.65 * self.fold) * tail;
        let target = (rudder + adverse.clamp(-2., 2.) * tail.abs()) / (inertia * stiffness);
        // Exact step of a critically damped spring at this tick's pressure.
        let omega = stiffness.sqrt();
        let offset = self.slip - target;
        let drift = self.slip_rate + omega * offset;
        let decay = (-omega * dt).exp();
        let time_decay = dt * decay;
        self.slip = (target + offset * decay + drift * time_decay).clamp(-MAX_SLIP, MAX_SLIP);
        self.slip_rate = (self.slip_rate * decay - omega * drift * time_decay).clamp(-2., 2.);
        if self.slip.abs() == MAX_SLIP && self.slip * self.slip_rate > 0. {
            self.slip_rate = 0.;
        }
        if tail == 0. && self.slip.abs() < 1e-4 && self.slip_rate.abs() < 1e-3 {
            self.slip = 0.;
            self.slip_rate = 0.;
        }
    }
    fn fly(&mut self, air: Vec3, u: Stick, dt: f32) {
        // Reject bad steps outright rather than poison the state for good.
        if !(dt.is_finite() && dt > 0. && air.is_finite() && self.v.is_finite()) {
            return;
        }
        let axis = |x: f32| if x.is_finite() { x.clamp(-1., 1.) } else { 0. };
        let roll_in = axis(u.roll);
        let pull_in = axis(u.pull);
        let (mass, area, span, hz) = self.kind.anatomy();
        // Use the same chord, breast and wear as the visible feathers.
        // The arm span is fixed; only the feathered fraction changes area.
        let bird = crate::motion::anatomy::Phenotype::new(self.kind, &|k| self.gene(k));
        let area_ratio = 1. + 0.48 * (bird.chord - 1.) - 0.011 * f32::from(bird.moult.is_some());
        let loading = (1. + 0.36 * (bird.build - 1.)) / area_ratio;
        let rel = self.v - air;
        let speed = rel.length();
        self.speed = speed;
        let dir = rel.normalize_or(self.forward());
        let flap = u.beat && !u.dive && !u.flare;
        // Once the stroke has settled, an airborne tap starts wings-high
        // just like a launch. Short gaps resume the ongoing wingbeat.
        if flap && self.effort < 0.005 {
            self.phase = PI * 0.5;
        }
        let power = if flap { 1. - 0.7 * self.fatigue } else { 0. };
        self.effort += (power - self.effort) * dt * 11.;
        self.phase += dt * TAU * hz * (0.12 + 0.88 * self.effort);
        self.brake += (f32::from(u.flare) - self.brake) * dt * 6.;
        let opening = if flap { 5. + 5. * hz * self.reach } else { 5. };
        self.fold += (TUCK * f32::from(u.dive && !u.flare) - self.fold) * (dt * opening).min(1.);
        let trim_speed = self.kind.trim() * loading.sqrt();
        let ratio = speed / trim_speed;
        let flat = rel.xz().length();
        let previous_slip = self.slip;
        let gust = 0.4 * axis(self.span_gust / 0.4);
        // Roll authority follows dynamic pressure: keen at speed, sluggish
        // when slow, stalled or tucked. The span difference pushes bank
        // away from the more-lifted wing, well below full stick authority,
        // so banking toward the raised wing always wins.
        let auth = (1.45 * ratio * ratio / (ratio * ratio + 0.45)).clamp(0.12, 1.35)
            * (1. - 0.5 * self.fold)
            * if self.stalled { 0.55 } else { 1. };
        let command = (roll_in * MAX_BANK - self.bank) * (4.65 / span.sqrt()) * auth;
        // Trim feathers unload at high dynamic pressure: trim load tends to
        // 1/0.7 (about 1.43 g), not 1.82 g, so a fast pull-out no longer
        // zooms through level into a low-speed hang, while slow flight
        // keeps more of the lift a launch or landing needs. The value at
        // trim speed is unchanged. Pull commands extra load, so the
        // incidence it asks for falls with speed squared: a fast pull-out
        // loads the wings without stalling them, a slow pull asks for
        // incidence the wing cannot give and the flow separates. Banking
        // asks for the load a coordinated turn needs (1/cos bank); the cost
        // is paid as induced drag below, never as free height.
        let falcon = self.kind == Kind::Falcon;
        let (profile, induced) = self.kind.polar();
        let profile = profile * (1. + 0.055 * bird.wear);
        let induced = induced * area_ratio;
        // Speed trim picks the working lift coefficient off this polar,
        // CD = profile + induced CL², whose best glide is at sqrt(profile /
        // induced). Slow trim heads for minimum sink (sqrt 3 times that),
        // held to 0.95 so a modest bank keeps stall margin; fast trim flies
        // at 0.45 of it, about 1.3x the speed for three quarters of the best
        // glide. The law is the cruise law about the new trim speed, firmer
        // when slow. Flapping, tucking and flaring use cruise trim, and a
        // steep turn eases off search incidence as load increases. Limiting
        // it from the bank, not the stall flag, avoids chatter at onset.
        let set = if u.trim.is_finite() && !flap && !u.dive && !u.flare {
            u.trim.clamp(-1., 1.)
        } else {
            0.
        };
        let best = (profile / induced).sqrt();
        let end = if set < 0. {
            (1.73 * best)
                .min(0.95)
                .min((1.17 * self.bank.cos()).max(0.55))
        } else {
            0.45 * best
        };
        let cl_trim = 0.55 * (end / 0.55).powf(set.abs());
        let fit = ratio * (cl_trim / 0.55).sqrt();
        let trim =
            cl_trim / ((0.30 - 0.30 * set.min(0.)) + (0.70 + 0.30 * set.min(0.)) * fit * fit);
        let turn_load = 1. / self.bank.cos().clamp(0.5, 1.);
        // Feed back the sine of the air-path angle around the nominal glide
        // slope (drag/lift at trim). Ask for load, not a velocity correction.
        let glide = profile / cl_trim + cl_trim * induced;
        let trim_bias = if u.dive || u.flare {
            0.
        } else {
            let mut authority = if flap {
                ((ratio - 0.85) / 0.15).clamp(0., 1.)
            } else {
                ((fit - 0.5) / 0.5).clamp(0., 1.)
            };
            // Lightly loaded wings turn a jump into a steep climb quickly.
            // Unload sooner on those birds. The response falls with wing
            // loading (trim speed squared) above an 8 m/s reference.
            let response = (8. / self.kind.trim()).min(1.).powi(2);
            let climb = (3.6 / G - 0.25 * response * (1. - ratio).max(0.)) * self.effort;
            if dir.y + glide > climb {
                // Preserve speed for release. This only reduces incidence;
                // authority still falls with pressure and yields to the stick.
                authority = authority.max(self.effort * (0.55 * response * fit * fit).min(1.));
            }
            let authority = authority * (1. - self.brake) * (1. - pull_in.abs().min(1.));
            (-2.4 * (dir.y + glide - climb)).max(-0.85) * authority * turn_load * cl_trim
                / (fit * fit).max(0.30)
        };
        // The falcon's stiff, pointed hand keeps pull authority at speed: the
        // pull gain rises from 1.4x to 3x trim speed, so a full pull asks for
        // about 6 g there, while slow-flight pull and stall are unchanged.
        // Pushing keeps the shared gain.
        let pull_gain = if falcon && pull_in > 0. {
            0.79 * (1. + 2.4 * ((ratio - 1.4) / 1.6).clamp(0., 1.))
        } else {
            0.79
        };
        // A long-winged bird lands in a shallow glide. Opening the tail
        // and demanding maximum lift together would stall it high above
        // the swell. Ease incidence to follow a 1-in-10 approach instead.
        let sailing = self.kind == Kind::Albatross;
        let load = if sailing {
            let approach = (0.55 * turn_load * (1. - 5. * (dir.y + 0.10))
                / (ratio * ratio).max(0.2))
            .clamp(-0.20, 1.31);
            trim * turn_load * (1. - self.brake) + approach * self.brake
        } else {
            trim * turn_load + 0.48 * self.brake
        };
        // A held key requests a flight path, not ever-increasing curvature.
        // Balance gravity along the lift axis and taper the extra load as
        // the path approaches 40 degrees down or 25 up. Only lift steers;
        // pulling up still costs speed and a slow bird can still stall.
        let q = (ratio * ratio).max(0.30);
        let demand = if u.guided && pull_in != 0. && !u.flare && !u.dive {
            let path = rel.y.atan2(flat.max(0.8));
            let target = if pull_in < 0. { -40_f32 } else { 25_f32 }.to_radians();
            let support = 0.55 * path.cos() * turn_load;
            let correction = pull_gain * (1.8 * (target - path)).clamp(-1., 1.);
            // Don't stall on key-down while the wings can still support
            // body weight. Below that speed, fade the incidence limit.
            let minimum = (0.55_f32 / 1.32).sqrt();
            let limit = 1.32 + 0.46 * ((minimum - ratio) / 0.2).clamp(0., 1.);
            let requested = ((support + correction).max(0.) / q).min(limit);
            load + (requested - load) * pull_in.abs().min(1.)
        } else {
            load + pull_gain * pull_in / q
        } + 0.07 * self.effort;
        // Separation starts at a higher incidence than it clears, so a stall
        // must be genuinely unloaded before the wing flies again.
        let onset = if self.stalled { 1.14 } else { 1.32 };
        // Automatic recovery can use spare incidence but cannot ask for a stall.
        let demand = demand + trim_bias.min((onset - demand).max(0.));
        let path = rel.y.atan2(flat.max(0.8));
        let incidence = 0.14 * demand.clamp(-1., 1.32) * (1. - self.fold);
        let pitch_error = self.pitch - (path + incidence + 0.32 * self.brake);
        let lift = banked_lift(dir, self.forward(), self.bank);
        // Ground effect cuts induced drag and slightly firms the lift
        // within about a span of the surface; it adds no energy.
        let ground = if self.ground.is_finite() {
            self.ground.clamp(0., 1.)
        } else {
            0.
        };
        // A tucked falcon's body drag, referred to its shrinking working
        // area, grows rather than falls: a vertical stoop settles in the
        // 70-100 m/s envelope instead of passing 110. Its flare drag fades
        // above twice trim speed, so braking at speed tops out near 3 g.
        let (tuck, flare) = if falcon {
            (0.008, (4. / (ratio * ratio)).min(1.))
        } else {
            (-0.01, 1.)
        };
        let scale = 0.60 * area / (mass * loading) * (1. - 0.70 * self.fold);
        let pressure = scale * speed * speed;
        let wing = self.sections(Flow {
            speed,
            trim_speed,
            scale,
            demand,
            onset,
            command,
            pitch_error,
            gust: gust * lift.y,
            profile: profile + tuck * self.fold,
            induced: induced * (1. - 0.45 * ground),
            cushion: 1. + 0.10 * ground,
            power,
        });
        self.stalled = wing.separated > 0.38 && self.fold < 0.4;
        self.update_slip(u.tail, flat / trim_speed, wing.yaw, dt);
        let mut transverse = lift * wing.normal + dir.cross(lift) * wing.side;
        let mut drag =
            wing.drag + pressure * (if sailing { 0.04 } else { 0.43 }) * self.brake * flare;
        if self.slip != 0. && flat > 0. {
            let heading = point(rel.xz() / flat, 0.);
            let (sin, cos) = self.slip.sin_cos();
            let right = heading.cross(Vec3::Y) * cos - heading * sin;
            let crossflow = sin * (flat / speed);
            // Positive slip pushes right, opposing a left bank. Project the
            // body side force off the air path, and pay drag for crossflow.
            let side = right - dir * right.dot(dir);
            let q = pressure.min(3. * G);
            transverse += side * (0.44 * q * crossflow);
            drag += 0.75 * q * crossflow * crossflow;
        }
        // The wing and tail turn the velocity without doing work, even
        // when only one hand stalls. Drag cannot reverse the air path.
        let turn = transverse.length();
        let swung = if speed > 0. && turn > 0. {
            let (s, c) = (turn * dt / speed).sin_cos();
            rel * c + transverse * (speed * s / turn)
        } else {
            rel
        };
        let dir = swung.normalize_or(dir);
        let muscle = self.stroke(&wing, dir, speed, power, dt);
        self.v = air + swung + dt * (muscle - dir * drag.min(speed / dt) - Vec3::Y * G);
        self.attitude(&wing, pitch_error, ratio, gust, air.y, dt);
        let rel = self.v - air;
        self.speed = rel.length();
        let flat = rel.xz().length();
        if flat > 0.8 {
            self.yaw = rel.x.atan2(-rel.z) + self.slip;
        } else if self.slip != previous_slip {
            self.yaw += self.slip - previous_slip;
        }
    }
}

// Quasi-steady strip model in the turning wind frame. Axes are along
// the path, along the spar to starboard, and normal to both. The pilot
// controls collective incidence and a spanwise gradient, NOT body rates.
struct Flow {
    speed: f32,
    trim_speed: f32,
    // 1/2 rho times exposed reference area / mass.
    scale: f32,
    demand: f32,
    onset: f32,
    command: f32,
    pitch_error: f32,
    gust: f32,
    profile: f32,
    induced: f32,
    cushion: f32,
    power: f32,
}

#[derive(Default)]
struct Loads {
    // Specific forces (m/s²) and moments divided by inertia (rad/s²).
    normal: f32,
    side: f32,
    drag: f32,
    roll: f32,
    pitch: f32,
    yaw: f32,
    separated: f32,
    // Moving minus stationary wing, along path and normal to the spar.
    cyclic: Vec2,
}

impl Bird {
    fn sections(&self, flow: Flow) -> Loads {
        let (_, area, span, hz) = self.kind.anatomy();
        let open = 1. - self.fold;
        let radius = 0.5 * span * open;
        let aspect = span * span / area;
        // Finite-wing lift slope. The long, narrow sail also changes its
        // incidence less under load than a broad, slotted wing.
        let slope = TAU * aspect / (aspect + 2.);
        let compliance = (7. / aspect).clamp(0.5, 1.3);
        let ratio = flow.speed / flow.trim_speed;
        let bearing = ratio.min(1.).powi(2);
        let velocity = flow.speed.max(0.32 * flow.trim_speed);
        // Feather roots yield at high q. Limit both the load per strip and
        // the rate derivative: a tiny jay coming out of an eagle-speed dive
        // mustn't reverse its roll momentum in one step. Moments are about
        // the breast; folding in the massive proximal bones reduces Ixx.
        let limit = (if self.kind == Kind::Falcon { 3.4 } else { 2.7 }) * G / 0.55;
        let roll_inertia = span * span * (0.004 + 0.010 * open * open);
        let pitch_inertia = 0.009 * span * span;
        let yaw_inertia = roll_inertia + pitch_inertia;
        let gain = flow.scale * flow.speed * slope * 0.26 * radius * radius / roll_inertia;
        let yield_factor = 1. / (1. + (gain / 38.).powi(2)).sqrt();
        // Most of the requested angle comes from incidence at the shoulder,
        // not the whole bird. Pitch lag still changes the airfoil angle,
        // especially on the inner wing. Unload the wrists in a stoop.
        let body = flow.pitch_error.clamp(-0.30, 0.30) * 0.46 * bearing / (ratio * ratio).max(1.);
        let control = (flow.command * radius / velocity).clamp(-0.29, 0.29);
        let (swing, lag) = match self.kind {
            Kind::Albatross => (0.28, 0.56),
            Kind::Hawk => (0.90, 0.83),
            Kind::Kite => (0.72, 1.05),
            Kind::Jay => (1.03, 0.60),
            Kind::Eagle => (0.93, 0.92),
            Kind::Falcon => (0.83, 0.70),
            Kind::Owl => (0.94, 0.88),
        };
        let frequency = TAU * hz * (0.12 + 0.88 * self.effort);
        let sweep_rate = frequency * self.effort * swing;
        let arm_rate = self.phase.cos() * sweep_rate;
        let hand_rate = (self.phase - lag).cos() * sweep_rate;
        let mut out = Loads::default();
        let mut cyclic_moment = Vec3::ZERO;
        // Midpoints on a tapered half-planform; weights include the chord
        // and sum to half the area. Its area centroid is at 7/16 semispan.
        // Sum mirrors in pairs so that zero input stays exactly symmetric.
        for (eta, weight) in [
            (0.125_f32, 0.155),
            (0.375, 0.145),
            (0.625, 0.12),
            (0.875, 0.08),
        ] {
            let r = eta * radius;
            let hand = (eta - 0.42).max(0.);
            let offset = 0.4375 - eta;
            // Aerodynamic centre sweeps aft under flex and tuck. The tail
            // balances the steady moment at the planform centroid.
            let arm = span * offset * (0.055 + 0.13 * self.fold + 0.06 * self.flex.x);
            let dihedral = (0.085 * compliance + eta * self.flex.x).clamp(-0.15, 0.28);
            let wash = offset * (0.085 + 0.24 * self.flex.x) * compliance;
            let base = flow.demand + body * (1.35 - eta) + wash * flow.demand.clamp(-1., 1.);
            let beat_speed = -radius * (arm_rate * (eta - hand) + hand_rate * hand);
            let strip = |side: f32| {
                // Positive downwash relative to the feather raises incidence:
                // descending right wing, rising air, or elastic recoil. Gust
                // samples are at ±0.4 span; interpolate, do not query terrain.
                let bend_rate = self.flex_rate.x - side * self.flex_rate.y;
                let down = side * (self.roll_rate * r + flow.gust * eta / 1.6)
                    - self.pitch_rate * arm
                    - bend_rate * r * eta * 0.28;
                let local = (flow.speed * flow.speed + down * down).sqrt();
                let inflow = down / velocity.max(local);
                // The outer primaries fan to dump load before a stalled
                // hand can reverse the roll command. Wash-in is limited on
                // the loaded side, wash-out remains available on the other.
                let twist = -side * eta * (control - 0.018 * self.flex.y);
                let delta = slope * yield_factor * (inflow + twist);
                let angle = base
                    + delta.clamp(
                        (-flow.onset - base).min(0.) - 0.04,
                        (flow.onset - base).max(0.) + 0.04,
                    );
                // In separated flow, dumping one hand can't reattach it
                // instantly. Keep the lost circulation and vary exposed
                // load instead, so differential control doesn't reverse.
                let separated = ((angle.abs().max(base.abs()) - flow.onset) / 0.46).clamp(0., 1.);
                let attached = base.clamp(-1.32, 1.32) + angle - base;
                let cl = attached.clamp(-1.32, 1.32) * (1. - 0.69 * separated) * open;
                // q times cos(inflow) projects the sectional normal force
                // onto the path-normal plane. Ignore positive axial work
                // from passive motion, charge the profile and vortex losses.
                let q = flow.scale * flow.speed * local;
                let normal = (q * cl).clamp(-limit, limit) * flow.cushion;
                let drag = q * (flow.profile + flow.induced * cl * cl + 0.46 * separated);
                let cyclic = if flow.power > 0. {
                    // Flapping changes both section speed and the direction
                    // in which circulation acts. On the return stroke the
                    // primaries rotate edge-on and reduce the working area.
                    let w = down + beat_speed;
                    let moving = (flow.speed * flow.speed + w * w).sqrt();
                    let sin = w / velocity.max(moving);
                    let feather = 1. - 0.82 * (-sin).max(0.) * eta;
                    let moving_cl = (cl + (0.85 - 0.35 * eta) * sin * open).clamp(-1.32, 1.32);
                    let line = moving * moving_cl * feather;
                    vec2(
                        line * w - local * cl * down,
                        (line - local * cl) * flow.speed,
                    ) * flow.scale
                } else {
                    Vec2::ZERO
                };
                (normal, drag, separated, cyclic)
            };
            let (nl, dl, sl, fl) = strip(-1.);
            let (nr, dr, sr, fr) = strip(1.);
            out.normal += weight * (nl + nr);
            out.side += weight * (nl - nr) * dihedral;
            out.drag += weight * (dl + dr);
            out.separated += weight * (sl + sr);
            out.roll += weight * (nl - nr) * r / roll_inertia;
            out.pitch += weight * (nl + nr) * arm / pitch_inertia;
            out.yaw += weight * (dr - dl) * r / yaw_inertia;
            out.cyclic += weight * (fl + fr);
            cyclic_moment += weight
                * vec3(
                    (fl.y - fr.y) * r / roll_inertia,
                    (fl.y + fr.y) * arm / pitch_inertia,
                    (fl.x - fr.x) * r / yaw_inertia,
                );
        }
        // Only the unsteady part of the pressure survives wake averaging.
        // Apply the same gain to the pulse and its moment about the breast.
        let gain = 0.31 * flow.power * 8. / out.cyclic.length().max(8.);
        out.cyclic *= gain;
        out.roll += gain * cyclic_moment.x;
        out.pitch += gain * cyclic_moment.y;
        out.yaw += gain * cyclic_moment.z;
        out
    }

    fn attitude(&mut self, wing: &Loads, error: f32, ratio: f32, gust: f32, wind_y: f32, dt: f32) {
        let span = self.kind.span();
        // Aerodynamic roll damping comes from the local incidence of the
        // rotating spar. Joint damping arrests a spin even in dead air.
        self.roll_rate =
            ((self.roll_rate + dt * wing.roll) / (1. + dt * (1.3 + 5. * self.fold))).clamp(-8., 8.);
        self.bank = (self.bank + self.roll_rate * dt).clamp(-MAX_BANK, MAX_BANK);
        if self.bank.abs() == MAX_BANK && self.bank * self.roll_rate > 0. {
            self.roll_rate = 0.;
        }
        // Tail static margin and rate damping about the trim attitude.
        // Opening the fan stiffens the short-period response, sweeping the
        // wing back reduces it. Backward Euler for the stiff restoring pair.
        let authority = ratio * ratio / (0.45 + ratio * ratio);
        let omega = (6. + 11. * authority) * (1. + 0.25 * self.brake - 0.25 * self.fold)
            / span.sqrt().clamp(0.8, 1.35);
        let restore = omega * omega;
        self.pitch_rate = ((self.pitch_rate + dt * (wing.pitch - restore * error))
            / (1. + dt * (1.72 * omega + dt * restore)))
            .clamp(-8., 8.);
        self.pitch = (self.pitch + dt * self.pitch_rate).clamp(-1.8, 1.95);

        // Two elastic modes. Flex velocity feeds the next local flow, not
        // just the rig; the differential mode also alters feather incidence.
        let load = (wing.normal + wing.cyclic.y) / G - 1.;
        let bend = (0.14 * load + 0.024 * wind_y).clamp(-0.19, 0.31);
        let twist = (0.043 * self.roll_rate + 0.05 * self.bank - 0.75 * gust).clamp(-0.19, 0.19);
        let frequency = 16. / span.sqrt();
        let target = vec2(bend, twist) * (1. - self.fold);
        self.flex_rate +=
            ((target - self.flex) * frequency - self.flex_rate * 1.25) * frequency * dt;
        self.flex += self.flex_rate * dt;
    }

    fn stroke(&self, wing: &Loads, dir: Vec3, speed: f32, power: f32, dt: f32) -> Vec3 {
        // No payment from a fading animation or from a released key.
        if power <= 0. {
            return Vec3::ZERO;
        }
        let (mass, _, _, _) = self.kind.anatomy();
        let ratio = speed / self.kind.trim();
        let support = (1.3 - ratio).clamp(0., 1.);
        let up = stroke_up(dir, self.forward(), self.bank);
        let level = point(dir.xz(), 0.).normalize_or(self.forward());
        let ease = (0.95 - ratio).clamp(0., 0.5) * dir.y.max(0.);
        let drive = dir.lerp(level, ease).normalize_or(dir);
        // A quasi-steady section alone loses all vertical authority at
        // zero advance speed. Superpose the moving-sheet increment on a
        // momentum jet (air accelerated back and down through the stroke
        // disk). Keep the cyclic load bounded as forward speed rises.
        let beat = power * (1. - 0.52 * self.phase.cos());
        let pulse =
            drive * wing.cyclic.x + banked_lift(dir, self.forward(), self.bank) * wing.cyclic.y;
        let (jet, peak, watts) = if self.kind == Kind::Eagle {
            (
                eagle_stroke(drive, up, speed, support, beat) / mass,
                EAGLE_PEAK_FORCE / mass,
                EAGLE_PEAK_POWER / mass,
            )
        } else {
            (
                (drive * 3.6 + up * (3.4 * support)) * beat,
                9.,
                8. * self.kind.trim(),
            )
        };
        // Budget both the lift and thrust together. Include the half-step
        // impulse in the speed bound so even a start at rest pays for work.
        let force = peak * power;
        let work = watts * power / (speed + 0.5 * dt * force).max(0.01);
        (jet + pulse).clamp_length_max(force.min(work))
    }
}

// Same minimum upward normal as rock landings (4:3 grade).
const FOOTING: f32 = 0.6;

impl Kind {
    // Only a penetrating step needs this check. A shelf at the destination
    // cannot support a step that entered a wall on the way there.
    fn vale_face(self, land: Range, from: Vec3, start: &Surface, to: Vec3, end: &Surface) -> Vec3 {
        // The metre triangles split at integer x, z and x-z. Work relative
        // to the starting cell to keep precision on the diagonal. Reflect
        // each axis into the direction of travel to find its next edge.
        let axes = |p: Vec2| vec3(p.x, p.y, p.x - p.y);
        let delta = axes(to.xz() - from.xz());
        let origin = axes(from.xz() - from.xz().floor()) * delta.signum();
        let distance = Vec3::ONE - (origin - origin.floor());
        let destination = || Self::vale_normal(land, to.xz(), self.floats(end));
        if delta.abs().cmplt(distance).all() && self.floats(start) == self.floats(end) {
            return destination();
        }
        let stride = delta.abs().max(Vec3::splat(f32::MIN_POSITIVE)).recip();
        let mut edges = distance * stride;

        // Bed and inland water are linear inside each triangle. Approximate
        // swell by its chord for entry order only, never for support.
        let gaps = |y: f32, s: &Surface| {
            Vec2::splat(y) - (vec2(s.bed, s.water_y) + vec2(0.133, 0.036) * self.span())
        };
        let entry = |a: f32, b: f32| {
            if b < 0. && b < a {
                a.max(0.) / (a - b)
            } else {
                f32::INFINITY
            }
        };
        let mut a = gaps(from.y, start);
        let mut lo = 0.;
        // Even a 120 m/s fixed step crosses at most four grid lines.
        for _ in 0..8 {
            let hi = edges.min_element().min(1.);
            let b = if hi == 1. {
                gaps(to.y, end)
            } else {
                let p = from + (to - from) * hi;
                gaps(p.y, &land.surface(p.xz()))
            };
            let bed = entry(a.x, b.x);
            let water = entry(a.y, b.y);
            if bed.min(water).is_finite() {
                // Sample inside the crossed face, not on its shared edge
                // where vale_normal deliberately prefers the flatter side.
                let mid = from.xz() + (to.xz() - from.xz()) * ((lo + hi) * 0.5);
                let floats = water < bed;
                let face = Self::vale_normal(land, mid, floats);
                if face.y < FOOTING || (hi == 1. && floats == self.floats(end)) {
                    return face;
                }
            }
            if hi == 1. {
                break;
            }
            edges = Vec3::select(edges.cmpeq(Vec3::splat(hi)), edges + stride, edges);
            lo = hi;
            a = b;
        }
        destination()
    }

    fn vale_normal(land: Range, p: Vec2, floats: bool) -> Vec3 {
        if floats && land.marine(p) > 0. {
            return point(-crate::ocean::motion(land, p).1, 1.).normalize();
        }
        // Match Vale::surface's metre triangles. Select the supporting
        // plane here, not independently at each vertex of a shallow bank.
        let height = |v| {
            if floats {
                land.surface(v).water_y
            } else {
                land.bed(v)
            }
        };
        let mut best = Vec3::ZERO;
        let mut facet = |origin: Vec2, side: Vec2| {
            let mid = height(origin + side);
            let a = mid - height(origin);
            let b = height(origin + 1.) - mid;
            let slope = side * a + (Vec2::ONE - side) * b;
            let normal = point(-slope, 1.).normalize();
            if normal.y > best.y {
                best = normal;
            }
        };
        // On a shared edge or vertex, any incident shelf can support us.
        let q = p.floor();
        let f = p - q;
        if f.x >= f.y {
            facet(q, Vec2::X);
        }
        if f.y >= f.x {
            facet(q, Vec2::Y);
        }
        if f.x == 0. {
            facet(q - Vec2::X, Vec2::X);
        }
        if f.y == 0. {
            facet(q - Vec2::Y, Vec2::Y);
        }
        if f == Vec2::ZERO {
            facet(q - 1., Vec2::X);
            facet(q - 1., Vec2::Y);
        }
        best
    }
}

/// Aim the same leg impulse higher into a headwind (given as a fraction of
/// trim speed): opening wings load at once in moving air, so less of the
/// push has to buy airspeed. Still air and tailwinds leave it unchanged.
fn leg_lean(jump: Vec3, forward: Vec3, headwind: f32) -> Vec3 {
    if !headwind.is_finite() || headwind <= 0. {
        return jump;
    }
    let (along, rise) = (jump.dot(forward), jump.y);
    if along <= 0. || rise <= 0. {
        return jump;
    }
    let (sin, cos) = (0.2 * (2. * headwind).min(1.)).sin_cos();
    let rest = jump - forward * along - Vec3::Y * rise;
    rest + forward * (along * cos - rise * sin).max(0.) + Vec3::Y * (along * sin + rise * cos)
}

/// Unit support axis of a low-speed stroke: straight up with level wings,
/// rolled about the horizontal air path toward the lowered wing.
fn stroke_up(dir: Vec3, heading: Vec3, bank: f32) -> Vec3 {
    let side = point(dir.xz(), 0.)
        .cross(Vec3::Y)
        .normalize_or(heading.cross(Vec3::Y));
    let (sin, cos) = if bank.is_finite() {
        bank.clamp(-MAX_BANK, MAX_BANK).sin_cos()
    } else {
        (0., 1.)
    };
    Vec3::Y * cos + side * sin
}

fn eagle_stroke(dir: Vec3, up: Vec3, speed: f32, stroke: f32, beat: f32) -> Vec3 {
    // One force budget for thrust and support; |F| times airspeed bounds F dot v.
    let axis = dir + up * (0.95 * stroke);
    let limit = EAGLE_PEAK_POWER / speed.max(EAGLE_PEAK_POWER / EAGLE_PEAK_FORCE);
    let drive = (beat / 1.62).clamp(0., 1.);
    axis * (limit * drive / axis.length().max(1.))
}

fn banked_lift(dir: Vec3, heading: Vec3, bank: f32) -> Vec3 {
    // Use the wind frame, with body heading only to resolve vertical flow.
    let side = dir.cross(Vec3::Y).normalize_or(heading.cross(Vec3::Y));
    let up = side.cross(dir).normalize();
    let right = dir.cross(up);
    let (sin, cos) = bank.sin_cos();
    up * cos + right * sin
}

#[cfg(test)]
mod tests {
    use super::*;

    // One input sample, then coast. A hop never uses this path.
    fn tap(b: &mut Bird, land: Range) {
        let dt = 1. / HZ as f32;
        for i in 0..HZ / 2 {
            let input = Stick {
                beat: i == 0,
                ..Stick::default()
            };
            b.tick(land, i as f32 * dt, input, dt);
            if !b.walking {
                break;
            }
            assert!(b.push.is_some() && b.still == 0.);
        }
        assert!(!b.walking && b.push.is_none() && b.reach > 0.9);
    }

    #[test]
    fn rotating_spar_damps_roll_and_pays_extra_induced_drag() {
        for kind in Kind::ALL {
            let mut b = Bird::new(Range::new(0));
            b.kind = kind;
            b.v = b.forward() * kind.trim();
            let mut steady = b;
            let dt = 1. / HZ as f32;
            steady.fly(Vec3::ZERO, Stick::default(), dt);
            for side in [-1., 1.] {
                let mut spinning = b;
                spinning.roll_rate = side;
                spinning.fly(Vec3::ZERO, Stick::default(), dt);
                assert!(spinning.roll_rate * side > 0. && spinning.roll_rate.abs() < 1.);
                let air_work = |bird: Bird| (bird.v + Vec3::Y * G * dt).length_squared();
                assert!(air_work(spinning) < air_work(steady));
            }
        }
    }

    #[test]
    fn a_pitch_disturbance_loads_the_wing_and_restores_the_nose() {
        for kind in Kind::ALL {
            let disturbed = |pitch| {
                let mut b = Bird::new(Range::new(0));
                b.kind = kind;
                b.v = b.forward() * kind.trim();
                b.pitch = pitch;
                b.fly(Vec3::ZERO, Stick::default(), 1. / HZ as f32);
                b
            };
            let (up, down) = (disturbed(0.25), disturbed(-0.15));
            assert!(up.v.y > down.v.y);
            assert!(up.pitch_rate < 0. && down.pitch_rate > 0.);
        }
    }

    #[test]
    fn stroke_work_includes_the_impulse_even_from_rest() {
        let dt = 1. / HZ as f32;
        for kind in Kind::ALL {
            let mut b = Bird::new(Range::new(0));
            b.kind = kind;
            let (force, power) = if kind == Kind::Eagle {
                let mass = kind.anatomy().0;
                (EAGLE_PEAK_FORCE / mass, EAGLE_PEAK_POWER / mass)
            } else {
                (9., 8. * kind.trim())
            };
            let wing = Loads {
                cyclic: vec2(2., 1.),
                ..Loads::default()
            };
            for speed in [0., kind.trim(), 90.] {
                for effort in [0., 0.25, 1.] {
                    b.phase = PI;
                    let a = b.stroke(&wing, b.forward(), speed, effort, dt);
                    assert!(a.is_finite() && a.length() <= force * effort + 1e-5);
                    let work_rate = speed * a.dot(b.forward()) + 0.5 * dt * a.length_squared();
                    assert!(work_rate <= power * effort + 1e-4);
                }
            }
        }
    }

    #[test]
    fn a_flap_during_a_hop_is_only_an_airborne_stroke() {
        let land = Range::new(47);
        let dt = 1. / HZ as f32;
        let beat = Stick {
            beat: true,
            ..Stick::default()
        };
        for kind in Kind::ALL {
            let mut b = Bird::new(land);
            b.kind = kind;
            b.pos = point(Vec2::ZERO, kind.contact_height(&land.surface(Vec2::ZERO)));
            b.v = Vec3::ZERO;
            b.walking = true;
            b.fold = 1.;
            let mut launch = b;
            tap(&mut launch, land);
            assert!(!launch.walking && launch.v.y > 3.);
            let hop = Stick {
                hop: true,
                ..Stick::default()
            };
            b.tick(land, 0., hop, dt);
            assert!((0.002..0.55).contains(&b.clearance(land)));
            // Same air, ground effect and initial momentum; only gait differs.
            let mut air = b;
            air.walking = false;
            air.tick(land, dt, beat, dt);
            b.tick(land, dt, beat, dt);
            assert!(!b.walking && b.v == air.v && b.pos == air.pos);
        }
    }

    #[test]
    fn hop_catches_only_the_adjacent_grip_on_the_foot_sweep() {
        let land = Range::new(47);
        let dt = 1. / HZ as f32;
        let mut b = crate::summit::eagle(land);
        let target = b.perch.expect("grove grip");
        // Parallel launch rail one ballistic hop from real, collidable wood.
        let axis = (target.tip - target.joint).normalize();
        let across = axis.cross(Vec3::Y);
        let dir = across * across.dot(b.forward()).signum();
        let shift = dir * (2.8 * 2.8 / G);
        b.perch = Some(Perch {
            root: target.root + shift,
            joint: target.joint + shift,
            tip: target.tip + shift,
            ..target
        });
        let departure = b.perch;
        b.pos += shift;
        b.yaw = (-dir.x).atan2(dir.z);
        let mut u = Stick {
            hop: true,
            pull: 1.,
            flare: true,
            ..Stick::default()
        };
        b.tick(land, 0., u, dt);
        assert_eq!(b.released, departure);
        assert!(!b.walking && b.v.length() <= 2.8 && b.v.y > 0.);
        u.hop = false;
        u.pull = 0.;
        for i in 1..HZ {
            let mut blocked = b;
            let t = i as f32 * dt;
            b.tick(land, t, u, dt);
            if b.perch.is_some() {
                assert_eq!(b.perch, Some(target));
                assert!(t < REGRIP && b.walking && b.v == Vec3::ZERO);
                // Identical approach with this grip excluded gives the free
                // endpoint. Contact must lie on that step, not on a magnet.
                let from = blocked.pos;
                blocked.released = Some(target);
                blocked.tick(land, t, u, dt);
                assert!(blocked.perch.is_none() && from.y >= b.pos.y && blocked.pos.y < b.pos.y);
                let fraction = (from.y - b.pos.y) / (from.y - blocked.pos.y);
                assert!(b.pos.distance(from.lerp(blocked.pos, fraction)) < 0.001);
                return;
            }
        }
        panic!("missed adjacent bough: {b:?}");
    }

    #[test]
    fn swimmers_relax_to_current_plus_paddle() {
        let land = Range::highlands(3);
        let vale = crate::drainage::Vale::new(land);
        let dt = 1. / HZ as f32;
        for x in [-829., -65., 151., 1442., 2350.] {
            let p = vale.river(x);
            let s = land.surface(p);
            let flow = vale.current(p, s.water_y - s.bed);
            for pull in [0., 1.] {
                let mut b = Bird::new(land);
                b.pos = point(p, b.kind.contact_height(&s));
                b.v = Vec3::ZERO;
                b.walking = true;
                b.yaw = PI * 0.5;
                let stick = Stick {
                    pull,
                    ..Stick::default()
                };
                let target = flow + Vec2::X * (0.9 * pull);
                for i in 0..HZ {
                    b.tick(land, i as f32 * dt, stick, dt);
                    assert!(b.walking && b.clearance(land).abs() < 0.002);
                    if i == 0 {
                        assert!(b.v.xz().length() <= target.length() * 0.1);
                    }
                }
                assert!(b.v.xz().distance(target) < 0.16);
                if pull == 0. {
                    if x == -829. || x == 1442. {
                        assert_eq!(b.pos.xz(), p);
                    } else {
                        assert!(b.pos.x > p.x + 0.1);
                    }
                }
                let travel = (b.pos.xz() - p).dot(target.normalize_or_zero());
                assert!((travel - target.length() * 0.91).abs() < 0.13);
            }
        }
    }

    #[test]
    fn paddling_through_the_gate_tracks_even_a_falling_swell() {
        let mut land = Range::highlands(47);
        let gate = land.vale.expect("highlands").gate;
        let dt = 1. / HZ as f32;
        let mut b = Bird::new(land);
        b.kind = Kind::Albatross;
        b.walking = true;
        b.yaw = PI * 0.5;
        b.v = Vec3::ZERO;
        let p = gate + vec2(202., 0.);
        b.pos = point(p, b.kind.contact_height(&land.surface(p)));
        let paddle = Stick {
            pull: 1.,
            ..Stick::default()
        };
        for _ in 0..10 * HZ {
            land.sea_time += dt;
            assert!(b.tick(land, land.sea_time, paddle, dt));
            let q = b.pos.xz();
            let (rate, slope) = crate::ocean::motion(land, q);
            assert!(b.walking && b.kind.floats(&land.surface(q)));
            assert!(b.clearance(land).abs() < 1e-5);
            assert!((b.v.y - rate - slope.dot(b.v.xz())).abs() < 1e-5);
        }
        assert!(b.pos.x > p.x + 8.);
    }

    #[test]
    fn crossing_tail_against_bank_steepens_glide_without_free_energy() {
        for kind in Kind::ALL {
            for hz in [60, 120, 240] {
                let dt = 1. / hz as f32;
                let glide = |side: f32| {
                    let mut b = Bird::new(Range::new(0));
                    b.kind = kind;
                    b.pos = Vec3::ZERO;
                    b.v = vec3(0., -1., -kind.trim());
                    for tick in 0..6 * hz {
                        let tail = if tick < 4 * hz { side } else { 0. };
                        let energy = 0.5 * b.v.length_squared();
                        b.fly(
                            Vec3::ZERO,
                            Stick {
                                tail,
                                roll: -0.17 * tail,
                                ..Default::default()
                            },
                            dt,
                        );
                        b.pos += b.v * dt;
                        assert!(0.5 * b.v.length_squared() + G * b.v.y * dt <= energy + 0.0001);
                        if tick == 3 * hz && side != 0. {
                            let path = b.v.x.atan2(-b.v.z);
                            assert!((b.yaw - path) * side > 0.2 && path.abs() < 0.25);
                        }
                    }
                    assert!(b.slip.abs() < 0.005);
                    b.pos
                };
                let neutral = glide(0.);
                let left = glide(-1.);
                let right = glide(1.);
                assert!(right.y < neutral.y && (right.y - left.y).abs() < 0.01);
                assert!((left.x + right.x).abs() < 0.01);
            }
        }
    }

    #[test]
    fn pose_timers_never_steer_and_rest_needs_stillness() {
        let land = Range::canyon(47);
        let dt = 1. / HZ as f32;
        let mut a = Bird::new(land);
        a.pos = glam::vec3(0., 180., -224.);
        a.pos.y = a.support(land).bed + 0.23;
        a.v = -Vec3::Y * 2.;
        let mut b = a;
        (b.reach, b.settle, b.still, b.wade) = (1., 1., 40., 3.);
        for i in 0..2 * HZ {
            let u = Stick {
                flare: i < 20,
                ..Stick::default()
            };
            a.tick(land, i as f32 * dt, u, dt);
            b.tick(land, i as f32 * dt, u, dt);
            assert!(a.pos == b.pos && a.v == b.v && a.yaw == b.yaw);
        }
        assert!(a.walking && a.still > 1. && a.settle < 0.01 && a.reach < 0.01);
        let turn = Stick {
            roll: 0.2,
            ..Stick::default()
        };
        a.tick(land, 2., turn, dt);
        assert!(a.still == 0.);
    }

    #[test]
    fn arch_supports_a_landing_but_not_a_bird_below_it() {
        let dt = 1. / HZ as f32;
        let land = Range::canyon(47);
        let mut b = Bird::new(land);
        let sky = glam::vec3(0., 200., -224.);
        let river = sky - 200. * Vec3::Y;
        let (t, _) = crate::arch::hit(land, sky, river, 0.).unwrap();
        b.pos = sky.lerp(river, t) + Vec3::Y * 0.27;
        b.v = -Vec3::Y;
        for i in 0..HZ {
            b.tick(land, i as f32 * dt, Stick::default(), dt);
        }
        assert!(b.walking && b.pos.y > 50. && b.clearance(land).abs() < 0.002);
        let (t, _) = crate::arch::hit(land, river, sky, 0.).unwrap();
        let roof = river.lerp(sky, t);
        b.pos = roof - Vec3::Y * 0.25;
        b.v = Vec3::Y * 35.;
        b.walking = false;
        b.tick(land, 1., Stick::default(), dt);
        assert!(!b.walking && b.pos.y < roof.y && b.v.y < 0. && b.fatigue > 0.);
    }

    #[test]
    fn fast_feet_touch_the_crown_before_the_tips_and_steep_faces_deflect() {
        let land = Range::canyon(47);
        let dt = 1. / HZ as f32;
        let mut b = Bird::new(land);
        b.pos = glam::vec3(0., 180., -224.);
        b.pos.y = b.support(land).bed + 0.23;
        b.v = -Vec3::Y * 36.;
        b.tick(land, 0., Stick::default(), dt);
        assert!(b.walking && b.fatigue > 0. && b.v.y == 0.);

        let p = (30..90)
            .map(|x| glam::vec2(x as f32, -140.))
            .find(|p| land.slope(*p).length() > 3.)
            .unwrap();
        let mut b = Bird::new(land);
        b.pos = point(p, b.kind.contact_height(&land.surface(p)) + 0.003);
        b.v = -Vec3::Y * 2.;
        b.tick(land, 0., Stick::default(), dt);
        assert!(!b.walking && b.clearance(land) >= -0.001);
    }

    #[test]
    fn falling_water_cannot_lift_a_swimmer_or_support_a_landing() {
        let land = Range::highlands(0);
        let river = land.vale.unwrap();
        let dt = 1. / HZ as f32;
        let mut b = Bird::new(land);
        let p = river.river(-431.);
        b.pos = point(p, b.kind.contact_height(&land.surface(p)));
        b.yaw = -PI * 0.5;
        b.walking = true;
        b.v = Vec3::ZERO;
        let pool = b.pos;
        let paddle = Stick {
            pull: 1.,
            ..Stick::default()
        };
        for i in 0..3 * HZ {
            b.tick(land, i as f32 * dt, paddle, dt);
            assert!(b.walking && b.pos.y <= pool.y + 0.01 && b.clearance(land).abs() < 0.002);
        }
        assert!(b.pos.x < pool.x - 0.8 && b.v.y.abs() < 0.01);

        let face = river.river(-440.);
        b.pos = point(face, b.kind.contact_height(&land.surface(face)) + 0.1);
        b.walking = false;
        b.v = -Vec3::X * b.kind.trim();
        let height = b.pos.y;
        assert!(b.tick(land, 0., Stick::default(), dt));
        assert!(!b.walking && b.pos.y <= height + 0.002 && b.clearance(land) >= 0.);

        // One step spans the crest. Hit the sheet below the rim, but
        // allow the same approach to clear it and settle on the lake.
        let p = river.river(-447.95);
        let high = b.kind.contact_height(&land.surface(river.river(-449.)));
        for (offset, sink, lands) in [(-0.1, 0., false), (0.016, -3., true)] {
            let mut flyer = Bird::new(land);
            flyer.pos = point(p, high + offset);
            flyer.yaw = -PI * 0.5;
            flyer.v = vec3(-18., sink, 0.);
            assert!(flyer.tick(land, 0., Stick::default(), dt));
            assert_eq!(flyer.walking, lands);
            assert!(flyer.pos.y <= high + offset + 0.005 && flyer.clearance(land) >= -0.002);
        }

        // Strike obliquely towards the higher side of a warped sheet. The
        // wall can reject the approach but not the whole sideways step.
        let p = river.river(-440.5);
        let level = |z| land.surface(p + Vec2::Y * z).water_y;
        let side = (level(0.1) - level(-0.1)).signum();
        b.pos = point(p, b.kind.contact_height(&land.surface(p)));
        b.v = vec3(-1., 0., 8. * side);
        assert!(b.tick(land, 0., Stick::default(), dt));
        assert!(!b.walking && b.clearance(land) >= 0. && (b.pos.z - p.y) * side > 0.03);

        // Exposed ribs are just as steep, even without water underfoot.
        let rib = (20..76)
            .map(|d| river.river(-432.) + Vec2::Y * d as f32)
            .find(|&q| !land.surface(q).wet() && land.bed(q - Vec2::X) - land.bed(q) > 4.)
            .unwrap();
        b.pos = point(rib, b.kind.contact_height(&land.surface(rib)));
        b.walking = true;
        b.yaw = -PI * 0.5;
        b.v = -Vec3::X * 2.;
        let start = b.pos;
        b.tick(land, 0., paddle, dt);
        assert!(b.pos.y <= start.y + 0.03 && b.clearance(land) >= -0.001);
    }

    #[test]
    fn contact_follows_the_bed_until_the_belly_floats() {
        for kind in Kind::ALL {
            let span = kind.span();
            let height = |bed: f32| {
                kind.contact_height(&Surface {
                    bed: bed * span,
                    water_y: 0.,
                }) / span
            };
            let deep = height(-2.);
            let shallows = Surface {
                bed: -0.05 * span,
                water_y: 0.,
            };
            assert!(shallows.wet() && !kind.floats(&shallows));
            assert!(kind.floats(&Surface {
                bed: -0.12 * span,
                ..shallows
            }));
            let upstream = Surface {
                bed: 38.,
                water_y: 40.,
            };
            assert!((kind.contact_height(&upstream) - 40. - deep * span).abs() < 1e-5);
            assert!(deep > 0. && deep < 0.070); // water cuts the breast, not just the legs
            assert!((height(-1.) - deep).abs() < 1e-6);
            assert!((height(1.) - 1.133).abs() < 1e-6);
            for i in -200..100 {
                let bed = i as f32 * 0.001;
                let rise = height(bed + 0.001) - height(bed);
                assert!((0.0..=0.001001).contains(&rise));
            }
        }
    }

    #[test]
    fn a_swept_foot_grips_from_above_and_lets_go_cleanly() {
        let land = Range::new(47);
        let p = Perch {
            root: vec3(0., 300., 0.),
            joint: vec3(1., 301., 0.),
            tip: vec3(6., 301., 0.),
            radius: 0.06,
        };
        let mut b = Bird::new(land);
        let foot = 0.133 * b.kind.span();
        b.v = vec3(4., -2., 0.);
        for rate in [60., 120., 240.] {
            let from = vec3(3., 301.064 + foot, 0.);
            b.pos = from + b.v / rate;
            assert!(b.catch(from, p).is_some_and(|g| g.y == 301. && g.x > 3.));
            // From underneath, or beside the grip, is a clean miss.
            for (start, end) in [(from - Vec3::Y, from), (from + Vec3::Z, b.pos + Vec3::Z)] {
                b.pos = end;
                assert!(b.catch(start, p).is_none(), "{rate}");
            }
        }
        // A descending foot already below the branch must not extrapolate
        // backwards to a crossing before this step.
        let top = vec3(3., p.joint.y + p.radius + foot, 0.);
        b.pos = top - Vec3::Y * 0.04;
        assert!(b.catch(top - Vec3::Y * 0.02, p).is_none());
        b.pos = top;
        (b.perch, b.walking, b.yaw) = (Some(p), true, std::f32::consts::FRAC_PI_2);
        let rest = b.pos;
        for _ in 0..1200 {
            b.tick(land, 0., Stick::default(), 1. / 120.);
        }
        assert!(
            b.perch.is_some() && b.pos == rest && b.v == Vec3::ZERO,
            "{b:?}"
        );
        let mut leap = b;
        tap(&mut leap, land);
        assert_eq!(leap.released, Some(p));
        assert!(leap.perch.is_none() && leap.v.y > 0., "{leap:?}");
        let walk = Stick {
            pull: 1.,
            ..Stick::default()
        };
        for _ in 0..600 {
            b.tick(land, 0., walk, 1. / 120.);
        }
        assert!(b.perch.is_none() && b.pos.is_finite(), "{b:?}");
    }
    #[test]
    fn a_grip_needs_wood_under_both_feet() {
        let land = Range::new(47);
        let b = crate::summit::eagle(land);
        let p = b.perch.expect("practice grip");
        let joint = point(b.pos.xz(), p.joint.y) - Vec3::X * 0.05;
        let short = Perch {
            joint,
            tip: joint + Vec3::X * 0.1,
            ..p
        };
        assert!(!b.fits_perch(land, short));
    }

    #[test]
    fn banked_lift_is_unit_and_perpendicular_to_airflow() {
        for flow in [
            Vec3::X,
            vec3(1., -2., -1.),
            vec3(1e-6, -1., 1e-6),
            Vec3::Y,
            -Vec3::Y,
        ] {
            let dir = flow.normalize();
            for bank in [-1., 0., 1.] {
                let lift = banked_lift(dir, -Vec3::Z, bank);
                assert!(lift.dot(dir).abs() < 1e-5, "{flow:?} {bank}: {lift:?}");
                assert!((lift.length_squared() - 1.).abs() < 1e-5, "{lift:?}");
            }
        }
    }

    #[test]
    fn albatross_can_trade_wind_shear_for_height_without_flapping() {
        let mut land = Range::ocean(47);
        let mut b = crate::ocean::launch(land);
        let mut flat = b;
        let wind = land.wind(b.pos, 0.);
        let dt = 1. / HZ as f32;
        let mut crossings = 0;
        let mut first = 0.;
        for tick in 1..=HZ * 90 {
            let time = tick as f32 * dt;
            land.sea_time = time;
            let stick = crate::ocean::cycle(b, 1.);
            assert!(!stick.beat);
            let before = b.forward();
            assert!(!b.tick(land, time, stick, dt));
            flat.fly(wind, stick, dt);
            flat.pos += flat.v * dt;
            let heading = |d: Vec3| crate::range::WIND.perp_dot(d.xz());
            if heading(before) > 0. && heading(b.forward()) <= 0. {
                crossings += 1;
                if crossings == 1 {
                    first = b.energy_height();
                }
                if crossings == 4 {
                    break;
                }
            }
        }
        assert_eq!(crossings, 4);
        assert!(b.energy_height() > first && flat.pos.y < 0.);
    }

    #[test]
    fn rested_taps_do_not_depend_on_the_idle_pose() {
        for kind in Kind::ALL {
            let tap = |phase| {
                let mut b = Bird::new(Range::new(0));
                b.kind = kind;
                b.phase = phase;
                b.v = b.forward() * kind.trim();
                for _ in 0..8 {
                    b.fly(
                        Vec3::ZERO,
                        Stick {
                            beat: true,
                            ..Default::default()
                        },
                        1. / HZ as f32,
                    );
                }
                b.v
            };
            assert!(tap(0.).distance(tap(PI)) < 1e-5);
        }
    }
    #[test]
    fn release_spends_energy_even_as_the_last_wingbeat_settles() {
        let dt = 1. / HZ as f32;
        for kind in Kind::ALL {
            let mut b = Bird::new(Range::new(0));
            b.kind = kind;
            b.v = b.forward() * kind.trim();
            for _ in 0..HZ {
                b.fly(
                    Vec3::ZERO,
                    Stick {
                        beat: true,
                        ..Stick::default()
                    },
                    dt,
                );
            }
            for _ in 0..2 * HZ {
                let before = b.v.length_squared();
                b.fly(Vec3::ZERO, Stick::default(), dt);
                assert!(b.v.length_squared() - before + 2. * G * b.v.y * dt <= 1e-4);
                assert!(b.speed.is_finite() && !b.stalled);
            }
        }
    }
    #[test]
    fn still_air_costs_height_or_speed() {
        for kind in Kind::ALL {
            let mut b = Bird::new(Range::new(8));
            b.kind = kind;
            b.v = b.forward() * kind.trim();
            let energy = |b: Bird| G * b.pos.y + 0.5 * b.v.length_squared();
            let start = energy(b);
            for _ in 0..1200 {
                b.fly(Vec3::ZERO, Stick::default(), 1. / 120.);
                b.pos += b.v / 120.;
            }
            assert!(
                energy(b) < start && b.v.y < 0. && b.speed > kind.trim() * 0.75,
                "{b:?}"
            );
        }
    }

    #[test]
    fn trim_trades_speed_for_sink_without_power() {
        for kind in Kind::ALL {
            for roll in [0., 0.45] {
                let glide = |trim| {
                    let mut b = Bird::new(Range::new(8));
                    b.kind = kind;
                    b.v = b.forward() * kind.trim();
                    let stick = Stick {
                        trim,
                        roll,
                        ..Stick::default()
                    };
                    let mut sink = 0.;
                    for tick in 0..2400 {
                        let before = b.v.length_squared();
                        b.fly(Vec3::ZERO, stick, 1. / 120.);
                        assert!(b.v.length_squared() - before + 2. * G * b.v.y / 120. <= 0.);
                        assert!(!b.stalled);
                        if tick >= 1800 {
                            sink -= b.v.y / 600.;
                        }
                    }
                    (b.speed, sink)
                };
                let (slow, search) = glide(-1.);
                let (cruise, sink) = glide(0.);
                let (fast, crossing) = glide(1.);
                assert!(slow < cruise && cruise < fast && search < sink && sink < crossing);
            }
        }
    }
    #[test]
    fn search_does_not_cycle_the_stall_warning_when_banking() {
        for kind in Kind::ALL {
            let mut b = Bird::new(Range::new(47));
            b.kind = kind;
            b.v = b.forward() * kind.trim();
            for tick in 0..1800 {
                let roll = if tick < 840 { 0. } else { 0.76 };
                b.fly(
                    Vec3::ZERO,
                    Stick {
                        trim: -1.,
                        roll,
                        ..Stick::default()
                    },
                    1. / 120.,
                );
                assert!(!b.stalled, "{kind:?} at {tick}");
            }
        }
    }

    #[test]
    fn pilot_axes_steer_independently_and_pitch_trades_speed_for_height() {
        for kind in Kind::ALL {
            let fly = |pull, roll, tail, speed| {
                let mut b = Bird::new(Range::new(1));
                b.kind = kind;
                b.v = b.forward() * (kind.trim() * speed);
                let u = Stick {
                    guided: true,
                    pull,
                    roll,
                    tail,
                    ..Stick::default()
                };
                for _ in 0..36 {
                    b.fly(Vec3::ZERO, u, 1. / 120.);
                }
                b
            };
            assert!(!fly(1., 0., 0., 0.65).stalled, "{kind:?} after launch");
            let down = fly(-1., 0., 0., 1.);
            let up = fly(1., 0., 0., 1.);
            assert!(down.pitch < 0. && up.pitch > 0. && !up.stalled, "{kind:?}");
            assert!(down.v.y < 0. && up.v.y > 0. && down.speed > up.speed);
            for side in [-1., 1.] {
                let bank = fly(0., side, 0., 1.);
                let yaw = fly(0., 0., side, 1.);
                assert!(bank.bank * side > 0. && bank.slip == 0.);
                assert!(yaw.yaw * side > 0. && yaw.bank == 0.);
            }
        }
    }
    #[test]
    fn a_slow_pull_stalls_and_releasing_recovers() {
        let mut b = Bird::new(Range::new(1));
        b.v = b.forward() * b.kind.trim() * 0.6;
        b.fly(
            Vec3::ZERO,
            Stick {
                pull: 1.,
                ..Stick::default()
            },
            1. / 120.,
        );
        assert!(b.stalled);
        for _ in 0..480 {
            b.fly(Vec3::ZERO, Stick::default(), 1. / 120.);
        }
        assert!(
            !b.stalled && b.speed > b.kind.trim() * 0.8 && b.v.y > -4.,
            "{b:?}"
        );
    }
    #[test]
    fn diving_then_banking_spends_altitude_and_changes_heading() {
        let mut b = Bird::new(Range::new(7));
        b.v = b.forward() * b.kind.trim();
        for _ in 0..240 {
            b.fly(
                Vec3::ZERO,
                Stick {
                    dive: true,
                    ..Stick::default()
                },
                1. / 120.,
            );
        }
        assert!(b.v.y < -8. && b.speed > b.kind.trim());
        for _ in 0..120 {
            b.fly(
                Vec3::ZERO,
                Stick {
                    roll: 0.6,
                    ..Stick::default()
                },
                1. / 120.,
            );
        }
        assert!(b.v.x > 1.);
    }
    #[test]
    fn banked_glide_loses_energy_at_any_step_rate() {
        // Lift may turn the velocity but never feed it: an unpowered,
        // banked glide in still air must end with less mechanical
        // energy than it started with, whatever the step size.
        let energy = |b: Bird| G * b.pos.y + 0.5 * b.v.length_squared();
        for kind in [Kind::Hawk, Kind::Eagle] {
            for rate in [60., 120., 240.] {
                let mut b = Bird::new(Range::new(3));
                b.kind = kind;
                b.v = b.forward() * b.kind.trim();
                let start = energy(b);
                let u = Stick {
                    roll: 0.5,
                    ..Stick::default()
                };
                let mut turned = 0_f32;
                for _ in 0..(6. * rate) as usize {
                    b.fly(Vec3::ZERO, u, 1. / rate);
                    b.pos += b.v / rate;
                    turned = turned.max(b.v.x);
                }
                assert!(
                    b.v.is_finite() && b.pos.is_finite() && energy(b) < start && turned > 1.,
                    "rate {rate}: {b:?}"
                );
            }
        }
    }
    #[test]
    fn bank_mirrors_vertical_shear_and_tuck_shortens_the_lever() {
        let land = Range::new(4);
        let mut b = Bird::new(land);
        b.pos.y = land.floor(Vec2::ZERO) + 100.;
        let shear = |p: Vec3| Vec3::Y * (0.1 * p.y);
        for kind in Kind::ALL {
            b.kind = kind;
            b.fold = 0.;
            b.bank = 0.7;
            assert_eq!(b.span_flow(land, |_| Vec3::Y), 0.);
            let right = b.span_flow(land, shear);
            b.bank = -b.bank;
            let left = b.span_flow(land, shear);
            assert!(right < 0. && (left + right).abs() < 1e-5);
            b.fold = TUCK;
            let tucked = b.span_flow(land, shear);
            assert!(tucked > 0. && tucked < left);
            // At full fetch both probes stay at body height even in a bank.
            assert_eq!(b.span_flow(Range::ocean(4), shear), 0.);
        }
    }

    #[test]
    fn buried_wing_disables_the_pair_before_sampling_wind() {
        let land = Range::new(4);
        let mut b = Bird::new(land);
        b.bank = PI * 0.5;
        b.pos.y = land.floor(Vec2::ZERO) + 0.2 * b.kind.span();
        assert_eq!(b.span_flow(land, |_| panic!("buried pair")), 0.);
    }

    #[test]
    fn span_difference_raises_the_more_lifted_wing_only() {
        // Positive flex.y lowers the right wing. Stronger air under the
        // right wing must raise it (flex.y < 0) and push bank away from
        // it, uniform air must do neither, and full stick must override.
        for kind in [Kind::Hawk, Kind::Eagle] {
            let run = |gust: f32, roll: f32| {
                let mut b = Bird::new(Range::new(4));
                b.kind = kind;
                b.v = b.forward() * b.kind.trim();
                b.span_gust = gust;
                let u = Stick {
                    roll,
                    ..Stick::default()
                };
                for _ in 0..240 {
                    b.fly(Vec3::ZERO, u, 1. / 120.);
                }
                b
            };
            let (right, left, level) = (run(0.3, 0.), run(-0.3, 0.), run(0., 0.));
            assert!(right.flex.y < -0.03 && right.bank < 0., "{right:?}");
            assert!(left.flex.y > 0.03 && left.bank > 0., "{left:?}");
            assert!(
                level.flex.y.abs() < 0.01 && level.bank.abs() < 0.01,
                "{level:?}"
            );
            assert!(run(0.3, 1.).bank > 0.3, "stick must beat the gust");
        }
    }
    #[test]
    fn eagle_stroke_shares_a_force_and_power_budget() {
        for speed in [0., 8., 14., 35.] {
            let force = |beat| eagle_stroke(-Vec3::Z, Vec3::Y, speed, 1., beat).length();
            let peak = force(1.62);
            assert!(peak <= EAGLE_PEAK_FORCE + 1e-4);
            assert!(speed * peak <= EAGLE_PEAK_POWER + 1e-4);
            assert!(force(0.) == 0. && force(0.5) > 0. && force(0.5) < peak);
        }
    }
    #[test]
    fn leg_impulse_keeps_its_size_and_only_steepens_into_a_headwind() {
        let forward = -Vec3::Z;
        for kind in Kind::ALL {
            let jump = kind.spring(forward);
            for head in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1., 0.] {
                assert_eq!(leg_lean(jump, forward, head), jump);
            }
            let mut last = jump;
            for head in [0.1, 0.3, 0.5, 4.] {
                let lean = leg_lean(jump, forward, head);
                assert!((lean.length() - jump.length()).abs() < 1e-3);
                assert!(lean.y >= last.y && lean.dot(forward) <= last.dot(forward));
                assert!(lean.dot(forward) > 0. && lean.x.abs() < 1e-5);
                last = lean;
            }
            assert!(last.y > jump.y);
        }
    }
    #[test]
    fn a_running_start_is_carried_through_the_launch() {
        let land = Range::new(47);
        for kind in Kind::ALL {
            let mut still = Bird::new(land);
            still.kind = kind;
            still.pos = point(Vec2::ZERO, kind.contact_height(&land.surface(Vec2::ZERO)));
            still.v = Vec3::ZERO;
            still.walking = true;
            still.fold = 1.;
            let mut run = still;
            run.v = run.forward() * 2.;
            tap(&mut still, land);
            tap(&mut run, land);
            assert!(!run.walking && !still.walking);
            let gain = (run.v - still.v).dot(run.forward());
            assert!((1.5..2.5).contains(&gain), "{kind:?} {gain}");
            assert!(run.v.y > 3. && run.v.is_finite());
        }
    }
    #[test]
    fn a_planted_push_loads_before_driving_and_stays_within_budget() {
        let land = Range::new(47);
        for rate in [60, 120, 240] {
            let dt = 1. / rate as f32;
            for kind in Kind::ALL {
                let mut b = Bird::new(land);
                b.kind = kind;
                b.pos = point(Vec2::ZERO, kind.contact_height(&land.surface(Vec2::ZERO)));
                b.v = Vec3::ZERO;
                b.walking = true;
                b.fold = 1.;
                let mut loaded = false;
                let mut drove = false;
                for i in 0..rate / 2 {
                    let old = b;
                    let input = Stick {
                        beat: true,
                        ..Stick::default()
                    };
                    b.tick(land, i as f32 * dt, input, dt);
                    if !b.walking {
                        break;
                    }
                    let (coil, drive) = b.takeoff_pose();
                    assert!(b.fold <= old.fold && b.push.is_some_and(|p| p.valid(&b)));
                    if drive == 0. {
                        assert!(!drove && b.v.xz() == Vec2::ZERO);
                        loaded |= coil > 0.5;
                    } else {
                        assert!(loaded && b.v.dot(b.forward()) > 0.);
                        drove = true;
                    }
                }
                assert!(drove && !b.walking && b.push.is_none(), "{rate} {b:?}");
                assert!(b.v.length() < kind.spring(b.forward()).length() + 0.5);
            }
        }
    }

    #[test]
    fn losing_footing_carries_only_the_work_already_done() {
        let land = Range::new(47);
        let mut b = Bird::new(land);
        b.walking = true;
        b.fold = 1.;
        b.v = Vec3::ZERO;
        b.pos.y = b.kind.contact_height(&land.surface(b.pos.xz()));
        let dt = 1. / HZ as f32;
        for tick in 0..HZ / 2 {
            b.tick(
                land,
                0.,
                Stick {
                    beat: tick == 0,
                    ..Stick::default()
                },
                dt,
            );
            if b.takeoff_pose().1 > 0.25 {
                break;
            }
        }
        let push = b.push.expect("mid-extension");
        assert!(push.pinned.y > 0. && push.pinned.y < b.kind.spring(b.forward()).y);
        // Remove the floor. Compare to the same mass already in free
        // flight at the combined support and leg-relative velocity.
        b.pos.y += 8.;
        let mut free = b;
        free.push = None;
        free.walking = false;
        free.v += push.pinned;
        for bird in [&mut b, &mut free] {
            bird.tick(land, dt, Stick::default(), dt);
        }
        assert!(!b.walking && b.push.is_none());
        assert_eq!((b.pos, b.v), (free.pos, free.v));
    }

    #[test]
    fn a_water_run_cannot_spend_the_same_impulse_twice() {
        let land = Range::ocean(12);
        let mut b = Bird::new(land);
        b.kind = Kind::Albatross;
        b.walking = true;
        let push = Push {
            progress: 0.99,
            run: true,
            pinned: Vec3::Y * 10.,
        };
        assert!(!push.valid(&b));
    }
    #[test]
    fn albatross_runs_on_the_moving_sea_and_headwind_shortens_the_run() {
        let launch = |turn: f32| {
            let mut land = Range::ocean(47);
            let dt = 1. / HZ as f32;
            let mut b = crate::ocean::launch(land);
            b.yaw += turn;
            let heading = b.forward();
            b.walking = true;
            b.pos.y = b.kind.contact_height(&land.surface(b.pos.xz()));
            b.v = Vec3::ZERO;
            b.fold = 1.;
            let mut ran = false;
            for tick in 1..=2 * HZ {
                land.sea_time = tick as f32 * dt;
                let step = Stick {
                    beat: tick == 1,
                    ..Stick::default()
                };
                b.tick(land, land.sea_time, step, dt);
                if !b.walking {
                    assert!(ran && b.push.is_none() && b.clearance(land) > 0.);
                    assert!(b.v.dot(heading) > 7. && b.pos.dot(heading) > 2.);
                    return tick;
                }
                assert!(b.clearance(land).abs() < 0.002);
                ran |= b.v.dot(heading) > 5. && b.fold < 0.4;
            }
            panic!("no release: {b:?}");
        };
        let upwind = launch(0.);
        let downwind = launch(PI);
        assert!(upwind > HZ / 2 && upwind < downwind);
    }

    #[test]
    fn jay_can_glide_out_of_a_perch_launch() {
        let land = Range::new(47);
        let mut b = crate::summit::grove(land);
        let step = 1. / HZ as f32;
        let mut air = 0;
        for tick in 1..=2 * HZ + HZ / 4 {
            let u = Stick {
                beat: air < HZ * 5 / 4,
                ..Stick::default()
            };
            b.tick(land, tick as f32 * step, u, step);
            if air == 0 && b.push.is_some() {
                continue;
            }
            assert!(!b.walking && !b.stalled, "tick {tick}: {b:?}");
            air += 1;
            if air == 2 * HZ {
                break;
            }
        }
        assert_eq!(air, 2 * HZ);
    }
    #[test]
    fn banked_stroke_support_is_unit_and_leans_to_the_lowered_wing() {
        let heading = -Vec3::Z;
        for dir in [heading, vec3(0.3, 0.6, -0.7).normalize(), Vec3::Y, -Vec3::Y] {
            assert_eq!(stroke_up(dir, heading, 0.), Vec3::Y);
            assert_eq!(stroke_up(dir, heading, f32::NAN), Vec3::Y);
            for bank in [-2., -0.7, 0.4, MAX_BANK] {
                let up = stroke_up(dir, heading, bank);
                let held = bank.clamp(-MAX_BANK, MAX_BANK);
                assert!((up.length() - 1.).abs() < 1e-5);
                assert!((up.y - held.cos()).abs() < 1e-5);
                // Never thrust or drag along the level path: it only turns.
                assert!(up.xz().dot(dir.xz()).abs() < 1e-5);
                assert!(up.dot(banked_lift(heading, heading, held)) > 0.);
            }
        }
        // A slow powered bank turns the way the gliding wing would.
        let dt = 1. / HZ as f32;
        for kind in Kind::ALL {
            let turn = |side: f32| {
                let mut b = Bird::new(Range::new(0));
                b.kind = kind;
                b.v = b.forward() * (0.7 * kind.trim());
                b.bank = 0.7 * side;
                for _ in 0..HZ / 2 {
                    b.fly(
                        Vec3::ZERO,
                        Stick {
                            beat: true,
                            roll: 0.7 * side / MAX_BANK,
                            ..Stick::default()
                        },
                        dt,
                    );
                }
                assert!(b.v.is_finite());
                b.v.x
            };
            assert!(turn(1.) > 0. && turn(-1.) < 0.);
        }
    }
    #[test]
    fn falcon_stoop_is_bounded_and_manual_pullouts_spend_only_energy() {
        let dt = 1. / 120.;
        let energy = |b: &Bird| G * b.pos.y + 0.5 * b.v.length_squared();
        let entry = |deg: f32, speed: f32| {
            let mut b = Bird::new(Range::new(5));
            b.kind = Kind::Falcon;
            (b.pos, b.fold) = (Vec3::ZERO, TUCK);
            let (s, c) = deg.to_radians().sin_cos();
            b.v = (b.forward() * c - Vec3::Y * s) * speed;
            b
        };
        // No step may gain mechanical energy, and the load felt across
        // the path (specific force less its along-path part) stays below 7 g.
        let step = |b: &mut Bird, u: Stick| {
            let (e, v) = (energy(b), b.v);
            b.fly(Vec3::ZERO, u, dt);
            b.pos += b.v * dt;
            let force = (b.v - v) / dt + Vec3::Y * G;
            let path = b.v.normalize_or_zero();
            let felt = (force - path * force.dot(path)).length();
            assert!(energy(b) <= e + 1e-2 && felt < 7. * G, "{b:?}");
        };
        let stoop = Stick {
            dive: true,
            ..Stick::default()
        };
        let mut b = entry(85., 60.);
        for _ in 0..3600 {
            step(&mut b, stoop);
        }
        assert!((70. ..=100.).contains(&b.speed), "{b:?}");
        // Release Shift and hold S: level within the trial height budgets.
        let pull = Stick {
            guided: true,
            pull: 1.,
            ..Stick::default()
        };
        for (deg, speed, budget) in [(65., 40., 65.), (85., 80., 170.)] {
            let mut b = entry(deg, speed);
            for _ in 0..2400 {
                if b.v.y >= 0. {
                    break;
                }
                step(&mut b, pull);
            }
            assert!(b.v.y >= 0. && -b.pos.y <= budget, "{deg} {speed}: {b:?}");
        }
    }

    #[test]
    fn nonfinite_steps_leave_the_bird_untouched() {
        let mut b = Bird::new(Range::new(5));
        let before = b.v;
        b.fly(Vec3::splat(f32::INFINITY), Stick::default(), 1. / 120.);
        b.fly(Vec3::ZERO, Stick::default(), f32::NAN);
        b.fly(
            Vec3::ZERO,
            Stick {
                roll: f32::NAN,
                pull: f32::INFINITY,
                ..Stick::default()
            },
            1. / 120.,
        );
        assert!(b.v.is_finite() && b.flex.is_finite() && b.bank.is_finite());
        assert!(before.distance(b.v) < 0.5, "{b:?}");
    }
}
