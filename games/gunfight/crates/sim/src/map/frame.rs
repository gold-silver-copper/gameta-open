//! The eight ways a ground of boxes can be turned. Every generator lays its
//! ground one way round, the survivor coming in from the west; a `Frame`
//! (a quarter turn, mirrored first or not) lays the same ground the way a
//! journey is heading. Everything a map is made of is an axis-aligned box or
//! a point, so a turned ground has the same gaps, reaches and sightlines.

use glam::Vec2;

use super::layout::{Bounds, Laid, Piece, Prop, Site, Spot};
use crate::doors::Doorway;

/// A way across the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Heading {
    #[default]
    East,
    North,
    West,
    South,
}

impl Heading {
    pub const ALL: [Self; 4] = [Self::East, Self::North, Self::West, Self::South];

    /// Its unit vector (x east, y north).
    pub fn way(self) -> Vec2 {
        match self {
            Self::East => Vec2::X,
            Self::North => Vec2::Y,
            Self::West => Vec2::NEG_X,
            Self::South => Vec2::NEG_Y,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::East => "east",
            Self::North => "north",
            Self::West => "west",
            Self::South => "south",
        }
    }

    /// A quarter turn to the left.
    pub fn left(self) -> Self {
        match self {
            Self::East => Self::North,
            Self::North => Self::West,
            Self::West => Self::South,
            Self::South => Self::East,
        }
    }

    pub fn back(self) -> Self {
        self.left().left()
    }

    pub fn right(self) -> Self {
        self.back().left()
    }

    /// Quarter turns anticlockwise from east.
    fn turns(self) -> u8 {
        match self {
            Self::East => 0,
            Self::North => 1,
            Self::West => 2,
            Self::South => 3,
        }
    }
}

/// How a ground laid from west to east is put on the map: mirrored across
/// its middle line or not, then turned to `heading`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Frame {
    pub heading: Heading,
    pub mirrored: bool,
}

impl Frame {
    /// A point (or a way) of the ground as laid, on the map.
    pub fn put(self, p: Vec2) -> Vec2 {
        let p = if self.mirrored { Vec2::new(p.x, -p.y) } else { p };
        match self.heading {
            Heading::East => p,
            Heading::North => Vec2::new(-p.y, p.x),
            Heading::West => -p,
            Heading::South => Vec2::new(p.y, -p.x),
        }
    }

    pub fn put_box(self, b: Bounds) -> Bounds {
        let (p, q) = (self.put(b.min), self.put(b.max));
        Bounds { min: p.min(q), max: p.max(q) }
    }

    /// The ground's half size on the map.
    pub fn put_half(self, half: Vec2) -> Vec2 {
        self.put(half).abs()
    }

    /// A thing's quarter turns on the map. Mirrored, what had its back to
    /// the south has it to the north; east and west stay.
    fn put_turn(self, turn: u8) -> u8 {
        let turn = if self.mirrored { (6 - turn % 4) % 4 } else { turn };
        (turn + self.heading.turns()) % 4
    }

    /// The whole ground, put on the map.
    pub fn put_ground(self, laid: Laid) -> Laid {
        if self == Self::default() {
            return laid;
        }
        Laid {
            half: self.put_half(laid.half),
            start: self.put(laid.start),
            pieces: laid
                .pieces
                .into_iter()
                .map(|p| Piece { bounds: self.put_box(p.bounds), ..p })
                .collect(),
            props: laid
                .props
                .into_iter()
                .map(|p| Prop { at: self.put(p.at), turn: self.put_turn(p.turn), ..p })
                .collect(),
            zones: laid.zones.into_iter().map(|(b, m)| (self.put_box(b), m)).collect(),
            sites: laid.sites.into_iter().map(|s| self.put_site(s)).collect(),
            doorways: laid
                .doorways
                .into_iter()
                .map(|d| Doorway { at: self.put(d.at), along: self.put(d.along).abs(), ..d })
                .collect(),
        }
    }

    fn put_site(self, site: Site) -> Site {
        Site {
            bounds: self.put_box(site.bounds),
            entry: self.put(site.entry),
            entries: site.entries.into_iter().map(|p| self.put(p)).collect(),
            spots: site
                .spots
                .into_iter()
                .map(|s| Spot { at: self.put(s.at), looks: self.put(s.looks) })
                .collect(),
            beats: site.beats.into_iter().map(|(a, b)| (self.put(a), self.put(b))).collect(),
            theme: site.theme,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::plot::Side;

    /// The eight frames are eight different turnings that keep distances,
    /// and a thing with its back to a wall keeps its back to that wall.
    #[test]
    fn a_turned_ground_is_the_same_ground() {
        let (p, q) = (Vec2::new(3.0, 1.0), Vec2::new(-2.0, 5.0));
        let mut seen = std::collections::BTreeSet::new();
        for heading in Heading::ALL {
            assert_eq!(heading.left().right(), heading);
            assert_eq!(heading.way(), -heading.back().way());
            assert_eq!(heading.left().way(), heading.way().perp());
            for mirrored in [false, true] {
                let frame = Frame { heading, mirrored };
                assert!((frame.put(p).distance(frame.put(q)) - p.distance(q)).abs() < 1e-5);
                assert_eq!(frame.put(Vec2::X), heading.way(), "it heads where it says");
                assert!(seen.insert(format!("{:?}", frame.put(p))));
                let b = Bounds { min: Vec2::ZERO, max: p };
                assert!(frame.put_box(b).contains(frame.put(p * 0.5)));
                for side in Side::ALL {
                    let back = frame.put(side.out());
                    let on = Side::ALL.into_iter().find(|s| s.out() == back);
                    assert_eq!(on.map(Side::back_turn), Some(frame.put_turn(side.back_turn())));
                }
            }
        }
        assert_eq!(seen.len(), 8);
    }
}
