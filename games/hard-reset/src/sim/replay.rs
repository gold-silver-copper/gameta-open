//! Five map-local lines share one pose budget. The active line stays in
//! Session.route; swapping a selection never copies a recording.
use super::{Body, Cmd, MAX_RECORD, Route, Sim, Vec3, basis};
use serde::{Deserialize, Serialize};
use window::{Button, Input, KeyCode::*, MouseButton};

// Bound each sequence while decoding, before Session checks the shared
// budget. In particular, don't allocate from a file-supplied size hint.
pub(super) fn bounded<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Frames<T>(std::marker::PhantomData<T>);
    impl<'a, T: Deserialize<'a>> serde::de::Visitor<'a> for Frames<T> {
        type Value = Vec<T>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("bounded replay frames")
        }
        fn visit_seq<A: serde::de::SeqAccess<'a>>(self, mut seq: A) -> Result<Vec<T>, A::Error> {
            let mut out = Vec::new();
            while let Some(value) = seq.next_element()? {
                if out.len() == MAX_RECORD {
                    return Err(serde::de::Error::custom("Replay too long"));
                }
                out.push(value);
            }
            Ok(out)
        }
    }
    d.deserialize_seq(Frames::<T>(std::marker::PhantomData))
}

pub const NAMES: [&str; 5] = ["Arc", "Bolt", "Crest", "Drift", "Echo"];

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lines {
    pub active: usize,
    pub parked: [Option<Route>; NAMES.len()],
}

impl Lines {
    pub fn name(&self) -> &'static str {
        NAMES.get(self.active).copied().unwrap_or("Line")
    }

    pub fn parked_frames(&self) -> usize {
        self.parked.iter().flatten().map(|r| r.ghost.len()).sum()
    }

    pub fn capacity(&self) -> usize {
        MAX_RECORD.saturating_sub(self.parked_frames())
    }
}

impl Sim {
    pub fn line(&self, i: usize) -> Option<&Route> {
        if i == self.lines.active {
            Some(&self.route)
        } else {
            self.lines.parked.get(i)?.as_ref()
        }
    }

    pub fn select_line(&mut self, i: usize) {
        if i == self.lines.active || i >= NAMES.len() {
            return;
        }
        let Some(old) = self.lines.parked.get_mut(self.lines.active) else {
            return;
        };
        if self.route.start.is_some() {
            *old = Some(std::mem::take(&mut self.route));
        }
        self.lines.active = i;
        self.route = self
            .lines
            .parked
            .get_mut(i)
            .and_then(Option::take)
            .unwrap_or_default();
        self.stop_line();
    }

    pub fn stop_line(&mut self) {
        // Old tape offsets must not resume a different line on rewind.
        self.history.clear();
        self.running = false;
        self.qualified = false;
        self.elapsed = 0;
        self.tape.clear();
        self.controls.clear();
    }
}

// Sampled alongside the 20 Hz poses; these are not simulation commands.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Controls(u16, f32, f32);

impl Controls {
    pub fn sample(c: Cmd, head: f32, pitch: f32) -> Self {
        let mut bits = 0;
        for (i, down) in [
            c.fwd > 0.0,
            c.side < 0.0,
            c.fwd < 0.0,
            c.side > 0.0,
            c.jump,
            c.crouch,
            c.sprint,
            c.dash,
            c.prone,
            c.walk,
        ]
        .into_iter()
        .enumerate()
        {
            if down {
                bits |= 1 << i;
            }
        }
        Self(bits, head, pitch)
    }

    pub fn valid(&self) -> bool {
        self.0 < 1024 && self.1.abs() <= 1.52 && self.2.abs() <= 1.58
    }

    pub fn label(self) -> String {
        let mut text = String::new();
        for (i, name) in [
            "W", "A", "S", "D", "Jump", "Duck", "Run", "Dash", "Prone", "Walk",
        ]
        .into_iter()
        .enumerate()
        {
            if self.0 & (1 << i) != 0 {
                text.push_str(name);
                text.push(' ');
            }
        }
        if text.is_empty() {
            "Coast".into()
        } else {
            text
        }
    }
}

impl Route {
    // A run finishing on tick 105 has regular samples through tick 101
    // and a four-tick segment from there to the finish, not five.
    pub fn frame(&self, ticks: f32) -> f32 {
        let last = self.best.saturating_sub(1);
        let tail = (last % 5) as f32;
        let from = self.best as f32 - tail;
        if self.exact_finish && tail > 0.0 && ticks >= from {
            return (last / 5) as f32 + ((ticks - from) / tail).min(1.0);
        }
        (ticks - 1.0).max(0.0) / 5.0
    }

    pub fn status(&self) -> String {
        match (self.start, self.finish, self.best) {
            (None, _, _) => "Empty".into(),
            (_, None, _) => "Set finish".into(),
            (_, _, 0) => "Ready".into(),
            _ => format!(
                "{} {:.2}s",
                if self.practice { "Practice" } else { "PB" },
                self.best as f32 * 0.01
            ),
        }
    }

    pub fn pose(&self, ticks: f32) -> Option<Body> {
        let at = self.frame(ticks);
        let i = at as usize;
        let mut b = *self.ghost.get(i)?;
        if let Some(n) = self.ghost.get(i + 1) {
            let t = at.fract();
            let angle = |a: f32, z: f32| {
                let d = z % std::f32::consts::TAU - a % std::f32::consts::TAU;
                a + d.sin().atan2(d.cos()) * t
            };
            b.feet = b.feet.lerp(n.feet, t);
            b.vel = b.vel.lerp(n.vel, t);
            b.height += (n.height - b.height) * t;
            b.yaw = angle(b.yaw, n.yaw);
            b.stride = angle(b.stride, n.stride);
            b.lean += (n.lean - b.lean) * t;
            b.focus += (n.focus - b.focus) * t;
            for (weight, target) in b.gait.iter_mut().zip(n.gait) {
                *weight += (target - *weight) * t;
            }
        }
        Some(b)
    }
}

#[derive(Clone, Copy)]
pub struct Review {
    pub ticks: f32,
    pub paused: bool,
    pub rate: f32,
    orbit: bool,
    pub free: Option<Vec3>,
    yaw: f32,
    pitch: f32,
    distance: f32,
}

const FREE_PAD: Vec3 = Vec3::splat(0.075);

impl Review {
    // A lean is clipped with a smaller hull. If it leaves too little room
    // for the free camera, sweep out from the unleaned eye with its own hull.
    fn enter_free(&mut self, sim: &Sim, runner: Body) {
        let (eye, yaw, pitch, _) = self.camera(sim, runner);
        let clear = |p| {
            !sim.space
                .sweep(p, Vec3::ZERO, -FREE_PAD, FREE_PAD, 0)
                .inside
        };
        let mut start = eye;
        if !clear(start) {
            let center = runner.feet + Vec3::Y * (runner.height - 0.115);
            let path = sim
                .space
                .sweep(center, eye - center, -FREE_PAD, FREE_PAD, 0);
            if path.inside || !clear(path.end) {
                return;
            }
            start = path.end;
        }
        self.free = Some(start);
        self.yaw = yaw;
        self.pitch = pitch;
    }

    pub fn new(route: &Route) -> Self {
        Self {
            ticks: 0.0,
            paused: false,
            rate: 1.0,
            orbit: false,
            free: None,
            yaw: route.yaw,
            pitch: -0.28,
            distance: 4.5,
        }
    }

    pub fn mode(self) -> &'static str {
        if self.free.is_some() {
            "FREE"
        } else if self.orbit {
            "ORBIT"
        } else {
            "POV"
        }
    }

    pub fn input(&mut self, sim: &Sim, i: &Input, dt: f32) {
        let route = &sim.route;
        let end = route.best as f32;
        if i.key_pressed(KeyP) {
            if self.ticks == end {
                self.ticks = 0.0;
            }
            self.paused = !self.paused;
        }
        if i.key_pressed(ArrowUp) {
            self.rate = (self.rate * 2.0).min(4.0);
        }
        if i.key_pressed(ArrowDown) {
            self.rate = (self.rate * 0.5).max(0.25);
        }
        let edge = i.key_pressed(ArrowRight) as i32 - i.key_pressed(ArrowLeft) as i32;
        let seek = if edge == 0 {
            i.axis(ArrowRight, ArrowLeft) * 600.0 * dt
        } else {
            edge as f32 * 5.0
        };
        let [_, wheel] = i.wheel;
        let left = Button::Mouse(MouseButton::Left);
        let [w, h] = i.size.map(|v| v.max(1) as f32);
        if i.key_pressed(Space) {
            self.ticks = 0.0;
            self.paused = false;
        } else if let Some([x, y]) = i.cursor
            && (i.held(left) || i.pressed(left))
            && y > h * 0.91
        {
            self.ticks = end * ((x / w - 0.06) / 0.88);
            self.paused = true;
        } else if seek != 0.0 || wheel != 0.0 {
            self.ticks += seek + wheel * 25.0;
        } else if !self.paused {
            self.ticks += dt * 100.0 * self.rate;
        }
        self.ticks = self.ticks.clamp(0.0, end);
        if self.ticks == end {
            self.paused = true;
        }
        if i.key_pressed(KeyV) {
            if self.free.take().is_none()
                && let Some(b) = route.pose(self.ticks)
            {
                self.enter_free(sim, b);
            }
        } else if i.key_pressed(KeyF) {
            self.free = None;
            self.orbit = !self.orbit;
            if let Some(b) = route.pose(self.ticks) {
                self.yaw = b.yaw;
            }
        }
        let [dx, dy] = if i.held(Button::Mouse(MouseButton::Right)) {
            i.cursor_delta
        } else {
            [0.0; 2]
        };
        if let Some(eye) = self.free {
            self.yaw = (self.yaw + dx * 0.01) % std::f32::consts::TAU;
            self.pitch = (self.pitch - dy * 0.01).clamp(-1.5, 1.5);
            let (forward, right) = basis(self.yaw);
            let fly = forward * self.pitch.cos() + Vec3::Y * self.pitch.sin();
            let dir = fly * i.axis(KeyW, KeyS)
                + right * i.axis(KeyD, KeyA)
                + Vec3::Y * i.axis(KeyE, KeyQ);
            let step = dir.normalize_or_zero() * dt * if i.mods.shift { 14.0 } else { 4.5 };
            let trace = sim.space.sweep(eye, step, -FREE_PAD, FREE_PAD, 0);
            if !trace.inside {
                self.free = Some(trace.end);
            }
            return;
        }
        let turn = i.axis(KeyD, KeyA) * dt * 2.4 + dx * 0.01;
        let tilt = i.axis(KeyE, KeyQ) * dt * 1.7 - dy * 0.01;
        let zoom = i.axis(KeyS, KeyW) * dt * 5.0;
        if turn != 0.0 || tilt != 0.0 || zoom != 0.0 {
            self.orbit = true;
        }
        self.yaw = (self.yaw + turn) % std::f32::consts::TAU;
        self.pitch = (self.pitch + tilt).clamp(-1.4, 1.4);
        self.distance = (self.distance + zoom).clamp(1.2, 12.0);
    }

    // The final flag detaches the eye from the recorded runner.
    pub fn camera(self, sim: &Sim, runner: Body) -> (Vec3, f32, f32, bool) {
        let mut camera = self.free;
        if camera.is_none() && self.orbit {
            let target = runner.feet + Vec3::Y * (runner.height * 0.62);
            let dir = basis(self.yaw).0 * self.pitch.cos() + Vec3::Y * self.pitch.sin();
            let pad = Vec3::splat(0.09);
            let hit = sim.space.sweep(target, -dir * self.distance, -pad, pad, 0);
            camera = Some(if hit.inside {
                sim.eye_at(runner)
            } else {
                hit.end
            });
        }
        if let Some(eye) = camera {
            return (eye, self.yaw, self.pitch, true);
        }
        let at = sim.route.frame(self.ticks);
        let i = at as usize;
        let mut yaw = runner.yaw;
        let mut pitch = 0.0;
        if let Some(&Controls(_, head, look)) = sim.route.controls.get(i) {
            yaw += head;
            pitch = look;
            if let Some(&Controls(_, next, up)) = sim.route.controls.get(i + 1) {
                yaw += (next - head) * at.fract();
                pitch += (up - look) * at.fract();
            }
        }
        (sim.eye_at(runner), yaw, pitch, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Block, Kind, Prop};
    use crate::tests::arena;

    fn wall(sim: &mut Sim, x: f32) {
        sim.w.props.push(Prop {
            id: 1,
            kind: Kind::Fixed,
            pos: Vec3::new(x, 1.0, 0.0),
            parts: vec![Block {
                half: Vec3::new(0.02, 1.0, 0.9),
                solid: true,
                ..Block::default()
            }],
            ..Prop::default()
        });
        sim.space.sync(&sim.w.props);
    }

    #[test]
    fn retry_requires_the_original_gate_even_when_a_nearby_spawn_exists() {
        let mut sim = arena();
        let gate = sim.w.body.feet;
        sim.route.start = Some(gate);
        sim.route.finish = Some(gate + Vec3::X * 6.0);
        sim.retry();
        assert_eq!(sim.w.body.feet, gate);
        let away = gate + Vec3::Z * 2.0;
        sim.place_player(away);
        wall(&mut sim, 0.0);
        assert!(sim.space.spawn(gate, sim.w.avatar.height).is_some());
        sim.retry();
        assert!(!sim.running);
        assert_eq!(sim.w.body.feet, away);
    }

    #[test]
    fn free_camera_can_back_out_from_lean_at_a_wall() {
        let mut sim = arena();
        wall(&mut sim, 0.32);
        let runner = Body {
            lean: 1.0,
            ..sim.w.body
        };
        let eye = sim.eye_at(runner);
        let sweep = |p, d| sim.space.sweep(p, d, -FREE_PAD, FREE_PAD, 0);
        assert!(sweep(eye, Vec3::ZERO).inside);
        let mut review = Review::new(&sim.route);
        review.enter_free(&sim, runner);
        let (start, _, _, detached) = review.camera(&sim, runner);
        assert!(detached);
        let step = sweep(start, Vec3::NEG_X * 0.1);
        assert!(!step.inside && step.end.x < start.x);
    }

    #[test]
    fn recalling_a_different_lines_checkpoint_does_not_import_its_timer() {
        let mut sim = arena();
        sim.route_key();
        sim.tick(Cmd::default());
        sim.tick(Cmd {
            mark: true,
            ..Cmd::default()
        });
        sim.select_line(1);
        sim.tick(Cmd {
            recall: true,
            ..Cmd::default()
        });
        assert!(sim.route.start.is_none() && !sim.running);
        assert_eq!(sim.elapsed, 0);
        assert!(sim.tape.is_empty() && sim.controls.is_empty());
    }
}
