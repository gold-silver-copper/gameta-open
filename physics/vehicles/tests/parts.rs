//! The vehicles' parts that are plain numbers: held keys, the engine and gearbox, springs and
//! dampers, what is handed to the game to draw, the mesh builders, the chain, the skeleton.

use ::mesh::build::Build;
use glam::{Quat, Vec3};
use vehicles::body::{BONES, Bone, Frame, Skeleton, two_bone};
use vehicles::engine::{Engine, Spec};
use vehicles::keys::{Eased, Pace, ease};
use vehicles::look::forms::{Kit, coloured, lengthwise, strut_mesh};
use vehicles::look::person::figure;
use vehicles::look::{Dual, End, Finish, Grain, Painted, Strut, Surface, Weight, blend, place};
use vehicles::suspension::{Curves, Damper, Strut as Spring};
use vehicles::{Controls, Look, Mesh, bike, buggy, chain::Chain, coupe};
use xpbd::{Body, DQuat, DVec3, JointKind, Settings, Sim};

/// Numbers for the cases: the same sequence for the same seed.
struct Seq(u64);

impl Seq {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
    fn point(&mut self, r: f64) -> DVec3 {
        DVec3::new(self.range(-r, r), self.range(-r, r), self.range(-r, r))
    }
    fn turn(&mut self) -> DQuat {
        DQuat::from_axis_angle(
            self.point(1.0).normalize_or(DVec3::Y),
            self.range(-3.1, 3.1),
        )
    }
    fn frame(&mut self) -> Frame {
        Frame {
            at: self.point(3.0),
            turn: self.turn(),
        }
    }
}

// ----- keys -----

#[test]
fn a_held_key_moves_what_it_asks_for_at_a_hands_pace_and_never_past_it() {
    let mut seq = Seq(1);
    for _ in 0..2000 {
        let (now, to) = (
            seq.range(-1.0, 1.0),
            [-1.0, 0.0, 1.0, seq.range(-1.0, 1.0)][(seq.unit() * 4.0) as usize % 4],
        );
        let (on, off, dt) = (
            seq.range(0.5, 10.0),
            seq.range(0.5, 10.0),
            seq.range(0.001, 0.1),
        );
        let next = ease(now, to, (on, off), dt);
        // Between where it was and what is asked, moved by no more than the pace allows.
        assert!(
            next >= now.min(to) && next <= now.max(to),
            "{now} towards {to} gave {next}"
        );
        // Rolling on while the ask grows the same way; letting off otherwise (back towards
        // nothing, or through it to the other side).
        let growing = to.abs() > now.abs() && to * now >= 0.0;
        let pace = if growing { on } else { off };
        let expected = if (to - now).abs() <= pace * dt {
            to
        } else {
            now + pace * dt * (to - now).signum()
        };
        assert!(
            (next - expected).abs() < 1e-12,
            "{now} towards {to} at {pace}: {next}, not {expected}"
        );
    }
    // A throttle key held: on in a quarter second, shut in an eighth; the rest goes straight through.
    let (pace, dt) = (Pace::DIRT, 1.0 / 300.0);
    let mut hand = Eased::default();
    let want = Controls {
        throttle: 1.0,
        brake: 1.0,
        steer: -1.0,
        lean: 0.7,
        start: true,
    };
    let mut first = None;
    for step in 1..=90 {
        let now = hand.step(&want, &pace, dt);
        assert!(now == hand.now && now.lean == 0.7 && now.start);
        if now.throttle >= 1.0 && first.is_none() {
            first = Some(step as f64 * dt);
        }
    }
    assert!(
        first.is_some_and(|t| (t - 0.25).abs() < 0.01),
        "full throttle after {first:?} s"
    );
    assert_eq!(hand.now, want);
    let mut shut = None;
    for step in 1..=90 {
        let now = hand.step(&Controls::default(), &pace, dt);
        if now.throttle <= 0.0 && shut.is_none() {
            shut = Some(step as f64 * dt);
        }
    }
    assert!(
        shut.is_some_and(|t| (t - 0.125).abs() < 0.01),
        "shut after {shut:?} s"
    );
    assert_eq!(hand.now, Controls::default());
}

// ----- engine -----

const TO_RPM: f64 = 60.0 / std::f64::consts::TAU;

/// An engine turning a flywheel that stands for the vehicle (kg·m² at the wheels), which a
/// `load` torque also turns.
struct Bench {
    engine: Engine,
    wheel: f64,
    inertia: f64,
}

impl Bench {
    fn new(spec: &'static Spec) -> Bench {
        // About what the vehicle weighs at its wheels' radius: it takes seconds to wind up.
        Bench {
            engine: Engine::new(spec),
            wheel: 0.0,
            inertia: spec.peak_torque * 0.15,
        }
    }
    fn run(&mut self, throttle: f64, seconds: f64, mut each: impl FnMut(&Engine, f64)) {
        let dt = 1.0 / 300.0;
        for _ in 0..(seconds / dt) as usize {
            let torque = self.engine.drive(throttle, 1.0, self.wheel, false, dt);
            self.wheel += torque / self.inertia * dt;
            each(&self.engine, torque);
        }
    }
}

fn engines() -> [(&'static str, &'static Spec); 3] {
    [
        ("bike", &bike::ENGINE),
        ("buggy", &buggy::ENGINE),
        ("coupe", &coupe::ENGINE),
    ]
}

#[test]
fn an_engine_idles_pulls_away_changes_up_holds_back_and_changes_down() {
    for (name, spec) in engines() {
        let mut bench = Bench::new(spec);
        let top = spec.gears.len();
        assert!(
            bench.engine.running
                && bench.engine.gear == 1
                && bench.engine.revs == spec.idle
                && !bench.engine.manual
        );
        // Idling at a standstill: the clutch is open, nothing creeps, it keeps running.
        bench.run(0.0, 2.0, |e, torque| {
            assert!(
                e.running && torque.abs() < 0.05 * spec.peak_torque * spec.gears[0] * spec.drive
            )
        });
        assert!(
            (bench.engine.revs - spec.idle).abs() < 0.15 * spec.idle,
            "{name} idles at {}",
            bench.engine.revs
        );
        assert!(
            bench.wheel.abs() < 1.0,
            "{name} crept to {} rad/s",
            bench.wheel
        );
        // Flat out: it pulls away, changes up through the box, and the limiter holds the revs.
        let (mut gears, mut most_revs, mut last_wheel) = (vec![1], 0.0f64, bench.wheel);
        bench.run(1.0, 25.0, |e, _| {
            if gears.last() != Some(&e.gear) {
                gears.push(e.gear);
            }
            most_revs = most_revs.max(e.revs);
            assert!(e.revs.is_finite() && e.revs >= 0.0 && e.running);
            assert!(e.cut() == (e.revs > spec.limit) && (0.0..=1.0).contains(&e.opening()));
            assert!(
                e.load() <= 1.0 + 1e-9 && e.load() > -1.0,
                "{name} load {}",
                e.load()
            );
        });
        assert_eq!(
            gears,
            (1..=top).collect::<Vec<_>>(),
            "{name} went through the box in order"
        );
        assert!(
            most_revs < spec.limit * 1.08 && most_revs > spec.shift_up_hard * 0.95,
            "{name} reached {most_revs} rpm"
        );
        assert!(
            bench.wheel > last_wheel + 20.0,
            "{name} wound its wheels up to {} rad/s",
            bench.wheel
        );
        // The crank's spin is its inertia times its speed, and in gear the wheels turn with it.
        assert!(
            (bench.engine.spin() - spec.crank_inertia * bench.engine.revs / TO_RPM).abs() < 1e-9
        );
        let locked = bench.wheel * spec.gears[top - 1] * spec.drive * TO_RPM;
        assert!(
            (locked - bench.engine.revs).abs() < 0.03 * locked,
            "{name}: clutch home in top: {locked} and {}",
            bench.engine.revs
        );
        // Throttle shut: it holds the wheels back, and changes down as they slow.
        last_wheel = bench.wheel;
        let mut held_back = 0.0;
        bench.run(0.0, 1.0, |_, torque| held_back += torque);
        assert!(
            held_back < 0.0 && bench.wheel < last_wheel && bench.engine.load() < 0.0,
            "{name} holds back"
        );
        // Braked to a stop from there, it goes down through the box to first and idles.
        let dt = 1.0 / 300.0;
        for _ in 0..3000 {
            let torque = bench.engine.drive(0.0, 1.0, bench.wheel, false, dt);
            bench.wheel = (bench.wheel + torque / bench.inertia * dt) * 0.997;
            assert!(bench.engine.revs.is_finite() && bench.engine.gear >= 1);
        }
        assert!(
            bench.engine.gear == 1 && bench.engine.running && bench.wheel < 1.0,
            "{name} ended in gear {}",
            bench.engine.gear
        );
    }
}

#[test]
fn an_engine_stops_starts_reverses_and_takes_the_drivers_own_gear_changes() {
    for (name, spec) in engines() {
        let dt = 1.0 / 300.0;
        let top = spec.gears.len();
        // Killed, it runs down within a few seconds and drives nothing; the starter
        // spins it back up to idle, and the frame feels the crank spin up.
        let mut bench = Bench::new(spec);
        bench.engine.stop();
        bench.run(1.0, 3.0, |e, _| assert!(!e.running && e.opening() == 0.0));
        assert!(
            bench.engine.revs < 0.25 * spec.idle && bench.wheel.abs() < 0.5,
            "{name} ran down to {}",
            bench.engine.revs
        );
        let mut felt = 0.0f64;
        for _ in 0..300 {
            let torque = bench.engine.drive(0.0, 1.0, 0.0, true, dt);
            felt = felt.max(bench.engine.spinning_up);
            assert!(torque == 0.0 || bench.engine.running);
        }
        assert!(
            bench.engine.running
                && felt > 0.0
                && (bench.engine.revs - spec.idle).abs() < 0.2 * spec.idle,
            "{name} started: {}",
            bench.engine.revs
        );
        // By hand: up to top and no further, down to first, and from first into reverse where
        // there is one; the box changes nothing by itself.
        let mut engine = Engine::new(spec);
        engine.manual = true;
        for expected in (2..=top).chain([top]) {
            engine.shift(true);
            assert_eq!(engine.gear, expected, "{name}");
        }
        for _ in 0..600 {
            engine.drive(1.0, 1.0, 0.0, false, dt);
        }
        assert_eq!(
            engine.gear, top,
            "{name}: left in the gear the driver chose"
        );
        for expected in (1..top).rev() {
            engine.shift(false);
            assert_eq!(engine.gear, expected, "{name}");
        }
        engine.shift(false);
        let reverses = spec.reverse.is_some();
        assert_eq!(
            (engine.gear, engine.reversing()),
            (if reverses { 0 } else { 1 }, reverses),
            "{name}"
        );
        engine.shift(false);
        assert_eq!(engine.reversing(), reverses);
        if reverses {
            // In reverse the drive turns the wheels backwards.
            let mut bench = Bench {
                engine,
                wheel: 0.0,
                inertia: spec.peak_torque * 0.15,
            };
            bench.run(1.0, 3.0, |e, _| assert!(e.gear == 0));
            assert!(
                bench.wheel < -3.0,
                "{name} backed up to {} rad/s",
                bench.wheel
            );
            engine = bench.engine;
        }
        // Up from reverse is first.
        engine.shift(true);
        assert_eq!(engine.gear, if reverses { 1 } else { 2 });
        engine.shift(false);
        assert_eq!(engine.gear, if reverses { 0 } else { 1 });
        engine.select_reverse(true);
        assert_eq!(engine.reversing(), reverses);
        engine.select_reverse(false);
        assert!(engine.gear == 1 && !engine.reversing());
        engine.select_reverse(false);
        assert_eq!(engine.gear, 1);

        // Rolling: the gear for the speed (higher for faster, the crank at the wheels' speed),
        // and with nobody aboard the same gear with the lever in and the engine idling.
        let mut last = 1;
        for k in 0..60 {
            let wheel = k as f64 * 2.5;
            let mut rolling = Engine::new(spec);
            rolling.roll(wheel);
            let locked = wheel * spec.gears[rolling.gear - 1] * spec.drive * TO_RPM;
            assert!(
                rolling.gear >= last && rolling.gear <= top,
                "{name} at {wheel} rad/s"
            );
            assert!(
                locked < spec.shift_up_easy || rolling.gear == top,
                "{name} at {wheel} rad/s"
            );
            assert!((rolling.revs - locked.max(spec.idle)).abs() < 1e-9);
            last = rolling.gear;
            let mut coasting = Engine::new(spec);
            for _ in 0..600 {
                coasting.coast(wheel, dt);
            }
            assert!(
                coasting.gear == rolling.gear && coasting.running,
                "{name} at {wheel} rad/s"
            );
            assert!(
                (coasting.revs - spec.idle).abs() < 0.2 * spec.idle,
                "{name} coasts at {} rpm",
                coasting.revs
            );
        }
        assert_eq!(last, top, "{name}");

        // Whatever is asked of it, its numbers stay numbers.
        let mut seq = Seq(2);
        let mut wild = Engine::new(spec);
        for step in 0..3000 {
            if step % 500 == 0 {
                wild.manual = !wild.manual;
            }
            if seq.unit() < 0.01 {
                wild.shift(seq.unit() < 0.5);
            }
            let wheel = seq.range(-50.0, 400.0) * seq.unit();
            let torque = wild.drive(seq.unit(), seq.unit(), wheel, seq.unit() < 0.3, dt);
            assert!(
                torque.is_finite() && wild.revs.is_finite() && wild.revs >= 0.0 && wild.gear <= top
            );
            assert!(wild.spinning_up.is_finite() && wild.load().is_finite());
        }
    }
}

/// The bike's engine with a clutch that stays shut at any revs, as a hand clutch left out is.
static NO_CLUTCH: Spec = Spec {
    idle: 1700.0,
    limit: 9000.0,
    stall: 900.0,
    peak_torque: 45.0,
    peak_revs: 7000.0,
    engine_braking: 1.5,
    crank_inertia: 0.02,
    clutch_most: 120.0,
    clutch_closes: (0.0, 1.0),
    gears: &[2.4, 1.7, 1.3],
    reverse: None,
    drive: 9.0,
    wheels_inertia: 0.6,
    shift_up_hard: 8500.0,
    shift_up_easy: 5000.0,
    shift_down: 2500.0,
    cylinders: 1.0,
};

#[test]
fn an_engine_whose_wheels_stop_it_with_the_clutch_shut_stalls() {
    let dt = 1.0 / 300.0;
    let mut engine = Engine::new(&NO_CLUTCH);
    engine.roll(40.0);
    assert!(engine.running && engine.revs > 3000.0);
    // The wheels held still: the crank is dragged down under its stalling revs, and it dies.
    let mut steps = 0;
    while engine.running && steps < 600 {
        engine.drive(0.0, 1.0, 0.0, false, dt);
        steps += 1;
    }
    assert!(
        !engine.running && steps < 150 && engine.revs < NO_CLUTCH.stall,
        "after {steps} steps at {} rpm",
        engine.revs
    );
    // Dead, it makes nothing, whatever the throttle; with no reverse, first is as low as it goes.
    let torque = engine.drive(1.0, 1.0, 0.0, false, dt);
    assert!(
        engine.opening() == 0.0
            && !engine.cut()
            && torque.abs() <= NO_CLUTCH.clutch_most * 2.4 * 9.0
    );
    engine.manual = true;
    engine.shift(false);
    engine.select_reverse(true);
    assert!(engine.gear == 1 && !engine.reversing());
}

// ----- springs and dampers -----

fn curves(seq: &mut Seq) -> Curves {
    let travel = seq.range(0.1, 0.35);
    Curves {
        travel,
        sag: travel * seq.range(0.15, 0.45),
        load: seq.range(500.0, 5000.0),
        rate: seq.range(8.0e3, 6.0e4),
        rising: seq.range(0.0, 1.5),
        lateness: 2 + (seq.unit() * 4.0) as i32,
        compression: Damper {
            slow: seq.range(500.0, 5000.0),
            knee: seq.range(0.1, 0.8),
            fast: seq.range(100.0, 2000.0),
        },
        rebound: Damper {
            slow: seq.range(500.0, 8000.0),
            knee: seq.range(0.1, 0.8),
            fast: seq.range(100.0, 3000.0),
        },
    }
}

#[test]
fn a_spring_holds_its_load_at_the_sag_and_a_strut_is_the_line_touching_its_curves() {
    let mut seq = Seq(3);
    for case in 0..200 {
        let c = curves(&mut seq);
        assert!(
            (c.spring(c.sag) - c.load).abs() < 1e-9 * c.load,
            "case {case}"
        );
        let x = seq.range(0.02, 0.98) * c.travel;
        // Stiffer the further in, never softer than its rate; the stiffness is the curve's slope.
        let slope = (c.spring(x + 1e-6) - c.spring(x - 1e-6)) / 2e-6;
        assert!(
            (c.stiffness(x) - slope).abs() < 1e-4 * slope && c.stiffness(x) >= c.rate,
            "case {case}"
        );
        assert!(c.spring(x + 0.01) > c.spring(x));
        // The damper holds against the motion either way: slow to its knee, then as its shims
        // open; compressing near the end of the stroke a cone adds to it.
        let speed = seq.range(0.0, 3.0);
        let early = 0.5 * c.travel;
        let fast = |d: &Damper| d.slow * speed.min(d.knee) + d.fast * (speed - d.knee).max(0.0);
        assert_eq!(c.damper(x, 0.0), 0.0);
        assert!(
            (c.damper(early, speed) - fast(&c.compression)).abs()
                < 1e-9 * (1.0 + fast(&c.compression)),
            "case {case}"
        );
        assert!(
            (c.damper(x, -speed) + fast(&c.rebound)).abs() < 1e-9 * (1.0 + fast(&c.rebound)),
            "case {case}"
        );
        assert!(
            c.damper(c.travel, speed) >= c.damper(early, speed)
                && c.damper(x, speed + 0.1) > c.damper(x, speed)
        );

        // A strut on a slider, or on an arm about a pivot, either way round.
        let slider = case % 2 == 0;
        let strut = Spring {
            curves: c,
            arm: if slider { 1.0 } else { seq.range(0.2, 0.6) },
            sign: if case % 4 < 2 { 1.0 } else { -1.0 },
            slider,
        };
        let q = (x - c.sag) / (strut.sign * strut.arm);
        assert!(
            (strut.travel(q) - x).abs() < 1e-12 && (strut.travel(0.0) - c.sag).abs() < 1e-12,
            "built at the sag"
        );
        let rate = seq.range(-3.0, 3.0);
        let (push, stiffer) = if case % 3 == 0 {
            (seq.range(-800.0, 800.0), seq.range(0.0, 2.0e4))
        } else {
            (0.0, 0.0)
        };
        let kind = strut.kind_with(q, rate, push, stiffer);

        let (limits, drive, target) = match kind {
            JointKind::Prismatic {
                limits,
                drive,
                target,
                target_speed,
            } if slider => {
                assert_eq!(target_speed, 0.0);
                (limits, drive, target)
            }
            JointKind::Hinge {
                limits,
                drive,
                target,
                target_speed,
            } if !slider => {
                assert_eq!(target_speed, 0.0);
                (limits, drive, target)
            }
            other => panic!("case {case}: {other:?}"),
        };
        let (Some((lo, hi)), Some(drive)) = (limits, drive) else {
            panic!("case {case}: a strut has stops and a drive");
        };
        // Its stops are full droop and full compression.
        let mut ends = [strut.travel(lo), strut.travel(hi)];
        ends.sort_by(f64::total_cmp);
        assert!(
            lo < hi && ends[0].abs() < 1e-9 && (ends[1] - c.travel).abs() < 1e-9,
            "case {case}: {ends:?}"
        );
        // The drive's spring, here, pushes the wheel out as hard as the curve (and the bar) do,
        // and stiffens as they do; its damper is the damper's slope at this speed.
        let speed = strut.sign * strut.arm * rate;
        let at_wheel = drive.stiffness * (target - q) * -strut.sign / strut.arm;
        assert!(
            (at_wheel - (c.spring(x) + push)).abs() < 1e-6 * c.load,
            "case {case}: {at_wheel} N for {}",
            c.spring(x) + push
        );
        assert!(
            (drive.stiffness - (c.stiffness(x) + stiffer) * strut.arm.powi(2)).abs()
                < 1e-6 * drive.stiffness,
            "case {case}"
        );
        let slope = c.damper(x, speed) / speed;
        assert!(
            drive.damping >= 0.0
                && (drive.damping - slope * strut.arm.powi(2)).abs()
                    < 1e-6 * drive.damping.max(1.0),
            "case {case}"
        );
        assert!(drive.max_force > 0.0);
        // At rest it is still damped, at its slow rate.
        let Some(
            JointKind::Prismatic {
                drive: Some(still), ..
            }
            | JointKind::Hinge {
                drive: Some(still), ..
            },
        ) = Some(strut.kind(
            q.min((0.5 * c.travel - c.sag) / (strut.sign * strut.arm)),
            0.0,
        ))
        else {
            panic!("case {case}");
        };
        assert!(still.damping > 0.0);
    }
}

// ----- what is drawn -----

#[test]
fn frames_and_their_dual_quaternions_move_points_rigidly() {
    let mut seq = Seq(4);
    let near = |a: Vec3, b: DVec3| a.as_dvec3().distance(b) < 2e-4;
    for case in 0..300 {
        let (a, b, p) = (seq.frame(), seq.frame(), seq.point(2.0));
        assert!(a.inverse().apply(a.apply(p)).distance(p) < 1e-12 && Frame::IDENTITY.apply(p) == p);
        assert!(a.after(&b).apply(p).distance(a.apply(b.apply(p))) < 1e-12);
        assert!(a.after(&a.inverse()).apply(p).distance(p) < 1e-12);
        // The dual quaternion of a frame moves a point as the frame does, and turns a normal.
        let n = seq.point(1.0).normalize();
        let (da, db) = (Dual::new(&a), Dual::new(&b));
        let (moved, turned) = da.apply(p.as_vec3(), n.as_vec3());
        assert!(
            near(moved, a.apply(p)) && near(turned, a.turn * n),
            "case {case}"
        );
        // All of one, all of the other, and between them still a rigid move: no stretch.
        let q = seq.point(2.0);
        assert!(near(
            Dual::blend(&da, &db, 1.0).apply(p.as_vec3(), Vec3::Y).0,
            a.apply(p)
        ));
        assert!(near(
            Dual::blend(&da, &db, 0.0).apply(p.as_vec3(), Vec3::Y).0,
            b.apply(p)
        ));
        let share = seq.unit() as f32;
        let between = Dual::blend(&da, &db, share);
        let (bp, bn) = between.apply(p.as_vec3(), n.as_vec3());
        let (bq, _) = between.apply(q.as_vec3(), n.as_vec3());
        assert!(
            (bp.distance(bq) - p.distance(q) as f32).abs() < 3e-4
                && (bn.length() - 1.0).abs() < 1e-4,
            "case {case}"
        );
        assert!((between.real.length() - 1.0).abs() < 1e-5);
        // Blending a move with itself is that move; with its opposite turn it does not vanish.
        let same = Dual::blend(&da, &da, share).apply(p.as_vec3(), Vec3::Y).0;
        assert!(near(same, a.apply(p)), "case {case}");
    }
    let half = Dual {
        real: Quat::from_rotation_y(std::f32::consts::PI),
        dual: Quat::from_xyzw(0.0, 0.0, 0.0, 0.0),
    };
    let none = Dual {
        real: Quat::IDENTITY,
        dual: Quat::from_xyzw(0.0, 0.0, 0.0, 0.0),
    };
    let cancelled = Dual::blend(
        &none,
        &Dual {
            real: -none.real,
            dual: none.dual,
        },
        0.5,
    );
    assert!(cancelled.real.is_finite() && Dual::blend(&none, &half, 0.5).real.is_finite());

    // A blended mesh: each vertex by its two bones' moves; bones that are not there leave it.
    let mesh = Mesh {
        vertices: [Vec3::X, Vec3::Y, Vec3::Z, Vec3::ONE]
            .map(|p| Painted {
                p,
                n: Vec3::Y,
                colour: [1, 2, 3, 255],
            })
            .to_vec(),
        indices: vec![0, 1, 2, 1, 2, 3],
    };
    let up = Frame {
        at: DVec3::Y * 2.0,
        turn: DQuat::IDENTITY,
    };
    let moves = [Dual::new(&Frame::IDENTITY), Dual::new(&up)];
    let weights = [
        Weight::one(0),
        Weight::one(1),
        Weight {
            bones: [0, 1],
            share: 0.25,
        },
        Weight {
            bones: [7, 9],
            share: 0.5,
        },
    ];
    let drawn = blend(&mesh, &weights, &moves);
    let heights: Vec<f32> = drawn
        .iter()
        .zip(&mesh.vertices)
        .map(|((p, _), was)| p.y - was.p.y)
        .collect();
    assert!(
        heights
            .iter()
            .zip([0.0, 2.0, 1.5, 0.0])
            .all(|(h, e)| (h - e).abs() < 1e-5),
        "{heights:?}"
    );
    assert_eq!(
        blend(
            &mesh,
            &[Weight {
                bones: [1, 9],
                share: 0.5
            }],
            &moves
        )
        .first()
        .map(|(p, _)| p.y),
        Some(2.0)
    );
    assert_eq!(
        Weight::one(3),
        Weight {
            bones: [3, 3],
            share: 1.0
        }
    );

    // Meshes are placed and joined whole.
    let placed = place(
        mesh.clone(),
        DVec3::new(1.0, 2.0, 3.0),
        DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2),
    );
    assert!(
        placed.vertices[0].p.distance(Vec3::new(1.0, 2.0, 2.0)) < 1e-6
            && placed.vertices[0].n.distance(Vec3::Y) < 1e-6
    );
    assert!(
        placed.indices == mesh.indices
            && placed
                .vertices
                .iter()
                .zip(&mesh.vertices)
                .all(|(a, b)| a.colour == b.colour)
    );
    let mut joined = mesh.clone();
    joined.join(&placed);
    assert_eq!(joined.vertices.len(), 8);
    assert_eq!(joined.indices, [0, 1, 2, 1, 2, 3, 4, 5, 6, 5, 6, 7]);
}

#[test]
fn a_colours_alpha_names_its_surface_and_every_surface_has_its_numbers() {
    for (code, surface) in Surface::ALL.into_iter().enumerate() {
        assert_eq!(surface as usize, code);
        let (rough, metal) = surface.roughness_metalness();
        assert!(
            (0.0..=1.0).contains(&rough) && (0.0..=1.0).contains(&metal),
            "{surface:?}"
        );
        assert!(Grain::ALL.contains(&surface.grain()));
    }
    assert!(
        Grain::ALL
            .into_iter()
            .enumerate()
            .all(|(code, grain)| grain as usize == code)
    );
    // Only walls and roofs have a grain, each its own.
    let grained: Vec<Grain> = Surface::ALL
        .into_iter()
        .map(Surface::grain)
        .filter(|g| *g != Grain::None)
        .collect();
    assert_eq!(
        grained,
        [
            Grain::Plaster,
            Grain::Courses,
            Grain::Ribs,
            Grain::Boards,
            Grain::Tiles,
            Grain::Gravel
        ]
    );
    use Finish::*;
    let finishes = [
        Paint, White, Black, FrameCoat, Aluminium, Anodised, Chrome, Steel, Cases, Rubber, Seat,
        Chain, Spring, Lamp, Tail, Cage, Webbing, Header, Jersey, Trim, Pants, Boot, Buckle, Glove,
        Helmet, Lens, Strap, Armour,
    ];
    let mut surfaces = Vec::new();
    for finish in finishes {
        let [r, g, b, alpha] = finish.colour();
        assert_eq!(alpha, finish.surface() as u8, "{finish:?}");
        assert!(
            alpha < vehicles::look::SHADOW_ONLY && u32::from(r) + u32::from(g) + u32::from(b) > 0
        );
        surfaces.push(finish.surface());
    }
    // Vehicles and riders are made of metal, paint, plastic, rubber, cloth, glass and lamps.
    surfaces.sort();
    surfaces.dedup();
    assert_eq!(surfaces, Surface::ALL[..11]);
    assert!(
        Finish::Chrome.surface().roughness_metalness().1 == 1.0
            && Finish::Rubber.surface().roughness_metalness().0 > 0.8
    );
}

#[test]
fn a_look_is_drawn_while_something_it_hangs_on_is_there_and_a_strut_stretches_until_it_tears()
-> Result<(), xpbd::Error> {
    let mut sim = Sim::new(Settings::default());
    let a = sim.add_body(Body::dynamic(
        DVec3::ZERO,
        DQuat::IDENTITY,
        1.0,
        DVec3::ONE,
    )?)?;
    let b = sim.add_body(Body::particle(DVec3::Y, 1.0)?)?;
    let spec = xpbd::BeamSpec {
        stiffness: 1.0e3,
        damping: 1.0,
        yield_force: 1.0e3,
        break_strain: 0.5,
    };
    let beam = sim.add_beam(a, b, DVec3::ZERO, DVec3::Y, spec)?;
    let mesh = Mesh::default();
    let end = |body, rest| End {
        body,
        rest,
        spawn: Frame::IDENTITY,
    };
    let strut = Strut {
        ends: [end(a, DVec3::ZERO), end(b, DVec3::Y)],
        mesh: mesh.clone(),
        shares: vec![1.0, 0.25, 0.0],
    };
    let looks = [
        Look::Rigid {
            body: a,
            mesh: mesh.clone(),
        },
        Look::Skinned {
            nodes: vec![a, b],
            mesh: mesh.clone(),
        },
        Look::Rods {
            beams: vec![beam],
            radius: 0.01,
            colour: [0; 4],
        },
        Look::Strut(strut.clone()),
        Look::Blended {
            bones: vec![(a, Frame::IDENTITY), (b, Frame::IDENTITY)],
            mesh,
            weights: Vec::new(),
        },
    ];
    assert!(looks.iter().all(|look| look.drawn(&sim)));
    sim.remove_body(a); // and the beam with it
    let still: Vec<bool> = looks.iter().map(|look| look.drawn(&sim)).collect();
    assert_eq!(still, [false, true, false, true, true]);
    sim.remove_body(b);
    assert!(looks.iter().all(|look| !look.drawn(&sim)));

    // The strut's ends ride their bodies; between them it lies along the line from one mount
    // to the other, however the bodies have moved, until it is 1.4 times its length.
    assert_eq!(
        strut.weights(),
        [
            Weight {
                bones: [0, 1],
                share: 1.0
            },
            Weight {
                bones: [0, 1],
                share: 0.25
            },
            Weight {
                bones: [0, 1],
                share: 0.0
            }
        ]
    );
    let mut seq = Seq(5);
    for case in 0..200 {
        let (fa, mut fb) = (seq.frame(), seq.frame());
        let apart = seq.range(0.2, 2.5);
        fb.at = fa.at + seq.point(1.0).normalize_or(DVec3::X) * apart - fb.turn * DVec3::Y;
        let (pa, pb) = (fa.apply(DVec3::ZERO), fb.apply(DVec3::Y));
        assert!((pa.distance(pb) - apart).abs() < 1e-9);
        assert_eq!(
            strut.torn(&fa, &fb),
            apart > vehicles::look::STRUT_TEARS,
            "case {case}: {apart} m"
        );
        let [first, second] = strut.moves(&fa, &fb, true);
        let (at_first, _) = first.apply(Vec3::ZERO, Vec3::X);
        let (at_second, _) = second.apply(Vec3::Y, Vec3::X);
        assert!(
            at_first.as_dvec3().distance(pa) < 1e-4 && at_second.as_dvec3().distance(pb) < 1e-4,
            "case {case}"
        );
        // Both ends are turned alike: the strut's own axis points from one mount to the other.
        let axis = first.apply(Vec3::Y, Vec3::Y).1.as_dvec3();
        assert!(
            axis.distance((pb - pa) / apart) < 1e-4
                && first.real.dot(second.real).abs() > 1.0 - 1e-5,
            "case {case}"
        );
        // Torn, each piece goes with its own body.
        let [first, second] = strut.moves(&fa, &fb, false);
        let p = seq.point(1.0);
        assert!(
            first
                .apply(p.as_vec3(), Vec3::X)
                .0
                .as_dvec3()
                .distance(fa.apply(p))
                < 2e-4
        );
        assert!(
            second
                .apply(p.as_vec3(), Vec3::X)
                .0
                .as_dvec3()
                .distance(fb.apply(p))
                < 2e-4
        );
    }
    Ok(())
}

// ----- mesh builders -----

#[test]
fn a_kit_colours_each_carriers_meshes_and_a_pod_along_the_vehicle_is_closed() {
    let (a, z) = (Vec3::new(0.3, -0.2, 0.5), Vec3::new(-0.4, 0.6, 1.1));
    let mut long = Build::default();
    lengthwise(
        &mut long,
        0.3,
        &[
            (0.0, 0.5, 0.1, 0.1, 2.0),
            (-0.6, 0.6, 0.2, 0.15, 3.0),
            (-1.2, 0.5, 0.05, 0.1, 2.0),
        ],
    );
    let mesh = coloured(long.clone(), Finish::Paint);
    assert_eq!(mesh.indices, long.indices);
    assert!(
        mesh.vertices.len() == long.vertices.len()
            && mesh
                .vertices
                .iter()
                .all(|v| v.colour == Finish::Paint.colour())
    );
    // Running along the vehicle (-z), right of the middle, and a closed solid.
    assert!(
        mesh.vertices
            .iter()
            .all(|v| v.p.x > 0.0 && v.p.z <= 1e-5 && v.p.z >= -1.2 - 1e-5)
    );
    assert_eq!(::mesh::check::closed(&mesh.corners()), []);

    // A kit keeps one build for each carrier and finish, and hands back one mesh a carrier.
    let mut kit: Kit<u8> = Kit::default();
    kit.on(2, Finish::Paint).block(Vec3::ZERO, Vec3::ONE);
    kit.on(2, Finish::Chrome).rod(a, z, 0.1);
    kit.on(2, Finish::Paint).ball(a, 0.1);
    kit.on(1, Finish::Rubber).ball(a, 0.1);
    let meshes = kit.meshes();
    assert_eq!(meshes.keys().copied().collect::<Vec<_>>(), [1, 2]);
    let colours = |m: &Mesh| {
        let mut all: Vec<[u8; 4]> = m.vertices.iter().map(|v| v.colour).collect();
        all.dedup();
        all
    };
    assert_eq!(colours(&meshes[&1]), [Finish::Rubber.colour()]);
    assert_eq!(
        colours(&meshes[&2]),
        [Finish::Paint.colour(), Finish::Chrome.colour()]
    );
    assert!(
        meshes[&2]
            .indices
            .iter()
            .all(|i| (*i as usize) < meshes[&2].vertices.len())
    );
}

#[test]
fn a_struts_pieces_ride_their_ends() {
    let piece = |at: Vec3| {
        let mut b = Build::default();
        b.block(at, Vec3::splat(0.05));
        coloured(b, Finish::Spring)
    };
    let (from, to) = (Vec3::ZERO, Vec3::Y * 2.0);
    let (mesh, shares) = strut_mesh(
        [
            Some(piece(from)),
            Some(piece(to)),
            Some(piece(Vec3::Y * 0.5)),
        ],
        from,
        to,
    );
    let count = piece(from).vertices.len();
    assert_eq!((mesh.vertices.len(), shares.len()), (3 * count, 3 * count));
    assert!(
        shares[..count].iter().all(|s| *s == 1.0)
            && shares[count..2 * count].iter().all(|s| *s == 0.0)
    );
    for (v, share) in mesh.vertices.iter().zip(&shares).skip(2 * count) {
        // A spanning piece: shared out along the line between the seats.
        assert!((share - (1.0 - v.p.y / 2.0).clamp(0.0, 1.0)).abs() < 1e-6);
    }
    let (only, shares) = strut_mesh([None, None, Some(piece(to * 2.0))], from, to);
    assert!(
        only.vertices.len() == count && shares.iter().all(|s| *s == 0.0),
        "past the far seat: wholly on it"
    );
}

// ----- chain, skeleton, limbs -----

#[test]
fn a_chain_has_an_even_number_of_links_for_its_gap_and_comes_off_when_the_axle_goes()
-> Result<(), xpbd::Error> {
    let (radii, pitch) = ((0.03, 0.1), 0.0159);
    let mut last = 0;
    for gap in [0.3f32, 0.45, 0.6, 0.75] {
        let links = Chain::links_for(gap, radii, pitch);
        // Round both sprockets and along both runs, to the nearest pair of links.
        let around = 2.0 * gap + std::f32::consts::PI * (radii.0 + radii.1);
        assert!(
            links.is_multiple_of(2)
                && links > last
                && (links as f32 * pitch - around).abs() < 2.0 * pitch + 0.02 * around,
            "{links} links for {gap} m"
        );
        last = links;
    }
    let mut sim = Sim::new(Settings::default());
    let engine = sim.add_body(Body::dynamic(
        DVec3::ZERO,
        DQuat::IDENTITY,
        1.0,
        DVec3::ONE,
    )?)?;
    let hub = sim.add_body(Body::dynamic(
        DVec3::Z * 0.6,
        DQuat::IDENTITY,
        1.0,
        DVec3::ONE,
    )?)?;
    let chain = Chain {
        engine,
        front: DVec3::new(0.1, 0.0, 0.0),
        hub,
        arm: engine,
        x: 0.1,
        radii,
        pitch,
        links: Chain::links_for(0.6, radii, pitch),
        gap: 0.6,
    };
    assert!(Look::Chain(chain.clone()).drawn(&sim));
    let mut seq = Seq(7);
    for case in 0..40 {
        // Wherever the bike is and however far the wheel has turned, the chain is drawn round
        // its two sprockets, in the engine's frame.
        let bike = seq.frame();
        let axle = DVec3::new(0.0, seq.range(-0.05, 0.05), 0.6 + seq.range(-0.05, 0.05));
        let hub_frame = bike.after(&Frame {
            at: axle,
            turn: DQuat::from_rotation_x(seq.range(-6.0, 6.0)),
        });
        assert!(!chain.thrown(&bike, &hub_frame), "case {case}");
        let mesh = chain.mesh(&bike, &hub_frame, &bike);
        let tris = mesh.indices.len() / 3;
        assert_eq!(tris % chain.links, 0);
        assert!(
            tris >= 8 * chain.links
                && mesh
                    .vertices
                    .iter()
                    .all(|v| v.colour == Finish::Chain.colour())
        );
        for v in &mesh.vertices {
            let local = bike.inverse().apply(v.p.as_dvec3());
            assert!(
                (local.x - 0.1).abs() < 0.02,
                "case {case}: in the chain's plane"
            );
            // Between the sprockets' far sides, no further out than the bigger one.
            assert!(
                local.z > -0.05
                    && local.z < axle.z + 0.12
                    && (local.y - axle.y * local.z / axle.z).abs() < 0.12,
                "case {case}: {local}"
            );
        }
        // The axle gone 15% further than the chain is long: it has come off.
        let gone = bike.after(&Frame {
            at: DVec3::new(0.1, 0.0, 0.0) + seq.point(1.0).normalize_or(DVec3::Z) * 0.7,
            turn: DQuat::IDENTITY,
        });
        assert!(chain.thrown(&bike, &gone), "case {case}");
    }
    sim.remove_body(hub);
    assert!(!Look::Chain(chain).drawn(&sim));
    Ok(())
}

#[test]
fn a_person_stands_on_the_ground_and_every_vertex_of_the_figure_has_its_bones() {
    let rest = Skeleton::rest();
    // Standing on the ground, facing -z, head up, the two sides mirror images.
    assert!(rest.right == DVec3::X && rest.forward == DVec3::NEG_Z);
    assert!(rest.feet.iter().all(|f| f.y >= 0.0 && f.y < 0.05));
    assert!(
        rest.head.y > rest.chest.y
            && rest.chest.y > rest.spine.y
            && rest.spine.y > rest.pelvis.y
            && rest.pelvis.y > rest.knees[0].y
    );
    assert!(
        rest.head.y > 1.5 && rest.head.y < 1.9,
        "the head's centre is at {}",
        rest.head.y
    );
    for joints in [
        rest.shoulders,
        rest.elbows,
        rest.palms,
        rest.hips,
        rest.knees,
        rest.feet,
    ] {
        let mirrored = DVec3::new(-joints[1].x, joints[1].y, joints[1].z);
        assert!(
            joints[0].distance(mirrored) < 1e-12 && joints[0].x < 0.0,
            "left first: {joints:?}"
        );
    }
    assert!(rest.pelvis.distance((rest.hips[0] + rest.hips[1]) / 2.0) < 1e-12);
    // The limbs' bones have the same lengths on both sides.
    let frames = rest.frames();
    assert_eq!(frames.len(), BONES);
    assert_eq!(Bone::ShinR as usize + 1, BONES);
    for (bone, at) in [
        (Bone::Pelvis, rest.pelvis),
        (Bone::Torso, rest.spine),
        (Bone::UpperArmL, rest.shoulders[0]),
        (Bone::ForearmL, rest.elbows[0]),
        (Bone::UpperArmR, rest.shoulders[1]),
        (Bone::ForearmR, rest.elbows[1]),
        (Bone::ThighL, rest.hips[0]),
        (Bone::ShinL, rest.knees[0]),
        (Bone::ThighR, rest.hips[1]),
        (Bone::ShinR, rest.knees[1]),
    ] {
        let frame = frames[bone as usize];
        assert!(
            frame.at.distance(at) < 1e-9 && (frame.turn.length() - 1.0).abs() < 1e-9,
            "{bone:?}: {frame:?}"
        );
    }
    // Each limb bone's Y runs along it, to its next joint.
    for (bone, to) in [
        (Bone::UpperArmL, rest.elbows[0]),
        (Bone::ForearmR, rest.palms[1]),
        (Bone::ThighL, rest.knees[0]),
        (Bone::ShinR, rest.feet[1]),
    ] {
        let frame = frames[bone as usize];
        let along = (to - frame.at).normalize();
        assert!((frame.turn * DVec3::Y).distance(along) < 1e-6, "{bone:?}");
    }
    assert!((frames[Bone::Torso as usize].turn * DVec3::Y).distance(DVec3::Y) < 1e-9);

    let figure = figure();
    let mesh = &figure.mesh;
    assert!(mesh.vertices.len() > 500 && figure.weights.len() == mesh.vertices.len());
    assert!(
        mesh.indices
            .iter()
            .all(|i| (*i as usize) < mesh.vertices.len())
    );
    assert!(
        mesh.vertices
            .iter()
            .all(|v| (v.n.length() - 1.0).abs() < 1e-3)
    );
    assert!(
        figure
            .weights
            .iter()
            .all(|w| w.bones.iter().all(|b| usize::from(*b) < BONES)
                && (0.0..=1.0).contains(&w.share))
    );
    // Every bone moves some of it, and it is a person's size, feet on the ground.
    for bone in 0..BONES as u8 {
        assert!(
            figure
                .weights
                .iter()
                .any(|w| w.bones[0] == bone && w.share > 0.5),
            "bone {bone} moves nothing"
        );
    }
    let (low, high) = mesh
        .vertices
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| {
            (lo.min(v.p.y), hi.max(v.p.y))
        });
    let widest = mesh
        .vertices
        .iter()
        .map(|v| v.p.x.abs())
        .fold(0.0, f32::max);
    assert!(
        low > -0.05 && low < 0.05 && high > 1.7 && high < 2.0 && widest > 0.2 && widest < 0.6,
        "{low} to {high}, {widest} wide"
    );
    // Wearing a rider's kit.
    assert!(
        mesh.vertices
            .iter()
            .any(|v| v.colour == Finish::Helmet.colour())
            && mesh
                .vertices
                .iter()
                .any(|v| v.colour == Finish::Boot.colour())
    );
}

#[test]
fn a_limb_reaches_its_hand_or_foot_with_both_bones_at_their_lengths_bending_towards_its_pole() {
    let mut seq = Seq(8);
    for case in 0..500 {
        let (a, l1, l2) = (seq.point(1.0), seq.range(0.2, 0.6), seq.range(0.2, 0.6));
        let dir = seq.point(1.0).normalize_or(DVec3::X);
        let pole = seq.point(1.0);
        let reach = seq.range((l1 - l2).abs() + 0.01, (l1 + l2) * 1.3);
        let c = a + dir * reach;
        let joint = two_bone(a, c, l1, l2, pole);
        assert!(
            joint.is_finite() && (joint.distance(a) - l1).abs() < 1e-9,
            "case {case}"
        );
        if reach < (l1 + l2) * 0.999 {
            assert!(
                (joint.distance(c) - l2).abs() < 1e-9,
                "case {case}: {} for {l2}",
                joint.distance(c)
            );
            // Bent to the pole's side of the line from shoulder to hand.
            let side = pole - dir * pole.dot(dir);
            if side.length() > 0.05 {
                assert!((joint - a).dot(side) > 0.0, "case {case}");
            }
        } else {
            // Out of reach: straight at it.
            assert!((joint - a).normalize().dot(dir) > 0.99, "case {case}");
        }
    }
    // Hand on shoulder, and a pole along the limb: still an answer.
    let folded = two_bone(DVec3::ZERO, DVec3::ZERO, 0.3, 0.3, DVec3::X);
    assert!(folded.is_finite() && (folded.length() - 0.3).abs() < 1e-9);
    let along = two_bone(DVec3::ZERO, DVec3::Y * 0.4, 0.3, 0.3, DVec3::Y);
    assert!(
        along.is_finite()
            && (along.length() - 0.3).abs() < 1e-9
            && (along.distance(DVec3::Y * 0.4) - 0.3).abs() < 1e-9
    );
}
