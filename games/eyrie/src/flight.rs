//! The flight model: one force solver for every bird.
//!
//! The bird is a point of mass carrying a wing in four panels (inner and
//! outer, left and right). Each panel meets its own air: the wind sampled at
//! its own place in the world, plus the air its roll motion makes. Each panel
//! has its own angle of attack, its own lift curve with a smooth stall and its
//! own drag, so a dropped wing stalls first and a thermal's edge lifts one wing
//! before the other. Lift is perpendicular to the air the bird moves through,
//! drag along it, gravity down, and the only thrust is flapping, paid for from
//! a power budget. There is no dive boost, no speed clamp and no free glide
//! thrust: a stoop is fast because a tucked wing has little drag and the
//! height is spent, and the pull-out is long because lift is limited.
//!
//! Posture is assisted the way a bird's own reflexes do it: the controls ask
//! for a bank angle and a load factor, and a damped controller sets the angle
//! of attack and roll within what the wing can actually do at this airspeed
//! (pitch and roll authority scale with dynamic pressure, and fall when the
//! wings are tucked).

use crate::species::{Polar, Species};
use crate::world::{G, RHO, World};
use glam::{Vec3, vec3};
use seed::num::wrap_angle;
use std::f32::consts::PI;

/// The physics tick, seconds.
pub const STEP: f32 = 1.0 / 240.0;
pub use aviary::lift::{ZERO_LIFT, lift_curve};

/// What a pilot (a player, or a bird's own brain) asks of the body.
#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    /// Wanted bank angle, radians, right wing down positive.
    pub bank: f32,
    /// Roll stick, -1..1, used when the path is near vertical and bank means nothing.
    pub roll: f32,
    /// -1 (push) .. 1 (pull): load factor asked for, from 1 g less than level to the cap.
    pub pull: f32,
    /// If set, overrides `pull` with this load factor (for the birds' own brains).
    pub load: Option<f32>,
    /// 0 wings spread .. 1 full stoop tuck.
    pub tuck: f32,
    /// 0..1 flapping effort.
    pub flap: f32,
    /// Spend the burst reserve while flapping.
    pub burst: bool,
    /// 0..1 spread tail and wings into the air: a brake and a flare past the stall.
    pub brake: f32,
    /// -1..1 yaw: a sideslip.
    pub yaw: f32,
    /// Feet forward, talons open. Held through a grapple, this keeps the grip.
    pub talons: bool,
    /// Advanced flight: the stick moves roll rate and angle of attack
    /// directly; nothing holds the bank, keeps a stall margin or caps the load.
    pub manual: bool,
}

/// What happened to a panel this tick, for the HUD and the renderer.
#[derive(Clone, Copy, Debug, Default)]
pub struct Panel {
    /// 0 attached .. 1 fully separated.
    pub stalled: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Telemetry {
    pub airspeed: f32,
    pub cl: f32,
    /// Lift over weight.
    pub load: f32,
    pub drag: f32,
    /// Mechanical power being spent, W.
    pub power: f32,
    pub panels: [Panel; 4],
    /// Lift of the spread tail, N (included in `load`).
    pub tail: f32,
    pub bank: f32,
    pub agl: f32,
    /// Vertical speed of the air at the bird.
    pub air_up: f32,
    /// The part of that coming from a thermal.
    pub thermal: f32,
    pub wind: Vec3,
}

impl Default for Telemetry {
    fn default() -> Telemetry {
        Telemetry {
            airspeed: 0.0,
            cl: 0.0,
            load: 1.0,
            drag: 0.0,
            power: 0.0,
            panels: [Panel::default(); 4],
            tail: 0.0,
            bank: 0.0,
            agl: 0.0,
            air_up: 0.0,
            thermal: 0.0,
            wind: vec3(0.0, 0.0, 0.0),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Bird {
    pub sp: Species,
    pub polar: Polar,
    pub pos: Vec3,
    /// Ground velocity.
    pub vel: Vec3,
    /// Lift direction: perpendicular to the airflow, the bird's "up".
    pub up: Vec3,
    pub alpha: f32,
    pub roll_rate: f32,
    pub slip: f32,
    /// Actual wing shape, following the controls at a muscle's pace.
    pub tuck: f32,
    pub brake: f32,
    pub talons: f32,
    pub flap: f32,
    pub flap_phase: f32,
    /// Burst reserve, J, and its size.
    pub reserve: f32,
    pub reserve_max: f32,
    /// 0 sound .. 1 badly hurt: costs power and lift.
    pub injury: f32,
    /// Carried mass, kg.
    pub cargo: f32,
    pub perched: bool,
    pub crashed: Option<&'static str>,
    pub tele: Telemetry,
    pub ctrl: Controls,
    /// Mechanical work done by the wings, J.
    pub work: f32,
    /// For the calibration tests: switch off drag, or only induced drag.
    pub no_drag: bool,
    pub no_induced: bool,
    /// Tests can run without the ground.
    pub no_ground: bool,
    /// Locked talon to talon: (unit direction to the partner, the pair's
    /// built-in twist, radians). Set by the sortie while a grapple lasts.
    pub grip: Option<(Vec3, f32)>,
    /// The air's direction last tick: the body has attitude, so a path that
    /// swings under it changes the angle of attack.
    last_e: Option<Vec3>,
}

/// A unit vector perpendicular to `d`, as close to `want` as possible.
fn perp(d: Vec3, want: Vec3) -> Option<Vec3> {
    let p = want - d * want.dot(d);
    (p.length() > 1e-3).then(|| p.normalize_or_zero())
}

/// The wing's shape at a tuck: (area, span, max lift, lift slope, stall angle).
pub fn wing_shape(sp: &Species, tuck: f32, brake: f32) -> (f32, f32, f32, f32, f32) {
    let t = tuck.clamp(0.0, 1.0);
    let area = sp.area * (1.0 - (1.0 - sp.tuck_area) * t);
    let span = sp.span * (1.0 - 0.62 * t);
    let ar = span * span / area.max(1e-4);
    let slope = 2.0 * PI * ar / (ar + 2.0) * 0.82;
    // The alula and a spread tail delay separation a little when braking.
    let cl_max = sp.cl_max * (1.0 - 0.55 * t) * (1.0 + 0.08 * brake);
    // The sigmoid in `lift_curve` starts to shed lift before its centre, so
    // the centre sits past the straight line's cl_max: the wing truly reaches it.
    let stall = cl_max / slope + ZERO_LIFT + 0.08;
    (area, span, cl_max, slope, stall)
}

impl Bird {
    pub fn new(sp: Species, pos: Vec3, heading: f32, speed: f32) -> Bird {
        let polar = sp.polar();
        let dir = vec3(heading.sin(), 0.0, -heading.cos());
        let reserve_max = (polar.p_burst - polar.p_cont).max(1.0) * 8.0;
        let mut b = Bird {
            sp,
            polar,
            pos,
            vel: dir * speed,
            up: Vec3::Y,
            alpha: 0.1,
            roll_rate: 0.0,
            slip: 0.0,
            tuck: 0.0,
            brake: 0.0,
            talons: 0.0,
            flap: 0.0,
            flap_phase: 0.0,
            reserve: reserve_max,
            reserve_max,
            injury: 0.0,
            cargo: 0.0,
            perched: false,
            crashed: None,
            tele: Telemetry::default(),
            ctrl: Controls::default(),
            work: 0.0,
            no_drag: false,
            no_induced: false,
            no_ground: false,
            grip: None,
            last_e: None,
        };
        let (area, _, _, slope, _) = wing_shape(&sp, 0.0, 0.0);
        let q = 0.5 * RHO * speed * speed;
        b.alpha = (b.polar.weight / (q * area).max(1e-3) / slope + ZERO_LIFT).clamp(-0.1, 0.25);
        b
    }

    pub fn mass(&self) -> f32 {
        self.sp.mass + self.cargo
    }

    /// The direction of the air the bird flies through (or its velocity).
    pub fn path(&self) -> Vec3 {
        let d = self.vel - self.tele.wind;
        if d.length() > 0.3 {
            d.normalize_or_zero()
        } else if self.vel.length() > 0.1 {
            self.vel.normalize_or_zero()
        } else {
            self.fwd_flat()
        }
    }

    fn fwd_flat(&self) -> Vec3 {
        let f = self.up.cross(vec3(1.0, 0.0, 0.0)).cross(self.up);
        if f.length() > 1e-3 {
            f.normalize_or_zero()
        } else {
            vec3(0.0, 0.0, -1.0)
        }
    }

    /// Where the beak points.
    pub fn fwd(&self) -> Vec3 {
        let e = self.path();
        (e * self.alpha.cos() + self.up * self.alpha.sin()).normalize_or_zero()
    }

    /// The back's normal.
    pub fn body_up(&self) -> Vec3 {
        let e = self.path();
        (self.up * self.alpha.cos() - e * self.alpha.sin()).normalize_or_zero()
    }

    pub fn right(&self) -> Vec3 {
        self.fwd().cross(self.body_up()).normalize_or_zero()
    }

    /// Clockwise from north.
    pub fn heading(&self) -> f32 {
        let f = self.path();
        f.x.atan2(-f.z).rem_euclid(std::f32::consts::TAU)
    }

    /// Height plus speed head: the bird's energy in metres.
    pub fn energy_height(&self) -> f32 {
        let va = self.vel - self.tele.wind;
        self.pos.y + va.dot(va) / (2.0 * G)
    }

    /// The bank angle now: right wing down positive.
    pub fn bank(&self) -> f32 {
        let e = self.path();
        match perp(e, Vec3::Y) {
            Some(up_h) => {
                let right_h = e.cross(up_h);
                self.up.dot(right_h).atan2(self.up.dot(up_h))
            }
            None => 0.0,
        }
    }

    /// Where the talons are.
    pub fn feet(&self) -> Vec3 {
        self.pos - self.body_up() * (self.sp.span * 0.08)
            + self.fwd() * (self.sp.span * 0.04 * self.talons)
    }

    /// One physics tick.
    pub fn step(&mut self, world: &World, dt: f32) {
        if self.crashed.is_some() {
            return;
        }
        let c = self.ctrl;
        if self.perched {
            self.vel = vec3(0.0, 0.0, 0.0);
            self.tele.airspeed = 0.0;
            self.flap = 0.0;
            if c.flap > 0.2 {
                // Spring off the perch: legs give the first couple of metres per second.
                self.perched = false;
                self.last_e = None;
                let f = self.fwd_flat();
                self.up = Vec3::Y;
                self.vel = f * 4.5 + Vec3::Y * 2.5 + world.air(self.pos);
                self.alpha = 0.2;
                self.pos.y += 0.3;
            }
            return;
        }
        // Muscles move the wing at a finite pace.
        let flapping = c.flap > 0.02 && self.injury < 0.95;
        let tuck_want = if self.grip.is_some() {
            0.0
        } else if flapping {
            c.tuck.min(0.35)
        } else {
            c.tuck
        };
        let approach = |x: f32, to: f32, rate: f32| x + (to - x).clamp(-rate * dt, rate * dt);
        self.tuck = approach(self.tuck, tuck_want.clamp(0.0, 1.0), 2.6);
        self.brake = approach(self.brake, c.brake.clamp(0.0, 1.0), 4.0);
        let feet_out = c.talons || self.grip.is_some();
        self.talons = approach(self.talons, if feet_out { 1.0 } else { 0.0 }, 5.0);
        self.flap = approach(
            self.flap,
            if flapping {
                c.flap.clamp(0.0, 1.0)
            } else {
                0.0
            },
            6.0,
        );
        self.slip = approach(self.slip, c.yaw.clamp(-1.0, 1.0) * 0.3, 1.5);

        let wind = world.air(self.pos);
        let va = self.vel - wind;
        let speed = va.length();
        let e = if speed > 0.3 {
            va * (1.0 / speed)
        } else {
            self.fwd()
        };
        self.up = perp(e, self.up)
            .or_else(|| perp(e, Vec3::Y))
            .unwrap_or(Vec3::Y);
        // The body keeps its attitude while the path swings: a gust or a
        // collapsing airspeed changes the angle of attack until the wing's
        // own pitch demand (below) sets it again, with airspeed to do it.
        if speed > 0.3 {
            if let Some(old) = self.last_e {
                self.alpha = (self.alpha - (e - old).dot(self.up)).clamp(-1.2, 1.4);
            }
            self.last_e = Some(e);
        } else {
            self.last_e = None;
        }
        let right = e.cross(self.up).normalize_or_zero();
        let q = 0.5 * RHO * speed * speed;
        let mass = self.mass();
        let weight = mass * G;
        let sp = self.sp;
        let (area, span, cl_max, slope, stall) = wing_shape(&sp, self.tuck, self.brake);
        let hurt = 1.0 - 0.45 * self.injury;
        let aspect = span * span / area.max(1e-4);
        let k = if self.no_induced {
            0.0
        } else {
            self.polar.k * self.polar.aspect / aspect.max(0.5)
        };

        // Roll: toward the asked-for bank, or by stick when diving straight down.
        let bank = self.bank();
        let p_want = if c.manual {
            c.roll.clamp(-1.0, 1.0) * 4.5
        } else if (Vec3::Y - e * Vec3::Y.dot(e)).length() > 0.25 {
            (wrap_angle(c.bank - bank) * 4.0).clamp(-4.5, 4.5) + c.roll.clamp(-1.0, 1.0) * 0.5
        } else {
            c.roll.clamp(-1.0, 1.0) * 3.0
        };
        let inertia = 0.06 * mass * span * span;
        let authority = (q * area * span * 0.07 * sp.roll * hurt * (1.0 - 0.45 * self.tuck)
            + self.flap * self.polar.p_cont / sp.v_best.max(1.0) * span * 0.25)
            .max(1e-4);
        let control = (inertia * (p_want - self.roll_rate) * 14.0).clamp(-authority, authority);

        // Pitch: an angle of attack for the load asked for.
        let n_want = self.load_for(&c, e, speed);
        let cap = sp.g_cap * hurt;
        // A flare (brake and full pull) asks for the wing's whole angle,
        // past the stall, up to a hard load limit; ordinary flying keeps a
        // margin below it.
        let flare = c.brake > 0.5 && c.pull > 0.9;

        // The tail: a fifth surface, a slender fan behind the wing. Furled in
        // a fast glide it carries nothing (its drag is in the polar); spread
        // for slow flight or a brake it lifts and drags.
        let tail_len = sp.tail_len * sp.span;
        let fan_open = 0.55 * self.brake + 0.15 * (1.0 - speed / 25.0).clamp(0.0, 1.0);
        let fan = 0.22 + fan_open - 0.08 * self.tuck;
        let tail_area = tail_len * tail_len * fan.max(0.05);
        let tail_ar = (2.0 * tail_len * fan.sin()).powi(2) / tail_area.max(1e-5);
        let spread = (self.brake + (1.0 - speed / 15.0).clamp(0.0, 1.0)).min(1.0);
        let tail_alpha = (self.alpha - ZERO_LIFT) * 0.5 * spread + 0.35 * self.brake;
        let tail_cl = (0.5 * PI * tail_ar * tail_alpha).clamp(-1.1, 1.1);
        let tail_lift = q * tail_area * tail_cl * hurt.sqrt();

        let cl_want = if flare {
            // Wing and tail share one limit, inside the load that injures.
            (cl_max * 1.5).min((cap * 1.2 * weight - tail_lift) / (q * area).max(1e-3))
        } else {
            ((n_want * weight - tail_lift) / (q * area).max(1e-3)).clamp(-0.6, cl_max * 0.9 * hurt)
        };
        let pitch_rate = (q / sp.loading() * 3.0).clamp(0.6, 7.0) * (1.0 - 0.3 * self.tuck);
        let alpha_want = if self.grip.is_some() {
            // Wings thrown wide against the fall; the pull decides how flat.
            0.7 + 0.35 * c.pull.clamp(-1.0, 1.0)
        } else if c.manual {
            (self.alpha + c.pull.clamp(-1.0, 1.0) * 2.5 * dt).clamp(-0.6, 1.2)
        } else {
            (cl_want / slope + ZERO_LIFT).clamp(-0.5, 0.9)
        };
        self.alpha = approach(self.alpha, alpha_want, pitch_rate);

        // The four panels.
        let tips = [-0.4, -0.2, 0.2, 0.4];
        let shares = [0.2, 0.3, 0.3, 0.2];
        let air_l = world.air(self.pos - right * (0.4 * span));
        let air_r = world.air(self.pos + right * (0.4 * span));
        let mut lift = 0.0;
        let mut drag = 0.0;
        let mut roll_moment = 0.0;
        let mut cl_sum = 0.0;
        for (i, (&y, &share)) in tips.iter().zip(shares.iter()).enumerate() {
            let yy = y * span;
            let side = if y < 0.0 { air_l } else { air_r };
            let w_here = wind + (side - wind) * (y.abs() / 0.4);
            let gust = (w_here - wind).dot(self.up);
            let a_i = self.alpha + ((gust + self.roll_rate * yy) / speed.max(2.0)).clamp(-0.6, 0.6);
            let (cl, sep) = lift_curve(a_i, slope, stall);
            let s_i = area * share;
            let cd = self.polar.cd_wing
                + k * cl * cl * (1.0 - sep)
                + 1.5 * (a_i - ZERO_LIFT).sin().powi(2) * sep;
            let l_i = q * s_i * cl * hurt.sqrt();
            lift += l_i;
            drag += q * s_i * cd;
            roll_moment -= l_i * yy;
            cl_sum += cl * share;
            if let Some(p) = self.tele.panels.get_mut(i) {
                *p = Panel { stalled: sep };
            }
        }
        // Body, feet, the slip and the tail's own drag beyond its furled share.
        let furled = tail_len * tail_len * (fan - 0.55 * self.brake);
        let tail_induced = tail_cl * tail_cl * tail_area / (PI * tail_ar.max(0.3)) * spread;
        let body = sp.body_cda * (1.0 + 0.3 * self.injury)
            + area * (0.05 * self.talons + 0.25 * self.slip * self.slip)
            + (tail_area - furled).max(0.0) * 0.75
            + tail_induced
            + self.cargo * 0.004;
        drag += q * body;
        if self.no_drag {
            drag = 0.0;
        }
        lift += tail_lift;
        // A slip presses on the body's side, which is small: a nudge, not a turn.
        let side_force = (-q * area * 0.12 * self.slip).clamp(-1.5 * weight, 1.5 * weight);

        // Flapping: power-limited thrust along the body.
        let p_have = if c.burst && self.reserve > 0.0 {
            self.polar.p_burst
        } else {
            self.polar.p_cont
        } * hurt;
        let power = self.flap * p_have;
        let useful = (power - self.polar.p0 * self.flap).max(0.0);
        let disc = PI * (span * 0.5) * (span * 0.5) * 0.6;
        let static_thrust = (2.0 * RHO * disc).cbrt() * useful.powf(2.0 / 3.0);
        let thrust = (useful / speed.max(0.5)).min(static_thrust);
        if power > self.polar.p_cont {
            self.reserve = (self.reserve - (power - self.polar.p_cont) * dt).max(0.0);
        } else if power < 0.7 * self.polar.p_cont {
            self.reserve = (self.reserve + 0.25 * self.polar.p_cont * dt).min(self.reserve_max);
        }
        self.work += power * dt;
        if self.flap > 0.0 {
            self.flap_phase += dt * sp.flap_hz * (0.6 + 0.4 * self.flap) * std::f32::consts::TAU;
        }

        let fwd = (e * self.alpha.cos() + self.up * self.alpha.sin()).normalize_or_zero();
        // Lift and side force are perpendicular to the airflow and do no
        // work, so they turn the air-relative velocity without changing its
        // length. (Adding them as a straight step gains a little energy every
        // tick: a free engine of about 6 W at 6 g for a peregrine.)
        let across = (self.up * lift + right * side_force) * (1.0 / mass);
        let turn = across.length();
        let swung = if speed > 0.3 && turn > 0.0 {
            let (s, co) = (turn * dt / speed).sin_cos();
            va * co + across * (speed * s / turn)
        } else {
            va + across * dt
        };
        let along = (fwd * thrust - e * drag - Vec3::Y * weight) * (1.0 / mass);
        self.vel = swung + wind + along * dt;
        self.pos += self.vel * dt;
        if let Some((to, twist)) = self.grip {
            // Locked: legs and the pull of the partner set the body, belly
            // toward it, twisted by the pair's spin and the pilot's roll.
            let twist = twist + c.roll.clamp(-1.0, 1.0) * 0.5;
            if let Some(out) = perp(e, -to) {
                let want = out * twist.cos() + e.cross(out) * twist.sin();
                self.up = (self.up + (want - self.up) * (8.0 * dt).min(1.0)).normalize_or_zero();
            }
            self.roll_rate = 0.0;
        } else {
            self.roll_rate += (control + roll_moment) / inertia * dt;
            self.roll_rate = self.roll_rate.clamp(-12.0, 12.0);
            let (s, co) = (self.roll_rate * dt).sin_cos();
            self.up = (self.up * co + right * s).normalize_or_zero();
        }
        // Flying past the cap by hand tears something: advanced flight has no
        // limiter, and this is what the limiter was for.
        let load = lift / weight;
        if load > sp.g_cap * 1.25 {
            self.injury = (self.injury + (load / sp.g_cap - 1.25) * 0.4 * dt).min(1.0);
        }

        let ground = world.surface(self.pos.x, self.pos.z);
        let agl = self.pos.y - ground;
        self.tele = Telemetry {
            airspeed: speed,
            cl: cl_sum,
            load,
            drag,
            power,
            panels: self.tele.panels,
            tail: tail_lift,
            bank,
            agl,
            air_up: wind.y,
            thermal: if self.flap < 0.05 && self.vel.y > 0.3 {
                world.thermal_lift(self.pos, agl)
            } else {
                0.0
            },
            wind,
        };
        if self.no_ground {
            return;
        }
        let canopy = world.woodland(self.pos.x, self.pos.z) * 16.0;
        if agl < 0.12 {
            let sea = world.height(self.pos.x, self.pos.z) <= 0.0;
            let gentle = self.vel.length() < 7.5 && self.vel.y > -3.0;
            if gentle && !sea {
                self.perched = true;
                self.pos.y = ground + 0.12;
                self.up = Vec3::Y;
                self.roll_rate = 0.0;
            } else {
                self.pos.y = ground + 0.12;
                self.crashed = Some(if sea {
                    "went into the sea"
                } else {
                    "struck the ground"
                });
            }
        } else if agl < canopy && self.vel.length() > 9.0 && canopy > 6.0 {
            self.crashed = Some("flew into the trees");
        }
    }

    /// The load factor controls `c` ask for, flying along `e` at airspeed
    /// `speed`: the stick's pull is measured from the hands-off load.
    pub fn load_for(&self, c: &Controls, e: Vec3, speed: f32) -> f32 {
        let sp = self.sp;
        let bank = self.bank();
        let path_cos = (1.0 - e.y * e.y).max(0.0).sqrt();
        // Hands off, the wing flies its trim angle, whose lift grows with the
        // square of airspeed: too fast and the bird rises and slows, too slow
        // and it lowers its nose. The tail's steadying of the path damps the
        // swing between speed and height. Flapping, a tuck, a brake or asking for a
        // steep bank leaves it: those are the pilot's choice of path.
        let trim_share = (1.0 - self.tuck)
            * (1.0 - self.brake)
            * (1.0 - self.flap)
            * c.bank.cos().max(0.0).powi(4);
        let trim =
            (0.7 * ((speed / sp.v_best).powi(2) - 1.0) - 1.6 * e.y).clamp(-0.5, 1.0) * trim_share;
        let neutral = if bank.cos() > 0.05 {
            (path_cos / bank.cos() + trim).clamp(0.0, 2.5)
        } else {
            0.0
        };
        let cap = sp.g_cap * (1.0 - 0.45 * self.injury);
        match c.load {
            Some(n) => n.clamp(-1.0, cap),
            None if c.pull >= 0.0 => neutral + c.pull.min(1.0) * (cap - neutral).max(0.0),
            None => neutral + c.pull.max(-1.0) * (neutral + 1.0),
        }
    }

    /// Advances `seconds` in fixed ticks.
    #[cfg(test)]
    pub fn fly(&mut self, world: &World, seconds: f32) {
        let n = (seconds / STEP).round().max(1.0) as usize;
        for _ in 0..n {
            self.step(world, STEP);
        }
    }

    /// Bank and load factor for a wanted acceleration across the path (a
    /// guidance law's output), while holding the weight up.
    pub fn steer_accel(&self, a: Vec3) -> (f32, f32) {
        let e = self.path();
        let across = a - e * a.dot(e);
        let cap = self.sp.g_cap * G * 1.2;
        let across = if across.length() > cap {
            across.normalize_or_zero() * cap
        } else {
            across
        };
        let lift = across + (Vec3::Y - e * Vec3::Y.dot(e)) * G;
        let n = lift.length() / G;
        let bank = match perp(e, Vec3::Y) {
            Some(up_h) => {
                let right_h = e.cross(up_h);
                lift.dot(right_h).atan2(lift.dot(up_h))
            }
            None => 0.0,
        };
        (bank, n)
    }

    /// The pilot's helper: bank and load factor that turn the path toward
    /// `want` (a world direction) with the turn rate `gain` per radian of
    /// error. Used by every bird's brain.
    pub fn steer(&self, want: Vec3, gain: f32) -> (f32, f32) {
        let e = self.path();
        let v = self.tele.airspeed.max(4.0);
        let angle = want.normalize_or_zero().dot(e).clamp(-1.0, 1.0).acos();
        let side = want - e * want.dot(e);
        self.steer_accel(side.normalize_or_zero() * (angle * gain * v))
    }
}
