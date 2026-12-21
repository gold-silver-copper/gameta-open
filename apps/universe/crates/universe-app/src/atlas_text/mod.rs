//! Embedded typefaces for Atlas. The original fonts and their licence are in `fonts/`.

pub mod equation;

/// STIX Two Text faces, in regular, italic, bold, bold italic order.
pub const TEXT_FACES: [&[u8]; 4] = [
    include_bytes!("../../fonts/STIXTwoText-Regular.otf"),
    include_bytes!("../../fonts/STIXTwoText-Italic.otf"),
    include_bytes!("../../fonts/STIXTwoText-Bold.otf"),
    include_bytes!("../../fonts/STIXTwoText-BoldItalic.otf"),
];

/// STIX Two Math, including the OpenType MATH constants and constructions.
pub const MATH_FACE: &[u8] = include_bytes!("../../fonts/STIXTwoMath-Regular.otf");

/// Licence and copyright notice for all embedded typefaces.
pub const FONT_LICENSE: &str = include_str!("../../fonts/OFL.txt");

pub mod draw;
pub mod page;

#[cfg(test)]
mod tests;
