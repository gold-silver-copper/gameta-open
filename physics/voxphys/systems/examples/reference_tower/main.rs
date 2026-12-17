//! A measurement, not a test: the reference tower of the heat, fire,
//! liquids and load contract (its §11.1), generic test content naming no
//! game. A 60-storey steel frame of 4 m storeys, 40 m square, on 80 m of
//! earth 4 m deep: a composite floor of one voxel layer at each storey;
//! 160 perimeter columns (one every metre) and 24 core columns, their
//! steel thinning in six bands of ten storeys; a 16 m core of gypsum-walled
//! shafts (four lifts, two stairs) open through every slab; a façade of a
//! steel spandrel and glass; contents over half of each floor in a 4 m
//! checkerboard; 20 mm of sprayed insulation on every column voxel and
//! under every floor voxel.
//!
//!   cargo run --release --example reference_tower -- --voxel 0.25 --scenario idle --seconds 30
//!
//! Scenarios (each a gate's): `idle` (nothing hot), `heat`, `load`,
//! `liquids`, `air`, `fire` and `impact`; and `release` (every voxel at
//! mid-height of storey 44 knocked out at t = 0: the upper tower let go as
//! one body, the release timed). It times a few idle steps first
//! (the base), sets the scenario up, then prints a progress line and each
//! system's step times (mean, 99th percentile, most) every 60 simulated
//! seconds and at the end, flushed (a step's time with its knocks,
//! `knock_yields`, and `give_way` after it); a step over 100 ms prints
//! where it went. The tower itself is built in `tower.rs` (shared with the
//! load's T11).

use std::{
    io::Write,
    time::{Duration, Instant},
};

use glam::{IVec3, Quat, Vec3};
use voxphys::{Kind, Surface, Surfaces, Work};
use voxphys_matter::{Flows, MaterialId, Object, Pose};
use voxphys_systems::MatterWork;

mod tower;

use tower::{AIRCRAFT_KG, Rows, aircraft, table};

type Physics = voxphys_systems::Physics<u32>;

const STEP: f32 = 1.0 / 120.0;
/// Idle steps timed before the scenario starts (the base).
const BASE_STEPS: usize = 120;
/// Every how many simulated seconds it reports, unless `--report` says.
const REPORT_S: f32 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Scenario {
    Idle,
    Heat,
    Load,
    Liquids,
    Air,
    Fire,
    Impact,
    Release,
}

struct Args {
    voxel: f32,
    scenario: Scenario,
    seconds: f32,
    report: f32,
    /// The load's cells (voxels a side; 0: the fewest making 0.5 m) and its
    /// work a step (§11.3's fallback: 1 m cells, half the work).
    bear_cells: u8,
    load_work: Option<u32>,
    /// A nearby start (0: as built): scenario impact's aircraft 0.13 m
    /// further along x and 0.5 % faster for each.
    start: u32,
}

/// `value` as the number `usage` asks for.
fn parsed<T: std::str::FromStr>(value: &str, usage: &str) -> Result<T, String>
where
    T::Err: std::fmt::Display,
{
    value.parse().map_err(|e| format!("{usage}: {e}"))
}

fn args() -> Result<Args, String> {
    let mut a = Args {
        voxel: 0.25,
        scenario: Scenario::Idle,
        seconds: 30.0,
        report: REPORT_S,
        bear_cells: 0,
        load_work: None,
        start: 0,
    };
    let list: Vec<String> = std::env::args().skip(1).collect();
    for pair in list.chunks(2) {
        let Some(flag) = pair.first() else {
            continue;
        };
        let value = pair.get(1).map_or("", String::as_str);
        match flag.as_str() {
            "--voxel" => a.voxel = parsed(value, "--voxel <m>")?,
            "--seconds" => a.seconds = parsed(value, "--seconds <s>")?,
            "--bear-cells" => a.bear_cells = parsed(value, "--bear-cells <voxels>")?,
            "--report" => a.report = parsed(value, "--report <s>")?,
            "--load-work" => a.load_work = Some(parsed(value, "--load-work <updates>")?),
            "--start" => a.start = parsed(value, "--start <k>")?,
            "--scenario" => {
                a.scenario = match value {
                    "idle" => Scenario::Idle,
                    "heat" => Scenario::Heat,
                    "load" => Scenario::Load,
                    "liquids" => Scenario::Liquids,
                    "air" => Scenario::Air,
                    "fire" => Scenario::Fire,
                    "impact" => Scenario::Impact,
                    "release" => Scenario::Release,
                    _ => {
                        return Err(
                            "--scenario idle|heat|load|liquids|air|fire|impact|release".to_owned()
                        );
                    }
                }
            }
            _ => {
                return Err(
                    "--voxel <m> --scenario <name> --seconds <s> [--report <s>] [--bear-cells <n>] [--load-work <n>] [--start <k>]"
                        .to_owned(),
                );
            }
        }
    }
    Ok(a)
}

/// Each step's times, for a window of steps.
#[derive(Default)]
struct Times {
    step: Vec<Duration>,
    collide: Vec<Duration>,
    solve: Vec<Duration>,
    /// Each matter system's time, and whether all its work was zero.
    matter: [Vec<Duration>; 6],
    busy: usize,
    /// The heat's voxels gone through, summed.
    heat_items: usize,
}

impl Times {
    fn push(&mut self, step: Duration, (work, matter): (&Work, &MatterWork)) {
        self.step.push(step);
        self.collide.push(work.collide);
        self.solve.push(work.solve);
        for (d, (_, w)) in self.matter.iter_mut().zip(matter.systems()) {
            d.push(w.time);
        }
        self.busy += usize::from(!matter.is_idle());
        self.heat_items += matter.heat.items;
    }

    /// Mean, 99th percentile and most (ms).
    fn stats(d: &[Duration]) -> (f64, f64, f64) {
        if d.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let mut ms: Vec<f64> = d.iter().map(|d| d.as_secs_f64() * 1e3).collect();
        ms.sort_by(f64::total_cmp);
        let mean = ms.iter().sum::<f64>() / ms.len() as f64;
        let at = ((ms.len() - 1) as f64 * 0.99).round() as usize;
        let (Some(&p99), Some(&most)) = (ms.get(at), ms.last()) else {
            return (0.0, 0.0, 0.0);
        };
        (mean, p99, most)
    }

    fn print(&self, label: &str) {
        let row = |name: &str, d: &[Duration]| {
            let (mean, p99, most) = Self::stats(d);
            println!(
                "  {label} {name:<10} mean {mean:8.3} ms  p99 {p99:8.3} ms  max {most:8.3} ms"
            );
        };
        row("step", &self.step);
        row("collide", &self.collide);
        row("solve", &self.solve);
        let names = MatterWork::default().systems().map(|(n, _)| n);
        for (name, d) in names.iter().zip(&self.matter) {
            row(name, d);
        }
        println!(
            "  {label} matter stage busy in {} of {} steps",
            self.busy,
            self.step.len()
        );
        if self.heat_items > 0 {
            let per = self.heat_items as f64 / self.step.len().max(1) as f64;
            println!("  {label} heat: {per:.0} voxels a step");
        }
    }
}

/// A step over 100 ms, broken down: where it went (`Physics::step`,
/// `knock_yields` and `give_way`; in the step, the sync, collide and
/// solve, the pairs and points, each matter system's time and items).
fn slow_step(
    t: f32,
    (took, [step, knock, give]): (Duration, [Duration; 3]),
    (work, matter): (&Work, &MatterWork),
) {
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    let systems: Vec<String> = matter
        .systems()
        .iter()
        .map(|(name, w)| format!("{name} {:.1} ({})", ms(w.time), w.items))
        .collect();
    println!(
        "  slow step at t = {t:.2} s: {:.1} ms (step {:.1}, knock_yields {:.1}, give_way {:.1}); \
         sync {:.1}, collide {:.1} (broad {:.1}, narrow {:.1}), solve {:.1} (build {:.1}, \
         islands {:.1}, largest {:.1}), after {:.1}, pairs {} (met {}, touched {}), points {}, \
         awake {}; {}",
        ms(took),
        ms(step),
        ms(knock),
        ms(give),
        ms(work.times.sync),
        ms(work.collide),
        ms(work.times.broad),
        ms(work.times.narrow),
        ms(work.solve),
        ms(work.times.build),
        ms(work.times.islands),
        ms(work.times.island),
        ms(work.times.after),
        work.pairs,
        work.met,
        work.touched,
        work.points,
        work.awake,
        systems.join(", ")
    );
}

/// The CPU's model: `/proc/cpuinfo`'s, or the machine's (an ARM board's
/// device tree), where there is one.
fn cpu() -> String {
    let named = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|c| {
            c.lines()
                .find(|l| l.starts_with("model name"))
                .map(str::to_owned)
        })
        .and_then(|l| l.split(':').nth(1).map(|m| m.trim().to_owned()));
    let board = || {
        std::fs::read_to_string("/proc/device-tree/model")
            .ok()
            .map(|m| m.trim_end_matches('\0').to_owned())
    };
    named.or_else(board).unwrap_or_else(|| "unknown".to_owned())
}

/// The scenario set up on the tower, at t = 0; what the engine lacks for
/// it, said.
fn set_up(p: &mut Physics, scenario: Scenario, (s, rows, start): (f32, &Rows, u32)) {
    let lacks = |what: &str| println!("scenario {scenario:?}: not built yet: {what}");
    match scenario {
        Scenario::Idle => {}
        Scenario::Release => release(p, s),
        Scenario::Heat => heat_storeys(p, s, rows),
        Scenario::Load => {
            stand(p);
            heat_storeys(p, s, rows);
        }
        Scenario::Liquids => pour_storeys(p, rows),
        Scenario::Air => burners(p),
        Scenario::Fire => {
            stand(p);
            knock_windows(p, s, rows);
            strip_band(p, s);
            pour_storeys(p, rows);
            ignite_spills(p);
            let _ = lacks;
        }
        Scenario::Impact => {
            stand(p);
            let plane = aircraft(s, rows);
            let kg = plane.mass(p.materials()).kg;
            // Level with storey 44, its nose 40 m out from the face at
            // y = −20 m, flying at the tower along +y.
            let k = start as f32;
            let at = Vec3::new(0.13 * k, -100.0, 44.0 * 4.0 + 2.0);
            let turn = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
            let id = p.add_as(1, plane, Pose::new(at, turn), Kind::Dynamic);
            let speed = 200.0 * (1.0 + 0.005 * k);
            p.set_velocity(id, Vec3::new(0.0, speed, 0.0), Vec3::ZERO);
            println!(
                "scenario impact: aircraft {kg:.0} kg (meant {AIRCRAFT_KG} kg) at {speed:.1} m/s, start {start}"
            );
        }
    }
}

/// Every voxel at mid-height of storey 44 knocked out at once, timed: the
/// upper tower let go as one body.
fn release(p: &mut Physics, s: f32) {
    let n = (1.0 / s).round().max(1.0) as i32;
    let Some(still) = p.object(voxphys::Owner::Still) else {
        return;
    };
    let z = (44 * 4 + 2) * n;
    let mut gone = Vec::new();
    for y in -20 * n - 1..=20 * n {
        for x in -20 * n - 1..=20 * n {
            let q = IVec3::new(x, y, z);
            if still.get(q).is_some() {
                gone.push(q);
            }
        }
    }
    let t = Instant::now();
    let made = p.knock(voxphys::Owner::Still, &gone, |id| 1000 + id.0);
    let took = t.elapsed().as_secs_f64() * 1e3;
    let sizes: Vec<usize> = made
        .iter()
        .map(|id| p.object(voxphys::Owner::Body(*id)).map_or(0, Object::len))
        .collect();
    println!(
        "scenario release: {} voxels knocked out, {} bodies made {sizes:?} voxels, in {took:.1} ms",
        gone.len(),
        made.len()
    );
}

/// What the tower carries, solved once (`Physics::stand`), timed and told.
fn stand(p: &mut Physics) -> voxphys_systems::Stand {
    let t = Instant::now();
    let stand = p.stand();
    let worst = stand.worst.map_or_else(
        || String::from("none"),
        |(_, v, u)| format!("{u:.3} at {v}"),
    );
    println!(
        "stand: {} components, {} stacks, solved in {:.1} ms; over 0.85: {}; unconverged: {}; worst {worst}",
        stand.components,
        stand.stacks,
        t.elapsed().as_secs_f64() * 1e3,
        stand.over.len(),
        stand.unconverged.len(),
    );
    stand
}

/// Every column and floor voxel of storeys 42–49 set to 800 °C.
fn heat_storeys(p: &mut Physics, s: f32, rows: &Rows) {
    let n = (1.0 / s).round().max(1.0) as i32;
    let Some(still) = p.object(voxphys::Owner::Still) else {
        return;
    };
    let hot =
        |m: MaterialId| m == rows.floor || rows.perimeter.contains(&m) || rows.core.contains(&m);
    let mut set = Vec::new();
    for z in 42 * 4 * n..50 * 4 * n {
        for y in -20 * n - 1..=20 * n {
            for x in -20 * n - 1..=20 * n {
                let q = IVec3::new(x, y, z);
                if still.get(q).is_some_and(|v| hot(v.material)) {
                    set.push(q);
                }
            }
        }
    }
    let t = Instant::now();
    for q in &set {
        p.set_temperature(voxphys::Owner::Still, *q, Some(800.0));
        p.set_temperature(voxphys::Owner::Still, *q, None);
    }
    println!(
        "scenario heat: {} voxels set to 800 °C in {:.1} s",
        set.len(),
        t.elapsed().as_secs_f64()
    );
}

/// The still matter's hot voxels (over 0.5 K from ambient) and their bare
/// faces.
fn hot_and_bare(p: &Physics) -> (usize, usize) {
    let Some(still) = p.object(voxphys::Owner::Still) else {
        return (0, 0);
    };
    let ambient = p.air().ambient_c;
    let hot: Vec<IVec3> = p
        .hot(voxphys::Owner::Still)
        .into_iter()
        .filter(|(_, t)| (t - ambient).abs() > 0.5)
        .map(|(v, _)| v)
        .collect();
    let faces = [
        IVec3::X,
        IVec3::NEG_X,
        IVec3::Y,
        IVec3::NEG_Y,
        IVec3::Z,
        IVec3::NEG_Z,
    ];
    let bare = hot.iter().map(|v| {
        faces
            .iter()
            .filter(|f| still.get(*v + **f).is_none())
            .count()
    });
    (hot.len(), bare.sum())
}

/// 9.5 m³ of kerosene poured on each of storeys 42–45 within 10 m of the
/// face at y = −20 m (38 m³ in all): on a grid of 1 m over 20 × 9 m, from
/// 1 m above each floor.
fn pour_storeys(p: &mut Physics, rows: &Rows) {
    let mut points = Vec::new();
    for k in 42..=45 {
        for j in 0..9 {
            for i in 0..20 {
                points.push(Vec3::new(
                    -9.5 + i as f32,
                    -19.0 + j as f32,
                    k as f32 * 4.0 + 1.0,
                ));
            }
        }
    }
    let each = 38.0 / points.len() as f64;
    for at in &points {
        p.pour(voxphys::Owner::Still, *at, rows.kerosene, each);
    }
    let l = p.liquid_ledger(rows.kerosene);
    println!(
        "scenario liquids: 38 m³ of kerosene poured at {} points: held {:.3} m³",
        points.len(),
        l.held
    );
}

/// The coats stripped in a 20 m band (x within 10 m of the middle) through
/// storeys 42–45 (the impact's, as a game's edit).
fn strip_band(p: &mut Physics, s: f32) {
    let n = (1.0 / s).round().max(1.0) as i32;
    let Some(still) = p.object_mut(0) else { return };
    let band: Vec<IVec3> = still
        .coats()
        .into_iter()
        .map(|(q, _)| q)
        .filter(|q| (42 * 4 * n..46 * 4 * n).contains(&q.z) && (-10 * n..10 * n).contains(&q.x))
        .collect();
    for q in &band {
        still.strip_coat(*q);
    }
    println!("scenario fire: {} coats stripped", band.len());
}

/// Each storey's spill lit at its centre (the film nearest it), its films
/// within 1 m of it first warmed to 45 °C (over Jet A's flash point: the
/// fireball's heat, as a game's edit).
fn ignite_spills(p: &mut Physics) {
    let mut lit = 0;
    for k in 42..=45 {
        let centre = Vec3::new(0.0, -15.0, k as f32 * 4.0 + 0.1);
        let Some(still) = p.object_mut(0) else { return };
        let s = still.voxel_m();
        let c = still.voxel_at(centre);
        let r = (1.0 / s).ceil() as i32;
        let mut wet = Vec::new();
        for y in -r..=r {
            for x in -r..=r {
                for z in -1..=1 {
                    let q = c + IVec3::new(x, y, z);
                    let mut f = still.layers().films.get(q);
                    if f.lower.1 + f.upper.1 > 0.0 {
                        f.theta = f.theta.max(25.0);
                        still.layers_mut().films.set(q, f);
                        wet.push(q);
                    }
                }
            }
        }
        wet.sort_by_key(|q| (*q - c).length_squared());
        lit += usize::from(
            wet.first()
                .is_some_and(|q| p.ignite(voxphys::Owner::Still, *q)),
        );
    }
    println!("scenario fire: {lit} of 4 spills lit at their centres");
}

/// What burns: voxels burning, the fuel burned and the heat it released,
/// the burn rows stepped down so far.
fn burning(p: &Physics, stepped: usize) {
    let burning = p.object(voxphys::Owner::Still).map_or(0, |o| {
        o.layers()
            .burn
            .bricks()
            .map(|(_, b)| b.iter().filter(|b| b.state == 2).count())
            .sum()
    });
    let books = p.fire_books();
    println!(
        "  burning voxels {burning}; burned {:.1} kg, released {:.3e} J; burn rows stepped {stepped}",
        books.burned_kg, books.released_j
    );
    let mut by = [(0usize, 0.0f64); 4];
    for f in p.flames() {
        let i = match f.kind {
            voxphys_systems::FlameKind::Surface(..) => 0,
            voxphys_systems::FlameKind::Pool(..) => 1,
            voxphys_systems::FlameKind::Spray(_) => 2,
            voxphys_systems::FlameKind::Vent => 3,
        };
        if let Some(e) = by.get_mut(i) {
            e.0 += 1;
            e.1 += f64::from(f.power_w);
        }
    }
    let lit = p
        .films(voxphys::Owner::Still)
        .iter()
        .filter(|f| f.lit)
        .count();
    let [a, b, c, d] = by;
    println!(
        "  flames: surface {} ({:.2} MW), pool {} ({:.2} MW, {lit} film cells lit), spray {} ({:.2} MW), vent {} ({:.2} MW)",
        a.0,
        a.1 / 1e6,
        b.0,
        b.1 / 1e6,
        c.0,
        c.1 / 1e6,
        d.0,
        d.1 / 1e6
    );
}

/// A fixed burner of 5 MW on each of storeys 42–45 (a pool 2.5 m across,
/// radiating 0.35 of it), 5 m in from the face at y = −20 m, 1 m over
/// the floor (above the contents).
fn burners(p: &mut Physics) {
    for k in 42..=45 {
        let at = Vec3::new(0.0, -15.0, k as f32 * 4.0 + 1.0);
        p.add_burner(voxphys_systems::Burner {
            at,
            power_w: 5e6,
            diameter_m: 2.5,
            radiant: 0.35,
        });
    }
    println!("scenario air: a 5 MW burner on each of storeys 42-45");
}

/// The hot layer's state: its cells, the hottest of those at least 1 cm
/// deep, their mean by volume, and the vents' flow.
fn layer(p: &Physics) {
    let smoke = p.smoke();
    let deep = || smoke.iter().filter(|c| c.hi.z - c.lo.z >= 0.01);
    let top = deep().max_by(|a, b| a.temperature_c.total_cmp(&b.temperature_c));
    let hottest = top.map_or(f32::MIN, |c| c.temperature_c);
    let volume = |c: &voxphys_systems::Smoke| (c.hi - c.lo).element_product();
    let all: f32 = smoke.iter().map(volume).sum();
    let mean = smoke
        .iter()
        .map(|c| c.temperature_c * volume(c))
        .sum::<f32>()
        / all.max(1e-9);
    let plumes = p.plumes();
    let mut by: Vec<(f32, f32)> = smoke.iter().map(|c| (c.temperature_c, volume(c))).collect();
    by.sort_by(|a, b| a.0.total_cmp(&b.0));
    let at = |share: f32| {
        let mut sum = 0.0;
        by.iter()
            .find(|(_, v)| {
                sum += v;
                sum >= share * all
            })
            .map_or(0.0, |x| x.0)
    };
    let over = |t: f32| by.iter().filter(|(c, _)| *c > t).map(|x| x.1).sum::<f32>();
    println!(
        "  layer by volume: p50 {:.0}, p90 {:.0}, p99 {:.0} °C; over 1000 °C {:.0} m³, over 1300 °C {:.0} m³",
        at(0.5),
        at(0.9),
        at(0.99),
        over(1000.0),
        over(1300.0)
    );
    println!(
        "  layer cells {}, hottest {:.0} °C (at {:.1?}), mean {mean:.0} °C over {all:.0} m³; vents {}, {:.2} kg/s out",
        smoke.len(),
        hottest,
        top.map(|c| (c.lo + c.hi) * 0.5),
        plumes.len(),
        plumes.iter().map(|x| x.kg_s).sum::<f32>()
    );
}

/// The liquids' state: film cells, drops, and the kerosene's books.
fn wet(p: &Physics, rows: &Rows) {
    let l = p.liquid_ledger(rows.kerosene);
    println!(
        "  film cells {}, drops {}; kerosene: held {:.3}, flying {:.3}, soaked {:.3}, off world {:.3}, poured {:.3} m³ (imbalance {:.1e})",
        p.films(voxphys::Owner::Still).len(),
        p.drops().len(),
        l.held,
        l.flying,
        l.soaked,
        l.off_world,
        l.poured,
        l.imbalance()
    );
}

/// The windows of the face at y = −20 m on storeys 42–45 knocked out.
fn knock_windows(p: &mut Physics, s: f32, rows: &Rows) {
    let n = (1.0 / s).round().max(1.0) as i32;
    let Some(still) = p.object(voxphys::Owner::Still) else {
        return;
    };
    let y = -20 * n;
    let mut gone = Vec::new();
    for k in 42..=45 {
        for z in k * 4 * n..(k + 1) * 4 * n {
            for x in -20 * n..20 * n {
                let q = IVec3::new(x, y, z);
                if still.get(q).is_some_and(|v| v.material == rows.glass) {
                    gone.push((q, None));
                }
            }
        }
    }
    println!("scenario fire: {} window voxels knocked out", gone.len());
    p.edit(voxphys::Owner::Still, &gone);
}

fn main() -> Result<(), String> {
    let a = args()?;
    let built = Instant::now();
    let (table, rows) = table(a.voxel).ok_or("row")?;
    let used = table.len();
    let object = tower::tower(a.voxel, &rows);
    let (voxels, bricks, coats) = (object.len(), object.bricks_len(), object.coats().len());
    let surface = Surface {
        friction: 0.6,
        restitution: 0.1,
        rolling: 0.0,
    };
    let surfaces = Surfaces {
        rows: vec![surface; used],
        ..Surfaces::default()
    };
    let mut p = Physics::new(table, surfaces, (0, object));
    let rates = p.system_rates();
    let load_work = a.load_work.unwrap_or(rates.load_work);
    p.set_system_rates(voxphys_systems::Rates {
        bear_cells: a.bear_cells,
        load_work,
        ..rates
    });
    let threads = rayon::current_num_threads();
    println!(
        "reference tower: voxel {} m, {voxels} voxels in {bricks} bricks, {coats} coats, \
         {used} rows (limit 64), built in {:.1} s; cpu {}, {threads} threads",
        a.voxel,
        built.elapsed().as_secs_f64(),
        cpu()
    );
    assert!(used <= 64, "the reference scene uses at most 64 rows");
    let mut base = Times::default();
    for _ in 0..BASE_STEPS {
        let t = Instant::now();
        p.step(STEP);
        base.push(t.elapsed(), (&p.work(), &p.matter_work()));
    }
    println!("base: {BASE_STEPS} idle steps");
    base.print("base");
    set_up(&mut p, a.scenario, (a.voxel, &rows, a.start));
    run(&mut p, &a, &rows);
    Ok(())
}

/// The first give of the structure this step, not of a burn row or a
/// coat, said: when (`t` s) and how.
fn first_give(p: &Physics, t: f32) -> Option<(f32, voxphys_systems::How)> {
    let g = p.gave().iter().find(|g| {
        !matches!(
            g.how,
            voxphys_systems::How::Charred
                | voxphys_systems::How::BurntOut
                | voxphys_systems::How::Stripped
        )
    })?;
    let row = p
        .object(g.owner)
        .and_then(|o| o.get(g.voxel))
        .and_then(|v| p.materials().get(v.material))
        .map_or("none", |m| m.name.as_str());
    println!(
        "  t = {t:.1} s: the structure first gave: {:?} at {} ({row}), u {:.2}, {:.0} °C",
        g.how, g.voxel, g.utilisation, g.temperature_c
    );
    Some((t, g.how))
}

/// The heat lit drops release (W).
fn spray_power(p: &Physics) -> f64 {
    p.flames()
        .iter()
        .filter(|f| matches!(f.kind, voxphys_systems::FlameKind::Spray(_)))
        .map(|f| f64::from(f.power_w))
        .sum()
}

/// The scenario's seconds, reported every `--report` simulated seconds
/// and over the whole run.
fn run(p: &mut Physics, a: &Args, rows: &Rows) {
    if a.scenario == Scenario::Heat {
        let (hot, bare) = hot_and_bare(p);
        println!("  at t = 0: hot voxels {hot}, their bare faces {bare}");
    }
    let steps = (a.seconds / STEP).round() as usize;
    let every = ((a.report / STEP).round() as usize).max(1);
    let (mut window, mut all) = (Times::default(), Times::default());
    let started = Instant::now();
    let (mut gave, mut stepped) = (0, 0);
    let mut how: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    // (The first give of the structure, not of a burn row or a coat; the
    // fuel burned by lit drops, from their flames' heat release.)
    let mut first: Option<(f32, voxphys_systems::How)> = None;
    let mut in_flight_j = 0.0f64;
    let mut over_100 = 0usize;
    for i in 1..=steps {
        let t = Instant::now();
        p.step(STEP);
        let stepped_at = t.elapsed();
        p.knock_yields(|_| true, |id| 1000 + id.0);
        let knocked_at = t.elapsed();
        gave += p.gave().len();
        for g in p.gave() {
            *how.entry(format!("{:?}", g.how)).or_insert(0usize) += 1;
        }
        stepped += p
            .gave()
            .iter()
            .filter(|g| {
                matches!(
                    g.how,
                    voxphys_systems::How::Charred | voxphys_systems::How::BurntOut
                )
            })
            .count();
        if first.is_none() {
            first = first_give(p, i as f32 * STEP);
        }
        in_flight_j += spray_power(p) * f64::from(STEP);
        let gave_at = t.elapsed();
        p.give_way(|_| true, |id| 1000 + id.0);
        let (took, work, matter) = (t.elapsed(), p.work(), p.matter_work());
        if took.as_secs_f64() > 0.1 {
            over_100 += 1;
            let outside = [stepped_at, knocked_at - stepped_at, took - gave_at];
            slow_step(i as f32 * STEP, (took, outside), (&work, &matter));
        }
        window.push(took, (&work, &matter));
        all.push(took, (&work, &matter));
        if i % every == 0 || i == steps {
            let sim = i as f32 * STEP;
            println!(
                "t = {sim:6.1} s ({i} steps, {:.1} s wall): bodies {}, gave {gave}, sagging {}",
                started.elapsed().as_secs_f64(),
                p.bodies().count(),
                p.sags().len()
            );
            window.print("window");
            let first = first.map_or_else(
                || String::from("none yet"),
                |(t, h)| format!("{h:?} at {t:.1} s"),
            );
            println!("  the structure first gave: {first}; steps over 100 ms so far {over_100}");
            let still = p
                .object(voxphys::Owner::Still)
                .map_or(0.0, |o| o.mass(p.materials()).kg);
            println!(
                "  gave by how (told each step until applied): {how:?}; still matter {:.0} t",
                still / 1e3
            );
            if a.scenario == Scenario::Heat {
                let (hot, bare) = hot_and_bare(p);
                let books = p.ledger();
                println!(
                    "  hot voxels {hot}, their bare faces {bare}; ledger: stored {:.3e} J, air {:.3e} J, settled {:.3e} J, added {:.3e} J",
                    books.stored, books.air, books.settled, books.added
                );
            }
            if matches!(
                a.scenario,
                Scenario::Liquids | Scenario::Fire | Scenario::Impact
            ) {
                wet(p, rows);
            }
            if matches!(
                a.scenario,
                Scenario::Air | Scenario::Fire | Scenario::Impact
            ) {
                layer(p);
            }
            if matches!(a.scenario, Scenario::Fire | Scenario::Impact) {
                burning(p, stepped);
                let heat = Flows::KEROSENE
                    .pool
                    .map_or(43.0, |f| f64::from(f.heat_mj_kg))
                    * 1e6;
                let kg = in_flight_j / heat;
                let poured = 38.0
                    * f64::from(
                        p.materials()
                            .get(rows.kerosene)
                            .map_or(800.0, |m| m.density_kg_m3),
                    );
                println!(
                    "  burned in flight (lit drops): {kg:.1} kg, {:.2} % of the 38 m³",
                    100.0 * kg / poured
                );
            }
            window = Times::default();
            std::io::stdout().flush().ok();
        }
    }
    println!("{:?}, {} s: the whole run", a.scenario, a.seconds);
    all.print("all");
    std::io::stdout().flush().ok();
}
