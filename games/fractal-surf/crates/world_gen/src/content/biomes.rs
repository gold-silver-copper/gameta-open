//! Biome kits and the world forms they belong to.
//!
//! A biome kit is what a region of the world is: its field, palettes, light
//! and sky. The eleven original kits are all one *form*, the canyon's rock,
//! reskinned per kit. The worlds after them (one per file under
//! `build/mega/`) are different kinds of space altogether, each one kit.

/// The light, air and sky one biome kit is rendered under.
///
/// Plain data with no renderer types in it, because this crate has no Bevy
/// dependency. Costs nothing extra to render: the scene has the same two
/// directional lights, the same fog and the same sky whichever kit is chosen,
/// and only their values differ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiomeLighting {
    /// Direction the key light travels, normalised by the consumer.
    pub sun_direction: [f32; 3],
    pub sun_color: [f32; 3],
    pub sun_illuminance: f32,
    pub fill_color: [f32; 3],
    pub fill_illuminance: f32,
    pub ambient_color: [f32; 3],
    pub ambient_brightness: f32,
    /// Fog colour, with its directional-scatter strength in the fourth channel.
    pub fog_color: [f32; 4],
    /// How far the region is seen, metres: its haze is 95% at this
    /// distance (the game holds it to 4-20 km).
    pub fog_end: f32,
    pub sky_zenith: [f32; 3],
    pub sky_horizon: [f32; 3],
    /// Camera exposure. Lower is brighter.
    pub exposure_ev100: f32,
}

/// The kit and archetype enums: the canyon kits here, then every world on
/// the world list (`worlds.rs`), each world a kit and an archetype of its
/// own.
macro_rules! kits_and_archetypes {
    ($($world:ident => $module:ident),* $(,)?) => {
        crate::content_enum! {
            pub enum BiomeKit, all = ALL_BIOME_KITS {
                /// The original neutral palette.
                Nebula,
                /// Warm rock walls and dusty light.
                Canyonlands,
                /// Cold metal panels and hard shadows.
                Foundry,
                /// Pale ice with high, open skies.
                Glacier,
                /// Dense overgrowth with heavy dressing.
                Overgrowth,
                /// Black voids with emissive edges.
                Voidline,
                /// Volcanic: ash-dark air lit red from below the horizon.
                Ember,
                /// Tidal flats under a high white sun, teal water-light and long views.
                Tidal,
                /// Pale polished stone under soft, even, indoor light.
                Marble,
                /// Purple dusk with a low orange sun and deep blue shadows.
                Twilight,
                /// Sheer columnar basalt: the tallest, narrowest walls in the set,
                /// dark blue-grey under a cold overcast.
                Basalt,
                $(
                    /// A world: its file under `build/mega/` says what it is.
                    $world,
                )*
            }
        }

        /// The kind of space a region is: the canyon every original kit
        /// reskins, or a world of its own.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Archetype {
            Canyon,
            $($world,)*
        }
    };
}

with_worlds!(kits_and_archetypes);

/// Which of a world's three looks a region wears: its palette, sky, grade
/// and air. One for the whole region, so a place keeps one look end to end
/// and the same world met twice can look different.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SubStyle {
    First,
    Second,
    Third,
}

impl SubStyle {
    /// Every sub-style, in order.
    pub const ALL: [Self; 3] = [Self::First, Self::Second, Self::Third];

    /// This sub-style's one of three options, in order.
    #[must_use]
    pub fn pick<T>(self, options: [T; 3]) -> T {
        let [first, second, third] = options;
        match self {
            Self::First => first,
            Self::Second => second,
            Self::Third => third,
        }
    }

    /// The sub-style's place in [`SubStyle::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::First => 0,
            Self::Second => 1,
            Self::Third => 2,
        }
    }

    /// The sub-style at `index` in [`SubStyle::ALL`], the last past it.
    #[must_use]
    pub const fn at(index: usize) -> Self {
        match index {
            0 => Self::First,
            1 => Self::Second,
            _ => Self::Third,
        }
    }

    /// How far along its world's range of looks the sub-style sits, 0 to
    /// 2: what a look that scales with its sub-style (a canyon's shelves, a
    /// grade's bloom) scales by.
    #[must_use]
    pub const fn step(self) -> f32 {
        match self {
            Self::First => 0.0,
            Self::Second => 1.0,
            Self::Third => 2.0,
        }
    }
}

/// How far a form's world reaches: the camera's far plane and the reach of
/// the sun's shadow cascades, metres. The projection is reverse-Z with an
/// infinite far, so `far_plane` bounds culling alone and costs no depth
/// precision; a form's fog is always full by it, so nothing is cut off in
/// clear air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormScale {
    pub far_plane: f32,
}

impl FormScale {
    /// Linear blend towards `other`, for the lighting-rate transition.
    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            far_plane: self.far_plane + (other.far_plane - self.far_plane) * t,
        }
    }
}

impl Archetype {
    /// How far the form's world reaches. The canyon keeps its 1.6 km: its
    /// walls and rim close the view long before. Every other form is open
    /// to the horizon and reaches past the fog's end (`SIGHT_CAP` in the game).
    pub const fn scale(self) -> FormScale {
        let far_plane = match self.world() {
            Some(world) => world.far_plane,
            // Past the farthest the fog allows (`SIGHT_CAP` in the game), or
            // the far plane cuts the world off in clear air.
            None => 4_200.0,
        };
        FormScale { far_plane }
    }
}

impl BiomeKit {
    /// The survey can place only regions. The planetary field is a whole
    /// visit and cannot be cut into patches of the rolling atlas.
    pub(crate) const SURVEY: &'static [Self] = ALL_BIOME_KITS.split_at(Self::Planets as usize).0;

    /// Mixed first, then the uninterrupted landscapes in menu order.
    pub const FRACTALS: [Self; 11] = [
        Self::Planets,
        Self::Atlas,
        Self::Chasm,
        Self::Sierpinski,
        Self::Bulbs,
        Self::MengerSlice,
        Self::Kaleidoscope,
        Self::Kleinian,
        Self::Gyroid,
        Self::Julia,
        Self::Apollonian,
    ];

    pub const SINGLES: [Self; 8] = {
        let [_, _, _, singles @ ..] = Self::FRACTALS;
        singles
    };

    /// A continuous visit with named changes of scenery.
    pub fn is_mixed(self) -> bool {
        matches!(self, Self::Planets | Self::Atlas | Self::Chasm)
    }

    /// Open sky above the same hook-scale field of staggered islands.
    pub fn is_archipelago(self) -> bool {
        matches!(
            self,
            Self::Atlas | Self::Chasm | Self::Gyroid | Self::Julia | Self::Apollonian
        )
    }

    pub fn is_fractal(self) -> bool {
        Self::FRACTALS.contains(&self)
    }

    /// The uninterrupted world's lightness progression, from deep folds
    /// to exposed tips. The same kit in the atlas rolls its own palette.
    pub(crate) fn fractal_palette(self) -> Option<crate::art::field::Palette> {
        let stops = match self {
            Self::Planets => return Some(crate::build::mega::planets::colours()),
            Self::Atlas => return Some(crate::build::mega::atlas::colours()),
            Self::Chasm => return Some(crate::build::mega::chasm::colours()),
            Self::Gyroid => [
                [0.12, 0.20, 0.37],
                [0.08, 0.48, 0.56],
                [0.32, 0.89, 0.77],
                [1.0, 0.96, 0.72],
            ],
            Self::Julia => [
                [0.27, 0.14, 0.37],
                [0.70, 0.29, 0.46],
                [0.99, 0.60, 0.48],
                [1.0, 0.96, 0.83],
            ],
            Self::Apollonian => [
                [0.19, 0.17, 0.36],
                [0.42, 0.46, 0.81],
                [0.86, 0.75, 0.97],
                [1.0, 0.94, 0.83],
            ],
            BiomeKit::Sierpinski => [
                [0.25, 0.16, 0.42],
                [0.72, 0.24, 0.45],
                [1.0, 0.55, 0.32],
                [1.0, 0.95, 0.69],
            ],
            BiomeKit::Bulbs => [
                [0.13, 0.17, 0.38],
                [0.13, 0.43, 0.62],
                [0.17, 0.82, 0.74],
                [1.0, 0.91, 0.63],
            ],
            BiomeKit::MengerSlice => [
                [0.14, 0.22, 0.42],
                [0.27, 0.46, 0.74],
                [0.69, 0.84, 0.99],
                [1.0, 0.85, 0.54],
            ],
            Self::Kaleidoscope => [
                [0.20, 0.17, 0.38],
                [0.40, 0.39, 0.69],
                [0.52, 0.81, 0.94],
                [0.97, 0.99, 1.0],
            ],
            Self::Kleinian => [
                [0.16, 0.24, 0.28],
                [0.42, 0.56, 0.54],
                [0.86, 0.68, 0.50],
                [1.0, 0.95, 0.84],
            ],
            _ => return None,
        };
        let own =
            crate::art::field::Palette::new([0.0, 0.35, 0.7, 1.0].into_iter().zip(stops).collect());
        Some(own)
    }

    /// How far this kit's world reaches.
    pub const fn scale(self) -> FormScale {
        self.archetype().scale()
    }

    /// The form this kit's regions take.
    pub const fn archetype(self) -> Archetype {
        match self.world() {
            Some(world) => world.archetype,
            None => Archetype::Canyon,
        }
    }

    /// The world this kit is (`build::mega::def`), `None` for a canyon kit.
    pub const fn world(self) -> Option<&'static crate::build::mega::def::WorldDef> {
        let mut worlds = crate::build::mega::WORLDS;
        while let [world, rest @ ..] = worlds {
            if world.kit.id as u8 == self as u8 {
                return Some(*world);
            }
            worlds = rest;
        }
        None
    }

    /// The canyon kit this kit is (`build::canyon`), `None` for a world.
    const fn canyon(self) -> Option<&'static crate::build::canyon::CanyonDef> {
        let mut canyons: &[_] = &crate::build::canyon::CANYON_KITS;
        while let [canyon, rest @ ..] = canyons {
            if canyon.kit.id as u8 == self as u8 {
                return Some(*canyon);
            }
            canyons = rest;
        }
        None
    }

    /// What defines this kit: its world, or its canyon kit. A kit that is
    /// no world is a canyon kit, and every canyon kit is on the canyon
    /// list, which the build checks (below); the first canyon kit stands in
    /// only for what that check rules out.
    pub(crate) const fn definition(self) -> KitDefinition {
        match (self.world(), self.canyon()) {
            (Some(world), _) => KitDefinition::World(world),
            (None, Some(canyon)) => KitDefinition::Canyon(canyon),
            (None, None) => KitDefinition::Canyon(crate::build::canyon::CANYON_KITS[0]),
        }
    }

    /// The kit's definition: its world's, or its canyon kit's.
    pub const fn def(self) -> &'static crate::build::mega::def::KitDef {
        match self.definition() {
            KitDefinition::World(world) => &world.kit,
            KitDefinition::Canyon(canyon) => &canyon.kit,
        }
    }

    /// The light, sky and air a kit is seen under.
    ///
    /// This is where a biome's identity actually lives. Tinting surfaces only
    /// changes their hue, which is the weakest of the visual variables: with
    /// one hardcoded sun, one fog colour and one sky, every kit rendered as the
    /// same place in a slightly different shade. Sun angle rewrites every
    /// shadow in the scene, fog rewrites depth, and exposure rewrites contrast
    /// -- and all three cost exactly the same to render as the values they
    /// replace, because the scene still has two lights, one sky and one fog.
    pub const fn lighting(self) -> BiomeLighting {
        self.def().lighting
    }
}

/// What defines a kit (`BiomeKit::definition`).
#[derive(Clone, Copy)]
pub(crate) enum KitDefinition {
    World(&'static crate::build::mega::def::WorldDef),
    Canyon(&'static crate::build::canyon::CanyonDef),
}

// Fails the build if a kit has no definition (`BiomeKit::definition`).
const _: () = {
    let mut kits: &[BiomeKit] = &ALL_BIOME_KITS;
    while let [kit, rest @ ..] = kits {
        assert!(
            kit.world().is_some() || kit.canyon().is_some(),
            "every kit has a definition"
        );
        kits = rest;
    }
};
