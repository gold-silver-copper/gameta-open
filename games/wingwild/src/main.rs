//! Wingwild: free flight over a seeded alpine watershed.
mod arch;
mod arroyo;
mod botany;
mod canyon;
mod chorus;
mod chough;
mod climate;
mod coast;
mod crust;
mod day;
mod drainage;
mod drift;
mod ecology;
mod elder;
mod flight;
mod flyway;
mod growth;
mod kettle;
mod motion;
mod ocean;
mod plumage;
mod pollen;
mod provinces;
mod range;
mod raptor;
mod render;
mod save;
mod settings;
#[cfg(test)]
mod summit;
mod sward;
mod understory;
mod waders;
mod watershed;
mod west;
mod wild;
mod wood;
mod world;
use flight::{Bird, Kind, Stick};
use glam::{Vec3, Vec3Swizzles};
use gpu::{Paint, Rect, rgb};
use range::Range;
use render::{Canvas, View};
use wild::Wild;
use window::{Button, Capture, Ctx, Input, KeyCode::*, MouseButton};

const LOOK_DOWN: f32 = -2.04;
const LOOK_UP: f32 = 1.42;

struct Flight {
    settings: settings::Settings,
    land: Range,
    b: Bird,
    last: Bird,
    ground_cover: Option<(Vec3, plumage::Mesh)>,
    wild: Wild,
    time: f32,
    paused: bool,
    refocusing: bool,
    checkpoint: save::Status,
    hud: bool,
    help: bool,
    camera: u8,
    trim: f32,
    bank_hold: Option<f32>,
    vario: bool,
    climb: Option<f32>,
    look: glam::Vec2,
    neck: motion::Neck,
    mouse: glam::Vec2,
    chase: glam::Vec2,
    framing: glam::Vec2,
    zoom_goal: f32,
    zoom: f32,
    day: day::Day,
    travel: f64,
    residents: chough::Residents,
    cranes: Option<waders::Colony>,
    duet: chorus::Duet,
    heard_until: f32,
    drift: drift::Drift,
    mesh: plumage::Mesh,
    canvas: Option<Canvas>,
    mix: chorus::Mix,
    _sound: Option<(play::Sound, play::Out)>,
}
impl Flight {
    fn new(seed: u32) -> Self {
        let mix = chorus::Mix::default();
        let sound = (!window::scripted()).then(|| mix.start());
        let mut flight = Self::outing(seed, mix);
        flight._sound = sound;
        flight.settings = settings::Settings::load();
        flight
    }
    fn outing(seed: u32, mix: chorus::Mix) -> Self {
        let mut land = Range::generated(seed);
        let mut day = day::Day::default();
        if let Some(profile) = land.profile() {
            day.year = profile.year;
            day.turns = profile.light.rem_euclid(1.);
        }
        land.set_heat(day.heat());
        land.sky = day.sky();
        land.mountain = 1.;
        let b = world::survey(land).launch(land);
        Self {
            settings: settings::Settings::default(),
            land,
            b,
            last: b,
            ground_cover: None,
            wild: Wild::new(b, land, 0.),
            time: 0.,
            paused: true,
            refocusing: false,
            checkpoint: save::Status::default(),
            hud: false,
            help: false,
            camera: 0,
            trim: 0.,
            bank_hold: None,
            vario: false,
            climb: None,
            look: glam::Vec2::ZERO,
            neck: motion::Neck::default(),
            mouse: glam::Vec2::ZERO,
            chase: glam::vec2(b.yaw, 0.),
            framing: Self::framing(b, land),
            zoom_goal: 1.,
            zoom: 1.,
            day,
            travel: 0.,
            residents: chough::Residents::new(land, b),
            cranes: waders::Colony::survey(land, b.pos.xz()),
            duet: chorus::Duet::default(),
            heard_until: 0.,
            drift: drift::Drift::new(land, b, 0.),
            mesh: plumage::Mesh::default(),
            canvas: None,
            mix,
            _sound: None,
        }
    }
    // Preferences and window resources belong to the session, not a world.
    fn replace_outing(&mut self, mut next: Self, input: &Input) {
        next._sound = self._sound.take();
        next.canvas = self.canvas.take();
        if let Some(canvas) = &mut next.canvas {
            canvas.retarget();
        }
        next.settings = std::mem::take(&mut self.settings);
        next.settings.release(input);
        *self = next;
    }
    // Menus freeze the world without owning the underlying pause state.
    // Closing even a nested menu must not undo a pause caused by focus loss.
    fn frozen(&self) -> bool {
        self.paused || self.settings.open()
    }
    fn quiet(&mut self, ctx: &mut Ctx) {
        ctx.capture(Capture::Off);
        self.mix.set(self.b, false, false);
        self.mix.vario(None);
        self.mix
            .habitat(self.land, self.b, self.time, self.look.x, None, false);
        self.listen(false);
    }
    fn listen(&mut self, running: bool) {
        let head = self.head(self.b, self.chase.y + self.look.y);
        let ear = head.center;
        let right = head.gaze * Vec3::X;
        let last = std::mem::replace(&mut self.heard_until, self.time);
        let mut calls = [None; 16];
        if running {
            let mut slots = calls.iter_mut();
            flyway::voices(
                self.land,
                ear,
                self.day.seasons(),
                last,
                self.time,
                &mut |cue, at, gain| {
                    if let Some(slot) = slots.next() {
                        *slot = Some((cue, at, gain));
                    }
                },
            );
        }
        self.mix.wildlife(ear, right, calls.into_iter().flatten());
    }
    fn pilot(&mut self, input: &Input, dt: f32) -> Stick {
        let pitch = self.settings.axis(input, KeyS, KeyW);
        let yaw = self.settings.axis(input, KeyD, KeyA);
        let manual = if self.b.walking {
            yaw
        } else {
            self.settings.axis(input, KeyE, KeyQ)
        };
        let dive = self.settings.held(input, ShiftLeft);
        let flare = self.settings.held(input, KeyF);
        if self.b.walking || dive || flare {
            self.level();
        }
        // Hold a bank demand, not heading or position. The air can still
        // roll the bird off course. Steer with Q/E to tighten or unwind.
        let roll = if let Some(hold) = &mut self.bank_hold {
            *hold = (*hold + manual * dt * 0.6).clamp(-0.55, 0.55);
            *hold
        } else {
            manual
        };
        Stick {
            roll,
            trim: self.trim,
            tail: if self.b.walking { 0. } else { yaw },
            guided: !self.b.walking,
            pull: if self.b.walking { -pitch } else { pitch },
            beat: self.settings.flap(input),
            dive,
            flare,
            hop: self.settings.take_hop(),
        }
    }
    fn world_tick(&mut self, u: Stick, dt: f32) {
        self.time += dt;
        self.land.advance(&mut self.day, true, self.time, dt);
        // Integrate advection instead of multiplying the latest wind by
        // elapsed time, which would make clouds jump when the front moves.
        self.travel += f64::from(self.land.prevailing().length() * dt);
        if self.b.tick(self.land, self.time, u, dt) {
            if !self.last.walking && self.b.walking {
                self.mix.landing(self.land, self.last, self.b);
            }
            self.level();
        }
        // Air-relative total energy compensates for trading speed for height.
        // Ignore powered strokes, ground transitions and stale launch speed.
        if self.b.walking || self.last.walking || self.b.effort >= 0.1 || u.beat {
            self.climb = None;
        } else {
            let rate = (self.b.energy_height() - self.last.energy_height()) / dt;
            let prev = self.climb.unwrap_or(0.);
            self.climb = Some(prev + (rate.clamp(-12., 12.) - prev) * (1. - (-2. * dt).exp()));
        }
        self.neck.step(self.last, self.b, dt);
        self.residents.step(self.land, self.time, dt);
        if let Some(cranes) = &mut self.cranes {
            cranes.step(self.land, self.b, self.time, dt, self.day);
            self.duet.step(cranes, self.land, self.time);
        }
        self.drift.step(self.land, self.b, self.time, dt);
        self.wild.update(self.b, self.land, dt, self.time);
        // Follow body heading, including slip, not flapping shoulders. Use the short
        // arc across north so a turn never whips the camera all the way round.
        self.framing = self
            .framing
            .lerp(Self::framing(self.b, self.land), 1. - (-7. * dt).exp());
        let turn = self.b.yaw - self.chase.x;
        self.chase.x += turn.sin().atan2(turn.cos()) * (1. - (-8. * dt).exp());
        self.chase.y += (self.b.pitch * 0.82 - self.chase.y) * (1. - (-5. * dt).exp());
    }
    fn level(&mut self) {
        self.bank_hold = None;
        self.trim = 0.;
    }
    // Desired height in the frame and proximity effect. Filter the pair
    // over time so a ledge or a branch catch cannot jerk the camera.
    fn framing(b: Bird, land: Range) -> glam::Vec2 {
        use glam::FloatExt;
        if b.walking {
            return glam::Vec2::ZERO;
        }
        let h = (b.pos.y - land.floor(b.pos.xz())) / b.kind.span();
        let airborne = h.smoothstep(0.15, 2.65);
        let low = h.smoothstep(0.15, 1.15) * (1. - h.smoothstep(4., 14.));
        glam::vec2(
            airborne,
            low * (b.speed / b.kind.trim()).smoothstep(0.5, 1.),
        )
    }
    fn head(&self, mut b: Bird, pitch: f32) -> motion::Head {
        let pitch = pitch.clamp(LOOK_DOWN, LOOK_UP);
        if self.settings.low_motion() {
            // Stabilize only the viewpoint, never the flight or rendered bird.
            b.bank = 0.;
            b.speed = 0.;
            b.effort = 0.;
            motion::Neck::default().head(b, self.look, pitch)
        } else {
            self.neck.head(b, self.look, pitch)
        }
    }
    fn interpolate(last: Bird, mut b: Bird, blend: f32) -> Bird {
        b.pos = last.pos.lerp(b.pos, blend);
        // A rested beat can start at a fresh phase after a long glide.
        let stroke = b.phase - last.phase;
        if stroke.abs() < std::f32::consts::PI {
            b.phase = last.phase + stroke * blend;
        }
        let turn = b.yaw - last.yaw;
        b.yaw = last.yaw + turn.sin().atan2(turn.cos()) * blend;
        b.slip = last.slip + (b.slip - last.slip) * blend;
        b.bank = last.bank + (b.bank - last.bank) * blend;
        b.pitch = last.pitch + (b.pitch - last.pitch) * blend;
        b.flex = last.flex.lerp(b.flex, blend);
        b.effort = last.effort + (b.effort - last.effort) * blend;
        b.fold = last.fold + (b.fold - last.fold) * blend;
        b
    }
    fn camera(&self, b: Bird, aspect: f32) -> (View, Option<motion::Head>) {
        let steady = self.settings.low_motion();
        let obstacle = |eye, radius| {
            arch::hit(self.land, b.pos, eye, radius)
                .into_iter()
                .chain(wood::hit(self.land, b.pos, eye, radius))
                .min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let span = b.kind.span();
        let heading = glam::Quat::from_rotation_y(self.look.x - self.chase.x);
        let pitch = self.chase.y + self.look.y;
        let (eye, view, fov, near, gaze) = if self.camera == 3 {
            let mut head = self.head(b, pitch);
            let eye = head.eye(span);
            head.center.y += (self.land.floor(eye.xz()) + 0.04 - eye.y).max(0.);
            let eye = head.eye(span);
            if let Some((t, _)) = obstacle(eye, 0.04) {
                head.center += b.pos.lerp(eye, t) - eye;
            }
            let eye = head.eye(span);
            let view = glam::camera::rh::view::look_to_mat4(
                eye,
                head.gaze * Vec3::NEG_Z,
                head.gaze * Vec3::Y,
            );
            (eye, view, 1.44, 0.006 * span, Some(head))
        } else {
            let scale = span.powf(0.7) * self.zoom;
            // Compress extreme elevations instead of discarding mouse travel
            // the eye view can use. Keep the boom short of vertical.
            let limit = if pitch < 0. { 1.22 } else { 1.15 };
            let path = pitch / (1. + (pitch / limit).powi(4)).sqrt().sqrt();
            let ahead = heading * Vec3::NEG_Z;
            let (s, c) = path.sin_cos();
            let dir = ahead * c + Vec3::Y * s;
            let up = ahead * -s + Vec3::Y * c;
            let side = ahead.cross(Vec3::Y);
            let (aim, rush, lean, lead) = if steady {
                (0.39, 0., 0., 0.)
            } else if self.camera == 0 {
                let lean = dir.dot(b.forward()) * (b.bank * 0.9).tanh() * 0.19;
                (
                    0.11 + 0.55 * self.framing.x,
                    self.framing.y,
                    lean,
                    lean * self.framing.x * 1.6,
                )
            } else {
                (if b.walking { 0.11 } else { 0.39 }, 0., b.bank * 0.115, 0.)
            };
            let chase = (-dir * 3.15 + up * 1.02) * scale;
            let offset = match self.camera {
                1 => (-dir * 6.3 + up * 1.85) * scale,
                2 => (side * 2.05 + dir * 0.93 + up * 0.46) * scale,
                _ if steady => chase,
                _ => {
                    (-dir * (2.95 + b.speed.min(50.) * 0.014 - 0.3 * rush)
                        + up * (1.02 - 0.22 * rush))
                        * scale
                }
            };
            // Lift the boom enough to clear the sight line on a ridge.
            let mut eye = b.pos + offset;
            for t in [0.25, 0.5, 0.75, 1.] {
                let p = b.pos.lerp(eye, t);
                eye.y += (self.land.floor(p.xz()) + 0.12 * t - p.y).max(0.) / t;
            }
            let mut target = b.pos + (up * aim + side * lead) * scale;
            if let Some((t, _)) = obstacle(eye, 0.055) {
                // Shorten the aim offset with the boom. At a flush wall
                // keep a finite sight line even when the eye cannot move.
                let ray = target - eye;
                eye = b.pos.lerp(eye, t);
                target = eye + ray;
            }
            let view = glam::camera::rh::view::look_at_mat4(eye, target, up + side * lean);
            (
                eye,
                view,
                if steady {
                    0.96
                } else {
                    let limit = 42.;
                    0.96 + 0.09 * rush + 0.004 * (b.speed - 12.).clamp(0., limit)
                },
                0.025,
                None,
            )
        };
        let (sun, phase) = self.day.light();
        (
            View {
                clip: gpu::depth::projection(fov, aspect, near) * view,
                eye,
                time: self.time,
                travel: self.travel as f32,
                bird: b.pos,
                travel_velocity: b.v.xz(),
                span,
                sun,
                phase,
                seasons: self.day.seasons(),
                graphics: self.settings.graphics(),
                wash: [
                    b.forward().x,
                    b.forward().z,
                    b.effort * (-b.phase.cos()).max(0.).powi(2),
                    b.clearance(self.land),
                ],
            },
            gaze,
        )
    }
    fn mode(&self) -> &'static str {
        let b = self.b;
        if b.perch.is_some() {
            "PERCHED"
        } else if b.walking {
            if b.support(self.land).wet() {
                "PADDLING"
            } else {
                "ON FOOT"
            }
        } else if b.stalled {
            "STALL"
        } else if b.fold > 0.5 {
            "STOOP"
        } else if b.brake > 0.5 {
            "FLARE"
        } else if b.effort > 0.35 {
            "FLAPPING"
        } else if b.v.y > 0.25 {
            "RISING"
        } else {
            "GLIDING"
        }
    }
    fn overlay(&self, [w, h]: [f32; 2]) -> Paint {
        let mut p = Paint::new(Rect::new(0., 0., w, h), 1.);
        if self.settings.open() {
            self.settings.draw(&mut p, [w, h]);
            return p;
        }
        if !self.paused && !self.help && !self.hud {
            return p;
        }
        let (gold, white, dark) = if self.settings.contrast() {
            (rgb(0xffea60), rgb(0xffffff), rgb(0x02070a))
        } else {
            (rgb(0xffda89), rgb(0xfff8e6), rgb(0x081c25).with_alpha(0.76))
        };
        let u = (w / 640.).min(h / 360.).min(3.) * self.settings.hud_scale();
        let mut line = |x: f32, y: f32, text: &str, size: f32, color| {
            let dot = size * u;
            let width = p.measure_styled(text, dot, 0.).0;
            let scale = ((w - 40. * u) / width.max(1.)).min(1.);
            let x = if x == 0. {
                (w - width * scale) * 0.5
            } else {
                x
            };
            p.round_rect(
                Rect::new(
                    x - 5. * u,
                    y - 4. * u,
                    width * scale + 10. * u,
                    8. * dot + 8. * u,
                ),
                3. * u,
                dark,
            );
            p.text_styled((x, y), text, dot * scale, color, 0.);
        };
        let key = |k| self.settings.label(k);
        if self.help {
            let lines = [
                format!(
                    "{} / {}   BANK      {} / {}   YAW",
                    key(KeyQ),
                    key(KeyE),
                    key(KeyA),
                    key(KeyD)
                ),
                format!(
                    "{}   DIP     {}   PULL UP     {}   TUCK",
                    key(KeyW),
                    key(KeyS),
                    key(ShiftLeft)
                ),
                format!("{}   FLAP / LAUNCH     {}   FLARE", key(Space), key(KeyF)),
                format!("{}   HOP     {}   CALL", key(Comma), key(Period)),
                format!("MOUSE   LOOK     {}   CENTER     WHEEL   ZOOM", key(KeyX)),
                format!("{}   EYE VIEW     {}   CAMERA", key(KeyV), key(KeyC)),
                "G   HOLD BANK     [ ]   TRIM     BACKSPACE   LEVEL".into(),
                "TAB   GAUGES     I   CLIMB TONE     H   CLOSE".into(),
            ];
            for (i, text) in lines.iter().enumerate() {
                line(16. * u, (16. + 18. * i as f32) * u, text, 1., white);
            }
        } else if self.paused {
            let title = if self.time == 0. {
                "W I N G W I L D"
            } else {
                "P A U S E D"
            };
            line(16. * u, 17. * u, title, 2., gold);
            line(
                16. * u,
                44. * u,
                &format!(
                    "GOLDEN EAGLE    {}    SEED {}",
                    self.day.clock(),
                    self.land.seed
                ),
                1.,
                white,
            );
        } else if self.hud {
            let b = self.b;
            let air = self.land.wind(b.pos, self.time);
            let bar = format!(
                "{}   {:.0} M/S    AGL {:.0} M    VZ {:+.1}    AIR {:+.1}    WING {:.0}%",
                self.mode(),
                b.speed,
                b.clearance(self.land),
                b.v.y,
                air.y,
                100. * (1. - b.fatigue)
            );
            line(0., h - 25. * u, &bar, 1., white);
            if self.bank_hold.is_some() || self.trim != 0. || self.vario {
                line(
                    0.,
                    h - 44. * u,
                    &format!(
                        "{} TRIM {:+.2}  {}",
                        if self.bank_hold.is_some() {
                            "BANK HOLD"
                        } else {
                            ""
                        },
                        self.trim,
                        if self.vario { "TONE" } else { "" }
                    ),
                    1.,
                    gold,
                );
            }
        }
        if self.paused {
            let first = self.time == 0.;
            let prompt = if first {
                "ENTER   GLIDE"
            } else {
                "ENTER   CONTINUE"
            };
            let save = if first { "F9   LOAD" } else { "F5   SAVE" };
            let message = self.checkpoint.notice();
            if !message.is_empty() {
                line(0., h - 52. * u, message, 1.15, gold);
            } else if !self.help {
                line(
                    0.,
                    h - 52. * u,
                    &format!(
                        "{} / {}   BANK     {}   FLAP     {}   FLARE",
                        key(KeyQ),
                        key(KeyE),
                        key(Space),
                        key(KeyF)
                    ),
                    1.1,
                    white,
                );
            }
            line(
                0.,
                h - 28. * u,
                &format!("{prompt}     H   HELP     F2   SETTINGS     {save}     ESC   QUIT"),
                1.15,
                gold,
            );
        }
        p
    }
}
impl window::Game for Flight {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        if ctx.window().is_some() || ctx.offscreen().is_some() {
            self.canvas = Some(Canvas::new(ctx)?);
        }
        Ok(())
    }
    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        if input.focused && std::mem::take(&mut self.refocusing) {
            // A focus click is not a menu choice. Also reject launch, confirm
            // and quit on this frame, but allow immediate help after returning.
            input.clicks.clear();
            if input.key_pressed(Enter)
                || input.key_pressed(Escape)
                || self.settings.tap(input, Space)
            {
                self.settings.release(input);
                self.quiet(ctx);
                return;
            }
        }
        let consumed = self.settings.frame(input);
        if !input.focused {
            // Settings has released queued strokes, held buttons and pad axes.
            self.level();
            self.paused = true;
            self.refocusing = true;
            self.quiet(ctx);
            return;
        }
        if let Some((_, out)) = &self._sound {
            out.volume(self.settings.volume());
        }
        if consumed {
            self.quiet(ctx);
            return;
        }
        if self.paused && save::handle(self, input) {
            self.quiet(ctx);
            return;
        }
        // Fixed shortcuts are reserved; only actions go through the binding table.
        let tap = |key| input.key_pressed(key);
        let [_, wheel] = input.wheel;
        let steps = wheel + f32::from(tap(Equal)) - f32::from(tap(Minus));
        self.zoom_goal = (self.zoom_goal * (-0.14 * steps).exp()).clamp(0.42, 2.7);
        self.zoom += (self.zoom_goal - self.zoom) * (1. - (-10. * dt).exp());
        if self.settings.tap(input, Escape) {
            if self.help {
                self.help = false;
                self.listen(!self.paused);
            } else if self.paused {
                self.quiet(ctx);
                ctx.exit();
            } else {
                self.paused = true;
                self.settings.release(input);
                self.checkpoint.clear_notice();
                self.quiet(ctx);
            }
            return;
        }
        let launch = self.paused && self.settings.tap(input, Space);
        if self.settings.tap(input, Enter) || launch {
            self.paused = !self.paused;
            if self.paused {
                self.help = false;
                self.settings.release(input);
            } else {
                self.settings.resume(input);
            }
            self.checkpoint.clear_notice();
        }
        if tap(KeyH) {
            self.help = !self.help;
        }
        if tap(Tab) {
            self.hud = !self.hud;
            if !self.hud && !self.paused {
                self.help = false;
            }
        }
        if self.settings.tap(input, KeyC) || input.pressed(Button::Mouse(MouseButton::Middle)) {
            self.camera = (self.camera + 1) % 4;
        }
        if self.settings.tap(input, KeyV) {
            self.camera = if self.camera == 3 { 0 } else { 3 };
        }
        if tap(KeyI) {
            self.vario = !self.vario;
        }
        if !self.paused && !self.b.walking {
            self.trim = (self.trim
                + 0.25 * (f32::from(tap(BracketRight)) - f32::from(tap(BracketLeft))))
            .clamp(-1., 1.);
            if tap(KeyG) {
                self.bank_hold = if self.bank_hold.is_some() {
                    None
                } else {
                    Some((self.b.bank / flight::MAX_BANK).clamp(-0.55, 0.55))
                };
            }
        }
        if tap(Backspace) {
            self.level();
        }
        let capture = ctx.capture(if self.paused {
            Capture::Off
        } else {
            Capture::Locked
        });
        if !self.paused {
            let delta = if capture == Capture::Off {
                input.cursor_delta
            } else {
                input.look
            };
            self.mouse += self.settings.look(delta, dt);
            self.mouse.y = self.mouse.y.clamp(LOOK_DOWN, LOOK_UP);
            self.settings.queue_flight(input);
        }
        let glance = glam::vec2(
            self.settings.axis(input, ArrowLeft, ArrowRight) * 1.7,
            self.settings.axis(input, ArrowUp, ArrowDown) * 0.79,
        );
        if input.pressed(Button::Mouse(MouseButton::Right)) || self.settings.tap(input, KeyX) {
            self.mouse = glam::Vec2::ZERO;
        }
        let target = self.mouse + glance;
        let turn = target.x - self.look.x;
        let error = glam::vec2(
            turn.sin().atan2(turn.cos()),
            target.y.clamp(LOOK_DOWN, LOOK_UP) - self.look.y,
        );
        let change = error * (1. - (-22. * dt).exp());
        self.look += change;
        self.neck.glance(change, dt);
        let call = !self.paused && self.settings.tap(input, Period);
        self.mix.set(self.b, call, !self.paused);
        self.mix
            .vario(self.climb.filter(|_| self.vario && !self.paused));
        // The ears travel with the head, not with the chase-camera boom.
        let head = self.head(self.b, self.chase.y + self.look.y);
        self.mix.orient(
            self.b,
            (self.camera == 3).then_some(head),
            self.land.wind(self.b.pos, self.time),
        );
        let ear = head.center;
        self.mix.day = self.day;
        if !self.paused {
            self.mix.water(self.land, ear, head.gaze * Vec3::X);
            self.duet.listen(&self.mix, ear, head.gaze * Vec3::X);
        }
        self.mix
            .prey(ear, head.gaze * Vec3::X, self.wild.rustles(ear), false);
        let nearest = self.residents.nearest(self.b.pos);
        self.mix.habitat(
            self.land,
            self.b,
            self.time,
            self.look.x,
            nearest,
            !self.paused,
        );
        self.listen(!self.paused);
    }
    fn step(&mut self, _ctx: &mut Ctx, input: &mut Input, dt: f32) {
        self.last = self.b;
        if !self.frozen() {
            let u = self.pilot(input, dt);
            self.world_tick(u, dt);
        }
    }
    fn render(&mut self, ctx: &mut Ctx, blend: f32) -> Result<(), String> {
        if self.canvas.is_none() {
            return Ok(());
        }
        if ctx.size().contains(&0) {
            ctx.retry_later();
            return Ok(());
        }
        let size = ctx.size().map(|n| n as f32);
        let [w, h] = size;
        let paused = self.frozen();
        let blend = if paused { 1. } else { blend };
        let b = Self::interpolate(self.last, self.b, blend);
        let (mut view, gaze) = self.camera(b, w / h);
        if !paused {
            let lag = (1. - blend) / flight::HZ as f32;
            view.time = (self.time - lag).max(0.);
            view.travel =
                (self.travel - f64::from(self.land.prevailing().length() * lag)).max(0.) as f32;
        }
        let mut mesh = std::mem::take(&mut self.mesh);
        mesh.0.clear();
        // Put the cutaway and intact bird at opposite ends of the stream.
        // The two passes share everything between them.
        if let Some(head) = gaze {
            mesh.bird(b, self.land, view.time, plumage::Face::Eyes(head));
        }
        let mirror_start = mesh.0.len() as u32;
        // Wind and downstroke animation lives in the vertex shader.
        // At rest the seeded roots remain identical as we look around.
        if b.walking && b.v.length_squared() < 1e-6 {
            let (at, grass) = self
                .ground_cover
                .get_or_insert_with(|| (Vec3::MAX, plumage::Mesh::default()));
            if *at != b.pos {
                grass.0.clear();
                sward::draw(grass, self.land, b.pos);
                *at = b.pos;
            }
            mesh.0.extend_from_slice(&grass.0);
        } else {
            sward::draw(&mut mesh, self.land, b.pos);
        }
        understory::draw(&mut mesh, self.land, b, view.time);
        self.residents.draw(&mut mesh, b.pos, blend);
        if let Some(cranes) = &self.cranes {
            cranes.draw(&mut mesh, view.eye, blend);
        }
        flyway::draw(&mut mesh, self.land, &view);
        self.drift.draw(&mut mesh, view.eye, blend);
        drift::shower(&mut mesh, self.land, &view);
        let talus_start = mesh.0.len() as u32;
        botany::draw(&mut mesh, self.land, b.pos, view.travel);
        let casters = talus_start..mesh.0.len() as u32;
        pollen::draw(&mut mesh, self.land, b.pos, view.travel, view.time);
        self.wild
            .draw(&mut mesh, b, self.land, view.time, blend, view.eye);
        let cutaway_end = mesh.0.len() as u32;
        mesh.bird(
            b,
            self.land,
            view.time,
            gaze.map_or(plumage::Face::Free, plumage::Face::Mirror),
        );
        let visible_end = if gaze.is_some() {
            cutaway_end
        } else {
            mesh.0.len() as u32
        };
        let hud = self.overlay(size);
        let res = self.canvas.as_mut().ok_or("window not open")?.draw(
            ctx,
            self.land,
            view,
            &mesh,
            render::Layers {
                shared: mirror_start..visible_end,
                casters,
            },
            hud,
        );
        self.mesh = mesh;
        res
    }
    fn status(&self) -> String {
        let b = self.b;
        format!(
            "{:?} {} paused={} seed={} time={:.2} pos={:.2},{:.2},{:.2} yaw={:.2} bank={:.2} agl={:.1} speed={:.1} vz={:.1} air={:.1} camera={} look={:.2},{:.2} zoom={:.2} hud={} help={} settings={} {}",
            b.kind,
            self.mode(),
            self.frozen(),
            self.land.seed,
            self.time,
            b.pos.x,
            b.pos.y,
            b.pos.z,
            b.yaw,
            b.bank,
            b.clearance(self.land),
            b.speed,
            b.v.y,
            self.land.wind(b.pos, self.time).y,
            self.camera,
            self.look.x,
            self.look.y,
            self.zoom,
            self.hud,
            self.help,
            self.settings.open(),
            self.checkpoint.notice()
        )
    }
}
fn config() -> window::Config {
    let mut config = window::Config::new("wingwild");
    config.fixed = Some(window::Clock::new(flight::HZ, 12));
    config
}

fn main() -> Result<(), String> {
    let launch = window::Launch::from_env(window::Seeded::Yes)?;
    let seed = launch.seed()?.unwrap_or_else(world::fresh_seed);
    if !launch.args.is_empty() {
        return Err("wingwild [--seed N] [--script WxH]".into());
    }
    window::launch(config(), &launch, || Ok(Flight::new(seed)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn opening_and_pause_are_views_of_one_flight() -> Result<(), String> {
        let game = Flight::outing(7, chorus::Mix::default());
        let mut run = window::Headless::new(&config(), game)?;
        let frame = Duration::from_secs_f64(1. / 60.);
        let opening = run.game().b;
        for _ in 0..2 {
            let here = run.game().b;
            let time = run.game().time;
            for key in [
                KeyR, KeyL, KeyN, F8, F10, F11, F12, Digit1, Digit2, Digit3, Digit4, Digit5,
                Digit6, Digit7,
            ] {
                run.input(|i| i.press(Button::Key(key)));
                run.frame(frame)?;
                run.input(|i| i.release_all());
                assert!(run.game().paused && run.game().time == time);
                assert_eq!(run.game().b.kind, Kind::Eagle);
                assert_eq!(run.game().land.seed, 7);
                assert_eq!(run.game().b.pos, here.pos);
            }
            run.input(|i| {
                i.moved_to([200., 300.], true);
                i.press(Button::Mouse(MouseButton::Left));
            });
            run.frame(frame)?;
            assert!(run.game().paused);
            run.input(|i| {
                i.release_all();
                i.press(Button::Key(Enter));
            });
            for _ in 0..30 {
                run.frame(frame)?;
            }
            assert!(!run.game().frozen() && run.game().time > time);
            assert!(run.game().b.pos.distance(here.pos) > 1.);
            run.input(|i| {
                i.release_all();
                i.press(Button::Key(Escape));
            });
            run.frame(frame)?;
            run.input(|i| i.release_all());
            assert!(run.game().paused && !run.exited());
        }
        assert!(run.game().b.pos.distance(opening.pos) > 2.);
        Ok(())
    }

    #[test]
    fn hard_water_contact_costs_wing_power_not_a_return_to_the_ridge() -> Result<(), String> {
        let mut game = Flight::outing(0, chorus::Mix::default());
        let water = (0..1024)
            .map(|i| glam::vec2((i % 32 - 16) as f32, (i / 32 - 16) as f32) * 400.)
            .find(|p| game.land.bed(*p) < -20.)
            .ok_or("no open water")?;
        game.b.pos = range::point(water, 1.);
        game.b.v = Vec3::NEG_Y * 55.;
        game.b.speed = game.b.v.length();
        game.last = game.b;
        game.paused = false;
        let mut run = window::Headless::new(&config(), game)?;
        let frame = Duration::from_secs_f64(1. / 60.);
        for _ in 0..12 {
            run.frame(frame)?;
        }
        let f = run.game();
        assert!(!f.paused && f.b.walking && f.b.fatigue > 0.);
        let effort = f.b.fatigue;
        for _ in 0..30 {
            run.frame(frame)?;
        }
        let f = run.game();
        assert!(f.b.pos.xz().distance(water) < 3. && f.b.fatigue < effort);
        Ok(())
    }
}
