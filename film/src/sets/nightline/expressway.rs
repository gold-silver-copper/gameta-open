//! The expressway, laid out before anything else in the city: a ring of
//! two lanes each way round downtown, a radial of three leaving each side
//! of it for the city's edge, and a route straight across the city that
//! climbs over the ring where it crosses it (a junction stack).
//!
//! Traffic keeps right, so the ring's traffic going against the way its
//! pieces run (`Way::closed` legs backwards) is in its outer carriageway,
//! the one beside the radials. Each radial meets the ring at a split fork
//! of two one-way arcs, both right turns off and onto that carriageway, so
//! no movement crosses another carriageway: the way out leaves the ring
//! before the radial (a right turn tangent to the ring and to the radial's
//! line, off the side or off the corner before it), the way in joins it
//! after the radial. The ring's other carriageway has no way to or from a
//! radial (it would have to cross the first one; on Tokyo's expressway too
//! some junctions are made for one way round only). A third lane narrows
//! away along each arc, so the two lanes of each run on into the ring's.
//! Each radial, and each end of the route across, comes down to the street
//! short of the surface ring road at the city's edge: the deck itself eases
//! down to the boulevard under it, whose median ends there, and its lanes
//! run on along a road as wide as the boulevard, over the ring road to the
//! stub beyond; or, where another city lies beyond that edge, on across it
//! into the next city's road from its own radial or route across, which
//! lies on the same line (the east and west radials' line is their row's,
//! the route across its column's: `map.rs`), so the expressways of the
//! cities make one network. One side of the ring is covered (a tunnel
//! through the city); where the route across meets the river it is a
//! bridge hung from towers (`city.rs`).
//!
//! What is laid here is pure geometry; `city.rs` puts the boulevards,
//! rails, piers, lamps and the rest under and along it.

use crate::sets::nightline::city::{
    Between, DECK, DECK_HALF, EXTENT, LANE, Leg, Line, RING, Road, SODIUM, Span, VERGE,
};
use glam::DVec2;
use seed::Rng;

/// The ring's deck: two lanes each way.
pub const RING_HALF: f64 = 2.0 * LANE + 0.6;
/// The ring's corners, and the arcs a radial leaves it by.
const CORNER: f64 = 170.0;
const FORK: f64 = 160.0;
/// How much of the ring a road out is driven along before its way out leaves it.
const LEAD: f64 = 200.0;
/// How high the route across climbs to pass over the ring, and over what
/// length it climbs to there (each way), and how long it stays up.
pub const STACK: f64 = DECK + 7.0;
const CLIMB: f64 = 140.0;
const OVER: f64 = 25.0;
/// How far either way of a side of the ring the route across is up off its level.
pub const STACKED: f64 = OVER + CLIMB;
/// How far the boulevards under the radials and the route across run on
/// past the ring road towards the city's edge (a stub: room to come down
/// off the expressway and turn).
const STUB: f64 = 24.0;
/// How long the ring's covered stretch is.
const TUNNEL: f64 = 180.0;
/// Where a road of the expressway with ends comes down: its deck reaches
/// the street this far short of the ring road at the city's edge, coming
/// down over this length (eased: 7.8 % at its steepest).
const LANDING: f64 = 109.0;
const DESCENT: f64 = 230.0;
/// The road the lanes run on along past where the deck has come down:
/// lanes enough each way to be as wide as the boulevard it carries on
/// from (whose median ends there), and a painted middle.
const ON_LANES: u32 = 7;

/// Where a tile's expressway lies (`map.rs`'s row and column): the ring's
/// half width and height, x of the route across, z of the east and west
/// radials; and which of the tile's edges (+x, -x, +z, -z) another city
/// lies beyond.
pub struct Plan {
    pub hx: f64,
    pub hz: f64,
    pub across: f64,
    pub radial: f64,
    pub open: [bool; 4],
}

/// One road of the expressway driven end to end (or round, if `closed`):
/// the stretches of deck in turn. A road with ends begins and ends where
/// its deck has come down to the street.
#[derive(Clone, Debug)]
pub struct Way {
    pub legs: Vec<Leg>,
    /// Driven the other way, if that is not `legs` backwards: a radial is
    /// driven in along its own arc onto the ring.
    pub back: Option<Vec<Leg>>,
    pub closed: bool,
}

impl Way {
}

/// A freeway's straight line on the map, for the streets to keep from
/// running beside: along z (`along_x` false) at x = `at`, or along x at z
/// = `at`, from `from` to `to` along its own axis.
#[derive(Clone, Copy, Debug)]
pub struct Course {
    pub along_x: bool,
    pub at: f64,
    pub from: f64,
    pub to: f64,
}

pub struct Laid {
    pub decks: Vec<Span>,
    /// Where each road with ends comes down and runs on at the street to
    /// the ring road at the edge: strips no street may cross.
    pub down: Vec<Span>,
    pub ways: Vec<Way>,
    /// The boulevards under the decks (their roads), and the straight
    /// courses the streets keep clear of.
    pub boulevards: Vec<Road>,
    pub courses: Vec<Course>,
    /// The covered stretch: which deck, from where to where along it.
    pub covered: Option<(usize, [f64; 2])>,
    /// The route across: which deck it is.
    pub across: usize,
    /// The ring's box (west, east, north, south).
    pub ring: [f64; 4],
}

/// A turn to the left of `angle` radians and `radius` from `start` heading
/// `heading`: the arc (its line runs the other way: from the turn's end
/// back to its start), the turn's end and the heading there.
fn left_turn(start: DVec2, heading: DVec2, radius: f64, angle: f64) -> (Line, DVec2, DVec2) {
    let centre = start + DVec2::new(heading.y, -heading.x) * radius;
    let a0 = (start - centre).y.atan2((start - centre).x);
    let a1 = a0 - angle;
    let end = centre + DVec2::new(a1.cos(), a1.sin()) * radius;
    (
        Line::Arc {
            centre,
            radius,
            from: a1,
            sweep: angle,
        },
        end,
        DVec2::new(a1.sin(), -a1.cos()),
    )
}

/// The way off the ring onto a radial that starts at `end` heading `out`,
/// for the ring's traffic going against its pieces: a right turn (its line
/// runs the way it is driven, its deck to the line's right) tangent to the
/// ring's centre line where it leaves, off ring piece `piece` or, if the
/// turn would leave past that piece's end, off the corner after it (the
/// one that traffic comes from). The ring piece, how far along it the
/// turn leaves, and the turn.
fn exit(ring: &[Line], piece: usize, end: DVec2, out: DVec2) -> Option<(usize, f64, Line)> {
    let right = DVec2::new(-out.y, out.x);
    [piece, (piece + 1) % ring.len()].into_iter().find_map(|k| {
        let line = *ring.get(k)?;
        // The turn's radius: its centre is that far to the radial's right
        // and as far from the ring's centre line.
        let radius = match line {
            Line::Straight { .. } => line.locate(end).1.abs(),
            Line::Arc { centre, radius, .. } => {
                let v = end - centre;
                (v.length_squared() - radius * radius) / (2.0 * (radius - v.dot(right)))
            }
        };
        let centre = end + right * radius;
        let at = match line {
            Line::Straight { .. } => line.locate(centre).0,
            Line::Arc {
                centre: c,
                radius: r,
                ..
            } => line.locate(c + (centre - c) * r / (radius + r)).0,
        };
        if radius <= 0.0 || !(0.0..=line.length()).contains(&at) {
            return None;
        }
        let angle = |p: DVec2| (p - centre).y.atan2((p - centre).x);
        let from = angle(line.point(at, 0.0));
        Some((
            k,
            at,
            Line::Arc {
                centre,
                radius,
                from,
                sweep: (angle(end) - from).rem_euclid(std::f64::consts::TAU),
            },
        ))
    })
}

/// A straight deck piece's levels: level all along.
fn level(len: f64) -> Vec<[f64; 2]> {
    vec![[0.0, DECK], [len, DECK]]
}

/// The boulevard under a straight deck along `line`, from `from` to `at`
/// along it: its median under the deck, its ends joined to the next road.
fn boulevard(line: Line, from: f64, at: f64) -> Road {
    Road {
        joined: [true; 2],
        ..Road::new(
            Line::Straight {
                a: line.point(from, 0.0),
                b: line.point(at, 0.0),
            },
            2,
            DECK_HALF + VERGE,
            SODIUM,
        )
    }
}

/// From where a straight deck along `line` has come down at `at` along
/// it: the road on to the ring road at the edge, at `ring` along it, as
/// wide as the boulevard and carrying the deck's lanes; and past it the
/// boulevard's stub to `stub` (either way along the line), its median
/// again, to its end (room to turn). Where the road runs on into the next
/// city (`on`), it runs on past the tile's edge, `beyond` along the line,
/// with no stub.
fn on_from(line: Line, at: f64, ring: f64, stub: f64, on: Option<f64>) -> Vec<Road> {
    let point = |s: f64| line.point(s, 0.0);
    let road = |to: f64, joined: bool| Road {
        joined: [true, joined],
        ..Road::new(
            Line::Straight {
                a: point(at),
                b: point(to),
            },
            ON_LANES,
            0.0,
            SODIUM,
        )
    };
    match on {
        Some(beyond) => vec![road(beyond, true)],
        None => vec![road(ring, false), boulevard(line, ring, stub)],
    }
}

/// The expressway of a tile laid as `plan` says.
pub fn lay(draw: &mut Rng, plan: &Plan) -> Laid {
    // The ring's box: big enough that the route across can pass over its
    // north and south sides between the radials' forks, small enough that
    // a radial has room to come down before the city's edge.
    let (hx, hz) = (plan.hx, plan.hz);
    let (x0, x1, z0, z1) = (-hx, hx, -hz, hz);
    // (How far past the ring road at the edge the tile's edge is, and the
    // road on beyond it.)
    let past = EXTENT - RING + crate::sets::nightline::city::OVER;
    // (The ring: its corners and sides, in the order driven round: 0 the
    // south-east corner, 1 the south side (going -x), 2, 3 the west side
    // (-z), 4, 5 the north side (+x), 6, 7 the east side (+z).)
    let ring = crate::sets::nightline::city::loop_pieces(x0, x1, z0, z1, CORNER, true, true);
    // (Kept clear from where a deck starts down to this far short of the
    // middle of the ring road at the edge: its half and a block's room.)
    let gap = Road::new(
        Line::Straight {
            a: DVec2::ZERO,
            b: DVec2::X,
        },
        3,
        1.0,
        SODIUM,
    )
    .half()
        + 22.0;
    let wide = DECK_HALF + VERGE;
    let mut down = Vec::new();
    let mut decks: Vec<Span> = ring
        .iter()
        .map(|line| {
            Span::deck(
                *line,
                RING_HALF,
                [0.0, line.length()],
                &level(line.length()),
            )
        })
        .collect();
    let mut boulevards: Vec<Road> = ring
        .iter()
        .map(|line| Road {
            joined: [true; 2],
            ..Road::new(*line, 2, RING_HALF + 1.5, SODIUM)
        })
        .collect();
    let mut ways = vec![Way {
        legs: (0..ring.len())
            .map(|i| Leg {
                deck: i,
                from: 0.0,
                to: ring.get(i).map_or(0.0, Line::length),
            })
            .collect(),
        back: None,
        closed: true,
    }];
    let mut courses = vec![
        Course {
            along_x: false,
            at: x0,
            from: z0,
            to: z1,
        },
        Course {
            along_x: false,
            at: x1,
            from: z0,
            to: z1,
        },
        Course {
            along_x: true,
            at: z0,
            from: x0,
            to: x1,
        },
        Course {
            along_x: true,
            at: z1,
            from: x0,
            to: x1,
        },
    ];
    // Where the way in from each radial joins its side: the side's piece,
    // how far along it (the radial is a fork's radius further along, the
    // way out leaves further still, off the corner unless the side is long
    // enough), and the edge it heads for. North: near its east end; south:
    // near its west end; east and west: on the row's line (`map::row`), near
    // the south end of each (the east side's north end is covered), so each
    // runs on into the next city's.
    let side = |piece: usize| ring.get(piece).map_or(0.0, Line::length);
    let forks = [
        (5, side(5) - FORK - draw.between(0.0, 8.0), None),
        (1, side(1) - FORK - draw.between(0.0, 8.0), None),
        (7, plan.radial - z0 - CORNER - FORK, Some(0)),
        (3, z1 - CORNER - FORK - plan.radial, Some(1)),
    ];
    for (piece, t, edge) in forks {
        let on = edge
            .and_then(|k| plan.open.get(k).copied())
            .unwrap_or(false);
        let Some(Line::Straight { a, b }) = ring.get(piece).copied() else {
            continue;
        };
        let heading = (b - a).normalize_or(DVec2::X);
        let start = a + heading * t;
        let (arc, end, out) = left_turn(start, heading, FORK, std::f64::consts::FRAC_PI_2);
        // Straight on to the ring road at the city's edge.
        let reach = if out.x.abs() > 0.5 {
            (RING - end.x * out.x).abs()
        } else {
            (RING - end.y * out.y).abs()
        };
        let line = Line::Straight {
            a: end,
            b: end + out * reach,
        };
        let deck_end = reach - LANDING;
        let Some((off, leaves, way_out)) = exit(&ring, piece, end, out) else {
            continue;
        };
        let arc_index = decks.len();
        // The way in along the arc, the way out along its own: one way
        // each, the deck to the right of the line. (Two lanes where they
        // meet the ring, three where they meet the radial: the third
        // narrows away along them.)
        decks.push(Span {
            across: [0.0, RING_HALF],
            flare: [DECK_HALF - RING_HALF, 0.0],
            ..Span::deck(arc, RING_HALF, [0.0, arc.length()], &level(arc.length()))
        });
        decks.push(Span::deck(
            line,
            DECK_HALF,
            [0.0, deck_end],
            &[[0.0, DECK], [deck_end - DESCENT, DECK], [deck_end, 0.0]],
        ));
        let out_len = way_out.length();
        decks.push(Span {
            across: [0.0, RING_HALF],
            flare: [0.0, DECK_HALF - RING_HALF],
            ..Span::deck(way_out, RING_HALF, [0.0, out_len], &level(out_len))
        });
        for line in [arc, way_out] {
            boulevards.push(Road {
                joined: [true; 2],
                ..Road::new(line, 2, DECK_HALF + VERGE, SODIUM)
            });
        }
        // (On past the ring road to the city's edge.)
        boulevards.push(boulevard(line, 0.0, deck_end + 2.0));
        boulevards.extend(on_from(
            line,
            deck_end + 2.0,
            reach,
            reach + STUB,
            on.then_some(reach + past),
        ));
        down.push(Span::deck(
            line,
            wide,
            [deck_end - DESCENT, reach - gap],
            &level(0.0),
        ));
        let along_x = out.x.abs() > 0.5;
        let (from, to) = if along_x {
            (end.x.min(RING * out.x), end.x.max(RING * out.x))
        } else {
            (end.y.min(RING * out.y), end.y.max(RING * out.y))
        };
        courses.push(Course {
            along_x,
            at: if along_x { end.y } else { end.x },
            from,
            to,
        });
        // Driven out: round the ring against its pieces (a few hundred
        // metres of it) to where the way out leaves, along it, out along
        // the radial to its end. In: along the radial, onto the ring by the
        // arc, and on round it.
        let lead = side(off) - leaves;
        let before = (off + 1) % ring.len();
        let mut legs: Vec<Leg> = (lead < LEAD)
            .then(|| Leg {
                deck: before,
                from: (LEAD - lead).min(side(before)),
                to: 0.0,
            })
            .into_iter()
            .collect();
        legs.extend([
            Leg {
                deck: off,
                from: side(off),
                to: leaves,
            },
            Leg {
                deck: arc_index + 2,
                from: 0.0,
                to: out_len,
            },
            Leg {
                deck: arc_index + 1,
                from: 0.0,
                to: deck_end,
            },
        ]);
        ways.push(Way {
            legs,
            back: Some(vec![
                Leg {
                    deck: arc_index + 1,
                    from: deck_end,
                    to: 0.0,
                },
                Leg {
                    deck: arc_index,
                    from: 0.0,
                    to: arc.length(),
                },
                Leg {
                    deck: piece,
                    from: t,
                    to: 0.0,
                },
            ]),
            closed: false,
        });
    }
    // The route across, along z between the north and south radials'
    // forks: over the ring's north and south sides at the stack's height.
    let x_c = plan.across;
    let line = Line::Straight {
        a: DVec2::new(x_c, -RING),
        b: DVec2::new(x_c, RING),
    };
    let len = 2.0 * RING;
    let (d0, d1) = (LANDING, len - LANDING);
    let (sn, ss) = (z0 + RING, z1 + RING);
    let levels = [
        [d0, 0.0],
        [d0 + DESCENT, DECK],
        [sn - OVER - CLIMB, DECK],
        [sn - OVER, STACK],
        [sn + OVER, STACK],
        [sn + OVER + CLIMB, DECK],
        [ss - OVER - CLIMB, DECK],
        [ss - OVER, STACK],
        [ss + OVER, STACK],
        [ss + OVER + CLIMB, DECK],
        [d1 - DESCENT, DECK],
        [d1, 0.0],
    ];
    let across = decks.len();
    decks.push(Span::deck(line, DECK_HALF, [d0, d1], &levels));
    // (Its boulevard: down at each end, the median between.)
    boulevards.push(boulevard(line, d0 - 2.0, d1 + 2.0));
    let [.., south, north] = plan.open;
    boulevards.extend(on_from(line, d0 - 2.0, 0.0, -STUB, north.then_some(-past)));
    boulevards.extend(on_from(
        line,
        d1 + 2.0,
        len,
        len + STUB,
        south.then_some(len + past),
    ));

    down.extend(
        [[gap, d0 + DESCENT], [d1 - DESCENT, len - gap]]
            .map(|along| Span::deck(line, wide, along, &level(0.0))),
    );
    courses.push(Course {
        along_x: false,
        at: x_c,
        from: -RING,
        to: RING,
    });
    ways.push(Way {
        legs: vec![Leg {
            deck: across,
            from: d0,
            to: d1,
        }],
        back: None,
        closed: false,
    });
    // The covered stretch: on the east side, short of where the way in
    // from the east radial joins it.
    let from = 20.0;
    let covered = forks
        .get(2)
        .is_some_and(|&(_, t, _)| t - from - 20.0 >= TUNNEL)
        .then_some((7, [from, from + TUNNEL]));
    Laid {
        decks,
        down,
        ways,
        boulevards,
        courses,
        covered,
        across,
        ring: [x0, x1, z0, z1],
    }
}
