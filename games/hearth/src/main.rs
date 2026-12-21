//! Hearth — one wet afternoon on the ridge.
mod house;
mod render;
mod scene;
mod sound;
use glam::{Affine3A, Vec3, vec3};
use gunfight_sim::{body::rig::Stand, content::people::RigDef};
use house::House;
use scene::{Mesh, hill};
use window::{Button, Capture, Ctx, Input, KeyCode as Key, MouseButton};

const BENCH: Vec3 = vec3(10., 1.05, -1.28);
const BEACON: Vec3 = vec3(0., 4.08, 2.62);
#[derive(PartialEq, Debug, Clone, Copy)]
enum Signal {
    Workshop,
    Carried,
    Lit,
}
struct Game {
    signal: Signal,
    draw: Option<render::Draw>,
    audio: Option<sound::Sound>,
    rig: RigDef,
    house: House,
    eye: view::Eye,
    feet: Vec3,
    time: f32,
    phase: f32,
    stride: f32,
    speed: f32,
    lamps: bool,
    torch: bool,
    coat: bool,
    armed: bool,
    rounds: u8,
    kick: f32,
    alarm: f32,
    host: Vec3,
    journal: String,
    message: String,
    notice: f32,
}
fn sim(p: Vec3) -> Vec3 {
    vec3(p.x, -p.z, p.y)
}
fn stand(p: Vec3, facing: f32, speed: f32, stride: f32) -> Stand {
    Stand {
        at: sim(p),
        facing,
        chest: facing,
        speed,
        stride,
        way: vec3(facing.cos(), facing.sin(), 0.),
        feet: [facing; 2],
        drop: 0.,
        crawl: 0.,
        lean: 0.,
        lift: [0.; 2],
        left: None,
        right: None,
    }
}
impl Game {
    fn new() -> Result<Self, String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../gunfight/assets/data");
        let content = gunfight_sim::Content::load(&dir).map_err(|e| e.to_string())?;
        let feet = vec3(8.5, hill(8.5, 13.), 13.);
        let eye = view::Eye::looking(feet + Vec3::Y * 1.65, vec3(-8.5, 3.6, -13.));
        Ok(Self {
            signal: Signal::Workshop,
            draw: None,
            audio: None,
            rig: content.people.rig.clone(),
            house: House::build(),
            eye,
            feet,
            time: 0.,
            phase: 0.,
            stride: 0.,
            speed: 0.,
            lamps: true,
            torch: false,
            coat: false,
            armed: false,
            rounds: 6,
            kick: 0.,
            alarm: 0.,
            host: vec3(-1.45, 0., -0.6),
            journal: String::new(),
            message: String::new(),
            notice: 0.,
        })
    }
    fn inside(&self) -> bool {
        self.feet.x.abs() < 4. && self.feet.z.abs() < 3.
    }
    fn sheltered(&self) -> bool {
        self.inside() || (self.feet.x - 10.).abs() < 2. && self.feet.z.abs() < 2.
    }
    fn interact(&mut self) {
        if self.signal == Signal::Workshop && self.eye.pos.distance(BENCH) < 1.8 {
            self.act("take");
            self.say("SIGNAL LAMP   /   SET IT IN THE LOFT ABOVE THE FRONT DOOR");
        } else if self.signal == Signal::Carried && self.eye.pos.distance(BEACON) < 1.8 {
            self.act("beacon");
            self.say("THE PASS IS LIT   /   A BELL ANSWERS FROM THE VALLEY");
            if let Some(s) = &self.audio {
                s.bell.raise(1.);
            }
        } else if self.near_door() {
            self.act("door");
        } else if self.host.distance(self.feet) < 2.4 {
            self.say(match self.signal {
                Signal::Workshop => "MIRA   /   FIND THE SIGNAL LAMP IN THE WORKSHOP EAST OF HERE",
                Signal::Carried => "MIRA   /   THE RIGHT STAIRS LEAD UP TO THE LOFT",
                Signal::Lit => "MIRA   /   THEY CAN FIND THE WAY HOME NOW",
            });
        }
    }
    fn rain(&self) -> f32 {
        0.64 + 0.34 * (self.time * 0.074).sin()
    }
    fn day(&self) -> f32 {
        0.52 + 0.46 * (self.phase + self.time * 0.013).cos()
    }
    fn near_door(&self) -> bool {
        self.feet.distance(vec3(0., 0., 3.)) < 2.25
    }
    fn hint(&self) -> String {
        if self.notice > 0. {
            return self.message.clone();
        }
        if self.signal == Signal::Workshop && self.eye.pos.distance(BENCH) < 1.8 {
            return "E   TAKE SIGNAL LAMP".into();
        }
        if self.signal == Signal::Carried && self.eye.pos.distance(BEACON) < 1.8 {
            return "E   LIGHT THE PASS".into();
        }
        if self.near_door() {
            return if self.house.open {
                "E   CLOSE"
            } else {
                "E   OPEN"
            }
            .into();
        }
        if self.host.distance(self.feet) < 2.4 {
            return "E   TALK TO MIRA".into();
        }
        if self.armed {
            return format!("{} / 6    R   RELOAD", self.rounds);
        }
        if self.time < 7. {
            return "HEARTH    /    THE RIDGE      WASD   WALK     E   DOOR     H   HELP".into();
        }
        match self.signal {
            Signal::Workshop => "FIND THE LAMP   /   EAST WORKSHOP",
            Signal::Carried => "LIGHT THE PASS   /   HOUSE LOFT",
            Signal::Lit => "",
        }
        .into()
    }
    fn mesh(&self) -> Mesh {
        let mut m = Mesh::default();
        m.house(&self.house);
        for lamp in [
            vec3(0., 2.26, 3.48),
            vec3(1.35, 1.01, 0.),
            vec3(-1., 4., -1.),
            vec3(0., -1.98, -1.),
        ] {
            m.lamp(lamp, self.lamps);
        }
        match self.signal {
            Signal::Workshop => m.lamp(BENCH, true),
            Signal::Lit => m.lamp(BEACON, true),
            Signal::Carried if !self.armed => m.lamp(
                self.eye.pos + self.eye.rotation() * vec3(-0.36, -0.31, -0.78),
                true,
            ),
            _ => (),
        }

        let mut player = stand(
            self.feet,
            std::f32::consts::FRAC_PI_2 - self.eye.yaw,
            self.speed,
            self.stride,
        );
        if self.armed {
            let frame = Affine3A::from_rotation_translation(
                self.eye.rotation(),
                self.eye.pos
                    + self.eye.rotation()
                        * vec3(0.14, -0.18 + self.kick * 0.06, -0.38 + self.kick * 0.1),
            );
            player.left = Some(sim(frame.transform_point3(vec3(0., -0.05, -0.22))));
            player.right = Some(sim(frame.transform_point3(vec3(0., -0.075, 0.08))));
            m.rifle(frame);
        }
        m.person(&self.rig, &player, self.coat, true);
        let d = self.feet - self.host;
        let facing = if self.alarm > 0. {
            std::f32::consts::FRAC_PI_2
        } else {
            (-d.z).atan2(d.x)
        };
        let mut villager = stand(
            self.host,
            facing,
            if self.alarm > 0. && self.host.z > -2. {
                2.
            } else {
                0.
            },
            self.time * 8.,
        );
        villager.drop = if self.alarm > 0. {
            0.34
        } else {
            0.01 * (self.time * 2.).sin() + 0.01
        };
        m.person(&self.rig, &villager, true, false);
        m
    }
    fn say(&mut self, text: &str) {
        self.message = text.to_string();
        self.notice = 4.;
    }
    fn act(&mut self, line: &str) -> bool {
        match line {
            "take" if self.signal == Signal::Workshop => self.signal = Signal::Carried,
            "beacon" if self.signal == Signal::Carried => self.signal = Signal::Lit,
            "door" => self.house.door(),
            "coat" => self.coat = !self.coat,
            "lamp" => self.lamps = !self.lamps,
            _ => {
                let numbers: Result<Vec<f32>, _> =
                    line.split_whitespace().map(str::parse).collect();
                let Ok(n) = numbers else { return false };
                let &[x, y, z, a, b, c] = n.as_slice() else {
                    return false;
                };
                let p = vec3(x, y, z);
                let d = vec3(a, b, c);
                if !p.is_finite() || !d.is_normalized() || !self.house.cut(p, d) {
                    return false;
                }
            }
        }
        self.journal.push_str(line);
        self.journal.push('\n');
        true
    }
    fn load(&mut self) -> Result<(), String> {
        let text = std::fs::read_to_string("hearth.save").map_err(|e| e.to_string())?;
        let mut next = Self::new()?;
        for line in text.lines() {
            if !next.act(line) {
                return Err("Invalid change in hearth.save".into());
            }
        }
        self.signal = next.signal;
        self.house = next.house;
        self.journal = next.journal;
        self.lamps = next.lamps;
        self.coat = next.coat;
        self.feet = next.feet;
        self.eye = next.eye;
        Ok(())
    }
    fn walk(&mut self, delta: Vec3) {
        for shift in [Vec3::X * delta.x, Vec3::Z * delta.z] {
            let mut p = self.feet + shift;
            if p.x.abs() > 62. || p.z.abs() > 62. {
                continue;
            }
            let mut floor = if p.x.abs() < 4. && p.z.abs() < 3. {
                -3.
            } else {
                hill(p.x, p.z)
            };
            let mut blocked = false;
            for b in &self.house.blocks {
                if p.x < b.lo.x - 0.19
                    || p.x > b.hi.x + 0.19
                    || p.z < b.lo.z - 0.19
                    || p.z > b.hi.z + 0.19
                {
                    continue;
                }
                if b.hi.y <= p.y + 0.24 {
                    floor = floor.max(b.hi.y);
                } else if b.lo.y < p.y + 1.78 {
                    blocked = true;
                    break;
                }
            }
            if !blocked && (floor - p.y).abs() < 0.55 {
                p.y = floor;
                self.feet = p;
            }
        }
    }
}
impl window::Game for Game {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        self.draw = Some(render::Draw::new(ctx)?);
        ctx.capture(Capture::Locked);
        if ctx.window().is_some() {
            self.audio = Some(sound::Sound::new());
        }
        Ok(())
    }
    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, _dt: f32) {
        self.eye.turn(view::Look::default().turn(input));
        let key = |k| input.key_pressed(k);
        if key(Key::Escape) {
            ctx.exit();
        }
        if key(Key::KeyE) {
            self.interact();
        }
        if key(Key::KeyJ) {
            self.act("coat");
            self.say(if self.coat {
                "WOOL COAT ON"
            } else {
                "COAT OFF"
            });
        }
        if key(Key::KeyL) {
            self.act("lamp");
        }
        if key(Key::KeyF) {
            self.torch = !self.torch;
        }
        if key(Key::KeyT) {
            self.phase += std::f32::consts::FRAC_PI_2;
        }
        if key(Key::Digit1) {
            self.armed = !self.armed;
        }
        if key(Key::KeyR) {
            self.rounds = 6;
        }
        if key(Key::KeyH) {
            self.say("1   RIFLE    J   COAT    F   TORCH    L   LAMPS    T   TIME    F5 / F9   SAVE / LOAD");
        }
        if key(Key::F5) {
            match std::fs::write("hearth.save", &self.journal) {
                Ok(()) => self.say("PROPERTY SAVED"),
                Err(e) => self.say(&e.to_string()),
            }
        }
        if key(Key::F9) {
            match self.load() {
                Ok(()) => self.say("PROPERTY RESTORED"),
                Err(e) => self.say(&e),
            }
        }
        if input.pressed(Button::Mouse(MouseButton::Left))
            && self.armed
            && self.rounds > 0
            && self.kick < 0.1
        {
            let [x, y, z] = self.eye.pos.to_array();
            let [a, b, c] = self.eye.forward().to_array();
            self.act(&format!("{x} {y} {z} {a} {b} {c}"));
            self.rounds -= 1;
            self.kick = 1.;
            self.alarm = 6.;
            if let Some(s) = &self.audio {
                s.shot.raise(1.);
            }
        }
    }
    fn step(&mut self, _: &mut Ctx, input: &mut Input, dt: f32) {
        self.time += dt;
        self.kick = (self.kick - dt * 5.).max(0.);
        self.notice -= dt;
        self.alarm -= dt;
        if self.alarm > 0. {
            self.host.z = (self.host.z - 2. * dt).max(-2.1);
        } else {
            self.host.z = (self.host.z + dt * 0.46).min(-0.6);
        }
        let right = self.eye.right();
        let way = right * input.axis(Key::KeyD, Key::KeyA)
            + Vec3::Y.cross(right) * input.axis(Key::KeyW, Key::KeyS);
        let before = self.feet;
        self.walk(way.normalize_or_zero() * dt * if input.key(Key::ShiftLeft) { 5. } else { 3. });
        let dist = (self.feet - before).length();
        self.speed = dist / dt;
        let old = self.stride;
        self.stride += dist * 4.3;
        self.eye.pos = self.feet + Vec3::Y * (1.65 + 0.017 * (self.stride * 2.).sin());
        if let Some(s) = &self.audio {
            let inside = self.sheltered();
            s.rain
                .set(gunfight_sim::hearing::rain_bed(self.rain(), !inside));
            if old.sin().signum() != self.stride.sin().signum() {
                s.step.raise(if inside { 1. } else { 0.46 });
            }
        }
    }
    fn render(&mut self, ctx: &mut Ctx, _: f32) -> Result<(), String> {
        let Some(mut draw) = self.draw.take() else {
            return Err("missing renderer".into());
        };
        let result = draw.draw(ctx, self);
        self.draw = Some(draw);
        result
    }
    fn status(&self) -> String {
        format!(
            "feet={} door={} rounds={} edits={} signal={:?}",
            self.feet,
            self.house.open,
            self.rounds,
            self.journal.lines().count(),
            self.signal
        )
    }
}
fn main() -> Result<(), String> {
    let launch = window::Launch::from_env(window::Seeded::No)?;
    let config = window::Config {
        fixed: Some(window::Clock::new(60, 8)),
        ..window::Config::new("Hearth")
    };
    if launch.args.is_empty() {
        return window::launch(config, &launch, Game::new);
    }
    if launch.args == ["--preview"]
        && let Some(size) = launch.script
    {
        return window::script(
            &config,
            Game::new,
            size,
            include_bytes!("../walk.txt").as_slice(),
            std::io::stdout(),
        );
    }
    Err("hearth [--script WxH [--preview]]".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stairs_go_both_ways() {
        let mut g = Game::new().unwrap();
        for side in [-1., 1.] {
            g.feet = vec3(side * 3.3, 0., 2.45);
            for _ in 0..98 {
                g.walk(-Vec3::Z * 0.05);
            }
            assert!((g.feet.y - side * 3.).abs() < 0.01, "{}", g.feet);
            for _ in 0..98 {
                g.walk(Vec3::Z * 0.05);
            }
            assert!(g.feet.y.abs() < 0.01, "{}", g.feet);
        }
    }
    #[test]
    fn door_blocks_until_open() {
        let mut g = Game::new().unwrap();
        g.feet = vec3(0., hill(0., 15.), 15.);
        for _ in 0..260 {
            g.walk(-Vec3::Z * 0.05);
        }
        assert!(g.near_door() && !g.inside());
        g.interact();
        for _ in 0..40 {
            g.walk(-Vec3::Z * 0.05);
        }
        assert!(g.inside());
    }
    #[test]
    fn changes_replay_on_an_intact_estate() {
        let mut g = Game::new().unwrap();
        assert!(!g.act("beacon"));
        for line in ["door", "coat", "take", "1 1.5 7 0 0 -1", "beacon"] {
            assert!(g.act(line));
        }
        let mut replay = Game::new().unwrap();
        for s in g.journal.lines() {
            assert!(replay.act(s));
        }
        assert!(replay.coat && replay.house.open);
        assert_eq!(replay.signal, Signal::Lit);
        assert_eq!(replay.house.blocks.len(), g.house.blocks.len());
    }
}
