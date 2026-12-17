//! Every texture in the game, made by code as pixel art (LOOK.md): 64x64
//! texels at 16 texels a metre, each texel one of a few colours of the
//! game's 64-colour palette, each texture tiling without a seam. Here too
//! are the palette itself, the table that presses any colour to its
//! nearest palette colour, and the palette as the shaders read it.

use crate::sets::cathedra::geom::mat;
use gpu::{Gpu, wgpu};
use std::fmt::Write;

/// Texels along a texture's side.
pub const SIZE: usize = 64;
/// Texels a metre, everywhere.
pub const TEXELS: f32 = 16.0;
/// A texel of a sprite where nothing is drawn.
pub const CLEAR: u8 = 255;

/// The palette: eight ramps of eight, dark to light (sRGB).
pub const PALETTE: [u32; 64] = [
    // stone
    0x0b0a14, 0x1d1b2a, 0x2f2c3f, 0x413d55, 0x5d5a72, 0x848197, 0xaba8bb, 0xd2cfe0,
    // lime
    0x1a1420, 0x3a2f35, 0x5a4b49, 0x7a665e, 0x998473, 0xb7a38a, 0xd6c3a1, 0xf4e2b8,
    // wood
    0x140c10, 0x2d1c19, 0x452c22, 0x5e3c2b, 0x795037, 0x966945, 0xb38152, 0xd09a60,
    // ruby
    0x1c0810, 0x420e17, 0x67131e, 0x8d1925, 0xae272d, 0xc93d36, 0xe4543f, 0xff6a48,
    // gold
    0x2a1008, 0x5c2e0f, 0x8d4b16, 0xbf691d, 0xde8933, 0xe9ac5a, 0xf4cf81, 0xfff2a8,
    // green
    0x08140c, 0x132d17, 0x1e4523, 0x295e2e, 0x417a3b, 0x679b4a, 0x8ebb59, 0xb4dc68,
    // blue
    0x060a24, 0x0b1753, 0x102482, 0x1531b1, 0x274bd0, 0x4572e0, 0x6299ef, 0x80c0ff,
    // rose
    0x140824, 0x311242, 0x4e1d5f, 0x6b277d, 0x8d3f94, 0xb365a4, 0xd98ab4, 0xffb0c4,
];

/// The ramps' names, in the palette's order.
pub const RAMPS: [&str; 8] = [
    "STONE", "LIME", "WOOD", "RUBY", "GOLD", "GREEN", "BLUE", "ROSE",
];

const STONE: u8 = 0;
const LIME: u8 = 8;
const WOOD: u8 = 16;
const RUBY: u8 = 24;
const GOLD: u8 = 32;
const GREEN: u8 = 40;
const BLUE: u8 = 48;

/// What a texture claims to show, so a test can hold it to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claim {
    /// At least this many rows that are mostly one colour (bed joints, rails).
    Rows(usize),
    /// At least this many such columns (seams, gaps between boards).
    Columns(usize),
    /// Both: rows and columns of joints.
    Grid(usize),
    /// No lines, but patches: at least three colours, each a fiftieth of the texels.
    Patches,
    /// Pictures on nothing (it does not tile).
    Sprite,
}

#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "its name and claims are what the tests hold it to"
    )
)]
pub struct Texture {
    pub name: &'static str,
    /// The palette colours it may use.
    pub colours: &'static [u8],
    pub claim: Claim,
    /// `SIZE * SIZE` palette numbers, row 0 lowest.
    pub texels: Vec<u8>,
}

/// The textures' names as the shaders know them (`L_ASHLAR`), in the
/// order of their layers in the array (the order of [`textures`]).
pub const LAYERS: [&str; 23] = [
    "ASHLAR",
    "RUBBLE",
    "FLAGS",
    "LEAD",
    "SETTS",
    "COBBLES",
    "BRICK",
    "PLASTER",
    "TIMBER",
    "TILES",
    "SLATE",
    "PLANKS",
    "DOOR",
    "IRON",
    "EARTH",
    "GRASS",
    "WATER",
    "PANES_LIT",
    "PANES_DARK",
    "FLAMES",
    "GILT",
    "LEAVES",
    "CLOTH",
];

/// The texture that draws each kind of face (LOOK.md's table). Glass is
/// drawn by rule and a flame is flat; a painted window is dark panes
/// until it is lit.
pub const KINDS: [(u8, &str); 21] = [
    (mat::STONE, "ASHLAR"),
    (mat::FLOOR, "FLAGS"),
    (mat::ROOF, "LEAD"),
    (mat::GLASS, "PANES_DARK"),
    (mat::PAVING, "SETTS"),
    (mat::GLOW, "PANES_LIT"),
    (mat::IRON, "IRON"),
    (mat::GRASS, "GRASS"),
    (mat::WOOD, "PLANKS"),
    (mat::TILE, "TILES"),
    (mat::PLASTER, "PLASTER"),
    (mat::GOLD, "GILT"),
    (mat::RIB, "ASHLAR"),
    (mat::WATER, "WATER"),
    (mat::LEAF, "LEAVES"),
    (mat::WINDOW, "PANES_DARK"),
    (mat::CLOTH, "CLOTH"),
    (mat::DIRT, "EARTH"),
    (mat::WAX, "PLASTER"),
    (mat::BRICK, "BRICK"),
    (mat::ROCK, "RUBBLE"),
];

/// The old generator's six glass colours as ramps: blue, ruby, green,
/// gold, violet, white.
const OLD_GLASS: [u8; 6] = [6, 3, 5, 4, 7, 0];

/// A window's two ramps from the old generator's palette number.
pub fn old_scheme(style: u8) -> (u8, u8) {
    let of = |i: u8| OLD_GLASS.get(i as usize % 6).copied().unwrap_or(6);
    let (ground, accent) = (of(style), of(style / 6 + 1));
    (
        ground,
        if accent == ground {
            of(style / 6 + 2)
        } else {
            accent
        },
    )
}

/// A window's two ramps, its ground and its accent, from its seed: blue
/// grounds most often, as in the old glass.
pub fn scheme(seed: u8) -> (u8, u8) {
    const GROUNDS: [u8; 8] = [6, 3, 6, 5, 6, 4, 3, 7];
    const ACCENTS: [u8; 6] = [3, 4, 6, 5, 7, 0];
    let ground = GROUNDS.get(seed as usize % 8).copied().unwrap_or(6);
    let accent = |k: u8| {
        ACCENTS
            .get((seed / 8 + k) as usize % 6)
            .copied()
            .unwrap_or(4)
    };
    (
        ground,
        if accent(0) == ground {
            accent(1)
        } else {
            accent(0)
        },
    )
}

/// glass.wgsl's `ihash`, bit for bit (scene.wgsl's stars use it too).
fn hash(x: i32, y: i32, salt: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1)
        ^ (y as u32).wrapping_mul(0x85eb_ca6b)
        ^ salt.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

/// One of `of`, by `h`.
fn pick(h: u32, of: &[u8]) -> u8 {
    of.get(h as usize % of.len().max(1)).copied().unwrap_or(0)
}

/// A texture being drawn: it wraps, so what is drawn over an edge comes
/// back in at the other side and the texture tiles.
struct Canvas(Vec<u8>);

impl Canvas {
    fn new(fill: u8) -> Canvas {
        Canvas(vec![fill; SIZE * SIZE])
    }

    fn at(x: i32, y: i32) -> usize {
        let n = SIZE as i32;
        (y.rem_euclid(n) * n + x.rem_euclid(n)) as usize
    }

    fn set(&mut self, x: i32, y: i32, c: u8) {
        if let Some(p) = self.0.get_mut(Canvas::at(x, y)) {
            *p = c;
        }
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }

    /// Every texel from `f(x, y)`.
    fn each(&mut self, f: impl Fn(i32, i32) -> Option<u8>) {
        for y in 0..SIZE as i32 {
            for x in 0..SIZE as i32 {
                if let Some(c) = f(x, y) {
                    self.set(x, y, c);
                }
            }
        }
    }
}

/// Smooth unevenness that wraps: 0..1 at `(x, y)`, lumps `cell` texels across.
fn lumps(x: i32, y: i32, cell: i32, salt: u32) -> f32 {
    let cell = cell.max(1);
    let noise = seed::Noise::value(0, u64::from(salt)).tiling((SIZE as i32 / cell) as u32);
    let at = |v: i32| f64::from(v) / f64::from(cell);
    0.5 + 0.5 * noise.at(at(x), at(y))
}

/// Courses of blocks: each course `heights` high with a bed joint along
/// its foot, its blocks `len.0..=len.1` long with a joint at each one's
/// left; a block's face is one of `faces`, with a speck of another here
/// and there. `shift`: how far each course starts along from the last.
fn courses(
    cv: &mut Canvas,
    heights: &[i32],
    len: (i32, i32),
    shift: i32,
    joint: u8,
    faces: &[u8],
    salt: u32,
) {
    let n = SIZE as i32;
    let mut y = 0;
    for (row, &h) in heights.iter().enumerate() {
        let row = row as i32;
        let start = if shift > 0 {
            row * shift
        } else {
            (hash(row, 0, salt) % n as u32) as i32
        };
        let mut x = 0;
        let mut block = 0;
        while x < n {
            let span = (len.1 - len.0 + 1).max(1) as u32;
            let mut l = len.0 + (hash(row, block, salt ^ 0x51) % span) as i32;
            // The last block takes what is left, if it would leave a sliver.
            if n - x - l < len.0 {
                l = n - x;
            }
            let face = pick(hash(row, block, salt ^ 0xface), faces);
            for yy in 0..h {
                for xx in 0..l {
                    let speck = hash(start + x + xx, y + yy, salt ^ 0x5bec) % 100 < 2;
                    let c = if yy == 0 || xx == 0 {
                        joint
                    } else if speck {
                        pick(hash(xx, yy, salt ^ block as u32), faces)
                    } else {
                        face
                    };
                    cv.set(start + x + xx, y + yy, c);
                }
            }
            x += l;
            block += 1;
        }
        y += h;
    }
}

fn ashlar() -> Vec<u8> {
    let mut cv = Canvas::new(LIME + 5);
    courses(
        &mut cv,
        &[6, 6, 7, 6, 7, 6, 6, 7, 6, 7],
        (10, 22),
        0,
        LIME + 2,
        &[LIME + 5, LIME + 5, LIME + 4, LIME + 6, LIME + 5, STONE + 5],
        1,
    );
    cv.0
}

fn rubble() -> Vec<u8> {
    let mut cv = Canvas::new(LIME + 4);
    courses(
        &mut cv,
        &[4, 5, 4, 3, 5, 4, 4, 5, 3, 4, 5, 4, 4, 5, 5],
        (4, 9),
        0,
        LIME + 1,
        &[LIME + 4, LIME + 3, LIME + 5, STONE + 4, LIME + 4],
        2,
    );
    cv.0
}

fn flags() -> Vec<u8> {
    let mut cv = Canvas::new(LIME + 5);
    cv.each(|x, y| {
        let (cx, cy) = (x / 16, y / 16);
        Some(if x % 16 == 0 || y % 16 == 0 {
            LIME + 2
        } else if hash(x, y, 3) % 100 < 6 {
            LIME + 4
        } else if (cx + cy) & 1 == 0 {
            LIME + 5
        } else {
            STONE + 4
        })
    });
    cv.0
}

fn lead() -> Vec<u8> {
    let mut cv = Canvas::new(STONE + 3);
    cv.each(|x, y| {
        let sheet = x / 16;
        Some(match x % 16 {
            0 => STONE + 5,
            1 => STONE + 1,
            _ if (y + sheet * 13) % 32 == 0 => STONE + 2,
            _ if hash(x, y, 4) % 100 < 13 => STONE + 4,
            _ => STONE + 3,
        })
    });
    cv.0
}

fn setts() -> Vec<u8> {
    let mut cv = Canvas::new(LIME + 4);
    courses(
        &mut cv,
        &[4; 16],
        (4, 4),
        2,
        LIME + 1,
        &[LIME + 4, LIME + 3, STONE + 4, LIME + 4, STONE + 3],
        5,
    );
    cv.0
}

fn cobbles() -> Vec<u8> {
    let mut cv = Canvas::new(STONE + 4);
    let centre = |cx: i32, cy: i32| {
        let h = hash(cx.rem_euclid(8), cy.rem_euclid(8), 6);
        (
            cx * 8 + 4 + (h % 5) as i32 - 2,
            cy * 8 + 4 + ((h >> 8) % 5) as i32 - 2,
            h,
        )
    };
    cv.each(|x, y| {
        // The nearest stone's middle and the next nearest.
        let mut near = (i32::MAX, i32::MAX, 0u32, 0, 0);
        for cy in y / 8 - 1..=y / 8 + 1 {
            for cx in x / 8 - 1..=x / 8 + 1 {
                let (px, py, h) = centre(cx, cy);
                let d = (px - x) * (px - x) + (py - y) * (py - y);
                if d < near.0 {
                    near = (d, near.0, h, px - x, py - y);
                } else if d < near.1 {
                    near.1 = d;
                }
            }
        }
        let gap = (near.1 as f32).sqrt() - (near.0 as f32).sqrt();
        Some(if gap < 1.3 {
            LIME + 1
        } else if near.3 > 0 && near.4 < 0 && gap > 2.5 {
            STONE + 5
        } else {
            pick(near.2 >> 4, &[STONE + 4, LIME + 4, STONE + 3, LIME + 3])
        })
    });
    cv.0
}

fn brick() -> Vec<u8> {
    let mut cv = Canvas::new(RUBY + 3);
    courses(
        &mut cv,
        &[4; 16],
        (8, 8),
        4,
        LIME + 3,
        &[RUBY + 3, RUBY + 2, RUBY + 3, RUBY + 4, WOOD + 3],
        7,
    );
    cv.0
}

fn plaster() -> Vec<u8> {
    let mut cv = Canvas::new(LIME + 6);
    cv.each(|x, y| {
        let l = lumps(x, y, 8, 8);
        Some(if hash(x, y, 8) % 100 < 4 {
            LIME + 4
        } else if l > 0.56 {
            LIME + 5
        } else {
            LIME + 6
        })
    });
    cv.0
}

/// Plaster in a frame of posts, rails and braces: a panel is 2 m each way.
fn timber() -> Vec<u8> {
    let mut cv = Canvas(plaster());
    cv.each(|x, y| {
        let (px, py) = (x % 32, y % 32);
        let panel = (x / 32 + y / 32) & 1;
        let post = px < 4;
        let rail = py < 4;
        // A brace from each panel's foot to its post, leaning by turns.
        let lean = if panel == 0 { px - py } else { 35 - px - py };
        let brace = lean.abs() < 2 && px >= 4 && py >= 4 && y >= 32;
        if !(post || rail || brace) {
            return None;
        }
        Some(if (post && px == 0) || (rail && !post && py == 0) {
            WOOD + 1
        } else if hash(
            if rail && !post { x / 5 } else { x },
            if post { y / 5 } else { y },
            9,
        ) % 100
            < 22
        {
            WOOD + 3
        } else {
            WOOD + 2
        })
    });
    cv.0
}

fn tiles() -> Vec<u8> {
    let mut cv = Canvas::new(RUBY + 3);
    cv.each(|x, y| {
        let row = y / 4;
        let xs = x + row * 2;
        let (tx, ty) = (xs.rem_euclid(4), y % 4);
        let body = pick(
            hash(xs.div_euclid(4).rem_euclid(16), row, 10),
            &[RUBY + 3, RUBY + 3, RUBY + 2, RUBY + 4],
        );
        Some(match (tx, ty) {
            // Under the row above; then the tile's round foot.
            (_, 3) => RUBY + 1,
            (0, 0) | (3, 0) => RUBY + 1,
            _ => body,
        })
    });
    cv.0
}

fn slate() -> Vec<u8> {
    let mut cv = Canvas::new(STONE + 3);
    courses(
        &mut cv,
        &[4; 16],
        (8, 8),
        4,
        STONE + 1,
        &[STONE + 3, STONE + 3, STONE + 2, STONE + 4],
        11,
    );
    cv.0
}

/// Upright boards, a hand and a half wide.
fn boards(colours: &[u8; 4], salt: u32) -> Canvas {
    let [gap, dark, body, light] = *colours;
    let mut cv = Canvas::new(body);
    cv.each(|x, y| {
        let board = x / 8;
        let grain = hash(x, (y + board * 7) / 6, salt) % 100;
        Some(if x % 8 == 0 {
            gap
        } else if grain < 16 {
            dark
        } else if grain > 90 {
            light
        } else {
            body
        })
    });
    cv
}

fn planks() -> Vec<u8> {
    let mut cv = boards(&[WOOD + 1, WOOD + 2, WOOD + 3, WOOD + 4], 12);
    // A nail at the head and foot of each board.
    for board in 0..8 {
        for y in [4, 36] {
            cv.set(board * 8 + 4, y, STONE + 1);
        }
    }
    cv.0
}

/// Boards under iron straps, a strap every two metres.
fn door() -> Vec<u8> {
    let mut cv = boards(&[WOOD, WOOD + 1, WOOD + 2, WOOD + 3], 13);
    for y0 in [8, 40] {
        cv.rect(0, y0, SIZE as i32, 3, STONE + 2);
        cv.rect(0, y0 + 2, SIZE as i32, 1, STONE + 4);
        for x in (4..SIZE as i32).step_by(8) {
            cv.set(x, y0 + 1, STONE + 4);
        }
    }
    cv.0
}

fn iron() -> Vec<u8> {
    let mut cv = Canvas::new(STONE + 2);
    cv.each(|x, y| {
        let (px, py) = (x % 16, y % 16);
        Some(if px == 0 || py == 0 {
            STONE
        } else if (px == 3 || px == 13) && (py == 3 || py == 13) {
            STONE + 4
        } else if hash(x, y, 14) % 100 < 15 {
            STONE + 1
        } else {
            STONE + 2
        })
    });
    cv.0
}

fn earth() -> Vec<u8> {
    let mut cv = Canvas::new(WOOD + 2);
    cv.each(|x, y| {
        let l = lumps(x, y, 8, 15);
        Some(if hash(x, y, 15) % 100 < 2 {
            LIME + 3
        } else if l > 0.55 {
            WOOD + 3
        } else if l < 0.36 {
            WOOD + 1
        } else {
            WOOD + 2
        })
    });
    cv.0
}

fn grass() -> Vec<u8> {
    let mut cv = Canvas::new(GREEN + 2);
    cv.each(|x, y| {
        let l = lumps(x, y, 16, 16);
        // Blades: a light texel with a mid one under it.
        let blade = |yy: i32| hash(x, yy, 16) % 100 < 11;
        Some(if blade(y) {
            GREEN + 4
        } else if blade(y + 1) || l > 0.58 {
            GREEN + 3
        } else if hash(x, y, 17) % 100 < 6 {
            GREEN + 1
        } else {
            GREEN + 2
        })
    });
    cv.0
}

fn water() -> Vec<u8> {
    let mut cv = Canvas::new(BLUE + 2);
    cv.each(|x, y| {
        let wave = ((x as f32 / 32.0 * std::f32::consts::TAU).sin() * 1.6).round() as i32;
        let line = (y + wave + (x / 32) * 3).rem_euclid(8);
        let broken = hash(x / 3, y / 8, 18) % 100 < 30;
        Some(match line {
            0 if !broken && hash(x / 2, y, 18) % 100 < 14 => BLUE + 5,
            0 if !broken => BLUE + 3,
            7 if !broken => BLUE + 1,
            4 if broken => BLUE + 3,
            3 if broken => BLUE + 1,
            _ => BLUE + 2,
        })
    });
    cv.0
}

/// Diamond panes in leads: a plain window. The panes are large (a metre
/// from point to point) and of two tones by turns, so a window reads as a
/// few panes, not as a speckle of single texels.
fn panes(lead: u8, glass: [u8; 2]) -> Vec<u8> {
    const P: i32 = 16;
    let mut cv = Canvas::new(lead);
    cv.each(|x, y| {
        let (a, b) = ((x + y).rem_euclid(P), (x - y).rem_euclid(P));
        (a != 0 && b != 0).then(|| {
            let turn = ((x + y).div_euclid(P) + (x - y).div_euclid(P)).rem_euclid(2) as u32;
            pick(turn, &glass)
        })
    });
    cv.0
}

/// A flame in its small flat halo, four times: a cell is 2 m (32 texels), the
/// flame's foot at the cell's middle.
fn flames() -> Vec<u8> {
    let mut cv = Canvas::new(CLEAR);
    // Each row of the flame, from its foot: half its width in half texels.
    const SHAPE: [i32; 8] = [2, 3, 4, 3, 3, 2, 1, 1];
    for frame in 0..4i32 {
        let (ox, oy) = ((frame % 2) * 32 + 16, (frame / 2) * 32 + 16);
        for y in -12..12i32 {
            for x in -12..12i32 {
                let far = ((x * 2 + 1).pow(2) as f32 + (y * 2 - 3).pow(2) as f32).sqrt() * 0.5;
                // A small flat halo, a texel wider on every other frame.
                if far < 3.6 + (frame % 2) as f32 {
                    cv.set(ox + x, oy + y, GOLD + 3);
                }
            }
        }
        for (row, &half) in SHAPE.iter().enumerate() {
            let row = row as i32;
            // The tip leans one way, stands, leans the other, stretches.
            let lean = match frame {
                0 if row > 4 => 1,
                2 if row > 4 => -1,
                _ => 0,
            };
            let tall = i32::from(frame == 3 && row > 5);
            for x2 in -half..half {
                let x = (x2 + lean * 2).div_euclid(2);
                let c = if row < 4 && x2.abs() < 2 && row > 0 {
                    GOLD + 7
                } else if x2 > -half && x2 < half - 1 {
                    GOLD + 6
                } else {
                    GOLD + 5
                };
                cv.set(ox + x, oy + row + tall, c);
            }
        }
    }
    cv.0
}

/// Gilding: leaf laid in squares, a little worn.
fn gilt() -> Vec<u8> {
    let mut cv = Canvas::new(GOLD + 5);
    cv.each(|x, y| {
        Some(if x % 16 == 0 || y % 16 == 0 {
            GOLD + 3
        } else if hash(x / 2, y / 2, 21) % 100 < 9 {
            GOLD + 6
        } else if hash(x, y, 22) % 100 < 5 {
            GOLD + 4
        } else {
            GOLD + 5
        })
    });
    cv.0
}

/// Leaves: clumps of three greens.
fn leaves() -> Vec<u8> {
    let mut cv = Canvas::new(GREEN + 3);
    cv.each(|x, y| {
        let l = lumps(x, y, 8, 23);
        let leaf = hash(x / 2, y / 2, 24) % 100;
        Some(if l < 0.34 {
            GREEN + 1
        } else if leaf < 22 {
            GREEN + 4
        } else if leaf > 76 || l < 0.46 {
            GREEN + 2
        } else {
            GREEN + 3
        })
    });
    cv.0
}

/// Cloth: a pale weave, to take the colour of what it is.
fn cloth() -> Vec<u8> {
    let mut cv = Canvas::new(LIME + 6);
    cv.each(|x, y| {
        Some(if y % 16 == 0 {
            LIME + 4
        } else if (x + y / 2) % 4 == 0 {
            LIME + 5
        } else if x % 8 == 3 && y % 4 == 1 {
            LIME + 7
        } else {
            LIME + 6
        })
    });
    cv.0
}

/// Every texture, in the order of its layer.
pub fn textures() -> Vec<Texture> {
    let t = |name, colours, claim, texels| Texture {
        name,
        colours,
        claim,
        texels,
    };
    vec![
        t(
            "ashlar",
            &[LIME + 2, LIME + 4, LIME + 5, LIME + 6, STONE + 5],
            Claim::Rows(10),
            ashlar(),
        ),
        t(
            "rubble",
            &[LIME + 1, LIME + 3, LIME + 4, LIME + 5, STONE + 4],
            Claim::Rows(15),
            rubble(),
        ),
        t(
            "flagstones",
            &[LIME + 2, LIME + 4, LIME + 5, STONE + 4],
            Claim::Grid(4),
            flags(),
        ),
        t(
            "lead",
            &[STONE + 1, STONE + 2, STONE + 3, STONE + 4, STONE + 5],
            Claim::Columns(8),
            lead(),
        ),
        t(
            "setts",
            &[LIME + 1, LIME + 3, LIME + 4, STONE + 3, STONE + 4],
            Claim::Rows(16),
            setts(),
        ),
        t(
            "cobbles",
            &[
                LIME + 1,
                LIME + 3,
                LIME + 4,
                STONE + 3,
                STONE + 4,
                STONE + 5,
            ],
            Claim::Patches,
            cobbles(),
        ),
        t(
            "brick",
            &[LIME + 3, RUBY + 2, RUBY + 3, RUBY + 4, WOOD + 3],
            Claim::Rows(16),
            brick(),
        ),
        t(
            "plaster",
            &[LIME + 4, LIME + 5, LIME + 6],
            Claim::Patches,
            plaster(),
        ),
        t(
            "timber",
            &[LIME + 4, LIME + 5, LIME + 6, WOOD + 1, WOOD + 2, WOOD + 3],
            Claim::Grid(2),
            timber(),
        ),
        t(
            "roof tiles",
            &[RUBY + 1, RUBY + 2, RUBY + 3, RUBY + 4],
            Claim::Rows(16),
            tiles(),
        ),
        t(
            "slate",
            &[STONE + 1, STONE + 2, STONE + 3, STONE + 4],
            Claim::Rows(16),
            slate(),
        ),
        t(
            "planks",
            &[WOOD + 1, WOOD + 2, WOOD + 3, WOOD + 4, STONE + 1],
            Claim::Columns(8),
            planks(),
        ),
        t(
            "door",
            &[WOOD, WOOD + 1, WOOD + 2, WOOD + 3, STONE + 2, STONE + 4],
            Claim::Grid(2),
            door(),
        ),
        t(
            "iron",
            &[STONE, STONE + 1, STONE + 2, STONE + 4],
            Claim::Grid(4),
            iron(),
        ),
        t(
            "earth",
            &[WOOD + 1, WOOD + 2, WOOD + 3, LIME + 3],
            Claim::Patches,
            earth(),
        ),
        t(
            "grass",
            &[GREEN + 1, GREEN + 2, GREEN + 3, GREEN + 4],
            Claim::Patches,
            grass(),
        ),
        t(
            "water",
            &[BLUE + 1, BLUE + 2, BLUE + 3, BLUE + 5],
            Claim::Patches,
            water(),
        ),
        t(
            "panes, lit",
            &[STONE, GOLD + 5, GOLD + 6],
            Claim::Patches,
            panes(STONE, [GOLD + 5, GOLD + 6]),
        ),
        t(
            "panes, dark",
            &[STONE, STONE + 2, BLUE + 1],
            Claim::Patches,
            panes(STONE, [STONE + 2, BLUE + 1]),
        ),
        t(
            "flames",
            &[CLEAR, GOLD + 3, GOLD + 5, GOLD + 6, GOLD + 7],
            Claim::Sprite,
            flames(),
        ),
        t(
            "gilt",
            &[GOLD + 3, GOLD + 4, GOLD + 5, GOLD + 6],
            Claim::Grid(4),
            gilt(),
        ),
        t(
            "leaves",
            &[GREEN + 1, GREEN + 2, GREEN + 3, GREEN + 4],
            Claim::Patches,
            leaves(),
        ),
        t(
            "cloth",
            &[LIME + 4, LIME + 5, LIME + 6, LIME + 7],
            Claim::Rows(4),
            cloth(),
        ),
    ]
}

/// A palette colour's parts, 0..1, as stored (sRGB).
pub fn encoded(index: u8) -> [f32; 3] {
    let c = PALETTE.get(index as usize).copied().unwrap_or(0);
    seed::num::rgb(c).map(|v| f32::from(v) / 255.0)
}

/// The same as light (linear).
pub fn linear(index: u8) -> [f32; 3] {
    seed::num::linear(PALETTE.get(index as usize).copied().unwrap_or(0))
}

/// The palette colour nearest `c` (sRGB, 0..1): the eye weighs green most.
pub fn nearest(c: [f32; 3]) -> u8 {
    let far = |i: u8| {
        let p = encoded(i);
        let d = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
        2.0 * d[0] * d[0] + 4.0 * d[1] * d[1] + 3.0 * d[2] * d[2]
    };
    (0..PALETTE.len() as u8)
        .min_by(|&a, &b| far(a).total_cmp(&far(b)))
        .unwrap_or(0)
}

/// Steps a side of the table that presses a colour to the palette.
pub const PRESS: u32 = 32;

/// For each of `PRESS`³ colours (sRGB; red along a row, blue picking one of
/// `PRESS` blocks side by side, green down), the nearest palette colour's
/// bytes: a picture `PRESS * PRESS` wide and `PRESS` high.
pub fn press() -> Vec<u8> {
    let n = PRESS as usize;
    let mut out = Vec::with_capacity(n * n * n * 4);
    for g in 0..n {
        for b in 0..n {
            for r in 0..n {
                let c = [r, g, b].map(|v| v as f32 / (n - 1) as f32);
                let p = PALETTE.get(nearest(c) as usize).copied().unwrap_or(0);
                out.extend([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]);
            }
        }
    }
    out
}

/// A texture's smaller copies, largest first (the first is the texture):
/// each texel is the one of the four it stands for that is nearest their
/// mean, so a copy has no colour the texture has not.
pub fn smaller(texels: &[u8]) -> Vec<Vec<u8>> {
    let mut out = vec![texels.to_vec()];
    let mut side = SIZE;
    while side > 1 {
        let Some(last) = out.last() else { break };
        let half = side / 2;
        let mut next = Vec::with_capacity(half * half);
        for y in 0..half {
            for x in 0..half {
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
                    last.get((y * 2 + dy) * side + x * 2 + dx)
                        .copied()
                        .unwrap_or(CLEAR)
                });
                let drawn: Vec<u8> = four.iter().copied().filter(|&c| c != CLEAR).collect();
                if drawn.len() < 2 {
                    next.push(CLEAR);
                    continue;
                }
                let mean = drawn.iter().fold([0.0; 3], |m, &c| {
                    let e = encoded(c);
                    [m[0] + e[0], m[1] + e[1], m[2] + e[2]]
                });
                let mean = mean.map(|v| v / drawn.len() as f32);
                let far = |c: u8| {
                    let e = encoded(c);
                    (e[0] - mean[0]).powi(2) + (e[1] - mean[1]).powi(2) + (e[2] - mean[2]).powi(2)
                };
                next.push(
                    drawn
                        .iter()
                        .copied()
                        .min_by(|&a, &b| far(a).total_cmp(&far(b)))
                        .unwrap_or(CLEAR),
                );
            }
        }
        out.push(next);
        side = half;
    }
    out
}

/// The textures on the GPU: one array, a layer each, with their smaller copies.
pub fn upload(gpu: &Gpu) -> wgpu::TextureView {
    let all = textures();
    let levels = SIZE.trailing_zeros() + 1;
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("pixel art"),
        size: wgpu::Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: all.len() as u32,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (i, t) in all.iter().enumerate() {
        for (level, texels) in smaller(&t.texels).iter().enumerate() {
            let side = (SIZE >> level).max(1) as u32;
            let bytes: Vec<u8> = texels
                .iter()
                .flat_map(|&c| match PALETTE.get(c as usize) {
                    Some(p) => [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255],
                    None => [0; 4],
                })
                .collect();
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: i as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * 4),
                    rows_per_image: Some(side),
                },
                wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// What the shaders read of all this: each palette colour by name as light
/// (`LIME5`), `pal(i)`, the texel density, each layer by name (`L_ASHLAR`)
/// and `layer_of(kind)`.
pub fn wgsl() -> String {
    let mut s = format!("const TEXELS: f32 = {TEXELS:?};\n");
    let vec = |i: u8| {
        let [r, g, b] = linear(i);
        format!("vec3<f32>({r:.5}, {g:.5}, {b:.5})")
    };
    let mut cases = String::new();
    for i in 0..PALETTE.len() as u8 {
        let ramp = RAMPS.get(i as usize / 8).copied().unwrap_or("C");
        let _ = writeln!(s, "const {ramp}{}: vec3<f32> = {};", i % 8, vec(i));
        let _ = writeln!(cases, "        case {i}u: {{ return {ramp}{}; }}", i % 8);
    }
    let _ = writeln!(
        s,
        "fn pal(i: u32) -> vec3<f32> {{\n    switch i {{\n{cases}        default: {{ return STONE0; }}\n    }}\n}}"
    );
    for (i, name) in LAYERS.iter().enumerate() {
        let _ = writeln!(s, "const L_{name}: i32 = {i};");
    }
    // A window's ground and accent ramps (their first colours' numbers).
    let mut cases = String::new();
    for seed in 0..=255u8 {
        let (g, a) = scheme(seed);
        let _ = writeln!(
            cases,
            "        case {seed}u: {{ return vec2<u32>({}u, {}u); }}",
            g * 8,
            a * 8
        );
    }
    let _ = writeln!(
        s,
        "fn scheme(seed: u32) -> vec2<u32> {{\n    switch seed {{\n{cases}        default: {{ return vec2<u32>(48u, 24u); }}\n    }}\n}}"
    );
    // The old generator's glass, by its palette number.
    let mut cases = String::new();
    for style in 0..=254u8 {
        let (g, a) = old_scheme(style);
        let _ = writeln!(
            cases,
            "        case {style}u: {{ return vec2<u32>({}u, {}u); }}",
            g * 8,
            a * 8
        );
    }
    let _ = writeln!(
        s,
        "fn old_scheme(style: u32) -> vec2<u32> {{\n    switch style {{\n{cases}        default: {{ return vec2<u32>(48u, 24u); }}\n    }}\n}}"
    );
    // How bright each texture is on the whole: a tinted face keeps the
    // texture's light and dark and takes the tint's colour.
    let mut cases = String::new();
    for (i, t) in textures().iter().enumerate() {
        let drawn: Vec<f32> = t
            .texels
            .iter()
            .filter(|&&c| c != CLEAR)
            .map(|&c| {
                let [r, g, b] = linear(c);
                0.2126 * r + 0.7152 * g + 0.0722 * b
            })
            .collect();
        let mean = drawn.iter().sum::<f32>() / drawn.len().max(1) as f32;
        let _ = writeln!(cases, "        case {i}: {{ return {mean:.5}; }}");
    }
    let _ = writeln!(
        s,
        "fn mean_of(layer: i32) -> f32 {{\n    switch layer {{\n{cases}        default: {{ return 0.3; }}\n    }}\n}}"
    );
    let mut cases = String::new();
    for (kind, layer) in KINDS {
        let _ = writeln!(cases, "        case {kind}u: {{ return L_{layer}; }}");
    }
    let _ = writeln!(
        s,
        "fn layer_of(kind: u32) -> i32 {{\n    switch kind {{\n{cases}        default: {{ return 0; }}\n    }}\n}}"
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(t: &Texture, y: usize) -> impl Iterator<Item = u8> + '_ {
        t.texels.iter().copied().skip(y * SIZE).take(SIZE)
    }

    fn column(t: &Texture, x: usize) -> impl Iterator<Item = u8> + '_ {
        t.texels.iter().copied().skip(x).step_by(SIZE)
    }

    /// How many of `lines` are mostly (three texels in four) one colour.
    fn ruled<I: Iterator<Item = u8>>(lines: impl Iterator<Item = I>) -> usize {
        lines
            .map(|line| {
                let mut count = [0usize; 256];
                for c in line {
                    if let Some(n) = count.get_mut(c as usize) {
                        *n += 1;
                    }
                }
                count.into_iter().max().unwrap_or(0)
            })
            .filter(|&most| most * 4 >= SIZE * 3)
            .count()
    }

    /// LOOK.md: a texture is 64x64, uses only its own few palette colours
    /// (all of them), and shows the structure it claims.
    #[test]
    fn every_texture_keeps_to_its_palette_and_is_what_it_claims() {
        let all = textures();
        assert_eq!(all.len(), LAYERS.len());
        for (_, name) in KINDS {
            assert!(LAYERS.contains(&name), "{name} is no texture");
        }
        for t in &all {
            assert_eq!(t.texels.len(), SIZE * SIZE, "{}", t.name);
            assert!(t.colours.len() <= 6, "{}: more than six colours", t.name);
            for &c in t.colours {
                assert!(
                    c == CLEAR || (c as usize) < PALETTE.len(),
                    "{}: {c} is no palette colour",
                    t.name
                );
                assert!(
                    t.texels.contains(&c),
                    "{}: colour {c} is never used",
                    t.name
                );
            }
            for &c in &t.texels {
                assert!(
                    t.colours.contains(&c),
                    "{}: {c} is not in its palette",
                    t.name
                );
            }
            let rows = ruled((0..SIZE).map(|y| row(t, y)));
            let columns = ruled((0..SIZE).map(|x| column(t, x)));
            let share = |c: u8| t.texels.iter().filter(|&&v| v == c).count();
            let patches = t
                .colours
                .iter()
                .filter(|&&c| share(c) * 50 >= SIZE * SIZE)
                .count();
            match t.claim {
                Claim::Rows(n) => assert!(rows >= n, "{}: {rows} bed joints of {n}", t.name),
                Claim::Columns(n) => assert!(columns >= n, "{}: {columns} seams of {n}", t.name),
                Claim::Grid(n) => assert!(
                    rows >= n && columns >= n,
                    "{}: {rows} rows and {columns} columns of {n}",
                    t.name
                ),
                Claim::Patches => {
                    assert!(patches >= 3, "{}: {patches} colours in patches", t.name);
                }
                Claim::Sprite => assert!(share(CLEAR) > SIZE * SIZE / 2, "{}", t.name),
            }
            // Never flat: no colour is more than four texels in five.
            let most = t.colours.iter().map(|&c| share(c)).max().unwrap_or(0);
            assert!(
                t.claim == Claim::Sprite || most * 5 < SIZE * SIZE * 4,
                "{} is nearly flat",
                t.name
            );
        }
    }

    /// A texture tiles without a seam: laid beside itself, the join looks
    /// like any other place in it. Measured as how often a texel differs
    /// from its neighbour: across the join about as often as across the
    /// texture's most broken line elsewhere (a rail or a joint may lie on
    /// the join as well as anywhere), never the whole line where no other
    /// line is so broken.
    #[test]
    fn every_texture_tiles_without_a_seam() {
        const SLACK: usize = SIZE / 16;
        for t in textures().iter().filter(|t| t.claim != Claim::Sprite) {
            let at = |x: usize, y: usize| t.texels.get((y % SIZE) * SIZE + x % SIZE).copied();
            let across = |x: usize| (0..SIZE).filter(|&y| at(x, y) != at(x + 1, y)).count();
            let up = |y: usize| (0..SIZE).filter(|&x| at(x, y) != at(x, y + 1)).count();
            let worst_across = (0..SIZE - 1).map(across).max().unwrap_or(0);
            let worst_up = (0..SIZE - 1).map(up).max().unwrap_or(0);
            assert!(
                across(SIZE - 1) <= worst_across + SLACK,
                "{}: a seam down its side ({} breaks, {worst_across} elsewhere)",
                t.name,
                across(SIZE - 1)
            );
            assert!(
                up(SIZE - 1) <= worst_up + SLACK,
                "{}: a seam along its top ({} breaks, {worst_up} elsewhere)",
                t.name,
                up(SIZE - 1)
            );
        }
    }

    /// The same textures every time; smaller copies keep to the texture's colours.
    #[test]
    fn textures_are_the_same_every_time_and_their_copies_keep_their_colours() {
        let (a, b) = (textures(), textures());
        for (t, u) in a.iter().zip(&b) {
            assert_eq!(t.texels, u.texels, "{}", t.name);
            let copies = smaller(&t.texels);
            assert_eq!(copies.len(), 7);
            for (level, copy) in copies.iter().enumerate() {
                assert_eq!(copy.len(), (SIZE >> level) * (SIZE >> level));
                for c in copy {
                    assert!(
                        c == &CLEAR || t.colours.contains(c),
                        "{} level {level}",
                        t.name
                    );
                }
            }
        }
    }

    /// Pressing a palette colour gives that colour; pressing anything gives a palette colour.
    #[test]
    fn pressing_lands_on_the_palette() {
        for i in 0..PALETTE.len() as u8 {
            assert_eq!(nearest(encoded(i)), i);
        }
        let table = press();
        assert_eq!(table.len(), (PRESS * PRESS * PRESS * 4) as usize);
        for px in table.as_chunks::<4>().0 {
            let c = u32::from(px[0]) << 16 | u32::from(px[1]) << 8 | u32::from(px[2]);
            assert!(PALETTE.contains(&c), "{c:06x} is not in the palette");
        }
    }
}
