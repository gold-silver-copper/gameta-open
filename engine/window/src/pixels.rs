//! The pixels a run with no window draws on, and the display scale it
//! stands in for.

use std::ops::RangeInclusive;

/// A size in physical pixels and a display scale (2 on a HiDPI screen), as
/// a window has both: what a scripted run ([`crate::script`]) and a picture
/// taken with no window are drawn at. `--script` takes it as `WxH` or
/// `WxH@S`; a game's own flag can read the same words with `parse`.
///
/// ```
/// // The whole screen of a HiDPI laptop.
/// let laptop: window::Pixels = "3456x2234@2".parse()?;
/// assert_eq!((laptop.size(), laptop.scale()), ([3456, 2234], 2.0));
/// assert_eq!("1280x720".parse(), window::Pixels::new([1280, 720], 1.0));
/// # Ok::<(), String>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pixels {
    size: [u32; 2],
    scale: f64,
}

impl Pixels {
    /// How many pixels a side may have: the most this type takes, not what
    /// a device holds. A device that holds less refuses the size when the
    /// picture is made: `ui::shot` with an error naming the device's limit,
    /// a scripted run (`--script`) with its GPU's own error at the game's
    /// opening or first frame.
    pub const SIDES: RangeInclusive<u32> = 1..=8192;
    /// The display scales a run may stand in for. Displays are 1 to 3; the
    /// bounds only keep a layout's numbers sane.
    pub const SCALES: RangeInclusive<f64> = 0.25..=8.0;

    /// `size` pixels at display `scale`: an error naming the number when a
    /// side is outside [`Pixels::SIDES`] or the scale is outside
    /// [`Pixels::SCALES`] (or is not a number).
    pub fn new(size: [u32; 2], scale: f64) -> Result<Pixels, String> {
        let [w, h] = size;
        if !size.iter().all(|side| Pixels::SIDES.contains(side)) {
            let (least, most) = (Pixels::SIDES.start(), Pixels::SIDES.end());
            return Err(format!("a side is {least} to {most} pixels, not {w}x{h}"));
        }
        // NaN is in no range.
        if !Pixels::SCALES.contains(&scale) {
            let (least, most) = (Pixels::SCALES.start(), Pixels::SCALES.end());
            return Err(format!("a scale is {least} to {most}, not {scale}"));
        }
        Ok(Pixels { size, scale })
    }

    /// Physical pixels: what is drawn and saved, and what a game reads as
    /// its window's size.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// What a game reads as its window's scale factor.
    pub fn scale(&self) -> f64 {
        self.scale
    }
}

/// A scale is never NaN ([`Pixels::new`] is the only way in), so equal is
/// equal to itself.
impl Eq for Pixels {}

impl std::fmt::Display for Pixels {
    /// As it is parsed: `1280x720` at scale 1, `3456x2234@2` otherwise.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [w, h] = self.size;
        write!(f, "{w}x{h}")?;
        if self.scale != 1.0 {
            write!(f, "@{}", self.scale)?;
        }
        Ok(())
    }
}

impl TryFrom<[u32; 2]> for Pixels {
    type Error = String;

    /// `size` pixels at scale 1.
    fn try_from(size: [u32; 2]) -> Result<Pixels, String> {
        Pixels::new(size, 1.0)
    }
}

impl std::str::FromStr for Pixels {
    type Err = String;

    /// `WxH` (scale 1) or `WxH@S`: `1280x720`, `3456x2234@2`,
    /// `1920x1200@1.5`. The error names the text.
    fn from_str(text: &str) -> Result<Pixels, String> {
        let (size, scale) = match text.split_once('@') {
            Some((size, scale)) => (size, scale.parse().ok()),
            None => (text, Some(1.0)),
        };
        let size = size
            .split_once('x')
            .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]));
        let (Some(size), Some(scale)) = (size, scale) else {
            return Err(format!(
                "WxH or WxH@S (1280x720, 3456x2234@2), not {text:?}"
            ));
        };
        Pixels::new(size, scale).map_err(|e| format!("{e}: {text:?}"))
    }
}
