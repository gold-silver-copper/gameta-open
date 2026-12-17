//! How the world is drawn (`assets/data/native/voxels.ron`): the palette's
//! eight ramps of six, every ground's recipe, how the picture shows light,
//! the lights' colours, the dimmed world, the air's grid and the camera.
//! A voxel's own tones are its material's (`materials.ron`'s `look`),
//! mapped to the palette's nearest.

use std::collections::BTreeMap;

use glam::Vec3;
use gunfight_sim::map::lay;
use seed::num::srgb_to_linear;
use serde::Deserialize;

use crate::DrawError;

/// The eight ramps, dark to light, in the palette's order (a ramp's index
/// is its place here).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Ramp {
    Stone,
    Steel,
    Earth,
    Brick,
    Olive,
    Green,
    Skin,
    /// Not a ramp: six accents (blood, the sides' red and blue, white
    /// tape, fire, flash), each its own.
    Accent,
}

impl Ramp {
    pub const ALL: [Ramp; 8] = [
        Ramp::Stone,
        Ramp::Steel,
        Ramp::Earth,
        Ramp::Brick,
        Ramp::Olive,
        Ramp::Green,
        Ramp::Skin,
        Ramp::Accent,
    ];
}

/// A colour of the palette: a ramp and its step (0 darkest to 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Tone(pub Ramp, pub u8);

impl Tone {
    /// Its code (`ramp × 6 + step`), as the GPU's palette has it.
    pub fn code(self) -> u8 {
        self.0 as u8 * 6 + self.1.min(5)
    }
}

/// How a material looks as the ground's top, drawn flat on its matter.
#[derive(Debug, Clone, Deserialize)]
pub struct GroundRecipe {
    pub ramp: Ramp,
    pub steps: Vec<u8>,
    pub detail: Detail,
    /// A second colour patched through it, its share and patch size (m).
    pub patch: Option<(Tone, f32, f32)>,
}

#[derive(Debug, Clone, Deserialize)]
pub enum Detail {
    Tufts { share: f32, tone: Tone },
    Stones { share: f32, steps: Vec<u8> },
    Slabs { slab_m: f32, joint: Tone },
    Litter { share: f32, tones: Vec<Tone> },
    None,
}

/// How the picture shows light (`look.wesl`).
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct LightCurve {
    pub white: f32,
    pub adapt: f32,
    pub shoulder: f32,
    pub knee: f32,
}

/// The lights' colours (sRGB).
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Colours {
    pub sun: (f32, f32, f32),
    pub sky: (f32, f32, f32),
    pub lamp: (f32, f32, f32),
    pub flash: (f32, f32, f32),
}

/// The world out of the eyes' sight (`look.wesl`'s `dimmed`).
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Fog {
    pub dark: f32,
    pub light: f32,
    pub chroma: f32,
    pub cool: f32,
    pub edge: f32,
    /// How much of its look the world hidden only behind a person keeps
    /// (0: dimmed as any unseen world; 1: as seen, its people still hidden).
    pub behind: f32,
}

/// The air's grid: its cell (m).
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct AirGrid {
    pub cell_m: f32,
}

#[derive(Debug, Deserialize)]
struct File {
    ramps: BTreeMap<Ramp, Vec<String>>,
    grounds: BTreeMap<String, GroundRecipe>,
    light: LightCurve,
    colours: Colours,
    fog: Fog,
    air: AirGrid,
    camera_m: f32,
    tallest_m: f32,
}

/// The look, loaded and checked.
#[derive(Debug)]
pub struct Look {
    /// The palette: each ramp's six colours (sRGB), in `Ramp::ALL`'s order.
    pub palette: [[[u8; 3]; 6]; 8],
    pub grounds: BTreeMap<String, GroundRecipe>,
    pub light: LightCurve,
    pub colours: Colours,
    pub fog: Fog,
    pub air: AirGrid,
    /// The camera's height over the ground (m), and the least height a
    /// tile's rays start from (m).
    pub camera_m: f32,
    pub tallest_m: f32,
    /// The palette in Oklab, for the nearest tone to a colour.
    lab: Vec<(Tone, Vec3)>,
}

const VOXELS_RON: &str = include_str!("../../../../games/gunfight/assets/data/native/voxels.ron");

impl Look {
    /// The look this build was made with.
    pub fn load() -> Result<Self, DrawError> {
        let refuse = |m: String| DrawError(format!("assets/data/native/voxels.ron: {m}"));
        let file: File = ron::from_str(VOXELS_RON).map_err(|e| refuse(e.to_string()))?;
        let mut palette = [[[0u8; 3]; 6]; 8];
        for (ramp, row) in Ramp::ALL.iter().zip(palette.iter_mut()) {
            let colours = file
                .ramps
                .get(ramp)
                .ok_or_else(|| refuse(format!("no ramp {ramp:?}")))?;
            if colours.len() != 6 {
                return Err(refuse(format!(
                    "ramp {ramp:?}: {} colours, not 6",
                    colours.len()
                )));
            }
            for (slot, hex) in row.iter_mut().zip(colours) {
                *slot = lay::hex(hex).ok_or_else(|| refuse(format!("ramp {ramp:?}: {hex:?}")))?;
            }
        }
        let mut lab = Vec::with_capacity(48);
        for (ramp, row) in Ramp::ALL.iter().zip(&palette) {
            for (step, c) in (0u8..).zip(row) {
                lab.push((Tone(*ramp, step), oklab(c.map(|x| f32::from(x) / 255.0))));
            }
        }
        Ok(Self {
            palette,
            grounds: file.grounds,
            light: file.light,
            colours: file.colours,
            fog: file.fog,
            air: file.air,
            camera_m: file.camera_m,
            tallest_m: file.tallest_m,
            lab,
        })
    }

    /// The palette's nearest tone to `c` (sRGB, 0..1), lightness weighed a
    /// little less than hue (a cloth keeps its hue's ramp).
    pub fn nearest(&self, c: [f32; 3]) -> Tone {
        let want = oklab(c);
        let d = |l: Vec3| {
            let e = l - want;
            e.x * e.x * 0.6 + e.y * e.y + e.z * e.z
        };
        self.lab
            .iter()
            .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
            .map_or(Tone(Ramp::Stone, 3), |(t, _)| *t)
    }
}

/// An sRGB colour (0..1) in Oklab (lightness, a, b).
fn oklab(c: [f32; 3]) -> Vec3 {
    let [r, g, b] = c.map(srgb_to_linear);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    Vec3::new(
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    )
}
