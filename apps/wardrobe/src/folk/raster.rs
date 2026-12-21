//! Drawing: a character as a small sprite seen from eight sides at five elevations,
//! and as the hand a first-person view shows. Nothing is read from a file;
//! every texel is put there by a rule of the body, the pose and the
//! materials worn and held.
//!
//! Both are drawn as solids with depth: the body, what it wears and what
//! it holds are placed in one space, turned to the side asked for, and
//! each texel shows whatever is nearest the eye there. A cloak hides what
//! is behind it because it is in front of it, from every side.
//!
//! A [`SpriteSurface`] is what a shader lights, not a picture: each texel
//! holds a palette ramp and shade, how much it glints, and the way it
//! faces. [`SpriteSurface::lit`] is the picture under one light, by the
//! palette's own rule ([`crate::folk::palette::shade`]).

mod canvas;
mod figure;
mod held;
mod viewmodel;

use crate::folk::character::Character;
use crate::folk::palette::{self, Light};

/// An eye-level character sprite's size in texels. See [`ViewDir::size`].
pub const SPRITE_SIZE: [u32; 2] = [96, 144];
/// The first-person hands' size in texels: a picture laid over the whole
/// height of the view, so that what is raised is not cut off part way up.
pub const FIRST_PERSON_SIZE: [u32; 2] = [192, 144];

/// A sprite to be lit: two layers of `width * height` texels, rows top
/// first.
#[derive(Clone, PartialEq, Eq)]
pub struct SpriteSurface {
    pub width: u32,
    pub height: u32,
    /// `[ramp, shade, luster, alpha]`: the palette ramp (0 to 7), the
    /// shade along it (0 darkest to 255), how much it glints (0 to 255),
    /// and 255 where something is drawn, 0 where nothing is.
    pub albedo: Vec<[u8; 4]>,
    /// `[nx, ny, nz, glow]`: the way the texel faces (x right, y up, z out
    /// toward the eye; -1..=1 as 0..=255) and how much it shines by itself.
    pub normal: Vec<[u8; 4]>,
}

/// A sprite is said by its size and how much is drawn, not texel by texel.
impl std::fmt::Debug for SpriteSurface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (w, h, drawn) = (self.width, self.height, self.coverage());
        write!(f, "SpriteSurface({w}x{h}, {drawn} texels drawn)")
    }
}

impl SpriteSurface {
    pub(crate) fn empty(width: u32, height: u32) -> SpriteSurface {
        let texels = width as usize * height as usize;
        SpriteSurface {
            width,
            height,
            albedo: vec![[0; 4]; texels],
            normal: vec![[128, 128, 255, 0]; texels],
        }
    }

    /// The albedo layer as an RGBA8 texture's bytes.
    pub fn albedo_bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.albedo)
    }

    /// The normal layer as an RGBA8 texture's bytes.
    pub fn normal_bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.normal)
    }

    /// The texel at (x, y), albedo and normal, when something is drawn
    /// there. Whatever `width` and `height` were set to, it reads no texel
    /// the layers do not hold.
    pub fn texel(&self, x: u32, y: u32) -> Option<([u8; 4], [u8; 4])> {
        if x >= self.width || y >= self.height {
            return None;
        }
        // In u64, where no width and height can overflow the sum.
        let at = u64::from(y) * u64::from(self.width) + u64::from(x);
        let at = usize::try_from(at).ok()?;
        let albedo = self.albedo.get(at).copied().filter(|a| a[3] > 0)?;
        Some((albedo, self.normal.get(at).copied()?))
    }

    /// How many texels are drawn on.
    pub fn coverage(&self) -> usize {
        self.albedo.iter().filter(|a| a[3] > 0).count()
    }

    /// The smallest box holding everything drawn: `[left, top, right,
    /// bottom]`, the last two one past the end.
    pub fn bounds(&self) -> Option<[u32; 4]> {
        let mut found: Option<[u32; 4]> = None;
        for y in 0..self.height {
            for x in 0..self.width {
                if self.texel(x, y).is_some() {
                    let [l, t, r, b] = found.unwrap_or([x, y, x + 1, y + 1]);
                    found = Some([l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)]);
                }
            }
        }
        found
    }

    /// The sprite as a picture under `light`: RGBA, every drawn texel a
    /// palette colour, the rest clear.
    pub fn lit(&self, light: &Light) -> Vec<[u8; 4]> {
        let texels = self.albedo.iter().zip(&self.normal);
        texels
            .map(
                |(albedo, normal)| match palette::shade(*albedo, *normal, light) {
                    Some([r, g, b]) => [r, g, b, 255],
                    None => [0; 4],
                },
            )
            .collect()
    }
}

/// Observer height angle, positive above the subject.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i8)]
pub enum Elevation {
    Below = -60,
    Low = -30,
    Level = 0,
    High = 30,
    Above = 60,
}

impl Elevation {
    pub const ALL: [Self; 5] = [Self::Above, Self::High, Self::Level, Self::Low, Self::Below];

    pub fn radians(self) -> f32 {
        (self as i8 as f32).to_radians()
    }

    pub fn nearest(radians: f32) -> Self {
        match (radians / std::f32::consts::FRAC_PI_6).round() as i32 {
            ..=-2 => Self::Below,
            -1 => Self::Low,
            1 => Self::High,
            2.. => Self::Above,
            _ => Self::Level,
        }
    }
}

/// One of eight sides to see a character from, 45 degrees apart: 0 is the
/// front, then round by the character's right (their main hand), so 2 is
/// their right side, 4 the back and 6 the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ViewDir(u8, Elevation);

impl ViewDir {
    pub const FRONT: ViewDir = ViewDir(0, Elevation::Level);
    pub const RIGHT: ViewDir = ViewDir(2, Elevation::Level);
    pub const BACK: ViewDir = ViewDir(4, Elevation::Level);
    pub const LEFT: ViewDir = ViewDir(6, Elevation::Level);
    /// The eight horizontal directions at eye level.
    pub const ALL: [ViewDir; 8] = [
        ViewDir(0, Elevation::Level),
        ViewDir(1, Elevation::Level),
        ViewDir(2, Elevation::Level),
        ViewDir(3, Elevation::Level),
        ViewDir(4, Elevation::Level),
        ViewDir(5, Elevation::Level),
        ViewDir(6, Elevation::Level),
        ViewDir(7, Elevation::Level),
    ];

    /// All 40 views in rows, from above to below, starting at the front.
    pub fn views() -> impl Iterator<Item = Self> {
        Elevation::ALL
            .into_iter()
            .flat_map(|e| Self::ALL.map(|side| side.at(e)))
    }

    /// The side numbered `index` (taken round past 7).
    pub const fn new(index: u8) -> ViewDir {
        ViewDir(index % 8, Elevation::Level)
    }

    pub fn at(self, elevation: Elevation) -> Self {
        Self(self.0, elevation)
    }

    pub fn elevation(self) -> Elevation {
        self.1
    }

    /// Observer displacement from the character's orbit centre, resolved
    /// along the character's own right, up and forward axes.
    pub fn from_offset([right, up, front]: [f32; 3]) -> Self {
        Self::from_angle(right.atan2(front)).at(Elevation::nearest(up.atan2(right.hypot(front))))
    }

    /// Extra vertical room for foreshortened, outstretched equipment.
    pub fn size(self) -> [u32; 2] {
        if self.1 == Elevation::Level {
            SPRITE_SIZE
        } else {
            [SPRITE_SIZE[0], 224]
        }
    }

    /// Texel corner at the ground between the feet, from the top left.
    pub fn anchor(self) -> [f32; 2] {
        let [w, h] = self.size();
        let y = if self.1 == Elevation::Level {
            h as f32 - 4.0
        } else {
            h as f32 * 0.5 + (60.0 * self.1.radians().cos()).round()
        };
        [w as f32 * 0.5, y]
    }

    pub fn index(self) -> u8 {
        self.0
    }

    /// The side nearest `radians` round from the front toward the
    /// character's right.
    pub fn from_angle(radians: f32) -> ViewDir {
        let eighths = radians / std::f32::consts::FRAC_PI_4;
        if !eighths.is_finite() {
            return ViewDir::FRONT;
        }
        Self::new((eighths.round() as i64).rem_euclid(8) as u8)
    }

    /// Its angle round from the front, degrees.
    pub fn degrees(self) -> u16 {
        u16::from(self.0) * 45
    }

    /// The sine and cosine of its angle round from the front: the same
    /// numbers for a side and the side across from it, so a body that is
    /// the same on both hands is drawn the same from both.
    pub(crate) fn turn(self) -> (f32, f32) {
        const HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;
        match self.0 {
            0 => (0.0, 1.0),
            1 => (HALF, HALF),
            2 => (1.0, 0.0),
            3 => (HALF, -HALF),
            4 => (0.0, -1.0),
            5 => (-HALF, -HALF),
            6 => (-1.0, 0.0),
            _ => (-HALF, HALF),
        }
    }

    pub fn name(self) -> &'static str {
        match self.0 {
            0 => "front",
            1 => "front right",
            2 => "right",
            3 => "back right",
            4 => "back",
            5 => "back left",
            6 => "left",
            _ => "front left",
        }
    }
}

/// What a character is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pose {
    Idle,
    /// A step of the walk, 0 to 3.
    Walk(u8),
    /// A moment of using what the main hand holds: 0 drawn back, 1 the
    /// blow, 2 followed through. (A bow: 0 an arrow nocked, 1 at full
    /// draw, 2 let go.)
    Use(u8),
}

/// `who` seen from `dir` in `pose`, [`ViewDir::size`] texels, grounded
/// at [`ViewDir::anchor`]. `frame` is the time's own count, for what moves by itself (a
/// torch's flame). The same arguments give the same sprite. Nothing held
/// is cut off by the sprite's edges, from any side, in any pose.
pub fn render_character(who: &Character, dir: ViewDir, pose: Pose, frame: u8) -> SpriteSurface {
    Model::Classic.render(who, dir, pose, frame)
}

/// The proportions used to build a figure, independent of its lighting.
/// Use the same model for drawing and framing its portrait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Classic,
    Anime,
}

impl Model {
    /// Portrait half-extents including hair, beard and headwear.
    pub const fn head_reach(self) -> [u32; 2] {
        match self {
            Self::Classic => HEAD_REACH,
            Self::Anime => [27, 29],
        }
    }

    pub fn render(self, who: &Character, dir: ViewDir, pose: Pose, frame: u8) -> SpriteSurface {
        figure::draw(who, dir, pose, frame, self)
    }

    pub fn head_middle(self, who: &Character, dir: ViewDir) -> [f32; 2] {
        figure::head_middle(who, dir, self)
    }

    pub fn head_bounds(self, who: &Character, dir: ViewDir) -> Option<[u32; 4]> {
        figure::head_bounds(who, dir, self)
    }
}

/// How far from the texel's corner nearest [`head_middle`] anyone's
/// [`head_bounds`] reach at most, in texels: to either side, and up or
/// down. Whoever they are, whatever is on the head, from every side.
pub const HEAD_REACH: [u32; 2] = [23, 25];

/// Where the middle of `who`'s head is in the sprite [`render_character`]
/// gives of them standing idle, seen from `dir`: texels from the left and
/// from the top. What looks closely at a face looks here.
pub fn head_middle(who: &Character, dir: ViewDir) -> [f32; 2] {
    Model::Classic.head_middle(who, dir)
}

/// Where `who`'s head, and all that is on it (hair, a beard, what is worn
/// on the head), reaches in the sprite [`render_character`] gives of them
/// standing idle, seen from `dir`: `[left, top, right, bottom]` in
/// texels, the last two one past the end. A braid's length down the back
/// is not counted. What looks closely at a face keeps this in its
/// picture: it is never further than [`HEAD_REACH`] from the head's
/// middle.
pub fn head_bounds(who: &Character, dir: ViewDir) -> Option<[u32; 4]> {
    Model::Classic.head_bounds(who, dir)
}

/// `who`'s own view of their hands, [`FIRST_PERSON_SIZE`] texels: the
/// right arm in its sleeve and glove holding the main hand's thing, and
/// the left when the off hand holds one or the main hand's takes both.
/// While `active`, `phase` (0..=1) is how far through using it they are
/// (a blow lands at 0.5; a bow is let go at 0.6); otherwise it is where
/// in a slow idle sway. Nothing held is on the picture's top, left or
/// right edge at any phase, or past it; only the bottom edge, where the
/// arms come from, has anything run off it.
pub fn render_first_person(who: &Character, phase: f32, active: bool) -> SpriteSurface {
    viewmodel::draw(who, phase, active)
}

#[cfg(test)]
mod laws;
#[cfg(test)]
mod tests;
