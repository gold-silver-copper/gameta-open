//! Shared contract. Fable implements in room.rs:
//! pub fn build() -> crate::api::Room
//! And in render.rs: pub struct Renderer with inherent methods
//! pub fn new(gpu: &gpu::Gpu, format: gpu::wgpu::TextureFormat, room: &crate::api::Room) -> Self
//! pub fn draw(&mut self, gpu: &gpu::Gpu, target: &gpu::wgpu::TextureView, size: [u32;2], view: &crate::api::View<'_>, hud: &gpu::Paint)
//! draw submits including HUD; main acquires/presents. Dependencies gpu (use gpu::wgpu for wgpu 30),
//! glam 0.33 (serde, bytemuck), bytemuck derive, serde, ron, window, surf, rtrb, play.
//! Metres, Y up; yaw 0 faces -Z, positive turns RIGHT (+X); pitch up positive.
//! Colors packed sRGB 0xRRGGBB. Angles radians. Times seconds.
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Mat {
    #[default]
    Concrete,
    Plaster,
    Wood,
    Metal,
    Glass,
    Fabric,
    Tile,
    Plastic,
    Rubber,
    Light,
    Brick,
    Stone,
    Leather,
    Water,
    Foliage,
    Asphalt,
    Carpet,
    Paper,
}

/// Oriented box. Static in world space, prop parts in prop local space.
/// Surf ramps are simply rotated solid boxes. Decorations may be non-solid.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Block {
    pub center: Vec3,
    pub half: Vec3,
    pub rot: Quat,
    pub mat: Mat,
    pub color: u32,
    pub solid: bool,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Loose,
    Breakable,
    Fixed,
    Swing(f32),  // signed change in yaw around prop origin
    Slide(Vec3), // world displacement
    Lift(Vec3),  // world displacement
    Switch(u16), // toggles Light.group
}

/// Stable id > 0. Author pos at pivot, yaw, parts, kind, name, mass (kg),
/// rest ..Default::default(). Sim mutates pos/yaw directly. Skip broken props.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Prop {
    pub id: u32,
    pub name: String,
    pub pos: Vec3,
    pub yaw: f32,
    pub parts: Vec<Block>,
    pub kind: Kind,
    pub mass: f32,
    pub vel: Vec3,
    pub open: f32,
    pub active: bool,
    pub broken: bool,
    pub group: u32,
}

impl Prop {
    pub fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        let r = Quat::from_rotation_y(-self.yaw);
        self.parts.iter().map(move |b| Block {
            center: self.pos + r * b.center,
            rot: r * b.rot,
            ..*b
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Light {
    pub pos: Vec3,
    pub color: u32,
    pub radius: f32,
    pub power: f32, // 0 off
    pub group: u16,
}

/// A continuous belt on a fixed walking surface. The ramp's local +Z runs
/// downhill. The two short level ends meet the existing gallery floors.
#[derive(Clone, Copy, Debug)]
pub struct Escalator {
    pub ramp: usize, // index in Room::blocks
    pub speed: f32,  // signed metres per second along the belt
    pub landing: f32,
}

#[derive(Default)]
pub struct Room {
    pub blocks: Vec<Block>,
    pub escalators: Vec<Escalator>,
    pub props: Vec<Prop>,
    pub lights: Vec<Light>,
    pub spawn: Vec3, // feet
    pub yaw: f32,
    pub bots: Vec<Vec3>, // feet, also patrol/respawn points, place some in immediate view
    pub places: Vec<(String, Vec3)>, // selectable named travel points (feet)
}

/// Named cuts and finishes reject unknown values at deserialization. Missing
/// selections use the original long-sleeved shirt, trousers and boots.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Base {
    #[default]
    Shirt,
    Undershirt,
    Sweater,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Belt {
    #[default]
    Standard,
    Utility,
    Bare,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Weave {
    #[default]
    Auto,
    Cotton,
    Canvas,
    Nylon,
    Wool,
    Denim,
    Leather,
    Rubber,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Outfit {
    pub base: Base,
    pub shorts: bool,
    pub shoes: bool,
    pub belt: Belt,
    pub top: Weave,
    pub bottom: Weave,
    pub footwear: Weave,
}

impl Outfit {
    fn original(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Avatar {
    pub height: f32, // 1.5..2.1
    pub build: f32,  // 0..1
    pub legs: f32,   // 0..1 proportion control
    pub skin: u32,
    pub hair: u32,
    pub eyes: u32,
    pub face: u8, // styles 0..5
    pub cut: u8,
    pub beard: u8,
    pub scar: bool,
    pub shirt: u32,
    pub coat: u32,
    pub pants: u32,
    pub boots: u32,
    pub gloves: u32,
    pub trim: u32,
    pub jacket: u8, // 0 off, 1..4 styles
    pub hat: u8,
    pub mask: bool,
    pub glasses: bool,
    pub pack: bool,
    pub headset: bool,
    pub textile: Mat,
    #[serde(default, skip_serializing_if = "Outfit::original")]
    pub outfit: Outfit,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Gear {
    pub shape: u8, // 0..5 fictional pulse device
    pub core: u8,  // 0..5
    pub fins: u8,  // 0..5
    pub shell: u32,
    pub accent: u32,
    pub glow: u32,
    pub mat: Mat,
    pub wear: f32, // 0..1
    pub decal: u8, // 0..5
    /// Custom voice from its original pack. Missing voices fall back to shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_id: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Body {
    pub feet: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub height: f32, // actual current stance height m
    pub stride: f32, // phase radians
    pub ground: bool,
    pub lean: f32,          // -1..1 right positive
    pub hand: Option<Vec3>, // interaction point
    pub kick: f32,          // 0..1 pulse animation
    pub focus: f32,         // 0..1 zoom
    #[serde(default)]
    pub gait: [f32; 3], // ski, slide, climb weights in 0..1
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Bot {
    pub feet: Vec3,
    pub yaw: f32,
    pub vel: Vec3,
    pub color: u32,
    pub phase: f32,  // stride radians
    pub hp: f32,     // 0..1
    pub flash: f32,  // 0..1
    pub charge: f32, // 0..1
    pub down: f32,   // seconds since collapse if hp == 0
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rig: Option<crate::arcade::rig::Rig>,
}

#[derive(Clone, Copy, Debug, Default)]
pub enum FxKind {
    #[default]
    Beam,
    Spark,
    Ring,
    Orb,
    Marker,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Fx {
    pub kind: FxKind,
    pub a: Vec3,
    pub b: Vec3, // beam end
    pub color: u32,
    pub size: f32, // radius metres
    pub life: f32, // remaining fraction 0..1
}

/// Preview replaces play camera, centered at 70% screen width (UI left 41%).
#[derive(Clone, Copy, Debug)]
pub enum Preview {
    Avatar {
        turn: f32,
        zoom: f32,
    }, // 0 faces viewer, zoom 1 full to 2.5 face
    Gear {
        turn: f32,
        zoom: f32,
    }, // 0 side view, zoom 0.6..2
    Item {
        turn: f32,
        zoom: f32,
        item: crate::items::Item,
    },
}

pub struct View<'a> {
    pub review: bool,
    /// Borrowed recording through the current sample, and its playback clock
    /// in simulation ticks (also for a ghost racing alongside the player).
    pub route_samples: &'a [Body],
    pub route_ticks: f32,
    pub terrain: &'a crate::space::Space,
    pub prone: f32,
    pub ducking: bool,
    pub skis: bool,
    pub traversing: f32,
    pub props: &'a [Prop],
    pub lights: &'a [Light],
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32, // vertical radians
    pub body: Body,
    pub avatar: Avatar,
    pub gear: Gear,
    pub bots: &'a [Bot],
    pub effects: &'a [Fx],
    pub ghost: Option<Body>,
    pub time: f32,
    pub daylight: f32, // 0 night .. 1 day
    pub rain: f32,     // 0..1, zero on RESORT
    pub snow: f32,     // 0..1, RESORT only
    pub preview: Option<Preview>,
}
