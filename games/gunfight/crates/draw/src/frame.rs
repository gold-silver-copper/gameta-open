//! What the renderer reads each frame, and nothing else: the world as the
//! last step left it, how far the clock has gone toward the next step, the
//! camera, and the interface's quads. The renderer never changes the world.

use glam::{Vec2, vec2};
use gunfight_sim::World;

/// One frame's input.
pub struct Frame<'a> {
    pub world: &'a World,
    /// How far between the last step and the next the frame is drawn
    /// (0..1): what moving things are smoothed by.
    pub blend: f32,
    pub view: View,
    /// The interface, drawn over the world in this order.
    pub quads: &'a [Quad],
    /// The light and season the picture is graded by, if not the world's
    /// own weather now (a journey's day has its hour and sky): how it is
    /// shown only, never what anyone in the world sees by.
    pub sky: Option<gunfight_sim::calendar::Weather>,
    /// A narrow inner rim on visible pixels of this person only.
    pub outline: Option<gunfight_sim::PersonId>,
}

/// The camera: the world point at the middle of the picture (m), and how
/// many of the picture's pixels a metre takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub centre: Vec2,
    pub pixels_per_m: f32,
}

/// A rectangle of the interface, in the picture's pixels from its top left
/// corner, of one colour (linear RGB and opacity); or, with `text`, that
/// line in the engine's bitmap font (`window::font`) in the rectangle: its
/// capitals filling its height, which is `CAPS` font dots.
#[derive(Debug, Clone, PartialEq)]
pub struct Quad {
    pub at: Vec2,
    pub size: Vec2,
    pub colour: [f32; 4],
    pub text: Option<String>,
}

/// How many font dots tall a capital stands (lower case may reach two
/// below).
pub(crate) const CAPS: f32 = 7.0;

impl Quad {
    /// A plain rectangle at `at` of `size` in `colour`.
    pub fn rect(at: Vec2, size: Vec2, colour: [f32; 4]) -> Quad {
        Quad {
            at,
            size,
            colour,
            text: None,
        }
    }

    /// `line` set from `at` (its capitals' top left, the picture's
    /// pixels), `dot` pixels a font dot, in `colour`. It is
    /// `text_width(line, dot)` wide.
    pub fn text(at: Vec2, dot: f32, colour: [f32; 4], line: &str) -> Quad {
        Quad {
            at,
            size: vec2(text_width(line, dot), CAPS * dot),
            colour,
            text: Some(line.to_string()),
        }
    }
}

/// The width of `text` set at `dot` pixels a font dot (pixels), without
/// the last letter's gap.
pub fn text_width(text: &str, dot: f32) -> f32 {
    let dots = text.chars().count() * window::font::ADVANCE;
    dots.saturating_sub(1) as f32 * dot
}
