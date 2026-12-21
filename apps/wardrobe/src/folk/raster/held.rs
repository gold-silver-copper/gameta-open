//! A weapon or tool as solid texels, drawn along an [`Axis`] from the
//! hand that holds it: the same rules draw it a few texels long in a
//! character's fist, turned as the character is turned, and four times
//! that in the first-person hand.

use super::canvas::{Axis, Canvas, Frame, Ink, Section, V3, add, cross, dot, mul, sub, unit};
use crate::folk::item::{CraftedTool, ToolKind};
use crate::folk::palette::Ramp;

/// How a kind is carried: where the hand sits and how it is swung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Carry {
    /// Gripped at one end: swords, axes, a torch.
    Hilt,
    /// Gripped along a pole: a spear, a hoe.
    Pole,
    Bow,
    Shield,
    /// Hangs from the fist.
    Hung,
}

pub(crate) fn carry(kind: ToolKind) -> Carry {
    match kind {
        ToolKind::Spear
        | ToolKind::Pickaxe
        | ToolKind::Hoe
        | ToolKind::Scythe
        | ToolKind::Shovel => Carry::Pole,
        ToolKind::Shortbow => Carry::Bow,
        ToolKind::RoundShield | ToolKind::KiteShield => Carry::Shield,
        ToolKind::Lantern => Carry::Hung,
        _ => Carry::Hilt,
    }
}

/// How far past the hand a kind reaches, in its own units.
pub(crate) fn reach(kind: ToolKind) -> f32 {
    match kind {
        ToolKind::Dagger | ToolKind::Lockpick => 7.0,
        ToolKind::Torch => 12.5,
        ToolKind::ArmingSword | ToolKind::Battleaxe => 13.5,
        ToolKind::Greatsword | ToolKind::Spear => 19.5,
        ToolKind::Scythe | ToolKind::Shovel => 12.0,
        ToolKind::Mace | ToolKind::WoodAxe | ToolKind::Hoe => 10.5,
        _ => 9.0,
    }
}

/// The length of a thing that takes both hands which a hand can close
/// on, from its butt to where its head begins, in its own units along
/// it from where it is carried: None for a bow, whose other hand is on
/// its string, and for what one hand holds.
pub(crate) fn grip(kind: ToolKind) -> Option<(f32, f32)> {
    match kind {
        ToolKind::Greatsword => Some((-3.06, 0.8)),
        ToolKind::Battleaxe | ToolKind::WoodAxe => Some((-3.0, 6.0)),
        ToolKind::Spear => Some((-10.0, 13.0)),
        ToolKind::Pickaxe => Some((-7.0, 7.4)),
        ToolKind::Hoe => Some((-9.0, 8.2)),
        ToolKind::Scythe => Some((-10.0, 8.8)),
        ToolKind::Shovel => Some((-9.0, 7.2)),
        _ => None,
    }
}

/// How far a pole can be slid through the hands that hold it, in its
/// units, back (less than 0) and forward: the main hand stays a hand's
/// width from its butt, and there is room before it for the other hand
/// (`AHEAD` units on) short of the head. None for what has no haft to
/// slide: a hilt is held where it is held.
pub(crate) fn haft(kind: ToolKind) -> Option<(f32, f32)> {
    /// A hand's width, and how far before the main hand the other is.
    const HAND: f32 = 1.0;
    const AHEAD: f32 = 3.0;
    let (butt, head) = grip(kind).filter(|_| carry(kind) == Carry::Pole)?;
    Some(((butt + HAND).min(0.0), (head - AHEAD - HAND).max(0.0)))
}

/// How a bow is bent: how far its string is drawn, and whether an arrow
/// is on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bow {
    /// 0 at rest to 1 at full draw; a little under 0 as the string, let
    /// go, springs past where it rests.
    pub pull: f32,
    /// How far back a full draw takes the string, in the bow's units.
    pub draw: f32,
    /// An arrow is on the string.
    pub arrow: bool,
}

impl Bow {
    /// A bow nobody is drawing.
    pub const SLACK: Bow = Bow {
        pull: 0.0,
        draw: 0.0,
        arrow: false,
    };
    /// Half the stave's length, and how far behind the grip its tips are
    /// at rest: both in its units.
    const LIMB: f32 = 9.0;
    const BELLY: f32 = 3.2;
    /// How much deeper a full draw bends it.
    const FLEX: f32 = 1.7;

    /// How far behind the grip the limbs' tips are: further, the harder
    /// the bow is drawn.
    fn belly(&self) -> f32 {
        Bow::BELLY + Bow::FLEX * self.pull.clamp(0.0, 1.0)
    }

    /// Where along the axis a limb's tip is: the limbs come together as
    /// they bend.
    fn tip(&self) -> f32 {
        Bow::LIMB * (1.0 - 0.07 * self.pull.clamp(0.0, 1.0))
    }

    /// Where the middle of the string is on the edge's side of the grip
    /// (behind it: less than 0): the string's own place, and the fingers'.
    pub fn nock(&self) -> f32 {
        -self.belly() - self.pull.clamp(-0.3, 1.0) * self.draw
    }

    /// An arrow's length: from the string at full draw to a head's length
    /// past the stave.
    pub fn arrow_len(&self) -> f32 {
        Bow::BELLY + Bow::FLEX + self.draw + 4.0
    }
}

/// An arrow from its nock at `tail` to its point at `tip`, `scale` texels
/// to a unit; `flat` is the way its head's flat and its feathers lie.
/// Drawn large it has a broad head and three feathers; small, a point.
pub(crate) fn arrow(c: &mut Canvas, tail: V3, tip: V3, flat: V3, scale: f32) {
    let way = sub(tip, tail);
    let long = dot(way, way).sqrt();
    if long < 1.0 || scale <= 0.0 {
        return;
    }
    let along = unit(way);
    let edge = unit(sub(flat, mul(along, dot(flat, along))));
    let ax = Axis {
        origin: tail,
        along,
        edge,
        out: unit(cross(along, edge)),
        scale,
        spin: (0.0, 1.0),
    };
    let len = long / scale;
    let shaft = Ink::flat((Ramp::Lime, 5));
    let steel = Ink::flat((Ramp::Stone, 6)).shiny(0.9);
    let mut p = Pen { c, ax };
    if scale <= 3.0 {
        p.c.line3(tail, tip, &shaft);
        p.ball((len, 0.0, 0.0), 0.4, &steel);
        p.c.dot3(p.ax.at(0.5, 0.0), &Ink::flat((Ramp::Ruby, 5)));
        return;
    }
    let head = len - 2.0;
    p.bar((0.0, 0.0), (head + 0.3, 0.0), (0.17, 0.17), &shaft);
    // A broad head, barbed, with a rib down it.
    let barbs = [
        (len, 0.0),
        (head - 0.3, 0.8),
        (head + 0.25, 0.0),
        (head - 0.3, -0.8),
    ];
    p.plate(&barbs, &steel);
    p.score((head + 0.3, 0.0), (len - 0.2, 0.0), &steel.lit(1.0).plain());
    // The binding, and three feathers: two in the flat and the cock
    // feather standing off it.
    p.bar(
        (2.9, 0.0),
        (3.4, 0.0),
        (0.24, 0.24),
        &Ink::flat((Ramp::Wood, 2)),
    );
    let feather = Ink::flat((Ramp::Lime, 7));
    for side in [1.0, -1.0] {
        let vane = [(0.5, 0.0), (0.8, 0.75), (2.4, 0.75), (2.9, 0.0)];
        p.plate(&vane.map(|(a, b)| (a, b * side)), &feather);
    }
    let cock = Ink::flat((Ramp::Ruby, 5));
    let (from, to) = (p.ax.at3(0.6, 0.0, 0.6), p.ax.at3(2.6, 0.0, 0.6));
    p.c.capsule3(from, to, (0.8, 0.8), &cock);
}

/// Something drawn along an axis in one ink and its lit edge.
struct Pen<'a> {
    c: &'a mut Canvas,
    ax: Axis,
}

impl Pen<'_> {
    /// A round bar from `from` to `to` (each `(along, edge)`), `ra` and
    /// `rb` units thick, a texel and a half at least.
    fn bar(&mut self, from: (f32, f32), to: (f32, f32), (ra, rb): (f32, f32), ink: &Ink) {
        let thick = |r: f32| self.ax.px(r).max(0.8);
        let (a, b) = (self.ax.at(from.0, from.1), self.ax.at(to.0, to.1));
        self.c.capsule3(a, b, (thick(ra), thick(rb)), ink);
    }

    /// The haft from `from` to `to` along the axis; drawn large, the
    /// hand's place on it is wrapped in leather.
    fn haft(&mut self, from: f32, to: f32, ink: &Ink) {
        self.bar((from, 0.0), (to, 0.0), (0.52, 0.52), ink);
        if self.ax.scale > 3.0 {
            let wrap = Ink::flat((Ramp::Wood, 1));
            for k in 0..5 {
                let a = (k as f32 - 2.0) * 0.72;
                let band = if k % 2 == 0 { wrap } else { wrap.lit(1.0) };
                self.bar((a - 0.2, 0.0), (a + 0.2, 0.0), (0.62, 0.62), &band);
            }
        }
    }

    /// A flat plate with corners `(along, edge)`, its rim lit.
    fn plate(&mut self, corners: &[(f32, f32)], ink: &Ink) {
        let points: Vec<V3> = corners.iter().map(|(a, b)| self.ax.at(*a, *b)).collect();
        self.c.plate3(&points, ink, &ink.lit(1.5).plain());
    }

    /// A ball `r` units round at `(along, edge, off the flat)`.
    fn ball(&mut self, (a, b, o): (f32, f32, f32), r: f32, ink: &Ink) {
        let r = self.ax.px(r).max(0.8);
        self.c.sphere3(self.ax.at3(a, b, o), [r, r, r], ink);
    }

    /// A line on both faces of the flat.
    fn score(&mut self, from: (f32, f32), to: (f32, f32), ink: &Ink) {
        for face in [-0.12, 0.12] {
            let (a, b) = (
                self.ax.at3(from.0, from.1, face),
                self.ax.at3(to.0, to.1, face),
            );
            self.c.line3(a, b, ink);
        }
    }
}

/// `tool` drawn with the hand at `ax.origin`. `tick` moves a flame; `bow`
/// bends a bow.
pub(crate) fn draw(c: &mut Canvas, tool: &CraftedTool, ax: Axis, tick: u8, bow: Bow) {
    let head = Ink::of(tool.head());
    let second = tool.part(1).map(Ink::of);
    let haft = second.unwrap_or(Ink::flat((Ramp::Wood, 3)));
    let mut p = Pen { c, ax };
    match tool.kind() {
        ToolKind::Dagger => blade(&mut p, &head, second, (5.5, 1.2, 1.6)),
        ToolKind::ArmingSword => blade(&mut p, &head, second, (12.0, 1.5, 2.5)),
        ToolKind::Greatsword => blade(&mut p, &head, second, (18.0, 1.9, 3.4)),
        ToolKind::Mace => {
            p.haft(-2.0, 7.5, &haft);
            p.ball((8.6, 0.0, 0.0), 2.0, &head);
            // Flanges round the head and a spike on top.
            for (b, o) in [(2.2, 0.0), (-2.2, 0.0), (0.0, 2.2), (0.0, -2.2)] {
                p.ball((8.6, b, o), 0.75, &head.lit(1.0));
            }
            p.ball((10.9, 0.0, 0.0), 0.7, &head.lit(1.0));
        }
        ToolKind::Battleaxe => {
            p.haft(-3.0, 12.4, &haft);
            for side in [1.0, -1.0] {
                let bit = [(8.4, 0.3), (6.4, 4.0), (9.3, 4.5), (12.2, 4.0), (10.2, 0.3)];
                p.plate(&bit.map(|(a, b)| (a, b * side)), &head);
            }
            p.ball((9.3, 0.0, 0.0), 0.8, &head.lit(-1.0));
        }
        ToolKind::WoodAxe => {
            p.haft(-3.0, 10.2, &haft);
            let bit = [
                (7.1, -1.1),
                (6.0, 3.9),
                (8.3, 4.6),
                (10.6, 4.0),
                (9.5, -1.1),
            ];
            p.plate(&bit, &head);
            // The eye the haft passes through, and the poll behind it.
            p.bar((8.3, -1.2), (8.3, 0.8), (0.9, 0.8), &head.lit(-1.0));
        }
        ToolKind::Spear => {
            p.haft(-10.0, 14.0, &haft);
            let leaf = [(13.0, 0.0), (14.6, -1.5), (19.0, 0.0), (14.6, 1.5)];
            p.plate(&leaf, &head);
            p.score((13.6, 0.0), (18.6, 0.0), &head.lit(1.0).plain());
        }
        ToolKind::Pickaxe => {
            p.haft(-7.0, 8.6, &haft);
            // A forged bow of a head, thick at the eye and drawn out to
            // a spike at each end.
            let curve = [
                ((5.9, -5.6), 0.22),
                ((7.4, -3.2), 0.62),
                ((8.4, 0.0), 0.95),
                ((7.4, 3.2), 0.62),
                ((5.9, 5.6), 0.22),
            ];
            for pair in curve.windows(2) {
                if let [(from, ra), (to, rb)] = *pair {
                    p.bar(from, to, (ra, rb), &head);
                }
            }
            p.ball((8.4, 0.0, 0.0), 1.15, &head.lit(-1.0));
        }
        ToolKind::Hoe => {
            p.haft(-9.0, 9.4, &haft);
            p.bar((9.2, 0.0), (9.0, 2.4), (0.5, 0.45), &head.lit(-1.0));
            let blade = [(8.2, 1.9), (5.9, 4.4), (6.6, 5.0), (10.2, 4.6), (10.2, 2.2)];
            p.plate(&blade, &head);
        }
        ToolKind::Scythe => {
            p.haft(-10.0, 10.0, &haft);
            let blade = [
                (10.4, -0.4),
                (10.2, 3.2),
                (8.6, 6.6),
                (5.2, 9.4),
                (7.4, 6.0),
                (8.6, 3.0),
                (8.8, -0.4),
            ];
            p.plate(&blade, &head);
        }
        ToolKind::Shovel => {
            p.haft(-9.0, 7.6, &haft);
            let spade = [
                (7.2, -2.1),
                (11.2, -1.8),
                (12.8, 0.0),
                (11.2, 1.8),
                (7.2, 2.1),
            ];
            p.plate(&spade, &head);
            p.score((7.4, 0.0), (10.6, 0.0), &head.lit(-1.0).plain());
        }
        ToolKind::Hammer => {
            p.haft(-2.0, 8.4, &haft);
            p.bar((7.8, -2.6), (7.8, 2.6), (1.35, 1.35), &head);
            for face in [-2.9, 2.9] {
                p.ball((7.8, face, 0.0), 1.1, &head.lit(1.0));
            }
        }
        ToolKind::Lockpick => {
            let pick = head.shiny(1.0);
            // A flat handle, a long shank and a hooked tip.
            p.plate(
                &[(-1.6, -0.55), (2.2, -0.55), (2.2, 0.55), (-1.6, 0.55)],
                &pick,
            );
            p.bar((2.2, 0.0), (6.2, 0.0), (0.2, 0.14), &pick);
            p.bar((6.2, 0.0), (6.9, 1.1), (0.14, 0.14), &pick.lit(1.0));
        }
        ToolKind::Torch => {
            p.haft(-2.5, 7.0, &head);
            let wrap = second.unwrap_or(Ink::flat((Ramp::Wood, 5)));
            p.bar((6.2, 0.0), (8.6, 0.0), (0.95, 1.05), &wrap.lit(-1.0));
            flame(p.c, ax.at(8.9, 0.0), ax.scale, tick);
        }
        ToolKind::Lantern => lantern(p.c, ax, &head, tick),
        ToolKind::Shortbow => {
            // The stave bellies toward the edge's side, its tips behind
            // the grip, and the string runs from tip to tip by way of the
            // fingers: straight at rest, a V when drawn.
            let (belly, reach) = (bow.belly(), bow.tip());
            let limb = |t: f32| (reach * t, -belly * t * t);
            let large = ax.scale > 3.0;
            let pieces = if large { 16 } else { 6 };
            for k in 0..pieces {
                let (t0, t1) = (
                    k as f32 / pieces as f32 * 2.0 - 1.0,
                    (k + 1) as f32 / pieces as f32 * 2.0 - 1.0,
                );
                let thick = |t: f32| 0.56 - 0.3 * t.abs();
                p.bar(limb(t0), limb(t1), (thick(t0), thick(t1)), &head);
            }
            if large {
                // The grip's wrap, and a horn nock at each tip.
                let wrap = Ink::flat((Ramp::Wood, 1));
                for k in 0..5 {
                    let a = (k as f32 - 2.0) * 0.6;
                    let band = if k % 2 == 0 { wrap } else { wrap.lit(1.0) };
                    p.bar((a - 0.2, 0.0), (a + 0.2, 0.0), (0.68, 0.68), &band);
                }
                for end in [-1.0, 1.0] {
                    let (a, b) = limb(end);
                    p.ball((a, b, 0.0), 0.36, &Ink::flat((Ramp::Lime, 3)));
                }
            }
            let string = second.unwrap_or(Ink::flat((Ramp::Lime, 6))).plain();
            let nock = ax.at(0.0, bow.nock());
            for end in [-1.0, 1.0] {
                let (a, b) = limb(end);
                p.c.line3(ax.at(a, b), nock, &string);
            }
            if bow.arrow {
                let tip = ax.at(0.0, bow.nock() + bow.arrow_len());
                arrow(p.c, nock, tip, ax.along, ax.scale);
            }
        }
        ToolKind::RoundShield => {
            let round = |r: f32, o: f32| -> Vec<V3> {
                let corner = |k: i32| {
                    let turn = k as f32 / 16.0 * std::f32::consts::TAU;
                    ax.at3(turn.cos() * r, turn.sin() * r, o)
                };
                (0..16).map(corner).collect()
            };
            let rim = head.lit(-1.0).plain();
            p.c.plate3(&round(5.8, 0.0), &rim, &rim);
            p.c.plate3(&round(4.8, 0.2), &head, &head.lit(1.0));
            let boss = second.unwrap_or(head.lit(1.0)).shiny(0.9);
            p.ball((0.0, 0.0, 0.2), 1.6, &boss);
        }
        ToolKind::KiteShield => {
            let kite = |grow: f32, o: f32| {
                let shape: [(f32, f32); 5] = [
                    (4.8, -3.9),
                    (4.8, 3.9),
                    (0.0, 4.2),
                    (-8.0, 0.0),
                    (0.0, -4.2),
                ];
                shape.map(|(a, b)| {
                    let (da, db) = ((a + 1.0).signum() * 1.3, b.clamp(-1.0, 1.0));
                    ax.at3(a - da * grow, b - db * grow, o)
                })
            };
            let rim = head.lit(-1.0);
            p.c.plate3(&kite(0.0, 0.0), &rim, &rim.plain());
            let face = second.unwrap_or(head);
            p.c.plate3(&kite(0.9, 0.2), &face, &face.lit(1.0).plain());
            // A pale down the middle.
            let pale = head.lit(2.0).plain();
            p.c.capsule3(
                ax.at3(3.4, 0.0, 0.3),
                ax.at3(-5.2, 0.0, 0.3),
                (ax.px(0.45), ax.px(0.45)),
                &pale,
            );
        }
    }
}

/// A sword or dagger: `(length, width, guard)` in the thing's units.
fn blade(p: &mut Pen, steel: &Ink, grip: Option<Ink>, (len, width, guard): (f32, f32, f32)) {
    let grip = grip.unwrap_or(Ink::flat((Ramp::Wood, 2)));
    let back = -(guard * 0.9).max(1.2);
    p.bar((back, 0.0), (0.8, 0.0), (0.45, 0.45), &grip);
    p.ball((back - 0.4, 0.0, 0.0), 0.62, &steel.lit(-1.0));
    let half = width / 2.0;
    let edges = [
        (1.2, -half),
        (len, -half),
        (len + width, 0.0),
        (len, half),
        (1.2, half),
    ];
    p.plate(&edges, steel);
    // The fuller down the flat.
    p.score((2.0, 0.0), (len * 0.7, 0.0), &steel.lit(-1.0).plain());
    p.bar((1.0, -guard), (1.0, guard), (0.42, 0.42), &steel.lit(-1.0));
}

/// A flame rising from `foot`, whichever way what carries it points.
fn flame(c: &mut Canvas, foot: V3, scale: f32, tick: u8) {
    let s = scale.max(1.5) / 1.5;
    let lean = [0.0, 0.5, 0.0, -0.5]
        .get(usize::from(tick % 4))
        .copied()
        .unwrap_or(0.0);
    let tall = if tick.is_multiple_of(2) { 3.3 } else { 2.7 };
    let fire = |shade: u8| Ink::flat((Ramp::Gold, shade)).glowing(1.0);
    let rise = |up: f32, side: f32, out: f32| add(foot, mul([side, -up, out], s));
    c.sphere3(
        rise(tall * 0.7, lean, 0.0),
        [1.9 * s, tall * s, 1.9 * s],
        &fire(4),
    );
    c.sphere3(
        rise(tall * 0.45, 0.0, 1.2),
        [1.1 * s, tall * s * 0.55, 1.1 * s],
        &fire(7),
    );
}

/// A lantern hanging from the fist by its ring: a round cage of bars with
/// the light behind them.
fn lantern(c: &mut Canvas, ax: Axis, frame: &Ink, tick: u8) {
    let s = ax.scale;
    let metal = frame.shiny(frame.luster.max(0.4));
    let [x, y, z] = ax.origin;
    c.line3(ax.origin, [x, y + 1.6 * s, z], &metal.lit(-1.0));
    let glow = if tick % 4 == 3 { 6 } else { 7 };
    let pane = Ink::flat((Ramp::Gold, glow)).glowing(1.0);
    let hung = Frame {
        origin: (x, y),
        z,
        sin: ax.spin.0,
        cos: ax.spin.1,
    };
    let (top, bottom) = (-1.4 * s, -7.0 * s);
    let rows = ((top - bottom).round()).max(2.0);
    let band = (1.0 / rows).max(0.16);
    c.lathe3(
        &hung,
        (top, bottom),
        false,
        |level| {
            // A cap narrowing to the ring, then the cage.
            let r = if level.t < band { 1.3 } else { 2.0 };
            Section {
                x: 0.0,
                z: 0.0,
                a: r * s,
                b: r * s,
                slope: if level.t < band { 0.6 } else { 0.0 },
            }
        },
        |hit| {
            let bar = hit.ux.abs().min(hit.uz.abs()) < 0.16;
            let ink = if hit.t < band {
                metal.lit(1.0)
            } else if hit.t > 1.0 - band {
                metal.lit(-1.0)
            } else if bar {
                metal
            } else {
                pane
            };
            Some(ink.into())
        },
    );
}
