//! The canyon kits: eleven reskins of the canyons' rock (`volume::caves`),
//! each a [`CanyonDef`] here -- its kit (name and light) and the world style
//! each sub-style draws. A megastructure or fractal world is a
//! [`WorldDef`](super::WorldDef) under `build/mega/` instead.

use super::mega::def::KitDef;
pub(crate) mod style;

use crate::content::{BiomeKit, BiomeLighting};
use style::CanyonStyle;

/// A canyon kit: its kit and the world style each sub-style draws.
#[derive(Clone, Copy)]
pub struct CanyonDef {
    pub kit: KitDef,
    pub(crate) styles: [CanyonStyle; 3],
}

/// Every canyon kit, in the kits' order.
pub(crate) const CANYON_KITS: [&CanyonDef; 11] = [
    &NEBULA,
    &CANYONLANDS,
    &FOUNDRY,
    &GLACIER,
    &OVERGROWTH,
    &VOIDLINE,
    &EMBER,
    &TIDAL,
    &MARBLE,
    &TWILIGHT,
    &BASALT,
];

const NEBULA: CanyonDef = CanyonDef {
    kit: KitDef {
        id: BiomeKit::Nebula,
        name: "Nebula",
        description: "The original neutral palette.",
        // The original look, kept exactly as it was so the default
        // presentation of the game does not change underneath anyone.
        lighting: BiomeLighting {
            sun_direction: [-0.55, -0.72, 0.42],
            sun_color: [0.98, 0.90, 1.0],
            sun_illuminance: 21_000.0,
            fill_color: [0.80, 0.42, 0.96],
            fill_illuminance: 7_500.0,
            ambient_color: [0.08, 0.03, 0.12],
            ambient_brightness: 30.0,
            fog_color: [0.035, 0.008, 0.07, 0.42],
            fog_end: 1_420.0,
            sky_zenith: [0.03, 0.01, 0.07],
            sky_horizon: [0.20, 0.06, 0.32],
            exposure_ev100: 9.0,
        },
    },
    styles: [
        CanyonStyle::GlitchVoid,
        CanyonStyle::GlitchVoid,
        CanyonStyle::GlitchVoid,
    ],
};

const CANYONLANDS: CanyonDef = CanyonDef {
    kit: KitDef {
        id: BiomeKit::Canyonlands,
        name: "Canyonlands",
        description: "Warm rock walls and dusty light.",
        lighting: BiomeLighting {
            // Late afternoon, sun low and raking so the rock throws long
            // shadows.
            sun_direction: [0.62, -0.28, 0.73],
            sun_color: [1.0, 0.82, 0.58],
            sun_illuminance: 26_000.0,
            fill_color: [0.72, 0.52, 0.38],
            fill_illuminance: 5_200.0,
            ambient_color: [0.16, 0.10, 0.07],
            ambient_brightness: 42.0,
            fog_color: [0.42, 0.26, 0.16, 0.5],
            fog_end: 1_900.0,
            sky_zenith: [0.30, 0.19, 0.14],
            sky_horizon: [0.86, 0.55, 0.32],
            exposure_ev100: 9.6,
        },
        // Wide flat-topped mesas with deep bodies: a canyon read.
    },
    // Mesas: piled blocks and natural arches.
    styles: [
        CanyonStyle::BoneDesert,
        CanyonStyle::BoneDesert,
        CanyonStyle::Hoodoos,
    ],
};

const GLACIER: CanyonDef = CanyonDef {
    kit: KitDef {
        id: BiomeKit::Glacier,
        name: "Glacier",
        description: "Pale ice with high, open skies.",
        lighting: BiomeLighting {
            // High, flat, overcast. Almost no shadow and a very long view.
            sun_direction: [0.30, -0.86, -0.42],
            sun_color: [0.92, 0.97, 1.0],
            sun_illuminance: 30_000.0,
            fill_color: [0.74, 0.86, 1.0],
            fill_illuminance: 16_000.0,
            ambient_color: [0.22, 0.27, 0.33],
            ambient_brightness: 90.0,
            fog_color: [0.78, 0.87, 0.96, 0.34],
            fog_end: 3_000.0,
            sky_zenith: [0.52, 0.68, 0.86],
            sky_horizon: [0.88, 0.94, 1.0],
            exposure_ev100: 10.4,
        },
        // Tall thin seracs with a very broken skyline.
    },
    // Seracs and floating ice.
    styles: [
        CanyonStyle::Archipelago,
        CanyonStyle::Archipelago,
        CanyonStyle::IceShards,
    ],
};

const FOUNDRY: CanyonDef = CanyonDef {
    kit: KitDef {
        id: BiomeKit::Foundry,
        name: "Foundry",
        description: "Cold metal panels and hard shadows.",
        lighting: BiomeLighting {
            // Hard overhead work lighting, cold and contrasty, close fog.
            sun_direction: [0.18, -0.92, 0.35],
            sun_color: [0.86, 0.92, 1.0],
            sun_illuminance: 17_000.0,
            fill_color: [0.34, 0.44, 0.62],
            fill_illuminance: 9_000.0,
            ambient_color: [0.06, 0.08, 0.11],
            ambient_brightness: 24.0,
            fog_color: [0.10, 0.13, 0.17, 0.62],
            fog_end: 900.0,
            sky_zenith: [0.06, 0.08, 0.11],
            sky_horizon: [0.22, 0.26, 0.32],
            exposure_ev100: 9.0,
        },
        // Regular deep blocks, close to uniform: built, not eroded.
    },
    // Built: regular posts, beams and stacked crates.
    styles: [
        CanyonStyle::Megastructure,
        CanyonStyle::Megastructure,
        CanyonStyle::Megastructure,
    ],
};

const OVERGROWTH: CanyonDef = CanyonDef {
    kit: KitDef {
        id: BiomeKit::Overgrowth,
        name: "Overgrowth",
        description: "Dense overgrowth with heavy dressing.",
        lighting: BiomeLighting {
            // Filtered green light from above, humid and close.
            sun_direction: [-0.34, -0.78, 0.52],
            sun_color: [0.86, 1.0, 0.72],
            sun_illuminance: 15_000.0,
            fill_color: [0.32, 0.52, 0.30],
            fill_illuminance: 7_000.0,
            ambient_color: [0.08, 0.14, 0.08],
            ambient_brightness: 46.0,
            fog_color: [0.16, 0.28, 0.17, 0.58],
            fog_end: 1_050.0,
            sky_zenith: [0.14, 0.26, 0.16],
            sky_horizon: [0.44, 0.62, 0.38],
            exposure_ev100: 9.2,
        },
    },
    styles: [
        CanyonStyle::CoralReef,
        CanyonStyle::CoralReef,
        CanyonStyle::CoralReef,
    ],
};

const VOIDLINE: CanyonDef = CanyonDef {
    kit: KitDef {
        id: BiomeKit::Voidline,
        name: "Voidline",
        description: "Black voids with emissive edges.",
        lighting: BiomeLighting {
            // Almost no sun. What light there is comes from below and to
            // the side, so surfaces read as edges rather than as planes.
            sun_direction: [-0.66, -0.22, -0.72],
            sun_color: [0.42, 0.50, 0.86],
            sun_illuminance: 6_500.0,
            fill_color: [0.62, 0.24, 0.82],
            fill_illuminance: 5_200.0,
            // Lifted from 10: the void's identity is emissive edges on
            // dark planes, but a floor the player rides must still read
            // as a surface, not a hole.
            ambient_color: [0.05, 0.05, 0.10],
            ambient_brightness: 34.0,
            fog_color: [0.01, 0.01, 0.04, 0.72],
            fog_end: 860.0,
            sky_zenith: [0.01, 0.01, 0.03],
            sky_horizon: [0.08, 0.04, 0.16],
            exposure_ev100: 8.2,
        },
        // Sparse monoliths, tall and narrow against the dark.
    },
    // Sparse monoliths against the dark, the odd shard.
    styles: [
        CanyonStyle::RibbonSky,
        CanyonStyle::RibbonSky,
        CanyonStyle::RibbonSky,
    ],
};

const TIDAL: CanyonDef = CanyonDef {
    kit: KitDef {
        id: BiomeKit::Tidal,
        name: "Tidal",
        description: "Tidal flats under a high white sun.",
        lighting: BiomeLighting {
            // A high white sun over water: bright, cool, and a very long
            // view with a teal cast to the far distance.
            sun_direction: [-0.12, -0.95, 0.28],
            sun_color: [1.0, 0.98, 0.92],
            sun_illuminance: 34_000.0,
            fill_color: [0.4, 0.78, 0.8],
            fill_illuminance: 12_000.0,
            ambient_color: [0.14, 0.26, 0.28],
            ambient_brightness: 70.0,
            fog_color: [0.5, 0.78, 0.8, 0.3],
            fog_end: 3_400.0,
            sky_zenith: [0.28, 0.5, 0.72],
            sky_horizon: [0.7, 0.9, 0.92],
            exposure_ev100: 10.8,
        },
    },
    // Flat shelves; a few posts like pilings.
    styles: [
        CanyonStyle::SaltFlats,
        CanyonStyle::SaltFlats,
        CanyonStyle::PaperCity,
    ],
};

const TWILIGHT: CanyonDef = CanyonDef {
    kit: KitDef {
        id: BiomeKit::Twilight,
        name: "Twilight",
        description: "Purple dusk with a low orange sun.",
        lighting: BiomeLighting {
            // A low orange sun behind the player and deep blue-purple
            // sky light from everywhere else; long shadows, medium fog.
            sun_direction: [-0.9, -0.2, -0.38],
            sun_color: [1.0, 0.62, 0.3],
            sun_illuminance: 12_000.0,
            fill_color: [0.36, 0.3, 0.7],
            fill_illuminance: 8_000.0,
            ambient_color: [0.1, 0.06, 0.16],
            ambient_brightness: 38.0,
            fog_color: [0.2, 0.1, 0.3, 0.48],
            fog_end: 1_650.0,
            sky_zenith: [0.1, 0.05, 0.22],
            sky_horizon: [0.7, 0.36, 0.28],
            exposure_ev100: 8.8,
        },
        // Medium broken ridges: an ordinary skyline in unusual light.
    },
    // Ridges: standing stones and cables.
    styles: [
        CanyonStyle::CrystalForest,
        CanyonStyle::CrystalForest,
        CanyonStyle::CrystalForest,
    ],
};

const EMBER: CanyonDef = CanyonDef {
    kit: KitDef {
        id: BiomeKit::Ember,
        name: "Ember",
        description: "Ash-dark air lit red from the horizon.",
        lighting: BiomeLighting {
            // Sun almost on the horizon and red, ash in the air, close
            // fog: everything is lit from the side and low, and glows.
            sun_direction: [0.82, -0.14, 0.55],
            sun_color: [1.0, 0.46, 0.22],
            sun_illuminance: 14_000.0,
            fill_color: [0.9, 0.3, 0.1],
            fill_illuminance: 6_400.0,
            // Lifted from 22: the low red sun leaves every shadow side
            // pitch black; ash-lit air should glow back a little.
            ambient_color: [0.16, 0.08, 0.05],
            ambient_brightness: 55.0,
            // The scene dissolves into this air, so its value floors the
            // whole far field; the old 0.2/0.08/0.05 pulled everything
            // past mid-distance to near-black.
            fog_color: [0.38, 0.15, 0.08, 0.6],
            fog_end: 880.0,
            // The zenith fills most of the frame above the horizon
            // glow; at 0.06/0.03/0.03 half the screen was effectively
            // black and the smoke's exposure check was right to object.
            sky_zenith: [0.16, 0.07, 0.06],
            sky_horizon: [0.68, 0.24, 0.10],
            exposure_ev100: 8.6,
        },
        // Low, jagged, deep lava benches: a broken, squat skyline.
    },
    // Broken benches and cooled spatter.
    styles: [
        CanyonStyle::EmberCrust,
        CanyonStyle::EmberCrust,
        CanyonStyle::EmberCrust,
    ],
};

const MARBLE: CanyonDef = CanyonDef {
    kit: KitDef {
        id: BiomeKit::Marble,
        name: "Marble",
        description: "Pale polished stone under soft indoor light.",
        lighting: BiomeLighting {
            // Soft even indoor light from high and behind: few shadows,
            // pale warm surfaces, and a short but bright haze.
            sun_direction: [0.28, -0.7, -0.66],
            sun_color: [1.0, 0.96, 0.9],
            sun_illuminance: 19_000.0,
            fill_color: [0.9, 0.86, 0.8],
            fill_illuminance: 11_000.0,
            ambient_color: [0.3, 0.28, 0.26],
            ambient_brightness: 110.0,
            fog_color: [0.72, 0.68, 0.62, 0.4],
            fog_end: 1_300.0,
            sky_zenith: [0.6, 0.58, 0.55],
            sky_horizon: [0.9, 0.86, 0.8],
            exposure_ev100: 10.0,
        },
        // Tall regular slabs, cut not eroded, with a level top.
    },
    // Cut stone: a colonnade.
    styles: [
        CanyonStyle::Cathedral,
        CanyonStyle::Cathedral,
        CanyonStyle::Cathedral,
    ],
};

const BASALT: CanyonDef = CanyonDef {
    kit: KitDef {
        id: BiomeKit::Basalt,
        name: "Basalt",
        description: "Sheer columnar walls under a cold overcast.",
        lighting: BiomeLighting {
            // Cold overcast: a high, weak, blue-white sun, strong sky
            // fill, and the longest clear view after the two open kits.
            // `fog_end` alone separates it from every other kit -- the
            // nearest is Canyonlands at 1900.
            sun_direction: [-0.32, -0.86, 0.4],
            sun_color: [0.82, 0.88, 1.0],
            sun_illuminance: 15_000.0,
            fill_color: [0.58, 0.66, 0.82],
            fill_illuminance: 9_500.0,
            ambient_color: [0.1, 0.12, 0.17],
            ambient_brightness: 56.0,
            fog_color: [0.24, 0.28, 0.36, 0.45],
            fog_end: 2_400.0,
            sky_zenith: [0.16, 0.2, 0.28],
            sky_horizon: [0.56, 0.62, 0.72],
            exposure_ev100: 9.4,
        },
        // The tallest, narrowest walls in the set: columns, not mesas.
        // Aspect 3.4 sits clear of every other kit (the next is Voidline
        // at 2.9).
    },
    // Columns: monoliths and shards, nothing piled or arched.
    styles: [
        CanyonStyle::BasaltColumns,
        CanyonStyle::BasaltColumns,
        CanyonStyle::BasaltColumns,
    ],
};
