//! The interface over the fight, as quads on its own 2-pixel grid, small
//! and quiet:
//!
//! - the game's crosshair where the rounds go (the system's cursor is
//!   hidden in play; a dot marks it when the gun's climb has carried the
//!   crosshair off it), opening with recoil and movement; a hit shows only
//!   in the world (blood, the flinch, a body falling, the sound), and so
//!   does a hit taken: the screen itself never reacts;
//! - bottom left, the health figure (each part tinted by the damage it has
//!   taken, a bleeding part pulsing), the wind left for a sprint as a bar
//!   beside it, then the readout (hit points, bleeding and where, the
//!   armour's hits left, the gun in hand), and
//!   the magazine drawn as its rounds over the count (the chambered round
//!   a plus);
//! - top right, the run's line: the room's hostiles left and down, the
//!   clock, the seed; in the outbreak, zombies left across the city;
//! - low in the middle, what F would pick up, if anything;
//! - bottom right, the slots as a column: weapons 1-3 and quick slots 4-0,
//!   each its key and what it holds, the one in hand lit.
//!
//! Narrow places say an item's short name (`ItemDef::short`).

use std::fmt::Write as _;

use glam::{Vec2, vec2};

use gunfight_draw::Quad;
pub use gunfight_draw::layout_ui::*;
use gunfight_sim::{PersonId, World, body::Part, content::items::Serving, items, map::travel};

use crate::killed;

/// The crosshair: its arms' length and the gap at its middle (grid cells).
const ARM: f32 = 3.0;
const GAP: f32 = 2.0;
const BRASS: [f32; 4] = [0.78, 0.6, 0.25, 0.95];

/// The health figure's cell (grid cells), and each segment's place in it
/// (cells from the figure's top left: x, y, width, height), seen from
/// behind as the player sees their own body from above (left on the left).
const CELL: f32 = 2.0;
const FIGURE: [(Part, [f32; 4]); 15] = [
    (Part::Head, [4.0, 0.0, 4.0, 4.0]),
    (Part::Torso, [3.0, 5.0, 6.0, 6.0]),
    (Part::Pelvis, [3.0, 11.0, 6.0, 3.0]),
    (Part::UpperArmL, [0.0, 5.0, 2.0, 5.0]),
    (Part::UpperArmR, [10.0, 5.0, 2.0, 5.0]),
    (Part::ForearmL, [0.0, 11.0, 2.0, 4.0]),
    (Part::ForearmR, [10.0, 11.0, 2.0, 4.0]),
    (Part::HandL, [0.0, 16.0, 2.0, 2.0]),
    (Part::HandR, [10.0, 16.0, 2.0, 2.0]),
    (Part::ThighL, [3.0, 15.0, 2.0, 6.0]),
    (Part::ThighR, [7.0, 15.0, 2.0, 6.0]),
    (Part::ShinL, [3.0, 22.0, 2.0, 6.0]),
    (Part::ShinR, [7.0, 22.0, 2.0, 6.0]),
    (Part::FootL, [2.0, 29.0, 3.0, 2.0]),
    (Part::FootR, [7.0, 29.0, 3.0, 2.0]),
];
const FIGURE_CELLS: Vec2 = vec2(12.0, 31.0);
/// The wind bar's width (grid cells), in the gap right of the figure.
const WIND_CELLS: f32 = 2.0;
/// A round in the magazine's picture (grid cells), and the most drawn.
const ROUND: Vec2 = vec2(1.0, 4.0);
const MOST_ROUNDS: u32 = 40;

/// The crosshair's opening: the fewest and most grid cells of its gap.
const LEAST_OPEN: f32 = 2.0;
const MOST_OPEN: f32 = 44.0;

/// A still, soft peripheral shadow. Draw before text and never over treatment.
pub fn senses(quads: &mut Vec<Quad>, world: &World, [w, h]: [u32; 2], reduced: bool, ears: f32) {
    let extent = vec2(w as f32, h as f32);
    let loss = world.me().map_or(0.0, |p| p.health.blood_loss());
    if loss > 0.05 && !reduced {
        let width = extent * (0.32 * loss / 16.0);
        for n in 0..16 {
            let inset = width * n as f32;
            let tint = [0.045, 0.005, 0.008, 0.82 * loss * (1.0 - n as f32 / 16.0)];
            for x in [inset.x, extent.x - inset.x - width.x] {
                quads.push(Quad::rect(vec2(x, 0.0), vec2(width.x, extent.y), tint));
            }
            for y in [inset.y, extent.y - inset.y - width.y] {
                quads.push(Quad::rect(vec2(0.0, y), vec2(extent.x, width.y), tint));
            }
        }
    }
    if ears > 0.0 {
        let text = format!("MUFFLED {:.1}S", ears);
        let x = (extent.x - gunfight_draw::text_width(&text, GRID)) * 0.5;
        words(quads, snap(vec2(x, extent.y * 0.65)), 1.0, INK, &text);
    }
}

/// The interface for a frame of `size`, `cursor` where the crosshair goes
/// (none: no crosshair), the panel and the slots if `kit` (not while the
/// inventory shows the kit).
/// The run's line top right only if `run` (a journey says its own), the
/// pick-up prompt only if `offer`.
pub fn quads_with(
    world: &World,
    (cursor, kit, first): (Option<Vec2>, bool, bool),
    project: &impl Fn(Vec2) -> Vec2,
    size: [u32; 2],
    (run, offer): (bool, bool),
) -> Vec<Quad> {
    let player = world.player;
    let mut quads = Vec::new();
    let mut y = 2.5 * LINE;
    if let Some(cursor) = cursor {
        aimed(&mut quads, world, cursor, project);
        use gunfight_sim::bots::{self, Reaction};
        for (id, p) in world.people.iter() {
            let Some(mind) = world.bots.mind(id) else { continue };
            let label = match mind.reaction {
                Reaction::Surrender => "SURRENDERED",
                Reaction::Flight(_) => "FLEEING",
                Reaction::Panic => "PANIC",
                Reaction::Normal if mind.pressure_s > 0.0 => "PINNED",
                _ => continue,
            };
            let at = project(p.at.truncate());
            if Some(id) != player && world.up(id) && at.distance(cursor) < 90.0
                && bots::player_sees(world, id)
            {
                let width = gunfight_draw::text_width(label, GRID);
                let x = (at.x - width * 0.5).clamp(0.0, (size[0] as f32 - width).max(0.0));
                words(&mut quads, snap(vec2(x, (at.y - 2.0 * LINE).max(0.0))), 1.0, BRASS, label);
            }
        }
    }
    if let Some(player) = player.filter(|_| kit) {
        let street = gunfight_sim::residents::outbreak(world);
        if first {
            compact(&mut quads, world, player, size);
        } else {
            let s0 = quads.len();
            panel(&mut quads, world, player, size);
            let readout = s0..quads.len();
            let s1 = quads.len();
            slots(&mut quads, world, player, size);
            let mut column = Some(s1..quads.len());
            // On a narrow picture the readout's lines reach the slots' column:
            // the slots are lifted to sit above whatever of it they would lie
            // over, never drawn across it. (A wide picture: nothing moves.)
            // Lifted, they must still leave the top of the picture to its lines;
            // with no such room (a very small picture, many slots) the column
            // is not drawn: the kit screen lists the same.
            if let Some(col) = column.clone() {
                let parts = (readout.clone(), col.clone());
                let top = |quads: &[Quad]| {
                    quads.get(col.clone()).into_iter().flatten().map(|q| q.at.y).fold(f32::MAX, f32::min)
                };
                let high = size[1] as f32 * 0.4;
                // Only a column that had to be lifted is ever touched: where it
                // lay over nothing it is drawn as it always was, however tall.
                if lift_clear(&mut quads, parts.clone()) && top(&quads) < high {
                    // Lifted into the top of the picture: its rows at half size
                    // first, and only if it still cannot clear the readout
                    // below that is it left out.
                    halve(&mut quads, col.clone());
                    lift_clear(&mut quads, parts);
                    if top(&quads) < high {
                        quads.truncate(col.start);
                        column = None;
                    }
                }
            }
            if street {
                // (Later parts first: a backing is inserted at its part's start.)
                if let Some(col) = column {
                    back_part(&mut quads, col);
                }
                back_part(&mut quads, readout);
            }
        }
        let road = gunfight_sim::map::travel::road(world);
        // (`offer` off: the caller says what the pick-up key does here.)
        if offer && (first || cursor.is_some()) && !road.as_ref().is_some_and(|r| r.near) {
            prompt(&mut quads, world, player, size, project);
        }
        if let (Some(road), Some(me)) = (road, world.me()) {
            if road.near {
                let start = quads.len();
                let key = crate::bindings::shown(crate::bindings::Action::Interact);
                let mut lines = route_quote(world, &road);
                lines.push("Leave caches and map marks behind".into());
                lines.push(format!("{key}: LEAVE WITH KIT (CONFIRM REQUIRED)"));
                for line in lines {
                    words(&mut quads, vec2(MARGIN * GRID, y), 1.0, INK, &line);
                    y += LINE;
                }
                back_panel(&mut quads, start);
            } else {
                if !first {
                    let at = project(road.at) - Vec2::splat(3.0 * GRID);
                    words(&mut quads, at, 1.0, BRASS, "+");
                }
                let off = road.at - me.at.truncate();
                let line = format!("EXIT {} {:.0}m", bearing(off), off.length());
                words(&mut quads, vec2(MARGIN * GRID, y), 1.0, BRASS, &line);
                y += LINE;
            }
        }
    }
    if run {
        run_line(&mut quads, world, size);
    }
    for line in gunfight_sim::needs::status(world) {
        words(&mut quads, vec2(MARGIN * GRID, y), 1.0, INK, &line);
        y += LINE;
    }
    if kit
        && let Some(me) = world.me()
        && let Some((_, name)) = world
            .settlement
            .places
            .iter()
            .map(|(at, name)| (at.distance(me.at.truncate()), name))
            .filter(|(d, _)| *d < 8.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    {
        // Only the address. Longer descriptions belong on the paper map.
        let address = name.split([':', ',']).next().unwrap_or_default();
        words(&mut quads, vec2(MARGIN * GRID, y), 1.0, BRASS, address);
    }
    quads
}

/// The quads of `column` moved up together, the least that leaves none of
/// them over a quad of `readout`.
/// Whether anything was moved.
fn lift_clear(quads: &mut [Quad], (readout, column): (std::ops::Range<usize>, std::ops::Range<usize>)) -> bool {
    let mut moved = false;
    let over = |a: &Quad, b: &Quad| {
        a.at.x < b.at.x + b.size.x && b.at.x < a.at.x + a.size.x && a.at.y < b.at.y + b.size.y && b.at.y < a.at.y + a.size.y
    };
    for _ in 0..6 {
        let (Some(fixed), Some(moving)) = (quads.get(readout.clone()), quads.get(column.clone())) else {
            return moved;
        };
        let bottom = moving.iter().map(|q| q.at.y + q.size.y).fold(f32::MIN, f32::max);
        let top = fixed
            .iter()
            .filter(|f| moving.iter().any(|m| over(m, f)))
            .map(|f| f.at.y)
            .fold(f32::MAX, f32::min);
        if top == f32::MAX {
            return moved;
        }
        let lift = snap(vec2(0.0, bottom - top + 2.0 * GRID)).y;
        if let Some(moving) = quads.get_mut(column.clone()) {
            for q in moving {
                q.at.y -= lift;
            }
        }
        moved = true;
    }
    moved
}

/// The quads of `part` at half their size, about their bottom right corner.
fn halve(quads: &mut [Quad], part: std::ops::Range<usize>) {
    let Some(part) = quads.get_mut(part) else {
        return;
    };
    let corner = part.iter().fold(Vec2::splat(f32::MIN), |c, q| c.max(q.at + q.size));
    for q in part {
        q.at = snap(corner - (corner - q.at) * 0.5);
        q.size *= 0.5;
    }
}

/// The map and barricade quote the very Needs projection crossing commits.
/// Floor supplies can help here, but don't count towards the next settlement.
pub(crate) fn route_quote(world: &World, road: &travel::Road) -> Vec<String> {
    let mut lines = vec![format!("EXIT / one way to {}", road.destination)];
    if road.detour_hours == 0 {
        lines.push("Road clear. No detour.".into());
    } else if let Some(who) = world.player {
        let water = gunfight_sim::needs::provisions(world, who, Serving::Water).0;
        let food = gunfight_sim::needs::provisions(world, who, Serving::Food).0;
        lines.push(format!(
            "{}h detour or stay to clear the road",
            road.detour_hours
        ));
        lines.push(format!(
            "Arrive {}",
            gunfight_sim::atlas::dated(road.arrival)
        ));
        lines.push(road.feelings().join(", "));
        lines.push(format!("Packed: water x{water}, food x{food}"));
    }
    lines
}

/// The map and camera have north at positive world Y.
pub(crate) fn bearing(off: Vec2) -> &'static str {
    match (off.to_angle() / std::f32::consts::FRAC_PI_4).round() as i32 {
        0 => "E",
        1 => "NE",
        2 => "N",
        3 => "NW",
        -1 => "SE",
        -2 => "S",
        -3 => "SW",
        _ => "W",
    }
}

/// The crosshair where the rounds go at `cursor`'s distance: its arms
/// opening with the spread, the cursor itself a small dot if the gun's
/// climb has carried the arms off it. With no gun, a plain crosshair at the
/// cursor.
fn aimed(quads: &mut Vec<Quad>, world: &World, cursor: Vec2, project: &impl Fn(Vec2) -> Vec2) {
    let Some(r) = world
        .player
        .and_then(|p| gunfight_sim::weapon::hold::reticle(world, p))
    else {
        crosshair(quads, snap(cursor), GAP);
        return;
    };
    // Only the offset is on the ground plane. The clicked point may be
    // above it; projecting that XY as a floor pixel would add parallax.
    let projected = project(r.point);
    let middle = world.me().map_or(projected, |p| cursor + (projected - project(p.intent.aim)));
    let pixels_per_m = (project(r.point + Vec2::X) - projected).length();
    let open = (r.spread_m * pixels_per_m / GRID).clamp(LEAST_OPEN, MOST_OPEN);
    crosshair(quads, snap(middle), open);
    let has_laser = world
        .player
        .and_then(|p| items::in_hands(&world.items, p))
        .and_then(|g| gunfight_sim::weapon::assembly(world, g))
        .is_some_and(|a| a.has_laser);
    if has_laser {
        let dot = snap(middle);
        quads.push(Quad::rect(dot, Vec2::splat(GRID), [0.95, 0.14, 0.12, 0.94]));
    }
    if cursor.distance(middle) > 4.0 * GRID {
        let at = snap(cursor);
        for (colour, shift) in [(SHADE, Vec2::splat(GRID)), (INK, Vec2::ZERO)] {
            quads.push(Quad::rect(at + shift, Vec2::splat(GRID), colour));
        }
    }
}

/// A rectangle (picture pixels) over its shadow.
fn block(quads: &mut Vec<Quad>, at: Vec2, size: Vec2, colour: [f32; 4]) {
    quads.push(Quad::rect(at + Vec2::splat(GRID), size, SHADE));
    quads.push(Quad::rect(at, size, colour));
}

/// Back only the occupied corner, including shadows. Both columns can
/// grow or shrink with the current kit.
/// A backing behind the quads of `part` alone.
fn back_part(quads: &mut Vec<Quad>, part: std::ops::Range<usize>) {
    let Some(first) = quads.get(part.start) else {
        return;
    };
    let (mut lo, mut hi) = (first.at, first.at + first.size);
    for q in quads.get(part.clone()).into_iter().flatten() {
        lo = lo.min(q.at);
        hi = hi.max(q.at + q.size);
    }
    let pad = Vec2::splat(3.0 * GRID);
    quads.insert(
        part.start,
        Quad::rect(lo - pad, hi - lo + 2.0 * pad, [0.01, 0.015, 0.02, 0.78]),
    );
}

fn back_panel(quads: &mut Vec<Quad>, start: usize) {
    let Some(first) = quads.get(start) else {
        return;
    };
    let (mut lo, mut hi) = (first.at, first.at + first.size);
    for q in quads.iter().skip(start) {
        lo = lo.min(q.at);
        hi = hi.max(q.at + q.size);
    }
    let pad = Vec2::splat(3.0 * GRID);
    quads.insert(
        start,
        Quad::rect(lo - pad, hi - lo + 2.0 * pad, [0.01, 0.015, 0.02, 0.78]),
    );
}

/// Keep the view clear of the equipment list. Tab still shows the full kit.
fn compact(quads: &mut Vec<Quad>, world: &World, player: PersonId, [_, h]: [u32; 2]) {
    let Some(p) = world.people.get(player) else { return };
    let start = quads.len();
    let mut status = format!("HP {:.0}", p.health.hp.max(0.0));
    let bleed = p.health.bleed_hp_s();
    if bleed > 0.0 {
        let _ = write!(status, "  BLEEDING {bleed:.1}/S");
    }
    if let Some(job) = gunfight_sim::tasks::doing(world, player) {
        let _ = write!(status, "  {} {:.0}%", job.task.name().to_uppercase(), job.progress() * 100.0);
    } else if let Some(gun) = gunfight_sim::weapon::loaded(world, player)
        && !gun.chambered && gun.magazine.is_some_and(|(n, _)| n > 0)
    {
        status.push_str("  [X] RACK");
    }
    let at = vec2(MARGIN * GRID, h as f32 - MARGIN * GRID - LINE);
    words(quads, at, 1.0, if bleed > 0.0 { RED } else { INK }, &status);
    magazine(quads, world, player, at - Vec2::Y * 4.0 * GRID);
    back_panel(quads, start);
}

/// The bottom left panel: the figure, the readout beside it, the
/// magazine over the readout.
fn panel(quads: &mut Vec<Quad>, world: &World, player: PersonId, [_, height]: [u32; 2]) {
    let Some(person) = world.people.get(player) else {
        return;
    };
    let bottom = (height as f32 / GRID).floor() - MARGIN;
    let figure_at = vec2(MARGIN, bottom - FIGURE_CELLS.y * CELL) * GRID;
    figure(quads, world, person, figure_at);
    let wind_at = vec2(
        MARGIN + FIGURE_CELLS.x * CELL + 2.0,
        bottom - FIGURE_CELLS.y * CELL,
    ) * GRID;
    wind(quads, person.wind, wind_at);
    let left = (MARGIN + FIGURE_CELLS.x * CELL + 6.0) * GRID;
    let lines = readout(world, player, person);
    let mut y = bottom * GRID - lines.len() as f32 * LINE + 2.0 * GRID;
    let top = y;
    for (line, colour) in lines {
        words(quads, vec2(left, y), 1.0, colour, &line);
        y += LINE;
    }
    magazine(quads, world, player, vec2(left, top - 4.0 * GRID));
}

/// The figure at `at`: each part tinted by the damage it has taken, a
/// bleeding one pulsing; all grey once dead.
fn figure(quads: &mut Vec<Quad>, world: &World, person: &gunfight_sim::body::Person, at: Vec2) {
    let health = &person.health;
    let pulse = 0.65 + 0.35 * (world.steps as f32 * 0.2).sin();
    for (part, [x, y, w, h]) in FIGURE {
        let taken = health.taken.get(part.index()).copied().unwrap_or(0.0);
        let share = (taken / 40.0).min(1.0);
        let mut colour = if taken <= 0.0 {
            INK
        } else {
            mix(BRASS, RED, share)
        };
        if health.wounds.iter().any(|w| w.part == part && !w.stopped) {
            colour[3] *= pulse;
        }
        if !health.alive() {
            colour = DIM;
        }
        let cell = CELL * GRID;
        block(quads, at + vec2(x, y) * cell, vec2(w, h) * cell, colour);
    }
}

/// The wind left for a sprint (`Physiology::wind`, 0 to 1) as a bar the
/// figure's height at `at` (its top left), filled from the bottom: dim when
/// full, ink while spent, red when nearly out.
fn wind(quads: &mut Vec<Quad>, wind: f32, at: Vec2) {
    let full = FIGURE_CELLS.y * CELL * GRID;
    let width = WIND_CELLS * GRID;
    quads.push(Quad::rect(at, vec2(width, full), SHADE));
    let left = (wind.clamp(0.0, 1.0) * full / GRID).round() * GRID;
    let colour = match wind {
        w if w >= 1.0 => DIM,
        w if w < 0.2 => RED,
        _ => INK,
    };
    quads.push(Quad::rect(
        at + vec2(0.0, full - left),
        vec2(width, left),
        colour,
    ));
}

fn mix(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let mut out = a;
    for (o, y) in out.iter_mut().zip(b) {
        *o = seed::num::lerp(*o, y, t);
    }
    out
}

/// The readout's lines: each a reading of something that acts on play.
fn readout(
    world: &World,
    player: PersonId,
    person: &gunfight_sim::body::Person,
) -> Vec<(String, [f32; 4])> {
    let health = &person.health;
    let rules = &world.content.people.health;
    let mut lines = Vec::new();
    let warn = |bad: bool| if bad { RED } else { INK };
    lines.push((
        format!("HP {:.0}", health.hp.max(0.0)),
        warn(health.hp < rules.hp * 0.4),
    ));
    let bleeding = health.bleed_hp_s();
    if bleeding > 0.0 {
        let mut s = format!("BLEEDING {bleeding:.1} HP/S");
        if let Some(w) = health.worst() {
            let _ = write!(s, " {}", w.part.name());
        }
        lines.push((s, RED));
    }
    if health.blood_loss() > 0.15 {
        lines.push((format!("SHOCK {:.0}%", 100.0 * health.blood_loss()), RED));
    }
    if bleeding == 0.0 && let Some(part) = health.needs_care() {
        lines.push((format!("MEDKIT: {}", part.name()), BRASS));
    }
    if health.crawling(rules.down_hp) {
        let state = if bleeding > 0.0 {
            "CRAWLING - STOP BLEEDING"
        } else {
            "CRAWLING - RECOVERING"
        };
        lines.push((state.to_owned(), RED));
    } else if health.down {
        lines.push(("DOWN".to_owned(), RED));
    }
    for (name, left) in gunfight_sim::body::health::armour_left(world, player) {
        let line = format!(
            "{} {}",
            name.to_uppercase(),
            if left == 0 {
                "WORN THROUGH".to_owned()
            } else {
                format!("{left} HITS")
            }
        );
        lines.push((line, if left == 0 { RED } else { DIM }));
    }
    let held = items::in_hands(&world.items, player).and_then(|g| world.def(g));
    let loaded = gunfight_sim::weapon::loaded(world, player);
    let mut hands = held.map_or_else(|| "EMPTY HANDS".to_owned(), |d| d.short().to_uppercase());
    if let Some(l) = loaded {
        if let Some(mode) = l.mode {
            let start = hands.len();
            let _ = write!(hands, "  {mode:?}");
            if let Some(tail) = hands.get_mut(start..) {
                tail.make_ascii_uppercase();
            }
        }
        if gunfight_sim::weapon::is_suppressed(world, l.gun) {
            hands.push_str("  SUPP");
        }
        let asm = gunfight_sim::weapon::assembly(world, l.gun);
        if asm.is_some_and(|a| a.has_bipod)
            && person.drop > 0.15
            && person.velocity.length() < 0.2
        {
            hands.push_str("  BIPOD");
        }
        if asm.is_some_and(|a| a.has_laser) {
            hands.push_str("  LASER");
        }
        if l.spare_magazines > 0 {
            let _ = write!(hands, "  {} MAGS", l.spare_magazines);
        } else {
            let _ = write!(hands, "  {} LOOSE", l.spare_rounds);
        }
        if !l.chambered
            && l.magazine.is_some_and(|(n, _)| n > 0)
            && !gunfight_sim::tasks::busy(world, player)
        {
            let key = crate::bindings::shown(crate::bindings::Action::Rack);
            lines.push((format!("NOT CHAMBERED - [{key}] RACK"), BRASS));
        }
        let condition = gunfight_sim::weapon::condition(world, l.gun);
        if condition < 0.7 {
            let key = crate::bindings::shown(crate::bindings::Action::Rack);
            lines.push((format!("FOULED - [{key}] RACK TO CLEAN"), BRASS));
        }
    }
    if person.torch {
        hands.push_str("  TORCH");
    }
    if world.items.iter().any(|(_, item)| {
        matches!(item.place, items::Place::Worn { person: p, .. } if p == player)
            && world
                .content
                .item(item.def)
                .is_some_and(|d| matches!(d.kind, gunfight_sim::content::items::ItemKind::HearingProtection))
    }) {
        hands.push_str("  EAR PRO");
    }
    if held.is_some() {
        let key = crate::bindings::shown(crate::bindings::Action::Throw).to_uppercase();
        hands.push_str(&format!("  [{key}] THROW"));
    }
    lines.push((hands, DIM));
    if let Some(doing) = gunfight_sim::tasks::doing(world, player) {
        let filled = ((doing.progress().clamp(0.0, 1.0) * 10.0).round() as usize).min(10);
        let bar = "##########..........".get(10 - filled..20 - filled).unwrap_or_default();
        lines.push((format!("{} {bar}", doing.task.name().to_uppercase()), INK));
    }
    lines
}

/// The gun in hand's magazine as its rounds (spent places dim), the
/// count beside them with the chambered round a plus, its bottom left at
/// `at`.
fn magazine(quads: &mut Vec<Quad>, world: &World, player: PersonId, at: Vec2) {
    let Some(loaded) = gunfight_sim::weapon::loaded(world, player) else {
        return;
    };
    let chambered = u32::from(loaded.chambered);
    let (held, capacity) = loaded.magazine.unwrap_or((0, 0));
    let capacity = capacity.max(held);
    let size = ROUND * GRID;
    let top = at.y - size.y;
    for k in 0..capacity.min(MOST_ROUNDS) {
        let colour = if k < held {
            BRASS
        } else {
            [0.3, 0.3, 0.3, 0.6]
        };
        block(quads, vec2(at.x + k as f32 * 2.0 * GRID, top), size, colour);
    }
    let count = if chambered > 0 {
        format!("{held}+{chambered}")
    } else {
        held.to_string()
    };
    let right = at.x + capacity.min(MOST_ROUNDS) as f32 * 2.0 * GRID + 3.0 * GRID;
    let colour = if held == 0 && chambered == 0 {
        RED
    } else {
        INK
    };
    words(
        quads,
        vec2(right, at.y - 7.0 * GRID * 2.0),
        2.0,
        colour,
        &count,
    );
}

/// The run's line at the top right: the hostiles left and down, the
/// clock, the seed.
fn run_line(quads: &mut Vec<Quad>, world: &World, [width, _]: [u32; 2]) {
    let l = gunfight_sim::run::line(world);
    let line = if l.rooms == 0 && !gunfight_sim::residents::outbreak(world) {
        format!("PRACTICE  {}  SEED {}", killed::clock(l.clock_s), world.seed)
    } else if l.rooms == 0 {
        let left = gunfight_sim::residents::remaining(world);
        let tally = match left {
            0 => "CITY CLEAR".to_owned(),
            1 => "1 ZOMBIE LEFT".to_owned(),
            n => format!("{n} ZOMBIES LEFT"),
        };
        let full = format!(
            "{}   LIFE {}   {tally}",
            gunfight_sim::atlas::dated(world.steps),
            world.settlement.lives.len()
        );
        // Leave the left half for the session notice on narrow screens.
        if gunfight_draw::text_width(&full, GRID) + MARGIN * GRID <= width as f32 / 2.0 {
            full
        } else {
            tally
        }
    } else {
        format!(
            "ROOM {}/{}  LEFT {}  DOWN {}  {}  SEED {}",
            l.room,
            l.rooms,
            l.left,
            l.down,
            killed::clock(l.clock_s),
            l.seed
        )
    };
    let right = ((width as f32 / GRID).floor() - MARGIN) * GRID;
    words(
        quads,
        vec2(
            right - gunfight_draw::text_width(&line, GRID),
            MARGIN * GRID,
        ),
        1.0,
        INK,
        &line,
    );
}

/// The same ground item that Interact would pick up. When the street
/// offers only a body, point to the one the inventory actually opens.
fn prompt(
    quads: &mut Vec<Quad>,
    world: &World,
    player: PersonId,
    [width, height]: [u32; 2],
    project: &impl Fn(Vec2) -> Vec2,
) {
    use crate::bindings::{Action, shown};
    let street = gunfight_sim::residents::outbreak(world);
    let reach = items::reach(world, player);
    let (at, line, refused) = if let Some(item) = reach.under_hand(world, player) {
        let (Some(def), Some(at)) = (world.def(item), items::ops::position(world, item)) else {
            return;
        };
        let plan = |to| items::plan(world, player, items::Move { item, to });
        let refused = plan(items::To::Stow)
            .err()
            .filter(|_| plan(items::To::Hands).is_err());
        let take = shown(Action::Interact);
        if gunfight_sim::atlas::has_texts(world, item)
            && gunfight_sim::atlas::readable(world, player).first() == Some(&item)
        {
            let map = shown(Action::Map);
            let line = if refused.is_some() {
                format!("{map} READ LAST TEXTS")
            } else {
                format!(
                    "{map} READ TEXTS   {take} TAKE {}",
                    def.short().to_uppercase()
                )
            };
            (at, line, false)
        } else {
            let mut line = format!("{take}  PICK UP {}", def.name.to_uppercase());
            if let Some(why) = refused {
                // Where room is made: the kit screen, by its key.
                let kit = shown(Action::Inventory);
                line.push_str(&format!(": {}. {kit}: MAKE ROOM IN THE KIT", why.reason().to_uppercase()));
            }
            (at, line, refused.is_some())
        }
    } else if let Some(&owner) = reach.fixtures.first()
        && let Some(def) = world.def(owner)
        && let Some(me) = world.people.get(player)
    {
        (me.at, format!("{}  SEARCH {}", shown(Action::Inventory), def.name.to_uppercase()), false)
    } else if street
        && world
            .people
            .iter()
            .any(|(id, _)| id != player && !world.up(id))
    {
        let Some(person) = gunfight_draw::inventory::body_to_search(world, &reach)
            .and_then(|body| world.people.get(body))
        else {
            return;
        };
        (
            person.at,
            format!("{}  SEARCH BODY", shown(Action::Inventory)),
            false,
        )
    } else {
        return;
    };
    let amber = [1.0, 0.68, 0.16, 1.0];
    let colour = if refused {
        DIM
    } else if street {
        amber
    } else {
        INK
    };
    let scale = if gunfight_draw::text_width(&line, GRID) + 16.0 > width as f32 {
        0.5
    } else {
        1.0
    };
    let w = gunfight_draw::text_width(&line, GRID * scale);
    let label = snap(vec2((width as f32 - w) / 2.0, height as f32 * 0.7));
    if street {
        // A small downward tab keeps the object itself uncovered.
        let tip = snap(project(at.truncate())) - vec2(0., 5. * GRID);
        for i in 0..4 {
            let r = i as f32 * GRID;
            block(
                quads,
                tip - Vec2::splat(r),
                vec2(2. * r + GRID, GRID),
                colour,
            );
        }
        quads.push(Quad::rect(
            label - vec2(8., 4.),
            vec2(w + 16., LINE * scale + 8.),
            [0.01, 0.015, 0.02, 0.88],
        ));
    }
    words(quads, label, scale, colour, &line);
}

/// The slots, a column at the bottom right, clear of the panel at the
/// left whatever the names: the weapon slots 1-3 and the quick slots 4-0,
/// a line each, its key before what it holds (the gun's short name, or the
/// kind's and how many are carried); the slot in hand lit.
fn slots(quads: &mut Vec<Quad>, world: &World, player: PersonId, [width, height]: [u32; 2]) {
    let Some(kept) = world.hands.get(player) else {
        return;
    };
    let in_hand = items::in_hands(&world.items, player);
    let short =
        |def: gunfight_sim::DefId| world.content.item(def).map(|d| d.short().to_uppercase());
    let mut rows: Vec<(String, bool)> = Vec::new();
    for (k, gun) in kept.weapons.iter().enumerate() {
        let Some(gun) = *gun else { continue };
        let name = world
            .items
            .get(gun)
            .and_then(|i| short(i.def))
            .unwrap_or_default();
        rows.push((format!("{} {name}", k + 1), in_hand == Some(gun)));
    }
    for (k, def) in kept.quick.iter().enumerate() {
        let Some(def) = *def else { continue };
        let name = short(def).unwrap_or_default();
        let count = items::stowed(&world.items, player)
            .filter(|(_, i)| i.def == def)
            .count();
        let held = in_hand
            .and_then(|g| world.items.get(g))
            .is_some_and(|i| i.def == def);
        rows.push((format!("{} {name} {count}", (k + 4) % 10), held));
    }
    let widest = rows
        .iter()
        .map(|(r, _)| gunfight_draw::text_width(r, GRID))
        .fold(0.0, f32::max);
    let left = snap(vec2(
        ((width as f32 / GRID).floor() - MARGIN) * GRID - widest,
        0.0,
    ))
    .x;
    let bottom = ((height as f32 / GRID).floor() - MARGIN) * GRID + 2.0 * GRID;
    let top = bottom - rows.len() as f32 * LINE;
    for (i, (row, lit)) in rows.iter().enumerate() {
        words(
            quads,
            vec2(left, top + i as f32 * LINE),
            1.0,
            if *lit { INK } else { DIM },
            row,
        );
    }
}

/// Four arms round `at` (`open` grid cells off it) and a dot at it, each
/// over a shadow a cell down and right so it reads on any ground.
fn crosshair(quads: &mut Vec<Quad>, at: Vec2, open: f32) {
    let (arm, gap) = (ARM * GRID, open.floor() * GRID);
    let bits = [
        (vec2(-gap - arm, 0.0), vec2(arm, GRID)),
        (vec2(gap + GRID, 0.0), vec2(arm, GRID)),
        (vec2(0.0, -gap - arm), vec2(GRID, arm)),
        (vec2(0.0, gap + GRID), vec2(GRID, arm)),
        (Vec2::ZERO, Vec2::splat(GRID)),
    ];
    for (colour, shift) in [(SHADE, Vec2::splat(GRID)), (INK, Vec2::ZERO)] {
        for (off, size) in bits {
            quads.push(Quad::rect(at + off + shift, size, colour));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn street_pickup_cue_follows_the_interaction_reach() {
        let data = std::path::Path::new(crate::ASSETS).join("data");
        let content = std::sync::Arc::new(gunfight_sim::Content::load(&data).unwrap());
        let mut world = gunfight_sim::map::town(content, 12, 1).unwrap();
        let player = world.player.unwrap();
        let def = world.content.item_id(gunfight_sim::atlas::SHEET).unwrap();
        let origin = world.me().unwrap().at;
        let item = world
            .items
            .insert(items::Item::new(def, items::Place::Ground(origin)));
        let centre = vec2(480., 300.);
        let project = |p| centre + (p - origin.truncate()) * 64.;
        for fraction in [0.9, 1.1] {
            let at = origin + glam::Vec3::X * (fraction * items::ops::REACH_M);
            world.items.get_mut(item).unwrap().place = items::Place::Ground(at);
            world.people.get_mut(player).unwrap().intent.aim = at.truncate();
            let mut quads = Vec::new();
            prompt(&mut quads, &world, player, [960, 600], &project);
            let selected = items::under_hand(&world, player) == Some(item);
            assert_eq!(selected, fraction < 1.);
            let point = project(at.truncate());
            assert_eq!(
                quads
                    .iter()
                    .any(|q| q.text.is_none() && q.at.distance(point) < 24.),
                selected
            );
        }
    }

    #[test]
    fn exit_bearing_follows_world_axes_at_any_distance() {
        for distance in [1.0, 100.0] {
            assert_eq!(bearing(Vec2::Y * distance), "N");
            assert_eq!(bearing(-Vec2::Y * distance), "S");
            assert_eq!(bearing(Vec2::X * distance), "E");
            assert_eq!(bearing(-Vec2::X * distance), "W");
            assert_eq!(bearing(vec2(-distance, distance)), "NW");
        }
    }

    #[test]
    fn weapon_status_tags_reflect_bipod_laser_and_ear_pro() {
        let data = std::path::Path::new(crate::ASSETS).join("data");
        let content = std::sync::Arc::new(gunfight_sim::Content::load(&data).unwrap());
        let mut world = gunfight_sim::map::world(content.clone(), 6, Some("open")).unwrap();
        let player = world.player.unwrap();
        if let Some(old) = items::in_hands(&world.items, player) {
            world.items.remove(old);
        }
        let bipod = content.item_id("attach.bipod").expect("bipod");
        let laser = content.item_id("attach.laser").expect("laser");
        let ear = content.item_id("utility.ear_pro").expect("ear_pro");
        let (rifle_def, rail_bot, rail_side) = content
            .items()
            .find_map(|(id, d)| {
                let w = d.weapon()?;
                let rb = w.sockets.iter().position(|s| s.interface == "rail_bottom")?;
                let rs = w.sockets.iter().position(|s| s.interface == "rail_top")?;
                Some((id, rb as u16, rs as u16))
            })
            .expect("railed rifle");
        let rifle = world
            .items
            .insert(items::Item::new(rifle_def, items::Place::Hands(player)));
        world.items.insert(items::Item::new(
            bipod,
            items::Place::Mounted { parent: rifle, slot: rail_bot },
        ));
        world.items.insert(items::Item::new(
            laser,
            items::Place::Mounted { parent: rifle, slot: rail_side },
        ));
        gunfight_sim::weapon::reassemble(&mut world, rifle);
        world.items.insert(items::Item::new(
            ear,
            items::Place::Worn {
                person: player,
                on: items::Wear::Dressed,
            },
        ));
        let standing = readout(&world, player, world.people.get(player).unwrap());
        let line_stand = standing.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>().join(" ");
        assert!(line_stand.contains("LASER"), "expected LASER tag: {line_stand}");
        assert!(line_stand.contains("EAR PRO"), "expected EAR PRO tag: {line_stand}");
        assert!(!line_stand.contains("BIPOD"), "standing bipod should not show braced: {line_stand}");
        world.people.get_mut(player).unwrap().drop = 0.45;
        let crouched = readout(&world, player, world.people.get(player).unwrap());
        let line_crouch = crouched.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>().join(" ");
        assert!(line_crouch.contains("BIPOD"), "crouched stationary bipod should show BIPOD: {line_crouch}");
    }
}
