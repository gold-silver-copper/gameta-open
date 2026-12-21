//! A character as a 96 x 144 sprite. The body is built once, in its own
//! space (x to the character's right, y up from the soles, z out of the
//! chest): a pelvis, two legs of hip, knee and ankle, a torso, two arms of
//! shoulder, elbow and wrist reaching for where the pose puts the hand, a
//! head. What is worn is solid too and lies where it is worn: a cloak
//! behind the back, a shield before the arm, a robe's skirt round both
//! legs wherever the stride has put them.
//!
//! To draw a side, the space is turned and every solid is drawn with its
//! depth ([`Canvas`]): what is nearer the eye hides what is further, from
//! all eight sides alike, and no side is another turned left for right.

use super::canvas::{
    Axis, Canvas, Frame, Hit, Ink, Level, PROUD, Projection, Section, Skin, V3, add, cross, dot,
    mix, mul, sub, unit,
};
use super::held::{self, Bow, Carry};
use super::{Model, Pose, SPRITE_SIZE, SpriteSurface, ViewDir};
use crate::folk::character::{
    Age, BeardStyle, Brow, Character, Cheeks, Ears, EyeShape, EyeSpacing, Eyewear, HairColor,
    HairStyle, Jaw, Mark, Mouth, Nose, Posture, SkinTone, Skull,
};
use crate::folk::item::{ActionKind, CraftedGarment, CraftedTool, GarmentKind};
use crate::folk::material::Pattern;
use crate::folk::palette::{self, Ramp};

/// The picture's middle column and the row the soles stand on.
const MIDDLE: f32 = SPRITE_SIZE[0] as f32 / 2.0;
const GROUND: f32 = SPRITE_SIZE[1] as f32 - 4.0;
/// The rows from a face's eyes to its chin, on the head every skull is
/// measured against: what is on a face is counted in these.
const FACE: f32 = 11.47;
/// How high the ankle is over the sole.
const ANKLE: f32 = 3.4;
/// Texels to one of a held thing's units.
const TOOL: f32 = 3.0;
/// How far a figure's bow is drawn, in the bow's units: to the chin.
const DRAW: f32 = 3.5;
/// How much of a stride is taken under a skirt that reaches the ankles.
const HOBBLE: f32 = 0.62;
/// How far a skirt hangs clear of the legs under it.
const CLEAR: f32 = 1.2;
/// How many columns and rows are kept clear between what is held and the
/// picture's edges.
const MARGIN: i32 = 1;
/// How far off the skull hair stands.
const HAIR: f32 = 2.0;
/// How far from the string's place at full draw the hand that let it go
/// is.
const LET_GO: V3 = [2.0, 0.0, -2.0];
/// How far off the skin, or the hair, an eyepatch and its strap lie.
const PATCH: f32 = 0.8;
/// How far off the skull a crest of hair stands.
const CREST: f32 = 5.6;
/// How much contrast with the skin (in luma, of 255) a brow is drawn
/// with at least.
const BROW_CONTRAST: f32 = 24.0;

/// How a posture carries the body over its hips, in texels.
#[derive(Clone, Copy)]
struct Stance {
    /// How far forward of the hips the shoulders are.
    lean: f32,
    /// How far forward the chest is lifted.
    chest: f32,
    /// How much lower the shoulders are.
    drop: f32,
    /// How far forward of the spine the shoulders are rolled.
    roll: f32,
    /// How far forward of the shoulders the head is, and how much lower.
    nod: f32,
    sink: f32,
}

impl Stance {
    fn of(posture: Posture) -> Stance {
        let (lean, chest, drop, roll, nod, sink) = match posture {
            Posture::Upright => (0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            Posture::Proud => (-0.8, 2.0, 0.0, -1.2, -0.6, -1.0),
            Posture::Slouched => (2.2, -0.6, 1.0, 1.4, 1.6, 1.0),
            Posture::Hunched => (5.6, -1.0, 1.6, 2.2, 3.8, 3.0),
        };
        Stance {
            lean,
            chest,
            drop,
            roll,
            nod,
            sink,
        }
    }
}

pub(crate) fn draw(
    who: &Character,
    dir: ViewDir,
    pose: Pose,
    tick: u8,
    model: Model,
) -> SpriteSurface {
    let mut c = Canvas::figure(dir);
    let figure = Figure::new(who, dir, pose, tick, model);
    figure.draw(&mut c);
    c.surface
}

/// Where the middle of `who`'s head is in their sprite as they stand
/// idle, seen from `dir`: texels from the left and from the top.
pub(crate) fn head_middle(who: &Character, dir: ViewDir, model: Model) -> [f32; 2] {
    let head = Figure::new(who, dir, Pose::Idle, 0, model).head;
    let [x, y, _] = Projection::new(dir).point([head.origin.0, head.origin.1, head.z]);
    [x, y]
}

/// The rows of `who`'s sprite in `pose` that the skirt of what they wear
/// covers, first and one past the last: None when they wear no skirt.
#[cfg(test)]
pub(crate) fn skirt_rows(who: &Character, pose: Pose) -> Option<(u32, u32)> {
    let figure = Figure::new(who, ViewDir::FRONT, pose, 0, Model::Classic);
    let skirt = figure.skirt()?;
    let row = |h: f32| (GROUND - h).round().max(0.0) as u32;
    Some((row(skirt.top), row(skirt.hem)))
}

/// Where everything `who` holds reaches in the sprite, with nothing else
/// drawn and nothing cut off by the picture's edges: `[left, top, right,
/// bottom]`, the last two one past the end. None when nothing is held.
#[cfg(test)]
pub(crate) fn things_extent(
    who: &Character,
    dir: ViewDir,
    pose: Pose,
    tick: u8,
) -> Option<[i32; 4]> {
    let figure = Figure::new(who, dir, pose, tick, Model::Classic);
    let mut c = Canvas::measure(dir);
    for arm in &figure.fitted() {
        figure.thing(&mut c, arm);
    }
    c.extent()
}

/// `who`'s head by itself, with what is on it and no body: the face, the
/// hair and beard, and what is worn on the head; and with `braid`, the
/// length of a braid or a tail of hair too.
fn head(who: &Character, dir: ViewDir, braid: bool, model: Model) -> SpriteSurface {
    let mut c = Canvas::figure(dir);
    Figure::new(who, dir, Pose::Idle, 0, model).head_and_hair(&mut c, braid);
    c.surface
}

/// `who`'s body by itself: the legs and the trunk, with what is worn on
/// them, and no arms, head, cloak or anything held.
#[cfg(test)]
pub(crate) fn body_alone(who: &Character, dir: ViewDir) -> SpriteSurface {
    let [w, h] = SPRITE_SIZE;
    let mut c = Canvas::new(w, h);
    let figure = Figure::new(who, dir, Pose::Idle, 0, Model::Classic);
    figure.legs(&mut c);
    figure.torso(&mut c);
    figure.armour(&mut c);
    c.surface
}

/// The rows of `who`'s sprite the waist and the hips are on, as they
/// stand idle.
#[cfg(test)]
pub(crate) fn waist_and_hips(who: &Character) -> (u32, u32) {
    let figure = Figure::new(who, ViewDir::FRONT, Pose::Idle, 0, Model::Classic);
    let (top, bottom) = figure.trunk();
    let row = |h: f32| (GROUND - h).round().max(0.0) as u32;
    (row(lerp(top, bottom, 0.7)), row(figure.hip_y - 2.0))
}

/// The quiver on `who`'s back by itself, as it is in their sprite, and
/// where all of it reaches whether the picture has room for it or not
/// (`[left, top, right, bottom]`, the last two one past the end): None
/// when they carry none.
#[cfg(test)]
pub(crate) fn quiver_alone(
    who: &Character,
    dir: ViewDir,
    pose: Pose,
) -> Option<(SpriteSurface, [i32; 4])> {
    let mut c = Canvas::figure(dir);
    Figure::new(who, dir, pose, 0, Model::Classic).quiver(&mut c);
    let extent = c.extent()?;
    Some((c.surface, extent))
}

/// Only the quiver tube and arrows (without its chest strap), for testing
/// tube visibility separately from the strap.
#[cfg(test)]
pub(crate) fn quiver_tube_alone(
    who: &Character,
    dir: ViewDir,
    pose: Pose,
) -> Option<SpriteSurface> {
    let mut c = Canvas::figure(dir);
    Figure::new(who, dir, pose, 0, Model::Classic).quiver_parts(&mut c, false);
    c.extent()?;
    Some(c.surface)
}

/// `who`'s head by itself, with all that is on it and no body.
#[cfg(test)]
pub(crate) fn head_alone(who: &Character, dir: ViewDir) -> SpriteSurface {
    head(who, dir, true, Model::Classic)
}

/// Where `who`'s head and what is on it reach in their sprite as they
/// stand idle, seen from `dir` (`[left, top, right, bottom]`, the last
/// two one past the end): the face, the hair and beard, and what is worn
/// on the head. A braid's length down the back is the back's.
pub(crate) fn head_bounds(who: &Character, dir: ViewDir, model: Model) -> Option<[u32; 4]> {
    head(who, dir, false, model).bounds()
}

/// The hand that is on a thing beside the one that holds it.
#[cfg(test)]
pub(crate) struct Support {
    /// Its wrist, and the two ends of the length it may be anywhere on
    /// (the haft; one place, for a bow's string): in the character's
    /// space.
    pub wrist: V3,
    pub on: (V3, V3),
    /// That hand by itself, and the thing by itself, as they are in the
    /// sprite.
    pub hand: SpriteSurface,
    pub thing: SpriteSurface,
}

/// The support hand of what `who` holds in both hands, in `pose`: None
/// when the main hand's thing does not take both, or is only carried.
#[cfg(test)]
pub(crate) fn support(who: &Character, dir: ViewDir, pose: Pose) -> Option<Support> {
    let tool = who.wardrobe.main_hand().filter(|t| t.kind().two_handed())?;
    let Pose::Use(_) = pose else { return None };
    let figure = Figure::new(who, dir, pose, 1, Model::Classic);
    let [right, left] = figure.fitted();
    let bow = held::carry(tool.kind()) == Carry::Bow;
    let (holds, helps) = if bow { (left, right) } else { (right, left) };
    let on = match held::grip(tool.kind()) {
        Some((from, to)) => {
            let at = |units: f32| add(holds.grip(), mul(holds.along, units * TOOL));
            (at(from), at(to))
        }
        // The string's middle; let go, where the hand left it.
        None => {
            let mut drawn = holds.bow;
            let mut back = [0.0; 3];
            if !drawn.arrow {
                drawn.pull = 1.0;
                back = LET_GO;
            }
            let nock = add(holds.hand, mul(holds.edge, drawn.nock() * TOOL));
            (add(nock, back), add(nock, back))
        }
    };
    let [w, h] = SPRITE_SIZE;
    let (mut hand, mut thing) = (Canvas::new(w, h), Canvas::new(w, h));
    figure.fist(&mut hand, &helps);
    figure.thing(&mut thing, &holds);
    Some(Support {
        wrist: helps.wrist,
        on,
        hand: hand.surface,
        thing: thing.surface,
    })
}

/// A deterministic 0..1 for a row or a column.
fn chance(salt: u64, i: i32) -> f32 {
    seed::unit(seed::cell(0xc10a4, salt, i, 0))
}

/// How far a column is from the picture's middle, counted in columns:
/// the same for a column and the one across from it, so that what is
/// ragged by column has one outline from before and from behind.
fn from_middle(x: i32) -> i32 {
    (2 * x + 1 - SPRITE_SIZE[0] as i32).abs() / 2
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// A leg's joints, in the character's space.
#[derive(Clone, Copy)]
struct Leg {
    hip: V3,
    knee: V3,
    ankle: V3,
    toe: V3,
}

/// An arm's joints, what its hand holds and the frame that is held in.
#[derive(Clone, Copy)]
struct Arm<'a> {
    shoulder: V3,
    elbow: V3,
    wrist: V3,
    hand: V3,
    along: V3,
    edge: V3,
    out: V3,
    tool: Option<&'a CraftedTool>,
    bow: Bow,
    /// How far up its haft from where it is carried the thing is held,
    /// texels: it is drawn that much further back through the hand.
    slid: f32,
}

impl Arm<'_> {
    /// Where the place its thing is drawn from is: the hand, when it is
    /// held where it is carried.
    fn grip(&self) -> V3 {
        sub(self.hand, mul(self.along, self.slid))
    }
}

/// Where a hand is put and how what it holds lies: the hand's place, the
/// way the elbow bends, and the thing's own frame.
#[derive(Clone, Copy)]
struct Hold {
    target: V3,
    pole: V3,
    along: V3,
    edge: V3,
    out: V3,
}

/// A shell hung on the body: its top and bottom (heights over the
/// soles) and its level at each height.
type Shape<'a> = ((f32, f32), Box<dyn Fn(Level) -> Section + 'a>);

/// The skirt of a garment: from `top` down to `hem` (heights over the
/// soles), `flare` texels wider at the hem than at the hips.
#[derive(Clone, Copy)]
struct Skirt {
    top: f32,
    hem: f32,
    flare: f32,
    /// It reaches the ankles: both legs are inside it all the way down.
    long: bool,
}

/// Where the elbow and wrist of an arm are: upper arm `l1` and forearm
/// `l2` long from `shoulder`, reaching toward `target` as far as they go,
/// the elbow bent toward `pole`. The lengths never change, so the arm
/// never leaves its shoulder.
fn reach(shoulder: V3, target: V3, (l1, l2): (f32, f32), pole: V3) -> (V3, V3) {
    let to = sub(target, shoulder);
    let far = dot(to, to).sqrt();
    let way = if far < 1e-3 {
        [0.0, -1.0, 0.0]
    } else {
        mul(to, 1.0 / far)
    };
    let d = far.clamp((l1 - l2).abs() + 0.07, l1 + l2 - 0.07);
    let wrist = add(shoulder, mul(way, d));
    let along = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let off = (l1 * l1 - along * along).max(0.0).sqrt();
    let bend = sub(pole, mul(way, dot(pole, way)));
    let bend = if dot(bend, bend) < 1e-4 {
        [0.0, 0.0, -1.0]
    } else {
        unit(bend)
    };
    let elbow = add(shoulder, add(mul(way, along), mul(bend, off)));
    (elbow, wrist)
}

/// How near an arm's two bones at full stretch a hand is asked to be at
/// most, so that it is where it was asked to be ([`reach`]).
const SHORT: f32 = 0.11;

/// The place on the line from `from` to `to` nearest `from` that is
/// within `far` of `centre`: None when no place on it is.
fn nearest_within(centre: V3, far: f32, from: V3, to: V3) -> Option<V3> {
    let (way, off) = (sub(to, from), sub(from, centre));
    let outside = dot(off, off) - far * far;
    if outside <= 0.0 {
        return Some(from);
    }
    // Where the line enters the ball about `centre`.
    let (a, b) = (dot(way, way), dot(off, way));
    let root = b * b - a * outside;
    if a < 1e-9 || root < 0.0 {
        return None;
    }
    let t = (-b - root.sqrt()) / a;
    (0.0..=1.0).contains(&t).then(|| mix(from, to, t))
}

/// The place on the line from `from` to `to` nearest `centre`.
fn nearest_on(centre: V3, from: V3, to: V3) -> V3 {
    let way = sub(to, from);
    let long = dot(way, way);
    if long < 1e-9 {
        return from;
    }
    mix(
        from,
        to,
        (dot(sub(centre, from), way) / long).clamp(0.0, 1.0),
    )
}

/// What a mark puts on a texel of the face.
#[derive(Clone, Copy)]
enum Dab {
    /// An ink of its own, whatever the skin there is: an eye, a lid, a lip.
    Ink(Ink),
    /// Hair: a brow, which a scar cuts through.
    Hair(Ink),
    /// The skin that is there, this much lighter (darker, when negative).
    Shade(f32),
}

/// The marks of a face, each a texel and what is put there. The first
/// mark at a texel is the one seen: an eye before a nose.
#[derive(Default)]
struct Marks {
    raw: Vec<((i32, i32), Dab)>,
    origin: (i32, i32),
    size: (usize, usize),
    grid: Vec<Option<Dab>>,
}

impl Marks {
    fn ink(&mut self, x: i32, y: i32, ink: Ink) {
        self.raw.push(((x, y), Dab::Ink(ink)));
    }

    fn hair(&mut self, x: i32, y: i32, ink: Ink) {
        self.raw.push(((x, y), Dab::Hair(ink)));
    }

    fn shade(&mut self, x: i32, y: i32, by: f32) {
        self.raw.push(((x, y), Dab::Shade(by)));
    }

    fn bake(mut self) -> Self {
        let Some(&((mut x0, mut y0), _)) = self.raw.first() else {
            return self;
        };
        let (mut x1, mut y1) = (x0, y0);
        for &((x, y), _) in &self.raw {
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        let (w, h) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
        let mut grid = vec![None; w * h];
        for ((x, y), dab) in self.raw.drain(..) {
            if let Some(slot) = grid.get_mut((y - y0) as usize * w + (x - x0) as usize)
                && slot.is_none()
            {
                *slot = Some(dab);
            }
        }
        self.origin = (x0, y0);
        self.size = (w, h);
        self.grid = grid;
        self
    }

    fn at(&self, x: i32, y: i32) -> Option<Dab> {
        let dx = usize::try_from(x - self.origin.0).ok()?;
        let dy = usize::try_from(y - self.origin.1).ok()?;
        (dx < self.size.0 && dy < self.size.1)
            .then(|| *self.grid.get(dy * self.size.0 + dx)?)
            .flatten()
    }
}

/// An eye as one side sees it: the column of its pupil, the way its
/// outer corner is from there (1 to the picture's right), the columns of
/// it that are seen (counted outward from the pupil, first and last),
/// and whether it is the character's right eye.
#[derive(Clone, Copy)]
struct Seen {
    pupil: i32,
    outer: i32,
    columns: (i32, i32),
    right: bool,
}

impl Seen {
    /// The column `u` outward from the pupil, where the eye is seen.
    fn column(&self, u: i32) -> Option<i32> {
        let (first, last) = self.columns;
        (first..=last)
            .contains(&u)
            .then_some(self.pupil + self.outer * u)
    }

    /// The same for the brow over it, which reaches a column past the
    /// eye's corners.
    fn column_of_brow(&self, u: i32) -> Option<i32> {
        let (first, last) = self.columns;
        (first.min(-1)..=last + 1)
            .contains(&u)
            .then_some(self.pupil + self.outer * u)
    }
}

/// A three-column iris suspended from the upper lid. Only the outside
/// corner gets a lower stroke; leave the rest open to the cheek. The
/// catchlight is on the same side of both pupils, not mirrored.
fn ink_eye(m: &mut Marks, seen: Seen, eye: i32, shape: EyeShape, iris: Ink, blind: bool) {
    let line = Ink::flat((Ramp::Stone, 0));
    let white = Ink::flat((Ramp::Stone, 7));
    let (top, corner, low) = match shape {
        EyeShape::Almond => (-2, -1, 1),
        EyeShape::Round => (-3, -2, 2),
        EyeShape::Narrow => (-1, -1, 1),
        EyeShape::Upturned => (-2, -2, 1),
        EyeShape::Downturned => (-2, 0, 1),
        EyeShape::DeepSet => (-2, -1, 1),
    };
    let (first, last) = seen.columns;
    for u in first..=last {
        let x = seen.pupil + u * seen.outer;
        let lid = match u {
            -2 => top + 1,
            2.. => corner,
            _ => top,
        };
        m.ink(x, eye + lid, line);
        if (u == 2 && shape == EyeShape::Upturned) || shape == EyeShape::DeepSet {
            m.ink(x, eye + lid - 1, line);
        }
        // Round off the lower iris; the white stops above the tip.
        let bottom = match u.abs() {
            2 => (low - 1).min(0).max(lid + 1),
            1 if low > 0 => low - 1,
            _ => low,
        };
        for y in lid + 1..=bottom {
            let ink = if u.abs() == 2 {
                white.lit(if y == lid + 1 { -1.0 } else { 0.0 })
            } else if blind {
                white.lit(-1.0)
            } else if u == -seen.outer && y == top + 1 && shape != EyeShape::Narrow {
                white.shiny(1.0)
            } else if y == bottom {
                iris.lit(if u == 0 { 2.0 } else { 1.0 })
            } else if u == 0 {
                line
            } else {
                iris.lit(if y <= top + 1 { -2.0 } else { -0.5 })
            };
            m.ink(x, eye + y, ink);
        }
        if u == 2 && shape == EyeShape::Round {
            m.ink(x, eye + bottom + 1, line.lit(1.0));
        }
    }
}

/// One texel of an eye's drawing.
#[derive(Clone, Copy)]
enum Cell {
    White,
    /// A white in the shadow of its lid.
    Dim,
    Pupil,
    Iris,
    Glint,
    /// The line of a lid, and the darker one of a lash.
    Lid,
    Lash,
    /// The skin, this much lighter (darker, when negative).
    Shade(f32),
}

/// An eye's drawing: each texel by how many columns outward from the
/// pupil it is (the inner corner is -1) and how many rows under the
/// eyes' row. Every shape has its pupil at (0, 0) or over it, an iris of
/// the eyes' colour beside or under that, and a white.
fn eye_cells(shape: EyeShape) -> &'static [(i32, i32, Cell)] {
    use Cell::{Dim, Glint, Iris, Lash, Lid, Pupil, Shade, White};
    match shape {
        // A lid's clean line over a pupil, an iris and a white.
        EyeShape::Almond => &[
            (-1, -1, Shade(-2.0)),
            (0, -1, Lid),
            (1, -1, Lid),
            (2, -1, Lid),
            (-1, 0, Shade(-1.5)),
            (0, 0, Pupil),
            (1, 0, Iris),
            (2, 0, White),
            (3, 0, Shade(-1.0)),
            (0, 1, Shade(-1.0)),
            (1, 1, Shade(-1.0)),
            (2, 1, Shade(-1.0)),
        ],
        // Two rows open under an arch: the pupil and its glint over the
        // iris, a white at each side.
        EyeShape::Round => &[
            (0, -2, Lid),
            (1, -2, Lid),
            (2, -2, Lid),
            (-1, -1, Lid),
            (0, -1, Pupil),
            (1, -1, Glint),
            (2, -1, White),
            (3, -1, Lid),
            (-1, 0, White),
            (0, 0, Iris),
            (1, 0, Iris),
            (2, 0, White),
            (3, 0, Shade(-1.5)),
            (0, 1, Shade(-1.0)),
            (1, 1, Shade(-1.0)),
            (2, 1, Shade(-1.0)),
        ],
        // A slit: a heavy lid over all of it and its fold over that, the
        // white dim under it, and the lower lid drawn up.
        EyeShape::Narrow => &[
            (0, -2, Shade(-1.2)),
            (1, -2, Shade(-1.2)),
            (2, -2, Shade(-1.2)),
            (3, -2, Shade(-1.2)),
            (-1, -1, Lid),
            (0, -1, Lid),
            (1, -1, Lid),
            (2, -1, Lid),
            (3, -1, Lid),
            (-1, 0, Lid),
            (0, 0, Pupil),
            (1, 0, Iris),
            (2, 0, Dim),
            (3, 0, Shade(-2.0)),
            (0, 1, Shade(-2.0)),
            (1, 1, Shade(-2.0)),
            (2, 1, Shade(-2.0)),
        ],
        // The outer corner a row up, with a lash past it.
        EyeShape::Upturned => &[
            (2, -2, Lid),
            (3, -2, Lash),
            (-1, -1, Shade(-2.0)),
            (0, -1, Lid),
            (1, -1, Lid),
            (2, -1, White),
            (-1, 0, Shade(-1.5)),
            (0, 0, Pupil),
            (1, 0, Iris),
            (2, 0, Shade(-1.5)),
            (0, 1, Shade(-1.0)),
            (1, 1, Shade(-1.0)),
        ],
        // The outer corner a row down, the lid drooping to it.
        EyeShape::Downturned => &[
            (-1, -1, Shade(-2.0)),
            (0, -1, Lid),
            (1, -1, Lid),
            (2, -1, Shade(-2.5)),
            (-1, 0, Shade(-1.5)),
            (0, 0, Pupil),
            (1, 0, Iris),
            (2, 0, Lid),
            (0, 1, Shade(-1.0)),
            (1, 1, Shade(-1.0)),
            (2, 1, White),
            (3, 1, Lid),
            (2, 2, Shade(-1.5)),
            (3, 2, Shade(-1.5)),
        ],
        // Sunk in its socket: shadow all round it, the white dim.
        EyeShape::DeepSet => &[
            (0, -2, Shade(-2.0)),
            (1, -2, Shade(-2.0)),
            (2, -2, Shade(-2.0)),
            (-1, -1, Shade(-2.5)),
            (0, -1, Lid),
            (1, -1, Lid),
            (2, -1, Lid),
            (3, -1, Shade(-2.5)),
            (-1, 0, Shade(-2.5)),
            (0, 0, Pupil),
            (1, 0, Iris),
            (2, 0, Dim),
            (3, 0, Shade(-2.5)),
            (-1, 1, Shade(-2.0)),
            (0, 1, Shade(-2.0)),
            (1, 1, Shade(-2.0)),
            (2, 1, Shade(-2.0)),
            (3, 1, Shade(-2.0)),
            (0, 2, Shade(-1.0)),
            (1, 2, Shade(-1.0)),
            (2, 2, Shade(-1.0)),
        ],
    }
}

struct Figure<'a> {
    anime: bool,
    who: &'a Character,
    pose: Pose,
    tick: u8,
    /// The character's space in the picture, and the head's own about its
    /// middle.
    f: Frame,
    head: Frame,
    /// The skull's radii, and how far over the head's middle the eyes'
    /// row ends ([`head_radii`]).
    radii: V3,
    eye_line: f32,
    /// The body's size, 0.9..=1.1, and girth, 0..=1.
    scale: f32,
    build: f32,
    /// Heights of the hips and the shoulders.
    hip_y: f32,
    shoulder_y: f32,
    /// Half-widths across at the shoulders, waist and hips, and half the
    /// body's depth.
    front_half: f32,
    waist: f32,
    hips: f32,
    depth_half: f32,
    /// How full the hips are, 0..=1, and how the body is carried.
    seat: f32,
    stance: Stance,
    /// The right leg, then the left.
    legs: [Leg; 2],
    skin: Ink,
    hair: Ink,
}

impl<'a> Figure<'a> {
    fn new(who: &'a Character, dir: ViewDir, pose: Pose, tick: u8, model: Model) -> Figure<'a> {
        let anime = model == Model::Anime;
        // The body's fields can be set to anything: read as proportions.
        let b = who.body.sane();
        let scale = 0.9 + 0.2 * b.height;
        let (build, broad) = (b.build, b.shoulders);
        // Build the silhouette before posing. Clothing and joint locations
        // share these measurements rather than scaling a dressed sprite.
        let (leg, torso, span, girth, waist) = match model {
            Model::Classic => (43.47, 34.53, 1.0, 1.0, 1.0),
            Model::Anime => (51.0, 32.0, 0.89 + 0.09 * broad, 0.90, 0.81 + 0.14 * build),
        };
        let hips = (11.4 + 5.4 * build + 4.4 * (b.hips - 0.5)) * girth;
        let stance = Stance::of(who.posture);
        let leg = leg * scale;
        let (thigh, shin) = ((leg - ANKLE) / 2.0, (leg - ANKLE) / 2.0);
        // A skirt to the ankles shortens the stride, and the foot under
        // it is not lifted toe first.
        let robed = who.wardrobe.tunic().map(|t| t.kind()) == Some(GarmentKind::Robe);
        let gait = if robed { HOBBLE } else { 1.0 };
        // Each leg's swing forward and its knee's bend, right then left.
        let strides: [(f32, f32); 2] = match pose {
            Pose::Walk(n) => match n % 4 {
                0 => [(0.42, 0.08), (-0.36, 0.3)],
                1 => [(0.0, 0.0), (0.2, 0.95)],
                2 => [(-0.36, 0.3), (0.42, 0.08)],
                _ => [(0.2, 0.95), (0.0, 0.0)],
            },
            _ => [(0.0, 0.0); 2],
        };
        // From the hip down: the knee, the ankle and the way the foot points.
        let chain = |(swing, bend): (f32, f32)| {
            let (swing, bend) = (swing * gait, bend * gait);
            let (s1, c1) = swing.sin_cos();
            let (s2, c2) = (swing - bend).sin_cos();
            let knee = [0.0, -thigh * c1, thigh * s1];
            let ankle = add(knee, [0.0, -shin * c2, shin * s2]);
            let rise = if robed { s2.min(0.0) } else { s2 };
            (knee, ankle, [0.0, rise, c2])
        };
        let chains = strides.map(chain);
        // The lower foot is on the ground: the hips are as high as that
        // leaves them.
        let lowest = chains
            .iter()
            .map(|(_, [_, y, _], _)| *y)
            .fold(0.0, f32::min);
        let hip_y = ANKLE - lowest;
        let sides = [1.0, -1.0];
        let mut made = chains.iter().zip(sides).map(|((knee, ankle, foot), side)| {
            let hip = [side * hips * 0.5, hip_y, 0.0];
            let ankle = add(hip, *ankle);
            Leg {
                hip,
                knee: add(hip, *knee),
                ankle,
                toe: add(ankle, add(mul(*foot, 6.8), [0.0, -0.8, 0.0])),
            }
        });
        let still = Leg {
            hip: [0.0; 3],
            knee: [0.0; 3],
            ankle: [0.0; 3],
            toe: [0.0; 3],
        };
        let legs = [made.next().unwrap_or(still), made.next().unwrap_or(still)];
        let shoulder_y = hip_y + torso * scale - stance.drop;
        let (sin, cos) = dir.turn();
        let f = Frame {
            origin: (MIDDLE, GROUND),
            z: 0.0,
            sin,
            cos,
        };
        // The head's middle is set on the texel grid, so a face is the
        // same texels whatever body it is on. A bull's neck is short and
        // a slim one long.
        let ([rx, ry, rz], line) = head_radii(who.face.skull);
        // Keep the skull in proportion even on the shortest bodies. The
        // eyes sit lower on a young face; leave room for the bridge and
        // chin on an older one. Hair and hats grow from these same radii.
        let (radii, eye_line) = if anime {
            let (crown, lift) = match who.face.age {
                Age::Young => (0.65, -1.0),
                Age::Adult => (0.3, 0.0),
                Age::Seasoned | Age::Old => (0.0, 1.0),
            };
            let height = (10.6 + (ry - 11.2) * 0.55 + crown) * scale;
            let width = (9.1 + (rx - 9.33) * 0.75 + crown * 0.45) * (0.5 + 0.5 * scale);
            ([width, height, rz * 0.96], line + lift)
        } else {
            ([rx, ry, rz], line)
        };
        let [_, ry, _] = radii;
        let [hx, hy, hz] = f.point([
            0.0,
            shoulder_y + 4.13 - 1.87 * who.neck() + ry - stance.sink,
            1.4 + stance.lean + stance.nod,
        ]);
        let head = f.about([(hx * 2.0).round() / 2.0, hy.round(), hz]);
        Figure {
            anime,
            who,
            pose,
            tick,
            f,
            head,
            radii,
            eye_line,
            scale,
            build,
            hip_y,
            shoulder_y,
            front_half: (13.8 + 4.8 * broad + 2.67 * build) * span,
            waist: (10.2 + 7.2 * build - 2.0 * (b.hips - 0.5)) * waist,
            hips,
            depth_half: (8.4 + 4.8 * build) * girth,
            seat: b.hips,
            stance,
            legs,
            skin: Ink::flat(who.skin.ink()),
            hair: Ink::flat(who.hair_color.ink()),
        }
    }

    fn youthful(&self) -> bool {
        self.anime && matches!(self.who.face.age, Age::Young | Age::Adult)
    }

    /// The heavier brow sits low over a compact eye. A beard changes the
    /// linework, not the skull, hairline or placement of the mouth.
    fn open_eyes(&self) -> bool {
        self.youthful()
            && self.who.beard == BeardStyle::None
            && !matches!(self.who.face.brow, Brow::Heavy | Brow::Weathered)
    }

    fn draw(&self, c: &mut Canvas) {
        self.legs(c);
        self.torso(c);
        self.armour(c);
        if let Some(cloak) = self.who.wardrobe.cloak() {
            self.cloak(c, cloak);
            self.mantle(c, cloak);
        }
        self.quiver(c);
        self.head_and_hair(c, true);
        for arm in self.fitted().iter().rev() {
            self.limb(c, arm);
            self.fist(c, arm);
            self.thing(c, arm);
        }
    }

    /// The head and what is on it: the face, the hair and beard (a patch
    /// lies over the hair it covers), with `tails` the length of a braid
    /// or a tail of hair, and what is worn on the head.
    fn head_and_hair(&self, c: &mut Canvas, tails: bool) {
        let patched = self.who.face.mark == Mark::Eyepatch;
        self.face(c);
        self.cord(c);
        let before_hair = (patched && self.who.hair != HairStyle::Bald).then(|| c.depths());
        self.hair_and_beard(c);
        if patched {
            let hair_mask = before_hair.map(|b| c.written_since(&b));
            self.eyepatch(c, &hair_mask.unwrap_or_default());
        }
        if tails {
            self.tails(c);
        }
        self.headgear(c);
    }

    /// Where a garment's body material is, as ink.
    fn ink_of(garment: Option<&CraftedGarment>) -> Option<Ink> {
        garment.map(|g| Ink::of(g.body()))
    }

    /// A limb between two joints of the character's space.
    fn bone(&self, c: &mut Canvas, a: V3, b: V3, radii: (f32, f32), ink: &Ink) {
        c.capsule3(self.f.point(a), self.f.point(b), radii, ink);
    }

    /// A ball at a joint.
    fn joint(&self, c: &mut Canvas, at: V3, r: f32, ink: &Ink) {
        c.sphere3(self.f.point(at), [r, r, r], ink);
    }

    // ---- legs ----

    /// How thick a leg is at the hip, the knee and the ankle.
    fn leg_radii(&self) -> (f32, f32, f32) {
        let (hip, knee, ankle) = if self.anime {
            (0.91, 0.82, 0.84)
        } else {
            (1.0, 1.0, 1.0)
        };
        (
            hip * (5.8 + 1.6 * self.build + 1.2 * (self.seat - 0.5)),
            knee * (4.6 + self.build),
            ankle * (3.6 + 0.4 * self.build),
        )
    }

    fn legs(&self, c: &mut Canvas) {
        let w = &self.who.wardrobe;
        let cloth = Self::ink_of(w.legs());
        let ink = cloth.unwrap_or(self.skin);
        let (thigh, knee, ankle) = self.leg_radii();
        for leg in &self.legs {
            self.joint(c, leg.hip, thigh, &ink);
            self.bone(c, leg.hip, leg.knee, (thigh, knee), &ink);
            self.joint(c, leg.knee, knee, &ink);
            self.bone(c, leg.knee, leg.ankle, (knee, ankle), &ink);
            self.joint(c, leg.ankle, ankle, &self.skin);
            let shin = |t: f32| mix(leg.knee, leg.ankle, t);
            let Some(boot) = w.boots() else {
                if let Some(cloth) = cloth {
                    // The trouser's hem, gathered at the ankle.
                    let hem = cloth.lit(-1.0).plain();
                    self.bone(c, shin(0.86), shin(0.95), (ankle + 0.93, ankle + 0.8), &hem);
                }
                self.bone(c, leg.ankle, leg.toe, (3.0, 2.6), &self.skin);
                continue;
            };
            let leather = Ink::of(boot.body());
            self.bone(c, shin(0.4), leg.ankle, (knee + 0.8, ankle + 1.2), &leather);
            self.joint(c, leg.ankle, ankle + 1.2, &leather);
            self.bone(c, leg.ankle, leg.toe, (3.8, 3.2), &leather.lit(-1.0));
            // The sole and heel under the foot, and a strap over the instep.
            let sole = leather.lit(-2.5).plain();
            let under = [0.0, -2.93, 0.0];
            self.bone(
                c,
                add(leg.ankle, under),
                add(leg.toe, under),
                (2.0, 1.73),
                &sole,
            );
            let strap = leather.lit(1.5).plain();
            self.bone(
                c,
                shin(0.9),
                shin(0.97),
                (ankle + 1.67, ankle + 1.73),
                &strap,
            );
            // The cuff: turned down, or trimmed.
            let cuff = boot
                .part_named("trim")
                .map_or(leather.lit(1.0).plain(), Ink::of);
            self.bone(c, shin(0.34), shin(0.46), (knee + 2.0, knee + 1.8), &cuff);
            let fold = leather.lit(-1.5).plain();
            self.bone(c, shin(0.46), shin(0.5), (knee + 1.27, knee + 1.2), &fold);
        }
        if cloth.is_none() {
            // Braies, so that nobody stands bare.
            let braies = Ink::flat((Ramp::Lime, 5));
            let (a, b) = (self.hips + 1.0, self.depth_half * 0.9 + 1.0);
            c.lathe3(
                &self.f,
                (self.hip_y + 3.0, self.hip_y - 10.0),
                false,
                |_| Section {
                    x: 0.0,
                    z: 0.0,
                    a,
                    b,
                    slope: 0.0,
                },
                |hit| {
                    let hem = hit.t > 0.86;
                    Some(braies.lit(if hem { -1.0 } else { 0.0 }).into())
                },
            );
        }
    }

    /// Where a leg is at height `h` over the soles, with whatever is
    /// worn on it: how far to the side its middle is, how far forward,
    /// and how far it reaches from there across and through. None where
    /// the leg is not (above the hip's top, under the ankle's bottom).
    fn leg_at(&self, leg: &Leg, h: f32) -> Option<(f32, f32, f32, f32)> {
        let (thigh, knee, ankle) = self.leg_radii();
        // A boot's cuff and shaft are over the shin.
        let boot = if self.who.wardrobe.boots().is_some() {
            2.0
        } else {
            0.93
        };
        let [hx, hy, hz] = leg.hip;
        if h >= hy {
            let r2 = thigh * thigh - (h - hy) * (h - hy);
            return (r2 > 0.0).then(|| (hx.abs(), hz, r2.sqrt(), r2.sqrt()));
        }
        let bones = [
            (leg.hip, leg.knee, thigh, knee, 0.0),
            (leg.knee, leg.ankle, knee, ankle, boot),
        ];
        for (a, b, ra, rb, more) in bones {
            if h < b[1] || a[1] - b[1] < 1e-3 {
                continue;
            }
            let t = (a[1] - h) / (a[1] - b[1]);
            let [x, _, z] = mix(a, b, t);
            let r = lerp(ra, rb, t) + more;
            // A slanted limb is longer through than it is thick.
            let slant = (b[2] - a[2]) / (a[1] - b[1]);
            return Some((x.abs(), z, r, r * (1.0 + slant * slant).sqrt()));
        }
        let [ax, ay, az] = leg.ankle;
        let r = ankle + 1.2;
        let r2 = r * r - (h - ay) * (h - ay);
        (r2 > 0.0).then(|| (ax.abs(), az, r2.sqrt(), r2.sqrt()))
    }

    // ---- torso ----

    /// The body's half-widths `t` down the torso (0 the shoulders, 1 the
    /// hips): across, and front to back.
    fn flank(&self, t: f32) -> (f32, f32) {
        let across = if t < 0.7 {
            lerp(self.front_half, self.waist, t / 0.7)
        } else {
            lerp(self.waist, self.hips, (t - 0.7) / 0.3)
        };
        // The shoulders are round, and the chest fuller than the belly.
        let round = lerp(0.78, 1.0, t / 0.12);
        (across * round, self.depth_half * lerp(0.8, 1.0, t / 0.15))
    }

    /// The torso's top and bottom.
    fn trunk(&self) -> (f32, f32) {
        (self.shoulder_y + 1.2, self.hip_y - 4.0)
    }

    /// How far forward of the hips the spine is at height `h` over the
    /// soles, as the body is carried: nothing at the hips and under
    /// them, the posture's lean at the shoulders and over them, and the
    /// chest lifted between. The trunk, what is worn on it and what
    /// hangs from the shoulders are all about this line, so nothing
    /// comes apart however the body is carried.
    fn spine(&self, h: f32) -> f32 {
        let t = ((h - self.hip_y) / (self.shoulder_y - self.hip_y).max(1.0)).clamp(0.0, 1.0);
        let lifted = (1.0 - ((t - 0.7) / 0.4).powi(2)).max(0.0).powi(2);
        self.stance.lean * t * t + self.stance.chest * lifted
    }

    /// How far behind the hips the back of the body is at height `h`,
    /// with all that is worn over it: the trunk, the armour, the cloak
    /// and its mantle. What is slung on the back (a quiver, a tail of
    /// hair) lies on this.
    fn back(&self, h: f32) -> f32 {
        let (top, bottom) = self.trunk();
        let (_, deep) = self.flank(((top - h) / (top - bottom)).clamp(0.0, 1.0));
        let armour = self.who.wardrobe.armour().map_or(0.0, |_| 2.0);
        let back = self.spine(h) - deep - armour;
        let over = self.cloaked(h);
        over.fold(back, |back, at| back.min(at.z - at.b))
    }

    /// The cloak and its mantle where they hang at height `h`: the
    /// section of each that does.
    fn cloaked(&self, h: f32) -> impl Iterator<Item = Section> + '_ {
        let cloak = self.who.wardrobe.cloak().into_iter();
        let walls = cloak.flat_map(|cloak| [self.cloak_shape(cloak), self.mantle_shape(cloak)]);
        let hangs = walls.filter(move |((top, bottom), _)| h <= *top && h >= *bottom);
        hangs.map(move |((top, bottom), section)| {
            let t = (top - h) / (top - bottom).max(1.0);
            section(Level { t, h })
        })
    }

    /// How far to the side the outer surface of the body reaches at height
    /// `h`, with all that is worn over it (armour, cloak and mantle).
    fn worn_side(&self, h: f32) -> f32 {
        let (top, bottom) = self.trunk();
        let (mut wide, _) = self.flank(((top - h) / (top - bottom)).clamp(0.0, 1.0));
        if self.who.wardrobe.armour().is_some() {
            wide += 2.0;
        }
        self.cloaked(h).fold(wide, |wide, at| wide.max(at.a))
    }

    /// The skirt of the tunic worn: long on a robe, short on a doublet.
    fn skirt(&self) -> Option<Skirt> {
        let (thigh, _, _) = self.leg_radii();
        let kind = self.who.wardrobe.tunic()?.kind();
        Some(match kind {
            // From under the belt, over the hips, to the ankles.
            GarmentKind::Robe => Skirt {
                top: self.hip_y + thigh.min(4.0),
                hem: 6.67,
                flare: 5.4,
                long: true,
            },
            GarmentKind::Doublet => Skirt {
                top: self.hip_y - 2.0,
                hem: self.hip_y - 8.0,
                flare: 1.0,
                long: false,
            },
            _ => Skirt {
                top: self.hip_y - 2.0,
                hem: self.hip_y - 15.0,
                flare: 1.8,
                long: false,
            },
        })
    }

    /// The skirt's shape at height `h`, `t` of the way down it: as wide
    /// and as deep as it hangs by itself, and wherever a leg is, round
    /// that leg with room to spare. A stride pushes the cloth out before
    /// the forward knee and shin and behind the trailing ones, and the
    /// skirt is where they have pushed it: no leg is outside it.
    fn skirt_section(&self, skirt: &Skirt, t: f32, h: f32) -> Section {
        let walking = matches!(self.pose, Pose::Walk(_));
        let swing = if walking && !skirt.long {
            skirt.flare
        } else {
            0.0
        };
        let mut a = self.hips + 1.8 + skirt.flare * t;
        let mut b = self.depth_half + 1.4 + (skirt.flare + swing) * t;
        // Each leg as points round it: its sides, its front and back, and
        // between them.
        const TURNS: [(f32, f32); 3] = [
            (0.389_418_34, 0.921_061),
            (0.717_356_1, 0.696_706_7),
            (0.932_039_1, 0.362_357_74),
        ];
        let mut pts = [(0.0f32, 0.0f32); 18];
        let mut n = 0usize;
        let mut push = |p: (f32, f32)| {
            if let Some(slot) = pts.get_mut(n) {
                *slot = p;
                n += 1;
            }
        };
        for leg in &self.legs {
            let Some((x, z, rx, rz)) = self.leg_at(leg, h) else {
                continue;
            };
            let (rx, rz) = (rx + CLEAR, rz + CLEAR);
            a = a.max(x + rx + 1.07);
            for (cx, cz) in [(1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                push((x + rx * cx, z + rz * cz));
            }
            for (s, c) in TURNS {
                push((x + rx * c, z + rz * s));
                push((x + rx * c, z - rz * s));
            }
        }
        // An ellipse about (0, zc) holds the point (px, pz) when
        // |pz - zc| <= b * k, k being how far through it is at px.
        // Two points are both held by some middle when b is as deep as
        // their distance apart over the sum of their k.
        let inv_a = 1.0 / a;
        let mut kz = [(0.0f32, 0.0f32); 18];
        for (&(px, pz), dst) in pts.iter().take(n).zip(&mut kz) {
            let x = px * inv_a;
            *dst = ((1.0 - x * x).max(0.04).sqrt(), pz);
        }
        let kz = kz.get(..n).unwrap_or_default();
        for (i, &(pk, pz)) in kz.iter().enumerate() {
            for &(qk, qz) in kz.iter().skip(i + 1) {
                b = b.max((pz - qz).abs() / (pk + qk));
            }
        }
        // Each point allows a span of middles: the middle is as near the
        // body's own as they all allow.
        let (mut low, mut high) = (f32::NEG_INFINITY, f32::INFINITY);
        for &(k, pz) in kz {
            (low, high) = (low.max(pz - b * k), high.min(pz + b * k));
        }
        let z = if low <= high {
            0.0f32.clamp(low, high)
        } else {
            (low + high) / 2.0
        };
        Section {
            x: 0.0,
            z,
            a,
            b,
            slope: 0.0,
        }
    }

    fn torso(&self, c: &mut Canvas) {
        let tunic = self.who.wardrobe.tunic();
        let cloth = Self::ink_of(tunic).unwrap_or(self.skin);
        let base = self.shoulder_y - 1.0;
        let [nx, ny, nz] = self.f.point([0.0, base, 0.4 + self.spine(base)]);
        // The neck: as thick as the body and the head on it make it,
        // and under the jaw wherever the jaw is.
        let [_, ry, _] = self.radii;
        let chin = self.head.point([0.0, -ry * 0.6, self.level(-ry * 0.6).z]);
        let neck = self.who.neck();
        let thick = (3.07 + 2.8 * neck) * if self.anime { 0.83 + 0.17 * neck } else { 1.0 };
        // It is in the jaw's shadow where it joins the head, and in the
        // collar's where it goes into what is worn.
        let skin = self.skin;
        let (under, collar) = (self.head.origin.1 + ry, ny - 2.0);
        let collared = tunic.is_some();
        c.capsule3_by([nx, ny, nz], chin, (thick, thick - 0.2), &|_, y| {
            let row = y as f32 + 0.5;
            skin.lit(match row - under {
                below if below < 2.5 => -1.5,
                below if below < 4.5 => -0.7,
                _ if collared && row > collar => -0.8,
                _ => 0.0,
            })
        });
        let kind = tunic.map(|t| t.kind());
        let trim = tunic.and_then(|t| t.part_named("trim")).map(Ink::of);
        let buttons = tunic
            .and_then(|t| t.part_named("buttons"))
            .map(|m| Ink::of(m).plain().shiny(0.9));
        let [middle, _, _] = self.f.point([0.0, 0.0, self.depth_half]);
        let middle = middle.floor() as i32;
        let (top, bottom) = self.trunk();
        let rows = (top - bottom).max(1.0);
        let leather = Ink::flat((Ramp::Wood, 1));
        let gold = Ink::flat((Ramp::Gold, 5)).shiny(1.0);
        let rope = Ink::flat((Ramp::Lime, 4));
        let paint = |hit: &Hit| -> Option<Skin> {
            let front = hit.uz > 0.0;
            let side = hit.ux.abs();
            let Some(kind) = kind else {
                // A bare chest: the collarbones, the breast's shadow and
                // the line down the belly.
                let ink = match hit.t {
                    t if front && (0.07..0.11).contains(&t) && (0.12..0.62).contains(&side) => {
                        skin.lit(0.7)
                    }
                    t if front && (0.27..0.32).contains(&t) && (0.1..0.66).contains(&side) => {
                        skin.lit(-1.0)
                    }
                    t if front && (0.42..0.74).contains(&t) && side < 0.05 => skin.lit(-0.8),
                    _ => skin,
                };
                return Some(ink.into());
            };
            // An open collar shows the throat; its edge is stitched, and
            // a band runs round the neck.
            let open = 0.26 * (1.0 - hit.t / 0.17);
            if front && hit.t < 0.17 && side < open {
                return Some(skin.into());
            }
            if front && hit.t < 0.2 && side < open + 0.07 {
                return Some(cloth.lit(-1.5).plain().into());
            }
            if hit.t < 0.07 {
                return Some(trim.unwrap_or(cloth.lit(1.0)).into());
            }
            // The crease under the collar's band.
            if hit.t < 0.1 {
                return Some(cloth.lit(-1.0).plain().into());
            }
            // Where a sleeve is sewn on.
            if (0.8..0.87).contains(&side) && hit.t < 0.3 {
                return Some(cloth.lit(-1.0).into());
            }
            let belted = (0.8..0.9).contains(&hit.t);
            let down = hit.t * rows;
            let ink = match kind {
                GarmentKind::Doublet => {
                    let lapel = (side - 0.3 * (1.0 - hit.t / 0.32)).abs() < 0.06;
                    let button = hit.x == middle && hit.uz > 0.3 && hit.y.rem_euclid(4) == 0;
                    // Quilted in diamonds.
                    let quilt =
                        (hit.x + hit.y).rem_euclid(7) == 0 || (hit.x - hit.y).rem_euclid(7) == 0;
                    match buttons {
                        Some(buttons) if button && hit.t > 0.17 => buttons,
                        _ if front && hit.t < 0.32 && lapel => cloth.lit(-1.5),
                        _ if quilt && hit.t > 0.1 => cloth.lit(-1.0),
                        _ => cloth,
                    }
                }
                // A cord, twisted.
                GarmentKind::Robe if belted => rope.lit(if (hit.x + hit.y).rem_euclid(2) == 0 {
                    1.0
                } else {
                    -1.0
                }),
                // The robe's front seam.
                GarmentKind::Robe if front && side < 0.035 && hit.t > 0.2 => cloth.lit(-1.0),
                GarmentKind::Robe => cloth,
                // A belt: its buckle and the hole the prong is in.
                _ if belted && front && side < 0.2 => {
                    let prong = side < 0.07 && (down - 0.85 * rows).abs() < 0.8;
                    if prong { leather.lit(-1.0) } else { gold }
                }
                _ if belted => leather.lit(if hit.t < 0.83 { 1.0 } else { 0.0 }),
                // Laces under the collar.
                _ if front && (0.2..0.34).contains(&hit.t) && hit.x == middle => {
                    if hit.y.rem_euclid(2) == 0 {
                        leather
                    } else {
                        cloth.lit(-1.0)
                    }
                }
                _ => cloth,
            };
            // The cloth hangs in folds from the chest down.
            let deep = ((hit.t - 0.3) / 0.5).clamp(0.0, 1.0) * 0.6;
            let folds = !belted && ink.ramp == cloth.ramp && kind != GarmentKind::Doublet;
            Some(if folds {
                Skin::fold(ink, hit.ux.atan2(hit.uz) * 7.0, deep)
            } else {
                ink.into()
            })
        };
        c.lathe3(
            &self.f,
            (top, bottom),
            false,
            |level| {
                let (a, b) = self.flank(level.t);
                Section {
                    x: 0.0,
                    z: self.spine(level.h),
                    a,
                    b,
                    slope: if level.t < 0.1 { 0.5 } else { 0.0 },
                }
            },
            paint,
        );
        let Some(skirt) = self.skirt() else {
            return;
        };
        if kind == Some(GarmentKind::Tunic) {
            // A pouch on the belt, at the right hip.
            let at = [
                self.hips * 0.72,
                self.hip_y - 2.13,
                self.depth_half * 0.74 + 1.6,
            ];
            c.sphere3(self.f.point(at), [3.33, 3.87, 2.93], &leather.lit(1.0));
            let flap = add(at, [0.0, 1.33, 0.67]);
            c.sphere3(self.f.point(flap), [3.47, 2.13, 2.67], &leather);
            let stud = add(at, [0.0, -0.27, 2.93]);
            c.sphere3(self.f.point(stud), [1.07, 1.07, 0.8], &gold);
        }
        let rows = (skirt.top - skirt.hem).max(1.0);
        let shaggy = tunic
            .and_then(|t| t.part_named("trim"))
            .is_some_and(|m| m.pattern == Pattern::FurTuft);
        let folds = if skirt.long { 9.0 } else { 7.0 };
        c.lathe3(
            &self.f,
            (skirt.top, skirt.hem),
            false,
            |level| self.skirt_section(&skirt, level.t, level.h),
            |hit| {
                let round = hit.ux.atan2(hit.uz);
                let down = hit.t * rows;
                // A trim is a band at the hem (a pelt's is ragged) with
                // a line of the cloth's own over it.
                let band = if skirt.long { 4.27 } else { 2.93 };
                let ragged = if shaggy {
                    chance(7, from_middle(hit.x)) * 2.13
                } else {
                    0.0
                };
                let cord =
                    skirt.long && hit.uz > 0.0 && (hit.ux - 0.24).abs() < 0.05 && hit.t < 0.34;
                let ink = match &trim {
                    Some(trim) if down > rows - band - ragged => *trim,
                    Some(trim)
                        if skirt.long
                            && (rows - band - 3.47..rows - band - 1.87).contains(&down) =>
                    {
                        trim.lit(-1.0).plain()
                    }
                    None if down > rows - 1.73 => cloth.lit(-1.0),
                    _ if cord => rope.lit(if hit.t > 0.28 { 1.5 } else { 0.0 }),
                    _ => cloth,
                };
                if ink.ramp != cloth.ramp || cord {
                    return Some(ink.into());
                }
                let deep = (skirt.flare * 0.33).min(1.73) * (0.25 + 0.75 * hit.t);
                Some(Skin::fold(ink, round * folds, deep))
            },
        );
    }

    fn armour(&self, c: &mut Canvas) {
        let Some(armour) = self.who.wardrobe.armour() else {
            return;
        };
        let ink = Ink::of(armour.body());
        let plate = armour.kind() == GarmentKind::Cuirass;
        let (grow, span) = if plate {
            (2.0, (self.shoulder_y + 1.8, self.hip_y + 4.0))
        } else {
            // A brigandine or vest: no sleeves, a short skirt.
            (1.6, (self.shoulder_y + 0.8, self.hip_y - 7.6))
        };
        let (top, bottom) = self.trunk();
        let rows = (span.0 - span.1).max(1.0);
        let rivet = armour
            .part_named("plates")
            .map(|m| Ink::of(m).plain().shiny(0.9));
        let bright = ink.lit(2.0).plain().shiny(1.0);
        c.lathe3(
            &self.f,
            span,
            false,
            |level| {
                // As far down the torso as this row is.
                let t = (top - level.h) / (top - bottom);
                let (a, b) = self.flank(t.clamp(0.0, 1.0));
                // A breastplate is keeled: fullest at the chest.
                let chest = if plate {
                    1.2 * (1.0 - ((level.t - 0.35) / 0.35).powi(2)).max(0.0)
                } else {
                    0.0
                };
                Section {
                    x: 0.0,
                    z: chest * 0.5 + self.spine(level.h),
                    a: a + grow,
                    b: b + grow + chest * 0.5,
                    slope: if level.t < 0.08 { 0.5 } else { 0.0 },
                }
            },
            |hit| {
                let down = hit.t * rows;
                let side = hit.ux.abs();
                // Rivets in a row, a texel each, four apart.
                let spaced = from_middle(hit.x) % 4 == 1;
                let ink = if plate {
                    match down {
                        // The gorget's rolled edge.
                        d if d < 2.13 => ink.lit(1.0),
                        d if d < 3.47 => ink.lit(-1.5),
                        d if (4.0..5.33).contains(&d) && spaced => bright,
                        // The lames of the fauld, each with its shadow.
                        d if d > rows - 8.67 => match (rows - d) % 4.0 {
                            under if under < 1.33 => ink.lit(-1.5),
                            under if under > 2.67 && spaced => bright,
                            _ => ink.lit(-0.5),
                        },
                        // The breastplate's keel, and its bevelled sides.
                        _ if hit.uz > 0.0 && side < 0.07 => ink.lit(1.0),
                        _ if (0.86..0.93).contains(&side) => ink.lit(-1.0),
                        _ => ink,
                    }
                } else {
                    let studded = hit.y.rem_euclid(3) == 0
                        && (from_middle(hit.x) + hit.y.div_euclid(3).rem_euclid(2) * 2) % 4 == 0;
                    match rivet {
                        // The vest's bound edges.
                        _ if down < 1.87 || down > rows - 1.87 => ink.lit(-1.0).plain(),
                        Some(rivet) if studded && hit.t > 0.08 => rivet,
                        // It is laced down the front.
                        _ if hit.uz > 0.0 && side < 0.05 => ink.lit(-1.5).plain(),
                        _ => ink,
                    }
                };
                Some(ink.into())
            },
        );
        // A pauldron, or a pad, on each shoulder.
        for side in [-1.0, 1.0] {
            let high = self.shoulder_y - 2.8;
            let forward = self.spine(high) + self.stance.roll;
            let at = [side * (self.front_half + 0.6), high, forward];
            if !plate {
                c.sphere3(self.f.point(at), [5.8, 4.4, 5.8], &ink.lit(-1.0));
                continue;
            }
            // Two lames under a dome, the rim of each in shadow, and a
            // rivet at the dome's front, back and side.
            for (drop, r, shade) in [
                (6.13, [6.13, 2.67, 6.13], -1.5),
                (4.27, [6.67, 3.47, 6.67], 0.0),
                (2.0, [7.2, 3.2, 7.2], -1.5),
                (0.0, [6.8, 5.8, 6.8], 1.0),
            ] {
                let lame = add(at, [side * drop * 0.22, -drop, 0.0]);
                c.sphere3(self.f.point(lame), r, &ink.lit(shade));
            }
            for [x, z] in [[0.0, 5.87], [0.0, -5.87], [side * 5.87, 0.0]] {
                let rivet = add(at, [x, -1.2, z]);
                c.sphere3(self.f.point(rivet), [1.13, 1.13, 1.13], &bright);
            }
        }
    }

    // ---- cloak ----

    /// The hanging body of the cloak: a shell round the back, open at the
    /// front, so that from behind it hides the body and what the hands
    /// hold before it, and from the front its lining shows behind them.
    fn cloak(&self, c: &mut Canvas, cloak: &CraftedGarment) {
        let m = cloak.body();
        let ink = Ink::of(m);
        let trim = cloak.part_named("trim").map(Ink::of);
        let shaggy = m.pattern == Pattern::FurTuft;
        let ((top, low), section) = self.cloak_shape(cloak);
        let hem = low + 7.0;
        let rows = (top - hem).max(1.0);
        let paint = |hit: &Hit| -> Option<Skin> {
            // It lies over the shoulders, then only behind the arms.
            let open = lerp(0.55, -0.08, hit.t / 0.22);
            if hit.uz > open {
                return None;
            }
            // Round the cloak from the middle of the back.
            let round = hit.ux.atan2(-hit.uz);
            let fold = (round * 8.0).cos();
            // The hem: rippled where the cloth is soft, ragged on a pelt,
            // and level at the cloak's two edges as they are seen, so
            // that no tuft hangs off by itself.
            let ripple = if shaggy {
                chance(3, from_middle(hit.x)) * 6.67
            } else {
                fold * m.drape * 3.2
            };
            let ripple = ripple * (1.0 - hit.across * hit.across);
            let down = hit.t * rows;
            if down > rows - 7.0 + ripple {
                return None;
            }
            let from_hem = rows - 7.0 + ripple - down;
            let texel = match &trim {
                Some(trim) if from_hem < 5.0 => *trim,
                // Over the trim, a band worked in it: blocks of the trim
                // and of the cloth by turns.
                Some(trim) if (6.67..8.67).contains(&from_hem) && from_middle(hit.x) % 4 < 2 => {
                    trim.lit(1.0).plain()
                }
                None if from_hem < 5.0 && m.thickness > 0.4 => ink.lit(-1.0),
                None if from_hem < 1.6 => ink.lit(-1.0),
                _ => ink,
            };
            // Inside, its lining is in its own shade.
            let texel = if hit.inner { texel.lit(-1.0) } else { texel };
            if texel.ramp != ink.ramp {
                return Some(texel.into());
            }
            let deep = m.drape * 2.0 * (hit.t * 3.0).min(1.0);
            Some(Skin::fold(texel, round * 8.0, deep))
        };
        c.lathe3(&self.f, (top, low), true, section, paint);
    }

    /// The cloak's shell: its top and bottom (heights over the soles;
    /// the hem is cut some rows over the bottom) and its level at each
    /// height, hung from the shoulders wherever the posture has them.
    fn cloak_shape(&self, cloak: &CraftedGarment) -> Shape<'_> {
        let m = cloak.body();
        let (drape, thickness) = (m.drape, m.thickness);
        let shaggy = m.pattern == Pattern::FurTuft;
        let sway = match self.pose {
            Pose::Walk(n) if n % 2 == 0 => drape * 2.4,
            _ => 0.0,
        };
        // A stiff cloak stands off in a cone; a soft one falls close and
        // spreads only toward the hem. A thick one is wider all the way.
        let flare = 4.4 + (1.0 - drape) * 9.0 + thickness * 2.0;
        let bulk = thickness * 3.6;
        let (top, hem) = (self.shoulder_y + 2.4, 14.0);
        let section = move |level: Level| {
            let spread = flare * level.t.powf(1.0 + 1.5 * drape);
            let ragged = if shaggy {
                chance(1, level.h.floor() as i32) * 3.0
            } else {
                0.0
            };
            let shoulders = lerp(0.72, 1.0, level.t / 0.08);
            Section {
                x: 0.0,
                z: self.spine(level.h) - (2.0 + spread * 0.45 + sway * level.t),
                a: (self.front_half + 6.6 + bulk + spread * 0.8 + ragged) * shoulders,
                b: self.depth_half + 4.8 + bulk + spread * 0.7 + ragged,
                slope: if level.t < 0.06 { 0.5 } else { 0.0 },
            }
        };
        ((top, hem - 7.0), Box::new(section))
    }

    /// The mantle's shell, as [`Figure::cloak_shape`] is the cloak's.
    fn mantle_shape(&self, cloak: &CraftedGarment) -> Shape<'_> {
        let m = cloak.body();
        let thickness = m.thickness;
        let shag = if m.pattern == Pattern::FurTuft {
            2.0
        } else {
            0.0
        };
        let (top, bottom) = (
            self.shoulder_y + 3.2,
            self.shoulder_y - 5.2 - thickness * 7.2,
        );
        let section = move |level: Level| {
            let ragged = shag * chance(4, level.h.floor() as i32) * 1.4;
            // It hugs the neck and widens to the shoulders.
            let wide = lerp(0.6, 1.0, level.t / 0.5);
            Section {
                x: 0.0,
                z: self.spine(level.h) - 1.0,
                a: (self.front_half + 7.0 + thickness * 2.8 + shag + ragged) * wide,
                b: (self.depth_half + 5.4 + thickness * 2.8 + shag + ragged) * wide,
                slope: 0.45,
            }
        };
        ((top, bottom), Box::new(section))
    }

    /// The cloak over the shoulders: its collar (a ruff, on a pelt), open
    /// at the throat where the clasp holds it.
    fn mantle(&self, c: &mut Canvas, cloak: &CraftedGarment) {
        let m = cloak.body();
        let shaggy = m.pattern == Pattern::FurTuft;
        let ink = Ink::of(m).lit(if shaggy { 1.0 } else { 0.0 });
        let ((top, bottom), section) = self.mantle_shape(cloak);
        let rows = (top - bottom).max(1.0);
        c.lathe3(&self.f, (top, bottom), true, &section, |hit| {
            let throat = hit.uz > 0.0 && hit.ux.abs() < 0.1 + hit.t * 0.24;
            if throat {
                return None;
            }
            // A pelt's ruff ends in tufts; cloth in a turned edge.
            let down = hit.t * rows;
            let tufts = shaggy && down > rows - 1.33 - chance(8, from_middle(hit.x)) * 3.2;
            let ink = match down {
                _ if tufts && hit.across.abs() < 0.9 => return None,
                d if d < 2.0 && !shaggy => ink.lit(1.0),
                d if d > rows - 1.73 && !shaggy => ink.lit(-1.0),
                _ => ink,
            };
            Some(ink.into())
        });
        if let Some(clasp) = cloak.part_named("clasp") {
            let ink = Ink::of(clasp).plain().lit(1.0).shiny(clasp.luster.max(0.8));
            // At the throat, proud of the mantle it holds shut: a brooch
            // and the pin through it.
            let h = self.shoulder_y - 0.8;
            let t = (top - h) / (top - bottom);
            let at = section(Level { t, h });
            let brooch = self.f.point([0.0, h, at.z + at.b + PROUD]);
            c.sphere3(brooch, [2.13, 2.13, 1.2], &ink);
            c.sphere3(
                add(brooch, [0.0, 0.0, 0.8]),
                [0.93, 0.93, 0.67],
                &ink.lit(-2.0),
            );
        }
    }

    // ---- head ----

    /// One level of the head, `dy` of the way from its middle to its
    /// crown (1) or to under its chin (-1), `grow` texels off the bone.
    /// The skull gives the crown and the temples; the jaw how wide the
    /// lower face stays, how deep it is and how far forward the chin is
    /// (`z` is before the head's middle for a chin that juts, behind it
    /// for one that falls away); the cheeks fill, flare or hollow it; and
    /// a heavy brow stands out over the eyes.
    fn head_section(&self, dy: f32, grow: f32) -> Section {
        let [rx, ry, rz] = self.radii;
        let face = self.who.face;
        let dy = dy.clamp(-1.0, 1.0);
        let h = dy * ry;
        let line = self.eye_line;
        // How far up from the eye line to the crown, and down to the chin.
        let up = ((h - line) / (ry - line)).clamp(0.0, 1.0);
        let down = ((line - h) / (ry + line)).clamp(0.0, 1.0);
        let rows = (h - line) / FACE;
        let bump = |at: f32, wide: f32| {
            let t = (rows - at) / wide;
            (1.0 - t * t).max(0.0).powi(2)
        };
        // The roundness of the crown across and through.
        let crown = match face.skull {
            Skull::Oval => (2.4, 2.2),
            Skull::Narrow | Skull::Round => (2.0, 2.0),
            Skull::Broad => (2.7, 2.2),
            Skull::Domed => (2.8, 2.6),
        };
        // The roundness of the jaw across and through, how much of its
        // width is lost by the chin, and how far forward the chin is.
        let (jaw, taper, chin) = match face.jaw {
            Jaw::Rounded => ((2.6, 2.6), 0.0, 0.0),
            Jaw::Square => ((6.0, 3.0), 0.03, 0.67),
            Jaw::Pointed => ((2.2, 2.6), 0.5, 1.07),
            Jaw::Heavy => ((4.2, 3.4), -0.1, 3.2),
            Jaw::Receding => ((2.0, 2.0), 0.22, -3.87),
        };
        let (pa, pb, t) = if h >= line {
            (crown.0, crown.1, up)
        } else {
            (jaw.0, jaw.1, down)
        };
        let round = |power: f32| (1.0 - t.powf(power)).max(0.0).sqrt();
        let mut wide = 1.0 - taper * down.powf(1.2);
        let mut front = chin * ((down - 0.3) / 0.6).clamp(0.0, 1.0);
        match face.skull {
            Skull::Narrow => wide -= 0.05 * bump(0.45, 0.35),
            Skull::Round => wide += 0.05 * bump(-0.35, 0.4),
            Skull::Domed => front += 1.2 * bump(0.62, 0.4),
            Skull::Oval | Skull::Broad => {}
        }
        match face.cheeks {
            Cheeks::Average => {}
            Cheeks::Full => {
                wide += 0.13 * bump(-0.42, 0.38);
                front += 0.67 * bump(-0.45, 0.3);
            }
            Cheeks::High => wide += 0.07 * bump(-0.16, 0.16) - 0.08 * bump(-0.55, 0.28),
            Cheeks::Hollow => wide -= 0.16 * bump(-0.42, 0.27),
        }
        if self.anime {
            // The skull already tapers. Keep a square jaw square, and
            // fill out the lower cheeks as a young face matures.
            let mature = matches!(face.age, Age::Seasoned | Age::Old);
            let lower = ((down - 0.26) / 0.74).clamp(0.0, 1.0);
            let jaw_line = match face.jaw {
                Jaw::Square | Jaw::Heavy => 0.0,
                Jaw::Pointed => -0.1,
                _ => 0.16,
            };
            wide *= 1.0 + lower * (if mature { 0.16 } else { 0.0 } - jaw_line);
            if mature {
                wide -= 0.06 * bump(-0.34, 0.22);
            } else {
                front *= 0.65;
            }
        }
        // The ridge of bone over the eyes.
        let ridge = match face.brow {
            Brow::Heavy => 2.13,
            Brow::Narrow => 0.93,
            Brow::Weathered => 0.53,
            Brow::Level | Brow::Arched => 0.0,
        };
        let ridge = if self.anime {
            match face.age {
                Age::Old | Age::Seasoned => 0.7 + 0.65 * ridge,
                _ => 0.55 * ridge,
            }
        } else {
            ridge
        };
        front += ridge * bump(0.27, 0.15);
        // What stands forward moves the front of the level and leaves
        // its back where it was.
        Section {
            x: 0.0,
            z: front / 2.0,
            a: (rx + grow) * round(pa) * wide,
            b: ((rz + grow) * round(pb) + front / 2.0).max(0.3),
            slope: if self.anime && dy < 0.0 {
                dy * 0.65
            } else {
                dy
            },
        }
    }

    /// The bare head's level at `h` texels over its middle.
    fn level(&self, h: f32) -> Section {
        let [_, ry, _] = self.radii;
        self.head_section(h / ry, 0.0)
    }

    /// How far before the head's middle the face is at height `h`.
    fn front(&self, h: f32) -> f32 {
        let level = self.level(h);
        level.z + level.b
    }

    /// The most the bare head reaches across, to the front and to the
    /// back, from its middle, at any level.
    fn reach(&self) -> (f32, f32, f32) {
        let [_, ry, _] = self.radii;
        let levels = (0..=40).map(|k| self.level(ry * (k as f32 / 20.0 - 1.0)));
        levels.fold((0.0, 0.0, 0.0), |(a, f, b): (f32, f32, f32), l| {
            (a.max(l.a), f.max(l.z + l.b), b.max(l.b - l.z))
        })
    }

    /// The first and last column of the bare head on a row of the picture.
    fn span(&self, row: i32) -> (i32, i32) {
        let (ox, oy) = self.head.origin;
        let level = self.level(oy - (row as f32 + 0.5));
        let (s, c) = (self.head.sin, self.head.cos);
        let middle = ox + level.z * s - level.x * c;
        let half = ((level.a * c).powi(2) + (level.b * s).powi(2)).sqrt() * 0.995;
        (
            (middle - half - 0.5).ceil() as i32,
            (middle + half - 0.5).floor() as i32,
        )
    }

    /// How many face rows over the eye line a place on a shell is, in
    /// ninths of a head: what is on a face is the same rows from the eyes
    /// on every skull.
    fn rows(&self, dy: f32) -> f32 {
        let [_, ry, _] = self.radii;
        (dy * ry - self.eye_line) / FACE
    }

    /// The row of the picture the eyes are on.
    fn eye_row(&self) -> i32 {
        (self.head.origin.1 - self.eye_line).round() as i32 - 1
    }

    /// The head is all inside what is worn on it: nothing of the face
    /// stands out of a great helm, and no ear out of a hood.
    fn enclosed(&self) -> Option<GarmentKind> {
        let worn = self.headwear();
        worn.filter(|kind| matches!(kind, GarmentKind::GreatHelm | GarmentKind::Hood))
    }

    /// What is on the head. A hood pushed back is on the shoulders, and
    /// the head is as bare as with nothing worn.
    fn headwear(&self) -> Option<GarmentKind> {
        let w = &self.who.wardrobe;
        let worn = w.head().map(|g| g.kind());
        worn.filter(|kind| !(*kind == GarmentKind::Hood && w.hood_down()))
    }

    /// The head is in a great helm: nothing of it is seen, not its hair
    /// and not its beard.
    fn helmed(&self) -> bool {
        self.headwear() == Some(GarmentKind::GreatHelm)
    }

    /// How far before the head's middle the skin is at height `h`, `x`
    /// to the side of the middle line.
    fn surface(&self, x: f32, h: f32) -> f32 {
        let level = self.level(h);
        let across = (x / level.a.max(0.3)).clamp(-1.0, 1.0);
        level.z + level.b * (1.0 - across * across).sqrt()
    }

    /// A shell about the head, `grow` texels off the skull: `paint` is
    /// asked for each texel by where on the head it is: how far round (x
    /// 1 at the right ear, z 1 at the nose, as on a circle) and how high
    /// (y 1 at the crown, -1 under the chin).
    fn shell(&self, c: &mut Canvas, grow: f32, paint: &dyn Fn(V3, &Hit) -> Option<Ink>) {
        let [_, ry, _] = self.radii;
        let ry = ry + grow;
        c.lathe3(
            &self.head,
            (ry, -ry),
            true,
            |level| self.head_section(level.h / ry, grow),
            |hit| {
                let dy = (hit.h / ry).clamp(-1.0, 1.0);
                // Where a shell is open, its far side is seen from inside.
                let dim = if hit.inner { -1.0 } else { 0.0 };
                paint([hit.ux, dy, hit.uz], hit).map(|ink| ink.lit(dim).into())
            },
        );
    }

    /// The frame the face is drawn in: from a corner, turned a little
    /// less than the head is, so that both eyes have room. The corners
    /// behind are turned as much the other way, so that what stands out
    /// of the face has one outline from before and from behind.
    fn face_frame(&self) -> Frame {
        let (s, c) = (self.head.sin, self.head.cos);
        if c.abs() > 0.1 && s.abs() > 0.1 {
            Frame {
                sin: 0.454 * s.signum(),
                cos: 0.891 * c.signum(),
                ..self.head
            }
        } else {
            self.head
        }
    }

    /// Where round the head a texel of a shell `grow` off the skull is
    /// (how far to the right, how far forward, as on a circle), as the
    /// face is drawn: its marks are set in a frame turned a little less
    /// than the head is from a corner ([`Figure::face_frame`]), and what
    /// is painted on the face (a scar through an eye, a patch over one)
    /// lies as they do. None where the face, so turned, does not reach.
    fn faced(&self, hit: &Hit, grow: f32) -> Option<(f32, f32)> {
        let [_, ry, _] = self.radii;
        let frame = self.face_frame();
        let (s, c) = (frame.sin, frame.cos);
        let level = self.head_section(hit.h / (ry + grow), grow);
        let (a, b) = (level.a.max(0.3), level.b.max(0.3));
        // The texel's ray and the level's ellipse, as a shell is drawn.
        let u = hit.x as f32 + 0.5 - (frame.origin.0 + level.z * s - level.x * c);
        let (ia, ib) = (1.0 / (a * a), 1.0 / (b * b));
        let qa = s * s * ia + c * c * ib;
        let qb = 2.0 * u * s * c * (ib - ia);
        let qc = u * u * (c * c * ia + s * s * ib) - 1.0;
        let root = qb * qb - 4.0 * qa * qc;
        if root < 0.0 {
            return None;
        }
        let v = (-qb + root.sqrt()) / (2.0 * qa);
        Some(((v * s - u * c) / a, (u * s + v * c) / b))
    }

    /// The nose: balls from the bridge down to the tip, each a place in
    /// the head's space and a radius, a limb between each two. Its top is
    /// under the eyes' row, so no nose is ever before an eye; its tip is
    /// over the lips' row.
    fn nose(&self) -> ([(V3, f32); 3], usize) {
        let e = self.eye_line;
        let b = self.front(e - 0.67);
        let z = ([0.0; 3], 0.0);
        let (mut chain, len) = match self.who.face.nose {
            Nose::Straight => ([([0.0, e - 0.67, b + 0.27], 1.07), ([0.0, e - 3.07, b + 2.13], 1.47), z], 2),
            // Out at the bridge, and hooked down to the tip.
            Nose::Aquiline => ([([0.0, e - 0.6, b + 0.47], 1.13), ([0.0, e - 2.13, b + 2.87], 1.4), ([0.0, e - 4.27, b + 1.93], 1.27)], 3),
            // Low and flat, with a wide soft tip.
            Nose::Broad => ([([0.0, e - 0.8, b - 0.53], 1.33), ([0.0, e - 2.8, b + 0.87], 1.8), z], 2),
            // Scooped under the eyes to a small tip.
            Nose::Button => ([([0.0, e - 1.27, b - 0.93], 0.93), ([0.0, e - 1.93, b + 1.2], 1.33), z], 2),
            Nose::Long => ([([0.0, e - 0.6, b + 0.33], 1.0), ([0.0, e - 4.53, b + 3.2], 1.33), z], 2),
            // Knocked to one side, with the lump where it set.
            Nose::Broken => ([([0.0, e - 0.67, b + 0.27], 1.07), ([-1.2, e - 2.0, b + 2.4], 1.47), ([0.27, e - 3.13, b + 1.6], 1.47)], 3),
        };
        if self.anime {
            let (reach, thickness) = if self.youthful() {
                (0.65, 0.7)
            } else {
                (0.87, 0.86)
            };
            for ([_, _, z], radius) in chain.iter_mut().take(len) {
                *z = b + (*z - b) * reach;
                *radius *= thickness;
            }
        }
        (chain, len)
    }

    /// How many rows under the eyes' the nose's tip is.
    fn nose_rows(&self) -> i32 {
        match self.who.face.nose {
            Nose::Button => 3,
            Nose::Straight | Nose::Broad | Nose::Broken => 4,
            Nose::Aquiline | Nose::Long => 5,
        }
    }

    /// How far to either side of the face's middle an eye is, in texels:
    /// wider on a broad skull, and as the eyes are set. A half texel off
    /// the middle line, so the two eyes are the same from the front.
    fn eyes_apart(&self) -> f32 {
        let face = self.who.face;
        let of_skull = match face.skull {
            Skull::Broad => 4.5,
            _ => 3.5,
        };
        of_skull
            + match face.eye_spacing {
                EyeSpacing::Close => -1.0,
                EyeSpacing::Average => 0.0,
                EyeSpacing::Wide => 1.0,
            }
    }

    /// Where round the face an eye is: how far to the side, as a part of
    /// the head's half-width there.
    fn eye_side(&self) -> f32 {
        self.eyes_apart() / self.level(self.eye_line + 0.5).a.max(1.0)
    }

    /// `ink` where it would not be lost against the skin: the shade of
    /// its own ramp nearest it that stands off the skin (a darker one
    /// before a lighter one as near). A fair brow on a fair face is
    /// still a brow, and no two colours of hair are one colour of brow.
    fn against_skin(&self, ink: Ink) -> Ink {
        let luma = |ink: &Ink| {
            let [r, g, b] = palette::rgb(Ramp::from_index(ink.ramp), ink.shade.round() as u8);
            0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)
        };
        let skin = luma(&self.skin);
        let last = (palette::SHADES - 1) as f32;
        let own = ink.shade.round();
        for off in 0..palette::SHADES {
            for shade in [own - off as f32, own + off as f32] {
                let tried = Ink { shade, ..ink };
                if (0.0..=last).contains(&shade) && (luma(&tried) - skin).abs() >= BROW_CONTRAST {
                    return tried;
                }
            }
        }
        ink
    }

    /// The hair's own ink at a texel: where it is streaked, a pale
    /// strand or a dark one, in short runs down the head.
    fn tress(&self, x: i32, y: i32) -> Ink {
        let pale = self.who.hair_color.streak().map(Ink::flat);
        let run = seed::unit(seed::cell(0xc10a4, 14, x, y.div_euclid(4)));
        match pale {
            Some(pale) if run < 0.42 => pale,
            _ => self.hair,
        }
    }

    /// The lips' own colour: warmer than the skin they are in, and rosier
    /// where they are `full`.
    fn lip(&self, full: bool) -> Ink {
        Ink::flat(match (self.who.skin, full) {
            (SkinTone::Pale, false) => (Ramp::Wood, 7),
            (SkinTone::Fair, false) => (Ramp::Wood, 7),
            (SkinTone::Pale | SkinTone::Fair, true) => (Ramp::Rose, 7),
            (SkinTone::Tan, false) => (Ramp::Wood, 5),
            (SkinTone::Tan, true) => (Ramp::Ruby, 6),
            (SkinTone::Brown, false) => (Ramp::Ruby, 3),
            (SkinTone::Brown, true) => (Ramp::Ruby, 5),
            (SkinTone::Dark, false) => (Ramp::Ruby, 2),
            (SkinTone::Dark, true) => (Ramp::Ruby, 4),
        })
    }

    /// The face's marks, each a texel and what is put there: two eyes
    /// (a pupil, an iris of the eyes' colour and a white, in the eyes'
    /// shape; the pupil the darkest of the iris's own ramp) under brows of the hair's colour, the bridge and the shadow
    /// of the nose, the lips, and the lines of a weathered brow. They are
    /// set by texel from the head's middle, which is on the grid, so no
    /// body's height or girth can lose one.
    fn features(&self) -> Marks {
        let [_, _, rz] = self.radii;
        let (s, c) = (self.head.sin, self.head.cos);
        let mut m = Marks::default();
        if c < -0.1 {
            return m;
        }
        let face = self.who.face;
        let frame = self.face_frame();
        let line = self.eye_line;
        let profile = s.abs() > 0.9;
        // The way the face looks across the picture, in profile.
        let ahead = s.signum() as i32;
        let column = |x: f32, h: f32, z: f32| frame.point([x, h, z])[0];
        let eye = self.eye_row();
        let skin = self.skin;
        // The texel `back` columns behind the face's front on a row.
        let edge = |row: i32, back: i32| {
            let (lo, hi) = self.span(row);
            if ahead > 0 { hi - back } else { lo + back }
        };

        // The eyes: each the column of its pupil, the way its outer
        // corner is, and the columns of it that are seen, counted
        // outward from the pupil.
        let apart = self.eyes_apart();
        let open = self.open_eyes();
        let (lo, hi) = self.span(eye);
        let between = column(0.0, line + 0.5, 0.93 * rz);
        let mut eyes_buf = [Seen { pupil: 0, outer: 0, columns: (0, 0), right: false }; 2];
        let mut eyes_len = 0usize;
        for side in [1.0, -1.0] {
            // In profile the eye on the head's far side is not seen.
            if profile && side * s < 0.0 {
                continue;
            }
            let seen = if profile {
                // From the side an eye set wide is further round the
                // head: further back from the face's front. Its inner
                // corner is the face's edge.
                let back = match face.eye_spacing {
                    EyeSpacing::Close => 1,
                    EyeSpacing::Average => 2,
                    EyeSpacing::Wide => 3,
                };
                Seen {
                    pupil: edge(eye, back),
                    outer: -ahead,
                    columns: if open { (-1, 2) } else { (0, 3) },
                    right: side > 0.0,
                }
            } else {
                let x = column(side * apart, line + 0.5, 0.93 * rz);
                let outer = if x < between { -1 } else { 1 };
                // Keep pupil, iris and outer white strictly on the head,
                // even on the far eye in corner views.
                let most = 2;
                let (least, greatest) = if outer > 0 {
                    (lo + 2, hi - 1 - most)
                } else {
                    (lo + 1 + most, hi - 2)
                };
                Seen {
                    pupil: (x.floor() as i32).min(greatest).max(least),
                    outer,
                    columns: if open { (-2, 2) } else { (-1, most + 1) },
                    right: side > 0.0,
                }
            };
            if let Some(slot) = eyes_buf.get_mut(eyes_len) {
                *slot = seen;
                eyes_len += 1;
            }
        }
        let eyes = eyes_buf.get(..eyes_len).unwrap_or_default();
        // An eye before any other mark, whatever is drawn round it. One
        // under a patch is not drawn; a blind one is milky. Draw all eye
        // feature cells (pupil, iris, white, glint, lid, lash) first so
        // eyewear rims can never overwrite them; then draw eyewear rims,
        // then surrounding skin shade.
        let young = face.age == Age::Young;
        let old = face.age == Age::Old;
        let lid = skin.lit(-3.5);
        let lash = skin.lit(-5.0);
        let white = Ink::flat((Ramp::Stone, 7)).lit(if old { -1.0 } else { 0.0 });
        let glint = Ink::flat((Ramp::Stone, 7)).shiny(1.0);
        let (hue, depth) = face.eye_color.ink();
        let iris = Ink::flat((hue, depth)).lit(if young { 1.0 } else { 0.0 });
        // The pupil is the iris's own colour at its darkest: a shade
        // softer in a pale eye.
        let pupil = Ink::flat((hue, depth / 5));
        for seen in eyes {
            if seen.right && face.mark == Mark::Eyepatch {
                continue;
            }
            let blind = seen.right && face.mark == Mark::BlindEye;
            if open {
                ink_eye(&mut m, *seen, eye, face.eyes, iris, blind);
                continue;
            }
            for &(u, down, cell) in eye_cells(face.eyes) {
                let Some(x) = seen.column(u) else { continue };
                let y = eye + down;
                match cell {
                    Cell::Shade(_) => {}
                    Cell::White => m.ink(x, y, white),
                    Cell::Dim => m.ink(x, y, white.lit(-1.0)),
                    Cell::Glint => m.ink(x, y, glint),
                    Cell::Lid => m.ink(x, y, lid),
                    Cell::Lash => m.ink(x, y, lash),
                    Cell::Iris if blind => m.ink(x, y, Ink::flat((Ramp::Lime, 6))),
                    Cell::Iris => m.ink(x, y, iris),
                    Cell::Pupil if blind => m.ink(x, y, Ink::flat((Ramp::Stone, 6))),
                    Cell::Pupil => m.ink(x, y, pupil),
                }
            }
        }
        // Eyewear rims sit clear of the eye's own feature cells.
        self.rims(&mut m, eyes, profile);
        for seen in eyes {
            if seen.right && face.mark == Mark::Eyepatch {
                continue;
            }
            if open {
                continue;
            }
            for &(u, down, cell) in eye_cells(face.eyes) {
                if let Cell::Shade(by) = cell
                    && let Some(x) = seen.column(u)
                {
                    m.shade(x, eye + down, by);
                }
            }
        }
        // The brows: the hair's own colour, in the brow's shape, with the
        // crease of the socket under them. An old brow is going grey.
        let brow = self.against_skin(self.hair);
        let grey = self.against_skin(Ink::flat((Ramp::Stone, 5)));
        // Streaked hair has streaked brows: a pale hair by a dark one.
        let pale = self.who.hair_color.streak();
        let pale = pale.map(|streak| self.against_skin(Ink::flat(streak)));
        for seen in eyes {
            let hair = |m: &mut Marks, u: i32, up: i32, by: f32| {
                let Some(x) = seen.column_of_brow(u) else {
                    return;
                };
                let y = eye - up - i32::from(open);
                let ink = match pale {
                    Some(pale) if x.rem_euclid(2) == 0 => pale,
                    _ if old && (x + y).rem_euclid(2) == 0 => grey,
                    _ => brow,
                };
                m.hair(x, y, ink.lit(by));
                if self.anime && !open && (0..=2).contains(&u) && up >= 3 {
                    m.hair(x, y - 1, ink.lit(by - 1.0));
                }
            };
            let crease = |m: &mut Marks, u: i32, up: i32, by: f32| {
                if !open && let Some(x) = seen.column_of_brow(u) {
                    m.shade(x, eye - up, by);
                }
            };
            match face.brow {
                // A level bar, thinning to its tail.
                Brow::Level => {
                    for u in -1..=2 {
                        hair(&mut m, u, 3, 0.0);
                    }
                    hair(&mut m, 3, 3, 1.0);
                    for u in 0..=2 {
                        crease(&mut m, u, 2, -1.0);
                    }
                }
                // Thick and low, lit along its top, the eye deep under it.
                Brow::Heavy => {
                    for u in -1..=3 {
                        hair(&mut m, u, 4, 1.0);
                        hair(&mut m, u, 3, -1.0);
                        crease(&mut m, u, 2, -2.5);
                    }
                }
                // A high curve, its ends lower than its middle, and the
                // lid open and lit under it.
                Brow::Arched => {
                    for u in 0..=2 {
                        hair(&mut m, u, 4, 0.0);
                        crease(&mut m, u, 3, 0.7);
                        crease(&mut m, u, 2, -0.8);
                    }
                    hair(&mut m, -1, 3, 0.0);
                    hair(&mut m, 3, 3, 0.0);
                }
                // Thin and sharp, low over the nose and rising outward.
                Brow::Narrow => {
                    hair(&mut m, -1, 2, 0.0);
                    hair(&mut m, 0, 2, 0.0);
                    hair(&mut m, 1, 3, 0.0);
                    hair(&mut m, 2, 3, 0.0);
                    hair(&mut m, 3, 4, 1.0);
                    crease(&mut m, 1, 2, -1.5);
                    crease(&mut m, 2, 2, -1.5);
                }
                // Bushy and uneven, over a socket lined at its corner.
                Brow::Weathered => {
                    for u in -1..=3 {
                        hair(&mut m, u, 3, 0.0);
                        crease(&mut m, u, 2, -1.5);
                    }
                    hair(&mut m, 0, 4, 1.0);
                    hair(&mut m, 2, 4, 1.0);
                    crease(&mut m, 4, 1, -1.2);
                    crease(&mut m, 4, -1, -1.2);
                    for u in 0..=3 {
                        crease(&mut m, u, -3, -1.2);
                    }
                }
            }
        }

        // A mark that sits on the join of two texels takes both.
        let columns = |x: f32| {
            let (at, part) = (x.floor() as i32, x - x.floor());
            match part {
                p if p < 0.25 => [at - 1, at],
                p if p > 0.75 => [at, at + 1],
                _ => [at, at],
            }
        };
        // The nose's ridge on a row: where its chain of balls is there.
        let (chain_buf, chain_len) = self.nose();
        let chain = chain_buf.get(..chain_len).unwrap_or_default();
        let ridge = |row: i32| {
            let h = line - (row - eye) as f32 + 0.5;
            let mut at = chain
                .first()
                .map_or(0.0, |([x, h, z], _)| column(*x, *h, *z));
            for pair in chain.windows(2) {
                let [([ax, ah, az], _), ([bx, bh, bz], _)] = pair else {
                    continue;
                };
                if h <= *ah {
                    let t = ((ah - h) / (ah - bh).max(1e-3)).clamp(0.0, 1.0);
                    at = column(lerp(*ax, *bx, t), lerp(*ah, *bh, t), lerp(*az, *bz, t));
                }
            }
            columns(at)
        };
        let tip = eye + self.nose_rows();
        let [left, right] = ridge(tip);
        if open && !profile {
            // A short stroke at the tip rather than a shaded line all the
            // way up the bridge. The profile still follows the solid.
            m.shade(right, tip, -2.5);
            if matches!(face.nose, Nose::Broad | Nose::Broken | Nose::Aquiline) {
                m.shade(left - 1, tip - 1, -1.5);
            }
        } else if profile {
            // The nostril, and the crease where the nose meets the cheek.
            let nostril = edge(tip, 0) + ahead;
            m.shade(nostril, tip, -2.5);
            m.shade(nostril - ahead, tip, -1.0);
            m.shade(edge(tip + 1, 0), tip + 1, -1.5);
            m.shade(edge(tip, 1), tip, -1.2);
        } else {
            // The bridge down to the tip, lit on one side and in shadow
            // on the other; under the tip the nostrils' shadow, and the
            // crease of each wing.
            let (lit, shade, from) = match face.nose {
                Nose::Straight | Nose::Long | Nose::Broken => (1.0, -1.2, 0),
                Nose::Aquiline => (2.0, -2.2, 0),
                Nose::Broad => (0.6, -0.8, 1),
                Nose::Button => (0.5, -0.6, 1),
            };
            for row in eye + from..tip {
                let [l, r] = ridge(row);
                m.shade(l, row, lit);
                m.shade(r, row, shade);
            }
            match face.nose {
                Nose::Straight | Nose::Long => {
                    m.shade(left, tip, lit);
                    m.shade(right, tip, shade);
                    m.shade(left - 2, tip, -1.2);
                    m.shade(right + 2, tip, -1.2);
                    for x in left - 1..=right + 1 {
                        let wing = x < left || x > right;
                        m.shade(x, tip + 1, if wing { -3.0 } else { -1.5 });
                    }
                }
                // A sharp ridge, the lump of the bridge beside it, and
                // the tip hanging over its own shadow.
                Nose::Aquiline => {
                    for row in eye + 1..=eye + 3 {
                        let [l, _] = ridge(row);
                        m.shade(l - 1, row, 0.8);
                    }
                    m.shade(left, tip, lit);
                    m.shade(right, tip, shade);
                    m.shade(left - 1, tip, -2.5);
                    m.shade(right + 1, tip, -3.0);
                    m.shade(left - 2, tip, -1.2);
                    m.shade(right + 2, tip, -1.2);
                    m.shade(left, tip + 1, -2.2);
                    m.shade(right, tip + 1, -2.2);
                }
                // A wide soft tip over wide nostrils.
                Nose::Broad => {
                    for (x, by) in [
                        (left - 1, 0.8),
                        (left, 1.2),
                        (right, -0.4),
                        (right + 1, -1.0),
                        (left - 3, -1.2),
                        (right + 3, -1.2),
                    ] {
                        m.shade(x, tip, by);
                    }
                    for (x, by) in [
                        (left - 2, -1.5),
                        (left - 1, -3.2),
                        (left, -1.0),
                        (right, -1.0),
                        (right + 1, -3.2),
                        (right + 2, -1.5),
                    ] {
                        m.shade(x, tip + 1, by);
                    }
                }
                // A small round tip, turned up over the nostrils.
                Nose::Button => {
                    m.shade(left, tip, 1.6);
                    m.shade(right, tip, 0.4);
                    m.shade(left - 1, tip + 1, -1.2);
                    m.shade(left, tip + 1, -3.0);
                    m.shade(right, tip + 1, -3.0);
                    m.shade(right + 1, tip + 1, -1.2);
                }
                // The lump lit, the dent beside it dark, one nostril
                // wider than the other.
                Nose::Broken => {
                    let [l, _] = ridge(eye + 3);
                    m.shade(l - 1, eye + 3, -1.8);
                    m.shade(l, eye + 2, 2.0);
                    m.shade(left, tip, lit);
                    m.shade(right, tip, shade);
                    m.shade(left - 2, tip, -1.2);
                    for (x, by) in [
                        (left - 1, -3.0),
                        (left, -1.5),
                        (right, -1.5),
                        (right + 1, -1.5),
                    ] {
                        m.shade(x, tip + 1, by);
                    }
                }
            }
        }

        // The shorter lower face leaves less room below the eyes.
        let mouth_row = if self.youthful() { 6 } else { 7 };
        let lips = eye + mouth_row;
        let lips_h = line - mouth_row as f32 + 0.5;
        let [from, to] = columns(column(0.0, lips_h, self.front(lips_h) - 0.53));
        let lip = self.lip(face.mouth == Mouth::Full);
        let parted = skin.lit(-3.5);
        if self.anime {
            // A short line for the mouth rather than a full band
            // of lip colour. Keep a distinct expression for each shape.
            let (width, drop) = match face.mouth {
                Mouth::Neutral => (1, 0),
                Mouth::Thin => (0, 0),
                Mouth::Full | Mouth::Wide => (2, -1),
                Mouth::Grim => (2, 1),
            };
            let width = width + i32::from(!open);
            let drop = if !open && drop < 0 { 0 } else { drop };
            let ink = Ink::flat((Ramp::Wood, 1));
            let (start, end) = if profile {
                let edge = edge(lips, 0);
                (edge, edge - ahead * (width + 1))
            } else {
                (from - width, to + width)
            };
            for x in start.min(end)..=start.max(end) {
                let corner = x == end || (!profile && x == start);
                m.ink(x, lips + if corner { drop } else { 0 }, ink);
            }
            if face.mouth == Mouth::Full {
                for x in from..=to {
                    m.ink(x, lips + 1, if open { lip } else { skin.lit(-1.5) });
                }
            }
        } else if profile {
            // All on the face's side: from its front edge back, each a
            // column back, a row down, and a lip (how much lighter than
            // its colour) or a shade of the skin.
            let dots: &[(i32, i32, Option<f32>, f32)] = match face.mouth {
                Mouth::Neutral => &[
                    (0, 0, None, -3.5),
                    (1, 0, None, -3.0),
                    (2, 0, None, -2.0),
                    (0, 1, Some(0.0), 0.0),
                    (1, 1, Some(-1.0), 0.0),
                ],
                Mouth::Thin => &[(0, 0, None, -3.0), (1, 0, None, -2.0), (0, -1, None, -1.0)],
                Mouth::Full => &[
                    (0, 0, None, -3.5),
                    (1, 0, None, -3.5),
                    (2, 0, None, -2.5),
                    (0, -1, Some(-1.0), 0.0),
                    (1, -1, Some(-1.5), 0.0),
                    (0, 1, Some(0.5), 0.0),
                    (1, 1, Some(0.0), 0.0),
                    (2, 1, Some(-1.0), 0.0),
                    (0, 2, None, -1.5),
                    (1, 2, None, -1.5),
                ],
                Mouth::Wide => &[
                    (0, 0, None, -3.5),
                    (1, 0, None, -3.5),
                    (2, 0, None, -3.5),
                    (3, 0, None, -3.0),
                    (4, 0, None, -2.0),
                    (0, 1, Some(0.0), 0.0),
                    (1, 1, Some(0.0), 0.0),
                    (2, 1, Some(-1.0), 0.0),
                ],
                Mouth::Grim => &[
                    (0, 0, None, -3.5),
                    (1, 0, None, -3.5),
                    (2, 0, None, -3.5),
                    (3, 1, None, -2.5),
                    (0, 2, None, -1.5),
                    (1, 2, None, -1.5),
                ],
            };
            for &(back, down, flesh, by) in dots {
                let (x, y) = (edge(lips + down, back), lips + down);
                match flesh {
                    Some(lighter) => m.ink(x, y, lip.lit(lighter)),
                    None => m.shade(x, y, by),
                }
            }
        } else {
            match face.mouth {
                // A dark line with its corners, the lower lip under it.
                Mouth::Neutral => {
                    for x in from - 2..=to + 2 {
                        let corner = x < from - 1 || x > to + 1;
                        match corner {
                            true => m.shade(x, lips, -2.0),
                            false => m.ink(x, lips, parted),
                        }
                    }
                    for x in from..=to {
                        m.ink(x, lips + 1, lip);
                    }
                    m.shade(from - 1, lips + 1, 0.8);
                    m.shade(to + 1, lips + 1, 0.8);
                }
                // A short tight line and nothing of the lips.
                Mouth::Thin => {
                    for x in from - 1..=to + 1 {
                        m.shade(x, lips, -3.0);
                    }
                }
                // The upper lip in its own shade over the line, the
                // lower lip full and lit, and the shadow under it.
                Mouth::Full => {
                    for x in from - 2..=to + 2 {
                        let corner = x < from - 1 || x > to + 1;
                        match corner {
                            true => m.shade(x, lips, -2.5),
                            false => m.ink(x, lips, parted),
                        }
                        let lower = if corner { -1.0 } else { 0.5 };
                        m.ink(x, lips + 1, lip.lit(lower));
                    }
                    for x in from - 1..=to + 1 {
                        m.ink(x, lips - 1, lip.lit(-1.0));
                        m.ink(x, lips + 2, lip.lit(-0.5));
                    }
                    for x in from..=to {
                        m.shade(x, lips + 3, -1.5);
                    }
                }
                // Two texels further each way.
                Mouth::Wide => {
                    for x in from - 3..=to + 3 {
                        let corner = x < from - 2 || x > to + 2;
                        match corner {
                            true => m.shade(x, lips, -2.0),
                            false => m.ink(x, lips, parted),
                        }
                    }
                    for x in from - 2..=to + 2 {
                        let end = x < from - 1 || x > to + 1;
                        m.ink(x, lips + 1, lip.lit(if end { -1.0 } else { 0.0 }));
                    }
                }
                // Set hard, the corners turned down, a crease in the chin.
                Mouth::Grim => {
                    for x in from - 2..=to + 2 {
                        m.ink(x, lips, parted);
                    }
                    m.shade(from - 3, lips + 1, -2.5);
                    m.shade(to + 3, lips + 1, -2.5);
                    for x in from - 1..=to + 1 {
                        m.shade(x, lips + 3, -1.5);
                    }
                }
            }
        }

        // The lines of a weathered brow: across the forehead, between
        // the brows, and from the nose's wings down past the mouth's
        // corners. A heavy brow meets over the nose.
        let [l, r] = ridge(eye);
        match face.brow {
            Brow::Weathered if profile => {
                for back in 1..=5 {
                    m.shade(edge(eye - 5, back), eye - 5, -1.2);
                    m.shade(edge(eye - 8, back), eye - 8, -1.0);
                }
                m.shade(edge(eye + 5, 2), eye + 5, -1.5);
                m.shade(edge(eye + 6, 3), eye + 6, -1.5);
            }
            Brow::Weathered => {
                for x in l - 4..=r + 4 {
                    m.shade(x, eye - 5, -1.2);
                }
                for x in l - 3..=r + 3 {
                    m.shade(x, eye - 8, -1.0);
                }
                m.shade(l, eye - 2, -2.0);
                m.shade(l, eye - 3, -1.5);
                for (out, row) in [(3, tip + 1), (4, tip + 2)] {
                    m.shade(left - out, row, -1.5);
                    m.shade(right + out, row, -1.5);
                }
            }
            Brow::Heavy if !profile => {
                m.hair(l, eye - 3, brow.lit(-1.0));
                m.hair(r, eye - 3, brow.lit(-1.0));
            }
            _ => {}
        }
        m.bake()
    }

    /// The lines the years have drawn at a place on the face (how far
    /// round, how many face rows over the eyes, how far forward): how
    /// much darker the skin is there, or lighter. A young face is smooth
    /// and full in the cheek; a seasoned one is lined from the nose's
    /// wings to the mouth's corners, between the brows and under the
    /// eyes; an old one deeper in all of those, across the forehead and
    /// down the cheeks, and hollow under the eyes.
    fn aged(&self, [x, rows, z]: V3) -> Option<f32> {
        let side = x.abs();
        let eye = (side - self.eye_side()).abs();
        // From the nose's wing out and down to the mouth's corner.
        let fold = (side - (0.2 + (-0.3 - rows) * 0.67)).abs();
        let folded = (-0.62..-0.3).contains(&rows) && z > 0.5;
        let furrow = (0.26..0.42).contains(&rows) && side < 0.06 && z > 0.5;
        match self.who.face.age {
            Age::Adult => None,
            Age::Young => {
                let cheek = (-0.35..-0.09).contains(&rows) && (0.35..0.75).contains(&side);
                (cheek && z > 0.3).then_some(0.7)
            }
            Age::Seasoned => match rows {
                _ if folded && fold < 0.05 => Some(-1.2),
                _ if furrow => Some(-0.8),
                r if (-0.17..-0.09).contains(&r) && eye < 0.2 && z > 0.3 => Some(-1.0),
                _ => None,
            },
            Age::Old => match rows {
                _ if folded && fold < 0.09 => Some(-2.0),
                _ if furrow => Some(-1.5),
                r if ((0.44..0.52).contains(&r) || (0.61..0.7).contains(&r))
                    && side < 0.5
                    && z > 0.4 =>
                {
                    Some(-1.2)
                }
                r if (-0.26..-0.09).contains(&r) && eye < 0.22 && z > 0.3 => Some(-1.5),
                r if (-0.5..-0.2).contains(&r) && (side - 0.64).abs() < 0.04 && z > 0.1 => {
                    Some(-1.0)
                }
                _ => None,
            },
        }
    }

    /// The skin's own colour at a place on the face (how far round, how
    /// many face rows over the eyes, how far forward; and the texel it
    /// is), with what a life has left there: freckles, warpaint, a scar.
    /// The second is whether it is over all that is on the skin (a scar
    /// cuts a brow, and no shadow darkens it) or under it (paint and
    /// freckles are shaded as the skin is).
    fn complexion(&self, [x, rows, z]: V3, (tx, ty): (i32, i32)) -> (Ink, bool) {
        let skin = self.skin;
        let tone = self.who.skin;
        let eye = self.eye_side();
        // Healed skin: paler than a dark face, pinker than a fair one.
        let scar = Ink::flat(match tone {
            SkinTone::Pale | SkinTone::Fair | SkinTone::Tan => (Ramp::Rose, 7),
            SkinTone::Brown => (Ramp::Wood, 7),
            SkinTone::Dark => (Ramp::Wood, 6),
        });
        match self.who.face.mark {
            Mark::None | Mark::Eyepatch => (skin, false),
            // Down through the brow and the socket to the cheek, leaning
            // in toward the nose.
            Mark::EyeScar => {
                let on = (-0.42..0.56).contains(&rows)
                    && (x - (eye + 0.03 + 0.27 * rows)).abs() < 0.055
                    && z > 0.3;
                (if on { scar } else { skin }, on)
            }
            // From the cheekbone in and down to the jaw, and bold.
            Mark::CheekScar => {
                let on = (-0.72..-0.12).contains(&rows)
                    && (x - (0.78 + 0.8 * (rows + 0.12))).abs() < 0.08
                    && z > 0.2;
                (if on { scar } else { skin }, on)
            }
            // Over the nose's bridge and the cheeks, here and there.
            Mark::Freckles => {
                let on = (-0.36..0.0).contains(&rows)
                    && x.abs() < 0.8
                    && z > 0.3
                    && seed::unit(seed::cell(0xc10a4, 13, tx, ty)) < 0.36;
                let freckle = Ink::flat(match tone {
                    SkinTone::Pale | SkinTone::Fair => (Ramp::Wood, 6),
                    SkinTone::Tan => (Ramp::Wood, 5),
                    SkinTone::Brown => (Ramp::Wood, 3),
                    SkinTone::Dark => (Ramp::Wood, 1),
                });
                (if on { freckle } else { skin }, false)
            }
            // A band of blue under the eyes from ear to ear, over the
            // nose, and a stroke of green under it on each cheek.
            Mark::Woad => {
                let ink = match rows {
                    r if (-0.26..-0.09).contains(&r) && z > 0.15 => Ink::flat((Ramp::Blue, 4)),
                    r if (-0.35..-0.26).contains(&r)
                        && (0.3..0.85).contains(&x.abs())
                        && z > 0.2 =>
                    {
                        Ink::flat((Ramp::Green, 4))
                    }
                    _ => skin,
                };
                (ink, false)
            }
            // A faint line down through the clouded eye.
            Mark::BlindEye => {
                let on = ((0.1..0.36).contains(&rows) || (-0.3..-0.09).contains(&rows))
                    && (x - eye - 0.04).abs() < 0.05
                    && z > 0.3;
                (if on { scar } else { skin }, on)
            }
        }
    }

    fn face(&self, c: &mut Canvas) {
        let marks = self.features();
        let stubble = self.who.beard == BeardStyle::Stubble;
        let face = self.who.face;
        let line = self.eye_line;
        // What a texel of the face is drawn in: a mark's own ink; or the
        // skin there, with what a life has left on it, as light or dark
        // as a mark, or else `shade`, makes it.
        let inked = |x: i32, y: i32, at: V3, shade: f32| -> Ink {
            let dab = marks.at(x, y);
            if let Some(Dab::Ink(ink)) = dab {
                return ink;
            }
            let (base, over) = self.complexion(at, (x, y));
            match dab {
                _ if over => base,
                Some(Dab::Hair(ink)) => ink,
                Some(Dab::Shade(by)) => base.lit(by),
                _ if self.open_eyes() => base.lit(shade * 0.55),
                _ => base.lit(shade),
            }
        };
        // The shadow a cap's edge or a helm's brim throws on the brow.
        let brim = match self.headwear() {
            None | Some(GarmentKind::Crown | GarmentKind::GreatHelm | GarmentKind::Hood) => 0.0,
            Some(GarmentKind::KettleHelm) => -1.6,
            Some(GarmentKind::FurCap) => -1.2,
            Some(_) => -0.8,
        };
        let cap = 4.27 / FACE;
        self.shell(c, 0.0, &|[x, y, z], hit| {
            let side = x.abs();
            let rows = self.rows(y);
            // What is painted on the face lies as its marks do.
            let (fx, fz) = self.faced(hit, 0.0).unwrap_or((x, z));
            let shade = 'shade: {
                if stubble && rows < -0.36 && z > -0.1 {
                    let bristle = seed::unit(seed::cell(0xc10a4, 9, hit.x, hit.y)) < 0.4;
                    break 'shade if bristle { -2.0 } else { -1.0 };
                }
                if let Some(by) = self.aged([fx, rows, fz]) {
                    break 'shade by;
                }
                // The shadow under the jaw, the jaw's own line, and the chin.
                let jaw = match face.jaw {
                    Jaw::Rounded if y < -0.86 => -1.5,
                    Jaw::Rounded if y < -0.7 && z > 0.0 && side > 0.5 => -1.0,
                    // A crisp line under a jaw that stays wide to its
                    // corner, and a flat chin that takes the light.
                    Jaw::Square if y < -0.8 => -2.2,
                    Jaw::Square if y < -0.5 && side > 0.78 && z > -0.3 => -1.2,
                    Jaw::Square if (-0.78..-0.6).contains(&y) && side < 0.4 && z > 0.5 => 0.8,
                    Jaw::Pointed if y < -0.6 && side > 0.5 && z > 0.0 => -1.3,
                    Jaw::Pointed if y < -0.9 => -1.5,
                    Jaw::Pointed if y < -0.68 && side < 0.3 && z > 0.5 => 0.9,
                    Jaw::Heavy if y < -0.86 => -1.8,
                    Jaw::Heavy if (-0.82..-0.5).contains(&y) && side < 0.45 && z > 0.5 => 0.8,
                    Jaw::Heavy if y < -0.5 && side > 0.7 && z > -0.2 => -1.0,
                    // The chin falls away into the throat's shadow.
                    Jaw::Receding if y < -0.68 => -1.6,
                    Jaw::Receding if y < -0.5 && z > 0.0 && side > 0.5 => -0.8,
                    _ => 0.0,
                };
                if jaw != 0.0 {
                    break 'shade jaw;
                }
                // The cheekbone catches the light; under it the cheek is
                // hollow, or full.
                let bone = (0.5..0.82).contains(&side) && z > 0.25;
                let cheek = match face.cheeks {
                    Cheeks::Average if (-0.2..0.02).contains(&rows) && bone => 0.8,
                    Cheeks::Average if (-0.56..-0.24).contains(&rows) && side > 0.62 && z > 0.1 => {
                        -0.8
                    }
                    Cheeks::Full
                        if (-0.5..-0.08).contains(&rows) && (0.34..0.76).contains(&side) =>
                    {
                        if z > 0.3 { 0.6 } else { 0.0 }
                    }
                    Cheeks::High if (-0.14..0.06).contains(&rows) && side > 0.42 && z > 0.2 => 1.6,
                    Cheeks::High if (-0.52..-0.14).contains(&rows) && side > 0.55 && z > 0.1 => {
                        -1.2
                    }
                    Cheeks::Hollow if (-0.14..0.0).contains(&rows) && bone => 0.7,
                    Cheeks::Hollow if (-0.64..-0.14).contains(&rows) && z > 0.05 => match side {
                        s if s > 0.58 => -2.2,
                        s if s > 0.44 => -1.0,
                        _ => 0.0,
                    },
                    _ => 0.0,
                };
                if cheek != 0.0 {
                    break 'shade cheek;
                }
                // The temples, and the forehead over the brow.
                match rows {
                    r if r > 0.1 && side > 0.8 && z > 0.0 => -0.6,
                    r if (0.42..0.6).contains(&r) && z > 0.55 => 0.6,
                    _ => 0.0,
                }
            };
            let shaded = (cap - 0.27..cap).contains(&rows);
            let shade = if shaded { shade + brim } else { shade };
            Some(inked(hit.x, hit.y, [fx, rows, fz], shade))
        });
        if self.enclosed() == Some(GarmentKind::GreatHelm) {
            return;
        }
        // The nose stands out of the face: from the front a ridge that
        // takes the light, from the side the profile's own line. What is
        // marked on the face is marked on it too, and it is the skin of
        // its own row: paint goes over it.
        let frame = self.face_frame();
        let (_, oy) = self.head.origin;
        let proud = |x: i32, y: i32, shade: f32| {
            let rows = (oy - (y as f32 + 0.5) - line) / FACE;
            inked(x, y, [0.0, rows, 1.0], shade)
        };
        let ink = |x: i32, y: i32| proud(x, y, 0.5);
        let (chain_buf, chain_len) = self.nose();
        let chain = chain_buf.get(..chain_len).unwrap_or_default();
        for pair in chain.windows(2) {
            if let [(a, ra), (b, rb)] = pair {
                c.capsule3_by(frame.point(*a), frame.point(*b), (*ra, *rb), &ink);
                // Behind and under its ridge the nose is solid, back into
                // the face on every row: no air is seen behind a hook or
                // a long tip from the side.
                let ([ax, ah, az], [bx, bh, bz]) = (*a, *b);
                let steps = (ah - bh).abs().ceil().max(1.0) as i32;
                for k in 1..=steps {
                    let t = k as f32 / steps as f32;
                    let [x, h, z] = [lerp(ax, bx, t), lerp(ah, bh, t), lerp(az, bz, t)];
                    let root = [x, h, (self.front(h) - 1.07).min(z)];
                    let r = lerp(*ra, *rb, t);
                    c.capsule3_by(frame.point([x, h, z]), frame.point(root), (r, r), &ink);
                }
            }
        }
        if let (Nose::Broad, Some(([_, h, z], _))) = (face.nose, chain.last()) {
            // The wings of a broad nose.
            for side in [-1.0, 1.0] {
                let wing = frame.point([side * 2.0, h - 0.93, z - 1.2]);
                c.sphere3_by(wing, [1.47, 1.33, 1.33], &ink);
            }
        }
        if !self.anime && face.mouth == Mouth::Full {
            // Full lips stand out of the face.
            let h = line - 6.87;
            let at = frame.point([0.0, h, self.front(h) - 0.53]);
            c.sphere3_by(at, [1.67, 1.73, 1.2], &|x, y| proud(x, y, 0.0));
        }
        if self.enclosed().is_some() {
            return;
        }
        // An ear on each side: from before, a lobe with the shadow in
        // it; from its own side, its rim lit round the hollow.
        let skin = self.skin;
        let h = line - 0.67;
        let out = self.level(h).a;
        let hollow = skin.lit(-2.0);
        let rim = skin.lit(0.8);
        let turn = self.head.sin;
        // Where it is set, how far it stands out, its radii, and how
        // high and far back the point of a pointed ear is.
        let (set, [rx, ry, rz], point) = match face.ears {
            Ears::Average => (0.6, [2.13, 3.2, 2.13], None),
            // Compact, and close to the head.
            Ears::Small => (-0.07, [1.53, 2.13, 1.6], None),
            // Large, and standing out from the head's sides.
            Ears::Prominent => (1.73, [3.07, 4.27, 2.0], None),
            // The upper ear drawn out and up to a point.
            Ears::Pointed => (0.6, [2.0, 2.8, 2.0], Some([3.87, 6.4, -2.8])),
        };
        let [rx, ry, rz] = if self.anime {
            mul([rx, ry, rz], 0.8)
        } else {
            [rx, ry, rz]
        };
        for side in [-1.0, 1.0] {
            let middle = self.head.point([side * (out + set), h, -0.67]);
            let [mx, my, _] = middle;
            // Seen from its own side: the rim, and the hollow within.
            let flat = side * turn > 0.5;
            c.sphere3_by(middle, [rx, ry, rz], &|x, y| {
                let (dx, dy) = ((x as f32 + 0.5 - mx) / rx, (y as f32 + 0.5 - my) / ry);
                match dx * dx + dy * dy {
                    d if flat && d < 0.42 => hollow,
                    _ if flat => rim,
                    _ => skin,
                }
            });
            if !flat {
                let within = [side * (out + set + rx * 0.45), h + 0.4, 0.27];
                c.sphere3(self.head.point(within), [rx * 0.48, ry * 0.48, rx], &hollow);
            }
            if let Some([across, up, back]) = point {
                let root = self.head.point([side * (out + 1.2), h + 1.6, -1.2]);
                let tip = self.head.point([side * (out + across), h + up, back]);
                c.capsule3(root, tip, (1.73, 0.6), if flat { &rim } else { &skin });
            }
        }
    }

    /// A patch of dark leather over the right eye, and the strap that
    /// holds it: round the skull, low over the ear on the patch's side
    /// and high on the other, on the skin where the head is bare and
    /// over the hair where hair grows, so that it is seen from every
    /// side. What is worn on the head is over it. `hair_mask` marks the
    /// texels painted by `hair_and_beard`, so the outer strap sits strictly
    /// over real hair and never floats above bare forehead skin or torso.
    fn eyepatch(&self, c: &mut Canvas, hair_mask: &[bool]) {
        let [_, ry, _] = self.radii;
        let line = self.eye_line;
        let leather = Ink::flat((Ramp::Wood, 0));
        let eye = self.eye_side();
        // A cap's edge: the strap goes up under it.
        let under = match self.headwear() {
            None | Some(GarmentKind::Crown) => f32::INFINITY,
            Some(_) => (line + 4.27) / ry - 0.03,
        };
        // How many face rows over the eyes a place on a shell is.
        let rows = |y: f32, grow: f32| (y * (ry + grow) - line) / FACE;
        let strap = |[x, y, z]: V3, grow: f32| {
            let high = 0.34 - 0.22 * (x.atan2(z) - 0.96).cos();
            y < under && (rows(y, grow) - high).abs() < 0.095
        };
        let front = self.head.cos > -0.1;
        let (w, h) = (c.surface.width, c.surface.height);
        self.shell(c, PATCH, &|d, hit| {
            if hit.inner {
                return None;
            }
            let [x, y, z] = d;
            // The patch is where the eye under it is drawn (front/side views).
            let (fx, fz) = self.faced(hit, PATCH).unwrap_or((x, z));
            let off = ((fx - eye) / 0.36).powi(2) + ((rows(y, PATCH) + 0.02) / 0.21).powi(2);
            match off {
                o if front && fz > 0.0 && o < 0.4 => Some(leather.lit(1.0)),
                o if front && fz > 0.0 && o < 1.0 => Some(leather),
                _ if strap(d, PATCH) => Some(leather),
                _ => None,
            }
        });
        if self.who.hair != HairStyle::Bald && !hair_mask.is_empty() {
            let is_hair = |x: i32, y: i32| {
                u32::try_from(x)
                    .ok()
                    .zip(u32::try_from(y).ok())
                    .filter(|&(x, y)| x < w && y < h)
                    .and_then(|(x, y)| hair_mask.get((y * w + x) as usize).copied())
                    .unwrap_or(false)
            };
            let over = self.hair_off() + PATCH;
            self.shell(c, over, &|d, hit| {
                (!hit.inner && strap(d, over) && is_hair(hit.x, hit.screen_y)).then_some(leather)
            });
        }
    }

    /// How far off the skull the hair lies, as it is worn. Under a cap
    /// or a helm it is pressed flat.
    fn hair_off(&self) -> f32 {
        let lies = match self.who.hair {
            HairStyle::Bald => 0.0,
            // Shaved to a stubble at the sides of its crest.
            HairStyle::Mohawk => 0.6,
            HairStyle::Cropped => 1.0,
            HairStyle::Ponytail | HairStyle::Topknot => 1.4,
            HairStyle::Short
            | HairStyle::Long
            | HairStyle::Braided
            | HairStyle::TwinBraids
            | HairStyle::Tonsure => HAIR,
            HairStyle::Receding => 2.4,
            HairStyle::Shaggy => 2.6,
            // Over the ears.
            HairStyle::Pageboy => 3.2,
        };
        match self.headwear() {
            None | Some(GarmentKind::Crown) => lies,
            Some(GarmentKind::Hood) => lies.min(2.6),
            Some(_) => lies.min(1.6),
        }
    }

    /// Something is worn over the crown of the head: a knot of hair is
    /// let down under it and a crest lies flat. A crown is a ring, and
    /// leaves the crown of the head bare.
    fn capped(&self) -> bool {
        !matches!(self.headwear(), None | Some(GarmentKind::Crown))
    }

    /// A crest of hair stands on the head.
    fn crested(&self) -> bool {
        self.who.hair == HairStyle::Mohawk && !self.capped()
    }

    /// Whether hair grows at a place on the head, as the hair is worn:
    /// how far round (x 1 at the right ear, z 1 at the nose) and how
    /// high (y 1 at the crown). `cut` (0..=1) is how much shorter it is
    /// cut there, where it is cut unevenly: none of it grows at 1 that
    /// does not at 0.
    fn haired(&self, [x, y, z]: V3, cut: f32) -> bool {
        if self.youthful() && z > 0.28 {
            // Tapered locks sweep across the brow. Part tied hair above
            // the temples, leaving the brows and eye line uncovered.
            let fringe = match self.who.hair {
                HairStyle::Short | HairStyle::Long | HairStyle::TwinBraids => 0.18,
                HairStyle::Pageboy | HairStyle::Shaggy => 0.14,
                HairStyle::Ponytail | HairStyle::Braided | HairStyle::Topknot => 0.32,
                _ => 1.0,
            };
            let sweep = (x + 0.47 * y - 0.12) * 2.5;
            let point = (sweep - sweep.round()).abs() * 0.75;
            if fringe < 1.0 && y > fringe + point - 0.32 * x.powi(4) {
                return true;
            }
        }
        let short = (y > 0.45 && (z < 0.5 || y > 0.64 + 0.1 * cut))
            || (z < -0.05 && y > -0.5)
            || (z < 0.3 && y > 0.2);
        let cropped =
            (y > 0.5 && (z < 0.55 || y > 0.72)) || (z < -0.1 && y > -0.3) || (z < 0.25 && y > 0.3);
        match self.who.hair {
            HairStyle::Bald => false,
            HairStyle::Cropped => cropped,
            HairStyle::Short => short,
            // Down to the brows, over the ears and to the nape, nowhere
            // level.
            HairStyle::Shaggy => {
                (y > 0.4 && (z < 0.5 || y > 0.46 + 0.2 * cut))
                    || (z < 0.0 && y > -0.74 + 0.3 * cut)
                    || (z < 0.45 && y > -0.25 + 0.4 * cut)
            }
            // A level fringe, and the rest level round the jaw.
            HairStyle::Pageboy => (y > 0.45 && (z < 0.5 || y > 0.56)) || (z < 0.45 && y > -0.74),
            HairStyle::Long => short || (z < 0.3 && y > -0.95),
            // Drawn back from a high hairline.
            HairStyle::Ponytail => {
                (y > 0.5 && (z < 0.6 || y > 0.76))
                    || (z < 0.0 && y > -0.42)
                    || (z < 0.35 && y > 0.22)
            }
            HairStyle::Topknot => {
                (y > 0.5 && (z < 0.6 || y > 0.8)) || (z < -0.1 && y > -0.22) || (z < 0.3 && y > 0.3)
            }
            HairStyle::Braided => (y > 0.55 && (z < 0.5 || y > 0.7)) || (z < 0.1 && y > -0.4),
            HairStyle::TwinBraids => (y > 0.5 && (z < 0.5 || y > 0.66)) || (z < 0.32 && y > -0.5),
            HairStyle::Tonsure => short && y < 0.8,
            // None before the ears but at the very crown.
            HairStyle::Receding => (z < 0.12 && y > -0.6) || (y > 0.86 && z < 0.3),
            // The strip the crest grows from, and the stubble beside it.
            HairStyle::Mohawk => (x.abs() < 0.24 && (y > 0.52 || (z < 0.0 && y > -0.4))) || cropped,
        }
    }

    /// The hair's ink texel by texel, `by` shades lighter: what a solid
    /// of hair (a beard, a braid, a knot) is drawn in.
    fn locks(&self, by: f32) -> impl Fn(i32, i32) -> Ink + '_ {
        move |x, y| self.tress(x, y).lit(by)
    }

    fn hair_and_beard(&self, c: &mut Canvas) {
        // In a great helm none of it is seen.
        if self.helmed() {
            return;
        }
        let style = self.who.hair;
        let [_, ry, rz] = self.radii;
        let line = self.eye_line;
        let (wide, _, deep) = self.reach();
        // Hair lies in locks: lighter where one stands up, darker in the
        // parting between two, with a stray strand here and there. An
        // old head is going grey at the temples.
        let dark = !matches!(
            self.who.hair_color,
            HairColor::Grey | HairColor::White | HairColor::SaltAndPepper
        );
        let greying = dark && self.who.face.age == Age::Old;
        let grey = Ink::flat((Ramp::Stone, 5));
        let strand = |[x, y, z]: V3, hit: &Hit| {
            let lock = (x.atan2(z) * 9.0 + (y * 4.0).sin() * 1.3).sin();
            let stray = seed::unit(seed::cell(0xc10a4, 6, hit.x, hit.y)) < 0.1;
            let temple = greying && z > -0.25 && y < 0.6 && lock > -0.2;
            let of = if temple {
                grey
            } else {
                self.tress(hit.x, hit.y)
            };
            of.lit(match lock {
                _ if stray => 1.0,
                l if l > 0.55 => 1.0,
                l if l < -0.7 => -1.0,
                _ => 0.0,
            })
        };
        if style != HairStyle::Bald {
            self.shell(c, self.hair_off(), &|d, hit| {
                // Where it is cut unevenly, column by column: evenly at
                // the head's two edges as they are seen, so that no lock
                // stands off by itself.
                let cut = chance(10, from_middle(hit.x)) * (1.0 - hit.across * hit.across);
                if !self.haired(d, cut) {
                    return None;
                }
                let [x, y, z] = d;
                let speck = seed::unit(seed::cell(0xc10a4, 15, from_middle(hit.x), hit.y));
                let own = self.tress(hit.x, hit.y);
                if self.youthful() && !matches!(style, HairStyle::Cropped | HairStyle::Mohawk) {
                    // A broken ribbon of light following the locks, not
                    // a screen-space stripe across the entire silhouette.
                    let lock = (x.atan2(z) * 12.0 + y * 2.0).sin();
                    let band = y - 0.61 - 0.12 * x.abs() + 0.05 * lock;
                    if band.abs() < 0.09 && lock > -0.72 {
                        return Some(own.lit(2.5).shiny(0.55));
                    }
                }
                Some(match style {
                    // A stubble: specks, not locks.
                    HairStyle::Cropped => own.lit(match speck {
                        s if s < 0.3 => 1.0,
                        s if s > 0.85 => -1.0,
                        _ => 0.0,
                    }),
                    // The strip under the crest; beside it the scalp
                    // shows through what is left.
                    HairStyle::Mohawk if x.abs() < 0.24 => own,
                    HairStyle::Mohawk if speck < 0.5 => return None,
                    HairStyle::Mohawk => own,
                    // Drawn back sleek: fine strands from the brow to
                    // the nape, and a sheen across the crown.
                    HairStyle::Ponytail | HairStyle::Topknot => {
                        let fine = (x.atan2(z) * 16.0).sin();
                        own.lit(match fine {
                            _ if (0.58..0.7).contains(&y) => 1.0,
                            f if f < -0.6 => -1.0,
                            _ => 0.0,
                        })
                    }
                    // Its edge is turned under.
                    HairStyle::Pageboy if y < -0.62 => strand(d, hit).lit(-1.0),
                    // Layer over layer.
                    HairStyle::Shaggy if (y * 7.0 + cut * 5.0).sin() > 0.55 => {
                        strand(d, hit).lit(-1.0)
                    }
                    // Parted down the middle.
                    HairStyle::TwinBraids if x.abs() < 0.07 => own.lit(-1.5),
                    _ => strand(d, hit),
                })
            });
        }
        // Long hair falls to the shoulders behind the neck.
        if style == HairStyle::Long {
            c.lathe3(
                &self.head,
                (-2.0, -ry - 11.0),
                true,
                |level| Section {
                    x: 0.0,
                    z: -0.6,
                    a: wide + 1.8 + level.t * 0.8,
                    b: deep + 1.8,
                    slope: 0.0,
                },
                |hit| {
                    if hit.uz >= 0.15 {
                        return None;
                    }
                    // It ends in locks of uneven length.
                    let ends = 1.0 - chance(11, from_middle(hit.x)) * 0.14;
                    if hit.t > ends && hit.across.abs() < 0.9 {
                        return None;
                    }
                    let lock = strand([hit.ux, hit.t * 2.0, hit.uz], hit);
                    Some(lock.lit(if hit.inner { -1.0 } else { 0.0 }).into())
                },
            );
        }
        // A knot on the crown, bound at its foot: inside a crown's ring,
        // and let down under anything else.
        if style == HairStyle::Topknot && !self.capped() {
            let cord = Ink::flat((Ramp::Wood, 2));
            let foot = self.head.point([0.0, ry + 1.0, -0.3 * rz]);
            c.sphere3(foot, [3.5, 1.1, 3.5], &cord);
            let knot = self.head.point([0.0, ry + 3.0, -0.3 * rz]);
            c.sphere3_by(knot, [3.0, 3.0, 3.0], &|x, y| {
                let coil = (x + 2 * y).rem_euclid(3) == 0;
                self.tress(x, y).lit(if coil { 1.0 } else { 0.0 })
            });
        }
        if self.crested() {
            self.crest(c);
        }
        // The jaw, and what grows on it: in strands, like the hair. It
        // is on the same rows of every face, and lies on the jaw's own
        // shape.
        let rows = |y: f32| self.rows(y);
        let jaw = |[_, y, z]: V3| rows(y) < -0.4 && z > -0.15;
        let whiskers =
            |[x, y, z]: V3| (-0.48..-0.3).contains(&rows(y)) && x.abs() < 0.52 && z > 0.6;
        let lip = |[x, y, z]: V3| (-0.75..-0.52).contains(&rows(y)) && x.abs() < 0.2 && z > 0.7;
        let bristle = |hit: &Hit| {
            let lock = chance(12, hit.x * 3 + hit.y.div_euclid(3));
            self.tress(hit.x, hit.y).lit(match lock {
                l if l > 0.72 => 1.0,
                l if l < 0.25 => -1.0,
                _ => 0.0,
            })
        };
        // Where a texel of a shell `grow` off the skin is on the face as
        // the face is drawn: how far round it (to the side, and forward)
        // and how many face rows over the eyes. What is trimmed to a
        // shape lies by the mouth it is trimmed round.
        let on_face = |[x, _, z]: V3, hit: &Hit, grow: f32| {
            // Round the head as the head is turned, on the near wall and
            // the far alike, so the outline is one from before and behind.
            let _ = grow;
            (x.abs(), z, (hit.h - line) / FACE)
        };
        // Where the chin is: a beard hangs from it.
        let chin = self.head_section(-0.75, 0.0);
        let before = chin.z + 0.69 * chin.b;
        match self.who.beard {
            BeardStyle::None | BeardStyle::Stubble => {}
            // Over the lip from corner to corner of the mouth and past
            // them, its ends hanging to the jaw; and standing off the
            // face, so that it is seen from the side.
            BeardStyle::Mustache => {
                self.shell(c, 1.2, &|d, hit| {
                    let (side, forward, row) = on_face(d, hit, 1.2);
                    let bar = (-0.53..-0.36).contains(&row) && side < 0.6;
                    let ends = (-0.7..-0.53).contains(&row) && (0.34..0.6).contains(&side);
                    (forward > 0.4 && (bar || ends)).then(|| bristle(hit))
                });
                let frame = self.face_frame();
                for side in [-1.0, 1.0] {
                    let (from, to) = (line - 5.0, line - 6.8);
                    let root = frame.point([side * 1.2, from, self.surface(1.2, from) + 0.7]);
                    let tip = frame.point([side * 5.4, to, self.surface(5.4, to) + 0.5]);
                    c.capsule3_by(root, tip, (1.4, 0.9), &self.locks(0.0));
                }
            }
            // A narrower one, joined round the mouth's corners to a
            // beard on the chin that comes to a point under it.
            BeardStyle::Goatee => {
                self.shell(c, 1.2, &|d, hit| {
                    let (side, forward, row) = on_face(d, hit, 1.2);
                    let bar = (-0.53..-0.38).contains(&row) && side < 0.46;
                    let round = (-0.76..-0.53).contains(&row) && (0.3..0.46).contains(&side);
                    let chin = row < -0.74 && side < 0.46;
                    (forward > 0.5 && (bar || round || chin)).then(|| bristle(hit))
                });
                let at = self.head.point([0.0, -ry + 0.4, before]);
                c.sphere3_by(at, [2.8, 3.6, 2.6], &self.locks(0.0));
            }
            // From before the ears down the cheeks and along the jaw
            // toward the mouth, thick enough to widen the face; the chin
            // and the lip are bare.
            BeardStyle::Muttonchops => {
                self.shell(c, 1.7, &|[_, _, z], hit| {
                    let row = (hit.h - line) / FACE;
                    let cheek = (-0.9..0.0).contains(&row) && (-0.3..0.8).contains(&z);
                    let sweep = (-0.9..-0.62).contains(&row) && (-0.3..0.88).contains(&z);
                    (cheek || sweep).then(|| bristle(hit))
                });
                for side in [-1.0, 1.0] {
                    let h = line - 7.0;
                    let at = self.head.point([side * (self.level(h).a + 0.4), h, 1.6]);
                    c.sphere3_by(at, [2.6, 3.8, 3.0], &self.locks(-1.0));
                }
            }
            BeardStyle::Short => {
                self.shell(c, 1.07, &|d, hit| (jaw(d) && !lip(d)).then(|| bristle(hit)));
            }
            BeardStyle::Full => {
                self.shell(c, 1.6, &|d, hit| {
                    ((jaw(d) || whiskers(d)) && !lip(d)).then(|| bristle(hit))
                });
                let at = self.head.point([0.0, -ry - 2.0, before]);
                let across = (chin.a * 0.9).max(6.8);
                c.sphere3_by(at, [across, 7.2, 5.2], &self.locks(0.0));
                let point = self.head.point([0.0, -ry - 6.67, before * 1.1]);
                c.sphere3_by(point, [4.0, 4.4, 3.47], &self.locks(-1.0));
            }
            BeardStyle::Forked => {
                self.shell(c, 1.07, &|d, hit| (jaw(d) && !lip(d)).then(|| bristle(hit)));
                for side in [-1.0, 1.0] {
                    let from = self.head.point([side * 2.6, -ry + 1.6, before * 1.4]);
                    let to = self.head.point([side * 4.2, -ry - 8.4, before * 1.5]);
                    c.capsule3_by(from, to, (2.4, 1.33), &self.locks(0.0));
                    c.sphere3_by(to, [1.33, 1.33, 1.33], &self.locks(1.0));
                }
            }
            // A full beard gathered under the chin into two plaits, each
            // bound with a band of metal and ended with a bead of it.
            BeardStyle::Braided => {
                self.shell(c, 1.4, &|d, hit| {
                    ((jaw(d) || whiskers(d)) && !lip(d)).then(|| bristle(hit))
                });
                let at = self.head.point([0.0, -ry - 0.6, before]);
                let across = (chin.a * 0.8).max(5.0);
                c.sphere3_by(at, [across, 4.0, 3.8], &self.locks(0.0));
                let band = Ink::flat((Ramp::Gold, 5)).shiny(1.0);
                for side in [-1.0, 1.0] {
                    let from = self.head.point([side * 2.3, -ry + 0.8, before * 1.25]);
                    let to = self.head.point([side * 3.5, -ry - 9.4, before * 1.3]);
                    for k in 0..5 {
                        let (a, b) = (
                            mix(from, to, k as f32 / 5.0),
                            mix(from, to, (k + 1) as f32 / 5.0),
                        );
                        let plait = if k % 2 == 0 { 0.0 } else { 1.0 };
                        let thick = 2.4 - 0.18 * k as f32;
                        c.capsule3_by(a, b, (thick, thick - 0.3), &self.locks(plait));
                    }
                    c.sphere3(mix(from, to, 0.64), [2.6, 1.2, 2.6], &band);
                    c.sphere3(to, [1.6, 1.6, 1.6], &band.lit(-1.0));
                }
            }
        }
    }

    /// A crest of hair down the middle of the skull, from the forehead
    /// over the crown to the nape: a fin, as wide as two fingers and
    /// [`CREST`] high, with a ragged top. Where the strap of an eyepatch
    /// crosses the back of the head it is pressed down under it.
    fn crest(&self, c: &mut Canvas) {
        let [_, ry, _] = self.radii;
        let line = self.eye_line;
        // Round the skull's middle line from the crown: before it down
        // to the forehead, behind it down to the nape.
        let first = ((line + 6.5) / ry).clamp(-1.0, 1.0).acos();
        let last = ((line - 5.0) / ry).clamp(-1.0, 1.0).acos();
        const STEPS: i32 = 24;
        let place = |k: i32, off: f32| -> V3 {
            let turn = lerp(-first, last, k as f32 / STEPS as f32);
            let (h, behind) = (ry * turn.cos(), turn > 0.0);
            let level = self.level(h);
            let z = if behind {
                level.z - level.b
            } else {
                level.z + level.b
            };
            let out = unit([0.0, turn.cos().max(0.0), turn.sin()]);
            add([0.0, h, z], mul([0.0, out[1], -out[2]], off))
        };
        let strapped = |at: V3| {
            self.who.face.mark == Mark::Eyepatch
                && at[2] < 0.0
                && (at[1] - line - 0.466 * FACE).abs() < 0.095 * FACE + 2.8
        };
        let ink = |x: i32, y: i32| {
            let stripe = (x + 2 * y).rem_euclid(4) == 0;
            self.tress(x, y).lit(if stripe { 1.0 } else { 0.0 })
        };
        // Its foot, and over that its top, higher at every other step.
        let tall = |k: i32| CREST - 1.9 - 0.9 * (k % 2) as f32;
        for k in 0..STEPS {
            for (from, to, r) in [
                (place(k, 1.2), place(k + 1, 1.2), 2.0),
                (place(k, tall(k)), place(k + 1, tall(k + 1)), 1.9),
            ] {
                if strapped(from) || strapped(to) {
                    continue;
                }
                c.capsule3_by(self.head.point(from), self.head.point(to), (r, r), &ink);
            }
        }
    }

    /// How far before the hips the front of the body is at height `h`,
    /// `x` to the side of its middle, with what is worn over it: the
    /// trunk, the armour and a cloak's mantle. What lies on the chest (a
    /// strap, a braid, a cord) lies on this.
    fn chest(&self, x: f32, h: f32) -> f32 {
        let (top, bottom) = self.trunk();
        let (a, b) = self.flank(((top - h) / (top - bottom)).clamp(0.0, 1.0));
        let armour = self.who.wardrobe.armour().map_or(0.0, |_| 2.0);
        let through = |x: f32, a: f32| (1.0 - (x / a.max(0.3)).powi(2)).max(0.0).sqrt();
        let mut front = self.spine(h) + b * through(x, a) + armour;
        if let Some(cloak) = self.who.wardrobe.cloak() {
            let ((top, bottom), section) = self.mantle_shape(cloak);
            if h <= top && h >= bottom {
                let t = (top - h) / (top - bottom).max(1.0);
                let at = section(Level { t, h });
                front = front.max(at.z + at.b * through(x, at.a));
            }
        }
        front
    }

    /// The hair that hangs on the body: a braid or a tail down the back,
    /// or a braid over the front of each shoulder, plaited and tied.
    /// They lie on whatever is worn there. None of it is the head's own
    /// reach; a great helm has all of it inside, and a hood drawn up has
    /// a tail tucked into it.
    fn tails(&self, c: &mut Canvas) {
        if self.helmed() {
            return;
        }
        let [_, _, rz] = self.radii;
        let line = self.eye_line;
        let cord = Ink::flat((Ramp::Wood, 2));
        // A place on the back at height `h`, `off` behind what is worn.
        let behind = |h: f32, off: f32| self.f.point([0.0, h, self.back(h) - off]);
        // A plait from `from` to `to` in `links`, `thick` at its start.
        let plait = |c: &mut Canvas, from: V3, to: V3, links: i32, thick: f32| {
            for k in 0..links {
                let (a, b) = (
                    mix(from, to, k as f32 / links as f32),
                    mix(from, to, (k + 1) as f32 / links as f32),
                );
                let thick = thick - 0.13 * k as f32;
                let lit = if k % 2 == 0 { 0.0 } else { 1.0 };
                c.capsule3_by(a, b, (thick, thick - 0.33), &self.locks(lit));
            }
        };
        match self.who.hair {
            HairStyle::Braided => {
                let from = self.head.point([0.0, -4.0, -rz]);
                let to = behind(self.shoulder_y - 19.0, 2.4);
                plait(c, from, to, 6, 3.0);
                c.sphere3_by(to, [2.0, 2.0, 2.0], &self.locks(2.0));
            }
            // Tied at the nape, under where a strap round the head
            // would lie; then down the back.
            HairStyle::Ponytail if self.enclosed().is_none() => {
                let h = line + 0.5;
                let level = self.level(h);
                let knot = self.head.point([0.0, h, level.z - level.b - 1.0]);
                let rests = behind(self.shoulder_y - 2.0, 2.2);
                let end = behind(self.shoulder_y - 17.0, 1.6);
                c.capsule3_by(knot, rests, (2.5, 2.4), &self.locks(0.0));
                c.capsule3_by(rests, end, (2.4, 1.2), &|x, y| {
                    let strand = (x + y).rem_euclid(3) == 0;
                    self.tress(x, y).lit(if strand { 1.0 } else { 0.0 })
                });
                c.sphere3(knot, [2.7, 1.5, 2.7], &cord);
            }
            // From under each ear, over the collarbone and down the
            // front of the chest.
            HairStyle::TwinBraids => {
                let h = line - 3.6;
                let out = self.level(h).a;
                let (rest, low) = (self.shoulder_y - 1.5, self.shoulder_y - 15.0);
                for side in [-1.0, 1.0] {
                    let on_chest =
                        |x: f32, h: f32| self.f.point([side * x, h, self.chest(side * x, h) + 1.8]);
                    let from = self.head.point([side * (out + 0.8), h, -1.0]);
                    let over = on_chest(self.front_half * 0.5, rest);
                    let to = on_chest(self.front_half * 0.42, low);
                    plait(c, from, over, 3, 2.6);
                    plait(c, over, to, 5, 2.4);
                    c.sphere3(mix(over, to, 0.86), [2.3, 1.1, 2.3], &cord);
                    c.sphere3_by(to, [1.7, 1.9, 1.7], &self.locks(1.0));
                }
            }
            _ => {}
        }
    }

    /// The rims of what is worn before the eyes, texel by texel: round
    /// each eye that has one, a column and a row clear of the eye's own
    /// drawing; a pair's bridge over the nose and an arm back to each
    /// ear. From the side a rim is seen edge on, before the eye.
    fn rims(&self, m: &mut Marks, eyes: &[Seen], profile: bool) {
        let worn = self.who.face.eyewear;
        // Brass wire and where it takes the light; a monocle is gold.
        let (wire, gleam) = match worn {
            Eyewear::None => return,
            Eyewear::Spectacles => (
                Ink::flat((Ramp::Gold, 2)).shiny(0.6),
                Ink::flat((Ramp::Gold, 5)).shiny(1.0),
            ),
            Eyewear::Monocle => (
                Ink::flat((Ramp::Gold, 4)).shiny(0.8),
                Ink::flat((Ramp::Gold, 6)).shiny(1.0),
            ),
        };
        let pair = worn == Eyewear::Spectacles;
        let eye = self.eye_row();
        let h = self.eye_line - 0.67;
        let out = self.level(h).a;
        // An arm, along `row` from `u` columns outward of the pupil back
        // to the ear's column.
        let arm = |m: &mut Marks, seen: &Seen, from: i32, row: i32, ear: f32| {
            for u in from..=from + 14 {
                let x = seen.pupil + seen.outer * u;
                if (x - ear.floor() as i32) * seen.outer > 0 {
                    break;
                }
                m.ink(x, row, wire);
            }
        };
        // Derive rim clearance directly from the eye shape's non-shade cells
        // so lids, lashes, whites, irises and pupils are never overwritten.
        let (mut top_off, mut bot_off) = (0i32, 0i32);
        let (mut min_u, mut max_u) = (0i32, 2i32);
        for &(u, down, cell) in eye_cells(self.who.face.eyes) {
            if !matches!(cell, Cell::Shade(_)) {
                top_off = top_off.min(down);
                bot_off = bot_off.max(down);
                min_u = min_u.min(u);
                max_u = max_u.max(u);
            }
        }
        if self.open_eyes() {
            (top_off, bot_off, min_u, max_u) = (-3, 2, -2, 2);
        }
        let rim_top = (eye + top_off - 1).min(eye - 2);
        let rim_bot = (eye + bot_off + 1).max(eye + 2);
        let rim_in = (min_u - 1).min(-2);
        let rim_out = (max_u + 1).max(4);
        for seen in eyes {
            // A monocle is in the left eye.
            if !pair && seen.right {
                continue;
            }
            let at = |u: i32| seen.pupil + seen.outer * u;
            if profile {
                for row in rim_top..=rim_bot {
                    m.ink(at(rim_in + 1), row, if row < eye { gleam } else { wire });
                }
                m.ink(at(0), rim_bot, wire);
                if pair {
                    arm(m, seen, 0, rim_top, self.head.origin.0);
                }
                continue;
            }
            for u in rim_in + 1..=rim_out - 1 {
                m.ink(at(u), rim_top, if u <= 1 { gleam } else { wire });
                m.ink(at(u), rim_bot, wire);
            }
            for row in rim_top + 1..=rim_bot - 1 {
                m.ink(at(rim_in), row, wire);
                m.ink(at(rim_out), row, if row < eye { gleam } else { wire });
            }
            if pair {
                let side = if seen.right { 1.0 } else { -1.0 };
                let [ear, _, _] = self.head.point([side * out, h, -0.67]);
                arm(m, seen, rim_out + 1, eye - 1, ear);
            }
        }
        if let (true, [one, other]) = (pair && !profile, eyes) {
            let (a, b) = (
                one.pupil + rim_in * one.outer,
                other.pupil + rim_in * other.outer,
            );
            for x in a.min(b) + 1..a.max(b) {
                m.ink(x, eye - 1, wire);
            }
        }
    }

    /// The cord of a monocle: from the rim's outer corner down the
    /// cheek, and from the jaw to the collar.
    fn cord(&self, c: &mut Canvas) {
        if self.who.face.eyewear != Eyewear::Monocle || self.helmed() {
            return;
        }
        let frame = self.face_frame();
        let line = self.eye_line;
        let ink = Ink::flat((Ramp::Gold, 3));
        // On the skin of the left cheek, `x` from the middle line.
        let on = |x: f32, h: f32| {
            let x = x.min(self.level(h).a * 0.9);
            frame.point([-x, h, self.surface(x, h) + 0.5])
        };
        let x = self.eyes_apart() + 3.5;
        let low = self.shoulder_y - 2.5;
        let pinned = -self.front_half * 0.22;
        let collar = self.f.point([pinned, low, self.chest(pinned, low) + 0.6]);
        let hangs = [
            on(x, line - 2.4),
            on(x + 0.6, line - 5.0),
            on(x - 0.4, line - 8.0),
            collar,
        ];
        for pair in hangs.windows(2) {
            if let [a, b] = pair {
                c.line3(*a, *b, &ink);
            }
        }
    }

    /// A quiver on the back of whoever carries a bow: leather, slung
    /// from the right shoulder to the left hip on a strap across the
    /// chest, over whatever is worn, with three fletched arrows standing
    /// out of it over the right shoulder.
    fn quiver(&self, c: &mut Canvas) {
        self.quiver_parts(c, true);
    }

    fn quiver_parts(&self, c: &mut Canvas, with_strap: bool) {
        let main = self.who.wardrobe.main_hand();
        if !main.is_some_and(|t| held::carry(t.kind()) == Carry::Bow) {
            return;
        }
        let leather = Ink::flat((Ramp::Wood, 3));
        let (high, low) = (self.shoulder_y + 1.5, self.hip_y + 11.0 * self.scale);
        // In the character's space: its foot, its mouth, the way it
        // points and the way across its mouth.
        let on_back = |x: f32, h: f32| [x, h, self.back(h) - 2.4];
        let (foot, mouth) = (on_back(-5.5, low), on_back(8.5, high));
        let way = unit(sub(mouth, foot));
        let across = unit(cross(way, [0.0, 0.0, 1.0]));
        let along = |t: f32| self.f.point(mix(foot, mouth, t));
        c.capsule3(along(0.0), along(1.0), (2.3, 2.8), &leather);
        // Its bound foot and the collar of its mouth.
        c.capsule3(along(0.04), along(0.12), (2.7, 2.7), &leather.lit(-1.5));
        c.capsule3(along(0.86), along(0.95), (3.2, 3.3), &leather.lit(1.5));
        let shaft = Ink::flat((Ramp::Lime, 5));
        let feathers = [(Ramp::Stone, 7), (Ramp::Ruby, 5), (Ramp::Lime, 7)];
        for (k, feather) in feathers.into_iter().enumerate() {
            let fan = (k as f32 - 1.0) * 1.7;
            let up = |far: f32, spread: f32| {
                let off = add(mul(way, far), mul(across, fan * spread));
                self.f
                    .point(add(add(mouth, off), [0.0, 0.0, -0.4 * k as f32]))
            };
            let nock = if k == 1 { 8.4 } else { 7.4 };
            c.line3(up(-3.0, 0.5), up(nock, 1.0), &shaft);
            c.capsule3(
                up(3.0, 0.9),
                up(6.6, 1.0),
                (1.25, 1.25),
                &Ink::flat(feather),
            );
        }
        if !with_strap {
            return;
        }
        // The strap: over the right shoulder from the quiver's upper
        // collar, across the chest, and round the left flank back to the
        // quiver's lower bound foot.
        let strap = leather.lit(-1.0);
        let (top, bottom) = self.trunk();
        let (side, _) = self.flank(((top - low) / (top - bottom)).clamp(0.0, 1.0));
        let over_pos = |t: f32| {
            let (x, h) = (lerp(7.5, -0.9 * side, t), lerp(high - 2.0, low + 1.0, t));
            [x, h, self.chest(x, h) + 0.5]
        };
        let over = |t: f32| self.f.point(over_pos(t));
        for k in 0..10 {
            let (a, b) = (over(k as f32 / 10.0), over((k + 1) as f32 / 10.0));
            c.capsule3(a, b, (1.0, 1.0), &strap);
        }
        let front_top = over_pos(0.0);
        let crest_y = self.shoulder_y
            + if self.who.wardrobe.cloak().is_some() {
                3.8
            } else {
                2.2
            };
        let shoulder_crest = [8.0, crest_y, (front_top[2] + self.back(high)) * 0.5];
        let back_top = mix(foot, mouth, 0.88);
        c.capsule3(
            self.f.point(front_top),
            self.f.point(shoulder_crest),
            (1.0, 1.0),
            &strap,
        );
        c.capsule3(
            self.f.point(shoulder_crest),
            self.f.point(back_top),
            (1.0, 1.0),
            &strap,
        );
        // Wrap around the outer worn left flank (clearing armour and cloak)
        // in a curved arc so no chord cuts through a full fur cloak.
        let front_bot = over_pos(1.0);
        let back_bot = mix(foot, mouth, 0.14);
        let outer = self.worn_side(low + 0.5) + 1.2;
        let z_mid = (front_bot[2] + back_bot[2]) * 0.5;
        let z_half = (front_bot[2] - back_bot[2]).abs() * 0.5 + 1.0;
        let arc = [
            front_bot,
            [-outer * 0.88, low + 0.75, z_mid + z_half * 0.65],
            [-outer, low + 0.5, z_mid],
            [-outer * 0.88, low + 0.25, z_mid - z_half * 0.65],
            back_bot,
        ];
        for seg in arc.windows(2) {
            if let [a, b] = *seg {
                c.capsule3(self.f.point(a), self.f.point(b), (1.0, 1.0), &strap);
            }
        }
    }

    /// A hood's cowl on the shoulders, open at the throat `open` of the
    /// way round to each side.
    fn cowl(&self, c: &mut Canvas, ink: Ink, open: f32) {
        let [_, ry, _] = self.radii;
        let (wide, front, back) = self.reach();
        c.lathe3(
            &self.head,
            (-ry * 0.75, -ry - 8.8),
            true,
            |level| Section {
                x: 0.0,
                z: -0.6,
                a: lerp(wide + 3.2, self.front_half * 0.95 + 2.0, level.t),
                b: lerp(front.max(back) + 3.2, self.depth_half + 3.8, level.t),
                slope: 0.4,
            },
            |hit| {
                let throat = hit.uz > 0.3 && hit.ux.abs() < open && hit.t < open + 0.03;
                if throat {
                    return None;
                }
                let edge = hit.t > 0.86;
                let cloth = ink.lit(if edge { -1.0 } else { 0.0 });
                Some(Skin::fold(cloth, hit.ux.atan2(hit.uz) * 6.0, 0.5 * hit.t))
            },
        );
    }

    /// A hood pushed back off the head: its cowl on the shoulders, open
    /// wide at the throat; its edge rolled behind the neck and the jaw;
    /// and the hood itself hanging in folds behind the neck, down to
    /// the point of it between the shoulders. All of the face, the hair
    /// and the ears is bare.
    fn hood_back(&self, c: &mut Canvas, ink: Ink) {
        let [_, ry, _] = self.radii;
        let (wide, front, back) = self.reach();
        self.cowl(c, ink, 0.6);
        c.lathe3(
            &self.head,
            (-ry * 0.58, -ry),
            true,
            |level| Section {
                x: 0.0,
                z: -0.6,
                a: wide + 4.6,
                b: front.max(back) + 4.6,
                slope: lerp(0.6, -0.6, level.t),
            },
            |hit| {
                let rolled = if hit.t < 0.5 { 1.0 } else { -1.5 };
                (hit.uz < 0.2).then(|| ink.lit(rolled).into())
            },
        );
        c.lathe3(
            &self.head,
            (-ry * 0.3, -ry - 9.4),
            false,
            |level| {
                let full = (level.t * std::f32::consts::PI).sin().max(0.0).powf(0.7);
                let b = 1.6 + 4.0 * full;
                Section {
                    x: 0.0,
                    z: -(back + 0.6) - b * 0.2,
                    a: wide * 0.85 * (0.3 + 0.7 * full),
                    b,
                    slope: lerp(0.7, -0.7, level.t),
                }
            },
            |hit| {
                // The seam down the middle of it, and its point.
                let seam = hit.uz < 0.0 && hit.ux.abs() < 0.08;
                let cloth = ink.lit(match hit.t {
                    _ if seam => -1.5,
                    t if t > 0.88 => -1.0,
                    _ => 0.0,
                });
                Some(Skin::fold(cloth, hit.ux.atan2(hit.uz) * 4.0, 0.9 * hit.t))
            },
        );
    }

    fn headgear(&self, c: &mut Canvas) {
        let Some(worn) = self.who.wardrobe.head() else {
            return;
        };
        let ink = Ink::of(worn.body());
        let [_, ry, _] = self.radii;
        let line = self.eye_line;
        let (wide, front, back) = self.reach();
        // Where a cap sits: over the brows, on every skull.
        let cap = (line + 4.27) / ry;
        // A ring round the head's level at `h`, `grow` texels off it.
        let ring = |h: f32, grow: f32, slope: f32| {
            let level = self.level(h);
            move |_: Level| Section {
                a: level.a + grow,
                b: level.b + grow,
                slope,
                ..level
            }
        };
        match worn.kind() {
            GarmentKind::Hood if self.who.wardrobe.hood_down() => self.hood_back(c, ink),
            GarmentKind::Hood => {
                // All of the head but the face, the cloth round the face
                // in the hood's own shadow and its edge turned back; a
                // seam over the crown; and a cowl on the shoulders.
                self.shell(c, 3.0, &|[x, y, z], _| {
                    let y = y - line / ry;
                    let from_face = (x / 0.92).powi(2) + ((y + 0.08) / 0.74).powi(2);
                    match from_face {
                        _ if z <= 0.0 && x.abs() < 0.05 => Some(ink.lit(-1.0)),
                        _ if z <= 0.0 => Some(ink),
                        d if d < 1.0 => None,
                        d if d < 1.22 => Some(ink.lit(1.0)),
                        d if d < 1.6 => Some(ink.lit(-2.0)),
                        _ if x.abs() < 0.05 => Some(ink.lit(-1.0)),
                        _ => Some(ink),
                    }
                });
                self.cowl(c, ink, 0.42);
            }
            GarmentKind::FurCap => {
                self.shell(c, 2.4, &|[_, y, _], _| (y > cap).then_some(ink));
                self.shell(c, 4.0, &|[_, y, _], hit| {
                    let ragged = chance(5, from_middle(hit.x)) * 0.12;
                    (cap - 0.07 - ragged..cap + 0.23 + ragged * 0.5)
                        .contains(&y)
                        .then_some(ink.lit(1.5))
                });
            }
            GarmentKind::KettleHelm => {
                // A skull of two halves joined by a comb, over a brim
                // riveted on.
                self.shell(c, 1.8, &|[x, y, z], hit| {
                    let glint = y > 0.8 && x > 0.1 && z > 0.0;
                    let comb = x.abs() < 0.07;
                    let band = (cap - 0.01..cap + 0.09).contains(&y);
                    let rivet = band && from_middle(hit.x) % 3 == 1;
                    (y > cap - 0.01).then_some(if rivet {
                        ink.lit(2.0).plain().shiny(1.0)
                    } else if band {
                        ink.lit(-1.0)
                    } else if glint {
                        ink.lit(2.0).shiny(1.0)
                    } else if comb {
                        ink.lit(1.0)
                    } else {
                        ink
                    })
                });
                let brim = ring(line + 4.0, 7.07, 0.5);
                c.lathe3(&self.head, (line + 8.0, line + 4.0), false, brim, |hit| {
                    let shade = match hit.t {
                        t if t < 0.34 => 0.0,
                        t if t < 0.67 => -1.0,
                        _ => 1.0,
                    };
                    Some(ink.lit(shade).into())
                });
            }
            GarmentKind::GreatHelm => {
                let slit = Ink::flat((Ramp::Stone, 0));
                let brass = ink.lit(1.5).plain();
                // A drum round all of the head: clear of the widest
                // skull, the heaviest brow and jaw before, and the back.
                let (front, back) = (front + 3.33, back + 3.33);
                c.lathe3(
                    &self.head,
                    (ry + 2.8, -ry - 2.4),
                    false,
                    |level| {
                        let crown = lerp(0.82, 1.0, level.t / 0.12);
                        Section {
                            x: 0.0,
                            z: (front - back) / 2.0,
                            a: (wide + 3.33) * crown,
                            b: (front + back) / 2.0 * crown,
                            slope: if level.t < 0.12 { 0.6 } else { 0.0 },
                        }
                    },
                    |hit| {
                        let front = hit.uz > 0.25;
                        let side = hit.ux.abs();
                        let h = hit.h - line;
                        // The breaths: holes in the face under the slit.
                        let breath = front
                            && (0.14..0.6).contains(&side)
                            && (-9.33..-2.67).contains(&h)
                            && hit.y.rem_euclid(2) == 0
                            && from_middle(hit.x) % 2 == 1;
                        let ink = match h {
                            // The slit the wearer sees through, and the
                            // bar over and under it.
                            h if front && (0.0..2.0).contains(&h) => slit,
                            h if front
                                && ((2.0..3.33).contains(&h) || (-1.33..0.0).contains(&h)) =>
                            {
                                brass
                            }
                            _ if breath => slit,
                            // The bar down the face.
                            h if front && h < 0.0 && side < 0.1 => brass,
                            _ if hit.t < 0.12 => ink.lit(1.0),
                            _ if hit.t > 0.94 => ink.lit(-1.0),
                            _ => ink,
                        };
                        Some(ink.into())
                    },
                );
            }
            GarmentKind::Crown => {
                let gold = ink.shiny(1.0);
                // A ring clear of what it sits on at every one of its
                // rows: the hair, or a bald head's skull; and before and
                // behind, a crest of hair that stands up through it. Its
                // metal is over the hair from every side, on every skull.
                let (top, bottom) = (ry + 3.6, ry - 4.0);
                let lies = self.hair_off();
                let stands = if self.crested() { CREST } else { lies };
                let reach = |under: f32| {
                    let levels = (0..=8).map(|k| {
                        let h = lerp(bottom, top, k as f32 / 8.0);
                        self.head_section(h / (ry + under), under)
                    });
                    levels.fold((0.0, 0.0, 0.0), |(a, f, b): (f32, f32, f32), l| {
                        (a.max(l.a), f.max(l.z + l.b), b.max(l.b - l.z))
                    })
                };
                let (a, _, _) = reach(lies);
                let (_, front, back) = reach(stands);
                let band = Section {
                    x: 0.0,
                    z: (front - back) / 2.0,
                    a: a + 0.8,
                    b: (front + back) / 2.0 + 0.8,
                    slope: 0.0,
                };
                c.lathe3(
                    &self.head,
                    (top, bottom),
                    true,
                    |_| band,
                    |hit| {
                        let jewel = hit.uz > 0.8 && hit.ux.abs() < 0.2 && hit.t > 0.55;
                        let gem = hit.t > 0.6 && hit.t < 0.85 && from_middle(hit.x) % 4 == 3;
                        let ink = match hit.t {
                            // Its points: two texels of every four.
                            t if t < 0.4 && from_middle(hit.x) % 4 >= 2 => return None,
                            t if t < 0.4 => gold.lit(1.0),
                            _ if jewel => Ink::flat((Ramp::Ruby, 5)).shiny(1.0),
                            _ if gem => Ink::flat((Ramp::Blue, 5)).shiny(1.0),
                            t if t > 0.86 => gold.lit(-1.0),
                            _ => gold,
                        };
                        Some(ink.into())
                    },
                );
            }
            _ => self.shell(c, 1.8, &|[_, y, _], _| (y > cap).then_some(ink)),
        }
    }

    // ---- arms and hands ----

    /// An arm from its shoulder to where `hold` puts its hand.
    fn arm(&self, side: f32, hold: Hold, tool: Option<&'a CraftedTool>, bow: Bow) -> Arm<'a> {
        let shoulder = self.shoulder(side);
        let (elbow, wrist) = reach(shoulder, hold.target, self.bones(), hold.pole);
        Arm {
            shoulder,
            elbow,
            wrist,
            hand: add(wrist, mul(unit(sub(wrist, elbow)), 2.6)),
            along: hold.along,
            edge: hold.edge,
            out: hold.out,
            tool,
            bow,
            slid: 0.0,
        }
    }

    /// The arm of `side` holding its thing as `hold` says, and the place
    /// on that thing for the other hand: `on` gives, for the arm, the two
    /// ends of the length the other hand may be on, the end it would
    /// rather be at first. When the other arm is too short to reach any
    /// of that length, the thing is brought toward the other shoulder,
    /// in the hand that holds it, until it does: a hand is never left
    /// short of what it is said to hold.
    fn met(
        &self,
        side: f32,
        mut hold: Hold,
        (tool, bow): (Option<&'a CraftedTool>, Bow),
        on: impl Fn(&Arm) -> (V3, V3),
    ) -> (Arm<'a>, V3) {
        let other = self.shoulder(-side);
        let (l1, l2) = self.bones();
        let far = l1 + l2 - SHORT;
        let mut arm = self.arm(side, hold, tool, bow);
        // The arm that holds it follows its hand's place nearly texel
        // for texel, so this is done in two or three goes.
        for _ in 0..12 {
            let (from, to) = on(&arm);
            if let Some(place) = nearest_within(other, far, from, to) {
                return (arm, place);
            }
            let near = nearest_on(other, from, to);
            let way = sub(other, near);
            let off = dot(way, way).sqrt();
            hold.target = add(hold.target, mul(way, (off - far + 0.4) / off.max(1e-3)));
            arm = self.arm(side, hold, tool, bow);
        }
        let (from, to) = on(&arm);
        (arm, nearest_on(other, from, to))
    }

    /// The two arms, with whatever they hold inside the picture. A long
    /// thing held level can reach past the side of so narrow a picture.
    /// Where what a hand holds would be off an edge as this side sees
    /// it, a pole is first held further up its haft, as far as the haft
    /// has room for both hands; and for what is still off, or has no
    /// haft to slide, that hand is moved across the picture by as much,
    /// its thing and the arm (and the other hand on the thing) with it.
    /// So nothing held is cut off, from any side, in any pose.
    fn fitted(&self) -> [Arm<'a>; 2] {
        let [w, h] = SPRITE_SIZE.map(|v| v as i32);
        let mut nudge = [[0.0; 3]; 2];
        let mut slid = [0.0; 2];
        let mut arms = self.arms(nudge);
        // A hand follows its nudge unless the arm is at its full
        // stretch: then it is asked again.
        for _ in 0..10 {
            let mut fits = true;
            let fit = arms.iter().zip(&mut nudge).zip(&mut slid);
            for ((arm, nudge), slid) in fit {
                let mut alone = Canvas::new(0, 0);
                self.thing(&mut alone, arm);
                let Some([left, top, right, bottom]) = alone.extent() else {
                    continue;
                };
                let across = (MARGIN - left).max(0) - (right - (w - MARGIN)).max(0);
                let down = (MARGIN - top).max(0) - (bottom - (h - MARGIN)).max(0);
                if (across, down) == (0, 0) {
                    continue;
                }
                fits = false;
                let (across, down) = (across as f32, down as f32);
                // A pole that lies along the way it is off by is slid.
                let [ax, ay, _] = self.f.turn(arm.along);
                let slide = if across != 0.0 && ax.abs() >= 0.5 {
                    -across / ax
                } else if across == 0.0 && ay.abs() >= 0.5 {
                    -down / ay
                } else {
                    0.0
                };
                if let Some((least, most)) = arm.tool.and_then(|t| held::haft(t.kind())) {
                    let wanted = (*slid + slide).clamp(least * TOOL, most * TOOL);
                    if (wanted - *slid).abs() > 0.01 {
                        *slid = wanted;
                        continue;
                    }
                }
                // Across and down the picture, as ways in the
                // character's space ([`Frame::turn`]).
                let way = [-across * self.f.cos, -down, across * self.f.sin];
                *nudge = add(*nudge, way);
            }
            if fits {
                break;
            }
            arms = self.arms(nudge);
            for (arm, slid) in arms.iter_mut().zip(slid) {
                arm.slid = slid;
            }
        }
        arms
    }

    /// Where an arm joins the body: on the spine's line wherever the
    /// posture has it, rolled forward or drawn back as the posture does.
    fn shoulder(&self, side: f32) -> V3 {
        let high = self.shoulder_y - 4.6;
        let forward = self.spine(high) + self.stance.roll;
        [side * (self.front_half - 0.4), high, forward]
    }

    /// The upper arm's length and the forearm's.
    fn bones(&self) -> (f32, f32) {
        (16.8 * self.scale, 15.6 * self.scale)
    }

    /// Where a hand is from its shoulder (out to its side, up, forward)
    /// with what it holds leaning `tilt` degrees forward from upright.
    fn hold(&self, side: f32, [out, up, forward]: V3, tilt: f32, shield: bool) -> Hold {
        let target = add(self.shoulder(side), [side * out, up, forward]);
        // What is held points up, leaning forward; its edge is forward of
        // it and a little out, so that no side sees it edge on.
        let (ts, tc) = tilt.to_radians().sin_cos();
        let along = unit([side * 0.08, tc, ts]);
        let (edge, out) = if shield {
            let out = unit([side * 0.45, 0.0, 0.9]);
            (unit(cross(along, out)), out)
        } else {
            let lean = [side * 0.38, -ts * 0.92, tc * 0.92];
            let edge = unit(sub(lean, mul(along, dot(lean, along))));
            (edge, unit(cross(along, edge)))
        };
        Hold {
            target,
            pole: [side * 0.6, -0.2, -1.0],
            along,
            edge,
            out,
        }
    }

    /// A hand that carries `tool` at rest, or swings empty.
    fn carried(&self, side: f32, tool: Option<&CraftedTool>) -> Hold {
        let (l1, l2) = self.bones();
        let far = l1 + l2;
        let carry = tool.map(|t| held::carry(t.kind()));
        let (offset, tilt): (V3, f32) = match carry {
            Some(Carry::Hilt) => ([3.0, -0.8 * far, 8.0], 22.0),
            Some(Carry::Pole) => ([4.8, -0.68 * far, 9.0], 4.0),
            Some(Carry::Bow) => ([3.0, -0.7 * far, 11.0], 0.0),
            Some(Carry::Shield) => ([1.6, -0.62 * far, 11.0], 0.0),
            Some(Carry::Hung) => ([4.4, -0.76 * far, 9.0], 0.0),
            None => {
                // An empty hand swings against its leg as the figure
                // walks.
                let swing = match (self.pose, side > 0.0) {
                    (Pose::Walk(0), true) | (Pose::Walk(2), false) => -1.0,
                    (Pose::Walk(0), false) | (Pose::Walk(2), true) => 1.0,
                    _ => 0.0,
                };
                // It hangs clear of the hips, however full they are.
                let out = (self.hips + 4.8 - (self.front_half - 0.4)).max(1.8);
                ([out, -0.97 * far, 1.6 + swing * 10.0], 0.0)
            }
        };
        self.hold(side, offset, tilt, carry == Some(Carry::Shield))
    }

    /// The two arms, the right and then the left. The main hand is the
    /// right: it holds its thing and uses it, and the left holds the off
    /// hand's. What takes both hands has both on it while it is used; a
    /// bow is held out in the left, and the right draws its string.
    ///
    /// `nudge` moves the right hand's place and the left's, each with
    /// what it holds ([`Figure::fitted`]).
    fn arms(&self, [nudge_right, nudge_left]: [V3; 2]) -> [Arm<'a>; 2] {
        let nudged = |hold: Hold, by: V3| Hold {
            target: add(hold.target, by),
            ..hold
        };
        let w = &self.who.wardrobe;
        let (main, off) = (w.main_hand(), w.off_hand());
        let moment = match self.pose {
            Pose::Use(n) => Some(usize::from(n.min(2))),
            _ => None,
        };
        let (l1, l2) = self.bones();
        let far = l1 + l2;
        if let Some(bow) = main.filter(|t| held::carry(t.kind()) == Carry::Bow) {
            let Some(moment) = moment else {
                let right = self.arm(1.0, self.carried(1.0, None), None, Bow::SLACK);
                let carried = nudged(self.carried(-1.0, Some(bow)), nudge_left);
                return [right, self.arm(-1.0, carried, Some(bow), Bow::SLACK)];
            };
            // Nocking with the bow half raised; at full draw; let go.
            let (raised, pull, arrow) = [(0.55, 0.22, true), (0.8, 1.0, true), (0.8, 0.0, false)]
                .get(moment)
                .copied()
                .unwrap_or((0.8, 0.0, false));
            let bent = Bow {
                pull,
                draw: DRAW,
                arrow,
            };
            // The stave upright, the arrow's way forward and across the
            // body from the right hand's side.
            let along = unit([-0.05, 1.0, 0.0]);
            let aim = [-0.6, 0.0, 0.8];
            let edge = unit(sub(aim, mul(along, dot(aim, along))));
            let reach = add([-2.67, 10.0 * raised, far * raised], nudge_left);
            let grip = Hold {
                target: add(self.shoulder(-1.0), reach),
                pole: [-0.8, -0.6, -0.4],
                along,
                edge,
                out: unit(cross(along, edge)),
            };
            // The right hand is on the string; having let go, where the
            // string was at full draw, and a little back.
            let at_full = Bow { pull: 1.0, ..bent };
            let (string, back) = match arrow {
                true => (bent.nock(), [0.0; 3]),
                false => (at_full.nock(), LET_GO),
            };
            let (left, nock) = self.met(-1.0, grip, (Some(bow), bent), |left| {
                let nock = add(left.hand, add(mul(edge, string * TOOL), back));
                (nock, nock)
            });
            let fingers = Hold {
                target: nock,
                pole: [1.0, 0.5, -0.5],
                ..grip
            };
            return [self.arm(1.0, fingers, None, Bow::SLACK), left];
        }
        let both = main.is_some_and(|t| t.kind().two_handed());
        let carry = main.map(|t| held::carry(t.kind()));
        let right = match moment {
            Some(moment) => {
                let action = main.map(|t| t.kind().action());
                // Forward, down and the lean, at each moment of the use.
                let moves: [(f32, f32, f32); 3] = match action {
                    Some(ActionKind::Chop | ActionKind::Bash) => {
                        [(-1.0, -4.0, -35.0), (3.0, 2.0, 70.0), (3.0, 6.0, 115.0)]
                    }
                    Some(ActionKind::Slash) => {
                        [(-2.0, 1.0, -60.0), (2.0, 2.0, 60.0), (4.0, 4.0, 120.0)]
                    }
                    Some(ActionKind::Thrust) => {
                        [(-2.0, 3.0, 88.0), (2.0, 3.0, 90.0), (5.0, 3.0, 90.0)]
                    }
                    Some(ActionKind::Till) => {
                        [(-1.0, 2.0, 60.0), (2.0, 5.0, 120.0), (2.0, 7.0, 140.0)]
                    }
                    Some(ActionKind::PickLock) => {
                        [(3.0, 4.0, 80.0), (4.0, 4.0, 95.0), (4.0, 4.0, 70.0)]
                    }
                    Some(ActionKind::Block) => [(2.0, 3.0, 0.0), (3.0, 2.0, 0.0), (3.0, 2.0, 0.0)],
                    Some(ActionKind::HoldLight) => {
                        [(1.0, 0.0, 0.0), (2.0, -3.0, 0.0), (2.0, -4.0, 0.0)]
                    }
                    Some(ActionKind::DrawBow) | None => {
                        [(-1.0, 2.0, 0.0), (3.0, 1.0, 0.0), (4.0, 2.0, 0.0)]
                    }
                };
                let (forward, down, tilt) = moves.get(moment).copied().unwrap_or((0.0, 8.0, 0.0));
                // With both hands on it, it is swung before the body's
                // middle.
                let out = if both { -3.2 } else { 3.0 };
                let offset = [out, -down * 3.0, 9.0 + forward * 3.0];
                self.hold(1.0, offset, tilt, carry == Some(Carry::Shield))
            }
            None => self.carried(1.0, main),
        };
        let right = nudged(right, nudge_right);
        let (right, left) = match (both, moment) {
            // The other hand is on the haft: behind the main hand on a
            // hilt, before it on a pole, a fist's width off or more.
            (true, Some(_)) => {
                let (best, least) = if carry == Some(Carry::Pole) {
                    (8.67, 4.8)
                } else {
                    (-6.93, -4.8)
                };
                let (right, place) = self.met(1.0, right, (main, Bow::SLACK), |right| {
                    let at = |slide: f32| add(right.hand, mul(right.along, slide));
                    (at(best), at(least))
                });
                let left = Hold {
                    target: place,
                    pole: [-0.8, -0.4, -0.6],
                    along: right.along,
                    edge: right.edge,
                    out: right.out,
                };
                (right, left)
            }
            _ => (
                self.arm(1.0, right, main, Bow::SLACK),
                nudged(self.carried(-1.0, off), nudge_left),
            ),
        };
        [right, self.arm(-1.0, left, off, Bow::SLACK)]
    }

    /// An arm in its sleeve: a ball at the shoulder, the elbow and the
    /// wrist, and a limb between each two.
    fn limb(&self, c: &mut Canvas, arm: &Arm) {
        let w = &self.who.wardrobe;
        let tunic = Self::ink_of(w.tunic());
        let sleeve = tunic.unwrap_or(self.skin);
        // A robe's sleeve is wide at the wrist.
        let bell = match w.tunic().map(|t| t.kind()) {
            Some(GarmentKind::Robe) => 1.73,
            _ => 0.0,
        };
        let (thick, thin) = (0.6 * self.build, 0.29 * self.build);
        let sleeve_width = if self.anime {
            0.82 + 0.14 * self.build
        } else {
            1.0
        };
        let (top, mid, end) = (
            (4.2 + thick) * sleeve_width,
            (3.73 + thin) * sleeve_width + bell * 0.4,
            (3.0 + thin) * sleeve_width + bell,
        );
        self.joint(c, arm.shoulder, top + 0.53, &sleeve);
        self.bone(c, arm.shoulder, arm.elbow, (top, mid), &sleeve);
        self.joint(c, arm.elbow, mid, &sleeve);
        self.bone(c, arm.elbow, arm.wrist, (mid, end), &sleeve);
        self.joint(c, arm.wrist, end - bell, &sleeve);
        let upper = |t: f32| mix(arm.shoulder, arm.elbow, t);
        let along = |t: f32| mix(arm.elbow, arm.wrist, t);
        if tunic.is_some() {
            // The seam at the shoulder, the crease at the elbow, and the
            // cuff: a darker band where the sleeve ends, its edge lit.
            let dark = sleeve.lit(-1.0).plain();
            self.bone(c, upper(0.1), upper(0.16), (top + 0.4, top + 0.33), &dark);
            self.bone(c, upper(0.96), along(0.04), (mid + 0.27, mid + 0.27), &dark);
            let cuff = sleeve.lit(-1.5).plain();
            self.bone(c, along(0.82), arm.wrist, (end + 0.8, end + 0.8), &cuff);
            let edge = sleeve.lit(1.0).plain();
            self.bone(c, along(0.8), along(0.84), (end + 1.0, end + 1.0), &edge);
        }
        if let Some(glove) = Self::ink_of(w.gloves()) {
            // A glove's gauntlet over the forearm (and over a wide
            // sleeve's end), its edge turned back.
            let end = end - bell * 0.6;
            self.bone(c, along(0.62), arm.wrist, (end + 1.07, end + 1.0), &glove);
            let edge = glove.lit(1.0).plain();
            self.bone(c, along(0.54), along(0.64), (end + 1.8, end + 1.8), &edge);
        }
    }

    /// A hand, gloved or bare, at its wrist.
    fn fist(&self, c: &mut Canvas, arm: &Arm) {
        let w = &self.who.wardrobe;
        let glove = Self::ink_of(w.gloves()).unwrap_or(self.skin);
        let size = if self.anime { 0.84 } else { 1.0 };
        c.sphere3(self.f.point(arm.hand), mul([3.6, 4.0, 3.6], size), &glove);
        // The knuckles, past the palm.
        let reach = unit(sub(arm.hand, arm.wrist));
        let knuckles = add(arm.hand, mul(reach, 2.27));
        c.sphere3(self.f.point(knuckles), [2.93 * size; 3], &glove.lit(-1.0));
    }

    /// What a hand holds, by itself.
    fn thing(&self, c: &mut Canvas, arm: &Arm) {
        let Some(tool) = arm.tool else {
            return;
        };
        // A shield is on the arm, before the fist.
        let grip = if held::carry(tool.kind()) == Carry::Shield {
            add(arm.hand, add(mul(arm.out, 3.8), [0.0, -2.0, 0.0]))
        } else {
            arm.grip()
        };
        let axis = Axis {
            origin: self.f.point(grip),
            along: self.f.turn(arm.along),
            edge: self.f.turn(arm.edge),
            out: self.f.turn(arm.out),
            scale: TOOL,
            spin: (self.f.sin, self.f.cos),
        };
        held::draw(c, tool, axis, self.tick, arm.bow);
    }
}

/// A skull's radii (across, up, and front to back), and how far over the
/// head's middle the eye line is: under it, for a skull domed high over
/// the face. The line is a whole row, so every face has its eyes on the
/// grid.
fn head_radii(skull: Skull) -> (V3, f32) {
    match skull {
        Skull::Oval => ([9.33, 11.2, 10.53], 0.0),
        Skull::Narrow => ([8.0, 12.53, 10.13], 0.0),
        Skull::Broad => ([11.2, 11.07, 10.93], 0.0),
        Skull::Round => ([10.27, 10.53, 11.2], 0.0),
        Skull::Domed => ([9.47, 13.07, 11.33], -1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_anime_silhouette_is_built_into_the_skeleton() {
        for who in Character::presets() {
            let build = |model| Figure::new(&who, ViewDir::FRONT, Pose::Idle, 0, model);
            let classic = build(Model::Classic);
            let anime = build(Model::Anime);
            assert!(anime.hip_y > classic.hip_y);
            assert!(anime.shoulder_y - anime.hip_y < classic.shoulder_y - classic.hip_y);
            assert!(anime.waist < classic.waist && anime.front_half < classic.front_half);
            // Judge the head relative to the body, excluding hats and hair.
            let [rx, ry, _] = anime.radii;
            let height = GROUND - anime.head.origin.1 + ry;
            assert!(
                (4.3..=5.6).contains(&(height / (2.0 * ry))),
                "{}: height in heads {}",
                who.name,
                height / (2.0 * ry)
            );
            assert!(
                rx < 0.8 * anime.front_half,
                "{}: skull dominates shoulders",
                who.name
            );
        }
    }

    #[test]
    fn age_changes_the_face_even_without_a_beard() {
        let mut young = Character::bare("portrait");
        young.face.age = Age::Young;
        let mut old = young.clone();
        old.face.age = Age::Old;
        let build = |who| Figure::new(who, ViewDir::FRONT, Pose::Idle, 0, Model::Anime);
        let (a, b) = (build(&young), build(&old));
        assert!(a.open_eyes() && !b.open_eyes());
        assert!(b.eye_line > a.eye_line);
        let jaw = |f: &Figure<'_>| f.level(f.eye_line - 7.0).a / f.level(f.eye_line).a;
        assert!(jaw(&b) > jaw(&a));
        assert!(b.front(b.eye_line + 3.0) > a.front(a.eye_line + 3.0));
    }
}
