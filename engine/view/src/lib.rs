//! Where a game looks from. One [`Eye`] with one convention for every game:
//! +Y is up, yaw 0 looks along -z and a positive yaw turns right (clockwise
//! seen from above), pitch is up from level, roll banks the view clockwise
//! about its forward, all in radians. A player's turn stops the pitch at
//! [`PITCH_LIMIT`], so looking straight up or down never flips the view;
//! an eye set from a body's attitude ([`Eye::from_rotation`]) takes any. [`Look`] turns an eye by the mouse with the one sensitivity and
//! invert setting; [`Flyer`] is the free-fly camera every game has on
//! [`FLY_KEY`]; [`Chase`] trails a moving body.
//!
//! ```
//! use view::{Eye, Flyer, Look};
//! # let input = window::Input::default();
//! let mut flyer = Flyer::default();
//! let look = Look::default();
//! let game_eye = Eye::default();
//! // Each frame, before the game reads its own controls:
//! let ground = |_x: f32, _z: f32| 0.0;
//! match flyer.frame(&input, &look, game_eye, 1.0 / 60.0, ground) {
//!     Some(_fly) => { /* draw from the fly camera; the game's player waits */ }
//!     None => { /* the game plays and draws from its own eye */ }
//! }
//! ```

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use window::{Button, Capture, Input, KeyCode, MouseButton};

/// The most the pitch may be, up or down: just short of straight up, so
/// the eye's forward and up never line up (the view never flips).
pub const PITCH_LIMIT: f32 = 1.55;

/// The key that switches every game's free-fly camera on and off.
pub const FLY_KEY: KeyCode = KeyCode::F10;

/// Lowest a flying or chasing eye may go above the ground (m).
pub const CLEARANCE: f32 = 0.4;

/// A viewpoint: where, and which way (see the crate's convention).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eye {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
}

impl Eye {
    /// The way it looks, unit length.
    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(sy * cp, sp, -cy * cp)
    }

    /// Its right, level and unit length (before the roll: the way the
    /// fly camera and a walker move sideways).
    pub fn right(&self) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(c, 0.0, s)
    }

    /// The way the eye is turned: what takes the eye's own axes (forward
    /// -z, up +y, right +x) to the world's. Yaw, then pitch, then roll.
    pub fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, -self.yaw, self.pitch, -self.roll)
    }

    /// Its up, banked by the roll, unit length.
    pub fn up(&self) -> Vec3 {
        self.rotation() * Vec3::Y
    }

    /// At `pos`, looking along `dir` with `up` as near the top of the
    /// view as it can be: any attitude (a ship's, upside down included).
    pub fn facing(pos: Vec3, dir: Vec3, up: Vec3) -> Eye {
        let m = glam::camera::rh::view::look_to_mat4(Vec3::ZERO, dir.normalize_or(Vec3::NEG_Z), up);
        Eye::from_rotation(pos, Quat::from_mat4(&m).inverse())
    }

    /// An eye at `pos` turned as `rotation` (forward -z, up +y): any
    /// attitude, a vehicle's or a ship's, upside down included.
    pub fn from_rotation(pos: Vec3, rotation: Quat) -> Eye {
        let (yaw, pitch, roll) = rotation.normalize().to_euler(EulerRot::YXZ);
        Eye {
            pos,
            yaw: (-yaw).rem_euclid(std::f32::consts::TAU),
            pitch,
            roll: -roll,
        }
    }

    /// The world-to-eye matrix (right-handed, +Y up), the roll included.
    pub fn view(&self) -> Mat4 {
        glam::camera::rh::view::look_to_mat4(self.pos, self.forward(), self.up())
    }

    /// At `pos`, facing `dir` (level when `dir` has no length; a pitch
    /// past the limit is held at it).
    pub fn looking(pos: Vec3, dir: Vec3) -> Eye {
        let d = dir.normalize_or(Vec3::NEG_Z);
        let mut eye = Eye {
            pos,
            yaw: d.x.atan2(-d.z),
            pitch: d.y.clamp(-1.0, 1.0).asin(),
            roll: 0.0,
        };
        eye.turn(Vec2::ZERO);
        eye
    }

    /// Turns by `by` (yaw right, pitch up, radians): the yaw kept in
    /// 0..2π, the pitch within the limit. A turn that is not a number
    /// turns nothing.
    pub fn turn(&mut self, by: Vec2) {
        if by.is_finite() {
            self.yaw += by.x;
            self.pitch += by.y;
        }
        self.yaw = self.yaw.rem_euclid(std::f32::consts::TAU);
        self.pitch = self.pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }
}

/// How the player turns a view: one sensitivity and one invert for every
/// game (a share of the usual speed, and mouse up looks down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub sensitivity: f32,
    pub invert: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            sensitivity: 1.0,
            invert: false,
        }
    }
}

impl Look {
    /// Radians a pixel of mouse motion turns at sensitivity 1.
    pub const RADIANS_PER_PIXEL: f32 = 0.0022;
    /// The sensitivities a player may choose (0.02 is fractal-surf's
    /// slowest aim, 0.005 degrees a pixel; 8 two full turns across a
    /// 1280-pixel sweep).
    pub const SENSITIVITY: std::ops::RangeInclusive<f32> = 0.02..=8.0;

    /// The turn this frame's mouse asks for (yaw right, pitch up, radians).
    /// While the game holds the pointer that is its raw motion
    /// ([`Input::look`]). Where the platform refused to hold it (the game
    /// asked, nothing was held) the free cursor dragged with a mouse button
    /// down turns instead, so a game never loses mouse look.
    pub fn turn(&self, input: &Input) -> Vec2 {
        self.of(Look::motion(input))
    }

    /// The mouse's motion this frame in pixels (+x right, +y down) that
    /// turns a view: the raw motion while the pointer is held, a drag where
    /// the platform refused to hold it (see [`Look::turn`]), else none. For
    /// a game whose mouse is not a look (a stick, a cursor flight).
    pub fn motion(input: &Input) -> [f32; 2] {
        let held = input.focused && input.captured != Capture::Off;
        let dragged = input.focused
            && input.captured == Capture::Off
            && [MouseButton::Left, MouseButton::Right, MouseButton::Middle]
                .into_iter()
                .any(|b| input.held(Button::Mouse(b)));
        if held {
            input.look
        } else if dragged {
            input.cursor_delta
        } else {
            [0.0; 2]
        }
    }

    /// A turn for `motion` (pixels; +x right, +y down, as the mouse
    /// reports), with this sensitivity and invert.
    pub fn of(&self, [dx, dy]: [f32; 2]) -> Vec2 {
        let s = self
            .sensitivity
            .clamp(*Look::SENSITIVITY.start(), *Look::SENSITIVITY.end())
            * Look::RADIANS_PER_PIXEL;
        let up = if self.invert { 1.0 } else { -1.0 };
        Vec2::new(dx * s, dy * s * up)
    }
}

/// What the free-fly camera is asked to do this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fly {
    /// Right, up and forward, each in -1..1.
    pub dir: Vec3,
    /// Turn this frame: yaw right and pitch up (radians).
    pub turn: Vec2,
    pub fast: bool,
}

impl Fly {
    /// The fly camera's keys: W A S D move, Space and Q rise and sink,
    /// Shift is fast; the turn is the mouse's ([`Look::turn`]).
    pub fn from(input: &Input, look: &Look) -> Fly {
        let axis = |plus, minus| input.axis(plus, minus);
        Fly {
            dir: Vec3::new(
                axis(KeyCode::KeyD, KeyCode::KeyA),
                axis(KeyCode::Space, KeyCode::KeyQ),
                axis(KeyCode::KeyW, KeyCode::KeyS),
            ),
            turn: look.turn(input),
            fast: input.key(KeyCode::ShiftLeft) || input.key(KeyCode::ShiftRight),
        }
    }
}

/// The height over the ground (m) above which flying goes no faster: a
/// world with no ground (space: `ground` is `f32::MIN`) flies at this
/// height's speed.
pub const FASTEST_ABOVE: f32 = 2000.0;

/// Moves `eye` by `fly` over `dt` seconds, never below `ground` (x, z to
/// the ground's height) plus [`CLEARANCE`]. Faster the higher it is (up to
/// [`FASTEST_ABOVE`]), so a whole world is crossed quickly from high up.
pub fn fly(eye: &mut Eye, fly: Fly, dt: f32, ground: impl Fn(f32, f32) -> f32) {
    eye.turn(fly.turn);
    let fwd = eye.forward();
    let above = (eye.pos.y - ground(eye.pos.x, eye.pos.z)).clamp(1.0, FASTEST_ABOVE);
    let speed = (8.0 + above * 0.8) * if fly.fast { 6.0 } else { 1.0 };
    // (A direction that is not a number asks for nothing: clamping would
    // make NaN a full step.)
    let dir = if fly.dir.is_finite() {
        fly.dir.clamp(Vec3::splat(-1.0), Vec3::splat(1.0))
    } else {
        Vec3::ZERO
    };
    let step = (eye.right() * dir.x + Vec3::Y * dir.y + fwd * dir.z) * speed * dt.max(0.0);
    if step.is_finite() {
        eye.pos += step;
    }
    let floor = ground(eye.pos.x, eye.pos.z) + CLEARANCE;
    if floor.is_finite() {
        eye.pos.y = eye.pos.y.max(floor);
    }
}

/// The free-fly camera every game has: [`FLY_KEY`] switches it on (at the
/// game's own eye) and off. While it is on the game draws from it and its
/// own player waits.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flyer {
    eye: Option<Eye>,
    level: bool,
}

impl Flyer {
    /// A fly camera that never turns: it keeps the yaw and pitch it began
    /// with and only moves (a game seen from straight above pans and, by
    /// rising and sinking, zooms).
    pub fn level() -> Flyer {
        Flyer {
            eye: None,
            level: true,
        }
    }

    /// The fly camera's eye while it is on.
    pub fn eye(&self) -> Option<Eye> {
        self.eye
    }

    /// Once a frame: [`FLY_KEY`] pressed switches it (on at `from`, the
    /// game's eye now), and while on it flies by the keys and the mouse
    /// over `ground`. The eye to draw from while it is on.
    pub fn frame(
        &mut self,
        input: &Input,
        look: &Look,
        from: Eye,
        dt: f32,
        ground: impl Fn(f32, f32) -> f32,
    ) -> Option<Eye> {
        if input.key_pressed(FLY_KEY) {
            self.eye = match self.eye {
                Some(_) => None,
                None => {
                    // Level: a fly camera does not keep a fall's or a
                    // bank's roll.
                    let mut eye = Eye { roll: 0.0, ..from };
                    eye.turn(Vec2::ZERO);
                    Some(eye)
                }
            };
        }
        if let Some(eye) = &mut self.eye {
            let mut ask = Fly::from(input, look);
            if self.level {
                ask.turn = Vec2::ZERO;
            }
            fly(eye, ask, dt, ground);
        }
        self.eye
    }
}

/// How fast the chase camera takes up the body's height (1/s): bumps under
/// the wheels are smoothed away, a climb or a jump is followed within a
/// fraction of a second.
const LEVEL_RATE: f32 = 5.0;

/// Trails a body from behind and above: it swings round behind it like a
/// damped spring, so sudden turns are smoothed rather than copied, keeps
/// its distance however fast the body goes, and eases the body's height,
/// so the bumps under the wheels do not shake the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chase {
    pub eye: Eye,
    /// How far behind and above the body the camera wants to be (m).
    pub behind: f32,
    pub above: f32,
    /// How far round from straight behind the player has turned it
    /// (radians, + to the right).
    pub orbit: f32,
    /// The body's height as the camera follows it, eased; the camera's
    /// place relative to the body, and the eye's place it set last (if
    /// anything else has moved the eye since, it starts again from there).
    level: Option<f32>,
    offset: Option<(Vec3, Vec3)>,
}

impl Chase {
    pub fn new(eye: Eye) -> Chase {
        Chase {
            eye,
            behind: 6.0,
            above: 2.2,
            orbit: 0.0,
            level: None,
            offset: None,
        }
    }

    /// Follows a body at `target` heading along `heading` over `dt`
    /// seconds, never below `ground` plus [`CLEARANCE`].
    pub fn follow(
        &mut self,
        target: Vec3,
        heading: Vec3,
        dt: f32,
        ground: impl Fn(f32, f32) -> f32,
    ) {
        let flat = Vec3::new(heading.x, 0.0, heading.z).normalize_or(Vec3::NEG_Z);
        let flat = glam::Quat::from_rotation_y(-self.orbit) * flat;
        // Exponential approaches: frame-rate independent.
        let ease = |rate: f32| 1.0 - (-dt * rate).exp();
        let level = self
            .level
            .map_or(target.y, |l| l + (target.y - l) * ease(LEVEL_RATE));
        self.level = Some(level);
        let base = Vec3::new(target.x, level, target.z);
        // The camera's place relative to the body eases towards behind and
        // above it, so at a steady speed it sits exactly there: easing the
        // place itself left it a sixth of the speed further back (5 m at
        // 30 m/s).
        let want = flat * -self.behind + Vec3::Y * self.above;
        let offset = match self.offset {
            Some((offset, placed)) if placed == self.eye.pos => offset,
            _ => self.eye.pos - base,
        };
        let mut pos = base + offset.lerp(want, ease(6.0));
        pos.y = pos.y.max(ground(pos.x, pos.z) + CLEARANCE);
        self.offset = Some((pos - base, pos));
        self.eye = Eye::looking(pos, base + Vec3::Y * 0.8 - pos);
    }
}
