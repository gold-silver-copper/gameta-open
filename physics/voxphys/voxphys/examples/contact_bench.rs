//! A measurement, not a test: how the contacts hold bodies apart and let
//! them go, at the corners, edges and ledges where a voxel contact model
//! is weakest, and what a step of a rubble heap costs. One JSON line per
//! measurement, so that two commits of the engine can be compared row by
//! row (`scripts/contact-bench.py` runs it with the suites' own probes and
//! compares). It uses only the engine's public API, so the same file builds
//! against any commit that has it.
//!
//! - Band 1, edge and corner rest: a steel bar 1 × 1 × 4 voxels leaning on
//!   a wall of the rigid ground, its foot on the ground on one edge (tilted
//!   toward the wall) or on one corner (tilted toward the seam of two
//!   walls), at 25, 35 and 45 degrees from upright (each leaning: its middle
//!   past the edge or corner it stands on, by a tenth of a voxel at least),
//!   voxels 0.25, 0.5 and 1 m. The value: the deepest any corner of the bar
//!   is in the still matter (floor or wall) over the last of 3 s (m), against
//!   max(2 cm, 0.05 voxel); and the bar must still lean as it was set
//!   (turned under 5 degrees from its start any way: a corner lean rolled
//!   onto an edge fails). How deep it went at all, its tilt at the end and
//!   its turn are rows of `1-info`.
//! - Band 2: the suite's heavy body crushing its steel foot
//!   (`tests/physics.rs`), every start of it: how deep its weight's lowest
//!   corner went, against 2 cm. (Band 2's rubble heap is the runner's: it
//!   runs `tests/crash.rs`'s own test.)
//! - Band 3, round bodies: a rubber ball (0.15 m round of 1/32 m voxels, and
//!   1 m round of 0.25 m voxels) on ground of its voxels, from 3 starts
//!   turned: rolled at 2 m/s on the flat for 3 s (how far, and the fastest
//!   it went up or down from 0.5 s on: a hop past 0.1 m/s fails), let go at
//!   0.3 m/s down a staircase of single voxels at 10 degrees (how far in
//!   3 s), and dropped 0.5 m at a restitution of 0.5 (the highest its
//!   bottom bounces back). Distances and bounces are judged against a
//!   baseline commit (within 10 %), not here.
//! - Band 4, ledges: a steel cube 1 m on a side (voxels 0.25, 0.5 and 1 m)
//!   on a ledge, its middle 10 cm and 1 cm inside the edge (stays: tilted
//!   under 5 degrees and sunk under 2 cm after 2 s) and 1 cm past it (tips:
//!   past 30 degrees within 2 s); over a slot 2 voxels wide, a slab 4 × 4 × 2
//!   voxels across it (stays: sunk under 5 cm), and a bar 1 × 4 × 1 voxels
//!   along it, in its middle and 0.05 voxel from one rim (falls through:
//!   its middle 2 voxels under the top within 2 s). Three starts each, a
//!   millimetre or few apart.
//! - Band 5, cost: 200 concrete blocks of 1 to 2 voxels a side (0.25 m),
//!   spawned apart (each within its own sphere) over a pit 4 m across,
//!   6 s: the mean wall time of a step (ms), over all of it and over the
//!   last 3 s, and how many are in the pit at the end. Judged against a
//!   baseline commit measured on the same quiet machine.
//!
//!   cargo run --example contact_bench            # bands 1 to 4
//!   cargo run --example contact_bench -- 1 5     # the bands given
//!
//! (The dev profile runs voxphys optimised, with its checks on, as its
//! tests run: both sides of a comparison are timed so.)

use std::f32::consts::PI;
use std::process::ExitCode;
use std::time::Instant;

use glam::{IVec2, IVec3, Quat, Vec3};
use voxphys::{Body, BodyId, Kind, Owner, Surface, Surfaces};
use voxphys::matter::{Material, MaterialId, Materials, Object, Pose, Voxel};

type Physics = voxphys::Physics<Owner>;
type Res<T> = Result<T, String>;

const STEP: f32 = 1.0 / 120.0;
const SIZES: [f32; 3] = [0.25, 0.5, 1.0];
/// The rigid ground's row, and the bodies' rows after it.
const GROUND: MaterialId = MaterialId(0);
/// The bands this bench measures itself.
const BANDS: [&str; 5] = ["1", "2", "3", "4", "5"];

/// One measurement as a JSON line. `limit` says what passes, `pass` is
/// none where the band is judged against a baseline commit.
struct Row<'a> {
    band: &'a str,
    scenario: String,
    voxel_m: f32,
    orientation: String,
    value: f32,
    unit: &'a str,
    limit: String,
    pass: Option<bool>,
}

impl Row<'_> {
    fn print(&self) {
        let pass = self
            .pass
            .map_or_else(|| "null".to_owned(), |p| p.to_string());
        let value = if self.value.is_finite() {
            format!("{:.5}", self.value)
        } else {
            "null".to_owned()
        };
        println!(
            "{{\"band\":\"{}\",\"scenario\":\"{}\",\"voxel_m\":{},\"orientation\":\"{}\",\"value\":{},\"unit\":\"{}\",\"limit\":\"{}\",\"pass\":{}}}",
            self.band,
            self.scenario,
            self.voxel_m,
            self.orientation,
            value,
            self.unit,
            self.limit,
            pass
        );
    }
}

fn need<T>(v: Option<T>, what: &str) -> Res<T> {
    v.ok_or_else(|| format!("no {what}"))
}

fn body(p: &Physics, id: BodyId) -> Res<&Body> {
    need(p.body(id), "body")
}

/// The materials: the rigid ground, then `body`.
fn materials(body: Material) -> Res<(Materials, MaterialId)> {
    let mut m = Materials::default();
    need(m.add(Material::solid("ground", 2400.0)), "ground material")?;
    let id = need(m.add(body), "body material")?;
    Ok((m, id))
}

fn steel() -> Material {
    Material {
        modulus_mpa: 210_000.0,
        poisson: 0.3,
        ..Material::solid("steel", 7850.0)
    }
}

fn surfaces(friction: f32, restitution: f32) -> Surfaces {
    let s = Surface {
        friction,
        restitution,
        rolling: 0.0,
    };
    Surfaces {
        rows: vec![s; 2],
        ..Surfaces::default()
    }
}

/// Ground of `s` m voxels over the columns from `lo` to (not) `hi`, 8
/// voxels deep under its top at nought; `top` gives a column's top (in
/// voxels: 0 the ground's, more a wall or a step) or none (a hole through).
fn ground(
    s: f32,
    (lo, hi): (IVec2, IVec2),
    top: impl Fn(i32, i32) -> Option<i32> + Sync,
) -> Object {
    Object::from_columns(s, (lo, hi), |x, y, out| {
        if let Some(t) = top(x, y) {
            out.push((-8, t, Voxel::new(GROUND, 0)));
        }
    })
}

/// A box of `n` voxels of `s` m of `m`, its frame at its low corner.
fn block(s: f32, n: IVec3, m: MaterialId) -> Object {
    let mut o = Object::new(s);
    for z in 0..n.z {
        for y in 0..n.y {
            for x in 0..n.x {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(m, 0)));
            }
        }
    }
    o
}

/// The 8 corners of a box `size` (m) from its frame's nought.
fn corners(size: Vec3) -> [Vec3; 8] {
    std::array::from_fn(|i| {
        size * Vec3::new((i & 1) as f32, ((i >> 1) & 1) as f32, ((i >> 2) & 1) as f32)
    })
}

/// How far (degrees) a body has turned from `from`.
fn turned(p: &Physics, id: BodyId, from: Quat) -> Res<f32> {
    Ok(body(p, id)?.pose().rot.angle_between(from).to_degrees())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bands: Vec<&str> = if args.is_empty() {
        vec!["1", "2", "3", "4"]
    } else {
        args.iter().map(String::as_str).collect()
    };
    if let Some(bad) = bands.iter().find(|b| !BANDS.contains(b)) {
        eprintln!("contact_bench: no band {bad}: the bands are 1, 2, 3, 4 and 5");
        return ExitCode::from(2);
    }
    for b in bands {
        let done = match b {
            "1" => edges_and_corners(),
            "2" => heavy_bodies(),
            "3" => round_bodies(),
            "4" => ledges(),
            _ => rubble(),
        };
        if let Err(e) = done {
            eprintln!("contact_bench: band {b}: {e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// Band 1: the bar leaning on its edge and on its corner.
fn edges_and_corners() -> Res<()> {
    for s in SIZES {
        for corner in [false, true] {
            for tilt in TILTS {
                lean(s, corner, tilt)?;
            }
        }
    }
    Ok(())
}

/// The bar's tilts from upright (degrees): each past the edge's balance
/// (14 degrees) and the corner's (19.5) by a tenth of a voxel at least.
const TILTS: [f32; 3] = [25.0, 35.0, 45.0];
/// The walls' face, in voxels from nought (x, and y for the corner's seam),
/// and their height.
const WALL: i32 = 4;
const WALL_TOP: i32 = 8;

/// The bar 1 × 1 × 4 voxels of `s` m set leaning: its frame's pose, 1 mm
/// clear of the floor and the wall(s), and how far (m) its middle stands
/// past the edge or corner it leans on, toward the wall (more than nought:
/// it leans on the wall, not back onto its face).
fn lean_pose(s: f32, corner: bool, tilt: f32) -> (Pose, f32) {
    let size = Vec3::new(s, s, 4.0 * s);
    let toward = if corner {
        Vec3::new(1.0, 1.0, 0.0).normalize()
    } else {
        Vec3::X
    };
    let rot = Quat::from_axis_angle(Vec3::Z.cross(toward), tilt.to_radians());
    let turned_corners = corners(size).map(|c| rot * c);
    let lowest = turned_corners
        .iter()
        .copied()
        .fold(
            Vec3::splat(f32::INFINITY),
            |a, c| if c.z < a.z { c } else { a },
        );
    let most_x = turned_corners
        .iter()
        .map(|c| c.x)
        .fold(f32::NEG_INFINITY, f32::max);
    let most_y = turned_corners
        .iter()
        .map(|c| c.y)
        .fold(f32::NEG_INFINITY, f32::max);
    let face = WALL as f32 * s;
    let gap = 0.001;
    let at = Vec3::new(
        face - most_x - gap,
        if corner {
            face - most_y - gap
        } else {
            -0.5 * s
        },
        -lowest.z + gap,
    );
    let past = (rot * (0.5 * size) - lowest).dot(toward);
    (Pose::new(at, rot), past)
}

/// How deep (m) `c` is in the still matter of `lean`'s world: the floor
/// (under nought) or a wall (past its face, under its top), whichever it
/// is deepest in (nought outside both). In the seam of two walls it is
/// out only past both faces at once, or over their top.
fn depth_in_still(c: Vec3, s: f32, corner: bool) -> f32 {
    let (face, top) = (WALL as f32 * s, WALL_TOP as f32 * s);
    let (dx, dy) = (
        c.x - face,
        if corner {
            c.y - face
        } else {
            f32::NEG_INFINITY
        },
    );
    let wall = if dx > 0.0 && dy > 0.0 {
        dx.hypot(dy)
    } else {
        dx.max(dy)
    };
    (-c.z).max(wall.min(top - c.z)).max(0.0)
}

/// Whether a bar set at `start` still leans as it was set at `end`: turned
/// under 5 degrees from it every way (standing up, lying down, rolling
/// about its own length onto an edge, or turning about the vertical).
fn still_leans(start: Quat, end: Quat) -> bool {
    end.angle_between(start).to_degrees() <= 5.0
}

fn lean(s: f32, corner: bool, tilt: f32) -> Res<()> {
    let (m, steel) = materials(steel())?;
    let still = ground(s, (IVec2::splat(-16), IVec2::splat(16)), |x, y| {
        Some(if x >= WALL || (corner && y >= WALL) {
            WALL_TOP
        } else {
            0
        })
    });
    let mut p = Physics::new(m, surfaces(0.6, 0.0), (Owner::Still, still));
    let (pose, past) = lean_pose(s, corner, tilt);
    if past < 0.1 * s {
        return Err(format!(
            "a bar at {tilt} deg does not lean: its middle {past} m past"
        ));
    }
    let size = Vec3::new(s, s, 4.0 * s);
    let id = p.add(block(s, IVec3::new(1, 1, 4), steel), pose, Kind::Dynamic);
    let (mut settled, mut deepest) = (0.0f32, 0.0f32);
    let steps = (3.0 / STEP) as usize;
    for i in 0..steps {
        p.step(STEP);
        let now = body(&p, id)?.pose();
        for c in corners(size).map(|c| now.to_world(c)) {
            let d = depth_in_still(c, s, corner);
            deepest = deepest.max(d);
            if i >= steps - (1.0 / STEP) as usize {
                settled = settled.max(d);
            }
        }
    }
    let end = body(&p, id)?.pose().rot;
    let upright = (end * Vec3::Z).angle_between(Vec3::Z).to_degrees();
    let turn = end.angle_between(pose.rot).to_degrees();
    let leans = still_leans(pose.rot, end);
    let limit = (0.02f32).max(0.05 * s);
    let scenario = if corner { "corner" } else { "edge" };
    let orientation = format!("tilt{tilt:.0}");
    Row {
        band: "1",
        scenario: format!("{scenario}-rest"),
        voxel_m: s,
        orientation: orientation.clone(),
        value: settled,
        unit: "m",
        limit: format!("<= {limit:.3}, still leaning as set (turned-end <= 5 deg)"),
        pass: Some(settled <= limit && leans),
    }
    .print();
    for (what, v, unit) in [
        ("peak", deepest, "m"),
        ("upright-end", upright, "deg"),
        ("turned-end", turn, "deg"),
    ] {
        Row {
            band: "1-info",
            scenario: format!("{scenario}-{what}"),
            voxel_m: s,
            orientation: orientation.clone(),
            value: v,
            unit,
            limit: "info".into(),
            pass: None,
        }
        .print();
    }
    Ok(())
}

fn rubber() -> Material {
    Material {
        modulus_mpa: 3.0,
        poisson: 0.49,
        hysteresis: 0.1,
        ..Material::solid("rubber", 1100.0)
    }
}

/// A ball `r` (m) round of `s` m voxels of `m`, its frame at its middle.
fn ball(s: f32, r: f32, m: MaterialId) -> Object {
    let mut o = Object::new(s);
    let n = (r / s).ceil() as i32 + 1;
    for x in -n..n {
        for y in -n..n {
            for z in -n..n {
                let v = IVec3::new(x, y, z);
                if o.centre_of(v).length() <= r {
                    o.set(v, Some(Voxel::new(m, 0)));
                }
            }
        }
    }
    o
}

/// Band 2: `tests/physics.rs`'s heavy body on its foot (its
/// `heavy_body_on_its_foot`, copied so every start is measured: the test
/// stops at the first that fails): a 1.4 kt weight on a steel voxel 0.5 m,
/// the steel crushed through its depth (0 J) or knocked out at 8 kJ, from 4
/// starts 1 cm apart, 2 s. The value: how deep the weight's lowest corner
/// ever went under the ground's top (m), against the test's 2 cm.
fn heavy_bodies() -> Res<()> {
    for knock_j in [0.0f32, 8000.0] {
        for k in 0..4 {
            let corner = heavy_body_on_its_foot(knock_j, k)?;
            Row {
                band: "2",
                scenario: format!("heavy-body-{knock_j:.0}J"),
                voxel_m: 0.5,
                orientation: format!("start{k}"),
                value: -corner,
                unit: "m",
                limit: "<= 0.020".into(),
                pass: Some(corner > -0.02),
            }
            .print();
        }
    }
    Ok(())
}

/// The lowest any corner of the weight went (m, from the ground's top).
fn heavy_body_on_its_foot(knock_j: f32, k: i32) -> Res<f32> {
    let s = 0.5;
    let mut m = Materials::default();
    let thin = need(
        m.add(Material {
            crush_mpa: 275.0,
            knock_j,
            modulus_mpa: 210_000.0,
            fill: 0.2,
            ..Material::solid("steel", 7850.0)
        }),
        "steel material",
    )?;
    let heavy = need(m.add(Material::solid("weight", 1.15e7)), "weight material")?;
    let ground = need(m.add(Material::solid("ground", 2000.0)), "ground material")?;
    let mut o = Object::new(s);
    for z in 0..8 {
        for y in -8..8 {
            for x in -8..8 {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(ground, 0)));
            }
        }
    }
    let top = 8.0 * s;
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    let surfaces = Surfaces {
        rows: vec![surface; 3],
        ..Surfaces::default()
    };
    let mut p = Physics::new(m, surfaces, (Owner::Still, o));
    let mut b = Object::new(s);
    b.set(IVec3::ZERO, Some(Voxel::new(thin, 0)));
    b.set(IVec3::Z, Some(Voxel::new(heavy, 0)));
    let at = Vec3::new(0.01 * k as f32, 0.0, top + s);
    let id = p.add(b, Pose::new(at, Quat::IDENTITY), Kind::Dynamic);
    let mut corner = f32::INFINITY;
    for _ in 0..(2.0 / STEP) as usize {
        p.step(STEP);
        p.knock_yields(|_| true, Owner::Body);
        let (Some(b), Some(o)) = (p.body(id), p.object(Owner::Body(id))) else {
            continue;
        };
        for (q, v) in o.voxels() {
            if v.material != heavy {
                continue;
            }
            let c = o.centre_of(q);
            for d in corners(Vec3::splat(s)) {
                corner = corner.min(b.pose().to_world(c + d - Vec3::splat(0.5 * s)).z - top);
            }
        }
    }
    if corner.is_finite() {
        Ok(corner)
    } else {
        Err("the weight was never seen".into())
    }
}

/// Band 3: the rubber ball rolling on the flat, down a slope, bouncing.
fn round_bodies() -> Res<()> {
    for (s, r) in [(1.0 / 32.0, 0.15), (0.25, 1.0)] {
        for k in 0..3 {
            roll(s, r, k, false)?;
            roll(s, r, k, true)?;
            bounce(s, r, k)?;
        }
    }
    Ok(())
}

/// The ball's turn in start `k`.
fn start_turn(k: i32) -> Quat {
    Quat::from_rotation_z(0.37 * k as f32) * Quat::from_rotation_x(0.21 * k as f32)
}

fn roll(s: f32, r: f32, k: i32, slope: bool) -> Res<()> {
    let (m, rubber) = materials(rubber())?;
    let slope_tan = (10.0f32).to_radians().tan();
    // 16 m along x from -2 m, the slope's 12 m from nought falling at 10
    // degrees in steps of a voxel; 3 balls wide.
    let (x0, x1, half_y) = (
        (-2.0 / s) as i32,
        (14.0 / s) as i32,
        (3.0 * r / s).ceil() as i32 + 2,
    );
    let fall = (12.0 / s) as i32;
    let step_top = move |x: i32| ((fall - x.clamp(0, fall)) as f32 * slope_tan).round() as i32;
    let still = ground(
        s,
        (IVec2::new(x0, -half_y), IVec2::new(x1, half_y)),
        |x, _| Some(if slope { step_top(x) } else { 0 }),
    );
    let mut p = Physics::new(m, surfaces(0.6, 0.0), (Owner::Still, still));
    let top = if slope { step_top(0) as f32 * s } else { 0.0 };
    let at = Vec3::new(0.3 + 0.013 * k as f32, 0.02 * k as f32, top + r + 0.01);
    let id = p.add(
        ball(s, r, rubber),
        Pose::new(at, start_turn(k)),
        Kind::Dynamic,
    );
    let v0 = if slope { 0.3 } else { 2.0 };
    p.set_velocity(id, Vec3::X * v0, Vec3::Y * (v0 / r));
    let x_start = body(&p, id)?.middle().x;
    let mut hop = 0.0f32;
    for i in 0..(3.0 / STEP) as usize {
        p.step(STEP);
        if !slope && i as f32 * STEP >= 0.5 {
            hop = hop.max(body(&p, id)?.linear().z.abs());
        }
    }
    let rolled = body(&p, id)?.middle().x - x_start;
    let (scenario, voxel, orientation) = (
        if slope { "roll-slope10" } else { "roll-flat" },
        s,
        format!("start{k}-r{r}"),
    );
    Row {
        band: "3",
        scenario: scenario.into(),
        voxel_m: voxel,
        orientation: orientation.clone(),
        value: rolled,
        unit: "m",
        limit: "within 10% of baseline".into(),
        pass: None,
    }
    .print();
    if !slope {
        Row {
            band: "3",
            scenario: "hop-flat".into(),
            voxel_m: voxel,
            orientation,
            value: hop,
            unit: "m/s",
            limit: "<= 0.100".into(),
            pass: Some(hop <= 0.1),
        }
        .print();
    }
    Ok(())
}

fn bounce(s: f32, r: f32, k: i32) -> Res<()> {
    let (m, rubber) = materials(rubber())?;
    let half = (3.0 * r / s).ceil() as i32 + 2;
    let still = ground(s, (IVec2::splat(-half), IVec2::splat(half)), |_, _| Some(0));
    let mut p = Physics::new(m, surfaces(0.6, 0.5), (Owner::Still, still));
    let id = p.add(
        ball(s, r, rubber),
        Pose::new(Vec3::new(0.0, 0.0, r + 0.5), start_turn(k)),
        Kind::Dynamic,
    );
    let (mut rising, mut peak) = (false, 0.0f32);
    for _ in 0..(2.0 / STEP) as usize {
        p.step(STEP);
        let b = body(&p, id)?;
        rising |= b.linear().z > 0.0;
        if rising {
            peak = peak.max(b.middle().z - r);
        }
    }
    Row {
        band: "3",
        scenario: "bounce".into(),
        voxel_m: s,
        orientation: format!("start{k}-r{r}"),
        value: peak,
        unit: "m",
        limit: "within 10% of baseline".into(),
        pass: None,
    }
    .print();
    Ok(())
}

/// Band 4: the cube at a ledge, the slab and the bar over a slot.
fn ledges() -> Res<()> {
    for s in SIZES {
        for k in 0..3 {
            for past in [-0.1f32, -0.01, 0.01] {
                ledge(s, k, past)?;
            }
            for over in [Over::Slab, Over::Middle, Over::NearRim] {
                slot(s, k, over)?;
            }
        }
    }
    Ok(())
}

/// Start `k`'s nudge (m): a millimetre across the edge either way (the
/// offset under test stays within a millimetre), and a few along it.
fn nudge(k: i32) -> Vec3 {
    let across = [0.0, 0.001, -0.001];
    Vec3::new(
        across.get(k as usize).copied().unwrap_or(0.0),
        0.003 * k as f32,
        0.0,
    )
}

fn ledge(s: f32, k: i32, past: f32) -> Res<()> {
    let (m, steel) = materials(steel())?;
    let n = (1.0 / s).round() as i32;
    // The ledge: ground for x under nought.
    let still = ground(s, (IVec2::new(-16, -8), IVec2::new(16, 8)), |x, _| {
        (x < 0).then_some(0)
    });
    let mut p = Physics::new(m, surfaces(0.6, 0.0), (Owner::Still, still));
    let side = n as f32 * s;
    let at = Vec3::new(past - 0.5 * side, -0.5 * side, 0.001) + nudge(k);
    let id = p.add(
        block(s, IVec3::splat(n), steel),
        Pose::new(at, Quat::IDENTITY),
        Kind::Dynamic,
    );
    let z0 = body(&p, id)?.middle().z;
    let (mut most, mut sunk) = (0.0f32, 0.0f32);
    for _ in 0..(2.0 / STEP) as usize {
        p.step(STEP);
        most = most.max(turned(&p, id, Quat::IDENTITY)?);
        sunk = sunk.max(z0 - body(&p, id)?.middle().z);
    }
    let tips = past > 0.0;
    let orientation = format!("start{k}-com{:+.0}cm", past * 100.0);
    let (value, limit, pass) = if tips {
        (most, ">= 30 deg within 2 s".to_owned(), most >= 30.0)
    } else {
        let now = turned(&p, id, Quat::IDENTITY)?;
        (
            now,
            "< 5 deg at 2 s, sunk < 0.020".to_owned(),
            now < 5.0 && sunk < 0.02,
        )
    };
    let scenario = if tips {
        "ledge-past1cm-tips"
    } else {
        "ledge-inside-stays"
    };
    Row {
        band: "4",
        scenario: scenario.into(),
        voxel_m: s,
        orientation: orientation.clone(),
        value,
        unit: "deg",
        limit,
        pass: Some(pass),
    }
    .print();
    if !tips {
        Row {
            band: "4-info",
            scenario: "ledge-inside-sunk".into(),
            voxel_m: s,
            orientation,
            value: sunk,
            unit: "m",
            limit: "info".into(),
            pass: None,
        }
        .print();
    }
    Ok(())
}

/// What is set over the slot: the slab across it, or the bar along it, in
/// its middle or 0.05 voxel from its rim.
#[derive(Clone, Copy)]
enum Over {
    Slab,
    Middle,
    NearRim,
}

fn slot(s: f32, k: i32, over: Over) -> Res<()> {
    let (m, steel) = materials(steel())?;
    // A slot 2 voxels wide along y, x from -1 to 1 voxel, through the ground.
    let still = ground(s, (IVec2::splat(-16), IVec2::splat(16)), |x, _| {
        (!(-1..1).contains(&x)).then_some(0)
    });
    let mut p = Physics::new(m, surfaces(0.6, 0.0), (Owner::Still, still));
    let (n, x) = match over {
        Over::Slab => (IVec3::new(4, 4, 2), -2.0 * s),
        Over::Middle => (IVec3::new(1, 4, 1), -0.5 * s),
        Over::NearRim => (IVec3::new(1, 4, 1), -0.95 * s),
    };
    // (Nudged across the slot too: along it alone, every start is the same.)
    let at = Vec3::new(x + 0.002 * k as f32, -2.0 * s, 0.001) + Vec3::Y * (0.003 * k as f32);
    let id = p.add(
        block(s, n, steel),
        Pose::new(at, Quat::IDENTITY),
        Kind::Dynamic,
    );
    let z0 = body(&p, id)?.middle().z;
    let mut sunk = 0.0f32;
    for _ in 0..(2.0 / STEP) as usize {
        p.step(STEP);
        sunk = sunk.max(z0 - body(&p, id)?.middle().z);
    }
    let through = (format!(">= {:.3}", 2.0 * s), sunk >= 2.0 * s);
    let (scenario, (limit, pass)) = match over {
        Over::Slab => ("slot-slab-bridges", ("< 0.050".to_owned(), sunk < 0.05)),
        Over::Middle => ("slot-bar-falls-through", through),
        Over::NearRim => ("slot-bar-near-rim-falls-through", through),
    };
    Row {
        band: "4",
        scenario: scenario.into(),
        voxel_m: s,
        orientation: format!("start{k}"),
        value: sunk,
        unit: "m",
        limit,
        pass: Some(pass),
    }
    .print();
    Ok(())
}

/// A small generator of numbers in [0, 1): the same heap every run.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// The rubble's voxels (m), its pit's half width inside its walls (m) and
/// its walls' height (in voxels), and how many blocks fall into it.
const RUBBLE_S: f32 = 0.25;
const PIT_HALF: i32 = 8;
const PIT_WALL: i32 = 8;
const BLOCKS: usize = 200;
/// The spawn grid's spacing (m): wider than the largest block's diagonal
/// (2 voxels a side: 0.87 m), so no two blocks start in each other.
const SPACING: f32 = 0.9;

/// Each block's voxels and its middle and turn: 4 × 4 a layer over the pit,
/// layers `SPACING` apart from a block's height over the floor.
fn heap() -> Vec<(IVec3, Vec3, Quat)> {
    let mut rng = Lcg(0x5eed);
    (0..BLOCKS)
        .map(|i| {
            let (layer, cell) = (i / 16, i % 16);
            let n = IVec3::new(
                1 + (rng.next() < 0.5) as i32,
                1 + (rng.next() < 0.5) as i32,
                1 + (rng.next() < 0.5) as i32,
            );
            let middle = Vec3::new(
                SPACING * ((cell % 4) as f32 - 1.5),
                SPACING * ((cell / 4) as f32 - 1.5),
                SPACING * (layer as f32 + 0.5),
            );
            let rot = Quat::from_euler(
                glam::EulerRot::XYZ,
                rng.next() * PI,
                rng.next() * PI,
                rng.next() * PI,
            );
            (n, middle, rot)
        })
        .collect()
}

/// Band 5: the step time of 200 blocks falling into a pit and heaping.
fn rubble() -> Res<()> {
    let s = RUBBLE_S;
    let (m, concrete) = materials(Material::solid("concrete", 2400.0))?;
    let still = ground(
        s,
        (IVec2::splat(-PIT_HALF - 2), IVec2::splat(PIT_HALF + 2)),
        |x, y| {
            let inside = (-PIT_HALF..PIT_HALF).contains(&x) && (-PIT_HALF..PIT_HALF).contains(&y);
            Some(if inside { 0 } else { PIT_WALL })
        },
    );
    let mut p = Physics::new(m, surfaces(0.6, 0.0), (Owner::Still, still));
    let ids: Vec<BodyId> = heap()
        .into_iter()
        .map(|(n, middle, rot)| {
            let at = middle - rot * (0.5 * s * n.as_vec3());
            p.add(block(s, n, concrete), Pose::new(at, rot), Kind::Dynamic)
        })
        .collect();
    let steps = (6.0 / STEP) as usize;
    let mut times = Vec::with_capacity(steps);
    for _ in 0..steps {
        let t = Instant::now();
        p.step(STEP);
        times.push(t.elapsed().as_secs_f64() * 1e3);
    }
    let mean = |t: &[f64]| (t.iter().sum::<f64>() / t.len().max(1) as f64) as f32;
    let last = times.get(steps / 2..).unwrap_or_default();
    for (what, t) in [("all-6s", times.as_slice()), ("last-3s", last)] {
        Row {
            band: "5",
            scenario: format!("rubble200-{what}"),
            voxel_m: s,
            orientation: "-".into(),
            value: mean(t),
            unit: "ms/step",
            limit: "<= +15% of baseline".into(),
            pass: None,
        }
        .print();
    }
    let half = PIT_HALF as f32 * s;
    let mut in_pit = 0;
    for id in ids {
        let c = body(&p, id)?.middle();
        in_pit += (c.x.abs() < half && c.y.abs() < half && c.z > 0.0) as u32;
    }
    Row {
        band: "5-info",
        scenario: "rubble200-in-pit-end".into(),
        voxel_m: s,
        orientation: "-".into(),
        value: in_pit as f32,
        unit: "blocks",
        limit: "info".into(),
        pass: None,
    }
    .print();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every bar is set leaning on what it is meant to: its middle a tenth of
    /// a voxel or more past the edge or corner it stands on, toward the wall,
    /// a millimetre clear of the floor and of the wall(s), and in nothing.
    #[test]
    fn every_bar_leans_on_its_edge_or_corner() {
        for s in SIZES {
            for corner in [false, true] {
                for tilt in TILTS {
                    let (pose, past) = lean_pose(s, corner, tilt);
                    assert!(
                        past >= 0.1 * s,
                        "{s} m, corner {corner}, {tilt} deg: {past} m"
                    );
                    let size = Vec3::new(s, s, 4.0 * s);
                    let world = corners(size).map(|c| pose.to_world(c));
                    let low = world.iter().map(|c| c.z).fold(f32::INFINITY, f32::min);
                    let face = WALL as f32 * s;
                    let near = world.iter().map(|c| c.x).fold(f32::NEG_INFINITY, f32::max);
                    assert!(
                        (low - 0.001).abs() < 1e-4,
                        "{s} {corner} {tilt}: floor {low}"
                    );
                    assert!(
                        (face - near - 0.001).abs() < 1e-4,
                        "{s} {corner} {tilt}: wall {near}"
                    );
                    assert!(world.iter().all(|c| depth_in_still(*c, s, corner) == 0.0));
                    // On one corner: the lowest is lower than the others by more than
                    // a millimetre; on one edge, two corners share it.
                    let on_low = world.iter().filter(|c| c.z < low + 0.001).count();
                    assert_eq!(on_low, if corner { 1 } else { 2 }, "{s} {corner} {tilt}");
                }
            }
        }
    }

    /// A bar leans as set only while it keeps its pose: a wobble of 2
    /// degrees passes; standing up, lying down, or a corner lean rolled 45
    /// degrees about its own length onto an edge (its tilt from upright the
    /// same) fail.
    #[test]
    fn a_bar_rolled_onto_its_edge_no_longer_leans() {
        let (pose, _) = lean_pose(0.5, true, 35.0);
        let rolled = pose.rot * Quat::from_rotation_z(45f32.to_radians());
        let up = |q: Quat| (q * Vec3::Z).angle_between(Vec3::Z);
        assert!(
            (up(rolled) - up(pose.rot)).abs() < 1e-4,
            "the roll keeps its tilt"
        );
        assert!(!still_leans(pose.rot, rolled));
        assert!(!still_leans(pose.rot, Quat::IDENTITY));
        assert!(!still_leans(
            pose.rot,
            Quat::from_rotation_y(90f32.to_radians())
        ));
        assert!(still_leans(
            pose.rot,
            pose.rot * Quat::from_rotation_x(2f32.to_radians())
        ));
    }

    /// In the seam of two walls a corner is as deep as its way out: past
    /// both faces at once.
    #[test]
    fn a_corner_in_the_seam_is_as_deep_as_its_way_out() {
        let s = 0.5;
        let face = WALL as f32 * s;
        let c = Vec3::new(face + 0.03, face + 0.04, 1.0);
        assert!((depth_in_still(c, s, true) - 0.05).abs() < 1e-5);
        assert!((depth_in_still(c, s, false) - 0.03).abs() < 1e-5);
        assert_eq!(
            depth_in_still(Vec3::new(face - 0.01, face + 0.04, 1.0), s, false),
            0.0
        );
    }

    /// The heap's blocks start apart: each within a sphere round its middle
    /// that meets no other's, inside the pit's walls and over its floor.
    #[test]
    fn the_heap_spawns_apart() {
        let blocks = heap();
        assert_eq!(blocks.len(), BLOCKS);
        let reach = |n: IVec3| 0.5 * RUBBLE_S * n.as_vec3().length();
        let half = PIT_HALF as f32 * RUBBLE_S;
        for (i, (n, c, _)) in blocks.iter().enumerate() {
            let r = reach(*n);
            assert!(
                c.x.abs() + r < half && c.y.abs() + r < half && c.z - r > 0.0,
                "{i}"
            );
            for (m, d, _) in &blocks[i + 1..] {
                assert!(c.distance(*d) > r + reach(*m), "{i} meets another");
            }
        }
    }
}
