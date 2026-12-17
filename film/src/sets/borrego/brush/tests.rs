use super::*;
use vehicles::{Controls, Flat, Kind, Vehicle};
use xpbd::Settings;

const DT: f64 = 1.0 / 300.0;
/// Plants are brought in and let go this often, in steps, as the game does.
const EVERY: usize = 8;

/// A test's own plants.
struct Field(Vec<(Plant, bool)>);

impl Flora for Field {
    fn plants_near(&self, p: Vec2, reach: f32, out: &mut Vec<(Plant, bool)>) {
        out.extend(
            self.0
                .iter()
                .filter(|(plant, _)| Vec2::new(plant.at.x, plant.at.z).distance(p) <= reach)
                .copied(),
        );
    }
}

fn plant(form: Form, at: Vec3, height: f32, variety: f32) -> Plant {
    Plant {
        at,
        form,
        height,
        crown: height * form.crown_share(),
        variety,
        collider: None,
    }
}

fn sim(substeps: u32) -> Sim {
    Sim::new(Settings {
        substeps,
        ..Settings::default()
    })
}

fn level_ground() -> xpbd::Plane {
    xpbd::Plane {
        point: DVec3::ZERO,
        normal: DVec3::Y,
        material: Material::new(0.8, 0.6, 0.0),
    }
}

/// A roller as heavy as a ridden bike: a 300 kg capsule lying across the way, rolling at `speed` from `at` along
/// `way` (level).
fn roller(sim: &mut Sim, at: DVec3, way: DVec3, speed: f64) -> BodyId {
    let radius = 0.3;
    let shape = Shape::Capsule {
        half_height: 0.8,
        radius,
    };
    let volume = std::f64::consts::PI * radius * radius * (1.6 + 4.0 / 3.0 * radius);
    // Its axis across the way.
    let across = way.cross(DVec3::Y);
    let body = Body::solid(
        at + DVec3::Y * (radius + 0.01),
        DQuat::from_rotation_arc(DVec3::Y, across),
        Collider::new(shape, TWIGS),
        300.0 / volume,
    )
    .unwrap();
    let id = sim.add_body(body).unwrap();
    let b = sim.body_mut(id).unwrap();
    b.velocity = way * speed;
    b.angular_velocity = across * (speed / radius);
    id
}

/// How far each stem's line stands above the level (rad), as kept, and whether it broke off.
fn kept_stems(brush: &Brush, key: PlantKey) -> Vec<(f64, bool)> {
    brush
        .kept(key)
        .unwrap()
        .iter()
        .map(|r| ((r.turn * DVec3::Y).y.clamp(-1.0, 1.0).asin(), r.loose))
        .collect()
}

/// The lowest any live stem of `key` lies now, above the level (rad).
fn lowest(brush: &Brush, sim: &Sim, key: PlantKey) -> f64 {
    brush.live.get(&key).map_or(f64::INFINITY, |live| {
        live.stems
            .iter()
            .filter_map(|h| {
                let b = sim.body(h.body)?;
                let (_, turn) = h.rest(Pose {
                    pos: b.position,
                    rot: b.rotation,
                });
                Some((turn * DVec3::Y).y.clamp(-1.0, 1.0).asin())
            })
            .fold(f64::INFINITY, f64::min)
    })
}

/// A run of the brush and solver on level ground: the plants, the time, and what the brush
/// keeps.
struct Run {
    sim: Sim,
    brush: Brush,
    field: Field,
    time: f64,
}

impl Run {
    fn new(substeps: u32, plants: Vec<Plant>) -> Run {
        Run {
            sim: sim(substeps),
            brush: Brush::default(),
            field: Field(plants.into_iter().map(|p| (p, false)).collect()),
            time: 0.0,
        }
    }

    /// Steps for `seconds`, the one mover being `track` (or something still at `at`),
    /// calling `watch` after every step.
    fn go(
        &mut self,
        seconds: f64,
        track: Option<BodyId>,
        at: DVec3,
        watch: &mut dyn FnMut(&Brush, &Sim),
    ) {
        let ground = level_ground();
        for i in 0..(seconds / DT) as usize {
            if i % EVERY == 0 {
                let movers = match track.and_then(|id| self.sim.body(id)) {
                    Some(b) => [(b.position, b.velocity)],
                    None => [(at, DVec3::ZERO)],
                };
                self.brush
                    .update(&mut self.sim, &self.field, &movers, self.time, DT);
            }
            self.sim.step(DT, Some(&ground)).unwrap();
            self.time += DT;
            watch(&self.brush, &self.sim);
        }
    }

    /// Rolls the roller over the plants from `from` along `way`, then takes it away until the
    /// plants have left the solver. Returns the lowest any stem of `key` lay meanwhile.
    fn roll(&mut self, key: PlantKey, from: DVec3, way: DVec3) -> f64 {
        let roll = roller(&mut self.sim, from, way, 6.0);
        let mut low = f64::INFINITY;
        self.go(2.0, Some(roll), DVec3::ZERO, &mut |brush, sim| {
            low = low.min(lowest(brush, sim, key));
        });
        self.sim.remove_body(roll);
        let far = DVec3::new(0.0, 0.0, -200.0);
        self.go(3.0, None, far, &mut |_, _| {});
        assert!(
            self.brush.live.is_empty(),
            "the plants never left the solver"
        );
        low
    }
}

const AT: Vec3 = Vec3::new(0.0, 0.0, -3.0);

/// The bushes the crush tests roll over: one creosote turned to each of
/// `BUSHES` even headings. A plant's turn is `(variety * 97).fract()` of a
/// full turn, so variety k / 32 is turned k * 97 / 32 turns: each of the 32
/// headings once.
const BUSHES: u32 = 32;

/// `f` for the variety of every bush of `BUSHES`, on eight threads: (the
/// bush's number, what it gave), by number.
fn over_bushes<T: Send>(f: impl Fn(f32) -> T + Sync) -> Vec<(u32, T)> {
    let bushes: Vec<u32> = (0..BUSHES).collect();
    work::par_map(&bushes, &work::Budget::of(8), |&k| {
        (k, f(k as f32 / BUSHES as f32))
    })
    .into_iter()
    .map(|made| made.expect("a bush's roll panicked"))
    .collect()
}

/// One creosote `height` tall, of `variety`, rolled over along -Z at `substeps`.
fn crushed(substeps: u32, height: f32, variety: f32) -> (Run, PlantKey, f64) {
    let bush = plant(Form::Creosote, AT, height, variety);
    let key = bush.key(false);
    let mut run = Run::new(substeps, vec![bush]);
    let low = run.roll(key, DVec3::ZERO, DVec3::NEG_Z);
    (run, key, low)
}

/// How a rolled-over bush failed to stay flat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Unflat {
    /// Its stems were never pressed down to the ground.
    Unpressed,
    /// Fewer than 3 stems stayed down: it propped itself on their ends.
    Propped,
    /// Fewer than 3 stems were left bent over.
    Unbent,
    /// It did not come back in, or a stem sprang from how it was left.
    Sprang,
}

/// A bush rolled over is pressed flat onto the ground, however tall (its stems lie on it, not
/// propped on their own ends), is left bent over, and stays as it was left once it comes back
/// into the solver: nothing springs it back up. So every one of the `BUSHES`, at 1.4 and 2.4 m,
/// but those listed in [`PROPPED_TALL`], exactly.
#[test]
fn a_flattened_bush_stays_flat_after_it_sleeps() {
    for height in [1.4, 2.4] {
        let bushes = over_bushes(|variety| {
            let mut faults = Vec::new();
            let (mut run, key, low) = crushed(8, height, variety);
            if low >= 0.06 {
                faults.push(Unflat::Unpressed);
            }
            // Several stay down once the roller is gone: pressed, not propped on their ends.
            let kept = kept_stems(&run.brush, key);
            if kept.iter().filter(|(up, _)| *up < 0.3).count() < 3 {
                faults.push(Unflat::Propped);
            }
            let standing: Vec<f64> = standing(&plant(Form::Creosote, AT, height, variety))
                .iter()
                .map(|r| (r.turn * DVec3::Y).y.asin())
                .collect();
            let flattened = kept
                .iter()
                .zip(&standing)
                .filter(|((k, _), s)| *k < **s - 0.5)
                .count();
            if flattened < 3 {
                faults.push(Unflat::Unbent);
            }
            // Something comes near again, standing still: the bush comes back in as it was left.
            let near = DVec3::new(0.0, 0.0, -1.0);
            run.go(1.0, None, near, &mut |_, _| {});
            let sprang = run.brush.live.get(&key).is_none_or(|live| {
                live.stems.iter().zip(&kept).any(|(held, (was, _))| {
                    let b = run.sim.body(held.body).unwrap();
                    let (_, turn) = held.rest(Pose {
                        pos: b.position,
                        rot: b.rotation,
                    });
                    let now = (turn * DVec3::Y).y.clamp(-1.0, 1.0).asin();
                    (now - was).abs() >= 0.1
                })
            });
            if sprang {
                faults.push(Unflat::Sprang);
            }
            faults
        });
        println!("{height} m: {bushes:?}");
        let unflat: Vec<(u32, Vec<Unflat>)> =
            bushes.into_iter().filter(|(_, f)| !f.is_empty()).collect();
        let listed: Vec<(u32, Vec<Unflat>)> = if height > 2.0 {
            PROPPED_TALL
                .iter()
                .map(|&k| (k, vec![Unflat::Propped]))
                .collect()
        } else {
            Vec::new()
        };
        assert_eq!(
            unflat, listed,
            "{height} m: the bushes that do not stay flat (a listed bush that now does: strike it off PROPPED_TALL)"
        );
    }
}

/// Known defect: the 2.4 m `BUSHES` that, rolled over, keep fewer than 3
/// stems down (they prop themselves up on their stems' ends), and fail in no
/// other way. Found in stack plan F2. A fault of the bush, not the draws:
/// main (b52190e17), the same test, props up 30 of the 32 (all but 27 and
/// 28); F2 29 of 32 (all but 2, 11 and 31). The 1.4 m bushes stay flat on
/// both.
const PROPPED_TALL: [u32; 29] = [
    0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27,
    28, 29, 30,
];

/// A plant coming into the solver for the first time stands as it is drawn whole: each stem
/// in its own frame, turned with the plant.
#[test]
fn a_plant_comes_in_as_it_is_drawn() {
    for form in [Form::Creosote, Form::Cholla, Form::PaloVerde] {
        let p = plant(form, AT, 1.5, 0.81);
        let key = p.key(false);
        let mut run = Run::new(8, vec![p]);
        run.go(DT * 2.0, None, AT.as_dvec3(), &mut |_, _| {});
        let mut drawn = Vec::new();
        let mut hidden = HashSet::new();
        run.brush.draw(
            &Poses::capture(&run.sim),
            run.time,
            AT,
            100.0,
            &mut drawn,
            &mut hidden,
        );
        assert!(hidden.contains(&key), "{form:?}");
        assert_eq!(drawn.len(), p.stems().len(), "{form:?}");
        for (stem, d) in p.stems().iter().zip(&drawn) {
            assert!(stem.turn.angle_between(d.turn) < 0.01, "{form:?}");
            let off = stem.root.distance(d.root);
            assert!(off < 0.003, "{form:?}: drawn {off} m from where it grows");
        }
    }
}

/// The same bush rolled over the same way bends alike at 8 and 16 substeps, stem by stem, and
/// the same stems break: its stems are no stiffer than the coarser substep resolves. So every
/// one of the 1.4 m `BUSHES` but those listed in [`UNALIKE`], exactly.
#[test]
fn a_bush_crushed_at_8_and_16_substeps_bends_alike() {
    let bushes = over_bushes(|variety| {
        let (coarse, key, _) = crushed(8, 1.4, variety);
        let (fine, ..) = crushed(16, 1.4, variety);
        let (a, b) = (kept_stems(&coarse.brush, key), kept_stems(&fine.brush, key));
        a.iter()
            .zip(&b)
            .enumerate()
            .filter(|(_, (x, y))| x.1 != y.1 || (x.0 - y.0).abs() >= 0.2)
            .map(|(i, (x, y))| format!("stem {i}: 8 substeps {x:?}, 16 substeps {y:?}"))
            .collect::<Vec<_>>()
    });
    let unalike: Vec<&(u32, Vec<String>)> = bushes.iter().filter(|(_, f)| !f.is_empty()).collect();
    println!("unalike: {unalike:?}");
    let numbers: Vec<u32> = unalike.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        numbers, UNALIKE,
        "bent unalike: {unalike:?} (a listed bush that now bends alike: strike it off UNALIKE)"
    );
}

/// Known defect: the 1.4 m `BUSHES` that bend unalike at 8 and 16 substeps
/// (one stem 0.2 rad or more apart). Found in stack plan F2. Main
/// (b52190e17), the same test: bushes 0 and 1 (stem 6); F2 bushes 6 and 28
/// (stem 1), 2 of 32 on both.
const UNALIKE: [u32; 2] = [6, 28];

/// The replay draws a plant as it was at each moment: bent once and left, then crushed again
/// later, it is drawn bent the first way between the two.
#[test]
fn the_replay_draws_a_plant_as_it_was_then() {
    let bush = plant(Form::Creosote, AT, 1.6, 0.52);
    let key = bush.key(false);
    let mut run = Run::new(8, vec![bush]);
    // First rolled past one side of it only.
    run.roll(key, DVec3::new(1.3, 0.0, 0.0), DVec3::NEG_Z);
    let first = run.brush.kept(key).unwrap().to_vec();
    let between = run.time - 0.5;
    // Rolled again, across.
    run.roll(key, AT.as_dvec3() + DVec3::new(-3.0, 0.0, 0.0), DVec3::X);
    let second = run.brush.kept(key).unwrap().to_vec();
    let moved = first
        .iter()
        .zip(&second)
        .map(|(a, b)| a.turn.angle_between(b.turn))
        .fold(0.0, f64::max);
    assert!(moved > 0.2, "the second roll moved nothing: {moved}");
    for (when, want) in [(between, &first), (run.time, &second)] {
        let mut drawn = Vec::new();
        let mut hidden = HashSet::new();
        // No poses: the plant was out of the solver at both times.
        run.brush
            .draw(&Poses::default(), when, AT, 100.0, &mut drawn, &mut hidden);
        assert_eq!(drawn.len(), want.len());
        for (d, r) in drawn.iter().zip(want) {
            assert!(
                d.turn.as_dquat().angle_between(r.turn) < 1e-3,
                "drawn at {when} as it was at another time"
            );
        }
    }
}

/// The bike ridden into `plants`, coasting from `speed` down a slope of `slope` rad along -Z
/// (0: level; the plants stand on it): its speed after `seconds`, whether the rider is still
/// aboard, the most the bike leaned from the ground's normal, and the biggest change of speed
/// between two updates (m/s): a jerk.
fn coast(plants: &[Plant], slope: f64, speed: f64, seconds: f64) -> (f64, bool, f64, f64) {
    let mut ground = Flat::new(0.0);
    ground.plane.normal = DVec3::new(0.0, slope.cos(), -slope.sin());
    let n = ground.plane.normal;
    let field = Field(
        plants
            .iter()
            .map(|p| {
                let y = -(n.z * f64::from(p.at.z)) / n.y;
                let at = Vec3::new(p.at.x, y as f32, p.at.z);
                (Plant { at, ..*p }, true)
            })
            .collect(),
    );
    let mut sim = sim(8);
    let start = DVec3::new(0.0, 1.0, 0.0);
    let bike = Vehicle::spawn(&mut sim, Kind::Bike, start, 0.0, DT, 1).unwrap();
    let mut bike = bike;
    bike.place(&mut sim, &ground, (0.0, 0.0), 0.0);
    bike.launch(&mut sim, speed);
    let mut brush = Brush::default();
    let controls = Controls::default();
    let mut time = 0.0;
    let mut most_lean = 0.0f64;
    let mut jerk = 0.0f64;
    let mut was: Option<f64> = None;
    for i in 0..(seconds / DT) as usize {
        if i % EVERY == 0 {
            let b = sim.body(bike.focus_body()).unwrap().clone();
            let movers = [(b.position, b.velocity)];
            most_lean = most_lean.max((b.rotation * DVec3::Y).angle_between(n));
            let v = bike.telemetry().speed;
            if let Some(w) = was.filter(|_| i > 30) {
                jerk = jerk.max((v - w).abs());
            }
            was = Some(v);
            brush.update(&mut sim, &field, &movers, time, DT);
        }
        bike.drive(&mut sim, &ground, &controls, DT).unwrap();
        sim.step(DT, Some(&ground)).unwrap();
        time += DT;
    }
    let t = bike.telemetry();
    (t.speed, t.ridden, most_lean, jerk)
}

/// A thicket of creosote across the bike's way, 1 to 2.4 m tall, about one bush to every
/// 2.4 m square: what slows the bike is only the stems it bends and breaks.
fn thicket() -> Vec<Plant> {
    let mut plants = Vec::new();
    let mut h = 0x2545_f491u32;
    let mut next = || {
        h ^= h << 13;
        h ^= h >> 17;
        h ^= h << 5;
        (h >> 8) as f32 / (1u32 << 24) as f32
    };
    for row in 0..16 {
        for col in -3..=3 {
            let x = col as f32 * 2.4 + next() * 1.2 - 0.6;
            let z = -6.0 - row as f32 * 2.4 + next() * 1.2 - 0.6;
            let height = 1.0 + 1.4 * next();
            plants.push(plant(Form::Creosote, Vec3::new(x, 0.0, z), height, next()));
        }
    }
    plants
}

/// Coasting through a creosote thicket slows the bike more than open ground does, and at a
/// sane speed neither throws the rider nor knocks the bike over.
#[test]
fn riding_through_creosote_slows_the_bike_but_keeps_the_rider_on() {
    let thicket = thicket();
    for speed in [10.0, 12.0] {
        let (clear, ..) = coast(&[], 0.0, speed, 3.5);
        let (slowed, ridden, lean, _) = coast(&thicket, 0.0, speed, 3.5);
        assert!(
            slowed < clear - 0.3,
            "from {speed} m/s: {slowed} through the thicket, {clear} on open ground"
        );
        assert!(
            slowed > 0.4 * clear,
            "from {speed} m/s the thicket was a wall: {slowed} against {clear}"
        );
        assert!(ridden, "from {speed} m/s the rider was thrown");
        assert!(lean < 0.8, "from {speed} m/s the bike leaned {lean} rad");
    }
}

/// Down a slope, stems pressed under the wheels (whose contact can face up more than the
/// ground's, so the tyre may stand on them) neither jerk the bike nor throw the rider.
#[test]
fn a_thicket_on_a_slope_does_not_jerk_the_bike() {
    let slope = 0.12;
    let (_, _, _, open) = coast(&[], slope, 8.0, 3.0);
    let (_, ridden, lean, jerk) = coast(&thicket(), slope, 8.0, 3.0);
    assert!(ridden, "the rider was thrown");
    assert!(lean < 0.8, "the bike leaned {lean} rad");
    assert!(
        jerk < open + 0.5,
        "speed jumped {jerk} m/s between updates through the thicket, {open} on open ground"
    );
}
