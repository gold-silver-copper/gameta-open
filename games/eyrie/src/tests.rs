//! The claims, tested: the flight model against species references and
//! against energy, the mind against held-out flights, the game through its
//! own input path.

use crate::aces::{self, Aces, Sample, Shadow};
use crate::ai::{self, ACE_LAYOUT, Intent, Tactic};
use crate::assist::AimMode;
use crate::brain::Brain;
use crate::camera::Chase;
use crate::campaign::{self, Support};
use crate::chip::Audio;
use crate::flight::{Bird, Controls, STEP};
use crate::game::{Click, Game, Item, MENU, Mode, Progress, Purpose, Screen};
use crate::layer::Layer;
use crate::mind::{HORIZON, LAYOUT, Mind, Sight};
use crate::scene::Loose;
use crate::sortie::{ENEMY_TEAM, Event, GRIP_SPEED, Goal, NEUTRAL_TEAM, Outcome, Role, Sortie};
use crate::species::{ALL, CROW, GOLDEN_EAGLE, GULL, PEREGRINE, PIGEON, RAVEN, SKUA, TAWNY_OWL};
use crate::world::{G, RHO, World};
use glam::{Vec3, vec3};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use window::{Button, Capture, Headless, KeyCode, MouseButton};

/// `check` on each of `seeds`, on the process's share of the cores, for a
/// promise across many worlds or draws, not one: prints what each seed
/// gave and returns the seeds that failed, each with why, in the order
/// given. A seed whose check panics fails the test (it is never dropped
/// from the promise).
fn on_seeds(
    seeds: &[u64],
    check: impl Fn(u64) -> Result<String, String> + Sync,
) -> Vec<(u64, String)> {
    work::par_map(seeds, &work::Budget::process(), |&s| check(s))
        .into_iter()
        .zip(seeds)
        .filter_map(|(made, &s)| {
            match made.unwrap_or_else(|_| panic!("seed {s}: the check panicked")) {
                Ok(what) => {
                    println!("seed {s}: {what}");
                    None
                }
                Err(why) => {
                    println!("seed {s} FAILED: {why}");
                    Some((s, why))
                }
            }
        })
        .collect()
}

/// A promise's failures, each by its seed with why, against its exact list
/// of known defects: an error naming every failure the list does not hold,
/// and every listed seed that no longer fails (it is mended: take it off
/// the list, which only shrinks).
fn against_list(failed: &[(u64, String)], listed: &[u64]) -> Result<(), String> {
    let mut wrong: Vec<String> = failed
        .iter()
        .filter(|(s, _)| !listed.contains(s))
        .map(|(s, why)| format!("not listed: seed {s}: {why}"))
        .collect();
    wrong.extend(
        listed
            .iter()
            .filter(|s| !failed.iter().any(|(f, _)| f == *s))
            .map(|s| format!("listed seed {s} holds now: take it off the list")),
    );
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("\n"))
    }
}

/// Ok, or `why` as the failure.
fn ensure(holds: bool, why: impl FnOnce() -> String) -> Result<(), String> {
    if holds { Ok(()) } else { Err(why()) }
}

/// What the player holds for a while in a test: keys held throughout, keys
/// pressed at its start (and held), and the mouse moved once.
#[derive(Clone, Default)]
struct Keys {
    held: Vec<KeyCode>,
    pressed: Vec<KeyCode>,
    mouse_dx: f32,
    mouse_dy: f32,
}

impl Keys {
    fn with_held(mut self, k: KeyCode) -> Keys {
        self.held.push(k);
        self
    }

    fn with_pressed(mut self, k: KeyCode) -> Keys {
        self.pressed.push(k);
        self
    }

    fn with_mouse(mut self, dx: f32, dy: f32) -> Keys {
        self.mouse_dx = dx;
        self.mouse_dy = dy;
        self
    }
}

/// eyrie on window's headless runner, out of sight while it runs (frames
/// update the game and draw nothing) and shown for a frame when a test
/// wants the picture.
struct Sim(Headless<Game>);

impl Sim {
    fn new(game: Game, w: usize, h: usize) -> Sim {
        let config = window::Config {
            size: [w as f64, h as f64],
            ..crate::config()
        };
        match Headless::new(&config, game) {
            Ok(mut h) => {
                h.hide(true);
                Sim(h)
            }
            Err(e) => panic!("{e}"),
        }
    }

    fn game_mut(&mut self) -> &mut Game {
        self.0.game_mut()
    }

    /// Holds `keys` for `seconds` at 60 frames a second. A key held before
    /// and still held is not pressed again; a key in `pressed` is.
    fn advance(&mut self, seconds: f32, keys: &Keys) {
        let want: Vec<Button> = keys
            .held
            .iter()
            .chain(&keys.pressed)
            .map(|k| Button::Key(*k))
            .collect();
        let was: Vec<Button> = self.0.peek().held_all().copied().collect();
        self.0.input(|i| {
            for b in &was {
                if !want.contains(b) || matches!(b, Button::Key(k) if keys.pressed.contains(k)) {
                    i.release(*b);
                }
            }
            for b in &want {
                i.press(*b);
            }
            i.look = [keys.mouse_dx, keys.mouse_dy];
        });
        for _ in 0..(seconds * 60.0).ceil().max(1.0) as u32 {
            if let Err(e) = self.0.frame(Duration::from_secs_f64(1.0 / 60.0)) {
                panic!("{e}");
            }
        }
    }

    /// Draws a frame (the game moves on by no time) and returns it.
    fn render(&mut self) -> &Layer {
        self.0.hide(false);
        if let Err(e) = self.0.frame(Duration::ZERO) {
            panic!("{e}");
        }
        self.0.hide(true);
        self.0.game().picture()
    }
}

fn fresh_dir(name: &str) -> PathBuf {
    let base = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let dir = base.join("eyrie-tests").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn energy(b: &Bird) -> f32 {
    b.pos.y + b.vel.dot(b.vel) / (2.0 * G)
}

fn high(sp: crate::species::Species, speed: f32) -> Bird {
    let mut b = Bird::new(sp, vec3(0.0, 3000.0, 0.0), 0.0, speed);
    b.no_ground = true;
    b
}

/// Glide at the best-glide lift coefficient in still air: the measured speed
/// and glide ratio must match each species' reference within 5%.
#[test]
fn glide_polars_match_the_species() {
    let world = World::still(1);
    for sp in ALL {
        let polar = sp.polar();
        let mut b = high(sp, sp.v_best);
        for _ in 0..(40.0 / STEP) as usize {
            let q = 0.5 * RHO * b.tele.airspeed.max(1.0).powi(2);
            let n = polar.cl_best * q * sp.area / polar.weight;
            b.ctrl = Controls {
                load: Some(n),
                ..Controls::default()
            };
            b.step(&world, STEP);
        }
        let v = b.vel.length();
        let ld = b.vel.x.hypot(b.vel.z) / -b.vel.y;
        println!(
            "{:18} v {:5.2} (ref {:5.2})  L/D {:5.2} (ref {:5.2})  sink {:.2} m/s",
            sp.name, v, sp.v_best, ld, sp.ld, -b.vel.y
        );
        assert!((v / sp.v_best - 1.0).abs() < 0.05, "{} speed {v}", sp.name);
        assert!((ld / sp.ld - 1.0).abs() < 0.05, "{} L/D {ld}", sp.name);
    }
}

/// A full tuck from slow flight: the peregrine reaches 80-95 m/s (290-340
/// km/h) by physics alone, spends at least v^2/2g of height getting there,
/// and the open-winged bird does not get close.
#[test]
fn a_tucked_peregrine_stoops_past_80_ms_and_pays_for_it() {
    let world = World::still(1);
    let dive = |tuck: f32| {
        let mut b = high(PEREGRINE, 12.0);
        b.ctrl = Controls {
            pull: -1.0,
            ..Controls::default()
        };
        b.fly(&world, 2.0);
        b.ctrl = Controls {
            tuck,
            load: Some(0.0),
            ..Controls::default()
        };
        let start = b.pos.y;
        let mut top = (0.0f32, 0.0f32);
        for _ in 0..(30.0 / STEP) as usize {
            b.step(&world, STEP);
            if b.vel.length() > top.0 {
                top = (b.vel.length(), start - b.pos.y);
            }
        }
        top
    };
    let (tucked, spent) = dive(1.0);
    let (open, _) = dive(0.0);
    println!("stoop: tucked {tucked:.1} m/s after {spent:.0} m; spread {open:.1} m/s");
    assert!(tucked > 80.0 && tucked < 95.0, "{tucked}");
    assert!(
        spent > tucked * tucked / (2.0 * G),
        "free speed: {spent} m for {tucked} m/s"
    );
    assert!(
        open < tucked * 0.75,
        "the tuck did nothing: {open} vs {tucked}"
    );
}

/// Energy: with drag off, an unpowered bird keeps its energy even in a
/// sustained hard pull, measured in metres against its speed energy, not
/// against 3 km of start height. 3 W of free thrust (12% of the peregrine's
/// sustained power, 12 m in 30 s) must not fit under the limit. With drag on,
/// energy falls, and a turn costs induced drag.
#[test]
fn energy_is_conserved_without_drag_and_spent_with_it() {
    let world = World::still(1);
    let drift = |load: f32| {
        let mut b = high(PEREGRINE, 28.0);
        b.no_drag = true;
        let e0 = energy(&b);
        for i in 0..(30.0 / STEP) as usize {
            let t = i as f32 * STEP;
            b.ctrl = Controls {
                load: Some(load),
                bank: (t * 0.4).sin().signum(),
                ..Controls::default()
            };
            b.step(&world, STEP);
        }
        energy(&b) - e0
    };
    let (gentle, hard, harder) = (drift(2.0), drift(4.0), drift(6.0));
    let mut b = high(PEREGRINE, 20.0);
    let e0 = energy(&b);
    for i in 0..(30.0 / STEP) as usize {
        let t = i as f32 * STEP;
        b.ctrl = Controls {
            bank: (t * 0.4).sin().signum(),
            pull: 0.3 * (t * 0.7).sin(),
            ..Controls::default()
        };
        b.step(&world, STEP);
    }
    let real = energy(&b) - e0;
    let drag = |load: f32, no_induced: bool| {
        let mut b = high(PEREGRINE, 20.0);
        b.no_induced = no_induced;
        b.ctrl = Controls {
            load: Some(load),
            bank: if load > 1.5 { 1.047 } else { 0.0 },
            ..Controls::default()
        };
        b.fly(&world, 0.3);
        b.tele.drag / (b.tele.airspeed * b.tele.airspeed)
    };
    let (level, turn) = (drag(1.0, false), drag(2.0, false));
    let (level_x, turn_x) = (drag(1.0, true), drag(2.0, true));
    println!(
        "energy over 30 s, no drag, metres: 2 g {gentle:+.2}, 4 g {hard:+.2}, 6 g {harder:+.2}; with drag {real:+.1}; drag/v^2 level {level:.5} vs 2 g {turn:.5}"
    );
    for d in [gentle, hard, harder] {
        assert!(d.abs() < 3.0, "energy drifted {d} m without drag");
    }
    assert!(real < -30.0, "drag did not spend energy: {real}");
    assert!(turn > level * 1.3, "turning was free");
    assert!(
        (turn_x / level_x - 1.0).abs() < 0.05,
        "a turn cost drag without induced drag"
    );
}

/// The wing really reaches its declared lift: the slowest assisted level
/// flight is within the controller's 10% margin of the published stall speed,
/// and the peak coefficient is the declared one.
#[test]
fn stall_speed_matches_the_field_guide() {
    let world = World::still(1);
    for sp in ALL {
        let (_, _, cl_max, slope, stall) = crate::flight::wing_shape(&sp, 0.0, 0.0);
        let peak = (0..300)
            .map(|i| crate::flight::lift_curve(stall - 0.3 + i as f32 * 0.002, slope, stall).0)
            .fold(0.0, f32::max);
        // Slowest speed at which the full stick still holds 1 g.
        let mut slowest = f32::MAX;
        for k in 0..60 {
            let v = sp.polar().v_stall * (0.95 + k as f32 * 0.01);
            let mut b = high(sp, v);
            b.ctrl = Controls {
                load: Some(1.0),
                ..Controls::default()
            };
            b.fly(&world, 0.5);
            if b.tele.load > 0.985 {
                slowest = b.tele.airspeed;
                break;
            }
        }
        let ratio = slowest / sp.polar().v_stall;
        println!(
            "{:18} peak CL {peak:.3} (declared {:.2}), slowest 1 g {slowest:.2} vs stall {:.2} ({ratio:.3})",
            sp.name,
            sp.cl_max,
            sp.polar().v_stall
        );
        assert!(
            (peak / cl_max - 1.0).abs() < 0.02,
            "{} peak {peak}",
            sp.name
        );
        assert!(ratio < 1.09, "{} stalls too early: {ratio}", sp.name);
    }
}

/// The tail is a lifting surface: spread it at low speed and it adds both
/// lift and drag; and the wing's lift falls short by that much.
#[test]
fn the_tail_lifts_and_drags() {
    let world = World::still(1);
    let fly = |brake: f32| {
        let mut b = high(GOLDEN_EAGLE, 10.5);
        b.ctrl = Controls {
            load: Some(1.0),
            brake,
            ..Controls::default()
        };
        b.fly(&world, 0.25);
        // The wing eases off by what the tail carries, and the sum still holds 1 g.
        assert!((b.tele.load - 1.0).abs() < 0.08, "load {}", b.tele.load);
        (b.tele.tail, b.tele.drag)
    };
    let (open, furled) = (fly(1.0), fly(0.0));
    println!(
        "eagle at 10 m/s: tail lift {:.2} N furled, {:.2} N spread; drag {:.2} vs {:.2}",
        furled.0, open.0, furled.1, open.1
    );
    assert!(open.0 > furled.0 + 1.0 && open.1 > furled.1 * 1.1);
}

/// Tuck lowers drag and the lift the wing can make; bank raises the load
/// of a level turn to 1/cos(bank); stall follows angle of attack, at any speed.
#[test]
fn tuck_bank_and_stall_do_what_the_equations_say() {
    let world = World::still(1);
    // Tuck: same speed, level-ish: less drag, less maximum lift.
    let drag_at = |tuck: f32| {
        let mut b = high(PEREGRINE, 50.0);
        b.ctrl = Controls {
            tuck,
            load: Some(0.3),
            ..Controls::default()
        };
        b.fly(&world, 0.6);
        b.tele.drag / (b.tele.airspeed * b.tele.airspeed)
    };
    let (open, tucked) = (drag_at(0.0), drag_at(1.0));
    let (_, _, cl_open, ..) = crate::flight::wing_shape(&PEREGRINE, 0.0, 0.0);
    let (_, _, cl_tuck, ..) = crate::flight::wing_shape(&PEREGRINE, 1.0, 0.0);
    println!(
        "drag/v^2 diving at 50 m/s: open {open:.6}, tucked {tucked:.6}; max CL {cl_open:.2} vs {cl_tuck:.2}"
    );
    assert!(tucked < open * 0.7 && cl_tuck < cl_open);

    // Bank: hold 60 degrees with the controller holding the path level.
    let mut b = high(RAVEN, 18.0);
    b.ctrl = Controls {
        bank: 60f32.to_radians(),
        ..Controls::default()
    };
    b.fly(&world, 3.0);
    let load = b.tele.load;
    println!(
        "60 degree bank: load {load:.2} g (ideal 2.0), bank {:.1}",
        b.bank().to_degrees()
    );
    assert!((load - 2.0).abs() < 0.2, "{load}");

    // Stall: a flare past the stall angle at 14 m/s, more than twice the
    // 1 g stall speed, separates the flow: stall is angle of attack, not
    // speed. The assisted hard pull at the same speed keeps a margin.
    let stalled = |brake: f32| {
        let mut b = high(CROW, 14.0);
        b.ctrl = Controls {
            pull: 1.0,
            brake,
            ..Controls::default()
        };
        let mut worst = 0.0f32;
        for _ in 0..(0.5 / STEP) as usize {
            b.step(&world, STEP);
            worst = worst.max(b.tele.panels.iter().map(|p| p.stalled).fold(0.0, f32::max));
        }
        worst
    };
    let (flare, pull) = (stalled(1.0), stalled(0.0));
    println!("separation: flare {flare:.2}, hard pull {pull:.2}");
    assert!(flare > 0.5 && pull < 0.3);
}

/// Known defect: the worlds of 1-32 whose strongest lively thermal does not
/// lift a red kite circling in it for 40 s (it climbs under 15 m, and in 9
/// and 20 sinks), though the same circle in still air sinks as it should.
/// Main (34af9f93c), the same test: the same 6 of 32 worlds.
const SINKING_THERMALS: [u64; 6] = [5, 9, 15, 20, 21, 32];

/// The air is lift you can use, in every world of `worlds`: circling in its
/// strongest lively thermal climbs where the same circle in still air
/// sinks (but in those of them in [`SINKING_THERMALS`], exactly), and the
/// windward face of the ridge rises.
fn the_air_lifts(worlds: &[u64]) {
    let sinking = on_seeds(worlds, thermal_lifts);
    let ridges = on_seeds(worlds, ridge_lifts);
    assert!(ridges.is_empty(), "no lift on the ridge face: {ridges:?}");
    let listed: Vec<u64> = SINKING_THERMALS
        .into_iter()
        .filter(|s| worlds.contains(s))
        .collect();
    if let Err(e) = against_list(&sinking, &listed) {
        panic!("{e}");
    }
}

/// Worlds 1 and 2, and every world of the known defect (each is looked
/// at on every change).
#[test]
fn thermals_and_ridges_lift_a_gliding_bird() {
    let worlds: Vec<u64> = [1, 2].into_iter().chain(SINKING_THERMALS).collect();
    the_air_lifts(&worlds);
}

/// The windward face of the ridge rises, in world `seed`.
fn ridge_lifts(seed: u64) -> Result<String, String> {
    let world = World::new(seed, 1);
    let face = world.ridge_face(world.mouth().x - 900.0);
    let up = world.air(vec3(face.x, face.y - 40.0, face.z)).y;
    let what = format!("air on the ridge face {up:+.2} m/s");
    ensure(up > 0.3, || what.clone())?;
    Ok(what)
}

/// Circling in world `seed`'s strongest lively thermal climbs, and the same
/// circle in still air sinks.
fn thermal_lifts(seed: u64) -> Result<String, String> {
    let world = World::new(seed, 1);
    let t = world
        .thermals
        .iter()
        .filter(|t| t.vigour() > 0.6)
        .max_by(|a, b| a.strength().total_cmp(&b.strength()))
        .copied()
        .ok_or("no thermal")?;
    let circle = |world: &World| {
        let mut w = World::new(seed, 1);
        w.thermals = world.thermals.clone();
        if world.calm {
            w = World::still(seed);
        }
        let ground = w.surface(t.x, t.z);
        let start = vec3(t.x + 30.0, ground + 250.0, t.z);
        let mut b = Bird::new(crate::species::RED_KITE, start, 0.0, 10.0);
        let y0 = b.pos.y;
        for _ in 0..(40.0 / STEP) as usize {
            let (cx, cz) = t.centre_at(b.pos.y, w.wind);
            let rel = vec3(b.pos.x - cx, 0.0, b.pos.z - cz);
            let tangent = Vec3::Y.cross(rel.normalize_or_zero());
            let dir = (tangent
                + rel.normalize_or_zero() * ((30.0 - rel.length()) / 30.0).clamp(-1.0, 1.0))
            .normalize_or_zero();
            let (bank, n) = b.steer(dir, 1.2);
            b.ctrl = Controls {
                bank,
                load: Some(n),
                ..Controls::default()
            };
            b.step(&w, STEP);
            w.time += STEP;
        }
        b.pos.y - y0
    };
    let lifted = circle(&world);
    let calm = circle(&World::still(seed));
    let what = format!(
        "40 s circling: in the thermal {lifted:+.0} m, in still air {calm:+.0} m (peak {:.1} m/s)",
        t.strength()
    );
    ensure(lifted > 15.0 && calm < -10.0, || what.clone())?;
    Ok(what)
}

/// A scripted pilot with a habit: S-turns and pull-ups, every few seconds.
fn habit(s: &mut Sortie, mind: &mut Mind, seconds: f32, phase: f32) {
    let start = s.player().map(|p| p.bird.pos.y).unwrap_or(0.0);
    for i in 0..(seconds * 60.0) as usize {
        let t = i as f32 / 60.0 + phase;
        let y = s.player().map(|p| p.bird.pos.y).unwrap_or(0.0);
        let side = if (t / 3.0).floor() as i64 % 2 == 0 {
            1.0
        } else {
            -1.0
        };
        let c = Controls {
            bank: 0.9 * side,
            pull: if (t % 3.0) < 0.6 { 0.8 } else { 0.0 },
            flap: if y < start { 1.0 } else { 0.0 },
            ..Controls::default()
        };
        s.update(1.0 / 60.0, c, mind);
    }
}

fn free(seed: u64) -> Sortie {
    let mut s = campaign::free_flight(World::new(seed, 1), RAVEN, seed);
    s.actors.truncate(1);
    s.flock = None;
    s.always_watched = true;
    s
}

/// The rivals' mind learns how you fly, for every mind of seeds 1-4:
/// trained on one flight, frozen, and scored on a held-out flight in another
/// world, it predicts the habit far better than the straight line and better
/// than an untrained mind of the same seed, and a reloaded save guesses the
/// same.
#[test]
fn the_rivals_learn_how_you_fly() {
    let minds: Vec<u64> = (1..=4).collect();
    let failed = on_seeds(&minds, learns_how_you_fly);
    assert!(failed.is_empty(), "did not learn: {failed:?}");
}

/// [`the_rivals_learn_how_you_fly`] for the mind of `seed`, trained in
/// world `20 + seed` and scored in world `98 + seed`.
fn learns_how_you_fly(seed: u64) -> Result<String, String> {
    let mut mind = Mind::new(seed);
    let mut s = free(20 + seed);
    habit(&mut s, &mut mind, 150.0, 0.0);
    let score = |mind: &mut Mind| {
        mind.learning = false;
        mind.begin();
        mind.restart_scores();
        let mut s = free(98 + seed);
        habit(&mut s, mind, 60.0, 1.3);
        (mind.err_mind, mind.err_line)
    };
    let (trained, line) = score(&mut mind);
    let (fresh, _) = score(&mut Mind::new(seed));
    // And through a save: the reloaded mind gives the same guesses.
    let reloaded = Mind::from_text(&mind.to_text(), seed);
    let same = reloaded
        .map(|r| r.brain.think(&[0.3; 17]) == mind.brain.think(&[0.3; 17]))
        .unwrap_or(false);
    let what = format!(
        "held out: trained miss {trained:.2} m, untrained {fresh:.2} m, straight line {line:.2} m; reload same {same}"
    );
    ensure(trained < 0.75 * line, || {
        format!("no better than a straight line: {what}")
    })?;
    ensure(trained < 0.8 * fresh, || {
        format!("no better than untrained: {what}")
    })?;
    ensure(same, || format!("the reload guesses differently: {what}"))?;
    Ok(what)
}

/// A sortie can be lost, and won with the rival fighting back, in every
/// world of 1-4 (each with a mind of its seed): the crow's dogfight won,
/// the idle pirate's sortie lost, the rings lesson won.
#[test]
fn sorties_can_be_won_and_lost() {
    let worlds: Vec<u64> = (1..=4).collect();
    let failed = on_seeds(&worlds, won_and_lost);
    assert!(failed.is_empty(), "not won and lost: {failed:?}");
}

/// [`sorties_can_be_won_and_lost`] in world `seed`.
fn won_and_lost(seed: u64) -> Result<String, String> {
    // Won: a crow that turns hard and presses back drives off a peregrine.
    let mut mind = Mind::new(seed);
    let mut s = campaign::dogfight(World::new(seed, 1), CROW, PEREGRINE, seed);
    for _ in 0..(300 * 60) {
        let c = s.autopilot();
        s.update(1.0 / 60.0, c, &mut mind);
        if s.outcome != Outcome::Running {
            break;
        }
    }
    let mut what = format!(
        "dogfight: {:?} at {:.0} s, strikes {} passes",
        s.outcome, s.time, s.stats.strikes
    );
    ensure(s.outcome == Outcome::Won, || what.clone())?;

    // Lost: a skua that never chases lets the gull get away with the fish.
    let specs = campaign::sorties(campaign::Faction::Salt);
    let spec = specs.first().ok_or("no Salt sorties")?;
    let mut s = campaign::build(
        spec,
        World::new(seed, spec.season),
        SKUA,
        seed,
        Support::default(),
    );
    for _ in 0..(330 * 60) {
        s.update(
            1.0 / 60.0,
            Controls {
                flap: 0.5,
                ..Controls::default()
            },
            &mut mind,
        );
        if s.outcome != Outcome::Running {
            break;
        }
    }
    what += &format!("; idle pirate: {:?} at {:.0} s", s.outcome, s.time);
    ensure(matches!(s.outcome, Outcome::Lost(_)), || what.clone())?;

    // Won: the first lesson, flying through the rings.
    let mut s = campaign::lesson(0, World::new(seed, 1), GOLDEN_EAGLE);
    for _ in 0..(200 * 60) {
        let (p, ring) = match (&s.goal, s.player()) {
            (Goal::Rings(r), Some(p)) => (p.bird.clone(), r.get(s.ring).map(|r| r.pos)),
            _ => break,
        };
        let Some(ring) = ring else { break };
        let (bank, n) = p.steer((ring - p.pos).normalize_or_zero(), 1.5);
        let c = Controls {
            bank,
            load: Some(n),
            flap: if p.pos.y < ring.y + 3.0 { 1.0 } else { 0.0 },
            ..Controls::default()
        };
        s.update(1.0 / 60.0, c, &mut mind);
        if s.outcome != Outcome::Running {
            break;
        }
    }
    what += &format!("; rings: {:?}, {} rings", s.outcome, s.ring);
    ensure(s.outcome == Outcome::Won, || what.clone())?;
    Ok(what)
}

fn new_game(dir: PathBuf, w: usize, h: usize) -> Sim {
    Sim::new(
        Game::new("test coast".to_string(), Some(dir), Audio::silent()),
        w,
        h,
    )
}

fn press(h: &mut Sim, code: KeyCode) {
    h.advance(1.0 / 60.0, &Keys::default().with_pressed(code));
    h.advance(1.0 / 60.0, &Keys::default());
}

/// Opens `item` from a menu just opened (its cursor starts on the first
/// entry) by the keys a player would press. Tests name the entry, not its
/// place, so a new entry can't quietly change what they open.
fn choose(h: &mut Sim, item: Item) {
    let Some(at) = MENU.iter().position(|i| *i == item) else {
        panic!("{item:?} is not on the menu");
    };
    for _ in 0..at {
        press(h, KeyCode::ArrowDown);
    }
    press(h, KeyCode::Enter);
}

fn player_pos(h: &mut Sim) -> Option<Vec3> {
    h.game_mut()
        .play_mut()
        .and_then(|p| p.sortie.player().map(|a| a.bird.pos))
}

/// The same prompt and the same input fly the same flight.
#[test]
fn the_same_prompt_and_input_give_the_same_flight() {
    let run = || {
        let mut h = new_game(fresh_dir("determinism"), 480, 270);
        press(&mut h, KeyCode::Space);
        choose(&mut h, Item::Free);
        assert!(matches!(
            h.game_mut().screen,
            Screen::Pick {
                purpose: Purpose::Free,
                ..
            }
        ));
        press(&mut h, KeyCode::Enter);
        h.advance(
            4.0,
            &Keys::default()
                .with_held(KeyCode::KeyA)
                .with_held(KeyCode::Space),
        );
        h.advance(
            4.0,
            &Keys::default()
                .with_held(KeyCode::ShiftLeft)
                .with_held(KeyCode::KeyW),
        );
        player_pos(&mut h)
    };
    let (a, b) = (run(), run());
    println!("{a:?} {b:?}");
    assert!(a.is_some() && a == b);
}

/// Damaged saves load as a fresh mind and fresh progress, through the
/// game's own load path. The good save has a sample count no fresh mind has,
/// so "loaded" and "reset" can be told apart, and the bad layouts keep the
/// weight counts divisible so only the layout check can reject them.
#[test]
fn damaged_saves_load_fresh() {
    let mut trained = Mind::new(3);
    trained.samples = 99;
    let good = trained.to_text();
    assert!(Mind::from_text(&good, 3).is_some_and(|m| m.samples == 99));
    let layers: Vec<String> = Brain::scaled(&LAYOUT, 1, 0.1)
        .to_text()
        .lines()
        .map(str::to_string)
        .collect();
    let hd = |text: &str| format!("eyrie-mind 1\nhunts 1\nsamples 99\nerror 1 1\n{text}\n");
    let wrong_join = layers.join("\n").replacen("\n20 ", "\n19 ", 1);
    let bad_minds = [
        String::new(),
        "garbage".to_string(),
        good.replacen("eyrie-mind 1", "eyrie-mind 9", 1),
        good.chars().take(good.len() / 2).collect(),
        good.replacen(" 0.", " NaN", 1),
        good.replacen("samples 99", "samples -4", 1),
        good.replacen("error 0 0", "error NaN 0", 1),
        good.replacen("17 ", "16 ", 1),
        hd(&format!(
            "17 {}\n19 {}",
            vec!["0"; 360].join(" "),
            vec!["0"; 60].join(" ")
        )),
        hd("18446744073709551615 0"),
        hd(&wrong_join),
    ];
    for (i, text) in bad_minds.iter().enumerate() {
        let dir = fresh_dir(&format!("bad-mind-{i}"));
        let _ = std::fs::write(dir.join("mind.txt"), text);
        let mut g = Game::new("test coast".to_string(), Some(dir), Audio::silent());
        assert_eq!(g.mind.samples, 0, "case {i} loaded");
        assert!(g.mind.err_mind.is_finite(), "case {i} loaded a NaN score");
        assert!(g.mind.brain.think(&[0.5; 17]).iter().all(|x| x.is_finite()));
        g.mind.train(3);
    }
    // Aces and the recording are held to the same standard.
    let shadow = "eyrie-shadow 1\nrun\n1 2 3 4 5 6\n";
    assert!(
        Shadow::from_text(shadow).is_none(),
        "short sample line loaded"
    );
    assert!(Shadow::from_text("eyrie-shadow 1\n1 2 3 4 5 6 7\n").is_none());
    assert!(Aces::from_text("eyrie-aces 1\nNaN 0 0 0 0 0 0 0\n12 0\n").is_none());
    let good = Progress::default().to_text();
    let bad = [
        good.replace("won 0 0 0 0", "won 0 0 0"),
        good.replace("best_stoop 0", "best_stoop NaN"),
        good.replace("owners 0", "owners x"),
        "eyrie-progress 2\n".to_string(),
    ];
    for text in bad {
        assert!(Progress::from_text(&text).is_none(), "{text}");
    }
    let big = good
        .replace("won 0 0 0 0", "won 99 0 0 3")
        .replace("best_stoop 0", "best_stoop 1e38");
    let p = Progress::from_text(&big).unwrap_or_default();
    assert_eq!(p.won, [campaign::SORTIES, 0, 0, 3]);
    assert!(p.best_stoop <= 150.0);
    // A saved game reloads as saved.
    let dir = fresh_dir("roundtrip");
    let mut g = Game::new("test coast".to_string(), Some(dir.clone()), Audio::silent());
    g.progress.won = [2, 1, 0, 0];
    g.save();
    let again = Game::new("test coast".to_string(), Some(dir), Audio::silent());
    assert_eq!(again.progress, g.progress);
}

#[test]
fn close_preserves_only_the_files_that_failed_to_load() -> std::io::Result<()> {
    use std::fs;

    let dir = fresh_dir("save-eligibility");
    let mut first = new_game(dir.clone(), 640, 360);
    let progress = format!("progress_{:016x}.txt", first.game_mut().seed);
    let files = [progress.as_str(), "mind.txt", "aces.txt", "shadow.txt"];
    let mut overwritten = Vec::new();
    for bad in [b"\xff".as_slice(), b"invalid save"] {
        for name in files {
            // Start with four newly created, valid saves. Damage just one.
            first.game_mut().save();
            let path = dir.join(name);
            let mut original = fs::read(&path)?;
            original.splice(..0, bad.iter().copied());
            fs::write(&path, &original)?;
            let mut loaded = new_game(dir.clone(), 640, 360);
            // A successful load must still allow the other saves to be written.
            for peer in files.into_iter().filter(|peer| *peer != name) {
                fs::remove_file(dir.join(peer))?;
            }
            loaded.0.quit();
            for peer in files {
                assert!(dir.join(peer).is_file(), "{peer} missing after close");
            }
            if fs::read(path)? != original {
                overwritten.push((name, bad));
            }
        }
    }
    assert!(overwritten.is_empty(), "overwritten: {overwritten:?}");
    Ok(())
}

#[test]
fn campaign_turn_at_u32_max_saturates_on_finish() {
    let text = Progress::default()
        .to_text()
        .replace("turn 0", "turn 4294967295");
    let loaded = Progress::from_text(&text);
    assert!(loaded.as_ref().is_some_and(|p| p.turn == u32::MAX));
    let dir = fresh_dir("turn-max");
    let mut seed = Game::new("test coast".to_string(), Some(dir.clone()), Audio::silent());
    seed.progress = loaded.unwrap_or_default();
    seed.save();
    let mut h = new_game(dir, 640, 360);
    assert_eq!(h.game_mut().progress.turn, u32::MAX);
    press(&mut h, KeyCode::Space); // intro -> menu
    press(&mut h, KeyCode::Enter); // campaign: pick
    press(&mut h, KeyCode::Enter); // map
    press(&mut h, KeyCode::Enter); // first sortie
    if let Some(p) = h.game_mut().play_mut() {
        p.sortie.outcome = Outcome::Lost("test".to_string());
    }
    h.advance(3.0, &Keys::default());
    assert!(
        h.game_mut().summary().is_some(),
        "campaign should reach results"
    );
    assert_eq!(h.game_mut().progress.turn, u32::MAX);
}

/// Every screen draws at every size, from 320x240 to 2560x1440, reached by
/// the keys a player would press, and every one has a way back.
#[test]
fn every_screen_renders_at_every_size() {
    for (w, hgt) in [(320, 240), (720, 405), (960, 540), (2560, 1440)] {
        let mut h = new_game(fresh_dir(&format!("screens-{w}")), w, hgt);
        h.advance(0.5, &Keys::default());
        h.render();
        press(&mut h, KeyCode::Space);
        h.render();
        assert!(matches!(h.game_mut().screen, Screen::Menu));
        press(&mut h, KeyCode::Enter); // campaign: pick
        h.render();
        press(&mut h, KeyCode::Enter); // map
        h.render();
        press(&mut h, KeyCode::Enter); // first sortie
        h.advance(2.0, &Keys::default().with_held(KeyCode::Space));
        h.render();
        press(&mut h, KeyCode::Escape);
        h.render();
        press(&mut h, KeyCode::ArrowUp); // the last entry
        press(&mut h, KeyCode::Enter); // quit to menu
        assert!(
            matches!(h.game_mut().screen, Screen::Menu),
            "pause did not quit"
        );
        for item in [Item::HowTo, Item::Guide, Item::Mind] {
            choose(&mut h, item);
            assert!(
                matches!(
                    (item, &h.game_mut().screen),
                    (Item::HowTo, Screen::HowTo(_))
                        | (Item::Guide, Screen::Guide(_))
                        | (Item::Mind, Screen::MindPanel)
                ),
                "{item:?} opened the wrong screen"
            );
            h.render();
            press(&mut h, KeyCode::Escape);
            press(&mut h, KeyCode::Escape);
            if !matches!(h.game_mut().screen, Screen::Menu) {
                press(&mut h, KeyCode::Escape);
            }
            assert!(
                matches!(h.game_mut().screen, Screen::Menu),
                "no way back from {item:?}"
            );
        }
        // A finished sortie shows the results.
        choose(&mut h, Item::Dogfight);
        press(&mut h, KeyCode::Enter);
        if let Some(p) = h.game_mut().play_mut() {
            p.sortie.outcome = Outcome::Lost("test".to_string());
        }
        h.advance(3.0, &Keys::default());
        assert!(h.game_mut().summary().is_some(), "no results at {w}");
        h.render();
        h.advance(1.0, &Keys::default());
        press(&mut h, KeyCode::Enter);
        assert!(matches!(h.game_mut().screen, Screen::Menu));
    }
}

fn eagle_pair(world: World) -> Sortie {
    let g = world.surface(0.0, 0.0);
    let dy = 1.0;
    let p = Bird::new(GOLDEN_EAGLE, vec3(0.0, g + 500.0 + dy, 0.0), 0.0, 14.0);
    let mut s = Sortie::new(world, p, Goal::Free, vec3(0.0, g + 400.0, 0.0));
    s.add(
        GOLDEN_EAGLE,
        Role::Rival,
        ENEMY_TEAM,
        "RIVAL",
        vec3(0.0, g + 500.0, -0.2),
        0.0,
    );
    s
}

fn held(flap: f32, talons: bool) -> Controls {
    Controls {
        talons,
        flap,
        ..Controls::default()
    }
}

/// Two eagles that meet slowly feet to feet lock on; they fall and turn
/// together; the link only passes equal and opposite pulls; and letting go
/// frees them. Meeting fast is an ordinary strike.
#[test]
fn eagles_lock_talons_fall_and_spin() {
    let mut mind = Mind::new(1);
    let mut s = eagle_pair(World::still(2));
    s.actors[0].bird.talons = 1.0;
    s.actors[1].bird.talons = 1.0;
    // A little closing speed to make contact.
    s.actors[0].bird.vel = s.actors[1].bird.vel + vec3(0.0, -2.0, -2.0);
    s.actors[1].tactic = Tactic::Attack;
    s.update(0.25, held(0.0, true), &mut mind);
    assert_eq!(s.grips.len(), 1, "no lock from a slow, feet-first meeting");
    assert!(s.actors[1].bird.grip.is_some());
    // The link alone moves no momentum: equal and opposite.
    let mut pre = eagle_pair(World::still(2));
    pre.actors[0].bird.vel = vec3(1.0, -3.0, 2.0);
    pre.actors[1].bird.vel = vec3(-1.0, 4.0, 0.5);
    let dv = (pre.actors[0].bird.vel, pre.actors[1].bird.vel);
    let m0 = dv.0 * pre.actors[0].bird.mass() + dv.1 * pre.actors[1].bird.mass();
    pre.link_for_test();
    let m1 = pre.actors[0].bird.vel * pre.actors[0].bird.mass()
        + pre.actors[1].bird.vel * pre.actors[1].bird.mass();
    assert!(
        (m1 - m0).length() < 1e-3,
        "the link made momentum: {m0:?} {m1:?}"
    );
    assert!(pre.actors[0].bird.vel != dv.0, "the link did nothing");
    // Falling and turning for a while, wings out.
    let y0 = s.actors[0].bird.pos.y;
    let ground = s.world.surface(0.0, 0.0);
    for _ in 0..360 {
        s.update(1.0 / 60.0, held(0.0, true), &mut mind);
    }
    let (angle, gap) = {
        let g = s.grips.first().copied();
        assert!(g.is_some(), "the lock did not last");
        (
            g.map_or(0.0, |g| g.angle),
            (s.actors[0].bird.pos - s.actors[1].bird.pos).length(),
        )
    };
    let fell = y0 - s.actors[0].bird.pos.y;
    println!(
        "locked 6 s: fell {fell:.0} m, turned {:.2}, gap {gap:.2} m, speed {:.1} m/s, agl {:.0}",
        angle / std::f32::consts::TAU,
        s.actors[0].bird.vel.length(),
        s.actors[0].bird.pos.y - ground
    );
    assert!(fell > 25.0, "a lock should fall: {fell}");
    assert!(
        angle / std::f32::consts::TAU > 1.0,
        "a lock should spin: {angle}"
    );
    assert!(gap < 1.2, "the pair flew apart: {gap}");
    assert!(s.actors[0].bird.vel.length() < 40.0 && s.actors[0].bird.vel.length().is_finite());
    // Letting go frees both.
    s.update(0.5, held(0.0, false), &mut mind);
    assert!(s.grips.is_empty(), "letting go did nothing");
    assert!(s.actors[1].bird.grip.is_none());
    s.events.clear();

    // Meeting hard is a strike, not a grapple.
    let mut fast = eagle_pair(World::still(2));
    fast.actors[0].bird.talons = 1.0;
    fast.actors[1].bird.talons = 1.0;
    fast.actors[0].bird.pos.z = 4.0;
    fast.actors[0].bird.vel = fast.actors[1].bird.vel + vec3(0.0, 0.0, -(GRIP_SPEED + 8.0));
    fast.update(0.2, held(0.0, true), &mut mind);
    assert!(fast.grips.is_empty(), "a hard meeting locked");
    assert!(
        fast.events
            .iter()
            .any(|e| matches!(e, Event::Strike { .. }))
    );
}

/// Holding on all the way down kills: the ground does not care that you won.
#[test]
fn a_lock_held_to_the_ground_is_a_crash() {
    let mut mind = Mind::new(1);
    let mut s = eagle_pair(World::still(2));
    let g = s.world.surface(0.0, 0.0);
    s.actors[0].bird.pos.y = g + 40.0;
    s.actors[1].bird.pos.y = g + 39.0;
    s.actors[0].bird.talons = 1.0;
    s.actors[1].bird.talons = 1.0;
    s.actors[0].bird.vel = s.actors[1].bird.vel + vec3(0.0, -2.0, -2.0);
    s.goal = Goal::DriveOff;
    s.actors[1].resolve = 1000.0;
    for _ in 0..(30 * 60) {
        s.update(1.0 / 60.0, held(0.0, true), &mut mind);
        if s.outcome != Outcome::Running {
            break;
        }
    }
    println!(
        "held to the ground: {:?} crashed {:?}",
        s.outcome, s.actors[0].bird.crashed
    );
    assert!(matches!(s.outcome, Outcome::Lost(_)), "{:?}", s.outcome);
}

/// Known defect: the worlds of 1-16 whose grapple lesson, flown the way it
/// says, is still running after 180 s: the eagle never holds a lock past
/// a turn or falls more than 2 m in one. Main (34af9f93c), the same test:
/// the same 2 of 16 worlds.
const UNGRAPPLED: [u64; 2] = [7, 8];

/// The grapple lesson can be won by doing what it says, in every world of
/// 1-16 (but the worlds of [`UNGRAPPLED`], exactly).
#[test]
fn the_grapple_lesson_is_winnable() {
    let worlds: Vec<u64> = (1..=16).collect();
    let failed = on_seeds(&worlds, grapple_won);
    if let Err(e) = against_list(&failed, &UNGRAPPLED) {
        panic!("{e}");
    }
}

/// [`the_grapple_lesson_is_winnable`] in world `seed`.
fn grapple_won(seed: u64) -> Result<String, String> {
    let mut mind = Mind::new(1);
    let mut s = campaign::lesson(campaign::GRAPPLE_LESSON, World::new(seed, 1), GOLDEN_EAGLE);
    let mut released = false;
    for _ in 0..(180 * 60) {
        let (b, lure, locked, turns, fell) = {
            let p = s.player().map(|p| p.bird.clone());
            let Some(p) = p else { break };
            let lure = s.actors.get(1).map(|a| (a.bird.pos, a.bird.vel));
            let Some(l) = lure else { break };
            let g = s.grips.first();
            (
                p,
                l,
                g.is_some(),
                g.map_or(0.0, |g| g.angle / std::f32::consts::TAU),
                g.map_or(0.0, |g| g.start_y - s.actors[0].bird.pos.y),
            )
        };
        let mut c = Controls::default();
        if locked {
            released = turns > 1.2 && fell > 34.0;
            c.talons = !released;
        } else if !released && s.stats.grip_fell == 0.0 {
            // Fly up behind it, a little above, matching its speed.
            let aim = lure.0 + lure.1 * 0.4 + vec3(0.0, 0.5, 0.0);
            let (bank, n) = b.steer((aim - b.pos).normalize_or_zero(), 2.0);
            let closing = (b.vel - lure.1).length();
            c = Controls {
                bank,
                load: Some(n),
                flap: if (aim - b.pos).length() > 1.5 && closing < 5.0 {
                    1.0
                } else {
                    0.0
                },
                brake: if closing > 6.0 { 1.0 } else { 0.0 },
                talons: (lure.0 - b.pos).length() < 18.0,
                ..Controls::default()
            };
        } else {
            // Recover: spread, level out, flap.
            let (bank, n) = b.steer(vec3(b.path().x, 0.2, b.path().z).normalize_or_zero(), 1.5);
            c = Controls {
                bank,
                load: Some(n),
                flap: 1.0,
                ..Controls::default()
            };
        }
        s.update(1.0 / 60.0, c, &mut mind);
        if s.outcome != Outcome::Running {
            break;
        }
    }
    let what = format!(
        "grapple lesson: {:?} at {:.0} s, best {:.1} turns {:.0} m",
        s.outcome, s.time, s.stats.grip_turns, s.stats.grip_fell
    );
    ensure(s.outcome == Outcome::Won, || what.clone())?;
    Ok(what)
}

/// The ridge between two birds hides them from each other, in every world of
/// 1-4: no acquiring through rock, day or dusk. With a clear line the same
/// bird is seen, and at dusk a bird low in the woods is lost.
#[test]
fn rivals_cannot_see_through_the_ground() {
    let worlds: Vec<u64> = (1..=4).collect();
    let failed = on_seeds(&worlds, ground_hides);
    assert!(failed.is_empty(), "seen through the ground: {failed:?}");
}

/// [`rivals_cannot_see_through_the_ground`] in world `seed`.
fn ground_hides(seed: u64) -> Result<String, String> {
    let world = World::new(seed, 1);
    let ridge = world.crag(world.mouth().x + 700.0);
    let z = ridge.z;
    let south = vec3(ridge.x, world.surface(ridge.x, z + 320.0) + 12.0, z + 320.0);
    let north = vec3(ridge.x, world.surface(ridge.x, z - 320.0) + 12.0, z - 320.0);
    let mid_h = world.surface(ridge.x, z);
    ensure(mid_h > south.y.max(north.y) + 3.0, || {
        format!(
            "no ridge here: crest {mid_h:.0} m, birds at {:.0} and {:.0} m",
            south.y, north.y
        )
    })?;
    let build = |player: Vec3| {
        let w = World::new(seed, 1);
        let b = Bird::new(TAWNY_OWL, player, 0.0, 9.0);
        let mut s = Sortie::new(w, b, Goal::Free, player);
        s.add(CROW, Role::Mobber, ENEMY_TEAM, "CROW", south, 0.0);
        s
    };
    let thought = |s: &mut Sortie| {
        s.sense_for_test(1);
        ai::think(s, 1)
    };
    // Hidden behind the ridge: nothing acquired.
    let mut s = build(north);
    let i = thought(&mut s);
    let what = format!("hidden owl: target {:?} tactic {:?}", i.target, i.tactic);
    ensure(i.target.is_none(), || {
        format!("saw through the ridge: {what}")
    })?;
    // In the open, the same bird is found at the same range.
    let open = vec3(south.x, south.y + 80.0, south.z - 30.0);
    let mut s = build(open);
    let i = thought(&mut s);
    ensure(i.target == Some(0), || {
        format!("open sky not seen: target {:?}", i.target)
    })?;
    // Dusk over woodland: a bird low in the trees is lost at 150 m.
    let mut s = build(open);
    s.dusk = 0.9;
    s.actors[1].bird.pos = open + vec3(120.0, 0.0, 80.0);
    s.actors[0].bird.tele.agl = 80.0;
    ensure(s.can_see(1, 0), || {
        "not visible at dusk at 144 m with a clear line".to_string()
    })?;
    let (x, z) = (0..400)
        .flat_map(|i| (0..400).map(move |j| (i, j)))
        .map(|(i, j)| (i as f32 * 8.0 - 1600.0, j as f32 * 8.0 - 1600.0))
        .find(|&(x, z)| s.world.woodland(x, z) > 0.4 && s.world.height(x, z) > 5.0)
        .ok_or("no woods in this world")?;
    let g = s.world.surface(x, z);
    s.actors[0].bird.pos = vec3(x, g + 14.0, z);
    s.actors[0].bird.tele.agl = 14.0;
    s.actors[1].bird.pos = vec3(x + 150.0, g + 90.0, z);
    ensure(!s.can_see(1, 0), || {
        format!("an owl low in the trees at dusk is seen, at ({x:.0}, {z:.0})")
    })?;
    // A call gives you away: what the design says.
    s.call();
    ensure(s.actors[1].sighting.map(|m| m.who) == Some(0), || {
        "a call did not give the owl away".to_string()
    })?;
    Ok(what)
}

/// A crash is not a stoop, and it is said once.
#[test]
fn a_crash_is_not_a_stoop_and_happens_once() {
    let world = World::new(3, 1);
    let at = vec3(0.0, world.surface(0.0, 0.0) + 2.0, 0.0);
    let b = Bird::new(PEREGRINE, at, 0.0, 40.0);
    let mut s = Sortie::new(world, b, Goal::Free, at);
    let mut mind = Mind::new(1);
    // Fall fast and tucked into the ground.
    s.actors[0].bird.vel = vec3(0.0, -45.0, 0.0);
    s.actors[0].bird.tuck = 1.0;
    let c = Controls {
        tuck: 1.0,
        ..Controls::default()
    };
    s.update(0.25, c, &mut mind);
    let crashes = s
        .events
        .iter()
        .filter(|e| matches!(e, Event::Crashed(_)))
        .count();
    println!(
        "crash events in one update: {crashes}, stoops {}",
        s.moves.stoops
    );
    assert_eq!(crashes, 1);
    assert!(s.respawn);
    s.respawn_player();
    s.events.clear();
    s.update(1.0, Controls::default(), &mut mind);
    println!("after respawn: stoops {}", s.moves.stoops);
    assert_eq!(s.moves.stoops, 0, "the respawn teleport counted as a stoop");
    // Being downed reads as English.
    let mut d = eagle_pair(World::still(2));
    d.goal = Goal::DriveOff;
    d.actors[0].bird.crashed = Some("were brought down");
    d.update(0.1, Controls::default(), &mut mind);
    assert_eq!(
        d.outcome,
        Outcome::Lost("You were brought down.".to_string())
    );
}

fn fish(s: &mut Sortie, at: Vec3, vel: Vec3, dropper: usize) -> u32 {
    let c = s.new_catch(true);
    s.loose.push(Loose {
        pos: at,
        vel,
        fish: true,
        id: c.id,
        dropper,
        age: 5.0,
    });
    c.id
}

/// One fish is one theft however many times it is fumbled; two catches need
/// a trip to the ledge; a struck carrier does not snatch its own fish back;
/// and a removal in one tick cannot take the wrong fish.
#[test]
fn catches_have_identity() {
    let mut mind = Mind::new(1);
    let setup = |n: u32| {
        let world = World::new(3, 1);
        let at = vec3(0.0, world.surface(0.0, 0.0) + 300.0, 0.0);
        let ledge = vec3(2000.0, 300.0, 0.0);
        let mut b = Bird::new(SKUA, at, 0.0, 14.0);
        b.talons = 1.0;
        let mut s = Sortie::new(world, b, Goal::Pirate(n, ledge), at);
        s.add(
            GULL,
            Role::Carrier,
            NEUTRAL_TEAM,
            "GULL",
            at + vec3(90.0, 0.0, 0.0),
            0.0,
        );
        s.add(
            GULL,
            Role::Carrier,
            NEUTRAL_TEAM,
            "GULL",
            at + vec3(-90.0, 0.0, 0.0),
            0.0,
        );
        s
    };
    let talons = Controls {
        talons: true,
        ..Controls::default()
    };
    // One fish, caught, knocked away, re-caught: stolen once, not won at two.
    let mut s = setup(2);
    let at = s.actors[0].bird.feet();
    let id = fish(&mut s, at, vec3(0.0, 0.0, 0.0), 1);
    s.update(STEP * 2.0, talons, &mut mind);
    assert_eq!(s.stats.stolen, 1, "first catch");
    assert_eq!(s.actors[0].carrying.map(|c| c.id), Some(id));
    assert_eq!(
        s.outcome,
        Outcome::Running,
        "one fish won a two-fish sortie"
    );
    s.drop_for_test(0);
    s.actors[0].carrying = None;
    let at = s.actors[0].bird.feet();
    s.loose.clear();
    s.loose.push(Loose {
        pos: at,
        vel: vec3(0.0, 0.0, 0.0),
        fish: true,
        id,
        dropper: 1,
        age: 5.0,
    });
    s.update(STEP * 2.0, talons, &mut mind);
    println!(
        "re-caught: stolen {} carrying {:?}",
        s.stats.stolen, s.actors[0].carrying
    );
    assert_eq!(s.stats.stolen, 1, "a re-catch counted as a new theft");
    assert_eq!(s.outcome, Outcome::Running);
    // Over the ledge it is banked; the second, different, fish wins.
    let ledge = vec3(2000.0, 300.0, 0.0);
    s.actors[0].bird.pos = ledge;
    s.actors[0].prev_feet = s.actors[0].bird.feet();
    s.update(STEP * 2.0, talons, &mut mind);
    assert_eq!(s.stats.banked, 1, "not banked at the ledge");
    assert!(s.actors[0].carrying.is_none());
    let at = s.actors[0].bird.feet();
    let _ = fish(&mut s, at, vec3(0.0, 0.0, 0.0), 2);
    s.update(STEP * 2.0, talons, &mut mind);
    println!(
        "second fish: stolen {} banked {} {:?}",
        s.stats.stolen, s.stats.banked, s.outcome
    );
    assert_eq!(s.stats.stolen, 2);
    assert_eq!(s.outcome, Outcome::Won);

    // A struck carrier does not get its fish straight back.
    let mut s = setup(1);
    s.actors[1].bird.talons = 1.0;
    let at = s.actors[1].bird.feet();
    let id = s.actors[1].carrying.map(|c| c.id).unwrap_or(0);
    s.drop_for_test(1);
    assert_eq!(s.loose.first().map(|l| l.id), Some(id));
    s.update(STEP * 2.0, Controls::default(), &mut mind);
    assert!(
        s.actors[1].carrying.is_none(),
        "the carrier re-caught its own fish"
    );
    let _ = at;

    // One tick: fish 0 is caught, fish 1 lands, fish 2 falls on. Only the
    // last stays in the air.
    let mut s = setup(1);
    let at = s.actors[0].bird.feet();
    fish(&mut s, at, vec3(0.0, 0.0, 0.0), 1);
    let g = s.world.surface(100.0, -100.0);
    fish(
        &mut s,
        vec3(100.0, g + 0.001, -100.0),
        vec3(0.0, -5.0, 0.0),
        1,
    );
    let keep = fish(&mut s, vec3(200.0, 400.0, 0.0), vec3(0.0, 0.0, 0.0), 1);
    s.update(STEP * 1.5, talons, &mut mind);
    let ids: Vec<u32> = s.loose.iter().map(|l| l.id).collect();
    println!("loose after the mixed tick: {ids:?}");
    assert_eq!(ids, vec![keep], "the wrong fish was removed");
}

/// Every quick dogfight starts with both birds clear of the ground, and
/// stays running after the first frame, in every world of 99, 100, 106, 1,
/// 7 and 42.
#[test]
fn nobody_spawns_underground() {
    let mut mind = Mind::new(1);
    for seed in [99u64, 100, 106, 1, 7, 42] {
        let mut s = campaign::dogfight(World::new(seed, 1), RAVEN, PEREGRINE, seed);
        s.update(1.0 / 60.0, Controls::default(), &mut mind);
        for a in &s.actors {
            let h = a.bird.pos.y - s.world.surface(a.bird.pos.x, a.bird.pos.z);
            assert!(h > 40.0, "seed {seed}: {} only {h} m up", a.name);
        }
        assert_eq!(s.outcome, Outcome::Running, "seed {seed} won on frame 1");
    }
}

fn straight(v: Vec3, p: Vec3) -> Sight {
    Sight {
        p,
        v,
        accel: vec3(0.0, 0.0, 0.0),
        jerk: vec3(0.0, 0.0, 0.0),
        bank: 0.0,
        load: 1.0,
        tuck: 0.0,
        flap: 0.0,
        agl: 200.0,
        rival: None,
    }
}

/// The forecast is 0.8 s at the game's real tick: a dead-straight flight is
/// no surprise at all, and a true 76 m miss is scored as 76 m.
#[test]
fn the_mind_scores_true_misses_at_its_true_horizon() {
    let mut m = Mind::new(1);
    let v = vec3(30.0, 0.0, 0.0);
    let mut p = vec3(0.0, 300.0, 0.0);
    for _ in 0..(10.0 / STEP) as usize {
        p += v * STEP;
        m.watch(STEP, &straight(v, p));
    }
    println!(
        "straight flight: line error {:.4} m after {} scores",
        m.err_line, m.samples
    );
    assert!(m.samples > 80);
    assert!(
        m.err_line < 0.02,
        "a straight line was surprised by {}",
        m.err_line
    );

    let mut m = Mind::new(1);
    m.watch(STEP, &straight(v, p));
    let mut q = p;
    for _ in 0..(HORIZON / STEP) as usize + 4 {
        q += v * STEP;
        // Thrown sideways: 76 m beyond the straight-line point at the deadline.
        m.watch(STEP, &straight(v, q + vec3(0.0, 0.0, 76.0)));
    }
    println!("surprise: line error {:.1} m", m.err_line);
    assert!((m.err_line - 76.0).abs() < 3.0, "scored {}", m.err_line);
}

/// The learned aim changes what a rival actually does in a closing pass.
#[test]
fn the_learned_aim_steers_the_pass() {
    let mut b = Bird::new(PEREGRINE, vec3(0.0, 800.0, 0.0), 0.0, 25.0);
    b.tele.airspeed = 25.0;
    b.tele.agl = 500.0;
    let (tp, tv) = (vec3(0.0, 790.0, -120.0), vec3(0.0, 0.0, 8.0));
    let side = |dx: f32| ai::attack(&b, tp, tv, vec3(dx, 0.0, 0.0), 0.0, None);
    let world = World::still(1);
    let bank = |i: &Intent| ai::controls(&b, i, &world).bank;
    let (l, r) = (bank(&side(-10.0)), bank(&side(10.0)));
    println!("bank for a learned 10 m left: {l:.3}, right: {r:.3}");
    assert!(
        l < -0.03 && r > 0.03,
        "learned aim did not reach the wings: {l} {r}"
    );
    // And an ace's aim moves it too; a zero brain is the rules exactly.
    let zero = Brain::scaled(&ACE_LAYOUT, 3, 0.0);
    let rules = ai::controls(&b, &side(0.0), &world);
    let with_zero = ai::controls(
        &b,
        &ai::attack(&b, tp, tv, vec3(0.0, 0.0, 0.0), 0.0, Some(&zero)),
        &world,
    );
    assert!((rules.bank - with_zero.bank).abs() < 1e-5);
    let big = Brain::scaled(&ACE_LAYOUT, 3, 1.0);
    let with_big = ai::controls(
        &b,
        &ai::attack(&b, tp, tv, vec3(0.0, 0.0, 0.0), 0.0, Some(&big)),
        &world,
    );
    println!(
        "rules bank {:.4}, zero {:.4}, big {:.4}",
        rules.bank, with_zero.bank, with_big.bank
    );
    assert!(
        (rules.bank - with_big.bank).abs() > 0.002,
        "the ace's brain changed nothing"
    );
}

/// A recording of a pilot with a habit: S-turns and pull-ups.
fn recorded_habit(seconds: f32) -> Shadow {
    let mut mind = Mind::new(1);
    let mut s = free(21);
    habit(&mut s, &mut mind, seconds, 0.0);
    let mut sh = Shadow::default();
    for run in std::mem::take(&mut s.shadow) {
        sh.add(run);
    }
    sh
}

/// Aces evolved against a recording of the pilot beat the plain rules on
/// flying the evolution never saw (after 15 generations), and threading does
/// not change the result (the best of generation 5 on one thread and on two).
#[test]
fn aces_evolve_against_the_shadow() {
    let shadow = recorded_habit(90.0);
    let (train, held) = shadow.split();
    assert!(
        train.len() > 10 && !held.is_empty(),
        "{} {}",
        train.len(),
        held.len()
    );
    let mut two = None;
    let last = aces::evolve(5, &shadow, 15, 2, &AtomicBool::new(false), |r| {
        if r.generation == 5 {
            two = Some(r.best.to_text());
        }
    });
    assert!(last.is_some(), "no evolution ran");
    let Some(last) = last else { return };
    let one =
        aces::evolve(5, &shadow, 5, 1, &AtomicBool::new(false), |_| ()).map(|r| r.best.to_text());
    println!(
        "held out: ace fitness {:.2}, closest {:.2} m, strikes {}; rules {:.2}, {:.2} m, {}; same result on 1 and 2 threads: {}",
        last.held_ace.fitness,
        last.held_ace.closest,
        last.held_ace.strikes,
        last.held_rules.fitness,
        last.held_rules.closest,
        last.held_rules.strikes,
        one == two
    );
    assert!(
        last.held_ace.fitness > last.held_rules.fitness * 1.05,
        "the ace is no better than the rules"
    );
    assert!(one.is_some() && one == two, "threads changed the result");
}

/// The game's own path: a recording goes in, worker threads evolve against
/// it while the game runs, and the result survives a save.
#[test]
fn the_forge_runs_in_the_background() {
    let mut a = Aces::default();
    a.add_flight(5, recorded_habit(90.0).runs);
    let start = std::time::Instant::now();
    while a.generations < 5 && start.elapsed().as_secs() < 25 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        a.poll();
    }
    println!(
        "generations after {:.1} s: {}",
        start.elapsed().as_secs_f32(),
        a.generations
    );
    assert!(a.generations >= 5, "the forge did not run");
    let text = a.to_text();
    let back = Aces::from_text(&text);
    assert!(back.is_some_and(|b| b.report.is_some() && b.generations == a.generations));
}

/// The intercept lesson is won by flying where it says, at the lead point,
/// in every world of 1-16.
#[test]
fn flying_the_lead_point_catches_the_lure() {
    let worlds: Vec<u64> = (1..=16).collect();
    let failed = on_seeds(&worlds, lead_point_catches);
    assert!(
        failed.is_empty(),
        "the intercept lesson not won: {failed:?}"
    );
}

/// [`flying_the_lead_point_catches_the_lure`] in world `seed`.
fn lead_point_catches(seed: u64) -> Result<String, String> {
    let mut mind = Mind::new(1);
    let mut s = campaign::lesson(5, World::new(seed, 1), PEREGRINE);
    for _ in 0..(120 * 60) {
        let (Some(p), Some(l)) = (s.actors.first(), s.actors.get(1)) else {
            break;
        };
        let b = &p.bird;
        let rel = l.bird.pos - b.pos;
        let t = (rel.length() / b.vel.length().max(10.0)).min(4.0);
        let aim = l.bird.pos + l.bird.vel * t;
        let (bank, n) = b.steer((aim - b.pos).normalize_or_zero(), 2.5);
        let c = Controls {
            bank,
            load: Some(n),
            flap: 1.0,
            talons: rel.length() < 25.0,
            ..Controls::default()
        };
        s.update(1.0 / 60.0, c, &mut mind);
        if s.outcome != Outcome::Running {
            break;
        }
    }
    let what = format!(
        "intercept: {:?} at {:.0} s, caught {}",
        s.outcome, s.time, s.stats.caught
    );
    ensure(s.outcome == Outcome::Won, || what.clone())?;
    Ok(what)
}

/// Known defect: the wars of seeds 1-64 where a rival takes back the site
/// the player has just won in the same turn (the result lands, then
/// faction 2, whose home borders site 5, moves straight in), so a
/// won sortie ends the turn with nothing to show. Main (34af9f93c), the
/// same test: the same 15 of 64 wars.
const RETAKEN: [u64; 15] = [2, 8, 16, 17, 19, 23, 25, 34, 35, 43, 44, 45, 48, 51, 61];

/// Sites really change hands, for every war of seeds 1-64: the same way for
/// the same seed and turn; the result of the sortie is what lands, and the
/// won site is still the player's when the turn ends (but in the wars of
/// [`RETAKEN`], exactly); and twenty turns of losing let the rivals take
/// sites but never a home site.
#[test]
fn the_war_moves() {
    let wars: Vec<u64> = (1..=64).collect();
    let failed = on_seeds(&wars, war_moves);
    assert!(failed.is_empty(), "the war did not move: {failed:?}");
    let retaken = on_seeds(&wars, won_site_held);
    if let Err(e) = against_list(&retaken, &RETAKEN) {
        panic!("{e}");
    }
    assert_eq!(
        campaign::sorties(campaign::Faction::Dusk).len(),
        campaign::SORTIES
    );
    for f in campaign::FACTIONS {
        let specs = campaign::sorties(f);
        assert_eq!(specs.len(), campaign::SORTIES, "{}", f.name());
    }
}

/// [`the_war_moves`] for the war of `seed`.
fn war_moves(seed: u64) -> Result<String, String> {
    let start = Progress::default().owners;
    let mut a = start;
    let won = campaign::war_turn(seed, 1, &mut a, 0, true, 5);
    ensure(won.iter().any(|c| c.site == 5 && c.to == 0), || {
        "no change for the won site".to_string()
    })?;
    let mut b = start;
    ensure(
        campaign::war_turn(seed, 1, &mut b, 0, true, 5) == won && a == b,
        || "the same turn moved differently".to_string(),
    )?;
    let mut c = start;
    for t in 0..20 {
        campaign::war_turn(seed, t, &mut c, 0, false, 9);
    }
    let what = format!("after 20 turns of losing: {c:?}");
    let rivals = c
        .iter()
        .filter(|o| **o == 1 || **o == 2 || **o == 3)
        .count();
    ensure(rivals > 4, || format!("no rivals moved: {what}"))?;
    ensure(c.get(0..4) == start.get(0..4), || {
        format!("a home site was taken: {what}")
    })?;
    Ok(what)
}

/// The site won in the war of `seed` is still the player's at the end of
/// the turn.
fn won_site_held(seed: u64) -> Result<String, String> {
    let mut a = Progress::default().owners;
    campaign::war_turn(seed, 1, &mut a, 0, true, 5);
    let what = format!("after the won turn: {a:?}");
    ensure(a.get(5) == Some(&0), || {
        format!("the won site was taken back: {what}")
    })?;
    Ok(what)
}

/// At cruise the sky is in frame: the horizon is above the middle but not at
/// the top, and a rival 30 m up at 100 m is still on screen.
#[test]
fn the_camera_shows_the_sky() {
    let world = World::still(1);
    let b = Bird::new(PEREGRINE, vec3(0.0, 400.0, 0.0), 0.0, 16.0);
    let mut c = Chase::new(&b);
    for _ in 0..240 {
        c.follow_look(&world, &b, b.pos, None, 1.0 / 60.0);
    }
    let cam = c.cam();
    let (w, h) = (1600, 900);
    let ahead = b.pos + vec3(0.0, 0.0, -9000.0);
    let horizon = cam.project_point(vec3(ahead.x, cam.pos.y, ahead.z), w, h);
    let rival = cam.project_point(b.pos + vec3(0.0, 30.0, -100.0), w, h);
    let bird = cam.project_point(b.pos, w, h);
    println!("horizon {horizon:?} rival {rival:?} bird {bird:?}");
    assert!(horizon.is_some() && rival.is_some() && bird.is_some());
    let (Some(hz), Some(r), Some(bd)) = (horizon, rival, bird) else {
        return;
    };
    assert!(hz.1 > 0.0 && hz.1 < h as f32 * 0.5, "horizon at {}", hz.1);
    assert!(r.1 > 0.0, "the rival above is off the top: {}", r.1);
    assert!(
        bd.1 > h as f32 * 0.55 && bd.1 < h as f32 * 0.9,
        "bird at {}",
        bd.1
    );
}

/// Advanced flight has no safety net: hold full back stick and the wing
/// stalls, where the assisted bird stays flying.
#[test]
fn advanced_flight_can_stall() {
    let world = World::still(1);
    let stick = |manual: bool| {
        let mut b = high(RAVEN, 14.0);
        b.ctrl = Controls {
            pull: 1.0,
            manual,
            ..Controls::default()
        };
        let mut worst = 0.0f32;
        for _ in 0..(0.6 / STEP) as usize {
            b.step(&world, STEP);
            worst = worst.max(b.tele.panels.iter().map(|p| p.stalled).fold(0.0, f32::max));
        }
        worst
    };
    let (manual, assisted) = (stick(true), stick(false));
    println!("full back stick, 0.6 s: separation manual {manual:.2}, assisted {assisted:.2}");
    assert!(manual > 0.5 && assisted < 0.3);
}

/// Not a test of the game's claims: a balance run of every campaign
/// sortie flown by the rules autopilot. Run by hand with --ignored.
#[test]
#[ignore]
fn sweep_campaign_with_the_autopilot() {
    for f in campaign::FACTIONS {
        for (k, spec) in campaign::sorties(f).iter().enumerate() {
            for (b, sp) in f.birds().iter().enumerate() {
                let mut mind = Mind::new(1);
                let mut s = campaign::build(
                    spec,
                    World::new(9 ^ k as u64, spec.season),
                    *sp,
                    9 ^ k as u64,
                    Support::default(),
                );
                for _ in 0..(320 * 60) {
                    let c = s.autopilot();
                    s.update(1.0 / 60.0, c, &mut mind);
                    if s.outcome != Outcome::Running {
                        break;
                    }
                }
                let st = s.stats;
                println!(
                    "{:22} {:24} {:16} {:?} at {:.0} s: strikes {} taken {} caught {} stolen {} driven {}",
                    f.name(),
                    spec.title,
                    sp.name,
                    s.outcome,
                    s.time,
                    st.strikes,
                    st.taken,
                    st.caught,
                    st.stolen,
                    st.driven
                );
                let _ = b;
            }
        }
    }
}

/// Not a claim of the game: a paced pilot, deciding five times a second with
/// the mouse, flying the game's own input path and steering by what the HUD
/// shows (the lead point, the miss number). Evidence about whether a person
/// could win. Run by hand with --ignored --nocapture.
fn paced_pilot(mode: Mode, sp: crate::species::Species, seconds: f32, seed: &str) -> (String, f32) {
    let mut h = Sim::new(
        Game::new(seed.to_string(), Some(fresh_dir("paced")), Audio::silent()),
        960,
        540,
    );
    h.game_mut().start(mode, sp);
    let dt = 1.0 / 60.0;
    let mut stick = (0.0f32, 0.0f32);
    let mut cmd = Keys::default();
    let mut want = (0.0f32, 0.0f32, false, false);
    for frame in 0..(seconds * 60.0) as usize {
        let mut pressed = None;
        let Some(play) = h.game_mut().play_mut() else {
            break;
        };
        let s = &play.sortie;
        let Some(me) = s.actors.first() else { break };
        let b = me.bird.clone();
        if s.outcome != Outcome::Running {
            let (o, t) = (
                format!("{:?} (lock: {:.1} turns)", s.outcome, s.stats.grip_turns),
                s.time,
            );
            return (o, t);
        }
        if frame % 12 == 0 {
            // What the pilot is flying at this moment.
            let target = match &s.goal {
                Goal::Deliver(h) | Goal::Escape(h) => {
                    Some((*h + Vec3::Y * 25.0, vec3(0.0, 0.0, 0.0)))
                }
                Goal::Pirate(n, ledge) if me.carrying.is_some() && s.stats.banked + 1 < *n => {
                    Some((*ledge + Vec3::Y * 10.0, vec3(0.0, 0.0, 0.0)))
                }
                _ => {
                    let loose = s.loose.first().map(|l| (l.pos, l.vel));
                    let hostile = |a: &crate::sortie::Actor| a.active() && Sortie::hostile(me, a);
                    loose.or_else(|| {
                        s.actors
                            .iter()
                            .skip(1)
                            .filter(|a| hostile(a))
                            .min_by(|x, y| {
                                (x.bird.pos - b.pos)
                                    .length()
                                    .total_cmp(&(y.bird.pos - b.pos).length())
                            })
                            .map(|a| (a.bird.pos, a.bird.vel))
                    })
                }
            };
            let (aim, near) = match target {
                Some((p, v)) => {
                    let d = (p - b.pos).length();
                    let t = (d / b.vel.length().max(9.0)).min(4.0);
                    (p + v * t, d)
                }
                None => (b.pos + b.path() * 60.0, 999.0),
            };
            let mut dir = (aim - b.pos).normalize_or_zero();
            if b.tele.agl < 45.0 {
                dir = (vec3(dir.x, 0.0, dir.z).normalize_or_zero() + Vec3::Y).normalize_or_zero();
            }
            let (bank, n) = b.steer(dir, 2.0);
            let (path_cos, level) = ((1.0 - b.path().y.powi(2)).max(0.0).sqrt(), bank.cos());
            let neutral = if level > 0.05 {
                (path_cos / level).min(2.5)
            } else {
                0.0
            };
            let pull = if n >= neutral {
                (n - neutral) / (b.sp.g_cap - neutral).max(0.1)
            } else {
                (n - neutral) / (neutral + 1.0).max(0.1)
            };
            want = (
                (bank / 1.4).clamp(-1.0, 1.0),
                pull.clamp(-1.0, 1.0),
                b.tele.airspeed < b.sp.v_best * 1.3 || aim.y > b.pos.y + 20.0,
                near < 25.0,
            );
            if s.lock.is_none() {
                pressed = Some(KeyCode::KeyT);
            }
        }
        let back = (-dt * 1.4f32).exp();
        cmd = Keys::default();
        cmd.mouse_dx = (want.0 - stick.0 * back) / 0.006;
        cmd.mouse_dy = (want.1 - stick.1 * back) / 0.006;
        stick.0 = (stick.0 * back + cmd.mouse_dx * 0.006).clamp(-1.0, 1.0);
        stick.1 = (stick.1 * back + cmd.mouse_dy * 0.006).clamp(-1.0, 1.0);
        if want.2 {
            cmd = cmd.with_held(KeyCode::Space);
        }
        if want.3 {
            cmd = cmd.with_held(KeyCode::KeyF);
        }
        if let Some(k) = pressed {
            cmd = cmd.with_pressed(k);
        }
        h.advance(dt, &cmd);
    }
    let _ = cmd;
    let time = h.game_mut().play_mut().map_or(0.0, |p| p.sortie.time);
    ("Running".to_string(), time)
}

#[test]
#[ignore]
fn paced_pilot_flies_the_war() {
    let mut won = 0;
    let mut total = 0;
    let birds = [PEREGRINE, CROW, GOLDEN_EAGLE, TAWNY_OWL, SKUA];
    for sp in birds {
        for seed in ["alpha cove", "beta firth"] {
            let (o, t) = paced_pilot(Mode::Dogfight, sp, 300.0, seed);
            println!("dogfight {:16} {seed:10}: {o} at {t:.0} s", sp.name);
            total += 1;
            won += i32::from(o.starts_with("Won"));
        }
    }
    for (f, sp, k) in [
        (0, PEREGRINE, 0),
        (0, PEREGRINE, 1),
        (0, PEREGRINE, 2),
        (1, CROW, 0),
        (1, CROW, 1),
        (2, SKUA, 0),
        (2, SKUA, 2),
        (3, TAWNY_OWL, 0),
        (3, TAWNY_OWL, 3),
        (0, GOLDEN_EAGLE, 5),
        (0, GOLDEN_EAGLE, 7),
    ] {
        for seed in ["alpha cove", "beta firth"] {
            let (o, t) = paced_pilot(Mode::Campaign(f, k), sp, 320.0, seed);
            println!(
                "campaign faction {f} sortie {k} {:16} {seed:10}: {o} at {t:.0} s",
                sp.name
            );
            total += 1;
            won += i32::from(o.starts_with("Won"));
        }
    }
    println!("paced pilot won {won} of {total}");
}

/// Median render time of real flying scenes, for the report. Run by hand in
/// release with --ignored --nocapture.
#[test]
#[ignore]
fn frame_times() {
    for (w, hgt) in [
        (960, 540),
        (960, 514),
        (948, 1056),
        (800, 600),
        (1600, 1000),
        (1920, 1080),
    ] {
        for (name, mode, sp) in [
            ("free", Mode::Free, PEREGRINE),
            ("dogfight", Mode::Dogfight, GOLDEN_EAGLE),
            ("stoop", Mode::Lesson(3), PEREGRINE),
        ] {
            let mut h = Sim::new(
                Game::new(
                    "alpha cove".to_string(),
                    Some(fresh_dir("timing")),
                    Audio::silent(),
                ),
                w,
                hgt,
            );
            h.game_mut().start(mode, sp);
            h.advance(3.0, &Keys::default().with_held(KeyCode::Space));
            let mut times: Vec<f32> = (0..48)
                .map(|_| {
                    h.advance(1.0 / 60.0, &Keys::default().with_held(KeyCode::Space));
                    let t = std::time::Instant::now();
                    h.render();
                    t.elapsed().as_secs_f32() * 1000.0
                })
                .collect();
            times.sort_by(f32::total_cmp);
            let med = times.get(times.len() / 2).copied().unwrap_or(0.0);
            let p95 = times.get(times.len() * 95 / 100).copied().unwrap_or(0.0);
            println!("{w}x{hgt} {name:9} median {med:.1} ms, p95 {p95:.1} ms");
        }
    }
}
/// Flies the thermal lesson as its coach says: hold a key until the bird
/// banks about 30 degrees, circle in the lift, steer for the best air felt.
fn follow_the_coach(prompt: &str, sp: crate::species::Species) -> (Outcome, bool) {
    let dir = fresh_dir(&format!("thermal-{prompt}-{}", sp.name).replace(' ', "-"));
    let mut h = Sim::new(
        Game::new(prompt.to_string(), Some(dir), Audio::silent()),
        320,
        180,
    );
    h.game_mut().start(Mode::Lesson(1), sp);
    for _ in 0..(120 * 60) {
        let Some(p) = h.game_mut().play_mut() else {
            break;
        };
        let Some(b) = p.sortie.player().map(|a| a.bird.clone()) else {
            break;
        };
        if b.crashed.is_some() || p.sortie.outcome != Outcome::Running {
            return (p.sortie.outcome.clone(), b.crashed.is_some());
        }
        let best = p.coach.best;
        let air = b.tele.air_up;
        let key = match best {
            Some((at, up)) if air < up - 1.2 || air <= 0.8 => {
                if (at - b.pos).dot(b.path().cross(Vec3::Y)) > 0.0 {
                    KeyCode::KeyD
                } else {
                    KeyCode::KeyA
                }
            }
            _ => KeyCode::KeyA,
        };
        let input = if b.tele.bank.abs() < 0.5 {
            Keys::default().with_held(key)
        } else {
            Keys::default()
        };
        h.advance(1.0 / 60.0, &input);
    }
    (Outcome::Running, false)
}

/// The worlds the thermal lesson is flown in, each with both birds: the
/// default prompt's and "test coast 1" to "test coast 15", or (not `all`,
/// the gate) the default prompt's, "test coast 1" and those of [`UNTAUGHT`].
fn lesson_prompts(all: bool) -> Vec<String> {
    let numbered = (1..=15).map(|n| format!("test coast {n}")).filter(|p| {
        all || p == "test coast 1" || UNTAUGHT.iter().any(|u| u.starts_with(&format!("{p} ")))
    });
    std::iter::once(crate::game::DEFAULT_PROMPT.to_string())
        .chain(numbered)
        .collect()
}

/// Known defect: the thermal lessons of [`lesson_prompts`] that doing
/// what the coach says does not win: two minutes on, the bird circles,
/// never crashing, but does not climb to the goal. Found in stack plan F2.
/// Main (b52190e17), the same test: "test coast" 5, 6, 8 and 13 with the
/// peregrine (4 of 32 lessons); F2 5 of 32.
const UNTAUGHT: [&str; 5] = [
    "test coast 2 PEREGRINE FALCON",
    "test coast 2 GOLDEN EAGLE",
    "test coast 11 PEREGRINE FALCON",
    "test coast 11 GOLDEN EAGLE",
    "test coast 15 PEREGRINE FALCON",
];

/// The thermal lesson can be won by doing what it says, in every world of
/// `prompts` with both birds (but the lessons of [`UNTAUGHT`], exactly,
/// which circle without crashing).
fn the_thermal_lesson_is_won(prompts: Vec<String>) {
    let lessons: Vec<(String, crate::species::Species)> = prompts
        .into_iter()
        .flat_map(|p| [PEREGRINE, GOLDEN_EAGLE].map(|sp| (p.clone(), sp)))
        .collect();
    let flown: Vec<(String, Outcome, bool)> =
        work::par_map(&lessons, &work::Budget::process(), |(p, sp)| {
            let (outcome, crashed) = follow_the_coach(p, *sp);
            (format!("{p} {}", sp.name), outcome, crashed)
        })
        .into_iter()
        .map(|made| made.expect("a lesson's flight panicked"))
        .collect();
    let lost: Vec<&(String, Outcome, bool)> = flown
        .iter()
        .filter(|(_, o, _)| *o != Outcome::Won)
        .collect();
    println!("not won: {lost:?}");
    let mut untaught: Vec<&str> = lost.iter().map(|(name, ..)| name.as_str()).collect();
    untaught.sort_unstable();
    let mut listed = UNTAUGHT.to_vec();
    listed.sort_unstable();
    assert_eq!(
        untaught, listed,
        "not won: {lost:?} (a listed lesson that is now won: strike it off UNTAUGHT)"
    );
    assert!(
        lost.iter()
            .all(|(_, o, crashed)| *o == Outcome::Running && !crashed),
        "a lesson crashed or was lost: {lost:?}"
    );
}

/// The thermal lesson teaches (in the default prompt's world,
/// "test coast 1" and every world of the known defect), and left alone it does not fly the bird into the hill.
#[test]
fn the_thermal_lesson_teaches_a_newcomer() {
    the_thermal_lesson_is_won(lesson_prompts(false));
    let dir = fresh_dir("thermal-hands-off");
    let mut h = new_game(dir, 320, 180);
    h.game_mut().start(Mode::Lesson(1), PEREGRINE);
    h.advance(45.0, &Keys::default());
    let crashed = h
        .game_mut()
        .play_mut()
        .and_then(|p| p.sortie.player().map(|a| a.bird.crashed.is_some()));
    assert_eq!(crashed, Some(false), "hands off, the lesson crashed");
}

/// Close terrain hides as well as far terrain does, in every world of 1-7
/// and 25 that has such a ridge on its 40 m grid (25 has none, the one of
/// 1-32): two birds a
/// ridge apart at 30 m, the range where a coarse look along the line saw
/// nothing.
#[test]
fn a_close_ridge_hides_a_bird() {
    let worlds: Vec<u64> = (1..=7).chain([25]).collect();
    let (ridgeless, seen): (Vec<_>, Vec<_>) = on_seeds(&worlds, close_ridge_hides)
        .into_iter()
        .partition(|(_, why)| why == NO_CLOSE_RIDGE);
    assert!(seen.is_empty(), "seen through a close ridge: {seen:?}");
    // The worlds with nothing to hide behind are named, so the promise
    // never shrinks unseen: 7 of the 8 are checked.
    let ridgeless: Vec<u64> = ridgeless.into_iter().map(|(seed, _)| seed).collect();
    assert_eq!(
        ridgeless,
        [25],
        "the worlds of 1-7 and 25 with no close ridge on the grid"
    );
}

/// Why [`close_ridge_hides`] checked nothing in a world: it has no such ridge.
const NO_CLOSE_RIDGE: &str = "no close ridge on the grid";

/// [`a_close_ridge_hides_a_bird`] in world `seed`.
fn close_ridge_hides(seed: u64) -> Result<String, String> {
    let w = World::new(seed, 1);
    // The first ridge found on a 40 m grid: a crest 8 m over the line
    // between two birds 4 m over the ground 15 m to each side of it.
    let birds = |x: f32, z: f32| {
        let owl = vec3(x, w.surface(x, z - 15.0) + 4.0, z - 15.0);
        let crow = vec3(x, w.surface(x, z + 15.0) + 4.0, z + 15.0);
        (w.surface(x, z) > (owl.y + crow.y) * 0.5 + 8.0).then_some((owl, crow))
    };
    let found = (-60..60)
        .flat_map(|i| (-60..60).map(move |j| (i as f32 * 40.0, j as f32 * 40.0)))
        .find_map(|(x, z)| birds(x, z));
    // A world with no such ridge has nothing to hide behind.
    let Some((owl, crow)) = found else {
        return Err(NO_CLOSE_RIDGE.to_string());
    };
    let mut s = Sortie::new(w, Bird::new(TAWNY_OWL, owl, 0.0, 9.0), Goal::Free, owl);
    s.add(CROW, Role::Mobber, ENEMY_TEAM, "CROW", crow, 0.0);
    s.dusk = 1.0;
    s.sense_for_test(1);
    let i = ai::think(&s, 1);
    let what = format!(
        "owl at {owl:?}, crow at {crow:?}: target {:?} tactic {:?}",
        i.target, i.tactic
    );
    ensure(i.target.is_none(), || what.clone())?;
    Ok(what)
}

/// Brake and full pull is a flare, not a way past the load that injures.
#[test]
fn brake_and_pull_stay_inside_the_injury_line() {
    let w = World::still(1);
    for (sp, v) in [(PEREGRINE, 85.0), (GOLDEN_EAGLE, 60.0)] {
        let mut b = high(sp, v);
        b.ctrl = Controls {
            pull: 1.0,
            brake: 1.0,
            ..Controls::default()
        };
        let mut peak = 0.0f32;
        for _ in 0..(2.0 / STEP) as usize {
            b.step(&w, STEP);
            peak = peak.max(b.tele.load);
        }
        assert!(peak <= sp.g_cap * 1.25, "{} peak {peak} g", sp.name);
        assert_eq!(b.injury, 0.0, "{}", sp.name);
    }
}

/// A recording never joins moments the rivals did not see in between.
#[test]
fn losing_sight_splits_the_recording() {
    let mut s = free(21);
    let mut m = Mind::new(1);
    habit(&mut s, &mut m, 15.0, 0.0);
    s.always_watched = false;
    habit(&mut s, &mut m, 8.0, 0.0);
    s.always_watched = true;
    habit(&mut s, &mut m, 30.0, 0.0);
    let runs: Vec<&Vec<Sample>> = s.shadow.iter().filter(|r| !r.is_empty()).collect();
    assert_eq!(runs.len(), 2, "one recording across the gap");
    for run in &runs {
        for w in run.windows(2) {
            let jump = (w[1].pos - w[0].pos).length();
            let limit = (w[0].vel.length().max(w[1].vel.length()) + 10.0) * 0.1;
            assert!(jump <= limit, "jump of {jump} m within a run");
        }
    }
}

/// A damaged ace file is either refused or safe to keep evolving from.
#[test]
fn a_damaged_ace_counter_is_safe() {
    let brain = Brain::scaled(&ACE_LAYOUT, 1, 0.0);
    let text = |head: &str| format!("eyrie-aces 1\n{head}\n{}", brain.to_text());
    for head in [
        "0 121 0 10 2 0 20 1",
        "2.5 1 0 10 2 0 20 1",
        "5 9 0 10 2 0 20 1",
    ] {
        assert!(Aces::from_text(&text(head)).is_none(), "{head}");
    }
    let loaded = Aces::from_text(&text("4294967295 5 0 10 2 0 20 1"));
    assert!(loaded.is_some(), "a large counter still parses");
    let Some(mut a) = loaded else { return };
    a.add_flight(5, recorded_habit(90.0).runs);
    let start = std::time::Instant::now();
    while start.elapsed().as_secs() < 25 && !a.report.as_ref().is_some_and(|r| r.generation == 5) {
        std::thread::sleep(std::time::Duration::from_millis(20));
        a.poll();
    }
    assert_eq!(a.generations, u32::MAX);
}

/// FORGET EVERYTHING forgets the recording and what was evolved from it.
#[test]
fn forget_everything_forgets_the_aces() {
    let dir = fresh_dir("forget");
    let mut h = new_game(dir.clone(), 320, 180);
    h.advance(1.0 / 60.0, &Keys::default().with_pressed(KeyCode::Space));
    h.advance(0.1, &Keys::default());
    h.game_mut().aces.shadow = recorded_habit(50.0);
    let shadow = h.game_mut().aces.shadow.clone();
    h.game_mut().aces.report = aces::evolve(4, &shadow, 1, 2, &AtomicBool::new(false), |_| ());
    assert!(h.game_mut().aces.report.is_some());
    h.game_mut().screen = Screen::Menu;
    choose(&mut h, Item::Forget);
    press(&mut h, KeyCode::Enter);
    assert_eq!(h.game_mut().aces.shadow.samples(), 0);
    assert!(h.game_mut().aces.report.is_none());
    let saved = std::fs::read_to_string(dir.join("shadow.txt")).unwrap_or_default();
    assert_eq!(saved, "eyrie-shadow 1\n");
}

/// Run under a thread limit: `bash -c 'ulimit -u 1; exec $TEST_BIN --ignored
/// --exact tests::a_refused_thread_costs_only_the_aces --test-threads=1'`.
#[test]
#[ignore]
fn a_refused_thread_costs_only_the_aces() {
    let mut a = Aces::default();
    a.add_flight(3, recorded_habit(60.0).runs);
    a.poll();
    assert!(a.report.is_none());
}

/// Points at `(x, y)` on the window and clicks there, as a mouse would: the
/// pointer moves, a frame sees it, then the left button goes down and up.
fn click_at(h: &mut Sim, x: f32, y: f32) {
    h.render();
    h.0.input(|i| i.cursor = Some([x, y]));
    h.advance(1.0 / 60.0, &Keys::default().with_mouse(1.0, 0.0));
    h.0.input(|i| i.press(Button::Mouse(MouseButton::Left)));
    h.advance(1.0 / 60.0, &Keys::default());
    h.0.input(|i| i.release(Button::Mouse(MouseButton::Left)));
    h.advance(1.0 / 60.0, &Keys::default());
}

/// A click on a menu entry opens that entry, wherever the keyboard's
/// highlight is: the menus work by mouse alone.
#[test]
fn a_click_opens_the_menu_entry_under_the_pointer() {
    let (w, hgt) = (960, 540);
    for item in [
        Item::Dogfight,
        Item::Free,
        Item::HowTo,
        Item::Guide,
        Item::Mind,
    ] {
        let mut h = new_game(fresh_dir(&format!("click-{item:?}")), w, hgt);
        h.advance(0.5, &Keys::default());
        press(&mut h, KeyCode::Space);
        assert!(matches!(h.game_mut().screen, Screen::Menu));
        click_on(&mut h, entry(item));
        let opened = match &h.game_mut().screen {
            Screen::Pick { purpose, .. } => format!("pick {purpose:?}"),
            Screen::HowTo(_) => "HowTo".to_string(),
            Screen::Guide(_) => "Guide".to_string(),
            Screen::MindPanel => "Mind".to_string(),
            Screen::Menu => "menu".to_string(),
            _ => "something else".to_string(),
        };
        let want = match item {
            Item::Dogfight => "pick Dogfight",
            Item::Free => "pick Free",
            Item::HowTo => "HowTo",
            Item::Guide => "Guide",
            _ => "Mind",
        };
        assert_eq!(opened, want, "clicked {item:?}");
    }
}

/// The pointer is the player's to point with everywhere but in flight,
/// where the mouse is the stick and the pointer is held.
#[test]
fn the_pointer_is_free_in_menus_and_held_in_flight() {
    let mut h = new_game(fresh_dir("pointer"), 480, 270);
    h.advance(0.5, &Keys::default());
    press(&mut h, KeyCode::Space);
    assert_eq!(h.0.peek().captured, Capture::Off, "menu");
    h.game_mut().start(Mode::Free, PEREGRINE);
    h.advance(0.1, &Keys::default());
    assert_eq!(h.0.peek().captured, Capture::Locked, "flight");
    press(&mut h, KeyCode::Escape);
    assert_eq!(h.0.peek().captured, Capture::Off, "paused");
}

/// AUTO aim flies the fight with hands off the stick: both lures of the
/// first trial are taken without a key pressed, the second one wherever it
/// is when the first goes down.
#[test]
fn auto_aim_wins_the_first_trial_hands_off() {
    let mut h = new_game(fresh_dir("auto-trial"), 480, 270);
    h.game_mut().progress.aim = AimMode::Auto;
    h.game_mut().start(Mode::Trial(0), PEREGRINE);
    let mut caught = 0;
    for _ in 0..320 {
        h.advance(1.0, &Keys::default());
        match h.game_mut().play_mut() {
            Some(p) => caught = p.sortie.stats.caught,
            None => break,
        }
    }
    let won = h.game_mut().summary().map(|s| s.won);
    assert_eq!(won, Some(true), "AUTO alone caught {caught} of 2 lures");
}

/// Results lines break between their columns, never inside one: at
/// 1280x720 "DROVE OFF 1" stays on one line.
#[test]
fn lines_break_between_columns() {
    let line = "STRIKES 1 (0 CLEAN)   TAKEN 0   CAUGHT 0   STOLEN 0   DROVE OFF 1";
    let u = crate::hud::unit(&Layer::new(1280, 720));
    let room = 64 * window::font::ADVANCE as i32 * u;
    let lines = crate::hud::wrap_columns(line, room, u);
    assert!(lines.len() > 1, "{lines:?}");
    for cell in line.split("   ") {
        assert!(
            lines.iter().any(|l| l.contains(cell)),
            "{cell:?} split across {lines:?}"
        );
    }
}

/// Clicks the middle of what the screen draws for `what`.
fn click_on(h: &mut Sim, what: Click) {
    h.render();
    let Some(r) =
        h.0.game()
            .hits()
            .iter()
            .find(|(_, k)| *k == what)
            .map(|(r, _)| *r)
    else {
        panic!("nothing to click for {what:?}");
    };
    click_at(h, (r[0] + r[2] / 2) as f32, (r[1] + r[3] / 2) as f32);
}

fn entry(item: Item) -> Click {
    Click::Entry(MENU.iter().position(|i| *i == item).unwrap_or(usize::MAX))
}

/// A whole session by mouse alone, at the owner's window sizes: every menu,
/// choice and way back is a click.
#[test]
fn a_session_by_mouse_alone() {
    for (w, hgt) in [(1280, 720), (1920, 1080)] {
        let mut h = new_game(fresh_dir(&format!("mouse-{w}")), w, hgt);
        h.advance(0.5, &Keys::default());
        click_at(&mut h, 10.0, 10.0);
        assert!(matches!(h.game_mut().screen, Screen::Menu), "intro");
        // A dogfight as the second bird, then out through the pause menu.
        click_on(&mut h, entry(Item::Dogfight));
        click_on(&mut h, Click::Faction(1));
        click_on(&mut h, Click::Row(1));
        assert!(
            matches!(
                h.game_mut().screen,
                Screen::Pick {
                    purpose: Purpose::Dogfight,
                    faction: 1,
                    bird: 1
                }
            ),
            "pick"
        );
        click_on(&mut h, Click::Go);
        assert!(h.game_mut().play_mut().is_some(), "fly");
        h.0.input(|i| i.press(Button::Mouse(MouseButton::Middle)));
        h.advance(1.0 / 60.0, &Keys::default());
        assert!(
            h.game_mut().play_mut().is_some_and(|p| p.pause.is_some()),
            "pause"
        );
        let aim = h.game_mut().progress.aim;
        click_on(&mut h, Click::Entry(4));
        assert_ne!(
            h.game_mut().progress.aim,
            aim,
            "aim assist from the pause menu"
        );
        click_on(&mut h, Click::Entry(5));
        assert!(matches!(h.game_mut().screen, Screen::Menu), "quit to menu");
        // A trial, lost, flown again from the results, then back to the menu.
        click_on(&mut h, entry(Item::Trials));
        click_on(&mut h, Click::Go);
        for again in [true, false] {
            if let Some(p) = h.game_mut().play_mut() {
                p.sortie.outcome = Outcome::Lost("test".to_string());
            }
            h.advance(4.0, &Keys::default());
            assert!(h.game_mut().summary().is_some(), "results");
            click_on(&mut h, if again { Click::Again } else { Click::Go });
        }
        assert!(
            matches!(h.game_mut().screen, Screen::Menu),
            "results to menu"
        );
        // The tutorial's lessons, the field guide's pages.
        click_on(&mut h, entry(Item::HowTo));
        click_on(&mut h, Click::Row(2));
        assert!(
            matches!(h.game_mut().screen, Screen::HowTo(2)),
            "lesson row"
        );
        click_on(&mut h, Click::Go);
        assert!(
            matches!(
                h.game_mut().screen,
                Screen::Pick {
                    purpose: Purpose::Lesson(1),
                    ..
                }
            ),
            "lesson pick"
        );
        click_on(&mut h, Click::Back);
        click_on(&mut h, Click::Back);
        click_on(&mut h, entry(Item::Guide));
        click_on(&mut h, Click::Page(1));
        assert!(
            matches!(h.game_mut().screen, Screen::Guide(1)),
            "guide page"
        );
        click_on(&mut h, Click::Back);
        assert!(matches!(h.game_mut().screen, Screen::Menu), "guide back");
    }
}

/// Every menu entry is on screen, above the footer and clear of its
/// neighbours, at every size: at 1920x1080 (1054 rows under a title bar)
/// QUIT once fell off the bottom.
#[test]
fn the_menu_fits_the_window() {
    for (w, hgt) in [
        (320, 240),
        (960, 540),
        (1280, 694),
        (1920, 1054),
        (2560, 1440),
    ] {
        let mut h = new_game(fresh_dir(&format!("menu-fit-{w}")), w, hgt);
        h.advance(0.5, &Keys::default());
        press(&mut h, KeyCode::Space);
        h.render();
        let lh = crate::hud::line_height(crate::hud::unit(&Layer::new(w, hgt)));
        let foot = hgt as i32 - lh * 2;
        let entries: Vec<[i32; 4]> =
            h.0.game()
                .hits()
                .iter()
                .filter(|(_, k)| matches!(k, Click::Entry(_)))
                .map(|(r, _)| *r)
                .collect();
        assert_eq!(entries.len(), MENU.len(), "{w}x{hgt}");
        for (i, r) in entries.iter().enumerate() {
            assert!(
                r[1] >= 0 && r[1] + r[3] <= foot,
                "{w}x{hgt}: entry {i} at {r:?}, footer at {foot}"
            );
            if let Some(next) = entries.get(i + 1) {
                assert!(
                    r[1] + r[3] <= next[1],
                    "{w}x{hgt}: entries {i} and {} overlap",
                    i + 1
                );
            }
        }
    }
}

/// A lock on a bird that has flown out of AUTO's range does not hold AUTO
/// back: a hostile bird close behind is taken instead, and the bird turns.
#[test]
fn auto_aim_drops_a_far_lock_for_a_near_bird() {
    let world = World::new(42, 1);
    let at = vec3(0.0, world.surface(0.0, 0.0) + 300.0, 0.0);
    let mut s = Sortie::new(
        world,
        Bird::new(PEREGRINE, at, 0.0, 22.0),
        Goal::DriveOff,
        at,
    );
    let far = s.add(
        PIGEON,
        Role::Lure,
        ENEMY_TEAM,
        "far",
        at + vec3(0.0, 0.0, -600.0),
        0.0,
    );
    let near = s.add(
        PIGEON,
        Role::Lure,
        ENEMY_TEAM,
        "near",
        at + vec3(50.0, 0.0, 100.0),
        0.0,
    );
    s.lock = Some(far);
    let mut aim = crate::assist::Aim::default();
    let t = crate::assist::Difficulty::Easy.tuning();
    crate::assist::steer(&s, Controls::default(), AimMode::Auto, &t, &mut aim);
    assert_eq!(
        aim.target,
        Some(near),
        "far lock {far} kept, pull {}",
        aim.pull
    );
    assert!(aim.pull > 0.0, "AUTO idles with a bird 112 m behind");
}

/// The prompts whose worlds the menu camera and the sortie openings are
/// checked in: the default prompt's, "test coast", "alpha cove" and "test
/// coast 1" onward, `n` in all.
fn prompts(n: usize) -> Vec<String> {
    [crate::game::DEFAULT_PROMPT, "test coast", "alpha cove"]
        .map(str::to_string)
        .into_iter()
        .chain((1..).map(|k| format!("test coast {k}")))
        .take(n)
        .collect()
}

/// The menus' camera circles above the valley, never through the woods
/// or under a hillside, all the way round, in the world of every prompt of
/// [`prompts`]`(8)`.
#[test]
fn the_menu_camera_stays_above_the_land() {
    let prompts = prompts(8);
    let seeds: Vec<u64> = prompts.iter().map(|p| seed::from_text(p)).collect();
    let failed = on_seeds(&seeds, menu_camera_clear);
    let named: Vec<(&String, &String)> = failed
        .iter()
        .filter_map(|(s, why)| Some((prompts.get(seeds.iter().position(|x| x == s)?)?, why)))
        .collect();
    assert!(failed.is_empty(), "the menu camera dips: {named:?}");
}

/// [`the_menu_camera_stays_above_the_land`] in world `seed`.
fn menu_camera_clear(seed: u64) -> Result<String, String> {
    let w = World::new(seed, 1);
    let mut lowest = f32::MAX;
    for k in 0..240 {
        let t = k as f32;
        let (eye, _) = crate::game::menu_eye(&w, t);
        let clear = eye.y - w.surface(eye.x, eye.z);
        ensure(clear > 80.0, || {
            format!("at {t} s: {clear:.0} m over the land")
        })?;
        lowest = lowest.min(clear);
    }
    Ok(format!("lowest {lowest:.0} m over the land"))
}

/// A sortie opens with its place in view against the land, every sortie of
/// every faction in the worlds of every prompt of [`prompts`]`(1)` (each
/// sortie in the prompt's seed xor its number): the bird starts on the side
/// of the site that puts the valley, not the open sea, behind what it flies
/// at.
#[test]
fn a_sortie_opens_facing_the_land() {
    let bases: Vec<u64> = prompts(1).iter().map(|p| seed::from_text(p)).collect();
    let failed = on_seeds(&bases, sorties_face_land);
    assert!(
        failed.is_empty(),
        "a sortie opens facing the sea: {failed:?}"
    );
}

/// [`a_sortie_opens_facing_the_land`] for the prompt seed `seed`.
fn sorties_face_land(seed: u64) -> Result<String, String> {
    let mut seen = 0;
    for f in campaign::FACTIONS {
        for (k, spec) in campaign::sorties(f).iter().enumerate() {
            let world = World::new(seed ^ k as u64, spec.season);
            let s = campaign::build(spec, world, PEREGRINE, seed ^ k as u64, Support::default());
            let p = s
                .player()
                .ok_or_else(|| format!("{f:?} sortie {k} ({}): no player", spec.title))?;
            let e = p.bird.path();
            let flat = vec3(e.x, 0.0, e.z).normalize_or_zero();
            let beyond = p.bird.pos + flat * 1200.0;
            let ground = s.world.height(beyond.x, beyond.z);
            ensure(ground > 0.0, || {
                format!(
                    "{f:?} sortie {k} ({}): the view ahead ends {ground:.0} m under the sea",
                    spec.title
                )
            })?;
            seen += 1;
        }
    }
    // (as main had it: the campaign's sorties, not an empty list, are checked)
    ensure(seen > 8, || format!("only {seen} sorties to look at"))?;
    Ok(format!("{seen} sorties face the land"))
}
