//! The infinite world: one continuous field of fractals, built round the
//! player wherever they go.
//!
//! - [`map`]: which world and which visit of it is where, regions
//!   melting into one another across their frontiers.
//! - [`structure`]: the megastructure: the solid the worlds fill, and the
//!   hollows carved out of it.
//! - [`service`]: the world's one field on the GPU (`world.wgsl`): every
//!   region's world where its mask lets it stand, faded toward its edge and
//!   melted into its neighbours', cut by the hollows;
//!   chunks meshed and points probed.
//! - [`chunks`]: the field meshed in chunks round the player, finest where
//!   they stand.
//! - [`life`]: where the creatures live: the same population in each place
//!   every time, found in its open air on the GPU.

pub mod chunks;
pub mod gpu;
pub mod map;
pub mod mesher;
pub mod service;
pub mod structure;
pub mod view;

pub use chunks::{BuiltChunk, ChunkKey, wanted};
pub use map::{Chosen, Look, Region, WorldMap};
pub use service::{Bite, Flight, Probe, WorldService};

use glam::{DVec3, Vec3};
use crate::num::Portable;

/// The floating origin moves in whole multiples of this, metres
/// (`game::gameplay::origin`): a power of two, so a world point less the
/// origin is exact, and so is the origin less a region's anchor
/// (`Region::anchor`).
pub const ORIGIN_STEP: f32 = 256.0;

/// The scale of hollows a player is started in:
/// the halls (`structure::SCALES`), a few hundred metres to a couple of
/// kilometres across.
pub const HALLS: usize = 2;

/// The middles of the halls round `near`, nearest first: hollows
/// (`structure::HALLS`' scale) the player can stand in and look across.
fn halls_near(map: &WorldMap, near: DVec3) -> Vec<DVec3> {
    structure::hollows_near(HALLS, near, crate::num::low32(map.seed))
}

/// How many halls the spawn's search tries, nearest first, before it gives
/// up: one hall's floor can all be rims and shafts.
const SPAWN_HALLS: usize = 3;

/// Columns the spawn's search marches down, spiralling out from the hall's
/// middle, and how far down each goes, metres.
const SPAWN_COLUMNS: u32 = 1_200;
const SPAWN_DEPTH: f32 = 1_600.0;

/// The most steps of a march the GPU is asked for: a column or a sight
/// line still under way after them has met nothing worth having.
const MARCH_STEPS: usize = 800;

/// A column's march down: under way, from its top (`y`, and whether it
/// has come out into the air); met a surface under the air; or done.
#[derive(Clone, Copy)]
enum Column {
    Down { y: f32, in_air: bool },
    Met(f32),
    Done,
}

/// Where a visit opens: where to stand, the way to face (as a look's yaw:
/// the view runs along `(-sin yaw, 0, -cos yaw)`), and how good a first
/// place it is, beside how good the first safe place found was.
#[derive(Clone, Copy, Debug)]
pub struct Spawn {
    pub at: DVec3,
    pub yaw: f32,
    pub score: Score,
    pub first: Score,
}

/// How good a first place a safe place is, facing its way: the player
/// stands on the world itself, sees a body of it, and has somewhere to go
/// at once -- a hold the hook bites, a face to surf a short way off.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Score {
    /// It stands on the world's own field, not a hollow's cut or a
    /// frontier's.
    pub own: bool,
    /// In view, a hold the hook bites from where the player stands.
    pub hold: bool,
    /// In view, a face to surf (46–65° off level) within [`RIDE_NEAR`].
    pub ride: bool,
    /// The share of the view's sight lines meeting the world's own field.
    pub view: f32,
}

impl Score {
    /// One for each of `own`, `hold` and `ride`, and `view`.
    pub fn total(&self) -> f32 {
        [self.own, self.hold, self.ride]
            .map(|yes| f32::from(u8::from(yes)))
            .iter()
            .sum::<f32>()
            + self.view
    }
}

impl std::fmt::Display for Score {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let yes = |b: bool| if b { "yes" } else { "no" };
        write!(
            f,
            "{:.2} (own {}, hold {}, ride {}, view {:.2})",
            self.total(),
            yes(self.own),
            yes(self.hold),
            yes(self.ride),
            self.view
        )
    }
}

/// How many of a hall's safe places the spawn weighs, spread through its
/// search's order (nearest the hall's middle first, the first always),
/// and the most it weighs with the world's own floors among them: those
/// are few, and each is weighed.
const SPAWN_SPREAD: usize = 8;
const SPAWN_LOOKS: usize = 12;

/// Where to start near `near`: the best first place among the safe ones
/// (`floor_under`) of the hall nearest it, facing its best way; or of the
/// next nearest too, up to [`SPAWN_HALLS`] of them, until the best has a
/// hold and a face to surf in view (round `near` itself if no hall is
/// near), seen through `lens`. `None` if none has a floor to stand on.
pub fn spawn_near(
    service: &mut WorldService,
    map: &WorldMap,
    near: DVec3,
    lens: Lens,
) -> Result<Option<Spawn>, String> {
    if map.chosen.course() && near == DVec3::ZERO {
        // Face down the authored line from the launch surface. Ask the
        // field for the exact height, and measure this view, not whichever
        // direction happened to show the most solid matter.
        let Some(at) = stand_at(service, map, DVec3::Y * 3.0)? else {
            return Ok(None);
        };
        let (yaw, score) = looked_round(service, map, at, lens, true)?;
        return Ok(Some(Spawn {
            at,
            yaw,
            score,
            first: score,
        }));
    }
    let mut halls = halls_near(map, near);
    if halls.is_empty() {
        halls.push(near);
    }
    let mut best: Option<Spawn> = None;
    for centre in halls.into_iter().take(SPAWN_HALLS) {
        let floors = floor_in(service, map, centre)?;
        let step = floors.len().div_ceil(SPAWN_SPREAD).max(1);
        let weighed = floors
            .into_iter()
            .enumerate()
            .filter(|(i, at)| i % step == 0 || stands_own(map, *at))
            .take(SPAWN_LOOKS);
        for (_, at) in weighed {
            let (yaw, score) = looked_round(service, map, at, lens, false)?;
            let first = best.map_or(score, |best| best.first);
            if best.is_none_or(|best| score.total() > best.score.total()) {
                best = Some(Spawn {
                    at,
                    yaw,
                    score,
                    first,
                });
            }
        }
        if best.is_some_and(|best| best.score.hold && best.score.ride) {
            break;
        }
    }
    Ok(best)
}

/// Whether a place found to stand on (`floor_under`: 2 m over its floor)
/// stands on the world's own field.
fn stands_own(map: &WorldMap, at: DVec3) -> bool {
    let floor = at - DVec3::Y * 2.0;
    map.is_own(&map.region_at(floor), floor, OWN_CLEAR)
}

/// Where to stand in the hall whose middle is `centre`: over the floors
/// under columns spiralling out from its middle, from over it, nearest
/// first.
fn floor_in(
    service: &mut WorldService,
    map: &WorldMap,
    centre: DVec3,
) -> Result<Vec<DVec3>, String> {
    let tops: Vec<DVec3> = (0..SPAWN_COLUMNS)
        .map(|i| {
            let angle = crate::num::count32(i) * 2.399_963;
            let radius = 40.0 * crate::num::count32(i).sqrt();
            centre
                + DVec3::new(
                    f64::from(radius * angle.pcos()),
                    120.0,
                    f64::from(radius * angle.psin()),
                )
        })
        .collect();
    floor_under(service, map, &tops, SPAWN_DEPTH)
}

/// How far over a place a player stood its check starts, and how far down
/// it looks, metres: the place stands about a body's height over its floor,
/// and the floor's headroom (`floor_under`) is eight metres.
const STAND_ABOVE: f64 = 3.0;
const STAND_DEPTH: f32 = 8.0;

/// Where to stand at `at`, a place a player stood: the floor just under it,
/// if it passes the spawn's checks (level, open overhead, room to stand).
/// `None` if it does not, or has no floor.
pub fn stand_at(
    service: &mut WorldService,
    map: &WorldMap,
    at: DVec3,
) -> Result<Option<DVec3>, String> {
    Ok(
        floor_under(service, map, &[at + DVec3::Y * STAND_ABOVE], STAND_DEPTH)?
            .into_iter()
            .next(),
    )
}

/// Where to stand under one of `tops`: each marched down until it meets a
/// surface under open air, or has gone `depth` -- every column at once, a
/// step of each asked of the GPU together. Where to stand over each
/// floor that is level, open overhead and broad enough, in `tops`' order.
fn floor_under(
    service: &mut WorldService,
    map: &WorldMap,
    tops: &[DVec3],
    depth: f32,
) -> Result<Vec<DVec3>, String> {
    let Some(&first) = tops.first() else {
        return Ok(Vec::new());
    };
    let at = |i: usize, p: Vec3| tops.get(i).copied().unwrap_or(first) + p.as_dvec3();
    let mut columns = vec![
        Column::Down {
            y: 0.0,
            in_air: false
        };
        tops.len()
    ];
    // Through any solid it starts in, to open air, then down to the first
    // surface under that air.
    for _ in 0..MARCH_STEPS {
        let going: Vec<(usize, f32)> = columns
            .iter()
            .enumerate()
            .filter_map(|(i, c)| match c {
                Column::Down { y, .. } => Some((i, *y)),
                _ => None,
            })
            .collect();
        if going.is_empty() {
            break;
        }
        let points: Vec<DVec3> = going
            .iter()
            .map(|(i, y)| at(*i, Vec3::new(0.0, *y, 0.0)))
            .collect();
        let probes = service.probe(map, &points, 2.0)?;
        for ((i, _), probe) in going.iter().zip(probes) {
            let Some(column) = columns.get_mut(*i) else {
                continue;
            };
            let Column::Down { y, in_air } = *column else {
                continue;
            };
            let in_air = in_air || probe.d > 1.5;
            *column = if in_air && probe.d < 0.3 {
                Column::Met(y)
            } else if y - probe.d.abs().max(0.25) <= -depth {
                Column::Done
            } else {
                Column::Down {
                    y: y - probe.d.abs().max(0.25),
                    in_air,
                }
            };
        }
    }
    // Each floor met: level and open overhead (nine taps), then broad
    // (sixteen round it, across its normal).
    let met: Vec<(usize, f32)> = columns
        .iter()
        .enumerate()
        .filter_map(|(i, c)| match c {
            Column::Met(y) => Some((i, *y)),
            _ => None,
        })
        .collect();
    let e = 0.5;
    let taps = [
        Vec3::X * e,
        -Vec3::X * e,
        Vec3::Y * e,
        -Vec3::Y * e,
        Vec3::Z * e,
        -Vec3::Z * e,
        Vec3::Y * 2.0,
        Vec3::Y * 4.0,
        Vec3::Y * 8.0,
    ];
    let points: Vec<DVec3> = met
        .iter()
        .flat_map(|(i, y)| taps.map(|t| at(*i, Vec3::new(0.0, *y, 0.0) + t)))
        .collect();
    let probes = service.probe(map, &points, 2.0)?;
    let mut floors = Vec::new();
    for ((i, y), d) in met.iter().zip(probes.as_chunks::<9>().0) {
        let [px, nx, py, ny, pz, nz, up2, up4, up8] = d.map(|p| p.d);
        let normal = Vec3::new(px - nx, py - ny, pz - nz).normalize_or_zero();
        let open = up2 > 2.0 * 0.6 && up4 > 4.0 * 0.6 && up8 > 8.0 * 0.6;
        if normal.y > 0.9 && open {
            floors.push((*i, *y, normal));
        }
    }
    // Room to stand: the floor runs on a body's width every way, not a rim
    // the player rolls off.
    let round = |normal: Vec3| {
        let across = normal.any_orthonormal_vector();
        let along = normal.cross(across);
        (0..16u32).map(move |k| {
            let a = crate::num::count32(k % 8) * std::f32::consts::FRAC_PI_4;
            let (s, c) = a.psin_cos();
            let reach = if k < 8 { 1.5 } else { 3.0 };
            (across * c + along * s) * reach
        })
    };
    let points: Vec<DVec3> = floors
        .iter()
        .flat_map(|(i, y, normal)| round(*normal).map(move |t| (*i, *y, t)))
        .map(|(i, y, t)| at(i, Vec3::new(0.0, y, 0.0) + t))
        .collect();
    let probes = service.probe(map, &points, 2.0)?;
    Ok(floors
        .iter()
        .zip(probes.as_chunks::<16>().0)
        .filter(|(_, round)| round.iter().all(|p| p.d.abs() < 0.3))
        .map(|((i, y, _), _)| at(*i, Vec3::new(0.0, *y + 2.0, 0.0)))
        .collect())
}

/// The headings a place is looked round on, and how many either side of
/// the one faced the view holds: ±45°. Holds and faces to surf met along
/// them count only where they are on screen (`on_screen`).
const HEADINGS: u32 = 16;
const IN_VIEW: u32 = 2;

/// Radians. Look up toward the high limbs of the Mandelbrot at launch;
/// elsewhere look a little down, to the floor ahead as well as the vista.
pub fn opening_pitch(kit: Option<crate::content::BiomeKit>) -> f32 {
    if kit == Some(crate::content::BiomeKit::Planets) {
        0.175
    } else {
        -0.1
    }
}

/// The view a visit opens on: its field of view up and down the screen,
/// radians, and the screen's width for its height.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    pub tall: f32,
    pub wide: f32,
}

/// The game's default opening view, 82° on a 16:9 screen, for tests.
pub const TEST_LENS: Lens = Lens {
    tall: 1.431_17,
    wide: 16.0 / 9.0,
};

/// Whether `p` is on screen from `eye`, facing `yaw` at [`opening_pitch`]
/// through `lens`: the camera's axes as the game turns it (yaw round up,
/// then pitch).
fn on_screen(eye: DVec3, yaw: f32, pitch: f32, lens: Lens, p: DVec3) -> bool {
    let (sy, cy) = yaw.psin_cos();
    let (sp, cp) = pitch.psin_cos();
    let ahead = Vec3::new(-sy * cp, sp, -cy * cp);
    let right = Vec3::new(cy, 0.0, -sy);
    let up = Vec3::new(sy * sp, cp, cy * sp);
    let to = (p - eye).as_vec3();
    let depth = to.dot(ahead);
    let tall = (lens.tall * 0.5).ptan() * depth;
    depth > 0.0 && to.dot(up).abs() <= tall && to.dot(right).abs() <= tall * lens.wide
}

/// The level line along each heading is followed this far, metres, for
/// the vista: two of them back to back stay inside one probe's view
/// (`WorldService::probe`).
const VISTA: f32 = 1_800.0;

/// The view's sight lines, degrees up from level, and how far each is
/// followed, metres: one meeting the world's own field nearer than
/// `VIEW_LEAST` is the ground at the player's feet.
const VIEW_PITCHES: [f32; 4] = [-20.0, -8.0, 8.0, 20.0];
const VIEW_SIGHT: f32 = 1_000.0;
const VIEW_LEAST: f32 = 20.0;

/// The hook's throws up ahead, degrees up from level, each setting out on
/// screen at the game's least field of view (60°), and the nearest a bite is a hold
/// to swing from rather than the ground, metres.
const HOLD_PITCHES: [f32; 3] = [5.0, 12.0, 20.0];
const HOLD_LEAST: f32 = 12.0;

/// The lines down the ground ahead, degrees up from level, each on screen
/// at the game's least field of view, and how far, metres: a face to surf this
/// near is a short run away.
const RIDE_PITCHES: [f32; 3] = [-35.0, -20.0, -5.0];
pub const RIDE_NEAR: f32 = 60.0;

/// The faces a ride rests on, degrees off level: steeper than the ground
/// the player stands on, short of a wall (CS:S surf ramps).
const RIDE_LEAST: f32 = 46.0;
const RIDE_MOST: f32 = 65.0;

/// How far a surface keeps from every hollow's wall, frontier and the roof
/// to be the world's own field, metres (`WorldMap::is_own`).
const OWN_CLEAR: f64 = 6.0;

/// A path marched until it meets the surface closer than this, metres, or
/// this share of how far it has come: a look round, not a hit to stand on
/// or a bite (a hold is the hook's own trace biting).
const MET: f32 = 0.3;
const MET_AWAY: f32 = 0.005;

/// What a sight line round a place is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sight {
    Vista,
    View,
    Hold,
    Ride,
}

/// The way to face from `at`, a place to stand, and how good a first place
/// it is that way. Round sixteen headings: the level line's run, the view's
/// sight lines meeting the world's own field, the hook thrown up ahead and
/// biting, lines down the ground ahead meeting a face to surf; a bite or a
/// face counts facing a heading only on screen there, through `lens`. It faces the heading
/// whose view scores best, so a visit opens on the world and somewhere to
/// go in it; of headings as good, the longest vista. Every line is marched
/// at once, at the cells the chunks round `at` draw, and each throw the
/// march meets is traced as the hook flies it.
fn looked_round(
    service: &mut WorldService,
    map: &WorldMap,
    at: DVec3,
    lens: Lens,
    forward_only: bool,
) -> Result<(f32, Score), String> {
    use crate::build::{HOOK_FALL, HOOK_LIFE, HOOK_RADIUS, HOOK_SPEED};
    let eye = at + DVec3::Y * 1.6;
    let line = |dir: Vec3, length: f32| Flight {
        from: eye,
        velocity: dir,
        fall: 0.0,
        seconds: length,
        radius: 0.0,
        focus: at,
    };
    let mut paths: Vec<(u32, Sight, Flight)> = Vec::new();
    for k in 0..HEADINGS {
        let yaw = crate::num::count32(k) / crate::num::count32(HEADINGS) * std::f32::consts::TAU;
        let (s, c) = yaw.psin_cos();
        let toward = |pitch: f32| {
            let (up, level) = pitch.to_radians().psin_cos();
            Vec3::new(-s * level, up, -c * level)
        };
        paths.push((k, Sight::Vista, line(toward(0.0), VISTA)));
        for pitch in VIEW_PITCHES {
            paths.push((k, Sight::View, line(toward(pitch), VIEW_SIGHT)));
        }
        for pitch in RIDE_PITCHES {
            paths.push((k, Sight::Ride, line(toward(pitch), RIDE_NEAR)));
        }
        for pitch in HOLD_PITCHES {
            paths.push((
                k,
                Sight::Hold,
                Flight {
                    velocity: toward(pitch) * HOOK_SPEED,
                    fall: HOOK_FALL,
                    seconds: HOOK_LIFE,
                    radius: HOOK_RADIUS,
                    ..line(Vec3::ZERO, 0.0)
                },
            ));
        }
    }
    let flights: Vec<Flight> = paths.iter().map(|(_, _, flight)| *flight).collect();
    let met = march(service, map, at, &flights)?;
    let rides: Vec<DVec3> = paths
        .iter()
        .zip(&met)
        .filter_map(|((_, sight, _), met)| met.filter(|_| *sight == Sight::Ride))
        .collect();
    let mut ride_normals = normals(service, map, at, &rides)?.into_iter();
    // The throws the march met far enough off, traced as the hook flies
    // them, all sent before any is waited for; a flight not traced whole is
    // no hold.
    let away = |p: DVec3| (p - eye).as_vec3().length();
    let throws = paths
        .iter()
        .zip(&met)
        .filter(|((_, sight, _), met)| {
            *sight == Sight::Hold && met.is_some_and(|p| away(p) >= HOLD_LEAST)
        })
        .map(|((_, _, flight), _)| service.trace_begin(map, flight))
        .collect::<Result<Vec<_>, String>>()?;
    let mut bites = throws.into_iter().map(|throw| {
        throw
            .finish()
            .ok()
            .flatten()
            .map(|bite| bite.point)
            .filter(|p| away(*p) >= HOLD_LEAST)
    });
    let own = |p: DVec3| map.is_own(&map.region_at(p), p, OWN_CLEAR);
    let (least, most) = (
        RIDE_MOST.to_radians().pcos(),
        RIDE_LEAST.to_radians().pcos(),
    );
    // Each heading's vista, sight lines on the world's own field, where the
    // hook bites and faces to surf.
    let mut seen = vec![(VISTA, 0u32, Vec::new(), Vec::new()); crate::num::usize32(HEADINGS)];
    for ((k, sight, _), met) in paths.iter().zip(&met) {
        let Some(heading) = seen.get_mut(crate::num::usize32(*k)) else {
            continue;
        };
        match (sight, met) {
            (Sight::Vista, _) => heading.0 = met.map_or(VISTA, away),
            (Sight::View, Some(p)) => {
                heading.1 += u32::from(own(*p) && away(*p) >= VIEW_LEAST);
            }
            (Sight::Hold, Some(p)) if away(*p) >= HOLD_LEAST => {
                heading.2.extend(bites.next().flatten());
            }
            (Sight::Ride, Some(p)) => {
                let normal = ride_normals.next().unwrap_or(Vec3::ZERO);
                if (least..=most).contains(&normal.y) {
                    heading.3.push(*p);
                }
            }
            _ => {}
        }
    }
    // Facing each heading: what the view round it holds, holds and faces on
    // screen.
    let on_own = stands_own(map, at);
    let headings = if forward_only { 1 } else { HEADINGS };
    let facing = (0..headings).map(|k| {
        let yaw = crate::num::count32(k) / crate::num::count32(HEADINGS) * std::f32::consts::TAU;
        let window = (0..=2 * IN_VIEW)
            .filter_map(|j| seen.get(crate::num::usize32((k + HEADINGS + j - IN_VIEW) % HEADINGS)));
        let shown = |points: &Vec<DVec3>| {
            points
                .iter()
                .any(|p| on_screen(eye, yaw, opening_pitch(map.chosen.kit), lens, *p))
        };
        let (view, hold, ride) = window.fold((0, false, false), |(view, hold, ride), h| {
            (view + h.1, hold || shown(&h.2), ride || shown(&h.3))
        });
        let lines = (2 * IN_VIEW + 1) * crate::num::index32(VIEW_PITCHES.len());
        let vista = seen.get(crate::num::usize32(k)).map_or(0.0, |h| h.0);
        let score = Score {
            own: on_own,
            hold,
            ride,
            view: crate::num::count32(view) / crate::num::count32(lines),
        };
        (yaw, vista, score)
    });
    Ok(facing
        .max_by(|(_, a_vista, a), (_, b_vista, b)| {
            a.total()
                .total_cmp(&b.total())
                .then(a_vista.total_cmp(b_vista))
        })
        .map_or((0.0, Score::default()), |(yaw, _, score)| (yaw, score)))
}

/// Where each of `flights` (a line is one at 1 m/s that does not fall)
/// first meets the surface within its time, all marched together, the
/// field asked at the cells the chunks round `focus` draw.
fn march(
    service: &mut WorldService,
    map: &WorldMap,
    focus: DVec3,
    flights: &[Flight],
) -> Result<Vec<Option<DVec3>>, String> {
    let mut times = vec![0.0f32; flights.len()];
    let mut met = vec![None; flights.len()];
    let mut going: Vec<usize> = (0..flights.len()).collect();
    for _ in 0..MARCH_STEPS {
        if going.is_empty() {
            break;
        }
        let points: Vec<DVec3> = going
            .iter()
            .filter_map(|i| Some(flights.get(*i)?.at(*times.get(*i)?)))
            .collect();
        let probes = service.probe_by(map, &points, |p| chunks::cell_at(focus, p))?;
        for ((i, probe), p) in going.iter().zip(probes).zip(points) {
            let (Some(flight), Some(t), Some(met)) =
                (flights.get(*i), times.get_mut(*i), met.get_mut(*i))
            else {
                continue;
            };
            let d = probe.d - flight.radius;
            if d < MET.max((p - flight.from).as_vec3().length() * MET_AWAY) {
                *met = Some(p);
            } else {
                // A step along the path no longer than the distance clear.
                let speed = (flight.velocity - Vec3::Y * (flight.fall * *t)).length();
                *t += d / speed.max(1e-3);
            }
        }
        going.retain(|i| match (met.get(*i), times.get(*i), flights.get(*i)) {
            (Some(None), Some(t), Some(flight)) => *t < flight.seconds,
            _ => false,
        });
    }
    Ok(met)
}

/// The field's gradient at each of `points`, out of the solid, at the
/// cells the chunks round `focus` draw.
fn normals(
    service: &mut WorldService,
    map: &WorldMap,
    focus: DVec3,
    points: &[DVec3],
) -> Result<Vec<Vec3>, String> {
    let taps = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z].map(|t| t * 0.5);
    let probes: Vec<DVec3> = points
        .iter()
        .flat_map(|p| taps.map(|t| *p + t.as_dvec3()))
        .collect();
    let d = service.probe_by(map, &probes, |p| chunks::cell_at(focus, p))?;
    Ok(d.as_chunks::<6>()
        .0
        .iter()
        .map(|[px, nx, py, ny, pz, nz]| {
            Vec3::new(px.d - nx.d, py.d - ny.d, pz.d - nz.d).normalize_or_zero()
        })
        .collect())
}

#[cfg(test)]
mod tests {
    /// Every survey kit and no standalone system: 4096 regions, enough that a
    /// kit rolled 1 in 85 is all but sure to turn up if it can; on every
    /// map of 1 to 32.
    #[test]
    fn every_world_turns_up() {
        let maps: Vec<u64> = (1..=32).collect();
        let missing: Vec<String> = work::par_map(&maps, &work::Budget::process(), |&seed| {
            let map = super::WorldMap::new(seed);
            let mut seen = std::collections::HashSet::new();
            for x in -32..32 {
                for z in -32..32 {
                    seen.insert(
                        map.region(glam::IVec3::new(x, (x * z).rem_euclid(5) - 2, z))
                            .kit,
                    );
                }
            }
            let expected = crate::content::BiomeKit::SURVEY.iter().copied().collect();
            let difference: Vec<_> = seen.symmetric_difference(&expected).collect();
            (!difference.is_empty())
                .then(|| format!("map {seed}: wrong survey kits: {difference:?}"))
        })
        .into_iter()
        .filter_map(|m| m.expect("a map's check panicked"))
        .collect();
        assert!(missing.is_empty(), "{missing:#?}");
    }

    /// What counts as on screen for the first place is what the opening
    /// view shows, at any heading. At the least field of view on a 4:3
    /// screen, ahead and the throws' pitches are, a hold 30° up or 30° up
    /// and 45° aside is not, nor is behind; on a tall window (900×1600),
    /// one 22.5° aside is not.
    #[test]
    fn on_screen_is_the_opening_view() {
        use crate::num::Portable;
        let eye = glam::DVec3::new(10.0, 5.0, -3.0);
        for k in 0..super::HEADINGS {
            let yaw =
                crate::num::count32(k) / crate::num::count32(super::HEADINGS) * std::f32::consts::TAU;
            let toward = |aside: f32, pitch: f32| {
                let (s, c) = (yaw + aside.to_radians()).psin_cos();
                let (up, level) = pitch.to_radians().psin_cos();
                eye + (glam::Vec3::new(-s * level, up, -c * level) * 40.0).as_dvec3()
            };
            let square = super::Lens {
                tall: 60f32.to_radians(),
                wide: 4.0 / 3.0,
            };
            let seen = |aside, pitch| {
                super::on_screen(
                    eye,
                    yaw,
                    super::opening_pitch(None),
                    square,
                    toward(aside, pitch),
                )
            };
            for pitch in super::HOLD_PITCHES.into_iter().chain(super::RIDE_PITCHES) {
                assert!(seen(0.0, pitch), "heading {k}: {pitch}° ahead off screen");
            }
            assert!(!seen(0.0, 30.0), "heading {k}: 30° up on screen");
            assert!(
                !seen(45.0, 30.0),
                "heading {k}: 30° up, 45° aside on screen"
            );
            assert!(!seen(180.0, 0.0), "heading {k}: behind on screen");
            let tall = super::Lens {
                wide: 900.0 / 1600.0,
                ..square
            };
            assert!(
                !super::on_screen(
                    eye,
                    yaw,
                    super::opening_pitch(None),
                    tall,
                    toward(22.5, 5.0)
                ),
                "heading {k}: 22.5° aside on screen in a tall window"
            );
        }
    }
}
