//! `--bot`: deterministic input through the same movement the player gets,
//! at about 60 Hz with jitter.

use crate::body::{self, Brush, Intent};
use crate::field::Spot;
use crate::game::Run;
use glam::{Vec2, Vec3, vec3};
use seed::num::angle_delta;
use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// Hop the slab, strafing well, the target speed climbing to 1400 u/s.
    Flat,
    /// Hop straight along a big gallery's floor, no strafing.
    Steps,
    /// Drop on a range, surf the face it lands on, hop the valley after.
    Surf,
    /// A minute of play: standing, hopping the gallery, surfing, then a
    /// fall onto the roof with no jump (the cut).
    Tour,
}

impl Scene {
    pub const ALL: [Scene; 3] = [Scene::Flat, Scene::Steps, Scene::Surf];
    pub fn name(self) -> &'static str {
        match self {
            Scene::Flat => "flat",
            Scene::Steps => "gallery",
            Scene::Surf => "surf",
            Scene::Tour => "tour",
        }
    }
}

/// The bot's hands: what it presses on this tick.
pub struct Hands {
    scene: Scene,
    /// On the tour: the part it is in (0 stand, 1 hop, 2 surf, 3 fall).
    part: u8,
    side: f32,
    since_ramp: u32,
    face: Option<Vec3>,
    /// Steering like a plain player rather than perfectly: the mouse is
    /// read once a 60 Hz frame, aimed in whole PLAIN_STEP steps at the way
    /// it goes (by feel), and the game spreads each frame's turn over the
    /// frame's ticks; it decides which side to strafe on what it saw
    /// PLAIN_LAG ticks ago. The headings seen, oldest first.
    plain: Option<std::collections::VecDeque<f32>>,
    /// The frame's turn being spread: the turn each tick, and the tick the
    /// frame ends on.
    aim: (f32, u64),
}

/// A plain player decides this many ticks late (150 ms)...
const PLAIN_LAG: usize = 15;
/// ... and moves the view in steps this big (rad: one degree).
const PLAIN_STEP: f32 = std::f32::consts::PI / 180.0;

/// The eye's yaw (`view::Eye`'s) that looks the way `v` goes.
fn heading(v: Vec3) -> f32 {
    view::Eye::looking(Vec3::ZERO, v.with_y(0.0)).yaw
}

impl Hands {
    pub fn new(scene: Scene) -> Hands {
        Hands {
            scene,
            part: 0,
            side: -1.0,
            since_ramp: 0,
            face: None,
            plain: None,
            aim: (0.0, 0),
        }
    }

    /// Hands that steer like a plain player (late and coarse).
    #[cfg(test)]
    pub fn plain(scene: Scene) -> Hands {
        Hands {
            plain: Some(std::collections::VecDeque::new()),
            ..Hands::new(scene)
        }
    }

    pub fn intent(&mut self, run: &mut Run, secs: f32) -> Intent {
        let b = run.body;
        let speed = b.hspeed();
        let mut i = Intent {
            yaw: run.intent.yaw,
            jump: true,
            ..Intent::default()
        };
        let (start, _) = Spot::Start.at_in(run.cell);
        if self.scene == Scene::Tour {
            let part = TOUR.iter().filter(|&&t| secs >= t).count() as u8;
            if part != self.part {
                self.part = part;
                match part {
                    1 => steps_start(run),
                    2 => {
                        self.since_ramp = 0;
                        run.put(Spot::Surf);
                    }
                    3 => run.put(Spot::Top),
                    _ => {}
                }
            }
            let scene = match part {
                1 => Scene::Steps,
                2 => Scene::Surf,
                // Standing, and the fall: no keys.
                _ => {
                    return Intent {
                        yaw: run.intent.yaw,
                        ..Intent::default()
                    };
                }
            };
            self.scene = scene;
            let i = self.intent(run, secs);
            self.scene = Scene::Tour;
            return i;
        }
        match self.scene {
            Scene::Flat => {
                let target = 1400.0;
                if (run.pos() - start).length() > 635.0 {
                    // Too far out (635 m): back to the start, speed kept,
                    // still going down the canyon.
                    let v = run.body.hspeed();
                    run.put(Spot::Start);
                    let along = Spot::Start.at_in(run.cell).1;
                    run.body.vel = body::basis(along).0 * v;
                }
                self.strafe(run, &mut i, target, vec2(start.x, start.z));
            }
            Scene::Steps => {
                self.since_ramp += 1;
                if self.since_ramp > 1000 || (b.ground.is_some() && speed < 300.0) {
                    self.since_ramp = 0;
                    steps_start(run);
                }
                i.yaw = run.safe.1;
                if run.tick < 2 {
                    i.yaw = Spot::Start.at_in(run.cell).1;
                }
            }
            Scene::Tour => {}
            Scene::Surf => {
                self.since_ramp += 1;
                if self.since_ramp > 1200 {
                    self.since_ramp = 0;
                    run.put(Spot::Surf);
                }
                if let Some(n) = b.surf.or(if b.ground.is_none() && run.pos().y > 7.62 {
                    self.face
                } else {
                    None
                }) {
                    // On a face (or between touches of it): the strafe key
                    // into it (the face's level line ahead, its normal to
                    // the left), looking a little down its slope.
                    self.face = Some(n);
                    let h = Vec2::new(n.x, n.z).normalize_or(Vec2::X);
                    i.yaw = heading(vec3(-h.y, 0.0, h.x)) - 0.45;
                    i.side = 1.0;
                    i.jump = false;
                } else {
                    self.face = None;
                    self.strafe(run, &mut i, 1600.0, vec2(start.x, start.z));
                }
            }
        }
        i
    }

    /// Strafing up to `target` (see within).
    fn strafe(&mut self, run: &Run, i: &mut Intent, target: f32, home: Vec2) {
        // As a player strafes down a canyon: looking where it goes, the
        // strafe key held on the side it wants to curve to, curving back
        // and forth about the line through `home` along the gallery.
        let b = run.body;
        let along = Spot::Start.at_in(run.cell).1;
        let ahead = body::basis(along).0;
        let dir = Vec2::new(ahead.x, ahead.z);
        let off = Vec2::new(run.pos().x, run.pos().z) - home;
        let lateral = off.x * dir.y - off.y * dir.x;
        // The heading it wants: down the gallery, turned back toward the
        // line (15 m off it, as far back as it turns).
        let want = along - (lateral / 15.24).clamp(-0.5, 0.5);
        let now = if b.hspeed() > 1.0 {
            heading(b.vel)
        } else {
            along
        };
        // What it decides on, and where it looks.
        let (have, look) = match &mut self.plain {
            Some(seen) => {
                seen.push_back(now);
                if seen.len() > PLAIN_LAG {
                    seen.pop_front();
                }
                // A new 60 Hz frame: aim again, and turn there over the
                // frame's ticks, as the game spreads a frame's mouse.
                let tick = run.tick;
                if tick >= self.aim.1 {
                    let end = ((tick * 60 / 100 + 1) * 100).div_ceil(60).max(tick + 1);
                    let to = (now / PLAIN_STEP).round() * PLAIN_STEP;
                    let turn = angle_delta(run.intent.yaw, to);
                    self.aim = (turn / (end - tick) as f32, end);
                }
                (
                    seen.front().copied().unwrap_or(now),
                    run.intent.yaw + self.aim.0,
                )
            }
            None => (now, now),
        };
        let turn = angle_delta(have, want);
        i.yaw = look;
        if b.ground.is_some() {
            self.side = if turn > 0.0 { -1.0 } else { 1.0 };
            return;
        }
        // Switch sides once it has turned past what it wanted.
        if (turn < -0.08 && self.side < 0.0) || (turn > 0.08 && self.side > 0.0) {
            self.side = -self.side;
        }
        i.side = if b.hspeed() < target { self.side } else { 0.0 };
    }
}

/// On the big gallery's floor, hopping along it at 520 u/s.
fn steps_start(run: &mut Run) {
    let (p, yaw) = Spot::Start.at_in(run.cell);
    run.put_at(p, yaw);
    run.body.vel = body::basis(yaw).0 * 520.0;
}

fn vec2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// What one run measured.
#[derive(Default)]
pub struct Report {
    pub hop_ticks: Vec<u64>,
    /// Ticks spent surfing a face.
    pub surf_ticks: u32,
    /// The fastest it went (u/s).
    pub speed_max: f32,
    pub landings: u64,
    pub strafes: u32,
    pub speed_end: f32,
    pub misses: u32,
}

pub fn simulate(scene: Scene, secs: f32) -> Report {
    simulate_in(Hands::new(scene), secs, (0, 0))
}

/// The tour's parts start at these seconds (hop, surf, fall).
const TOUR: [f32; 3] = [8.0, 30.0, 50.0];

/// [`simulate`] with the spots in the region of `cell`.
pub fn simulate_in(mut hands: Hands, secs: f32, cell: (i32, i32)) -> Report {
    let mut run = Run::new();
    let scene = hands.scene;
    run.cell = cell;
    let start_spot = match scene {
        Scene::Flat | Scene::Steps | Scene::Tour => Spot::Start,
        Scene::Surf => Spot::Surf,
    };
    run.put(start_spot);
    if scene == Scene::Steps {
        steps_start(&mut run);
    }
    // The frame jitter's draws.
    let mut jitters = seed::Rng::new(0x5eed);
    let mut rep = Report::default();
    let end_ns = (f64::from(secs) * 1e9) as u64;
    let mut next_frame = 0u64;
    let mut takeoff = None;
    let mut was: Option<crate::body::Body> = None;
    let trace = std::env::var_os("FRACTAL_SURF_TRACE").is_some();
    while next_frame < end_ns {
        let jitter = f64::from(jitters.bipolar()) * 3e6;
        next_frame = (next_frame + (16_666_667.0 + jitter) as u64).min(end_ns);
        let secs_now = next_frame as f32 * 1e-9;
        run.play_to(next_frame, |run| {
            if run.tally.last_takeoff != takeoff {
                if let (Some(prev), Some(now)) = (takeoff, run.tally.last_takeoff) {
                    rep.hop_ticks.push(now - prev);
                }
                takeoff = run.tally.last_takeoff;
            }
            if let Some(was) = was
                && trace
                && (was.ground.is_some() != run.body.ground.is_some()
                    || (was.hspeed() - run.body.hspeed()).abs() > 20.0)
            {
                eprintln!(
                    "t{} pos {:.0?} v {:.0?} ground {} fwd {}",
                    run.tick,
                    run.body.pos,
                    run.body.vel,
                    run.body.ground.is_some(),
                    run.intent.fwd
                );
            }
            was = Some(run.body);
            rep.surf_ticks += u32::from(run.surfing);
            rep.speed_max = rep.speed_max.max(run.body.hspeed());
            hands.intent(run, secs_now)
        });
    }
    let t = &run.tally;
    rep.landings = t.landings;
    rep.strafes = t.strafes;
    rep.misses = t.misses;
    rep.speed_end = run.body.hspeed();
    rep
}

fn hist(v: &[u64]) -> String {
    let mut c: Vec<(u64, usize)> = Vec::new();
    for &x in v {
        match c.iter_mut().find(|e| e.0 == x) {
            Some(e) => e.1 += 1,
            None => c.push((x, 1)),
        }
    }
    c.sort();
    c.iter()
        .map(|(k, n)| format!("{k}x{n}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The first angle (0.1 deg steps from 40) that is not stood on.
pub fn surf_angle() -> (f32, f32) {
    let mut last_stand = 0.0;
    for k in 0..200 {
        let deg = 40.0 + k as f32 * 0.1;
        let w = 2000.0;
        let h = w * deg.to_radians().tan();
        let world = [Brush::prism(
            vec![Vec2::new(-w, 0.0), Vec2::new(0.0, 0.0), Vec2::new(-w, h)],
            -1e5,
            1e5,
        )];
        let x = -1000.0;
        let mut b = body::Body::at(vec3(x, h * (-(x - 16.0)) / w + 30.0, 0.0));
        let mut ground = false;
        for _ in 0..100 {
            b.step(&world, Intent::default(), &body::Convars::surf());
            ground |= b.ground.is_some();
        }
        if ground {
            last_stand = deg;
        } else {
            return (last_stand, deg);
        }
    }
    (last_stand, f32::NAN)
}

/// Air-strafe gain per hop with perfect strafing from `v0`, in theory
/// (v^2 grows by the cap squared each air tick) and in the body.
pub fn perfect_gain(v0: f32, cv: &body::Convars) -> (f32, f32) {
    let ticks = body::flat_hop_ticks(cv);
    let air = ticks.saturating_sub(1) as f32;
    let theory = (v0 * v0 + cv.air_cap * cv.air_cap * air).sqrt() - v0;
    let floor = [Brush::cuboid(vec3(-1e6, -64.0, -1e6), vec3(1e6, 0.0, 1e6))];
    let mut b = body::Body::at(Vec3::ZERO);
    b.ground = Some(Vec3::Y);
    b.vel = vec3(0.0, 0.0, v0);
    let mut takeoffs = Vec::new();
    for _ in 0..(ticks * 3) {
        let i = Intent {
            yaw: heading(b.vel),
            side: 1.0,
            // Release in flight: stock movement needs a fresh press.
            jump: b.ground.is_some(),
            ..Intent::default()
        };
        if b.step(&floor, i, cv) == Some(body::Event::Jump) {
            takeoffs.push(b.hspeed());
        }
    }
    let measured = match takeoffs.as_slice() {
        [a, c, ..] => c - a,
        _ => f32::NAN,
    };
    (theory, measured)
}

pub fn main(secs: f32) -> String {
    let mut s = String::new();
    let cv = body::Convars::surf();
    let _ = writeln!(
        s,
        "# fractal-surf --bot ({secs} s a run; frames 60 Hz +-3 ms)"
    );
    let _ = writeln!(
        s,
        "flat hop (surf preset): {} ticks",
        body::flat_hop_ticks(&cv)
    );
    let (stand, surf) = surf_angle();
    let _ = writeln!(
        s,
        "standable up to {stand:.1} deg; {surf:.1} deg is a surf (range faces are 54.74 deg)"
    );
    for (name, cv) in [
        ("surf", body::Convars::surf()),
        ("stock", body::Convars::stock()),
    ] {
        for v in [250.0, 500.0, 1000.0] {
            let (th, me) = perfect_gain(v, &cv);
            let _ = writeln!(
                s,
                "perfect strafe, one hop from {v} u/s on {name}: +{th:.1} u/s in theory, {me:+.1} measured"
            );
        }
    }
    let _ = writeln!(s);
    let _ = writeln!(
        s,
        "| scene | hop ticks | landings | surf ticks | strafes | misses | peak speed | end speed |"
    );
    let _ = writeln!(s, "|---|---|---|---|---|---|---|---|");
    for scene in Scene::ALL {
        let r = simulate(scene, secs);
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {} | {} | {:.0} | {:.0} |",
            scene.name(),
            hist(&r.hop_ticks),
            r.landings,
            r.surf_ticks,
            r.strafes,
            r.misses,
            r.speed_max,
            r.speed_end
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_is_measured_even_when_each_hop_needs_a_new_press() {
        for cv in [body::Convars::stock(), body::Convars::surf()] {
            for speed in [250.0, 500.0, 1000.0] {
                let (_, measured) = perfect_gain(speed, &cv);
                assert!(measured.is_finite(), "missing second takeoff: {cv:?}");
            }
        }
    }

    /// Building speed, as a plain player would: hold Space, strafe down
    /// the home canyon with a 60 Hz mouse in whole degrees and decisions
    /// 150 ms late. Within 20 s it passes 750 u/s on the real field (the
    /// surf preset; a pool's wall met with the box hull costs it speed, as
    /// in CS:S), within 30 s 800, and the canyon is long and open enough
    /// that it is still going at the end.
    #[test]
    fn a_plain_player_builds_speed_down_the_canyon() {
        let hands = || Hands::plain(Scene::Flat);
        let early = simulate_in(hands(), 20.0, (0, 0));
        assert!(
            early.speed_max > 750.0,
            "at most {:.0} u/s in 20 s",
            early.speed_max
        );
        let r = simulate_in(hands(), 30.0, (0, 0));
        assert!(
            r.speed_max > 800.0,
            "at most {:.0} u/s in 30 s",
            r.speed_max
        );
        assert!(
            r.speed_end > 500.0,
            "down to {:.0} u/s by 30 s ({} misses)",
            r.speed_end,
            r.misses
        );
    }

    /// The testers' routes (the second tester's wedge.txt): from each start,
    /// W and Space held, the strafe key switched every six seconds with a
    /// small turn each second, a minute. A body that reports speed
    /// travels: over every second it moves at least a quarter of what its
    /// speed says (the bug: pinned in a crease or a hair inside a face, the
    /// HUD at 1236 or 4000 u/s, the scenery frozen until R).
    #[test]
    fn a_fast_body_is_never_pinned() {
        for spot in Spot::ALL {
            pinned_route(spot);
        }
    }

    fn pinned_route(spot: Spot) {
        let mut run = Run::new();
        run.put(spot);
        let rate = run.cv.tickrate.per_second() as u64;
        let mut window: Vec<(Vec3, f32)> = Vec::new();
        for tick in 0..60 * rate {
            let second = tick / rate;
            let side: f32 = if (second / 6).is_multiple_of(2) {
                -1.0
            } else {
                1.0
            };
            if tick % rate == 0 {
                run.intent.yaw += (12.0 * 0.05 * side).to_radians();
            }
            run.intent = Intent {
                yaw: run.intent.yaw,
                fwd: 1.0,
                side,
                jump: true,
                ..Intent::default()
            };
            run.step();
            window.push((run.body.pos, run.body.hspeed()));
            if window.len() as u64 > rate {
                window.remove(0);
            }
            if window.len() as u64 == rate {
                let mean = window.iter().map(|w| w.1).sum::<f32>() / rate as f32;
                let moved = window
                    .first()
                    .zip(window.last())
                    .map_or(0.0, |(a, b)| (b.0 - a.0).length());
                assert!(
                    mean < 300.0 || moved >= 0.25 * mean,
                    "{} start, pinned at second {second}: {mean:.0} u/s on the HUD, moved {moved:.0} u in a second, at {:?}",
                    spot.name(),
                    run.body.pos
                );
            }
        }
    }

    /// On the real field: the bot hops the gallery's hop line (pads, ramps,
    /// troughs and their pools) again and again without missing a jump.
    #[test]
    fn the_bot_hops_the_real_gallery_floor() {
        let r = simulate(Scene::Steps, 6.0);
        assert!(r.hop_ticks.len() >= 4, "hops {:?}", r.hop_ticks);
        assert_eq!(r.misses, 0, "hops {:?}", r.hop_ticks);
        assert!(r.landings >= 4, "{} landings", r.landings);
    }

    /// On the real field: dropped over a big gallery's wall, the bot lands
    /// on the 54 deg face and surfs it.
    #[test]
    fn the_bot_surfs_the_real_gallery_wall() {
        let r = simulate(Scene::Surf, 4.0);
        assert!(r.surf_ticks > 50, "surfed {} ticks", r.surf_ticks);
    }
}
