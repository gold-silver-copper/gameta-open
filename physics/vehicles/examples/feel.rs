//! How the vehicles ride, in numbers: soft sand straight and turning, a dune climb, a slalom on
//! hardpan, a fast straight, and landings from 1 and 2 m. Run on the measuring machine:
//!
//!     cargo run --release -p vehicles --example feel
//!
//! Each case prints whether the rider stayed on, and what says how it felt: how far the lean
//! strayed from what was asked, how much the bars shook, how often a landing bounced a wheel
//! off the ground again.

use vehicles::{Controls, Grip, Ground, Kind, Vehicle};
use xpbd::{DVec3, Error, Material, Settings, Sim, Terrain};

const DT: f64 = 1.0 / 300.0;

/// Ground of one grip, flat up to `foot` (along -z) and climbing at `slope` beyond it.
struct Field {
    grip: Grip,
    foot: f64,
    slope: f64,
}

impl Terrain for Field {
    fn height(&self, at: DVec3) -> f64 {
        let z = at.z;
        // The slope bends up over BEND metres, as a dune's foot does.
        let d = (self.foot - z).max(0.0);
        let tan = self.slope.tan();
        if d < BEND {
            tan * d * d / (2.0 * BEND)
        } else {
            tan * (d - BEND / 2.0)
        }
    }
    fn sample(&self, at: DVec3) -> (f64, DVec3) {
        (self.height(at), {
            let z = at.z;
            let d = (self.foot - z).max(0.0);
            let rise = self.slope.tan() * (d / BEND).min(1.0);
            DVec3::new(0.0, 1.0, rise).normalize()
        })
    }
    fn material(&self, _at: DVec3) -> Material {
        Material::new(0.7, 0.6, 0.05)
    }
}

impl Ground for Field {
    fn grip(&self, _x: f64, _z: f64) -> Grip {
        self.grip
    }
}

const BEND: f64 = 8.0;

const PLAYA: Grip = Grip {
    grip: 0.95,
    firmness: 1.25,
    rolling: 0.012,
};
const WASH: Grip = Grip {
    grip: 0.65,
    firmness: 0.5,
    rolling: 0.1,
};
const DUNE: Grip = Grip {
    grip: 0.6,
    firmness: 0.35,
    rolling: 0.16,
};

/// What a run measured.
#[derive(Default)]
struct Run {
    fell: Option<f64>,
    /// RMS of lean minus the lean the rider aimed for, and the worst (rad).
    lean_err: (f64, f64),
    /// RMS of the bars' turning rate (rad/s): shake.
    bar_rate: f64,
    /// Times a wheel that had touched down left the ground again for more than 50 ms.
    bounces: usize,
    peak_load: f64,
    distance: f64,
    climbed: f64,
    speed: f64,
    turned: f64,
}

fn run(
    name: &str,
    kind: Kind,
    ground: &Field,
    height: f64,
    speed: f64,
    seconds: f64,
    mut c: impl FnMut(f64, f64) -> Controls,
) -> Result<Run, Error> {
    let mut sim = Sim::new(Settings {
        substeps: 8,
        ..Settings::default()
    });
    let mut v = Vehicle::spawn(&mut sim, kind, DVec3::new(0.0, height, 0.0), 0.0, DT, 1)?;
    v.launch(&mut sim, speed);
    let start = v.focus(&sim).map_or(DVec3::ZERO, |f| f.0);
    let mut r = Run::default();
    let (mut n, mut sq, mut rate_sq) = (0.0, 0.0, 0.0);
    // Per wheel: whether it has touched down yet, and how long it has been off since.
    let mut off: Vec<Option<f64>> = Vec::new();
    let mut heading = 0.0;
    let steps = (seconds / DT) as usize;
    for i in 0..steps {
        let t = i as f64 * DT;
        let controls = c(t, v.telemetry().speed);
        v.drive(&mut sim, ground, &controls, DT)?;
        sim.step(DT, Some(ground))?;
        let tel = v.telemetry();
        if trace(name) && i % 15 == 0 {
            let slide = |k: usize| {
                tel.wheels
                    .get(k)
                    .copied()
                    .flatten()
                    .map_or("air ".to_string(), |w| {
                        format!("{:5.0}{}", w.load, if w.sliding { "S" } else { " " })
                    })
            };
            let (lean, steer, hands) = v.bike().map_or((0.0, 0.0, 0.0), |b| {
                (b.lean(&sim), b.steer(&sim).0, b.hands)
            });
            let holds: String = v.rider().map_or(String::new(), |r| {
                r.holds
                    .iter()
                    .map(|h| if h.is_some() { 'H' } else { '-' })
                    .collect::<String>()
                    + &format!(
                        " boots {:.2} {:.2} up, {:.2} {:.2} off the pegs",
                        r.boot(&sim, 0).map_or(0.0, |b| b.y - ground.height(b)),
                        r.boot(&sim, 1).map_or(0.0, |b| b.y - ground.height(b)),
                        r.boot_gap(&sim, 0).unwrap_or(0.0),
                        r.boot_gap(&sim, 1).unwrap_or(0.0)
                    )
            });
            let seat = v.rider().and_then(|r| sim.body(r.pelvis)).map_or(0.0, |p| {
                v.frame(&sim)
                    .map_or(0.0, |(at, rot)| (rot.inverse() * (p.position - at)).y)
            });
            let (y, pitch) = v.frame(&sim).map_or((0.0, 0.0), |(at, rot)| {
                let f = rot * DVec3::NEG_Z;
                (at.y, f.y.asin())
            });
            println!(
                "  t {t:5.2} y {y:5.2} pitch {pitch:6.3} v {:5.1} lean {lean:6.3} steer {steer:6.3} hands {hands:6.1} holds {holds} pelvis {seat:.2} wheels {} {} {} {} gear {} rpm {:.0}",
                tel.speed,
                slide(0),
                slide(1),
                slide(2),
                slide(3),
                tel.gear,
                tel.rpm
            );
        }
        if !tel.ridden {
            r.fell = Some(t);
            break;
        }
        off.resize(tel.wheels.len(), None);
        for (w, off) in tel.wheels.iter().zip(&mut off) {
            *off = match (w, *off) {
                (Some(_), _) => Some(0.0),
                (None, Some(gone)) => {
                    if gone < 0.05 && gone + DT >= 0.05 {
                        r.bounces += 1;
                    }
                    Some(gone + DT)
                }
                (None, None) => None,
            };
        }
        for w in tel.wheels.iter().flatten() {
            r.peak_load = r.peak_load.max(w.load);
        }
        if let (Some(b), Some((_, rot))) = (v.bike(), v.focus(&sim)) {
            let up = rot * DVec3::Y;
            if up.y < 0.3 {
                r.fell = Some(t);
                break;
            }
            if t > 1.0 {
                // The lean the rider asks for, at once: the error holds how fast it follows.
                let aimed =
                    vehicles::bike::Bike::lean_asked(controls.steer, tel.speed, ground.grip.grip);
                let err = b.lean(&sim) - aimed;
                sq += err * err;
                r.lean_err.1 = r.lean_err.1.max(err.abs());
                rate_sq += b.steer(&sim).1.powi(2);
                n += 1.0;
            }
        }
        if let Some((_, rot)) = v.focus(&sim) {
            let f = rot * DVec3::NEG_Z;
            heading = f.x.atan2(-f.z);
        }
    }
    if n > 0.0 {
        r.lean_err.0 = (sq / n).sqrt();
        r.bar_rate = (rate_sq / n).sqrt();
    }
    let end = v.focus(&sim).map_or(start, |f| f.0);
    r.distance = DVec3::new(end.x - start.x, 0.0, end.z - start.z).length();
    r.climbed = end.y - start.y;
    r.speed = v.telemetry().speed;
    r.turned = heading.to_degrees();
    Ok(r)
}

/// Whether `FEEL_TRACE` names this case (a part of its name), to print its run step by step.
fn trace(name: &str) -> bool {
    std::env::var("FEEL_TRACE").is_ok_and(|t| !t.is_empty() && name.contains(&t))
}

fn report(name: &str, r: &Run) {
    let fate = r
        .fell
        .map_or("rode".to_string(), |t| format!("FELL at {t:.1} s"));
    println!(
        "{name:<34} {fate:<14} lean err rms {:.3} worst {:.3}  bars {:.2} rad/s  bounces {}  peak load {:.0} N  {:.0} m  climbed {:.1} m  end {:.1} m/s  turned {:.0}°",
        r.lean_err.0,
        r.lean_err.1,
        r.bar_rate,
        r.bounces,
        r.peak_load,
        r.distance,
        r.climbed,
        r.speed,
        r.turned
    );
}

fn flat(grip: Grip) -> Field {
    Field {
        grip,
        foot: -1e9,
        slope: 0.0,
    }
}

/// Runs one case and prints what it measured.
fn case(
    name: &str,
    kind: Kind,
    ground: &Field,
    (height, speed, seconds): (f64, f64, f64),
    c: impl FnMut(f64, f64) -> Controls,
) -> Result<(), Error> {
    // FEEL_ONLY picks the cases whose names hold it, and the vehicle (Bike or Buggy).
    if let Ok(only) = std::env::var("FEEL_ONLY")
        && !only
            .split(',')
            .all(|o| name.contains(o) || format!("{kind:?}") == o)
    {
        return Ok(());
    }
    let r = run(name, kind, ground, height, speed, seconds, c)?;
    report(name, &r);
    Ok(())
}

fn main() -> Result<(), Error> {
    let throttle = |t: f64| {
        move |_, _| Controls {
            throttle: t,
            ..Controls::default()
        }
    };
    for kind in [Kind::Bike, Kind::Buggy] {
        println!("{kind:?}");
        for (name, grip) in [("wash", WASH), ("dune sand", DUNE)] {
            for speed in [6.0, 12.0] {
                let what = format!("{name} straight from {speed} m/s");
                case(&what, kind, &flat(grip), (0.0, speed, 12.0), throttle(0.6))?;
            }
            let what = format!("{name} turn 0.6 at 10 m/s");
            case(&what, kind, &flat(grip), (0.0, 10.0, 12.0), |t, _| {
                Controls {
                    throttle: 0.4,
                    steer: if t > 2.0 { 0.6 } else { 0.0 },
                    ..Controls::default()
                }
            })?;
        }
        for (name, grip) in [("earth", Grip::FIRM), ("wash", WASH)] {
            for speed in [5.0, 8.0] {
                for steer in [0.6, 1.0] {
                    // Holding the speed on the throttle round a turn between walking pace and
                    // the faster cases.
                    let what = format!("{name} turn {steer} holding {speed} m/s");
                    case(&what, kind, &flat(grip), (0.0, speed, 10.0), |t, v| {
                        Controls {
                            throttle: (0.3 * (speed - v)).clamp(0.0, 1.0),
                            brake: (0.3 * (v - speed - 0.5)).clamp(0.0, 1.0),
                            steer: if t > 1.0 { steer } else { 0.0 },
                            ..Controls::default()
                        }
                    })?;
                }
            }
        }
        for (name, grip) in [("wash", WASH), ("dune sand", DUNE), ("earth", Grip::FIRM)] {
            for open in [0.5, 0.7, 1.0] {
                let what = format!("{name} from a stop, throttle {open}");
                case(&what, kind, &flat(grip), (0.0, 0.0, 8.0), throttle(open))?;
            }
        }
        for (ground, grip, degrees) in [
            ("dune", DUNE, 15.0_f64),
            ("dune", DUNE, 25.0),
            ("earth", Grip::FIRM, 15.0),
        ] {
            let dune = Field {
                grip,
                foot: -25.0,
                slope: degrees.to_radians(),
            };
            let what = format!("{ground} climb {degrees}° full throttle");
            case(&what, kind, &dune, (0.0, 10.0, 12.0), throttle(1.0))?;
        }
        let legs = |t: f64| {
            if t < 2.0 {
                0.0
            } else if ((t - 2.0) / 1.5) as i64 % 2 == 0 {
                1.0
            } else {
                -1.0
            }
        };
        case(
            "slalom on playa, 1.5 s legs",
            kind,
            &flat(PLAYA),
            (0.0, 12.0, 14.0),
            |t, _| Controls {
                throttle: 0.2,
                steer: legs(t),
                ..Controls::default()
            },
        )?;
        case(
            "fast slalom on playa, 2.5 s legs",
            kind,
            &flat(PLAYA),
            (0.0, 25.0, 14.0),
            |t, _| Controls {
                throttle: 0.6,
                steer: 0.6 * legs(t / 2.5 * 1.5),
                ..Controls::default()
            },
        )?;
        case(
            "straight on playa from 32 m/s",
            kind,
            &flat(PLAYA),
            (0.0, 32.0, 8.0),
            throttle(1.0),
        )?;
        case(
            "standing still, 6 s",
            kind,
            &flat(Grip::FIRM),
            (0.0, 0.0, 6.0),
            |_, _| Controls::default(),
        )?;
        case(
            "standing still in dune sand, 6 s",
            kind,
            &flat(DUNE),
            (0.0, 0.0, 6.0),
            |_, _| Controls::default(),
        )?;
        case(
            "slow full lock at 2.5 m/s",
            kind,
            &flat(Grip::FIRM),
            (0.0, 2.5, 10.0),
            |t, _| Controls {
                throttle: 0.05,
                steer: if t > 1.0 { 1.0 } else { 0.0 },
                ..Controls::default()
            },
        )?;
        for hold in [1.0, 1.5, 2.0, 2.5] {
            // A rider holding a walking pace on the throttle round a full-lock turn.
            let what = format!("full lock holding {hold} m/s");
            case(&what, kind, &flat(Grip::FIRM), (0.0, hold, 12.0), |t, v| {
                Controls {
                    throttle: (hold - v).clamp(0.0, 1.0),
                    brake: (0.3 * (v - hold - 0.3)).clamp(0.0, 1.0),
                    steer: if t > 1.0 { 1.0 } else { 0.0 },
                    ..Controls::default()
                }
            })?;
        }
        for (drop, speed, open) in [
            (1.0, 10.0, 0.3),
            (2.0, 10.0, 0.3),
            (1.0, 10.0, 0.0),
            (2.0, 0.0, 0.0),
        ] {
            let what = format!("landing from {drop} m at {speed} m/s, throttle {open}");
            case(
                &what,
                kind,
                &flat(Grip::FIRM),
                (drop, speed, 4.0),
                throttle(open),
            )?;
        }
    }
    Ok(())
}
