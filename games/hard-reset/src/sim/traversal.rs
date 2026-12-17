//! Plan in metres, then feed one velocity per tick to Surf. Never set the
//! player's position here. Check the remaining corridor again as props move.
use super::{Cmd, DT, Sim, Vec3, WIDTH, body, metres, vec3};
use crate::space::Space;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Route {
    lip: Vec3,
    crest: Vec3,
    across: Vec3,
    landing: Vec3,
    rise_speed: f32,
    phase: u8,
    // Running routes have a full planar displacement for every 10 ms
    // step, including the last step of each segment. None is a hand pull.
    #[serde(default)]
    stride: Option<Vec3>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Traversal {
    route: Option<Route>,
    blend: f32,
}

impl super::World {
    pub(crate) fn traversal_valid(&self) -> bool {
        (0.0..=1.0).contains(&self.traversal.blend)
            && self
                .traversal
                .route
                .is_none_or(|r| self.traversal.blend > 0.0 && r.valid(self.body.feet))
    }
}

fn corridor(space: &Space, a: Vec3, b: Vec3, h: f32) -> bool {
    !space
        .sweep(
            a,
            b - a,
            vec3(-WIDTH, 0.0, -WIDTH),
            vec3(WIDTH, h, WIDTH),
            0,
        )
        .blocked
}

fn stands(space: &Space, p: Vec3) -> bool {
    let floor = space.ray(p, Vec3::NEG_Y * 0.055);
    !floor.inside && floor.blocked && floor.normal.y >= body::STANDABLE
}

impl Route {
    fn edge(
        space: &Space,
        p: Vec3,
        dir: Vec3,
        h: f32,
        distance: f32,
        low: f32,
    ) -> Option<(Vec3, Vec3)> {
        // Sweep a vertical line to find even a thin rail. Look down just
        // behind the face, not at the far edge of a guessed obstacle depth.
        let wall = space.sweep(p, dir * distance, Vec3::Y * low, Vec3::Y * h, 0);
        if wall.inside
            || !wall.blocked
            || wall.normal.y.abs() > 0.22
            || wall.normal.dot(dir) > -0.55
        {
            return None;
        }
        let reach = h * 1.17;
        let above = wall.end + dir * 0.013 + Vec3::Y * reach;
        let top = space.ray(above, Vec3::NEG_Y * reach);
        if top.inside || !top.blocked || top.normal.y < body::STANDABLE {
            return None;
        }
        (top.end.y - p.y >= low).then_some((top.end, wall.normal))
    }

    fn plan(space: &Space, p: Vec3, dir: Vec3, h: f32) -> Option<Self> {
        let (lip, _) = Self::edge(space, p, dir, h, 0.83, 0.47)?;
        let rise = lip.y - p.y;
        let low = rise <= h * 0.60;
        let crest = p + Vec3::Y * (rise + 0.085);
        if !corridor(space, p, crest, h) {
            return None;
        }
        // Prefer clearing a low narrow obstacle. Otherwise pull onto a
        // supported shelf; don't land on the very edge of a thin fence.
        if low {
            for distance in [0.78, 1.18] {
                let across = lip + dir * distance + Vec3::Y * 0.085;
                let floor = space.ray(across, Vec3::NEG_Y * (rise + 0.52));
                if !floor.inside && floor.blocked && floor.end.y < lip.y - 0.25 {
                    let route = Self {
                        lip,
                        crest,
                        across,
                        landing: floor.end + Vec3::Y * 0.016,
                        rise_speed: 6.8,
                        phase: 0,
                        stride: None,
                    };
                    if route.clear(space, p, h) {
                        return Some(route);
                    }
                }
            }
        }
        let landing = lip + dir * (WIDTH + 0.09) + Vec3::Y * 0.016;
        let route = Self {
            lip,
            crest,
            across: landing + Vec3::Y * 0.069,
            landing,
            rise_speed: if rise > h * 0.85 { 3.55 } else { 5.0 },
            phase: 0,
            stride: None,
        };
        route.clear(space, p, h).then_some(route)
    }

    // At speed the hull, not the player's centre, must already be up
    // when it reaches the face. Put all three corners on tick boundaries
    // so Surf can take a whole forward step even on a change of slope.
    fn running(space: &Space, p: Vec3, flat: Vec3, h: f32, up: f32, gravity: f32) -> Option<Self> {
        let speed = flat.length();
        let dir = flat / speed;
        let stride = flat * DT;
        let step = stride.length();
        let look = (0.5 + speed * 0.14).min(6.0);
        let low = if up.abs() > 0.1 { 0.08 } else { 0.47 };
        let (lip, normal) = Self::edge(space, p, dir, h, look, low)?;
        let range = (lip - p).dot(dir);
        let margin = WIDTH * (normal.x.abs() + normal.z.abs()) / -normal.dot(dir);
        let contact = (range - margin - 0.035) / step;
        let rise = lip.y + 0.085 - p.y;
        // A late approach can use the fraction of a tick over the lip
        // only if the whole diagonal hull sweep below still clears it.
        let ticks = contact.floor().max((rise / (15.0 * DT)).ceil());
        if ticks > contact.ceil() {
            return None;
        }
        let time = ticks * DT;
        // Leave a jump alone when it will already be clear by contact.
        if up * time - gravity * time * time * 0.5 >= rise {
            return None;
        }
        let crest = p + stride * ticks + Vec3::Y * rise;
        if !corridor(space, p, crest, h) {
            return None;
        }
        for beyond in [0.78, 1.18] {
            let across = p + stride * ((range + beyond) / step).ceil() + Vec3::Y * rise;
            let floor = space.ray(across, Vec3::NEG_Y * 2.0);
            if floor.inside || !floor.blocked || floor.normal.y < body::STANDABLE {
                continue;
            }
            let drop = across.y - floor.end.y - 0.016;
            if drop <= 0.0 {
                continue;
            }
            let down = (drop / (7.5 * DT)).ceil();
            let landing = across + stride * down - Vec3::Y * drop;
            let route = Self {
                lip,
                crest,
                across,
                landing,
                rise_speed: rise / time,
                phase: 0,
                stride: Some(stride),
            };
            if route.clear(space, p, h) {
                return Some(route);
            }
        }
        None
    }

    // Check stored data separately from clearance: a destination that
    // becomes obstructed is a normal interruption, not a corrupt save.
    fn valid(self, p: Vec3) -> bool {
        let drop = self.across - self.landing;
        let range = if let Some(step) = self.stride {
            if step.y != 0.0
                || !(0.075..=2.5).contains(&step.length())
                || !(0.0..=15.0).contains(&self.rise_speed)
                || !Self::aligned(self.across - self.crest, step)
                || !Self::aligned(-drop, step)
            {
                return false;
            }
            15.0
        } else {
            if !(3.0..=7.0).contains(&self.rise_speed)
                || drop.x.abs() >= 0.003
                || drop.z.abs() >= 0.003
            {
                return false;
            }
            3.5
        };
        self.phase <= 2
            && [self.crest, self.across, self.landing, self.lip]
                .iter()
                .all(|v| v.is_finite() && v.distance(p) <= range)
            && (self.crest.y - self.lip.y - 0.085).abs() < 0.003
            && (self.crest.y - self.across.y).abs() < 0.003
            && (0.0..=2.0).contains(&drop.y)
    }

    fn aligned(delta: Vec3, step: Vec3) -> bool {
        let ticks = (delta.dot(step) / step.length_squared()).round();
        let flat = vec3(delta.x, 0.0, delta.z);
        ticks >= 1.0 && flat.distance(step * ticks) < 0.01
    }

    fn clear(self, space: &Space, p: Vec3, h: f32) -> bool {
        if !self.valid(p)
            || !stands(space, self.landing)
            || (self.phase == 0 && !stands(space, self.lip + Vec3::Y * 0.01))
        {
            return false;
        }
        let mut from = p;
        for to in [self.crest, self.across, self.landing]
            .into_iter()
            .skip(usize::from(self.phase))
        {
            if !corridor(space, from, to, h) {
                return false;
            }
            from = to;
        }
        true
    }

    fn velocity(&mut self, p: Vec3, flat: Vec3) -> Option<Vec3> {
        for _ in 0..3 {
            let (target, rate) = match self.phase {
                0 => (self.crest, self.rise_speed),
                1 => (self.across, flat.length().max(4.2)),
                2 => (self.landing, 5.8),
                _ => return None,
            };
            let delta = target - p;
            if let Some(step) = self.stride {
                // Do not steer back onto a stale path after an impulse.
                if step.distance(flat * DT) > 0.0001 {
                    return None;
                }
                if delta.length() > 0.01 {
                    if !Self::aligned(delta, step) {
                        return None;
                    }
                    let ticks = (delta.dot(step) / step.length_squared()).round();
                    let vertical = delta.y / (ticks * DT);
                    if vertical.abs() > 15.1 {
                        return None;
                    }
                    return Some(flat + Vec3::Y * vertical);
                }
            } else if delta.length() > 0.002 {
                return Some((delta / DT).clamp_length_max(rate));
            }
            self.phase += 1;
        }
        None
    }
}

impl Sim {
    pub fn traversing(&self) -> f32 {
        let t = self.w.traversal.blend;
        t * t * (3.0 - 2.0 * t)
    }

    pub(super) fn running_vault(&self) -> bool {
        self.w.traversal.route.is_some_and(|r| r.stride.is_some())
    }

    pub(super) fn traverse(&mut self, c: Cmd, wish: Vec3, gravity: f32) -> Option<Vec3> {
        let p = metres(self.mover.pos);
        let h = self.w.avatar.height;
        let active = self.w.traversal.route.take();
        let trying = c.jump
            && c.fwd > 0.0
            && !c.dash
            && !c.crouch
            && !c.prone
            && !self.mover.ducked
            && !self.mover.ducking
            && self.held.is_none()
            && self.ground_velocity.length_squared() < 0.0001;
        let mut velocity = None;
        if trying {
            let v = metres(self.mover.vel);
            let flat = vec3(v.x, 0.0, v.z);
            let gravity = (gravity * body::U2M).max(0.01);
            let route = match active {
                Some(r) => r.clear(&self.space, p, h).then_some(r),
                None if flat.length() >= 8.0 => {
                    // Keep the incoming heading, not just its magnitude. If
                    // there's no safe runway, let normal Surf movement win.
                    if flat.normalize_or_zero().dot(wish) >= 0.8 {
                        Route::running(&self.space, p, flat, h, v.y, gravity)
                    } else {
                        None
                    }
                }
                None => {
                    // Don't interrupt a jump that will clear the obstacle
                    // naturally. Catch a higher ledge before the wall clips
                    // away the incoming horizontal velocity.
                    let up = v.y.max(0.0);
                    let free_rise = 0.5 * up * up / gravity;
                    Route::plan(&self.space, p, wish, h).filter(|r| r.lip.y - p.y > free_rise)
                }
            };
            if let Some(mut route) = route {
                velocity = route.velocity(p, flat).filter(|drive| {
                    route.stride.is_none() || corridor(&self.space, p, p + *drive * DT, h)
                });
                if velocity.is_some() {
                    self.reach_for(route.lip);
                    self.w.traversal.route = Some(route);
                }
            }
        }
        let t = &mut self.w.traversal.blend;
        *t = (*t + if velocity.is_some() { 0.10 } else { -0.08 }).clamp(0.0, 1.0);
        if active.is_some() && velocity.is_none() {
            self.gesture = 0;
        }
        velocity
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Block, Kind, Prop};
    use crate::tests::arena;
    use surf::body::units;

    fn slab(id: u32, pos: Vec3, half: Vec3) -> Prop {
        Prop {
            id,
            pos,
            kind: Kind::Fixed,
            parts: vec![Block {
                half,
                solid: true,
                ..Block::default()
            }],
            ..Prop::default()
        }
    }

    fn approach(speed: f32) -> (Sim, Cmd) {
        let mut sim = arena();
        sim.w
            .props
            .push(slab(1, vec3(0.0, 0.4, -2.08), vec3(1.0, 0.4, 0.08)));
        sim.space.sync(&sim.w.props);
        sim.mover.ground = Some(Vec3::Y);
        sim.w.body.ground = true;
        sim.w.body.vel = Vec3::NEG_Z * speed;
        sim.mover.vel = units(sim.w.body.vel);
        let input = Cmd {
            jump: true,
            fwd: 1.0,
            ..Cmd::default()
        };
        (sim, input)
    }

    #[test]
    fn running_vault_moves_a_full_stride_every_tick_at_any_frame_rate() {
        use std::time::Duration;
        let run = |speed, fps| {
            let (mut sim, input) = approach(speed);
            let mut clock = window::Clock::new(100, 20);
            let mut last = Duration::ZERO;
            let mut history = Vec::new();
            let mut landed = false;
            let mut lip = None;
            for n in 1..=fps / 2 {
                let now = Duration::from_secs_f64(n as f64 / fps as f64);
                for _ in 0..clock.advance(now - last) {
                    let old = sim.w.body.feet;
                    sim.tick(input);
                    let b = sim.w.body;
                    let measured = (old.z - b.feet.z) / DT;
                    assert!((speed - measured).abs() < 0.005);
                    assert!((b.vel.z + measured).abs() < 0.005);
                    assert!((b.feet.y - old.y).abs() <= 0.151);
                    assert!(corridor(&sim.space, old, b.feet, b.height));
                    assert!(sim.w.traversal_valid());
                    if sim.running_vault() {
                        let contact = b.hand.unwrap();
                        assert_eq!(*lip.get_or_insert(contact), contact);
                        if b.ground && b.feet.z < -3.2 {
                            landed = true;
                        }
                    }
                    history.push((b.feet, b.vel));
                }
                last = now;
            }
            assert!(landed && sim.w.time == 50);
            history
        };
        for speed in [20.0, 25.0, 30.0] {
            let reference = run(speed, 60);
            assert_eq!(reference, run(speed, 30));
            assert_eq!(reference, run(speed, 144));
        }
    }

    #[test]
    fn releasing_jump_after_one_vault_step_does_not_launch_the_runner() {
        let (mut sim, input) = approach(25.0);
        let start = sim.w.body.feet;
        sim.tick(input);
        let lifted = sim.w.body.feet;
        assert!(sim.running_vault() && lifted.y > start.y);
        let release = Cmd {
            jump: false,
            ..input
        };
        sim.tick(release);
        let b = sim.w.body;
        assert!(!sim.running_vault());
        assert!(b.vel.y < 0.0 && b.feet.y <= lifted.y);
        assert!((b.vel.z + 25.0).abs() < 0.001);
        assert!((lifted.z - b.feet.z - 25.0 * DT).abs() < 0.001);

        // The same tap in open space must still produce a normal jump.
        let (mut open, _) = approach(25.0);
        open.w.props.clear();
        open.space.sync(&open.w.props);
        open.tick(input);
        let up = open.w.body.vel.y;
        open.tick(release);
        assert!(open.w.body.vel.y > 0.0 && open.w.body.vel.y < up);
    }

    #[test]
    fn vault_cancellation_preserves_an_incoming_airborne_ascent() {
        let (mut sim, input) = approach(25.0);
        sim.mover.ground = None;
        sim.w.body.ground = false;
        sim.w.body.vel.y = 3.0;
        sim.mover.vel = units(sim.w.body.vel);
        let gravity = sim.w.rules.movement().gravity * body::U2M;
        sim.tick(input);
        assert!(sim.running_vault());
        sim.tick(Cmd {
            jump: false,
            ..input
        });
        assert!(!sim.running_vault());
        assert!((sim.w.body.vel.y - (3.0 - 2.0 * gravity * DT)).abs() < 0.001);
    }

    #[test]
    fn running_vault_rechecks_the_landing_after_restore() {
        let (mut sim, input) = approach(25.0);
        sim.tick(input);
        assert!(sim.running_vault());
        let text = ron::ser::to_string(&sim.w).unwrap();
        let w = ron::from_str(&text).unwrap();
        sim.replace(w, sim.mover, None, sim.reach).unwrap();
        sim.tick(input);
        assert!(sim.running_vault());
        let route = sim.w.traversal.route.unwrap();
        sim.w
            .props
            .push(slab(2, route.landing + Vec3::Y, vec3(0.5, 1.0, 0.02)));
        sim.space.sync(&sim.w.props);
        sim.tick(input);
        assert!(!sim.running_vault());
        assert!(sim.space.clear(sim.w.body.feet, sim.w.avatar.height));
    }

    #[test]
    fn vault_and_climb_keep_the_hull_clear_and_preserve_approach_speed() {
        for (height, depth) in [(0.8, 0.16), (1.7, 1.8)] {
            let mut sim = arena();
            let half = vec3(1.0, height * 0.5, depth * 0.5);
            sim.w
                .props
                .push(slab(1, vec3(0.0, half.y, -0.5 - half.z), half));
            sim.space.sync(&sim.w.props);
            sim.mover.vel = units(Vec3::NEG_Z * 6.0);
            let input = Cmd {
                jump: true,
                fwd: 1.0,
                ..Cmd::default()
            };
            let mut crossed = false;
            for _ in 0..100 {
                let old = sim.w.body.feet;
                sim.tick(input);
                let feet = sim.w.body.feet;
                assert!(feet.distance(old) < 0.14);
                assert!(sim.space.clear(feet, sim.w.avatar.height));
                assert!((0.0..=1.0).contains(&sim.traversing()));
                if sim.w.body.ground && feet.z < -0.7 {
                    assert!(sim.w.body.vel.z < -5.9 && sim.traversing() > 0.0);
                    assert!(if depth < 0.5 {
                        feet.y < 0.1
                    } else {
                        feet.y > height
                    });
                    crossed = true;
                    break;
                }
            }
            assert!(crossed);
        }
    }

    #[test]
    fn low_ceiling_over_landing_prevents_a_pull() {
        let mut sim = arena();
        let ledge = slab(1, vec3(0.0, 0.6, -1.5), vec3(1.0, 0.6, 1.0));
        let ceiling = slab(2, vec3(0.0, 2.8, -1.6), vec3(1.0, 0.1, 0.9));
        sim.space.sync(&[ledge, ceiling]);
        assert!(Route::plan(&sim.space, sim.w.body.feet, Vec3::NEG_Z, 1.8).is_none());
    }

    #[test]
    fn landing_reverses_the_frame_change_before_each_auto_jump() {
        let mut sim = arena();
        let mut deck = slab(1, Vec3::Y * 0.3, vec3(12.0, 0.1, 2.0));
        deck.kind = Kind::Lift(Vec3::X * 30.0);
        deck.active = true;
        sim.w.props.push(deck);
        sim.space.sync(&sim.w.props);
        sim.place_player(Vec3::Y * 0.404);
        sim.mover.ground = Some(Vec3::Y);
        let mut launches = 0;
        for _ in 0..320 {
            let grounded = sim.mover.ground.is_some();
            sim.tick(Cmd {
                jump: true,
                ..Cmd::default()
            });
            if grounded && !sim.w.body.ground {
                launches += 1;
                assert!((sim.w.body.vel.x - sim.ground_velocity.x).abs() < 0.001);
                assert!(sim.w.body.vel.x > 0.0);
            }
        }
        assert!(launches >= 3);
    }

    #[test]
    fn invalid_pull_cannot_be_installed() {
        let mut sim = arena();
        sim.w
            .props
            .push(slab(1, vec3(0.0, 0.7, -1.5), vec3(1.0, 0.7, 1.0)));
        sim.space.sync(&sim.w.props);
        sim.tick(Cmd {
            jump: true,
            fwd: 1.0,
            ..Cmd::default()
        });
        let mut w = sim.w.clone();
        assert!(crate::save::valid(&w));
        let [_, _, climb] = w.body.gait;
        assert!(climb > 0.0 && climb == sim.traversing());
        if let Some(r) = &mut w.traversal.route {
            r.phase = u8::MAX;
        }
        assert!(!crate::save::valid(&w));
        assert!(sim.replace(w, sim.mover, None, sim.reach).is_err());
        assert!(sim.w.traversal_valid());
    }

    #[test]
    fn jump_inherits_only_one_platform_step() {
        let jump = |moving| {
            let mut sim = arena();
            let mut deck = slab(1, Vec3::Y * 0.3, vec3(1.0, 0.1, 1.0));
            deck.kind = Kind::Lift(vec3(2.0, 2.0, 0.0));
            deck.active = moving;
            sim.w.props.push(deck);
            sim.space.sync(&sim.w.props);
            sim.place_player(Vec3::Y * 0.404);
            sim.mover.ground = Some(Vec3::Y);
            sim.tick(Cmd {
                jump: true,
                ..Cmd::default()
            });
            sim.w.body
        };
        let a = jump(false);
        let b = jump(true);
        let inherited = b.vel - a.vel;
        assert!(inherited.x > 0.0 && inherited.y > 0.0);
        assert!((b.feet - a.feet).distance(inherited * DT) < 0.0001);
    }
}
