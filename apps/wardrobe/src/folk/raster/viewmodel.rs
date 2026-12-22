//! The first-person hands, 192 x 144: a picture as high as the view it
//! is laid over, so that whatever is raised has the whole height of the
//! view to be raised in. The right arm comes up from the picture's bottom
//! edge in the character's sleeve and glove, holding what the main hand
//! holds and moving it as its action goes; the left comes up beside it
//! when the off hand holds something, when the main hand's thing takes
//! both, or when a lock is being picked. A bow is held out in the left
//! hand and drawn with the right.
//!
//! All of it is solid and has depth, like the character's own sprite: the
//! palm is behind the haft and the fingers before it, and every arm runs
//! off the picture's bottom edge, so nothing floats. Nothing held is ever
//! on the picture's top, left or right edge: what would be is moved in
//! ([`paint`]).

use super::canvas::{Axis, Canvas, Ink, P, V3, add, cross, dot, mix, mul, sub, unit};
use super::held::{self, Bow, Carry};
use super::{FIRST_PERSON_SIZE, SpriteSurface};
use crate::folk::character::Character;
use crate::folk::item::{ActionKind, CraftedTool, ToolKind};
use crate::folk::palette::Ramp;
use std::f32::consts::TAU;

const W: f32 = FIRST_PERSON_SIZE[0] as f32;
const H: f32 = FIRST_PERSON_SIZE[1] as f32;
/// Texels to one of a held thing's units: a pickaxe's head is a third of
/// the picture across.
const SCALE: f32 = 8.0;
/// Texels to one of a bow's units, and how far its string is drawn.
const BOW_SCALE: f32 = 5.76;
const DRAW: f32 = 7.5;
/// How far the string is held back with an arrow on it and nothing aimed
/// at: the fingers keep it taut.
const READY: f32 = 0.14;
/// How many texels are kept clear between what is held and the
/// picture's top, left and right edges.
const MARGIN: i32 = 3;

/// Where a hand is and how it holds its thing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Grip {
    hand: P,
    /// Degrees clockwise from straight up.
    tilt: f32,
    /// How the thing lies in depth: 0 as it is carried, toward 1 tipped
    /// back to stand tall in the picture, toward -1 thrown forward into
    /// it, short to the eye.
    lean: f32,
}

impl Grip {
    const fn at(x: f32, y: f32, tilt: f32, lean: f32) -> Grip {
        Grip {
            hand: (x, y),
            tilt,
            lean,
        }
    }

    /// `t` of the way from this grip to `to`.
    fn toward(self, to: Grip, t: f32) -> Grip {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Grip {
            hand: (mix(self.hand.0, to.hand.0), mix(self.hand.1, to.hand.1)),
            tilt: mix(self.tilt, to.tilt),
            lean: mix(self.lean, to.lean),
        }
    }
}

/// How a move goes from its start to its end.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ease {
    /// Slow away and slow home: a wind-up, a recovery.
    Smooth,
    /// Slow away and fastest at the end: a blow.
    Snap,
    /// Fast away and slow home: a recoil, a thing raised.
    Out,
}

impl Ease {
    fn at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::Smooth => t * t * t * (t * (t * 6.0 - 15.0) + 10.0),
            Ease::Snap => t * t * t,
            Ease::Out => 1.0 - (1.0 - t) * (1.0 - t),
        }
    }
}

/// A moment of an action: by `until` (a phase) the hand is at `grip`,
/// having come there by `ease`.
type Key = (f32, Grip, Ease);

/// How a thing is held at rest.
fn rest(tool: Option<&CraftedTool>) -> Grip {
    match tool.map(|t| held::carry(t.kind())) {
        Some(Carry::Hilt) => Grip::at(140.0, 114.0, -12.0, 0.0),
        Some(Carry::Pole) => Grip::at(142.0, 116.0, -24.0, 0.0),
        Some(Carry::Bow) => Grip::at(115.0, 91.0, 0.0, 0.0),
        Some(Carry::Shield) => Grip::at(128.0, 114.0, 0.0, 0.0),
        Some(Carry::Hung) => Grip::at(136.0, 64.0, 0.0, 0.0),
        None => Grip::at(134.0, 110.0, 0.0, 0.0),
    }
}

/// An action's moments after rest: the wind-up, the blow, the hold as it
/// lands, and home again. A blow lands at half the phase.
fn moments(tool: Option<&CraftedTool>, home: Grip) -> [Key; 4] {
    // Wound up by 0.3, struck by 0.5, held to 0.6.
    let blow = |wind: Grip, strike: Grip, held: Grip| {
        [
            (0.3, wind, Ease::Smooth),
            (0.5, strike, Ease::Snap),
            (0.6, held, Ease::Out),
            (1.0, home, Ease::Smooth),
        ]
    };
    // Raised by 0.3, held up to 0.7.
    let raise = |up: Grip, held: Grip| {
        [
            (0.3, up, Ease::Out),
            (0.7, held, Ease::Smooth),
            (1.0, home, Ease::Smooth),
            (1.0, home, Ease::Smooth),
        ]
    };
    let Some(tool) = tool else {
        return blow(
            Grip::at(152.0, 126.0, 0.0, 0.0),
            Grip::at(108.0, 94.0, 0.0, 0.0),
            Grip::at(111.0, 97.0, 0.0, 0.0),
        );
    };
    match tool.kind().action() {
        // Up over the shoulder, tall in the picture, then down and away
        // into its middle.
        ActionKind::Chop | ActionKind::Bash => blow(
            Grip::at(128.0, 98.0, 12.0, 0.55),
            Grip::at(118.0, 112.0, -55.0, -0.5),
            Grip::at(120.0, 114.0, -50.0, -0.45),
        ),
        // From the right across to the left.
        ActionKind::Slash => blow(
            Grip::at(140.0, 104.0, 30.0, 0.15),
            Grip::at(96.0, 112.0, -72.0, -0.25),
            Grip::at(100.0, 113.0, -68.0, -0.22),
        ),
        // Drawn back to the hip, then straight in at the view's middle.
        ActionKind::Thrust => blow(
            Grip::at(150.0, 122.0, -28.0, 0.3),
            Grip::at(116.0, 96.0, -38.0, -0.7),
            Grip::at(119.0, 99.0, -37.0, -0.6),
        ),
        // Lifted, then down into the ground ahead.
        ActionKind::Till => blow(
            Grip::at(140.0, 98.0, -8.0, 0.5),
            Grip::at(124.0, 108.0, -66.0, -0.4),
            Grip::at(125.0, 107.0, -63.0, -0.36),
        ),
        // The two ends of the pick's rocking ([`grip`]).
        ActionKind::PickLock => blow(
            Grip::at(112.0, 104.0, -42.0, 0.0),
            Grip::at(112.0, 104.0, -18.0, 0.0),
            Grip::at(112.0, 104.0, -30.0, 0.0),
        ),
        ActionKind::Block => raise(
            Grip::at(110.0, 100.0, 0.0, 0.0),
            Grip::at(106.0, 96.0, 0.0, 0.0),
        ),
        ActionKind::HoldLight => match held::carry(tool.kind()) {
            Carry::Hung => raise(
                Grip::at(124.0, 50.0, 0.0, 0.0),
                Grip::at(121.0, 47.0, 0.0, 0.0),
            ),
            _ => raise(
                Grip::at(126.0, 100.0, -5.0, 0.1),
                Grip::at(123.0, 97.0, -3.0, 0.1),
            ),
        },
        // A bow is drawn by its own rule ([`archery`]).
        ActionKind::DrawBow => raise(home, home),
    }
}

/// The main hand's grip at `phase`.
fn grip(tool: Option<&CraftedTool>, phase: f32, active: bool) -> Grip {
    let home = rest(tool);
    if !active {
        // Breathing: the hand rises and falls, drifts a little and the
        // thing rocks in it, and all of it comes round with the phase.
        let turn = phase * TAU;
        return Grip {
            hand: (
                home.hand.0 + (turn * 2.0 + 0.7).sin() * 0.9,
                home.hand.1 + turn.sin() * 2.2,
            ),
            tilt: home.tilt + (turn + 0.9).sin() * 1.3,
            lean: home.lean,
        };
    }
    let keys = moments(tool, home);
    // A lock is worked at, not struck: the pick rocks all the while.
    if tool.is_some_and(|t| t.kind() == ToolKind::Lockpick) {
        let [(_, back, _), (_, blow, _), ..] = keys;
        let rock = (phase * TAU * 3.0).sin() * 0.5 + 0.5;
        let near = (phase * 4.0).min(1.0).min((1.0 - phase) * 4.0);
        let near = Ease::Smooth.at(near);
        return home.toward(back.toward(blow, rock), near);
    }
    let (mut from, mut since) = (home, 0.0);
    for (until, to, ease) in keys {
        if phase < until {
            let t = (phase - since) / (until - since).max(1e-3);
            return from.toward(to, ease.at(t));
        }
        (from, since) = (to, until);
    }
    home
}

/// What an arm wears.
#[derive(Clone, Copy)]
struct Dress {
    skin: Ink,
    sleeve: Option<Ink>,
    glove: Option<Ink>,
}

impl Dress {
    fn hand(&self) -> Ink {
        self.glove.unwrap_or(self.skin)
    }
}

pub(crate) fn draw(who: &Character, phase: f32, active: bool) -> SpriteSurface {
    paint(who, phase, active, true).surface
}

/// What the hands hold with no hands drawn: how much of the picture is
/// the thing itself.
#[cfg(test)]
pub(crate) fn things_alone(who: &Character, phase: f32, active: bool) -> SpriteSurface {
    paint(who, phase, active, false).surface
}

/// Where what the hands hold reaches, with no hands drawn and nothing
/// cut off by the picture's edges: `[left, top, right, bottom]`, the
/// last two one past the end.
#[cfg(test)]
pub(crate) fn things_extent(who: &Character, phase: f32, active: bool) -> Option<[i32; 4]> {
    paint(who, phase, active, false).extent()
}

/// How many arms the picture has in it.
#[cfg(test)]
pub(crate) fn arms_in(who: &Character, phase: f32, active: bool) -> usize {
    let [w, h] = FIRST_PERSON_SIZE;
    compose(
        &mut Canvas::new(w, h),
        who,
        (phase, active),
        true,
        (0.0, 0.0),
    )
}

/// The picture: what is held is drawn once by itself to see where it
/// reaches, and then everything is drawn moved by however far that was
/// past an edge. So a blade raised too high is lower, with the hands that
/// hold it, and is never cut off by the top of the view or by the
/// picture's sides part way across it.
///
/// Where it reaches is everything it asked the canvas for
/// ([`Canvas::extent`]), not what the canvas kept: what is off the
/// picture is not in the picture to be measured.
fn paint(who: &Character, phase: f32, active: bool, hands: bool) -> Canvas {
    let phase = if phase.is_finite() {
        phase.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let [w, h] = FIRST_PERSON_SIZE;
    let alone = |shift: P| {
        let mut c = Canvas::new(w, h);
        compose(&mut c, who, (phase, active), false, shift);
        c
    };
    let mut shift = (0.0, 0.0);
    let mut things = alone(shift);
    // Once is enough for what moves with the hands; an arrow on its way
    // from the quiver moves by less, and is looked at again.
    for _ in 0..4 {
        let Some([left, top, right, _]) = things.extent() else {
            break;
        };
        let across = (MARGIN - left).max(0) - (right - (w as i32 - MARGIN)).max(0);
        let down = (MARGIN - top).max(0);
        if (across, down) == (0, 0) {
            break;
        }
        shift = (shift.0 + across as f32, shift.1 + down as f32);
        things = alone(shift);
    }
    if !hands {
        return things;
    }
    let mut c = Canvas::new(w, h);
    compose(&mut c, who, (phase, active), hands, shift);
    c
}

/// Everything in the picture, every hand `shift` texels from where its
/// action puts it. Says how many arms were drawn.
fn compose(
    c: &mut Canvas,
    who: &Character,
    (phase, active): (f32, bool),
    hands: bool,
    shift: P,
) -> usize {
    let wardrobe = &who.wardrobe;
    let dress = Dress {
        skin: Ink::flat(who.skin.ink()),
        sleeve: wardrobe.tunic().map(|g| Ink::of(g.body())),
        glove: wardrobe.gloves().map(|g| Ink::of(g.body())),
    };
    let tick = (phase * 16.0) as u8;
    let (main, off) = (wardrobe.main_hand(), wardrobe.off_hand());
    let moved = |(x, y): P| (x + shift.0, y + shift.1);
    if let Some(bow) = main.filter(|t| held::carry(t.kind()) == Carry::Bow) {
        archery(c, bow, (phase, active), &dress, hands, shift);
        return if hands { 2 } else { 0 };
    }
    let mut arms = 0;
    let picking = main.is_some_and(|t| t.kind() == ToolKind::Lockpick);
    let sway = if active {
        0.0
    } else {
        (phase * TAU + 1.0).sin() * 2.0
    };
    if let Some(tool) = off {
        let (hand, tilt): (P, f32) = match held::carry(tool.kind()) {
            Carry::Shield => ((58.0, 114.0 + sway), 0.0),
            Carry::Hung => ((56.0, 64.0 + sway), 0.0),
            _ => ((54.0, 114.0 + sway), 12.0),
        };
        let held = Held {
            tool,
            grip: Grip {
                hand: moved(hand),
                tilt,
                lean: 0.0,
            },
            side: 1.0,
        };
        if hands {
            arm(c, held.place(), (-1.0, 1.0), &dress);
            arms += 1;
        }
        held.draw(c, &dress, tick, hands);
    } else if picking && hands {
        arms += 1;
        // The other half of picking a lock: a bar that turns the plug.
        let (x, y) = moved((76.0, 108.0 + sway));
        arm(c, [x, y, 0.0], (-1.0, 1.0), &dress);
        let bar = Ink::flat((Ramp::Stone, 5)).shiny(0.9);
        let (elbow, tip) = ([x + 25.0, y - 19.0, -6.0], [x + 33.0, y - 16.0, -7.0]);
        c.capsule3([x, y, 0.0], elbow, (2.2, 1.9), &bar);
        c.capsule3(elbow, tip, (1.9, 1.6), &bar);
        fist(c, [x, y, 0.0], 52.0, 1.0, &dress.hand());
    }

    let mut grip = grip(main, phase, active);
    grip.hand = moved(grip.hand);
    let Some(tool) = main else {
        if hands {
            let at = [grip.hand.0, grip.hand.1, 0.0];
            arm(c, at, (1.0, 1.0), &dress);
            fist(c, at, -70.0, -1.0, &dress.hand());
            arms += 1;
        }
        return arms;
    };
    let held = Held {
        tool,
        grip,
        side: -1.0,
    };
    if hands {
        arm(c, held.place(), (1.0, 1.0), &dress);
        arms += 1;
        // What takes both hands has the left on it too: behind the right
        // on a hilt, further up a pole.
        if tool.kind().two_handed() {
            let down = match held::carry(tool.kind()) {
                Carry::Pole => 3.5,
                _ => -3.0,
            };
            let at = held.axis().at(down, 0.0);
            arm(c, at, (-1.0, 0.3), &dress);
            fist(c, at, grip.tilt, 1.0, &dress.hand());
            arms += 1;
        }
    }
    held.draw(c, &dress, tick, hands);
    arms
}

/// A thing in a hand: `side` is -1 in the right hand and 1 in the left.
#[derive(Clone, Copy)]
struct Held<'a> {
    tool: &'a CraftedTool,
    grip: Grip,
    side: f32,
}

impl Held<'_> {
    /// Where the hand is.
    fn place(&self) -> V3 {
        [self.grip.hand.0, self.grip.hand.1, 0.0]
    }

    /// The frame the thing is drawn in.
    fn axis(&self) -> Axis {
        let kind = self.tool.kind();
        let carry = held::carry(kind);
        let (hx, hy) = self.grip.hand;
        if carry == Carry::Shield {
            // A shield is on the arm, its face to the eye.
            return Axis {
                origin: [hx, hy - 9.0, 13.5],
                along: [0.0, -1.0, 0.0],
                edge: [1.0, 0.0, 0.0],
                out: [0.0, 0.0, 1.0],
                scale: SCALE * 0.86,
                spin: (0.0, 1.0),
            };
        }
        let turn = self.grip.tilt.to_radians();
        let (ux, uy) = (turn.sin(), -turn.cos());
        // A long thing points away into the picture: the longer it is,
        // the more of its length is depth; and the lean of the moment
        // tips it back or throws it forward.
        let carried = match carry {
            Carry::Hung => 1.0,
            _ => (7.5 / held::reach(kind)).clamp(0.45, 0.92),
        };
        let flat = (carried + 0.38 * self.grip.lean).clamp(0.26, 0.98);
        let along = [ux * flat, uy * flat, -(1.0 - flat * flat).sqrt()];
        let edge = [-uy * self.side, ux * self.side, 0.0];
        let [ox, oy, oz] = unit(cross(along, edge));
        let toward = if oz < 0.0 { -1.0 } else { 1.0 };
        // A lockpick is held by the end of its handle, in the fingertips.
        let back = match kind {
            ToolKind::Lockpick => 1.4 * SCALE,
            _ => 0.0,
        };
        Axis {
            origin: [hx + along[0] * back, hy + along[1] * back, 0.0],
            along,
            edge,
            out: [ox * toward, oy * toward, oz * toward],
            scale: SCALE,
            spin: (0.38, 0.92),
        }
    }

    /// The thing, and the hand closed on it: the palm behind, the fingers
    /// before (a shield hides them).
    fn draw(&self, c: &mut Canvas, dress: &Dress, tick: u8, hands: bool) {
        held::draw(c, self.tool, self.axis(), tick, Bow::SLACK);
        if !hands {
            return;
        }
        let glove = dress.hand();
        match held::carry(self.tool.kind()) {
            Carry::Shield => palm(c, self.place(), &glove),
            // The fist round a ring, level whichever way the lantern hangs.
            Carry::Hung => fist(c, self.place(), 90.0, self.side, &glove),
            _ => fist(c, self.place(), self.grip.tilt, self.side, &glove),
        }
    }
}

/// A bow in both hands. The left holds the stave out, left of the view's
/// middle; the right is on the string with an arrow nocked, keeping it
/// taut. Used, the string is drawn back and to the right to a V (to
/// 0.45), held at full draw (to 0.6) and let go: it springs straight and
/// the arrow is gone into the view (to 0.75); then the right hand drops
/// for another arrow and lays it on the string.
fn archery(
    c: &mut Canvas,
    tool: &CraftedTool,
    (phase, active): (f32, bool),
    dress: &Dress,
    hands: bool,
    shift: P,
) {
    let home = rest(Some(tool));
    let turn = phase * TAU;
    // The string's pull, whether an arrow is on it, and how far through
    // letting go (0..1) and fetching the next arrow (0..1) the hand is.
    let (pull, nocked, loosed, fetch) = match phase {
        _ if !active => (READY, true, None, None),
        p if p < 0.45 => {
            let back = Ease::Out.at(p / 0.45);
            (READY + (1.0 - READY) * back, true, None, None)
        }
        p if p < 0.6 => (1.0, true, None, None),
        p if p < 0.75 => {
            let t = (p - 0.6) / 0.15;
            // The string overshoots and rings, less each time.
            let ring = (-22.0 * t).exp() * (26.0 * t).cos();
            (ring.max(-0.3), false, Some(t), None)
        }
        p => (0.0, false, None, Some((p - 0.75) / 0.25)),
    };
    // The bow hand: it breathes at rest, is pushed out as the string
    // comes back, and kicks as the arrow leaves.
    let kick = loosed.map_or(0.0, |t| (-9.0 * t).exp() * (20.0 * t).sin());
    let drawn = pull.clamp(0.0, 1.0);
    let breath = if active { 0.0 } else { 1.0 };
    let (gx, gy) = (
        home.hand.0 + shift.0 - 2.5 * drawn + 2.0 * kick + (turn * 2.0 + 0.7).sin() * 0.8 * breath,
        home.hand.1 + shift.1 - 1.5 * drawn - 2.5 * kick + turn.sin() * 2.0 * breath,
    );
    // The arrow's way: left of the view's middle and into it; the stave
    // stands square to that, leaning a little.
    let edge = unit([-0.62, -0.3, -0.72]);
    let lean = [0.16, -1.0, 0.0];
    let along = unit(sub(lean, mul(edge, dot(lean, edge))));
    let ax = Axis {
        origin: [gx, gy, 0.0],
        along,
        edge,
        out: unit(cross(along, edge)),
        scale: BOW_SCALE,
        spin: (0.0, 1.0),
    };
    let bow = Bow {
        pull,
        draw: DRAW,
        arrow: nocked,
    };
    held::draw(c, tool, ax, 0, bow);
    let full = Bow { pull: 1.0, ..bow };
    let ready = Bow { pull: READY, ..bow };
    let string = |bow: &Bow| ax.at(0.0, bow.nock());
    let long = bow.arrow_len() * BOW_SCALE;
    // The arrow let go: away into the view, smaller as it goes, and gone.
    if let Some(t) = loosed.filter(|t| *t < 0.42) {
        let gone = (t / 0.42).powf(0.8);
        let far = [W / 2.0 + shift.0, H / 2.0 - 4.0 + shift.1, -220.0];
        let tail = mix(string(&full), far, gone);
        let small = 1.0 - 0.86 * gone;
        let tip = add(tail, mul(edge, long * small));
        held::arrow(c, tail, tip, along, BOW_SCALE * small);
    }
    // The right hand: on the string; having let go, where it was and a
    // little back; then down past the picture's edge for an arrow, and up
    // with it to the string.
    let let_go = add(string(&full), [5.0, 4.0, 0.0]);
    let quiver = [W - 30.0 + shift.0, H + 14.0, 30.0];
    let right = match (loosed, fetch) {
        (Some(t), _) => mix(string(&full), let_go, Ease::Out.at(t)),
        (None, Some(t)) if t < 0.45 => mix(let_go, quiver, Ease::Smooth.at(t / 0.45)),
        (None, Some(t)) => {
            let up = Ease::Smooth.at((t - 0.45) / 0.55);
            let hand = mix(quiver, string(&ready), up);
            // The new arrow, point up as it comes and then laid along
            // the bow.
            let way = unit(mix([-0.3, -0.92, -0.25], edge, up));
            held::arrow(c, hand, add(hand, mul(way, long)), along, BOW_SCALE);
            hand
        }
        (None, None) => string(&bow),
    };
    if !hands {
        return;
    }
    let tilt = along[0].atan2(-along[1]).to_degrees();
    let glove = dress.hand();
    arm(c, ax.origin, (-1.0, 1.0), dress);
    fist(c, ax.origin, tilt, 1.0, &glove);
    arm(c, right, (1.0, 1.0), dress);
    fist(c, right, tilt, -1.0, &glove);
}

/// An arm from below the picture's bottom edge up to the hand at `hand`:
/// from the right when `side` is 1, from the left when -1, and from as
/// far out to that side as `spread` (0..=1) says: an arm that reaches
/// across to the other hand's thing comes up under its own hand, so that
/// it is not laid over what the hands hold. It is two
/// round limbs, upper arm and forearm, bent at the elbow when the hand is
/// high; it is nearest the eye where it leaves the picture and behind
/// the fingers at the wrist; and it leaves by the bottom edge alone,
/// never by a side.
fn arm(c: &mut Canvas, [hx, hy, hz]: V3, (side, spread): (f32, f32), dress: &Dress) {
    let foot_y = H + 30.0;
    let run = (foot_y - hy).max(24.0);
    // Each arm from its own side of the body, whatever its hand has
    // crossed over to.
    let (least, most) = if side < 0.0 {
        (26.0, W * 0.38)
    } else {
        (W * 0.62, W - 26.0)
    };
    let foot_x = (hx + side * (22.0 + 0.4 * run) * spread).clamp(least, most);
    let foot = [foot_x, foot_y, hz + 24.0];
    let way = unit([foot_x - hx, foot_y - hy, 0.0]);
    let wrist = [hx + way[0] * 13.0, hy + way[1] * 13.0, hz - 7.0];
    let long = ((foot_x - wrist[0]).powi(2) + (foot_y - wrist[1]).powi(2)).sqrt();
    let sleeve = dress.sleeve.unwrap_or(dress.skin);
    // The forearm ends at the elbow, or where the arm leaves the picture.
    let end = if long > 98.0 {
        let [ex, ey, _] = add(wrist, mul(way, 80.0));
        let elbow = [(ex + side * 5.0).clamp(22.0, W - 22.0), ey, hz + 9.0];
        c.sphere3(elbow, [16.6, 16.6, 16.6], &sleeve);
        c.capsule3(elbow, foot, (16.6, 19.0), &sleeve);
        if dress.sleeve.is_some() {
            // The sleeve gathers in the elbow's crook.
            let crook = mix(elbow, foot, 0.08);
            c.capsule3(elbow, crook, (17.0, 17.1), &sleeve.lit(-1.0).plain());
        }
        (elbow, 16.6)
    } else {
        (foot, 11.5 + long * 0.075)
    };
    let (elbow, thick) = end;
    let along = |t: f32| mix(wrist, elbow, t);
    let round = |t: f32| 11.5 + (thick - 11.5) * t;
    c.capsule3(wrist, elbow, (11.5, thick), &sleeve);
    c.sphere3(wrist, [10.6, 10.6, 10.0], &dress.hand());
    // A texel's worth of the arm's length, as a part of it.
    let part = |texels: f32| (texels / long.min(80.0)).min(0.9);
    if let Some(sleeve) = dress.sleeve {
        // Creases where the sleeve folds, and the cuff: a darker band
        // where the sleeve ends, its edge lit.
        for t in [0.42, 0.66] {
            let crease = sleeve.lit(-1.0).plain();
            let to = t + part(2.0);
            c.capsule3(
                along(t),
                along(to),
                (round(t) + 0.3, round(to) + 0.3),
                &crease,
            );
        }
        let (from, to) = (part(7.0), part(10.0));
        c.capsule3(wrist, along(from), (12.6, 12.8), &sleeve.lit(-1.5).plain());
        c.capsule3(
            along(from),
            along(to),
            (13.4, 13.5),
            &sleeve.lit(1.0).plain(),
        );
    } else {
        // A bare forearm: the cord from the wrist's inner side.
        let cord = dress.skin.lit(-1.0);
        let (from, to) = (along(part(4.0)), along(part(34.0)));
        let in_side = [-side * 5.5, 0.0, 9.6];
        c.capsule3(add(from, in_side), add(to, in_side), (1.3, 1.8), &cord);
    }
    if let Some(glove) = dress.glove {
        // The glove's gauntlet over the wrist, its edge turned back and
        // stitched.
        let (from, to) = (part(15.0), part(19.0));
        c.capsule3(wrist, along(from), (13.4, 14.2), &glove);
        let edge = glove.lit(1.0).plain();
        c.capsule3(along(from), along(to), (15.2, 15.4), &edge);
        let stitch = glove.lit(-1.5).plain();
        c.capsule3(along(part(13.0)), along(part(14.0)), (14.3, 14.4), &stitch);
    }
}

/// The palm and the back of the hand: behind what the hand holds.
fn palm(c: &mut Canvas, [x, y, z]: V3, glove: &Ink) {
    c.sphere3([x, y, z - 7.0], [12.0, 11.0, 7.0], glove);
}

/// A closed hand at `at`: the palm, four fingers in a row that points
/// `tilt` degrees clockwise from up, each bent over what is held from its
/// knuckle to its tip, and the thumb laid across them. Fingers and thumb
/// are nearer the eye than what they hold, the palm further.
fn fist(c: &mut Canvas, at: V3, tilt: f32, side: f32, glove: &Ink) {
    palm(c, at, glove);
    let [hx, hy, hz] = at;
    let turn = tilt.to_radians();
    let (ux, uy) = (turn.sin(), -turn.cos());
    let (vx, vy) = (-uy * side, ux * side);
    let place =
        |a: f32, b: f32, z: f32| -> V3 { [hx + ux * a + vx * b, hy + uy * a + vy * b, hz + z] };
    let knuckle = glove.lit(1.0);
    let shade = glove.lit(-1.0);
    for k in 0..4 {
        // The little finger is the shortest.
        let a = (k as f32 - 1.5) * 6.4;
        let short = if k == 0 { 1.2 } else { 0.0 };
        let thick = 3.5 - short * 0.3;
        c.capsule3(
            place(a, -5.6, 2.4),
            place(a, 0.8, 5.6),
            (thick, thick),
            glove,
        );
        c.capsule3(
            place(a, 0.8, 5.6),
            place(a, 5.6 - short, 3.2),
            (thick, thick - 0.5),
            glove,
        );
        c.sphere3(place(a, -5.4, 3.6), [3.8, 3.8, 3.4], &knuckle);
        // The crease between two fingers.
        if k > 0 {
            c.capsule3(
                place(a - 3.2, -3.0, 4.2),
                place(a - 3.2, 4.0, 4.6),
                (0.9, 0.9),
                &shade,
            );
        }
    }
    // The thumb, from its ball over the fingers to its nail.
    c.sphere3(place(8.4, 7.4, 0.5), [5.0, 4.6, 4.0], glove);
    c.capsule3(
        place(8.4, 7.4, 1.5),
        place(2.4, 6.4, 6.6),
        (4.1, 3.4),
        glove,
    );
    c.sphere3(place(1.6, 6.3, 7.6), [2.4, 2.2, 1.6], &knuckle);
}
